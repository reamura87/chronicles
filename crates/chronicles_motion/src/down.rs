//! Somebody whose strength gives out: they sway, the knees give, they fall
//! the way a body falls that nobody holds, lie there and breathe, and get up
//! bit by bit once they come to.
//!
//! The fall itself is not a movement they make. Hips, shoulders and head go
//! down as gravity has it, one after the other, and stop where the ground
//! is: a hip about seven tenths of a second after the knees have given, as
//! in people who fall sideways from standing.
mod floor;

use crate::{
    act::{Moment, Side},
    actor::Shake,
    ail::Place,
    aim::{Aim, Laid, Pace},
    bone,
    gait::Way,
    hand::{Hang, Hold},
    marks::Marks,
    math::{self, lerp, smooth, unit, wander},
    pose::Digits,
    rig::Skeleton,
};
use floor::Floor;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// What has come over them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Down {
    /// Decides to which side they fall and how they come to lie.
    pub seed: u64,
    /// How much further round they turn on the way down, because there is no
    /// room where they would lie: up to `ROUND` either way, and the head goes
    /// backward if it is above zero.
    pub round: f32,
    /// Seconds since it came over them.
    pub age: f32,
    /// Seconds since they came to, once they have.
    pub up: Option<f32>,
    /// They will not get up again.
    pub gone: bool,
    /// What brought them down is a wound there: they hold it as long as they
    /// can, and lie there with open eyes.
    pub wound: Option<Place>,
    /// Seconds since such a one has died.
    pub dead: Option<f32>,
}

/// The most somebody turns round on the way down.
pub const ROUND: f32 = 1.25;

/// The part of the fall after which the lower arm reaches for the ground.
const FLOPS: f32 = 0.48;
/// From the shoulder to the ground after the hip, and the head after it.
const CHEST_AFTER: f32 = 0.13;
const HEAD_AFTER: f32 = 0.22;
/// When a fall is over altogether, after the hip has landed.
const STILL: f32 = 0.62;

impl Down {
    fn u(&self, k: u64) -> f32 {
        unit(self.seed, 900 + k)
    }

    /// Seconds they keep on their feet.
    fn sways(&self) -> f32 {
        1.20 + 0.60 * self.u(1)
    }

    /// Seconds from there until the hip is on the ground.
    fn falls(&self) -> f32 {
        0.68 + 0.10 * self.u(2)
    }

    /// When the body hits the ground: for a sound, or a camera that feels it.
    pub fn lands(&self) -> f32 {
        self.sways() + self.falls()
    }

    /// Which way the head comes to lie from the hip: how far to the left and
    /// forward. The feet are the other way.
    pub fn along(&self) -> Vec2 {
        let (side, back) = floor::to(self);
        Vec2::new(side * back.cos(), -back.sin())
    }

    /// Whether they lie on the ground and do not move.
    pub fn lies(&self) -> bool {
        self.age > self.lands() + STILL && self.up.is_none()
    }

    /// When they stir, get on an elbow, prop themselves up, sit, kneel,
    /// swing a leg forward, have the foot under them, rise, stand, and have
    /// got over it.
    fn stages(&self) -> [f32; 10] {
        let long = [
            1.7 + 0.8 * self.u(3),
            0.95 + 0.5 * self.u(7),
            0.95,
            2.6 + 1.6 * self.u(4),
            1.05,
            0.36,
            0.72,
            1.00,
            1.7,
        ];
        let mut at = [0.; 10];
        for i in 0..9 {
            at[i + 1] = at[i] + long[i];
        }
        at
    }

    /// Seconds it takes them to get to their feet.
    pub fn rises(&self) -> f32 {
        self.stages()[9]
    }

    pub fn over(&self) -> bool {
        self.up.is_some_and(|t| t >= self.rises())
    }

    /// Whether there is any breath left in them.
    pub fn breathes(&self) -> bool {
        if self.wound.is_some() {
            return !self.gone;
        }
        !(self.gone && self.age > self.lands() + STILL)
    }

