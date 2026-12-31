//! What a body suffers from, and what it does about it by itself.
//!
//! A hand goes to the place that hurts and the trunk closes round it. The
//! leg that hurts is spared, the arm that hurts is held before the belly.
//! Pain comes in stabs that stop the breath. Weakness lets the knees give and
//! the body sway. Nobody decides to do any of that: it lies under whatever
//! else they are about, standing and walking.
use crate::{
    act::Side,
    actor::Shake,
    aim::Aim,
    bone,
    breath::{Beat, Cough},
    hand::{Contact, Hold, Touch},
    marks::{Marks, Spot},
    math::{lerp, reach, signed, smooth, unit, wander},
    pose::{Digits, Joints},
    rig::Skeleton,
};
use glam::Vec3;

/// Where it hurts. Arms and legs are counted from the right one, 0, to the
/// left one, 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    Head,
    Chest,
    Belly,
    Back,
    Arm(usize),
    Leg(usize),
}

impl Place {
    pub const ALL: [Place; 8] = [
        Place::Head,
        Place::Chest,
        Place::Belly,
        Place::Back,
        Place::Arm(0),
        Place::Arm(1),
        Place::Leg(0),
        Place::Leg(1),
    ];

    fn code(self) -> u32 {
        Self::ALL
            .iter()
            .position(|p| *p == self)
            .map_or(0, |i| i as u32 + 1)
    }

    /// On which side of the body it is, for somebody whose wounds are all
    /// drawn from `seed`: -1 the right, 1 the left.
    pub fn side(self, seed: u64) -> f32 {
        match self {
            Place::Arm(k) | Place::Leg(k) => bone::sign(k),
            _ if unit(seed, 0x5150) < 0.5 => -1.,
            _ => 1.,
        }
    }
}

/// Shoulder, elbow and wrist of both arms, seen from the chest: a hand that
/// goes to the other arm goes to where that one is.
#[derive(Clone, Copy, Debug)]
pub struct Arms([[Vec3; 3]; 2]);

impl Arms {
    pub fn seen(s: &Skeleton, joints: &Joints) -> Self {
        let chest = &joints.all[bone::CHEST];
        let from =
            |b: usize| s.bind[bone::CHEST] + chest.turn.inverse() * (joints.all[b].at - chest.at) / chest.scale;
        Self(
            [0, 1]
                .map(|k| [bone::ARM, bone::ELBOW, bone::HAND].map(|part| from(bone::of(k, part)))),
        )
    }

    /// A place on the arm `k`: `far` down between its joints `from` and the
    /// next, on the side that looks `out`.
    fn on(&self, k: usize, from: usize, far: f32, out: Vec3, thick: f32) -> Spot {
        let (a, b) = (self.0[k][from], self.0[k][from + 1]);
        let out = out.reject_from(b - a).normalize_or(out);
        Spot {
            bone: bone::CHEST,
            at: a.lerp(b, far) + out * thick,
            out,
        }
    }
}

/// How somebody is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ail {
    pub place: Option<Place>,
    /// How much it hurts there, 0 to 1.
    pub pain: f32,
    /// How much of their strength is gone, 0 to 1.
    pub weak: f32,
}

/// A fit of coughing and how long ago it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub cough: Cough,
    pub age: f32,
}

impl Fit {
    pub fn beat(&self) -> Beat {
        self.cough.at(self.age)
    }

    /// Whether a hand is before the mouth.
    pub fn covered(&self) -> bool {
        self.age < self.cough.ends()
    }
}

/// From here on a hand has nothing better to do than to hold the place.
const HOLDS: f32 = 0.18;
/// From here on it does not even let go of it to talk.
const CLINGS: f32 = 0.38;

impl Ail {
    pub(crate) fn follow(&mut self, goal: &Ail, dt: f32) {
        let t = 1. - (-1.8 * dt).exp();
        if goal.place.is_some() {
            if self.place != goal.place {
                self.pain = self.pain.min(goal.pain);
            }
            self.place = goal.place;
        }
        let pain = if goal.place.is_some() { goal.pain } else { 0. };
        // It hurts at once, and it goes slowly.
        self.pain += (pain - self.pain)
            * if pain > self.pain {
                (2.5 * t).min(1.)
            } else {
                t
            };
        self.weak += (goal.weak - self.weak) * t;
        if self.pain < 0.004 && goal.place.is_none() {
            (self.place, self.pain) = (None, 0.);
        }
    }

