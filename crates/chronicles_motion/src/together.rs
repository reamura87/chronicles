//! What two people do with each other: a hand is given, arms are put round
//! somebody, two walk hand in hand, one carries the other.
//!
//! Both bodies move by themselves and see the other one as it was a frame
//! ago. What they have in common, the deed, its clock and a seed, is the same
//! for both, so each knows what the other is doing. How two builds fit each
//! other is worked out once before they begin: how near they stand, how far
//! each bends and where the heads go, so that nobody has to be moved through
//! somebody else while it lasts.
use crate::{
    act::Moment,
    actor::{self, Shake},
    ail::Place,
    aim::{Aim, Pace},
    bone::{self, CHEST, CORE, HEAD, LOIN, PELVIS, RIBS},
    gait::Gait,
    hand::{Contact, Hang, Hold, OPEN, Touch},
    marks::{Marks, Spot},
    math::{lerp, reach, smooth, swell, unit},
    pose::{Digits, Joint, Joints},
    rig::Skeleton,
};
use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod along;
mod carry;
mod court;
mod kiss;
mod stab;
pub use along::Escort;
pub use court::{Gift, gift, round};
pub use kiss::{Face, face};
pub use stab::{ARMED, BLADE, Thrust, knife, wound};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Deed {
    Handshake,
    /// The younger one takes the elder's hand and bows the forehead to it.
    Salim,
    Hug,
    KissCheek,
    KissBrow,
    KissLips,
    HandInHand,
    /// In the arms, before the chest.
    Carry,
    /// With a knife. Nothing two have agreed on.
    Stab,
    HighFive,
    Pinky,
    /// A flower is held out, taken and smelled.
    Flower,
    /// Both hands held, eye to eye.
    Avow,
    /// On one knee, with a ring.
    Ring,
    Vows,
    Dance,
    Foreheads,
}

impl Deed {
    pub const ALL: [Deed; 17] = [
        Deed::Handshake,
        Deed::Salim,
        Deed::Hug,
        Deed::KissCheek,
        Deed::KissBrow,
        Deed::KissLips,
        Deed::HandInHand,
        Deed::Carry,
        Deed::Stab,
        Deed::HighFive,
        Deed::Pinky,
        Deed::Flower,
        Deed::Avow,
        Deed::Ring,
        Deed::Vows,
        Deed::Dance,
        Deed::Foreheads,
    ];

    pub fn kiss(self) -> bool {
        matches!(self, Deed::KissCheek | Deed::KissBrow | Deed::KissLips)
    }

    /// Whether it goes on until one of them wants it to end, and wherever
    /// the one who leads goes.
    pub fn lasts(self) -> bool {
        matches!(self, Deed::HandInHand | Deed::Carry)
    }

    /// It begins when they have this much further to go to each other,
    /// metres.
    pub fn begins(self) -> f32 {
        match self {
            Deed::Hug => 0.42,
            Deed::KissCheek | Deed::KissBrow | Deed::KissLips | Deed::Foreheads => 0.30,
            Deed::Dance => 0.25,
            Deed::HandInHand => 0.35,
            Deed::Stab => 0.45,
            _ => 0.10,
        }
    }
}

/// What is the same for both while it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Common {
    pub deed: Deed,
    pub seed: u64,
    /// Seconds since they were near enough to begin.
    pub age: f32,
    /// Seconds since one of them wanted to let go.
    pub leave: Option<f32>,
    /// 0 is a courtesy, 1 the dearest there is.
    pub warmth: f32,
    /// How much one of them needs to be held.
    pub comfort: f32,
    /// Set to a new number to do the same thing again.
    pub turn: u32,
    /// The hand by which the one who began it leads the other: 0 the right,
    /// and the seconds since the two changed hands.
    pub hand: usize,
    pub changed: f32,
    /// The one who is carried is not conscious.
    pub limp: bool,
    /// True when the target actively resists/struggles against unwelcome contact.
    pub resisted: bool,
    /// Where a blade goes.
    pub place: Option<Place>,
}

/// Somebody as the other one finds them, in the world.
#[derive(Clone, Debug)]
pub struct Partner {
    pub skeleton: Skeleton,
    pub marks: Marks,
    pub joints: Joints,
    pub root: Vec3,
    pub facing: f32,
    pub scale: f32,
    pub gait: Gait,
}

impl Partner {
    /// The way they stand when they do nothing.
    fn stands(&self) -> Aim {
        Aim::carried(self.skeleton.weight.max(0.), self.skeleton.old)
    }
}

/// One of the two and what they do.
pub struct With<'a> {
    pub common: Common,
    /// 0 began it, or is the younger one; 1 is the other.
    pub part: usize,
    pub other: &'a Partner,
    pub plan: &'a Plan,
}

/// The one who moves.
pub struct Me<'a> {
    pub skeleton: &'a Skeleton,
    pub marks: &'a Marks,
    /// As it was shown last.
    pub joints: &'a Joints,
    pub root: Vec3,
    pub facing: f32,
    pub scale: f32,
    pub gait: Gait,
    pub own: u64,
    pub clock: f64,
}

/// The posture that brings two builds together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fit {
    /// The trunk forward and to the figure's right, in all.
    pub bend: f32,
    pub lean: f32,
    pub neck: Vec3,
    /// Knees given, metres, and the heels raised, radians.
    pub sink: f32,
    pub tiptoe: f32,
    /// Which arms go over the other one's shoulders.
    pub over: [bool; 2],
    /// Where each palm lies on the other's back, at rest: from the middle
    /// toward the side it comes from, and how high.
    pub palms: [[f32; 2]; 2],
}

/// How two people stand for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plan {
    /// Metres between them when they are nearest, and how far each stands to
    /// the own left of the other.
    pub apart: f32,
    pub aside: f32,
    /// Where they come together and which way that place looks, in the model
    /// space of the one who began.
    pub meet: [Vec3; 2],
    pub fits: [Fit; 2],
    /// How they stay together for a while afterwards, or how they get into
    /// it before.
    pub after: [Fit; 2],
    pub cradle: carry::Cradle,
}

impl Plan {
    /// How far each of them is turned to the left of facing the other.
    pub fn turned(&self, c: &Common) -> [f32; 2] {
        match c.deed {
            Deed::Carry => [0., -FRAC_PI_2],
            Deed::Stab => stab::turned(c),
            Deed::Dance => court::turned(c),
            _ => [0.; 2],
        }
    }
}

impl Common {
    fn u(&self, key: u64) -> f32 {
        unit(self.seed, 40 + key)
    }

    /// When they let go of their own accord.
    pub fn holds(&self) -> f32 {
        if self.resisted {
            return match self.deed {
                Deed::Hug => 1.65,
                Deed::Handshake | Deed::Salim => 1.35,
                Deed::KissCheek | Deed::KissBrow | Deed::KissLips => 1.35,
                Deed::HandInHand => 1.45,
                Deed::Carry => f32::INFINITY,
                Deed::Stab => Thrust::of(self).free,
                _ => 1.2,
            };
        }
        let (w, u) = (self.warmth, self.u(0));
        match self.deed {
            Deed::Handshake => 2.1 + 0.9 * w + 0.3 * u,
            Deed::Salim => 3.35 + 0.4 * u,
            Deed::Hug => 2.4 + 2.6 * w + 0.8 * u + 5. * self.comfort,
            Deed::KissCheek | Deed::KissBrow | Deed::KissLips | Deed::Foreheads => {
                kiss::Beats::of(self).end()
            }
            Deed::Stab => Thrust::of(self).free,
            Deed::HandInHand | Deed::Carry => f32::INFINITY,
            _ => court::holds(self),
        }
    }

    /// Seconds since they began to let go, below zero before that.
    pub fn parting(&self) -> f32 {
        let own = self.age - self.holds();
        self.leave.map_or(own, |l| l.max(own))
    }

