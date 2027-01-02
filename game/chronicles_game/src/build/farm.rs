//! Beds in the ground: the hoe, the seed, the water and the harvest of the
//! player, and of those in town who live off the land. What a bed does is
//! decided by [`chronicles_core::farm`]; here it is worked and drawn.
pub(super) mod pasture;
pub(crate) use pasture::yard_walls;
use super::{
    chores::Chores,
    kit::{self, Kit},
    materials::Yard,
    surface::{Materials, Surface::*},
    *,
};
use crate::skin::{Ink, Shows, Tone};
use crate::talk::hire::{row, square, write};
use chronicles_core::Tread;
use chronicles_core::farm::{Bed, Crop, FarmError, REACH, Stage, Task, Yield, spot};
use inventory::ItemKind;
use std::f32::consts::{PI, TAU};

/// Seconds for a bed, for the player and for somebody who does it all day.
const WORK: f32 = 1.2;
pub(crate) const TOIL: f32 = 4.;
/// How many live off the land, and what each of them looks after.
const FARMERS: usize = 3;
pub(crate) const FIELD: (i32, i32) = (5, 4);
/// Beds are drawn by the square, this many metres wide.
const SIDE: i32 = 8;
/// Farther away nothing of it is drawn, in metres.
const SEEN: f32 = 110.;

type Cell = (i32, i32);

#[derive(Resource, Default)]
pub(crate) struct Farm {
    /// What the player means to sow, while they have the hoe out.
    pub hoe: Option<Crop>,
    /// The bed the player is at, and for how long.
    work: Option<(Cell, f32)>,
    facing: Vec2,
    stood: Option<GroundPoint>,
    /// Who has a field, and for how long they are at a bed of it.
    hands: Vec<Hand>,
    next: f32,
    turn: u32,
}

struct Hand {
    who: usize,
    crop: Crop,
    cells: Vec<Cell>,
    at: Option<(Cell, f32)>,
}

fn cell(p: GroundPoint) -> Cell {
    (p.x.div_euclid(10), p.z.div_euclid(10))
}

/// Reserve all of the yard even while the keeper is still gathering timber.
pub(crate) fn occupied(engine: &SimulationEngine, bp: &Blueprint) -> bool {
    let Some(r) = bp.footprint_rect(4) else {return false};
    let beds = engine.world().farm.beds();
    let start = beds.partition_point(|b| b.place().x < r.min.x);
    beds[start..].iter().take_while(|b| b.place().x <= r.max.x)
        .any(|b| r.contains(b.place()))
        || engine.pastures().any(|(_,p)| {
            let yard = p.footprint();
            r.min.x <= yard.max.x && r.max.x >= yard.min.x
                && r.min.z <= yard.max.z && r.max.z >= yard.min.z
        })
}

/// Whether the ground here can be tilled.
pub(crate) fn fits(control: &direct::Control, at: Cell) -> bool {
    let p = spot(at);
    if !planet::home(at.0, at.1) {
        if at.0.abs() >= planet::EAST / 10 || at.1.abs() >= planet::POLE / 10 {
            return false;
        }
        let g = IVec2::new(at.0, at.1);
        let land = control.surface(g);
        if land.site.ocean || land.channel || land.flood || land.site.water > 0.
            || land.site.zone().bare() || land.site.summit.ice > 0.1
            || land.site.summit.lava > 0. || land.site.summit.trail > 0.1
            || land.site.climate.temp < Crop::Grain.least_warmth()
            || control.roofs.covers(p) || cave::at(g).is_some_and(|v|v.mouth_clear(p))
            || country::soon(g).is_some_and(|c| c.blocked(p)) {
            return false;
        }
        let mut low = land.site.bed;
        let mut high = low;
        for offset in [IVec2::X, IVec2::Y, IVec2::ONE] {
            let h = control.surface(g+offset).site.bed;
            low = low.min(h);
            high = high.max(h);
        }
        return high - low < 0.45;
    }
    let edge = terrain::LIMIT / 10 - 3;
    if at.0.abs().max(at.1.abs()) > edge
        || !terrain::dry(at.0,at.1)
        || control.lanes.at(p) != Tread::Grass
        || control.water.depth(at.0, at.1) > 0.
        || !control.area.open(p)
    {
        return false;
    }
    let high = |x: i32, z: i32| control.earth.vertex(at.0 + x, at.1 + z);
    let all = [high(0, 0), high(1, 0), high(0, 1), high(1, 1)];
    let (low, top) = all.iter().fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
    let inside = |f: &([f32; 4], f32)| {
        let (x, z) = (at.0 as f32 + 0.5, at.1 as f32 + 0.5);
        x > f.0[0] && z > f.0[1] && x < f.0[2] && z < f.0[3]
    };
    top - low < 0.45
        && !control.building_floors.iter().any(inside)
        && control
            .remote
            .floor(IVec2::new(at.0, at.1), 0.5, 0.5)
            .is_none()
}

