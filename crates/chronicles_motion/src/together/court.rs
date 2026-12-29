//! What two do on the way from acquaintance to marriage: palms clap, little
//! fingers make a promise, a flower changes hands, somebody goes down on one
//! knee, two hold both hands and say it, and dance.
//!
//! Nobody is taken hold of here. One offers and the other comes to it a
//! little later, so there is always a moment in which the offer hangs in the
//! air.
use super::*;
use glam::Vec2;

/// The hands that meet, as one of the two sees it: `own` is where this one
/// would hold hand `k`, and the other the opposite one.
fn between(seen: &Seen, own: Vec3) -> Vec3 {
    let mirror = Vec3::new(-own.x, own.y, own.z);
    0.5 * (own + seen.place(mirror))
}

/// Something light that is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gift {
    Flower,
    Ring,
}

/// Seconds at which a flower and a ring change hands.
const TAKEN: f32 = 2.45;
const WORN: f32 = 4.55;
/// Down on the knee, the hand asked for, and up again.
const KNEELS: f32 = 1.25;
const GIVES: f32 = 3.05;
const RISES: f32 = 5.15;
/// The one who is led turns once under the raised hands.
const TWIRL: [f32; 2] = [4.6, 2.3];
/// Radians a second two who dance go round each other.
const ROUND: f32 = 0.30;

/// Where a gift is: in whose keeping, and how it is held there, in the model
/// space of `part`. The size goes to nothing as it is put away.
pub fn gift(
    c: &Common,
    part: usize,
    s: &Skeleton,
    joints: &Joints,
) -> Option<(Gift, Vec3, Vec3, Vec3, f32)> {
    let (gift, keeper) = match c.deed {
        _ if c.resisted => return None,
        Deed::Flower => (Gift::Flower, usize::from(c.age >= TAKEN)),
        Deed::Ring => (Gift::Ring, usize::from(c.age >= WORN)),
        _ => return None,
    };
    if keeper != part {
        return None;
    }
    let side = usize::from(gift == Gift::Ring && part == 1);
    let hand = &joints.all[bone::of(side, bone::HAND)];
    let p = &s.palm[side];
    let shown = smooth((c.age - 0.45) / 0.25) * (1. - smooth((c.parting() - 0.35) / 0.35));
    let (at, up, along) = match (gift, part) {
        // Upright in the closed fingers, the bloom above the thumb.
        // Whoever takes it does so above the other's hand, and it goes on
        // looking the same way.
        (Gift::Flower, _) => {
            let (low, way) = [(0., 1.), (HIGHER, -1.)][part];
            let grip = p.along * 0.072 + p.face * 0.021 - p.thumb * low;
            (
                hand.at + hand.turn * grip,
                hand.turn * p.thumb,
                hand.turn * p.along * way,
            )
        }
        (Gift::Ring, 0) => {
            // Between the tips of finger and thumb, the stone away from them.
            let [thumb, index] = [0, 1].map(|f| tip(joints, side, f));
            let grip = 0.5 * (thumb + index);
            let up = (grip - hand.at).normalize_or(Vec3::Y);
            let across = (index - thumb).reject_from(up).normalize_or(Vec3::X);
            (grip + up * BAND, up, across)
        }
        (Gift::Ring, _) => {
            let (at, along) = ring_finger(joints);
            (at, hand.turn * -p.face, along)
        }
    };
    Some((gift, at, up, along, shown))
}

/// How much higher up the stem a flower is taken than it was held.
const HIGHER: f32 = 0.080;

/// From the middle of the palm to where finger and thumb meet: along the
/// hand, toward the thumb, and away from the palm.
const PINCH: Vec3 = Vec3::new(0.036, 0.034, 0.030);

/// The inside of the ring.
const BAND: f32 = 0.0103;

/// The end of a finger, where it presses something.
fn tip(joints: &Joints, side: usize, f: usize) -> Vec3 {
    let [a, b] = [1, 2].map(|k| joints.all[bone::finger(side, f, k)].at);
    b + (b - a).normalize_or_zero() * 0.016
}

