use super::super::tests::village;
use super::*;
use crate::tests::{frame, keys, where_is};
use chronicles_mind::body::{Ailment, Cause, Site};
use core::f32::consts::FRAC_PI_8;

/// Arthur, who is played, his neighbour, and his wife.
const ME: usize = 0;
const SENA: usize = 1;
const WIFE: usize = 2;

/// The village with bodies in it, the player in the middle, and the other two
/// so many tenths of a metre away.
fn square(sena: (i32, i32), wife: (i32, i32)) -> App {
    let mut app = village();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    app.world_mut().resource_mut::<hail::Hail>().quiet();
    let control = direct::Control::default();
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    for (who, (x, z)) in [(SENA, sena), (WIFE, wife)] {
        let character = direct::actor(who);
        let route = SimulationCommand::SetWalkingRoute {
            character: character.clone(),
            route: None,
        };
        session.0.execute(route).unwrap();
        let to = GroundPoint { x, z };
        session
            .0
            .relocate_debug(&character, to, &control.area)
            .unwrap();
    }
    frame(&mut app, 16);
    app
}

/// Changes how it stands with the body of `who`.
fn body(app: &mut App, who: usize, change: impl Fn(&mut chronicles_mind::body::Body)) {
    let mut folk = app.world_mut().resource_mut::<folk::Folk>();
    let id = folk.mind(who).clone();
    change(&mut folk.society.get_mut(&id).unwrap().body);
}

fn spent(b: &mut chronicles_mind::body::Body) {
    b.vigour = 0.18;
}

fn ailing(app: &App) -> &Ailing {
    app.world().resource::<Ailing>()
}

