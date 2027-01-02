//! Versioned local preview sessions. Only domain data and stable IDs cross
//! the boundary. Rendering entities and already delivered events stay local.
use super::*;
use chronicles_core::harvest::NodeId;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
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
    /// Automatically persist world memories/state to this world's save file.
    /// Default `false` so deterministic unit tests never touch disk unexpectedly.
    pub autosave: bool,
    /// Set when conversation memories/topics/bonds change and need flushing to disk.
    pub dirty: bool,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            directory: PathBuf::from("saves"),
            message: String::new(),
            autosave: false,
            dirty: false,
        }
    }
}

fn path(world: &World) -> PathBuf {
    let name = if world.contains_resource::<direct::Control>() {
        if let Some(r) = world.get_resource::<roster::Roster>()
            && r.procedural
        {
            return world
                .resource::<Slot>()
                .directory
                .join(format!("world-{}.json", r.world_seed));
        }
        if terrain::land().0!=profile::SEED {
            return world.resource::<Slot>().directory.join(format!("player-{}.json",terrain::land().0));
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_night: Option<first_night::Saved>,
    market_day: bool,
    engine: E,
    vision: V,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    maps: Option<planet::atlas::journal::Journal>,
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
    /// The voices given there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    voices: Option<talk::Voices>,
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
    /// Procedural village buildings & active construction sites (Stage 37).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    buildings: Option<chronicles_build::VillageLedger>,
    /// The world has a town. Its streets, walls and bridges are drawn anew from
    /// the seed. Older saves have a few houses only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    town: bool,
    /// Trees and rocks that went where people built. Nothing grows there again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    cleared: BTreeSet<NodeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wood: Option<timber::Kept>,
    /// Horses and carriages, and which one the player sits on. Older saves
    /// find new ones in the streets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rides: Option<ride::Kept>,
    /// Procedural world resident roster (omitted in classic `--debug-001` saves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    roster: Option<roster::Roster>,
    motor: Option<(GroundPoint, f64)>,
    #[serde(default)]
    wading: bool,
    #[serde(default)]
    below_ground: bool,
    #[serde(default)]
    cave_level: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    floors: Vec<build::aloft::Saved>,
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

// Capture one consistent tick. The engine is not Clone and has transient
// event queues. Freeze its serializable view once and embed it verbatim.
type Snapshot = Session<Box<serde_json::value::RawValue>, Box<serde_json::value::RawValue>>;

fn capture(world: &World) -> Result<Snapshot, &'static str> {
    let engine = &world.resource::<SimulationSession>().0;
    let rig = world.resource::<CameraRig>();
    let active_roster = world
        .get_resource::<roster::Roster>()
        .filter(|r| r.procedural && world.contains_resource::<direct::Control>())
        .cloned();
    let actor = |i: usize| -> Result<CharacterId, &'static str> {
        if let Some(r) = &active_roster {
            r.entries.get(i).map(|e| e.id.clone()).ok_or("Unknown resident")
        } else {
            RESIDENTS.get(i).map(|r| CharacterId::from(r.id)).ok_or("Unknown resident")
        }
    };
    let direct = world.get_resource::<direct::Control>();
    let night = world.get_resource::<timber::Timber>().is_some_and(|t| t.night.is_some());
    let wood = world.get_resource::<timber::Timber>().filter(|_| direct.is_some())
        .and_then(timber::Kept::capture);
    let data = Session {
        town: direct.is_some() && active_roster.is_some()
            && world.get_resource::<build::Village>().is_some_and(|v| v.town.is_some()),
        cleared: direct.filter(|_| !night).map_or_else(BTreeSet::new, |c| {
            c.removed.iter().copied()
                .filter(|id| !c.sites.contains(id)
                    && !engine.world().harvest.removed().contains(id)
                    && !wood.as_ref().is_some_and(|w| w.wood.felled.contains(id)))
                .collect()
        }),
        wood,
        market_day: market::enabled(engine),
        engine: serde_json::value::to_raw_value(engine).map_err(|_| "Cannot encode world")?,
        vision: serde_json::value::to_raw_value(world.resource::<PreviewVision>())
            .map_err(|_| "Cannot encode vision")?,
        maps: world.get_resource::<planet::atlas::journal::Journal>()
            .filter(|maps| direct.is_some() && !maps.is_empty()).cloned(),
        selected: actor(world.resource::<ResidentSelection>().0)?,
        player: actor(world.resource::<market::Player>().index)?,
        history: world.get_resource::<direct::Control>().map(|c| c.history),
        looks: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<studio::Edits>())
            .filter(|e|!e.0.is_empty()).cloned(),
        expressions: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<talk::Seeds>())
            .filter(|s|!s.is_empty()).cloned(),
        voices: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<talk::Voices>())
            .filter(|v|!v.is_empty()).cloned(),
        hair: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<figure::Hairdos>())
            .filter(|h|!h.0.is_empty()).cloned(),
        water:world.get_resource::<direct::Control>().map(|c|c.water.clone()),
        earth:world.get_resource::<direct::Control>().map(|c|&c.earth)
            .filter(|v|!v.empty()).cloned(),
        paving:world.get_resource::<direct::Control>().map(|c|&c.paving)
            .filter(|v|!v.0.is_empty()).cloned(),
        folk: world.get_resource::<direct::Control>().and_then(|_|world.get_resource::<folk::Folk>()).cloned(),
        buildings: world.get_resource::<direct::Control>()
            .and_then(|_| world.get_resource::<build::Village>())
            .filter(|v| !v.ledger.is_empty())
            .map(|v| v.ledger.clone()),
        first_night: world.get_resource::<timber::Timber>().and_then(first_night::Saved::capture),
        rides: world.get_resource::<ride::Stable>().and_then(ride::Kept::capture),
        roster: active_roster,
        motor: world.get_resource::<direct::Control>().map(|c| (c.direction, c.fraction)),
        floors:direct.map_or_else(Vec::new,direct::Control::saved_floors),
        cave_level: world.get_resource::<direct::Control>().and_then(|c|c.cave).map_or(0,|v|v.level),
        below_ground: world.get_resource::<direct::Control>().is_some_and(|c|c.cave.is_some()),
        wading: world.get_resource::<direct::Control>().is_some_and(|c|
            engine.world().spatial_state(&direct::actor(world.resource::<market::Player>().index))
                .is_some_and(|s|s.position().x.abs().max(s.position().z.abs())<=terrain::LIMIT && !c.area.open(s.position()) && !c.on_sea(s.position()))),
        trip: Some(world.resource::<market::Player>().trip),
        speed: world.resource::<SimulationSpeed>().0.max(1),
        remainder: world.resource::<TickAccumulator>().0,
        target: rig.target.to_array(),
        distance: rig.distance,
    };
    Ok(data)
}

