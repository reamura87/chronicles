//! Two who go hand in hand.
//!
//! The held hands are the end of one pendulum that hangs between two
//! shoulders. It swings with the walk of the one who leads, and the other
//! one falls into step so that both arms want to go the same way. Both work
//! out the same place from where the two are this very frame: hands that hold
//! each other must not be a frame apart.
use super::*;
use crate::math::{Spring, turn};

/// Metres between two people of rest size who walk hand in hand.
const SIDE: f32 = 0.50;
/// How far the palms are turned from facing back and forward toward the one
/// who goes along: halfway to where hands hang by themselves.
const BETA: f32 = 0.42;

pub(super) fn plan(c: &Common, a: &Partner, b: &Partner) -> Plan {
    Plan {
        apart: lerp(1.06, 0.98, c.warmth) * SIDE * 0.5 * (a.scale + b.scale),
        ..Plan::default()
    }
}

/// Where the hands meet, away from what the palm of the one who leads looks,
/// and the way to the other one, all in the world.
struct Held {
    at: Vec3,
    out: Vec3,
    side: Vec3,
}

fn held(w: &With, me: &Me, who: &Partner, lead: usize) -> Held {
    let arm = |s: &Skeleton, k: usize, root: Vec3, facing: f32, scale: f32| {
        let q = Quat::from_rotation_y(facing);
        let [upper, fore] = s.arm[k].lengths;
        // Nobody holds an arm quite straight.
        let long = (0.965 * (upper + fore) + 0.070) * scale;
        (root + q * (s.at(k, bone::ARM) * scale), long, q * Vec3::Z)
    };
    let own = if w.part == 0 { lead } else { 1 - lead };
    let mine = arm(me.skeleton, own, me.root, me.facing, me.scale);
    let theirs = arm(&who.skeleton, 1 - own, who.root, who.facing, who.scale);
    let (first, second, gait) = if w.part == 0 {
        (mine, theirs, &me.gait)
    } else {
        (theirs, mine, &who.gait)
    };
    let pivot = 0.5 * (first.0 + second.0);
    // As low as the arm lets it that reaches down the least.
    let low = [first, second].map(|(at, long, _)| {
        let aside = (at - pivot).with_y(0.).length();
        at.y - (long * long - aside * aside)
            .max(square(0.45 * long))
            .sqrt()
    });
    let long = pivot.y - low[0].max(low[1]) - 0.012;
    // Forward is across the line between the two: when they turn back they
    // face each other for a moment, and then the other way.
    let side = (second.0 - first.0).with_y(0.);
    let side = side.normalize_or(Vec3::Y.cross(first.2) * bone::sign(lead));
    let across = side.cross(Vec3::Y) * bone::sign(lead);
    let fore = (across + 0.25 * (first.2 + second.2))
        .with_y(0.)
        .normalize_or(across);
    // As that arm would swing by itself, but there are two to move.
    let u = (gait.beat + 0.5 * lead as f32).fract();
    let size = 0.66 * (0.10 + 0.155 * gait.speed).min(0.47) * smooth(gait.amount);
    let angle = 0.05 + size * (0.12 - (TAU * (u + 0.045)).cos());
    let (sn, cs) = angle.sin_cos();
    Held {
        at: pivot + long * (fore * sn - Vec3::Y * cs),
        out: (fore * BETA.cos() + side * BETA.sin()).normalize_or(fore),
        side,
    }
}

/// Who turns back faces the other one after so many seconds. Then the other
/// hands set out, and a little later the first ones let go.
const FACING: f32 = 0.27;
const LETS_GO: f32 = 0.43;

