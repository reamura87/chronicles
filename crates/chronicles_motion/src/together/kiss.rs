//! A kiss: on the lips, on a cheek or on the forehead.
//!
//! Two faces meet to the millimetre, or it looks like two dolls knocked
//! together. The posture is worked out for the two builds like that of a hug,
//! so that the noses pass each other and the taller one bows, and the last of
//! the way each of them goes by where the other's face really is.
use super::{
    Common, Deed, Fit, Lies, Me, Partner, Plan, Seen, Shape, With, back, beside, go_round, settle,
    square,
};
use crate::{
    act::Moment,
    actor::Shake,
    aim::{Aim, Pace},
    bone::{self, CHEST, HEAD},
    hand::{Hang, Hold, Touch},
    marks::{Marks, Spot},
    math::{lerp, reach, smooth, swell, unit},
    pose::Digits,
};
use glam::{Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// When what happens, seconds after they began.
#[derive(Clone, Copy, Debug)]
pub struct Beats {
    /// Near enough to feel the other's breath, the touch, and its end.
    near: f32,
    touch: f32,
    off: f32,
    /// How long they stay forehead to forehead afterwards.
    rest: f32,
}

impl Beats {
    pub fn of(c: &Common) -> Self {
        let (w, u, v) = (c.warmth, c.u(7), c.u(8));
        match c.deed {
            Deed::KissLips => Self {
                near: 0.55,
                touch: 1.70 + 0.35 * u,
                off: 2.85 + 1.5 * w + 0.35 * u + 0.5 * v,
                rest: if w > 0.45 { 1.3 + 0.8 * v } else { 0. },
            },
            Deed::KissBrow => Self {
                near: 0.45,
                touch: 1.70 + 0.2 * u,
                off: 2.75 + 0.9 * w + 0.2 * u + 0.3 * v,
                rest: 0.,
            },
            // They come straight to rest.
            Deed::Foreheads => Self {
                near: 0.35,
                touch: 1.10,
                off: 1.10,
                rest: 2.4 + 2.2 * w + 0.6 * v,
            },
            _ => Self {
                near: 0.35,
                touch: 1.45 + 0.15 * u,
                off: 2.05 + 0.25 * w + 0.15 * u + 0.2 * v,
                rest: 0.,
            },
        }
    }

    /// The moment in the middle of a long kiss when the lips part a little and
    /// find each other again: 0 to 1 and back.
    fn again(&self, c: &Common, t: f32) -> f32 {
        let long = self.off - self.touch;
        if c.deed != Deed::KissLips || long < 1.5 {
            return 0.;
        }
        let at = self.touch + long * (0.44 + 0.12 * c.u(10));
        swell(t, at - 0.34, 0.34, at + 0.05, 0.40)
    }

    pub fn end(&self) -> f32 {
        self.off
            + if self.rest > 0. {
                0.55 + self.rest
            } else {
                0.35
            }
    }
}

/// What the face does meanwhile: how far the eyes are closed and the lips
/// are held out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    pub lids: f32,
    pub lips: f32,
}

/// Worked out from the common clock, so that whoever draws a face can ask.
pub fn face(c: &Common, part: usize) -> Face {
    if c.resisted {
        return Face::default();
    }
    let t = c.age;
    let out = c.parting();
    if c.deed == Deed::Hug {
        // In a warm embrace the eyes fall shut, one person's sooner than the
        // other's.
        let deep = smooth((c.warmth.max(c.comfort) - 0.35) / 0.35);
        let own = unit(c.seed, 62 + part as u64);
        let shut = smooth((t - 0.95 - 0.7 * own) / 0.55) * (1. - smooth((out + 0.35) / 0.5));
        return Face {
            lids: deep * (0.95 - 0.25 * own) * shut,
            lips: 0.,
        };
    }
    if c.deed == Deed::Flower && part == 1 {
        // Over the bloom the eyes fall shut.
        return Face {
            lids: swell(t, 3.45, 0.40, 4.25, 0.45),
            lips: 0.,
        };
    }
    if !c.deed.kiss() && c.deed != Deed::Foreheads {
        return Face::default();
    }
    let b = Beats::of(c);
    let open = 1. - smooth(out / 0.4);
    // One closes the eyes a little before the other and opens them later.
    let own = 0.14 * (unit(c.seed, 58 + part as u64) - 0.5);
    let kissing = |from: f32, to: f32| smooth((t - from) / 0.34) * (1. - smooth((t - to) / 0.45));
    let gives = (part == 0 || c.deed == Deed::KissLips) && c.deed.kiss();
    let lips = kissing(b.touch - 0.40, b.off - 0.12) * open * (1. - 0.45 * b.again(c, t));
    let lids = match c.deed {
        Deed::KissLips => {
            let until = if b.rest > 0. {
                b.off + 0.5 + 0.8 * b.rest
            } else {
                b.off + 0.05
            };
            kissing(b.touch - 0.55 + own, until + own)
        }
        Deed::KissBrow => kissing(b.touch - 0.30 + own, b.off + own),
        Deed::Foreheads => kissing(b.touch - 0.1 + own, b.off + 0.8 * b.rest),
        // Nobody closes the eyes for long for a cheek.
        _ if part == 0 => 0.85 * kissing(b.touch - 0.25, b.off - 0.05),
        _ => 0.45 * kissing(b.touch - 0.05, b.off),
    };
    Face {
        lids: lids * open,
        lips: if gives { lips } else { 0. },
    }
}

