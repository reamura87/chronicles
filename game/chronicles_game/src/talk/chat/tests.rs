use super::super::tests::village;
use super::*;
use crate::tests::{frame, keys, where_is};
use chronicles_mind::bond::{Kin, Romance};
use chronicles_mind::memory::Said;
use chronicles_motion::math::turn;
use chronicles_motion::together::Deed;
use std::sync::atomic::AtomicU32;

/// Arthur, who is played, and the two who talk.
const ME: usize = 0;
const SENA: usize = 1;
const LUMA: usize = 2;

/// The village with bodies in it. Selena and Luna stand six metres from each
/// other, and the player so many tenths of a metre from the middle.
fn square(player: i32) -> App {
    let mut app = village();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    let control = direct::Control::default();
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    for (who, x, z) in [(ME, player, 30), (SENA, -30, 30), (LUMA, 30, 30)] {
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
    app
}

/// How `a` and `b` are to each other.
fn bond(app: &mut App, a: usize, b: usize, change: impl Fn(&mut chronicles_mind::bond::Bond)) {
    let mut folk = app.world_mut().resource_mut::<folk::Folk>();
    for (x, y) in [(a, b), (b, a)] {
        let (x, y) = (folk.mind(x).clone(), folk.mind(y).clone());
        change(folk.society.get_mut(&x).unwrap().bond(&y));
    }
}

fn friends(b: &mut chronicles_mind::bond::Bond) {
    (b.affection, b.respect, b.familiarity) = (0.7, 0.4, 0.9);
    (b.trust_good, b.trust_bad) = (7., 1.);
    (b.resentment, b.fear) = (0., 0.);
}

fn chats_mut(app: &mut App) -> &mut Chats {
    app.world_mut().resource_mut::<Chats>().into_inner()
}

fn chats(app: &App) -> &Chats {
    app.world().resource::<Chats>()
}

/// Goes on for up to `seconds` until `done` says so.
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

/// Lets the two find each other, and says how long it took.
fn meet(app: &mut App) -> f32 {
    let mut tries = 0;
    until(app, 60., |app| {
        if !chats(app).holds(SENA) && tries < 60 {
            app.world_mut().resource_mut::<Chats>().hurry();
            tries += 1;
        }
        chats(app).talk.is_some()
    })
    .expect("nobody stopped to talk")
}

fn places(app: &mut App) -> [Vec3; 2] {
    stands(app, [SENA, LUMA]).map(|(at, _)| at)
}

/// Where these two are drawn, and which way they face.
fn stands(app: &mut App, who: [usize; 2]) -> [(Vec3, f32); 2] {
    let world = app.world_mut();
    let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
    who.map(|i| {
        let id = direct::actor(i);
        let (_, pose) = q.iter(world).find(|(r, _)| r.0 == id).unwrap();
        (pose.at(), pose.facing)
    })
}

/// What the two do with their bodies.
fn acts(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
    let two = [SENA, LUMA].map(direct::actor);
    q.iter(world)
        .filter(|(r, _)| two.contains(&r.0))
        .filter_map(|(_, p)| p.direction.act.map(|d| format!("{:?}", d.act)))
        .collect()
}

fn free(app: &App, i: usize) -> bool {
    app.world().resource::<folk::Folk>().free(i)
}

/// What `a` remembers of what `b` said.
fn remembers(app: &App, a: usize, b: usize) -> Vec<Said> {
    let folk = app.world().resource::<folk::Folk>();
    let p = folk.society.get(folk.mind(a)).unwrap();
    p.memory.said_by(folk.mind(b)).to_vec()
}

#[test]
fn two_residents_meet_talk_and_go_back_to_their_day() {
    let mut app = square(300);
    bond(&mut app, SENA, LUMA, friends);
    frame(&mut app, 16);
    meet(&mut app);
    let stood = [SENA, LUMA].map(|i| where_is(&app, i));
    let mut lines: Vec<(usize, String)> = Vec::new();
    let (mut settled, mut last) = (0., None::<[Vec3; 2]>);
    let (mut near, mut far, mut quick) = (f32::MAX, 0_f32, 0_f32);
    let mut shown = std::collections::BTreeSet::new();
    let mut faces = std::collections::BTreeSet::new();
    let long = until(&mut app, 90., |app| {
        let at = places(app);
        settled += 0.033;
        for c in chats(app).captions() {
            if lines
                .last()
                .is_none_or(|l| *l != (c.who, c.entry.text.clone()))
                && !lines.iter().rev().take(2).any(|l| l.1 == c.entry.text)
            {
                lines.push((c.who, c.entry.text.clone()));
            }
        }
        for i in [SENA, LUMA] {
            if let Some((s, _)) = chats(app).side(i) {
                faces.insert(format!("{:?}", s.act.cue));
            }
        }
        let leans = acts(app);
        if settled > 2.5 && !app.world().resource::<Together>().busy(SENA) {
            let gap = (at[0] - at[1]).with_y(0.).length();
            (near, far) = (near.min(gap), far.max(gap));
            if gap < 0.8 {
                println!(
                    "{settled:.2} s: {gap:.2} m apart, {leans:?} {}",
                    chats(app).describe().unwrap_or_default()
                );
            }
            shown.extend(leans);
            if let Some(l) = last {
                quick = quick.max((at[0] - l[0]).length().max((at[1] - l[1]).length()) / 0.033);
            }
        }
        last = Some(at);
        chats(app).talk.is_none()
    })
    .expect("they talk for ever");
    println!(
        "{long:.1} s, {near:.2}-{far:.2} m apart, at most {quick:.2} m/s\n{faces:?}\n{shown:?}"
    );
    println!(
        "{}",
        lines
            .iter()
            .map(|(i, l)| format!("{}: {l}\n", RESIDENTS[*i].name))
            .collect::<String>()
    );
    assert!((6. ..80.).contains(&long), "{long} s");
    assert!(lines.len() >= 4, "{lines:?}");
    assert!([SENA, LUMA].iter().all(|i| lines.iter().any(|l| l.0 == *i)));
    // Whoever leans in to hear a secret comes nearer than anybody stands.
    assert!(
        (0.55..1.4).contains(&near) && far < 1.7,
        "{near}-{far} m apart"
    );
    assert!(quick < 1.3, "somebody jumps at {quick} m/s");
    assert!(faces.len() >= 2, "one face for everything: {faces:?}");
    // The world has them where they stopped.
    assert_eq!([SENA, LUMA].map(|i| where_is(&app, i)), stood);
    // Every word of the other one is remembered, by both.
    for (a, b) in [(SENA, LUMA), (LUMA, SENA)] {
        assert!(!remembers(&app, a, b).is_empty(), "{a} has forgotten {b}");
    }
    until(&mut app, 60., |app| free(app, SENA) && free(app, LUMA)).expect("they stand there still");
    // They do not stop again at once.
    until(&mut app, 0.7 * QUIET, |app| {
        assert!(!chats(app).holds(SENA), "they never stop talking");
        false
    });
}

#[test]
fn the_player_comes_first() {
    let mut app = square(300);
    bond(&mut app, SENA, LUMA, friends);
    frame(&mut app, 16);
    meet(&mut app);
    until(&mut app, 2., |_| false);
    // The player walks up to Luna and speaks to her.
    let at = where_is(&app, LUMA);
    let area = direct::Control::default().area;
    let to = GroundPoint {
        x: at.x + 11,
        z: at.z,
    };
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    session
        .0
        .relocate_debug(&direct::actor(ME), to, &area)
        .unwrap();
    until(&mut app, 0.5, |_| false);
    assert!(
        chats(&app).holds(LUMA),
        "they talk on while somebody only stands there"
    );
    keys(&mut app, &[KeyCode::Enter], 16);
    frame(&mut app, 16);
    let talk = app.world().resource::<Talk>();
    assert_eq!(talk.session.as_ref().map(|s| s.partner), Some(LUMA));
    assert!(chats(&app).talk.is_none() && !chats(&app).holds(SENA));
    // Two who held each other let go first, which takes a moment.
    until(&mut app, 4., |app| {
        !app.world().resource::<folk::Folk>().along(SENA)
    })
    .expect("Selena still waits for her");
    assert!(app.world().resource::<Talk>().session.is_some());
}

#[test]
fn a_talk_is_heard_near_by_and_nothing_is_made_of_it_farther_off() {
    // How often a voice was laid out while two talked, and how loud it was.
    let hear = |apart: i32| {
        let mut app = square(0);
        app.init_resource::<soundscape::Sound>();
        bond(&mut app, SENA, LUMA, friends);
        frame(&mut app, 16);
        meet(&mut app);
        let sound = app.world().resource::<soundscape::Sound>().clone();
        let bus = sound.speech();
        let (mut reader, volume) = (voice::Reader::default(), AtomicU32::new(1_f32.to_bits()));
        let (mut made, mut loud, mut far) = (0, 0_f32, 0_f32);
        until(&mut app, 25., |app| {
            let at = where_is(app, LUMA);
            let area = direct::Control::default().area;
            let to = GroundPoint {
                x: at.x,
                z: at.z + apart,
            };
            let mut session = app.world_mut().resource_mut::<SimulationSession>();
            let _ = session.0.relocate_debug(&direct::actor(ME), to, &area);
            let place = |app: &App, i| place(&app.world().resource::<SimulationSession>().0, i);
            far = far.max(hail::metres(
                place(app, ME).unwrap(),
                place(app, LUMA).unwrap(),
            ));
            for s in chats_mut(app).talk.iter_mut().flat_map(|t| &mut t.sides) {
                // This one needs no thread, and no model.
                s.narration.engine = voice::Engine::Tube;
            }
            made += usize::from(bus.ready() > 0.);
            for _ in 0..33 * 24 {
                loud = loud.max(reader.sample(bus, &volume).abs());
            }
            chats(app).talk.is_none()
        });
        println!("{far} m: {made} frames, {loud}");
        (made, loud)
    };
    let (near, off) = (hear(20), hear(400));
    assert!(near.0 > 30 && near.1 > 0.01, "{near:?}");
    assert_eq!(off, (0, 0.));
}

#[test]
fn what_the_player_said_to_one_reaches_the_other() {
    let mut app = square(300);
    bond(&mut app, SENA, LUMA, friends);
    frame(&mut app, 16);
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let (me, sena) = (folk.mind(ME).clone(), folk.mind(SENA).clone());
        let society = &mut folk.society;
        society.player = Some(me);
        let mut c = Conversation::begin(society, &sena, 0.).unwrap();
        c.say(
            society,
            "Kamu perempuan jelek dan tidak berguna. Aku benci kamu.",
            |_, _, _| None,
        );
    }
    let heard = |app: &App| {
        let folk = app.world().resource::<folk::Folk>();
        let luma = folk.society.get(folk.mind(LUMA)).unwrap();
        luma.memory.hearsay.iter().any(|h| h.by == *folk.mind(ME))
    };
    assert!(!heard(&app));
    let mut talks = 0;
    let mut texts = Vec::new();
    while !heard(&app) && talks < 6 {
        meet(&mut app);
        talks += 1;
        until(&mut app, 90., |app| {
            for c in chats(app).captions() {
                if !texts.contains(&c.entry.text) {
                    texts.push(c.entry.text.clone());
                }
            }
            chats(app).talk.is_none()
        })
        .expect("they talk for ever");
    }
    println!("{talks} talks\n{texts:#?}");
    assert!(heard(&app), "she never said a word of it");
}