/// Where the ring is worn, on the left hand, and which way the finger goes.
fn ring_finger(joints: &Joints) -> (Vec3, Vec3) {
    let [a, b] = [0, 1].map(|k| joints.all[bone::finger(1, 3, k)].at);
    (a.lerp(b, 0.55), (b - a).normalize_or(Vec3::Z))
}

/// How far the two go round each other while they dance, radians a second.
pub fn round(c: &Common) -> f32 {
    if c.deed == Deed::Dance {
        ROUND * smooth((c.age - 1.0) / 1.2) * (1. - smooth((c.parting() + 0.6) / 0.6))
    } else {
        0.
    }
}

/// The turn of the one who is led.
pub(super) fn turned(c: &Common) -> [f32; 2] {
    [0., -TAU * smooth((c.age - TWIRL[0]) / TWIRL[1])]
}

pub(super) fn holds(c: &Common) -> f32 {
    let (w, u) = (c.warmth, c.u(0));
    match c.deed {
        Deed::HighFive => 1.0,
        Deed::Pinky => 2.9 + 0.6 * u,
        Deed::Flower => 5.2 + 0.6 * u,
        Deed::Avow => 4.4 + 1.6 * w + 0.5 * u,
        Deed::Ring => 6.9,
        Deed::Vows => 6.2 + 1.2 * w,
        _ => 9.6 + 0.5 * u,
    }
}

pub(super) fn plan(c: &Common, a: &Partner, b: &Partner) -> Plan {
    let mean = 0.5 * (a.scale + b.scale);
    let apart = match c.deed {
        Deed::HighFive => 0.86 * mean,
        Deed::Pinky => 0.82 * mean,
        Deed::Flower => 0.92 * mean,
        Deed::Ring => 0.86 * mean,
        Deed::Dance => (touching(a, b) + 0.14).max(0.47 * mean),
        _ => (touching(a, b) + 0.22).max(0.60 * mean),
    };
    Plan {
        apart,
        aside: if c.deed == Deed::Dance { 0.045 } else { 0. },
        ..Plan::default()
    }
}

/// A hand that comes to a place in the air. `palm` is where its palm looks.
fn at(p: Vec3, along: Vec3, palm: Vec3, k: usize) -> Contact {
    let spot = Spot {
        bone: OPEN,
        at: p,
        out: -palm,
    };
    let x = bone::sign(k);
    Contact::new(spot, along.normalize_or(Vec3::Z), Touch::Palm).elbow(0.55 * x, -0.82, -0.10, 0.7)
}

pub(super) fn play(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    match w.common.deed {
        Deed::HighFive => high_five(w, me, seen, a, sh),
        Deed::Pinky => pinky(w, me, seen, a),
        Deed::Flower => flower(w, me, seen, a, sh),
        Deed::Ring => ring(w, me, seen, a, sh),
        Deed::Dance => dance(w, me, seen, a, sh),
        _ => vows(w, me, seen, a, sh),
    }
}

fn high_five(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let late = 0.10 * unit(me.own ^ c.seed, 301) * w.part as f32;
    let clap = 0.92;
    let (f, l) = seen.line();
    let step = if t < clap - 0.27 {
        1
    } else if t < clap + 0.16 {
        2
    } else if t < clap + 0.42 {
        3
    } else {
        4
    };
    let up = Vec3::Y + 0.10 * f;
    match step {
        1 => {
            // Wound up beside the head.
            a.twist(-0.20);
            a.bend(-0.03);
            a.weight = -0.35;
            let p = Vec3::new(-0.26, 1.47, 0.20);
            a.hands[0] = Hold::On(at(p, up, f, 0).elbow(-0.62, -0.62, 0.05, 0.8));
            a.digits[0] = Digits::splay();
        }
        2 => {
            a.twist(0.16);
            a.bend(0.06);
            a.weight = 0.25;
            a.girdle[0] = [0.16, 0.16];
            let p = seen.middle(Vec3::new(0., 1.50, 0.42));
            a.hands[0] = Hold::On(at(p, up, f, 0).gap(0.004).elbow(-0.60, -0.55, 0.05, 0.8));
            a.digits[0] = Digits::splay().lerp(&Digits::flat(), 0.5);
        }
        3 => {
            // It springs back off the other palm.
            a.bend(-0.02);
            let p = seen.middle(Vec3::new(0., 1.50, 0.42)) - f * 0.13 - l * 0.06 + Vec3::Y * 0.03;
            a.hands[0] = Hold::On(at(p, up - 0.3 * f, f, 0).elbow(-0.65, -0.50, 0., 0.7));
            a.digits[0] = Digits::splay();
        }
        _ => {}
    }
    a.look = 0.8;
    let hit = swell(t, clap, 0.03, clap + 0.05, 0.22);
    sh.shift.z -= 0.012 * hit;
    sh.head.x -= 0.05 * hit;
    let pace = match step {
        1 => Pace::of(0.55).hand(0, late, 0.55),
        2 => Pace::of(0.34).hand(0, 0., 0.27),
        3 => Pace::of(0.30).hand(0, 0., 0.22),
        _ => Pace::of(0.75),
    };
    Moment {
        step,
        pace,
        over: c.parting() > 0.75,
    }
}

