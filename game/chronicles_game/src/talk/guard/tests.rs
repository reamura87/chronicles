use super::*;

#[test]
fn every_gate_has_somebody_beside_the_road() {
    let gates = [[40., 0.], [0., 52.], [-38., 4.]];
    let all = posts(&gates);
    assert_eq!(all.len(), gates.len() + 3);
    for ((at, way), gate) in all.iter().zip(gates) {
        let gate = Vec2::from(gate);
        // Inside, and not in the way of whoever comes through.
        assert!(at.length() < gate.length());
        assert!((3. ..5.5).contains(&at.distance(gate)));
        assert!(way.perp_dot(*at - gate).abs() > 2.);
    }
}

/// A town with everything the watch needs, and the clock of the game.
pub(super) fn town() -> World {
    let (roster, engine, control, village, folk) =
        roster::build_procedural_world_with_options(roster::WorldOptions {
            seed: 77,
            era: chronicles_mind::era::Era::Medieval,
            culture: None,
            resident_count: 24,
            player_name: None,
            player_male: None,
            city: true,
        });
    let mut world = World::new();
    world.insert_resource(roster);
    world.insert_resource(SimulationSession(engine));
    world.insert_resource(control);
    world.insert_resource(village);
    world.insert_resource(folk);
    world.insert_resource(market::Player::default());
    world.insert_resource(Watch {
        on: true,
        ..default()
    });
    world.init_resource::<Duel>();
    world.init_resource::<Band>();
    world.init_resource::<Talk>();
    world.init_resource::<Together>();
    world.init_resource::<ailing::Ailing>();
    world.init_resource::<blade::Blade>();
    world.init_resource::<Time>();
    world.init_resource::<figure::Cast>();
    world.init_resource::<cards::Cards>();
    world.init_resource::<cell::Cell>();
    world
}

fn runs(world: &mut World, tend: bevy::ecs::system::SystemId, seconds: f32) {
    for _ in 0..(seconds * 10.) as usize {
        let step = std::time::Duration::from_millis(100);
        world.resource_mut::<Time>().advance_by(step);
        world.run_system(tend).unwrap();
        world.resource_mut::<SimulationSession>().0.drain_events();
    }
}

#[test]
fn a_war_comes_to_the_gate_and_ends() {
    let mut world = town();
    let id = world.register_system(tend);
    runs(&mut world, id, 1.);
    let folk = world.resource::<folk::Folk>();
    let men = folk.society.army.men.len();
    assert!(men >= 2, "{men} keep the watch");
    let there = |folk: &folk::Folk, who: &CharacterId| folk.minds_slice().contains(who);
    for who in folk.society.army.men.keys() {
        assert!(there(folk, who), "{who:?} lives in the town");
    }
    assert!(!folk.duty.is_empty(), "somebody is on duty at once");

    world.resource_mut::<folk::Folk>().society.declare(0);
    runs(&mut world, id, 2.);
    let folk = world.resource::<folk::Folk>();
    assert!(world.resource::<Watch>().front.is_some());
    assert!(folk.alert, "people go home");
    let foes: Vec<_> = folk.society.army.foes.keys().cloned().collect();
    assert!(foes.len() >= 2);
    let before = folk.society.army.won;
    // Nobody has fallen: it is not over by itself.
    assert_eq!(folk.society.army.lost + before, 0);
    // A save in the middle of it knows who they are.
    let text = serde_json::to_string(&folk.society).unwrap();
    let again: chronicles_mind::Society = serde_json::from_str(&text).unwrap();
    assert_eq!(again.army.foes.len(), foes.len());

    // All but one of them fall.
    let lies: Vec<usize> = (0..folk.minds_slice().len())
        .filter(|&i| foes.contains(folk.mind(i)))
        .collect();
    assert_eq!(lies.len(), foes.len(), "all of them are there");
    let by = (0..folk.minds_slice().len()).find(|&i| folk.society.serves(folk.mind(i)).is_some());
    world.resource_scope(|world, mut folk: Mut<folk::Folk>| {
        let engine = &mut world.resource_mut::<SimulationSession>().0;
        for &i in &lies[1..] {
            blade::dies(&mut folk, engine, by.unwrap(), i);
        }
    });
    runs(&mut world, id, 3.);
    let folk = world.resource::<folk::Folk>();
    assert_eq!(folk.society.army.won, 1);
    assert!(folk.society.army.war.is_none());
    runs(&mut world, id, 62.);
    assert!(world.resource::<Watch>().front.is_none());
    assert!(!world.resource::<folk::Folk>().alert);
}

#[test]
fn the_two_sides_find_each_other() {
    let mut world = town();
    let watch = world.register_system(tend);
    let duel = world.register_system(super::super::duel::tend);
    runs(&mut world, watch, 1.);
    world.resource_mut::<folk::Folk>().society.declare(0);
    let mut least = f32::INFINITY;
    // Two minutes, half a second at a time as in the game.
    for _ in 0..240 {
        for _ in 0..4 {
            let step = std::time::Duration::from_millis(125);
            world.resource_mut::<Time>().advance_by(step);
            world.run_system(watch).unwrap();
            world.run_system(duel).unwrap();
        }
        world.resource_scope(|world, control: Mut<direct::Control>| {
            let engine = &mut world.resource_mut::<SimulationSession>().0;
            crate::needs::advance(engine, Some(&control.area));
            engine.drain_events();
        });
        let folk = world.resource::<folk::Folk>();
        let engine = &world.resource::<SimulationSession>().0;
        let side = |ours: bool| -> Vec<Vec2> {
            (1..folk.minds_slice().len())
                .filter(|&i| match folk.mind(i) {
                    m if ours => folk.society.serves(m).is_some(),
                    m => folk.society.foe(m),
                })
                .filter_map(|i| spot(engine, i))
                .collect()
        };
        for a in side(true) {
            for b in side(false) {
                least = least.min(a.distance(b));
            }
        }
        if least < FENCES + 0.4 {
            return;
        }
    }
    panic!("nearer than {least} m they never came");
}
