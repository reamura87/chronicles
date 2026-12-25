//! One goes at another with a knife. It is drawn from behind the hip, held
//! low, and driven home from the legs up, while the free hand has hold of a
//! shoulder. The other sees it too late, if at all: the trunk folds round
//! the place or arches away from it, one hand grabs the wrist that did it
//! and the other goes to the wound.
//!
//! Only the two bodies are here. What bleeds, and who dies of it, is for the
//! game to say.
use super::*;
use crate::ail::{self, Arms, Place};

/// How far the blade stands out of the fist, and how much of it goes in: a
/// trunk is deeper than a limb.
pub const BLADE: f32 = 0.150;
const GUARD: f32 = 0.055;
const DEEP: f32 = 0.115;
const SHALLOW: f32 = 0.055;
/// The knife lies across the palm, turned so far from the way the fingers of
/// a flat hand would point toward the thumb.
const ACROSS: f32 = 0.72;
/// How much farther down somebody goes to reach a leg: the bend, radians, and
/// the knees, metres.
const LOW: [f32; 2] = [0.36, 0.11];
/// The hand that holds it.
pub const ARMED: usize = 0;

/// When everything happens, in seconds since the two were near enough.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thrust {
    /// The knife is out from behind the back.
    pub drawn: f32,
    pub cocked: f32,
    pub goes: f32,
    /// The blade is in, and out again.
    pub hit: f32,
    pub pulls: f32,
    pub free: f32,
    pub ends: f32,
}

impl Thrust {
    pub fn of(c: &Common) -> Self {
        let hit = 1.52;
        let pulls = hit + 0.75 + 0.45 * c.u(21);
        Self {
            drawn: 0.44,
            cocked: 0.62,
            goes: hit - 0.36,
            hit,
            pulls,
            free: pulls + 0.16,
            ends: pulls + 1.75,
        }
    }
}

/// The knife in a hand: where its handle is and which way the blade points,
/// in the space of the joints.
pub fn knife(s: &Skeleton, joints: &Joints) -> (Vec3, Vec3, Vec3) {
    let hand = &joints.all[bone::of(ARMED, bone::HAND)];
    let p = &s.palm[ARMED];
    let (sn, cs) = ACROSS.sin_cos();
    let at = hand.at + hand.turn * (p.along * 0.072 + p.face * 0.021);
    let way = hand.turn * (p.along * cs + p.thumb * sn);
    (at, way.normalize(), hand.turn * p.face)
}

/// Where it goes in, in the rest space of the one it goes into.
pub fn wound(s: &Skeleton, m: &Marks, place: Place) -> Spot {
    match place {
        Place::Head | Place::Chest => m.heart.by(0.018, -0.045, 0.),
        Place::Belly => m.belly.by(0.030, 0.010, 0.),
        Place::Back => {
            let (x, y) = (-0.055, 1.17);
            let (z, fall) = m.rear(x, y);
            Spot {
                bone: part_at(s, y),
                at: Vec3::new(x, y, z),
                out: Vec3::new(-fall, 0., -1.).normalize(),
            }
        }
        Place::Arm(k) => m.sleeve[k],
        Place::Leg(k) => m.thigh[k],
    }
}

impl Common {
    fn wounded(&self) -> Place {
        self.place.unwrap_or(Place::Belly)
    }

    fn behind(&self) -> bool {
        self.deed == Deed::Stab && self.wounded() == Place::Back
    }
}

/// How far each is turned from facing the other: nobody is stabbed in the
/// back who sees it coming.
pub(super) fn turned(c: &Common) -> [f32; 2] {
    [0., if c.behind() { PI } else { 0. }]
}