fn pose<T>(app: &mut App, who: usize, read: impl Fn(&figure::Pose) -> T) -> T {
    let world = app.world_mut();
    let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
    let id = direct::actor(who);
    let (_, pose) = q.iter(world).find(|(r, _)| r.0 == id).unwrap();
    read(pose)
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

/// How far the middle of `who` is from somebody who lies there.
fn clear_of(app: &mut App, who: usize, lies: usize) -> f32 {
    let at = pose(app, who, |p| p.at()).xz();
    let [a, b] = pose(app, lies, |p| p.length()).map(|p| p.xz());
    let t = (at - a).dot(b - a) / (b - a).length_squared().max(1e-6);
    at.distance(a + (b - a) * t.clamp(0., 1.))
}

/// Lets `who` go straight from one place to another, and calls `sees` in
/// every frame. Tells whether they got there.
fn walks(
    app: &mut App,
    who: usize,
    [from, to]: [GroundPoint; 2],
    seconds: f32,
    mut sees: impl FnMut(&mut App),
) -> bool {
    use chronicles_core::BiologicalNeedKind::{Food, Sleep, Water};
    let control = direct::Control::default();
    let character = direct::actor(who);
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    // They want for nothing, so that nothing calls them away.
    for kind in [Food, Water, Sleep] {
        let _ = session
            .0
            .execute(SimulationCommand::SetBiologicalNeedLevel {
                character: character.clone(),
                kind,
                level: 100,
            });
    }
    let put = session.0.relocate_debug(&character, from, &control.area);
    assert!(put.unwrap(), "no room at {from:?}");
    frame(app, 33);
    let route = Some(WalkingRoute {
        waypoints: vec![to],
        units_per_tick: needs::PACE,
        repeat: false,
    });
    let walk = SimulationCommand::SetWalkingRoute { character, route };
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    session.0.execute(walk).unwrap();
    let there = until(app, seconds, |app| {
        sees(app);
        where_is(app, who) == to
    });
    there.is_some()
}

fn act(app: &mut App, who: usize) -> Option<bearing::Gesture> {
    pose(app, who, |p| p.direction.act.map(|d| d.act))
}

#[test]
fn whoever_is_too_weak_falls_and_somebody_comes_to_help_them() {
    let mut app = square((60, 0), (100, 10));
    let before = where_is(&app, SENA);
    body(&mut app, SENA, spent);
    let falls = until(&mut app, 3., |app| ailing(app).lies(SENA));
    assert!(falls.is_some(), "she is still on her feet");
    // She lies on the ground, and does not wander off meanwhile.
    until(&mut app, 4., |_| false);
    let head = pose(&mut app, SENA, |p| p.eyes().y - p.at().y);
    assert!(head < 0.45, "her eyes are {head} m above the ground");
    assert_eq!(where_is(&app, SENA), before);
    // His wife is the one who can come: the player is not told what to do.
    let mut near = f32::MAX;
    let there = until(&mut app, 12., |app| {
        near = near.min(clear_of(app, WIFE, SENA));
        ailing(app).tends(WIFE) == Some(SENA)
    });
    assert!(there.is_some(), "nobody came: {:?}", ailing(&app).help);
    // She runs right to her side, and does not step on her.
    let kneels = until(&mut app, 6., |app| {
        near = near.min(clear_of(app, WIFE, SENA));
        act(app, WIFE) == Some(bearing::Gesture::Tend)
    });
    let kneels = kneels.expect("she only stands there");
    assert!(kneels < 1.7, "she stands there for {kneels} s");
    assert!(near > 0.35, "she came {near} m near to her");
    until(&mut app, 2.5, |_| false);
    let (a, b) = (
        pose(&mut app, WIFE, |p| p.at()),
        pose(&mut app, SENA, |p| p.joint(3)),
    );
    let apart = (a - b).with_y(0.).length();
    assert!((0.35..0.95).contains(&apart), "{apart} m from her chest");
    // She comes to, gets up, and both go back to their day.
    let up = until(&mut app, 40., |app| !ailing(app).lies(SENA));
    assert!(up.is_some(), "she never got up");
    until(&mut app, 2.5, |_| false);
    assert!(!ailing(&app).busy(SENA) && !ailing(&app).busy(WIFE));
    let astray = |app: &mut App, who| {
        let g = where_is(app, who);
        let drawn = pose(app, who, |p| p.at());
        (Vec2::new(g.x as f32, g.z as f32) * 0.1 - drawn.xz()).length()
    };
    for who in [SENA, WIFE] {
        let far = astray(&mut app, who);
        assert!(far < 0.8, "{who} is drawn {far} m from her place");
    }
    // And she has not forgotten it.
    let folk = app.world().resource::<folk::Folk>();
    let sena = folk.society.get(folk.mind(SENA)).unwrap();
    let bond = &sena.bonds[folk.mind(WIFE)];
    assert!(bond.obligation > 0.05, "{bond:?}");
}

#[test]
fn the_player_can_look_after_somebody_who_has_fallen() {
    let mut app = square((14, 0), (400, 400));
    body(&mut app, SENA, spent);
    until(&mut app, 3.5, |app| {
        ailing(app).needs(SENA) && ailing(app).down(SENA).is_some_and(|d| d.lies())
    });
    assert!(ailing(&app).needs(SENA));
    // Enter does not start a talk with somebody who hears nothing.
    let near = until(&mut app, 2., |app| {
        app.world().resource::<Talk>().near == Some(SENA)
    });
    assert!(near.is_some(), "nothing is offered");
    keys(&mut app, &[KeyCode::Enter], 33);
    assert!(app.world().resource::<Talk>().session.is_none());
    assert_eq!(ailing(&app).tends(ME), Some(SENA));
    let kneels = until(&mut app, 6., |app| {
        act(app, ME) == Some(bearing::Gesture::Tend)
    });
    assert!(kneels.is_some(), "the player only stands there");
    let wakes = until(&mut app, 12., |app| {
        ailing(app).down(SENA).is_some_and(|d| d.up.is_some())
    });
    assert!(wakes.is_some(), "she does not come to");
    // Walking away is always possible.
    keys(&mut app, &[KeyCode::KeyA], 200);
    frame(&mut app, 33);
    assert_eq!(ailing(&app).tends(ME), None);
}

#[test]
fn cold_collapse_cannot_be_roused_by_the_normal_faint_timer() {
    let mut case = Case {
        holds: 100.,
        ..default()
    };
    case.now.faint = true;
    case.now.freezing = true;
    let step = |c: &mut Case, alive, dt| c.goes(7, (alive, true), WAITS, |_| 4, dt);
    assert_eq!(step(&mut case, true, 0.), Some(News::Falls));
    case.until = 0.;
    assert_eq!(step(&mut case, true, 50.), None);
    assert!(case.down.unwrap().lies());
    let mut lost = case.clone();
    assert_eq!(step(&mut lost, false, 0.), Some(News::Dies));
    assert!(lost.down.unwrap().gone);
    assert_eq!(step(&mut lost, false, 50.), None);
    case.now = default();
    assert_eq!(step(&mut case, true, 0.), Some(News::Stirs));
    assert_eq!(step(&mut case, true, 50.), Some(News::Stands));
}

#[test]
fn the_player_who_falls_does_nothing_until_they_are_up_again() {
    let mut app = square((50, 0), (30, 20));
    // The played body is spared by the mind, and may still faint.
    body(&mut app, ME, |b| b.vigour = 0.2);
    let falls = until(&mut app, 3., |app| ailing(app).lies(ME));
    assert!(falls.is_some());
    let at = where_is(&app, ME);
    for _ in 0..40 {
        keys(&mut app, &[KeyCode::KeyD, KeyCode::Enter], 33);
    }
    assert_eq!(where_is(&app, ME), at, "somebody who lies there walks");
    assert!(app.world().resource::<Talk>().session.is_none());
    assert!(ailing(&app).dark(ME) > 0.9);
    let up = until(&mut app, 60., |app| !ailing(app).lies(ME));
    assert!(up.is_some(), "never on their feet again");
    frame(&mut app, 33);
    assert_eq!(ailing(&app).dark(ME), 0.);
    let at = where_is(&app, ME);
    keys(&mut app, &[KeyCode::KeyD], 1000);
    assert!(where_is(&app, ME).x > at.x + 3, "still held to the ground");
}

#[test]
fn a_cough_goes_on_for_as_long_as_they_are_ill() {
    let mut app = square((60, 0), (100, 10));
    let id = direct::actor(SENA);
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let mind = folk.mind(SENA).clone();
        folk.society.sicken(&mind, Ailment::LungFever, 0.9);
        let body = &mut folk.society.get_mut(&mind).unwrap().body;
        body.illness.as_mut().unwrap().level = 0.8;
    }
    let mut starts = Vec::new();
    let mut last = None;
    let mut t = 0.;
    let mut pushed = 0_f32;
    until(&mut app, 60., |app| {
        t += 0.033;
        let fit = ailing(app).cough(SENA);
        if let Some(f) = fit {
            pushed = pushed.max(f.beat().push);
            if last != Some(f.cough.seed) {
                starts.push(t);
                last = Some(f.cough.seed);
            }
        }
        false
    });
    assert!(starts.len() >= 4, "coughed at {starts:?}");
    assert!(pushed > 0.3, "{pushed}");
    let gaps: Vec<f32> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    let (least, most) = gaps
        .iter()
        .fold((f32::MAX, 0_f32), |(a, b), g| (a.min(*g), b.max(*g)));
    assert!(
        least > 2. && most < 26. && most - least > 0.5,
        "like a clock: {gaps:?}"
    );
    // It shows in the face from near by, and the skin is pale.
    let pale = pose(&mut app, SENA, |p| p.direction.pale);
    assert!(pale > 0.3, "{pale}");
    let engine = &app.world().resource::<SimulationSession>().0;
    assert!(identity::alive(engine, &id));
    // Well again, and it stops.
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let mind = folk.mind(SENA).clone();
        folk.society.heal(&mind);
    }
    until(&mut app, 8., |_| false);
    let quiet = until(&mut app, 30., |app| ailing(app).cough(SENA).is_some());
    assert_eq!(quiet, None);
}

