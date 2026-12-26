//! One carries the other before the chest, an arm behind the back and one
//! under the knees.
//!
//! How somebody lies there depends on both builds: the side rests against
//! the chest that carries it, the arms go as far round as they are long, and
//! the head comes to lie on the shoulder. All of it hangs on the chest of the
//! one who carries, so that it rises and sways with every step.
use super::*;
use crate::{
    act::Side,
    aim::{Bent, Laid},
    marks::Spot,
};

/// How somebody lies in somebody's arms, in the model space of the one who
/// carries.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cradle {
    /// The middle of the pelvis, and how it is turned.
    pub at: Vec3,
    pub turn: Quat,
    pub legs: [Bent; 2],
    /// The chest it rests against, as that is then.
    chest: Vec3,
    chest_turn: Quat,
    curl: f32,
    neck: Vec3,
    /// How far round the back the one hand goes, to the far side.
    round: f32,
}

/// Heights at rest of the hand behind the back, and how far down the far
/// thigh the other hand holds.
const BACK: f32 = 1.255;
const KNEE: f32 = 0.84;

fn curled(a: &mut Aim, curl: f32, neck: Vec3) {
    a.waist.x += 0.6 * curl;
    a.chest.x += 0.4 * curl;
    a.neck += 0.55 * neck;
    a.head += 0.45 * neck;
}

/// Somebody who lies with the middle of the pelvis at `at`.
fn lying<'a>(who: &'a Partner, curl: f32, neck: Vec3, at: Vec3, turn: Quat) -> Shape<'a> {
    let mut a = who.stands();
    curled(&mut a, curl, neck);
    let trunk = actor::stands(&who.skeleton, &a, 0.6);
    let at = at - turn * (trunk[PELVIS].at * who.scale);
    Shape {
        who,
        trunk,
        at,
        turn,
    }
}

/// The underside of a thigh, `t` of the way down it.
fn under(s: &Skeleton, side: usize, t: f32) -> Vec3 {
    let hip = s.at(side, bone::THIGH);
    let knee = s.at(side, bone::KNEE);
    hip.lerp(knee, t) - Vec3::Z * lerp(0.080, 0.056, t)
}

/// The place on the far thigh that is held.
fn knee_spot(s: &Skeleton) -> Spot {
    Spot {
        bone: bone::of(0, bone::THIGH),
        at: under(s, 0, KNEE) - Vec3::X * 0.012,
        out: Vec3::new(-0.20, 0., -1.).normalize(),
    }
}

fn legs(back: f32, raise: f32) -> [Bent; 2] {
    // Seen from hips that lie `back`, the thighs go up from level by `raise`.
    let up = raise + FRAC_PI_2 - back;
    [
        Bent {
            thigh: Vec3::new(up + 0.05, -0.05, 0.),
            knee: 1.12,
            foot: 0.50,
        },
        Bent {
            thigh: Vec3::new(up, -0.03, 0.),
            knee: 1.26,
            foot: 0.42,
        },
    ]
}

/// How far a hand would still be from `wrist` when the upper arm goes past
/// `by` first.
fn short(own: Vec3, by: Vec3, wrist: Vec3, [upper, fore]: [f32; 2]) -> f32 {
    let elbow = own + (by - own).normalize_or(Vec3::NEG_Y) * upper;
    elbow.distance(wrist) - fore
}