pub(super) fn plan(c: &Common, a: &Partner, b: &Partner) -> Plan {
    let place = c.wounded();
    let limb = matches!(place, Place::Arm(_) | Place::Leg(_));
    let low = f32::from(u8::from(matches!(place, Place::Leg(_))));
    // As far as an arm that is nearly straight carries the point, from the
    // shoulder of somebody who leans into it: one that is folded up has
    // nothing left to thrust with.
    let leans = Fit {
        bend: 0.20 + LOW[0] * low,
        sink: 0.030 + LOW[1] * low,
        ..Fit::default()
    };
    let one = Shape::new(a, &leans, Vec3::ZERO, 0.);
    let two = Shape::new(b, &Fit::default(), Vec3::ZERO, PI + turned(c)[1]);
    let shoulder = one.out(CHEST, a.skeleton.at(ARMED, bone::ARM)) + Vec3::Z * 0.055 * a.scale;
    let hole = wound(&b.skeleton, &b.marks, place);
    let bone = if hole.bone < CORE { hole.bone } else { PELVIS };
    let hole = two.out(bone, hole.at);
    let arm: f32 = a.skeleton.arm[ARMED].lengths.iter().sum();
    let deep = if limb { SHALLOW } else { DEEP };
    let far = (0.86 * arm + 0.060) * a.scale + 0.92 * (GUARD + BLADE - deep);
    let off = (hole - shoulder).with_z(0.).length();
    let level = (far * far - off * off).max(0.).sqrt();
    // What is on the far side is brought nearer by a step aside.
    let aside = match place {
        Place::Arm(0) => 0.085,
        Place::Leg(0) => 0.050,
        _ => 0.,
    };
    Plan {
        aside,
        apart: (level + shoulder.z - hole.z).max(touching(a, b) + (0.30 + 0.08 * low) * a.scale),
        ..Plan::default()
    }
}

/// How hard the blade shakes them at `t` seconds after it went in.
fn jolt(t: f32) -> f32 {
    swell(t, 0., 0.07, 0.10, 0.55)
}

pub(super) fn play(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    if w.part == 0 {
        strikes(w, me, seen, a, sh)
    } else {
        suffers(w, me, seen, a, sh)
    }
}

