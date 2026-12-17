//! One keyboard-controlled resident in the settlement. Input is sampled each
//! frame. Only the simulation can commit a position or a transaction.
use super::*;
use chronicles_core::{
    BiologicalNeedKind, NeedSite, ResourceAction, ResourceOrder, WalkArea, WalkRect,
};
use chronicles_sim::food::{KnownOffer, MealAction};

pub(super) const STEPS_PER_SECOND: f64 = 20.0;

#[derive(Resource)]
pub(super) struct Control {
    pub area: WalkArea,
    pub direction: GroundPoint,
    pub fraction: f64,
}

fn rect(x: i32, z: i32, dx: i32, dz: i32) -> WalkRect {
    WalkRect {
        min: GroundPoint { x: x - dx, z: z - dz },
        max: GroundPoint { x: x + dx, z: z + dz },
    }
}

impl Default for Control {
    fn default() -> Self {
        // In tenths of a scene unit. Include capsule clearance. Props sit
        // 0.85 scene units behind each interaction point in spawn_sites.
        let mut obstacles = vec![rect(0, -30, 9, 9)];
        for site in needs::WEST.into_iter().chain(needs::EAST) {
            let (width, depth) = match site.kind {
                BiologicalNeedKind::Food => (9, 7),
                BiologicalNeedKind::Water => (8, 8),
                BiologicalNeedKind::Sleep => (12, 7),
            };
            let p = site.position;
            obstacles.push(rect(p.x, p.z - 9, width, depth));
        }
        Self {
            area: WalkArea { bounds: rect(0, 0, 116, 116), obstacles },
            direction: GroundPoint { x: 0, z: 0 },
            fraction: 0.0,
        }
    }
}

pub(super) fn actor() -> CharacterId {
    CharacterId::from(RESIDENTS[0].id)
}

pub(super) fn initialize(engine: &mut SimulationEngine) -> market::Player {
    engine.execute(SimulationCommand::SetWalkingRoute { character: actor(), route: None })
        .expect("the starting player is alive and placed");
    market::Player { index: 0, trip: travel::Trip::Hold, feedback: String::new() }
}

fn nearby(engine: &SimulationEngine) -> Option<NeedSite> {
    let at = engine.world().spatial_state(&actor())?.position();
    needs::WEST.into_iter().chain(needs::EAST)
        .filter(|site| site.kind != BiologicalNeedKind::Food || *site == needs::WEST[0])
        .filter(|site| at.distance_squared(site.position) <= 36)
        .min_by_key(|site| at.distance_squared(site.position))
}

fn act(engine: &mut SimulationEngine, eat: bool) -> Result<&'static str, String> {
    let id = actor();
    if eat {
        engine.submit_meal(&id, MealAction::Eat { target_level: 100 }).map_err(|e| e.to_string())?;
        return Ok("Ate one portion");
    }
    let site = nearby(engine).ok_or("Move closer to interact")?;
    match site.kind {
        BiologicalNeedKind::Food => {
            let seller = CharacterId::from(RESIDENTS[2].id);
            let stall = engine.world().resources.stall(&seller).ok_or("No seller")?;
            let offer = KnownOffer { seller: &seller, price: stall.price };
            engine.submit_meal(&id, MealAction::Buy(offer)).map_err(|e| e.to_string())?;
            Ok("Bought one portion")
        }
        kind => {
            let sequence = engine.world().resources.next_sequence().map_err(|e| e.to_string())?;
            let action = ResourceAction::UseSite { character: id, site };
            engine.execute(SimulationCommand::ResourceOrder(ResourceOrder { sequence, action }))
                .map_err(|e| e.to_string())?;
            Ok(if kind == BiologicalNeedKind::Water { "Drank water" } else { "Rested" })
        }
    }
}

pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut control: ResMut<Control>,
    mut player: ResMut<market::Player>,
    mut session: ResMut<SimulationSession>,
    mut rig: ResMut<CameraRig>,
    time: Res<Time>,
) {
    let held = |key| i32::from(keys.pressed(key));
    let direction = GroundPoint {
        x: held(KeyCode::KeyD) - held(KeyCode::KeyA),
        z: held(KeyCode::KeyS) - held(KeyCode::KeyW),
    };
    if direction != control.direction {
        control.fraction = 0.0;
        control.direction = direction;
    }
    let zoom = held(KeyCode::KeyZ) - held(KeyCode::KeyQ);
    rig.distance = (rig.distance + zoom as f32 * time.delta_secs() * 8.0).clamp(5.0, 28.0);
    if session.0.is_paused() { return; }
    let eat = keys.just_pressed(KeyCode::KeyC);
    if eat || keys.just_pressed(KeyCode::KeyE) {
        player.feedback = act(&mut session.0, eat).map(String::from).unwrap_or_else(|e| e);
    } else if keys.just_pressed(KeyCode::KeyP) {
        player.feedback = "Inspection only".into();
    } else if direction.x != 0 || direction.z != 0 {
        player.feedback.clear();
    }
}

impl Control {
    pub fn walk(&mut self, engine: &mut SimulationEngine, seconds: f32) {
        let d = self.direction;
        if d.x == 0 && d.z == 0 { return; }
        let diagonal = d.x != 0 && d.z != 0;
        let factor = if diagonal { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
        self.fraction += f64::from(seconds) * STEPS_PER_SECOND * factor;
        let count = (self.fraction + 0.000001).floor() as u32;
        self.fraction = (self.fraction - f64::from(count)).max(0.0);
        let id = actor();
        for _ in 0..count {
            if !matches!(engine.step_controlled(&id, d, &self.area), Ok(true)) {
                break;
            }
        }
    }
}

pub(super) fn follow(
    session: Res<SimulationSession>,
    mut rig: ResMut<CameraRig>,
    mut marker: Query<(&mut Transform, &mut Visibility), With<travel::Destination>>,
) {
    let Some(state) = session.0.world().spatial_state(&actor()) else { return };
    let p = state.position();
    rig.target = Vec3::new(scene_units(p.x), 0.0, scene_units(p.z));
    for (mut transform, mut visibility) in &mut marker {
        transform.translation = rig.target + Vec3::Y * 0.035;
        *visibility = Visibility::Visible;
    }
}

pub(super) fn refresh(
    slot: Res<save::Slot>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    speed: Res<SimulationSpeed>,
    selection: Res<ResidentSelection>,
    mut hud: Query<&mut Text, With<SimulationHud>>,
) {
    if let Ok(mut text) = hud.single_mut() {
        text.0 = panel(&session.0, selection.0, speed.0.max(1), &player.feedback, &slot.message);
    }
}

fn panel(
    engine: &SimulationEngine, selected: usize, speed: u8, feedback: &str, notice: &str,
) -> String {
    let id = actor();
    let world = engine.world();
    let Some(state) = world.spatial_state(&id) else { return "Player unavailable".into() };
    let at = state.position();
    let Ok(levels) = world.biological_needs(&id) else { return "Player unavailable".into() };
    let bag = world.resources.carried(&id);
    let money = world.resources.balance(&id).unwrap_or_default();
    let prompt = match nearby(engine).map(|site| site.kind) {
        Some(BiologicalNeedKind::Food) => "E  Buy food at stall",
        Some(BiologicalNeedKind::Water) => "E  Drink water",
        Some(BiologicalNeedKind::Sleep) => "E  Rest",
        None if at.z == -20 && at.x.unsigned_abs() <= 9 => "Landmark boundary",
        None => "E  Interact nearby",
    };
    let status = if engine.is_paused() { "PAUSED" } else { "RUNNING" };
    let date = engine.date();
    let inspected = &RESIDENTS[selected];
    let activity = world.spatial_state(&CharacterId::from(inspected.id)).map_or("Unknown", needs::activity);
    format!(
        "THE CHRONICLES  |  MARKET DAY\n{status}  {speed}x   {:04}-{:02}-{:02}   Tick {}{}\n\nPlaying Aru   X {}   Z {}\nFood {}   Water {}   Sleep {}\nCoins {money}    Meals {}\n{prompt}\n{feedback}\n\nTab  Inspect {}  |  {activity}\nWASD  Move    C  Eat    Q/Z  Zoom\nSpace  Pause    1/2/4  Speed\nF5  Save    F9  Load\n{notice}",
        date.year, date.month, date.day, engine.tick(), needs::status(engine, 0),
        at.x, at.z, levels.food, levels.water, levels.sleep, bag.food, inspected.name,
    )
}
