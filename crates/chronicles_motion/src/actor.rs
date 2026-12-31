//! A whole body from one moment to the next.
//!
//! Every frame the parts are settled in the order they depend on each other:
//! what the person means to do, the feet on the ground, the pelvis between
//! them so that the weight is over the soles, the spine, the head and what
//! it looks at, the legs, and last the arms, which must know where the face
//! and the belly have got to before a hand can rest there. So nothing moves
//! alone. A hand that is raised draws its shoulder up, the other shoulder
//! gives, the trunk leans against it and the feet take the weight.
use crate::{
    aim::{Aim, Bent, Glide, LAID, Laid, PLAIN, Pace},
    bone::{self, CHEST, COUNT, HEAD, PELVIS},
    gait::{Sole, Step, Walker, Way},
    hand::{Contact, Hang, Hold},
    ik,
    marks::Marks,
    math::{Spring, exp, lerp, log, part, rate, reach, smooth, turn},
    pose::{Arm, Digits, Joint, Joints, Leg, Pose},
    rig::{ANKLE, Skeleton},
};
use glam::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Quick movement laid over an aim: breath, laughter, a sob, a shiver.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shake {
    pub shift: Vec3,
    pub pelvis: Vec3,
    pub waist: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    pub girdle: [[f32; 2]; 2],
    /// Upper arm forward, elbow, for hands that are not resting on anything.
    pub arms: [[f32; 2]; 2],
    /// How full the lungs are, 0 to 1.
    pub breath: f32,
}

impl Shake {
    /// This and `k` times the other.
    pub fn and(&self, o: &Self, k: f32) -> Self {
        let pairs = |a: [[f32; 2]; 2], b: [[f32; 2]; 2]| {
            std::array::from_fn(|i| std::array::from_fn(|j| a[i][j] + k * b[i][j]))
        };
        Self {
            shift: self.shift + k * o.shift,
            pelvis: self.pelvis + k * o.pelvis,
            waist: self.waist + k * o.waist,
            chest: self.chest + k * o.chest,
            head: self.head + k * o.head,
            girdle: pairs(self.girdle, o.girdle),
            arms: pairs(self.arms, o.arms),
            breath: self.breath + k * o.breath,
        }
    }

    /// Smoothly morphs from `self` toward `to` by `t` in `[0, 1]`.
    pub fn morph(&self, to: &Self, t: f32) -> Self {
        let t = t.clamp(0., 1.);
        let lf = |a: f32, b: f32| a + (b - a) * t;
        let pairs = |a: [[f32; 2]; 2], b: [[f32; 2]; 2]| {
            std::array::from_fn(|i| std::array::from_fn(|j| lf(a[i][j], b[i][j])))
        };
        Self {
            shift: self.shift.lerp(to.shift, t),
            pelvis: self.pelvis.lerp(to.pelvis, t),
            waist: self.waist.lerp(to.waist, t),
            chest: self.chest.lerp(to.chest, t),
            head: self.head.lerp(to.head, t),
            girdle: pairs(self.girdle, to.girdle),
            arms: pairs(self.arms, to.arms),
            breath: lf(self.breath, to.breath),
        }
    }
}

/// Shares of the body's weight, and where along a part its middle is.
const WEIGHTS: [(usize, usize, f32, f32); 13] = [
    (PELVIS, bone::LOIN, 0.142, 0.3),
    (bone::LOIN, bone::RIBS, 0.139, 0.5),
    (bone::RIBS, CHEST, 0.090, 0.5),
    (CHEST, bone::NECK, 0.126, 0.55),
    (HEAD, HEAD, 0.081, 0.),
    (
        bone::of(0, bone::ARM),
        bone::of(0, bone::ELBOW),
        0.028,
        0.44,
    ),
    (
        bone::of(1, bone::ARM),
        bone::of(1, bone::ELBOW),
        0.028,
        0.44,
    ),
    (
        bone::of(0, bone::ELBOW),
        bone::of(0, bone::HAND),
        0.022,
        0.62,
    ),
    (
        bone::of(1, bone::ELBOW),
        bone::of(1, bone::HAND),
        0.022,
        0.62,
    ),
    (
        bone::of(0, bone::THIGH),
        bone::of(0, bone::KNEE),
        0.100,
        0.43,
    ),
    (
        bone::of(1, bone::THIGH),
        bone::of(1, bone::KNEE),
        0.100,
        0.43,
    ),
    (
        bone::of(0, bone::KNEE),
        bone::of(0, bone::FOOT),
        0.061,
        0.55,
    ),
    (
        bone::of(1, bone::KNEE),
        bone::of(1, bone::FOOT),
        0.061,
        0.55,
    ),
];

/// The middle of the body's weight.
pub fn balance(j: &Joints) -> Vec3 {
    let (mut sum, mut all) = (Vec3::ZERO, 0.);
    for &(a, b, w, t) in &WEIGHTS {
        let mut p = j.all[a].at.lerp(j.all[b].at, t);
        if a == HEAD {
            p += j.all[HEAD].turn * Vec3::new(0., 0.05, 0.02);
        }
        sum += p * w;
        all += w;
    }
    sum / all
}

/// Pitch, then lean, then turn, as a rotation.
pub fn spin(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YZX, v.y, v.z, v.x)
}

/// The same three angles of a rotation.
pub fn unspin(q: Quat) -> Vec3 {
    let (y, z, x) = q.to_euler(EulerRot::YZX);
    Vec3::new(x, y, z)
}

/// How far ahead an arm looks where it is going, in seconds.
const SOON: f32 = 0.13;

/// Numbers that say how an arm and how a hand is held.
const ARM: usize = 10;
const HAND: usize = 22;

/// An arm, and what its shoulder does to help it.
#[derive(Clone, Copy, Debug)]
struct Limb {
    arm: Arm,
    /// Collar bone up and forward, over what the trunk asks of it.
    help: [f32; 2],
}

impl Limb {
    /// How far this is from `to`, joint by joint.
    fn from(&self, to: &Self) -> [f32; ARM] {
        let (a, b) = (&self.arm, &to.arm);
        let u = log(a.upper * b.upper.inverse());
        let w = log(a.wrist * b.wrist.inverse());
        [
            u.x,
            u.y,
            u.z,
            a.elbow - b.elbow,
            a.roll - b.roll,
            w.x,
            w.y,
            w.z,
            self.help[0] - to.help[0],
            self.help[1] - to.help[1],
        ]
    }

    /// The same, told as near as can be to how it was a moment ago: a turn of
    /// more than half a circle does not go on the other way round.
    fn nearest(&self, to: &Self, was: &[f32; ARM]) -> [f32; ARM] {
        let mut off = self.from(to);
        let v = Vec3::new(off[0], off[1], off[2]);
        let prev = Vec3::new(was[0], was[1], was[2]);
        let long = v.length();
        if long > 1e-3 {
            let round = v * (1. - TAU / long);
            if round.length() < 4.0 && round.distance_squared(prev) < v.distance_squared(prev) {
                off[0..3].copy_from_slice(&round.to_array());
            }
        }
        off
    }

    /// With the whole arm turned at the shoulder, as the chest sees it.
    fn round(mut self, by: Vec3) -> Self {
        self.arm.upper = (exp(by) * self.arm.upper).normalize();
        self
    }

    fn with(&self, v: &[f32; ARM]) -> Self {
        let to = &self.arm;
        Self {
            arm: Arm {
                upper: (exp(Vec3::new(v[0], v[1], v[2])) * to.upper).normalize(),
                elbow: to.elbow + v[3],
                roll: to.roll + v[4],
                wrist: (exp(Vec3::new(v[5], v[6], v[7])) * to.wrist).normalize(),
            },
            help: [self.help[0] + v[8], self.help[1] + v[9]],
        }
    }
}

fn hand_values(d: &Digits) -> [f32; HAND] {
    std::array::from_fn(|i| match i {
        0..=14 => d.bend[i / 3][i % 3],
        15..=19 => d.spread[i - 15],
        _ => d.thumb[i - 20],
    })
}

fn hand_from(v: &[f32; HAND]) -> Digits {
    Digits {
        bend: std::array::from_fn(|d| std::array::from_fn(|k| v[3 * d + k])),
        spread: std::array::from_fn(|d| v[15 + d]),
        thumb: [v[20], v[21]],
    }
}

/// How the arm of somebody on the ground lies on it.
#[derive(Clone, Copy, Debug)]
struct Fold {
    /// Its points as they would be if there was no ground.
    was: [Vec3; 7],
    /// How far round it still is from there, seen from above, and how fast it
    /// comes round.
    off: f32,
    speed: f32,
}

