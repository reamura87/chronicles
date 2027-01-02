//! War on a town: a trebuchet before its wall, and what its stones do.
//!
//! `chronicles_build::ruin` knows which part of a house carries which, and how
//! fire eats through them; `chronicles_build::rubble` how a piece falls, how a
//! heap lies and what it does to somebody it hits. Here that becomes something
//! to see and to hear. A house that is hit is cut into its parts on another
//! thread (`shards`). What still stands stays one mesh, what falls becomes
//! pieces with weight and turn, and once they lie they are one mesh again with
//! the rubble under them.
//!
//! Only houses that were hit or that burn cost anything. There are never more
//! than `MOST` pieces in the air. Whoever is struck is struck by a piece that
//! really touches them, in the same moment.
//!
//! Siege debris is temporary. Buildings reached by lava retain their
//! structural damage and remaining fuel in the village ledger.
use super::{
    kit::{self, Kit},
    stand,
    surface::{Materials, Surface::*},
    *,
};
use bevy::{
    render::{primitives::Aabb, view::NoFrustumCulling},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use chronicles_build::{
    rubble::{self, Bed, Chunk, Harm, Heap, SQUARE, STEP},
    ruin::{Fall, Ruin, Stuff},
};
use chronicles_core::WalkRect;
use engine::Swing;
use fume::{Fume, Kind, Puff};
use shards::{Look, Loose, Shard, Soup};
use soundscape::{Sound, timber_audio::TimberSfx};
use std::{f32::consts::TAU, sync::Arc};

mod engine;
mod fume;
mod shards;

pub(super) use fume::Fumes;

/// Pieces that can be on their way at a time.
const MOST: usize = 170;
/// Houses that can burn at a time, and lights they make.
const FIRES: usize = 9;
const LIGHTS: usize = 4;
/// Seconds between two shots by itself, and how many of them.
const EVERY: f32 = 15.;
const VOLLEY: u32 = 12;
/// Squares of the heap are drawn by the tile, this many metres wide.
const TILE: i32 = 12;
/// Rubble higher than this cannot be walked over.
const BARS: f32 = 0.55;
/// Seconds after which a ruin nothing happens to is no longer kept in pieces.
const STILL: f32 = 20.;
/// Seconds between two looks at the fire.
const FIRE_STEP: f32 = 0.25;

/// `--debug-006`: a town that is under siege.
pub(crate) fn wanted() -> bool {
    static SIEGE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SIEGE.get_or_init(|| !cfg!(test) && std::env::args().skip(1).any(|a| a == "--debug-006"))
}

/// Somebody was hit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub who: usize,
    pub harm: Harm,
    /// How far up they were hit, from 0 to 1, and which way it flew.
    pub up: f32,
    pub way: Vec3,
}

/// Something that frightens whoever hears or sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fright {
    pub at: Vec3,
    /// How far away one hears it, in metres.
    pub loud: f32,
    /// From how far away one sees it, for whoever looks that way.
    pub seen: f32,
    /// From 1 on nobody who notices it stays calm.
    pub much: f32,
}

/// A house that was hit, or that burns.
struct Broken {
    ruin: Ruin,
    // Both the light and the sound need this sum. Only damage, ignition
    // and fire simulation can change the contribution of a building part.
    glow: std::sync::OnceLock<Option<(Vec3, f32)>>,
    /// Where its own zero is in the world.
    zero: Vec3,
    turn: Quat,
    seed: u64,
    shards: Option<Arc<Vec<Shard>>>,
    split: Option<Task<Vec<Shard>>>,
    look: Option<Task<Look>>,
    falls: Vec<Fall>,
    /// What of it is drawn now, on what.
    shown: Option<u32>,
    mesh: Option<Handle<Mesh>>,
    hung: Option<Entity>,
    fume: Option<Entity>,
    light: Option<Entity>,
    /// Seconds until the flames are drawn anew.
    fresh: f32,
    /// Seconds since it was drawn, and since anything happened to it.
    drawn: f32,
    still: f32,
}

impl Broken {
    fn new(ruin: Ruin, zero: Vec3, seed: u64) -> Self {
        Self {
            ruin,
            glow: default(),
            zero,
            turn: Quat::IDENTITY,
            seed,
            shards: None,
            split: None,
            look: None,
            falls: Vec::new(),
            shown: None,
            mesh: None,
            hung: None,
            fume: None,
            light: None,
            fresh: 0.,
            drawn: 0.,
            still: 0.,
        }
    }

    fn oriented(mut self, bp: &Blueprint) -> Self {
        self.turn = placed(bp, self.zero).rotation;
        self
    }

    fn local(&self, at: Vec3) -> Vec3 {
        let p = self.turn.inverse() * (at - self.zero);
        self.ruin
            .frontage
            .as_ref()
            .map_or(p, |f| f.map_position(p, true))
    }

    fn world(&self, at: Vec3) -> Vec3 {
        let p = self
            .ruin
            .frontage
            .as_ref()
            .map_or(at, |f| f.map_position(at, false));
        self.zero + self.turn * p
    }

    fn glow(&self) -> Option<(Vec3,f32)> {
        *self.glow.get_or_init(||self.ruin.glow())
    }

    fn heat(&mut self, at: Vec3, radius:f32, amount:f32) {
        self.glow.take();
        self.ruin.light(at,radius,amount);
    }

    /// How long it may go on being drawn as it is, though it is not so any
    /// more. A house is some megabytes to build and to send to the graphics
    /// card. Soot that gets a little darker is not worth that four times a
    /// second in each house that burns; a wall that comes down is.
    fn waits(&self, near: bool) -> f32 {
        match self.falls.len() {
            _ if !self.ruin.burning() || self.shown.is_none() => 0.,
            0 if near => 1.2,
            0 => 2.6,
            1..3 => 0.5,
            _ => 0.,
        }
    }

    /// Cuts it up beside the game, if that is not done or being done.
    fn cut(&mut self, bp: &Blueprint, control: &direct::Control, fine: bool) {
        if self.shards.is_some() || self.split.is_some() {
            return;
        }
        let land = stand::land_of(bp, control, self.zero.y);
        let bp = bp.clone();
        self.split = Some(
            AsyncComputeTaskPool::get()
                .spawn(async move { shards::split(&bp, &land, &Ruin::new(&bp), fine) }),
        );
    }
}

struct Piece {
    chunk: Chunk,
    entity: Entity,
    soup: Arc<Soup>,
    house: Option<BuildingId>,
    stuff: Stuff,
    /// Whom it has hit already.
    hit: Vec<usize>,
    /// What of it goes into the heap.
    volume: f32,
}

struct Shot {
    at: Vec3,
    speed: Vec3,
    entity: Entity,
    burns: bool,
    hit: Vec<usize>,
}

struct Trebuchet {
    at: Vec3,
    yaw: f32,
    root: Entity,
    arm: Entity,
    load: Entity,
    ropes: [Entity; 2],
    stone: Entity,
    /// Seconds into a throw, or nothing while it waits.
    age: Option<f32>,
    aim: Option<(Vec3, bool)>,
    /// It has to be wound back after a throw.
    winds: f32,
    /// How much faster than reckoned this throw goes.
    pace: f32,
    let_go: bool,
}

struct Rest {
    soup: Arc<Soup>,
    at: Transform,
}

/// Pieces that lie, of one tile.
#[derive(Default)]
struct Litter {
    all: Vec<Rest>,
    loose: Vec<Entity>,
    baked: Option<Entity>,
    job: Option<(Task<Mesh>, usize)>,
}

#[derive(Default)]
struct Tile {
    entity: Option<Entity>,
    job: Option<Task<Mesh>>,
    dirty: bool,
}

/// What is heard of it all the time.
#[derive(Resource, Default)]
pub(crate) struct Din {
    pub fire: f32,
    pub crowd: f32,
}

#[derive(Resource, Default)]
pub(crate) struct War {
    world: Option<u64>,
    engines: Vec<Trebuchet>,
    shots: Vec<Shot>,
    broken: BTreeMap<BuildingId, Broken>,
    pieces: Vec<Piece>,
    heap: Heap,
    /// What the rubble in a square is of, and how black.
    kinds: BTreeMap<(i32, i32), (Stuff, f32)>,
    tiles: BTreeMap<(i32, i32), Tile>,
    litter: BTreeMap<(i32, i32), Litter>,
    bursts: Vec<(Entity, f32)>,
    due: Vec<(f32, Vec3, f32)>,
    root: Option<Entity>,
    air: Option<Handle<Fume>>,
    /// What hangs where a roof was: the roof is part of the ruin.
    empty: Option<Handle<Mesh>>,
    rest: f32,
    fire_rest: f32,
    last_lava: u64,
    /// Seconds until the walls of the world are looked over again.
    walk: Option<f32>,
    pub hits: Vec<Hit>,
    pub frights: Vec<Fright>,
    /// Shots still to come by themselves, and seconds to the next.
    auto: u32,
    next: f32,
    draws: u64,
    /// Told by a script what to shoot at.
    pub(crate) asked: Option<(Vec2, bool)>,
    /// What was aimed at last, for a camera.
    pub(crate) aimed: Option<Vec3>,
    greeted: bool,
    /// Whether the fires of `--burning-006` have been laid.
    laid: bool,
}

impl War {
    fn draw(&mut self) -> f32 {
        self.draws += 1;
        kit::roll(self.world.unwrap_or(1) ^ 0x3a7, self.draws as i32, 5)
    }