pub(crate) fn act(task: Task) -> bool {
    matches!(task, Task::Till | Task::Weed | Task::Clear)
}

fn said(y: Yield) -> String {
    match y.task {
        Task::Till => "Tanah diolah".into(),
        Task::Sow => "Benih ditanam".into(),
        Task::Water => "Disiram".into(),
        Task::Weed => "Gulma dicabut".into(),
        Task::Clear => "Tanaman mati dibenamkan".into(),
        Task::Reap if y.fibre > 0 => format!("Panen: +{} serat, +{} benih", y.fibre, y.seeds),
        Task::Reap => format!("Panen: +{} makanan, +{} benih", y.meals, y.seeds),
    }
}

fn why(e: FarmError) -> &'static str {
    match e {
        FarmError::Theirs => "Bedeng ini milik orang lain",
        FarmError::NoSeed => "Benihnya habis",
        FarmError::TooFar => "Terlalu jauh",
        FarmError::Full => "Ladang sudah penuh",
        FarmError::Done => "Belum ada yang perlu dikerjakan",
        FarmError::Paused | FarmError::Unavailable => "",
    }
}

/// Keeps the ground under the beds free of grass.
fn bare(control: &mut direct::Control, at: Cell, on: bool) {
    if !planet::home(at.0, at.1) || control.paving.0.contains(&at) == on {
        return;
    }
    if on {
        control.paving.0.insert(at);
    } else {
        control.paving.0.remove(&at);
    }
}

impl Farm {
    /// Where the hoe comes down, or the bed close by that needs something.
    fn target(&self, engine: &SimulationEngine, id: &CharacterId, at: GroundPoint) -> Option<Cell> {
        let beds = &engine.world().farm;
        if self.hoe.is_some() {
            let ahead = |far: f32| {
                cell(GroundPoint {
                    x: at.x + (self.facing.x * far) as i32,
                    z: at.z + (self.facing.y * far) as i32,
                })
            };
            return Some(ahead(9.));
        }
        let far = |b: &Bed| b.place().distance_squared(at);
        let near = beds.beds().iter().filter(|b| b.owner == *id && far(b) <= 15 * 15);
        near.filter(|b| !matches!(b.wants(), None | Some(Task::Sow)))
            .min_by_key(|b| far(b))
            .map(|b| (b.x, b.z))
    }
}