/// The part of a frame that comes from outside.
pub struct Scene<'a> {
    pub way: Way<'a>,
    /// Where to look, in the world.
    pub look: Option<Vec3>,
    /// The face's own nod, turn and tilt.
    pub nod: Vec3,
    pub shake: Shake,
    /// How far the arms swing in a walk, and how far the trunk leans.
    pub swing: f32,
    pub stoop: f32,
    /// How much their hips and shoulders go from side to side in a walk; 1 is
    /// ordinary.
    pub sway: f32,
    /// How far round they are still to come, in radians to the left. The head
    /// and the shoulders are there before the feet are.
    pub ahead: f32,
    /// How deep a point of this figure's own space is in somebody who stands
    /// close by.
    pub beside: Option<&'a dyn Fn(Vec3) -> f32>,
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub skeleton: Skeleton,
    pub marks: Marks,
    pub walker: Walker,
    pub joints: Joints,
    pub pose: Pose,
    /// How far each hand will stay from what it is to touch, because the arm
    /// is too short for it or something is in the way.
    pub missed: [f32; 2],
    trunk: Glide<PLAIN>,
    arms: [Glide<ARM>; 2],
    hands: [Glide<HAND>; 2],
    /// What was shown last and how fast it was moving.
    plain: [f32; PLAIN],
    plain_speed: [f32; PLAIN],
    limb: [Limb; 2],
    arm_speed: [[f32; ARM]; 2],
    digits: [[f32; HAND]; 2],
    digit_speed: [[f32; HAND]; 2],
    /// How somebody lies who does not stand, and how much of that there is.
    laid: Glide<LAID>,
    laid_goal: [f32; LAID],
    laid_now: [f32; LAID],
    laid_speed: [f32; LAID],
    /// The hips from where the game has the figure, over what they travel.
    lean: Spring<Vec2>,
    /// Which foot has the weight, from side to side and fore and aft.
    load: Spring<Vec2>,
    /// The joints of both arms where they are bound for, so that a hand laid
    /// on the other one goes to where the two will meet.
    pub(crate) meant: Joints,
    neck: Spring<Vec3>,
    drop: Spring<f32>,
    hips: Spring<f32>,
    /// Which way they are in the end, in the world.
    swung: f32,
    /// Which way the figure faced last, how far it leans into a curve and
    /// how far its eyes are round it already.
    faced: f32,
    curve: Spring<Vec2>,
    /// How far the shoulders have gone ahead into a turn, and how fast the
    /// whole of them goes round.
    leads: Spring<Vec2>,
    /// How freely they breathe: whoever touches somebody else keeps still.
    airy: f32,
    /// How much quicker than usual each arm goes to where it is bound.
    quick: [f32; 2],
    swing: [Spring<Vec3>; 2],
    /// How far the body has come down for a foot it could not reach.
    sink: Spring<f32>,
    /// Where each arm was bound for last frame, if it is still about that.
    bound: [Option<Limb>; 2],
    /// How each arm was held as it set off for there.
    left_from: [Limb; 2],
    /// How far that is from the place, as it was told last.
    apart: [[f32; ARM]; 2],
    /// The way round it takes to get there, over what lies between.
    arch: [Vec3; 2],
    /// How far that place went from the frame before to the last one.
    went: [[f32; ARM]; 2],
    /// What is left of a leap of that place, which an arm never shows.
    leapt: [[Spring<f32>; ARM]; 2],
    /// How fast its elbow swings round there.
    elbow: [Option<ik::Swing>; 2],
    /// How far its shoulder is drawn along by the reach, and how fast.
    pull: [Spring<f32>; 2],
    /// What shakes the belly, the chest, the head and the hips, as each of
    /// them answers it.
    shaken: [Spring<Vec3>; 4],
    /// Toes lifted off the ground on the heel, or below zero the heel.
    tap: [f32; 2],
    /// How fast each upper arm turns about itself.
    turning: [f32; 2],
    /// The turn about the shoulder that keeps each arm out of the body, and
    /// the one it is on its way to.
    clear: [Spring<Vec3>; 2],
    need: [Vec3; 2],
    /// Which way each arm of somebody who lies there has folded over the
    /// ground.
    folds: [Option<Fold>; 2],
    /// How deep each of its points may be in the body, and on which side of
    /// the body it is.
    close: [[f32; 5]; 2],
    round: [[f32; 5]; 2],
    age: u32,
}

/// How much longer a way takes that goes this far round.
fn longer(round: Vec3) -> f32 {
    1. + 0.6 * round.length()
}

/// Shoulder, elbow and wrist of an arm.
fn arm_of(s: &Skeleton, pose: &Pose, chest: &Joint, k: usize) -> [Vec3; 3] {
    let mut now = [Vec3::ZERO; 3];
    pose.arm_joints(s, k, chest, &mut now, |now, part, at, _| match part {
        bone::ARM => now[0] = at,
        bone::ELBOW => now[1] = at,
        bone::HAND => now[2] = at,
        _ => {}
    });
    now
}

/// Where an arm is looked at: over the elbow, at it, between it and the
/// wrist, at the wrist and in the palm.
fn down_an_arm(shoulder: Vec3, elbow: Vec3, wrist: Vec3) -> [Vec3; 5] {
    [
        shoulder.lerp(elbow, 0.7),
        elbow,
        elbow.lerp(wrist, 0.5),
        wrist,
        wrist + (wrist - elbow) * 0.32,
    ]
}

/// Half as thick as it is there.
fn half_an_arm(s: &Skeleton) -> [f32; 5] {
    let [upper, lower, ..] = s.limbs;
    [0.044 * upper, 0.040 * upper, 0.036 * lower, 0.030, 0.028]
}

/// How much further out than usual the arms of this body hang so that they lie
/// against its flanks and not in them. See [`Skeleton::flank`].
pub fn flank(s: &Skeleton, marks: &Marks) -> f32 {
    /// As close as the arm of an average figure lies.
    const CLOSE: f32 = 0.012;
    let s = Skeleton {
        flank: 0.,
        ..s.clone()
    };
    let mut pose = Pose::rest(&s);
    let body = pose.joints(&s).all;
    let room = half_an_arm(&s);
    let mut deep = |out: f32| {
        let hang = Hang {
            out: Hang::default().out + out,
            ..Hang::default()
        };
        pose.arm[1] = hang.arm(&s, 1, Quat::IDENTITY, 0.);
        let mut at = [Vec3::ZERO; 3];
        pose.arm_joints(&s, 1, &body[CHEST], &mut at, |at, part, p, _| match part {
            bone::ARM => at[0] = p,
            bone::ELBOW => at[1] = p,
            bone::HAND => at[2] = p,
            _ => {}
        });
        let points = down_an_arm(at[0], at[1], at[2]);
        let deep = |(p, r): (&Vec3, f32)| marks.about(&s, &body, *p, Some(1)).deep + r;
        points.iter().zip(room).map(deep).fold(f32::MIN, f32::max)
    };
    const STEP: f32 = 0.02;
    let mut last = deep(0.);
    if last <= CLOSE {
        return 0.;
    }
    for i in 1..32 {
        let now = deep(STEP * i as f32);
        if now <= CLOSE {
            return STEP * (i as f32 - (CLOSE - now) / (last - now).max(1e-6));
        }
        last = now;
    }
    STEP * 31.
}

impl Actor {
    pub fn new(skeleton: Skeleton, marks: Marks, way: &Way, aim: &Aim) -> Self {
        let pose = Pose::rest(&skeleton);
        let joints = pose.joints(&skeleton);
        Self {
            walker: Walker::new(way, &aim.feet, aim.turns),
            limb: pose.arm.map(|arm| Limb { arm, help: [0.; 2] }),
            left_from: pose.arm.map(|arm| Limb { arm, help: [0.; 2] }),
            digits: [hand_values(&aim.digits[0]), hand_values(&aim.digits[1])],
            plain: aim.plain(),
            meant: joints.clone(),
            missed: [0.; 2],
            skeleton,
            marks,
            joints,
            pose,
            trunk: Glide::default(),
            arms: [Glide::default(); 2],
            hands: [Glide::default(); 2],
            plain_speed: [0.; PLAIN],
            arm_speed: [[0.; ARM]; 2],
            digit_speed: [[0.; HAND]; 2],
            laid: Glide::default(),
            laid_goal: [0.; LAID],
            laid_now: [0.; LAID],
            laid_speed: [0.; LAID],
            lean: Spring::default(),
            load: Spring::default(),
            neck: Spring::default(),
            drop: Spring::default(),
            hips: Spring::at(way.facing),
            swung: way.facing,
            faced: way.facing,
            curve: Spring::default(),
            leads: Spring::default(),
            airy: 1.,
            quick: [1.; 2],
            swing: [Spring::default(); 2],
            sink: Spring::default(),
            bound: [None; 2],
            apart: [[0.; ARM]; 2],
            arch: [Vec3::ZERO; 2],
            went: [[0.; ARM]; 2],
            leapt: [[Spring::default(); ARM]; 2],
            elbow: [None; 2],
            pull: [Spring::default(); 2],
            shaken: [Spring::default(); 4],
            tap: [0.; 2],
            turning: [0.; 2],
            clear: [Spring::default(); 2],
            need: [Vec3::ZERO; 2],
            folds: [None; 2],
            close: [[0.; 5]; 2],
            round: [[0.; 5]; 2],
            age: 0,
        }
    }

    /// Was turned round about `at` with what it stands in.
    pub fn spin(&mut self, at: Vec3, by: f32) {
        self.walker.spin(at, by);
        self.hips.x += by;
        self.swung += by;
        self.faced += by;
    }

    /// The figure's root moves `by`, `there` in the world, and the body stays
    /// where it is.
    pub fn rooted(&mut self, by: Vec3, there: Vec3) {
        self.walker.rooted(there);
        self.pose.root -= by;
        for j in self.joints.all.iter_mut().chain(&mut self.meant.all) {
            j.at -= by;
        }
        for leg in &mut self.pose.leg {
            leg.ankle -= by;
        }
        self.drop.x -= by.y;
        self.plain[PLAIN - 3] -= by.x;
        self.plain[PLAIN - 2] -= by.z;
    }

    /// Changes what the body is about: from here on it moves from what it is
    /// doing to the new aim.
    pub fn turn_to(&mut self, aim: &Aim, pace: &Pace) {
        self.walker.hurry = (0.62 / pace.hips[1].max(0.1)).clamp(1., 1.9);
        let goal = aim.plain();
        let off = std::array::from_fn(|i| self.plain[i] - goal[i]);
        let pace = pace.at_most(&off);
        self.trunk.start(off, self.plain_speed, |i| pace.plain(i));
        self.lay(aim);
        let goal = self.laid_goal;
        if self.laid_now[LAID - 2] < 1e-3 && self.laid_now[LAID - 1] < 1e-3 {
            // Nobody saw how they would have lain before.
            self.laid_now[..LAID - 2].copy_from_slice(&goal[..LAID - 2]);
            self.laid_speed = [0.; LAID];
        }
        self.laid.start(
            std::array::from_fn(|i| self.laid_now[i] - goal[i]),
            self.laid_speed,
            |_| pace.hips,
        );
        for side in 0..2 {
            if pace.hands[side] == [0., 0.] {
                continue;
            }
            // The arm's own goal is only known once the body is placed; the
            // frame that follows fills it in.
            self.bound[side] = None;
            // An arm let down from the face drops the elbow before it opens.
            let down = matches!(aim.hands[side], Hold::Hang(_));
            let down = if down {
                smooth((self.limb[side].arm.elbow - 1.2) / 0.9)
            } else {
                0.
            };
            // A hand leaves the back sideways before the arm comes forward,
            // and it goes there the other way round.
            let leaves = 0.26 * self.behind(side);
            let goes = match &aim.hands[side] {
                Hold::On(c) if c.spot.bone <= CHEST && c.spot.out.z < -0.5 => 0.24,
                _ => 0.,
            };
            let (leaves, goes) = ((leaves - goes).max(0.), (goes - leaves).max(0.));
            self.left_from[side] = self.limb[side];
            self.arms[side].start([0.; ARM], self.arm_speed[side], |i| {
                let [wait, long] = pace.hands[side];
                match i {
                    // Shoulder first, then the elbow, the wrist last.
                    0 => [wait + leaves * long, long * (1. - 0.10 * down - leaves)],
                    1 | 2 => [wait + goes * long, long * (1. - 0.10 * down - goes)],
                    3 => [
                        wait + (0.02 + 0.13 * down).max(0.8 * leaves + 0.5 * goes) * long,
                        (0.96 - 0.8 * leaves - 0.5 * goes) * long,
                    ],
                    4 => [wait + 0.06 * long, 0.94 * long],
                    8 | 9 => [0.8 * wait, 0.95 * long],
                    _ => [wait + 0.12 * long, 0.90 * long],
                }
            });
            let goal = hand_values(&aim.digits[side]);
            self.hands[side].start(
                std::array::from_fn(|i| self.digits[side][i] - goal[i]),
                self.digit_speed[side],
                |i| {
                    let [wait, long] = pace.hands[side];
                    // The hand shapes itself on the way, little finger last.
                    let finger = if i < 15 { i / 3 } else { 0 } as f32;
                    [wait + long * (0.16 + 0.035 * finger), 0.72 * long]
                },
            );
        }
    }

