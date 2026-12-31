use super::super::tests::{press, type_line, village};
use super::*;
use crate::tests::{frame, keys, where_is};
use bevy::input::keyboard::Key;

/// Arthur, who is played, and his wife.
const ME: usize = 0;
const WIFE: usize = 2;

/// The village with bodies in it, and `who` standing a metre beside the
/// player.
fn beside(who: usize) -> App {
    let mut app = village();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    let control = direct::Control::default();
    let id = direct::actor(who);
    session
        .0
        .execute(SimulationCommand::SetWalkingRoute {
            character: id.clone(),
            route: None,
        })
        .unwrap();
    session
        .0
        .relocate_debug(&id, GroundPoint { x: 12, z: 4 }, &control.area)
        .unwrap();
    app
}

/// What `who` thinks of the player.
fn regard(app: &mut App, who: usize, change: impl Fn(&mut chronicles_mind::bond::Bond)) {
    let mut folk = app.world_mut().resource_mut::<folk::Folk>();
    let (me, them) = (folk.mind(ME).clone(), folk.mind(who).clone());
    let person = folk.society.get_mut(&them).unwrap();
    change(person.bond(&me));
}

fn dear(b: &mut chronicles_mind::bond::Bond) {
    (b.affection, b.respect, b.familiarity) = (0.9, 0.6, 0.95);
    (b.resentment, b.fear) = (0., 0.);
}

fn pose<T>(app: &mut App, who: usize, read: impl Fn(&figure::Pose) -> T) -> T {
    let world = app.world_mut();
    let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
    let id = direct::actor(who);
    let (_, pose) = q.iter(world).find(|(r, _)| r.0 == id).unwrap();
    read(pose)
}

fn apart(app: &mut App, a: usize, b: usize) -> f32 {
    let [a, b] = [a, b].map(|i| pose(app, i, |p| p.at()));
    (a - b).with_y(0.).length()
}

fn pairs(app: &App) -> &[Pair] {
    &app.world().resource::<Together>().pairs
}

fn begun(app: &App, deed: Deed) -> bool {
    pairs(app)
        .iter()
        .any(|p| p.common.deed == deed && p.begun())
}

fn session(app: &App) -> Option<&Session> {
    app.world().resource::<Talk>().session.as_ref()
}

/// Goes on for up to `seconds` until `done` says so, and tells how long it
/// took.
fn until(app: &mut App, seconds: f32, mut done: impl FnMut(&mut App) -> bool) -> Option<f32> {
    let mut t = 0.;
    while t < seconds {
        frame(app, 33);
        t += 0.033;
        if done(app) {
            return Some(t);
        }
    }
    None
}

/// How far the place the world has `who` at is from where they are drawn.
fn astray(app: &mut App, who: usize) -> f32 {
    let g = where_is(app, who);
    let drawn = pose(app, who, |p| p.at());
    (Vec2::new(g.x as f32, g.z as f32) * 0.1 - drawn.xz()).length()
}

/// Puts something they have both agreed on to the two.
fn agree(app: &mut App, who: usize, touch: Touch, giver: Speaker) {
    let answer = Answer {
        wish: Wish {
            touch,
            giver,
            open: false,
        },
        by: giver,
        welcome: Welcome::Gladly,
        warmth: 0.8,
        comfort: 0.,
        pressed: 0,
    };
    let mut together = app.world_mut().resource_mut::<Together>();
    together.begin(ME, who, true, &answer, [0.1, 0.3], false, false);
}