#[test]
fn nobody_speaks_of_somebody_who_stands_by() {
    let mut app = square(0);
    bond(&mut app, SENA, LUMA, friends);
    frame(&mut app, 16);
    {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let (me, sena) = (folk.mind(ME).clone(), folk.mind(SENA).clone());
        let society = &mut folk.society;
        society.player = Some(me);
        let mut c = Conversation::begin(society, &sena, 0.).unwrap();
        c.say(
            society,
            "Kamu perempuan jelek dan tidak berguna. Aku benci kamu.",
            |_, _, _| None,
        );
    }
    for _ in 0..3 {
        meet(&mut app);
        // The player goes where they go.
        let at = where_is(&app, LUMA);
        let area = direct::Control::default().area;
        let to = GroundPoint {
            x: at.x + 5,
            z: at.z + 15,
        };
        let mut session = app.world_mut().resource_mut::<SimulationSession>();
        session
            .0
            .relocate_debug(&direct::actor(ME), to, &area)
            .unwrap();
        until(&mut app, 90., |app| {
            if let Some(Two {
                step: Step::Says(_, s),
                ..
            }) = &chats(app).talk
            {
                assert!(!s.matter.private(), "the player hears: {}", s.raw);
            }
            chats(app).talk.is_none()
        })
        .expect("they talk for ever");
    }
}