    /// How far apart they are now: metres, and each to the own left.
    pub fn stance(&self, plan: &Plan) -> [f32; 2] {
        let out = self.parting();
        if self.resisted && !matches!(self.deed, Deed::Carry | Deed::Stab) {
            let shove = smooth(out / 0.45);
            return [
                lerp(plan.apart, plan.apart + 0.55, shove),
                lerp(plan.aside, 0., shove),
            ];
        }
        match self.deed {
            Deed::Hug
            | Deed::KissCheek
            | Deed::KissBrow
            | Deed::KissLips
            | Deed::Foreheads => {
                // The arms have to come off a back first.
                let (wait, far) = if self.deed == Deed::Hug {
                    (0.40, 0.30)
                } else {
                    (0.15, 0.17)
                };
                let back = smooth((out - wait) / 0.95);
                [
                    lerp(plan.apart, plan.apart + far, back),
                    lerp(plan.aside, 0., back),
                ]
            }
            // They reel from the blade, and the other stands off.
            Deed::Stab => {
                let back = smooth((out + 0.05) / 0.95);
                [plan.apart + 0.42 * back, lerp(plan.aside, 0., back)]
            }
            _ => [plan.apart, plan.aside],
        }
    }
}

/// The other body as this one sees it, in its own model space.
pub struct Seen<'a> {
    pub who: &'a Partner,
    at: Vec3,
    turn: Quat,
    size: f32,
}

impl<'a> Seen<'a> {
    pub fn new(who: &'a Partner, root: Vec3, facing: f32, scale: f32) -> Self {
        let back = Quat::from_rotation_y(-facing);
        Self {
            who,
            at: back * (who.root - root) / scale,
            turn: back * Quat::from_rotation_y(who.facing),
            size: who.scale / scale,
        }
    }

    /// A place in the other's model space.
    fn place(&self, p: Vec3) -> Vec3 {
        self.at + self.turn * (p * self.size)
    }

    /// A hand of this one laid on a place on the other. `along` is in the
    /// rest space of the bone that place is on, as it is for one's own body.
    fn on(&self, spot: Spot, along: Vec3, with: Touch) -> Contact {
        let (at, out) = spot.now(&self.who.skeleton, &self.who.joints);
        let bone = self.who.joints.all[spot.bone].turn;
        let spot = Spot {
            bone: OPEN,
            at: self.place(at),
            out: self.turn * out,
        };
        Contact::new(spot, self.turn * (bone * along), with)
    }

    /// Toward the other, and to the own left of that way.
    fn line(&self) -> (Vec3, Vec3) {
        let f = self.at.with_y(0.).normalize_or(Vec3::Z);
        (f, Vec3::Y.cross(f))
    }

    /// Half way between where this one and the other would hold something.
    fn middle(&self, own: Vec3) -> Vec3 {
        0.5 * (own + self.place(own))
    }

    /// How deep a point is in the other's trunk, neck, shoulders or head.
    pub fn depth(&self, p: Vec3) -> f32 {
        let q = self.turn.inverse() * (p - self.at) / self.size;
        let j = &self.who.joints.all;
        let mut deep = self.who.marks.depth(&self.who.skeleton, j, q);
        let mut limb = |a: Vec3, b: Vec3, r: f32| {
            let long = b - a;
            let t = ((q - a).dot(long) / long.length_squared().max(1e-6)).clamp(0., 1.);
            deep = deep.max(r - q.distance(a + long * t));
        };
        let head = &j[HEAD];
        limb(j[bone::NECK].at, head.at, 0.055);
        limb(
            head.at + head.turn * Vec3::Y * 0.05,
            head.at + head.turn * Vec3::Y * 0.10,
            0.092,
        );
        for k in 0..2 {
            let shoulder = j[bone::of(k, bone::ARM)].at;
            limb(j[bone::NECK].at, shoulder, 0.046);
            limb(shoulder, j[bone::of(k, bone::ELBOW)].at, 0.044);
        }
        deep * self.size
    }
}

/// The part of the trunk a height at rest belongs to.
fn part_at(s: &Skeleton, y: f32) -> usize {
    [CHEST, RIBS, LOIN]
        .into_iter()
        .find(|b| y >= s.bind[*b].y)
        .unwrap_or(PELVIS)
}

/// How far apart two stand upright when the first of their fronts touch.
fn touching(a: &Partner, b: &Partner) -> f32 {
    let front = |p: &Partner, y: f32| p.marks.slice(y / p.scale)[0] * p.scale;
    (0..12).fold(0_f32, |far, i| {
        let y = 0.95 + 0.04 * i as f32;
        far.max(front(a, y) + front(b, y))
    })
}

/// A place on somebody's back, `x` to their left.
fn back(who: &Partner, x: f32, y: f32) -> Spot {
    // A waist is narrower than the chest above it.
    let side = 0.90 * who.marks.slice(y)[2];
    let x = x.clamp(-side, side);
    let (z, fall) = who.marks.rear(x, y);
    Spot {
        bone: part_at(&who.skeleton, y),
        at: Vec3::new(x, y, z),
        // It falls away toward the sides.
        out: Vec3::new(x.signum() * fall, 0., -1.).normalize(),
    }
}

/// Somebody in a posture, in the space both share while it is worked out.
struct Shape<'a> {
    who: &'a Partner,
    trunk: [Joint; CORE],
    at: Vec3,
    turn: Quat,
}

impl<'a> Shape<'a> {
    fn new(who: &'a Partner, fit: &Fit, at: Vec3, yaw: f32) -> Self {
        let mut a = who.stands();
        fit.hold(&mut a);
        Self {
            who,
            trunk: actor::stands(&who.skeleton, &a, 1.15),
            at,
            turn: Quat::from_rotation_y(yaw),
        }
    }

    fn out(&self, bone: usize, p: Vec3) -> Vec3 {
        let p = self.trunk[bone].place(self.who.skeleton.bind[bone], p);
        self.at + self.turn * (p * self.who.scale)
    }

    /// The way something on a bone faces.
    fn way(&self, bone: usize, out: Vec3) -> Vec3 {
        self.turn * (self.trunk[bone].turn * out)
    }

    fn depth(&self, p: Vec3) -> f32 {
        let q = self.turn.inverse() * (p - self.at) / self.who.scale;
        self.who.marks.depth(&self.who.skeleton, &self.trunk, q) * self.who.scale
    }

    /// Middle of the head, and how deep a point is in it.
    fn head(&self) -> Vec3 {
        let brow = self.who.marks.brow.at.y;
        self.out(HEAD, Vec3::new(0., brow - 0.030, 0.004))
    }

    fn in_head(&self, p: Vec3) -> f32 {
        let size = Vec3::new(0.082, 0.120, 0.106) * self.who.scale;
        let q = (self.turn * self.trunk[HEAD].turn).inverse() * (p - self.head());
        let r = (q / size).length();
        (1. - r) * size.x
    }

    /// The front of the trunk, on both sides of the middle.
    fn front(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..12).flat_map(move |i| {
            let y = 0.92 + 0.043 * i as f32;
            let z = self.who.marks.slice(y)[0];
            [-0.07, 0., 0.07].map(move |x: f32| {
                self.out(
                    part_at(&self.who.skeleton, y),
                    Vec3::new(x, y, z - 2.0 * x * x),
                )
            })
        })
    }

    /// Points round the head at the height of ears, nose and jaw.
    fn round(&self) -> impl Iterator<Item = Vec3> + '_ {
        let mid = self.who.marks.brow.at.y - 0.030;
        (0..24).map(move |i| {
            let a = TAU * (i % 8) as f32 / 8.;
            let (y, size) = [(0.05, 0.92), (-0.02, 1.), (-0.085, 0.72)][i / 8];
            let p = Vec3::new(
                0.082 * a.sin() * size,
                mid + y,
                0.004 + 0.106 * a.cos() * size,
            );
            self.out(HEAD, p)
        })
    }
}

/// How an arm lies round somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lies {
    /// Over the shoulder and down the back.
    Over,
    /// Round the shoulders of a smaller one.
    Round,
    /// Under the arm and round the ribs.
    Under,
}

