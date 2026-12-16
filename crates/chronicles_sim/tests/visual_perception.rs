use chronicles_core::{
    BeliefEntity, Character, Observation, ObservationChannel, ObservationSource, WorldError,
};
use chronicles_ids::{CharacterId, ObservationId};
use chronicles_sim::{
    SimulationCommand, SimulationEngine, SimulationError, WorldEvent,
    perception::{GroundPoint, PerceptionError, SightBarrier, SightStatus, VisualPolicy, VisualScene},
};
use chronicles_time::GameDate;

fn id(name: &str) -> CharacterId {
    CharacterId::from(name)
}

fn point(x: i32, z: i32) -> GroundPoint {
    GroundPoint { x, z }
}

fn barrier(a: (i32, i32), b: (i32, i32)) -> SightBarrier {
    SightBarrier { start: point(a.0, a.1), end: point(b.0, b.1) }
}

fn fixture() -> (SimulationEngine, VisualScene) {
    let mut engine = SimulationEngine::new(GameDate::new(2026, 1, 1).unwrap(), 42, 4);
    let mut scene = VisualScene::default();
    for (name, position) in [
        ("observer", point(0, 0)),
        ("c", point(6, 0)),
        ("b", point(-3, 4)),
        ("a", point(3, 4)),
    ] {
        engine.execute(SimulationCommand::AddCharacter(Character {
            id: id(name),
            name: name.to_owned(),
            birth_date: GameDate::new(2000, 1, 1).unwrap(),
            home_village: None,
        })).unwrap();
        scene.positions.insert(id(name), position);
    }
    engine.drain_events();
    (engine, scene)
}

fn policy(radius: u32, attention: usize) -> VisualPolicy {
    VisualPolicy { radius, attention }
}

fn scan(scene: &VisualScene, sample: &str) -> SimulationCommand {
    SimulationCommand::ScanVision {
        observer: id("observer"),
        scene: scene.clone(),
        policy: policy(5, 2),
        sample: sample.to_owned(),
    }
}

#[test]
fn preview_is_read_only_and_boundary_ties_use_stable_ids() {
    let (engine, scene) = fixture();
    let world = engine.world();
    let results = scene.inspect(world, &id("observer"), policy(5, 1)).unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].subject, id("a"));
    assert_eq!(results[0].distance_squared, 25);
    assert_eq!(results[0].status, SightStatus::Seen);
    assert_eq!(results[1].subject, id("b"));
    assert_eq!(results[1].status, SightStatus::OutsideAttention);
    assert_eq!(results[2].status, SightStatus::OutsideRange);
    assert!(world.observations.is_empty());
    assert!(world.beliefs.is_empty());
}

#[test]
fn blockers_are_closed_segments_and_do_not_consume_attention() {
    let (engine, mut scene) = fixture();
    scene.barriers.push(barrier((1, 2), (2, 2)));
    let results = scene.inspect(engine.world(), &id("observer"), policy(6, 1)).unwrap();
    assert_eq!(results[0].status, SightStatus::Occluded);
    assert_eq!(results[1].status, SightStatus::Seen);
    assert_eq!(results[2].status, SightStatus::OutsideAttention);
    for (wall, status) in [
        (barrier((2, 0), (2, 3)), SightStatus::Occluded),
        (barrier((4, 0), (2, 0)), SightStatus::Occluded),
        (barrier((7, 0), (9, 0)), SightStatus::Seen),
        (barrier((3, 1), (3, 1)), SightStatus::Seen),
        (barrier((3, 0), (3, 0)), SightStatus::Occluded),
        (barrier((7, -1), (7, 1)), SightStatus::Seen),
        (barrier((0, 1), (6, 1)), SightStatus::Seen),
    ] {
        scene.barriers = vec![wall];
        let results = scene.inspect(engine.world(), &id("observer"), policy(6, 3)).unwrap();
        assert_eq!(results[2].status, status, "{wall:?}");
    }
}

#[test]
fn zero_attention_and_colocated_subjects_are_explicit() {
    let (engine, mut scene) = fixture();
    scene.positions.insert(id("b"), point(0, 0));
    let results = scene.inspect(engine.world(), &id("observer"), policy(0, 1)).unwrap();
    assert_eq!(results[0].subject, id("b"));
    assert_eq!(results[0].status, SightStatus::Seen);
    assert_eq!(results[1].status, SightStatus::OutsideRange);
    let none = scene.inspect(engine.world(), &id("observer"), policy(6, 0)).unwrap();
    assert!(none.iter().all(|entry| entry.status == SightStatus::OutsideAttention));
}

