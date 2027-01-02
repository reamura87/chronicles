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
    pub arrival:Option<first_night::Camp>,
    pub window:hydro::world::Window,
    pub tracks:highlands::snow::Tracks,
    pub roofs:cold::Roofs,
    pub origin:IVec2,
    pub cave:Option<cave::Cave>,
    pub fast:usize,
    pub history: identity::History,
    pub pending: Option<(usize, identity::Transition)>,
    pub area: WalkArea,
    pub sites:gathering::Sites,
    pub nearby:Option<IVec2>,
    pub nearby_age:u64,
    pub removed:gathering::Sites,
    pub action:gathering::Action,
    pub preview_zone:Option<biome::Zone>,
    pub water:hydro::Water,
    pub motion:hydro::Motion,
    pub earth:terrain::Earth,
    pub aim:Option<(i32,i32)>,
    pub paving:terrain::Paving,
    pub direction: GroundPoint,
    pub fraction: f64,
    /// Where the keys lead as the camera looks, if that is what they go by,
    /// and how far off the last step the player really is, in tenths.
    pub heading: Option<Vec2>,
    pub off: Vec2,
    pub trail: Option<GroundPoint>,
    /// The share of the usual pace at which the player walks: less with
    /// somebody by the hand or in the arms.
    pub pace: f64,
    /// They drag a log behind them, or have a load in their hands.
    pub drags: bool,
    pub laden: bool,
    /// Whether they are to run, and for how long they still can.
    pub wind: sprint::Wind,
    /// The player lies on the ground: nothing they press does anything.
    pub lies: bool,
    /// Cached wall colliders for placed village buildings (empty when none exist).
    pub building_obstacles: Vec<WalkRect>,
    pub remote:build::warehouse::RemoteWalls,
    /// Cached interior floor elevations `([min_x, min_z, max_x, max_z], floor_y)` in world metres.
    pub building_floors: Vec<([f32; 4], f32)>,
    /// On which storey the player is, in a house that has more than one.
    pub aloft: Option<Box<build::aloft::Aloft>>,
    pub occupants: std::collections::BTreeMap<usize, build::aloft::Aloft>,
    /// The player sits on a horse or a carriage, and does not walk.
    pub rides: Option<ride::Rider>,
    /// Where horses and carriages stand, as far as walkers know.
    pub parked: Vec<WalkRect>,
    /// The streets, by which people walk.
    pub lanes: std::sync::Arc<chronicles_core::Lanes>,
}

pub(super) fn rect(x: i32, z: i32, dx: i32, dz: i32) -> WalkRect {
    WalkRect {
        min: GroundPoint { x: x - dx, z: z - dz },
        max: GroundPoint { x: x + dx, z: z + dz },
    }
}

pub(super) fn area(removed:&gathering::Sites,earth:&terrain::Earth,water:&hydro::Water)->WalkArea {
    navigation_with_buildings(removed,earth,Some(water),&[])
}

pub(super) fn area_with_buildings(
    removed:&gathering::Sites,
    earth:&terrain::Earth,
    water:&hydro::Water,
    buildings:&[WalkRect],
)->WalkArea {
    navigation_with_buildings(removed,earth,Some(water),buildings)
}

// A resident already overtaken by water can wade back to dry ground.
// Solid obstacles, the coast and cliffs remain impassable during retreat.
pub(super) fn navigation_with_buildings(
    removed:&gathering::Sites,
    earth:&terrain::Earth,
    water:Option<&hydro::Water>,
    buildings:&[WalkRect],
)->WalkArea {
        // In tenths of a scene unit. Include capsule clearance. Props sit
        // 0.85 scene units behind each interaction point in spawn_sites.
        let mut obstacles = if terrain::solo() { Vec::new() } else if roster::is_procedural() {
            // Only the small communal campfire and active food/water points block walking.
            vec![
                rect(0, -26, 6, 6),
                rect(needs::WEST[0].position.x, needs::WEST[0].position.z - 9, 8, 6),
                rect(needs::WEST[1].position.x, needs::WEST[1].position.z - 9, 7, 7),
                rect(needs::EAST[1].position.x, needs::EAST[1].position.z - 9, 7, 7),
            ]
        } else {
            let mut obs = vec![rect(0, -30, 9, 9)];
            for site in needs::WEST.into_iter().chain(needs::EAST) {
                let (width, depth) = match site.kind {
                    BiologicalNeedKind::Food => (9, 7),
                    BiologicalNeedKind::Water => (8, 8),
                    BiologicalNeedKind::Sleep => (12, 7),
                };
                let p = site.position;
                obs.push(rect(p.x, p.z - 9, width, depth));
            }
            obs
        };
        obstacles.extend_from_slice(buildings);
        terrain::land().area(obstacles,removed,earth,water)
}

impl Default for Control {
    fn default() -> Self {
        Self {
            arrival:None,window:default(),tracks:default(),roofs:default(),nearby_age:0,
            origin:IVec2::ZERO,fast:0,nearby:None,cave:None,
            history: Default::default(),
            pending: None,
            preview_zone:None,water:default(),motion:default(),
            earth:default(),
            aim:None,
            paving:default(),
            area: area(&default(),&default(),&default()),
            sites:gathering::catalog(),
            removed:default(),
            action:default(),
            direction: GroundPoint { x: 0, z: 0 },
            fraction: 0.0,
            heading: None,
            off: Vec2::ZERO,
            trail: None,
            pace: 1.,
            drags: false,
            laden: false,
            wind: default(),
            lies: false,
            building_obstacles: Vec::new(),
            remote:default(),
            building_floors: Vec::new(),
            aloft: None,
            occupants: default(),
            rides: None,
            parked: Vec::new(),
            lanes: default(),
        }
    }
}

