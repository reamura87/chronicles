//! Versioned local preview sessions. Only domain data and stable IDs cross
//! the boundary. Rendering entities and already delivered events stay local.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const DIRECT: &str = "chronicles-player-v3";
const V2: &str = "chronicles-player-v2";
const DIRECT_V1: &str = "chronicles-player-v1";
const FORMAT: &str = "chronicles-preview-v2";
const LEGACY: &str = "chronicles-preview-v1";
const MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Resource)]
pub(super) struct Slot {
    pub directory: PathBuf,
    pub message: String,
}

impl Default for Slot {
    fn default() -> Self {
        Self { directory: PathBuf::from("saves"), message: String::new() }
    }
}

fn path(world: &World) -> PathBuf {
    let name = if world.contains_resource::<direct::Control>() {
        if terrain::LAND.0!=profile::SEED {
            return world.resource::<Slot>().directory.join(format!("player-{}.json",terrain::LAND.0));
        }
        "player.json"
    } else if market::enabled(&world.resource::<SimulationSession>().0) {
        "market.json"
    } else {
        "patrol.json"
    };
    world.resource::<Slot>().directory.join(name)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Session<E, V> {
    market_day: bool,
    engine: E,
    vision: V,
    selected: CharacterId,
    player: CharacterId,
    trip: Option<travel::Trip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    history: Option<identity::History>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    looks: Option<studio::Edits>,
    /// The expression seeds given in the studio. Everyone else has their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expressions: Option<talk::Seeds>,
    /// Who has tied up their hair, or let it down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hair: Option<figure::Hairdos>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    water: Option<hydro::Water>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earth: Option<terrain::Earth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paving: Option<terrain::Paving>,
    /// The village's minds. Saves from before Stage 33.6 meet a fresh village.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folk: Option<folk::Folk>,
    motor: Option<(GroundPoint, f64)>,
    #[serde(default)]
    wading: bool,
    speed: u8,
    remainder: f32,
    target: [f32; 3],
    distance: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    format: String,
    checksum: u64,
    payload: String,
}

// Detect accidental damage, not a signature or protection against editing.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

pub(super) fn encode(world: &World) -> Result<Vec<u8>, &'static str> {
    let engine = &world.resource::<SimulationSession>().0;
    let rig = world.resource::<CameraRig>();
    let actor = |i: usize| RESIDENTS.get(i).map(|r| CharacterId::from(r.id)).ok_or("Unknown resident");
    let data = Session {
        market_day: market::enabled(engine),
        engine,
        vision: world.resource::<PreviewVision>(),
        selected: actor(world.resource::<ResidentSelection>().0)?,
        player: actor(world.resource::<market::Player>().index)?,
        history: world.get_resource::<direct::Control>().map(|c| c.history),
        looks: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<studio::Edits>())
            .filter(|e|!e.0.is_empty()).cloned(),
        expressions: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<talk::Seeds>())
            .filter(|s|!s.is_empty()).cloned(),
        hair: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<figure::Hairdos>())
            .filter(|h|!h.0.is_empty()).cloned(),
        water:world.get_resource::<direct::Control>().map(|c|c.water.clone()),
        earth:world.get_resource::<direct::Control>().map(|c|&c.earth)
            .filter(|v|!v.empty()).cloned(),
        paving:world.get_resource::<direct::Control>().map(|c|&c.paving)
            .filter(|v|!v.0.is_empty()).cloned(),
        folk: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<folk::Folk>()).cloned(),
        motor: world.get_resource::<direct::Control>().map(|c| (c.direction, c.fraction)),
        wading: world.get_resource::<direct::Control>().is_some_and(|c|
            engine.world().spatial_state(&direct::actor(world.resource::<market::Player>().index))
                .is_some_and(|s|s.position().x.abs().max(s.position().z.abs())<=terrain::LIMIT && !c.area.open(s.position()) && !c.on_sea(s.position()))),
        trip: Some(world.resource::<market::Player>().trip),
        speed: world.resource::<SimulationSpeed>().0.max(1),
        remainder: world.resource::<TickAccumulator>().0,
        target: rig.target.to_array(),
        distance: rig.distance,
    };
    let payload = serde_json::to_string(&data).map_err(|_| "Cannot encode world")?;
    let bytes = serde_json::to_vec(&Envelope {
        format: if data.motor.is_some() { DIRECT } else { FORMAT }.into(), checksum: checksum(payload.as_bytes()), payload,
    }).map_err(|_| "Cannot encode session")?;
    if bytes.len() > MAX_BYTES { return Err("Save too large"); }
    Ok(bytes)
}