#[test]
fn the_dead_lie_where_they_fell_until_the_day_is_over() {
    let mut app = square((60, 0), (100, 10));
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let mind = folk.mind(SENA).clone();
        folk.society.die(&mind, None);
    }
    let id = direct::actor(SENA);
    let dead = until(&mut app, 3., |app| {
        !identity::alive(&app.world().resource::<SimulationSession>().0, &id)
    });
    assert!(dead.is_some(), "the world does not know of it");
    until(&mut app, 5., |_| false);
    let head = pose(&mut app, SENA, |p| p.eyes().y - p.at().y);
    assert!(head < 0.45, "the dead stand: {head} m");
    assert!(!pose(&mut app, SENA, |p| p.buried()));
    // Nobody tries to talk to them, or to wake them.
    until(&mut app, 30., |_| false);
    assert!(ailing(&app).lies(SENA) && !ailing(&app).needs(SENA));
    assert!(ailing(&app).help.is_empty());
    app.world_mut()
        .resource_mut::<folk::Folk>()
        .society
        .tick_day();
    frame(&mut app, 33);
    frame(&mut app, 33);
    assert!(pose(&mut app, SENA, |p| p.buried()));
}

#[test]
fn nobody_walks_through_somebody_who_lies_there() {
    let control = direct::Control::default();
    // Out in the open, with four metres of free ground on every side.
    let steps = || (-40..=40).step_by(4);
    let free = |&(x, z): &(i32, i32)| {
        let mut all = steps().flat_map(|a| steps().map(move |b| (x + a, z + b)));
        all.all(|(x, z)| control.area.open(GroundPoint { x, z }))
    };
    let mut spots = (40..200)
        .step_by(8)
        .flat_map(|x| [-60, 0, 60].map(|z| (x, z)));
    let spot = spots.find(free).expect("no open ground");
    let mut app = square(spot, (400, 400));
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let id = folk.mind(SENA).clone();
        folk.society.die(&id, None);
    }
    until(&mut app, 5., |_| false);
    let [feet, head] = pose(&mut app, SENA, |p| p.length());
    let middle = 0.5 * (feet + head);
    let long = (feet - head).with_y(0.).length();
    assert!(long > 0.9, "she does not lie there: {long} m");
    for way in [Vec3::X, Vec3::Z] {
        // Right across the middle of her.
        let ends = [-2.8, 2.8].map(|k| control.point(middle + way * k));
        let mut near = f32::MAX;
        let past = walks(&mut app, WIFE, ends, 14., |app| {
            near = near.min(clear_of(app, WIFE, SENA));
        });
        assert!(past, "she is still at {:?}", where_is(&app, WIFE));
        assert!(near > 0.33, "she comes {near} m near to her along {way}");
    }
}