/// `Shift+K` takes out the hoe and goes through the seeds; `E` works the bed.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn input(
    time: Res<Time>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut farm: ResMut<Farm>,
    mut chores: ResMut<Chores>,
    mut session: ResMut<SimulationSession>,
    village: Option<Res<Village>>,
    mut access: ParamSet<(hired::Busy, ResMut<direct::Control>)>,
    mut player: ResMut<market::Player>,
    mut yard: ResMut<Yard>,
    roster: Option<Res<roster::Roster>>,
) {
    let me = player.index;
    let Some(entry) = roster.as_ref().and_then(|r| r.entries.get(me)) else { return; };
    let id = &entry.id;
    let state = session.0.world().spatial_state(id);
    let Some(at) = state.map(|s| s.position()) else {
        return;
    };
    if let Some(was) = farm.stood.replace(at) {
        let went = Vec2::new((at.x - was.x) as f32, (at.z - was.z) as f32);
        if went != Vec2::ZERO && went.length() < 30. {
            farm.facing = went.normalize();
        }
    }
    let alive = identity::alive(&session.0, id);
    if terrain::solo() || access.p0().is() || session.0.is_paused() || !alive {
        if farm.work.take().is_some() {
            chores.digs(me, None);
        }
        return;
    }
    if keys.just_pressed(KeyCode::KeyK) && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        farm.hoe = match farm.hoe {
            None => Some(Crop::ALL[0]),
            Some(c) => Crop::ALL.get(c as usize + 1).copied(),
        };
    }
    if farm.facing == Vec2::ZERO {
        farm.facing = Vec2::Y;
    }
    let crop = farm.hoe.unwrap_or(Crop::Grain);
    let mut control = access.p1();
    let still = control.direction.x == 0 && control.direction.z == 0;
    if let Some((bed, mut done)) = farm.work {
        done += time.delta_secs();
        if !still {
            farm.work = None;
            chores.digs(me, None);
            return;
        }
        if done < WORK {
            farm.work = Some((bed, done));
            chores.age(me, done);
        } else {
            farm.work = None;
            chores.digs(me, None);
            player.feedback = match session.0.farm(id, bed, crop) {
                Ok(y) => {
                    bare(&mut control, bed, true);
                    said(y)
                }
                Err(e) => why(e).into(),
            };
        }
    }
    if farm.hoe.is_some() && farm.work.is_none() && keys.just_pressed(KeyCode::Delete) {
        let own = farm.target(&session.0, id, at);
        if let Some(bed) = own.filter(|b| session.0.abandon_bed(id, *b)) {
            bare(&mut control, bed, false);
            player.feedback = "Bedeng dibiarkan".into();
        }
    }
    let target = farm.work.map(|w| w.0).or_else(|| farm.target(&session.0, id, at));
    let Some(bed) = target else {
        return;
    };
    let known = session.0.world().farm.bed(bed);
    let task = match known {
        Some(b) if b.owner == *id => b.wants(),
        Some(_) => None,
        None => (fits(&control, bed)
            && village.as_ref().is_none_or(|v| {
                matches!(
                    v.ledger.district.at(bed),
                    None | Some(chronicles_build::district::Land::Field)
                )
            })
            && !session
                .0
                .pastures()
                .any(|(_, p)| p.footprint().contains(spot(bed))))
        .then_some(Task::Till),
    };
    let Some(task) = task else {
        return;
    };
    let p = control.local(spot(bed));
    let foot = Vec3::new(p.x, control.ground_y(p.x, p.y), p.y);
    yard.farms = Some(hud::Aim {
        at: foot + Vec3::Y * 0.9,
        face: hud::Face::Item(match (task, known.and_then(|b| b.crop)) {
            (Task::Sow, _) | (_, None) => ItemKind::Seed(crop),
            (_, Some(c)) => ItemKind::Seed(c),
        }),
        done: farm.work.map_or(0., |w| w.1 / WORK),
        press: hud::Press::Key("E"),
        lacks: task == Task::Sow && session.0.world().farm.seeds(id, crop) == 0,
        drags: false,
    });
    if farm.work.is_none() && still && keys.just_pressed(KeyCode::KeyE)
        && !keys.any_pressed([KeyCode::ControlLeft,KeyCode::ControlRight]) {
        keys.clear_just_pressed(KeyCode::KeyE);
        keys.release(KeyCode::KeyE);
        farm.work = Some((bed, 0.));
        farm.turn += 1;
        chores.digs(me, Some((foot, act(task), farm.turn)));
    }
}

pub(crate) fn grow(engine: &mut SimulationEngine, control: &direct::Control, rains: bool) {
    let mut valley = None;
    engine.grow_fields(|(x, z)| {
        if planet::home(x, z) {
            (
                *valley.get_or_insert_with(|| biome::climate(0., 0.).temp),
                rains || control.water.field(x, z).is_some_and(|litres| litres > 0),
            )
        } else {
            let land = control.surface(IVec2::new(x,z));
            let warmth = if land.site.summit.ice > 0.1 || land.site.summit.lava > 0. {
                0.
            } else { land.site.climate.temp };
            (warmth, land.soil > 0. && rains)
        }
    });
}