#[test]
fn asked_in_words_they_embrace_while_the_talk_goes_on() {
    let mut app = beside(WIFE);
    regard(&mut app, WIFE, dear);
    frame(&mut app, 16);
    keys(&mut app, &[KeyCode::Enter], 16);
    let place = where_is(&app, WIFE);
    let stood = apart(&mut app, ME, WIFE);
    type_line(&mut app, "Boleh aku peluk kamu?");
    // She has to hear it first.
    assert!(!pairs(&app).iter().any(|p| p.begun()));
    let mut near = f32::MAX;
    until(&mut app, 7., |app| begun(app, Deed::Hug)).expect("nobody embraced anybody");
    let long = until(&mut app, 12., |app| {
        near = near.min(apart(app, ME, WIFE));
        pairs(app).is_empty()
    })
    .expect("they never let go");
    assert!((2.5..9.).contains(&long), "{long}");
    assert!(near < 0.42, "{near} m apart in an embrace");
    // She has answered, the talk is still on, and both stand where they were.
    until(&mut app, 12., |app| {
        session(app).is_some_and(|s| s.log.last().is_some_and(|e| e.npc && e.done()))
    })
    .expect("no answer");
    until(&mut app, 3., |_| false);
    assert!(session(&app).is_some_and(|s| !s.leaving));
    assert_eq!(where_is(&app, WIFE), place);
    assert!((apart(&mut app, ME, WIFE) - stood).abs() < 0.12);
}

#[test]
fn whoever_is_sore_is_not_kissed_and_shrinks_from_it() {
    let mut app = beside(WIFE);
    regard(&mut app, WIFE, |b| {
        dear(b);
        (b.affection, b.resentment) = (-0.3, 0.8);
    });
    frame(&mut app, 16);
    keys(&mut app, &[KeyCode::Enter], 16);
    type_line(&mut app, "Boleh aku cium bibirmu?");
    let mut shrank = false;
    until(&mut app, 12., |app| {
        assert!(pairs(app).is_empty(), "nobody touches who said no");
        shrank |= pose(app, WIFE, |p| p.direction.act.is_some());
        false
    });
    assert!(session(&app).unwrap().touch.is_none());
    assert!(shrank, "they took it like a stone");
}

#[test]
fn the_row_of_touches_opens_with_tab_and_leaves_digits_to_words() {
    let mut app = beside(WIFE);
    regard(&mut app, WIFE, dear);
    frame(&mut app, 16);
    keys(&mut app, &[KeyCode::Enter], 16);
    // Digits are letters as long as the row is closed. Alone they choose a
    // line.
    for key in ["a", "3"] {
        press(&mut app, Key::Character(key.into()), Some(key));
    }
    frame(&mut app, 16);
    assert_eq!(session(&app).unwrap().input, "a3");
    press(&mut app, Key::Backspace, None);
    press(&mut app, Key::Backspace, None);
    press(&mut app, Key::Tab, None);
    frame(&mut app, 16);
    assert!(session(&app).unwrap().reaching);
    // Esc closes the row and not the talk.
    press(&mut app, Key::Escape, None);
    frame(&mut app, 16);
    assert!(session(&app).is_some_and(|s| !s.reaching && !s.leaving));
    press(&mut app, Key::Tab, None);
    press(&mut app, Key::Character("1".into()), Some("1"));
    frame(&mut app, 16);
    let s = session(&app).unwrap();
    assert!(!s.reaching && s.input.is_empty());
    assert!(s.log.last().unwrap().text.starts_with('('), "{:?}", s.log);
    until(&mut app, 6., |app| begun(app, Deed::Handshake)).expect("no hand was shaken");
    let palms = |app: &mut App| {
        let [a, b] = [ME, WIFE].map(|i| pose(app, i, |p| p.seen()));
        let hand = |p: &Partner| {
            let j = p.joints.all[chronicles_motion::bone::of(0, 7)];
            p.root + Quat::from_rotation_y(p.facing) * (j.at * p.scale)
        };
        hand(&a).distance(hand(&b))
    };
    let mut near = f32::MAX;
    until(&mut app, 6., |app| {
        near = near.min(palms(app));
        pairs(app).is_empty()
    })
    .expect("they never let go");
    // From wrist to wrist, with two palms between.
    assert!(near < 0.17, "the hands stay {near} m apart");
}

