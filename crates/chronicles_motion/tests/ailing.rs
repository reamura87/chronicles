//! What pain, a cough and weakness do to a body.
use chronicles_motion::{
    ail::{Ail, Fit, Place},
    bone,
    breath::Cough,
    down::{Down, ROUND},
    gait::Way,
    marks::{Marks, Plain},
    person::{Ask, Person},
    rig::Skeleton,
};
use glam::{Vec2, Vec3};

const DT: f32 = 1. / 60.;

/// The figure as it is in the world at one moment.
struct Frame {
    t: f32,
    joints: Vec<Vec3>,
    /// Whether each foot carries.
    down: [bool; 2],
    missed: [f32; 2],
}

impl Frame {
    fn at(&self, side: usize, part: usize) -> Vec3 {
        self.joints[bone::of(side, part)]
    }
}

/// How the time is spent: the slope of the ground, how fast they walk at a
/// moment, and what is asked of them then.
struct Day<'a> {
    broad: bool,
    me: u64,
    slope: Vec2,
    speed: &'a dyn Fn(f32) -> f32,
    ask: &'a dyn Fn(f32) -> Ask,
}

/// Begins a second before zero, standing.
fn spend(day: &Day, seconds: f32) -> Vec<Frame> {
    let ground = |x: f32, z: f32| day.slope.x * x + day.slope.y * z;
    let skeleton = Skeleton::plain(day.broad);
    let marks = Marks::measure(&skeleton, &Plain { broad: day.broad });
    let way = |root: Vec3| Way {
        dt: DT,
        root,
        facing: 0.,
        scale: 1.,
        ground: &ground,
    };
    let mut root = Vec3::ZERO;
    let mut p = Person::new(skeleton, marks, day.me, &way(root));
    (0..((seconds + 1.) / DT) as usize)
        .map(|i| {
            let t = i as f32 * DT - 1.;
            root.z += (day.speed)(t) * DT;
            root.y = ground(root.x, root.z);
            p.step(way(root), &(day.ask)(t));
            let frame = Frame {
                t,
                joints: p.joints().all.iter().map(|j| root + j.at).collect(),
                down: [0, 1].map(|k| !p.body.walker.lifted(k)),
                missed: p.body.missed,
            };
            if let Some(by) = p.rose(&way(root)) {
                root += by;
            }
            frame
        })
        .collect()
}

/// The hardest a joint is thrown about between two moments, in m/s².
fn jolt(run: &[Frame], b: usize, from: f32, to: f32) -> f32 {
    run.windows(3)
        .filter(|w| w[1].t > from && w[1].t < to)
        .map(|w| {
            let at = |k: usize| w[k].joints[b];
            (at(2) - 2. * at(1) + at(0)).length() / (DT * DT)
        })
        .fold(0., f32::max)
}