    /// Where it hurts, if it is worth speaking of.
    pub fn hurts(&self) -> Option<(Place, f32)> {
        self.place
            .filter(|_| self.pain > 0.03)
            .map(|p| (p, self.pain))
    }

    /// The hand somebody uses who would rather use `own`.
    pub(crate) fn uses(&self, own: usize) -> usize {
        match self.hurts() {
            Some((Place::Arm(k), p)) if p > 0.12 => 1 - k,
            _ => own,
        }
    }

    /// How sore each leg is.
    pub(crate) fn limp(&self) -> [f32; 2] {
        let mut legs = [0.; 2];
        match self.hurts() {
            Some((Place::Leg(k), p)) => legs[k] = smooth(p / 0.75),
            // A wound in the side or the back makes one leg lag as well.
            Some((Place::Belly | Place::Back, p)) => legs[0] = 0.20 * smooth(p / 0.8),
            _ => {}
        }
        legs
    }

    /// What pain and weakness make of a body that stands or walks. `stab` is
    /// how hard it hurts at this moment, 0 to 1.
    pub(crate) fn bear(
        &self,
        seed: u64,
        clock: f64,
        walk: f32,
        stab: f32,
        a: &mut Aim,
        sh: &mut Shake,
    ) {
        if let Some((place, p)) = self.hurts() {
            let to = place.side(seed);
            let s = stab * smooth(p / 0.25);
            let stand = 1. - walk;
            let deep = smooth(p / 0.9);
            // The eyes and the head stay with whoever is there, but less so.
            a.look *= 1. - 0.32 * deep;
            a.head += Vec3::new(0.09 * deep, 0., -0.03 * to * deep);
            match place {
                Place::Head => {
                    a.head += Vec3::new(0.10 * deep, 0., -0.11 * to * deep);
                    a.bend(0.06 * deep);
                    sh.head += Vec3::new(0.05 * s, 0.05 * to * s, -0.06 * to * s);
                }
                Place::Chest => {
                    a.bend(0.20 * deep).lean(-0.075 * to * deep);
                    a.shrug(0.03 * deep, 0.12 * deep);
                }
                Place::Belly => {
                    a.bend(0.32 * deep).lean(-0.04 * to * deep);
                    a.shift.y -= 0.028 * deep;
                    a.shrug(0.03 * deep, 0.09 * deep);
                }
                // A back that hurts is not moved.
                Place::Back => {
                    a.pelvis.x += 0.20 * deep;
                    a.waist.x += 0.02 * deep;
                    a.lean(-0.04 * to * deep);
                    a.head.x -= 0.04 * deep;
                    a.shift.y -= 0.012 * deep;
                }
                Place::Arm(k) => {
                    a.girdle[k][0] += 0.055 * deep;
                    a.girdle[k][1] += 0.13 * deep;
                    a.lean(-0.05 * to * deep).bend(0.08 * deep);
                }
                Place::Leg(k) => {
                    let sx = bone::sign(k);
                    // The weight is on the other one, and only the ball of
                    // this foot is down.
                    let spares = smooth(p / 0.30) * stand;
                    a.weight = lerp(a.weight, -0.90 * sx, spares);
                    a.feet[k].x += 0.012 * sx * spares;
                    a.feet[k].y += (0.055 - a.feet[k].y).max(0.) * spares;
                    a.tap[k] = -0.42 * deep * spares;
                    a.bend(0.08 * deep);
                }
            }
            // A stab: everything draws in, the breath stops, the knees give.
            let trunk = if place == Place::Back { 0.3 } else { 1. };
            sh.waist += Vec3::new(0.050 * trunk, 0., -0.035 * to) * s;
            sh.chest += Vec3::new(0.055 * trunk, 0., -0.020 * to) * s;
            sh.head += Vec3::new(0.050, 0.030 * to, -0.030 * to) * s;
            sh.shift.y -= if matches!(place, Place::Leg(_)) {
                0.016
            } else {
                0.009
            } * s
                * stand;
            for (k, g) in sh.girdle.iter_mut().enumerate() {
                let near = if bone::sign(k) == to { 1. } else { 0.65 };
                g[0] += 0.10 * near * s;
                g[1] += 0.05 * near * s;
            }
            for arm in &mut sh.arms {
                arm[1] += 0.12 * s;
            }
        }
        let w = self.weak;
        if w > 0.02 {
            let live = |key: u64, rate: f32| wander(seed, 0x5157 + key, clock, rate);
            a.shift.y -= 0.026 * w * w * (1. - walk);
            a.bend(0.09 * w + 0.020 * w * live(0, 0.27));
            a.lean(0.038 * w * live(1, 0.24));
            a.head += Vec3::new(0.15 * w, 0.03 * w * live(2, 0.2), 0.05 * w * live(3, 0.21));
            a.shrug(-0.03 * w, 0.06 * w);
            a.look *= 1. - 0.30 * w;
            for (k, foot) in a.feet.iter_mut().enumerate() {
                foot.x += 0.012 * w * bone::sign(k);
            }
            // The head sinks bit by bit, and starts up again.
            let long = 4.6 + 1.6 * f64::from(unit(seed, 0x5160));
            let x = (clock / long).fract() as f32;
            let sinks = smooth(x / 0.72) * (1. - reach((x - 0.80) / 0.07));
            a.head.x += 0.22 * smooth((w - 0.45) / 0.45) * sinks * (1. - 0.5 * walk);
        }
    }