impl Lies {
    /// The way the fingers point on the other's back, the arm coming from
    /// the side of `x`.
    fn along(self, x: f32) -> Vec3 {
        match self {
            Self::Over => Vec3::new(-0.60 * x, -0.80, 0.),
            Self::Round => Vec3::new(-0.96 * x, -0.27, 0.),
            Self::Under => Vec3::new(-0.96 * x, 0.26, 0.),
        }
    }

    /// Where the elbow of the arm on the side of `x` would be.
    fn elbow(self, x: f32) -> Vec3 {
        match self {
            Self::Over => Vec3::new(0.40 * x, 0.45, 0.80),
            Self::Round => Vec3::new(0.80 * x, -0.10, 0.55),
            Self::Under => Vec3::new(0.92 * x, -0.36, 0.10),
        }
    }
}

impl Shape<'_> {
    /// How far round the other's back this one's palm goes: the upper arm
    /// lies against their side or shoulder, and from there it is as far as
    /// the forearm is long.
    fn embrace(&self, other: &Shape, k: usize, lies: Lies, first: bool) -> [f32; 2] {
        let (s, o) = (&self.who.skeleton, &other.who.skeleton);
        // My right is the other's left.
        let far = -bone::sign(k);
        let shoulder = o.at(1 - k, bone::ARM);
        let y = match (lies, first) {
            (Lies::Over, true) => 1.235,
            (Lies::Over, false) => 1.310,
            (Lies::Round, true) => 1.310,
            (Lies::Round, false) => 1.215,
            // As high as the arm goes level from the own ribs.
            (_, first) => {
                let level = (1.15 * self.who.scale / other.who.scale).clamp(1.085, 1.185);
                level + if first { 0.042 } else { -0.042 }
            }
        };
        let (bone, by) = match lies {
            Lies::Over => (CHEST, shoulder + Vec3::new(-0.045 * far, 0.075, -0.010)),
            Lies::Round => (CHEST, shoulder + Vec3::new(0.085 * far, -0.060, -0.020)),
            Lies::Under => {
                let side = other.who.marks.slice(y)[2] + 0.045;
                (part_at(o, y), Vec3::new(side * far, y, -0.010))
            }
        };
        let by = other.out(bone, by);
        let own = self.out(CHEST, s.at(k, bone::ARM) + Vec3::new(0., 0.02, 0.03));
        let [upper, fore] = s.arm[k].lengths.map(|l| l * self.who.scale);
        let elbow = own + (by - own).normalize_or(Vec3::Z) * upper;
        let near = |x: f32, y: f32| {
            let spot = back(other.who, far * x, y);
            let wrist = spot.at - lies.along(far) * 0.072 + spot.out * 0.021;
            (elbow.distance(other.out(spot.bone, wrist)) - fore).abs()
        };
        // An arm that comes over a shoulder stays by it: farther round, the
        // elbow would stand off the back.
        let wide = other.who.marks.slice(y)[2];
        let steps = if lies == Lies::Over {
            10
        } else {
            (4.5 + 92. * wide) as u32
        };
        // Round somebody thin an arm is too long: it goes up across the back.
        let ups = if lies == Lies::Under { 4 } else { 0 };
        let mut best = (f32::MAX, [0., y]);
        for up in 0..=ups {
            let up = 0.03 * up as f32;
            for i in 0..=steps {
                let at = [0.045 - 0.010 * i as f32, y + up];
                let cost = near(at[0], at[1]) + 0.30 * up;
                if cost < best.0 {
                    best = (cost, at);
                }
            }
        }
        best.1
    }
}

impl Fit {
    /// How the arm `k` lies, for shoulders this much higher than the other's.
    fn lies(&self, k: usize, up: f32) -> Lies {
        match self.over {
            [true, true] if up > 0.05 => Lies::Round,
            over if over[k] => Lies::Over,
            _ => Lies::Under,
        }
    }

    /// Puts the posture into an aim. The head goes with the body.
    pub fn hold(&self, a: &mut Aim) {
        a.bend(self.bend).lean(self.lean);
        a.neck += 0.55 * self.neck;
        a.head += 0.45 * self.neck;
        a.look = 0.;
        a.toward += 0.3;
        a.shift.y -= self.sink;
        a.tiptoe = self.tiptoe;
    }

    fn from(v: &[f32], over: [bool; 2]) -> Self {
        Self {
            bend: v[0],
            lean: v[1],
            neck: Vec3::new(v[2], v[3], v[4]),
            sink: v[5].max(0.),
            tiptoe: (-9. * v[5]).max(0.),
            over,
            palms: [[0.; 2]; 2],
        }
    }
}

/// Looks for the least of `cost` from `at`, one number after the other.
fn settle<const N: usize>(
    mut at: [f32; N],
    mut step: [f32; N],
    cost: impl Fn(&[f32; N]) -> f32,
) -> ([f32; N], f32) {
    let mut best = cost(&at);
    for _ in 0..26 {
        for i in 0..N {
            for by in [step[i], -step[i]] {
                let mut next = at;
                next[i] += by;
                let c = cost(&next);
                if c < best {
                    (at, best) = (next, c);
                    step[i] *= 1.5;
                    break;
                }
            }
            step[i] *= 0.72;
        }
    }
    (at, best)
}

fn square(x: f32) -> f32 {
    x * x
}

impl Plan {
    /// Finds how these two do it.
    pub fn new(c: &Common, a: &Partner, b: &Partner) -> Self {
        let mean = 0.5 * (a.scale + b.scale);
        match c.deed {
            Deed::Handshake => Self {
                apart: 0.80 * mean,
                ..Self::default()
            },
            Deed::Salim => Self::salim(a, b),
            Deed::Hug => Self::hug(c, a, b),
            Deed::KissCheek | Deed::KissBrow | Deed::KissLips | Deed::Foreheads => {
                kiss::plan(c, a, b)
            }
            Deed::HandInHand => along::plan(c, a, b),
            Deed::Carry => carry::plan(c, a, b),
            Deed::Stab => stab::plan(c, a, b),
            _ => court::plan(c, a, b),
        }
    }

    /// The younger one bows until the brow comes to the hand that is held
    /// out to them.
    fn salim(a: &Partner, b: &Partner) -> Self {
        let brow = |bend: f32| {
            let mut aim = a.stands();
            bent_over(&mut aim, bend, 1.);
            let head = &actor::stands(&a.skeleton, &aim, 0.9)[HEAD];
            [
                head.place(a.skeleton.bind[HEAD], a.marks.brow.at),
                head.turn * a.marks.brow.out,
            ]
        };
        let want = 1.16 * b.scale / a.scale;
        let (mut low, mut high) = (0.45, 1.10);
        for _ in 0..12 {
            let mid = 0.5 * (low + high);
            if brow(mid)[0].y > want {
                low = mid
            } else {
                high = mid
            }
        }
        let bend = 0.5 * (low + high);
        let meet = brow(bend);
        Self {
            apart: (meet[0].z * a.scale + 0.42 * b.scale).clamp(0.60, 0.98),
            aside: 0.,
            meet,
            fits: [
                Fit {
                    bend,
                    ..Fit::default()
                },
                Fit::default(),
            ],
            ..Self::default()
        }
    }