fn pinky(w: &With, me: &Me, seen: &Seen, a: &mut Aim) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let start = 0.42 * w.part as f32;
    let hooked = 1.05;
    let out = c.parting();
    let step = if out >= 0. {
        4
    } else if t >= hooked {
        3
    } else if t >= start {
        2
    } else {
        1
    };
    let (f, l) = seen.line();
    if matches!(step, 2 | 3) {
        // Up and down, twice, and the thumbs press on it.
        let x = t - hooked - 0.25;
        let swear = 0.040 * (TAU * 1.35 * x).sin() * swell(x, 0., 0.15, 1.35, 0.25);
        let mid = seen.middle(Vec3::new(0., 1.20, 0.40)) + Vec3::Y * swear;
        let near = if step == 3 { 0.052 } else { 0.105 };
        // Each hand on its own side of the hook, the back of it outward.
        let p = mid - f * near - l * 0.014;
        a.hands[0] = Hold::On(at(p, f + Vec3::Y * 0.42, l, 0).elbow(-0.62, -0.78, 0., 0.8));
        a.digits[0] = Digits::pinky(if step == 3 { 1. } else { 0.25 });
        a.bend(0.05);
        a.head.z += 0.10 * bone::sign(w.part);
        a.look = 0.9 - 0.35 * swell(t, hooked - 0.3, 0.3, hooked + 0.5, 0.4);
        a.weight = -0.2;
    }
    let _ = me;
    Moment {
        step,
        pace: match step {
            2 => Pace::of(0.62).hand(0, 0., hooked - start - 0.12),
            3 => Pace::of(0.5).hand(0, 0., 0.24),
            _ => Pace::of(0.8),
        },
        over: out > 0.8,
    }
}

