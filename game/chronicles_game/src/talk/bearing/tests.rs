use super::*;
use crate::talk::seeds::{Set, natural};

fn person(k: u64) -> Persona {
    let seed = mix(k ^ 0x5eed);
    let seeds: Set = std::array::from_fn(|i| natural(seed, crate::talk::FACES[i]));
    Persona {
        seed,
        quick: 0.5,
        seeds,
    }
}

/// Lets time pass for one person, and says what they began and when.
fn acts(who: Persona, seconds: f32, show: impl Fn(f32) -> Showing) -> Vec<(f32, Gesture)> {
    let mut gestures = Gestures::default();
    let mut begun = Vec::new();
    let dt = 1. / 30.;
    let mut t = 0.;
    while t < seconds {
        // Everything takes four seconds here.
        let age = gestures.doing().map_or(0., |d| d.age);
        let now = gestures.step(who, k_broad(who), &show(t), dt, |_| age > 4.);
        if let Some(d) = now.act.filter(|d| d.age == 0.) {
            begun.push((t, d.act));
        }
        t += dt;
    }
    begun
}

fn k_broad(who: Persona) -> bool {
    who.seed % 2 == 0
}

#[test]
fn cinematic_gestures_keep_the_face_clear_without_interrupting_a_moving_hand() {
    let mut ordinary = Showing::plain(Cue::Curious, 1., 0);
    ordinary.apart = Some(1.4);
    let filmed = Showing {
        clear_face: true,
        ..ordinary
    };
    let who = (0..128)
        .map(person)
        .find(|&who| choose(who, false, &ordinary, 0, None) == Some(HandToChin))
        .unwrap();
    assert_ne!(choose(who, false, &filmed, 0, None), Some(HandToChin));
    let mut gestures = Gestures::default();
    let first = gestures
        .step(who, false, &ordinary, 0.01, |_| false)
        .act
        .unwrap();
    assert_eq!(first.act, HandToChin);
    let during = gestures
        .step(who, false, &filmed, 0.1, |_| false)
        .act
        .unwrap();
    assert_eq!((during.act, during.turn), (first.act, first.turn));
    assert!(during.age > first.age);

    let laugh = Showing {
        clear_face: true,
        ..Showing::plain(Cue::Laugh, 1., 0)
    };
    for k in 0..64 {
        let choice = choose(person(k), false, &laugh, 0, None);
        assert_ne!(choice, Some(CoverMouth));
    }
}

#[test]
fn the_seed_decides_what_a_feeling_does_with_somebody() {
    let mut own = std::collections::BTreeMap::new();
    for cue in [Cue::Laugh, Cue::Cry, Cue::Shy, Cue::Angry, Cue::Sad] {
        for k in 0..60 {
            let who = person(k);
            let show = Showing {
                apart: Some(1.4),
                hair: Hairdo {
                    side: true,
                    strand: true,
                    tied: Some(false),
                },
                fixed: true,
                ..Showing::plain(cue, 1., 0)
            };
            let first = choose(who, false, &show, 0, None);
            assert!(first.is_some(), "{cue:?}");
            assert_eq!(first, choose(who, false, &show, 0, None));
            *own.entry(format!("{cue:?}"))
                .or_insert_with(std::collections::BTreeMap::new)
                .entry(format!("{first:?}"))
                .or_insert(0) += 1;
        }
    }
    for (cue, ways) in own {
        // Everybody has their way, and nobody's is everybody's.
        assert!(ways.len() >= 4, "{cue}: {ways:?}");
        assert!(ways.values().all(|n| *n < 40), "{cue}: {ways:?}");
    }
}

#[test]
fn a_strong_feeling_shows_at_once_and_what_has_begun_comes_to_its_end() {
    for k in 0..40 {
        let who = person(k);
        // They talk happily, and then something is said that hurts.
        let begun = acts(who, 14., |t| {
            let cue = if t < 5. { Cue::Laugh } else { Cue::Cry };
            Showing {
                apart: Some(1.4),
                stirred: true,
                ..Showing::plain(cue, 0.95, u64::from(t >= 5.))
            }
        });
        assert!(begun[0].0 < 0.2, "{begun:?}");
        let after = begun.iter().find(|b| b.0 > 5.);
        // The laugh is let go of first, as soon as it can be.
        assert!(after.is_some_and(|b| b.0 < 9.), "{k}: {begun:?}");
        assert!(
            rows(Cue::Cry).iter().any(|r| r.0 == after.unwrap().1),
            "{begun:?}"
        );
        for pair in begun.windows(2) {
            assert!(pair[1].0 - pair[0].0 > 0.6, "{begun:?}");
        }
    }
}