    /// How far the lids are closed, from 0 to 1.
    pub fn lids(&self) -> f32 {
        if self.wound.is_some() && self.up.is_none() {
            return self.fades();
        }
        let shut = |t: f32, from: f32, long: f32| smooth((t - from) / long);
        match self.up {
            None => {
                let (t, gives) = (self.age, self.sways());
                // They flutter before they fall shut.
                let flutter = 0.55 * smooth(t / 0.5) * (0.5 + 0.5 * (TAU * 1.9 * t).sin());
                (0.25 * smooth(t / 0.8) + flutter)
                    .max(shut(t, gives - 0.25, 0.35))
                    .min(1.)
            }
            Some(t) => {
                let blink = |at: f32| (1. - ((t - at) / 0.22).abs()).max(0.);
                let open = 1. - 0.78 * smooth((t - 0.5) / 1.0) - 0.22 * smooth((t - 3.) / 3.);
                open.max(blink(2.1))
                    .max(blink(2.7))
                    .max(0.9 * blink(4.6))
                    .min(1.)
            }
        }
    }

    /// The lids of somebody who bleeds to death: heavy, and heavier. What
    /// lets go in the end does not close them.
    fn fades(&self) -> f32 {
        let rest = 0.30 + 0.16 * self.u(8);
        let t = self.age;
        let blink = |at: f32, long: f32| (1. - ((t - at) / long).abs()).max(0.);
        let lies = t - self.lands();
        let heavy = 0.12 + 0.34 * smooth(lies / 4.5);
        let alive = heavy
            .max(0.9 * blink(self.lands(), 0.18))
            .max(blink(self.lands() + 1.5, 0.28))
            .max(blink(self.lands() + 3.6, 0.45))
            .max(blink(self.lands() + 6.1, 0.65));
        match self.dead {
            None if self.gone => rest,
            None => alive.min(1.),
            Some(d) => lerp(alive.min(1.), rest, smooth(d / 0.9)),
        }
    }

    /// How much they know of what is around them: 1 is all of it.
    pub fn awake(&self) -> f32 {
        if self.wound.is_some() && self.up.is_none() {
            let slips = 1. - 0.45 * smooth((self.age - self.sways()) / 5.);
            let left = match self.dead {
                None if self.gone => 0.,
                None => 1.,
                Some(d) => 1. - smooth(d / 0.8),
            };
            return slips * left;
        }
        match self.up {
            None => 1. - smooth((self.age - 0.2) / (self.sways() - 0.4)),
            Some(t) => smooth((t - 1.2) / 2.5),
        }
    }
}

/// How far something has gone that falls and hits the ground after `long`.
/// What is left it gives in a moment, without a stop from one frame to the
/// next.
fn land(t: f32, long: f32, power: f32, most: f32) -> f32 {
    if t <= 0. {
        0.
    } else if t < long {
        most * (t / long).powf(power)
    } else {
        let left = 1. - most;
        1. - left * (-(t - long) * most * power / (long * left)).exp()
    }
}

/// A fall as this body does it on this ground.
#[derive(Clone, Debug)]
pub(crate) struct Course {
    pub seed: u64,
    floor: Floor,
    /// The pelvis when the knees gave: where it was and how it was turned.
    from: Option<(Vec3, Quat)>,
    /// Whether they have got to their feet.
    stands: bool,
}

impl Course {
    pub fn new(s: &Skeleton, m: &Marks, d: &Down, stand: &Aim, way: &Way) -> Self {
        Self {
            seed: d.seed,
            floor: Floor::new(s, m, d, stand, way),
            from: None,
            stands: false,
        }
    }

    /// Where they have got to their feet, left and forward of where they
    /// stood.
    pub fn risen(&self) -> Option<Vec2> {
        self.stands.then_some(self.floor.off)
    }