pub(super) fn play(w: &With, me: &Me, seen: &Seen, a: &mut Aim) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    if c.resisted {
        let out = c.parting();
        let step = if out >= 0. {
            3
        } else if t >= 0.50 {
            2
        } else {
            1
        };
        if w.part == 0 {
            if step <= 2 {
                a.bend(0.06);
                a.hands[0] = Hold::Hang(Hang {
                    forward: 0.72,
                    out: 0.30,
                    elbow: 0.55,
                    plumb: 0.45,
                    ..Hang::default()
                });
                a.digits[0] = Digits::give();
            } else {
                a.bend(-0.08);
            }
        } else {
            a.twist(-0.26);
            a.bend(-0.10);
            a.shrug(0.07, 0.14);
            a.look = 1.0;
            let shove = swell(out, 0., 0.12, 0.30, 0.30);
            a.hands[0] = Hold::Hang(Hang {
                forward: 0.65 + 0.25 * shove,
                out: 0.34,
                inward: -0.10,
                elbow: 1.05 - 0.35 * shove,
                roll: -0.25,
                wrist: [-0.25, 0.0],
                plumb: 0.35,
            });
            a.digits[0] = Digits::flat();
        }
        return Moment {
            step,
            pace: Pace::of(0.55),
            over: out > 0.80,
        };
    }
    let own = |k: u64| unit(me.own ^ c.seed, 100 + k);
    let start = if w.part == 0 {
        0.
    } else {
        0.20 + 0.14 * own(1)
    };
    let grip = 0.92;
    let out = c.parting();
    let step = if out >= 0. {
        3
    } else if t >= grip {
        2
    } else {
        u32::from(t >= start)
    };
    let back = Quat::from_rotation_y(-me.facing);
    let mut give = |lead: usize, closed: bool| {
        let hand = if w.part == 0 { lead } else { 1 - lead };
        let h = held(w, me, seen.who, lead);
        let at = back * (h.at - me.root) / me.scale;
        let toward = back * if w.part == 0 { h.side } else { -h.side };
        let away = back * if w.part == 0 { h.out } else { -h.out };
        let x = bone::sign(hand);
        // Fingers down and across those of the other hand.
        let along = (Vec3::NEG_Y * 0.88 + toward * 0.48).normalize();
        // On its way the hand is still open, and a little short of it.
        let (at, gap) = if closed {
            (at, 0.001)
        } else {
            (at - along * 0.050, 0.022)
        };
        let spot = Spot {
            bone: OPEN,
            at,
            out: away,
        };
        a.hands[hand] = Hold::On(Contact::new(spot, along, Touch::Palm).gap(gap).elbow(
            0.42 * x,
            -0.50,
            -0.78,
            0.8,
        ));
        a.digits[hand] = if closed {
            Digits::shake()
        } else {
            Digits::give()
        };
        a.first = hand;
        // The shoulder goes a little toward the other.
        a.girdle[hand][0] -= 0.02;
        if !closed {
            a.twist(0.10 * x);
            a.toward += 0.1;
        }
        hand
    };
    let (mut lead, mut both, mut pace) = (c.hand, false, Pace::of(0.95));
    if step == 1 {
        let hand = give(lead, false);
        pace = Pace::of(0.70).hand(hand, 0.02, grip - start - 0.10);
    } else if step == 2 && (c.changed >= LETS_GO || t < grip + 0.1) {
        let hand = give(lead, true);
        // A hand that has just been given holds on to what it holds.
        pace = if c.changed < LETS_GO + 0.2 {
            Pace::of(0.75).keep(hand)
        } else {
            Pace::of(0.60).hand(hand, 0., 0.30)
        };
    } else if step == 2 {
        both = c.changed >= FACING;
        let old = give(1 - c.hand, true);
        if both {
            pace = Pace::of(0.75).keep(old).hand(give(c.hand, true), 0., 0.42);
        } else {
            lead = 1 - c.hand;
        }
    }
    Moment {
        step: step + 4 * lead as u32 + 8 * u32::from(both),
        pace,
        over: out > 0.8,
    }
}

/// The way somebody turns who comes right round beside somebody: with the
/// face to them and not the back. `side` is 1 for one at the left, going by
/// the way they still face.
fn round(from: f32, to: f32, side: f32) -> f32 {
    if turn(from, to).abs() > 2.4 {
        from + side * 1.9
    } else {
        to
    }
}

/// Goes along at the side of somebody who leads. Each frame the two first
/// steer, then the one who leads moves, and then the other one.
#[derive(Clone, Copy, Debug)]
pub struct Escort {
    pub at: Vec3,
    pub speed: Vec3,
    /// The hand by which it is led, and the seconds since that changed.
    pub hand: usize,
    pub changed: f32,
    /// The way both go.
    pub heading: f32,
    bend: f32,
    goal: Vec3,
    /// How far it falls behind where there is no room beside.
    behind: Spring<f32>,
}