    fn hug(c: &Common, a: &Partner, b: &Partner) -> Self {
        let mean = 0.5 * (a.scale + b.scale);
        let shoulder = |p: &Partner| p.skeleton.at(0, bone::ARM).y * p.scale;
        let above = shoulder(a) - shoulder(b);
        // The arm that goes over, and the head that goes to the other side.
        let high = usize::from(c.u(3) < 0.10);
        let go = -bone::sign(high);
        // Of two who are dear to each other one often takes the neck and the
        // other the waist.
        let round = c.warmth > 0.75 && c.u(4) < 0.45 && above.abs() < 0.13;
        let over = |up: f32, first: bool| {
            if round {
                [first; 2]
            } else if up.abs() > 0.085 {
                [up > 0.; 2]
            } else {
                std::array::from_fn(|k| k == high)
            }
        };
        let shorter = above < -0.02 || above.abs() <= 0.02 && c.u(5) < 0.5;
        let overs = [over(above, shorter), over(-above, !shorter)];
        let press = lerp(-0.004, 0.012, c.warmth);
        let near = lerp(0.030, -0.004, smooth(c.warmth * 1.4));
        // How each would like to stand: friends bend to each other, those
        // who are dear stand close. The smaller one lays the head on the
        // taller one, who bows to it.
        let like = |up: f32| {
            let tall = smooth((up - 0.05) / 0.12);
            let small = smooth((-up - 0.05) / 0.12);
            [
                lerp(0.15, 0.05, c.warmth) + 0.05 * tall,
                -0.05 * go,
                0.10 + 0.22 * tall - 0.10 * small,
                (0.10 - 0.62 * small) * go,
                // The taller one leans the cheek against the other's hair.
                lerp(-0.14 * (1. - 0.5 * small), 0.16, tall) * go,
                0.012 * tall - 0.022 * small,
            ]
        };
        let likes = [like(above), like(-above)];
        let first: [f32; 14] = std::array::from_fn(|i| match i {
            0 => (touching(a, b) + 0.02).max(0.265 * mean),
            1 => 0.090,
            2..=7 => likes[0][i - 2],
            _ => likes[1][i - 8],
        });
        let step = std::array::from_fn(|i| match i {
            0 | 1 => 0.02,
            7 | 13 => 0.01,
            _ => 0.06,
        });
        let cost = |v: &[f32; 14]| {
            let fits = [
                Fit::from(&v[2..8], overs[0]),
                Fit::from(&v[8..14], overs[1]),
            ];
            let off = 0.5 * v[1] * go;
            let one = Shape::new(a, &fits[0], Vec3::new(off, 0., 0.), 0.);
            let two = Shape::new(b, &fits[1], Vec3::new(-off, 0., v[0]), PI);
            let deep = one.front().map(|p| two.depth(p));
            let deep = deep.chain(two.front().map(|p| one.depth(p)));
            let deep = deep.fold(f32::MIN, f32::max);
            let mut sum = square((deep - press) / 0.006);
            // Neither head goes into the other or into a shoulder.
            let mut heads = f32::MIN;
            for (x, y) in [(&one, &two), (&two, &one)] {
                for p in x.round() {
                    heads = heads.max(y.in_head(p));
                    sum += square((y.depth(p) - 0.004).max(0.) / 0.006);
                }
            }
            sum += square((heads + near).max(0.) / 0.005) + square((heads + near).min(0.) / 0.04);
            for (v, like) in [(&v[2..8], &likes[0]), (&v[8..14], &likes[1])] {
                for (i, (v, like)) in v.iter().zip(like).enumerate() {
                    let loose = [0.16, 0.10, 0.20, 0.35, 0.14, 0.02][i];
                    sum += square((v - like) / loose);
                }
            }
            // However thin they are, the feet and the arms need some room:
            // they bend to each other instead.
            sum += square((0.265 * mean - v[0]).max(0.) / 0.006);
            // Then the feet of one fit between and beside those of the other.
            sum + square((v[1] - 0.092) / 0.02)
        };
        let (v, _) = settle(first, step, cost);
        let mut fits = [
            Fit::from(&v[2..8], overs[0]),
            Fit::from(&v[8..14], overs[1]),
        ];
        let off = 0.5 * v[1] * go;
        let one = Shape::new(a, &fits[0], Vec3::new(off, 0., 0.), 0.);
        let two = Shape::new(b, &fits[1], Vec3::new(-off, 0., v[0]), PI);
        for (fit, (me, who)) in fits.iter_mut().zip([(&one, &two), (&two, &one)]) {
            let up = shoulder(me.who) - shoulder(who.who);
            for k in 0..2 {
                let first = k == high || fit.over[0] == fit.over[1] && k == 0;
                fit.palms[k] = me.embrace(who, k, fit.lies(k, up), first);
            }
        }
        Self {
            apart: v[0],
            aside: off,
            fits,
            ..Self::default()
        }
    }
}

/// Puts one of the two into it. `a` comes in as they would stand anyway, and
/// `near` is how far this one has gone to meet the other besides what was
/// planned.
pub fn play(
    w: &With,
    me: &Me,
    seen: &Seen,
    a: &mut Aim,
    sh: &mut Shake,
    near: &mut Vec3,
    dt: f32,
) -> Moment {
    match w.common.deed {
        Deed::Handshake => handshake(w, me, seen, a),
        Deed::Salim => salim(w, me, seen, a),
        Deed::Hug => hug(w, me, seen, a, sh),
        Deed::KissCheek | Deed::KissBrow | Deed::KissLips | Deed::Foreheads => {
            kiss::play(w, me, seen, (a, sh), near, dt)
        }
        Deed::HandInHand => along::play(w, me, seen, a),
        Deed::Carry => carry::play(w, me, seen, a),
        Deed::Stab => stab::play(w, me, seen, a, sh),
        _ => court::play(w, me, seen, a, sh),
    }
}

/// Two right hands in each other: where, which way the fingers point and
/// which way this one's palm looks. Both work it out alike.
fn clasped(seen: &Seen, at: Vec3) -> (Vec3, Vec3, Vec3) {
    let (f, l) = seen.line();
    let (sn, cs) = 0.24_f32.sin_cos();
    let (down, flat) = 0.36_f32.sin_cos();
    let along = (f * cs + l * sn) * flat - Vec3::Y * down;
    (seen.middle(at), along, l * cs - f * sn)
}