/// The sky over the beds, and those who live off them.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    time: Res<Time>,
    speed: Option<Res<SimulationSpeed>>,
    mut farm: ResMut<Farm>,
    mut chores: ResMut<Chores>,
    mut session: ResMut<SimulationSession>,
    mut control: ResMut<direct::Control>,
    folk: Option<ResMut<folk::Folk>>,
    roster: Option<Res<roster::Roster>>,
    player: Res<market::Player>,
    weather: Option<Res<weather::Weather>>,
) {
    let (Some(mut folk), Some(roster)) = (folk, roster) else {
        return;
    };
    let engine = &mut session.0;
    if engine.is_paused() || terrain::solo() {
        return;
    }
    let rains = weather.is_some_and(|w| w.rain() > 0.25);
    let dt = time.delta_secs().min(0.1) * speed.map_or(1., |s| f32::from(s.0.max(1)));
    step(&mut farm, &mut chores, engine, &mut control, &mut folk, &roster, player.index, rains, dt);
}

#[allow(clippy::too_many_arguments)]
fn step(
    farm: &mut Farm,
    chores: &mut Chores,
    engine: &mut SimulationEngine,
    control: &mut direct::Control,
    folk: &mut folk::Folk,
    roster: &roster::Roster,
    me: usize,
    rains: bool,
    dt: f32,
) {
    grow(engine, control, rains);
    farm.next -= dt;
    if farm.next <= 0. {
        farm.next = 2.;
        if farm.hands.len() < FARMERS {
            settle(farm, engine, control, folk, roster, me);
        }
    }
    let works = life::hour(engine);
    let day = (6..18).contains(&works) && !folk.alert;
    for hand in &mut farm.hands {
        let i = hand.who;
        let Some(entry) = roster.entries.get(i) else { continue; };
        let id = &entry.id;
        let own = i != me && !folk.resettled(i) && folk.company.role(id).is_none()
            && identity::alive(engine, id);
        let state = engine.world().spatial_state(id);
        let there = state.map(|s| (s.position(), s.destination().is_none()));
        let (Some((at, still)), true) = (there, own && day) else {
            if hand.at.take().is_some() {
                chores.digs(i, None);
            }
            folk.tend(i, None);
            continue;
        };
        let task = |c: Cell| match engine.world().farm.bed(c) {
            Some(b) => b.wants(),
            None => Some(Task::Till),
        };
        let free = still && folk.free(i) && folk.works(i) == folk::Works::No;
        if let Some((bed, mut done)) = hand.at {
            done += dt;
            if !free {
                hand.at = None;
                chores.digs(i, None);
            } else if done < TOIL {
                hand.at = Some((bed, done));
                chores.age(i, done);
            } else {
                hand.at = None;
                chores.digs(i, None);
                if let Some(house) = folk.society.get(folk.mind(i)).map(|p| p.household as usize)
                    && let Some(store) = folk.society.households.get_mut(house)
                    && let Ok(meals) = folk.commerce.tend_field(engine, id, bed, hand.crop)
                {
                    store.food += meals as f32;
                    bare(control, bed, true);
                }
            }
            continue;
        }
        let far = |c: &Cell| spot(*c).distance_squared(at);
        let next = hand.cells.iter().copied().filter(|c| task(*c).is_some()).min_by_key(far);
        let Some(bed) = next else {
            folk.tend(i, None);
            continue;
        };
        if far(&bed) > i128::from(REACH).pow(2) {
            let p = spot(bed);
            folk.tend(i, Some(GroundPoint { x: p.x, z: p.z + 7 }));
        } else if free {
            folk.tend(i, Some(at));
            let p = control.local(spot(bed));
            let foot = Vec3::new(p.x, control.ground_y(p.x, p.y), p.y);
            hand.at = Some((bed, 0.));
            farm.turn += 1;
            chores.digs(i, Some((foot, task(bed).is_some_and(act), farm.turn)));
        }
    }
}