    /// What hands do about a wound that have nothing else to do. `busy` hands
    /// belong to somebody who means something by them. Gives a number that
    /// changes whenever a hand goes somewhere else: see [`holding`].
    pub(crate) fn tend(
        &self,
        (m, arms): (&Marks, &Arms),
        (seed, own): (u64, usize),
        place: i64,
        (busy, walk): (bool, bool),
        a: &mut Aim,
    ) -> u32 {
        let Some((sore, p)) = self.hurts() else {
            return 0;
        };
        let k = self.uses(own);
        let side = |k: usize| Side {
            m,
            k,
            x: bone::sign(k),
        };
        let mut code = 0;
        let mut takes = |a: &mut Aim, k: usize, c: Contact, d: Digits| {
            (a.hands[k], a.digits[k]) = (Hold::On(c), d);
            code |= 1 << k;
        };
        if let Place::Arm(h) = sore
            && p > 0.12
        {
            takes(
                a,
                h,
                side(h).sling(),
                Digits::loose().lerp(&Digits::cup(), 0.4),
            );
            a.first = h;
        }
        let least = if busy { CLINGS } else { HOLDS };
        // Nobody holds the head or the back the whole day.
        let now = match sore {
            Place::Head => p > 0.75 || unit(seed ^ 0x5165, place as u64) < 0.25 + 0.6 * p,
            Place::Back => p > 0.7 || unit(seed ^ 0x5166, place as u64) < 0.35 + 0.5 * p,
            Place::Leg(_) => p > 0.4 && !busy,
            _ => true,
        };
        if p > least && now {
            // The other hand does the holding, so that this one can talk.
            let j = match sore {
                Place::Arm(h) => 1 - h,
                Place::Leg(h) => h,
                _ if busy => 1 - k,
                _ => k,
            };
            if !(busy && j == k) {
                let shape = Digits::cup().lerp(&Digits::fist(), 0.12);
                takes(a, j, guard(sore, (m, arms), j, seed, walk), shape);
            }
        }
        if code > 0 { code + 64 * sore.code() } else { 0 }
    }
}

/// The hands such a number stands for.
pub(crate) fn holding(tends: u32) -> impl Iterator<Item = usize> {
    (0..2).filter(move |k| (tends >> k | tends >> (12 + k)) & 1 == 1)
}

