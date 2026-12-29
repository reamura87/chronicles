use super::super::tests::village;
use super::*;
use crate::tests::{frame, keys};

/// Puts Luna beside the player, who stays where they are.
fn beside() -> App {
    let mut app = village();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    let area = direct::Control::default().area;
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    let id = direct::actor(2);
    let route = SimulationCommand::SetWalkingRoute {
        character: id.clone(),
        route: None,
    };
    session.0.execute(route).unwrap();
    let near = GroundPoint { x: 10, z: 0 };
    session.0.relocate_debug(&id, near, &area).unwrap();
    frame(&mut app, 16);
    assert_eq!(app.world().resource::<Talk>().near, Some(2));
    app
}

fn blade(app: &App) -> &Blade {
    app.world().resource::<Blade>()
}

fn lives(app: &App, i: usize) -> bool {
    identity::alive(
        &app.world().resource::<SimulationSession>().0,
        &direct::actor(i),
    )
}

/// Goes on until `done`, for at most `seconds`.
fn until(app: &mut App, seconds: u32, done: impl Fn(&App) -> bool) -> bool {
    (0..seconds * 20).any(|_| {
        frame(app, 50);
        done(app)
    })
}

#[test]
fn a_stab_in_the_belly_kills_by_and_by_and_is_remembered() {
    let mut app = beside();
    keys(&mut app, &[KeyCode::KeyY], 16);
    assert_eq!(blade(&app).menu, Some(2));
    keys(&mut app, &[KeyCode::Digit2], 16);
    assert_eq!(blade(&app).menu, None);
    let done = until(&mut app, 12, |a| !blade(a).cuts(2).is_empty());
    let told = app.world().resource::<Together>().describe();
    assert!(done, "no wound: {told:?} {:?}", blade(&app).strike);
    assert!(lives(&app, 2), "nobody dies at once");
    let ailing = |app: &App| app.world().resource::<Ailing>().clone();
    assert!(ailing(&app).dying(2));
    assert!(until(&mut app, 12, |a| ailing(a).lies(2)), "still stands");
    assert!(lives(&app, 2), "they live on for a little on the ground");
    let down = ailing(&app).down(2).unwrap();
    assert_eq!(down.wound, Some(Place::Belly));
    assert!(until(&mut app, 25, |a| !lives(a, 2)), "does not die");
    frame(&mut app, 50);
    frame(&mut app, 50);
    let down = ailing(&app).down(2).unwrap();
    assert!(down.gone && down.dead.is_some());
    assert!(blade(&app).haunted.is_some());
    // The eyes stay open, and nothing brings them back.
    until(&mut app, 4, |_| false);
    let down = ailing(&app).down(2).unwrap();
    assert!((0.2..0.6).contains(&down.lids()), "{}", down.lids());
    assert!(!lives(&app, 2) && !ailing(&app).needs(2));
    let folk = app.world().resource::<folk::Folk>();
    assert!(folk.society.get(folk.mind(2)).unwrap().death.is_some());
    assert_eq!(scar(folk, 2), Some(Place::Belly));
}

#[test]
fn an_arm_does_not_kill_and_whoever_has_it_runs() {
    let mut app = beside();
    keys(&mut app, &[KeyCode::KeyY], 16);
    keys(&mut app, &[KeyCode::Digit5], 16);
    assert!(until(&mut app, 12, |a| !blade(a).cuts(2).is_empty()));
    assert!(until(&mut app, 8, |a| blade(a)
        .flees(2)
        .is_some_and(|t| t > 1.)));
    until(&mut app, 10, |_| false);
    assert!(lives(&app, 2));
    assert!(!app.world().resource::<Ailing>().dying(2));
    let engine = &app.world().resource::<SimulationSession>().0;
    let far = spot(engine, 0).unwrap().distance(spot(engine, 2).unwrap());
    assert!(far > 5., "only {far} m away");
}

#[test]
fn the_menu_closes_and_lets_go_of_its_keys() {
    let mut app = beside();
    keys(&mut app, &[KeyCode::KeyY], 16);
    keys(&mut app, &[KeyCode::Escape], 16);
    assert_eq!(blade(&app).menu, None);
    keys(&mut app, &[KeyCode::Digit2], 16);
    until(&mut app, 3, |_| false);
    assert!(blade(&app).cuts(2).is_empty() && blade(&app).strike.is_none());
}

#[test]
fn everybody_takes_it_in_their_own_way() {
    let mut seen = std::collections::BTreeSet::new();
    let app = village();
    let folk = app.world().resource::<folk::Folk>();
    let by = folk.mind(0).clone();
    for i in 1..roster::len() {
        let p = folk.society.get(folk.mind(i)).unwrap();
        for seed in 0..12 {
            let t = Temper::of(p, &by, seed);
            assert_ne!(t.first, t.then);
            assert!(!t.words().is_empty());
            seen.insert(format!("{:?}", t.first));
        }
    }
    println!("{seen:?}");
    assert!(seen.len() >= 3, "{seen:?}");
}