#[test]
fn man_and_wife_go_to_the_water_hand_in_hand() {
    let mut app = square(-30);
    // The player is Selena now, and far away. The other two want for nothing.
    let area = direct::Control::default().area;
    app.world_mut().resource_mut::<market::Player>().index = SENA;
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    let away = GroundPoint { x: 300, z: 30 };
    let sena = direct::actor(SENA);
    session.0.relocate_debug(&sena, away, &area).unwrap();
    let two = [ME, LUMA];
    // A day of this village is over in a minute.
    let content = |app: &mut App| {
        use chronicles_core::BiologicalNeedKind::*;
        let mut session = app.world_mut().resource_mut::<SimulationSession>();
        for (who, kind) in two
            .iter()
            .flat_map(|w| [Food, Water, Sleep].map(|k| (w, k)))
        {
            // Whoever has slept already says so.
            let _ = session
                .0
                .execute(SimulationCommand::SetBiologicalNeedLevel {
                    character: direct::actor(*who),
                    kind,
                    level: 100,
                });
        }
    };
    content(&mut app);
    bond(&mut app, ME, LUMA, |b| {
        friends(b);
        b.affection = 0.95;
        (b.romance, b.kin) = (Romance::Married, Some(Kin::Spouse));
    });
    frame(&mut app, 16);
    let strolls = |app: &App| {
        let pair = app.world().resource::<Together>().pair(ME);
        pair.is_some_and(|(p, _)| p.common.deed == Deed::HandInHand)
    };
    // He goes over to her with something to say, more than once if need be.
    let mut talks = 0;
    while !strolls(&app) {
        talks += 1;
        assert!(talks < 6, "they never go anywhere");
        app.world_mut()
            .resource_scope(|world, mut chats: Mut<Chats>| {
                world.resource_scope(|world, mut folk: Mut<folk::Folk>| {
                    let mut session = world.resource_mut::<SimulationSession>();
                    chats.looks += 1;
                    chats.send(&mut folk, &mut session.0, &area, two, 1);
                });
            });
        until(&mut app, 90., |app| {
            strolls(app) || !chats(app).holds(ME) && free(app, ME) && free(app, LUMA)
        })
        .expect("they talk for ever");
    }
    let from = where_is(&app, ME);
    let (mut far, mut stood, mut off) = (0_f32, 0., 0_f32);
    let (mut was, mut fast, mut astray) = (stands(&mut app, two), 0_f32, 0_f32);
    let long = until(&mut app, 120., |app| {
        content(app);
        let at = stands(app, two);
        let went = [0, 1].map(|k| (at[k].0 - was[k].0).with_y(0.).length() / 0.033);
        was = at;
        let Some((p, _)) = app.world().resource::<Together>().pair(ME) else {
            return true;
        };
        if p.begun() && p.common.age > 1.5 && p.common.leave.is_none() {
            let across = (at[1].0 - at[0].0).with_y(0.);
            far = far.max(across.length());
            fast = fast.max(went[0]).max(went[1]);
            if let Some(view) = p.view {
                stood += 0.033;
                if stood > 4. {
                    off = at.iter().fold(off, |o, s| o.max(turn(s.1, view).abs()));
                    let ahead = Quat::from_rotation_y(view) * Vec3::Z;
                    astray = astray.max(across.dot(ahead).abs());
                }
            }
        }
        false
    })
    .expect("they never let go of each other");
    let to = where_is(&app, ME);
    println!(
        "{talks} talks, {long:.1} s from {from:?} to {to:?}, {stood:.1} s at the water, {far:.2} m apart, {off:.2} rad off, one {astray:.2} m behind the other, {fast:.2} m/s at most"
    );
    assert!(hail::metres(from, to) > 6., "from {from:?} to {to:?}");
    assert!(far < 1.05, "{far} m apart hand in hand");
    assert!(stood > 10., "only {stood} s at the water");
    assert!(off < 0.3, "they look {off} rad past it");
    assert!(astray < 0.15, "one stands {astray} m behind the other");
    assert!(fast < 1.5, "somebody hurries along at {fast} m/s");
    // And back to what they were doing, each of them.
    until(&mut app, 60., |app| free(app, ME) && free(app, LUMA)).expect("they stand there still");
}

