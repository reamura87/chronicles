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

use super::{RESIDENTS, ResidentSelection, SimulationSession, scene_units};
use BiologicalNeedKind::{Food, Sleep, Water};

// Explicit short demo day, not physiological calibration. The patrol
// fixture keeps its original clock and manual deficits.
pub(super) const MARKET_DAY_TICKS: u32 = 120;
const MARKET_COST: NeedPolicy = NeedPolicy {
    elapsed: NeedCost { food: 1, water: 1, sleep: 1 },
    walking_extra: NeedCost { food: 0, water: 1, sleep: 0 },
};

const fn threshold(kind: BiologicalNeedKind) -> u8 {
    match kind {
        Food => 40,
        Water => 25,
        Sleep => 15,
    }
}

pub(super) fn advance(engine: &mut SimulationEngine,area:Option<&chronicles_core::WalkArea>) -> bool {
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
    let levels = engine.world().biological_needs(&CharacterId::from(RESIDENTS[index].id)).ok()?;
    [Water, Food, Sleep].into_iter().find(|kind| levels.level(*kind) <= threshold(*kind) / 4)
}

pub(super) fn status(engine: &SimulationEngine, index: usize) -> String {
    if !super::market::enabled(engine) { return String::new(); }
    let id = CharacterId::from(RESIDENTS[index].id);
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
    for (resident, kind) in RESIDENTS.iter().zip(if market_day { [Food, Food, Sleep] } else { [Food, Water, Sleep] }) {
        set_deficit(engine, CharacterId::from(resident.id), kind);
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
    /// How fast each of them walks; [`PACE`] for whom it does not say.
    pub pace: Vec<u32>,
}

pub fn plan(engine: &mut SimulationEngine, player: usize, manual: bool, kept: &Kept) {
    let market = super::market::enabled(engine);
    for (index, resident) in RESIDENTS.iter().enumerate() {
        if manual && index == player { continue; }
        let character = CharacterId::from(resident.id);
        let world = engine.world();
        if !world.character_life(&character).is_ok_and(|life| life.is_alive()) {
            continue;
        }
        let sites = if resident.position.x < 10 { WEST } else { EAST };
        let Ok(levels) = world.biological_needs(&character).cloned() else { continue };
        // The thresholds govern autonomous choices only. The player may
        // still eat at any level below full satisfaction.
        let include_food = !market || (levels.food <= threshold(Food)
            && super::market::include_food(engine, index, player, sites[0]));
        let known: Vec<_> = sites.into_iter().filter(|site| {
            if !market { return true; }
            match site.kind {
                Food => include_food,
                other => levels.level(other) <= threshold(other),
            }
        }).collect();
        if known.is_empty() { continue; }
        match engine.world().plan_provision(&character, &known).expect("valid preview sites") {
            Some(ProvisionPlan::UseBag { kind, target_level }) => {
                order(engine, ResourceAction::Consume { character, kind, target_level });
            }
            Some(ProvisionPlan::Visit(goal)) if !kept.along.contains(&index)
                && (!kept.held.contains(&index) || goal.kind == Sleep) => {
                engine.execute(SimulationCommand::SeekNeeds {
                    character,
                    known_sites: vec![goal],
                    units_per_tick: kept.pace.get(index).copied().unwrap_or(PACE),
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

pub fn supply_details(engine: &SimulationEngine, index: usize) -> String {
    let Some(resident) = RESIDENTS.get(index) else { return String::new() };
    let id = CharacterId::from(resident.id);
    let world = engine.world();
    let ledger = &world.resources;
    let bag = ledger.carried(&id);
    let sites = if resident.position.x < 10 { WEST } else { EAST };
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
        && let Some(stall) = ledger.stall(&CharacterId::from(RESIDENTS[2].id))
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

pub fn spawn_sites(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wood = materials.add(Color::srgb(0.35, 0.21, 0.12));
    let stone = materials.add(Color::srgb(0.64,0.58,0.48));
    let fruit = materials.add(Color::srgb(0.98, 0.46, 0.08));
    let water = materials.add(Color::srgb(0.12, 0.45, 0.55));
    let textile = materials.add(Color::srgb(0.57, 0.22, 0.12));
    let linen = materials.add(Color::srgb(0.98, 0.92, 0.75));
    for site in WEST.into_iter().chain(EAST) {
        let x = scene_units(site.position.x);
        let z = scene_units(site.position.z) - 0.85;
        let mut part = |shape: Mesh, material: &Handle<StandardMaterial>, dx: f32, y: f32, dz: f32| {
            let mut part = commands.spawn((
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
                for dx in [-0.52,0.52] {
                    for dz in [-0.31,0.31] {
                        part(Cuboid::new(0.076,1.94,0.076).into(),&wood,dx,0.97,dz);
                    }
                }
                for i in -4..=4 {
                    let cloth=if i%2==0 {&textile} else {&linen};
                    let dx=i as f32*0.155;
                    let h=2.07-0.009*(i*i) as f32;
                    part(Cuboid::new(0.157,0.07,1.03).into(),cloth,dx,h,0.);
                    part(Cuboid::new(0.155,0.145,0.04).into(),cloth,dx,h-0.07,0.50);
                }
                for y in [0.09,0.46,0.57] {
                    part(Cuboid::new(1.19,0.043,0.76).into(),&wood,0.,y,0.);
                }
                for dx in [-0.34, 0.0, 0.34] {
                    for dz in [-0.16, 0.16] {
                        part(Sphere::new(0.16).into(), &fruit, dx, 0.69, dz);
                    }
                }
            }
            Water => {
                part(Cylinder::new(0.55, 0.50).into(), &wood, 0.0, 0.25, 0.0);
                for y in [0.065,0.31,0.49] {
                    part(Cylinder::new(0.574,0.086).into(),&stone,0.,y,0.);
                }
                for dx in [-0.51,0.51] {
                    part(Cuboid::new(0.08,1.63,0.08).into(),&wood,dx,0.815,0.);
                }
                part(Cuboid::new(1.21,0.10,0.12).into(),&wood,0.,1.61,0.);
                part(Cuboid::new(0.02,0.91,0.02).into(),&linen,0.,1.11,0.);
                part(Cylinder::new(0.47, 0.03).into(), &water, 0.0, 0.54, 0.0);
            }
            Sleep => {
                part(Cuboid::new(1.75, 0.23, 0.85).into(), &wood, 0.0, 0.115, 0.0);
                part(Cuboid::new(1.68, 0.14, 0.80).into(), &textile, 0.0, 0.30, 0.0);
                for dx in [-0.83,0.83] {
                    for dz in [-0.39,0.39] {
                        part(Cuboid::new(0.09,0.57,0.09).into(),&wood,dx,0.285,dz);
                    }
                }
                for dx in [0.34,0.42] {
                    part(Cuboid::new(0.037,0.151,0.812).into(),&linen,dx,0.3,0.);
                }
                part(Cuboid::new(0.40, 0.12, 0.63).into(), &linen, -0.58, 0.43, 0.0);
            }
        }
    }
}