    /// `a` comes in standing. `pelvis` is where that is just now.
    pub fn play(
        &mut self,
        d: &Down,
        (m, hand): (&Marks, usize),
        pelvis: (Vec3, Quat),
        clock: f64,
        a: &mut Aim,
        sh: &mut Shake,
    ) -> Moment {
        let gives = d.sways();
        let long = d.falls();
        let moment = |step: u32, pace: Pace| Moment {
            step,
            pace,
            over: false,
        };
        if let Some(t) = d.up {
            self.stands = t >= d.stages()[8];
            return self.rises(d, t, m, clock, a);
        }
        if d.age < gives {
            self.sways(d, d.age, m, hand, a);
            return moment(1, Pace::of(0.75));
        }
        let from = *self.from.get_or_insert(pelvis);
        let t = d.age - gives;
        let mut before = *a;
        self.sways(d, gives, m, hand, &mut before);
        self.falls(from, t, long, &before, a, sh);
        // The arms hang until there is ground for them to fall on.
        let quick = Pace::of(0.05);
        let lower = usize::from(self.floor.side > 0.);
        let down = long * (1. - FLOPS);
        if t < FLOPS * long {
            moment(2, Pace::of(0.10).hand(0, 0., 0.34).hand(1, 0., 0.34))
        } else if t < long {
            moment(
                3,
                quick
                    .hand(lower, 0., down + 0.16)
                    .hand(1 - lower, 0., down + 0.06),
            )
        } else {
            moment(4, quick.keep(lower).hand(1 - lower, 0., 0.36))
        }
    }

    /// The last moments on their feet: everything goes round, the head sinks.
    fn sways(&self, d: &Down, t: f32, m: &Marks, hand: usize, a: &mut Aim) {
        let side = self.floor.side;
        let size = smooth(t / 1.1);
        let round = TAU * (0.55 * t + d.u(5));
        a.look *= 1. - size;
        a.bend(0.05 * size + 0.035 * size * round.cos());
        a.lean(-side * 0.10 * smooth((t - 0.3) / 1.0) + 0.05 * size * round.sin());
        a.neck.x += 0.16 * size;
        a.head += Vec3::new(0.20, 0.08 * side, -0.10 * side) * size;
        a.shift.y -= 0.012 + 0.030 * smooth((t - 0.5) / 0.8);
        a.shrug(-0.02 * size, 0.05 * size);
        // Some still get a hand to the brow.
        if d.wound.is_some() {
            a.bend(0.22 * size);
            a.shift.y -= 0.050 * smooth((t - 0.35) / 0.8);
        } else if d.u(6) < 0.5 {
            a.hands[hand] = Hold::On(
                Side {
                    m,
                    k: hand,
                    x: bone::sign(hand),
                }
                .brow(),
            );
            a.digits[hand] = Digits::cup();
        } else {
            a.hang(hand, |h| h.elbow += 0.10);
        }
    }

    fn falls(
        &self,
        (at, turn): (Vec3, Quat),
        t: f32,
        long: f32,
        before: &Aim,
        a: &mut Aim,
        sh: &mut Shake,
    ) {
        let lies = &self.floor.lies;
        let Some(l) = lies.laid else { return };
        let hips = land(t, long, 2.3, 0.93);
        let chest = land(t, long + CHEST_AFTER, 2.4, 0.93);
        let head = land(t, long + HEAD_AFTER, 2.5, 0.92);
        // The whole way round, as an axis in the figure's own space.
        let over = math::log(l.turn * turn.inverse());
        let now = (math::exp(over * hips) * turn).normalize();
        let drop = land(t, long, 2.05, 0.97);
        // It rebounds a little, once.
        let after = |from: f32, wide: f32| {
            let x = (t - long - from) / wide;
            if (0. ..1.).contains(&x) {
                (PI * x).sin()
            } else {
                0.
            }
        };
        let mut place = at.lerp(l.at, hips);
        place.y = lerp(at.y, l.at.y, drop) + 0.012 * after(0.02, 0.17);
        a.laid = Some(Laid {
            at: place,
            turn: now,
            legs: l.legs,
            much: [1., smooth((t - 0.32 * long) / (0.84 * long))],
        });
        // What has not come down yet stays behind.
        let lag = now.inverse() * over * (chest - hips);
        let fold = smooth(t / (0.5 * long)) * (1. - smooth((t - 0.75 * long) / (0.55 * long)));
        a.waist = before.waist.lerp(lies.waist, chest) + lag * 0.55 + Vec3::X * 0.30 * fold;
        a.chest = before.chest.lerp(lies.chest, chest) + lag * 0.45 + Vec3::X * 0.18 * fold;
        let up = now * math::exp(a.waist) * math::exp(a.chest);
        let late = up.inverse() * over * (head - chest);
        let loll = smooth(t / (0.35 * long)) * (1. - smooth((t - 0.6 * long) / (0.6 * long)));
        let knock = -0.09 * after(HEAD_AFTER + 0.01, 0.20);
        a.neck =
            before.neck.lerp(lies.neck, head) * (1. + knock) + late * 0.55 + Vec3::X * 0.16 * loll;
        a.head =
            before.head.lerp(lies.head, head) * (1. + knock) + late * 0.45 + Vec3::X * 0.12 * loll;
        a.look = 0.;
        a.girdle = lies.girdle;
        a.first = lies.first;
        a.digits = lies.digits;
        // The jolt goes through the whole of it.
        let hit = |from: f32| {
            let x = (t - long - from) / 0.05;
            if x > 0. { x * (1. - x).exp() } else { 0. }
        };
        sh.chest.x += 0.05 * hit(0.);
        sh.head.x += 0.06 * hit(0.02);
        let limp = |plumb: f32| {
            Hold::Hang(Hang {
                out: 0.10,
                elbow: 0.22,
                forward: 0.06,
                plumb,
                ..Hang::default()
            })
        };
        if t < FLOPS * long {
            a.hands = [limp(1.); 2];
        } else {
            a.hands = if t < long + 0.5 {
                self.floor.falls
            } else {
                lies.hands
            };
            if t < long {
                // Dragged along on top of them, it only falls off when the
                // rest of them is down.
                a.hands[usize::from(self.floor.side < 0.)] = limp(0.);
            }
        }
    }

