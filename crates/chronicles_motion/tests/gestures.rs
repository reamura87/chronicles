//! What people do with a feeling, one thing after another.
use chronicles_motion::{
    act::Act,
    bone,
    breath::{Beat, Sob},
    gait::Way,
    marks::{Marks, Plain, Skin},
    math::unit,
    person::{Ask, Doing, Person},
    pose::Joints,
    rig::Skeleton,
};
use glam::{Quat, Vec3};

const DT: f32 = 1. / 60.;
/// The eyes of somebody in front of them.
const OTHER: Vec3 = Vec3::new(0., 1.60, 1.25);

fn level(_: f32, _: f32) -> f32 {
    0.
}

fn way() -> Way<'static> {
    Way {
        dt: DT,
        root: Vec3::ZERO,
        facing: 0.,
        scale: 1.,
        ground: &level,
    }
}

fn person(broad: bool, seed: u64) -> Person {
    let skeleton = Skeleton::plain(broad);
    let marks = Marks::measure(&skeleton, &Plain { broad });
    Person::new(skeleton, marks, seed, &way())
}

/// The skin of somebody with `belly` metres more in front of them.
struct Heavy {
    plain: Plain,
    belly: f32,
}

impl Heavy {
    fn more(&self, y: f32) -> f32 {
        self.belly * (-((y - 1.08) / 0.16).powi(2)).exp()
    }
}

impl Skin for Heavy {
    fn front(&self, x: f32, y: f32) -> Option<f32> {
        Some(self.plain.front(x, y)? + self.more(y))
    }
    fn back(&self, x: f32, y: f32) -> Option<f32> {
        Some(self.plain.back(x, y)? - 0.15 * self.more(y))
    }
    fn side(&self, y: f32, z: f32) -> Option<f32> {
        Some(self.plain.side(y, z)? + 0.5 * self.more(y))
    }
}

/// The same person after they have grown so fat and so old.
fn grown(broad: bool, seed: u64, weight: f32, old: f32) -> Person {
    let limbs = [0.30, 0.17, 0.27, 0.16].map(|k| 1. + k * weight);
    let skeleton = Skeleton::plain(broad).lived(weight, old, limbs);
    let skin = Heavy {
        plain: Plain { broad },
        belly: 0.12 * weight,
    };
    let marks = Marks::measure(&skeleton, &skin);
    Person::new(skeleton, marks, seed, &way())
}

fn weeping(d: &Doing) -> Option<Beat> {
    let tears = [
        Act::WipeTears,
        Act::HideFace,
        Act::HideEyes,
        Act::CrouchCrying,
    ];
    tears
        .contains(&d.act)
        .then(|| Sob::new(d.own, d.strength, 0.6).at(d.age))
}

/// Has somebody stand for a second, then do one thing after another, each
/// from the moment given with it.
fn play(broad: bool, me: u64, acts: &[(Act, u64, f32)], seconds: f32) -> Vec<Joints> {
    film(person(broad, me), me, acts, seconds)
}

fn film(mut p: Person, me: u64, acts: &[(Act, u64, f32)], seconds: f32) -> Vec<Joints> {
    (0..((seconds + 1.) / DT) as usize)
        .map(|i| {
            let t = i as f32 * DT - 1.;
            let now = acts.iter().rposition(|a| a.2 <= t);
            let doing = now.map(|k| {
                let (act, seed, from) = acts[k];
                Doing {
                    act,
                    own: me,
                    seed,
                    strength: 0.9,
                    age: t - from,
                    turn: k as u32 + 1,
                }
            });
            p.step(
                way(),
                &Ask {
                    act: doing,
                    look: Some(OTHER),
                    weeping: doing.and_then(|d| weeping(&d)),
                    ..Ask::default()
                },
            );
            p.joints().clone()
        })
        .collect()
}

/// Runs `f` for every number up to `n` on a few threads.
fn each<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let f = &f;
    std::thread::scope(|s| {
        let runs: Vec<_> = (0..threads)
            .map(|k| s.spawn(move || (k..n).step_by(threads).map(f).collect::<Vec<_>>()))
            .collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    })
}

/// The most a hand may be thrown about, in m/s². One that drives an axe into
/// wood is stopped by the wood; the hips and the head never are.
fn hard(act: Act) -> f32 {
    match act {
        Act::ChopTree | Act::LimbTree | Act::SplitLog | Act::Mine => 380.,
        // Nor does a blade wait for anybody.
        act if act.fences() => 380.,
        _ => 125.,
    }
}

/// The hardest a joint is thrown about from frame `from` on, in m/s².
fn jolt(run: &[Joints], b: usize, from: usize) -> f32 {
    run[from..]
        .windows(3)
        .map(|w| (w[2].all[b].at - 2. * w[1].all[b].at + w[0].all[b].at).length() / (DT * DT))
        .fold(0., f32::max)
}