fn flower(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let (f, l) = seen.line();
    let out = c.parting();
    let mid = seen.middle(Vec3::new(0., 1.16, 0.42));
    // A hand round the stem, the thumb up.
    let stem = |p: Vec3| at(p - f * 0.008, f, l, 0);
    let step;
    let pace;
    if w.part == 0 {
        step = match t {
            _ if out >= 0. => 5,
            _ if t < 0.75 => 1,
            _ if t < TAKEN => 2,
            _ if t < TAKEN + 0.9 => 3,
            _ => 4,
        };
        pace = match step {
            1 => Pace::of(0.55),
            2 => Pace::of(0.95).hand(0, 0.05, 0.95),
            _ => Pace::of(0.85),
        };
        match step {
            1 => {
                // It is still behind the back.
                a.twist(-0.10);
                a.hang(0, |h| {
                    h.forward = -0.42;
                    h.out = 0.24;
                    h.inward = 0.95;
                    h.elbow = 1.10;
                });
                a.digits[0] = Digits::fist().lerp(&Digits::pinch(), 0.4);
                a.head.x += 0.06;
            }
            2 => {
                a.bend(0.10);
                a.twist(0.10);
                a.hands[0] = Hold::On(stem(mid));
                a.digits[0] = Digits::fist().lerp(&Digits::pinch(), 0.5);
                a.head.x += 0.10 * swell(t, 0.9, 0.4, 1.5, 0.5);
                a.feet[0].y += 0.05;
            }
            3 => {
                a.hands[0] = Hold::On(stem(mid - f * 0.10 - Vec3::Y * 0.05));
                a.digits[0] = Digits::give();
            }
            4 => {
                // Does not know where to put the hands.
                let z = me.marks.nape[0];
                a.hands[0] = Hold::On(
                    Contact::new(z, Vec3::new(0.70, 0.30, -0.40), Touch::Pads)
                        .gap(0.006)
                        .elbow(-0.85, 0.10, 0.20, 0.8),
                );
                a.digits[0] = Digits::cup();
                a.head += Vec3::new(0.08, -0.10, 0.08);
                sh.head.z += 0.02 * (TAU * 0.8 * t).sin();
            }
            _ => {}
        }
        a.look = 0.85;
    } else {
        step = match t {
            _ if out >= 0. => 5,
            _ if t < 0.80 => 1,
            _ if t < 1.35 => 6,
            _ if t < TAKEN => 2,
            _ if t < TAKEN + 0.55 => 3,
            _ => 4,
        };
        pace = match step {
            1 => Pace::of(0.5),
            6 => Pace::of(0.60),
            2 => Pace::of(0.85).hand(0, 0.10, 0.92),
            3 => Pace::of(0.6),
            _ => Pace::of(0.9),
        };
        match step {
            1 => a.look = 0.7,
            6 => {
                // A hand to the heart: for me?
                a.bend(-0.03);
                let z = me.marks.heart;
                a.hands[1] = Hold::On(
                    Contact::new(z, Vec3::new(-0.90, 0.38, 0.), Touch::Palm)
                        .gap(0.005)
                        .elbow(0.75, -0.62, 0.05, 0.6),
                );
                a.digits[1] = Digits::flat();
                a.look = 0.7;
            }
            2 | 3 => {
                a.bend(0.08);
                let back = if step == 3 { 0.12 } else { 0. };
                a.hands[0] = Hold::On(stem(mid + Vec3::Y * HIGHER - f * back));
                a.digits[0] = if step == 3 {
                    Digits::fist().lerp(&Digits::pinch(), 0.5)
                } else {
                    Digits::give()
                };
                a.look = 0.45;
            }
            4 => {
                // The bloom before the nose, and a deep breath.
                let nose = me.marks.nose.at;
                let p = Vec3::new(-0.01, nose.y - 0.235, nose.z + 0.10);
                a.hands[0] = Hold::On(at(p - Vec3::Z * 0.045, Vec3::Z + Vec3::X * 0.5, Vec3::X, 0));
                a.digits[0] = Digits::fist().lerp(&Digits::pinch(), 0.5);
                let deep = swell(t, TAKEN + 0.9, 0.45, TAKEN + 1.7, 0.5);
                a.head += Vec3::new(0.24 * deep, 0., 0.08);
                sh.breath += 0.55 * deep;
                a.look = 0.75 * (1. - deep);
                a.shrug(0.05 * deep, 0.02);
            }
            _ => {}
        }
    }
    Moment {
        step,
        pace,
        over: out > 0.9,
    }
}

/// Down on the right knee.
fn kneel(a: &mut Aim, me: &Me) {
    let shin = me.skeleton.leg[1];
    a.shift.y -= shin + 0.020;
    a.shift.z -= 0.02;
    a.feet = [Vec2::new(-0.105, -0.36), Vec2::new(0.110, 0.28)];
    a.turns = [0., 0.06];
    a.tap[0] = -1.15;
    a.bend(0.05);
    a.weight = 0.;
    a.look = 1.;
}