#[test]
fn a_wound_gushes_when_the_blade_comes_out_and_then_ebbs() {
    let cut = |out: Option<f32>| Cut {
        place: Place::Belly,
        age: 1.,
        out,
        inward: true,
    };
    let held = cut(None).flow(true);
    let gush = cut(Some(0.05)).flow(true);
    let later = cut(Some(30.)).flow(false);
    assert!(held < gush && later < 0.5 * gush, "{held} {gush} {later}");
    for t in 0..600 {
        let f = cut(Some(t as f32 * 0.1)).flow(t % 2 == 0);
        assert!((0. ..=1.).contains(&f));
    }
}

/// Somebody tells Luna that her child went under in the river.
fn alarmed(app: &mut App) {
    use chronicles_mind::dialogue::news::{Place, Tiding, What};
    let mut folk = app.world_mut().resource_mut::<folk::Folk>();
    let (by, luma) = (folk.mind(0).clone(), folk.mind(2).clone());
    let mind = folk.society.get_mut(&luma).unwrap();
    mind.memory.tidings.push(Tiding {
        by,
        words: "Anakmu tenggelam di sungai!".to_owned(),
        what: What::Danger,
        people: Vec::new(),
        near: 1.,
        believed: true,
        place: Some(Place::River),
    });
}

fn ground(app: &App, i: usize) -> GroundPoint {
    let engine = &app.world().resource::<SimulationSession>().0;
    let state = engine.world().spatial_state(&direct::actor(i)).unwrap();
    state.position()
}

/// Luna has run to the river, and the player comes up to her there from the
/// side `way`.
fn at_the_river(way: f32) -> Option<App> {
    let mut app = beside();
    alarmed(&mut app);
    let looks = |a: &App| a.world().resource::<alarm::Alarm>().looks(2).is_some();
    assert!(until(&mut app, 40, looks), "she does not get there");
    let her = ground(&app, 2);
    let to = Vec2::from_angle(way) * 13.;
    let near = GroundPoint {
        x: her.x + to.x.round() as i32,
        z: her.z + to.y.round() as i32,
    };
    let area = direct::Control::default().area;
    if !area.open(near) {
        return None;
    }
    let mut session = app.world_mut().resource_mut::<SimulationSession>();
    let me = direct::actor(0);
    session.0.relocate_debug(&me, near, &area).unwrap();
    frame(&mut app, 16);
    assert_eq!(app.world().resource::<Talk>().near, Some(2));
    Some(app)
}

#[test]
fn whoever_looks_for_their_child_at_the_river_is_not_safe_there() {
    let mut sides = 0;
    for k in 0..6 {
        let Some(mut app) = at_the_river(k as f32 / 6. * TAU) else {
            continue;
        };
        sides += 1;
        keys(&mut app, &[KeyCode::KeyY], 16);
        keys(&mut app, &[KeyCode::Digit2], 16);
        let hit = until(&mut app, 9, |a| !blade(a).cuts(2).is_empty());
        let told = app.world().resource::<Together>().describe();
        assert!(hit, "from side {k}: no wound, {told:?}");
        assert!(
            until(&mut app, 40, |a| !lives(a, 2)),
            "from side {k}: she does not die"
        );
    }
    assert!(sides >= 2, "only {sides} sides to come from");
}

#[test]
fn a_wounded_mother_runs_from_the_knife_first() {
    let mut app = (0..6)
        .find_map(|k| at_the_river(k as f32 / 6. * TAU))
        .unwrap();
    keys(&mut app, &[KeyCode::KeyY], 16);
    keys(&mut app, &[KeyCode::Digit5], 16);
    assert!(until(&mut app, 9, |a| !blade(a).cuts(2).is_empty()));
    assert!(until(&mut app, 8, |a| blade(a)
        .flees(2)
        .is_some_and(|t| t > 1.)));
    until(&mut app, 8, |_| false);
    let engine = &app.world().resource::<SimulationSession>().0;
    let far = spot(engine, 0).unwrap().distance(spot(engine, 2).unwrap());
    assert!(lives(&app, 2) && far > 5., "only {far} m away");
}