#[test]
fn any_gesture_gives_way_to_any_other_without_a_jolt() {
    let pairs = each(480, |i| {
        let u = |k: u64| unit(i as u64 * 977 + 11, k);
        let pick = |k: u64| Act::ALL[(u(k) * Act::ALL.len() as f32) as usize % Act::ALL.len()];
        let (a, b) = (pick(1), pick(2));
        let cut = 0.15 + 4.5 * u(3) * u(3);
        let seed = |k: u64| (u(k) * 1e6) as u64;
        let acts = [(a, seed(4), 0.), (b, seed(5), cut)];
        let run = play(i % 3 == 0, 40 + i as u64 % 7, &acts, cut + 1.6);
        let from = ((cut + 1.) / DT) as usize - 3;
        let hands = [0, 1].map(|k| jolt(&run, bone::of(k, bone::HAND), from));
        let body = [bone::PELVIS, bone::HEAD].map(|b| jolt(&run, b, from));
        for j in run.iter().flat_map(|r| &r.all) {
            assert!(j.at.is_finite() && j.turn.is_finite(), "{a:?} -> {b:?}");
        }
        ((i, a, b, cut), body, hands[0].max(hands[1]))
    });
    // A blow and a fright are sudden by nature. Everything else goes over
    // from wherever the last thing left the body.
    let calm = |a: Act| !matches!(a, Act::AlmostSlap | Act::Start | Act::Freeze | Act::Reel);
    for ((i, a, b, cut), [pelvis, head], hands) in pairs {
        if calm(a) && calm(b) {
            let what = format!("{i}: {a:?} -> {b:?} after {cut:.2} s");
            assert!(pelvis < 30., "{what}: the hips jump, {pelvis:.0} m/s²");
            assert!(head < 50., "{what}: the head jumps, {head:.0} m/s²");
            assert!(
                hands < hard(a).max(hard(b)),
                "{what}: a hand jumps, {hands:.0} m/s²"
            );
        }
    }
}

#[test]
fn old_and_heavy_bodies_do_it_all_and_nothing_jumps() {
    const BUILDS: [(f32, f32); 3] = [(1., 0.), (0., 1.), (1., 1.)];
    let n = Act::ALL.len();
    let runs = each(2 * BUILDS.len() * n, |i| {
        let (act, broad) = (Act::ALL[i % n], i / n % 2 == 0);
        let (weight, old) = BUILDS[i / n / 2];
        let me = 40 + i as u64 % 7;
        let run = film(
            grown(broad, me, weight, old),
            me,
            &[(act, 3 + i as u64, 0.)],
            5.,
        );
        for j in run.iter().flat_map(|r| &r.all) {
            assert!(
                j.at.is_finite() && j.turn.is_finite(),
                "{act:?} {weight} {old}"
            );
        }
        let hands = [0, 1].map(|k| jolt(&run, bone::of(k, bone::HAND), 50));
        let body = [bone::PELVIS, bone::HEAD].map(|b| jolt(&run, b, 50));
        ((act, broad, weight, old), body, hands[0].max(hands[1]))
    });
    for (what, [pelvis, head], hands) in runs {
        if !matches!(what.0, Act::AlmostSlap | Act::Start | Act::Freeze) {
            assert!(pelvis < 30., "{what:?}: the hips jump, {pelvis:.0} m/s²");
            assert!(head < 50., "{what:?}: the head jumps, {head:.0} m/s²");
            assert!(
                hands < hard(what.0),
                "{what:?}: a hand jumps, {hands:.0} m/s²"
            );
        }
    }
}

#[test]
fn years_bend_the_back_and_a_belly_keeps_the_arms_away() {
    for broad in [true, false] {
        let stands = |weight, old| {
            film(grown(broad, 7, weight, old), 7, &[], 1.5)
                .pop()
                .unwrap()
        };
        let (plain, heavy, old) = (stands(0., 0.), stands(1., 0.), stands(0., 1.));
        let ahead = |j: &Joints| j.all[bone::HEAD].at.z - j.all[bone::PELVIS].at.z;
        assert!(
            ahead(&old) > ahead(&plain) + 0.06,
            "{} {}",
            ahead(&old),
            ahead(&plain)
        );
        assert!(old.all[bone::HEAD].at.y < plain.all[bone::HEAD].at.y - 0.02);
        // A belly is held against with the back.
        assert!(ahead(&heavy) < ahead(&plain) + 0.01);
        let apart =
            |j: &Joints, part| j.all[bone::of(1, part)].at.x - j.all[bone::of(0, part)].at.x;
        assert!(apart(&heavy, bone::HAND) > apart(&plain, bone::HAND) + 0.03);
        assert!(apart(&heavy, bone::FOOT) > apart(&plain, bone::FOOT) + 0.03);
        // The eyes still look where they looked.
        let looks = |j: &Joints| (j.all[bone::HEAD].turn * Vec3::Z).y;
        assert!(
            (looks(&old) - looks(&plain)).abs() < 0.16,
            "{} {}",
            looks(&old),
            looks(&plain)
        );
    }
}