fn ring(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let (f, l) = seen.line();
    let out = c.parting();
    // The left hand of the one who is asked, low enough for a kneeling one.
    let hand = seen.middle(Vec3::new(0., 1.02, 0.41));
    let (step, pace);
    if w.part == 0 {
        step = match t {
            _ if out >= 0. => 6,
            _ if t < 0.35 => 1,
            _ if t < GIVES => 2,
            _ if t < WORN => 3,
            _ if t < RISES => 4,
            _ => 5,
        };
        pace = match step {
            2 => Pace::of(KNEELS)
                .hand(0, 0.35, 0.95)
                .hand(1, 0.55, 0.90)
                .head(0.1, 0.9),
            3 => Pace::of(0.8).hand(1, 0., 0.45).hand(0, 0.35, 0.75),
            5 => Pace::of(1.15).hand(0, 0.1, 0.8),
            _ => Pace::of(0.8),
        };
        if matches!(step, 2..=4) {
            kneel(a, me);
        }
        match step {
            2 => {
                // Held up in one hand, the other under it.
                let p = Vec3::new(0., 1.17, 0.34);
                a.hands[0] = Hold::On(at(p, Vec3::Z + Vec3::Y * 0.8, Vec3::X, 0));
                a.digits[0] = Digits::pinch();
                a.hands[1] = Hold::On(at(p - Vec3::Y * 0.085, Vec3::Z, Vec3::Y, 1));
                a.digits[1] = Digits::cup();
            }
            3 | 4 => {
                a.hands[1] = Hold::On(at(hand - Vec3::Y * 0.022, f, Vec3::Y, 1).gap(0.004));
                a.digits[1] = Digits::cup();
                a.first = 1;
                // From before the finger to where the ring stays, and there
                // finger and thumb have it between them.
                let slides = smooth((t - GIVES - 0.65) / 0.7);
                let (worn, finger) = ring_finger(&seen.who.joints);
                let (worn, finger) = (seen.place(worn), seen.turn * finger);
                // The back of the hand is up, so that it stays off the other.
                let along = (f - 0.30 * Vec3::Y).normalize();
                let face = (0.60 * l - 0.80 * Vec3::Y).reject_from(along).normalize();
                // The wrist gives a little and stays above what it aims for.
                let gives = Vec3::Y * 0.034 + l * 0.013;
                let grip = worn + finger * 0.075 * (1. - slides) + Vec3::Y * BAND - gives;
                let palm = grip - along * PINCH.x - along.cross(face) * PINCH.y - face * PINCH.z;
                a.hands[0] = Hold::On(at(palm, along, face, 0).elbow(-0.80, -0.35, 0.10, 0.7));
                a.digits[0] = if step == 3 {
                    Digits::pinch()
                } else {
                    Digits::cup()
                };
                a.look = if step == 3 { 0.35 } else { 1. };
                if step == 4 {
                    a.hands[0] = Hold::On(at(hand + Vec3::Y * 0.030, f, -Vec3::Y, 0).gap(0.004));
                }
            }
            5 => {
                clasp(a, seen, 0, 1.08);
                a.look = 1.;
            }
            _ => a.look = 0.9,
        }
    } else {
        let sees = 0.95 + 0.25 * unit(me.own ^ c.seed, 311);
        step = match t {
            _ if out >= 0. => 6,
            _ if t < sees => 1,
            _ if t < GIVES - 0.35 => 2,
            _ if t < WORN + 0.25 => 3,
            _ if t < RISES + 0.25 => 4,
            _ => 5,
        };
        pace = match step {
            2 => Pace::of(0.45).hand(1, 0.06, 0.42),
            3 => Pace::of(0.85),
            _ => Pace::of(0.95),
        };
        // Both hands fly to the mouth.
        let gasp = |a: &mut Aim, k: usize| {
            let x = bone::sign(k);
            let spot = me.marks.mouth.by(0.028 * x, -0.010, 0.006);
            a.hands[k] = Hold::On(
                Contact::new(spot, Vec3::new(-0.45 * x, 0.88, 0.), Touch::Pads)
                    .gap(0.010 + 0.012 * k as f32)
                    .elbow(0.45 * x, -0.85, 0.30, 0.8),
            );
            a.digits[k] = Digits::flat();
        };
        match step {
            2 => {
                gasp(a, 0);
                gasp(a, 1);
                a.bend(-0.05);
                a.shrug(0.14, 0.12);
                a.head.x += 0.05;
                sh.breath += 0.4 * swell(t, sees, 0.2, sees + 0.6, 0.6);
            }
            3 | 4 => {
                gasp(a, 0);
                a.hands[1] = Hold::On(at(hand, f, -Vec3::Y, 1).gap(0.002));
                a.digits[1] = Digits::flat();
                a.first = 1;
                a.bend(0.10);
                a.head.x += 0.10;
                let sob = swell(t, GIVES, 0.4, RISES, 0.4);
                sh.shift.y += 0.004 * sob * (TAU * 2.6 * t).sin();
            }
            5 => clasp(a, seen, 1, 1.08),
            _ => {}
        }
        a.look = 1.;
    }
    Moment {
        step,
        pace,
        over: out > 0.45,
    }
}