/// How the hand `k` holds a place that hurts.
pub(crate) fn guard(
    place: Place,
    (m, arms): (&Marks, &Arms),
    k: usize,
    seed: u64,
    walk: bool,
) -> Contact {
    let side = Side {
        m,
        k,
        x: bone::sign(k),
    };
    let to = place.side(seed);
    match place {
        Place::Head => side.skull(),
        Place::Chest => side.ribs(to),
        Place::Belly => {
            let c = side.belly();
            Contact {
                spot: c.spot.by(0.022 * to, 0.004, 0.),
                ..c
            }
        }
        Place::Back => side.loin(),
        Place::Arm(h) if h != k => {
            if unit(seed, 0x5168) < 0.5 {
                side.carries_arm(arms)
            } else {
                side.grips_arm(arms)
            }
        }
        Place::Leg(_) => side.sore_thigh(walk),
        _ => side.belly(),
    }
}

impl Side<'_> {
    /// The palm along the side of the head, fingers toward the crown.
    pub(crate) fn skull(&self) -> Contact {
        let spot = self.m.temple[self.k].by(self.x * 0.004, 0.022, 0.004);
        self.on(
            spot.facing(self.v(0.86, 0.16, 0.44)),
            self.v(-0.20, 0.93, -0.30),
            Touch::Palm,
        )
        .gap(0.006)
        .elbow(self.x * 0.72, -0.62, 0.42, 0.9)
    }

    /// Flat on the ribs of the side `to`.
    pub(crate) fn ribs(&self, to: f32) -> Contact {
        let [front, _, wide] = self.m.slice(1.19);
        let across = to != self.x;
        let spot = Spot {
            bone: bone::RIBS,
            at: Vec3::new(to * 0.56 * wide, 1.19, front * 0.88 + 0.010),
            out: Vec3::new(to * 0.40, 0.02, 0.92).normalize(),
        };
        let along = if across {
            self.v(-0.98, 0.12, 0.)
        } else {
            self.v(-0.93, -0.36, 0.)
        };
        self.on(spot, along, Touch::Palm).gap(0.004).elbow(
            self.x * 0.84,
            if across { -0.62 } else { -0.40 },
            -0.05,
            0.7,
        )
    }

    /// The palm on the small of the back, fingers down, the elbow behind.
    pub(crate) fn loin(&self) -> Contact {
        let [_, back, wide] = self.m.slice(1.06);
        let spot = Spot {
            bone: bone::LOIN,
            at: Vec3::new(self.x * 0.58 * wide, 1.06, back * 0.86 - 0.004),
            out: self.v(0.46, 0.05, -0.88).normalize(),
        };
        self.on(spot, self.v(-0.52, -0.85, 0.), Touch::Palm)
            .gap(0.004)
            .elbow(self.x * 0.88, -0.42, -0.42, 1.2)
    }

    /// An arm that hurts, held bent before the belly.
    pub(crate) fn sling(&self) -> Contact {
        let spot = self.m.belly.by(self.x * 0.040, 0.050, 0.008);
        self.on(spot, self.v(-0.98, 0.10, 0.), Touch::Palm)
            .gap(0.014)
            .elbow(self.x * 0.52, -0.82, 0.22, 0.9)
    }

    /// The other forearm, carried from below.
    pub(crate) fn carries_arm(&self, arms: &Arms) -> Contact {
        let spot = arms.on(1 - self.k, 1, 0.50, Vec3::new(0., -0.78, 0.60), 0.036);
        self.on(spot, self.v(-0.90, 0., -0.44), Touch::Palm)
            .gap(0.002)
            .elbow(self.x * 0.56, -0.88, 0.26, 0.6)
    }

    /// The other forearm, pressed to the body from the front.
    pub(crate) fn grips_arm(&self, arms: &Arms) -> Contact {
        let spot = arms.on(1 - self.k, 1, 0.56, self.v(-0.06, 0.10, 1.), 0.036);
        self.on(spot, self.v(-0.95, 0.15, -0.22), Touch::Palm)
            .gap(0.002)
            .elbow(self.x * 0.80, -0.66, 0.05, 0.6)
    }

    /// The front of the own thigh, as far down as an upright body reaches.
    pub(crate) fn sore_thigh(&self, walk: bool) -> Contact {
        let low = self.m.thigh[self.k];
        let up = if walk { 0.185 } else { 0.175 };
        let spot = low
            .by(self.x * 0.020, up, 0.006)
            .facing(self.v(0.30, 0., 0.95));
        self.on(spot, self.v(-0.28, -0.96, 0.), Touch::Palm)
            .gap(0.006)
            .elbow(self.x * 0.88, -0.30, -0.36, 0.7)
    }

    /// A loose fist before the mouth.
    pub(crate) fn before_mouth(&self) -> Contact {
        let spot = Spot {
            bone: bone::HEAD,
            at: self.m.mouth.at + self.v(0.004, -0.006, 0.014),
            out: self.v(1., 0.22, 0.20).normalize(),
        };
        self.on(spot, self.v(-0.34, 0.86, -0.12), Touch::Fist)
            .elbow(self.x * 0.46, -0.86, 0.22, 0.7)
    }
}