#[test]
fn extreme_coordinates_preserve_exact_range_and_intersection() {
    let (engine, mut scene) = fixture();
    scene.positions.clear();
    scene.positions.insert(id("observer"), point(i32::MIN, i32::MIN));
    scene.positions.insert(id("a"), point(i32::MAX, i32::MIN));
    scene.positions.insert(id("b"), point(i32::MAX, i32::MAX));
    scene.barriers.push(barrier((0, i32::MIN), (0, i32::MAX)));
    let results = scene.inspect(engine.world(), &id("observer"), policy(u32::MAX, 2)).unwrap();
    assert_eq!(results[0].status, SightStatus::Occluded);
    assert_eq!(results[1].status, SightStatus::OutsideRange);
    assert_eq!(results[1].distance_squared, 2 * i128::from(u32::MAX).pow(2));
}

#[test]
fn command_records_only_direct_visual_signals_and_retries_silently() {
    let (mut engine, scene) = fixture();
    engine.execute(scan(&scene, "first")).unwrap();
    engine.execute(scan(&scene, "first")).unwrap();
    let owner = id("observer");
    let records = engine.world().observations_of(&owner).unwrap();
    assert_eq!(records.len(), 2);
    let events = engine.drain_events();
    for ((record, event), subject) in records.iter().zip(&events).zip(["a", "b"]) {
        assert_eq!(record.subject, Some(BeliefEntity::Character(id(subject))));
        assert_eq!(record.observer, owner);
        assert_eq!(record.source, ObservationSource::Direct);
        assert_eq!(record.channel, ObservationChannel::Visual);
        assert_eq!(record.observed_at, engine.date());
        assert_eq!(event, &WorldEvent::ObservationRecorded {
            observer: owner.clone(),
            observation_id: record.id.clone(),
        });
    }
    assert_eq!(events.len(), 2);
    assert!(engine.world().beliefs.is_empty());
    assert!(engine.world().world_events.is_empty());
    assert!(engine.world().event_memories.is_empty());
    assert!(engine.world().observations_of(&id("a")).unwrap().is_empty());
    engine.execute(scan(&scene, "second")).unwrap();
    assert_eq!(engine.drain_events().len(), 2);
}

#[test]
fn a_collision_on_the_second_subject_rejects_the_entire_batch() {
    let (mut engine, scene) = fixture();
    let existing = Observation {
        id: ObservationId::from("visual:5:first:b"),
        observer: id("observer"),
        subject: None,
        description: "Earlier signal".to_owned(),
        channel: ObservationChannel::Auditory,
        source: ObservationSource::Direct,
        observed_at: engine.date(),
    };
    engine.execute(SimulationCommand::RecordObservation(existing.clone())).unwrap();
    engine.drain_events();
    assert_eq!(
        engine.execute(scan(&scene, "first")),
        Err(SimulationError::Perception(PerceptionError::World(
            WorldError::ObservationAlreadyExists(existing.id.clone())
        )))
    );
    assert!(engine.drain_events().is_empty());
    assert_eq!(engine.world().observations_of(&id("observer")).unwrap(), vec![existing]);
}

#[test]
fn missing_entities_and_blank_sample_emit_nothing() {
    let (mut engine, mut scene) = fixture();
    assert_eq!(engine.execute(scan(&scene, "  ")), Err(SimulationError::Perception(PerceptionError::EmptySample)));
    scene.positions.insert(id("unknown"), point(100, 100));
    assert!(engine.execute(scan(&scene, "sample")).is_err());
    scene.positions.remove(&id("observer"));
    assert_eq!(engine.execute(scan(&scene, "sample")), Err(SimulationError::Perception(PerceptionError::MissingPosition)));
    assert!(engine.world().observations.is_empty());
    assert!(engine.drain_events().is_empty());
}

#[test]
fn dead_subjects_are_skipped_and_dead_observers_cannot_scan() {
    let (mut engine, scene) = fixture();
    engine.execute(SimulationCommand::KillCharacter(id("a"))).unwrap();
    let results = scene.inspect(engine.world(), &id("observer"), policy(6, 1)).unwrap();
    assert_eq!(results[0].status, SightStatus::Inactive);
    assert_eq!(results[1].status, SightStatus::Seen);
    engine.execute(SimulationCommand::KillCharacter(id("observer"))).unwrap();
    engine.drain_events();
    assert_eq!(engine.execute(scan(&scene, "test")), Err(SimulationError::Perception(PerceptionError::InactiveObserver)));
    assert!(engine.drain_events().is_empty());
}