    /// How much of a curve they are walking, 0 to 1.
    pub fn rounds(&self) -> f32 {
        (self.curve.x.y.abs() / 0.20).min(1.)
    }

    /// How much of the body is held by something else than its own feet.
    pub fn held(&self) -> f32 {
        self.laid_now[LAID - 2].clamp(0., 1.)
    }

    /// Takes down where somebody is laid. Who is to stand again rises from
    /// how they lay last.
    fn lay(&mut self, aim: &Aim) {
        match &aim.laid {
            Some(l) => self.laid_goal = l.values(),
            None => self.laid_goal[LAID - 2..].fill(0.),
        }
    }

    /// How far a hand is behind the back: 1 is all the way.
    fn behind(&self, k: usize) -> f32 {
        let chest = &self.joints.all[CHEST];
        let at = self.joints.all[bone::of(k, bone::HAND)].at - chest.at;
        let at = chest.turn.inverse() * at;
        smooth((-at.z - 0.02) / 0.06) * smooth((0.24 - at.x * bone::sign(k)) / 0.08)
    }

    /// Moves on by a frame. `aim` is where everything should be by now.
    pub fn step(&mut self, aim: &Aim, scene: &Scene) {
        let s = self.skeleton.clone();
        let dt = scene.way.dt.max(1e-5);
        // A push of the belly runs up the back: the ribs answer it a little
        // later and softer, the heavy head last of all.
        let mut shake = scene.shake;
        for (now, (part, rate)) in self.shaken.iter_mut().zip([
            (&mut shake.waist, 9.),
            (&mut shake.chest, 6.5),
            (&mut shake.head, 4.2),
            (&mut shake.shift, 5.5),
        ]) {
            *part = now.follow(*part, rate, 0.75, dt);
        }
        self.trunk.tick(dt);
        let left = self.trunk.left();
        let mut a = *aim;
        let goal = aim.plain();
        let plain: [f32; PLAIN] = std::array::from_fn(|i| goal[i] + left[i]);
        self.plain_speed = std::array::from_fn(|i| (plain[i] - self.plain[i]) / dt);
        self.plain = plain;
        a.set_plain(&plain);
        self.lay(aim);
        self.laid.tick(dt);
        let left = self.laid.left();
        let laid: [f32; LAID] = std::array::from_fn(|i| self.laid_goal[i] + left[i]);
        self.laid_speed = std::array::from_fn(|i| (laid[i] - self.laid_now[i]) / dt);
        self.laid_now = laid;
        let held = self.held();

        // The feet, in the world. A person who steps forward or back does it
        // with the feet; the body then goes where they stand.
        let way = Way {
            dt,
            root: scene.way.root,
            facing: scene.way.facing,
            scale: scene.way.scale,
            ground: scene.way.ground,
        };
        let stance = a.feet.map(|f| f + aim.travel);
        if self.age == 0 {
            self.walker = Walker::new(&way, &stance, a.turns);
        }
        self.age += 1;
        self.walker.step(&s, &way, &stance, a.turns, false);
        let running = self.walker.running();
        let walk = smooth(self.walker.amount);
        let stand = 1. - walk;

        for (now, goal) in self.tap.iter_mut().zip(aim.tap) {
            *now += (goal - *now).clamp(-5. * dt, 5. * dt);
        }

        // World to model space.
        let back = Quat::from_rotation_y(-scene.way.facing);
        let inward = |p: Vec3| back * (p - scene.way.root) / scene.way.scale;
        let soles = self.walker.soles(&s, &way);
        let steps = [0, 1].map(|k| match soles[k] {
            Step::Down {
                ankle,
                ground,
                toes_up,
                knee,
            } => Step::Down {
                ankle: inward(ankle),
                ground: back * ground,
                toes_up: toes_up + self.tap[k].max(0.) * stand,
                knee,
            },
            Step::Up {
                ankle,
                turn,
                pitch,
                toes,
            } => Step::Up {
                ankle: inward(ankle),
                turn: back * turn,
                pitch,
                toes,
            },
        });
        let foot = |k: usize| match &steps[k] {
            Step::Down { ankle, ground, .. } => (*ankle, *ground),
            Step::Up { ankle, turn, .. } => (*ankle, *turn),
        };
        let ways = [0, 1].map(|k| {
            let f = foot(k).1 * Vec3::Z;
            f.x.atan2(f.z)
        });

        // The pelvis: over the feet when standing, riding them when walking.
        let ride = self.walker.ride(&s);
        let lurch = self.walker.lurch() * walk;
        let mut weight = a.weight;
        if let Some((side, off)) = self.walker.leaving() {
            // Who has somebody in the arms shuffles and does not sway.
            let over = if scene.beside.is_some() { 0.22 } else { 0.92 };
            weight = lerp(weight, -bone::sign(side) * over, off);
        }
        // The place a foot in the air is going to.
        let lands = [0, 1].map(|k| {
            self.walker
                .landing(k)
                .filter(|_| !self.walker.walking())
                .map(|(at, ground, up)| (inward(at), back * ground, up))
        });
        let mid = |k: usize| {
            let (at, q) = lands[k].map_or_else(|| foot(k), |(at, q, _)| (at, q));
            let up = self.pose.leg[k].toes.min(1.) * 0.9;
            at + q * Vec3::Z * rests(up, a.toward)
        };
        // Somebody who steps off falls onto the foot that is on its way: fore
        // and aft the weight is there already as it comes down, while from
        // side to side it stays over the foot that stands.
        let going = self.walker.going(&way);
        let fore = going.map_or(weight, |(side, t, far)| {
            lerp(
                weight,
                0.16 * bone::sign(side),
                smooth(far / 0.22) * reach(t / 0.60),
            )
        });
        let load = Vec2::new(weight, fore);
        if self.age == 1 {
            self.load = Spring::at(load);
        }
        let load = self.load.follow(load, 1.9, 1., dt);
        let on = |w: f32| mid(0).lerp(mid(1), 0.5 + 0.5 * w);
        let over = on(load.x).with_z(on(load.y).z);
        // Falling is caught before it happens: the hips are always on their
        // way to where the weight would rest over the soles.
        let now = balance(&self.joints);
        let root = self.pose.root;
        let rest = Vec2::new(root.x + over.x - now.x, root.z + over.z - now.z) - a.travel;
        let limit = Vec2::new(0.28, 0.32);
        let rest = rest.clamp(-limit, limit) * stand * (1. - held);
        if self.age == 1 {
            self.lean = Spring::at(rest);
        }
        let lean = self.lean.follow(rest, 1.55, 1., dt);
        let feet_low = {
            let h = [0, 1].map(|k| match &steps[k] {
                Step::Down { ankle, .. } => ankle.y - ANKLE,
                Step::Up { .. } => f32::MAX,
            });
            let low = h[0].min(h[1]);
            let both = if h[0].max(h[1]) < f32::MAX {
                0.5 * (h[0] + h[1])
            } else {
                low
            };
            (low < f32::MAX).then(|| lerp(both, low, 0.7))
        };
        // Between two steps of a run there is no foot to go by.
        let level = self.walker.level(&way);
        let feet_low = lerp(feet_low.unwrap_or(level), level, walk);
        // Every bump under the figure moves its root at once, but a body only
        // follows the rise of the ground as a whole.
        let bump = self.walker.rose - self.walker.climb * self.walker.went;
        self.drop.x -= bump.clamp(-0.05, 0.05) * walk;
        let ground = self.drop.follow(feet_low, 3.0, 1., dt);
        let settle = -0.009;
        let tiptoe = a.tiptoe.clamp(0., 0.9) * stand;
        let tiptoe = if tiptoe > 0.01 { tiptoe } else { 0. };
        let free = if scene.beside.is_some() { 0. } else { 1. };
        self.airy += (free - self.airy) * (1. - (-6. * dt).exp());
        let airy = self.airy;
        // Whoever steps up to somebody is over both feet when they get there.
        let lean = lean * lerp(stand, 1., airy);
        let mut root = Vec3::new(
            a.travel.x + lean.x + ride.side * walk,
            ground + settle * stand + ride.up * walk + lurch.y + Sole::on_toes(&s, tiptoe).ankle.y,
            a.travel.y + lean.y + ride.fore * walk,
        ) + a.shift
            + shake.shift;

        // The hips turn after the head and no further than the feet allow.
        let facing = scene.way.facing;
        let middle = 0.5 * (ways[0] + turn(ways[0], ways[1]) + ways[0]);
        self.hips.x = facing + turn(facing, self.hips.x);
        // Who sets off the other way throws them round at once.
        let far = smooth((turn(self.hips.x, facing).abs() - 0.35) / 0.9);
        let brisk = if self.walker.walking() { far } else { 0. };
        self.hips.follow(facing, lerp(1.7, 2.8, brisk), 0.95, dt);
        let lag = turn(facing, self.hips.x).clamp(-1.2, 1.2);
        let hips = lerp(0.65 * middle + 0.35 * lag, lag, walk);
        let hips = middle + (hips - middle).clamp(-0.7, 0.7);
        // However quick the feet are: so much of a body turns no faster.
        if self.age == 1 {
            self.swung = facing + hips;
        }
        let most = 8.5 * dt;
        self.swung += turn(self.swung, facing + hips).clamp(-most, most);
        let hips = turn(facing, self.swung);

        // Nobody goes round a corner bolt upright: the whole body leans into
        // it, and the eyes are where it leads before anything else is.
        let was_faced = self.faced;
        let round = (turn(was_faced, facing) / dt).clamp(-3.2, 3.2) * walk;
        self.faced = facing;
        let leans = (0.8 * round * self.walker.speed / 9.81).clamp(-0.16, 0.16);
        let ahead_of = (0.30 * round).clamp(-0.45, 0.45);
        let curve = self.curve.follow(Vec2::new(leans, ahead_of), 1.1, 1., dt);
        root.x += 0.62 * curve.x;
        // A turn begins with the head, goes down the back and comes to the
        // feet last. Whoever stands throws the weight into it a little.
        let whirl = (turn(was_faced, facing) / dt).clamp(-4., 4.);
        let goal = Vec2::new(scene.ahead.clamp(-1.2, 1.2), whirl * stand);
        let leads = self.leads.follow(goal, 1.7, 1., dt) * (1. - held) * airy;
        root.x += 0.007 * leads.y;

        // Trunk.
        let stands = 1. - held;
        let gain = (self.walker.gain * 0.022).clamp(-0.07, 0.10) * walk;
        // Into a slope on the way up, hardly back from it on the way down.
        let climb = (0.62 * self.walker.climb).clamp(-0.06, 0.26) * walk;
        // Who runs falls forward all the way, and catches it with every step.
        let ahead =
            0.012 + 0.016 * self.walker.speed + 0.14 * running + 0.16 * self.walker.sprinting();
        let lean = scene.stoop + ahead * walk + gain + climb;
        let pelvis = Vec3::new(
            a.pelvis.x + 0.35 * lean + ride.tilt * walk,
            a.pelvis.y + hips + ride.yaw * walk,
            a.pelvis.z + ride.list * scene.sway * walk - 0.55 * curve.x,
        ) + shake.pelvis;
        // Shoulders turn against the hips, and the back gives sideways so
        // that the head does not have to.
        let beat = TAU * self.walker.beat;
        let most = lerp(1.35, 1.75, running);
        let size = scene.swing * (self.walker.speed / 1.3).clamp(0., most);
        let counter = (-0.062 * size * scene.sway * (beat - 0.30).cos() - ride.yaw) * walk;
        let sway = (0.020 * scene.sway * (beat - 0.20).sin() - ride.list * scene.sway) * walk;
        let nudge = 0.016 * (2. * beat - 1.1).cos() * walk * size;
        let rest = facing_rest(lag, hips);
        // Nothing of all this moves a back that does not carry anything.
        let (counter, rest, sway) = (counter * stands, rest * stands, sway * stands);
        let (lean, nudge) = (lean * stands, nudge * stands);
        let waist = a.waist
            + shake.waist
            + Vec3::new(
                0.40 * lean + 0.6 * lurch.z,
                0.42 * (counter + rest) + 0.08 * leads.x,
                0.55 * sway + 0.6 * lurch.x - 0.30 * curve.x * stands - 0.010 * leads.y,
            );
        let chest = a.chest
            + shake.chest
            + Vec3::new(
                0.25 * lean - nudge - lerp(0.030, 0.046, airy) * shake.breath + 0.4 * lurch.z,
                0.58 * (counter + rest) + 0.13 * leads.x,
                0.45 * sway + 0.4 * lurch.x - 0.008 * leads.y,
            );
        let lies = Laid::from_values(&laid);
        let pelvis_turn = spin(pelvis).slerp(lies.turn * spin(shake.pelvis), held);
        root = root.lerp(lies.at - s.rest[PELVIS] + shake.shift, held);
        let pose = &mut self.pose;
        pose.breath = shake.breath;
        pose.core[PELVIS] = pelvis_turn;
        spine(pose, waist, chest);
        pose.root = root;

        // Head: where the trunk carries it, against what it looks at.
        let trunk = pose.trunk(&s);
        let nod = a.head + scene.nod;
        let own = trunk[CHEST].turn * spin(a.neck + nod);
        let eyes = trunk[HEAD].at + Vec3::Y * 0.054;
        let (at_yaw, at_pitch) = match scene.look {
            Some(p) => {
                let d = inward(p) - eyes;
                (d.x.atan2(d.z), -(d.y).atan2(Vec2::new(d.x, d.z).length()))
            }
            // Their eyes are where they are going to face.
            None => ((curve.y + 0.85 * scene.ahead).clamp(-1., 1.), 0.05),
        };
        let at = spin(Vec3::new(at_pitch, at_yaw, 0.)) * spin(nod);
        let aimed = own.slerp(at, a.look.clamp(0., 1.));
        let local = unspin(trunk[CHEST].turn.inverse() * aimed);
        let local = head_turn(local);
        if self.age == 1 {
            self.neck = Spring::at(local);
        }
        neck(pose, self.neck.follow(local, 3.4, 0.95, dt) + shake.head);

        // Legs. If a planted foot cannot be reached the body comes down.
        let hip = |root: Vec3, q: Quat, k: usize| {
            s.rest[PELVIS] + root + q * (s.at(k, bone::THIGH) - s.rest[PELVIS])
        };
        let q = pose.core[PELVIS];
        let mut lower = 0_f32;
        for k in 0..2 {
            // A foot about to land counts more and more, so that the body is
            // low enough by the time it does.
            let (ankle, ground, toes_up, share) = match (&steps[k], lands[k], going) {
                (
                    Step::Down {
                        ankle,
                        ground,
                        toes_up,
                        ..
                    },
                    ..,
                ) => (*ankle, *ground, *toes_up, 1.),
                (_, Some((ankle, ground, up)), Some((_, t, _))) => {
                    (ankle, ground, up, smooth((t - 0.10) / 0.90))
                }
                // Who runs is thrown through the air and comes down to it.
                _ => match self.walker.arriving(k) {
                    Some((ankle, ground, up, t)) => {
                        let share = smooth((t - 0.25) / 0.75) * (1. - running);
                        (inward(ankle), back * ground, up, share)
                    }
                    None => continue,
                },
            };
            let hip = hip(root, q, k);
            let long = s.leg[0] + s.leg[1] - 0.0015;
            // How far the hip is too high for a foot held like this.
            let short = |sole: Vec2, give: f32| {
                let d = ankle + ground * Vec3::new(0., sole.y, sole.x) - hip;
                let most = long + give;
                -d.y - (most * most - d.x * d.x - d.z * d.z).max(0.04).sqrt()
            };
            let past = (hip - ankle).dot(ground * Vec3::Z);
            let off = (hip - ankle).dot(ground * Vec3::X).abs();
            // Who stands hardly lifts a heel to reach further. Who walks
            // rolls over the toes of the foot left behind.
            let stands = if tiptoe > 0. {
                Sole::on_toes(&s, tiptoe)
            } else {
                Sole::on_heel(&s, toes_up)
            };
            let stood = short(stands.ankle, 0.05 * smooth((past - 0.02) / 0.16));
            let raise = most_raise(past, off);
            let walks = if raise > 0.05 {
                short(Sole::on_toes(&s, raise).ankle, 0.)
            } else {
                short(Sole::on_heel(&s, toes_up).ankle, 0.)
            };
            lower = lower.max(share * lerp(stood, walks, walk) * (1. - held));
        }
        // It comes down with the leg and gets up again in its own time, also
        // when that foot leaves the ground. A walk plans its own rise and
        // fall and only needs a hint. What the body is late the heel gives.
        let late = lerp(0.014, lerp(0.002, 0.020, running), walk);
        // Somebody who spins round on short steps keeps the hips level.
        let turns = self.walker.turns * walk;
        let late = lerp(late, 0.045, turns);
        let rate = if lower > self.sink.x { 9. } else { 2.6 };
        let walks = if lower > self.sink.x {
            14.
        } else {
            lerp(14., 5., turns)
        };
        self.sink.follow(lower, lerp(rate, walks, walk), 1., dt);
        if self.age == 1 {
            self.sink = Spring::at(lower);
        } else if self.sink.x < lower - late {
            self.sink = Spring {
                x: lower - late,
                v: self.sink.v.max(0.),
            };
        }
        root.y -= self.sink.x;
        pose.root = root;
        for (k, step) in steps.iter().enumerate() {
            let at = hip(root, q, k);
            let front = Quat::from_rotation_y(pelvis.y) * Vec3::Z;
            let foot_front = foot(k).1 * Vec3::Z;
            let knee = (foot_front * 0.72 + front * 0.28)
                .with_y(0.)
                .normalize_or(Vec3::Z);
            let knee = Quat::from_rotation_y(bone::sign(k) * a.knees) * knee;
            let heel = (-self.tap[k]).max(0.) * stand;
            let (mut leg, pitch) = plant(&s, at, step, knee, tiptoe.max(heel));
            let loose = lies.much[1];
            if loose > 0. {
                // From where the hip will be: a foot then goes straight to
                // its place and is never out of reach on the way.
                let there = hip(lies.at - s.rest[PELVIS], lies.turn, k);
                let to = lies.legs[k].leg(&s, k, there, lies.turn);
                leg = Leg {
                    ankle: leg.ankle.lerp(to.ankle, loose),
                    foot: leg.foot.slerp(to.foot, loose),
                    knee: leg.knee.lerp(to.knee, loose).normalize_or(to.knee),
                    toes: lerp(leg.toes, to.toes, loose),
                };
                over_ground(&s, at, &mut leg, smooth(loose / 0.25), &|p| {
                    floor(&scene.way, p)
                });
            }
            pose.leg[k] = leg;
            let out =
                scene.way.root + Quat::from_rotation_y(facing) * (leg.ankle * scene.way.scale);
            self.walker.shown(k, out, pitch, leg.toes, dt);
        }

        // Shoulders: each gives a little of what the other takes.
        for k in 0..2 {
            let o = 1 - k;
            let [up, fore] = a.girdle[k];
            let other = a.girdle[o];
            pose.girdle[k] = [
                up - 0.22 * (other[0] - up).max(0.)
                    + shake.girdle[k][0]
                    + lerp(0.045, 0.070, airy) * shake.breath,
                fore + shake.girdle[k][1],
            ];
        }

        // Arms.
        self.joints = pose.joints(&s);
        self.meant.all[..bone::CORE].copy_from_slice(&self.joints.all[..bone::CORE]);
        for k in 0..2 {
            let leg = bone::of(k, bone::HIP)..=bone::of(k, bone::TOE);
            self.meant.all[leg.clone()].copy_from_slice(&self.joints.all[leg]);
        }
        for k in [a.first, 1 - a.first] {
            self.reach_out(&s, k, &a, scene, &shake, walk, dt);
        }
        // Nothing of it goes into the ground somebody lies on.
        let laid = lies.much[0].max(lies.much[1]);
        if laid > 0. {
            let chest = self.joints.all[CHEST];
            for k in 0..2 {
                let much = smooth(laid / 0.25);
                let hip = self.joints.all[PELVIS].at;
                let fold = &mut self.folds[k];
                let under = |p| floor(&scene.way, p);
                arm_over_ground(
                    &s,
                    &mut self.pose,
                    (&chest, hip),
                    k,
                    (much, dt),
                    fold,
                    &under,
                );
            }
        } else {
            self.folds = [None; 2];
        }
        self.joints = self.pose.joints(&s);
    }