fn strikes(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let b = Thrust::of(c);
    let place = c.wounded();
    let (f, l) = seen.line();
    let own = |k: u64| unit(me.own ^ c.seed, 120 + k);
    let step = match t {
        t if t < b.drawn => 1,
        t if t < b.goes => 2,
        t if t < b.pulls => 3,
        t if t < b.free + 0.10 => 4,
        t if t < b.free + 0.75 => 5,
        _ => 6,
    };
    // Which way it goes in: forward, a little up and across the body.
    let up = match place {
        Place::Chest | Place::Head => 0.42,
        Place::Leg(_) => -0.55,
        Place::Arm(_) => 0.10,
        _ => 0.24,
    };
    let across = match place {
        Place::Arm(0) => -0.30,
        Place::Arm(_) => 0.35,
        _ => 0.12,
    };
    let into = (f + Vec3::Y * up + l * across).normalize();
    // The handle at `at` with the blade along `way`, the thumb on top.
    let holds = |at: Vec3, way: Vec3, elbow: Vec3, firm: f32| {
        let top = (Vec3::Y - way * way.y).normalize_or(Vec3::Y);
        let face = top.cross(way).normalize();
        let (sn, cs) = ACROSS.sin_cos();
        let spot = Spot {
            bone: OPEN,
            at,
            out: -face,
        };
        Hold::On(
            Contact::new(spot, way * cs - top * sn, Touch::Palm)
                .gap(0.)
                .elbow(elbow.x, elbow.y, elbow.z, firm),
        )
    };
    let (hit, _) =
        wound(&seen.who.skeleton, &seen.who.marks, place).now(&seen.who.skeleton, &seen.who.joints);
    let hit = seen.place(hit);
    let limb = matches!(place, Place::Arm(_) | Place::Leg(_));
    let deep = if limb { SHALLOW } else { DEEP };
    let short = (GUARD + BLADE - deep) / me.scale;
    // The free hand has hold of the shoulder on its side.
    let grabs = |digits: &mut Digits| {
        let k = if c.behind() { 1 } else { 0 };
        let at = seen.who.skeleton.at(k, bone::ARM);
        let sx = bone::sign(k);
        let back = if c.behind() { -1. } else { 1. };
        let spot = Spot {
            bone: CHEST,
            at: at + Vec3::new(0.012 * sx, 0.048, 0.012 * back),
            out: Vec3::new(0.25 * sx, 0.90, 0.35 * back).normalize(),
        };
        *digits = Digits::wrap();
        Hold::On(
            seen.on(spot, Vec3::new(0.15 * sx, 0.15, -0.98 * back), Touch::Palm)
                .gap(0.003)
                .elbow(0.66, -0.74, 0.05, 1.0),
        )
    };
    a.first = ARMED;
    a.toward += 0.25;
    a.look = 0.95;
    a.digits[ARMED] = Digits::fist();
    // Behind the place it is meant for, as far as the own side lets the hand.
    let ready = hit - into * (short + 0.30);
    let ready = Vec3::new(
        ready.x.clamp(-0.30, -0.17),
        ready.y.clamp(0.86, 1.10),
        ready.z.clamp(-0.02, 0.06),
    );
    let low = f32::from(u8::from(matches!(place, Place::Leg(_))));
    // Shoulders and hips wind up and are let go.
    let wind = |a: &mut Aim, much: f32| {
        a.twist(-0.30 * much);
        a.pelvis.y -= 0.10 * much;
        a.girdle[ARMED][1] -= 0.10 * much;
    };
    a.feet[1].y += 0.13;
    a.feet[0].y -= 0.10;
    match step {
        1 => {
            // Behind the hip, where nobody sees it.
            let (x, y) = (-0.105, 1.00);
            let (z, _) = me.marks.rear(x, y);
            let spot = Spot {
                bone: PELVIS,
                at: Vec3::new(x, y, z - 0.012),
                out: Vec3::new(-0.35, 0., -0.93).normalize(),
            };
            a.hands[ARMED] = Hold::On(
                Contact::new(spot, Vec3::new(0.80, -0.55, 0.), Touch::Palm)
                    .gap(0.012)
                    .elbow(-0.62, -0.30, -0.72, 0.8),
            );
            a.digits[ARMED] = Digits::cup();
            wind(a, 0.45);
            a.head.x += 0.05;
        }
        2 => {
            wind(a, 1.);
            a.bend(0.10);
            a.shift.y -= 0.022;
            a.head.x += 0.06;
            let way = (hit - ready).normalize_or(f);
            let way = way.lerp(f, 0.4).normalize();
            a.hands[ARMED] = holds(ready, way, Vec3::new(-0.35, -0.45, -0.82), 1.0);
            if t > b.cocked {
                a.hands[1] = grabs(&mut a.digits[1]);
            }
            sh.breath += 0.25 * smooth((t - b.cocked) / 0.4);
        }
        3 => {
            let x = t - b.hit;
            // The whole weight goes after it, then it is held there.
            wind(a, -0.75);
            a.bend(0.20 + LOW[0] * low);
            a.weight = 0.55;
            a.shift.z += 0.055;
            a.shift.y -= 0.030 + LOW[1] * low;
            a.neck.x += 0.05;
            let again = swell(x, 0.32, 0.16, 0.52, 0.30);
            let at = hit - into * (short - 0.016 * again) + Vec3::Y * 0.006 * again;
            a.hands[ARMED] = holds(at, into, Vec3::new(-0.45, -0.72, -0.52), 1.2);
            a.hands[1] = grabs(&mut a.digits[1]);
            sh.chest.x += 0.05 * jolt(x) + 0.03 * again;
            sh.head.x += 0.04 * jolt(x);
            // Arms that strain tremble.
            let shiver = 0.004 * smooth(x / 0.2);
            sh.chest.y += shiver * (TAU * 7.3 * t).sin();
            sh.breath += 0.20 * (1. - smooth(x / 0.5));
        }
        4 => {
            wind(a, 0.70);
            a.bend(0.08);
            let at = hit - into * (short + 0.26);
            a.hands[ARMED] = holds(at, into, Vec3::new(-0.42, -0.62, -0.66), 1.1);
            a.hands[1] = grabs(&mut a.digits[1]);
        }
        _ => {
            // They stand there with it, and look at what they have done.
            let calm = if step == 6 { 1. } else { 0. };
            a.bend(0.09 - 0.04 * calm);
            a.shrug(0.035 - 0.03 * calm, 0.06);
            a.head.x += 0.06 + 0.14 * calm * own(1);
            let at = Vec3::new(-0.265, 0.80, 0.10);
            let way = (f * 0.80 - Vec3::Y * 0.55 + l * 0.10).normalize();
            a.hands[ARMED] = if step == 5 {
                holds(
                    at + Vec3::Y * 0.14,
                    way,
                    Vec3::new(-0.45, -0.85, -0.25),
                    0.6,
                )
            } else {
                Hold::Hang(Hang {
                    forward: 0.10,
                    out: 0.16,
                    elbow: 0.42,
                    ..Hang::default()
                })
            };
            a.digits[1] = Digits::loose();
            sh.breath += 0.35 * swell(t, b.free + 0.30, 0.8, b.free + 1.1, 1.0);
        }
    }
    let pace = match step {
        1 => Pace::of(0.42).hand(ARMED, 0., 0.42),
        2 => Pace::of(0.54).hand(ARMED, 0., 0.54).hand(1, 0., 0.60),
        3 => Pace::of(0.30)
            .hips(0., 0.30)
            .trunk(0., 0.30)
            .hand(ARMED, 0., 0.33)
            .keep(1),
        4 => Pace::of(0.30).hand(ARMED, 0., 0.24).keep(1),
        5 => Pace::of(0.75).hand(1, 0., 0.60),
        _ => Pace::of(1.10),
    };
    Moment {
        step,
        pace,
        over: t > b.ends,
    }
}