pub(super) fn plan(c: &Common, a: &Partner, b: &Partner) -> Plan {
    let (sa, sb) = (a.scale, b.scale);
    let dear = if c.limp { 1. } else { smooth(c.warmth * 1.3) };
    let arms = a.skeleton.arm.each_ref().map(|r| r.lengths.map(|l| l * sa));
    let clings = b.skeleton.arm[1].lengths.iter().sum::<f32>() * sb;
    let likes: [f32; 13] = [
        0.04 * sa,
        0.985 * sa,
        0.29,
        if c.limp { 1.08 } else { 0.84 },
        if c.limp { 0.10 } else { 0.24 },
        0.06,
        if c.limp { 0.10 } else { 0.34 },
        0.30,
        // The head: forward, toward the one who carries, and laid over.
        if c.limp { -0.25 } else { 0.30 },
        0.45,
        lerp(-0.10, -0.36, dear),
        -0.11,
        0.,
    ];
    let loose = [
        0.06, 0.05, 0.10, 0.16, 0.14, 0.14, 0.12, 0.14, 0.25, 0.35, 0.20, 0.06, 0.05,
    ];
    let shoulder = |p: &Partner, k: usize| p.skeleton.at(k, bone::ARM);
    let turned = |v: &[f32; 13]| {
        Quat::from_rotation_y(FRAC_PI_2 + v[5])
            * Quat::from_rotation_x(-v[3])
            * Quat::from_rotation_y(v[4])
    };
    let neck = |v: &[f32; 13]| Vec3::new(v[8], v[9], v[10]);
    let bears = |v: &[f32; 13]| Fit {
        bend: v[11],
        lean: v[12],
        ..Fit::default()
    };
    // The side that lies against the chest.
    let side: Vec<(usize, Vec3)> = (0..10)
        .flat_map(|i| {
            let y = 0.90 + 0.049 * i as f32;
            let [front, back, wide] = b.marks.slice(y);
            let (mid, deep) = (0.5 * (front + back), 0.5 * (front - back));
            [(0.97, 0.), (0.80, 0.55), (0.80, -0.55)].map(|(w, z)| {
                (
                    part_at(&b.skeleton, y),
                    Vec3::new(w * wide, y, mid + z * deep),
                )
            })
        })
        .collect();
    let round = |one: &Shape, two: &Shape, x: f32| {
        let [_, back_z, wide] = b.marks.slice(BACK);
        let part = part_at(&b.skeleton, BACK);
        let by = two.out(part, Vec3::new(0.85 * wide, BACK, back_z - 0.045));
        let spot = back(b, x, BACK);
        let wrist = spot.at - Lies::Under.along(1.) * 0.072 + spot.out * 0.021;
        let own = one.out(CHEST, shoulder(a, 0));
        short(own, by, two.out(spot.bone, wrist), arms[0])
    };
    let cost = |v: &[f32; 13]| {
        let one = Shape::new(a, &bears(v), Vec3::ZERO, 0.);
        let q = turned(v);
        let two = lying(b, v[6], neck(v), Vec3::new(v[0], v[1], v[2]), q);
        let deep = side.iter().map(|(bone, p)| one.depth(two.out(*bone, *p)));
        let deep = deep
            .chain(one.front().map(|p| two.depth(p)))
            .fold(f32::MIN, f32::max);
        let mut sum = square((deep - 0.004) / 0.006);
        let legs = legs(v[3], v[7]);
        let s = &b.skeleton;
        let thigh = |k: usize, p: Vec3| {
            let hip = s.at(k, bone::THIGH);
            two.out(PELVIS, hip) + legs[k].turn(k, q) * ((p - hip) * sb)
        };
        for i in 0..4 {
            let hip = s.at(1, bone::THIGH);
            let p = hip.lerp(s.at(1, bone::KNEE), 0.12 + 0.24 * i as f32);
            let p = thigh(1, p) - Vec3::Z * lerp(0.082, 0.062, i as f32 / 3.) * sb;
            sum += square(one.depth(p).max(0.) / 0.008);
        }
        sum += square(round(&one, &two, -0.075).max(0.) / 0.025);
        let spot = knee_spot(s);
        let turn = legs[0].turn(0, q);
        let wrist = thigh(0, spot.at)
            + (Vec3::NEG_Z * 0.072 * sa).with_y(0.)
            + turn * spot.out * 0.021 * sa;
        let own = one.out(CHEST, shoulder(a, 1));
        let by = thigh(1, under(s, 1, 0.90)) - Vec3::Y * 0.075 - Vec3::Z * 0.05;
        sum += square(short(own, by, wrist, arms[1]).max(0.) / 0.025);
        if !c.limp {
            // The arm round the neck goes over the near shoulder.
            let own = two.out(CHEST, shoulder(b, 1));
            let over = one.out(CHEST, shoulder(a, 0) + Vec3::new(0.04, 0.075, -0.01));
            let hold = one.out(CHEST, Vec3::new(0.06, 1.40, a.marks.slice(1.40)[1] - 0.02));
            let far = own.distance(over) + over.distance(hold) - clings - 0.05;
            sum += square(far.max(0.) / 0.05);
        }
        // The head lies on the shoulder or is held near it.
        let limb = |p: Vec3, a: Vec3, b: Vec3, r: f32| {
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0., 1.);
            r - p.distance(a.lerp(b, t))
        };
        let ends = [
            one.out(CHEST, Vec3::new(-0.05, 1.45, -0.01)),
            one.out(CHEST, shoulder(a, 0) + Vec3::Y * 0.005),
        ];
        let (mut near, mut heads) = (f32::MIN, f32::MIN);
        for p in two.round() {
            near = near
                .max(one.depth(p))
                .max(limb(p, ends[0], ends[1], 0.055 * sa));
            heads = heads.max(one.in_head(p));
        }
        let rests = lerp(-0.050, 0.003, dear);
        let firm = if near > rests { 0.006 } else { 0.020 };
        sum += square((near - rests) / firm) + square((heads + 0.012).max(0.) / 0.006);
        for i in 0..13 {
            sum += square((v[i] - likes[i]) / loose[i]);
        }
        sum
    };
    let step = [
        0.03, 0.03, 0.03, 0.08, 0.08, 0.08, 0.06, 0.06, 0.1, 0.1, 0.1, 0.03, 0.03,
    ];
    let (v, _) = settle(likes, step, cost);
    let fit = bears(&v);
    let one = Shape::new(a, &fit, Vec3::ZERO, 0.);
    let two = lying(b, v[6], neck(&v), Vec3::new(v[0], v[1], v[2]), turned(&v));
    let far = (4..=16).map(|i| -0.01 * i as f32);
    let far = far.min_by(|x, y| {
        round(&one, &two, *x)
            .abs()
            .total_cmp(&round(&one, &two, *y).abs())
    });
    let chest = one.trunk[CHEST];
    let (stand, scoop) = scoop(a, b, &v, arms);
    Plan {
        apart: stand[1],
        aside: -0.5 * stand[0],
        fits: [fit, Fit::default()],
        after: [scoop, Fit::default()],
        cradle: Cradle {
            at: Vec3::new(v[0], v[1], v[2]) / sa,
            turn: turned(&v),
            legs: legs(v[3], v[7]),
            chest: chest.at,
            chest_turn: chest.turn,
            curl: v[6],
            neck: neck(&v),
            round: far.unwrap_or(-0.08),
        },
        ..Plan::default()
    }
}

