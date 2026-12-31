//! A body on the floor: how it lies, props itself up, sits, kneels and gets
//! one foot under it.
//!
//! All of it is worked out on a level floor from the measures of the one who
//! lies there, so that hips, shoulder, head, knees and hands touch it and
//! nothing goes through, and is then laid on the ground as it really is.
use super::{Down, ROUND};
use crate::{
    act::Side,
    actor::{self, KNEE, SHOE, SHOULDER},
    aim::{Aim, Bent, Laid},
    bone::{self, CHEST, CORE, HEAD, LOIN, PELVIS, RIBS},
    gait::Way,
    hand::{Contact, Hang, Hold, OPEN, Touch},
    marks::{Marks, Spot},
    math::{lerp, signed, smooth, unit},
    pose::{Digits, Joint, Pose},
    rig::{ANKLE, Skeleton},
};
use glam::{Mat3, Quat, Vec2, Vec3};

/// From the middle of an elbow to the floor it lies on.
const ELBOW: f32 = 0.046;
/// Flesh gives where it carries the body.
const PRESSED: f32 = 0.010;

/// Everything somebody goes through on the floor, one posture after the
/// other.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Floor {
    pub lies: Aim,
    /// Where the hands will lie, as seen from the chest: that is where they
    /// go while all of it still falls.
    pub falls: [Hold; 2],
    /// The free hand goes to the face, the head comes up a little.
    pub stirs: Aim,
    /// On one elbow, the other hand in front of them.
    pub leans: Aim,
    /// Up on one hand.
    pub props: Aim,
    pub sits: Aim,
    pub kneels: Aim,
    /// A leg on its way forward.
    pub swings: Aim,
    /// One knee on the ground, the other foot under them.
    pub steps: Aim,
    /// The side they lie on: 1 the left, -1 the right.
    pub side: f32,
    /// Where they get up from where they stood, left and forward.
    pub off: Vec2,
}

struct Body<'a> {
    s: &'a Skeleton,
    m: &'a Marks,
    seed: u64,
    /// 1 for somebody who falls to the left.
    side: f32,
    /// The arm and leg they lie on, and the others.
    below: usize,
    above: usize,
    /// Level: from the feet to the head, and where the belly looks.
    long: Vec3,
    ahead: Vec3,
}

impl Floor {
    pub fn new(s: &Skeleton, m: &Marks, d: &Down, stand: &Aim, way: &Way) -> Self {
        let (side, back) = to(d);
        let below = usize::from(side > 0.);
        let b = Body {
            s,
            m,
            seed: d.seed,
            side,
            below,
            above: 1 - below,
            long: Vec3::new(side * back.cos(), 0., -back.sin()),
            ahead: Vec3::new(side * back.sin(), 0., back.cos()),
        };
        let lies = b.lying();
        let stirs = b.stirring(&lies);
        let props = b.propped(&lies);
        let leans = b.leaning(&lies, &props);
        let (sits, knees) = b.sitting(&lies);
        let kneels = b.kneeling(knees);
        let (steps, foot) = b.stepping(&kneels);
        let swings = b.swinging(&kneels, &steps);
        let mut all = [lies, stirs, leans, props, sits, kneels, swings, steps];
        let middle = lies.laid.map_or(Vec3::ZERO, |l| l.at) + b.long * 0.22;
        let (tilt, up) = slope(way, middle.with_y(0.), b.long, b.ahead);
        for (i, a) in all.iter_mut().enumerate() {
            // Who sits or kneels keeps upright on a slope as well.
            onto(a, tilt, up, [0., 0., 0.3].get(i).map_or(0.75, |v| *v));
        }
        let [lies, stirs, leans, props, sits, kneels, swings, steps] = all;
        let foot = tilt * foot;
        let own = stand.feet[b.above];
        Self {
            lies,
            falls: b.by_chest(&lies),
            stirs,
            leans,
            props,
            sits,
            kneels,
            swings,
            steps,
            side,
            off: Vec2::new(foot.x - own.x, foot.z - own.y),
        }
    }
}

/// To which side somebody falls, and how far the head comes to lie behind
/// the hip. That is more often than not: the knees gave forward.
pub(super) fn to(d: &Down) -> (f32, f32) {
    let u = |k: u64| unit(d.seed, 700 + k);
    let round = d.round.clamp(-ROUND, ROUND);
    (
        if u(0) < 0.5 { 1. } else { -1. },
        lerp(-0.08, 0.34, u(1)) + round,
    )
}

/// How the ground lies under somebody there, in their own space: the turn
/// from level, and how high it is where they stood.
fn slope(way: &Way, at: Vec3, long: Vec3, ahead: Vec3) -> (Quat, f32) {
    let out = Quat::from_rotation_y(way.facing);
    let high = |p: Vec3| {
        let p = way.root + out * p * way.scale;
        ((way.ground)(p.x, p.z) - way.root.y) / way.scale
    };
    let along = high(at + long * 0.55) - high(at - long * 0.55);
    let across = high(at + ahead * 0.30) - high(at - ahead * 0.30);
    let (a, b) = (
        long * 1.10 + Vec3::Y * along,
        ahead * 0.60 + Vec3::Y * across,
    );
    let normal = a.cross(b).normalize_or(Vec3::Y);
    let normal = if normal.y < 0. { -normal } else { normal };
    // What can be lain on at all.
    let tilt = Quat::from_rotation_arc(Vec3::Y, normal);
    let spots = [at, at + long * 0.45, at - long * 0.45, at + ahead * 0.25];
    let up = spots.iter().map(|p| high(*p) - (tilt * *p).y).sum::<f32>() / 4.;
    (tilt, up)
}