pub(super) fn encode(world: &World) -> Result<Vec<u8>, &'static str> {
    encode_snapshot(capture(world)?)
}

fn encode_snapshot(data: Snapshot) -> Result<Vec<u8>, &'static str> {
    let payload = serde_json::to_string(&data).map_err(|_| "Cannot encode world")?;
    let bytes = serde_json::to_vec(&Envelope {
        format: if data.motor.is_some() { DIRECT } else { FORMAT }.into(), checksum: checksum(payload.as_bytes()), payload,
    }).map_err(|_| "Cannot encode session")?;
    if bytes.len() > MAX_BYTES { return Err("Save too large"); }
    Ok(bytes)
}

pub(super) fn write_slot(destination: &Path, bytes: &[u8]) -> std::io::Result<()> {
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

/// Serialize the large village, water and memory records, checksum and
/// sync the file away from Update. Only one writer can ever own a slot.
#[derive(Resource)]
struct Saving(bevy::tasks::Task<Result<(), &'static str>>);

fn autosave(world: &mut World) -> Result<(), &'static str> {
    if world.contains_resource::<Saving>() {
        // A later edit is still dirty. Capture it after the current write.
        return Ok(());
    }
    if let Some(pool) = bevy::tasks::IoTaskPool::try_get() {
        let data = capture(world)?;
        let destination = path(world);
        world.insert_resource(Saving(pool.spawn(async move {
            let bytes = encode_snapshot(data)?;
            write_slot(&destination, &bytes).map_err(|_| "Save failed")
        })));
    } else {
        save(world)?;
    }
    world.resource_mut::<Slot>().dirty = false;
    Ok(())
}

// Ordinary frames call this only for finished tasks. Explicit reads, reset,
// manual save and exit must never race the atomic file replacement.
fn settle(world: &mut World) {
    if let Some(Saving(task)) = world.remove_resource::<Saving>()
        && let Err(error) = bevy::tasks::block_on(task)
    {
        warn!("save: autosave failed ({error})");
        world.resource_mut::<Slot>().message = error.to_owned();
    }
}

fn read_slot(world: &World) -> Result<Vec<u8>, &'static str> {
    read_file(&path(world))
}

fn read_file(file: &Path) -> Result<Vec<u8>, &'static str> {
    let file = File::open(file).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => "No save yet",
        _ => "Cannot open save",
    })?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|_| "Read failed")?;
    if bytes.len() > MAX_BYTES { return Err("Save too large"); }
    Ok(bytes)
}