/// Which places of two faces come together.
#[derive(Clone, Copy)]
struct Faces {
    spots: [Spot; 2],
    /// How squarely, and how loosely that is meant.
    square: [f32; 2],
    /// How far the skins give.
    press: f32,
}

/// The bridge of a nose and its tip, a little under the skin.
fn nose(m: &Marks) -> [Vec3; 2] {
    let tip = m.nose.at - vec3(0., 0.002, 0.014);
    [tip + vec3(0., 0.034, -0.012), tip]
}

/// How near two short lines come to each other.
fn between([a, b]: [Vec3; 2], [c, d]: [Vec3; 2]) -> f32 {
    let mut near = f32::MAX;
    for i in 0..=4 {
        let p = a.lerp(b, i as f32 / 4.);
        let cd = d - c;
        let t = ((p - c).dot(cd) / cd.length_squared().max(1e-9)).clamp(0., 1.);
        near = near.min(p.distance(c + cd * t));
    }
    near
}

/// How the taller and the smaller one would like to hold themselves, for
/// shoulders `up` metres higher than the other's.
fn sizes(up: f32) -> (f32, f32) {
    (smooth((up - 0.02) / 0.14), smooth((-up - 0.02) / 0.14))
}

/// Finds the postures that bring two faces together. `stand` keeps the feet
/// where they already are.
fn face_to_face(
    [a, b]: [&Partner; 2],
    f: &Faces,
    likes: [[f32; 6]; 2],
    stand: Option<[f32; 2]>,
    want: [f32; 2],
) -> Plan {
    let first: [f32; 14] = std::array::from_fn(|i| match i {
        0 | 1 => stand.unwrap_or(want)[i],
        2..=7 => likes[0][i - 2],
        _ => likes[1][i - 8],
    });
    let step = std::array::from_fn(|i| match i {
        0 | 1 if stand.is_some() => 0.,
        0 | 1 => 0.02,
        7 | 13 => 0.01,
        _ => 0.06,
    });
    let shapes = |v: &[f32; 14]| {
        let fits = [
            Fit::from(&v[2..8], [false; 2]),
            Fit::from(&v[8..14], [false; 2]),
        ];
        let off = 0.5 * v[1];
        [
            Shape::new(a, &fits[0], vec3(off, 0., 0.), 0.),
            Shape::new(b, &fits[1], vec3(-off, 0., v[0]), PI),
        ]
    };
    let cost = |v: &[f32; 14]| {
        let [one, two] = shapes(v);
        let mut sum = 0.;
        let there = [(&one, 0), (&two, 1)]
            .map(|(s, i)| (s.out(HEAD, f.spots[i].at), s.way(HEAD, f.spots[i].out)));
        let [(p, n), (q, m)] = there;
        sum += ((q - p) + (n - m).normalize_or(n) * f.press).length_squared() / square(0.0012);
        sum += square((n.dot(-m) - f.square[0]).min(0.) / f.square[1]);
        // The noses go past each other, and neither goes into a cheek.
        let tips = [&one, &two].map(|s| nose(&s.who.marks).map(|p| s.out(HEAD, p)));
        sum += square((0.0265 - between(tips[0], tips[1])).max(0.) / 0.0020);
        for (tip, s) in [(tips[0], &two), (tips[1], &one)] {
            for p in tip {
                sum += square((s.in_head(p) + 0.010).max(0.) / 0.003);
            }
        }
        let mut deep = f32::MIN;
        for (x, y) in [(&one, &two), (&two, &one)] {
            deep = x.front().map(|p| y.depth(p)).fold(deep, f32::max);
            for p in x.round() {
                sum += square((y.in_head(p) - 0.002).max(0.) / 0.004);
                sum += square((y.depth(p) - 0.004).max(0.) / 0.006);
            }
        }
        sum += square((deep - 0.002).max(0.) / 0.006) + square((deep + 0.030).min(0.) / 0.05);
        for (v, like) in [(&v[2..8], &likes[0]), (&v[8..14], &likes[1])] {
            for (i, (v, like)) in v.iter().zip(like).enumerate() {
                sum += square((v - like) / [0.12, 0.08, 0.20, 0.16, 0.12, 0.02][i]);
            }
            // A heel comes up only so far.
            sum += square((-v[5] - 0.055).max(0.) / 0.004);
        }
        // Feet that come so near stand between and beside each other.
        let toes = smooth((0.47 - v[0]) / 0.05);
        sum + toes * square((0.090 - v[1].abs()).max(0.) / 0.015)
            + square((v[0] - want[0]) / 0.06)
            + square((v[1] - want[1]) / 0.04)
    };
    let (v, _) = settle(first, step, cost);
    let [one, two] = shapes(&v);
    let meet = [
        one.out(HEAD, f.spots[0].at) - vec3(0.5 * v[1], 0., 0.),
        one.way(HEAD, f.spots[0].out),
    ];
    let mut fits = [
        Fit::from(&v[2..8], [false; 2]),
        Fit::from(&v[8..14], [false; 2]),
    ];
    for (fit, (me, who)) in fits.iter_mut().zip([(&one, &two), (&two, &one)]) {
        for (k, palm) in fit.palms.iter_mut().enumerate() {
            *palm = me.embrace(who, k, Lies::Under, k == 0);
        }
    }
    Plan {
        apart: v[0],
        aside: 0.5 * v[1],
        meet,
        fits,
        after: fits,
        ..Plan::default()
    }
}