    fn rises(&self, d: &Down, t: f32, m: &Marks, clock: f64, a: &mut Aim) -> Moment {
        let f = &self.floor;
        let at = d.stages();
        let k = at.iter().rposition(|s| t >= *s).unwrap_or(0);
        let x = t - at[k];
        let up = 1 - usize::from(f.side > 0.);
        let feet = (a.feet, a.turns);
        let mut keep = |p: &Aim| {
            *a = *p;
            (a.feet, a.turns) = feet;
            // The feet wait where they will be needed.
            a.travel = f.off;
        };
        let dizzy = |key: u64| wander(d.seed, key, clock, 0.55);
        let pace = match k {
            0 => {
                keep(&f.stirs);
                Pace::of(1.5).hand(up, 0.15, 1.25)
            }
            1 => {
                keep(&f.leans);
                Pace::of(1.05)
                    .trunk(0.12, 0.95)
                    .hips(0.10, 1.0)
                    .hand(up, 0., 0.55)
                    .hand(1 - up, 0.12, 0.90)
            }
            2 => {
                keep(&f.props);
                Pace::of(1.05).keep(up).hand(1 - up, 0.05, 0.75)
            }
            3 => {
                keep(&f.sits);
                a.lean(0.035 * dizzy(1));
                a.neck += Vec3::new(0.05 * dizzy(2), 0.05 * dizzy(3), 0.);
                Pace::of(1.05).hand(1 - up, 0.05, 0.8).hand(up, 0.35, 0.95)
            }
            4 => {
                keep(&f.kneels);
                Pace::of(1.05)
            }
            5 => {
                keep(&f.swings);
                Pace::of(0.62)
            }
            6 => {
                keep(&f.steps);
                Pace::of(0.68).keep(up)
            }
            7 => {
                // Pushes off with the hand on the knee.
                a.travel = f.off;
                a.bend(0.78);
                a.shift.y -= 0.17;
                a.head.x -= 0.18;
                a.look = 0.5;
                a.weight = 0.55 * bone::sign(up);
                a.hands[up] = Hold::On(
                    Side {
                        m,
                        k: up,
                        x: bone::sign(up),
                    }
                    .thigh(),
                );
                a.digits[up] = Digits::cup();
                a.hang(1 - up, |h| {
                    h.out = 0.24;
                    h.elbow = 0.50;
                });
                Pace::of(1.05)
            }
            _ => {
                a.travel = f.off;
                let left = (-1.1 * x).exp();
                a.bend(0.08 + 0.05 * left);
                a.lean(0.06 * left * dizzy(4));
                a.head.x += 0.10 * left;
                a.shift.y -= 0.015 * left;
                a.look = 0.6;
                a.hang(1 - up, |h| h.out += 0.10 * left);
                Pace::of(1.10)
            }
        };
        Moment {
            step: 5 + k as u32,
            pace,
            over: false,
        }
    }
}