    #[allow(clippy::too_many_arguments)] // One arm of a step, with all of it at hand.
    fn reach_out(
        &mut self,
        s: &Skeleton,
        k: usize,
        a: &Aim,
        scene: &Scene,
        shake: &Shake,
        walk: f32,
        dt: f32,
    ) {
        let mut hand = self.hands[k];
        hand.tick(dt);
        let left = hand.left();
        self.hands[k] = hand;
        let goal = hand_values(&a.digits[k]);
        let shown: [f32; HAND] = std::array::from_fn(|i| goal[i] + left[i]);
        self.digit_speed[k] = std::array::from_fn(|i| (shown[i] - self.digits[k][i]) / dt);
        self.digits[k] = shown;
        let mut digits = hand_from(&shown);
        digits.limit();
        self.pose.digits[k] = digits;

        let chest = self.joints.all[CHEST];
        let front = chest.turn * Vec3::Z;
        let yaw = front.x.atan2(front.z);
        let base = self.pose.girdle[k];
        let trunk: [Joint; bone::CORE] = std::array::from_fn(|b| self.joints.all[b]);
        let marks = &self.marks;
        let mut goal = self.limb[k];
        // The shoulder is drawn along no more suddenly than anything else.
        let was = self.bound[k].map(|_| self.pull[k]);
        let mut pull = was.map_or(0., |p| p.x);
        let mut swinging = None;
        let mut asked = None;
        goal.help = [0.; 2];
        // Again and again: where the shoulder ends up depends on the arm it
        // carries, and what the arm must do on where the shoulder is.
        for round in 0..3 {
            self.pose.girdle[k] = [base[0] + goal.help[0], base[1] + goal.help[1]];
            let (_, _, shoulder) = self.pose.shoulder(s, &chest, k);
            let mut give = 0.;
            goal.arm = match &a.hands[k] {
                Hold::Hang(h) => {
                    let mut h = *h;
                    // The arm swings against the leg of its side, a little
                    // behind the shoulder that throws it.
                    let u = self.walker.felt(k);
                    let v = self.walker.speed;
                    let running = self.walker.running();
                    let size = scene.swing * (0.10 + 0.155 * v).min(0.47) * walk;
                    let wave = -(TAU * (u + 0.045)).cos();
                    let fold = 0.5 - 0.5 * (TAU * (u + 0.01)).cos();
                    // Who runs carries the forearms, and drives the elbows
                    // back: hands go from the hip to the breast.
                    let runs = running * walk;
                    let fast = self.walker.sprinting();
                    let drive = scene.swing.clamp(0.75, 1.2) * lerp(1., 1.62, fast);
                    let pump = Vec3::new(
                        drive * (0.52 * wave - 0.06),
                        0.13,
                        1.60 - h.elbow + lerp(0.26, 0.38, fast) * wave,
                    );
                    // What moves the arm from outside reaches it as it
                    // reaches anything that hangs: late, and a little over.
                    let thrown = Vec3::new(
                        size * (wave + 0.02),
                        walk * 0.03,
                        walk * (0.06 * v + size * (0.08 + 0.95 * fold)),
                    );
                    let thrown =
                        thrown.lerp(pump, runs) + Vec3::new(shake.arms[k][0], 0., shake.arms[k][1]);
                    if self.age <= 1 {
                        self.swing[k] = Spring::at(thrown);
                    } else if round == 0 {
                        let quick = lerp(2.4, 4.2, runs) + 1.2 * fast;
                        self.swing[k].follow(thrown, quick, lerp(0.62, 0.80, runs), dt);
                    }
                    let thrown = self.swing[k].x;
                    h.forward += thrown.x;
                    h.out += thrown.y;
                    h.elbow = (h.elbow + thrown.z).max(0.06);
                    let inward = 0.06 + 0.22 * size * wave;
                    h.inward += walk * lerp(inward, 0.08 + 0.12 * wave, running);
                    h.roll += walk * lerp(0.16, -0.55, running);
                    h.wrist[0] += walk * 0.10 * (TAU * (u - 0.10)).cos();
                    h.arm(s, k, chest.turn, yaw)
                }
                Hold::On(c) => {
                    if round == 0 {
                        self.swing[k].follow(Vec3::ZERO, 2.4, 0.62, dt);
                    }
                    let r = c.reach(s, k, &self.meant, chest.turn, &a.digits[k]);
                    asked = Some(r.wrist);
                    let beside = |p: Vec3| scene.beside.map_or(f32::MIN, |f| f(p));
                    let inside =
                        |p: Vec3| (marks.depth(s, &trunk, p).max(beside(p)) + 0.045).max(0.);
                    // A hand brought close to its own shoulder pushes that
                    // shoulder back; one far out draws it along.
                    give = asks(s, k, r.wrist.distance(shoulder));
                    // As seen from the chest, which moves as well.
                    let seen = |w: ik::Swing, q: Quat| ik::Swing {
                        out: q * w.out,
                        ..w
                    };
                    let was = self.elbow[k].filter(|_| self.bound[k].is_some());
                    let was = was.map(|w| seen(w, chest.turn));
                    // An arm that strikes swings its elbow round sooner.
                    let dt = dt * (1. + 3. * (self.quick[k] - 1.));
                    let (arm, swing) = ik::arm(s, k, &chest, shoulder, &r, was, dt, &inside);
                    swinging = Some(seen(swing, chest.turn.inverse()));
                    arm
                }
            };
            // The part of it that comes from reaching settles over the rounds.
            pull = (pull + 0.7 * give).clamp(-0.42, 0.45);
            if round == 1 {
                let mut p = was.unwrap_or(Spring::at(pull));
                pull = p.follow(pull, 4.5, 1., dt);
                self.pull[k] = p;
            }
            let mut there = girdle_of(s, k, goal.arm.upper, base, pull);
            if a.laid.is_some() {
                let floor = |p| floor(&scene.way, p);
                there = shoulder_over(s, &mut self.pose, &chest, k, there, &floor);
            }
            goal.help = [there[0] - base[0], there[1] - base[1]];
        }
        self.elbow[k] = swinging;
        // Where this arm is bound for, for a hand that will rest on it.
        let held = self.pose.arm[k];
        self.pose.arm[k] = goal.arm;
        self.pose.girdle[k] = [base[0] + goal.help[0], base[1] + goal.help[1]];
        self.pose.arm_joints(
            s,
            k,
            &self.joints.all[CHEST],
            &mut self.meant.all,
            |all, part, at, turn| {
                all[bone::of(k, part)] = Joint {
                    at,
                    turn: turn.normalize(),
                    scale: Vec3::ONE,
                };
            },
        );
        self.pose.arm[k] = held;
        let there = self.meant.all[bone::of(k, bone::HAND)].at;
        self.missed[k] = asked.map_or(0., |wrist| wrist.distance(there));

        // It leaves where it was held and arrives where the goal is by then.
        self.arms[k].tick(dt);
        let from = self.left_from[k];
        if self.bound[k].is_none() {
            // However sudden: an arm is only so quick, and quickest when it
            // is meant to strike or to grab somebody.
            let off = from.from(&goal);
            self.apart[k] = off;
            let long = self.arms[k].longest();
            let quick = if scene.beside.is_some() {
                lerp(1.6, 1., smooth((long - 0.34) / 0.08))
            } else {
                1.
            };
            self.quick[k] = quick;
            let far = Vec3::new(off[0], off[1], off[2]).length() / 9.5;
            let far = far.max(off[3].abs() / 11.).max(off[4].abs() / 12.) / quick;
            self.arms[k].stretch((1.875 * far / long).max(1.));
            // A hand that rises to the head comes up close to the chest: the
            // elbow has closed for the most part before the arm is lifted.
            let folds = smooth((-off[3] - 0.45) / 0.7);
            for i in 0..3 {
                self.arms[k].within(i, 0.17 * folds, 1. - 0.17 * folds);
            }
            self.arms[k].within(3, 0., 1. - 0.24 * folds);
            // And it goes on the way it was going.
            let mut speed = self.arm_speed[k];
            for i in [0, 5] {
                let v = |a: &[f32; ARM]| Vec3::new(a[i], a[i + 1], a[i + 2]);
                let r = rate(v(&off), v(&speed));
                speed[i..i + 3].copy_from_slice(&r.to_array());
            }
            self.arms[k].leave_at(speed);
            // Somebody who is still falling is not where they will be.
            let lies = self.laid_now[LAID - 1] > 0.97;
            self.arch[k] = if lies {
                self.over(s, k, &goal, base, &scene.way)
            } else {
                Vec3::ZERO
            };
            self.arms[k].stretch(longer(self.arch[k]));
        }
        let glide = self.arms[k];
        let leapt = &mut self.leapt[k];
        let told = self.apart[k];
        let mut off = from.nearest(&goal, &told);
        let mut left = glide.left_of(&off);
        if let Some(last) = self.bound[k] {
            // The place it goes to can still leap, when another way to hold
            // the arm becomes the easier one. The arm follows after a while.
            // However fast it goes, one that goes on as it went has not leapt,
            // and neither has one that comes to rest.
            let leap = goal.from(&last);
            let went = &mut self.went[k];
            // As much as it has gone of its way, it is moved by the place.
            let [none, all] = [0., 1.].map(|off| glide.left_of(&[off; ARM]));
            let with: [f32; ARM] = std::array::from_fn(|i| 1. + none[i] - all[i]);
            let far = |i: usize, most: f32| leap[i].abs().min((leap[i] - went[i]).abs()) > most;
            let most = 0.05 + 4. * dt;
            if (0..5).any(|i| far(i, most)) || (5..8).any(|i| far(i, 1.6 * most)) {
                let was = glide.left_of(&from.nearest(&last, &told));
                let was = std::array::from_fn(|i| was[i] + leapt[i].x + went[i] * with[i]);
                let here = last.with(&was).from(&goal);
                off = from.nearest(&goal, &here);
                left = glide.left_of(&off);
                for (i, l) in leapt.iter_mut().enumerate() {
                    l.x = here[i] - left[i];
                    // It carries the arm on only so far.
                    went[i] *= 0.5;
                }
            } else {
                *went = leap;
            }
        } else {
            *leapt = [Spring::default(); ARM];
            self.went[k] = [0.; ARM];
        }
        self.apart[k] = off;
        // Where it will be a moment from now, as things stand.
        let mut soon = glide.left_in(&off, SOON);
        let back = lerp(1.5, 4., (self.quick[k] - 1.) / 0.6);
        for ((left, soon), l) in left.iter_mut().zip(&mut soon).zip(leapt) {
            *left += l.follow(0., back, 1., dt);
            *soon += l.x;
        }
        let arch = self.arch[k];
        let round = |then: f32| arch * glide.aside(0, then);
        let soon = (!glide.over()).then(|| goal.with(&soon).round(round(SOON)));
        self.bound[k] = Some(goal);
        let mut shown = goal.with(&left).round(round(0.));
        shown.arm.limit(s, k);
        if self.age > 1 {
            shown
                .arm
                .after(&self.limb[k].arm, &mut self.turning[k], s, k, dt);
        }
        self.pose.arm[k] = shown.arm;
        self.pose.girdle[k] = [base[0] + shown.help[0], base[1] + shown.help[1]];
        // What is kept is the arm before it is moved out of the body's way:
        // that turn has a course of its own and must not count twice.
        let step = shown.from(&self.limb[k]);
        self.arm_speed[k] = step.map(|by| by / dt);
        self.limb[k] = shown;
        self.clear(k, soon, dt);
    }