/// Finds how these two kiss.
pub(super) fn plan(c: &Common, a: &Partner, b: &Partner) -> Plan {
    let shoulder = |p: &Partner| p.skeleton.at(0, bone::ARM).y * p.scale;
    let above = shoulder(a) - shoulder(b);
    // Two in three tilt the head to the right.
    let go = if c.u(9) < 0.68 { 1. } else { -1. };
    // Over two bellies they have to lean to each other.
    let near = lerp(0.44, 0.36, c.warmth).max(super::touching(a, b) - 0.01);
    match c.deed {
        Deed::KissLips => {
            let like = |up: f32| {
                let (tall, small) = sizes(up);
                [
                    0.08 + 0.12 * tall,
                    0.03 * go,
                    0.05 + 0.34 * tall - 0.34 * small,
                    0.,
                    0.27 * go,
                    0.012 * tall - 0.030 * small,
                ]
            };
            let lips = Faces {
                spots: [a.marks.mouth, b.marks.mouth],
                square: [0.97, 0.05],
                press: 0.0035,
            };
            let first = face_to_face(
                [a, b],
                &lips,
                [like(above), like(-above)],
                None,
                [near, 0.092 * go],
            );
            // Then they rest the foreheads against each other.
            let brow = |p: &Partner| p.marks.brow.by(0., 0.004, 0.);
            let foreheads = Faces {
                spots: [brow(a), brow(b)],
                square: [0.80, 0.10],
                press: 0.002,
            };
            let rest = |f: &Fit| {
                [
                    f.bend,
                    f.lean,
                    0.30 + 0.5 * f.neck.x,
                    0.,
                    -0.05 * go,
                    f.sink - f.tiptoe / 9.,
                ]
            };
            let stand = Some([first.apart, 2. * first.aside]);
            let after = face_to_face(
                [a, b],
                &foreheads,
                [rest(&first.fits[0]), rest(&first.fits[1])],
                stand,
                [first.apart, 2. * first.aside],
            );
            Plan {
                after: after.fits,
                ..first
            }
        }
        Deed::Foreheads => {
            let like = |up: f32| {
                let (tall, small) = sizes(up);
                [
                    0.10 + 0.10 * tall,
                    0.,
                    0.26 + 0.28 * tall - 0.20 * small,
                    0.,
                    -0.05 * go,
                    0.012 * tall - 0.030 * small,
                ]
            };
            let brow = |p: &Partner| p.marks.brow.by(0., 0.004, 0.);
            let f = Faces {
                spots: [brow(a), brow(b)],
                square: [0.80, 0.10],
                press: 0.002,
            };
            face_to_face(
                [a, b],
                &f,
                [like(above), like(-above)],
                None,
                [near + 0.02, 0.092 * go],
            )
        }
        Deed::KissBrow => {
            let gives = |up: f32| {
                let (tall, small) = sizes(up);
                [
                    0.05 + 0.05 * tall,
                    0.,
                    -0.02 + 0.10 * tall - 0.30 * small,
                    0.,
                    0.05 * go,
                    -0.045 * small,
                ]
            };
            let takes = |up: f32| {
                let (tall, small) = sizes(up);
                [
                    0.08 + 0.22 * tall,
                    0.,
                    0.34 + 0.10 * tall - 0.12 * small,
                    0.,
                    -0.03 * go,
                    0.05 * tall,
                ]
            };
            let f = Faces {
                spots: [a.marks.mouth, b.marks.brow],
                square: [0.75, 0.10],
                press: 0.002,
            };
            face_to_face(
                [a, b],
                &f,
                [gives(above), takes(-above)],
                None,
                [near + 0.02, 0.03 * go],
            )
        }
        _ => {
            // The cheek of the other that lies toward the giver's right or
            // left, turned to them.
            let k = usize::from(go > 0.);
            let x = bone::sign(k);
            let gives = |up: f32| {
                let (tall, small) = sizes(up);
                [
                    0.10 + 0.14 * tall,
                    0.05 * x,
                    0.02 + 0.30 * tall - 0.30 * small,
                    0.10 * x,
                    0.12 * x,
                    0.012 * tall - 0.035 * small,
                ]
            };
            let takes = |up: f32| {
                let (tall, small) = sizes(up);
                [
                    0.05 + 0.10 * tall,
                    -0.03 * x,
                    0.02 + 0.16 * tall - 0.10 * small,
                    -0.26 * x,
                    0.06 * x,
                    0.020 * tall,
                ]
            };
            let f = Faces {
                spots: [a.marks.mouth, b.marks.cheek[k].by(0.004 * x, -0.004, 0.)],
                square: [0.80, 0.10],
                press: 0.003,
            };
            face_to_face(
                [a, b],
                &f,
                [gives(above), takes(-above)],
                None,
                [near + 0.05, 0.05 * x],
            )
        }
    }
}