fn write_slot(destination: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(directory) = destination.parent() {
        fs::create_dir_all(directory)?;
    }
    // Use the same filesystem for replacement. Never truncate the live slot.
    let scratch = destination.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = OpenOptions::new().create_new(true).write(true).open(&scratch)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&scratch, destination));
    if result.is_err() { let _ = fs::remove_file(&scratch); }
    result
}

fn save(world: &World) -> Result<(), &'static str> {
    let bytes = encode(world)?;
    write_slot(&path(world), &bytes).map_err(|_| "Save failed")
}

fn read_slot(world: &World) -> Result<Vec<u8>, &'static str> {
    let file = File::open(path(world)).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => "No save yet",
        _ => "Cannot open save",
    })?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|_| "Read failed")?;
    if bytes.len() > MAX_BYTES { return Err("Save too large"); }
    Ok(bytes)
}

fn restore(world: &mut World, bytes: &[u8]) -> Result<(), &'static str> {
    let envelope: Envelope = serde_json::from_slice(bytes).map_err(|_| "Invalid save")?;
    let direct_mode = matches!(envelope.format.as_str(), DIRECT | V2 | DIRECT_V1);
    if !direct_mode && envelope.format != FORMAT && envelope.format != LEGACY { return Err("Unsupported version"); }
    if envelope.checksum != checksum(envelope.payload.as_bytes()) { return Err("Damaged save"); }
    let mut data: Session<SimulationEngine, PreviewVision> =
        serde_json::from_str(&envelope.payload).map_err(|_| "Invalid session")?;
    if direct_mode != world.contains_resource::<direct::Control>() {
        return Err("Wrong scenario");
    }
    let day_ticks=world.resource::<SimulationSession>().0.ticks_per_day();
    if direct_mode && day_ticks==DAY && data.engine.ticks_per_day()==needs::MARKET_DAY_TICKS {
        data.engine.rescale_day(DAY).ok_or("Invalid calendar")?;
        if let Some(w)=&mut data.water {
            w.clock=w.clock.checked_mul(u64::from(DAY/needs::MARKET_DAY_TICKS)).ok_or("Invalid weather clock")?;
            w.since=w.clock;
        }
    }
    if data.market_day != market::enabled(&world.resource::<SimulationSession>().0)
        || data.market_day != market::enabled(&data.engine)
        || data.engine.ticks_per_day() != day_ticks
    {
        return Err("Wrong scenario");
    }
    if !matches!(data.speed, 1 | 2 | 4) || !(0.0..TICK_SECONDS).contains(&data.remainder)
        || !(5.0..=28.0).contains(&data.distance)
        || !data.target.iter().all(|n| n.is_finite())
    {
        return Err("Invalid controls");
    }
    let state = data.engine.world();
    if state.characters.len() != RESIDENTS.len() { return Err("Wrong population"); }
    for resident in &RESIDENTS {
        let id = CharacterId::from(resident.id);
        if !state.characters.contains_key(&id) || state.spatial_state(&id).is_none()
            || (data.market_day && state.resources.balance(&id).is_none())
        {
            return Err("Missing resident data");
        }
    }
    let index = |id: &CharacterId| RESIDENTS.iter().position(|r| r.id == id.0).ok_or("Unknown resident");
    let player = index(&data.player)?;
    let selected = index(&data.selected)?;
    if let Some(edits)=&data.looks
        && (envelope.format!=DIRECT || edits.0.iter().any(|(id,v)|index(id).is_err() || v.iter().any(|&x|x>100))) {
        return Err("Invalid appearance");
    }
    if let Some(seeds)=&data.expressions
        && (envelope.format!=DIRECT || seeds.who().any(|id|index(id).is_err())) {
        return Err("Invalid expressions");
    }
    if let Some(hair)=&data.hair
        && (envelope.format!=DIRECT || hair.0.iter().any(|id|index(id).is_err())) {
        return Err("Invalid hair");
    }
    if let Some(layer)=&data.paving
        && (envelope.format!=DIRECT || !layer.valid()) {return Err("Invalid paving");}
    let history = match (envelope.format.as_str(), data.history) {
        (DIRECT | V2, Some(h)) if h.valid(player) => h,
        (DIRECT_V1, None) if player == 0 => identity::History::default(),
        (FORMAT | LEGACY, None) => identity::History::default(),
        _ => return Err("Invalid player history"),
    };
    let trip = match (envelope.format.as_str(), data.trip) {
        (LEGACY, None) => travel::Trip::Auto,
        (FORMAT | DIRECT | V2 | DIRECT_V1, Some(trip)) if trip.valid(&data.engine, player) => trip,
        _ => return Err("Invalid destination"),
    };
    if data.earth.is_some() && envelope.format!=DIRECT {return Err("Wrong earthworks scenario");}
    if data.water.is_some() && envelope.format!=DIRECT {return Err("Wrong water scenario");}
    if data.folk.is_some() && envelope.format!=DIRECT {return Err("Wrong village scenario");}
    let village = match data.folk {
        Some(village) => Some(village.restored()?),
        None if world.contains_resource::<folk::Folk>() => Some(folk::Folk::new(&data.engine)),
        None => None,
    };
    let mut water=data.water.unwrap_or_default();
    water.upgrade();
    if !water.valid() {return Err("Invalid water balance");}
    let earth=data.earth.unwrap_or_default();
    if !earth.valid() {return Err("Invalid earthworks");}
    let removed=state.harvest.removed();
    if !direct_mode && !removed.is_empty() {return Err("Wrong harvest scenario");}
    let mut rebuilt=None;
    if let Some(control) = world.get_resource::<direct::Control>() {
        let catalog=gathering::catalog();
        if !removed.difference(&catalog).all(|&id| {
            if water.ecology.established(id) || planet::natural(id){return true;}
            let key=terrain::chunk(scene_units(id.x),scene_units(id.z));
            (-terrain::CHUNKS..terrain::CHUNKS).contains(&key.0)
                && (-terrain::CHUNKS..terrain::CHUNKS).contains(&key.1)
                && terrain::LAND.anchors(key.0,key.1).iter().any(|p|p.id()==id)
        }) {return Err("Unknown harvest site");}
        if !water.ecology.valid(&catalog) {return Err("Invalid ecosystem");}
        let area=direct::area(removed,&earth,&water);
        let (direction, fraction) = data.motor.ok_or("Missing movement")?;
        let p = state.spatial_state(&data.player).ok_or("Missing player")?.position();
        if !planet::bounds().open(p) || p.x==planet::EAST {return Err("Outside planet");}
        let allowed=if p.x.abs().max(p.z.abs())>terrain::LIMIT || control.on_sea(p) {
            true
        }else if data.wading {
            !area.open(p) && water.clock>0 && direct::navigation(removed,&earth,None).open(p)
        }else {area.open(p)};
        if !data.market_day || trip != travel::Trip::Hold || !allowed
            || direction.x.unsigned_abs() > 1 || direction.z.unsigned_abs() > 1
            || !(0.0..1.0).contains(&fraction)
        {
            return Err("Invalid player movement");
        }
        rebuilt=Some(area);
    } else if data.motor.is_some() { return Err("Wrong controls"); }
    // No fallible work after this point. Restore between frames, before
    // visual sync, without advancing the loaded clock or duplicating input.
    if let Some((direction, fraction)) = data.motor {
        let mut control = world.resource_mut::<direct::Control>();
        control.area=rebuilt.expect("validated direct movement");
        control.origin=planet::origin(state.spatial_state(&data.player).expect("validated player").position());
        control.fast=0;
        control.removed=removed.clone();
        control.sites=gathering::catalog();
        control.sites.extend(water.ecology.mature());
        control.sites.extend(removed.iter().copied().filter(|id|water.ecology.established(*id)));
        control.action=default();
        control.water=water;
        control.nearby=None;
        control.refresh_trees(state.spatial_state(&data.player).expect("validated player").position());
        control.motion=default();
        control.earth=earth;
        control.aim=None;
        control.paving=data.paving.unwrap_or_default();
        control.trail=None;
        control.pending = None;
        control.history = history;
        control.direction = direction;
        control.fraction = fraction;
    }
    world.insert_resource(data.looks.unwrap_or_default());
    world.insert_resource(data.expressions.unwrap_or_default());
    world.insert_resource(data.hair.unwrap_or_default());
    if let Some(village) = village {
        world.insert_resource(village);
    }
    world.insert_resource(SimulationSession(data.engine));
    world.insert_resource(data.vision);
    world.insert_resource(ResidentSelection(selected));
    world.insert_resource(market::Player { index: player, trip, feedback: String::new() });
    world.insert_resource(SimulationSpeed(data.speed));
    world.insert_resource(TickAccumulator(data.remainder));
    world.insert_resource(CameraRig { target: Vec3::from_array(data.target), distance: data.distance });
    Ok(())
}