    /// The way an arm of somebody who lies there takes to its next place: a
    /// turn of the upper arm, over that of the straight way, when it is half
    /// way. The straight one, from the ground before them to the face, may go
    /// through the ground, or through themselves.
    fn over(&self, s: &Skeleton, k: usize, goal: &Limb, base: [f32; 2], way: &Way) -> Vec3 {
        let body = &self.joints.all;
        let room = half_an_arm(s);
        let off = self.left_from[k].from(goal);
        let mut pose = self.pose.clone();
        // How deep an arm is in anything.
        let mut deep = |limb: &Limb| {
            pose.arm[k] = limb.arm;
            pose.girdle[k] = [base[0] + limb.help[0], base[1] + limb.help[1]];
            let [shoulder, elbow, wrist] = arm_of(s, &pose, &body[CHEST], k);
            let points = down_an_arm(shoulder, elbow, wrist);
            let points = points.iter().zip(room);
            let deep = points.map(|(p, room)| {
                let own = self.marks.about(s, body, *p, Some(k)).deep;
                own.max(floor(way, *p) - p.y) + room
            });
            deep.fold(f32::MIN, f32::max)
        };
        let least = deep(&self.left_from[k]).max(deep(goal)).max(0.) + 0.012;
        // The whole course of it, in steps large enough to be quick about.
        let mut bad = |round: Vec3| {
            let mut glide = self.arms[k];
            glide.stretch(longer(round));
            let step = (glide.ends() / 24.).max(0.02);
            let (mut was, mut turning) = (self.limb[k].arm, self.turning[k]);
            let mut sum = 0.;
            for i in 1..24 {
                let t = i as f32 * step;
                let mut limb = goal
                    .with(&glide.left_in(&off, t))
                    .round(round * glide.aside(0, t));
                limb.arm.limit(s, k);
                limb.arm.after(&was, &mut turning, s, k, step);
                was = limb.arm;
                sum += (deep(&limb) - least).max(0.);
            }
            sum
        };
        let mut best = (bad(Vec3::ZERO), Vec3::ZERO);
        let inward = body[CHEST].turn.inverse();
        for much in [0.4, 0.8, 1.2, 1.6, 2.0] {
            if best.0 <= 0. {
                break;
            }
            for i in 0..8 {
                let (sin, cos) = (TAU * i as f32 / 8.).sin_cos();
                let round = inward * Vec3::new(sin, 0., cos) * much;
                let bad = bad(round);
                if bad < best.0 {
                    best = (bad, round);
                }
            }
        }
        best.1
    }