/// Where the other one stands before they are picked up, to the left and in
/// front, and how somebody bends to get an arm behind their knees.
fn scoop(a: &Partner, b: &Partner, lies: &[f32; 13], arms: [[f32; 2]; 2]) -> ([f32; 2], Fit) {
    let sb = b.scale;
    let likes = [
        lies[0] + 0.05,
        lies[2] + 0.02,
        0.36,
        -0.10,
        0.30 * a.scale,
        0.10,
        0.20,
    ];
    let loose = [0.04, 0.03, 0.12, 0.08, 0.06, 0.2, 0.3];
    let fit = |v: &[f32; 7]| Fit {
        bend: v[2],
        lean: v[3],
        sink: v[4] / a.scale,
        neck: Vec3::new(v[5], v[6], 0.),
        ..Fit::default()
    };
    let cost = |v: &[f32; 7]| {
        let one = Shape::new(a, &fit(v), Vec3::ZERO, 0.);
        let there = Vec3::new(v[0], 0., v[1]);
        let two = Shape::new(b, &Fit::default(), there, FRAC_PI_2);
        // The pelvis sinks, `stands` only knows it from the shift.
        let deep = one.front().map(|p| two.depth(p)).fold(f32::MIN, f32::max);
        let head = one.round().map(|p| two.depth(p)).fold(f32::MIN, f32::max);
        let mut sum =
            square((deep - 0.002).max(0.) / 0.006) + square((head + 0.02).max(0.) / 0.008);
        let at = |p: Vec3| there + Quat::from_rotation_y(FRAC_PI_2) * (p * sb);
        let spot = knee_spot(&b.skeleton);
        let wrist = at(spot.at) - Vec3::Z * 0.06 - Vec3::X * 0.02;
        let by = at(under(&b.skeleton, 1, 0.72) + Vec3::new(0.075, 0., -0.05));
        let own = one.out(CHEST, a.skeleton.at(1, bone::ARM));
        sum += square(short(own, by, wrist, arms[1]).max(0.) / 0.02);
        for i in 0..7 {
            sum += square((v[i] - likes[i]) / loose[i]);
        }
        sum
    };
    let (v, _) = settle(likes, [0.03, 0.03, 0.08, 0.05, 0.05, 0.1, 0.1], cost);
    ([v[0], v[1]], fit(&v))
}