/// Which of the own places touches, and which of the other's.
fn spots(w: &With, me: &Me, seen: &Seen, resting: bool) -> [Spot; 2] {
    let (own, who) = (me.marks, &seen.who.marks);
    if resting || w.common.deed == Deed::Foreheads {
        let up = |s: Spot| s.by(0., 0.004, 0.);
        return [up(own.brow), up(who.brow)];
    }
    let go = usize::from(w.common.u(9) < 0.68);
    let cheek = |m: &Marks| m.cheek[go].by(0.004 * bone::sign(go), -0.004, 0.);
    match (w.common.deed, w.part) {
        (Deed::KissLips, _) => [own.mouth, who.mouth],
        (Deed::KissBrow, 0) => [own.mouth, who.brow],
        (Deed::KissBrow, _) => [own.brow, who.mouth],
        (_, 0) => [own.mouth, cheek(who)],
        _ => [cheek(own), who.mouth],
    }
}

/// `near` is how far this one has come to meet the other's face besides what
/// was planned: left, up, forward.
pub(super) fn play(
    w: &With,
    me: &Me,
    seen: &Seen,
    (a, sh): (&mut Aim, &mut Shake),
    near: &mut Vec3,
    dt: f32,
) -> Moment {
    let (c, t) = (&w.common, w.common.age);
    if c.resisted {
        let out = c.parting();
        let step = if out >= 0. {
            3
        } else if t >= 0.45 {
            2
        } else {
            1
        };
        if w.part == 0 {
            if step <= 2 {
                a.bend(0.18);
                a.head.x += 0.08;
            } else {
                let recoil = swell(out, 0., 0.12, 0.35, 0.40);
                a.bend(-0.16 * recoil);
                sh.shift.z -= 0.04 * recoil;
            }
        } else {
            let dodge = if step == 1 { 0.45 } else { 1.0 };
            a.bend(-0.18 * dodge);
            a.head.y += 0.55 * dodge;
            a.shrug(0.08, 0.16);
            a.look = 1.0;
            let shove = if step == 3 {
                swell(out, 0., 0.12, 0.35, 0.35) * 0.14
            } else {
                0.0
            };
            for k in 0..2 {
                let far = -bone::sign(k);
                let push = seen.on(
                    seen.who.marks.heart.by(0.085 * far, 0.04, 0.0),
                    Vec3::new(-0.12 * far, 0.94, 0.30).normalize(),
                    Touch::Palm,
                );
                a.hands[k] = Hold::On(
                    push.gap(0.02 + 0.02 * k as f32 + shove)
                        .elbow(0.58 * bone::sign(k), -0.65, 0.15, 0.9),
                );
                a.digits[k] = Digits::flat();
            }
        }
        return Moment {
            step,
            pace: Pace::of(0.50),
            over: out > 0.85,
        };
    }
    let own = |k: u64| unit(me.own ^ c.seed, 90 + k);
    let b = Beats::of(c);
    let out = c.parting();
    let resting = b.rest > 0. && t >= b.off + 0.12;
    let start = if w.part == 0 {
        0.
    } else {
        0.12 + 0.12 * own(1)
    };
    let step = if out >= 0. {
        if c.warmth > 0.4 && out < 1.5 { 4 } else { 5 }
    } else if resting {
        3
    } else if t >= b.near {
        2
    } else {
        u32::from(t >= start)
    };
    let fit = if step == 3 {
        &w.plan.after[w.part]
    } else {
        &w.plan.fits[w.part]
    };
    // How far the two places still are from each other. Before they touch
    // they stay for a breath just short of it.
    let hover = if c.deed == Deed::KissLips {
        0.044
    } else {
        0.050
    };
    let to = |at: f32, long: f32| reach((t - at) / long);
    // First to where one feels the other's breath, and from there softly.
    let soft = if c.deed == Deed::KissLips { 0.40 } else { 0. };
    let waits = b.touch - 0.62;
    let apart = hover * (1. - soft * to(waits - 0.55, 0.60) - (1. - soft) * to(waits + 0.08, 0.60));
    let again = b.again(c, t);
    let apart = apart + 0.0075 * again;
    let apart = apart
        + if c.deed == Deed::Foreheads {
            0.
        } else if b.rest > 0. {
            0.022 * to(b.off - 0.12, 0.42) * (1. - to(b.off + 0.30, 0.50))
        } else {
            0.050 * to(b.off - 0.05, 0.45)
        };
    let along = {
        let (f, _) = seen.line();
        f
    };
    let meets = matches!(step, 2 | 3);
    if meets {
        let [mine, theirs] = spots(w, me, seen, resting);
        let (at, _) = mine.now(me.skeleton, me.joints);
        let there = seen.on(theirs, Vec3::X, Touch::Palm).spot;
        let press = if resting { 0.002 } else { 0.003 };
        let off = there.at - along * (apart - press) - at;
        // Both go by each other, so each goes half the way.
        let sure = smooth((t - b.near - 0.45) / 0.35);
        let sure = if resting {
            smooth((t - b.off - 0.45) / 0.4)
        } else {
            sure
        };
        *near += 0.5 * off * (1. - (-9. * sure * dt).exp());
        *near = near.clamp(vec3(-0.035, -0.05, -0.05), vec3(0.035, 0.04, 0.05));
    }
    if matches!(step, 1..=3) {
        fit.hold(a);
        beside(a);
        if step == 1 {
            // Still on the way, the eyes on the other's. The head already
            // goes to its side, so that the noses have room.
            a.bend(-0.45 * fit.bend);
            a.neck *= vec3(0.45, 0.45, 0.80);
            a.head *= vec3(0.45, 0.45, 0.80);
            a.look = 0.5;
            a.tiptoe *= 0.4;
        }
        a.shift += along * (-0.5 * apart);
        a.shift += vec3(near.x, near.y.min(0.), near.z);
        a.tiptoe += near.y.max(0.) / 0.10;
        // Lips are not held still, and the breath is: it goes when they part.
        let since = t - b.touch;
        if step == 2 {
            let much = to(b.touch, 0.5) * (1. - to(b.off - 0.3, 0.3)) * c.warmth;
            let slow = TAU * (0.33 * since + if w.part == 0 { 0. } else { 0.31 });
            sh.head.z += 0.030 * much * slow.sin();
            sh.head.x += 0.018 * much * (0.7 * slow).cos();
            // After they parted for a moment the heads lie a little deeper to
            // their sides.
            sh.head.z += 0.022 * again * a.neck.z.signum();
            let held = to(b.near + 0.15, 0.6) * (1. - to(b.off - 0.25, 0.5));
            sh.breath += (0.42 - sh.breath) * 0.8 * held;
        } else if resting {
            // Forehead to forehead they rock a little, and breathe out.
            let much =
                c.warmth * smooth((t - b.off - 0.5) / 0.5) * (1. - smooth((out + 0.4) / 0.4));
            let slow = TAU * (0.38 * (t - b.off) + c.u(11));
            sh.head.y += 0.022 * much * slow.sin();
            sh.head.z += 0.012 * much * slow.cos();
            sh.breath += 0.35 * swell(t, b.off + 0.3, 0.45, b.off + 0.8, 0.9);
        }
        // Dear ones draw each other closer, and sway with it.
        let drawn = c.warmth * to(b.touch + 0.15, 0.8) * (1. - to(b.off - 0.1, 0.6));
        let rock = 0.10 * drawn * (TAU * (0.19 * since + c.u(12))).sin();
        a.weight += rock * if w.part == 0 { 1. } else { -1. };
        a.shrug(0.02, 0.06);
        hands(w, me, seen, fit, a, step);
    } else if step == 4 {
        // One more look at each other.
        a.bend(0.03);
        a.head += vec3(0.05, 0., 0.05 * (own(2) - 0.5));
        a.look = 0.95;
        sh.head.x += 0.035 * swell(out, 0.75, 0.30, 1.05, 0.45);
        hands(w, me, seen, fit, a, step);
    }
    let pace = match step {
        1 => Pace::of(0.62)
            .head(0.04, 0.72)
            .hand(0, 0.06, 0.62)
            .hand(1, 0.14, 0.62),
        2 => Pace::of(0.74)
            .head(0.02, 0.72)
            .hand(0, 0., 0.42)
            .hand(1, 0.02, 0.48),
        3 => Pace::of(0.70)
            .head(0., 0.62)
            .hand(0, 0., 0.5)
            .hand(1, 0., 0.5),
        // The hands let go of the back before the two straighten up.
        4 => Pace::of(1.05)
            .trunk(0.24, 1.00)
            .hips(0.24, 0.90)
            .head(0.16, 0.85)
            .hand(0, 0., 0.60)
            .hand(1, 0.05, 0.60),
        _ => Pace::of(1.0),
    };
    let long = if c.warmth > 0.4 { 2.3 } else { 0.8 };
    Moment {
        step,
        pace,
        over: out > long,
    }
}