#[test]
fn the_old_take_shorter_steps() {
    let steps = |weight, old| {
        let mut p = grown(true, 7, weight, old);
        let mut at = Vec3::ZERO;
        for _ in 0..(5. / DT) as usize {
            at.z += 0.9 * DT;
            p.step(Way { root: at, ..way() }, &Ask::default());
        }
        let g = p.body.walker.gait(true);
        assert!(g.walking && g.amount > 0.9);
        g.period
    };
    let (plain, old, heavy) = (steps(0., 0.), steps(0., 1.), steps(1., 0.));
    assert!(
        old < 0.90 * plain && heavy < plain && old < heavy,
        "{plain} {old} {heavy}"
    );
}

#[test]
fn nobody_stops_breathing_whatever_they_do() {
    let runs = each(Act::ALL.len() * 2, |i| {
        let (act, broad) = (Act::ALL[i / 2], i % 2 == 0);
        let run = play(broad, 7, &[(act, 3, 0.)], 9.);
        // How far the breastbone stands out from the spine, and how high the
        // shoulders ride on the chest.
        let s = Skeleton::plain(broad);
        let bone = s.rest[bone::CHEST] + Vec3::new(0., 0.02, 0.13);
        let out = |j: &Joints| {
            let c = &j.all[bone::CHEST];
            (c.place(s.rest[bone::CHEST], bone) - c.at).dot(c.turn * Vec3::Z)
        };
        // Everybody takes at least two breaths in nine seconds, and at no
        // time goes longer than five without one.
        let least = run
            .windows((5. / DT) as usize)
            .step_by(20)
            .map(|w| {
                let (lo, hi) = w
                    .iter()
                    .map(out)
                    .fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)));
                hi - lo
            })
            .fold(f32::MAX, f32::min);
        (act, broad, least)
    });
    for (act, broad, moved) in runs {
        assert!(
            (0.0030..0.020).contains(&moved),
            "{act:?}, broad {broad}: the breast moves {:.1} mm",
            1000. * moved
        );
    }
}

#[test]
fn aim_morph_and_tell_phrases_blend_continuously_without_freezing() {
    use chronicles_motion::aim::Aim;
    let mut a = Aim::plainly();
    let mut b = Aim::plainly();
    b.pelvis.x = 0.24;
    b.head.y = 0.42;
    b.hang(0, |h| {
        h.elbow = 1.4;
        h.forward = 0.3;
    });
    let m0 = Aim::morph(&a, &b, 0., 0., [0., 0.]);
    let m1 = Aim::morph(&a, &b, 1., 1., [1., 1.]);
    let mid = Aim::morph(&a, &b, 0.5, 0.5, [0.5, 0.5]);
    assert_eq!(m0.pelvis, a.pelvis);
    assert_eq!(m1.pelvis, b.pelvis);
    assert!((mid.pelvis.x - 0.12).abs() < 1e-5);
    assert!((mid.head.y - 0.21).abs() < 1e-5);
    a.weight = 0.0;
    let _ = a;

    // Continuous Tell across multiple phrases stays smooth with zero harsh jolts.
    let run = play(true, 17, &[(Act::Tell, 99, 0.)], 8.0);
    let hands = [0, 1].map(|k| jolt(&run, bone::of(k, bone::HAND), 60));
    let pelvis = jolt(&run, bone::PELVIS, 60);
    let head = jolt(&run, bone::HEAD, 60);
    assert!(pelvis < 25., "Tell pelvis jolt too high: {pelvis:.1}");
    assert!(head < 40., "Tell head jolt too high: {head:.1}");
    assert!(
        hands[0].max(hands[1]) < 95.,
        "Tell hand jolt too high: {hands:?}"
    );

    // Conversational A -> B direct transitions stay smooth and finite.
    let pairs = [
        (Act::Tell, Act::Point),
        (Act::Point, Act::Tell),
        (Act::ClaspHands, Act::Tell),
        (Act::Shrug, Act::LeanIn),
        (Act::Tell, Act::HandOnHeart),
    ];
    for (idx, (first, second)) in pairs.into_iter().enumerate() {
        let cut = 1.6;
        let run = play(
            idx % 2 == 0,
            23 + idx as u64,
            &[(first, 11, 0.), (second, 29, cut)],
            4.0,
        );
        let from = ((cut - 0.1) / DT) as usize;
        let p = jolt(&run, bone::PELVIS, from);
        let h = jolt(&run, bone::HEAD, from);
        let hand = [0, 1]
            .map(|k| jolt(&run, bone::of(k, bone::HAND), from))
            .into_iter()
            .fold(0., f32::max);
        assert!(p < 30., "{first:?}->{second:?} pelvis jolt {p:.1}");
        assert!(h < 50., "{first:?}->{second:?} head jolt {h:.1}");
        assert!(hand < 125., "{first:?}->{second:?} hand jolt {hand:.1}");
    }
}