#[test]
fn somebody_saved_on_the_way_to_another_goes_back_to_their_day() {
    let mut app = square(300);
    frame(&mut app, 16);
    let area = direct::Control::default().area;
    app.world_mut()
        .resource_scope(|world, mut folk: Mut<folk::Folk>| {
            let mut session = world.resource_mut::<SimulationSession>();
            assert!(folk.seek(&mut session.0, &area, SENA, GroundPoint { x: 0, z: 30 }));
        });
    assert!(app.world().resource::<folk::Folk>().seeking(SENA));
    until(&mut app, 1., |_| false);
    assert!(
        !app.world().resource::<folk::Folk>().seeking(SENA),
        "she waits for nobody"
    );
}

/// What two who talk cost, in microseconds a frame.
#[test]
#[ignore = "measures time"]
fn cost() {
    let mut app = square(300);
    bond(&mut app, SENA, LUMA, friends);
    frame(&mut app, 16);
    let time = |app: &mut App, n: u32| {
        let start = std::time::Instant::now();
        for _ in 0..n {
            frame(app, 33);
        }
        start.elapsed().as_secs_f64() * 1e6 / f64::from(n)
    };
    let before = time(&mut app, 200);
    meet(&mut app);
    until(&mut app, 2., |_| false);
    let during = time(&mut app, 200);
    println!("a frame costs {before:.0} us, and {during:.0} us while two talk");
}