/// Both hands of the two in each other, at `height`. Part 0 holds from below.
fn clasp(a: &mut Aim, seen: &Seen, part: usize, height: f32) {
    let (f, _) = seen.line();
    let palm = if part == 0 { Vec3::Y } else { -Vec3::Y };
    for k in 0..2 {
        let x = bone::sign(k);
        let p = between(seen, Vec3::new(0.115 * x, height, 0.31));
        let along = f - Vec3::X * 0.22 * x + Vec3::Y * 0.12;
        a.hands[k] = Hold::On(at(p, along, palm, k).gap(0.002));
        a.digits[k] = Digits::shake().lerp(&Digits::cup(), 0.4);
    }
}

/// Both hands held, eye to eye: a love told, or the vows.
fn vows(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let own = |k: u64| unit(me.own ^ c.seed, 320 + k);
    let start = w.part as f32 * (0.35 + 0.2 * own(1));
    let out = c.parting();
    let vow = c.deed == Deed::Vows;
    // Before they let go the hands are drawn to the breast.
    let draws = c.holds() - 1.9;
    let step = if out >= 0. {
        4
    } else if t >= draws {
        3
    } else if t >= start {
        2
    } else {
        1
    };
    if matches!(step, 2 | 3) {
        clasp(a, seen, w.part, if step == 3 { 1.20 } else { 1.06 });
        a.bend(if step == 3 { 0.10 } else { 0.05 });
        a.toward += 0.25;
        let slow = TAU * (0.16 * t + 0.5 * w.part as f32);
        a.weight = 0.22 * slow.sin();
        // Whoever speaks of love looks down for a moment before the word.
        let coy = swell(t, 1.1 + 1.0 * own(2), 0.35, 1.6 + 1.0 * own(2), 0.45);
        a.look = 1. - 0.65 * coy * (1. - 0.6 * c.warmth);
        a.head.x += 0.14 * coy + if step == 3 { 0.10 } else { 0. };
        a.head.z += 0.07 * bone::sign(w.part) * (0.5 + own(3));
        if vow {
            // A deep breath before it.
            sh.breath += 0.5
                * swell(
                    t,
                    0.8 + 1.4 * w.part as f32,
                    0.5,
                    1.6 + 1.4 * w.part as f32,
                    0.7,
                );
            let nod = swell(
                t,
                2.6 + 1.2 * w.part as f32,
                0.25,
                2.9 + 1.2 * w.part as f32,
                0.35,
            );
            a.head.x += 0.12 * nod;
        }
    }
    Moment {
        step,
        pace: match step {
            2 => Pace::of(0.85).hand(0, 0., 0.72).hand(1, 0.10, 0.72),
            3 => Pace::of(1.1),
            _ => Pace::of(0.9),
        },
        over: out > 0.6,
    }
}