fn assert_no_arm_twist(
    label: &str,
    s: &Skeleton,
    pose: &chronicles_motion::pose::Pose,
    j: &Joints,
    check_behind_back: bool,
) {
    use chronicles_motion::math::untwist;
    for side in 0..2 {
        let rest = &s.arm[side];
        let sx = bone::sign(side);
        let arm = &pose.arm[side];
        assert!(
            arm.roll.abs() <= 1.70,
            "{label} side={side}: roll={} exceeds 1.70",
            arm.roll
        );
        let upper_rel = j.all[bone::of(side, bone::ARM)].turn.inverse()
            * j.all[bone::of(side, bone::ARM_LOW)].turn;
        let upper_twist = untwist(upper_rel, rest.upper).1.abs();
        assert!(
            upper_twist < 0.85,
            "{label} side={side}: upper twist jump {upper_twist:.3} rad"
        );
        let delt_rel = j.all[bone::of(side, bone::DELTOID)].turn.inverse()
            * j.all[bone::of(side, bone::ARM)].turn;
        let delt_twist = untwist(delt_rel, rest.upper).1.abs();
        assert!(
            delt_twist < 0.85,
            "{label} side={side}: deltoid twist jump {delt_twist:.3} rad"
        );
        let fore_rel = j.all[bone::of(side, bone::FOREARM)].turn.inverse()
            * j.all[bone::of(side, bone::FOREARM_LOW)].turn;
        let fore_twist = untwist(fore_rel, rest.lower).1.abs();
        assert!(
            fore_twist < 0.65,
            "{label} side={side}: forearm twist jump {fore_twist:.3} rad"
        );
        let wrist_rel = j.all[bone::of(side, bone::FOREARM_LOW)].turn.inverse()
            * j.all[bone::of(side, bone::HAND)].turn;
        let wrist_twist = untwist(wrist_rel, rest.lower).1.abs();
        assert!(
            wrist_twist < 0.65,
            "{label} side={side}: wrist twist jump {wrist_twist:.3} rad"
        );
        if check_behind_back {
            let u = (arm.upper * rest.upper).normalize_or(glam::Vec3::NEG_Y);
            assert!(
                !(u.z < -0.25 && sx * u.x < -0.22),
                "{label} side={side}: upper arm crossed behind spine u={u:?}"
            );
        }
    }
}

