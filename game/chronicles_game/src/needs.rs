//! Interactive fixtures only. The simulation has no default need decay,
//! recovery rate, walking speed or global knowledge of these sites.

use bevy::prelude::*;
use chronicles_core::{BiologicalNeedKind, GroundPoint, NeedSite, SpatialState, VisitPhase};
use chronicles_ids::CharacterId;
use chronicles_sim::{SimulationCommand, SimulationEngine};

use super::{RESIDENTS, ResidentSelection, SimulationSession, scene_units};
use BiologicalNeedKind::{Food, Sleep, Water};

const fn site(kind: BiologicalNeedKind, x: i32, z: i32) -> NeedSite {
    NeedSite { kind, position: GroundPoint { x, z }, target_level: 100 }
}

// The two groups stay on their own side of the optional sight screen.
// Each resident knows three facilities, not every location in the world.
const WEST: [NeedSite; 3] = [
    site(Food, -32, -12),
    site(Water, -45, 8),
    site(Sleep, -20, 26),
];
const EAST: [NeedSite; 3] = [
    site(Food, 46, -12),
    site(Water, 30, -12),
    site(Sleep, 42, 26),
];

fn set_deficit(engine: &mut SimulationEngine, character: CharacterId, kind: BiologicalNeedKind) {
    let world = engine.world();
    if !world.character_life(&character).is_ok_and(|life| life.is_alive())
        || !world.biological_needs(&character).is_ok_and(|levels| levels.level(kind) > 0)
    {
        return;
    }
    engine.execute(SimulationCommand::SetBiologicalNeedLevel {
        character,
        kind,
        level: 0,
    }).expect("live preview resident with a nonzero need");
}

pub fn start(engine: &mut SimulationEngine) {
    for (resident, kind) in RESIDENTS.iter().zip([Food, Water, Sleep]) {
        set_deficit(engine, CharacterId::from(resident.id), kind);
    }
    plan(engine);
}

pub fn plan(engine: &mut SimulationEngine) {
    for resident in &RESIDENTS {
        let character = CharacterId::from(resident.id);
        let world = engine.world();
        if !world.character_life(&character).is_ok_and(|life| life.is_alive()) {
            continue;
        }
        let Some(state) = world.spatial_state(&character) else { continue };
        if state.need_visit().is_some() {
            continue;
        }
        let sites = if resident.position.x < 10 { WEST } else { EAST };
        if !world.biological_needs(&character).is_ok_and(|levels| {
            sites.iter().any(|site| levels.level(site.kind) < site.target_level)
        }) {
            continue;
        }
        engine.execute(SimulationCommand::SeekNeeds {
            character,
            known_sites: sites.to_vec(),
            units_per_tick: 3,
        }).expect("valid preview sites and resident");
    }
}

pub fn trigger(
    keyboard: Res<ButtonInput<KeyCode>>,
    selection: Res<ResidentSelection>,
    mut session: ResMut<SimulationSession>,
) {
    if session.0.is_paused() {
        return;
    }
    for (key, kind) in [(KeyCode::KeyH, Food), (KeyCode::KeyJ, Water), (KeyCode::KeyK, Sleep)] {
        if keyboard.just_pressed(key) {
            set_deficit(&mut session.0, CharacterId::from(RESIDENTS[selection.0].id), kind);
        }
    }
}

pub fn activity(state: &SpatialState) -> &'static str {
    match state.need_visit() {
        Some(visit) if visit.phase == VisitPhase::Returning => "Returning to route",
        Some(visit) => match visit.site.kind {
            Food => "Seeking food",
            Water => "Seeking water",
            Sleep => "Seeking rest",
        },
        None if state.destination().is_some() => "Following route",
        None => "Idle",
    }
}

pub fn spawn_sites(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wood = materials.add(Color::srgb(0.35, 0.21, 0.12));
    let fruit = materials.add(Color::srgb(0.98, 0.46, 0.08));
    let water = materials.add(Color::srgb(0.12, 0.66, 0.94));
    let textile = materials.add(Color::srgb(0.66, 0.41, 0.87));
    let linen = materials.add(Color::srgb(0.98, 0.92, 0.75));
    for site in WEST.into_iter().chain(EAST) {
        let x = scene_units(site.position.x);
        let z = scene_units(site.position.z) - 0.85;
        let mut part = |shape: Mesh, material: &Handle<StandardMaterial>, dx: f32, y: f32, dz: f32| {
            commands.spawn((
                Mesh3d(meshes.add(shape)),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(x + dx, y, z + dz),
            ));
        };
        match site.kind {
            Food => {
                part(Cuboid::new(1.15, 0.54, 0.72).into(), &wood, 0.0, 0.27, 0.0);
                for dx in [-0.34, 0.0, 0.34] {
                    for dz in [-0.16, 0.16] {
                        part(Sphere::new(0.16).into(), &fruit, dx, 0.69, dz);
                    }
                }
            }
            Water => {
                part(Cylinder::new(0.55, 0.50).into(), &wood, 0.0, 0.25, 0.0);
                part(Cylinder::new(0.47, 0.03).into(), &water, 0.0, 0.51, 0.0);
            }
            Sleep => {
                part(Cuboid::new(1.75, 0.23, 0.85).into(), &wood, 0.0, 0.115, 0.0);
                part(Cuboid::new(1.68, 0.14, 0.80).into(), &textile, 0.0, 0.30, 0.0);
                part(Cuboid::new(0.40, 0.12, 0.63).into(), &linen, -0.58, 0.43, 0.0);
            }
        }
    }
}