#[test]
fn procedural_world_starts_lively_npc_interactions() {
    let (proc_roster, proc_sim, proc_ctrl, _proc_village, proc_folk) =
        roster::build_procedural_world(0x1234_5678, roster::DEFAULT_PROCEDURAL_NPCS);
    // Pure local ECS World + single-threaded Schedule so zero shared Bevy TaskPool
    // threads are touched while sibling tests run in parallel.
    let mut world = World::new();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_millis(100));
    world.insert_resource(Chats::default());
    world.insert_resource(proc_roster);
    world.insert_resource(proc_folk);
    world.insert_resource(SimulationSession(proc_sim));
    world.insert_resource(Together::default());
    world.insert_resource(Talk::default());
    world.insert_resource(proc_ctrl);
    world.insert_resource(market::Player::default());
    world.insert_resource(studio::Editor::default());
    world.insert_resource(ailing::Ailing::default());
    world.insert_resource(alarm::Alarm::default());
    world.insert_resource(Voices::default());
    world.insert_resource(settings::Settings::default());
    world.insert_resource(time);

    let mut schedule = Schedule::default();
    schedule.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
    schedule.add_systems(tend);

    let mut started = false;
    for _ in 0..250 {
        world.resource_scope(|world, mut session: Mut<SimulationSession>| {
            let area = &world.resource::<direct::Control>().area;
            let _ = session
                .0
                .advance_in(chronicles_sim::metabolism::NeedPolicy::default(), Some(area));
        });
        world
            .resource_mut::<Time<()>>()
            .advance_by(std::time::Duration::from_millis(100));
        schedule.run(&mut world);
        if world.resource::<Chats>().active_count() >= 1 {
            started = true;
            break;
        }
    }
    roster::Roster::classic().activate();
    assert!(
        started,
        "procedural residents should initiate autonomous NPC-to-NPC conversations"
    );
}