#[test]
fn universal_arm_rigging_has_no_candy_wrapper_twist_or_behind_back_arms() {
    use chronicles_motion::{
        gait::Gait,
        math::signed,
        neural::{BodyIntent, NeuralDrive},
        pose::Pose,
        together::{Common, Deed, Partner, Plan, With},
    };
    use glam::Quat;
    use std::f32::consts::PI;

    // 1. All 59 Acts on both male and female builds.
    for broad in [true, false] {
        for (idx, &act) in Act::ALL.iter().enumerate() {
            let mut p = person(broad, 100 + idx as u64);
            let s = p.body.skeleton.clone();
            for frame in 0..90 {
                let t = frame as f32 * 0.04;
                p.step(
                    way(),
                    &Ask {
                        act: Some(Doing {
                            act,
                            own: 100 + idx as u64,
                            seed: 55 + idx as u64,
                            strength: 0.95,
                            age: t,
                            turn: 1,
                        }),
                        look: Some(OTHER),
                        ..Ask::default()
                    },
                );
                if frame % 6 == 0 {
                    assert_no_arm_twist(
                        &format!("act={act:?} broad={broad} t={t:.2}"),
                        &s,
                        &p.body.pose,
                        p.joints(),
                        true,
                    );
                }
            }
        }
    }

    // 2. Neural motion rollout.
    for broad in [true, false] {
        let mut p = person(broad, 777);
        let s = p.body.skeleton.clone();
        let intents = [
            BodyIntent::from_keywords("warm open welcoming smile"),
            BodyIntent::from_keywords("angry tense point accuse"),
            BodyIntent::from_keywords("sad shy guarded fold"),
        ];
        for (k, intent) in intents.into_iter().enumerate() {
            for frame in 0..75 {
                let drive = NeuralDrive {
                    intent,
                    lookahead: if frame % 20 < 8 { 0.7 } else { 0.1 },
                    expressiveness: 0.95,
                    blend: 1.0,
                    talking: true,
                    seed: 900 + k as u64,
                };
                p.step(
                    way(),
                    &Ask {
                        speech: 0.6,
                        stress: 0.5,
                        neural: Some(drive),
                        look: Some(OTHER),
                        ..Ask::default()
                    },
                );
                if frame % 5 == 0 {
                    assert_no_arm_twist(
                        &format!("neural k={k} broad={broad} f={frame}"),
                        &s,
                        &p.body.pose,
                        p.joints(),
                        true,
                    );
                }
            }
        }
    }

    // 3. All `together` deeds (accepted AND resisted), including Carry steps 1/2/3/5.
    let make_partner = |male: bool, root: Vec3, facing: f32| {
        let skeleton = Skeleton::plain(male);
        let marks = Marks::measure(&skeleton, &Plain { broad: male });
        let joints = Pose::rest(&skeleton).joints(&skeleton);
        Partner {
            skeleton,
            marks,
            joints,
            root,
            facing,
            scale: 1.0,
            gait: Gait::default(),
        }
    };
    let deeds = [
        Deed::Carry,
        Deed::Hug,
        Deed::KissLips,
        Deed::Handshake,
        Deed::Salim,
        Deed::HandInHand,
        Deed::HighFive,
        Deed::Pinky,
        Deed::Flower,
        Deed::Avow,
        Deed::Ring,
        Deed::Vows,
        Deed::Dance,
        Deed::Foreheads,
    ];
    // An offer is never forced on anybody.
    let forced = |deed: Deed| deeds[..6].contains(&deed);
    for deed in deeds {
        for resisted in [false, true] {
            if resisted && !forced(deed) {
                continue;
            }
            let mut a = person(true, 11);
            let mut b = person(false, 22);
            let sa = a.body.skeleton.clone();
            let sb = b.body.skeleton.clone();
            let pa = make_partner(true, Vec3::ZERO, 0.0);
            let pb = make_partner(false, Vec3::new(0.0, 0.0, 0.45), PI);
            let init_common = Common {
                deed,
                seed: 42,
                age: 0.0,
                leave: None,
                warmth: 0.6,
                comfort: 0.4,
                turn: 1,
                hand: 0,
                changed: f32::INFINITY,
                limp: false,
                resisted,
                place: None,
            };
            let plan = Plan::new(&init_common, &pa, &pb);
            let whole = !forced(deed);
            let total_frames = match deed {
                Deed::Carry => 180,
                _ if whole => ((init_common.holds() + 1.5) / DT) as i32,
                _ => 120,
            };
            let leave_at = match deed {
                Deed::Carry => 2.1,
                _ if whole => f32::INFINITY,
                _ => 1.4,
            };
            let (b_root, b_facing) = if deed == Deed::Carry {
                plan.carried(Vec3::ZERO, 0.0)
            } else {
                (Vec3::new(0.0, 0.0, plan.apart), PI)
            };
            for frame in 0..total_frames {
                let t = frame as f32 * DT;
                let common = Common {
                    age: t,
                    leave: (t >= leave_at).then_some(t - leave_at),
                    ..init_common
                };
                let seen_a = a.seen(Vec3::ZERO, 0.0, 1.0);
                let seen_b = b.seen(b_root, b_facing, 1.0);
                let ask = Ask {
                    look: Some(OTHER),
                    ..Ask::default()
                };
                a.step_with(
                    way(),
                    &ask,
                    Some(&With {
                        common,
                        part: 0,
                        other: &seen_b,
                        plan: &plan,
                    }),
                );
                b.step_with(
                    Way {
                        root: b_root,
                        facing: b_facing,
                        ..way()
                    },
                    &ask,
                    Some(&With {
                        common,
                        part: 1,
                        other: &seen_a,
                        plan: &plan,
                    }),
                );
                if frame >= 4 && frame % 4 == 0 {
                    assert_no_arm_twist(
                        &format!("deed={deed:?} resisted={resisted} part=0 t={t:.2}"),
                        &sa,
                        &a.body.pose,
                        a.joints(),
                        true,
                    );
                    let check_part1_back = !(deed == Deed::Carry && !resisted && t >= 1.25);
                    assert_no_arm_twist(
                        &format!("deed={deed:?} resisted={resisted} part=1 t={t:.2}"),
                        &sb,
                        &b.body.pose,
                        b.joints(),
                        check_part1_back,
                    );
                }
            }
        }
    }

    // 3b. Limp corpse Carry (steps 1/2/3/5): corpse stays low on ground before lift
    // and after set-down, lifts aloft in step 3, and keeps all arm bones untwisted.
    {
        let mut a = person(true, 33);
        let mut b = person(false, 44);
        let sa = a.body.skeleton.clone();
        let sb = b.body.skeleton.clone();
        let pa = make_partner(true, Vec3::ZERO, 0.0);
        let pb = make_partner(false, Vec3::new(0.0, 0.0, 0.45), PI);
        let init_common = Common {
            deed: Deed::Carry,
            seed: 99,
            age: 0.0,
            leave: None,
            warmth: 0.0,
            comfort: 0.0,
            turn: 1,
            hand: 0,
            changed: f32::INFINITY,
            limp: true,
            resisted: false,
            place: None,
        };
        let plan = Plan::new(&init_common, &pa, &pb);
        let (b_root, b_facing) = plan.carried(Vec3::ZERO, 0.0);
        let leave_at = 2.4;
        for frame in 0..240 {
            let t = frame as f32 * DT;
            let common = Common {
                age: t,
                leave: (t >= leave_at).then_some(t - leave_at),
                ..init_common
            };
            let seen_a = a.seen(Vec3::ZERO, 0.0, 1.0);
            let seen_b = b.seen(b_root, b_facing, 1.0);
            let ask = Ask::default();
            a.step_with(
                way(),
                &ask,
                Some(&With {
                    common,
                    part: 0,
                    other: &seen_b,
                    plan: &plan,
                }),
            );
            b.step_with(
                Way {
                    root: b_root,
                    facing: b_facing,
                    ..way()
                },
                &ask,
                Some(&With {
                    common,
                    part: 1,
                    other: &seen_a,
                    plan: &plan,
                }),
            );
            let pelvis_y = b.joints().all[bone::PELVIS].at.y;
            if frame == 25 {
                assert!(
                    pelvis_y < 0.45,
                    "limp corpse must stay lying on ground before lift, y={pelvis_y:.3}"
                );
            }
            if frame == 135 {
                assert!(
                    pelvis_y > 0.70,
                    "limp corpse must be lifted aloft in step 3, y={pelvis_y:.3}"
                );
            }
            if frame == 220 {
                assert!(
                    pelvis_y < 0.45,
                    "limp corpse must lower back onto ground, y={pelvis_y:.3}"
                );
            }
            if frame >= 4 && frame % 4 == 0 {
                assert_no_arm_twist(
                    &format!("limp_carry part=0 t={t:.2}"),
                    &sa,
                    &a.body.pose,
                    a.joints(),
                    true,
                );
                assert_no_arm_twist(
                    &format!("limp_carry part=1 t={t:.2}"),
                    &sb,
                    &b.body.pose,
                    b.joints(),
                    true,
                );
            }
        }
    }

    // 4. Overhead & extreme random arm poses passed through limit + Pose::joints().
    for broad in [true, false] {
        let s = Skeleton::plain(broad);
        for i in 0..120 {
            let mut pose = Pose::rest(&s);
            for side in 0..2 {
                let key = i * 2 + side as u64;
                let q = if i < 20 {
                    // Explicitly sweep straight overhead near the ±PI singularity.
                    Quat::from_rotation_x(-2.6 - 0.55 * (i as f32 / 19.0))
                        * Quat::from_axis_angle(s.arm[side].upper, signed(1, key) * 2.5)
                } else {
                    Quat::from_euler(
                        glam::EulerRot::XYZ,
                        signed(2, key) * PI,
                        signed(3, key) * PI,
                        signed(4, key) * PI,
                    )
                };
                pose.arm[side].upper = q.normalize();
                pose.arm[side].elbow = 0.0 + 2.8 * (signed(5, key) * 0.5 + 0.5);
                pose.arm[side].roll = signed(6, key) * 3.0;
                pose.arm[side].wrist = Quat::from_euler(
                    glam::EulerRot::XYZ,
                    signed(7, key) * 2.0,
                    signed(8, key) * 2.0,
                    signed(9, key) * 2.0,
                );
                pose.arm[side].limit(&s, side);
            }
            let j = pose.joints(&s);
            assert_no_arm_twist(
                &format!("extreme broad={broad} i={i}"),
                &s,
                &pose,
                &j,
                false,
            );
        }
    }
}