/// Lays a posture on ground that is tilted and so much higher or lower. A
/// trunk that is held up gives back `upright` of the tilt.
fn onto(a: &mut Aim, tilt: Quat, up: f32, upright: f32) {
    if let Some(l) = &mut a.laid {
        l.at = tilt * l.at + Vec3::Y * up;
        l.turn = (tilt * l.turn).normalize();
        let back = l.turn.inverse() * -crate::math::log(tilt) * upright;
        a.waist += 0.55 * back;
        a.chest += 0.45 * back;
    }
    for h in &mut a.hands {
        if let Hold::On(c) = h {
            if c.spot.bone == OPEN {
                c.spot.at = tilt * c.spot.at + Vec3::Y * up;
                c.spot.out = tilt * c.spot.out;
                c.along = tilt * c.along;
            }
        }
    }
}

/// A pelvis whose own up points along `long` and whose front looks as near
/// to `front` as that allows.
fn turned(long: Vec3, front: Vec3) -> Quat {
    let long = long.normalize();
    let front = (front - long * long.dot(front)).normalize_or(Vec3::Z);
    Quat::from_mat3(&Mat3::from_cols(long.cross(front), long, front))
}

fn part_at(s: &Skeleton, y: f32) -> usize {
    [CHEST, RIBS, LOIN]
        .into_iter()
        .find(|b| y >= s.bind[*b].y)
        .unwrap_or(PELVIS)
}

/// The number between `from` and `to` for which `cost` is least.
fn best(from: f32, to: f32, cost: impl Fn(f32) -> f32) -> f32 {
    let (mut mid, mut wide) = (0.5 * (from + to), 0.5 * (to - from));
    for _ in 0..4 {
        const N: i32 = 8;
        let all = (-N..=N).map(|i| (mid + wide * i as f32 / N as f32).clamp(from, to));
        mid = all
            .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
            .unwrap_or(mid);
        wide /= 0.7 * N as f32;
    }
    mid
}

/// The number between the two at which `f`, which falls, is nothing.
fn root(mut from: f32, mut to: f32, f: impl Fn(f32) -> f32) -> f32 {
    for _ in 0..16 {
        let mid = 0.5 * (from + to);
        if f(mid) > 0. { from = mid } else { to = mid }
    }
    0.5 * (from + to)
}