#[test]
fn nobody_steps_into_the_bed_to_get_past_them() {
    // Her place is right before her bed.
    let mut app = square((20, 8), (400, 400));
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let id = folk.mind(SENA).clone();
        folk.society.die(&id, None);
    }
    until(&mut app, 5., |_| false);
    let control = direct::Control::default();
    // Past the end of the bed, over her, and the same way back.
    for x in [16, 22, 28] {
        for ends in [[38, -10], [-10, 38]] {
            let ends = ends.map(|z| GroundPoint { x, z });
            let (mut near, mut deep) = (f32::MAX, 0_f32);
            let past = walks(&mut app, WIFE, ends, 12., |app| {
                near = near.min(clear_of(app, WIFE, SENA));
                let at = pose(app, WIFE, |p| p.at());
                if !control.area.open(control.point(at)) {
                    // How far it is back to where there is room.
                    let room = |r: f32| {
                        (0..16).any(|k| {
                            let to = Quat::from_rotation_y(FRAC_PI_8 * k as f32) * Vec3::X * r;
                            control.area.open(control.point(at + to))
                        })
                    };
                    let far = (1..12).map(|k| 0.1 * k as f32).find(|r| room(*r));
                    deep = deep.max(far.unwrap_or(9.));
                }
            });
            assert!(past, "she is still at {:?}", where_is(&app, WIFE));
            let way = format!("at {x} from {}", ends[0].z);
            assert!(near > 0.35, "{way}: {near} m from her");
            assert!(deep < 0.15, "{way}: {deep} m in the bed");
        }
    }
}

#[test]
fn whoever_was_hurt_by_the_player_shrinks_from_them() {
    let mut app = square((60, 0), (400, 400));
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let (me, her) = (folk.mind(ME).clone(), folk.mind(SENA).clone());
        let who = chronicles_mind::Witnesses::Nobody;
        folk.society
            .hurt(&her, Site::LeftArm, 0.5, Cause::Blow, Some(&me), who);
        let p = folk.society.get(&her).unwrap();
        assert!(p.bonds[&me].fear > 0.4, "{:?}", p.bonds[&me]);
    }
    until(&mut app, 2., |_| false);
    let mut acts = Vec::new();
    // The player walks up to her.
    for _ in 0..70 {
        keys(&mut app, &[KeyCode::KeyD], 33);
        let a = act(&mut app, SENA);
        if a.is_some() && acts.last() != Some(&a) {
            acts.push(a);
        }
    }
    use bearing::Gesture::{Cower, Shrink};
    let shrinks = |a: &Option<bearing::Gesture>| matches!(a, Some(Shrink | Cower));
    assert!(acts.iter().any(shrinks), "she did {acts:?}");
    // The arm goes on hurting.
    let pain = pose(&mut app, SENA, |p| p.direction.ail);
    assert_eq!(pain.place, Some(chronicles_motion::ail::Place::Arm(1)));
    assert!(
        pain.pain > 0.38,
        "the other hand goes there by itself: {pain:?}"
    );
    let pang = until(&mut app, 15., |app| pose(app, SENA, |p| p.pang()) > 0.1);
    assert!(pang.is_some(), "nothing shows that it hurts");
}