/// Everything a day brings, one after another: standing, setting off, a hand
/// at the chin on the way, a turn, a stop, a load. No joint ever leaps.
#[test]
fn whatever_follows_what_no_joint_leaps() {
    use chronicles_motion::{
        neural::NeuralDrive,
        person::Mood,
        swivel::{Manner, Swivel},
    };
    let runs = each(6, |i| {
        let mut p = person(i % 2 == 0, 90 + i as u64);
        let (mut root, mut facing, mut swivel) = (Vec3::ZERO, 0_f32, Swivel::default());
        let mut speed = 0_f32;
        let parts = [
            bone::HEAD,
            bone::CHEST,
            bone::of(0, bone::HAND),
            bone::of(1, bone::HAND),
        ];
        let mut was: Option<[Vec3; 4]> = None;
        let mut worst = [(0_f32, 0_f32); 4];
        let mut turned = 0_f32;
        for frame in 0..(24. / DT) as usize {
            let t = frame as f32 * DT;
            let walks = (3. ..8.).contains(&t) || (14. ..19.).contains(&t);
            let goal = if t < 6. { 0. } else { 2.4 };
            speed += (if walks { 1.3 } else { 0. } - speed) * (1. - (-3. * DT).exp());
            let next = if walks {
                swivel.step(facing, goal, Manner::AFOOT, DT)
            } else {
                swivel.stands(facing, goal, Manner::STANDING, DT)
            };
            let next = p.body.walker.allow(next);
            swivel.held(facing, next, DT);
            turned = turned.max((next - facing).abs() / DT);
            facing = next;
            root += Quat::from_rotation_y(facing) * Vec3::Z * (speed * DT);
            let act = |act, turn, from: f32| Doing {
                act,
                own: 5,
                seed: 9,
                strength: 0.8,
                age: t - from,
                turn,
            };
            let act = match t {
                t if (2. ..5.5).contains(&t) => Some(act(Act::HandToChin, 1, 2.)),
                t if (9. ..12.).contains(&t) => Some(act(Act::RubNeck, 2, 9.)),
                t if (15. ..18.).contains(&t) => Some(act(Act::HugSelf, 3, 15.)),
                t if t > 19.5 => Some(act(Act::Carry, 4, 19.5)),
                _ => None,
            };
            let mood = Mood {
                droop: if t > 10. { 0.8 } else { -0.2 },
                ..Mood::default()
            };
            let ask = Ask {
                act,
                mood,
                bound: Some(goal),
                neural: (t < 13.).then(|| NeuralDrive {
                    blend: 0.6,
                    ..NeuralDrive::default()
                }),
                ..Ask::default()
            };
            p.step(
                Way {
                    dt: DT,
                    root,
                    facing,
                    scale: 1.,
                    ground: &level,
                },
                &ask,
            );
            // Seen from the figure itself, so that its way does not count.
            let j = p.joints();
            let now = parts.map(|b| j.all[b].at);
            if let Some(was) = was.filter(|_| t > 1.) {
                for k in 0..4 {
                    let v = now[k].distance(was[k]) / DT;
                    if v > worst[k].0 {
                        worst[k] = (v, t);
                    }
                }
            }
            was = Some(now);
        }
        (worst, turned)
    });
    for (i, (worst, turned)) in runs.into_iter().enumerate() {
        println!("{i}: {worst:.2?}, turns {turned:.1} rad/s");
        for (k, most) in [1.0, 0.9, 4.5, 4.5].into_iter().enumerate() {
            let (v, t) = worst[k];
            assert!(v < most, "somebody {i}, part {k}: {v} m/s at {t} s");
        }
        assert!(turned > 1., "{i}: hardly turns");
    }
}