pub(super) fn actor(index: usize) -> CharacterId {
    roster::id(index)
}

pub(super) fn initialize(engine: &mut SimulationEngine) -> market::Player {
    engine.execute(SimulationCommand::SetWalkingRoute { character: actor(0), route: None })
        .expect("the starting player is alive and placed");
    // The old patrol turned inside the west bed. Pass behind both beds.
    engine.execute(SimulationCommand::SetWalkingRoute {character:actor(2),route:Some(WalkingRoute{
        waypoints:vec![GroundPoint{x:-20,z:28},GroundPoint{x:5,z:28},GroundPoint{x:-40,z:28}],
        units_per_tick:3,repeat:true,
    })}).expect("valid south patrol");
    market::Player { index: 0, trip: travel::Trip::Hold, feedback: String::new(), closed: false }
}

pub fn nearby(index: usize, engine: &SimulationEngine) -> Option<NeedSite> {
    let at = engine.world().spatial_state(&actor(index))?.position();
    needs::WEST.into_iter().chain(needs::EAST)
        .filter(|site| site.kind != BiologicalNeedKind::Food || *site == needs::WEST[0])
        .filter(|site| at.distance_squared(site.position) <= 36)
        .min_by_key(|site| at.distance_squared(site.position))
}

fn act(index: usize, engine: &mut SimulationEngine, eat: bool) -> Result<&'static str, String> {
    let id = actor(index);
    if eat {
        engine.submit_meal(&id, MealAction::Eat { target_level: 100 }).map_err(|e| e.to_string())?;
        return Ok("Ate one portion");
    }
    let site = nearby(index, engine).ok_or("Move closer to interact")?;
    match site.kind {
        BiologicalNeedKind::Food => {
            let seller = market::vendor_id().ok_or("No seller")?;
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

/// What the keys mean to somebody who looks the way `yaw` is turned, and the
/// nearest of the eight ways there are on the ground.
pub(super) fn bearing(keys: GroundPoint, yaw: f32) -> Option<(Vec2, GroundPoint)> {
    let (sin, cos) = yaw.sin_cos();
    let way = Vec2::new(cos, -sin) * keys.x as f32 + Vec2::new(sin, cos) * keys.z as f32;
    let way = way.try_normalize()?;
    let step = |v: f32| if v.abs() > 0.3827 { v.signum() as i32 } else { 0 };
    Some((way, GroundPoint { x: step(way.x), z: step(way.y) }))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    (mouse, buttons, talk): (
        Option<Res<ButtonInput<MouseButton>>>,
        Query<&Interaction>,
        Option<Res<talk::Talk>>,
    ),
    cinema: Option<Res<cinema::Cinema>>,
    mut control: ResMut<Control>,
    mut player: ResMut<market::Player>,
    mut session: ResMut<SimulationSession>,
    mut rig: ResMut<CameraRig>,
    mut timber: Option<ResMut<timber::Timber>>,
    (folk, cast, edits): (Option<ResMut<folk::Folk>>, Option<Res<figure::Cast>>, Option<ResMut<studio::Edits>>),
    (residents, village): (Option<ResMut<roster::Roster>>, Option<Res<build::Village>>),
    time: Res<Time>,
) {
    let held = |key| i32::from(keys.pressed(key));
    control.wind.asked = sprint::asks(&keys, &control);
    if let Some((msg, left)) = control.wind.notice {
        let left = left - time.delta_secs();
        control.wind.notice = (left > 0.).then_some((msg, left));
    }
    if keys.just_pressed(KeyCode::F12) {
        control.water.mode=if keys.any_pressed([KeyCode::ShiftLeft,KeyCode::ShiftRight]) {
            weather::Pattern::Auto
        } else {control.water.mode.next()};
        control.water.since=control.water.clock;
        player.feedback=format!("World weather  {}",control.water.mode.name());
    }
    let direction = GroundPoint {
        x: held(KeyCode::KeyD) - held(KeyCode::KeyA),
        z: held(KeyCode::KeyS) - held(KeyCode::KeyW),
    };
    // In the film the keys go by the picture, any way it is turned.
    let seen = cinema.and_then(|c| c.way()).and_then(|yaw| bearing(direction, yaw));
    let direction = seen.map_or(direction, |(_, step)| step);
    if seen.is_some() || control.heading.is_some() {
        control.trail = None;
        control.fraction = 0.;
        control.direction = direction;
    }
    control.heading = seen.map(|(way, _)| way);
    if direction != control.direction {
        control.fraction = 0.0;
        control.direction = direction;
        control.trail=None;
    }
    let zoom = held(KeyCode::KeyZ) - held(KeyCode::KeyQ);
    rig.distance = (rig.distance + zoom as f32 * time.delta_secs() * 8.0).clamp(5.0, 28.0);
    if control.rides.is_some() {
        // The reins have the keys.
        control.action = default();
        control.wind.asked = false;
        return;
    }
    if !keys.pressed(KeyCode::KeyE) || session.0.is_paused() || control.pending.is_some() || control.lies
        || !identity::alive(&session.0,&actor(player.index)) {control.action=default();}
    // Who lies senseless on the ground does nothing at all.
    if !identity::alive(&session.0,&actor(player.index)) || session.0.is_paused() || control.lies || control.wind.cold.collapsed {return;}
    if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) && keys.pressed(KeyCode::KeyE)
        && let Some(v)=village.as_deref() {
        control.action=default();
        if keys.just_pressed(KeyCode::KeyE) && !session.0.is_paused() && !control.lies && control.cave.is_none() {
            let take=keys.any_pressed([KeyCode::ShiftLeft,KeyCode::ShiftRight]);
            player.feedback=build::warehouse::use_store(&mut session.0,v,&actor(player.index),take);
        }
        return;
    }
    if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        && (keys.just_pressed(KeyCode::Digit8) || keys.just_pressed(KeyCode::Digit9))
    {
        if control.pending.is_some() || talk.as_deref().is_some_and(|t| t.session.is_some())
            || timber.as_ref().is_some_and(|t| t.swing.is_some() || t.is_dragging() || t.night.as_ref().is_some_and(|n| n.moves())) {return;}
        if keys.just_pressed(KeyCode::Digit8) {
            if let Some(mut folk)=folk {
                let camp=timber.as_deref_mut().and_then(|t| t.night.as_mut());
                let old = folk.warmth.fire;
                let mut msg=folk.warmth.kindle(&control,&mut session.0,player.index,camp);
                if old.is_none_or(|f| f.until <= control.water.clock)
                    && let Some(fire) = folk.warmth.fire.filter(|f| f.until > control.water.clock)
                    && let (Some(mut r),Some(v)) = (residents, village)
                    && followers::visitor(&mut session.0,&mut r,&mut folk,&control,&v,fire.at)
                {
                    msg=folk.society.lang.pick("A traveller joined the fire. Enter to talk.", "Ada pengembara di api unggun. Enter untuk bicara.");
                }
                control.wind.notice=Some((msg,3.));
            }
        } else if let (Some(cast),Some(mut edits))=(cast,edits) {
            control.wind.notice=Some((cold::dress(player.index,&cast,&mut edits),3.));
        }
        return;
    }
    if control.cave.is_none() && keys.just_pressed(KeyCode::PageUp) {control.fast=(control.fast+1).min(planet::SPEED.len()-1);}
    if keys.just_pressed(KeyCode::PageDown) {control.fast=control.fast.saturating_sub(1);}
    if keys.just_pressed(KeyCode::Home) {
        control.aim=None;
        control.action=default();
        control.fast=0;
        control.cave=None;
        control.fraction=0.;
        control.trail=None;
        control.direction=GroundPoint{x:0,z:0};
        let _=session.0.relocate_debug(&actor(player.index),roster::entry(0).spawn,&control.area);
        return;
    }
    let away=session.0.world().spatial_state(&actor(player.index)).is_some_and(|s|{
        let p=s.position();
        p.x.abs().max(p.z.abs())>terrain::LIMIT
    });
    if away {control.aim=None;}
    if !terrain::solo() && !away && keys.just_pressed(KeyCode::F4) && control.pending.is_none() {
        control.aim=if control.aim.is_none() {Some((2,0))} else {None};
        control.action=default();
        player.feedback.clear();
        return;
    }
    if control.aim.is_some() {
        control.action=default();
        if control.pending.is_some() || keys.pressed(KeyCode::KeyT) || keys.pressed(KeyCode::KeyI) {return;}
        for (key,offset) in [(KeyCode::ArrowRight,(2,0)),(KeyCode::ArrowLeft,(-2,0)),
            (KeyCode::ArrowUp,(0,-2)),(KeyCode::ArrowDown,(0,2))] {
            if keys.just_pressed(key) {control.aim=Some(offset);}
        }
        if keys.just_pressed(KeyCode::KeyG)
            && let Some(state) = session.0.world().spatial_state(&actor(player.index))
            && let Some((x, z)) = control.target(state.position())
        {
            player.feedback = if village
                .as_ref()
                .is_some_and(|v| v.ledger.district.at((x, z)).is_some())
            {
                "Ubah petak ini di rencana desa"
            } else {
                control.water.toggle(x, z)
            }
            .into();
            return;
        }
        let fill = keys.just_pressed(KeyCode::KeyR);
        if fill || keys.just_pressed(KeyCode::KeyE) {
            let tile = session
                .0
                .world()
                .spatial_state(&actor(player.index))
                .and_then(|s| control.target(s.position()));
            player.feedback = if tile
                .zip(village.as_deref())
                .is_some_and(|(p, v)| build::survey::protected(v, &session.0, &control, p))
            {
                "Galian mengenai tapak desa"
            } else {
                control.excavate(&session.0, player.index, fill)
            }
            .into();
        } else if direction.x != 0 || direction.z != 0 {
            player.feedback.clear();
        }
        return;
    }
    if let Some(t) = timber.as_deref_mut()
        && control.pending.is_none()
    {
        let talk_open = talk.as_deref().is_some_and(|tk| tk.session.is_some());
        if t.night.is_some() && !talk_open && t.swing.is_none() && !t.is_dragging() {
            let Some(p) = session.0.world().spatial_state(&actor(player.index)).map(|s|s.position()) else {return;};
            if t.night.as_mut().is_some_and(|n| n.input(&keys, &control, &mut player, &mut session.0, p, time.delta_secs())) {
                return;
            }
        }
        let over_ui = buttons.iter().any(|i| *i != Interaction::None);
        let clicked = !talk_open
            && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight])
            && !over_ui
            && mouse
                .as_deref()
                .is_some_and(|m| m.just_pressed(MouseButton::Left));
        if t.handle_input(
            &mut control,
            &mut player,
            &mut session.0,
            clicked,
            keys.just_pressed(KeyCode::KeyE),
            keys.just_pressed(KeyCode::KeyG),
            direction.x != 0 || direction.z != 0,
        ) {
            return;
        }
    }
    if terrain::solo() || control.cave.is_some() { return; }
    let swings=timber.as_deref().is_some_and(|t|t.swing.is_some());
    if keys.pressed(KeyCode::KeyE) && control.pending.is_none() && !swings
        && gathering::interact(&mut control,&mut player,&mut session.0,time.delta_secs()) {
        if let Some(t)=timber.as_deref_mut() {
            if control.action.done() {t.pried();} else {t.pry(&control,control.action.target());}
        }
        return;
    }
    if let Some(t)=timber.as_deref_mut() {t.pry(&control,None);}
    if control.pending.is_none() && !keys.pressed(KeyCode::KeyE)
        && let Some(key) = [KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit0,
            KeyCode::Digit3]
            .into_iter().find(|key| keys.just_pressed(*key))
    {
        player.feedback = gathering::craft(&mut session.0, player.index, key).into();
        return;
    }
    if control.pending.is_none() && !keys.pressed(KeyCode::KeyE)
        && (keys.just_pressed(KeyCode::Digit8) || keys.just_pressed(KeyCode::Digit9))
    {
        use chronicles_core::{ResourceError, harvest::Source};
        let wood = keys.just_pressed(KeyCode::Digit8);
        let source = if wood { Source::Tree } else { Source::Boulder };
        let Some(seller) = market::vendor_id() else {
            player.feedback = "No seller".into();
            return;
        };
        player.feedback = match session.0.buy_material(&actor(player.index), &seller, source) {
            Ok(()) if wood => "Bought wood",
            Ok(()) => "Bought stone",
            Err(ResourceError::SoldOut) => "Out of stock",
            Err(ResourceError::InsufficientFunds) => "Need one coin",
            Err(ResourceError::SelfTrade) => "Cannot buy from yourself",
            Err(_) => "Meet seller at stall",
        }.into();
        return;
    }
    let eat = keys.just_pressed(KeyCode::KeyC);
    if !away && keys.just_pressed(KeyCode::KeyR) {
        if let Some(state) = session.0.world().spatial_state(&actor(player.index)) {
            let p = state.position();
            player.feedback = if village.as_ref().is_some_and(|v| {
                v.ledger
                    .district
                    .at((p.x.div_euclid(10), p.z.div_euclid(10)))
                    .is_some()
            }) {
                "Ubah petak ini di rencana desa"
            } else {
                control.paving.toggle(p)
            }
            .into();
        }
    } else if eat || (keys.just_pressed(KeyCode::KeyE) && control.pending.is_none()) {
        let shut = player.closed
            && !eat
            && nearby(player.index, &session.0).is_some_and(|s| s.kind == BiologicalNeedKind::Food);
        let sleep = |engine: &SimulationEngine| engine.world().biological_needs(&actor(player.index)).map_or(0, |n| n.sleep);
        let tired = sleep(&session.0);
        let done = if shut { Err("Market is closed".into()) } else { act(player.index, &mut session.0, eat) };
        let slept = sleep(&session.0).saturating_sub(tired);
        let mended = folk.filter(|_| slept > 0).is_some_and(|mut f| f.rests(player.index, f32::from(slept) / 100.));
        player.feedback = done.map(|t| if mended { "Tidur memulihkan lukamu".into() } else { String::from(t) }).unwrap_or_else(|e| e);
    } else if direction.x != 0 || direction.z != 0 {
        player.feedback.clear();
    }
}