impl Body<'_> {
    fn u(&self, k: u64) -> f32 {
        unit(self.seed, 720 + k)
    }

    fn hand(&self, k: usize) -> Side<'_> {
        Side {
            m: self.m,
            k,
            x: bone::sign(k),
        }
    }

    /// The trunk of somebody who does not stand.
    fn trunk(&self, a: &Aim) -> (Pose, [Joint; CORE]) {
        let mut pose = Pose::rest(self.s);
        if let Some(l) = &a.laid {
            pose.core[PELVIS] = l.turn;
            pose.root = l.at - self.s.rest[PELVIS];
        }
        actor::spine(&mut pose, a.waist, a.chest);
        actor::neck(&mut pose, actor::head_turn(a.neck + a.head));
        pose.girdle = a.girdle;
        let trunk = pose.trunk(self.s);
        (pose, trunk)
    }

    /// How high the lowest of the trunk is between two heights of somebody
    /// upright.
    fn low(&self, trunk: &[Joint; CORE], from: f32, to: f32) -> f32 {
        let low = |i: i32| {
            let y = lerp(from, to, i as f32 / 6.);
            // A chest is more of a box than the hips are.
            let square = lerp(1.7, 1.4, smooth((y - 1.0) / 0.15));
            let b = part_at(self.s, y);
            let [front, back, wide] = self.m.slice(y);
            let down = trunk[b].turn.inverse() * Vec3::NEG_Y;
            let mid = trunk[b].place(self.s.bind[b], Vec3::new(0., y, 0.5 * (front + back)));
            let far = |x: f32| x.abs().powf(square);
            mid.y - (far(wide * down.x) + far(0.5 * (front - back) * down.z)).powf(1. / square)
        };
        (0..=6).map(low).fold(f32::MAX, f32::min)
    }

    fn low_chest(&self, a: &Aim) -> f32 {
        let (pose, trunk) = self.trunk(a);
        let shoulder = |k: usize| pose.shoulder(self.s, &trunk[CHEST], k).2.y - SHOULDER;
        self.low(&trunk, 1.14, 1.36)
            .min(shoulder(0))
            .min(shoulder(1))
    }

    fn low_head(&self, a: &Aim) -> f32 {
        let head = self.trunk(a).1[HEAD];
        let down = head.turn.inverse() * Vec3::NEG_Y;
        let mid = Vec3::new(0., self.m.brow.at.y - 0.030, 0.004);
        head.place(self.s.bind[HEAD], mid).y - (Vec3::new(0.088, 0.120, 0.108) * down).length()
    }

    /// Puts the hips on the floor.
    fn sink(&self, a: &mut Aim, from: f32, to: f32) {
        let low = self.low(&self.trunk(a).1, from, to);
        if let Some(l) = &mut a.laid {
            l.at.y -= low + PRESSED;
        }
    }

    /// Bends the back until ribs or shoulder come to rest `high` over the
    /// floor.
    fn rest_chest(&self, a: &mut Aim, high: f32) {
        let q = a.laid.map_or(Quat::IDENTITY, |l| l.turn);
        // The way that brings it down, seen from the pelvis.
        let axis = q.inverse() * (q * Vec3::Y).cross(Vec3::NEG_Y).normalize_or(Vec3::Z);
        let bent = |by: f32| {
            let mut to = *a;
            to.waist += axis * (0.5 * by);
            to.chest += axis * (0.5 * by);
            to
        };
        let by = root(-0.7, 0.7, |by| self.low_chest(&bent(by)) + PRESSED - high);
        *a = bent(by);
    }

    /// Lets the head go until it lies `high` over the floor.
    fn rest_head(&self, a: &mut Aim, high: f32) {
        let q = self.trunk(a).1[CHEST].turn;
        let axis = q.inverse() * (q * Vec3::Y).cross(Vec3::NEG_Y).normalize_or(Vec3::Z);
        let bent = |by: f32| {
            let mut to = *a;
            to.neck += axis * (0.55 * by);
            to.head += axis * (0.45 * by);
            to
        };
        let by = root(-0.5, 1.1, |by| self.low_head(&bent(by)) - high);
        *a = bent(by);
    }

    /// Leans the back until shoulder `k` is so high over the floor, for an
    /// arm that is to carry it.
    fn lean_on(&self, a: &mut Aim, k: usize, high: f32) {
        let q = a.laid.map_or(Quat::IDENTITY, |l| l.turn);
        let axis = q.inverse() * self.long.cross(Vec3::NEG_Y);
        let bent = |by: f32| {
            let mut to = *a;
            to.waist += axis * (0.55 * by);
            to.chest += axis * (0.45 * by);
            to
        };
        let by = root(-0.6, 0.6, |by| self.shoulder(&bent(by), k).y - high);
        *a = bent(by);
    }

    fn hip(&self, l: &Laid, k: usize) -> Vec3 {
        l.at + l.turn * (self.s.at(k, bone::THIGH) - self.s.rest[PELVIS])
    }

    /// Knee and ankle of a leg that is bent like this.
    fn leg(&self, l: &Laid, k: usize, bent: &Bent) -> [Vec3; 2] {
        let thigh = bent.turn(k, l.turn);
        let knee = self.hip(l, k) + thigh * Vec3::NEG_Y * self.s.leg[0];
        let shin = thigh * Quat::from_rotation_x(bent.knee);
        [knee, knee + shin * Vec3::NEG_Y * self.s.leg[1]]
    }

    /// Lets a leg fall until knee and ankle are so high: outward by something
    /// in `out`, about itself by something in `about`. It would rather lie
    /// straighter than bent as it was than go into the ground.
    fn drop(
        &self,
        l: &Laid,
        k: usize,
        was: Bent,
        high: [f32; 2],
        out: [f32; 2],
        about: [f32; 2],
    ) -> Bent {
        let cost = |b: &Bent| {
            let [knee, ankle] = self.leg(l, k, b);
            let off = |y: f32, high: f32| {
                let off = y - high;
                off * off * if off < 0. { 30. } else { 1. }
            };
            let by = b.thigh - was.thigh;
            off(knee.y, high[0])
                + off(ankle.y, high[1])
                + 0.0006 * (by.y * by.y + by.z * by.z)
                + 0.0022 * (b.knee - was.knee).powi(2)
        };
        let bent = |y: f32, z: f32, knee: f32| Bent {
            thigh: Vec3::new(was.thigh.x, y, z),
            knee,
            ..was
        };
        const N: usize = 9;
        let mut found = (f32::MAX, was);
        for i in 0..N * N * 4 {
            let part = |i: usize, n: usize| i as f32 / (n - 1) as f32;
            let y = lerp(out[0], out[1], part(i % N, N));
            let z = lerp(about[0], about[1], part(i / N % N, N));
            let b = bent(y, z, lerp(0.10, was.knee, part(i / (N * N), 4)));
            let cost = cost(&b);
            if cost < found.0 {
                found = (cost, b);
            }
        }
        let mut b = found.1;
        for _ in 0..3 {
            let Vec3 { y, z, .. } = b.thigh;
            let knee = b.knee;
            let near = |v: f32, by: f32, [lo, hi]: [f32; 2]| ((v - by).max(lo), (v + by).min(hi));
            let (lo, hi) = near(y, 0.2, out);
            let y = best(lo, hi, |y| cost(&bent(y, z, knee)));
            let (lo, hi) = near(z, 0.2, about);
            let z = best(lo, hi, |z| cost(&bent(y, z, knee)));
            let (lo, hi) = near(knee, 0.3, [0.06, was.knee]);
            b = bent(y, z, best(lo, hi, |knee| cost(&bent(y, z, knee))));
        }
        b
    }

    /// A hand on the floor, flat on the palm.
    fn on_floor(&self, a: &Aim, at: Vec3, along: Vec3, elbow: Vec3) -> Contact {
        let chest = self.trunk(a).1[CHEST].turn;
        let spot = Spot {
            bone: OPEN,
            at: at.with_y(0.),
            out: Vec3::Y,
        };
        let mut c = Contact::new(spot, along, Touch::Palm).gap(0.006);
        c.firm = 1.0;
        c.elbow = chest.inverse() * elbow;
        c
    }

    /// An arm that lies on the floor as it fell, elbow and all, the hand on
    /// its back. The elbow goes toward `elbow`, and the palm looks up and
    /// away from there, as far as a forearm turns by itself.
    fn flung(&self, a: &Aim, k: usize, at: Vec3, along: Vec3, elbow: Vec3) -> Contact {
        let (pose, trunk) = self.trunk(a);
        let along = along.normalize_or(Vec3::X);
        let away = (along * along.dot(elbow) - elbow).normalize_or(Vec3::Y);
        let mut found: Option<(f32, Contact)> = None;
        // How far a forearm turns depends on the arm as it lies.
        for turned in [0.40_f32, 0.80, 1.20] {
            let mut shoulder = pose.shoulder(self.s, &trunk[CHEST], k).2;
            for _ in 0..2 {
                let spot = Spot {
                    bone: OPEN,
                    at: at.with_y(0.016),
                    out: Vec3::Y * turned.cos() + away * turned.sin(),
                };
                let mut c = Contact::new(spot, along, Touch::Back).gap(0.006);
                // Where the elbow can be for this shoulder and this wrist is
                // a ring. It lies where that comes down to the floor.
                let wrist = spot.at + spot.out * 0.022 - along * 0.062;
                let [upper, fore] = self.s.arm[k].lengths;
                let far = shoulder.distance(wrist).clamp(0.05, upper + fore - 0.002);
                let axis = (wrist - shoulder).normalize_or(Vec3::X);
                let on = (far * far + upper * upper - fore * fore) / (2. * far);
                let wide = (upper * upper - on * on).max(1e-6).sqrt();
                let flat = axis.cross(Vec3::Y).normalize_or(Vec3::X);
                let flat = if flat.dot(elbow) < 0. { -flat } else { flat };
                let down = (Vec3::NEG_Y + axis * axis.y).normalize_or(Vec3::NEG_Y);
                let high = shoulder.y + axis.y * on;
                let sin = ((high - ELBOW) / (wide * -down.y).max(1e-4)).clamp(-1., 1.);
                c.elbow =
                    trunk[CHEST].turn.inverse() * (flat * (1. - sin * sin).sqrt() + down * sin);
                c.firm = 2.4;
                let arm = actor::carried(self.s, self.m, &pose, &trunk, k, &c, &|_| 0.);
                shoulder = arm.shoulder;
                let cost = (arm.elbow.y - ELBOW).abs() + 1.5 * arm.missed;
                if found.is_none_or(|(least, _)| cost < least) {
                    found = Some((cost, c));
                }
            }
        }
        found.map_or_else(|| self.on_floor(a, at, along, elbow), |(_, c)| c)
    }

    /// The hands of a posture, those on the floor held to the chest instead.
    fn by_chest(&self, a: &Aim) -> [Hold; 2] {
        let chest = self.trunk(a).1[CHEST];
        let back = chest.turn.inverse();
        a.hands.map(|h| match h {
            Hold::On(mut c) if c.spot.bone == OPEN => {
                c.spot = Spot {
                    bone: CHEST,
                    at: self.s.bind[CHEST] + back * (c.spot.at - chest.at) / chest.scale,
                    out: back * c.spot.out,
                };
                c.along = back * c.along;
                Hold::On(c)
            }
            other => other,
        })
    }

    fn shoulder(&self, a: &Aim, k: usize) -> Vec3 {
        let (pose, trunk) = self.trunk(a);
        pose.shoulder(self.s, &trunk[CHEST], k).2
    }

    fn lying(&self) -> Aim {
        let (x, b, o) = (self.side, self.below, self.above);
        let flat = self.u(0) < 0.42;
        // Rolled from the back, 0, onto the side.
        let roll = if flat {
            0.52 + 0.36 * self.u(1)
        } else {
            1.38 + 0.26 * self.u(1)
        };
        let front = Vec3::Y * roll.cos() + self.ahead * roll.sin();
        let mut l = Laid {
            at: Vec3::ZERO,
            turn: turned(self.long, front),
            legs: [Bent::default(); 2],
            much: [1.; 2],
        };
        let mut a = Aim::plainly();
        a.look = 0.;
        let curl = if flat {
            0.10 + 0.12 * self.u(2)
        } else {
            0.30 + 0.22 * self.u(2)
        };
        // The shoulders do not lie the way the hips do.
        let twist = if flat {
            0.42 * roll
        } else {
            0.22 * signed(self.seed, 760)
        };
        a.waist = Vec3::new(0.60 * curl, -0.40 * x * twist, 0.);
        a.chest = Vec3::new(0.40 * curl, -0.60 * x * twist, 0.);
        a.girdle[b] = if flat { [0.05, 0.06] } else { [0.12, 0.34] };
        a.girdle[o] = [0.02, if flat { 0. } else { 0.16 }];
        a.laid = Some(l);
        self.sink(&mut a, 0.82, 1.0);
        self.rest_chest(&mut a, 0.);
        // The head may come to lie on the arm that is under it.
        let pillow = !flat && self.u(3) < 0.55;
        a.neck.x += if flat { -0.04 } else { 0.10 };
        a.head.y += x * if flat {
            0.35 + 0.35 * self.u(4)
        } else {
            0.10 - 0.35 * self.u(4)
        };
        self.rest_head(&mut a, if pillow { 0.050 } else { 0. });
        l.at = a.laid.map_or(l.at, |l| l.at);
        // The lower leg on its side, the other one over it.
        let hip = 0.42 + 0.45 * self.u(5);
        let knee = 0.70 + 0.70 * self.u(6);
        let bend = |hip: f32, out: f32, about: f32, knee: f32, foot: f32| Bent {
            thigh: Vec3::new(hip, out, about),
            knee,
            foot,
        };
        let (under, over);
        if flat {
            // A leg only comes down sideways if it is not drawn up too far.
            let hip = (hip + 0.15).min((0.80 * roll.tan()).atan());
            under = self.drop(
                &l,
                b,
                bend(hip, 0.55, 0.3, knee + 0.25, 0.42),
                [KNEE + 0.012, SHOE],
                [-0.2, 1.1],
                [-0.4, 1.0],
            );
            let bent = bend(
                0.02 + 0.14 * self.u(7),
                0.05,
                -0.1,
                0.35 + 0.45 * self.u(8),
                0.50,
            );
            over = self.drop(&l, o, bent, [0.085, SHOE], [-0.8, 0.6], [-0.9, 0.9]);
        } else {
            under = self.drop(
                &l,
                b,
                bend(hip, 0., 0., knee, 0.45),
                [KNEE, SHOE],
                [-0.5, 0.5],
                [-0.6, 0.6],
            );
            // It falls forward onto the ground, or stays on the lower one.
            let falls = self.u(7) < 0.6;
            let more = if falls {
                0.38 + 0.25 * self.u(8)
            } else {
                0.10 * self.u(8)
            };
            let high = if falls {
                [KNEE + 0.004, SHOE]
            } else {
                [KNEE + 0.105, SHOE + 0.075]
            };
            let knee = if falls {
                (knee + 0.4 * more).max(1.20)
            } else {
                knee
            };
            let bent = bend(hip + more, -0.3, 0., knee, 0.42);
            over = self.drop(&l, o, bent, high, [-0.95, 0.3], [-0.95, 0.95]);
        }
        l.legs[b] = under;
        l.legs[o] = over;
        // The feet stay about where they stood.
        let feet = 0.5 * (self.leg(&l, 0, &l.legs[0])[1] + self.leg(&l, 1, &l.legs[1])[1]);
        let slid = self.long * (0.03 + 0.07 * self.u(9));
        l.at += (slid - (feet - l.at)).with_y(0.) - l.at.with_y(0.);
        a.laid = Some(l);

        let sh = [0, 1].map(|k| self.shoulder(&a, k));
        let (d, h) = (self.long, self.ahead);
        let reach = self.s.arm[b].lengths.iter().sum::<f32>();
        a.hands[b] = Hold::On(if pillow {
            self.flung(
                &a,
                b,
                sh[b] + d * (0.86 * reach) + h * (0.42 * reach),
                d * 0.9 + h * 0.5,
                h,
            )
        } else if flat {
            // Flung out beside them.
            let out = d * lerp(-0.25, 0.45, self.u(10)) + h * 1.;
            self.flung(
                &a,
                b,
                sh[b] + out.normalize() * (1.04 * reach),
                out + d * 0.2,
                -d,
            )
        } else {
            let out = h + d * lerp(-0.10, 0.5, self.u(10));
            self.flung(
                &a,
                b,
                sh[b] + out.normalize() * (1.03 * reach),
                out + d * 0.2,
                -d,
            )
        });
        a.hands[o] = Hold::On(if flat && self.u(11) < 0.5 {
            self.hand(o).belly()
        } else if flat {
            // Up beside the head, or down along the back.
            let along = if self.u(12) < 0.5 { 0.9 } else { -1.6 };
            let out = -h + d * along;
            self.flung(
                &a,
                o,
                sh[o] + out.normalize() * (1.00 * reach),
                out + d * 0.3,
                -d * along.signum() - h * 0.6,
            )
        } else {
            let at =
                sh[o].with_y(0.) + h * (0.30 + 0.10 * self.u(12)) - d * (0.02 + 0.16 * self.u(13));
            self.on_floor(
                &a,
                at,
                h * 0.8 + d * lerp(-0.4, 0.6, self.u(14)),
                h * 0.45 - d * 0.75 + Vec3::Y * 0.2,
            )
        });
        a.digits = [Digits::loose(), Digits::loose()];
        a.first = b;
        a
    }

    /// The first thing that moves is a hand, and the head after it.
    fn stirring(&self, lies: &Aim) -> Aim {
        let mut a = *lies;
        a.neck.z += 0.10 * self.side;
        a.neck.x += 0.06;
        a.head.x += 0.06;
        a.hands[self.above] = Hold::On(self.hand(self.above).brow());
        a.digits[self.above] = Digits::cup();
        a.first = self.above;
        a
    }

    /// The lower elbow drawn in under its shoulder, the other hand where it
    /// will push from.
    fn leaning(&self, lies: &Aim, props: &Aim) -> Aim {
        let (x, b, o) = (self.side, self.below, self.above);
        let (d, h) = (self.long, self.ahead);
        let (Some(was), Some(then)) = (lies.laid, props.laid) else {
            return *lies;
        };
        let mut a = Aim::plainly();
        a.look = 0.;
        let mut l = Laid {
            turn: turned(d * 0.985 + Vec3::Y * 0.17, h + Vec3::Y * 0.30),
            ..was
        };
        l.at = was.at.lerp(then.at, 0.4).with_y(was.at.y);
        a.laid = Some(l);
        a.waist = Vec3::new(0.26, 0.04 * x, 0.14 * x);
        a.chest = Vec3::new(0.20, 0.10 * x, 0.12 * x);
        a.neck = Vec3::new(0.18, 0., 0.02 * x);
        a.head = Vec3::new(0.14, 0., 0.04 * x);
        a.girdle[b] = [0.20, 0.10];
        self.sink(&mut a, 0.80, 0.98);
        l.at.y = a.laid.map_or(l.at.y, |l| l.at.y);
        let half = |k: usize| {
            let (p, q) = (&was.legs[k], &then.legs[k]);
            Bent {
                thigh: p.thigh.lerp(q.thigh, 0.5),
                knee: lerp(p.knee, q.knee, 0.5),
                foot: 0.40,
            }
        };
        l.legs[b] = self.drop(&l, b, half(b), [KNEE, SHOE], [-0.6, 0.9], [-0.8, 0.9]);
        l.legs[o] = self.drop(
            &l,
            o,
            half(o),
            [KNEE + 0.02, SHOE],
            [-0.95, 0.6],
            [-0.95, 0.9],
        );
        a.laid = Some(l);
        let [upper, fore] = self.s.arm[b].lengths;
        self.lean_on(&mut a, b, upper + ELBOW - 0.012);
        let sh = self.shoulder(&a, b);
        let along = h * 0.95 + d * 0.30;
        let at = sh + along.normalize() * (fore + 0.055) + d * 0.02;
        let mut c = self.on_floor(&a, at, along, Vec3::NEG_Y - h * 0.12);
        c.firm = 2.0;
        a.hands[b] = Hold::On(c);
        a.hands[o] = props.hands[o];
        a.digits = [Digits::press(); 2];
        a.first = o;
        a
    }

    fn propped(&self, lies: &Aim) -> Aim {
        let (x, b, o) = (self.side, self.below, self.above);
        let (d, h) = (self.long, self.ahead);
        let Some(was) = lies.laid else { return *lies };
        let mut a = Aim::plainly();
        a.look = 0.;
        let up = d * 0.94 + Vec3::Y * 0.32;
        let mut l = Laid {
            turn: turned(up, h + Vec3::Y * 0.42),
            ..was
        };
        a.laid = Some(l);
        a.waist = Vec3::new(0.22, 0.10 * x, 0.22 * x);
        a.chest = Vec3::new(0.18, 0.16 * x, 0.18 * x);
        a.neck = Vec3::new(0.16, 0., -0.08 * x);
        a.head = Vec3::new(0.14, 0., -0.05 * x);
        a.girdle[b] = [0.22, 0.06];
        self.sink(&mut a, 0.80, 0.98);
        l.at.y = a.laid.map_or(l.at.y, |l| l.at.y);
        let bend = |hip: f32, knee: f32, out: f32| Bent {
            thigh: Vec3::new(hip, out, 0.),
            knee,
            foot: 0.35,
        };
        l.legs[b] = self.drop(
            &l,
            b,
            bend(0.85, 1.35, 0.),
            [KNEE, SHOE],
            [-0.6, 0.9],
            [-0.8, 0.9],
        );
        l.legs[o] = self.drop(
            &l,
            o,
            bend(1.05, 1.45, -0.3),
            [KNEE + 0.02, SHOE],
            [-0.95, 0.4],
            [-0.9, 0.8],
        );
        a.laid = Some(l);
        let reach = self.s.arm[b].lengths.iter().sum::<f32>();
        self.lean_on(&mut a, b, 0.78 * reach);
        let sh = [0, 1].map(|k| self.shoulder(&a, k));
        a.hands[b] = Hold::On(self.on_floor(
            &a,
            sh[b] + d * 0.13 + h * 0.06,
            d * 0.55 + h * 0.8,
            d * 0.4 - h * 0.8 + Vec3::Y * 0.2,
        ));
        a.hands[o] = Hold::On(self.on_floor(
            &a,
            sh[b] + h * 0.27 - d * 0.02,
            h * 0.5 + d * 0.85,
            -d * 0.7 + h * 0.5 + Vec3::Y * 0.3,
        ));
        a.digits = [Digits::press(); 2];
        a.first = o;
        a
    }

    /// Beside the own feet, on one hip and one hand. Gives the middle
    /// between the knees as well.
    fn sitting(&self, lies: &Aim) -> (Aim, Vec3) {
        let (x, b, o) = (self.side, self.below, self.above);
        let (d, h) = (self.long, self.ahead);
        let was = lies.laid.map_or(Vec3::ZERO, |l| l.at);
        let mut a = Aim::plainly();
        a.look = 0.35;
        let mut l = Laid {
            at: was + d * 0.03,
            turn: turned(Vec3::Y + d * 0.22 - h * 0.06, h - d * 0.10),
            legs: [Bent::default(); 2],
            much: [1.; 2],
        };
        a.laid = Some(l);
        a.waist = Vec3::new(0.20, 0., 0.13 * x);
        a.chest = Vec3::new(0.18, 0., 0.05 * x);
        a.neck = Vec3::new(0.20, 0., 0.04 * x);
        a.head = Vec3::new(0.16, 0., 0.);
        a.girdle[b] = [0.16, -0.04];
        self.sink(&mut a, 0.81, 0.94);
        l.at.y = a.laid.map_or(l.at.y, |l| l.at.y);
        // Both shins go to the free side: one hip turned out, one in.
        for (k, out, about) in [(b, 0.18, [0.35, 1.5]), (o, 0.34, [-1.5, -0.35])] {
            let mut bent = Bent {
                thigh: Vec3::new(1.4, out, 0.5 * (about[0] + about[1])),
                knee: 1.75,
                foot: 0.45,
            };
            for _ in 0..2 {
                bent.thigh.x = best(1.0, 1.95, |v| {
                    let b = Bent {
                        thigh: bent.thigh.with_x(v),
                        ..bent
                    };
                    (self.leg(&l, k, &b)[0].y - KNEE - 0.006).abs()
                });
                bent.thigh.z = best(about[0], about[1], |v| {
                    let b = Bent {
                        thigh: bent.thigh.with_z(v),
                        ..bent
                    };
                    (self.leg(&l, k, &b)[1].y - SHOE).abs()
                });
            }
            l.legs[k] = bent;
        }
        a.laid = Some(l);
        // The hand far enough out for a wrist to lie flat under that arm.
        let reach = self.s.arm[b].lengths.iter().sum::<f32>();
        self.lean_on(&mut a, b, 0.86 * reach);
        let sh = self.shoulder(&a, b);
        a.hands[b] = Hold::On(self.on_floor(
            &a,
            sh + d * 0.58 * reach - h * 0.10 * reach,
            d * 0.9 - h * 0.20,
            d * 0.25 - h * 0.9 + Vec3::Y * 0.2,
        ));
        a.digits[b] = Digits::press();
        a.hands[o] = Hold::On(self.hand(o).brow());
        a.digits[o] = Digits::cup();
        a.first = b;
        let knees = 0.5 * (self.leg(&l, 0, &l.legs[0])[0] + self.leg(&l, 1, &l.legs[1])[0]);
        (a, knees)
    }

    fn kneeling(&self, knees: Vec3) -> Aim {
        let (d, h) = (self.long, self.ahead);
        let mut a = Aim::plainly();
        a.look = 0.35;
        a.waist = Vec3::new(0.24, 0., 0.);
        a.chest = Vec3::new(0.20, 0., 0.);
        a.neck.x = 0.16;
        a.head.x = 0.12;
        // The knees stay where they are, or are drawn in a little.
        let hip = 0.42;
        let bent = |k: usize| Bent {
            thigh: Vec3::new(hip, if k == self.above { 0.14 } else { 0.10 }, 0.),
            knee: 1.93,
            foot: 1.05,
        };
        let mut l = Laid {
            at: Vec3::ZERO,
            turn: turned(Vec3::Y + h * 0.20 + d * 0.04, h),
            legs: [bent(0), bent(1)],
            much: [1.; 2],
        };
        let now = [0, 1].map(|k| self.leg(&l, k, &l.legs[k])[0]);
        let mid = 0.5 * (now[0] + now[1]);
        l.at = (knees - h * 0.10 - mid).with_y(KNEE + 0.004 - now[0].y.min(now[1].y));
        a.laid = Some(l);
        a.hands = [0, 1].map(|k| {
            let mut c = self.hand(k).thigh();
            c.spot = c.spot.by(0., 0.080, 0.);
            Hold::On(c)
        });
        a.digits = [Digits::cup(); 2];
        a.first = self.below;
        a
    }

    /// How high the lowest of a shoe is.
    fn shoe(&self, l: &Laid, k: usize, bent: &Bent) -> f32 {
        let ankle = self.leg(l, k, bent)[1];
        let foot = bent.turn(k, l.turn) * Quat::from_rotation_x(bent.knee + bent.foot);
        let sole = |x: f32, z: f32| (ankle + foot * Vec3::new(x, -ANKLE, z)).y;
        let s = self.s;
        let low = sole(0., s.tip)
            .min(sole(0.04, s.ball))
            .min(sole(-0.04, s.ball));
        low.min(sole(0.03, -s.heel))
            .min(sole(-0.03, -s.heel))
            .min(ankle.y - SHOE)
    }

    /// The upper leg on its way from knee to foot: it goes round by the side,
    /// for there is no room for a foot under the hip of somebody who kneels.
    fn swinging(&self, kneels: &Aim, steps: &Aim) -> Aim {
        let (b, o) = (self.below, self.above);
        let mut a = *steps;
        let (Some(was), Some(then)) = (kneels.laid, steps.laid) else {
            return a;
        };
        a.waist = kneels.waist.lerp(steps.waist, 0.5);
        a.chest = kneels.chest.lerp(steps.chest, 0.5);
        // The weight goes over to the knee that stays.
        let over = Quat::from_axis_angle(self.ahead, 0.12 * self.side);
        let mut l = Laid {
            turn: over * was.turn.slerp(then.turn, 0.5),
            ..was
        };
        let (p, q) = (&was.legs[b], &then.legs[b]);
        l.legs[b] = Bent {
            thigh: p.thigh.lerp(q.thigh, 0.5),
            knee: lerp(p.knee, q.knee, 0.5),
            foot: lerp(p.foot, q.foot, 0.5),
        };
        let knee = self.leg(&was, b, &was.legs[b])[0];
        l.at += knee - self.leg(&l, b, &l.legs[b])[0];
        let bent = |out: f32, about: f32, knee: f32| Bent {
            thigh: Vec3::new(1.02, out, about),
            knee,
            foot: 0.30,
        };
        const N: usize = 11;
        let mut found = (f32::MAX, bent(0.3, 0., 2.2));
        for i in 0..N * N * 3 {
            let part = |i: usize, n: usize| i as f32 / (n - 1) as f32;
            let (out, about) = (0.9 * part(i % N, N), -1.1 + 1.4 * part(i / N % N, N));
            let b = bent(out, about, lerp(1.9, 2.35, part(i / (N * N), 3)));
            let deep = (0.022 - self.shoe(&l, o, &b)).max(0.);
            let cost = 60. * deep * deep
                + 0.030 * (out - 0.12) * (out - 0.12)
                + 0.012 * about * about
                + 0.010 * (b.knee - 2.0) * (b.knee - 2.0);
            if cost < found.0 {
                found = (cost, b);
            }
        }
        l.legs[o] = found.1;
        a.laid = Some(l);
        a
    }

    /// Gives where the foot in front stands as well.
    fn stepping(&self, kneels: &Aim) -> (Aim, Vec3) {
        let (b, o) = (self.below, self.above);
        let h = (self.ahead + Vec3::Z).normalize();
        let mut a = Aim::plainly();
        a.look = 0.45;
        a.waist = Vec3::new(0.26, 0., 0.);
        a.chest = Vec3::new(0.18, 0., 0.);
        a.neck.x = 0.06;
        let was = kneels
            .laid
            .map(|l| self.leg(&l, b, &l.legs[b])[0])
            .unwrap_or_default();
        let mut l = Laid {
            at: Vec3::ZERO,
            turn: turned(Vec3::Y + h * 0.24, h),
            legs: [Bent::default(); 2],
            much: [1.; 2],
        };
        // The toes are tucked under to push off.
        l.legs[b] = Bent {
            thigh: Vec3::new(0.16, 0.05, 0.),
            knee: 1.50,
            foot: -0.42,
        };
        let knee = self.leg(&l, b, &l.legs[b])[0];
        l.at = (was - knee).with_y(KNEE + 0.004 - knee.y);
        let lean = 0.24_f32.atan();
        let mut front = Bent {
            thigh: Vec3::new(1.7, 0.10, 0.),
            knee: 1.5,
            foot: 0.,
        };
        // The shin a little past upright, the sole flat on the ground.
        front.thigh.x = best(1.2, 2.3, |v| {
            let b = Bent {
                thigh: front.thigh.with_x(v),
                knee: v - lean + 0.10,
                foot: 0.,
            };
            (self.leg(&l, o, &b)[1].y - ANKLE).abs()
        });
        front.knee = front.thigh.x - lean + 0.10;
        front.foot = front.thigh.x - lean - front.knee;
        l.legs[o] = front;
        let foot = self.leg(&l, o, &front)[1];
        a.laid = Some(l);
        a.hands[o] = Hold::On(self.hand(o).thigh());
        a.digits[o] = Digits::cup();
        a.hands[b] = Hold::Hang(Hang {
            out: 0.16,
            elbow: 0.45,
            ..Hang::default()
        });
        a.first = o;
        (a, foot)
    }
}