    pub fn goes_on(&self) -> bool {
        !self.shots.is_empty() || !self.pieces.is_empty() || !self.broken.is_empty()
    }

    /// Where the machine stands.
    pub fn machine(&self) -> Option<Vec3> {
        self.engines.first().map(|e| e.at)
    }

    /// Whether somebody was hit or frightened that is not seen to yet.
    pub fn shakes(&self) -> bool {
        !self.hits.is_empty() || !self.frights.is_empty()
    }

    fn pour(&mut self, at: Vec3, wide: f32, volume: f32, stuff: Stuff, black: f32) {
        let before = self.heap.squares.len();
        self.heap.pour(at.x, at.z, wide, volume);
        let r = (wide + 1.5 + (volume * 0.6).sqrt()) / SQUARE;
        let c = (
            (at.x / SQUARE).floor() as i32,
            (at.z / SQUARE).floor() as i32,
        );
        let n = (r.ceil() as i32).min(9);
        for i in -n..=n {
            for j in -n..=n {
                let s = (c.0 + i, c.1 + j);
                if self.heap.squares.contains_key(&s) {
                    self.kinds.entry(s).or_insert((stuff, black));
                }
            }
        }
        let tile = |v: i32| (v as f32 * SQUARE).floor() as i32;
        for (i, j) in [(-n, -n), (n, -n), (-n, n), (n, n), (0, 0)] {
            let t = (
                tile(c.0 + i).div_euclid(TILE),
                tile(c.1 + j).div_euclid(TILE),
            );
            self.tiles.entry(t).or_default().dirty = true;
        }
        if before != self.heap.squares.len() || volume > 0.2 {
            self.walk.get_or_insert(1.4);
        }
    }

    /// Rubble one cannot get over, and how high the rest of it is.
    fn bars(&self, base: impl Fn(f32, f32) -> f32) -> super::Heaps {
        let (mut walls, mut floors) = (Vec::new(), Vec::new());
        let mut run: Option<((i32, i32), i32)> = None;
        let dm = |v: i32| (v as f32 * SQUARE * 10.) as i32;
        let mut close = |run: &mut Option<((i32, i32), i32)>| {
            if let Some((from, to)) = run.take() {
                walls.push(WalkRect {
                    min: GroundPoint {
                        x: dm(from.0) - 1,
                        z: dm(from.1) - 1,
                    },
                    max: GroundPoint {
                        x: dm(from.0 + 1) + 1,
                        z: dm(to + 1) + 1,
                    },
                });
            }
        };
        // Squares come row by row.
        for (&(x, z), &h) in &self.heap.squares {
            if h > BARS {
                match &mut run {
                    Some((from, to)) if from.0 == x && *to + 1 == z => *to = z,
                    _ => {
                        close(&mut run);
                        run = Some(((x, z), z));
                    }
                }
            } else if h > 0.12 && floors.len() < 500 {
                let (a, b) = (x as f32 * SQUARE, z as f32 * SQUARE);
                let y = base(a + 0.25, b + 0.25) + h * 0.8;
                floors.push(([a, b, a + SQUARE, b + SQUARE], y));
            }
        }
        close(&mut run);
        (walls, floors)
    }
}

/// The house at a place of the world, and its own zero.
fn house_at(village: &Village, p: Vec3) -> Option<BuildingId> {
    let at = GroundPoint {
        x: (p.x * 10.).floor() as i32,
        z: (p.z * 10.).floor() as i32,
    };
    village
        .ledger
        .buildings
        .iter()
        .find(|(_, b)| b.is_complete() && inside(&b.blueprint, at))
        .map(|b| *b.0)
}

fn inside(bp: &Blueprint, p: GroundPoint) -> bool {
    bp.contains_point(p)
}

fn zero(village: &Village, id: BuildingId, control: &direct::Control) -> Option<Vec3> {
    let bp = &village.ledger.buildings.get(&id)?.blueprint;
    let y = village.base_y_for(id, bp, control);
    Some(Vec3::new(
        scene_units(bp.origin.x),
        y,
        scene_units(bp.origin.z),
    ))
}

/// Begin to cut a house up, so that it is ready when it is needed.
fn prepare(
    war: &mut War,
    village: &Village,
    control: &direct::Control,
    id: BuildingId,
    fine: bool,
) {
    stand_by(war, village, control, id);
    if let Some(b) = war.broken.get_mut(&id) {
        b.still = 0.;
        b.cut(&village.ledger.buildings[&id].blueprint, control, fine);
    }
}

/// A house that something may happen to, such as one that gets warm. It is
/// cut up once something does.
fn stand_by(war: &mut War, village: &Village, control: &direct::Control, id: BuildingId) {
    if war.broken.contains_key(&id) {
        return;
    }
    let Some(zero) = zero(village, id, control) else {
        return;
    };
    let bp = &village.ledger.buildings[&id].blueprint;
    let (ruin, seed) = (Ruin::new(bp), bp.seed);
    war.broken
        .insert(id, Broken::new(ruin, zero, seed).oriented(bp));
}

/// How loud and from which side something is heard.
struct Ears {
    at: Vec3,
    right: Vec3,
}

impl Ears {
    fn hear(&self, sound: Option<&Sound>, what: TimberSfx, at: Vec3, loud: f32, pitch: f32) {
        let Some(sound) = sound else { return };
        let way = at - self.at;
        let far = way.length();
        let gain = loud / (1. + (far / 26.).powi(2));
        let pan = 0.8 * way.dot(self.right) / far.max(2.);
        sound.trigger_timber(what, (far as u8) & 3, gain.min(1.), pan, pitch);
    }
}

type Lens<'w, 's> = Query<'w, 's, &'static GlobalTransform, water_view::mirror::MainCamera>;

fn ears(camera: &Lens, control: &direct::Control) -> Ears {
    let o = control.origin;
    let shift = Vec3::new(o.x as f32, 0., o.y as f32);
    camera.iter().next().map_or(
        Ears {
            at: Vec3::ZERO,
            right: Vec3::X,
        },
        |t| Ears {
            at: t.translation() + shift,
            right: t.right().into(),
        },
    )
}

/// Places for the machine: outside of the town, dry and level, with room.
fn site(town: &chronicles_build::town::Town, control: &direct::Control, k: usize) -> Option<Vec3> {
    let edge = town
        .houses
        .iter()
        .map(|h| Vec2::new(scene_units(h.origin.x), scene_units(h.origin.z)).length())
        .fold(20., f32::max);
    let mut best: Option<(f32, Vec3)> = None;
    for far in [edge + 16., edge + 22., edge + 28.] {
        for a in 0..32 {
            let turn = a as f32 / 32. * TAU + k as f32 * 2.1;
            let p = Vec2::from_angle(turn) * far;
            let mut low = f32::MAX;
            let mut high = f32::MIN;
            let mut bad = 0;
            for i in -2..=2 {
                for j in -2..=2 {
                    let q = p + Vec2::new(i as f32, j as f32) * 2.4;
                    let (x, z) = (q.x.floor() as i32, q.y.floor() as i32);
                    let h = control.earth.height(q.x, q.y);
                    low = low.min(h);
                    high = high.max(h);
                    let taken = town.ways.contains_key(&(x, z)) || control.water.depth(x, z) > 0.01;
                    bad += i32::from(taken || h <= terrain::WATER + 0.1);
                }
            }
            let cost = (high - low) * 3. + bad as f32 * 4. + (far - edge) * 0.05;
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, Vec3::new(p.x, (low + high) * 0.5, p.y)));
            }
        }
    }
    best.filter(|b| b.0 < 14.).map(|b| b.1)
}

fn raise_engine(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &Materials,
    root: Entity,
    at: Vec3,
) -> Trebuchet {
    let yaw = (-at.x).atan2(-at.z);
    let base = commands
        .spawn((
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::Visible,
            ChildOf(root),
            Name::new("Trebuchet"),
        ))
        .id();
    let mut part = |mesh: Mesh| {
        commands
            .spawn((
                stand::mesh_pair(meshes.add(mesh), mats),
                NoFrustumCulling,
                Transform::default(),
                Visibility::Inherited,
                ChildOf(base),
            ))
            .id()
    };
    part(engine::frame());
    Trebuchet {
        at,
        yaw,
        root: base,
        arm: part(engine::arm()),
        load: part(engine::load()),
        ropes: [part(engine::rope()), part(engine::rope())],
        stone: part(engine::stone(false)),
        age: None,
        aim: None,
        winds: 0.,
        pace: 1.,
        let_go: false,
    }
}

/// Where on a house a stone is to come down: the middle of its walls, on the
/// side it comes from.
fn weak_spot(
    war: &War,
    village: &Village,
    control: &direct::Control,
    id: BuildingId,
    from: Vec3,
) -> Option<Vec3> {
    let zero = zero(village, id, control)?;
    let bp = &village.ledger.buildings[&id].blueprint;
    let fresh;
    let ruin = if let Some(b) = war.broken.get(&id) {
        &b.ruin
    } else {
        fresh = Ruin::new(bp);
        &fresh
    };
    let standing: Vec<_> = ruin
        .parts
        .iter()
        .filter(|p| p.stands() && p.band < ruin.bands)
        .collect();
    let mid = standing.iter().map(|p| p.heart).sum::<Vec3>() / standing.len().max(1) as f32;
    let high = f32::from(ruin.bands) * 0.5 + 0.3;
    let [x, z] = bp.plan_point(mid.x, mid.z);
    let mut p =
        placed(bp, zero).transform_point(Vec3::new(x, ruin.floor + high * ruin.half_rise, z));
    let back = ((from - p) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::X) * 0.25;
    for _ in 0..60 {
        let q = p + back - zero;
        let at = GroundPoint {
            x: bp.origin.x + (q.x * 10.) as i32,
            z: bp.origin.z + (q.z * 10.) as i32,
        };
        if !inside(bp, at) {
            break;
        }
        p += back;
    }
    Some(p)
}