/// Seconds after which what happens: the knees are taken hold of, the feet
/// leave the ground, and it is done.
const KNEES: f32 = 0.55;
const LIFT: f32 = 1.32;
const LIFTS: f32 = 1.05;
/// The feet are down again after so long, and the arms let go.
const DOWN: f32 = 1.05;

impl Plan {
    /// Where somebody who is carried has their root, and what they face: they
    /// go wherever the one who carries goes.
    pub fn carried(&self, root: Vec3, facing: f32) -> (Vec3, f32) {
        let by = Vec3::new(-2. * self.aside, 0., self.apart);
        (
            root + Quat::from_rotation_y(facing) * by,
            facing + FRAC_PI_2,
        )
    }
}

impl Common {
    /// Whether the one who is carried does not stand on their own feet.
    pub fn aloft(&self) -> bool {
        self.deed == Deed::Carry && self.age > LIFT - 0.1 && self.parting() < DOWN
    }
}

pub(super) fn play(w: &With, me: &Me, seen: &Seen, a: &mut Aim) -> Moment {
    let (c, plan, t) = (&w.common, w.plan, w.common.age);
    let out = c.parting();
    let step = if out >= DOWN + 0.55 {
        7
    } else if out >= DOWN + 0.10 {
        6
    } else if out >= 0. {
        5
    } else if t >= LIFT {
        3
    } else if t >= KNEES {
        2
    } else {
        1
    };
    if w.part == 0 {
        bears(w, me, seen, a, step)
    } else {
        borne(plan, w, me, seen, a, step)
    };
    let pace = match (w.part, step) {
        (0, 1) => Pace::of(0.60).hand(0, 0.02, 0.52).hand(1, 0.1, 0.6),
        (0, 2) => Pace::of(0.78).keep(0).hand(1, 0.05, 0.66),
        (0, 3) => Pace::of(LIFTS).keep(0).keep(1),
        (0, 5) => Pace::of(0.95).keep(0).keep(1),
        (0, 6) => Pace::of(0.85).hand(0, 0., 0.45),
        (_, 1 | 2 | 5 | 6) if c.limp => Pace::of(0.85).hips(0., 0.85).trunk(0., 0.85),
        (_, 1) => Pace::of(0.70).hand(1, 0.10, 0.62).hand(0, 0.2, 0.7),
        (_, 2) => Pace::of(0.70).keep(1).hand(0, 0.10, 0.6),
        (_, 3) => Pace::of(LIFTS)
            .hips(0., LIFTS)
            .trunk(0.05, 0.9)
            .keep(1)
            .hand(0, 0.25, 0.75),
        (_, 5) => Pace::of(0.9)
            .hips(0.05, DOWN - 0.05)
            .keep(1)
            .hand(0, 0.05, 0.8),
        _ => Pace::of(0.85),
    };
    Moment {
        step,
        pace,
        over: out > DOWN + 0.9,
    }
}

