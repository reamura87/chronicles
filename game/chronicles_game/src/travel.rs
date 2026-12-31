//! Player intentions in the market preview. Movement, purchases and service
//! are committed by simulation commands, never by editing a render transform.
use super::*;
use chronicles_core::{BiologicalNeedKind, NeedSite, ResourceAction, ResourceKind, ResourceOrder};
use chronicles_sim::food::{KnownOffer, MealAction};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Trip {
    #[default]
    Auto,
    Hold,
    Walk(GroundPoint),
    Market { price: u64 },
    Facility { site: NeedSite, serving: bool },
}

fn actor(index: usize) -> CharacterId {
    roster::id(index)
}

fn inside(p: GroundPoint) -> bool {
    (-120..=120).contains(&p.x) && (-120..=120).contains(&p.z)
}

impl Trip {
    fn destination(self) -> Option<GroundPoint> {
        match self {
            Self::Auto | Self::Hold => None,
            Self::Walk(point) => Some(point),
            Self::Market { .. } => Some(needs::WEST[0].position),
            Self::Facility { site, .. } => Some(site.position),
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Hold => "Stopped",
            Self::Walk(_) => "Walking",
            Self::Market { .. } => "To market",
            Self::Facility { site, .. } if site.kind == BiologicalNeedKind::Water => "To water",
            Self::Facility { .. } => "To bed",
        }
    }

    pub(super) fn valid_in(
        self,
        engine: &SimulationEngine,
        index: usize,
        market_enabled: bool,
        id: &CharacterId,
    ) -> bool {
        if self == Self::Auto { return true; }
        if !market_enabled { return false; }
        let Some(state) = engine.world().spatial_state(id) else { return false };
        match self {
            Self::Market { price } if price == 0 || index == 2 => return false,
            Self::Facility { site, serving } => {
                if ![needs::WEST[1], needs::WEST[2], needs::EAST[1], needs::EAST[2]].contains(&site) {
                    return false;
                }
                if serving {
                    return state.position() == site.position
                        && state.need_visit().is_some_and(|v| v.site == site && v.origin == site.position);
                }
            }
            _ => {}
        }
        if state.need_visit().is_some() { return false; }
        match self.destination() {
            Some(target) => inside(target) && (state.route_end() == Some(target)
                || (state.destination().is_none() && state.position() == target)),
            None => state.destination().is_none(),
        }
    }
}

fn set_route(engine: &mut SimulationEngine, index: usize, points: Vec<GroundPoint>, repeat: bool)
    -> Result<(), String>
{
    let route = (!points.is_empty()).then_some(WalkingRoute {
        waypoints: points, units_per_tick: 3, repeat,
    });
    engine.execute(SimulationCommand::SetWalkingRoute { character: actor(index), route })
        .map_err(|err| err.to_string())
}

fn position(engine: &SimulationEngine, index: usize) -> Result<GroundPoint, String> {
    engine.world().spatial_state(&actor(index)).map(|s| s.position()).ok_or_else(|| "Not placed".into())
}

fn start(engine: &mut SimulationEngine, player: &mut market::Player, trip: Trip) -> Result<(), String> {
    let from = position(engine, player.index)?;
    let mut points = Vec::new();
    if let Some(to) = trip.destination() {
        if !inside(to) { return Err("Outside the settlement".into()); }
        if from.x != to.x && from.z != to.z {
            points.push(GroundPoint { x: to.x, z: from.z });
        }
        if from != to { points.push(to); }
    }
    set_route(engine, player.index, points, false)?;
    player.trip = trip;
    Ok(())
}

/// The three demo patrols each lie on a horizontal street. Rejoin the
/// street from the current position, then cycle without a diagonal jump.
pub(super) fn release(engine: &mut SimulationEngine, player: &mut market::Player) -> Result<(), String> {
    if player.trip == Trip::Auto { return Ok(()); }
    let from = position(engine, player.index)?;
    let mut points = roster::entry(player.index).waypoints;
    if points.is_empty() {
        player.trip = Trip::Auto;
        return Ok(());
    }
    let join = GroundPoint { x: from.x, z: points[0].z };
    if from != join {
        if let Some(i) = points.iter().position(|p| *p == join) {
            points.rotate_left(i);
        } else {
            points.insert(0, join);
        }
    } else if points[0] == from {
        points.rotate_left(1);
    }
    set_route(engine, player.index, points, true)?;
    player.trip = Trip::Auto;
    Ok(())
}

fn nearest(engine: &SimulationEngine, index: usize, slot: usize) -> Result<NeedSite, String> {
    let at = position(engine, index)?;
    [needs::WEST[slot], needs::EAST[slot]].into_iter()
        .filter(|site| engine.world().resources.available(site))
        .min_by_key(|s| u64::from(s.position.x.abs_diff(at.x)) + u64::from(s.position.z.abs_diff(at.z)))
        .ok_or_else(|| "No water left".into())
}