pub(super) fn ordinary_frame(keys: Res<ButtonInput<KeyCode>>) -> bool {
    !keys.just_pressed(KeyCode::F5) && !keys.just_pressed(KeyCode::F9)
}

pub(super) fn handle(world: &mut World) {
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let message = if keys.just_pressed(KeyCode::F9) {
        read_slot(world).and_then(|bytes| restore(world, &bytes)).map(|()| "Loaded")
    } else if keys.just_pressed(KeyCode::F5) {
        save(world).map(|()| "Saved")
    } else {
        return;
    };
    let tick = world.resource::<SimulationSession>().0.tick();
    let status = match message {
        Ok(label) => format!("{label} at tick {tick}"),
        Err(error) => error.to_owned(),
    };
    world.resource_mut::<Slot>().message = status;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_water_resumes_on_the_same_fixed_tick() {
        let mut app=crate::tests::direct_app();
        let p=hydro::world::preview();
        app.world_mut().resource_mut::<SimulationSession>().0
            .relocate_debug(&direct::actor(0),p,&planet::bounds()).unwrap();
        crate::tests::keys(&mut app,&[KeyCode::F12],500);
        let saved=encode(app.world()).unwrap();
        let q=IVec2::new(p.x.div_euclid(10),p.z.div_euclid(10));
        let ledger=|a:&App|a.world().resource::<direct::Control>().water.lod.clone();
        let original=ledger(&app);
        assert!(original.here(q).is_some());
        crate::tests::frame(&mut app,2000);
        let expected=ledger(&app);
        assert_ne!(original,expected);
        restore(app.world_mut(),&saved).unwrap();
        assert_eq!(ledger(&app),original);
        crate::tests::frame(&mut app,2000);
        assert_eq!(ledger(&app),expected);
    }

    #[test]
    fn v1_migrates_to_auto_and_mismatched_destinations_are_rejected_before_swap() {
        let mut app = crate::tests::market_app();
        let current = encode(app.world()).unwrap();
        let mut envelope: Envelope = serde_json::from_slice(&current).unwrap();
        let mut data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        data.as_object_mut().unwrap().remove("trip");
        envelope.format = LEGACY.into();
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert_eq!(current, encode(app.world()).unwrap());
        data["trip"] = serde_json::json!({"Market":{"price":3}});
        envelope.format = FORMAT.into();
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert_eq!(restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()),
            Err("Invalid destination"));
        assert_eq!(current, encode(app.world()).unwrap());
    }

    #[test]
    fn player_v1_migrates_but_v2_requires_consistent_history() {
        let mut app = crate::tests::direct_app();
        let before = encode(app.world()).unwrap();
        let mut envelope: Envelope = serde_json::from_slice(&before).unwrap();
        let mut data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        data.as_object_mut().unwrap().remove("history");
        // Preview v1 predates the basin. Restoring it must recreate seed water.
        data.as_object_mut().unwrap().remove("water");
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert_eq!(restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()),
            Err("Invalid player history"));
        envelope.format = DIRECT_V1.into();
        restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert_eq!(encode(app.world()).unwrap(), before);
        envelope.format = DIRECT.into();
        data["history"] = serde_json::json!({"last":"Voluntary","disabled":false});
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert_eq!(restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()),
            Err("Invalid player history"));
        assert_eq!(encode(app.world()).unwrap(), before);
    }

    #[test]
    fn expression_seeds_are_saved_and_older_saves_leave_everyone_with_their_own() {
        use chronicles_mind::dialogue::perform::Cue;
        let mut app = crate::tests::direct_app();
        let older = encode(app.world()).unwrap();
        assert!(!String::from_utf8_lossy(&older).contains("expressions"));
        let mut seeds = talk::Seeds::default();
        seeds.give(&direct::actor(1), 7, Cue::Smile, 482_913);
        app.insert_resource(seeds.clone());
        let saved = encode(app.world()).unwrap();
        restore(app.world_mut(), &older).unwrap();
        assert!(app.world().resource::<talk::Seeds>().is_empty());
        restore(app.world_mut(), &saved).unwrap();
        assert_eq!(*app.world().resource::<talk::Seeds>(), seeds);
        // Damaged ones are refused, and what is open stays as it was.
        let mut envelope: Envelope = serde_json::from_slice(&saved).unwrap();
        let data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        let sena = RESIDENTS[1].id;
        for (bad, why) in [
            (serde_json::json!({"chr_stranger":{"smile":1}}), "Invalid expressions"),
            (serde_json::json!({sena:{"smile":1_000_000}}), "Invalid session"),
            (serde_json::json!({sena:{"gloating":1}}), "Invalid session"),
        ] {
            let mut damaged = data.clone();
            damaged["expressions"] = bad;
            envelope.payload = serde_json::to_string(&damaged).unwrap();
            envelope.checksum = checksum(envelope.payload.as_bytes());
            assert_eq!(restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()), Err(why));
            assert_eq!(*app.world().resource::<talk::Seeds>(), seeds);
        }
    }

    #[test]
    fn who_has_tied_up_their_hair_is_saved_and_strangers_are_refused() {
        let mut app = crate::tests::direct_app();
        let older = encode(app.world()).unwrap();
        assert!(!String::from_utf8_lossy(&older).contains("hair"));
        let tied = figure::Hairdos([direct::actor(2)].into());
        app.insert_resource(tied.clone());
        let saved = encode(app.world()).unwrap();
        restore(app.world_mut(), &older).unwrap();
        assert!(app.world().resource::<figure::Hairdos>().0.is_empty());
        restore(app.world_mut(), &saved).unwrap();
        assert_eq!(*app.world().resource::<figure::Hairdos>(), tied);
        let mut envelope: Envelope = serde_json::from_slice(&saved).unwrap();
        let mut data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        data["hair"] = serde_json::json!(["chr_stranger"]);
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert_eq!(restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()), Err("Invalid hair"));
        assert_eq!(*app.world().resource::<figure::Hairdos>(), tied);
    }

    #[test]
    fn the_village_is_saved_with_the_player_world_and_old_saves_meet_a_fresh_one() {
        let mut app = crate::tests::direct_app();
        let fresh = folk::Folk::new(&app.world().resource::<SimulationSession>().0);
        app.world_mut().insert_resource(fresh.clone());
        app.world_mut().resource_mut::<direct::Control>().water.mode = weather::Pattern::Cyclone;
        for _ in 0..60 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(500));
            app.update();
        }
        let lived = |app: &App| serde_json::to_string(app.world().resource::<folk::Folk>()).unwrap();
        let storm = lived(&app);
        assert_ne!(storm, serde_json::to_string(&fresh).unwrap());
        let saved = encode(app.world()).unwrap();
        restore(app.world_mut(), &saved).unwrap();
        assert_eq!(encode(app.world()).unwrap(), saved);
        assert_eq!(lived(&app), storm);

        let mut envelope: Envelope = serde_json::from_slice(&saved).unwrap();
        let mut data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        // Two residents cannot share one mind. Nothing is swapped.
        let mut damaged = data.clone();
        damaged["folk"]["minds"][1] = damaged["folk"]["minds"][0].clone();
        envelope.payload = serde_json::to_string(&damaged).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert_eq!(restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()), Err("Invalid village"));
        assert_eq!(encode(app.world()).unwrap(), saved);
        // A save from before the village meets the village as it began.
        data.as_object_mut().unwrap().remove("folk");
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()).unwrap();
        let engine = &app.world().resource::<SimulationSession>().0;
        assert_eq!(lived(&app), serde_json::to_string(&folk::Folk::new(engine)).unwrap());
    }
}