/// The one who carries.
fn bears(w: &With, me: &Me, seen: &Seen, a: &mut Aim, step: u32) {
    let plan = w.plan;
    let b = seen.who;
    match step {
        1 => {
            let f = Fit {
                sink: 0.35 * plan.after[0].sink,
                ..plan.after[0]
            };
            Fit {
                bend: 0.5 * f.bend,
                lean: 0.5 * f.lean,
                ..f
            }
            .hold(a);
        }
        2 => plan.after[0].hold(a),
        5 => {
            let f = plan.after[0];
            Fit {
                sink: 0.80 * f.sink,
                bend: 0.9 * f.bend,
                ..f
            }
            .hold(a);
        }
        3 => {
            plan.fits[0].hold(a);
            // Subtle bracing sway when the target struggles against the hold.
            if w.common.resisted {
                let t = w.common.age;
                a.twist(0.05 * (t * 3.4).sin());
                a.lean(0.03 * (t * 2.6).cos());
            }
            // The eyes are free for the way, or for the one in the arms.
            a.look = 0.75;
        }
        6 => {
            // The arm comes back to them from her back, and does not slide
            // down along her.
            let at = Vec3::new(-0.25, 1.09, 0.20);
            let hold = Contact::free(at, Vec3::new(0.35, -0.30, 0.90), Vec3::new(0.80, -0.60, 0.));
            a.hands[0] = Hold::On(hold.elbow(-0.60, -0.60, -0.55, 0.8));
            a.digits[0] = Digits::loose();
            return;
        }
        _ => return,
    }
    let side = back(b, plan.cradle.round, BACK);
    a.hands[0] = Hold::On(
        seen.on(side, Lies::Under.along(1.), Touch::Palm)
            .elbow(-0.80, -0.55, 0.25, 0.7),
    );
    a.digits[0] = Digits::wrap();
    a.first = 0;
    if step >= 2 {
        let hold = seen.on(
            knee_spot(&b.skeleton),
            Vec3::new(-0.95, 0.10, 0.),
            Touch::Palm,
        );
        a.hands[1] = Hold::On(hold.elbow(0.55, -0.75, 0.10, 0.7));
        a.digits[1] = Digits::wrap();
    }
    let _ = me;
}