pub(super) fn restore(world: &mut World, bytes: &[u8]) -> Result<(), &'static str> {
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
    if data.roster.is_some() && envelope.format != DIRECT {
        return Err("Wrong roster scenario");
    }
    let active_roster = match data.roster {
        Some(r) if r.valid(&data.engine) => r,
        Some(_) => return Err("Invalid roster"),
        None => roster::Roster::classic(),
    };
    if terrain::solo() != data.first_night.is_some() { return Err("Wrong scenario"); }
    if let Some(n) = &data.first_night {
        if !n.valid() || active_roster.entries.len()!=1 || active_roster.world_seed!=terrain::land().0 {
            return Err("Invalid first night");
        }
    }
    let saved_vendor = active_roster
        .entries
        .iter()
        .find(|e| e.role == roster::LifeRole::Merchant)
        .or_else(|| {
            (!active_roster.procedural && active_roster.entries.len() > 2)
                .then(|| &active_roster.entries[2])
        })
        .map(|e| &e.id);
    let saved_market = saved_vendor.is_some_and(|s| data.engine.world().resources.stall(s).is_some());
    if data.market_day != market::enabled(&world.resource::<SimulationSession>().0)
        || data.market_day != saved_market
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
    if state.characters.len() != active_roster.entries.len() { return Err("Wrong population"); }
    for resident in &active_roster.entries {
        let id = &resident.id;
        if !state.characters.contains_key(id) || state.spatial_state(id).is_none()
            || (data.market_day && state.resources.balance(id).is_none())
        {
            return Err("Missing resident data");
        }
    }
    let index = |id: &CharacterId| {
        active_roster
            .entries
            .iter()
            .position(|r| &r.id == id)
            .ok_or("Unknown resident")
    };
    if let Some(maps) = &data.maps
        && (!direct_mode || !maps.valid(&active_roster))
    {
        return Err("Invalid map journal");
    }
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
    if let Some(voices)=&data.voices
        && (envelope.format!=DIRECT || voices.who().any(|id|index(id).is_err())) {
        return Err("Invalid voices");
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
        (FORMAT | DIRECT | V2 | DIRECT_V1, Some(trip))
            if (data.first_night.is_some() && trip == travel::Trip::Hold)
                || trip.valid_in(&data.engine, player, saved_market, &data.player) =>
        {
            trip
        }
        _ => return Err("Invalid destination"),
    };
    if data.earth.is_some() && envelope.format!=DIRECT {return Err("Wrong earthworks scenario");}
    if data.water.is_some() && envelope.format!=DIRECT {return Err("Wrong water scenario");}
    if data.folk.is_some() && envelope.format!=DIRECT {return Err("Wrong village scenario");}
    if data.buildings.is_some() && envelope.format!=DIRECT {return Err("Wrong building scenario");}
    let buildings_ledger = data.buildings.unwrap_or_default();
    if !buildings_ledger.valid() || !build::survey::valid(&buildings_ledger.district) {
        return Err("Invalid buildings");
    }
    if !build::warehouse::valid(&buildings_ledger, &data.engine) {
        return Err("Invalid warehouse");
    }
    let mut building_obstacles = buildings_ledger.walk_obstacles();
    let mut rails = Vec::new();
    for (_, pen) in data.engine.pastures().filter(|(_, p)| p.fenced()) {
        rails.extend(build::farm::yard_walls(pen));
    }
    building_obstacles.extend_from_slice(&rails);
    let village = match data.folk {
        Some(village) => {
            planet::atlas::journal::caravan::validate(&village, &active_roster, &data.engine)?;
            if !village.company.valid(&data.engine) || active_roster.entries.iter().any(|e| {
                let Some(p) = village.company.post(&e.id) else {return false};
                if !planet::bounds().bounds.contains(p) {return true;}
                if village.company.role(&e.id) != Some(chronicles_sim::company::Role::CaveMiner) {
                    return false;
                }
                let Some(cave) = followers::entrance(p) else {return true};
                village.company.level(&e.id).is_some_and(|level| {
                    level >= cave::FLOORS || !state.spatial_state(&e.id)
                        .is_some_and(|s| cave.layer(level).fits(s.position()))
                })
            }) {
                return Err("Invalid company");
            }
            Some(village.restored(active_roster.entries.len())?)
        }
        None if world.contains_resource::<folk::Folk>() && !active_roster.procedural => {
            Some(folk::Folk::new(&data.engine))
        }
        None => None,
    };
    let mut water=data.water.unwrap_or_default();
    water.upgrade();
    if !water.valid() {return Err("Invalid water balance");}
    let earth=data.earth.unwrap_or_default();
    if !earth.valid() {return Err("Invalid earthworks");}
    let mut all_removed=state.harvest.removed().clone();
    if let Some(n)=&data.first_night {all_removed.extend(n.wood.felled.iter().chain(&n.mined).copied());}
    if (data.town || data.wood.is_some() || !data.cleared.is_empty())
        && (envelope.format!=DIRECT || data.first_night.is_some()) {return Err("Wrong town scenario");}
    if data.town && (!active_roster.procedural || active_roster.world_seed!=terrain::land().0) {
        return Err("Wrong town");
    }
    if let Some(w)=&data.wood {
        if !w.wood.valid() {return Err("Invalid wood");}
        all_removed.extend(w.wood.felled.iter().copied());
    }
    all_removed.extend(data.cleared.iter().copied());
    let removed=&all_removed;
    // The same town still stands, or it is drawn again.
    let town = data.town.then(|| {
        let now = world.get_resource::<roster::Roster>();
        let same = now.is_some_and(|r| r.procedural
            && (r.world_seed, r.era, r.culture)
                == (active_roster.world_seed, active_roster.era, active_roster.culture));
        world.get_resource::<build::Village>().filter(|_| same)
            .and_then(|v| Some((v.town.clone()?, v.bridges.clone())))
            .unwrap_or_else(|| {
                active_roster.activate();
                let new = build::town::again(
                    active_roster.world_seed, active_roster.era, active_roster.culture);
                if let Some(r) = now { r.activate(); }
                new
            })
    });
    if let Some((town, bridges)) = &town {
        building_obstacles.extend(town.obstacles());
        for b in bridges { water.decks.extend(b.tiles()); }
    }
    if !direct_mode && !removed.is_empty() {return Err("Wrong harvest scenario");}
    if !state.harvest.mined_sites().all(|(id,m)|cave::valid_deposit(id,m)) {return Err("Invalid mineral site");}
    if !data.below_ground && data.cave_level!=0 {return Err("Invalid cave level");}
    let underground = if data.below_ground {
        let pos = state
            .spatial_state(&data.player)
            .ok_or("Missing miner")?
            .position();
        Some(
            cave::Cave::restore(pos, data.cave_level)
                .filter(|_| direct_mode)
                .ok_or("Invalid cave position")?,
        )
    } else {
        None
    };
    let mut occupants = std::collections::BTreeMap::new();
    if !data.floors.is_empty() && (!direct_mode || !world.contains_resource::<build::Village>()) {
        return Err("Missing building for resident");
    }
    let mut rebuilt=None;
    if let Some(control) = world.get_resource::<direct::Control>() {
        let catalog=gathering::catalog();
        if !removed.difference(&catalog).all(|&id| {
            if water.ecology.established(id) || planet::saved_tree(id){return true;}
            let key=terrain::chunk(scene_units(id.x),scene_units(id.z));
            (-terrain::CHUNKS..terrain::CHUNKS).contains(&key.0)
                && (-terrain::CHUNKS..terrain::CHUNKS).contains(&key.1)
                && terrain::land()
                    .anchors(key.0, key.1)
                    .iter()
                    .any(|p| p.id() == id)
        }) {
            return Err("Unknown harvest site");
        }
        if !water.ecology.valid(&catalog) {
            return Err("Invalid ecosystem");
        }
        let area = direct::area_with_buildings(removed, &earth, &water, &building_obstacles);
        for saved in data.floors {
            let i = index(&saved.who)?;
            let rec = buildings_ledger
                .buildings
                .get(&saved.house)
                .filter(|b| b.is_complete())
                .ok_or("Invalid upper floor")?;
            let pos = state
                .spatial_state(&saved.who)
                .ok_or("Missing resident upstairs")?
                .position();
            let a = saved
                .restore(i, &rec.blueprint, pos, &area)
                .ok_or("Invalid stair position")?;
            if occupants.insert(i, a).is_some() || (i == player && underground.is_some()) {
                return Err("Conflicting floor positions");
            }
        }
        let (direction, fraction) = data.motor.ok_or("Missing movement")?;
        let p = state
            .spatial_state(&data.player)
            .ok_or("Missing player")?
            .position();
        if !planet::bounds().open(p) || p.x == planet::EAST {
            return Err("Outside planet");
        }
        let allowed = if occupants.contains_key(&player)
            || p.x.abs().max(p.z.abs()) > terrain::LIMIT
            || control.on_sea(p)
        {
            true
        }else if data.wading {
            !area.open(p) && water.clock>0 && direct::navigation_with_buildings(removed,&earth,None,&building_obstacles).open(p)
        }else {area.open(p) || build::way_out(&area,&building_obstacles,p).is_some()};
        if (!data.market_day && data.first_night.is_none()) || trip != travel::Trip::Hold || !allowed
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
        control.building_obstacles=building_obstacles;
        control.remote.rebuild(&buildings_ledger);
        control.lanes =
            build::survey::lanes(town.as_ref().map(|(t, _)| t), &buildings_ledger.district);
        control.remote.index_walls(&rails);
        control.building_floors.clear();
        control.roofs.rebuild(&buildings_ledger);
        // Mirror the saved resident now. The first movement slice can
        // happen before the next environment tick, even after a long pause.
        control.wind=default();
        if let Some(f)=&village
            && let Some(p)=f.society.get(f.mind(player)) {
            if p.alive() {
                control.wind.ash=p.body.ash;
                control.wind.cold=p.body.cold;
                control.wind.hypothermia=p.body.cold.hypothermia(&f.society.rules.nature);
            } else {
                control.wind.froze=p.body.cold.collapsed && p.body.cold.critical>=f.society.rules.body.faint;
            }
        }
        control.aloft=None;
        control.occupants.clear();
        control.cave=underground;
        control.origin=planet::origin(state.spatial_state(&data.player).expect("validated player").position());
        control.fast=0;
        control.removed=removed.clone();
        control.sites=gathering::catalog();
        control.sites.extend(water.ecology.mature());
        control.sites.extend(
            removed
                .iter()
                .copied()
                .filter(|id| water.ecology.established(*id)),
        );
        control.sites.retain(|id| !data.cleared.contains(id));
        control.action = default();
        control.water = water;
        control.nearby = None;
        control.refresh_trees(
            state
                .spatial_state(&data.player)
                .expect("validated player")
                .position(),
        );
        control.motion = default();
        control.earth = earth;
        control.aim = None;
        control.paving = data.paving.unwrap_or_default();
        control
            .paving
            .1
            .extend(buildings_ledger.district.cells().filter_map(|(p, k)| {
                ((k.street() || k.gate()) && p.0.abs().max(p.1.abs()) < hydro::EXTENT).then_some(p)
            }));
        control.trail = None;
        control.pending = None;
        control.history = history;
        control.direction = direction;
        control.fraction = fraction;
        for a in occupants.values_mut() {
            a.anchor(
                &buildings_ledger.buildings[&a.building()].blueprint,
                &control,
            );
        }
        control.aloft = occupants.remove(&player).map(Box::new);
        control.occupants = occupants;
    }
    world.insert_resource(data.looks.unwrap_or_default());
    world.insert_resource(data.expressions.unwrap_or_default());
    world.insert_resource(data.voices.unwrap_or_default());
    world.insert_resource(data.hair.unwrap_or_default());
    if let Some(mut v) = world.get_resource_mut::<build::Village>() {
        let (town, bridges) = town.map_or_else(default, |(t, b)| (Some(t), b));
        v.replace_town(town, bridges);
        v.replace_ledger(buildings_ledger);
        v.rails = rails;
    }
    if let Some(mut f) = world.get_resource_mut::<fauna::Flock>() {
        f.mark_dirty();
    }
    if let Some(village) = village {
        world.insert_resource(village);
    }
    active_roster.activate();
    world.insert_resource(active_roster);
    if let Some(mut cast) = world.get_resource_mut::<figure::Cast>() {
        cast.invalidate();
    }
    if let Some(mut t)=world.get_resource_mut::<timber::Timber>() {t.reset_quarry();}
    if let Some(n) = data.first_night {
        timber::clear(world);
        n.restore(&mut world.resource_mut::<timber::Timber>());
    } else if direct_mode {
        timber::replace(world, data.wood);
    }
    ride::replace(world, data.rides);
    world.insert_resource(SimulationSession(data.engine));
    world.insert_resource(data.vision);
    world.insert_resource(data.maps.unwrap_or_default());
    world.insert_resource(ResidentSelection(selected));
    world.insert_resource(market::Player { index: player, trip, feedback: String::new(), closed: false });
    world.insert_resource(SimulationSpeed(data.speed));
    world.insert_resource(TickAccumulator(data.remainder));
    world.insert_resource(CameraRig { target: Vec3::from_array(data.target), distance: data.distance });
    talk::reset_transient(world);
    Ok(())
}