/// Gives one more of them a field, the one they had if they had one.
fn settle(
    farm: &mut Farm,
    engine: &SimulationEngine,
    control: &direct::Control,
    folk: &folk::Folk,
    roster: &roster::Roster,
    me: usize,
) {
    let lives = |i: usize| {
        let p = folk.minds_slice().get(i).and_then(|id| folk.society.get(id));
        p.is_some_and(|p| p.job.as_deref() == Some("farmer"))
            || roster.entries[i].role == roster::LifeRole::Farmer
    };
    let taken = |i: usize| farm.hands.iter().any(|h| h.who == i);
    let who = (0..roster.entries.len()).find(|&i| i != me && lives(i) && !taken(i) && folk.company.role(&roster.entries[i].id).is_none());
    let Some(who) = who else {
        // Nobody else lives off the land.
        farm.next = 60.;
        return;
    };
    let id = &roster.entries[who].id;
    let beds = &engine.world().farm;
    let mine: Vec<Cell> = beds.beds().iter().filter(|b| b.owner == *id).map(|b| (b.x, b.z)).collect();
    let sown = beds.beds().iter().find(|b| b.owner == *id).and_then(|b| b.crop);
    let home = roster.entries[who].home;
    let cells = if mine.len() >= (FIELD.0 * FIELD.1) as usize {
        mine
    } else {
        // Begun fields go on where they are.
        let near = mine.first().copied();
        field(farm, engine, control, home, near)
    };
    farm.hands.push(Hand {
        who,
        crop: sown.unwrap_or(Crop::ALL[farm.hands.len() % 4]),
        cells,
        at: None,
    });
}

/// Level ground with nothing on it, as near to their home as there is any.
fn field(
    farm: &Farm,
    engine: &SimulationEngine,
    control: &direct::Control,
    home: GroundPoint,
    near: Option<Cell>,
) -> Vec<Cell> {
    let own = |c: Cell| near.is_some() && engine.world().farm.bed(c).is_some();
    let used = |c: Cell| farm.hands.iter().any(|h| h.cells.contains(&c));
    let (mid, mut left) = (near.unwrap_or(cell(home)), 12);
    for r in (if near.is_some() { 0 } else { 8 }..100).step_by(2) {
        for (x, z) in ring(r) {
            let at = (mid.0 + x, mid.1 + z);
            let cells = || (0..FIELD.0).flat_map(|a| (0..FIELD.1).map(move |b| (at.0 + a, at.1 + b)));
            if !cells().all(|c| own(c) || !used(c) && fits(control, c)) {
                continue;
            }
            let door = spot(at);
            let way = control.lanes.route(&control.area, home, door, 0);
            if way.is_some() || control.area.route(home, door, 48).is_some() {
                return cells().collect();
            }
            left -= 1;
            if left == 0 {
                return Vec::new();
            }
        }
    }
    Vec::new()
}

fn ring(r: i32) -> impl Iterator<Item = Cell> {
    let side = move |k: i32| (-r..=r).step_by(2).filter(move |a| k < 2 || a.abs() < r);
    (0..4).flat_map(move |k| {
        side(k).map(move |a| match k {
            0 => (a, -r),
            1 => (a, r),
            2 => (-r, a),
            _ => (r, a),
        })
    })
}

/// A square of beds as it is drawn, and what it was drawn from.
#[derive(Component)]
pub(super) struct Drawn(Cell, u64);

fn look(b: &Bed) -> u64 {
    let crop = b.crop.map_or(7, |c| c as u64);
    b.stage() as u64 | crop << 3 | u64::from(b.moist > 2) << 6 | u64::from(b.weedy()) << 7
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    session: Res<SimulationSession>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Query<(Entity, &mut Drawn, &mut Mesh3d)>,
    mut last: Local<Option<(u64, IVec2, Cell, usize)>>,
) {
    let Some(mats) = mats else { return };
    let world = session.0.world();
    let state = world.spatial_state(&direct::actor(player.index));
    let Some(at) = state.map(|s| cell(s.position())) else {
        return;
    };
    let beds = world.farm.beds();
    if beds.is_empty() && drawn.is_empty() {
        return;
    }
    let near = (at.0.div_euclid(SIDE), at.1.div_euclid(SIDE));
    let now = (world.farm.turn, control.origin, near, beds.len());
    if *last == Some(now) {
        return;
    }
    let moved = last.is_none_or(|l| l.1 != now.1);
    *last = Some(now);
    let mut squares: BTreeMap<Cell, (u64, Vec<&Bed>)> = BTreeMap::new();
    for b in beds {
        let far = Vec2::new((b.x - at.0) as f32, (b.z - at.1) as f32).length();
        if far > SEEN {
            continue;
        }
        let key = (b.x.div_euclid(SIDE), b.z.div_euclid(SIDE));
        let s = squares.entry(key).or_default();
        let place = ((b.x & 63) << 6 | b.z & 63) as u64;
        s.0 = (s.0 ^ look(b) ^ place << 8).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(17);
        s.1.push(b);
    }
    for (e, mut d, mut mesh) in &mut drawn {
        let Some((key, beds)) = squares.remove(&d.0) else {
            commands.entity(e).despawn();
            continue;
        };
        if key != d.1 || moved {
            d.1 = key;
            mesh.0 = meshes.add(draw(&beds, &control));
        }
    }
    for (square, (key, beds)) in squares {
        commands.spawn((
            Drawn(square, key),
            stand::mesh_pair(meshes.add(draw(&beds, &control)), &mats),
            Transform::default(),
            Name::new("Beds"),
        ));
    }
}