fn issue(engine: &mut SimulationEngine, player: &mut market::Player, key: KeyCode)
    -> Result<&'static str, String>
{
    let (trip, note) = match key {
        KeyCode::KeyX => (Trip::Hold, "Stopped here"),
        KeyCode::KeyL => {
            release(engine, player)?;
            return Ok("Automatic movement");
        }
        KeyCode::KeyG => {
            if player.index == 2 { return Err("This is your stall".into()); }
            let stall = engine.world().resources.stall(&actor(2))
                .filter(|s| s.remaining > 0).ok_or("Sold out")?;
            (Trip::Market { price: stall.price }, "Walking to market")
        }
        KeyCode::KeyU => {
            let sequence = engine.world().resources.next_sequence().map_err(|e| e.to_string())?;
            let action = ResourceAction::Consume {
                character: actor(player.index), kind: ResourceKind::Water, target_level: 100,
            };
            engine.execute(SimulationCommand::ResourceOrder(ResourceOrder { sequence, action }))
                .map_err(|e| e.to_string())?;
            return Ok("Drank from bag");
        }
        KeyCode::KeyI | KeyCode::KeyO => {
            let water = key == KeyCode::KeyI;
            let site = nearest(engine, player.index, if water { 1 } else { 2 })?;
            (Trip::Facility { site, serving: false }, if water { "Walking to water" } else { "Walking to bed" })
        }
        _ => return Err("Unknown destination".into()),
    };
    start(engine, player, trip)?;
    Ok(note)
}

pub(super) fn keys(
    keyboard: &ButtonInput<KeyCode>, engine: &mut SimulationEngine,
    player: &mut market::Player, selected: usize,
) -> bool {
    let Some(key) = [KeyCode::KeyX, KeyCode::KeyL, KeyCode::KeyG, KeyCode::KeyI, KeyCode::KeyO, KeyCode::KeyU]
        .into_iter().find(|key| keyboard.just_pressed(*key)) else { return false };
    player.feedback = if selected != player.index {
        "Press P to control this resident".into()
    } else if engine.is_paused() {
        "Resume before moving".into()
    } else {
        issue(engine, player, key).map(String::from).unwrap_or_else(|e| e)
    };
    true
}

/// Run once per committed tick, after the engine has resolved visits.
/// Clear the intent before payment so failures and fast-forward never retry.
pub(super) fn arrive(engine: &mut SimulationEngine, player: &mut market::Player) {
    let trip = player.trip;
    let Some(target) = trip.destination() else { return };
    let id = actor(player.index);
    let world = engine.world();
    if !world.character_life(&id).is_ok_and(|life| life.is_alive()) {
        player.trip = Trip::Hold;
        player.feedback = "Trip interrupted".into();
        return;
    }
    if position(engine, player.index) != Ok(target) { return; }
    player.trip = Trip::Hold;
    player.feedback = match trip {
        Trip::Market { price } => {
            let seller = actor(2);
            let quote = KnownOffer { seller: &seller, price };
            match engine.submit_meal(&id, MealAction::Buy(quote)) {
                Ok(()) => "Market purchase complete".into(),
                Err(err) => err.to_string(),
            }
        }
        Trip::Facility { site, serving } => {
            let full = world.biological_needs(&id).is_ok_and(|n| n.level(site.kind) == site.target_level);
            if serving || full {
                match (full, site.kind) {
                    (false, _) => "Service unavailable",
                    (true, BiologicalNeedKind::Water) => "Water restored",
                    _ => "Rested",
                }.into()
            } else if !world.resources.available(&site) {
                "Empty on arrival".into()
            } else {
                // Same-position visit: no automatic return leg. The engine
                // arbitrates simultaneous arrivals and consumes stock once.
                match engine.execute(SimulationCommand::SeekNeeds {
                    character: id, known_sites: vec![site], units_per_tick: 3,
                }) {
                    Ok(()) => {
                        player.trip = Trip::Facility { site, serving: true };
                        "At facility".into()
                    }
                    Err(err) => err.to_string(),
                }
            }
        }
        _ => "Destination reached".into(),
    };
}

pub(super) fn point(
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), water_view::mirror::MainCamera>,
    selection: Res<ResidentSelection>,
    mut player: ResMut<market::Player>,
    mut session: ResMut<SimulationSession>,
) {
    if !mouse.is_some_and(|m| m.just_pressed(MouseButton::Right)) || !market::enabled(&session.0) {
        return;
    }
    if player.index != selection.0 || session.0.is_paused() {
        player.feedback = "Select player and resume first".into();
        return;
    }
    let Some(cursor) = windows.single().ok().and_then(Window::cursor_position) else { return };
    let Ok((camera, transform)) = cameras.single() else { return };
    let Ok(ray) = camera.viewport_to_world(transform, cursor) else { return };
    if ray.direction.y >= -0.0001 { return; }
    let hit = ray.get_point(-ray.origin.y / ray.direction.y);
    let target = GroundPoint { x: (hit.x * 10.0).round() as i32, z: (hit.z * 10.0).round() as i32 };
    player.feedback = match start(&mut session.0, &mut player, Trip::Walk(target)) {
        Ok(()) => format!("Walking to {}, {}", target.x, target.z),
        Err(err) => err,
    };
}

#[derive(Component)]
pub(super) struct Destination;

pub(super) fn marker(
    player: Res<market::Player>,
    mut markers: Query<(&mut Transform, &mut Visibility), With<Destination>>,
) {
    for (mut transform, mut visibility) in &mut markers {
        if let Some(point) = player.trip.destination() {
            transform.translation = Vec3::new(scene_units(point.x), 0.035, scene_units(point.z));
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}
