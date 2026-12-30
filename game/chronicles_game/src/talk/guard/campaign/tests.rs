use super::super::tests::town;
use super::*;

/// Half a second at a time, as in the game: the war, the watch, the blades
/// and the walking.
fn goes(world: &mut World, all: &[bevy::ecs::system::SystemId], seconds: f32) {
    for _ in 0..(seconds * 2.) as usize {
        for _ in 0..4 {
            let step = std::time::Duration::from_millis(125);
            world.resource_mut::<Time>().advance_by(step);
            for id in all {
                world.run_system(*id).unwrap();
            }
        }
        world.resource_scope(|world, control: Mut<direct::Control>| {
            let engine = &mut world.resource_mut::<SimulationSession>().0;
            crate::needs::advance(engine, Some(&control.area));
            engine.drain_events();
        });
    }
}

fn phase(world: &World) -> Phase {
    world.resource::<Host>().phase
}

/// Until that phase, or how far it got.
fn until(world: &mut World, all: &[bevy::ecs::system::SystemId], to: Phase, most: f32) {
    let mut t = 0.;
    while phase(world) != to {
        goes(world, all, 1.);
        t += 1.;
        if t >= most {
            let engine = &world.resource::<SimulationSession>().0;
            let host = world.resource::<Host>();
            let folk = world.resource::<folk::Folk>();
            for i in (0..folk.minds_slice().len()).filter(|&i| folk.duty.contains(&i)) {
                let s = engine.world().spatial_state(&direct::actor(i));
                let way = s.and_then(|s| s.destination());
                let area = &world.resource::<direct::Control>().area;
                let from = spot(engine, i).unwrap();
                let there = ground(host.field);
                println!(
                    "{i} at {from:?} goes to {way:?}, open {} {}, way {:?} {:?}",
                    area.open(ground(from)),
                    area.open(there),
                    area.route_far(ground(from), there).map(|w| w.len()),
                    area.route_far(there, ground(from)).map(|w| w.len()),
                );
            }
            panic!(
                "still at {:?} after {t} s, field {}",
                phase(world),
                host.field
            );
        }
    }
}

fn war() -> (World, Vec<bevy::ecs::system::SystemId>) {
    let mut world = town();
    world.init_resource::<Host>();
    let all = vec![
        world.register_system(tend),
        world.register_system(super::super::tend),
    ];
    goes(&mut world, &all, 1.);
    world.resource_mut::<Host>().begins = true;
    (world, all)
}

fn falls(world: &mut World, whom: impl Fn(&folk::Folk, usize) -> bool) {
    world.resource_scope(|world, mut folk: Mut<folk::Folk>| {
        let engine = &mut world.resource_mut::<SimulationSession>().0;
        for i in 1..folk.minds_slice().len() {
            if whom(&folk, i) && identity::alive(engine, &direct::actor(i)) {
                blade::dies(&mut folk, engine, 0, i);
            }
        }
    });
}