fn draw(beds: &[&Bed], control: &direct::Control) -> Mesh {
    let mut k = Kit::new(1., false, true);
    for b in beds {
        let p = control.local(spot((b.x, b.z)));
        let ground = |x: f32, z: f32| control.ground_y(p.x + x, p.y + z);
        plot(&mut k, b, Vec3::new(p.x, 0., p.y), &ground);
    }
    k.mesh()
}

/// Two ridges with a furrow between them, and what stands on them.
fn plot(k: &mut Kit, b: &Bed, mid: Vec3, ground: &impl Fn(f32, f32) -> f32) {
    let seed = kit::roll(0xBED, b.x, b.z).to_bits() as u64;
    let roll = |a: i32, c: i32| kit::roll(seed, a, c);
    let earth = if b.moist > 2 {
        Vec3::new(0.34, 0.27, 0.22)
    } else {
        Vec3::new(0.60, 0.50, 0.40)
    };
    let ridge = |x: f32| 0.05 + 0.07 * (0.5 - 0.5 * ((x + 0.5) * TAU * 2.).cos());
    k.sheet(
        [12, 4],
        Vec2::splat(1.),
        |a, c| {
            let (x, z) = ((a - 0.5) * 1.04, (0.5 - c) * 1.04);
            let edge = if (0.01..0.99).contains(&a) { ridge(x) } else { -0.06 };
            mid + Vec3::new(x, ground(x, z) + edge, z)
        },
        Earth,
        |_, _| earth,
    );
    let foot = |x: f32, z: f32| mid + Vec3::new(x, ground(x, z) + ridge(x) - 0.01, z);
    let leaf = |k: &mut Kit, from: Vec3, turn: f32, long: f32, up: f32, wide: f32, tone: Vec3| {
        let d = Vec3::new(turn.cos(), 0., turn.sin());
        let side = d.cross(Vec3::Y) * wide;
        k.sheet(
            [1, 3],
            Vec2::splat(0.2),
            |a, c| {
                let w = (c * PI * 0.86 + 0.2).sin();
                from + d * long * c + Vec3::Y * (up * c - up * 0.7 * c * c) + side * (a * 2. - 1.) * w
            },
            Thatch,
            |_, _| tone,
        );
    };
    if b.weedy() {
        for n in 0..5 {
            let at = foot(roll(n, 21) * 0.9 - 0.45, roll(n, 22) * 0.9 - 0.45);
            for l in 0..3 {
                let turn = roll(n * 3 + l, 23) * TAU;
                leaf(k, at, turn, 0.13, 0.16, 0.012, Vec3::new(0.40, 0.62, 0.22));
            }
        }
    }
    let Some(crop) = b.crop else { return };
    let stage = b.stage();
    let share = match stage {
        Stage::Bare => return,
        Stage::Sown => {
            for n in 0..8 {
                let x = if n % 2 == 0 { -0.25 } else { 0.25 };
                let at = foot(x + 0.06 * (roll(n, 1) - 0.5), n as f32 * 0.12 - 0.42);
                k.stone(at, Vec3::splat(0.010), n as u64, Thatch, Vec3::new(0.95, 0.8, 0.5));
            }
            return;
        }
        Stage::Sprout => 0.22,
        Stage::Half => 0.66,
        Stage::Ripe => 1.,
        Stage::Withered => 0.55,
    };
    let dead = stage == Stage::Withered;
    let ripe = stage == Stage::Ripe;
    let tone = |green: Vec3, gold: Vec3| match (dead, ripe) {
        (true, _) => Vec3::new(0.52, 0.42, 0.26),
        (_, true) => gold,
        _ => green,
    };
    let count = match crop {
        Crop::Grain | Crop::Flax => 18,
        Crop::Cabbage => 4,
        Crop::Beans => 6,
    };
    for n in 0..count {
        let line = if n % 2 == 0 { -0.25 } else { 0.25 };
        let per = (count / 2) as f32;
        let z = ((n / 2) as f32 + 0.5) / per - 0.5 + 0.05 * (roll(n, 2) - 0.5);
        let x = line + 0.10 * (roll(n, 3) - 0.5);
        let at = foot(x, z);
        let turn = roll(n, 4) * TAU;
        let out = Vec3::new(turn.cos(), 0., turn.sin());
        let size = share * (0.85 + 0.3 * roll(n, 5));
        match crop {
            Crop::Grain | Crop::Flax => {
                let flax = crop == Crop::Flax;
                let high = size * if flax { 0.82 } else { 0.98 };
                let lean = high * (if dead { 0.7 } else { 0.10 });
                let color = tone(
                    Vec3::new(0.42, 0.74, 0.26),
                    if flax {
                        Vec3::new(0.74, 0.78, 0.36)
                    } else {
                        Vec3::new(1.12, 0.84, 0.40)
                    },
                );
                let top = at + out * lean + Vec3::Y * high;
                let half = at + out * lean * 0.3 + Vec3::Y * high * 0.55;
                k.tube(&[(at, 0.006), (half, 0.005), (top, 0.003)], 3, Thatch, color);
                for l in 0..2 {
                    let from = at.lerp(half, 0.5 + 0.5 * l as f32);
                    let long = if flax { 0.07 } else { 0.22 } * size;
                    leaf(k, from, turn + 2.4 * l as f32, long, long * 0.9, 0.008, color);
                }
                if ripe && flax {
                    k.stone(top, Vec3::splat(0.016), n as u64, Thatch, Vec3::new(0.86, 0.62, 0.34));
                } else if ripe {
                    let droop = top + out * 0.05 - Vec3::Y * 0.02;
                    let ear = [(top, 0.006), (top.lerp(droop, 0.5) + Vec3::Y * 0.03, 0.013), (droop + out * 0.05, 0.004)];
                    k.tube(&ear, 4, Thatch, color * 1.08);
                }
            }
            Crop::Cabbage => {
                let r = 0.17 * size;
                let green = tone(Vec3::new(0.40, 0.66, 0.30), Vec3::new(0.50, 0.74, 0.40));
                if share > 0.5 && !dead {
                    let heart = at + Vec3::Y * r * 0.7;
                    k.stone(heart, Vec3::splat(r * 0.72), n as u64, Plaster, green * 1.2);
                }
                for l in 0..7 {
                    let turn = turn + l as f32 * TAU / 7.;
                    let up = if dead { 0.1 } else { 1.5 } * r;
                    leaf(k, at, turn, r * 1.5, up, r * 0.5, green * (0.85 + 0.2 * roll(n * 7 + l, 6)));
                }
            }
            Crop::Beans => {
                let high = 1.05 * size;
                let green = tone(Vec3::new(0.34, 0.62, 0.22), Vec3::new(0.46, 0.66, 0.26));
                // They climb a stick each.
                if share > 0.3 {
                    let stick = [(at, 0.010), (at + Vec3::Y * 1.12, 0.007)];
                    k.tube(&stick, 4, Timber, Vec3::splat(0.75));
                }
                let steps = 2 + (6. * share) as i32;
                for l in 0..steps {
                    let t = (l as f32 + 0.5) / steps as f32;
                    let turn = turn + l as f32 * 2.4;
                    let from = at + Vec3::Y * high * t;
                    let up = if dead { -0.06 } else { 0.07 };
                    leaf(k, from, turn, 0.15 * size, up, 0.045, green);
                    if ripe {
                        let d = Vec3::new((turn + 1.).cos(), 0., (turn + 1.).sin());
                        let pod = [(from + d * 0.03, 0.006), (from + d * 0.05 - Vec3::Y * 0.12, 0.007)];
                        k.tube(&pod, 3, Thatch, Vec3::new(0.72, 0.80, 0.36));
                    }
                }
            }
        }
    }
}