fn handshake(w: &With, me: &Me, seen: &Seen, a: &mut Aim) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    if c.resisted {
        let out = c.parting();
        let step = if out >= 0. {
            3
        } else if t >= 0.55 {
            2
        } else {
            1
        };
        if w.part == 0 {
            if step <= 2 {
                let (at, along, face) = clasped(seen, Vec3::new(-0.05, 1.02, 0.40));
                let spot = Spot {
                    bone: OPEN,
                    at: at - along * 0.04,
                    out: -face,
                };
                a.hands[0] = Hold::On(Contact::new(spot, along, Touch::Palm).gap(0.03).elbow(-0.55, -0.80, -0.1, 0.7));
                a.digits[0] = Digits::give();
                a.bend(0.05);
            } else {
                a.bend(-0.08);
            }
        } else {
            a.twist(-0.24);
            a.bend(-0.08 - 0.06 * swell(out, 0., 0.1, 0.25, 0.3));
            a.shrug(0.06, 0.12);
            a.look = 1.0;
            if step >= 2 {
                let spot = seen.on(seen.who.marks.heart, Vec3::new(0., 0.9, 0.2), Touch::Palm);
                a.hands[0] = Hold::On(spot.gap(0.05).elbow(-0.58, -0.65, 0.15, 0.9));
                a.digits[0] = Digits::flat();
            }
        }
        return Moment {
            step,
            pace: Pace::of(0.55),
            over: out > 0.7,
        };
    }
    let own = |k: u64| unit(me.own ^ c.seed, 60 + k);
    let start = if w.part == 0 {
        0.
    } else {
        0.18 + 0.16 * own(1)
    };
    let grip = 0.84;
    let out = c.parting();
    // Many lay the hand on the heart afterwards.
    let heart = own(2) < 0.30 + 0.35 * c.warmth;
    let step = if out >= 0. {
        if heart && out < 1.05 { 4 } else { 5 }
    } else if t >= grip {
        3
    } else if t >= start {
        2
    } else {
        1
    };
    let (at, along, face) = clasped(seen, Vec3::new(-0.05, 1.02, 0.40));
    let beat = 1.75 + 0.5 * c.u(1);
    let x = t - grip - 0.16;
    let shakes = (2. + c.warmth + c.u(2)).round();
    let swing = (0.030 + 0.010 * c.u(3)) / me.scale;
    let wave = -(TAU * beat * x).sin() * swell(x, -0.02, 0.12, shakes / beat - 0.10, 0.25);
    let at = at + Vec3::Y * (swing * wave);
    let hold = |gap: f32, short: f32| {
        let spot = Spot {
            bone: OPEN,
            at: at - along * short,
            out: -face,
        };
        Contact::new(spot, along, Touch::Palm)
            .gap(gap)
            .elbow(-0.55, -0.84, -0.12, 0.7)
    };
    match step {
        2 | 3 => {
            a.bend(0.05 + 0.04 * c.warmth).twist(0.09);
            a.girdle[0][1] += 0.10;
            a.feet[0].y += 0.055;
            a.feet[1].y -= 0.025;
            a.weight = -0.25;
            a.toward += 0.35;
            // A small bow as the hands meet.
            let nod = swell(t, grip - 0.22, 0.34, grip + 0.42, 0.55);
            a.bend(0.11 * nod);
            a.head.x += 0.13 * nod;
            a.look = 0.9 - 0.25 * nod;
            let closed = step == 3;
            a.hands[0] = Hold::On(if closed {
                hold(0.002, 0.)
            } else {
                hold(0.026, 0.045)
            });
            a.digits[0] = if closed {
                Digits::shake()
            } else {
                Digits::give()
            };
            a.first = 0;
            if closed && c.warmth > 0.5 && own(3) < 0.60 {
                // The other hand over both.
                let spot = Spot {
                    bone: OPEN,
                    at: at + face * 0.040 - along * 0.004,
                    out: face,
                };
                let along = (along + Vec3::Y * 0.10).normalize();
                a.hands[1] = Hold::On(
                    Contact::new(spot, along, Touch::Palm)
                        .gap(0.004)
                        .elbow(0.58, -0.82, -0.05, 0.7),
                );
                a.digits[1] = Digits::cup();
                a.twist(-0.07);
            }
        }
        4 => {
            let z = me.marks.heart;
            let spot = Spot {
                at: Vec3::new(-0.012, z.at.y, z.at.z),
                ..z
            };
            a.hands[0] = Hold::On(
                Contact::new(spot, Vec3::new(0.92, 0.36, 0.), Touch::Palm)
                    .gap(0.004)
                    .elbow(-0.75, -0.65, 0.05, 0.6),
            );
            a.digits[0] = Digits::flat();
            a.bend(0.06);
            a.head.x += 0.10;
        }
        _ => {}
    }
    let pace = match step {
        2 => Pace::of(0.62).hand(0, 0.02, grip - start - 0.06),
        3 => Pace::of(0.60).hand(0, 0., 0.24).hand(1, 0.10, 0.60),
        4 => Pace::of(0.70).hand(0, 0.02, 0.62),
        _ => Pace::of(0.85),
    };
    Moment {
        step,
        pace,
        over: out > if heart { 1.7 } else { 0.7 },
    }
}

/// Somebody bent by so much who brings the forehead down.
fn bent_over(a: &mut Aim, bend: f32, bowed: f32) {
    a.bend(0.08 + (bend - 0.08) * bowed);
    a.neck.x += 0.20 * bowed;
    a.head.x += 0.10 + 0.30 * bowed;
    a.look = 0.75 * (1. - bowed);
    a.shift.y -= 0.02 * bowed;
}

/// Part 0 is the younger one, who bows; part 1 lets the hand be taken.
fn salim(w: &With, me: &Me, seen: &Seen, a: &mut Aim) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    if c.resisted {
        let out = c.parting();
        let step = if out >= 0. { 3 } else if t >= 0.55 { 2 } else { 1 };
        if w.part == 0 {
            if step <= 2 {
                a.bend(0.18);
                a.head.x += 0.12;
                let (f, l) = seen.line();
                let spot = Spot {
                    bone: OPEN,
                    at: seen.middle(Vec3::new(-0.03, 1.04, 0.38)),
                    out: -(Vec3::Y * 0.8 + l * 0.6).normalize(),
                };
                a.hands[0] = Hold::On(Contact::new(spot, f * 0.8 + l * 0.6, Touch::Palm).elbow(-0.6, -0.8, -0.1, 0.7));
                a.digits[0] = Digits::give();
            } else {
                a.bend(-0.08);
            }
        } else {
            a.twist(-0.24);
            a.bend(-0.10);
            a.shrug(0.06, 0.12);
            a.look = 1.0;
            let push = seen.on(seen.who.marks.heart, Vec3::new(0., 0.9, 0.2), Touch::Palm);
            a.hands[0] = Hold::On(push.gap(0.04).elbow(-0.58, -0.65, 0.15, 0.9));
            a.digits[0] = Digits::flat();
        }
        return Moment {
            step,
            pace: Pace::of(0.55),
            over: out > 0.7,
        };
    }
    let own = |k: u64| unit(me.own ^ c.seed, 70 + k);
    let (grip, bow, up) = (0.86, 1.00, c.holds() - 0.98);
    let out = c.parting();
    let bowed = reach((t - bow) / 1.02) * (1. - reach((t - up) / 0.92));
    let start = if w.part == 0 { 0. } else { 0.20 };
    // The other hand of the elder on the bowed head or shoulder.
    let lays = w.part == 1 && own(2) < 0.25 + 0.6 * c.warmth;
    let step = if out >= 0. {
        6
    } else if t >= up {
        5
    } else if lays && t >= bow + 0.30 {
        4
    } else if t >= bow {
        3
    } else if t >= grip {
        2
    } else {
        u32::from(t >= start)
    };
    let (f, l) = seen.line();
    let at = seen.middle(Vec3::new(-0.03, 1.04, 0.38));
    if w.part == 0 {
        if (1..6).contains(&step) {
            let bend = w.plan.fits[0].bend;
            bent_over(a, bend, bowed);
            a.shrug(0.02, 0.08);
            // The elbows stay down, which is forward for a bent chest.
            let (sn, cs) = (0.08 + (bend - 0.08) * bowed).sin_cos();
            let down = |out: f32| Vec3::new(out, -0.85 * cs, 0.85 * sn - 0.15);
            a.girdle[0][1] += 0.08;
            a.feet[0].y += 0.05;
            a.toward += 0.3;
            a.first = 0;
            if step >= 2 {
                // From below, the fingers across the palm.
                let p = &seen.who.skeleton.palm[0];
                let wrist = seen.who.skeleton.at(0, bone::HAND);
                let hand = bone::of(0, bone::HAND);
                let spot = |far: f32| Spot {
                    bone: hand,
                    at: wrist + p.along * far + p.face * 0.020,
                    out: p.face,
                };
                let along = -(p.thumb * 0.66 + p.along * 0.75);
                let e = down(-0.42);
                a.hands[0] = Hold::On(
                    seen.on(spot(0.088), along, Touch::Palm)
                        .gap(0.002)
                        .elbow(e.x, e.y, e.z, 0.8),
                );
                a.digits[0] = Digits::shake();
                if own(1) < 0.55 {
                    let along = p.thumb * 0.55 - p.along * 0.84;
                    let e = down(0.42);
                    a.hands[1] = Hold::On(
                        seen.on(spot(0.022), along, Touch::Palm)
                            .gap(0.004)
                            .elbow(e.x, e.y, e.z, 0.8),
                    );
                    a.digits[1] = Digits::cup();
                }
            } else {
                let palm = (Vec3::Y * 0.8 + l * 0.6).normalize();
                let spot = Spot {
                    bone: OPEN,
                    at: at - f * 0.05 - Vec3::Y * 0.04,
                    out: -palm,
                };
                a.hands[0] = Hold::On(
                    Contact::new(spot, f * 0.8 + l * 0.6, Touch::Palm)
                        .elbow(-0.60, -0.80, -0.1, 0.7),
                );
                a.digits[0] = Digits::give();
            }
        }
    } else if (1..6).contains(&step) {
        // The hand is held out with the palm down and let go with.
        a.bend(0.04 + 0.04 * bowed).twist(0.07);
        a.girdle[0][1] += 0.10;
        a.head.x += 0.10 * bowed;
        a.first = 0;
        let brow = seen
            .on(seen.who.marks.brow.by(0., -0.010, 0.), Vec3::X, Touch::Back)
            .spot;
        let palm = (Vec3::NEG_Y * 0.92 + l * 0.30 - f * 0.1).normalize();
        // It waits where the forehead comes down to.
        let near = smooth((bowed - 0.6) / 0.4);
        let there = seen.place(w.plan.meet[0]).lerp(brow.at, near);
        let looks = (seen.turn * w.plan.meet[1]).lerp(brow.out, near);
        let along = f * lerp(0.90, 0.96, bowed) + l * lerp(0.42, 0.20, bowed);
        // The knuckles are what it touches.
        let there = there - along * 0.068;
        let spot = Spot {
            bone: OPEN,
            at: at.lerp(there, bowed),
            out: palm.lerp(looks, bowed).normalize_or(palm),
        };
        a.hands[0] = Hold::On(
            Contact::new(spot, along, Touch::Back)
                .gap(0.003)
                .elbow(-0.70, -0.68, 0.0, 0.7),
        );
        a.digits[0] = Digits::loose().lerp(&Digits::flat(), 0.55);
        if step == 4 {
            let who = seen.who;
            let spot = if own(3) < 0.5 {
                let top = who.marks.brow.at.y + 0.080;
                Spot {
                    bone: HEAD,
                    at: Vec3::new(-0.030, top, -0.030),
                    out: Vec3::new(-0.2, 0.95, -0.2),
                }
            } else {
                let at = who.skeleton.at(0, bone::ARM);
                Spot {
                    bone: CHEST,
                    at: at + Vec3::new(0.035, 0.050, -0.004),
                    out: Vec3::new(-0.15, 1., 0.1),
                }
            };
            let spot = spot.facing(spot.out);
            a.hands[1] = Hold::On(
                seen.on(spot, Vec3::new(0.25, 0.1, -0.95), Touch::Palm)
                    .gap(0.004)
                    .elbow(0.78, -0.55, 0.15, 0.7),
            );
            a.digits[1] = Digits::cup();
        }
    }
    let pace = match step {
        1 => Pace::of(0.65).hand(0, 0.02, grip - start - 0.08),
        2 => Pace::of(0.5).hand(0, 0., 0.24).hand(1, 0.05, 0.45),
        // A hand that has hold of the other goes where that one goes.
        3 | 5 if w.part == 0 => Pace::of(0.70).keep(0).keep(1),
        3 => Pace::of(0.70).keep(0).keep(1),
        4 => Pace::of(0.70).keep(0).hand(1, 0., 0.75),
        5 => Pace::of(0.80).keep(0).hand(1, 0., 0.85),
        _ => Pace::of(0.95),
    };
    Moment {
        step,
        pace,
        over: out > 0.8,
    }
}