fn suffers(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let b = Thrust::of(c);
    let place = c.wounded();
    let own = |k: u64| unit(me.own ^ c.seed, 140 + k);
    let behind = c.behind();
    // Some see it a moment sooner.
    let sees = b.goes - 0.30 + 0.14 * own(0);
    let step = match t {
        t if t < sees || behind && t < b.hit => 0,
        t if t < b.hit => 1,
        t if t < b.pulls => 2,
        t if t < b.free + 0.55 => 3,
        _ => 4,
    };
    let x = t - b.hit;
    let arms = Arms::seen(me.skeleton, me.joints);
    let to = place.side(me.own);
    // The hand that goes to the wound, and the one that grabs.
    let holds = match place {
        Place::Arm(k) => 1 - k,
        Place::Leg(k) => k,
        Place::Back => usize::from(to > 0.),
        _ => 1,
    };
    let guards = |a: &mut Aim, k: usize| {
        a.hands[k] = Hold::On(ail::guard(place, (me.marks, &arms), k, me.own, false));
        a.digits[k] = Digits::cup().lerp(&Digits::fist(), 0.18);
    };
    // How the body takes it, and how much of that is left.
    let folds = |a: &mut Aim, much: f32| match place {
        Place::Back => {
            a.waist.x -= 0.16 * much;
            a.chest.x -= 0.20 * much;
            a.neck.x -= 0.10 * much;
            a.head.x -= 0.20 * much;
            a.shift.z += 0.045 * much;
            a.shrug(0.10 * much, -0.16 * much);
        }
        Place::Arm(k) => {
            a.twist(0.20 * bone::sign(k) * much);
            a.lean(-0.07 * bone::sign(k) * much).bend(0.16 * much);
            a.girdle[k][0] += 0.10 * much;
        }
        Place::Leg(k) => {
            a.bend(0.40 * much).lean(0.05 * bone::sign(k) * much);
            a.weight = -0.75 * bone::sign(k) * much;
            a.shift.y -= 0.045 * much;
        }
        _ => {
            let low = f32::from(u8::from(place == Place::Belly));
            a.bend((0.26 + 0.16 * low) * much).lean(-0.05 * to * much);
            a.shift.z -= (0.035 + 0.025 * low) * much;
            a.shift.y -= (0.030 + 0.020 * low) * much;
            a.shrug(0.07 * much, 0.16 * much);
            a.head.x -= 0.10 * much;
        }
    };
    a.look = 0.85;
    match step {
        1 => {
            // Too late: they draw back and the hands come up.
            a.bend(-0.07);
            a.toward -= 0.35;
            a.shrug(0.07, 0.06);
            a.head.x -= 0.05;
            for k in (0..2).filter(|k| place != Place::Arm(*k)) {
                a.hands[k] = Hold::Hang(Hang {
                    forward: 0.42,
                    out: 0.22,
                    elbow: 1.25,
                    roll: 0.2,
                    wrist: [-0.35, 0.],
                    ..Hang::default()
                });
                a.digits[k] = Digits::give();
            }
            sh.breath += 0.35;
        }
        2 => {
            folds(a, 1.);
            a.look = 0.55 + 0.4 * smooth((x - 0.25) / 0.4);
            if behind {
                for k in 0..2 {
                    a.hands[k] = Hold::Hang(Hang {
                        forward: 0.30 - 0.25 * f32::from(u8::from(k == holds)),
                        out: 0.55,
                        inward: -0.1,
                        elbow: 0.95,
                        ..Hang::default()
                    });
                    a.digits[k] = Digits::give();
                }
            } else {
                guards(a, holds);
                let grips = 1 - holds;
                if !matches!(place, Place::Arm(k) if k == grips) {
                    // The wrist that did it.
                    let who = seen.who;
                    let spot = who.marks.forearm[ARMED];
                    let long =
                        who.skeleton.at(ARMED, bone::HAND) - who.skeleton.at(ARMED, bone::ELBOW);
                    let spot = spot.by(long.x * 0.22, long.y * 0.22, long.z * 0.22);
                    let sx = bone::sign(grips);
                    a.hands[grips] = Hold::On(
                        seen.on(spot, Vec3::new(0.95, 0.10, 0.30), Touch::Palm)
                            .gap(0.004)
                            .elbow(0.80 * sx, -0.60, 0., 0.9),
                    );
                    a.digits[grips] = Digits::wrap();
                }
                a.first = grips;
            }
            let hold = 1. - smooth((x - 0.5) / 0.5);
            sh.breath += 0.30 * hold;
        }
        3 => {
            // Out again: that hurts once more, and the knees give.
            folds(a, 1.12);
            a.shift.y -= 0.030;
            a.head.x += 0.16;
            a.look = 0.25;
            guards(a, holds);
            if !matches!(place, Place::Arm(_) | Place::Back) {
                guards(a, 1 - holds);
            }
        }
        4 => {
            folds(a, 0.85);
            a.shift.y -= 0.018;
            a.head.x += 0.10;
            a.look = 0.60;
            guards(a, holds);
        }
        _ => {}
    }
    // Twice it goes right through them.
    let back = if behind { -1. } else { 1. };
    let shock = jolt(x) + 0.75 * jolt(t - b.pulls);
    sh.waist.x += 0.09 * back * shock;
    sh.chest.x += 0.07 * back * shock;
    sh.head.x += 0.13 * back * shock;
    sh.shift.z -= 0.030 * back * shock;
    sh.shift.y -= 0.014 * shock;
    let trembles = smooth(x / 0.3) * 0.006;
    sh.head.z += trembles * (TAU * 6.1 * t).sin();
    sh.chest.y += 0.6 * trembles * (TAU * 5.3 * t).sin();
    let pace = match step {
        0 => Pace::of(0.9),
        1 => Pace::of(0.42).hand(0, 0.02, 0.36).hand(1, 0.05, 0.36),
        2 => Pace::of(0.34)
            .trunk(0., 0.24)
            .head(0.05, 0.34)
            .hand(holds, 0.06, 0.32)
            .hand(1 - holds, 0.10, 0.34),
        3 => Pace::of(0.40)
            .hand(holds, 0.05, 0.40)
            .hand(1 - holds, 0.02, 0.42),
        _ => Pace::of(0.90).keep(holds),
    };
    Moment {
        step,
        pace,
        over: t > b.free + 1.10,
    }
}
