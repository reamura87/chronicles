//! Interactive fixtures only. The simulation has no default need decay,
//! recovery rate, walking speed or global knowledge of these sites.

use bevy::prelude::*;
use chronicles_sim::metabolism::{NeedPolicy, NeedCost};
use chronicles_core::{
    BiologicalNeedKind, GroundPoint, NeedSite, ResourceAction, ResourceKind, ResourceOrder,
    SiteUse, SpatialState, VisitPhase, ProvisionPlan,
};
use chronicles_ids::CharacterId;
use chronicles_sim::{SimulationCommand, SimulationEngine, WorldEvent};

use chronicles_mind::era::Era;
use super::{ResidentSelection, SimulationSession, direct, hamlet, roster, scene_units};
use BiologicalNeedKind::{Food, Sleep, Water};

// Explicit short demo day, not physiological calibration. The patrol
// fixture keeps its original clock and manual deficits.
pub(super) const MARKET_DAY_TICKS: u32 = 120;
const MARKET_COST: NeedPolicy = NeedPolicy {
    elapsed: NeedCost { food: 1, water: 1, sleep: 1 },
    walking_extra: NeedCost { food: 0, water: 1, sleep: 0 },
};

pub(super) const fn threshold(kind: BiologicalNeedKind) -> u8 {
    match kind {
        Food => 40,
        Water => 25,
        Sleep => 15,
    }
}

pub(super) fn advance(engine: &mut SimulationEngine,area:Option<&chronicles_core::WalkArea>) -> bool {
    if crate::terrain::solo() {
        // One unit of hunger per half hour of simulated time.
        let interval = u64::from((engine.ticks_per_day() / 48).max(1));
        let mut cost = NeedPolicy::default();
        if (engine.tick() + 1) % interval == 0 {
            cost.elapsed.food = 1;
        }
        return engine.advance_in(cost, area);
    }
    if super::market::enabled(engine) {
        let interval=u64::from((engine.ticks_per_day()/MARKET_DAY_TICKS).max(1));
        let cost=if (engine.tick()+1)%interval==0 {MARKET_COST} else {NeedPolicy::default()};
        engine.advance_in(cost,area)
    } else {
        engine.advance()
    }
}

/// What somebody cannot put off any longer, if there is anything.
pub(super) fn pressing(engine: &SimulationEngine, index: usize) -> Option<BiologicalNeedKind> {
    let levels = engine.world().biological_needs(&roster::id(index)).ok()?;
    [Water, Food, Sleep].into_iter().find(|kind| levels.level(*kind) <= threshold(*kind) / 4)
}

pub(super) fn status(engine: &SimulationEngine, index: usize) -> String {
    if !super::market::enabled(engine) { return String::new(); }
    let id = roster::id(index);
    let Ok(levels) = engine.world().biological_needs(&id) else { return String::new() };
    let mut due = Vec::new();
    for (kind, label) in [(Food, "food"), (Water, "water"), (Sleep, "rest")] {
        if levels.level(kind) <= threshold(kind) { due.push(label); }
    }
    let message = if due.is_empty() { "comfortable".to_string() } else { due.join(", ") };
    let period=u64::from(engine.ticks_per_day());
    let minutes = (engine.tick()%period) * 1440 / period;
    format!("\nDay clock {:02}:{:02} | Needs: {message}", minutes / 60, minutes % 60)
}

const fn site(kind: BiologicalNeedKind, x: i32, z: i32) -> NeedSite {
    NeedSite { kind, position: GroundPoint { x, z }, target_level: 100 }
}