/// What the panel is made of: a tile for every kind of seed.
#[derive(Component, Clone, Copy)]
pub(super) enum Bit {
    Panel,
    Tile(Crop),
    Count(Crop),
}

pub(super) fn spawn(mut commands: Commands) {
    if talk::bare() {
        return;
    }
    commands
        .spawn((
            Bit::Panel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.),
                bottom: Val::Px(24.),
                margin: UiRect::left(Val::Px(-150.)),
                padding: UiRect::axes(Val::Px(12.), Val::Px(8.)),
                ..row(8.)
            },
            Tone::Button,
            BorderRadius::all(Val::Px(6.)),
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(8.), Val::Px(3.)),
                        ..default()
                    },
                    Tone::Cap,
                ))
                .with_child((Text::new("Shift K"), TextFont { font_size: 15., ..default() }, Ink::Main));
            for crop in Crop::ALL {
                let tile = Node {
                    padding: UiRect::all(Val::Px(4.)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                };
                panel
                    .spawn((Bit::Tile(crop), tile, Tone::Button, BorderRadius::all(Val::Px(5.))))
                    .with_children(|t| {
                        let item = ItemKind::Seed(crop);
                        t.spawn((Shows { item, pale: false }, square(44.)));
                        t.spawn((Bit::Count(crop), write(13., Ink::Faint)));
                    });
            }
        });
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn panel(
    farm: Res<Farm>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    busy: hired::Busy,
    mut bits: Query<(&Bit, Option<&mut Visibility>, Option<&mut Tone>, Option<&mut Text>)>,
) {
    let on = farm.hoe.filter(|_| !busy.is());
    for (bit, seen, tone, text) in &mut bits {
        match (*bit, seen, tone, text) {
            (Bit::Panel, Some(mut v), ..) => {
                v.set_if_neq(if on.is_some() { Visibility::Visible } else { Visibility::Hidden });
            }
            (Bit::Tile(c), _, Some(mut tone), _) if on.is_some() => {
                tone.set_if_neq(if on == Some(c) { Tone::Active } else { Tone::Button });
            }
            (Bit::Count(c), _, _, Some(mut text)) if on.is_some() => {
                let n = session.0.world().farm.seeds(&direct::actor(player.index), c);
                let now = n.to_string();
                if text.0 != now {
                    text.0 = now;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Farmers of a town find ground, till it, sow it and keep it moist.
    #[test]
    fn farmers_work_their_fields() {
        let (r, mut eng, mut c, v, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed: profile::SEED,
                era: Era::Medieval,
                culture: None,
                resident_count: 24,
                player_name: None,
                player_male: None,
                city: true,
            });
        let hour = 7 * u64::from(eng.ticks_per_day()) / 24;
        while eng.tick() < hour {
            let _ = needs::advance(&mut eng, Some(&c.area));
            eng.drain_events();
        }
        let (mut farm, mut chores) = (Farm::default(), Chores::default());
        for _ in 0..2600 {
            let _ = needs::advance(&mut eng, Some(&c.area));
            f.tick_with_village(&mut eng, &c, 0, Some(&v));
            life::tick_lives(&mut eng, &r, &f, &c, Some(&v), 0);
            needs::plan(&mut eng, 0, true, &f.kept());
            eng.drain_events();
            for _ in 0..5 {
                step(&mut farm, &mut chores, &mut eng, &mut c, &mut f, &r, 0, false, 0.1);
            }
        }
        let beds = eng.world().farm.beds();
        let sown = beds.iter().filter(|b| b.crop.is_some()).count();
        println!("{} farmers, {} beds, {sown} sown", farm.hands.len(), beds.len());
        assert!(!farm.hands.is_empty() && sown >= 8, "{} beds, {sown} sown", beds.len());
        for b in beds {
            assert_eq!(c.lanes.at(b.place()), Tread::Grass);
            assert!(c.paving.0.contains(&(b.x, b.z)));
        }
    }
}