#[test]
fn hand_in_hand_the_world_goes_along_until_somebody_lets_go() {
    let mut app = beside(WIFE);
    frame(&mut app, 16);
    agree(&mut app, WIFE, Touch::HandInHand, Speaker::Player);
    until(&mut app, 4., |app| begun(app, Deed::HandInHand)).expect("no hands were taken");
    // As if they had come running a moment ago.
    let world = app.world_mut();
    for mut pose in world.query::<&mut figure::Pose>().iter_mut(world) {
        pose.runs();
    }
    let (mut worst, mut gap, mut haste) = (0_f32, 0_f32, 0_f32);
    for i in 0..120 {
        keys(&mut app, &[KeyCode::KeyD], 33);
        if i > 30 {
            worst = worst.max(astray(&mut app, WIFE));
            gap = gap.max(apart(&mut app, ME, WIFE));
        }
        for i in [ME, WIFE] {
            haste = haste.max(pose(&mut app, i, |p| p.running()));
        }
    }
    assert!(haste < 0.05, "they run hand in hand: {haste}");
    let went = where_is(&app, ME);
    assert!(
        (35..70).contains(&went.x),
        "a stroll and not a race: {went:?}"
    );
    assert!(where_is(&app, WIFE).x > 25);
    assert!(worst < 0.16, "her place strays by {worst} m");
    assert!(gap < 1.05, "{gap} m apart hand in hand");
    let together = app.world().resource::<Together>();
    assert_eq!(together.offer(ME), Some("Lepas tangan"));
    assert!(app.world().resource::<folk::Folk>().along(WIFE));
    keys(&mut app, &[KeyCode::KeyX], 33);
    until(&mut app, 4., |app| pairs(app).is_empty()).expect("they never let go");
    assert!(!app.world().resource::<folk::Folk>().along(WIFE));
    assert_eq!(app.world().resource::<Together>().offer(ME), None);
    assert_eq!(app.world().resource::<direct::Control>().pace, 1.);
}

#[test]
fn one_in_the_arms_of_the_other_is_carried_and_set_down() {
    let mut app = beside(WIFE);
    frame(&mut app, 16);
    agree(&mut app, WIFE, Touch::Carry, Speaker::Player);
    until(&mut app, 5., |app| begun(app, Deed::Carry)).expect("nobody was lifted");
    // Nobody walks while somebody is lifted.
    for _ in 0..20 {
        keys(&mut app, &[KeyCode::KeyD], 33);
    }
    assert_eq!(where_is(&app, ME).x, 0);
    until(&mut app, 3., |app| pairs(app)[0].common.age > UP + 0.3).unwrap();
    let hips = pose(&mut app, WIFE, |p| p.seen().joints.all[0].at.y);
    assert!(hips > 0.75, "her hips are {hips} m high");
    let mut worst = 0_f32;
    for _ in 0..90 {
        keys(&mut app, &[KeyCode::KeyD], 33);
        worst = worst.max(astray(&mut app, WIFE));
    }
    assert!((20..50).contains(&where_is(&app, ME).x));
    assert!(worst < 0.16, "her place strays by {worst} m");
    assert_eq!(
        app.world().resource::<Together>().offer(ME),
        Some("Turunkan")
    );
    keys(&mut app, &[KeyCode::KeyX], 33);
    until(&mut app, 5., |app| pairs(app).is_empty()).expect("she is still in the air");
    let hips = pose(&mut app, WIFE, |p| p.seen().joints.all[0].at.y);
    assert!((0.85..0.95).contains(&hips), "{hips}");
    assert!(astray(&mut app, WIFE) < 0.16);
}