#[test]
fn killing_mid_conversation_via_y_closes_talk_and_stabs_partner() {
    use super::super::tests::press;
    use bevy::input::keyboard::Key;
    let mut app = beside();
    app.init_resource::<Time<Virtual>>();
    keys(&mut app, &[KeyCode::Enter], 16);
    assert!(app.world().resource::<Talk>().session.is_some());

    // Pressing Y with empty input opens the blade menu inside the conversation.
    press(&mut app, Key::Character("y".into()), Some("y"));
    frame(&mut app, 16);
    assert_eq!(blade(&app).menu, Some(2));
    assert!(blade(&app).in_talk);

    // Selecting Belly (2) cancels talk, unpauses virtual clock, stabs, and kills.
    press(&mut app, Key::Character("2".into()), Some("2"));
    frame(&mut app, 16);
    assert!(app.world().resource::<Talk>().session.is_none());
    assert_eq!(blade(&app).menu, None);
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());

    assert!(
        until(&mut app, 12, |a| !blade(a).cuts(2).is_empty()),
        "mid-conversation stab did not wound partner"
    );
    assert!(
        until(&mut app, 30, |a| !lives(a, 2)),
        "mid-conversation belly stab did not kill partner"
    );
}

#[test]
fn typing_word_starting_with_y_in_conversation_cancels_blade_menu_and_types_text() {
    use super::super::tests::press;
    use bevy::input::keyboard::Key;
    let mut app = beside();
    keys(&mut app, &[KeyCode::Enter], 16);
    assert!(app.world().resource::<Talk>().session.is_some());

    press(&mut app, Key::Character("y".into()), Some("y"));
    frame(&mut app, 16);
    assert_eq!(blade(&app).menu, Some(2));

    press(&mut app, Key::Character("a".into()), Some("a"));
    frame(&mut app, 16);
    assert_eq!(blade(&app).menu, None);
    assert_eq!(
        app.world()
            .resource::<Talk>()
            .session
            .as_ref()
            .unwrap()
            .input,
        "ya"
    );
}

#[test]
fn whoever_strikes_a_bandit_with_a_mandate_is_no_murderer() {
    use chronicles_mind::hire::Calling;
    let mut app = beside();
    let mut folk = app.world_mut().resource_mut::<folk::Folk>();
    let (me, boss, prey) = (
        folk.mind(0).clone(),
        folk.mind(1).clone(),
        folk.mind(2).clone(),
    );
    folk.society.hire(&boss, &me, Calling::Hunter).unwrap();
    folk.society.board.outlaws.insert(prey);
    keys(&mut app, &[KeyCode::KeyY], 16);
    keys(&mut app, &[KeyCode::Digit2], 16);
    assert!(until(&mut app, 12, |a| !blade(a).cuts(2).is_empty()));
    assert!(until(&mut app, 90, |a| !lives(a, 2)), "still alive");
    let folk = app.world().resource::<folk::Folk>();
    let open = folk.society.board.open.as_ref();
    assert_eq!(open.map(|c| c.done), Some(1));
    let murder = chronicles_mind::deed::Deed::Murder;
    let hurts = chronicles_mind::deed::Deed::Assault;
    for p in &folk.society.people {
        let mut e = p.memory.episodes.iter();
        let bad = e.find(|e| e.actor == me && (e.deed == murder || e.deed == hurts));
        assert!(bad.is_none(), "{} holds it against them", p.name);
    }
}

#[test]
fn nothing_calls_a_bandit_back_from_the_chase() {
    let mut app = beside();
    let world = app.world_mut();
    let area = &world.resource::<direct::Control>().area;
    let area = chronicles_core::WalkArea {
        bounds: area.bounds,
        obstacles: area.obstacles.clone(),
    };
    let hunts = |world: &mut World, outlaw: bool| {
        world.resource_scope(|world, mut session: Mut<SimulationSession>| {
            let mut folk = world.resource_mut::<folk::Folk>();
            let prey = folk.mind(2).clone();
            folk.society.board.outlaws.clear();
            if outlaw {
                folk.society.board.outlaws.insert(prey);
            }
            let state = session.0.world().spatial_state(&direct::actor(2));
            let from = state.unwrap().position();
            let to = (1..40)
                .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r)])
                .map(|(x, z)| GroundPoint {
                    x: from.x + x,
                    z: from.z + z,
                })
                .rfind(|&p| area.route(from, p, 48).is_some());
            folk.take(&mut session.0, 2);
            assert!(folk.bolt(&mut session.0, &area, 2, to.unwrap()));
        });
    };
    // Whoever has no reason to go is sent back to their day, they are not.
    hunts(world, false);
    frame(&mut app, 16);
    assert!(!app.world().resource::<folk::Folk>().seeking(2));
    hunts(app.world_mut(), true);
    frame(&mut app, 16);
    frame(&mut app, 16);
    assert!(app.world().resource::<folk::Folk>().seeking(2));
    app.world_mut()
        .resource_mut::<folk::Folk>()
        .society
        .board
        .outlaws
        .clear();
}