#[test]
fn whoever_faints_lies_on_the_ground_and_gets_to_their_feet() {
    std::thread::scope(|s| {
        for seed in 0..12_u64 {
            s.spawn(move || {
                let broad = seed % 3 == 0;
                // The last ones turn round on the way down, for want of room.
                let round = if seed < 8 {
                    0.
                } else {
                    [ROUND, -ROUND][(seed % 2) as usize]
                };
                let slope = [Vec2::ZERO, Vec2::new(0.20, -0.14)][(seed % 2) as usize];
                let walks = if seed % 4 == 3 { 1.1 } else { 0. };
                let wakes = 5.;
                let down = |t: f32| Down {
                    seed,
                    round,
                    age: t,
                    up: (t >= wakes).then_some(t - wakes),
                    ..Down::default()
                };
                let up = wakes + down(wakes).rises();
                let ask = |t: f32| Ask {
                    down: (t >= 0. && t < up).then(|| down(t)),
                    ..Ask::default()
                };
                let speed = |t: f32| if t < 0. { walks } else { 0. };
                let run = spend(
                    &Day {
                        broad,
                        me: 40 + seed,
                        slope,
                        speed: &speed,
                        ask: &ask,
                    },
                    up + 2.,
                );
                let over = |p: Vec3| p.y - slope.x * p.x - slope.y * p.z;
                for f in &run {
                    for (b, p) in f.joints.iter().enumerate() {
                        assert!(
                            over(*p) > -0.015,
                            "{seed}: joint {b} is {} deep at {}",
                            over(*p),
                            f.t
                        );
                    }
                }
                let moment = |t: f32| &run[((t + 1.) / DT) as usize];
                let lies = moment(wakes - 0.2);
                // The head comes to lie where they said it would.
                let long = lies.joints[bone::HEAD] - lies.joints[bone::PELVIS];
                let said = down(0.).along();
                let far = Vec2::new(long.x, long.z).normalize().dot(said);
                assert!(far > 0.80, "{seed}: {long} is not along {said}");
                // A head may rest on the arm below it.
                for (b, most) in [
                    (bone::HEAD, 0.27),
                    (bone::CHEST, 0.20),
                    (bone::PELVIS, 0.18),
                ] {
                    let high = over(lies.joints[b]);
                    assert!(high < most, "{seed}: joint {b} lies {high} high");
                }
                let last = run.last().unwrap();
                assert!(
                    over(last.joints[bone::PELVIS]) > 0.84,
                    "{seed} does not stand"
                );
                assert!(last.down[0] && last.down[1]);
                for b in [
                    bone::HEAD,
                    bone::PELVIS,
                    bone::of(0, bone::HAND),
                    bone::of(1, bone::HAND),
                ] {
                    let (falls, rises) = (jolt(&run, b, 0., wakes), jolt(&run, b, wakes, up + 2.));
                    assert!(falls < 420., "{seed}: joint {b} falls with {falls}");
                    assert!(rises < 240., "{seed}: joint {b} rises with {rises}");
                }
            });
        }
    });
}

#[test]
fn a_chilled_person_holds_both_arms_close_and_releases_them_to_walk() {
    for broad in [false, true] {
        let ask = |t: f32| {
            let mut a = Ask {
                chilled: t >= 0.,
                ..Ask::default()
            };
            if a.chilled {
                a.mood.shiver = 1.;
                a.mood.closed = 1.;
                a.mood.tense = 1.;
            }
            a
        };
        let run = spend(
            &Day {
                broad,
                me: 42,
                slope: Vec2::ZERO,
                speed: &|t| if t < 3. { 0. } else { 1.2 },
                ask: &ask,
            },
            5.,
        );
        let at = |t: f32| &run[((t + 1.) / DT) as usize];
        for side in 0..2 {
            let cold = at(2.8);
            // The hand travels in front of the chest. The gait then
            // reclaims the arm even though the person is still cold.
            let height = |f: &Frame| f.at(side, bone::HAND).y - f.joints[bone::PELVIS].y;
            // An idle hand might already be raised. Test which side of
            // the sternum it reaches rather than its starting elevation.
            let across = |f: &Frame| {
                let x = f.at(side, bone::HAND).x - f.joints[bone::CHEST].x;
                if side == 0 { x > 0. } else { x < 0. }
            };
            assert!(across(cold) && !across(at(4.9)));
            assert!(height(cold) > height(at(4.9)) + 0.12);
            assert!(cold.down[side]);
            let hand = |f: &Frame| f.at(side, bone::HAND);
            let step = run
                .windows(2)
                .map(|w| hand(&w[0]).distance(hand(&w[1])))
                .fold(0., f32::max);
            assert!(step < 0.12, "hand jumped {step} m in one frame");
        }
    }
}

#[test]
fn the_dead_lie_still() {
    // One falls before our eyes, the other has lain there since yesterday.
    for age in [0., 7200.] {
        let ask = |t: f32| Ask {
            down: Some(Down {
                seed: 4,
                age: age + (t + 1.).max(0.),
                gone: true,
                ..Down::default()
            }),
            ..Ask::default()
        };
        let day = Day {
            broad: true,
            me: 45,
            slope: Vec2::ZERO,
            speed: &|_| 0.,
            ask: &ask,
        };
        let run = spend(&day, 14.);
        assert!(run.last().unwrap().joints[bone::HEAD].y < 0.27);
        let from = if age > 0. { 1. } else { 9. };
        let late: Vec<&Frame> = run.iter().filter(|f| f.t > from).collect();
        for (b, at) in late[0].joints.iter().enumerate() {
            for f in &late {
                let far = f.joints[b].distance(*at);
                assert!(far < 0.0025, "joint {b} moves by {far} at {}", f.t);
            }
        }
    }
}