#[test]
fn whoever_is_in_pain_shows_it_and_the_shocked_do_not_stand_like_anybody() {
    use Gesture::*;
    let count = |suffers: [f32; 3], company: bool| {
        let mut kinds = std::collections::BTreeMap::<String, u32>::new();
        for k in 0..60 {
            let who = person(k);
            let show = Showing {
                apart: company.then_some(1.4),
                suffers,
                leisure: 2.,
                ..Showing::plain(Cue::Calm, 0., 0)
            };
            for (_, act) in acts(who, 120., |_| show) {
                *kinds.entry(format!("{act:?}")).or_default() += 1;
            }
        }
        kinds
    };
    let of = |kinds: &std::collections::BTreeMap<String, u32>, acts: &[Gesture]| -> f32 {
        let n: u32 = acts
            .iter()
            .filter_map(|a| kinds.get(&format!("{a:?}")))
            .sum();
        n as f32 / 60.
    };
    // Nobody makes a show of being well.
    assert!(count([0.; 3], false).is_empty());
    let hurt = count([0.55, 0., 0.], false);
    assert!(of(&hurt, &[Wince, HoldWound]) > 1.8, "{hurt:?}");
    assert!(
        hurt.keys()
            .all(|k| ["Wince", "HoldWound", "Buckle"].contains(&k.as_str())),
        "{hurt:?}"
    );
    let less = count([0.55, 0., 0.], true);
    assert!(of(&less, &[Wince, HoldWound]) < 0.75 * of(&hurt, &[Wince, HoldWound]));
    let weak = count([0., 0.8, 0.], false);
    assert!(
        of(&weak, &[Dizzy, Slump, HangHead, RubEyes]) > 1.5,
        "{weak:?}"
    );
    let shocked = count([0., 0., 0.9], false);
    assert!(
        of(&shocked, &[Cower, CrouchCrying, Rock, HugSelf, Shrink]) > 1.5,
        "{shocked:?}"
    );
}

#[test]
fn hands_that_are_with_somebody_do_nothing_else() {
    let who = person(7);
    let begun = acts(who, 20., |t| Showing {
        taken: t > 1. && t < 15.,
        apart: Some(1.),
        ..Showing::plain(Cue::Laugh, 1., 3)
    });
    assert!(begun.iter().all(|b| b.0 <= 1. || b.0 > 15.), "{begun:?}");
}

#[test]
fn two_who_talk_from_too_near_make_room() {
    let at = |x: f32, z: f32| Vec3::new(x, 0., z);
    let flat = |a: Vec3, b: Vec3| (a - b).with_y(0.).length();
    let near = 1.25;
    // In one and the same place, a step apart and a good way apart.
    for k in 0..240 {
        let way = Quat::from_rotation_y(k as f32 * 0.4) * Vec3::Z;
        let far = (k % 12) as f32 * 0.1;
        let homes = [at(3., -2.), at(3., -2.) + way * far];
        let shown = [homes[0], homes[1] + way * 0.3];
        // Free, a wall behind the other one, one behind the player, and both.
        let open = |to: Vec3| {
            let along = (to - homes[0]).dot(way);
            (k & 1 == 0 || along < far + 0.2) && (k & 2 == 0 || along > -0.1)
        };
        let room = Room::between(homes, shown, near, &open).unwrap();
        let (me, other) = (homes[0] + room.back, room.other(near));
        assert!((flat(me, other) - near).abs() < 1e-3, "{k}: {me} {other}");
        assert!(open(other) && (room.back == Vec3::ZERO || open(me)), "{k}");
        assert!(room.holds(homes) && !room.holds([homes[0] + Vec3::X, homes[1]]));
        // Where nothing is in the way nobody walks through the other one.
        if k % 4 == 0 {
            assert!((other - me).dot(shown[1] - shown[0]) > 0., "{k}");
        }
    }
    // Shut in from all sides they still do not stand in each other.
    let shut = Room::between([Vec3::ZERO; 2], [Vec3::ZERO; 2], near, &|_| false).unwrap();
    assert!((flat(shut.back, shut.other(near)) - near).abs() < 1e-3);
    // Who stands far enough away stays there.
    assert!(Room::between([Vec3::ZERO, at(1.3, 0.)], [Vec3::ZERO; 2], near, &|_| true).is_none());
}

#[test]
fn speaking_character_chains_finished_gesture_directly_into_tell_without_idle_gap() {
    let who = person(12);
    let mut gestures = Gestures::default();
    let dt = 1. / 30.;
    let mut idle_after_first = 0usize;
    let mut saw_gesture = false;
    let mut saw_chained_tell = false;
    let mut t = 0.;
    while t < 8. {
        let show = Showing {
            apart: Some(1.4),
            talking: true,
            ..Showing::plain(Cue::Pleading, 0.9, 1)
        };
        let done_turn = gestures.doing().filter(|d| d.act != Gesture::Tell && d.age > 1.8).map(|d| d.turn);
        let mv = gestures.step(who, k_broad(who), &show, dt, |turn| done_turn == Some(turn));
        if let Some(d) = mv.act {
            if d.act != Gesture::Tell {
                saw_gesture = true;
            } else if saw_gesture {
                saw_chained_tell = true;
            }
        } else if saw_gesture && !saw_chained_tell {
            idle_after_first += 1;
        }
        t += dt;
    }
    assert!(saw_gesture, "expected an initial expressive gesture");
    assert!(saw_chained_tell, "expected gesture to chain directly into Tell while talking");
    assert_eq!(idle_after_first, 0, "speaker froze into idle gap between gesture and Tell");
}