fn dance(w: &With, me: &Me, seen: &Seen, a: &mut Aim, sh: &mut Shake) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    let out = c.parting();
    let spins = (TWIRL[0] - 0.35..TWIRL[0] + TWIRL[1] - 0.15).contains(&t);
    let step = if out >= 0. {
        4
    } else if spins {
        3
    } else {
        2 - u32::from(t < 0.25 * w.part as f32)
    };
    // The hands that lead: his left and her right.
    let lead = 1 - w.part;
    let x = bone::sign(lead);
    // One bar of a slow three: the weight goes over, and the body rises.
    let beat = TAU * (0.42 * t);
    let sway = beat.sin() * smooth((t - 0.6) / 0.8) * (1. - smooth((out + 0.3) / 0.3));
    let toward = if w.part == 0 { 1. } else { -1. };
    if step == 2 {
        a.weight = 0.55 * sway * toward;
        a.lean(-0.035 * sway * toward);
        sh.shift.y += 0.008 * (2. * beat).cos() * smooth(t - 1.);
        a.girdle[lead] = [0.06, 0.06];
        let (f, l) = seen.line();
        let p = between(seen, Vec3::new(0.44 * x, 1.30 + 0.012 * sway, 0.24));
        let along = l * x * 0.72 + Vec3::Y * 0.60 + f * 0.25;
        a.hands[lead] = Hold::On(at(p, along, f, lead).gap(0.003).elbow(
            0.85 * x,
            -0.50,
            0.05,
            0.8,
        ));
        a.digits[lead] = Digits::shake();
        a.first = lead;
        let k = 1 - lead;
        let (own, far, on) = (bone::sign(k), -bone::sign(k), 1 - k);
        if w.part == 0 {
            // On the shoulder blade.
            let spot = back(seen.who, far * 0.075, 1.24);
            a.hands[k] = Hold::On(
                seen.on(spot, Vec3::new(-0.92 * far, 0.30, 0.), Touch::Palm)
                    .gap(0.004)
                    .elbow(0.92 * own, -0.25, 0.15, 0.9),
            );
            a.digits[k] = Digits::flat();
        } else {
            let arm = seen.who.skeleton.at(on, bone::ARM);
            let spot = Spot {
                bone: CHEST,
                at: arm + Vec3::new(far * -0.020, 0.034, 0.036),
                out: Vec3::new(far * 0.10, 0.70, 0.70).normalize(),
            };
            a.hands[k] = Hold::On(
                seen.on(spot, Vec3::new(far * 0.10, 0.72, -0.68), Touch::Palm)
                    .gap(0.016)
                    .elbow(0.70 * own, -0.62, 0.12, 0.7),
            );
            a.digits[k] = Digits::cup();
        }
        a.look = 0.85;
        a.head.z += 0.05 * toward;
    } else if step == 3 {
        // Under the raised hands. They meet over the head of the one who
        // turns, wherever that one looks.
        let over = |who: Vec3| Vec3::new(who.x, 0., who.z);
        let mid = if w.part == 0 {
            over(seen.place(Vec3::ZERO)) * 0.93
        } else {
            over(seen.place(Vec3::ZERO)) * 0.07
        };
        let high = if w.part == 0 { 1.83 * seen.size } else { 1.83 };
        let high = high.min(1.98);
        let p = mid + Vec3::Y * high;
        let (f, _) = seen.line();
        // The one who turns takes the hand along: it stays before their own
        // face, or the elbow would end up behind the head.
        let (along, palm, elbow) = if w.part == 0 {
            (f + Vec3::Y * 0.3, -Vec3::Y, [0.75, 0.10, 0.30])
        } else {
            (
                Vec3::new(-0.35 * x, 0.90, 0.10),
                Vec3::Z,
                [0.90, 0.15, 0.45],
            )
        };
        let [ex, ey, ez] = elbow;
        a.hands[lead] = Hold::On(
            at(p, along, palm, lead)
                .gap(0.004)
                .elbow(ex * x, ey, ez, 0.9),
        );
        a.digits[lead] = Digits::hook();
        a.girdle[lead] = [0.30, 0.10];
        a.first = lead;
        let k = 1 - lead;
        a.hang(k, |h| {
            h.forward = 0.18;
            h.out = 0.42;
            h.elbow = 0.65;
        });
        a.look = if w.part == 0 { 0.9 } else { 0.35 };
    }
    let _ = me;
    Moment {
        step,
        pace: match step {
            2 => Pace::of(0.75).hand(0, 0., 0.65).hand(1, 0.08, 0.65),
            3 => Pace::of(0.55).hand(lead, 0., 0.45),
            _ => Pace::of(0.9),
        },
        over: out > 0.9,
    }
}