#[test]
fn a_sore_leg_carries_for_a_shorter_time() {
    let stands = |place: Option<Place>, pain: f32| {
        let ask = |_: f32| Ask {
            ail: Ail {
                place,
                pain,
                weak: 0.,
            },
            ..Ask::default()
        };
        let run = spend(
            &Day {
                broad: false,
                me: 41,
                slope: Vec2::ZERO,
                speed: &|_| 1.1,
                ask: &ask,
            },
            14.,
        );
        let late: Vec<&Frame> = run.iter().filter(|f| f.t > 5.).collect();
        [0, 1].map(|k| late.iter().filter(|f| f.down[k]).count() as f32 / late.len() as f32)
    };
    let [right, left] = stands(None, 0.);
    assert!((right - left).abs() < 0.04, "{right} {left}");
    let [sore, good] = stands(Some(Place::Leg(0)), 0.8);
    assert!(sore + 0.08 < good, "{sore} {good}");
    let [good, sore] = stands(Some(Place::Leg(1)), 0.8);
    assert!(sore + 0.08 < good, "{sore} {good}");
}

#[test]
fn a_hand_goes_to_what_hurts_and_stays_there() {
    let places = [
        (Place::Head, bone::HEAD, 0.24),
        (Place::Chest, bone::CHEST, 0.26),
        (Place::Belly, bone::RIBS, 0.26),
        (Place::Arm(1), bone::of(1, bone::ELBOW), 0.24),
        (Place::Arm(0), bone::of(0, bone::ELBOW), 0.24),
    ];
    for (place, near, most) in places {
        let ask = |t: f32| Ask {
            ail: Ail {
                place: (t >= 0.).then_some(place),
                // Below this they let go of it when they stand another way.
                pain: 0.8,
                weak: 0.2,
            },
            ..Ask::default()
        };
        let run = spend(
            &Day {
                broad: false,
                me: 43,
                slope: Vec2::ZERO,
                speed: &|_| 0.,
                ask: &ask,
            },
            7.,
        );
        let far = |f: &Frame, k: usize| f.at(k, bone::HAND).distance(f.joints[near]);
        let late: Vec<&Frame> = run.iter().filter(|f| f.t > 2.).collect();
        let k = match place {
            Place::Arm(h) => 1 - h,
            _ => usize::from(far(late[0], 1) < far(late[0], 0)),
        };
        for f in late {
            assert!(far(f, k) < most, "{place:?}: {} off at {}", far(f, k), f.t);
            assert!(
                f.missed[k] < 0.04,
                "{place:?}: misses it by {}",
                f.missed[k]
            );
        }
    }
}

#[test]
fn whoever_coughs_holds_a_hand_before_the_mouth() {
    let cough = Cough {
        seed: 5,
        strength: 0.7,
    };
    let fit = |t: f32| Fit { cough, age: t };
    let ask = |t: f32| Ask {
        cough: (t >= 0. && t < cough.ends()).then(|| fit(t)),
        ..Ask::default()
    };
    let run = spend(
        &Day {
            broad: true,
            me: 44,
            slope: Vec2::ZERO,
            speed: &|_| 0.,
            ask: &ask,
        },
        cough.ends() + 2.,
    );
    let near = |f: &Frame| {
        let far = |k| f.at(k, bone::HAND).distance(f.joints[bone::HEAD]);
        far(0).min(far(1))
    };
    let covered: Vec<&Frame> = run
        .iter()
        .filter(|f| f.t > 0.5 && f.t < cough.ends() && fit(f.t).covered())
        .collect();
    assert!(!covered.is_empty());
    assert!(covered.iter().all(|f| near(f) < 0.24));
    assert!(near(run.last().unwrap()) > 0.5, "the hand stays up");
    assert!(
        jolt(&run, bone::HEAD, 0., cough.ends()) > 8.,
        "it shakes nothing"
    );
}