    /// Keeps an arm out of the body on its way from one place to the next. As
    /// deep as it will be where it is bound for is deep enough. What would
    /// go through the body goes round it, by the side of that arm and never
    /// back the way it came, and the turn that takes comes and goes like
    /// everything else, without a jolt: an arm gives way before it gets there,
    /// going by where it will be `soon`.
    fn clear(&mut self, k: usize, soon: Option<Limb>, dt: f32) {
        let points = down_an_arm;
        let s = &self.skeleton;
        let room = half_an_arm(s);
        let body = &self.joints.all;
        let about = |p: Vec3| self.marks.about(s, body, p, Some(k));
        let sx = bone::sign(k);
        let at = |j: &[Joint], part: usize| j[bone::of(k, part)].at;
        let bound = &self.meant.all;
        let bound = points(
            at(bound, bone::ARM),
            at(bound, bone::ELBOW),
            at(bound, bone::HAND),
        );
        let bound = bound.map(about);
        let first = self.age <= 1;
        // An arm that lay against the body leaves it bit by bit.
        let fade = if first { 1. } else { 0.16 * dt };
        let allowed: [f32; 5] = std::array::from_fn(|i| {
            (bound[i].deep + room[i])
                .max(self.close[k][i] - fade)
                .max(0.)
        });
        self.close[k] = allowed;
        let place = |pose: &Pose| arm_of(s, pose, &body[CHEST], k);
        let now = place(&self.pose);
        let shoulder = now[0];
        let now = points(shoulder, now[1], now[2]);
        // Which way round each point is going.
        for (i, p) in now.iter().enumerate() {
            let here = about(*p);
            let to = here.round(sx);
            let round = &mut self.round[k][i];
            if first || here.deep + room[i] < -0.02 {
                *round = to;
            } else {
                let goal = bound[i].round(sx);
                let to = to.clamp(round.min(goal), round.max(goal));
                *round += (to - *round).clamp(-7. * dt, 7. * dt);
            }
        }
        let round = self.round[k];
        let free = |mut points: [Vec3; 5], shoulder: Vec3| {
            let mut whole = Quat::IDENTITY;
            for _ in 0..3 {
                let mut worst = (0.002, 0, points[0]);
                for (i, p) in points.iter().enumerate() {
                    let over = about(*p).deep + room[i] - allowed[i];
                    if over > worst.0 {
                        worst = (over, i, *p);
                    }
                }
                let (over, i, p) = worst;
                if over <= 0.002 {
                    break;
                }
                // Out that way until it is free.
                let out = about(p).out(body, sx, round[i]);
                let mut far = over;
                for _ in 0..6 {
                    let still = about(p + out * far).deep + room[i] - allowed[i];
                    if still < 0.001 {
                        break;
                    }
                    far += still;
                }
                // Swing the whole arm about the shoulder until the point is
                // there.
                let from = p - shoulder;
                let q = Quat::from_rotation_arc(from.normalize(), (from + out * far).normalize());
                for p in &mut points {
                    *p = shoulder + q * (*p - shoulder);
                }
                whole = q * whole;
            }
            log(whole)
        };
        let mut need = free(now, shoulder);
        if let Some(limb) = soon {
            let mut pose = self.pose.clone();
            pose.arm[k] = limb.arm;
            let then = place(&pose);
            let then = free(points(then[0], then[1], then[2]), then[0]);
            // The larger one counts, and none of them all at once.
            let [a, b] = [need, then].map(|v| v.length_squared().powi(2) + 1e-9);
            need = (need * a + then * b) / (a + b);
        }
        let turn = if first {
            self.need[k] = need;
            self.clear[k] = Spring::at(need);
            need
        } else {
            // Out quickly, back at leisure.
            let more = need.length() - self.clear[k].x.length();
            self.need[k] += (need - self.need[k]) * (1. - (-dt / 0.035).exp());
            let quick = lerp(3.5, 9., smooth(more * 12. + 0.5));
            self.clear[k].follow(self.need[k], quick, 1., dt)
        };
        let chest = body[CHEST].turn;
        let arm = &mut self.pose.arm[k];
        arm.upper = (chest.inverse() * exp(turn) * chest * arm.upper).normalize();
    }

    pub fn joint(&self, b: usize) -> Joint {
        self.joints.all[b]
    }

    /// How many joints there are, for whoever copies them.
    pub const JOINTS: usize = COUNT;
}

/// How far before the ankles the weight rests: over the middle of the sole,
/// or over the ball as the heel comes `up`.
fn rests(up: f32, toward: f32) -> f32 {
    lerp(0.040, 0.095, up) + 0.035 * toward
}

/// The trunk of somebody who stands like this, the arms `raised` forward by so
/// much: for what has to be known before they move.
pub fn stands(s: &Skeleton, a: &Aim, raised: f32) -> [Joint; bone::CORE] {
    let mut pose = Pose::rest(s);
    let tiptoe = a.tiptoe.clamp(0., 0.9);
    let up = if tiptoe > 0.01 {
        Sole::on_toes(s, tiptoe).ankle
    } else {
        Vec2::ZERO
    };
    let steady = up.x + rests(0.9 * tiptoe, a.toward);
    pose.core[PELVIS] = spin(a.pelvis);
    spine(&mut pose, a.waist, a.chest);
    neck(&mut pose, head_turn(a.neck + a.head));
    for arm in &mut pose.arm {
        arm.upper = Quat::from_rotation_x(-raised);
        arm.elbow += 0.5 * raised;
    }
    for leg in &mut pose.leg {
        leg.ankle += Vec3::new(0., up.y, up.x);
    }
    pose.root = a.shift + Vec3::Y * up.y;
    for _ in 0..3 {
        let now = balance(&pose.joints(s));
        pose.root += Vec3::new(-now.x, 0., steady - now.z);
    }
    pose.trunk(s)
}