/// How hard it hurts at this moment, 0 to 1: pain is never even, it comes in
/// stabs, and the worse it is the more of them there are.
pub fn pang(seed: u64, clock: f64, pain: f32) -> f32 {
    const EVERY: f64 = 2.9;
    if pain < 0.05 {
        return 0.;
    }
    let k = (clock / EVERY).floor() as i64;
    let mut most = 0_f32;
    for i in [k - 1, k] {
        let key = 0x5200_u64.wrapping_add_signed(4 * i);
        if unit(seed, key) > lerp(0.16, 0.80, smooth(pain)) {
            continue;
        }
        let at = (i as f64 + 0.45 * f64::from(unit(seed, key + 1))) * EVERY;
        let t = (clock - at) as f32;
        let long = lerp(0.8, 1.7, unit(seed, key + 2));
        let shape = reach(t / 0.16) * (1. - reach((t - 0.22) / long));
        most = most.max(shape * lerp(0.55, 1., unit(seed, key + 3)));
    }
    most * smooth(pain / 0.6 + 0.25)
}

/// The body answering a cough.
pub fn shake_cough(b: &Beat, size: f32, sh: &mut Shake) {
    let (p, up) = (b.push * size, b.gasp * size);
    let empty = (0.6 - b.lungs).max(0.) * b.hold * size;
    // The belly folds the trunk, the ribs come down, the shoulders jump and
    // the head is thrown forward last.
    sh.waist.x += 0.090 * p + 0.060 * empty - 0.030 * up;
    sh.chest.x += 0.085 * p + 0.080 * empty - 0.065 * up;
    sh.pelvis.x -= 0.028 * p;
    sh.head.x += 0.100 * p + 0.035 * empty - 0.050 * up;
    sh.shift.y += 0.006 * up - 0.011 * p;
    sh.shift.z -= 0.010 * p;
    for g in &mut sh.girdle {
        g[0] += 0.115 * p + 0.085 * up - 0.015 * empty;
        g[1] += 0.095 * p + 0.040 * empty - 0.045 * up;
    }
    for a in &mut sh.arms {
        a[0] += 0.07 * p;
        a[1] += 0.14 * p;
    }
}

/// Holds a hand before the mouth and turns away from whoever is there.
pub(crate) fn covers(m: &Marks, k: usize, seed: u64, strong: f32, a: &mut Aim) {
    let side = Side {
        m,
        k,
        x: bone::sign(k),
    };
    let fist = unit(seed, 0x5170) < 0.72;
    a.hands[k] = Hold::On(if fist {
        side.before_mouth()
    } else {
        side.mouth()
    });
    a.digits[k] = if fist {
        Digits::fist().lerp(&Digits::cup(), 0.22)
    } else {
        Digits::cup()
    };
    let turned = side.x * (0.6 + 0.4 * signed(seed, 0x5171));
    a.bend(0.07 + 0.09 * strong).twist(-0.10 * turned);
    a.shrug(0.05 + 0.04 * strong, 0.08);
    a.head += Vec3::new(0.13 + 0.06 * strong, -0.16 * turned, 0.03 * turned);
    a.look *= 0.35;
}
