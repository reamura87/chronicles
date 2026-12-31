//! A blow with an axe: up, over and into the wood at the very moment the
//! chips fly, and back without a jerk.
use chronicles_motion::{
    act::Act,
    bone,
    gait::Way,
    marks::{Marks, Plain},
    neural::{BodyIntent, NeuralDrive},
    person::{Ask, Doing, Person},
    rig::Skeleton,
};
use glam::Vec3;

const DT: f32 = 1. / 60.;
/// When `timber` has the blade arrive.
const HITS: f32 = 0.54;

fn level(_: f32, _: f32) -> f32 {
    0.
}

/// Where the grip and the head of the axe are, the way the edge looks, and
/// how far the lower hand is from the haft.
struct Seen {
    t: f32,
    grip: Vec3,
    head: Vec3,
    edge: Vec3,
    off: f32,
}

fn chops(act: Act, broad: bool, again: f32, seconds: f32) -> Vec<Seen> {
    driven(act, broad, again, seconds, None)
}

fn driven(
    act: Act,
    broad: bool,
    again: f32,
    seconds: f32,
    neural: Option<NeuralDrive>,
) -> Vec<Seen> {
    let way = || Way {
        dt: DT,
        root: Vec3::ZERO,
        facing: 0.,
        scale: 1.,
        ground: &level,
    };
    let s = Skeleton::plain(broad);
    let marks = Marks::measure(&s, &Plain { broad });
    let mut p = Person::new(s.clone(), marks, 7, &way());
    (0..((seconds + 1.) / DT) as usize)
        .map(|i| {
            let t = i as f32 * DT - 1.;
            let turn = (t / again).floor();
            let doing = (t >= 0.).then(|| Doing {
                act,
                own: 7,
                seed: 1,
                strength: 1.,
                age: t - turn * again,
                turn: turn as u32 + 1,
            });
            p.step(
                way(),
                &Ask {
                    act: doing,
                    neural,
                    look: Some(Vec3::new(0., 1.0, 1.2)),
                    ..Ask::default()
                },
            );
            let held = |k: usize| {
                let hand = &p.joints().all[bone::of(k, bone::HAND)];
                let palm = &s.palm[k];
                let at = hand.at + hand.turn * (palm.along * 0.068 + palm.face * 0.018);
                let up = (hand.turn * (palm.thumb * 0.94 + palm.along * 0.34)).normalize();
                (at, up, (hand.turn * palm.along).reject_from(up).normalize())
            };
            let (grip, up, edge) = held(0);
            let low = held(1).0 - grip;
            Seen {
                t,
                grip,
                head: grip + up * 0.55,
                edge,
                off: low.reject_from(up).length(),
            }
        })
        .collect()
}

#[test]
fn the_blade_is_raised_and_lands_when_the_chips_fly() {
    for act in [Act::ChopTree, Act::LimbTree, Act::SplitLog, Act::Mine] {
        for broad in [true, false] {
            let seen = chops(act, broad, 9., 1.6);
            let (mut fast, mut led, mut loose) = ((0_f32, 0_f32), 1_f32, 0_f32);
            let (mut high, mut after) = (0_f32, 0_f32);
            for w in seen.windows(2).filter(|w| w[0].t > 0.) {
                let (was, now) = (&w[0], &w[1]);
                let by = now.head - was.head;
                let v = by.length() / DT;
                if v > fast.0 {
                    fast = (v, now.t);
                }
                if v > 6. && now.t > 0.33 {
                    led = led.min(was.edge.dot(by.normalize()));
                }
                if now.t > 0.30 {
                    loose = loose.max(now.off);
                    high = high.max(now.head.y);
                }
                if now.t > HITS + 0.04 {
                    after = after.max(v);
                }
            }
            let hit = seen.iter().find(|s| s.t > HITS + 0.02).unwrap();
            let who = format!("{act:?} {broad}");
            println!(
                "{who}: fast {fast:.2?} led {led:.2} loose {loose:.3} high {high:.2} after {after:.1} hit {:.2} {:.2}",
                hit.head, hit.edge
            );
            // Over the shoulder, and then ever quicker down to the blow.
            assert!(high > 1.60, "{who}: only raised to {high}");
            assert!(
                fast.0 > 9. && (0.42..=HITS + 0.02).contains(&fast.1),
                "{who}: {fast:?}"
            );
            assert!(after < 7., "{who}: goes on at {after} m/s after the blow");
            // With the edge first, and in front of them.
            assert!(led > 0.45, "{who}: the edge does not lead, {led}");
            assert!(
                hit.head.z > 0.7 && hit.head.x.abs() < 0.35,
                "{who}: {}",
                hit.head
            );
            assert!(hit.edge.y < -0.5, "{who}: {}", hit.edge);
            // Both hands stay on one haft.
            assert!(loose < 0.06, "{who}: a hand is {loose} m off the haft");
        }
    }
}

#[test]
fn nothing_else_leads_the_arms_while_they_swing() {
    // Whoever stands is moved a little by the learned motion as well. It once
    // took the arms with it, and the axe never left the hip.
    let drive = NeuralDrive {
        intent: BodyIntent::neutral(),
        lookahead: 0.,
        expressiveness: 0.65,
        blend: 0.85,
        talking: false,
        seed: 7,
    };
    let seen = driven(Act::ChopTree, true, 9., 1.2, Some(drive));
    let high = seen
        .iter()
        .filter(|s| s.t > 0.)
        .fold(0_f32, |m, s| m.max(s.head.y));
    assert!(high > 1.60, "only raised to {high}");
}