const HEAD_BACK: [f32; 2] = [0.95, -0.95];

/// As far as a head turns on its neck.
pub(crate) fn head_turn(v: Vec3) -> Vec3 {
    limit3(v, HEAD_BACK, 1.25, 0.62)
}

/// Shares a bend of the waist and one of the chest among the joints of the
/// back.
pub(crate) fn spine(pose: &mut Pose, waist: Vec3, chest: Vec3) {
    // Nobody bends or turns further than a back can.
    let waist = limit3(waist, [1.15, -0.55], 0.45, 0.55);
    let chest = limit3(chest, [0.75, -0.42], 0.70, 0.45);
    pose.core[bone::LOIN] = spin(waist * Vec3::new(0.56, 0.35, 0.52));
    pose.core[bone::RIBS] =
        spin(waist * Vec3::new(0.44, 0.65, 0.48) + chest * Vec3::new(0.38, 0.45, 0.42));
    pose.core[CHEST] = spin(chest * Vec3::new(0.62, 0.55, 0.58));
}

/// The same for how the head is held against the chest.
pub(crate) fn neck(pose: &mut Pose, local: Vec3) {
    pose.core[bone::NECK] = spin(local * Vec3::new(0.30, 0.20, 0.30));
    pose.core[bone::NAPE] = spin(local * Vec3::new(0.22, 0.28, 0.28));
    pose.core[HEAD] = spin(local * Vec3::new(0.48, 0.52, 0.42));
}

impl Bent {
    /// How the thigh is turned if the pelvis is turned `q`.
    pub fn turn(&self, side: usize, q: Quat) -> Quat {
        let sx = bone::sign(side);
        q * Quat::from_rotation_z(sx * self.thigh.y)
            * Quat::from_rotation_x(-self.thigh.x)
            * Quat::from_rotation_y(sx * self.thigh.z)
    }

    /// The leg of somebody who lies: the hip at `hip`, the pelvis turned `q`.
    fn leg(&self, s: &Skeleton, side: usize, hip: Vec3, q: Quat) -> Leg {
        let thigh = self.turn(side, q);
        let shin = thigh * Quat::from_rotation_x(self.knee);
        let down = |turn: Quat| turn * Vec3::NEG_Y;
        let knee = hip + down(thigh) * s.leg[0];
        Leg {
            ankle: knee + down(shin) * s.leg[1],
            foot: shin * Quat::from_rotation_x(self.foot),
            knee: thigh * Vec3::Z,
            toes: 0.,
        }
    }
}

/// How high the ground is under a place in the figure's own space.
fn floor(way: &Way, p: Vec3) -> f32 {
    let p = way.root + Quat::from_rotation_y(way.facing) * p * way.scale;
    ((way.ground)(p.x, p.z) - way.root.y) / way.scale
}

/// Turns the arm of somebody on the ground at the shoulder until nothing of it
/// is under there. One that comes to pass right under its shoulder would have
/// to leap from one side to the other: it sweeps over the ground instead, and
/// never through the trunk.
fn arm_over_ground(
    s: &Skeleton,
    pose: &mut Pose,
    (chest, hip): (&Joint, Vec3),
    k: usize,
    (much, dt): (f32, f32),
    fold: &mut Option<Fold>,
    floor: &dyn Fn(Vec3) -> f32,
) {
    /// Half as thick as it is at the elbow, over the wrist, at the wrist, at
    /// the bent joints of the fingers and at the tips.
    const THICK: [f32; 7] = [0.040, 0.030, 0.022, 0.008, 0.007, 0.007, 0.005];
    /// The last joint of the thumb, the second one of the first and of the
    /// little finger, and the last one of the middle finger.
    const BENT: [usize; 4] = [2, 4, 13, 8];
    let mut at = [Vec3::ZERO; 7];
    pose.arm_joints(s, k, chest, &mut at, |at, part, p, turn| match part {
        bone::ARM => at[0] = p,
        bone::ELBOW => at[1] = p,
        bone::HAND => at[2] = p,
        part if part == bone::FINGERS + BENT[0] => at[3] = p,
        part if part == bone::FINGERS + BENT[1] => at[4] = p,
        part if part == bone::FINGERS + BENT[2] => at[5] = p,
        part if part == bone::FINGERS + BENT[3] => at[6] = p + turn * s.palm[k].along * 0.018,
        _ => {}
    });
    let [shoulder, elbow, wrist, thumb, first, little, tip] = at;
    let mut points = [
        elbow,
        elbow.lerp(wrist, 0.55),
        wrist,
        thumb,
        first,
        little,
        tip,
    ];
    points = points.map(|p| p - shoulder);
    let under = |p: Vec3, thick: f32| floor(shoulder + p) + thick - shoulder.y - p.y;
    let flat = |v: Vec3, or: Vec3| v.with_y(0.).normalize_or(or);
    let deep: [f32; 7] = std::array::from_fn(|i| under(points[i], THICK[i]));
    let deepest = deep.iter().copied().fold(f32::MIN, f32::max);
    // Where the arm goes down, as the points of it that are lowest tell.
    let lowest = |points: &[Vec3; 7]| {
        let parts = points.iter().zip(deep).map(|(p, deep)| {
            let share = (deep - deepest + 0.08).max(0.);
            *p * share * share
        });
        parts.sum::<Vec3>().normalize_or(Vec3::NEG_Y)
    };
    let low = lowest(&points);
    // Seen from above, from the side where the head is.
    let head = flat(shoulder - hip, Vec3::Z);
    let across = Vec3::Y.cross(head);
    let round = |v: Vec3| v.dot(across).atan2(v.dot(head));
    let mut now = Fold {
        was: points,
        off: 0.,
        speed: 0.,
    };
    if let Some(last) = *fold {
        (now.off, now.speed) = (last.off, last.speed);
        let mut by = round(low) - round(lowest(&last.was));
        by -= TAU * (by / TAU).round();
        let most = 11. * dt;
        if deepest > 0. && by.abs() > most {
            now.off -= by - by.clamp(-most, most);
            // The short way back, but not a long one over the trunk.
            now.off -= TAU * (now.off / TAU).round();
            let end = round(low) + now.off;
            if end.abs() > PI && now.off.abs() > 1.2 {
                now.off -= TAU * now.off.signum();
            }
        }
        swing(&mut now.speed, -now.off, (11., 150.), dt);
        now.off += now.speed * dt;
        if now.off.abs() < 0.005 {
            (now.off, now.speed) = (0., 0.);
        }
    }
    *fold = Some(now);
    let mut whole = Quat::from_rotation_arc(low, Quat::from_rotation_y(now.off) * low);
    points = points.map(|p| whole * p);
    // First all of it is raised on that side, then what is still too low.
    let ahead = Quat::from_rotation_y(now.off) * flat(low, head);
    for _ in 0..2 {
        let raise = |(p, thick): (&Vec3, f32)| {
            let (deep, along) = (under(*p, thick), p.dot(ahead));
            let long = along.hypot(p.y).max(0.05);
            if deep <= 0. || along < -0.5 * long {
                return 0.;
            }
            ((p.y + deep) / long).clamp(-1., 1.).asin() - p.y.atan2(along)
        };
        let by = points.iter().zip(THICK).map(raise).fold(0., f32::max);
        let q = Quat::from_axis_angle(ahead.cross(Vec3::Y), by);
        points = points.map(|p| q * p);
        whole = q * whole;
    }
    for _ in 0..4 {
        let mut worst = (0.001, Vec3::X);
        for (p, thick) in points.iter().zip(THICK) {
            let deep = under(*p, thick);
            if deep > 0. {
                let long = p.length().max(0.05);
                let angle = |y: f32| (y / long).clamp(-1., 1.).asin();
                let by = angle(p.y + deep) - angle(p.y);
                if by > worst.0 {
                    worst = (by, p.cross(Vec3::Y).normalize_or(Vec3::X));
                }
            }
        }
        if worst.0 <= 0.001 {
            break;
        }
        let q = Quat::from_axis_angle(worst.1, worst.0);
        points = points.map(|p| q * p);
        whole = q * whole;
    }
    let whole = part(whole, much);
    let arm = &mut pose.arm[k];
    arm.upper = (chest.turn.inverse() * whole * chest.turn * arm.upper).normalize();
}

/// Turns something that has `by` still to go, at most that fast and
/// quickening or slowing down no more than that. It follows what moves as it
/// can itself.
fn swing(speed: &mut f32, by: f32, (most, quickens): (f32, f32), dt: f32) {
    let more = quickens * dt;
    let as_it_is = by / dt;
    if as_it_is.abs() <= most && (as_it_is - *speed).abs() <= more {
        *speed = as_it_is;
        return;
    }
    // As fast as it can still stop there.
    let fast = (2. * quickens * by.abs())
        .sqrt()
        .min(most)
        .min(as_it_is.abs());
    *speed += (fast * by.signum() - *speed).clamp(-more, more);
}

/// How thick a leg is that lies on its side: from the middle of the knee and
/// of the ankle to the ground.
pub(crate) const KNEE: f32 = 0.056;
/// The same for a shoulder.
pub(crate) const SHOULDER: f32 = 0.058;
pub(crate) const SHOE: f32 = 0.052;