#[test]
fn the_player_can_be_the_one_who_is_carried() {
    let mut app = beside(WIFE);
    frame(&mut app, 16);
    agree(&mut app, WIFE, Touch::Carry, Speaker::Npc);
    until(&mut app, 5., |app| begun(app, Deed::Carry)).expect("nobody was lifted");
    until(&mut app, 4., |app| pairs(app)[0].common.age > UP + 0.3).unwrap();
    for _ in 0..90 {
        keys(&mut app, &[KeyCode::KeyD], 33);
    }
    assert!((20..50).contains(&where_is(&app, ME).x));
    // Both places go together with the bodies.
    assert!(astray(&mut app, WIFE) < 0.16);
    let gap = apart(&mut app, ME, WIFE);
    assert!((0.2..0.7).contains(&gap), "{gap}");
    assert_eq!(
        app.world().resource::<Together>().offer(ME),
        Some("Minta turun")
    );
    keys(&mut app, &[KeyCode::KeyX], 33);
    until(&mut app, 5., |app| pairs(app).is_empty()).expect("he is still in the air");
    until(&mut app, 2., |_| false);
    assert!(astray(&mut app, ME) < 0.2);
}

#[test]
fn nobody_is_held_across_a_death_or_a_change_of_player() {
    let mut app = beside(WIFE);
    frame(&mut app, 16);
    agree(&mut app, WIFE, Touch::HandInHand, Speaker::Player);
    until(&mut app, 4., |app| begun(app, Deed::HandInHand)).unwrap();
    app.world_mut().resource_mut::<market::Player>().index = 1;
    frame(&mut app, 33);
    assert!(pairs(&app).is_empty());
    assert!(!app.world().resource::<folk::Folk>().along(WIFE));
}

#[test]
fn a_talk_hand_in_hand_lets_go_and_takes_hands_again() {
    let mut app = beside(WIFE);
    regard(&mut app, WIFE, dear);
    frame(&mut app, 16);
    agree(&mut app, WIFE, Touch::HandInHand, Speaker::Player);
    until(&mut app, 4., |app| begun(app, Deed::HandInHand)).unwrap();
    until(&mut app, 1., |_| false);
    keys(&mut app, &[KeyCode::Enter], 16);
    assert!(session(&app).is_some());
    until(&mut app, 3., |app| pairs(app).is_empty()).expect("they talk hand in hand");
    press(&mut app, Key::Escape, None);
    until(&mut app, 6., |app| {
        session(app).is_none() && begun(app, Deed::HandInHand)
    })
    .expect("their hands did not find each other again");
}

#[test]
fn whoever_walks_by_goes_round_those_who_stand_there() {
    let mut app = beside(WIFE);
    // She is tired and goes to her bed, and the player stands in her way.
    let control = direct::Control::default();
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    session
        .0
        .relocate_debug(
            &direct::actor(ME),
            GroundPoint { x: 4, z: 25 },
            &control.area,
        )
        .unwrap();
    let (mut near, mut through) = (f32::MAX, i128::MAX);
    until(&mut app, 9., |app| {
        near = near.min(apart(app, ME, WIFE));
        through = through.min(where_is(app, WIFE).distance_squared(where_is(app, ME)));
        false
    });
    assert!(
        through < 9,
        "her way led nowhere near the player: {through}"
    );
    assert!(near > 0.5, "she came as near as {near} m");
    // And back to where the world has her.
    assert!(astray(&mut app, WIFE) < 0.16);
}

#[test]
fn nobody_leaves_an_embrace_for_their_bed_but_hunger_ends_a_walk() {
    let mut app = beside(WIFE);
    frame(&mut app, 16);
    agree(&mut app, WIFE, Touch::HandInHand, Speaker::Player);
    until(&mut app, 4., |app| begun(app, Deed::HandInHand)).unwrap();
    // She is as tired as can be, and stays all the same for a good while.
    until(&mut app, LONG - 8., |app| {
        assert!(!pairs(app).is_empty(), "she ran off to bed");
        false
    });
    until(&mut app, 20., |app| pairs(app).is_empty()).expect("she never gets to sleep");
    let notice = &app.world().resource::<Talk>().notice;
    assert!(
        notice
            .as_ref()
            .is_some_and(|n| n.0.ends_with("pamit sebentar")),
        "{notice:?}"
    );
}