/// The head sets out on a turn before the hips do.
#[test]
fn the_head_leads_into_a_turn() {
    use chronicles_motion::swivel::{Manner, Swivel};
    for side in [1., -1.] {
        let mut p = person(true, 4);
        let (mut facing, mut swivel) = (0_f32, Swivel::default());
        let yaw = |p: &Person, b: usize| {
            let f = p.joints().all[b].turn * Vec3::Z;
            f.x.atan2(f.z)
        };
        let mut came = [None; 3];
        for frame in 0..240 {
            let goal = if frame < 60 { 0. } else { 1.4 * side };
            let to = swivel.stands(facing, goal, Manner::STANDING, DT);
            let to = p.body.walker.allow(to);
            swivel.held(facing, to, DT);
            facing = to;
            let ask = Ask {
                bound: Some(goal),
                ..Ask::default()
            };
            p.step(
                Way {
                    dt: DT,
                    facing,
                    ..way()
                },
                &ask,
            );
            for (k, b) in [bone::HEAD, bone::CHEST, bone::PELVIS]
                .into_iter()
                .enumerate()
            {
                if frame > 60 && came[k].is_none() && (facing + yaw(&p, b)) * side > 0.5 {
                    came[k] = Some(frame - 60);
                }
            }
        }
        let [head, chest, hips] = came.map(|c| c.expect("comes round") as f32 * DT);
        println!("half way round: head {head:.2} s, chest {chest:.2} s, hips {hips:.2} s");
        assert!(head < chest && head + 0.15 < hips && chest < hips && hips < 1.2);
    }
}