/// Keeps the leg of somebody who lies or gets up on top of the ground: shoe
/// and knee come to lie on it, whatever way the leg takes. `floor` says how
/// high the ground is under a place.
fn over_ground(s: &Skeleton, hip: Vec3, leg: &mut Leg, much: f32, floor: &dyn Fn(Vec3) -> f32) {
    let under = |p: Vec3, thick: f32| floor(p) + thick - p.y;
    // Toes that would dig in are turned up first, with the sole or with the
    // cap of the shoe.
    let ends = [(0., s.tip), (0.055, s.tip - 0.010)];
    let ends = ends.map(|(up, z)| leg.foot * Vec3::new(0., up - ANKLE, z));
    let tip = if ends[0].y < ends[1].y {
        ends[0]
    } else {
        ends[1]
    };
    let deep = under(leg.ankle + tip, 0.004);
    let long = tip.length();
    if deep > 0. {
        let now = (tip.y / long).clamp(-1., 1.).asin();
        let then = ((tip.y + deep) / long).clamp(-1., 1.).asin();
        let across = tip.cross(Vec3::Y).normalize_or(Vec3::X);
        leg.foot = Quat::from_axis_angle(across, (then - now).min(0.7) * much) * leg.foot;
    }
    let mut up = under(leg.ankle, SHOE);
    for (x, z) in [
        (0.03, -s.heel),
        (-0.03, -s.heel),
        (0.04, s.ball),
        (-0.04, s.ball),
        (0., s.tip),
    ] {
        up = up.max(under(leg.ankle + leg.foot * Vec3::new(x, -ANKLE, z), 0.));
    }
    for x in [0.03, -0.03] {
        up = up.max(under(
            leg.ankle + leg.foot * Vec3::new(x, 0.055 - ANKLE, s.tip - 0.010),
            0.,
        ));
    }
    leg.ankle.y += up.max(0.) * much;
    let l = ik::solve(hip, leg.ankle, leg.knee, s.leg);
    let deep = under(l.middle, KNEE);
    if deep > 0. {
        // The knee goes round the line from hip to ankle until it is out. One
        // that is kneeled on hardly does: it is as low as it can be, and
        // would have to go far to the side for very little.
        let axis = (l.end - hip).normalize_or(Vec3::NEG_Y);
        let mid = hip + axis * (l.middle - hip).dot(axis);
        let out = l.middle - mid;
        let wide = out.length();
        let rise = (Vec3::Y - axis * axis.y).normalize_or(Vec3::Z);
        let across = axis.cross(rise);
        let now = out.dot(rise).atan2(out.dot(across).abs());
        let way = if out.dot(across) < 0. {
            -across
        } else {
            across
        };
        let sin = (floor(l.middle) + KNEE - mid.y) / (wide * rise.y).max(1e-4);
        let by = (sin.clamp(-1., 1.).asin() - now).max(0.);
        let easy = smooth((now + 1.45) / 0.45) * smooth(deep / 0.02);
        let (sin, cos) = (now + by * easy * much).sin_cos();
        leg.knee = rise * sin + way * cos;
    }
}

/// An arm as it will be once it holds on somewhere.
pub(crate) struct Carried {
    pub shoulder: Vec3,
    pub elbow: Vec3,
    /// How far the wrist stays from where it was asked to be.
    pub missed: f32,
}

/// How a trunk that stays where it is will hold hand `k` there.
pub(crate) fn carried(
    s: &Skeleton,
    marks: &Marks,
    pose: &Pose,
    trunk: &[Joint; bone::CORE],
    k: usize,
    c: &Contact,
    floor: &dyn Fn(Vec3) -> f32,
) -> Carried {
    let mut pose = pose.clone();
    let chest = trunk[CHEST];
    let mut all = Joints {
        all: [trunk[0]; COUNT],
    };
    all.all[..bone::CORE].copy_from_slice(trunk);
    let base = pose.girdle[k];
    let r = c.reach(s, k, &all, chest.turn, &pose.digits[k]);
    let inside = |p: Vec3| (marks.depth(s, trunk, p) + 0.045).max(0.);
    let mut pull = 0.;
    let mut out = Carried {
        shoulder: Vec3::ZERO,
        elbow: Vec3::ZERO,
        missed: 0.,
    };
    for _ in 0..3 {
        let shoulder = pose.shoulder(s, &chest, k).2;
        let give = asks(s, k, r.wrist.distance(shoulder));
        let (arm, _) = ik::arm(s, k, &chest, shoulder, &r, None, 0.016, &inside);
        pull = (pull + 0.7 * give).clamp(-0.42, 0.45);
        let elbow = shoulder + chest.turn * arm.upper * s.arm[k].upper * s.arm[k].lengths[0];
        let l = ik::solve(shoulder, r.wrist, elbow - shoulder, s.arm[k].lengths);
        out = Carried {
            shoulder,
            elbow,
            missed: l.end.distance(r.wrist),
        };
        let there = girdle_of(s, k, arm.upper, base, pull);
        pose.girdle[k] = shoulder_over(s, &mut pose, &chest, k, there, floor);
    }
    out
}

/// A shoulder that would lie deeper than the ground is brought forward, or
/// back, until it lies on it.
fn shoulder_over(
    s: &Skeleton,
    pose: &mut Pose,
    chest: &Joint,
    k: usize,
    to: [f32; 2],
    floor: &dyn Fn(Vec3) -> f32,
) -> [f32; 2] {
    let was = pose.girdle[k];
    let mut deep = |fore: f32| {
        pose.girdle[k] = [to[0], fore];
        let p = pose.shoulder(s, chest, k).2;
        floor(p) + SHOULDER - p.y
    };
    let mut from = (to[1], deep(to[1]));
    let mut found = to[1];
    if from.1 > 0. {
        let way = if deep(to[1] + 0.05) < from.1 {
            0.08
        } else {
            -0.08
        };
        for _ in 0..12 {
            let fore = (from.0 + way).clamp(-0.45, 0.62);
            let next = (fore, deep(fore));
            if next.1 <= 0. {
                found = lerp(from.0, next.0, from.1 / (from.1 - next.1));
                break;
            }
            // As high as it goes.
            if next.1 >= from.1 {
                break;
            }
            found = fore;
            from = next;
        }
    }
    pose.girdle[k] = was;
    [to[0], found]
}

/// How much a hand so far from its shoulder draws that along, or pushes it
/// back.
fn asks(s: &Skeleton, k: usize, far: f32) -> f32 {
    let near = ik::span(s.arm[k].lengths, 2.20);
    let long = ik::span(s.arm[k].lengths, 0.55);
    ((far - long).max(0.) - (near - far).max(0.)) / 0.14
}

/// The collar bone follows a lifted or a reaching arm.
fn girdle_of(s: &Skeleton, k: usize, upper: Quat, base: [f32; 2], pull: f32) -> [f32; 2] {
    let u = upper * s.arm[k].upper;
    let up = (u.y + 1.) * 0.5;
    let high = 0.48 * smooth((up - 0.05) / 0.95);
    let fore = 0.24 * (u.z * 0.8 - u.x * bone::sign(k) * 0.45).clamp(-0.6, 1.) * smooth(up * 5.);
    let fore = if pull < 0. {
        fore * (1. + pull / 0.2).max(0.)
    } else {
        fore
    };
    [base[0] + high, (base[1] + fore + pull).clamp(-0.45, 0.62)]
}

/// What the back makes up between hips that lag and a chest that is there.
fn facing_rest(lag: f32, hips: f32) -> f32 {
    (0.25 * lag - hips).clamp(-0.7, 0.7)
}

fn limit3(v: Vec3, [fore, back]: [f32; 2], turn: f32, side: f32) -> Vec3 {
    Vec3::new(
        ik::soften(v.x, if v.x > 0. { fore } else { -back }),
        ik::soften(v.y, turn),
        ik::soften(v.z, side),
    )
}

/// How far a heel may come up, radians, when the hip is this far past the foot
/// or off to its side: it stays down until the body is well past it.
fn most_raise(past: f32, off: f32) -> f32 {
    1.36 * smooth((past.max(off - 0.14) - 0.02) / 0.13)
}

/// Bends a leg from the hip to a foot that is down or in the air. Raises the
/// heel as far as the knee or the ankle asks. Gives the leg and the pitch of
/// its sole, toes up positive.
pub fn plant(s: &Skeleton, hip: Vec3, step: &Step, knee: Vec3, tiptoe: f32) -> (Leg, f32) {
    match step {
        Step::Up {
            ankle,
            turn,
            pitch,
            toes,
        } => {
            let (_, _, end) = crate::pose::bend_leg(s, hip, *ankle, knee);
            (
                Leg {
                    ankle: end,
                    foot: *turn,
                    knee,
                    toes: *toes,
                },
                *pitch,
            )
        }
        Step::Down {
            ankle,
            ground,
            toes_up,
            knee: least,
        } => {
            let hold = |sole: &Sole| {
                (
                    *ankle + *ground * Vec3::new(0., sole.ankle.y, sole.ankle.x),
                    *ground * Quat::from_rotation_x(-sole.pitch),
                )
            };
            let heel = Sole::on_heel(s, *toes_up);
            let longest = ik::span(s.leg, *least);
            let start = hold(&heel);
            // How far the shin leans over the foot at a heel raised by `h`.
            let flex = |h: f32| {
                let sole = Sole::on_toes(s, h);
                let (at, foot) = hold(&sole);
                let l = ik::solve(hip, at, knee, s.leg);
                let shin = foot.inverse() * (l.middle - l.end).normalize_or(Vec3::Y);
                shin.z.atan2(shin.y)
            };
            let far = |h: f32| hip.distance(hold(&Sole::on_toes(s, h)).0);
            let least_raise = |short: &dyn Fn(f32) -> bool| {
                let (mut lo, mut hi) = (0., 1.36);
                for _ in 0..18 {
                    let mid = 0.5 * (lo + hi);
                    if short(mid) { lo = mid } else { hi = mid }
                }
                0.5 * (lo + hi)
            };
            let mut raise = tiptoe;
            let over = hip - *ankle;
            let past = over.dot(*ground * Vec3::Z);
            let off = over.dot(*ground * Vec3::X).abs();
            let allowed = most_raise(past, off);
            if allowed > 0. && hip.distance(start.0) > longest {
                raise = raise.max(least_raise(&|h| far(h) > longest).min(allowed));
            }
            // A squat takes the heel up with it when the ankle gives no more,
            // and so does a steep rise, little by little.
            let bent = |h: f32| flex(h) > 0.60;
            let over = smooth((flex(raise) - 0.60) / 0.12);
            if over > 0. {
                raise = raise.max(lerp(raise, least_raise(&bent), over));
            }
            let sole = if raise > 1e-3 {
                let mut up = Sole::on_toes(s, raise);
                // Still coming down on the heel: let the two pass smoothly.
                up.pitch += heel.pitch * (1. - smooth(raise / 0.2));
                up
            } else {
                heel
            };
            let (at, foot) = hold(&sole);
            let (_, _, end) = crate::pose::bend_leg(s, hip, at, knee);
            (
                Leg {
                    ankle: end,
                    foot,
                    knee,
                    toes: sole.toes,
                },
                sole.pitch,
            )
        }
    }
}