// The two groups stay on their own side of the optional sight screen.
// Each resident knows three facilities, not every location in the world.
pub(super) const WEST: [NeedSite; 3] = [
    site(Food, -32, -12),
    site(Water, -45, 8),
    site(Sleep, -20, 26),
];
pub(super) const EAST: [NeedSite; 3] = [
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

/// The same, where it may well be refused.
pub(super) fn tries(engine: &mut SimulationEngine, action: ResourceAction) -> bool {
    let Ok(sequence) = engine.world().resources.next_sequence() else { return false };
    engine.execute(SimulationCommand::ResourceOrder(ResourceOrder { sequence, action })).is_ok()
}

pub(super) fn order(engine: &mut SimulationEngine, action: ResourceAction) {
    let sequence = engine.world().resources.next_sequence().expect("preview sequence available");
    engine.execute(SimulationCommand::ResourceOrder(ResourceOrder { sequence, action }))
        .expect("validated preview transaction");
}

fn refill(engine: &mut SimulationEngine) {
    for site in WEST.into_iter().chain(EAST) {
        let Some(kind) = ResourceKind::for_need(site.kind) else { continue };
        if super::market::enabled(engine) && site.position == WEST[0].position {
            continue;
        }
        let current = engine.world().resources.stock(site.position).count(kind);
        if current < 2 {
            order(engine, ResourceAction::Restock {
                position: site.position,
                kind,
                quantity: 2 - current,
            });
        }
    }
}

/// Only take a spare after every arrival in this tick has received service.
pub fn pack_spares(engine: &mut SimulationEngine) {
    for event in engine.drain_events() {
        let WorldEvent::NeedVisitCompleted(outcome) = event else { continue };
        let SiteUse::Used(kind) = outcome.site_use else { continue };
        let position = outcome.site.position;
        let ledger = &engine.world().resources;
        if ledger.carried(&outcome.character).count(kind) == 0 && ledger.stock(position).count(kind) > 0 {
            order(engine, ResourceAction::Collect {
                character: outcome.character,
                position,
                kind,
                quantity: 1,
            });
        }
    }
}

pub fn start(engine: &mut SimulationEngine, market_day: bool) {
    if market_day { super::market::start(engine); }
    refill(engine);
    if !roster::is_procedural() {
        let kinds = if market_day { [Food, Food, Sleep] } else { [Food, Water, Sleep] };
        for (index, kind) in (0..roster::len()).zip(kinds) {
            set_deficit(engine, roster::id(index), kind);
        }
    } else {
        for index in 0..roster::len() {
            let id = roster::id(index);
            if engine.world().biological_needs(&id).is_ok() {
                let _ = engine.execute(SimulationCommand::SetBiologicalNeedLevel {
                    character: id.clone(),
                    kind: Food,
                    level: 70 + (index * 7 % 28) as u8,
                });
                let _ = engine.execute(SimulationCommand::SetBiologicalNeedLevel {
                    character: id.clone(),
                    kind: Water,
                    level: 72 + (index * 11 % 26) as u8,
                });
                let _ = engine.execute(SimulationCommand::SetBiologicalNeedLevel {
                    character: id,
                    kind: Sleep,
                    level: 68 + (index * 13 % 30) as u8,
                });
            }
        }
    }
    plan(engine, 0, false, &Kept::default());
}

/// Steps of the world a tick that residents walk who are well.
pub const PACE: u32 = 3;

/// What keeps residents from the trips their needs call for.
#[derive(Default)]
pub struct Kept {
    /// They are waiting out the weather: they use their bag and their own
    /// bed but make no trip to the well or the stall.
    pub held: Vec<usize>,
    /// They are with somebody, or off their feet, and go nowhere at all.
    pub along: Vec<usize>,
    /// Nobody sells anything now.
    pub shut: bool,
    /// Everybody goes home for the night: a visit to their bed would lead
    /// them back to where they were.
    pub dark: bool,
    /// How fast each of them walks; [`PACE`] for whom it does not say.
    /// A resident with no local pace uses the receiving town's facilities.
    pub local_pace: Vec<Option<u32>>,
}

pub fn plan(engine: &mut SimulationEngine, player: usize, manual: bool, kept: &Kept) {
    let market = super::market::enabled(engine);
    for index in 0..roster::len() {
        if manual && index == player { continue; }
        let Some(pace) = kept.local_pace.get(index).copied().unwrap_or(Some(PACE)) else { continue };
        let resident = roster::entry(index);
        let character = resident.id;
        let world = engine.world();
        if !world.character_life(&character).is_ok_and(|life| life.is_alive()) {
            continue;
        }
        let sites = if roster::is_procedural() {
            let at = world
                .spatial_state(&character)
                .map_or(resident.spawn, |s| s.position());
            let water = if at.distance_squared(WEST[1].position) <= at.distance_squared(EAST[1].position) {
                WEST[1]
            } else {
                EAST[1]
            };
            let rest_pos = if resident.home != (GroundPoint { x: 0, z: 0 }) {
                resident.home
            } else if resident.spawn.x < 10 {
                WEST[2].position
            } else {
                EAST[2].position
            };
            [WEST[0], water, NeedSite { kind: Sleep, position: rest_pos, target_level: 100 }]
        } else if resident.spawn.x < 10 {
            WEST
        } else {
            EAST
        };
        let Ok(levels) = world.biological_needs(&character).cloned() else { continue };
        // The thresholds govern autonomous choices only. The player may
        // still eat at any level below full satisfaction.
        let include_food = !market || (levels.food <= threshold(Food)
            && super::market::include_food(engine, index, player, sites[0], !kept.shut));
        let known: Vec<_> = sites.into_iter().filter(|site| {
            if !market { return true; }
            match site.kind {
                Food => include_food,
                other => levels.level(other) <= threshold(other),
            }
        }).collect();
        if known.is_empty() { continue; }
        let far = kept.dark && engine.world().spatial_state(&character)
            .is_some_and(|s| s.position().distance_squared(resident.home) > 60 * 60);
        match engine.world().plan_provision(&character, &known).expect("valid preview sites") {
            Some(ProvisionPlan::UseBag { kind, target_level }) => {
                order(engine, ResourceAction::Consume { character, kind, target_level });
            }
            Some(ProvisionPlan::Visit(goal)) if !kept.along.contains(&index) && !far
                // They are on their way there.
                && engine.world().spatial_state(&character)
                    .is_none_or(|s| s.route_end() != Some(goal.position))
                && (!kept.held.contains(&index) || goal.kind == Sleep) => {
                engine.execute(SimulationCommand::SeekNeeds {
                    character,
                    known_sites: vec![goal],
                    units_per_tick: pace,
                }).expect("valid preview sites and resident");
            }
            Some(ProvisionPlan::Visit(_)) | None => {}
        }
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
    if keyboard.just_pressed(KeyCode::KeyR) {
        refill(&mut session.0);
    }
    for (key, kind) in [(KeyCode::KeyH, Food), (KeyCode::KeyJ, Water), (KeyCode::KeyK, Sleep)] {
        if keyboard.just_pressed(key) {
            set_deficit(&mut session.0, roster::id(selection.0), kind);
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

pub fn supply_details(engine: &SimulationEngine, index: usize) -> String {
    if index >= roster::len() { return String::new(); }
    let resident = roster::entry(index);
    let id = resident.id;
    let world = engine.world();
    let ledger = &world.resources;
    let bag = ledger.carried(&id);
    let sites = if resident.spawn.x < 10 { WEST } else { EAST };
    let food = visible_stock(engine, sites[0].position, ResourceKind::Food);
    let water = ledger.stock(sites[1].position).water;
    let mut lines = format!(
        "Bag   Food {}   Water {}\nLocal stock   Food {food}   Water {water}",
        bag.food, bag.water,
    );
    if let Ok(levels) = world.biological_needs(&id) {
        if !super::market::enabled(engine) && levels.food < 100 && food == 0 && bag.food == 0 {
            lines.push_str("\nFood unavailable");
        }
        if levels.water <= (if super::market::enabled(engine) { threshold(Water) } else { 99 }) && water == 0 && bag.water == 0 {
            lines.push_str("\nWater unavailable");
        }
    }
    lines
}

#[derive(Component)]
pub struct SupplyDisplay {
    position: GroundPoint,
    kind: ResourceKind,
}

fn visible_stock(engine: &SimulationEngine, position: GroundPoint, kind: ResourceKind) -> u32 {
    let ledger = &engine.world().resources;
    if position == WEST[0].position && kind == ResourceKind::Food
        && let Some(seller) = super::market::vendor_id()
        && let Some(stall) = ledger.stall(&seller)
    {
        return stall.remaining;
    }
    ledger.stock(position).count(kind)
}

pub fn update_supply_display(
    session: Res<SimulationSession>,
    mut displays: Query<(&SupplyDisplay, &mut Visibility)>,
) {
    for (display, mut visibility) in &mut displays {
        let amount = visible_stock(&session.0, display.position, display.kind);
        *visibility = if amount == 0 { Visibility::Hidden } else { Visibility::Visible };
    }
}

#[derive(Component)]
pub(super) struct VillageSiteProp;

#[derive(Resource, Default)]
pub(super) struct SitePropsState {
    key: Option<(bool, u64, Era)>,
}

/// Spawn or rebuild central village fixtures to match the active mode and Era:
/// - Classic `--debug-001` & tests: original clock house, stalls, wells & outdoor beds.
/// - Procedural `Era::Paleolithic`: stone-ringed campfire, drying rack & natural rock springs (no debug stalls/beds).
/// - Procedural `Neolithic..IronAge`: fire pit, timber-thatch food shelter & stone wells.
/// - Procedural `AxialAge..Modern`: market stall & stone wells (no debug clock house/beds).
///
/// Runs O(1) per frame when nothing changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn sync_site_props(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut state: Local<SitePropsState>,
    existing: Query<Entity, With<VillageSiteProp>>,
    roster_res: Option<Res<roster::Roster>>,
    control: Option<Res<direct::Control>>,
) {
    if crate::terrain::solo() { return; }
    let (procedural, seed, era) = roster_res
        .as_deref()
        .map_or((false, crate::profile::SEED, Era::Medieval), |r| {
            (r.procedural, r.world_seed, r.era)
        });
    let key = (procedural, seed, era);
    if state.key == Some(key) {
        return;
    }
    state.key = Some(key);
    for entity in &existing {
        commands.entity(entity).despawn();
    }

    let ground_y = |x: f32, z: f32| -> f32 {
        control.as_deref().map_or(0.0, |c| c.earth.height(x, z))
    };

    if !procedural {
        commands.spawn((
            VillageSiteProp,
            Mesh3d(meshes.add(hamlet::landmark())),
            MeshMaterial3d(materials.add(StandardMaterial {
                perceptual_roughness: 0.84,
                ..default()
            })),
            Transform::from_xyz(0.0, 0.0, -3.0),
        ));
        let wood = materials.add(Color::srgb(0.35, 0.21, 0.12));
        let stone = materials.add(Color::srgb(0.64, 0.58, 0.48));
        let fruit = materials.add(Color::srgb(0.98, 0.46, 0.08));
        let water = materials.add(Color::srgb(0.12, 0.45, 0.55));
        let textile = materials.add(Color::srgb(0.57, 0.22, 0.12));
        let linen = materials.add(Color::srgb(0.98, 0.92, 0.75));
        for site in WEST.into_iter().chain(EAST) {
            let x = scene_units(site.position.x);
            let z = scene_units(site.position.z) - 0.85;
            let mut part = |shape: Mesh, material: &Handle<StandardMaterial>, dx: f32, y: f32, dz: f32| {
                let mut part = commands.spawn((
                    VillageSiteProp,
                    Mesh3d(meshes.add(shape)),
                    MeshMaterial3d(material.clone()),
                    Transform::from_xyz(x + dx, y, z + dz),
                ));
                if material == &fruit || material == &water {
                    part.insert(SupplyDisplay {
                        position: site.position,
                        kind: ResourceKind::for_need(site.kind).expect("consumable display"),
                    });
                }
            };
            match site.kind {
                Food => {
                    part(Cuboid::new(1.15, 0.54, 0.72).into(), &wood, 0.0, 0.27, 0.0);
                    for dx in [-0.52, 0.52] {
                        for dz in [-0.31, 0.31] {
                            part(Cuboid::new(0.076, 1.94, 0.076).into(), &wood, dx, 0.97, dz);
                        }
                    }
                    for i in -4..=4 {
                        let cloth = if i % 2 == 0 { &textile } else { &linen };
                        let dx = i as f32 * 0.155;
                        let h = 2.07 - 0.009 * (i * i) as f32;
                        part(Cuboid::new(0.157, 0.07, 1.03).into(), cloth, dx, h, 0.);
                        part(Cuboid::new(0.155, 0.145, 0.04).into(), cloth, dx, h - 0.07, 0.50);
                    }
                    for y in [0.09, 0.46, 0.57] {
                        part(Cuboid::new(1.19, 0.043, 0.76).into(), &wood, 0., y, 0.);
                    }
                    for dx in [-0.34, 0.0, 0.34] {
                        for dz in [-0.16, 0.16] {
                            part(Sphere::new(0.16).into(), &fruit, dx, 0.69, dz);
                        }
                    }
                }
                Water => {
                    part(Cylinder::new(0.55, 0.50).into(), &wood, 0.0, 0.25, 0.0);
                    for y in [0.065, 0.31, 0.49] {
                        part(Cylinder::new(0.574, 0.086).into(), &stone, 0., y, 0.);
                    }
                    for dx in [-0.51, 0.51] {
                        part(Cuboid::new(0.08, 1.63, 0.08).into(), &wood, dx, 0.815, 0.);
                    }
                    part(Cuboid::new(1.21, 0.10, 0.12).into(), &wood, 0., 1.61, 0.);
                    part(Cuboid::new(0.02, 0.91, 0.02).into(), &linen, 0., 1.11, 0.);
                    part(Cylinder::new(0.47, 0.03).into(), &water, 0.0, 0.54, 0.0);
                }
                Sleep => {
                    part(Cuboid::new(1.75, 0.23, 0.85).into(), &wood, 0.0, 0.115, 0.0);
                    part(Cuboid::new(1.68, 0.14, 0.80).into(), &textile, 0.0, 0.30, 0.0);
                    for dx in [-0.83, 0.83] {
                        for dz in [-0.39, 0.39] {
                            part(Cuboid::new(0.09, 0.57, 0.09).into(), &wood, dx, 0.285, dz);
                        }
                    }
                    for dx in [0.34, 0.42] {
                        part(Cuboid::new(0.037, 0.151, 0.812).into(), &linen, dx, 0.3, 0.);
                    }
                    part(Cuboid::new(0.40, 0.12, 0.63).into(), &linen, -0.58, 0.43, 0.0);
                }
            }
        }
        return;
    }

    // Shared procedural materials.
    let wood = materials.add(Color::srgb(0.32, 0.20, 0.11));
    let char_wood = materials.add(Color::srgb(0.14, 0.09, 0.06));
    let stone = materials.add(Color::srgb(0.47, 0.45, 0.41));
    let mossy_stone = materials.add(Color::srgb(0.36, 0.42, 0.32));
    let hide = materials.add(Color::srgb(0.54, 0.36, 0.20));
    let thatch = materials.add(Color::srgb(0.62, 0.49, 0.26));
    let berry = materials.add(Color::srgb(0.76, 0.22, 0.14));
    let water = materials.add(Color::srgb(0.14, 0.48, 0.56));
    let ember = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.48, 0.12),
        emissive: LinearRgba::new(6.4, 1.75, 0.31, 1.0),
        perceptual_roughness: 0.7,
        ..default()
    });
    let flame = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.72, 0.22),
        emissive: LinearRgba::new(9.5, 4.6, 0.92, 1.0),
        unlit: true,
        ..default()
    });
    let textile = materials.add(Color::srgb(0.57, 0.22, 0.12));
    let linen = materials.add(Color::srgb(0.95, 0.89, 0.72));

    let is_paleo = era == Era::Paleolithic;
    let is_early = crate::cold::early(era);

    // 1. Communal campfire ring for early eras (Paleolithic..IronAge).
    if is_early {
        let (fx, fz) = (0.0_f32, -2.6_f32);
        let fy = ground_y(fx, fz);
        for i in 0..9 {
            let a = (i as f32 / 9.0) * std::f32::consts::TAU;
            let r = 0.58 + 0.06 * ((i * 5) % 3) as f32;
            let sx = fx + a.cos() * r;
            let sz = fz + a.sin() * r;
            let sy = ground_y(sx, sz);
            let h = 0.14 + 0.04 * (i % 3) as f32;
            commands.spawn((
                VillageSiteProp,
                Mesh3d(meshes.add(Sphere::new(0.15))),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(sx, sy + h * 0.4, sz).with_scale(Vec3::new(1.15, 0.75, 1.0)),
            ));
        }
        commands.spawn((
            VillageSiteProp,
            Mesh3d(meshes.add(Cylinder::new(0.38, 0.06))),
            MeshMaterial3d(ember.clone()),
            Transform::from_xyz(fx, fy + 0.03, fz),
        ));
        for i in 0..3 {
            let a = i as f32 * 1.05 + 0.25;
            commands.spawn((
                VillageSiteProp,
                Mesh3d(meshes.add(Cylinder::new(0.055, 0.72))),
                MeshMaterial3d(char_wood.clone()),
                Transform::from_xyz(fx, fy + 0.10, fz)
                    .with_rotation(Quat::from_rotation_y(a) * Quat::from_rotation_z(1.28)),
            ));
        }
        commands.spawn((
            VillageSiteProp,
            Mesh3d(meshes.add(Cone::new(0.16, 0.46))),
            MeshMaterial3d(flame),
            Transform::from_xyz(fx, fy + 0.28, fz),
        ));
        commands.spawn((
            VillageSiteProp,
            PointLight {
                color: Color::srgb(1.0, 0.64, 0.28),
                intensity: 14_000.0,
                range: 14.0,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_xyz(fx, fy + 0.9, fz),
        ));
    }

    // 2. Food site (`WEST[0]`): drying rack (Paleo), thatch shelter (Neo..Iron), or stall (Axial..Modern).
    let food_site = WEST[0];
    let (wx, wz) = (scene_units(food_site.position.x), scene_units(food_site.position.z) - 0.85);
    let wy = ground_y(wx, wz);
    let mut spawn_food = |shape: Mesh, mat: &Handle<StandardMaterial>, dx: f32, dy: f32, dz: f32, rot: Quat| {
        let mut e = commands.spawn((
            VillageSiteProp,
            Mesh3d(meshes.add(shape)),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(wx + dx, wy + dy, wz + dz).with_rotation(rot),
        ));
        if mat == &berry {
            e.insert(SupplyDisplay {
                position: food_site.position,
                kind: ResourceKind::Food,
            });
        }
    };
    if is_paleo {
        // Flat stone forage slab + A-frame hide drying rack.
        spawn_food(Cylinder::new(0.55, 0.20).into(), &stone, 0.0, 0.10, 0.0, Quat::IDENTITY);
        for side in [-0.52_f32, 0.52] {
            for tilt in [-0.22_f32, 0.22] {
                spawn_food(
                    Cylinder::new(0.036, 1.38).into(),
                    &wood,
                    side,
                    0.66,
                    tilt * 0.55,
                    Quat::from_rotation_x(tilt),
                );
            }
        }
        spawn_food(
            Cylinder::new(0.034, 1.30).into(),
            &wood,
            0.0,
            1.28,
            0.0,
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        );
        // Hanging cured pelt strips.
        for dx in [-0.28_f32, 0.0, 0.28] {
            spawn_food(
                Cuboid::new(0.22, 0.56, 0.03).into(),
                &hide,
                dx,
                0.96,
                0.0,
                Quat::from_rotation_z(dx * 0.12),
            );
        }
        // Foraged berries & roots on the stone slab.
        for (dx, dz) in [(-0.22, -0.10), (0.0, 0.08), (0.20, -0.06), (-0.08, -0.22)] {
            spawn_food(Sphere::new(0.095).into(), &berry, dx, 0.25, dz, Quat::IDENTITY);
        }
    } else if is_early {
        spawn_food(Cuboid::new(1.10, 0.42, 0.68).into(), &wood, 0.0, 0.21, 0.0, Quat::IDENTITY);
        for dx in [-0.50, 0.50] {
            for dz in [-0.30, 0.30] {
                spawn_food(Cylinder::new(0.04, 1.80).into(), &wood, dx, 0.90, dz, Quat::IDENTITY);
            }
        }
        spawn_food(Cuboid::new(1.45, 0.14, 1.05).into(), &thatch, 0.0, 1.84, 0.0, Quat::IDENTITY);
        for dx in [-0.30, 0.0, 0.30] {
            spawn_food(Sphere::new(0.12).into(), &berry, dx, 0.50, 0.0, Quat::IDENTITY);
        }
    } else {
        spawn_food(Cuboid::new(1.15, 0.54, 0.72).into(), &wood, 0.0, 0.27, 0.0, Quat::IDENTITY);
        for dx in [-0.52, 0.52] {
            for dz in [-0.31, 0.31] {
                spawn_food(Cuboid::new(0.076, 1.94, 0.076).into(), &wood, dx, 0.97, dz, Quat::IDENTITY);
            }
        }
        for i in -4..=4 {
            let cloth = if i % 2 == 0 { &textile } else { &linen };
            let dx = i as f32 * 0.155;
            let h = 2.07 - 0.009 * (i * i) as f32;
            spawn_food(Cuboid::new(0.157, 0.07, 1.03).into(), cloth, dx, h, 0., Quat::IDENTITY);
        }
        for dx in [-0.34, 0.0, 0.34] {
            spawn_food(Sphere::new(0.14).into(), &berry, dx, 0.65, 0.0, Quat::IDENTITY);
        }
    }

    // 3. Water sites (`WEST[1]`, `EAST[1]`): natural rock spring basins for Paleolithic, stone wells later.
    for site in [WEST[1], EAST[1]] {
        let sx = scene_units(site.position.x);
        let sz = scene_units(site.position.z) - 0.85;
        let sy = ground_y(sx, sz);
        if is_paleo {
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                let r = 0.54 + 0.05 * (i % 2) as f32;
                let bx = sx + a.cos() * r;
                let bz = sz + a.sin() * r;
                commands.spawn((
                    VillageSiteProp,
                    Mesh3d(meshes.add(Sphere::new(0.20))),
                    MeshMaterial3d(mossy_stone.clone()),
                    Transform::from_xyz(bx, sy + 0.08, bz).with_scale(Vec3::new(1.2, 0.55, 1.0)),
                ));
            }
            commands.spawn((
                VillageSiteProp,
                SupplyDisplay {
                    position: site.position,
                    kind: ResourceKind::Water,
                },
                Mesh3d(meshes.add(Cylinder::new(0.48, 0.06))),
                MeshMaterial3d(water.clone()),
                Transform::from_xyz(sx, sy + 0.05, sz),
            ));
        } else {
            commands.spawn((
                VillageSiteProp,
                Mesh3d(meshes.add(Cylinder::new(0.55, 0.48))),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(sx, sy + 0.24, sz),
            ));
            commands.spawn((
                VillageSiteProp,
                SupplyDisplay {
                    position: site.position,
                    kind: ResourceKind::Water,
                },
                Mesh3d(meshes.add(Cylinder::new(0.46, 0.04))),
                MeshMaterial3d(water.clone()),
                Transform::from_xyz(sx, sy + 0.49, sz),
            ));
        }
    }
}