pub(super) fn ordinary_frame(keys: Res<ButtonInput<KeyCode>>) -> bool {
    !keys.just_pressed(KeyCode::F5) && !keys.just_pressed(KeyCode::F9)
}

/// What the file of a world says about it, without building it.
#[derive(Clone, Debug)]
pub(super) struct Found {
    pub file: PathBuf,
    pub seed: u64,
    pub era: chronicles_mind::era::Era,
    pub culture: chronicles_mind::culture::CultureKey,
    pub residents: usize,
    pub name: String,
}

#[derive(Deserialize)]
struct Peek {
    player: CharacterId,
    #[serde(default)]
    town: bool,
    #[serde(default)]
    roster: Option<roster::Roster>,
}

fn peek(file: &Path) -> Option<Found> {
    let envelope: Envelope = serde_json::from_slice(&read_file(file).ok()?).ok()?;
    if envelope.format != DIRECT || envelope.checksum != checksum(envelope.payload.as_bytes()) {
        return None;
    }
    let p: Peek = serde_json::from_str(&envelope.payload).ok()?;
    let r = p.roster.filter(|r| r.procedural && p.town)?;
    Some(Found {
        file: file.into(),
        seed: r.world_seed,
        era: r.era,
        culture: r.culture,
        residents: r.entries.len(),
        name: r.entries.iter().find(|e| e.id == p.player)?.name.clone(),
    })
}