#[test]
fn a_case_goes_through_its_stages() {
    // Without the game: the fall, the time on the ground, and the way up.
    let mut case = Case {
        lived: Some(true),
        ..default()
    };
    case.now.faint = true;
    let mut news = Vec::new();
    let mut t = 0.;
    while t < 90. {
        if let Some(n) = case.goes(7, (true, true), LIES, |_| 0, 0.05) {
            news.push((n, t));
            case.now.faint = n == News::Falls;
        }
        t += 0.05;
    }
    let what: Vec<News> = news.iter().map(|n| n.0).collect();
    assert_eq!(what, [News::Falls, News::Stirs, News::Stands]);
    assert!(news[1].1 - news[0].1 > LIES[0], "{news:?}");
    // Nobody falls in the water or out of somebody's arms.
    case.now.faint = true;
    case.holds = 0.;
    assert_eq!(case.goes(7, (true, false), LIES, |_| 0, 0.05), None);
    // They fall where there is room for them.
    for seed in 0..40 {
        for side in [-1., 1.] {
            let mut case = Case {
                lived: Some(true),
                ..default()
            };
            case.now.faint = true;
            let room = |d: &Down| usize::from(d.along().x * side > 0.);
            assert_eq!(
                case.goes(seed, (true, true), LIES, room, 0.05),
                Some(News::Falls)
            );
            assert!(
                case.down.is_some_and(|d| d.along().x * side > 0.9),
                "{seed}"
            );
        }
        // Lengthwise between two beds, where there is none to either side.
        let mut case = Case {
            lived: Some(true),
            ..default()
        };
        case.now.faint = true;
        let room = |d: &Down| {
            let open = |far: &&f32| (d.along().x * **far).abs() < 0.35;
            [-0.85, -0.45, 0.4, 0.8].iter().filter(open).count()
        };
        assert_eq!(
            case.goes(seed, (true, true), LIES, room, 0.05),
            Some(News::Falls)
        );
        assert_eq!(case.down.map(|d| room(&d)), Some(4), "{seed}");
    }
    // Whoever is found dead lies there at once, and stays.
    let mut dead = Case::default();
    assert_eq!(dead.goes(7, (false, true), LIES, |_| 0, 0.05), None);
    assert!(dead.down.is_some_and(|d| d.lies() && d.gone));
    for _ in 0..4000 {
        assert_eq!(dead.goes(7, (false, true), LIES, |_| 0, 0.05), None);
    }
    assert!(dead.down.is_some());
}

#[test]
fn debug_words_change_a_body_and_say_what_they_did() {
    let engine = preview_engine(true);
    let mut folk = folk::Folk::new(&engine);
    let who = folk.mind(SENA).clone();
    let mut say = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let said = order(&mut folk.society, &who, &words);
        (
            said,
            folk.society.get(&who).unwrap().clone(),
            folk.society.date,
        )
    };
    let (said, p, _) = say("luka lengan kiri 70");
    assert!(said.unwrap().contains("left arm"));
    assert_eq!(p.body.wounds[0].site, Site::LeftArm);
    assert_eq!(say("luka kaki").1.body.wounds[1].site, Site::RightLeg);
    let (_, p, _) = say("sakit paru 80");
    let ill = p.body.illness.unwrap();
    assert_eq!((ill.kind, ill.level), (Ailment::LungFever, 0.8));
    assert!(say("pingsan").1.body.vigour < 0.25);
    assert_eq!(say("berat -60").1.body.weight, -0.6);
    let (_, p, today) = say("usia 81");
    assert_eq!(p.age(today), 81);
    let (_, p, _) = say("sembuh");
    assert!(p.body.wounds.is_empty() && p.body.vigour == 1. && p.body.weight == -0.6);
    assert!(say("terbang").0.is_none() && say("luka ekor").0.is_none() && say("usia").0.is_none());
}