impl Escort {
    /// For somebody who is at `at`, when the one who leads stands at `lead`.
    pub fn new(at: Vec3, lead: Vec3, facing: f32) -> Self {
        let left = Quat::from_rotation_y(facing) * Vec3::X;
        Self {
            at,
            speed: Vec3::ZERO,
            hand: usize::from((at - lead).dot(left) > 0.),
            changed: f32::INFINITY,
            heading: facing,
            bend: 0.,
            goal: at,
            behind: Spring::default(),
        }
    }

    /// Everything was moved, and nobody went anywhere.
    pub fn carry(&mut self, by: Vec3) {
        self.at += by;
        self.goal += by;
    }

    /// Where its place is now, `apart` metres from the one who leads.
    fn place(&self, lead: Vec3, apart: f32, behind: f32) -> Vec3 {
        let (sn, cs) = behind.sin_cos();
        let x = bone::sign(self.hand);
        lead + Quat::from_rotation_y(self.heading) * Vec3::new(x * cs, 0., -sn) * apart
    }

    /// Comes round to the way the one who leads wants to go, if any, by
    /// `quick` radians a second at most. Two who hold hands go round a corner
    /// in a bow, the inner one nearly on the spot.
    pub fn steer(&mut self, want: Option<f32>, quick: f32, dt: f32) {
        let dt = dt.max(1e-5);
        self.changed += dt;
        let mut by = want.map_or(0., |want| turn(self.heading, want));
        // Who turns right round gives the other hand: the one beside them
        // turns on the spot as well and is on the other side then.
        if by.abs() > 1.95 {
            self.hand = 1 - self.hand;
            self.changed = 0.;
            self.heading += PI;
            self.bend = 0.;
            by = turn(self.heading, want.unwrap_or(self.heading));
        }
        // As fast as it can still end at the right place.
        const PUSH: f32 = 7.5;
        let most = (2. * 0.7 * PUSH * by.abs())
            .sqrt()
            .min(6. * by.abs())
            .min(quick);
        let push = (most * by.signum() - self.bend).clamp(-PUSH * dt, PUSH * dt);
        self.bend += push;
        self.heading += self.bend * dt;
    }

    /// Goes on by a frame, now that the other one is at `lead`, by `top`
    /// metres a second at most. `open` says where there is room to stand.
    pub fn step(&mut self, lead: Vec3, apart: f32, top: f32, dt: f32, open: &dyn Fn(Vec3) -> bool) {
        let dt = dt.max(1e-5);
        let free = [0., 0.45, 0.85, 1.2, 1.45];
        let free = free.into_iter().find(|b| open(self.place(lead, apart, *b)));
        let behind = self.behind.follow(free.unwrap_or(1.45), 1.0, 1., dt);
        let goal = self.place(lead, apart, behind);
        let went = (goal - self.goal).with_y(0.) / dt;
        self.goal = goal;
        // A led hand gives way a little before the body follows, and that
        // no quicker than legs can take it there, or stop it.
        let way = (goal - self.at).with_y(0.);
        let far = way.length();
        let close = way.normalize_or_zero() * (2.75 * far).min((5.2 * far).sqrt());
        let want = (went.clamp_length_max(top) + close).clamp_length_max(top);
        let push = (11. * (want - self.speed)).clamp_length_max(4.);
        self.speed = (self.speed + push * dt).with_y(0.);
        self.at = (self.at + self.speed * dt).with_y(goal.y);
    }

    /// The way this one, who faces `own`, turns to: where both go, or where
    /// it has to go itself.
    pub fn facing(&self, own: f32) -> f32 {
        let v = self.speed;
        let off = turn(self.heading, v.x.atan2(v.z));
        let goes = smooth((v.length() - 0.40) / 0.7) * (1. - smooth((off.abs() - 1.2) / 0.7));
        round(own, self.heading + off * goes, bone::sign(self.hand))
    }

    /// The way the one who leads turns, who faces `own`, on the way to `to`.
    pub fn leads(&self, own: f32, to: f32) -> f32 {
        round(own, to, -bone::sign(self.hand))
    }
}