/// The town that was played last.
pub(super) fn newest(directory: &Path) -> Option<Found> {
    let mut files: Vec<_> = fs::read_dir(directory).ok()?.flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let seed = name.strip_prefix("world-")?.strip_suffix(".json")?;
            seed.parse::<u64>().ok()?;
            Some((f.metadata().ok()?.modified().ok()?, f.path()))
        })
        .collect();
    files.sort();
    files.iter().rev().take(6).find_map(|(_, f)| peek(f))
}

/// Go on in a world that was built again from its seed.
pub(super) fn resume(world: &mut World, found: &Found) -> Result<(), &'static str> {
    settle(world);
    let bytes = read_file(&found.file)?;
    restore(world, &bytes)
}

/// A copy of the world beside its save, before something that cannot be undone.
pub(super) fn set_aside(world: &World) {
    if !world.get_resource::<Slot>().is_some_and(|s| s.autosave) {
        return;
    }
    let file = path(world).with_extension("before-reset.json");
    if let Err(err) = encode(world).and_then(|b| write_slot(&file, &b).map_err(|_| "Save failed")) {
        warn!("save: no copy was made ({err})");
    }
}

/// The game is being closed: nothing that was done is lost.
pub(super) fn leave(world: &mut World) {
    settle(world);
    world.resource_mut::<studio::Wardrobe>().settle();
    let playing = world.get_resource::<creation::Creation>().is_none_or(|c| c.playing());
    let kept = world.get_resource::<Slot>().is_some_and(|s| s.autosave)
        && world.get_resource::<roster::Roster>().is_some_and(|r| r.procedural)
        && world.contains_resource::<direct::Control>();
    if playing && kept && let Err(err) = save(world) {
        warn!("save: the world was not saved on leaving ({err})");
    }
}

/// Remove the persisted save file for the active world/debug slot so it starts fresh.
pub(super) fn reset_world_save(world: &mut World) {
    settle(world);
    let save_path = path(world);
    if save_path.is_file() {
        match fs::remove_file(&save_path) {
            Ok(()) => info!("save: reset removed {}", save_path.display()),
            Err(err) => warn!("save: failed to reset {} ({err})", save_path.display()),
        }
    }
    if let Some(mut slot) = world.get_resource_mut::<Slot>() {
        slot.dirty = false;
    }
}

