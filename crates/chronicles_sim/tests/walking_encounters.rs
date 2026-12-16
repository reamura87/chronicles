use chronicles_core::{Character, GroundPoint, WalkingRoute};
use chronicles_ids::CharacterId;
use chronicles_sim::{
    SimulationCommand, SimulationEngine, WorldEvent,
    perception::{SightBarrier, VisualPolicy},
};
use chronicles_time::GameDate;

fn point(x: i32) -> GroundPoint {
    GroundPoint { x, z: 0 }
}

fn pair() -> SimulationEngine {
    let mut engine = SimulationEngine::new(GameDate::new(2026, 1, 1).unwrap(), 7, 2);
    for (name, x) in [("b", 8), ("a", 0)] {
        let character = CharacterId::from(name);
        engine.execute(SimulationCommand::AddCharacter(Character {
            id: character.clone(),
            name: name.to_owned(),
            birth_date: GameDate::new(2000, 1, 1).unwrap(),
            home_village: None,
        })).unwrap();
        let place = SimulationCommand::PlaceCharacter { character, position: point(x) };
        engine.execute(place.clone()).unwrap();
        engine.execute(place).unwrap();
    }
    let placed = engine.drain_events().into_iter()
        .filter(|event| matches!(event, WorldEvent::CharacterPlaced { .. })).count();
    assert_eq!(placed, 2);
    engine
}

fn walk(name: &str, end: i32, speed: u32) -> SimulationCommand {
    SimulationCommand::SetWalkingRoute {
        character: CharacterId::from(name),
        route: Some(WalkingRoute {
            waypoints: vec![point(end)],
            units_per_tick: speed,
            repeat: false,
        }),
    }
}

fn scan(radius: u32) -> SimulationCommand {
    SimulationCommand::SampleEncounters {
        policy: VisualPolicy { radius, attention: 1 },
        barriers: vec![],
    }
}

#[test]
fn pause_and_resume_move_in_id_order_before_observing() {
    let mut engine = pair();
    engine.execute(walk("b", 5, 2)).unwrap();
    engine.execute(walk("a", 3, 2)).unwrap();
    engine.execute(walk("a", 3, 2)).unwrap();
    engine.execute(SimulationCommand::Pause).unwrap();
    assert_eq!(engine.drain_events().len(), 3);
    assert!(!engine.advance());
    assert_eq!(engine.tick(), 0);
    assert!(engine.drain_events().is_empty());
    engine.execute(SimulationCommand::Resume).unwrap();
    engine.drain_events();
    assert!(engine.advance());
    engine.execute(scan(4)).unwrap();
    let events = engine.drain_events();
    assert!(matches!(events[0], WorldEvent::TickAdvanced { tick: 1 }));
    for (offset, name, x) in [(1, "a", 2), (2, "b", 6)] {
        let WorldEvent::CharacterStepped { character, step } = &events[offset] else {
            panic!("missing ordered step");
        };
        assert_eq!(character, &CharacterId::from(name));
        assert_eq!(step.to, point(x));
        assert!(!step.finished);
    }
    assert_eq!(events.len(), 5);
    assert!(events[3..].iter().all(|e| matches!(e, WorldEvent::ObservationRecorded { .. })));
}

#[test]
fn continuous_sight_across_days_is_one_record_and_reentry_is_new() {
    let mut engine = pair();
    engine.execute(scan(4)).unwrap();
    assert!(engine.world().observations.is_empty());
    engine.execute(walk("b", 4, 4)).unwrap();
    for _ in 0..6 {
        engine.advance();
        engine.execute(scan(4)).unwrap();
    }
    let a = CharacterId::from("a");
    let b = CharacterId::from("b");
    for id in [&a, &b] {
        assert_eq!(engine.world().observations_of(id).unwrap().len(), 1);
    }
    engine.execute(walk("b", 8, 4)).unwrap();
    engine.advance();
    engine.execute(scan(4)).unwrap();
    engine.execute(walk("b", 4, 4)).unwrap();
    engine.advance();
    engine.execute(scan(4)).unwrap();
    engine.execute(scan(4)).unwrap();
    for id in [&a, &b] {
        let seen = engine.world().observations_of(id).unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen.iter().any(|item| item.observed_at == engine.date()));
        assert_ne!(seen[0].id, seen[1].id);
    }
    assert!(engine.world().beliefs.is_empty());
}

#[test]
fn occlusion_breaks_contact_and_dead_residents_are_excluded() {
    let mut engine = pair();
    engine.execute(scan(8)).unwrap();
    engine.advance();
    engine.execute(SimulationCommand::SampleEncounters {
        policy: VisualPolicy { radius: 8, attention: 1 },
        barriers: vec![SightBarrier {
            start: GroundPoint { x: 4, z: -1 },
            end: GroundPoint { x: 4, z: 1 },
        }],
    }).unwrap();
    engine.advance();
    engine.execute(scan(8)).unwrap();
    let a = CharacterId::from("a");
    assert_eq!(engine.world().observations_of(&a).unwrap().len(), 2);
    engine.execute(SimulationCommand::KillCharacter(CharacterId::from("b"))).unwrap();
    engine.drain_events();
    engine.execute(scan(8)).unwrap();
    assert!(engine.drain_events().is_empty());
}

#[test]
fn invalid_route_is_atomic_and_does_not_cancel_current_motion() {
    let mut engine = pair();
    engine.execute(walk("b", 2, 3)).unwrap();
    engine.drain_events();
    assert!(engine.execute(walk("b", 0, 0)).is_err());
    assert!(engine.drain_events().is_empty());
    engine.advance();
    assert_eq!(engine.world().spatial_state(&CharacterId::from("b")).unwrap().position(), point(5));
}