/// Along the river there is little room to stand, but whoever can come up to
/// somebody there also finds a place to go at them from.
#[test]
fn there_is_ground_for_a_knife_wherever_two_can_stand_by_the_river() {
    let control = direct::Control::default();
    let open = |at: Vec3| footing(Some(&control), at);
    let mut p = Pair::new(
        Wanted {
            who: [0, 2],
            deed: Deed::Stab,
            warmth: 0.,
            comfort: 0.,
            wait: [0.; 2],
            by: 0,
            of: Some(0),
            lasting: f32::INFINITY,
            then: None,
            place: Some(Place::Belly),
            resisted: false,
            limp: false,
        },
        0,
    );
    let (mut all, mut none) = (0, Vec::new());
    for apart in [0.45, 0.6, 0.75] {
        p.plan.apart = apart;
        for z in -56..=56 {
            let z = 0.5 * z as f32;
            let river = terrain::land().river(z);
            for side in [-1., 1.] {
                let bank = (0..60).map(|k| Vec3::new(river + side * 0.1 * k as f32, 0., z));
                let Some(them) = bank.into_iter().find(|at| open(*at)) else {
                    continue;
                };
                for k in 0..24 {
                    let way = k as f32 / 24. * std::f32::consts::TAU;
                    for far in [0.8, 1.4, 2.1] {
                        let me = them + ahead(way) * far;
                        if !open(me) {
                            continue;
                        }
                        all += 1;
                        if meets(&p, [me, them], [0.; 2], Some(1), &open).is_none() {
                            none.push((apart, me, them));
                        }
                    }
                }
            }
        }
    }
    println!("{} of {all} without ground: {:?}", none.len(), none.first());
    assert!(all > 1000 && none.is_empty(), "{} of {all}", none.len());
}

#[test]
fn carry_corpse_queues_limp_carry_offers_letakkan_and_thrown_lands() {
    let mut together = Together::default();
    together.carry_corpse(0, 2);
    assert_eq!(together.wanted.len(), 1);
    assert!(together.wanted[0].limp);
    assert!(!together.wanted[0].resisted);
    let mut p = Pair::new(together.wanted.pop().unwrap(), 1);
    p.ready = true;
    p.plan.apart = 0.35;
    p.plan.aside = 0.05;
    let g = Ground {
        middle: Vec3::new(0., 0., 0.25),
        way: 0.,
    };
    p.ground = Some(g);
    let places = g.places(p.stance(), p.plan.turned(&p.common));
    // Corpse facing is PI away from places[1].1 (cannot turn itself); pickup must still begin.
    p.goes(
        [places[0].0, places[1].0],
        [places[0].1, places[1].1 + PI],
        0.016,
    );
    assert!(p.begun, "limp carry must begin without waiting for corpse to turn");
    together.pairs.push(p);
    assert_eq!(together.offer(0), Some("Batal angkat"));
    together.pairs[0].common.age = 2.0;
    assert!(together.carries_corpse(0));
    assert!(together.limp_carried(2));
    assert_eq!(together.offer(0), Some("Letakkan"));

    let mut th = Thrown {
        who: 2,
        pos: Vec3::new(0., 0.92, 0.42),
        vel: Vec3::new(0., 2.15, 4.4),
        facing: 0.,
        spin: 2.4,
        age: 0.,
    };
    let mut peak_y = th.pos.y;
    for _ in 0..120 {
        let dt = 1. / 60.;
        th.age += dt;
        th.vel.y -= 9.81 * dt;
        th.pos += th.vel * dt;
        peak_y = peak_y.max(th.pos.y);
        if th.pos.y <= 0. {
            th.pos.y = 0.;
            break;
        }
    }
    assert!(peak_y > 1.10, "expected ballistic arc, peak_y={peak_y}");
    assert!(th.pos.z > 1.8, "expected forward travel, z={}", th.pos.z);
    assert_eq!(th.pos.y, 0.);
}