/// `--burning-006`: the worst there is, for measuring. As many houses as can
/// burn do so at once, and it rains.
fn lay_fires(
    war: &mut War,
    village: &Village,
    control: &direct::Control,
    at: Vec3,
    commands: &mut Commands,
) {
    let far = |b: &BuildingRecord| {
        let o = b.blueprint.world_point(30, 30);
        Vec2::new(scene_units(o.x), scene_units(o.z)).distance(at.xz())
    };
    let mut all: Vec<_> = village
        .ledger
        .buildings
        .iter()
        .filter(|b| b.1.is_complete())
        .collect();
    all.sort_by(|a, b| far(a.1).total_cmp(&far(b.1)));
    for (id, _) in all.into_iter().take(FIRES) {
        prepare(war, village, control, *id, true);
        if let Some(b) = war.broken.get_mut(id) {
            let mid = Vec3::new(3., b.ruin.top() * 0.5, 3.);
            b.heat(mid, 5., 3.);
        }
    }
    commands.queue(|world: &mut World| {
        if let Some(mut w) = world.get_resource_mut::<weather::Weather>() {
            w.preview_storm();
        }
    });
}

/// Check the vent once per building, then only the occupied floor cells.
/// Avoid creating a ruin or a mesh until the front actually hits a house.
fn inundate(war: &mut War, village: &mut Village, control: &direct::Control) {
    let clock = control.water.clock;
    let old = std::mem::replace(&mut war.last_lava, clock);
    if clock <= old || village.ledger.is_empty() {
        return;
    }
    let seconds = (clock - old) as f32 * TICK_SECONDS;
    for (&id, record) in &mut village.ledger.buildings {
        if !record.is_complete() {
            continue;
        }
        let bp = &record.blueprint;
        let o = bp.origin;
        let cell = |(x, z): (i8, i8)| {
            let at = bp.cell_center(x, z);
            IVec2::new(at.x.div_euclid(10), at.z.div_euclid(10))
        };
        let Some(vent) = highlands::activity::Hazard::at(cell((0, 0)), clock) else {
            continue;
        };
        let heat = |p| vent.heat(cell(p));
        if !bp.cells.keys().any(|&p| heat(p) > 0.) {
            continue;
        }
        let b = war.broken.entry(id).or_insert_with(|| {
            let y = village
                .visuals
                .get(&id)
                .map_or_else(|| anchor_ground_y(bp, control), |v| v.base_y);
            Broken::new(
                Ruin::new(bp),
                Vec3::new(scene_units(o.x), y, scene_units(o.z)),
                bp.seed,
            )
            .oriented(bp)
        });
        let before = b.falls.len();
        b.glow.take();
        b.ruin.lava(seconds, heat, &mut b.falls);
        village.area_dirty |= !record.scorched() || b.falls.len() != before;
        record.remember_fire(&b.ruin);
    }
}