/// Feet that find room between and beside those of the other.
fn beside(a: &mut Aim) {
    for k in 0..2 {
        a.feet[k] = glam::Vec2::new(0.092 * bone::sign(k), 0.);
        a.turns[k] = 0.05 * bone::sign(k);
    }
}

/// A hand that lets go of a back does not go through the one it held: it
/// slides round the flank it came by, or over the shoulder. `gone` is how
/// much of that is done, and then it goes `on` down the arm.
fn go_round(seen: &Seen, fit: &Fit, k: usize, rests: &Contact, gone: f32, on: f32) -> Contact {
    let who = seen.who;
    let (x, far) = (bone::sign(k), -bone::sign(k));
    let along = Vec3::new(0., 0.45, -0.89);
    let place = |bone: usize, at: Vec3, out: Vec3, along: Vec3| {
        let c = seen.on(
            Spot {
                bone,
                at,
                out: out.normalize(),
            },
            along,
            Touch::Palm,
        );
        (c.spot.at, c.spot.out, c.along)
    };
    let ways = if fit.over[k] {
        let shoulder = who.skeleton.at(1 - k, bone::ARM);
        let sleeve = who.marks.sleeve[1 - k];
        let long = who.skeleton.at(1 - k, bone::ELBOW) - shoulder;
        [
            place(
                CHEST,
                shoulder + Vec3::new(-0.030 * far, 0.030, -0.085),
                Vec3::new(0.05 * far, 0.45, -0.89),
                Vec3::new(0.10 * far, -0.90, -0.42),
            ),
            place(
                CHEST,
                shoulder + Vec3::new(0.052 * far, 0.014, -0.044),
                Vec3::new(0.72 * far, 0.48, -0.50),
                Vec3::new(0.20 * far, -0.50, -0.84),
            ),
            place(
                sleeve.bone,
                sleeve.at + long * lerp(-0.33, 0.12, on),
                sleeve.out,
                along,
            ),
        ]
    } else {
        let y = who.marks.waist[1 - k].at.y + 0.055;
        let [_, back, side] = who.marks.slice(y + 0.03);
        let bone = part_at(&who.skeleton, y + 0.03);
        [
            place(
                bone,
                Vec3::new(0.74 * side * far, y + 0.05, 0.80 * back),
                Vec3::new(0.62 * far, 0.05, -0.78),
                Vec3::new(-0.80 * far, 0.20, -0.56),
            ),
            place(
                bone,
                Vec3::new(1.01 * side * far, y + 0.03, 0.30 * back),
                Vec3::new(0.95 * far, 0.05, -0.30),
                Vec3::new(-0.25 * far, 0.25, -0.93),
            ),
            place(
                bone,
                Vec3::new(1.02 * side * far, y - 0.035 * on, 0.012),
                Vec3::new(1., 0.05, 0.12) * Vec3::new(far, 1., 1.),
                Vec3::new(0., 0.30, -0.95),
            ),
        ]
    };
    let from = (rests.spot.at, rests.spot.out, rests.along);
    let [a, b, c] = ways;
    let all = [from, a, b, c];
    // A curve through all four, without a stop at any of them.
    let t = gone.clamp(0., 1.) * 3.;
    let i = (t as usize).min(2);
    let u = t - i as f32;
    let at = |j: usize| all[j.min(3)];
    let before = at(i.saturating_sub(1));
    let curve = |f: &dyn Fn((Vec3, Vec3, Vec3)) -> Vec3| {
        let [p, q, r, s] = [before, at(i), at(i + 1), at(i + 2)].map(f);
        0.5 * (2. * q
            + (r - p) * u
            + (2. * p - 5. * q + 4. * r - s) * (u * u)
            + (3. * q - p - 3. * r + s) * (u * u * u))
    };
    let spot = Spot {
        bone: OPEN,
        at: curve(&|p| p.0),
        out: curve(&|p| p.1).normalize_or(from.1),
    };
    let to = Vec3::new(x * 0.74, -0.66, 0.05);
    let e = rests.elbow.lerp(to, smooth(gone));
    Contact::new(spot, curve(&|p| p.2), Touch::Palm)
        .gap(0.004 + 0.006 * swell(gone, 0., 0.4, 0.6, 0.4))
        .elbow(e.x, e.y, e.z, lerp(rests.firm, 1.6, gone))
}