/// Read this seed's actual session for a walking benchmark. Keep automatic
/// writes disabled, including on exit, and report a failed load explicitly.
pub(super) fn profile_saved(world: &mut World) {
    assert!(!world.resource::<Slot>().autosave);
    read_slot(world)
        .and_then(|bytes| restore(world, &bytes))
        .expect("the benchmark needs a valid save for this seed");
    println!(
        "gameplay resumed tick={}",
        world.resource::<SimulationSession>().0.tick()
    );
}

/// Load persisted world memories on startup when autosave is enabled for this world.
pub(super) fn autoload_world(world: &mut World) {
    if !world.get_resource::<Slot>().is_some_and(|s| s.autosave) {
        return;
    }
    if world.get_resource::<creation::Creation>().is_some_and(|c| c.open) {
        return;
    }
    let save_path = path(world);
    if !save_path.is_file() {
        return;
    }
    match read_slot(world).and_then(|bytes| restore(world, &bytes)) {
        Ok(()) => info!("save: loaded world memories from {}", save_path.display()),
        Err(err) => warn!("save: skipped {} ({err})", save_path.display()),
    }
}

pub(super) fn handle(world: &mut World) {
    if world.contains_resource::<gameplay_bench::ReadOnly>() {
        return;
    }
    if world.get_resource::<creation::Creation>().is_some_and(|c| c.open) {
        return;
    }
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let load = keys.just_pressed(KeyCode::F9);
    let store = keys.just_pressed(KeyCode::F5);
    if world
        .get_resource::<Saving>()
        .is_some_and(|job| load || store || job.0.is_finished())
    {
        settle(world);
    }
    let message = if load {
        read_slot(world)
            .and_then(|bytes| restore(world, &bytes))
            .map(|()| "Loaded")
    } else if store {
        save(world).map(|()| "Saved")
    } else {
        let should_autosave = world
            .get_resource::<Slot>()
            .is_some_and(|s| s.autosave && s.dirty)
            && world
                .get_resource::<talk::Talk>()
                .is_none_or(|t| !t.working());
        if should_autosave && let Err(err) = autosave(world) {
            warn!("save: autosave failed ({err})");
        }
        return;
    };
    let tick = world.resource::<SimulationSession>().0.tick();
    let status = match message {
        Ok(label) => {
            world.resource_mut::<Slot>().dirty = false;
            format!("{label} at tick {tick}")
        }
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
    fn voices_are_saved_and_strangers_or_seeds_too_long_are_refused() {
        let mut app = crate::tests::direct_app();
        let older = encode(app.world()).unwrap();
        assert!(!String::from_utf8_lossy(&older).contains("voices"));
        let mut voices = talk::Voices::default();
        voices.put(&direct::actor(1), Some(482_913));
        app.insert_resource(voices.clone());
        let saved = encode(app.world()).unwrap();
        restore(app.world_mut(), &older).unwrap();
        assert!(app.world().resource::<talk::Voices>().is_empty());
        restore(app.world_mut(), &saved).unwrap();
        assert_eq!(*app.world().resource::<talk::Voices>(), voices);
        let mut envelope: Envelope = serde_json::from_slice(&saved).unwrap();
        let data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        for (bad, why) in [
            (serde_json::json!({"chr_stranger":7}), "Invalid voices"),
            (serde_json::json!({RESIDENTS[1].id:1_000_000}), "Invalid session"),
        ] {
            let mut damaged = data.clone();
            damaged["voices"] = bad;
            envelope.payload = serde_json::to_string(&damaged).unwrap();
            envelope.checksum = checksum(envelope.payload.as_bytes());
            assert_eq!(restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()), Err(why));
            assert_eq!(*app.world().resource::<talk::Voices>(), voices);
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

    #[test]
    fn village_buildings_round_trip_and_invalid_ones_are_refused() {
        let mut app = crate::tests::direct_app();
        let older = encode(app.world()).unwrap();
        assert!(!String::from_utf8_lossy(&older).contains("buildings"));

        crate::tests::keys(&mut app, &[KeyCode::KeyB], 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        let expected = app.world().resource::<build::Village>().ledger.clone();
        assert_eq!(expected.len(), 1);

        let saved = encode(app.world()).unwrap();
        restore(app.world_mut(), &older).unwrap();
        assert!(app.world().resource::<build::Village>().ledger.is_empty());

        restore(app.world_mut(), &saved).unwrap();
        assert_eq!(app.world().resource::<build::Village>().ledger, expected);

        let mut envelope: Envelope = serde_json::from_slice(&saved).unwrap();
        let mut data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        data["buildings"]["buildings"]["1"]["progress"] = serde_json::json!(2.5);
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert_eq!(
            restore(app.world_mut(), &serde_json::to_vec(&envelope).unwrap()),
            Err("Invalid buildings")
        );
        assert_eq!(app.world().resource::<build::Village>().ledger, expected);
    }

    #[test]
    fn procedural_world_and_added_npc_round_trip_in_world_save() {
        let mut app = crate::tests::direct_app();
        let (mut proc_roster, mut proc_sim, proc_ctrl, proc_village, mut proc_folk) =
            roster::build_procedural_world(0x2026_0399, 8);
        let msg = roster::add_new_npc(
            &mut proc_roster,
            &mut proc_sim,
            &mut proc_folk,
            &proc_ctrl,
            &proc_village,
        )
        .expect("spawn extra villager");
        assert!(msg.contains("Warga baru hadir"));
        let expected_roster = proc_roster.clone();
        let expected_len = expected_roster.entries.len();
        assert_eq!(expected_len, 9);

        app.world_mut().insert_resource(proc_roster);
        app.world_mut().insert_resource(SimulationSession(proc_sim));
        app.world_mut().insert_resource(proc_ctrl);
        app.world_mut().insert_resource(proc_village);
        app.world_mut().insert_resource(proc_folk);

        let save_file = path(app.world());
        assert!(
            save_file
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == format!("world-{}.json", 0x2026_0399_u64))
        );
        let saved = encode(app.world()).unwrap();
        assert!(String::from_utf8_lossy(&saved).contains("roster"));

        // Restore into a fresh classic app (rescaled to live DAY clock) and verify all 9 procedural NPCs return.
        roster::Roster::classic().activate();
        let mut fresh = crate::tests::direct_app();
        fresh
            .world_mut()
            .resource_mut::<SimulationSession>()
            .0
            .rescale_day(DAY)
            .expect("valid world clock");
        restore(fresh.world_mut(), &saved).unwrap();
        assert_eq!(
            *fresh.world().resource::<roster::Roster>(),
            expected_roster
        );
        assert_eq!(
            fresh
                .world()
                .resource::<SimulationSession>()
                .0
                .world()
                .characters
                .len(),
            expected_len
        );
        assert_eq!(
            fresh.world().resource::<folk::Folk>().minds_slice().len(),
            expected_len
        );

        // Damaged roster is rejected without mutating live state.
        let mut envelope: Envelope = serde_json::from_slice(&saved).unwrap();
        let mut data: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        data["roster"]["entries"].as_array_mut().unwrap().pop();
        envelope.payload = serde_json::to_string(&data).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert_eq!(
            restore(fresh.world_mut(), &serde_json::to_vec(&envelope).unwrap()),
            Err("Invalid roster")
        );
        assert_eq!(
            *fresh.world().resource::<roster::Roster>(),
            expected_roster
        );
        // Reset thread-local mirror back to classic so sibling tests stay isolated.
        roster::Roster::classic().activate();
    }

    /// The ordinary world of an age, as it is after the opening screen.
    fn town_app(era: chronicles_mind::era::Era, city: bool) -> App {
        roster::Roster::classic().activate();
        let mut app = crate::tests::direct_app();
        app.init_resource::<timber::Timber>();
        let (roster, sim, control, village, folk) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed: profile::SEED,
                era,
                culture: None,
                resident_count: 8,
                player_name: None,
                player_male: None,
                city,
            });
        app.insert_resource(roster)
            .insert_resource(SimulationSession(sim))
            .insert_resource(control)
            .insert_resource(village)
            .insert_resource(folk);
        app
    }

    #[test]
    fn a_town_its_walls_and_its_felled_trees_come_back_from_a_save() {
        use chronicles_mind::era::Era;
        for era in [Era::Paleolithic, Era::Medieval] {
            let mut app = town_app(era, true);
            // Fell one tree, hit another, keep three boards.
            {
                let world = app.world_mut();
                let c = world.resource::<direct::Control>();
                let mut trees = c.sites.iter().copied().filter(|n| {
                    n.source == chronicles_core::harvest::Source::Tree && !c.removed.contains(n)
                });
                let (cut, hit) = (trees.next().unwrap(), trees.next().unwrap());
                let mut t = timber::Timber::default();
                t.felled_nodes.insert(cut);
                t.tree_hits.insert(hit, 1);
                t.planks = 3;
                world.insert_resource(t);
                let mut c = world.resource_mut::<direct::Control>();
                c.removed.insert(cut);
                assert!(c.removed.len() > 1, "the ground of a town was cleared");
            }
            app.world_mut().resource_scope(|world, mut c: Mut<direct::Control>| {
                build::rebuild_walk_area(&mut c, world.resource::<build::Village>());
            });
            let bytes = encode(app.world()).unwrap();
            // Into the same world, one of another age, and one without a town.
            for (into, city) in [(era, true), (Era::Classical, true), (era, false)] {
                let mut other = town_app(into, city);
                restore(other.world_mut(), &bytes).unwrap();
                let (a, b) = (app.world(), other.world());
                let [v, w] = [a, b].map(|x| x.resource::<build::Village>());
                assert_eq!(v.town, w.town);
                assert_eq!(format!("{:?}", v.bridges), format!("{:?}", w.bridges));
                assert_eq!(v.ledger.len(), w.ledger.len());
                let [c, d] = [a, b].map(|x| x.resource::<direct::Control>());
                assert_eq!(c.removed, d.removed);
                assert_eq!(c.sites, d.sites);
                assert_eq!(c.building_obstacles, d.building_obstacles);
                assert_eq!(c.area.obstacles, d.area.obstacles);
                assert_eq!(c.water.decks, d.water.decks);
                let t = b.resource::<timber::Timber>();
                assert_eq!((t.planks, t.felled_nodes.len(), t.tree_hits.len()), (3, 1, 1));
                assert_eq!(encode(b).unwrap(), bytes, "nothing is lost on the way");
            }
        }
        roster::Roster::classic().activate();
    }

    #[test]
    fn worlds_saved_before_there_were_towns_keep_their_few_houses() {
        use chronicles_mind::era::Era;
        let old = town_app(Era::Medieval, false);
        let bytes = encode(old.world()).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("\\\"town\\\""));
        let mut app = town_app(Era::Medieval, true);
        restore(app.world_mut(), &bytes).unwrap();
        let v = app.world().resource::<build::Village>();
        assert!(v.town.is_none() && v.bridges.is_empty());
        assert_eq!(v.ledger.len(), old.world().resource::<build::Village>().ledger.len());
        roster::Roster::classic().activate();
    }

    #[test]
    fn conversation_topic_memories_persist_per_world_save_file() {
        let dir = std::env::temp_dir().join(format!(
            "chronicles-world-memories-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let build_world = |seed: u64| {
            roster::Roster::classic().activate();
            let mut app = crate::tests::direct_app();
            let (proc_roster, proc_sim, proc_ctrl, proc_village, proc_folk) =
                roster::build_procedural_world_with_options(roster::WorldOptions {
                    seed,
                    era: chronicles_mind::era::Era::Medieval,
                    culture: None,
                    resident_count: 6,
                    player_name: Some("Bara".into()),
                    player_male: Some(true),
                    city: false,
                });
            app.world_mut()
                .resource_mut::<SimulationSession>()
                .0
                .rescale_day(DAY)
                .expect("valid world clock");
            app.world_mut().resource_mut::<Slot>().directory = dir.clone();
            app.world_mut().insert_resource(proc_roster);
            app.world_mut().insert_resource(SimulationSession(proc_sim));
            app.world_mut().insert_resource(proc_ctrl);
            app.world_mut().insert_resource(proc_village);
            app.world_mut().insert_resource(proc_folk);
            app
        };

        let mut world_a = build_world(0xAAAA_0001);
        let player_id = world_a.world().resource::<folk::Folk>().mind(0).clone();
        let npc_id = world_a.world().resource::<folk::Folk>().mind(1).clone();
        world_a
            .world_mut()
            .resource_mut::<folk::Folk>()
            .society
            .get_mut(&npc_id)
            .unwrap()
            .memory
            .develop_topic(
                &player_id,
                3,
                "Langit penuh bintang malam ini.",
                &["bintang".into(), "malam".into()],
                "Benar, tenang sekali rasanya.",
                true,
            );

        save(world_a.world()).unwrap();
        let path_a = path(world_a.world());
        assert!(path_a.is_file());

        // World B has its own separate save file and starts without World A's memory.
        let world_b = build_world(0xBBBB_0002);
        let path_b = path(world_b.world());
        assert_ne!(path_a, path_b);
        assert!(!path_b.exists());
        let b_npc_id = world_b.world().resource::<folk::Folk>().mind(1).clone();
        assert!(
            world_b
                .world()
                .resource::<folk::Folk>()
                .society
                .get(&b_npc_id)
                .unwrap()
                .memory
                .topics
                .is_empty()
        );

        // Reloading World A restores the persisted topic memory.
        let mut reloaded_a = build_world(0xAAAA_0001);
        let bytes = read_slot(reloaded_a.world()).unwrap();
        restore(reloaded_a.world_mut(), &bytes).unwrap();
        let restored_topics = &reloaded_a
            .world()
            .resource::<folk::Folk>()
            .society
            .get(&npc_id)
            .unwrap()
            .memory
            .topics;
        assert_eq!(restored_topics.len(), 1);
        assert_eq!(restored_topics[0].label, "bintang");

        let _ = fs::remove_dir_all(&dir);
        roster::Roster::classic().activate();
    }

    #[test]
    fn background_save_captures_one_tick_and_preserves_later_edits() {
        bevy::tasks::IoTaskPool::get_or_init(default);
        let mut app = crate::tests::direct_app();
        let world = app.world_mut();
        let dir =
            std::env::temp_dir().join(format!("chronicles-save-queue-{}", std::process::id()));
        world.insert_resource(Slot {
            directory: dir.clone(),
            autosave: true,
            dirty: true,
            ..default()
        });
        let first = encode(world).unwrap();
        autosave(world).unwrap();
        assert!(world.contains_resource::<Saving>());
        assert!(!world.resource::<Slot>().dirty);
        world.resource_mut::<SimulationSpeed>().0 = 2;
        world.resource_mut::<Slot>().dirty = true;
        autosave(world).unwrap();
        settle(world);
        assert_eq!(read_slot(world).unwrap(), first);
        assert!(world.resource::<Slot>().dirty);
        let second = encode(world).unwrap();
        assert_ne!(first, second);
        autosave(world).unwrap();
        settle(world);
        assert_eq!(read_slot(world).unwrap(), second);
        autosave(world).unwrap();
        reset_world_save(world);
        assert!(!world.contains_resource::<Saving>());
        assert!(!path(world).exists());
        let _ = fs::remove_dir(dir);
    }

    #[test]
    fn reset_world_save_removes_slot_file() {
        let dir = std::env::temp_dir().join(format!(
            "chronicles-reset-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();

        let mut app = App::new();
        app.insert_resource(Slot {
            directory: dir.clone(),
            autosave: true,
            dirty: true,
            message: String::new(),
        })
        .insert_resource(direct::Control::default())
        .insert_resource(SimulationSession(preview_engine(true)));

        let save_path = path(app.world());
        fs::write(&save_path, b"dummy").unwrap();
        assert!(save_path.is_file());

        reset_world_save(app.world_mut());
        assert!(!save_path.exists());
        assert!(!app.world().resource::<Slot>().dirty);

        let _ = fs::remove_dir_all(&dir);
    }
}