/// Keys, the shots that come by themselves, and whether it is still the same
/// world.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn command(
    mut commands: Commands,
    mut war: ResMut<War>,
    mut village: ResMut<Village>,
    control: Res<direct::Control>,
    keys: Res<ButtonInput<KeyCode>>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fumes: Option<ResMut<Assets<Fume>>>,
    talk: Option<ResMut<talk::Talk>>,
    (planner, session, time): (Res<Planner>, Res<SimulationSession>, Res<Time>),
    camera: Lens,
    mut places: Query<&mut Transform>,
) {
    let (Some(mats), Some(fumes)) = (mats, fumes.as_mut()) else {
        return;
    };
    let seed = village.town.as_ref().map(|t| t.seed);
    let reload = std::mem::take(&mut village.reload_fire);
    if war.world != seed || reload {
        if let Some(root) = war.root.take() {
            commands.entity(root).despawn();
        }
        // The town is another one, and nothing of the old one is left.
        *war = War {
            world: seed,
            last_lava: control.water.clock,
            auto: VOLLEY,
            next: 14.,
            ..War::default()
        };
        village.wrecks.clear();
        village.heaps = default();
        village.new_heaps = None;
        for (&id, record) in &village.ledger.buildings {
            if let Some(ruin) = record.ruin()
                && let Some(at) = zero(&village, id, &control)
            {
                war.broken.insert(
                    id,
                    Broken::new(ruin, at, record.blueprint.seed).oriented(&record.blueprint),
                );
            }
        }
    }
    if !session.0.is_paused() && !planner.open {
        inundate(&mut war, &mut village, &control);
    }
    let armed = seed.is_some() && wanted();
    if !(armed || war.goes_on() || war.asked.is_some()) {
        return;
    }
    let zero = control.local(GroundPoint { x: 0, z: 0 });
    let root = *war.root.get_or_insert_with(|| {
        commands
            .spawn((Transform::default(), Visibility::Visible, Name::new("War")))
            .id()
    });
    if let Ok(mut t) = places.get_mut(root)
        && t.translation.xz() != zero
    {
        t.translation = Vec3::new(zero.x, 0., zero.y);
    }
    if war.air.is_none() {
        war.air = Some(fumes.add(Fume { air: Vec4::ZERO }));
    }
    if seed.is_none() || !armed && war.asked.is_none() && war.engines.is_empty() {
        return;
    }
    if war.engines.is_empty() {
        let town = village.town.clone();
        if let Some(at) = town.and_then(|t| site(&t, &control, 0)) {
            info!("war: a trebuchet stands at {at:.1}");
            let made = raise_engine(&mut commands, &mut meshes, &mats, root, at);
            war.engines.push(made);
        } else {
            return;
        }
    }
    if armed && !std::mem::replace(&mut war.greeted, true) {
        println!(
            "Debug 006 | Kota dikepung | , tembak ke rumah yang dilihat | Shift+, peluru api | Ctrl+, tembakan otomatis"
        );
        if let Some(mut talk) = talk {
            talk.notice = Some((
                "Kota dikepung!  [ , ] tembak  ·  Shift + , peluru api  ·  Ctrl + , otomatis"
                    .into(),
                -6.,
            ));
        }
    }
    if session.0.is_paused() || planner.open {
        return;
    }
    if armed
        && !std::mem::replace(&mut war.laid, true)
        && std::env::args().any(|a| a == "--burning-006")
    {
        let at = ears(&camera, &control).at;
        lay_fires(&mut war, &village, &control, at, &mut commands);
    }
    let mut target: Option<(Vec3, bool)> = None;
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let from = war.engines[0].at;
    if let Some((p, burns)) = war.asked.take() {
        // Whoever says where to shoot has the machine for themselves.
        war.auto = 0;
        let far = |b: &BuildingRecord| {
            let o = b.blueprint.world_point(30, 30);
            Vec2::new(scene_units(o.x), scene_units(o.z)).distance(p)
        };
        let all = village.ledger.buildings.iter();
        let best = all.min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
        target = best
            .and_then(|b| weak_spot(&war, &village, &control, *b.0, from))
            .map(|p| (p, burns));
    }
    if armed && keys.just_pressed(KeyCode::Comma) {
        if ctrl {
            war.auto = if war.auto > 0 { 0 } else { VOLLEY };
            war.next = 1.;
        } else {
            let lens = ears(&camera, &control);
            let ahead: Vec3 = camera
                .iter()
                .next()
                .map_or(Vec3::NEG_Z, |t| t.forward().into());
            let seen = village
                .ledger
                .buildings
                .iter()
                .filter(|b| b.1.is_complete());
            let best = seen
                .map(|(id, b)| {
                    let o = b.blueprint.world_point(30, 30);
                    let mid = Vec3::new(scene_units(o.x), lens.at.y, scene_units(o.z));
                    let way = (mid - lens.at) * Vec3::new(1., 0., 1.);
                    let off = way
                        .normalize_or(Vec3::X)
                        .dot((ahead * Vec3::new(1., 0., 1.)).normalize_or(Vec3::X));
                    (*id, way.length() * (1. + 14. * (1. - off)))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            target = best
                .and_then(|b| weak_spot(&war, &village, &control, b.0, from))
                .map(|p| (p, shift));
        }
    }
    if armed && target.is_none() && war.auto > 0 {
        war.next -= time.delta_secs();
        if war.next <= 0. {
            war.next = EVERY;
            war.auto -= 1;
            let all: Vec<_> = village
                .ledger
                .buildings
                .iter()
                .filter(|(id, b)| {
                    b.is_complete() && war.broken.get(id).is_none_or(|b| b.ruin.share() > 0.45)
                })
                .map(|b| *b.0)
                .collect();
            let k = (war.draw() * all.len() as f32) as usize;
            let burns = war.auto % 3 == 1;
            target = all
                .get(k)
                .and_then(|id| weak_spot(&war, &village, &control, *id, from))
                .map(|p| (p, burns));
        }
    }
    if let Some((at, burns)) = target
        && let Some(e) = war
            .engines
            .iter_mut()
            .find(|e| e.age.is_none() && e.aim.is_none())
    {
        e.aim = Some((at, burns));
        war.aimed = Some(at);
    }
    // The house it is meant for is taken apart while the stone still flies.
    let lens = ears(&camera, &control).at;
    for k in 0..war.engines.len() {
        let Some((at, _)) = war.engines[k].aim else { continue; };
        if let Some(id) = house_at(&village, at) {
            prepare(&mut war, &village, &control, id, lens.distance(at) < 45.);
        }
    }
}

/// The machine and its stones.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn fly(
    mut commands: Commands,
    mut war: ResMut<War>,
    village: Res<Village>,
    control: Res<direct::Control>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (session, time, sound): (Res<SimulationSession>, Res<Time>, Option<Res<Sound>>),
    camera: Lens,
    mut parts: Query<(&mut Transform, &mut Visibility), Without<Camera>>,
    people: Query<(&ResidentVisual, &GlobalTransform)>,
) {
    let Some(mats) = mats else { return };
    if war.engines.is_empty() || session.0.is_paused() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let lens = ears(&camera, &control);
    let sound = sound.as_deref();
    let swing = Swing::get();
    let root = war.root;
    let mut thrown = Vec::new();
    let mut booms = Vec::new();
    for e in &mut war.engines {
        // Slowly round to what it is aimed at.
        if let (Some((to, _)), None) = (e.aim, e.age) {
            let way = to - e.at;
            let want = way.x.atan2(way.z);
            let off = (want - e.yaw + 3. * TAU + TAU / 2.).rem_euclid(TAU) - TAU / 2.;
            let turn = off.clamp(-0.55 * dt, 0.55 * dt);
            e.yaw += turn;
            if off.abs() < 0.004 && e.winds <= 0. {
                let from =
                    e.at + Quat::from_rotation_y(e.yaw) * Vec3::new(0., swing.from.y, swing.from.x);
                let d = to - from;
                if let Some(speed) = Swing::needs(d.xz().length(), d.y) {
                    e.pace = speed / swing.speed;
                    e.age = Some(0.);
                    e.let_go = false;
                    lens.hear(sound, TimberSfx::SlingThrow, e.at + Vec3::Y * 4., 1., 1.);
                    booms.push(Fright {
                        at: e.at + Vec3::Y * 4.,
                        loud: 30.,
                        seen: 0.,
                        much: 1.,
                    });
                } else {
                    e.aim = None;
                }
            }
        }
        let mut pose = swing.at(0.);
        if let Some(age) = &mut e.age {
            *age += dt * e.pace;
            pose = swing.at(*age);
            if *age >= swing.goes && !e.let_go {
                e.let_go = true;
                if let Some((to, burns)) = e.aim.take() {
                    let turn = Quat::from_rotation_y(e.yaw);
                    let from = e.at + turn * Vec3::new(0., swing.from.y, swing.from.x);
                    let (s, c) = engine::RISE.sin_cos();
                    let speed = turn * Vec3::new(0., s, c) * swing.speed * e.pace;
                    let _ = to;
                    thrown.push((from, speed, burns));
                }
            }
            if *age >= swing.ends() {
                e.age = None;
                e.winds = 5.;
            }
        } else if e.winds > 0. {
            // Back it goes, tooth by tooth.
            let was = e.winds;
            e.winds -= dt;
            let t = (e.winds / 5.).clamp(0., 1.);
            let end = swing.at(swing.ends());
            let way = |p: &engine::Pose| (p.tip - p.end).normalize_or(Vec2::Y);
            let (a, b) = (way(&pose), way(&end));
            let turn = a.angle_to(b) * t * t * (3. - 2. * t);
            let axle = Vec2::new(0., engine::AXLE);
            let spin = |p: Vec2| axle + Vec2::from_angle(turn).rotate(p - axle);
            let hangs = pose.end - pose.load;
            pose.tip = spin(pose.tip);
            pose.end = spin(pose.end);
            pose.load = pose.end - hangs;
            if (was * 1.6) as i32 != (e.winds * 1.6) as i32 {
                lens.hear(sound, TimberSfx::Creak, e.at + Vec3::Y * 2., 0.55, 1.);
            }
        }
        let side = |p: Vec2| Vec3::new(0., p.y, p.x);
        let up = |a: Vec2, b: Vec2| {
            let d = (b - a).normalize_or(Vec2::Y);
            Quat::from_rotation_arc(Vec3::Y, side(d))
        };
        let gone = e.let_go;
        let mut put = |who: Entity, at: Transform, seen: bool| {
            if let Ok((mut t, mut v)) = parts.get_mut(who) {
                if *t != at {
                    *t = at;
                }
                v.set_if_neq(if seen {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        };
        let body = Transform::from_translation(e.at).with_rotation(Quat::from_rotation_y(e.yaw));
        put(e.root, body, true);
        let axle = side(Vec2::new(0., engine::AXLE));
        put(
            e.arm,
            Transform::from_translation(axle).with_rotation(up(pose.end, pose.tip)),
            true,
        );
        put(
            e.load,
            Transform::from_translation(side(pose.end)).with_rotation(up(pose.load, pose.end)),
            true,
        );
        let long = pose.tip.distance(pose.stone);
        for (k, r) in e.ropes.into_iter().enumerate() {
            let x = if k == 0 { -0.12 } else { 0.12 };
            // Let go it hangs from the end of the arm.
            let (to, long) = if gone || e.winds > 0. {
                (pose.tip - Vec2::Y * 2.1, 2.1)
            } else {
                (pose.stone, long)
            };
            let at = Transform::from_translation(side(pose.tip) + Vec3::X * x * 0.3)
                .with_rotation(up(pose.tip, to))
                .with_scale(Vec3::new(1., long, 1.));
            put(r, at, true);
        }
        put(
            e.stone,
            Transform::from_translation(side(pose.stone)),
            !gone || e.winds <= 0. && e.age.is_none(),
        );
    }
    war.frights.extend(booms);
    for (at, speed, burns) in thrown {
        let mesh = meshes.add(engine::stone(burns));
        let entity = commands
            .spawn((
                stand::mesh_pair(mesh, &mats),
                NoFrustumCulling,
                Transform::from_translation(at),
                Visibility::Inherited,
                ChildOf(root.unwrap_or(Entity::PLACEHOLDER)),
            ))
            .id();
        if burns && let Some(air) = &war.air {
            // A tail of fire.
            let tail: Vec<Puff> = (0..14)
                .map(|i| Puff {
                    kind: if i < 9 { Kind::Flame } else { Kind::Smoke },
                    at: Vec3::ZERO,
                    speed: Vec3::Y * 0.6,
                    from: i as f32 * 0.137,
                    life: if i < 9 { 0.45 } else { 1.1 },
                    wide: 0.62,
                    much: 0.9,
                    seed: i as f32 * 0.071,
                })
                .collect();
            commands.spawn((
                Mesh3d(meshes.add(fume::mesh(&tail))),
                MeshMaterial3d(air.clone()),
                NoFrustumCulling,
                Transform::default(),
                ChildOf(entity),
            ));
        }
        war.shots.push(Shot {
            at,
            speed,
            entity,
            burns,
            hit: Vec::new(),
        });
    }

    let stand_at = bystanders(&people, &control);
    let mut shots = std::mem::take(&mut war.shots);
    let mut landed = Vec::new();
    shots.retain_mut(|s| {
        let n = (dt / STEP).ceil().max(1.) as i32;
        let h = dt / n as f32;
        for _ in 0..n {
            let was = s.at;
            s.at += s.speed * h - Vec3::Y * 0.5 * 9.81 * h * h;
            s.speed.y -= 9.81 * h;
            let probe = Chunk::new(
                s.at,
                Vec3::splat(0.34),
                engine::STONE,
                s.speed,
                Vec3::ZERO,
                0.,
            );
            for &(who, feet, tall) in &stand_at {
                if s.hit.contains(&who) {
                    continue;
                }
                if let Some(up) = probe.meets(was, feet, tall)
                    && let Some(harm) = rubble::harm(engine::STONE, s.speed, up)
                {
                    s.hit.push(who);
                    war.hits.push(Hit {
                        who,
                        harm,
                        up,
                        way: s.speed,
                    });
                }
            }
            let mut hits = None;
            // Finer steps than a wall is thick.
            for k in 1..=4 {
                let p = was.lerp(s.at, k as f32 / 4.);
                if let Some(id) = house_at(&village, p) {
                    prepare(&mut war, &village, &control, id, lens.at.distance(p) < 45.);
                    let b = &war.broken[&id];
                    let q = b.local(p);
                    let part = &b.ruin.parts[b.ruin.nearest(q)];
                    if part.stands() && q.y < b.ruin.top() + 1.6 && q.y > 0. {
                        hits = Some((Some(id), p));
                        break;
                    }
                }
                if p.y <= control.earth.height(p.x, p.z) {
                    hits = Some((None, p));
                    break;
                }
            }
            if let Some((id, p)) = hits {
                landed.push((id, p, s.speed, s.burns, s.entity));
                return false;
            }
        }
        if let Ok((mut t, _)) = parts.get_mut(s.entity) {
            t.translation = s.at;
            t.rotate_x(3.1 * dt);
        }
        s.at.y > -50.
    });
    war.shots = shots;
    for (id, p, speed, burns, entity) in landed {
        commands.entity(entity).despawn();
        let mut at = p;
        let mut left = speed * 0.25;
        war.frights.push(Fright {
            at: p,
            loud: 38.,
            seen: 60.,
            much: 1.3,
        });
        if let Some(id) = id {
            let b = war.broken.get_mut(&id).expect("prepared");
            b.glow.take();
            let blow = b
                .ruin
                .strike(b.local(p), b.turn.inverse() * speed, engine::STONE);
            info!(
                "war: house {} hit at {:.1}, {} parts come down",
                id.0,
                blow.at,
                blow.falls.len()
            );
            at = b.world(blow.end);
            left = speed.normalize_or_zero() * (2. * blow.left / engine::STONE).sqrt() * 0.7;
            if burns {
                b.ruin.kindle(blow.at);
            }
            let much = blow.falls.len() as f32;
            b.falls.extend(blow.falls);
            lens.hear(sound, TimberSfx::StoneHit, p, 1.5, 1.);
            if much > 5. {
                lens.hear(sound, TimberSfx::Collapse, p, 0.8 + 0.02 * much, 1.);
                war.frights.push(Fright {
                    at: p,
                    loud: 30. + much * 0.3,
                    seen: 60.,
                    much: 1.2,
                });
            }
            burst(
                &mut war,
                &mut commands,
                &mut meshes,
                &time,
                p,
                1.5 + (much * 0.05).min(1.6),
                speed * 0.06,
            );
        } else {
            lens.hear(sound, TimberSfx::TreeThud, p, 1.4, 0.9);
            war.pour(p, 0.7, 0.22, Stuff::Hide, 0.5);
            burst(&mut war, &mut commands, &mut meshes, &time, p, 1.1, Vec3::Y);
            left.y = left.y.abs() * 0.4;
        }
        let soup = Arc::new(Soup::of(&engine::stone(false)));
        let mut chunk = Chunk::new(
            at,
            Vec3::splat(0.30),
            engine::STONE,
            left,
            Vec3::new(4., 1., 2.),
            0.,
        );
        chunk.at.y += 0.1;
        add_piece(
            &mut war,
            &mut commands,
            &mut meshes,
            &mats,
            chunk,
            soup,
            id,
            Stuff::Ashlar,
            0.,
        );
    }
}

/// Everybody who stands about, as they are drawn.
fn bystanders(
    people: &Query<(&ResidentVisual, &GlobalTransform)>,
    control: &direct::Control,
) -> Vec<(usize, Vec3, f32)> {
    let shift = Vec3::new(control.origin.x as f32, 0., control.origin.y as f32);
    people
        .iter()
        .filter_map(|(v, t)| Some((roster::index_of(&v.0)?, t.translation() + shift, 1.68)))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn add_piece(
    war: &mut War,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &Materials,
    chunk: Chunk,
    soup: Arc<Soup>,
    house: Option<BuildingId>,
    stuff: Stuff,
    volume: f32,
) {
    let Some(root) = war.root else { return };
    let entity = commands
        .spawn((
            stand::mesh_pair(meshes.add((*soup).clone().mesh()), mats),
            Transform::from_translation(chunk.at).with_rotation(chunk.turn),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    war.pieces.push(Piece {
        chunk,
        entity,
        soup,
        house,
        stuff,
        hit: Vec::new(),
        volume,
    });
}

/// Dust that is thrown up.
fn burst(
    war: &mut War,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    time: &Time,
    at: Vec3,
    size: f32,
    push: Vec3,
) {
    let (Some(root), Some(air)) = (war.root, war.air.clone()) else {
        return;
    };
    if war.bursts.len() > 40 {
        return;
    }
    let now = time.elapsed_secs_wrapped();
    let n = (9. * size) as usize + 5;
    let all: Vec<Puff> = (0..n)
        .map(|_| {
            let (a, r, u) = (war.draw() * TAU, war.draw(), war.draw());
            let out = Vec3::new(a.sin(), 0.25 + 0.9 * u, a.cos());
            Puff {
                kind: Kind::Dust,
                at: out * 0.35 * size * r,
                speed: out * size * (1.0 + 2.6 * r) + push,
                from: now + 0.12 * u,
                life: 2.6 + 2.6 * war.draw() + size * 0.4,
                wide: size * (0.8 + 0.7 * r),
                much: 0.60,
                seed: war.draw(),
            }
        })
        .collect();
    let e = commands
        .spawn((
            Mesh3d(meshes.add(fume::mesh(&all))),
            MeshMaterial3d(air),
            NoFrustumCulling,
            Transform::from_translation(at),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    war.bursts.push((e, 7.));
}

/// What breaks off comes loose, falls, hits, and comes to lie.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tumble(
    mut commands: Commands,
    mut war: ResMut<War>,
    mut village: ResMut<Village>,
    control: Res<direct::Control>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (session, time, sound): (Res<SimulationSession>, Res<Time>, Option<Res<Sound>>),
    camera: Lens,
    mut shapes: Query<&mut Mesh3d>,
    mut places: Query<&mut Transform, Without<Camera>>,
    people: Query<(&ResidentVisual, &GlobalTransform)>,
) {
    let Some(mats) = mats else { return };
    if war.broken.is_empty() && war.pieces.is_empty() {
        return;
    }
    let lens = ears(&camera, &control);
    let sound = sound.as_deref();
    let war = &mut *war;
    let village = &mut *village;

    // Cut up, and drawn as they are now.
    let mut loose: Vec<(BuildingId, Look)> = Vec::new();
    let flying = war
        .pieces
        .iter()
        .filter(|p| p.chunk.rests.is_none())
        .count();
    let room = MOST.saturating_sub(flying);
    for (&id, b) in &mut war.broken {
        if let Some(made) = b.split.as_mut().and_then(|t| block_on(poll_once(t))) {
            b.split = None;
            b.shards = Some(Arc::new(made));
        }
        if let Some(look) = b.look.as_mut().and_then(|t| block_on(poll_once(t))) {
            b.look = None;
            b.shown = Some(look.changed);
            loose.push((id, look));
        }
        let touched = b.shown.is_some() || b.ruin.changed > 0 || !b.falls.is_empty();
        let old = touched && b.shown != Some(b.ruin.changed);
        let dt = time.delta_secs();
        b.drawn += dt;
        b.still = if old || b.look.is_some() || b.split.is_some() || b.ruin.burning() {
            0.
        } else {
            b.still + dt
        };
        if b.still > STILL {
            // Some ten megabytes that are quickly made again.
            b.shards = None;
        }
        if !old || b.look.is_some() {
            continue;
        }
        let far = b.zero.distance(lens.at);
        if b.shards.is_none() {
            if let Some(r) = village.ledger.buildings.get(&id) {
                b.cut(&r.blueprint, &control, far < 45.);
            }
        } else if b.drawn >= b.waits(far < 25.)
            && let Some(shards) = b.shards.clone()
        {
            b.drawn = 0.;
            let (ruin, falls, seed) = (b.ruin.clone(), std::mem::take(&mut b.falls), b.seed);
            b.look = Some(
                AsyncComputeTaskPool::get()
                    .spawn(async move { shards::look(&shards, &ruin, falls, room, seed) }),
            );
        }
    }
    let mut dust = Vec::new();
    for (id, look) in loose {
        let Look {
            stands,
            loose,
            dust: rest,
            ..
        } = look;
        let b = war.broken.get_mut(&id).expect("just seen");
        let (zero, turn, stuff, top) = (b.zero, b.turn, b.ruin.stuff, b.ruin.floor);
        b.mesh = Some(meshes.add(stands));
        b.hung = None;
        village.wrecks.insert(id);
        for f in rest {
            let p = &b.ruin.parts[f.part];
            let at = b.world(p.heart);
            dust.push((
                f64::from(f.after),
                at,
                p.mass / stuff.dense(),
                stuff,
                p.char(),
                top,
            ));
        }
        let black: Vec<f32> = b.ruin.parts.iter().map(|p| p.char()).collect();
        for l in loose {
            let Loose {
                soup,
                at,
                half,
                mass,
                part,
                after,
                push,
            } = l;
            let r = |k: i32| kit::roll(b_seed(id, part), k, at.y as i32) - 0.5;
            // Out a little, and turning: nothing falls quite straight.
            let speed = push + Vec3::new(r(1), 0.2 * r(2), r(3)) * 1.3;
            let spin = Vec3::new(r(4), r(5), r(6)) * 3.2 + push.cross(Vec3::Y) * -0.25;
            let wait = f32::from(after) * 0.11 + (r(7) + 0.5) * 0.16 * f32::from(after.min(1));
            let mut chunk = Chunk::new(
                zero + turn * at,
                half,
                mass,
                turn * speed,
                turn * spin,
                wait,
            );
            chunk.turn = turn;
            let volume = mass / stuff.dense() * rubble::LOOSE * 0.75 * (1. - 0.6 * black[part]);
            add_piece(
                war,
                &mut commands,
                &mut meshes,
                &mats,
                chunk,
                Arc::new(soup),
                Some(id),
                stuff,
                volume,
            );
        }
    }
    for (after, at, volume, stuff, black, _) in dust {
        war.due.push((after as f32 * 0.11 + 0.8, at, volume));
        war.pour(at, 1.0, volume * rubble::LOOSE, stuff, black);
    }
    // The meshes hang where the house does, even if that was put up anew.
    for (id, b) in &mut war.broken {
        let (Some(mesh), Some(slot)) = (&b.mesh, village.visuals.get(id)) else {
            continue;
        };
        if b.hung == Some(slot.shell) {
            continue;
        }
        b.hung = Some(slot.shell);
        let empty = war
            .empty
            .get_or_insert_with(|| meshes.add(Kit::new(1., false, false).mesh()))
            .clone();
        for (e, m) in [(slot.shell, mesh.clone()), (slot.roof, empty)] {
            if let Ok(mut shape) = shapes.get_mut(e) {
                shape.0 = m;
                commands.entity(e).remove::<Aabb>();
            }
        }
        // What lay on a floor that is gone falls on.
        for p in war.pieces.iter_mut().filter(|p| p.house == Some(*id)) {
            if p.chunk.rests == Some(Bed::Floor) {
                p.chunk.wake();
            }
        }
    }

    if session.0.is_paused() {
        return;
    }
    war.rest += time.delta_secs().min(0.05);
    let steps = (war.rest / STEP) as i32;
    war.rest -= steps as f32 * STEP;
    let busy = war.pieces.iter().any(|p| p.chunk.rests.is_none());
    if busy && steps > 0 {
        let crowd = bystanders(&people, &control);
        let (heap, broken) = (&war.heap, &war.broken);
        let mut knocks = Vec::new();
        let mut hits = Vec::new();
        for p in war.pieces.iter_mut().filter(|p| p.chunk.rests.is_none()) {
            let house = p.house.and_then(|h| broken.get(&h));
            let ground = |q: Vec3| base(house, &control, q);
            let wall = |a: Vec3, b: Vec3| {
                let h = house?;
                h.ruin
                    .wall_between(h.local(a), h.local(b))
                    .map(|normal| h.turn * normal)
            };
            let world = rubble::World {
                ground: &ground,
                wall: &wall,
            };
            let mut struck = 0_f32;
            for _ in 0..steps {
                let was = p.chunk.at;
                p.chunk.step(heap, &world);
                struck = struck.max(p.chunk.struck);
                if p.chunk.waits > 0. || p.chunk.rests.is_some() {
                    continue;
                }
                for &(who, feet, tall) in &crowd {
                    if was.distance_squared(feet) > 25. || p.hit.contains(&who) {
                        continue;
                    }
                    if let Some(up) = p.chunk.meets(was, feet, tall)
                        && let Some(harm) = rubble::harm(p.chunk.mass, p.chunk.speed, up)
                    {
                        p.hit.push(who);
                        hits.push(Hit {
                            who,
                            harm,
                            up,
                            way: p.chunk.speed,
                        });
                        // It gives some of its force to them.
                        p.chunk.speed *= p.chunk.mass / (p.chunk.mass + 40.);
                    }
                }
            }
            if struck > 3.2 && p.chunk.mass > 25. {
                knocks.push((p.chunk.at, struck, p.chunk.mass));
            }
        }
        war.hits.extend(hits);
        knocks.sort_by(|a, b| (b.1 * b.2).total_cmp(&(a.1 * a.2)));
        for (i, (at, hard, mass)) in knocks.into_iter().take(5).enumerate() {
            if i < 2 {
                let pitch = 1.15 - (mass / 900.).min(0.3);
                lens.hear(
                    sound,
                    TimberSfx::Debris,
                    at,
                    (hard * mass / 1600.).clamp(0.15, 0.9),
                    pitch,
                );
            }
            if mass > 60. {
                burst(
                    war,
                    &mut commands,
                    &mut meshes,
                    &time,
                    at,
                    (hard * 0.09).clamp(0.5, 1.3),
                    Vec3::ZERO,
                );
            }
            topple(war, village, &mut commands, &mut meshes, &mats, at, mass);
        }
    }
    let mut lies = Vec::new();
    for (i, p) in war.pieces.iter().enumerate() {
        if let Ok(mut t) = places.get_mut(p.entity) {
            let at = Transform::from_translation(p.chunk.at).with_rotation(p.chunk.turn);
            if *t != at {
                *t = at;
            }
        }
        if p.chunk.rests == Some(Bed::Ground) {
            lies.push(i);
        }
    }
    for i in lies.into_iter().rev() {
        let p = war.pieces.swap_remove(i);
        let at = Transform::from_translation(p.chunk.at).with_rotation(p.chunk.turn);
        if p.volume > 0.004 {
            let wide = p.chunk.half.x.max(p.chunk.half.z);
            war.pour(p.chunk.at, wide, p.volume, p.stuff, 0.);
        }
        let t = (
            (p.chunk.at.x as i32).div_euclid(TILE),
            (p.chunk.at.z as i32).div_euclid(TILE),
        );
        let l = war.litter.entry(t).or_default();
        l.all.push(Rest { soup: p.soup, at });
        l.loose.push(p.entity);
    }
}

fn b_seed(id: BuildingId, part: usize) -> u64 {
    id.0 << 9 ^ part as u64
}

/// What something lands on: the lowest floor of its house and the ground are
/// where the heap grows, the storeys are not.
fn base(house: Option<&Broken>, control: &direct::Control, q: Vec3) -> (f32, Bed) {
    if let Some(h) = house {
        let p = h.local(q);
        let cell = i8::try_from(p.x.floor() as i32)
            .ok()
            .zip(i8::try_from(p.z.floor() as i32).ok());
        if cell.is_some_and(|c| h.ruin.part(c.0, c.1, 0).is_some()) {
            let y = h.ruin.floor_under(p).unwrap_or(h.ruin.floor);
            let up = y > h.ruin.floor + 0.1;
            return (y + h.zero.y, if up { Bed::Floor } else { Bed::Ground });
        }
    }
    (control.earth.height(q.x, q.z), Bed::Ground)
}

/// Stalls, carts and barrels under it break.
fn topple(
    war: &mut War,
    village: &mut Village,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &Materials,
    at: Vec3,
    mass: f32,
) {
    let Some(town) = &mut village.town else {
        return;
    };
    let near = town.things.iter().position(|t| {
        let (half, deep) = t.kind.half();
        let r = half.max(deep) as f32 * 0.1 + 0.4;
        Vec2::from(t.at).distance_squared(at.xz()) < r * r
    });
    let Some(k) = near.filter(|_| mass > 45.) else {
        return;
    };
    let thing = Arc::make_mut(town).things.remove(k);
    village.toppled.push(thing.at);
    war.walk.get_or_insert(1.);
    let mut kit = Kit::new(1., false, true);
    kit.block(
        Vec3::new(-0.45, -0.025, -0.08),
        Vec3::new(0.45, 0.025, 0.08),
        Timber,
        Vec3::splat(0.85),
    );
    let board = Arc::new(Soup::of(&kit.mesh()));
    for i in 0..7 {
        let a = i as f32 * 0.9;
        let out = Vec3::new(a.sin(), 1.3, a.cos());
        let mid = Vec3::new(thing.at[0], at.y.max(0.) + 0.5, thing.at[1]);
        let chunk = Chunk::new(
            mid + out * 0.3,
            Vec3::new(0.45, 0.025, 0.08),
            7.,
            out * (1.2 + 1.6 * war.draw()),
            Vec3::new(6. * war.draw(), 3., 5. * war.draw()),
            0.,
        );
        add_piece(
            war,
            commands,
            meshes,
            mats,
            chunk,
            board.clone(),
            None,
            Stuff::Timber,
            0.,
        );
    }
}

/// Fire goes on, from part to part and from house to house.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn burn(
    mut commands: Commands,
    mut war: ResMut<War>,
    mut village: ResMut<Village>,
    control: Res<direct::Control>,
    mut meshes: ResMut<Assets<Mesh>>,
    (session, time, weather, day): (
        Res<SimulationSession>,
        Res<Time>,
        Option<Res<weather::Weather>>,
        Option<Res<daylight::Day>>,
    ),
    mut fumes: Option<ResMut<Assets<Fume>>>,
    mut din: ResMut<Din>,
    camera: Lens,
    (sound, mut lamps, mut shapes): (
        Option<Res<Sound>>,
        Query<&mut PointLight>,
        Query<&mut Mesh3d>,
    ),
) {
    if war.broken.is_empty() || session.0.is_paused() {
        if din.fire != 0. {
            din.fire = 0.;
        }
        return;
    }
    let war = &mut *war;
    let dt = time.delta_secs().min(0.1);
    let lens = ears(&camera, &control);
    war.fire_rest += dt;
    let due = war.fire_rest >= FIRE_STEP;
    let wet = weather.as_ref().map_or(0., |w| w.rain());
    let wind = breeze::velocity(lens.at.xz(), time.elapsed_secs_wrapped());
    let wind = Vec3::new(wind.x, 0., wind.y);
    if due {
        let step = std::mem::take(&mut war.fire_rest);
        let mut glows = [(BuildingId(0), Vec3::ZERO, 0.); FIRES];
        let mut active = 0;
        for (&id, b) in &mut war.broken {
            if !b.ruin.burning() {
                continue;
            }
            b.glow.take();
            let falls = b.ruin.burn(step, b.turn.inverse() * wind, wet);
            if let Some(record) = village
                .ledger
                .buildings
                .get_mut(&id)
                .filter(|r| r.scorched())
            {
                record.remember_fire(&b.ruin);
                village.area_dirty |= !falls.is_empty();
            }
            if falls.len() > 6 {
                let at = b.world(b.ruin.parts[falls[0].part].heart);
                lens.hear(sound.as_deref(), TimberSfx::Collapse, at, 0.9, 1.05);
                war.frights.push(Fright {
                    at,
                    loud: 26.,
                    seen: 55.,
                    much: 1.1,
                });
            }
            b.falls.extend(falls);
            if let Some((at, much)) = b.glow() {
                if active < FIRES {
                    glows[active] = (id, b.world(at), much);
                    active += 1;
                }
                war.frights.push(Fright {
                    at: b.world(at),
                    loud: 11. + much.min(10.),
                    seen: 22. + 2. * much.min(14.),
                    much: 0.10,
                });
            }
        }
        // Heat goes straight across a lane; sparks go with the wind.
        if active < FIRES {
            for &(id, at, much) in &glows[..active] {
                let spark = war.draw() < 0.010 * much.min(14.) * step * (1. - wet);
                let far = 5. + 13. * war.draw();
                let side = war.draw() - 0.5;
                let way = wind.normalize_or(Vec3::X);
                let lands = at + way * far + way.cross(Vec3::Y) * side * far * 0.7;
                let spark_target = spark.then(|| house_at(&village, lands)).flatten();
                let near = village
                    .ledger
                    .buildings
                    .iter()
                    .filter(|(other, b)| **other != id && b.is_complete())
                    .filter_map(|(other, b)| {
                        let o = b.blueprint.world_point(30, 30);
                        let mid = Vec2::new(scene_units(o.x), scene_units(o.z));
                        let close = mid.distance(at.xz()) < 9. && much > 4.;
                        let lit = spark_target == Some(*other);
                        (close || lit).then_some((*other, lit))
                    });
                for (other, lit) in near {
                    // Only what gets warm is looked at closely.
                    stand_by(war, &village, &control, other);
                    let b = war.broken.get_mut(&other).expect("prepared");
                    if lit {
                        let roof = Vec3::new(lands.x, b.zero.y + b.ruin.top() + 0.5, lands.z);
                        b.heat(b.local(roof), 1.6, 1.5);
                    } else {
                        let heat = 0.045 * (much / 10.).min(1.6) * step * (1. - 0.8 * wet);
                        b.heat(b.local(at), 9., heat);
                    }
                }
            }
        }
    }
    let mut loud = 0_f32;
    let mut lit = [(f32::INFINITY, BuildingId(0)); LIGHTS];
    for (&id, b) in &war.broken {
        if let Some((at, much)) = b.glow() {
            let far = (b.world(at)).distance(lens.at);
            loud += (much / 9.).min(1.) / (1. + (far / 11.).powi(2));
            if far < lit[LIGHTS - 1].0 {
                lit[LIGHTS - 1] = (far, id);
                lit.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            }
        }
    }
    din.fire = loud.min(1.);
    let now = time.elapsed_secs();
    let (Some(root), Some(air)) = (war.root, war.air.clone()) else {
        return;
    };
    for (&id, b) in &mut war.broken {
        let glow = b.glow();
        let Some((at, much)) = glow else {
            for e in [b.fume.take(), b.light.take()].into_iter().flatten() {
                commands.entity(e).despawn();
            }
            continue;
        };
        b.fresh -= dt;
        if b.fresh <= 0. {
            b.fresh = 0.6;
            let mesh = meshes.add(fume::mesh(&flames(&b.ruin, b.seed)));
            if let Some(e) = b.fume {
                if let Ok(mut m) = shapes.get_mut(e) {
                    m.0 = mesh;
                }
            } else {
                let e = (
                    Mesh3d(mesh),
                    MeshMaterial3d(air.clone()),
                    NoFrustumCulling,
                    Transform::from_translation(b.zero).with_rotation(b.turn),
                    Visibility::Inherited,
                    ChildOf(root),
                );
                b.fume = Some(commands.spawn(e).id());
            }
        }
        if lit.iter().any(|p| p.1 == id) {
            let t = now + id.0 as f32 * 1.7;
            let live = 1. + 0.16 * (t * 9.3).sin() * (t * 5.1).cos() + 0.08 * (t * 21.).sin();
            let bright = 90_000. * (much / 3.).min(5.) * live;
            if let Some(mut lamp) = b.light.and_then(|e| lamps.get_mut(e).ok()) {
                lamp.intensity = bright;
            } else if b.light.is_none() {
                let e = (
                    PointLight {
                        color: Color::srgb(1., 0.52, 0.20),
                        intensity: bright,
                        range: 26.,
                        radius: 0.8,
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(b.world(at) + Vec3::Y * 1.8),
                    ChildOf(root),
                );
                b.light = Some(commands.spawn(e).id());
            }
        } else if let Some(e) = b.light.take() {
            commands.entity(e).despawn();
        }
    }
    if let Some(fumes) = fumes.as_mut() {
        let light = day.map_or(1., |d| d.light);
        let want = wind.extend(light);
        // Not every frame: the material goes to the card each time.
        if due && let Some(m) = fumes.get_mut(&air) {
            m.air = want;
        }
    }
}

/// Flames, smoke and sparks of a house as it burns now.
fn flames(ruin: &Ruin, seed: u64) -> Vec<Puff> {
    let mut out = Vec::new();
    let all: Vec<_> = ruin
        .parts
        .iter()
        .enumerate()
        .filter(|p| p.1.flame() > 0.04)
        .collect();
    // The more there are, the fewer each has.
    let skip = all.len().div_ceil(46).max(1);
    for (i, p) in all {
        if i % skip != 0 {
            continue;
        }
        let f = p.flame();
        let r = |k: i32| kit::roll(seed ^ i as u64, k, 9);
        for k in 0..3 {
            let at = p.heart
                + Vec3::new(
                    r(k * 7) - 0.5,
                    0.7 * r(k * 7 + 1) - 0.15,
                    r(k * 7 + 2) - 0.5,
                ) * 1.1;
            out.push(Puff {
                kind: Kind::Flame,
                at,
                speed: Vec3::Y * (1.1 + 1.3 * r(k * 7 + 3)),
                from: r(k * 7 + 4),
                life: 0.65 + 0.5 * r(k * 7 + 5),
                wide: 0.50 + 0.85 * f,
                much: 0.35 + 0.6 * f,
                seed: r(k * 7 + 6),
            });
        }
        if i % 2 == 0 {
            out.push(Puff {
                kind: Kind::Smoke,
                at: p.heart + Vec3::Y * 0.8,
                speed: Vec3::Y * (1.7 + 1.1 * r(30)),
                from: r(31),
                life: 5. + 3. * r(32),
                wide: 2.2 + 1.9 * f,
                much: 0.45 + 0.50 * f,
                seed: r(33),
            });
        }
        if i % 3 == 0 {
            out.push(Puff {
                kind: Kind::Halo,
                at: p.heart + Vec3::Y * 0.6,
                speed: Vec3::Y,
                from: 0.,
                life: 1.,
                wide: 2.6 + 1.6 * f,
                much: 0.30 * f,
                seed: r(34),
            });
        }
        out.push(Puff {
            kind: Kind::Ember,
            at: p.heart,
            speed: Vec3::new(r(40) - 0.5, 2.4 + 2. * r(41), r(42) - 0.5),
            from: r(43),
            life: 1.8 + 1.8 * r(44),
            wide: 0.030,
            much: f,
            seed: r(45),
        });
    }
    out
}

/// Heaps, what lies on them, old dust, and where one can still walk.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn settle(
    mut commands: Commands,
    mut war: ResMut<War>,
    mut village: ResMut<Village>,
    mut control: ResMut<direct::Control>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    time: Res<Time>,
    mut shapes: Query<&mut Mesh3d>,
) {
    let Some(mats) = mats else { return };
    let Some(root) = war.root else { return };
    let war = &mut *war;
    let dt = time.delta_secs();
    war.bursts.retain_mut(|(e, left)| {
        *left -= dt;
        if *left <= 0. {
            commands.entity(*e).despawn();
        }
        *left > 0.
    });
    let mut puffs = Vec::new();
    war.due.retain_mut(|(wait, at, volume)| {
        *wait -= dt;
        if *wait <= 0. {
            puffs.push((*at, *volume));
        }
        *wait > 0.
    });
    puffs.truncate(4);
    for (at, _) in puffs {
        let at = at.with_y(control.earth.height(at.x, at.z) + 0.6);
        burst(war, &mut commands, &mut meshes, &time, at, 1.2, Vec3::ZERO);
    }

    let mut hang =
        |commands: &mut Commands, meshes: &mut Assets<Mesh>, e: &mut Option<Entity>, mesh: Mesh| {
            let mesh = meshes.add(mesh);
            if let Some(e) = *e {
                if let Ok(mut m) = shapes.get_mut(e) {
                    m.0 = mesh;
                }
                commands.entity(e).remove::<Aabb>();
            } else {
                let new = (
                    stand::mesh_pair(mesh, &mats),
                    Transform::default(),
                    Visibility::Inherited,
                    ChildOf(root),
                );
                *e = Some(commands.spawn(new).id());
            }
        };
    let flying = war.pieces.iter().any(|p| p.chunk.rests.is_none());
    for l in war.litter.values_mut() {
        if let Some((task, n)) = &mut l.job {
            if let Some(mesh) = block_on(poll_once(task)) {
                let n = *n;
                l.job = None;
                hang(&mut commands, &mut meshes, &mut l.baked, mesh);
                for e in l.loose.drain(..n) {
                    commands.entity(e).despawn();
                }
            }
            continue;
        }
        if l.loose.len() >= 24 || !flying && !l.loose.is_empty() {
            // The oldest lie deepest and are not seen any more.
            if l.all.len() > 420 {
                l.all.drain(..120);
            }
            let all: Vec<_> = l.all.iter().map(|r| (r.soup.clone(), r.at)).collect();
            let job = AsyncComputeTaskPool::get().spawn(async move {
                let mut out = Soup::default();
                for (s, at) in all {
                    out.add(&s, &at);
                }
                out.mesh()
            });
            l.job = Some((job, l.loose.len()));
        }
    }
    let mut started = 0;
    for (&t, tile) in &mut war.tiles {
        if let Some(mesh) = tile.job.as_mut().and_then(|j| block_on(poll_once(j))) {
            tile.job = None;
            hang(&mut commands, &mut meshes, &mut tile.entity, mesh);
        }
        if !tile.dirty || tile.job.is_some() || started >= 2 {
            continue;
        }
        started += 1;
        tile.dirty = false;
        let n = (TILE as f32 / SQUARE) as i32;
        let (x0, z0) = (t.0 * n, t.1 * n);
        // High and low of every corner, with what it lies on.
        let mut land = Vec::with_capacity(((n + 1) * (n + 1)) as usize);
        for j in 0..=n {
            for i in 0..=n {
                let (x, z) = ((x0 + i) as f32 * SQUARE, (z0 + j) as f32 * SQUARE);
                let h = war.heap.high(x, z);
                let p = Vec3::new(x, 0., z);
                let house = if h > 0. { house_at(&village, p) } else { None };
                let low = base(
                    house.and_then(|h| war.broken.get(&h)),
                    &control,
                    p + Vec3::Y * -90.,
                )
                .0;
                let kind = war
                    .kinds
                    .get(&(x0 + i.min(n - 1), z0 + j.min(n - 1)))
                    .copied()
                    .unwrap_or((Stuff::Timber, 0.));
                land.push((h, low, kind));
            }
        }
        tile.job =
            Some(AsyncComputeTaskPool::get().spawn(async move { heap_mesh(&land, n, x0, z0) }));
    }
    if let Some(wait) = &mut war.walk {
        *wait -= dt;
        if *wait <= 0. {
            war.walk = None;
            let earth = &control.earth;
            village.new_heaps = Some(war.bars(|x, z| earth.height(x, z)));
            // No grass and no bush grows on through the stones.
            let under: Vec<_> = control
                .sites
                .iter()
                .filter(|id| {
                    let p = id.position();
                    war.heap.high(scene_units(p.x), scene_units(p.z)) > 0.15
                })
                .copied()
                .collect();
            for id in under {
                control.sites.remove(&id);
                control.removed.insert(id);
            }
        }
    }
}

/// Broken stone, plaster and splinters as they lie.
fn heap_mesh(land: &[(f32, f32, (Stuff, f32))], n: i32, x0: i32, z0: i32) -> Mesh {
    let mut k = Kit::new(1., false, false);
    let at = |i: i32, j: i32| land[(j * (n + 1) + i) as usize];
    let point = |i: i32, j: i32| {
        let (h, low, _) = at(i, j);
        let (x, z) = (x0 + i, z0 + j);
        let jag = (kit::roll(3, x, z) - 0.5) * (0.28 * h).min(0.16);
        let sink = if h < 0.03 { -0.05 } else { 0. };
        Vec3::new(x as f32 * SQUARE, low + h + jag + sink, z as f32 * SQUARE)
    };
    for j in 0..n {
        for i in 0..n {
            let all = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let most = all.iter().map(|a| a.0).fold(0., f32::max);
            if most < 0.03 {
                continue;
            }
            let (stuff, black) = all[0].2;
            let (s, tint) = match stuff {
                Stuff::Hide => (Earth, Vec3::new(0.82, 0.76, 0.68)),
                Stuff::Timber => (Daub, Vec3::new(0.80, 0.76, 0.70)),
                Stuff::Masonry => (Rubble, Vec3::new(1.02, 0.92, 0.82)),
                Stuff::Ashlar => (Rubble, Vec3::splat(0.98)),
            };
            let tint = tint * (1. - 0.75 * black);
            let p = [
                point(i, j),
                point(i, j + 1),
                point(i + 1, j + 1),
                point(i + 1, j),
            ];
            let normal = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y);
            let corners = p.map(|p| {
                let bump = Vec3::new((p.x * 9.7).sin(), 1.6, (p.z * 8.9).cos());
                (
                    (p),
                    (normal + bump * 0.35).normalize(),
                    Vec2::new(p.x, p.z),
                    tint,
                )
            });
            k.fan(&corners, s);
            let (x, z) = (x0 + i, z0 + j);
            let many = if most > 0.25 { 3 } else { 1 };
            for m in 0..many {
                let r = |c: i32| kit::roll(11 + m as u64, x * 5 + c, z);
                if r(0) > 0.72 {
                    continue;
                }
                let (u, v) = (r(1), r(2));
                let low = p[0].lerp(p[3], u).lerp(p[1].lerp(p[2], u), v);
                let size = (0.05 + 0.11 * r(3) * r(3)) * (0.6 + most.min(1.));
                let (skin, shade) = match (stuff, m) {
                    (Stuff::Hide, _) | (Stuff::Timber, 1) => (Timber, 0.7),
                    (Stuff::Timber, _) => (Daub, 0.95),
                    (Stuff::Masonry, 0) => (Brick, 0.95),
                    (Stuff::Masonry, 1) => (Plaster, 0.9),
                    _ => (Stone, 0.95),
                };
                let tint = Vec3::splat(shade * (0.8 + 0.3 * r(4))) * (1. - 0.75 * black);
                if skin == Timber {
                    let a = r(5) * TAU;
                    let d = Vec3::new(a.sin(), 0.3 * (r(6) - 0.4), a.cos()) * (0.25 + 0.45 * r(7));
                    k.beam(low - d, low + d, 0.05, 0.09, Vec3::Y, Timber, tint);
                } else {
                    let half = Vec3::new(size * (0.8 + r(5)), size * 0.75, size * (0.8 + r(6)));
                    k.stone(low, half, (x * 71 + z * 13 + m) as u64, skin, tint);
                }
            }
        }
    }
    k.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rubble_bars_the_way_where_it_is_high_and_is_walked_over_where_it_is_low() {
        let mut war = War::default();
        war.pour(Vec3::new(4., 0., 4.), 1., 3., Stuff::Masonry, 0.);
        let (walls, floors) = war.bars(|_, _| 1.);
        assert!(!walls.is_empty() && !floors.is_empty());
        let mid = GroundPoint { x: 40, z: 40 };
        let holds = |r: &WalkRect| {
            (r.min.x..=r.max.x).contains(&mid.x) && (r.min.z..=r.max.z).contains(&mid.z)
        };
        assert!(walls.iter().any(holds));
        assert!(floors.iter().all(|f| f.1 > 1. && f.1 < 1. + BARS));
        assert!(war.tiles.values().any(|t| t.dirty));
    }

    #[test]
    fn lava_reaches_a_cottage_without_a_siege_and_cools_afterward() {
        terrain::elsewhere(Some(4217));
        let (river, _, tick) = highlands::activity::test_flow();
        let mut village = Village::default();
        super::super::lava_preview(&mut village, river);
        let mut c = direct::Control::default();
        c.water.clock = tick;
        let mut war = War {
            last_lava: tick - 1,
            ..default()
        };
        for _ in 0..4 {
            inundate(&mut war, &mut village, &c);
            c.water.clock += 1;
        }
        let record = village.ledger.buildings.values().next().unwrap();
        assert!(village.ledger.valid() && record.ruin().unwrap().burning());
        let left = record.ruin().unwrap().parts;
        c.water.clock += u64::from(DAY);
        inundate(&mut war, &mut village, &c);
        assert_eq!(
            village
                .ledger
                .buildings
                .values()
                .next()
                .unwrap()
                .ruin()
                .unwrap()
                .parts,
            left
        );
        terrain::elsewhere(None);
    }

    #[test]
    fn soot_waits_to_be_drawn_and_a_wall_that_falls_does_not() {
        let bp = generate_house(
            3,
            Era::Medieval,
            CultureKey::RiverCurrent,
            GroundPoint { x: 0, z: 0 },
            HousePreset::FamilyHome,
        );
        let mut b = Broken::new(Ruin::new(&bp), Vec3::ZERO, 3);
        // What was only hit is shown at once.
        assert_eq!(b.waits(true), 0.);
        assert_eq!(b.glow(), None);
        b.heat(b.ruin.parts[b.ruin.parts.len() / 2].heart, 30., 40.);
        assert!(b.glow().is_some());
        assert_eq!(b.glow(), b.ruin.glow());
        b.glow.take();
        b.ruin.burn(FIRE_STEP, Vec3::X, 0.);
        assert_eq!(b.glow(), b.ruin.glow());
        assert!(b.ruin.burning());
        b.shown = Some(0);
        b.falls.clear();
        assert!(b.waits(true) >= 1. && b.waits(false) > b.waits(true));
        let at = Vec3::new(3., b.ruin.floor + 1.5, -1.);
        b.falls = b.ruin.strike(at, Vec3::Z * 46., engine::STONE).falls;
        assert!(b.falls.len() > 2);
        assert_eq!(b.waits(false), 0.);
    }

    #[test]
    fn a_house_that_burns_has_flames_and_smoke_but_not_too_many() {
        let bp = generate_house(
            3,
            Era::Medieval,
            CultureKey::RiverCurrent,
            GroundPoint { x: 0, z: 0 },
            HousePreset::FamilyHome,
        );
        let mut ruin = Ruin::new(&bp);
        ruin.light(ruin.parts[ruin.parts.len() / 2].heart, 30., 40.);
        let all = flames(&ruin, 3);
        assert!(all.iter().any(|p| p.kind == Kind::Smoke));
        // The glow is wide, so there is little of it.
        let glow = all.iter().filter(|p| p.kind == Kind::Halo).count();
        assert!((1..=46).contains(&glow), "{glow}");
        assert!((20..320).contains(&all.len()), "{}", all.len());
    }
}
