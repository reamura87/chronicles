use super::*;

const DT: f32 = 1. / 60.;

fn upright(flow: f32) -> Round {
    Round {
        dt: DT,
        flow,
        fall: 1.,
        ends: [-96.; 2],
        ..default()
    }
}

/// Runs for `seconds` with a blink every 3.3 s, and looks at every frame.
fn run(t: &mut Tears, seconds: f32, round: Round, mut each: impl FnMut(f32, &Tears)) -> usize {
    let mut fallen = 0;
    for i in 0..(seconds / DT) as u32 {
        let blink = i % 200 == 199;
        fallen += t.step(&Round { blink, ..round }).len();
        each(i as f32 * DT, t);
    }
    fallen
}

#[test]
fn eyes_stay_dry_without_a_reason() {
    let mut t = Tears::new(5);
    assert_eq!(run(&mut t, 20., upright(0.), |_, _| ()), 0);
    assert!(t.dry());
    assert_eq!(t.living(), Living::default());
}

#[test]
fn tears_well_up_run_down_the_cheeks_and_fall() {
    for seed in 0..40 {
        let mut t = Tears::new(seed);
        let mut first = f32::MAX;
        let mut before = t.eyes;
        let fallen = run(&mut t, 30., upright(1.), |at, t| {
            for (e, b) in t.eyes.iter().zip(&before) {
                assert!((0. ..=1.25).contains(&e.well), "{}", e.well);
                assert!((0. ..=1.).contains(&e.wet));
                assert!(e.reach <= b.reach, "the wet runs up the cheek");
                for (d, old) in e.drops.iter().zip(&b.drops) {
                    if d.size > 0. {
                        first = first.min(at);
                        assert!((-96. ..=LID).contains(&d.at), "at {}", d.at);
                        assert!((0.4..2.4).contains(&d.size), "size {}", d.size);
                        assert!(d.speed < 150., "{} mm/s", d.speed);
                        if old.size > 0. && b.shed == e.shed && old.at - d.at > 6. {
                            panic!("jumped from {} to {}", old.at, d.at);
                        }
                    }
                }
            }
            before = t.eyes;
        });
        assert!(
            (0.8..4.).contains(&first),
            "seed {seed}: the first after {first} s"
        );
        assert!((4..40).contains(&fallen), "seed {seed}: {fallen} fell");
        assert!(t.sore > 0.9);
    }
}

#[test]
fn eyes_that_glisten_hold_their_water() {
    let mut shed = 0;
    for seed in 0..40 {
        let mut t = Tears::new(seed);
        run(&mut t, 12., upright(0.24), |_, _| ());
        let [wet, _] = t.eyes();
        assert!((0.3..0.9).contains(&wet), "{wet}");
        shed += t.eyes.iter().map(|e| e.shed).sum::<u64>();
    }
    assert!(shed < 8, "{shed} ran over");
}

#[test]
fn a_hand_wipes_one_cheek_and_a_bowed_head_lets_them_fall() {
    let mut t = Tears::new(3);
    run(&mut t, 12., upright(1.), |_, _| ());
    let wiped = Round {
        hands: [true, false],
        ..upright(1.)
    };
    run(&mut t, 0.8, wiped, |_, _| ());
    let [right, left] = t.eyes;
    assert!(
        right.wet < 0.05 && right.drops.iter().all(|d| d.size == 0.),
        "{right:?}"
    );
    assert!(left.wet > 0.5, "{left:?}");

    // Face to the ground: nothing goes down the cheeks any more.
    let mut t = Tears::new(3);
    let bowed = Round {
        fall: 0.1,
        ..upright(1.)
    };
    let fallen = run(&mut t, 20., bowed, |_, t| {
        assert!(t.eyes.iter().all(|e| e.drops.iter().all(|d| d.size == 0.)));
    });
    assert!(fallen > 3, "{fallen}");
}

#[test]
fn a_young_face_at_rest_has_no_lines_and_an_old_one_keeps_them() {
    let calm = face::Expression::default();
    assert_eq!(creases(0., &calm), [0.; 4]);
    let moved = |old: f32| {
        let of = |e: face::Expression| creases(old, &e);
        [
            of(face::Expression { brow: 1., ..calm })[1],
            of(face::Expression { brow: -1., ..calm })[2],
            of(face::Expression { smile: 1., ..calm })[3],
        ]
    };
    // Whoever is young raises, frowns and laughs them away again.
    assert!(moved(0.).into_iter().all(|k| (0.1..0.5).contains(&k)));
    let kept = creases(1., &calm);
    assert!(kept[1..].iter().all(|k| *k > 0.5));
    assert!(
        moved(1.)
            .into_iter()
            .zip(&kept[1..])
            .all(|(now, k)| now > *k && now <= 1.4)
    );
}

#[test]
fn everything_dries_in_the_end() {
    let mut t = Tears::new(9);
    run(&mut t, 15., upright(1.), |_, _| ());
    assert!(!t.dry());
    run(&mut t, 60., upright(0.), |_, _| ());
    assert!(t.eyes.iter().all(|e| e.wet < 0.1), "{:?}", t.eyes);
    assert!(t.sore > 0.1, "a face forgets its tears too soon");
    run(&mut t, 300., upright(0.), |_, _| ());
    assert!(t.dry(), "{t:?}");
    assert_eq!(
        t.living(),
        Living {
            way: t.living().way,
            ..default()
        }
    );
}

#[test]
fn a_tear_finds_its_way_over_every_cheek() {
    let people = profile::generate(preview_engine(true).world(), profile::SEED);
    for (n, mut p) in people.into_values().enumerate() {
        for sliders in [None, Some(0), Some(100)] {
            if let Some(v) = sliders {
                for i in [2, 3, 4, 11, 13] {
                    p.sliders[i] = v;
                }
            }
            let mesh = Part::Face.geometry(p).finish();
            let cheeks = Cheeks::of(&mesh).unwrap();
            assert!(cheeks.0.len() > 400, "{}", cheeks.0.len());
            for seed in 0..12 {
                for side in 0..2 {
                    let way = cheeks.way(side, seed);
                    assert!(
                        (-104. ..=-78.).contains(&way.end),
                        "{n} ends at {}",
                        way.end
                    );
                    for i in 0..NODES {
                        let (x, y) = (way.out[i], LID - STEP * i as f32);
                        assert!((12. ..=46.).contains(&x), "{n}: {x} at {y}");
                        assert!(
                            !(-76. ..-58.).contains(&y) || x > 25.5,
                            "through the lips: {x} at {y}"
                        );
                        let skin = way.skin[i];
                        assert_eq!(skin.x > 0., side == 1);
                        if i > 0 {
                            let from = way.skin[i - 1];
                            assert!(skin.y < from.y - 0.004, "{n}: {from} {skin}");
                            assert!(skin.distance(from) < 0.045, "{n}: {from} {skin}");
                        }
                    }
                }
            }
        }
    }
}

/// The water is seen by a camera of its own. Whoever takes that for the eyes
/// of the player finds every face too far away for lines, tears and blood.
#[test]
fn what_is_near_is_near_the_player_and_not_the_mirror_of_the_water() {
    for source in [
        include_str!("../tears.rs"),
        include_str!("../blood.rs"),
        include_str!("../travel.rs"),
    ] {
        assert!(!source.contains("With<Camera3d>"));
    }
}