fn hug(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    if c.resisted {
        let out = c.parting();
        let close = 0.52;
        let step = if out >= 0. {
            if out < 0.85 { 3 } else { 4 }
        } else if t >= close {
            2
        } else {
            1
        };
        let fit = &w.plan.fits[w.part];
        let who = seen.who;
        if w.part == 0 {
            // Giver wraps around; on shove-off (step 3) reels back.
            match step {
                1 => {
                    a.bend(0.04);
                    for k in 0..2 {
                        a.hands[k] = Hold::Hang(Hang {
                            forward: 0.78,
                            out: 0.65,
                            elbow: 0.68,
                            plumb: 0.4,
                            ..Hang::default()
                        });
                        a.digits[k] = Digits::give();
                    }
                }
                2 => {
                    fit.hold(a);
                    beside(a);
                    for k in 0..2 {
                        let far = -bone::sign(k);
                        let [px, y] = fit.palms[k];
                        let spot = back(who, far * px, y);
                        a.hands[k] = Hold::On(seen.on(spot, Vec3::new(0., 0.3, -0.95), Touch::Palm).gap(0.008));
                        a.digits[k] = Digits::wrap();
                    }
                }
                3 => {
                    let recoil = swell(out, 0., 0.14, 0.38, 0.42);
                    a.bend(-0.14 * recoil);
                    sh.shift.z -= 0.04 * recoil;
                    for k in 0..2 {
                        a.hands[k] = Hold::Hang(Hang {
                            forward: 0.45 * (1. - recoil),
                            out: 0.62,
                            elbow: 0.55,
                            plumb: 0.55,
                            ..Hang::default()
                        });
                        a.digits[k] = Digits::give();
                    }
                }
                _ => {}
            }
        } else {
            // Resisting target: braces, twists & pushes against giver's facing shoulders, then shoves off angrily.
            let shoulder_spot = |k: usize| {
                // Facing each other: my right (k=0) faces their left (1-k).
                let on = 1 - k;
                let far = -bone::sign(k);
                let s_at = who.skeleton.at(on, bone::ARM);
                Spot {
                    bone: CHEST,
                    at: s_at + Vec3::new(-0.04 * far, -0.08, 0.10),
                    out: Vec3::new(0.15 * far, 0.15, 0.97).normalize(),
                }
            };
            let push_along = |k: usize| {
                let far = -bone::sign(k);
                Vec3::new(-0.18 * far, 0.96, -0.18).normalize()
            };
            match step {
                1 => {
                    a.bend(-0.08);
                    a.shrug(0.08, 0.14);
                    a.look = 1.0;
                    for k in 0..2 {
                        let gap = 0.06;
                        a.hands[k] = Hold::On(
                            seen.on(shoulder_spot(k), push_along(k), Touch::Palm)
                                .gap(gap)
                                .elbow(0.65 * bone::sign(k), -0.62, 0.18, 0.9),
                        );
                        a.digits[k] = Digits::flat();
                    }
                }
                2 => {
                    let x = t - close;
                    let push = (TAU * 3.2 * x).sin();
                    let twist = (TAU * 2.6 * x).sin();
                    let shake_h = (TAU * 2.1 * x).sin();
                    a.bend(-0.16 - 0.05 * push.abs());
                    a.twist(0.28 * twist);
                    a.shrug(0.09, 0.16);
                    a.head += Vec3::new(-0.10, 0.38 * shake_h, 0.14);
                    a.look = 0.9;
                    sh.breath += 0.55;
                    for k in 0..2 {
                        let phase = if k == 0 { push } else { -push };
                        a.hands[k] = Hold::On(
                            seen.on(shoulder_spot(k), push_along(k), Touch::Palm)
                                .gap(0.015 + 0.045 * phase.max(0.))
                                .elbow(0.65 * bone::sign(k), -0.62, 0.18, 0.9),
                        );
                        a.digits[k] = Digits::flat();
                    }
                }
                3 => {
                    let shove = swell(out, 0., 0.12, 0.35, 0.35);
                    a.bend(-0.06 - 0.10 * shove);
                    a.shrug(0.06, 0.14);
                    a.look = 1.0;
                    for k in 0..2 {
                        a.hands[k] = Hold::On(
                            seen.on(shoulder_spot(k), push_along(k), Touch::Palm)
                                .gap(0.02 + 0.16 * shove)
                                .elbow(0.65 * bone::sign(k), -0.62, 0.18, 0.9),
                        );
                        a.digits[k] = Digits::flat();
                    }
                }
                _ => {
                    a.bend(-0.05);
                    a.shrug(0.05, 0.12);
                    a.look = 1.0;
                }
            }
        }
        return Moment {
            step,
            pace: Pace::of(0.55),
            over: out > 1.15,
        };
    }
    let own = |k: u64| unit(me.own ^ c.seed, 80 + k);
    let fit = &w.plan.fits[w.part];
    let who = seen.who;
    let start = if w.part == 0 {
        0.
    } else {
        0.10 + 0.12 * own(1)
    };
    // Arms that mean it take their time to open.
    let deep = smooth((c.warmth.max(c.comfort) - 0.25) / 0.5);
    let close = 0.52 + 0.12 * deep;
    let out = c.parting();
    // Those who are dear to each other do not let go all at once.
    let linger = c.warmth > 0.45 || c.comfort > 0.3;
    let step = if out >= 0. {
        if out < if linger { 2.2 } else { 0.90 } {
            3
        } else {
            4
        }
    } else if t >= close {
        2
    } else {
        u32::from(t >= start)
    };
    // How much higher the own shoulders are, in own metres.
    let shoulder = |s: &Skeleton| s.at(0, bone::ARM).y;
    let tall = shoulder(me.skeleton) - seen.size * shoulder(&who.skeleton);
    let high = if fit.over[0] == fit.over[1] {
        usize::from(own(2) < 0.5)
    } else {
        usize::from(fit.over[1])
    };
    // Where each palm lies on the other's back, `x` seconds after they came
    // close, and how much its fingers hold.
    // Friends pat a back; one who needs it is stroked.
    let pats = c.warmth < 0.62 && c.comfort < 0.3 && own(3) < 0.75;
    let strokes = c.comfort > 0.3 || c.warmth > 0.5 && own(3) < 0.6;
    let busy = if own(4) < 0.6 { high } else { 1 - high };
    let lies = |k: usize, x: f32, tight: f32| {
        let x_ = bone::sign(k);
        // My right is the other's left.
        let far = -x_;
        let mut gap = 0.;
        let mut move_ = 0.;
        let mut round = 0.;
        if k == busy && x > 0.75 {
            let x = x - 0.75;
            if pats {
                // The last ones are softer than the first.
                let rate = 2.6 + 0.6 * own(5);
                let n = (3. + 2. * own(6)).floor();
                if x * rate < n {
                    let soft = 1. - 0.6 * (x * rate).floor() / n;
                    gap = 0.032 * soft * (PI * (x * rate).fract()).sin().powi(2);
                }
            } else if strokes {
                let rate = 0.30 + 0.10 * own(5);
                let far = TAU * rate * x;
                move_ = 0.045 * (1. - far.cos()) * smooth(x / 0.6);
                round = 0.014 * far.sin() * smooth(x / 0.6);
            }
        } else if k != busy {
            // The other one takes hold anew, a little higher.
            let goes = (x - 2.0 - 1.4 * own(9)) / 0.85;
            move_ = -0.030 * deep * reach(goes);
            gap = 0.010 * deep * swell(goes, 0., 0.45, 0.55, 0.45);
        }
        let way = fit.lies(k, tall);
        let [px, y] = fit.palms[k];
        let spot = back(who, far * (px + round), y - move_);
        let elbow = way.elbow(x_);
        let contact = seen
            .on(spot, way.along(far), Touch::Palm)
            .gap(0.004 + gap)
            // An elbow does not slip in between the two.
            .elbow(elbow.x, elbow.y, elbow.z, 2.2);
        // Fingers press where they lie, and let go again.
        let holds = 0.35 + 0.40 * tight + 0.10 * (TAU * 0.23 * x + 2. * k as f32).sin();
        (contact, holds)
    };
    match step {
        1 => {
            // Arms open on the way, the head already goes to its side.
            a.bend(-0.02).lean(fit.lean);
            a.neck += 0.6 * fit.neck * Vec3::new(0., 0.4, 1.);
            a.head += 0.6 * fit.neck * Vec3::new(0., 0.4, 1.) + Vec3::new(-0.04, 0., 0.);
            a.look = 0.45;
            // The breath is taken on the way there.
            sh.breath += 0.30 * smooth((t - start) / close);
            for k in 0..2 {
                let up = f32::from(u8::from(fit.over[k]));
                a.hands[k] = Hold::Hang(Hang {
                    forward: lerp(0.55, 1.00, up),
                    out: lerp(0.62, 0.72, up),
                    inward: -0.10,
                    elbow: lerp(0.75, 0.62, up),
                    roll: -0.25,
                    wrist: [-0.10, 0.],
                    plumb: 0.4,
                });
                a.digits[k] = Digits::give();
                a.girdle[k][0] += 0.05 + 0.06 * up;
                a.girdle[k][1] += 0.04;
            }
        }
        2 => {
            let x = t - close;
            fit.hold(a);
            beside(a);
            // It takes a moment until all of it is close. Then they hold each
            // other now tighter and now looser, and once more before the end.
            let first = swell(x, 0.55, 0.45, 1.05 + 0.8 * c.warmth, 0.9);
            let waves = 0.40 * deep * smooth((x - 2.2) / 1.0);
            let waves = waves * (0.5 - 0.5 * (TAU * (0.16 * x + c.u(8))).cos());
            let last = 0.9 * deep * swell(out, -1.20, 0.45, -0.62, 0.50);
            let tight = 1. - (1. - first) * (1. - waves) * (1. - last);
            // What they carried on their shoulders goes with a long breath.
            let sigh = 1.35 + 0.5 * own(7);
            let eased = deep * smooth((x - sigh - 0.9) / 1.1);
            sh.breath += 0.45 * deep * swell(x, sigh, 0.85, sigh + 0.95, 1.3);
            a.shrug(0.05 + 0.03 * tight - 0.035 * eased, 0.14 + 0.07 * tight);
            a.shift.y -= 0.006 * eased;
            // A full chest makes room for itself.
            sh.shift.z -= 0.009 * (sh.breath - 0.2).max(0.) - 0.004 * tight;
            // They rock from foot to foot together: what is left for one is
            // right for the other.
            let much = 0.75 * smooth(2.2 * c.warmth - 0.6) + 0.6 * c.comfort;
            let rock = TAU * (0.17 * x + c.u(6));
            let rock = much * smooth((x - 1.0) / 1.5) * rock.sin();
            let rock = rock * if w.part == 0 { 1. } else { -1. };
            sh.shift.x += 0.011 * rock;
            sh.waist.z -= 0.012 * rock;
            sh.head.z += 0.010 * rock;
            a.weight += 0.20 * rock;
            // The head finds its place, and nestles there.
            let at = 1.2 + 0.9 * own(8);
            let rubs = deep * swell(x, at, 0.7, at + 1.5, 1.1);
            sh.head += rubs * Vec3::new(0.035, 0.030 * (TAU * 0.55 * x).sin(), 0.);
            for k in 0..2 {
                let (rests, holds) = lies(k, x, tight);
                // They come round the other one as they will leave them.
                let late = if k == high { 0.04 } else { 0.10 };
                let comes = reach((x - late) / 0.95);
                a.hands[k] = Hold::On(go_round(seen, fit, k, &rests, 1. - comes, 0.));
                a.digits[k] = Digits::flat().lerp(&Digits::cup(), holds);
            }
            a.first = high;
        }
        3 => {
            // The hands stay on the other's arms for a look at the face.
            a.bend(0.05);
            a.head += Vec3::new(0.04, 0., 0.07 * bone::sign(high));
            a.look = 0.95;
            a.shrug(0., 0.07);
            sh.head.x += 0.050 * swell(out, 1.0, 0.30, 1.35, 0.45);
            // The hands go back the way they came, over the skin: round the
            // flank or over the shoulder. Then down the arms, which they
            // press once.
            let back = if linger { 1.10 } else { 0.90 };
            let leaves = reach(out / back);
            let slides = reach((out - back) / 1.10);
            let press = swell(out, 1.25, 0.25, 1.60, 0.40);
            for k in 0..2 {
                let (rests, holds) = lies(k, t - close, 0.);
                a.hands[k] = Hold::On(go_round(seen, fit, k, &rests, leaves, slides));
                a.digits[k] = Digits::flat()
                    .lerp(&Digits::cup(), lerp(holds, 1., leaves))
                    .lerp(&Digits::wrap(), 0.30 * press);
            }
        }
        _ => {}
    }
    let pace = match step {
        1 => Pace::of(close + 0.03)
            .hand(high, 0., close - 0.06)
            .hand(1 - high, 0.05, close - 0.04),
        2 => Pace::of(0.85)
            .hips(0., 0.80)
            .trunk(0.06, 0.78)
            .head(0., 0.55)
            .hand(high, 0., 0.50)
            .hand(1 - high, 0.04, 0.54),
        // The head is raised first, and the hands are the last to go.
        3 => Pace::of(1.15)
            .head(0.36, 0.95)
            .trunk(0.14, 1.05)
            .keep(0)
            .keep(1),
        _ => Pace::of(if linger { 1.1 } else { 0.8 }),
    };
    Moment {
        step,
        pace,
        over: out > if linger { 3.1 } else { 1.6 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_partner(male: bool, root: Vec3, facing: f32) -> Partner {
        let skeleton = Skeleton::plain(male);
        let marks = Marks::measure(&skeleton, &crate::marks::Plain { broad: male });
        let joints = crate::pose::Pose::rest(&skeleton).joints(&skeleton);
        Partner {
            skeleton,
            marks,
            joints,
            root,
            facing,
            scale: 1.0,
            gait: Gait::default(),
        }
    }

    #[test]
    fn resisted_hug_and_resisted_carry_animate_pushing_and_kicking() {
        let a = test_partner(true, Vec3::ZERO, 0.0);
        let b = test_partner(false, Vec3::new(0.0, 0.0, 0.45), PI);

        let hug_common = Common {
            deed: Deed::Hug,
            seed: 42,
            age: 0.9,
            leave: None,
            warmth: 0.0,
            comfort: 0.0,
            turn: 1,
            hand: 0,
            changed: f32::INFINITY,
            limp: false,
            resisted: true,
            place: None,
        };
        let hug_plan = Plan::new(&hug_common, &a, &b);
        let me_b = Me {
            skeleton: &b.skeleton,
            marks: &b.marks,
            joints: &b.joints,
            root: b.root,
            facing: b.facing,
            scale: b.scale,
            gait: Gait::default(),
            own: 7,
            clock: 0.9,
        };
        let seen_a = Seen::new(&a, b.root, b.facing, b.scale);
        let mut aim1 = Aim::plainly();
        let mut sh1 = Shake::default();
        let mut near = Vec3::ZERO;
        let m1 = play(&With { common: hug_common, part: 1, other: &a, plan: &hug_plan }, &me_b, &seen_a, &mut aim1, &mut sh1, &mut near, 0.016);
        assert_eq!(m1.step, 2);
        assert!(matches!(aim1.hands[0], Hold::On(_)));
        assert!(aim1.waist.y.abs() > 0.01 || aim1.head.y.abs() > 0.01);

        let carry_common_1 = Common {
            deed: Deed::Carry,
            age: 1.8,
            ..hug_common
        };
        let carry_common_2 = Common {
            age: 2.3,
            ..carry_common_1
        };
        let carry_plan = Plan::new(&carry_common_1, &a, &b);
        let (mut ca1, mut ca2) = (Aim::plainly(), Aim::plainly());
        let (mut csh1, mut csh2) = (Shake::default(), Shake::default());
        play(&With { common: carry_common_1, part: 1, other: &a, plan: &carry_plan }, &me_b, &seen_a, &mut ca1, &mut csh1, &mut near, 0.016);
        play(&With { common: carry_common_2, part: 1, other: &a, plan: &carry_plan }, &me_b, &seen_a, &mut ca2, &mut csh2, &mut near, 0.016);
        let l1 = ca1.laid.expect("resisted carry must keep target lifted");
        let l2 = ca2.laid.expect("resisted carry must keep target lifted");
        assert!((l1.legs[0].thigh.x - l2.legs[0].thigh.x).abs() > 0.05, "legs must kick asynchronously");
        assert!((0.2..=2.0).contains(&l1.legs[0].knee) && (0.2..=2.0).contains(&l2.legs[0].knee));
        assert!(matches!(ca1.hands[0], Hold::On(_)) && matches!(ca1.hands[1], Hold::Hang(_)));
    }
}