impl Control {
    pub fn zone(&self)->Option<biome::Zone> {
        self.preview_zone.or(self.water.desert.then_some(biome::Zone::Desert))
    }
    pub fn irrigation_preview(&mut self) {
        // Cut a descending trench from the west river bank towards a field.
        for x in (11..=22).rev() {
            if self.water.at(x,-3)>0 {continue;}
            let grade= -0.46-0.16*(17-x) as f32;
            while self.earth.vertex(x,-3)>grade && self.earth.change((x,-3),false).is_ok() {}
        }
        for _ in 0..9 {let _=self.earth.change((14,-2),false);}
        self.water.toggle(14,-2);
        self.area=area(&self.removed,&self.earth,&self.water);
    }

    pub fn target(&self,at:GroundPoint)->Option<(i32,i32)> {
        self.aim.map(|(dx,dz)|((at.x+5).div_euclid(10)+dx,(at.z+5).div_euclid(10)+dz))
    }

    fn excavate(&mut self,engine:&SimulationEngine,index:usize,fill:bool)->&'static str {
        let Some(at)=engine.world().spatial_state(&actor(index)) else {return "No position"};
        let Some(tile)=self.target(at.position()) else {return "Choose a target"};
        let mut next=self.earth.clone();
        if let Err(reason)=next.change(tile,fill) {return reason;}
        let area=area_with_buildings(&self.removed,&next,&self.water,&self.building_obstacles);
        for i in 0..roster::len() {
            if let Some(state)=engine.world().spatial_state(&actor(i))
                && !area.open(state.position()) && self.area.open(state.position()) {
                return "Would block a resident";
            }
        }
        self.area=area;
        self.earth=next;
        if fill {"Raised ground"} else {"Dug ground"}
    }

    pub fn walk(&mut self, index: usize, engine: &mut SimulationEngine, seconds: f32) {
        if self
            .aloft
            .as_deref()
            .is_some_and(build::aloft::Aloft::falling)
            || self.rides.is_some()
            || self.lies
            || self.wind.cold.collapsed
            || self.wind.froze
        {
            return;
        }
        let d = self.direction;
        let moves = d.x != 0 || d.z != 0;
        // Nobody runs through water that is above the knees.
        let at = if moves && (terrain::solo() || self.wind.asked) {
            engine.world().spatial_state(&actor(index)).map(|s| s.position())
        } else {None};
        let wades = self.wind.asked && at.is_some_and(|p| {
            let (x, z) = (p.x.div_euclid(10), p.z.div_euclid(10));
            self.on_sea(p) || planet::home(x, z) && self.water.depth(x, z) > 0.45
        });
        let mut depth = 0.;
        if terrain::solo() && let Some(p) = at {
            if self.fast == 0 {
                let g = IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10));
                depth = highlands::snow::underfoot(self, g);
            }
            self.tracks.walk(self.origin, self.local(p), depth);
        }
        let hampered = wades || self.drags || self.laden;
        let runs = self.wind.step(moves, if hampered {0.} else {self.pace / (1. + 1.6 * f64::from(depth))}, seconds);
        if !moves { return; }
        let pace = self.pace * runs * if self.drags {timber::DRAG_PACE} else {1.};
        let seconds = if terrain::solo() && let Some(p)=at {
            let (x,z)=(p.x.div_euclid(10),p.z.div_euclid(10));
            if planet::home(x,z) {
                seconds/(1.+1.6*self.water.depth(x,z).min(0.8))
            } else if self.fast==0 && !self.on_sea(p) {
                // Pace measures distance along the ground. One horizontal
                // metre on a slope covers the hypotenuse of the rise.
                let pos=self.local(p);
                let dir=self.heading.unwrap_or_else(||Vec2::new(d.x as f32,d.z as f32)).normalize_or_zero();
                let to=pos+dir;
                let rise=self.own_ground(to.x,to.y)-self.own_ground(pos.x,pos.y);
                seconds/(1_f32.hypot(rise)*(1.+1.6*depth))
            } else {seconds}
        } else { seconds };
        if let Some(way) = self.heading.filter(|_| self.fast == 0) {
            self.roam(index, engine, way * (f64::from(seconds) * STEPS_PER_SECOND * pace) as f32);
            return;
        }
        let diagonal = d.x != 0 && d.z != 0;
        let factor = if diagonal { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
        let boost=planet::SPEED[self.fast];
        self.fraction += f64::from(seconds) * STEPS_PER_SECOND * factor * f64::from(boost) * pace;
        let count = (self.fraction + 0.000001).floor() as i64;
        self.fraction = (self.fraction - count as f64).max(0.0);
        let id = actor(index);
        if !identity::alive(engine, &id) { return; }
        let bounds=planet::bounds();
        if self.fast>0 && count>0 {
            if let Some(state)=engine.world().spatial_state(&id) {
                let target=planet::destination(state.position(),d,count);
                if target.x.abs().max(target.z.abs())>terrain::LIMIT || self.area.open(target) || self.on_sea(target) {
                    let _=engine.relocate_debug(&id,target,&bounds);
                    self.trail=None;
                }
            }
            return;
        }
        let mut escape=None;
        for _ in 0..count {
            if !self.step(engine,&id,d,&bounds,&mut escape) {
                self.trail=None;
                break;
            }
            self.trail=Some(d);
        }
    }

    /// One step on the ground, if nothing is in the way.
    fn step(
        &mut self,
        engine: &mut SimulationEngine,
        id: &CharacterId,
        d: GroundPoint,
        bounds: &WalkArea,
        escape: &mut Option<WalkArea>,
    ) -> bool {
        if self
            .aloft
            .as_deref()
            .is_some_and(build::aloft::Aloft::falling)
        {
            return false;
        }
        let Some(state) = engine.world().spatial_state(id) else {
            return false;
        };
        let p = state.position();
        let next = planet::destination(p, d, 1);
        if self.aloft.as_deref().is_some_and(|a|a.climbs_lip(p,next)){
            return false;
        }
        let outside = next.x.abs().max(next.z.abs()) > terrain::LIMIT;
        let indoors = self.aloft.as_deref().is_some_and(|a| a.using_floor(next));
        let layer = if outside && !indoors {
            let Some(layer)=self.cave_step(p,next) else {return false;};
            layer
        } else {None};
        if outside && !indoors && layer.is_none() {
            if self.remote.blocks(p,next) {return false;}
            self.refresh_trees(p);
            let near=|id:&chronicles_core::harvest::NodeId,q:GroundPoint|
                (id.x-q.x).abs().max((id.z-q.z).abs())<=5;
            if self.sites.iter().any(|id|near(id,next) && !near(id,p) && !self.removed.contains(id)) {return false;}
            if country::soon(IVec2::new(next.x.div_euclid(10),next.z.div_euclid(10))).is_some_and(|c|c.blocked(next) && !c.blocked(p)) {return false;}
        }
        // In over the edge of the town's land, whose bounds do not hold the
        // place it is entered from.
        let home=|q:GroundPoint| q.x.abs().max(q.z.abs())<=terrain::LIMIT;
        let enters=!outside && !home(p);
        if enters && !indoors && !self.on_sea(next) {
            let corners=[next,GroundPoint{x:next.x,z:p.z},GroundPoint{x:p.x,z:next.z}];
            if corners.into_iter().any(|q|home(q) && !self.area.open(q)) {return false;}
        }
        let route = if !indoors && (outside || enters || self.on_sea(next)) {
            bounds
        } else if let Some(a) = &self.aloft {
            a.area()
        } else if self.area.open(p) {
            &self.area
        } else {
            &*escape.get_or_insert_with(|| {
                navigation_with_buildings(
                    &self.removed,
                    &self.earth,
                    None,
                    &self.building_obstacles,
                )
            })
        };
        let went = matches!(
            engine.step_on_map(id, d, route, outside && !indoors),
            Ok(true)
        );
        if went {
            self.cave = layer;
        }
        if went && let Some(a) = &mut self.aloft {
            a.walked(p, next);
        }
        went
    }

    /// Walk any way at all: along the straight line, with the steps on the
    /// ground that stay nearest to it. Along a wall it slides.
    pub(crate) fn roam(&mut self, index: usize, engine: &mut SimulationEngine, by: Vec2) {
        let id = actor(index);
        if !identity::alive(engine, &id) { return; }
        let bounds = planet::bounds();
        let mut escape = None;
        self.off += by;
        for _ in 0..=(by.length().ceil() as usize) {
            let step = |v: f32| if v.abs() > 0.5 { v.signum() as i32 } else { 0 };
            let d = GroundPoint { x: step(self.off.x), z: step(self.off.y) };
            if d.x == 0 && d.z == 0 { return; }
            let ways = [d, GroundPoint { x: d.x, z: 0 }, GroundPoint { x: 0, z: d.z }];
            let went = ways.into_iter().filter(|w| w.x != 0 || w.z != 0)
                .find(|w| self.step(engine, &id, *w, &bounds, &mut escape));
            let went = went.unwrap_or(GroundPoint { x: 0, z: 0 });
            self.off -= Vec2::new(went.x as f32, went.z as f32);
            // What was in the way stays there.
            if went.x != d.x { self.off.x = self.off.x.clamp(-0.5, 0.5); }
            if went.z != d.z { self.off.y = self.off.y.clamp(-0.5, 0.5); }
        }
    }
}