#[test]
fn a_war_is_called_fought_and_won_at_the_fort() {
    let (mut world, all) = war();
    until(&mut world, &all, Phase::Calls, 60.);
    let c = |w: &World| w.resource::<folk::Folk>().society.foreign.campaign.clone();
    assert!(c(&world).unwrap().joined.is_none());
    // The player says yes.
    for _ in 0..40 {
        goes(&mut world, &all, 0.5);
        if world.resource::<Cards>().deck.is_some() {
            world.resource_mut::<Cards>().picks(Of::Call, 0);
        }
        if c(&world).unwrap().joined.is_some() {
            break;
        }
    }
    assert_eq!(c(&world).unwrap().joined, Some(true));
    until(&mut world, &all, Phase::Speaks, 60.);
    let levied = c(&world).unwrap().levied.len();
    assert!(levied >= 4, "{levied} were called up");
    until(&mut world, &all, Phase::Marches, 40.);
    until(&mut world, &all, Phase::Field, 120.);
    let host = world.resource::<Host>();
    let (lord, came) = (host.lord.unwrap(), host.came);
    assert!(came[0] >= 5 && came[1] >= 5, "{came:?}");
    assert!(world.resource::<Watch>().front.is_some());
    goes(&mut world, &all, 3.);

    // All but two of them fall, and the rest are called back.
    let foes: Vec<usize> = {
        let folk = world.resource::<folk::Folk>();
        (1..folk.minds_slice().len())
            .filter(|&i| i != lord && folk.society.foe(folk.mind(i)))
            .collect()
    };
    let gone = foes[2..].to_vec();
    falls(&mut world, |_, i| gone.contains(&i));
    until(&mut world, &all, Phase::Ram, 30.);
    let gate = world.resource::<Host>().fort.as_ref().unwrap().gate();
    let shut = !world.resource::<direct::Control>().area.open(ground(gate));
    assert!(shut, "the gate is shut");
    until(&mut world, &all, Phase::Storm, 90.);
    assert!(world.resource::<direct::Control>().area.open(ground(gate)));

    // Their leader is down.
    world.resource_scope(|world, mut folk: Mut<folk::Folk>| {
        let engine = &mut world.resource_mut::<SimulationSession>().0;
        blade::dies(&mut folk, engine, 0, lord);
    });
    until(&mut world, &all, Phase::Spoils, 10.);
    let coins = |w: &World| {
        let e = &w.resource::<SimulationSession>().0;
        e.world().resources.balance(&direct::actor(0)).unwrap_or(0)
    };
    let had = coins(&world);
    until(&mut world, &all, Phase::Rest, 60.);
    assert!(coins(&world) >= had + 80, "a share of the spoils");
    let folk = world.resource::<folk::Folk>();
    assert_eq!(folk.society.foreign.won, 1);
    assert!(folk.society.foreign.campaign.is_none());
    assert!(folk.society.serves(folk.mind(0)).is_none(), "home again");
    assert!(world.resource::<Watch>().front.is_none());
}

#[test]
fn whoever_stays_at_home_is_not_hunted_when_it_is_lost() {
    let (mut world, all) = war();
    until(&mut world, &all, Phase::Speaks, 90.);
    let folk = world.resource::<folk::Folk>();
    let c = folk.society.foreign.campaign.as_ref().unwrap();
    assert_eq!(c.joined, Some(false), "no answer is a no");
    until(&mut world, &all, Phase::Field, 160.);
    goes(&mut world, &all, 3.);
    let king = world.resource::<Host>().king.unwrap();
    falls(&mut world, |_, i| i == king);
    until(&mut world, &all, Phase::Rest, 10.);
    assert!(!world.resource::<Cell>().holds());
    assert_eq!(world.resource::<folk::Folk>().society.foreign.lost, 1);
}

/// The game would stop at its first picture.
#[test]
fn no_system_asks_for_the_same_thing_twice() {
    fn sound<M>(world: &mut World, system: impl IntoSystem<(), (), M>) {
        IntoSystem::into_system(system).initialize(world);
    }
    use crate::talk;
    let mut world = World::new();
    let w = &mut world;
    sound(w, tend);
    sound(w, show);
    sound(w, fort::show);
    sound(w, banner::show);
    sound(w, super::super::tend);
    sound(w, talk::cards::read);
    sound(w, talk::cards::show);
    sound(w, talk::cell::tend);
    sound(w, talk::cell::show);
    sound(w, talk::bandits::tend);
    sound(w, talk::duel::read);
    sound(w, talk::duel::tend);
    sound(w, talk::duel::board::show);
}

#[test]
fn most_towns_have_a_place_to_fight() {
    let mut found = Vec::new();
    for seed in [3_242_890_541_352_348_761, 77, 5, 901, 4_242] {
        let (roster, _, control, village, _) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: chronicles_mind::era::Era::Medieval,
                culture: None,
                resident_count: 16,
                player_name: None,
                player_male: None,
                city: true,
            });
        let town = village.town.clone().unwrap();
        let begun = std::time::Instant::now();
        let fort = Fort::finds(&control, &town, roster.world_seed);
        println!(
            "{seed}: {} in {:?}, gates {:?}",
            fort.is_some(),
            begun.elapsed(),
            town.gates
        );
        found.push(fort.is_some());
    }
    assert!(found.iter().all(|f| *f), "{found:?}");
}