#[test]
fn one_blow_flows_into_the_next() {
    // `timber` takes the next click from 72 % of a swing on.
    let run = chops(Act::ChopTree, true, 0.76, 4.);
    // And every one of them lands when its chips fly: the blade is quickest
    // just before, and at rest just after.
    let v = |t: f32| {
        let i = run.iter().position(|s| s.t >= t).unwrap();
        run[i].head.distance(run[i - 1].head) / DT
    };
    for k in 0..5 {
        let hits = k as f32 * 0.76 + HITS;
        let (before, after) = (v(hits - 0.05), v(hits + 0.04));
        assert!(before > 8. && after < 3., "blow {k}: {before} {after}");
    }
    let seen = each_step(&run);
    let worst = seen.iter().fold(0_f32, |m, v| m.max(*v));
    assert!(worst < 0.36, "the grip leaps {worst} m in a frame");
}

#[test]
fn a_stone_is_reached_lifted_and_put_away() {
    let (s, dt) = (Skeleton::plain(true), DT);
    let marks = Marks::measure(&s, &Plain { broad: true });
    let way = || Way {
        dt,
        root: Vec3::ZERO,
        facing: 0.,
        scale: 1.,
        ground: &level,
    };
    let mut p = Person::new(s, marks, 7, &way());
    let stone = Vec3::new(-0.05, 0.10, 0.62);
    let mut near = f32::MAX;
    let mut high = 0_f32;
    for i in 0..(2.6 / dt) as usize {
        let t = i as f32 * dt - 0.5;
        let doing = (0. ..Act::GATHERED).contains(&t).then_some(Doing {
            act: Act::Gather,
            own: 7,
            seed: 1,
            strength: 1.,
            age: t,
            turn: 1,
        });
        p.step(
            way(),
            &Ask {
                act: doing,
                lies: Some(stone),
                look: Some(stone),
                ..Ask::default()
            },
        );
        let hand = p.joints().all[bone::of(0, bone::HAND)].at;
        if (Act::GRABS - 0.08..Act::GRABS + 0.12).contains(&t) {
            near = near.min(hand.distance(stone));
        }
        if (Act::GRABS + 0.3..Act::STOWS).contains(&t) {
            high = high.max(hand.y);
        }
    }
    // The wrist is a hand's length from what the fingers hold.
    assert!(near < 0.17, "{near} m from the stone");
    assert!(high > 0.9, "only lifted to {high}");
}

/// Both hands go to the load, bring it up before the belly and leave it where
/// it is to stand, however fast somebody is about it.
#[test]
fn a_load_goes_up_and_down_with_both_hands() {
    for low in [0.14, 0.92] {
        let dt = DT;
        let s = Skeleton::plain(low < 0.5);
        let marks = Marks::measure(&s, &Plain { broad: low < 0.5 });

        let way = || Way {
            root: Vec3::ZERO,
            facing: 0.,
            scale: 1.,

            dt,
            ground: &level,
        };
        let mut p = Person::new(s, marks, 7, &way());
        let load = Vec3::new(0., low, 0.44);
        let (mut near, mut high, mut left) = (f32::MAX, 0_f32, f32::MAX);
        let mut last: Option<[Vec3; 2]> = None;
        let mut jump = 0_f32;
        for i in 0..(6. / dt) as usize {
            let t = i as f32 * dt - 0.5;
            let (act, turn, age) = match t {
                t if t < 0. => (None, 0, 0.),
                t if t < Act::LIFTED => (Some(Act::Lift), 1, t),
                t if t < 3.2 => (Some(Act::Carry), 2, t - Act::LIFTED),
                t if t < 3.2 + Act::EMPTY => (Some(Act::PutDown), 3, t - 3.2),
                _ => (None, 0, 0.),
            };
            let act = act.map(|act| Doing {
                act,
                own: 7,
                seed: 1,
                strength: 1.,
                age,
                turn,
            });
            p.step(
                way(),
                &Ask {
                    act,
                    lies: Some(load),
                    look: Some(load),
                    ..Ask::default()
                },
            );
            let hands = [0, 1].map(|k| p.joints().all[bone::of(k, bone::HAND)].at);
            let mid = hands[0].midpoint(hands[1]);
            if (Act::HOLDS - 0.05..Act::HOLDS + 0.05).contains(&t) {
                near = near.min(mid.distance(load));
            }
            if (Act::LIFTED..3.2).contains(&t) {
                high = high.max(mid.y);
            }
            if (3.2 + Act::LEAVES - 0.05..3.2 + Act::LEAVES + 0.05).contains(&t) {
                left = left.min(mid.distance(load));
            }
            if let Some(last) = last {
                let far = hands[0].distance(last[0]).max(hands[1].distance(last[1]));
                jump = jump.max(far);
            }
            last = Some(hands);
        }
        assert!(
            near < 0.17 && left < 0.17,
            "{near} and {left} m from the load"
        );
        assert!((0.88..1.25).contains(&high), "carried at {high}");
        assert!(jump < 0.075, "a hand jumps {jump} m in a frame");
    }
}

fn each_step(seen: &[Seen]) -> Vec<f32> {
    let far = |w: &[Seen]| w[1].grip.distance(w[0].grip);
    seen.windows(2).map(far).collect()
}