// Draw only the last accepted segment. Never predict through a collider.
pub fn interpolate(mut control:ResMut<Control>,player:Res<market::Player>,time:Res<Time>,
    mut roots:Query<(&ResidentVisual,&mut Transform),With<figure::Pose>>) {
    if control.heading.is_some() || control.off.length_squared()>1e-6 {
        // Between the steps, on the line that is really walked.
        if control.heading.is_none() || control.fast>0 {
            let ebbs=(-7.*time.delta_secs()).exp();
            control.off*=ebbs;
        }
        let off=control.off*0.1;
        let id=actor(player.index);
        for (r,mut root) in &mut roots {
            if r.0==id {root.translation+=Vec3::new(off.x,0.,off.y);}
        }
        return;
    }
    let Some(step)=control.trail.filter(|d|*d==control.direction) else {return};
    let id=actor(player.index);
    for (r,mut root) in &mut roots {
        if r.0==id {
            root.translation-=Vec3::new(scene_units(step.x),0.,scene_units(step.z))*(1.-control.fraction as f32);
        }
    }
}

type ActorFilter=(With<figure::Pose>,Without<travel::Destination>);

pub(super) fn follow(
    control:Res<Control>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    mut rig: ResMut<CameraRig>,
    roots:Query<(&ResidentVisual,&Transform),ActorFilter>,
    mut marker: Query<(&mut Transform, &mut Visibility), With<travel::Destination>>,
) {
    let Some(state) = session.0.world().spatial_state(&actor(player.index)) else { return };
    let p = state.position();
    let local=control.local(p);
    let y=if p.x.abs().max(p.z.abs())>terrain::LIMIT {
        control.own_ground(local.x,local.y)
    } else {0.};
    rig.target = Vec3::new(local.x, y, local.y);
    if terrain::solo() { return; }
    let center=roots.iter().find(|(r,_)|r.0==actor(player.index)).map_or(rig.target,|(_,t)|t.translation);
    for (mut transform, mut visibility) in &mut marker {
        transform.translation = center + Vec3::Y * 0.035;
        *visibility = Visibility::Visible;
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn refresh(
    control: Res<Control>,
    slot: Res<save::Slot>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    speed: Res<SimulationSpeed>,
    selection: Res<ResidentSelection>,
    folk: Option<Res<folk::Folk>>,
    village: Option<Res<build::Village>>,
    timber: Option<Res<timber::Timber>>,
    mut hud: Query<&mut Text, With<SimulationHud>>,
) {
    if let Ok(mut text) = hud.single_mut() {
        if let Some(n) = timber.as_deref().and_then(|t|t.night.as_ref())
            && let Some(s) = session.0.world().spatial_state(&actor(player.index)) {
            let mut panel = n.hud(s.position(), &player.feedback, &slot.message, &control);
            if let Ok(needs) = session.0.world().biological_needs(&actor(player.index)) {
                panel.push_str(&format!("\nKenyang {} / 100", needs.level(chronicles_core::BiologicalNeedKind::Food)));
            }
            text.bypass_change_detection().0 = panel;
            return;
        }
        // overlay::commit_panel flags the change only when the content differs.
        let text=text.bypass_change_detection();
        text.0 = panel(&session.0, selection.0, speed.0.max(1), &player, &slot.message, control.history.disabled,
            folk.as_deref());
        if let Some(state)=session.0.world().spatial_state(&actor(player.index)) {
            let p=state.position();
            text.0.push_str(&format!("\n{:.4}° lat   {:.4}° lon   {}×  PgUp/PgDn   Home   / Atlas",
                planet::latitude(p.z/10),planet::longitude(p.x/10),planet::SPEED[control.fast]));
            if p.x.abs().max(p.z.abs())>terrain::LIMIT {
                let (x,z)=(p.x.div_euclid(10),p.z.div_euclid(10));
                let sample=control.surface(IVec2::new(x,z));
                if let Some((litres,soil,dt))=control.water.lod.here(IVec2::new(x,z)){
                    text.0.push_str(&format!("\n1 m²   Water {litres} L   Soil {soil} L   Step {:.1} s",dt as f32*TICK_SECONDS));
                }
                let site=sample.site;
                let climate=hydro::world::climate_at(x,z,site,control.water.clock);
                let name=if site.ocean {"Open ocean"} else if sample.flood {"Floodplain"} else if sample.channel {"Riverbed"} else {site.zone().name()};
                text.0.push_str(&format!("\n{name}   {:.1} °C   {:.0} m   {}",
                    climate.temp,site.surface(),climate::cell(planet::latitude(z))));
                if site.bed > highlands::FOOT && !sample.channel && !sample.flood {
                    use std::fmt::Write;
                    let g = IVec2::new(x,z);
                    let air = highlands::wind::Barrier::at(g);
                    let slope = if air.lee > 0.5 { "   Föhn" } else if air.lift > 0.5 { "   Windward" } else { "" };
                    let _ = write!(text.0, "\n{}{slope}   Wind ×{:.1}   Moisture {:.0}%",
                        highlands::label(g, site).0, air.gust(), climate.moisture * 100.);
                }
                if !site.ocean {
                    text.0.push_str(&format!("\nDepth {:.2} m   Flow {:.2} m³/s   Soil {:.0}%   Erosion {:+.0} mm",
                        site.water,sample.discharge,sample.soil*100.,sample.wear*1000.));
                }
                if !site.ocean && !control.rushing() {
                    text.0.push_str(&format!("\n{}",gathering::hint(&session.0,&control,player.index,p)));
                }
                return;
            }
            let (x,z)=(scene_units(p.x),scene_units(p.z));
            let y=control.earth.height(x,z);
            let (i,j)=terrain::chunk(x,z);
            let zone=control.water.ecology.zone(control.zone(),x,z);
            let front=weather::Front::new(&control.water);
            let climate=front.ocean.local(Vec2::new(x,z),biome::climate(x,z));
            let name=format!("{} / {}   {:.1} C   Moisture {:.0}%",zone.name(),terrain::land().biome(x,z,y).name(),climate.temp,climate.moisture*100.);
            if let Some((i,j))=control.target(p) {
                text.0.push_str(&format!("\nEarthworks   Soil {}   Target {i}/{j}\nLevel {:+.2} m   Change {:+.2} m\nArrows aim   E Dig   R Fill   F4 Exit",
                    control.earth.soil(),control.earth.vertex(i,j),f32::from(control.earth.steps(i,j))*0.25));
                let field=control.water.field(i,j).map_or_else(||"G Mark plot".to_owned(),
                    |v|format!("Field {v}/120 L"));
                text.0.push_str(&format!("\nDepth {} mm   Sediment {:+} mm   {field}\nRain {} L/tick   Crossing {} L/tick",
                    control.water.at(i,j),control.earth.wear(i,j),control.motion.rain,control.motion.discharge));
                return;
            }
            let inventory=gathering::hint(&session.0,&control,player.index,p);
            let (lift,lee)=biome::exposure(x,z,climate.elevation);
            let slope=if lee>0.15 {"Foehn"} else if lift>0.15 {"Windward"} else {""};
            let lat=climate::latitude(z);
            let belt=if climate::convergence(lat,front.ocean.axis)>0.5 {"ITCZ"}
                else if climate::horse(lat)>0.5 {"Horse latitudes"} else {climate::cell(lat)};
            text.0.push_str(&format!("\nLocal {belt}   {}   Saplings {}   Seeds {}",front.ocean.phase(),control.water.ecology.saplings(),control.water.ecology.count()));
            let wind=weather::vortex(front.storm,Vec2::new(x,z)).length();
            text.0.push_str(&format!("\n{}  {slope}   River {} L/tick   Downed {}",
                front.pattern.name(),control.motion.discharge,control.water.forest.toppled().count()));
            if wind>1. {text.0.push_str(&format!("   Wind {wind:.0} m/s"));}
            text.0.push_str(&format!("\n{inventory}\nF7/F8 Biome {}\n{name}   {y:.1} m   Chunk {i}/{j}  R Pave   F4 Dig",if control.preview_zone.is_some() {"preview"} else {"auto"}));
            if let Some(v) = village.as_deref() {
                text.0.push_str(&build::hud_line(v));
            }
            if let Some(t) = timber.as_deref() {
                text.0.push_str(&t.hud_line(&session.0, player.index));
            }
        }
    }
}

fn panel(
    engine: &SimulationEngine, selected: usize, speed: u8, player: &market::Player, notice: &str, disabled: bool,
    folk: Option<&folk::Folk>,
) -> String {
    let selected = selected.min(roster::len().saturating_sub(1));
    let id = actor(player.index);
    let name = roster::name(player.index);
    let feedback = &player.feedback;
    let achievements = if disabled { "OFF" } else { "ON" };
    let world = engine.world();
    let Some(state) = world.spatial_state(&id) else { return "Player unavailable".into() };
    let at = state.position();
    let Ok(levels) = world.biological_needs(&id) else { return "Player unavailable".into() };
    let bag = world.resources.carried(&id);
    let money = world.resources.balance(&id).unwrap_or_default();
    let stock = market::vendor_id()
        .map(|s| world.harvest.carried(&s))
        .unwrap_or_default();
    let offers = format!("E  Buy food at stall\n8 Wood {}  9 Stone {}  (1 coin)", stock.wood, stock.stone);
    let prompt = match nearby(player.index, engine).map(|site| site.kind) {
        Some(BiologicalNeedKind::Food) => offers.as_str(),
        Some(BiologicalNeedKind::Water) => "E  Drink water",
        Some(BiologicalNeedKind::Sleep) => "E  Rest",
        None if at.z == -20 && at.x.unsigned_abs() <= 9 => "Landmark boundary",
        None => "E  Interact nearby",
    };
    let prompt = if identity::alive(engine, &id) { prompt } else { "Deceased. Tab / P to continue" };
    let status = if engine.is_paused() { "PAUSED" } else { "RUNNING" };
    let date = engine.date();
    let inspected = roster::entry(selected);
    let activity = world.spatial_state(&inspected.id).map_or("Unknown", needs::activity);
    let (mind, village) = folk.map_or_else(Default::default, |f| (f.doing(selected), f.village()));
    let extra = if roster::is_procedural() {
        format!(
            "\nWorld  {} warga  |  {}  |  \\  +NPC\nRole  {} ({})",
            roster::len(),
            roster::world_seed(),
            inspected.role.label_id(),
            if folk.is_some_and(|f|f.migration.walking_id(&inspected.id)) {
                "Pindah kota bersama keluarga"
            } else if folk.is_some_and(|f|f.resettled(selected)) {
                "Menetap di permukiman baru"
            } else {
                folk.and_then(|f| f.provisions.get(&inspected.id))
                    .map_or_else(|| life::activity_label_id(engine, &inspected, selected), |s| s.activity())
            },
        )
    } else {
        String::new()
    };
    format!(
        "THE CHRONICLES  |  MARKET DAY\n{status}  {speed}x   {:04}-{:02}-{:02}   Tick {}{}\n\nPlaying {name}   X {}   Z {}\nFood {}   Water {}   Sleep {}\nCoins {money}    Meals {}\nAchievements {achievements}    P Switch\n{prompt}\n{feedback}{extra}\n\nTab  Inspect {}  |  {activity}{mind}{village}\nWASD  Move    C  Eat    J  Inventori    Q/Z  Zoom\nSpace  Pause    1/2/4  Speed\nF5  Save    F9  Load\n{notice}",
        date.year, date.month, date.day, engine.tick(), needs::status(engine, player.index),
        at.x, at.z, levels.food, levels.water, levels.sleep, bag.food, inspected.name,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_go_by_the_picture() {
        let (w, d) = (GroundPoint { x: 0, z: -1 }, GroundPoint { x: 1, z: 0 });
        // Looking north, as the world lies; and from the south-east.
        assert_eq!(bearing(w, 0.).unwrap().1, w);
        assert_eq!(bearing(d, 0.).unwrap().1, d);
        assert_eq!(bearing(w, std::f32::consts::FRAC_PI_4).unwrap().1, GroundPoint { x: -1, z: -1 });
        for k in 0..60 {
            let yaw = k as f32 * 0.1;
            // Away from the camera, which is on that side.
            let (way, _) = bearing(w, yaw).unwrap();
            assert!((way + Vec2::new(yaw.sin(), yaw.cos())).length() < 1e-5);
        }
        assert!(bearing(GroundPoint { x: 0, z: 0 }, 1.).is_none());
    }

    #[test]
    fn any_way_is_a_straight_one_and_a_wall_lets_them_slide() {
        let mut engine = preview_engine(false);
        let player = initialize(&mut engine);
        let id = actor(player.index);
        let at = |e: &SimulationEngine| e.world().spatial_state(&id).unwrap().position();
        let from = at(&engine);
        let mut c = Control::default();
        let way = Vec2::from_angle(1.9);
        (c.heading, c.direction) = (Some(way), GroundPoint { x: 0, z: 1 });
        for _ in 0..60 {
            c.walk(player.index, &mut engine, 1. / 60.);
            let p = at(&engine);
            let p = Vec2::new((p.x - from.x) as f32, (p.z - from.z) as f32) + c.off;
            assert!(p.perp_dot(way).abs() < 0.01 && c.off.abs().max_element() <= 0.51);
        }
        let p = at(&engine);
        let gone = Vec2::new((p.x - from.x) as f32, (p.z - from.z) as f32) + c.off;
        assert!((gone.length() - STEPS_PER_SECOND as f32).abs() < 0.05, "{gone}");
        // Against the stone in the middle from the south, aslant.
        assert!(engine.relocate_debug(&id, GroundPoint { x: -4, z: -15 }, &c.area).unwrap());
        c.off = Vec2::ZERO;
        c.heading = Some(Vec2::new(0.6, -0.8));
        for _ in 0..40 {c.walk(player.index, &mut engine, 1. / 60.);}
        let p = at(&engine);
        assert!(p.x > 0 && p.z > -22 && c.area.open(p), "{p:?}");
    }
}