/// Up beside the head, a clap, and down again: quick, and yet no jerk.
#[test]
fn hands_go_up_for_a_high_five_without_a_jerk() {
    use chronicles_motion::{
        bone,
        gait::Gait,
        pose::Pose,
        together::{Common, Deed, Partner, Plan, With},
    };
    use std::f32::consts::PI;
    let mut two = [person(true, 11), person(false, 22)];
    let s = two.each_ref().map(|p| p.body.skeleton.clone());
    let seen = [0, 1].map(|k: usize| Partner {
        marks: Marks::measure(&s[k], &Plain { broad: k == 0 }),
        joints: Pose::rest(&s[k]).joints(&s[k]),
        skeleton: s[k].clone(),
        root: Vec3::Z * 0.6 * k as f32,
        facing: PI * k as f32,
        scale: 1.0,
        gait: Gait::default(),
    });
    let mut common = Common {
        deed: Deed::HighFive,
        seed: 42,
        age: 0.0,
        leave: None,
        warmth: 0.6,
        comfort: 0.,
        turn: 1,
        hand: 0,
        changed: f32::INFINITY,
        limp: false,
        resisted: false,
        place: None,
    };
    let plan = Plan::new(&common, &seen[0], &seen[1]);
    let (root, turn) = ([Vec3::ZERO, Vec3::Z * plan.apart], [0., PI]);
    for k in [0, 1] {
        for _ in 0..60 {
            let way = Way {
                root: root[k],
                facing: turn[k],
                ..way()
            };
            two[k].step_with(way, &Ask::default(), None);
        }
    }
    let mut was: Vec<[Vec3; 3]> = Vec::new();
    let (mut most, mut near) = ((0_f32, 0., 0), f32::MAX);
    for i in 0..(2.4 / DT) as usize {
        let now = [0, 1].map(|k| two[k].seen(root[k], turn[k], 1.0));
        for k in 0..2 {
            let way = Way {
                root: root[k],
                facing: turn[k],
                ..way()
            };
            let with = With {
                common,
                part: k,
                other: &now[1 - k],
                plan: &plan,
            };
            two[k].step_with(way, &Ask::default(), Some(&with));
        }
        common.age += DT;
        let at = |k: usize, b: usize| {
            root[k] + Quat::from_rotation_y(turn[k]) * two[k].joints().all[b].at
        };
        let limbs = [bone::ELBOW, bone::HAND].map(|b| bone::of(0, b));
        let now: Vec<Vec3> = (0..4).map(|n| at(n / 2, limbs[n % 2])).collect();
        near = near.min(now[1].distance(now[3]));
        if was.is_empty() {
            was = now.iter().map(|p| [*p; 3]).collect();
        }
        for (n, (old, p)) in was.iter_mut().zip(now).enumerate() {
            let push = ((p - old[2]) - (old[2] - old[1])) / (DT * DT);
            if i > 2 && push.length() > most.0 {
                most = (push.length(), common.age, n);
            }
            *old = [old[1], old[2], p];
        }
    }
    println!("clap {most:.3?}, wrists {near} m apart");
    assert!(near < 0.16, "the palms meet: {near} m");
    assert!(most.0 < 62., "{most:?}");
}

/// The ring is between finger and thumb until it is on the finger, and what
/// is given never leaps from one hand into the other.
#[test]
fn a_gift_goes_from_hand_to_hand_without_a_leap() {
    use chronicles_motion::{
        gait::Gait,
        pose::Pose,
        together::{Common, Deed, Partner, Plan, With, gift},
    };
    use std::f32::consts::PI;
    for (deed, most) in [(Deed::Ring, 0.030), (Deed::Flower, 0.075)] {
        for (one, other) in [(true, false), (false, true), (true, true)] {
            let mut two = [person(one, 11), person(other, 22)];
            let s = two.each_ref().map(|p| p.body.skeleton.clone());
            let seen = [0, 1].map(|k: usize| Partner {
                marks: Marks::measure(
                    &s[k],
                    &Plain {
                        broad: [one, other][k],
                    },
                ),
                joints: Pose::rest(&s[k]).joints(&s[k]),
                skeleton: s[k].clone(),
                root: Vec3::Z * 0.6 * k as f32,
                facing: PI * k as f32,
                scale: 1.0,
                gait: Gait::default(),
            });
            let mut common = Common {
                deed,
                seed: 42,
                age: 0.0,
                leave: None,
                warmth: 0.9,
                comfort: 0.,
                turn: 1,
                hand: 0,
                changed: f32::INFINITY,
                limp: false,
                resisted: false,
                place: None,
            };
            let plan = Plan::new(&common, &seen[0], &seen[1]);
            let root = [Vec3::ZERO, Vec3::Z * plan.apart];
            let turn = [0., PI];
            let mut was: Option<(usize, Vec3)> = None;
            let mut changed = 0;
            for _ in 0..(6.5 / DT) as usize {
                let now = [0, 1].map(|k| two[k].seen(root[k], turn[k], 1.0));
                for k in 0..2 {
                    let way = Way {
                        root: root[k],
                        facing: turn[k],
                        ..way()
                    };
                    let with = With {
                        common,
                        part: k,
                        other: &now[1 - k],
                        plan: &plan,
                    };
                    two[k].step_with(way, &Ask::default(), Some(&with));
                }
                common.age += DT;
                let held: Vec<_> = (0..2)
                    .filter_map(|k| {
                        let g = gift(&common, k, &s[k], two[k].joints())?;
                        Some((k, root[k] + Quat::from_rotation_y(turn[k]) * g.1))
                    })
                    .collect();
                assert!(held.len() < 2, "only one has it");
                let Some(&(by, at)) = held.first() else {
                    continue;
                };
                if let Some((before, old)) = was
                    && before != by
                {
                    changed += 1;
                    let leap = at - old;
                    println!("{deed:?} {one} {other}: {leap:?} {}", leap.length());
                    assert!(leap.length() < most, "{deed:?} {one} {other}: {leap:?}");
                }
                was = Some((by, at));
            }
            assert_eq!(changed, 1, "it is given once");
        }
    }
}