/// Where the hands are meanwhile.
fn hands(w: &With, me: &Me, seen: &Seen, fit: &Fit, a: &mut Aim, step: u32) {
    let c = &w.common;
    let who = seen.who;
    let shoulder = |s: &crate::rig::Skeleton| s.at(0, bone::ARM).y;
    let tall = shoulder(me.skeleton) - seen.size * shoulder(&who.skeleton);
    // A thumb goes over the skin there, slowly to and fro.
    let slow = TAU * (0.42 * c.age + c.u(13));
    let caress = smooth((c.age - 1.1) / 0.8) * (1. - smooth((c.parting() + 0.2) / 0.5));
    let caress = caress * c.warmth * slow.sin();
    // The hand that goes to the face comes from the side the head leaves.
    let high = usize::from(c.u(9) < 0.68);
    let dear = matches!(c.deed, Deed::KissLips | Deed::Foreheads) || c.warmth > 0.6;
    for k in 0..2 {
        let (x, far) = (bone::sign(k), -bone::sign(k));
        let on = 1 - k;
        let face = match c.deed {
            Deed::KissLips => tall > -0.01,
            Deed::KissBrow => true,
            _ => dear,
        };
        let contact = if k == high && w.part == 0 && face {
            // There is no room for an arm between the two: it comes from
            // outside. Mouth to mouth it goes round the neck, else along the
            // jaw, the fingers behind the ear.
            let e = vec3(0.90 * x, lerp(-0.42, -0.16, smooth(-tall / 0.12)), 0.12);
            let contact = if c.deed == Deed::KissLips {
                let m = who.marks.nape[on].by(0.006 * far, 0.004 + 0.009 * caress, 0.008);
                seen.on(
                    m.facing(vec3(0.80 * far, 0., -0.80)),
                    vec3(-0.80 * far, 0.42, -0.42),
                    Touch::Palm,
                )
            } else {
                let m = who.marks.jaw[on].by(0., 0.004 * caress, 0.003 * caress);
                seen.on(m, vec3(0., 0.90, -0.44), Touch::Palm)
            };
            Some(contact.gap(0.004).elbow(e.x, e.y, e.z, 1.6))
        } else if w.part == 0 && !dear {
            // A hand on the arm is enough.
            (k == high).then(|| {
                seen.on(who.marks.sleeve[on], vec3(0., 0.95, -0.10), Touch::Palm)
                    .gap(0.004)
                    .elbow(0.80 * x, -0.60, 0.05, 0.9)
            })
        } else if tall > 0.03 || w.part == 0 && (face || k != high) {
            Some(if step == 4 {
                // At arm's length again: the hands slide to the sides, round
                // the flank and not through it.
                let fingers = vec3(0.10 * far, 0.30, -0.95);
                let near = smooth((c.parting() - 0.22) / 0.40);
                seen.on(who.marks.waist[on], fingers, Touch::Palm)
                    .gap(lerp(0.10, 0.004, near))
                    .elbow(0.92 * x, -0.38, 0.05, 1.2)
            } else {
                // Round the waist, as far as the arm goes.
                let [px, y] = fit.palms[k];
                let spot = back(who, far * px, y - 0.075 + 0.016 * caress);
                let e = Lies::Under.elbow(x);
                let rests = seen
                    .on(spot, Lies::Under.along(far), Touch::Palm)
                    .gap(0.004)
                    .elbow(e.x, e.y, e.z, 0.9);
                let comes = reach((c.age - Beats::of(c).near - 0.05) / 0.90);
                go_round(seen, fit, k, &rests, 1. - comes, 0.)
            })
        } else if dear || k == high {
            // The smaller one holds on to the shoulders.
            let at = who.skeleton.at(on, bone::ARM);
            let spot = Spot {
                bone: CHEST,
                at: at + vec3(far * -0.030, 0.030, 0.046),
                out: vec3(far * 0.10, 0.62, 0.78),
            };
            Some(
                seen.on(
                    spot.facing(spot.out),
                    vec3(far * 0.10, 0.80, -0.58),
                    Touch::Palm,
                )
                .gap(0.017)
                .elbow(0.60 * x, -0.78, 0.10, 0.7),
            )
        } else {
            None
        };
        let Some(contact) = contact else { continue };
        if step == 1 {
            // On the way it only rises.
            let up = f32::from(u8::from(k == high));
            a.hands[k] = Hold::Hang(Hang {
                forward: lerp(0.45, 0.70, up),
                out: lerp(0.30, 0.42, up),
                inward: 0.10,
                elbow: lerp(0.85, 1.15, up),
                roll: 0.10,
                wrist: [-0.05, 0.],
                plumb: 0.5,
            });
            a.digits[k] = Digits::give();
        } else {
            // Round a waist the fingers follow it.
            let round = contact.spot.at.y < who.skeleton.rest[CHEST].y - 0.05;
            a.hands[k] = Hold::On(contact);
            let holds = if round { -0.15 } else { 0.4 } + 0.12 * caress;
            a.digits[k] = Digits::cup().lerp(&Digits::flat(), holds);
        }
    }
    a.first = high;
}