/// The one who is carried.
fn borne(plan: &Plan, w: &With, me: &Me, seen: &Seen, a: &mut Aim, step: u32) {
    let c = &w.common;
    let r = &plan.cradle;
    let who = seen.who;
    let t = c.age;
    if c.resisted && !c.limp {
        if step <= 2 {
            a.bend(-0.12);
            a.twist(0.22 * (t * 4.0).sin());
            a.shrug(0.08, 0.14);
            a.look = 0.9;
            // Carrier stands on the target's left (+X): left arm pushes their near shoulder,
            // right arm braces defensively instead of reaching behind the back.
            let near_shoulder = Spot {
                bone: CHEST,
                at: who.skeleton.at(1, bone::ARM) + Vec3::new(0.03, 0.04, 0.06),
                out: Vec3::new(0.55, 0.60, 0.58).normalize(),
            };
            a.hands[1] = Hold::On(
                seen.on(
                    near_shoulder,
                    Vec3::new(-0.45, 0.65, -0.61).normalize(),
                    Touch::Palm,
                )
                .gap(0.02)
                .elbow(0.65, -0.45, 0.20, 0.8),
            );
            a.digits[1] = Digits::flat();
            a.hands[0] = Hold::Hang(Hang {
                forward: 0.55 + 0.16 * (t * 4.5).sin(),
                out: 0.42,
                inward: -0.05,
                elbow: 1.00,
                roll: 0.20,
                wrist: [-0.12, 0.0],
                plumb: 0.35,
            });
            a.digits[0] = Digits::splay();
            return;
        }
        if step == 3 {
            let chest = &who.joints.all[CHEST];
            let by = Quat::IDENTITY.slerp((chest.turn * r.chest_turn.inverse()).normalize(), 0.75);
            let at = chest.at + by * (r.at - r.chest);
            let mut legs = r.legs;
            for (k, leg) in legs.iter_mut().enumerate() {
                let phase = 5.2 * t + if k == 0 { 0.0 } else { PI };
                leg.thigh.x += 0.32 * phase.sin();
                leg.knee = (leg.knee + 0.42 * (phase + 0.7).cos()).clamp(0.2, 2.0);
                leg.foot += 0.35 * phase.sin();
            }
            a.laid = Some(Laid {
                at: seen.place(at),
                turn: (seen.turn * by * r.turn).normalize(),
                legs,
                much: [1.; 2],
            });
            a.weight = 0.;
            curled(a, r.curl * 0.65, r.neck);
            a.waist.y += 0.24 * (t * 3.4).sin();
            a.chest.x -= 0.14 + 0.08 * (t * 4.1).cos();
            a.head += Vec3::new(-0.14, 0.34 * (t * 2.9).sin(), 0.16 * (t * 2.2).cos());
            a.look = 0.9;
            // Both hands push & beat against the carrier's chest/shoulder without crossing.
            let wave = (t * 4.6).sin();
            let lat = (t * 3.1).cos();
            let right_spot = Spot {
                bone: CHEST,
                at: who.marks.heart.at + Vec3::new(0.03 * lat, 0.03 * wave, 0.0),
                out: who.marks.heart.out,
            };
            a.hands[0] = Hold::On(
                seen.on(
                    right_spot,
                    Vec3::new(0.62, 0.76, 0.18).normalize(),
                    Touch::Palm,
                )
                .gap(0.015 + 0.055 * wave.max(0.))
                .elbow(-0.60, -0.72, 0.18, 0.8),
            );
            a.digits[0] = if wave > 0.2 {
                Digits::flat()
            } else {
                Digits::wrap()
            };
            let flail = (t * 4.8 + 1.8).sin();
            a.hands[1] = Hold::Hang(Hang {
                forward: 0.78 + 0.16 * flail,
                out: 0.18 + 0.08 * (t * 3.3).cos(),
                inward: -0.08,
                elbow: 1.05 - 0.22 * flail,
                roll: -0.20,
                wrist: [-0.18, 0.0],
                plumb: 0.20,
            });
            a.digits[1] = if flail > 0.2 {
                Digits::splay()
            } else {
                Digits::flat()
            };
            return;
        }
        if step == 5 {
            a.bend(-0.12);
            a.shrug(0.07, 0.14);
            a.look = 1.0;
            let near_shoulder = Spot {
                bone: CHEST,
                at: who.skeleton.at(1, bone::ARM) + Vec3::new(0.03, 0.04, 0.06),
                out: Vec3::new(0.55, 0.60, 0.58).normalize(),
            };
            a.hands[1] = Hold::On(
                seen.on(
                    near_shoulder,
                    Vec3::new(-0.45, 0.65, -0.61).normalize(),
                    Touch::Palm,
                )
                .gap(0.06)
                .elbow(0.65, -0.45, 0.20, 0.8),
            );
            a.digits[1] = Digits::flat();
            a.hands[0] = Hold::Hang(Hang {
                forward: 0.55 + 0.16 * (t * 4.5).sin(),
                out: 0.42,
                inward: -0.05,
                elbow: 1.00,
                roll: 0.20,
                wrist: [-0.12, 0.0],
                plumb: 0.35,
            });
            a.digits[0] = Digits::splay();
            return;
        }
    }
    if c.limp {
        let ground_laid = || {
            let ground_at = Vec3::new(r.at.x, 0.14 * who.scale, r.at.z);
            Laid {
                at: seen.place(ground_at),
                turn: (seen.turn * r.turn).normalize(),
                legs: [
                    Bent {
                        thigh: Vec3::new(0.25, -0.06, 0.),
                        knee: 0.35,
                        foot: 0.25,
                    },
                    Bent {
                        thigh: Vec3::new(0.18, 0.08, 0.),
                        knee: 0.25,
                        foot: 0.20,
                    },
                ],
                much: [1., 1.],
            }
        };
        if step == 3 {
            let chest = &who.joints.all[CHEST];
            let by = Quat::IDENTITY.slerp((chest.turn * r.chest_turn.inverse()).normalize(), 0.75);
            let at = chest.at + by * (r.at - r.chest);
            a.laid = Some(Laid {
                at: seen.place(at),
                turn: (seen.turn * by * r.turn).normalize(),
                legs: r.legs,
                much: [1.; 2],
            });
            a.weight = 0.;
            curled(a, r.curl, r.neck);
            a.look = 0.;
            a.hands[0] = Hold::Hang(Hang {
                forward: 0.02,
                out: 0.10,
                elbow: 0.22,
                plumb: 1.,
                ..Hang::default()
            });
            a.hands[1] = Hold::Hang(Hang {
                forward: 0.22,
                out: 0.08,
                inward: 0.08,
                elbow: 0.35,
                roll: 0.25,
                wrist: [0.15, 0.0],
                plumb: 0.85,
            });
            a.digits = [Digits::loose(); 2];
        } else {
            a.laid = Some(ground_laid());
            a.weight = 0.;
            curled(a, 0.08, Vec3::new(-0.18, 0.10, -0.10));
            a.look = 0.;
            let limp_arm = Hold::Hang(Hang {
                forward: 0.05,
                out: 0.18,
                inward: 0.0,
                elbow: 0.28,
                roll: 0.15,
                wrist: [0.10, 0.],
                plumb: 1.0,
            });
            a.hands = [limp_arm; 2];
            a.digits = [Digits::loose(); 2];
        }
        return;
    }
    if step == 3 {
        let chest = &who.joints.all[CHEST];
        // The arms take the edge off what the chest does.
        let by = Quat::IDENTITY.slerp((chest.turn * r.chest_turn.inverse()).normalize(), 0.75);
        let at = chest.at + by * (r.at - r.chest);
        let mut legs = r.legs;
        let walk = smooth(who.gait.amount) * (who.gait.speed / 1.2).min(1.2);
        for (k, leg) in legs.iter_mut().enumerate() {
            leg.knee += 0.055 * walk * (TAU * (2. * who.gait.beat - 0.12 * k as f32)).sin();
        }
        a.laid = Some(Laid {
            at: seen.place(at),
            turn: (seen.turn * by * r.turn).normalize(),
            legs,
            much: [1.; 2],
        });
        a.weight = 0.;
        curled(a, r.curl, r.neck);
        a.look = 0.42;
    } else if step == 2 {
        a.bend(-0.06);
        a.look = 0.5;
    }
    if step <= 5 {
        // Round the neck, to the far shoulder.
        let z = who.marks.slice(1.40)[1];
        let spot = Spot {
            bone: CHEST,
            at: Vec3::new(0.085, 1.415, z + 0.020),
            out: Vec3::new(0.15, 0.55, -0.80).normalize(),
        };
        let hold = seen.on(spot, Vec3::new(0.93, -0.30, 0.), Touch::Palm);
        a.hands[1] = Hold::On(hold.elbow(0.75, 0.55, 0.25, 0.7));
        a.digits[1] = Digits::wrap();
        a.first = 1;
    }
    if step == 3 {
        let hold = seen.on(who.marks.heart, Vec3::new(0.75, 0.62, 0.), Touch::Palm);
        a.hands[0] = Hold::On(hold.elbow(-0.55, -0.80, 0.10, 0.7));
        a.digits[0] = Digits::loose();
    } else if step == 5 {
        // Before the belly, while the feet look for the ground.
        let own = Side {
            m: me.marks,
            k: 0,
            x: -1.,
        };
        a.hands[0] = Hold::On(own.belly().gap(0.03));
        a.digits[0] = Digits::loose();
    }
    let _ = me;
}
