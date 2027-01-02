//! A town in the world: its streets laid over the land, what stands in them,
//! its wall, and the clearing of the ground before all of that. Where things
//! go is decided by `chronicles_build::town`.
use super::{
    kit::Kit,
    surface::{
        Materials,
        Surface::{self, *},
    },
    *,
};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use chronicles_build::town::{Clime, Pattern, Stretch, Thing, ThingKind, Town, Way, plan};
use chronicles_core::{Lanes, Tread};
use chronicles_mind::standing::Standing;
use std::collections::BTreeSet;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// Streets are drawn by the square, this many metres wide.
pub(super) const PLOT: i32 = 16;
/// The ages one goes through in the debug mode.
const AGES: [Era; 3] = [Era::Paleolithic, Era::Classical, Era::Medieval];

/// `--debug-005`: a town of any age, in a new world every time.
pub(crate) fn wanted() -> bool {
    static TOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TOWN.get_or_init(|| !cfg!(test) && std::env::args().skip(1).any(|a|
        matches!(a.as_str(), "--debug-005" | "--debug-006" | "--debug-007" | "--debug-008")
    ))
}

/// Where people walk in the town and on the roads out of it. They are drawn
/// once for as long as the town stands.
pub(super) fn lanes(town: Option<&Arc<Town>>) -> Arc<Lanes> {
    type Kept = Option<(Arc<Town>, u64, Arc<Lanes>)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(None);
    static NONE: std::sync::LazyLock<Arc<Lanes>> = std::sync::LazyLock::new(Default::default);
    let Some(town) = town else {
        return NONE.clone();
    };
    let seed = terrain::land().0;
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, s, lanes)) = &*kept
        && Arc::ptr_eq(t, town)
        && *s == seed
    {
        return lanes.clone();
    }
    let land = country::now();
    let lanes = Arc::new(Lanes::new(terrain::LIMIT / 10, |x, z| {
        let road = |c: &Arc<country::Country>| {
            c.road(Vec2::new(x as f32 + 0.5, z as f32 + 0.5)) < country::ROAD - 0.3
        };
        match town.way_at(x, z) {
            Some(Way::Yard) => Tread::Trodden,
            Some(_) => Tread::Laid,
            None if land.as_ref().is_some_and(road) => Tread::Laid,
            None => Tread::Grass,
        }
    }));
    *kept = Some((town.clone(), seed, lanes.clone()));
    lanes
}

/// Ground that is dry and level enough, and how high it lies.
fn ground(region: terrain::Region, x: i32, z: i32) -> Option<f32> {
    let (u, v) = (x as f32 + 0.5, z as f32 + 0.5);
    let here = region.0 == terrain::land().0;
    let high = |x: f32, z: f32| {
        if here {
            region.height(x, z)
        } else {
            region.procedural_height(x, z)
        }
    };
    let h = high(u, v);
    if h <= terrain::WATER + 0.3
        || region.river_edge_dist(u, v) < 1.2
        || region.lake_distance(u, v) < 1.2
        || region.coast(u, v) < 5.
    {
        return None;
    }
    let steep = |a: Vec2| (high(u + a.x, v + a.y) - h).abs() > 0.62;
    (!steep(Vec2::X) && !steep(Vec2::Y)).then_some(h)
}

/// How great the town of a world is and what weather it is built for.
pub(crate) fn what(seed: u64) -> (Standing, Clime) {
    crate::realm::read(seed).map_or((Standing::Town, Clime::Mild), |r| {
        (r.standing, r.belt.clime())
    })
}

/// How much of the land round the middle a town could use, from 0 to 1.
fn room_for(seed: u64) -> f32 {
    let region = terrain::Region(seed);
    let n = (what(seed).0 as i32 * 4 + 6).max(14);
    let land: Vec<_> = (0..(2 * n + 1) * (2 * n + 1))
        .map(|k| ground(region, (k % (2 * n + 1) - n) * 4, (k / (2 * n + 1) - n) * 4))
        .collect();
    land.iter().flatten().count() as f32 / land.len() as f32
}

/// Everything one can walk to from the middle.
fn near_land(land: &[Option<f32>], n: i32) -> Vec<bool> {
    let side = 2 * n + 1;
    let at = |x: i32, z: i32| ((z + n) * side + x + n) as usize;
    // The middle itself may be wet: then it starts from the nearest land.
    let start = (-n..=n)
        .flat_map(|x| (-n..=n).map(move |z| (x, z)))
        .filter(|&(x, z)| land[at(x, z)].is_some())
        .min_by_key(|&(x, z)| x * x + z * z);
    let mut near = vec![false; land.len()];
    let mut next: Vec<(i32, i32)> = start.into_iter().collect();
    for &(x, z) in &next {
        near[at(x, z)] = true;
    }
    while let Some((x, z)) = next.pop() {
        for (a, b) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
            if a.abs().max(b.abs()) <= n && !near[at(a, b)] && land[at(a, b)].is_some() {
                near[at(a, b)] = true;
                next.push((a, b));
            }
        }
    }
    near
}

/// A way over the water, along one axis and `Bridge::WIDE` tiles wide.
#[derive(Clone, Debug)]
pub(crate) struct Bridge {
    /// The first tile of its near left corner.
    from: (i32, i32),
    long: i32,
    /// Along x, or along z.
    east: bool,
    /// The height of its ends and how far the middle rises over them.
    ends: [f32; 2],
    rise: f32,
}

impl Bridge {
    const WIDE: i32 = 4;
    /// It lies this far on the land at either end.
    const REST: i32 = 2;

    fn tile(&self, along: i32, across: i32) -> (i32, i32) {
        if self.east {
            (self.from.0 + along, self.from.1 + across)
        } else {
            (self.from.0 + across, self.from.1 + along)
        }
    }

    pub fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..self.long).flat_map(move |a| (0..Self::WIDE).map(move |b| self.tile(a, b)))
    }

    /// How high one walks, `t` of the way across.
    fn high(&self, t: f32) -> f32 {
        self.ends[0] + (self.ends[1] - self.ends[0]) * t + self.rise * 4. * t * (1. - t)
    }

    /// The middle of the road at a place along it, in metres.
    fn at(&self, along: f32) -> Vec3 {
        let y = self.high((along / self.long as f32).clamp(0., 1.));
        let half = Self::WIDE as f32 * 0.5;
        let (x, z) = (self.from.0 as f32, self.from.1 as f32);
        if self.east {
            Vec3::new(x + along, y, z + half)
        } else {
            Vec3::new(x + half, y, z + along)
        }
    }

    pub fn floors(&self) -> impl Iterator<Item = ([f32; 4], f32)> + '_ {
        let half = Self::WIDE as f32 * 0.5;
        (0..self.long * 4).map(move |i| {
            let (a, b) = (self.at(i as f32 * 0.25), self.at((i + 1) as f32 * 0.25));
            let side = if self.east { Vec2::Y } else { Vec2::X } * half;
            let (low, high) = (a.xz() - side, b.xz() + side);
            ([low.x, low.y, high.x, high.y], (a.y + b.y) * 0.5)
        })
    }
}

/// Bridges from the middle of the town to the land it can not reach, and what
/// nothing leads to is left out of the town.
fn span(land: &mut [Option<f32>], n: i32) -> Vec<Bridge> {
    let side = 2 * n + 1;
    let at = |x: i32, z: i32| ((z + n) * side + x + n) as usize;
    let mut out: Vec<Bridge> = Vec::new();
    let mut near = near_land(land, n);
    // No longer than this, and not out by the wall.
    let (most, edge) = (30, n - 14);
    for _ in 0..4.max(n / 15) {
        let mut best: Option<(f32, Bridge)> = None;
        for east in [true, false] {
            for row in -edge..=edge - Bridge::WIDE {
                // What the whole strip is like at each place along it.
                let kind: Vec<i8> = (-edge..=edge)
                    .map(|a| {
                        let all = |f: &dyn Fn(usize) -> bool| {
                            (0..Bridge::WIDE)
                                .all(|b| f(if east { at(a, row + b) } else { at(row + b, a) }))
                        };
                        if all(&|i| near[i]) {
                            1
                        } else if all(&|i| land[i].is_some() && !near[i]) {
                            2
                        } else {
                            0
                        }
                    })
                    .collect();
                let mut last: Option<(usize, i8)> = None;
                for (i, &k) in kind.iter().enumerate() {
                    if k == 0 {
                        continue;
                    }
                    if let Some((j, before)) = last
                        && before != k
                        && i - j <= most
                        && j as i32 >= Bridge::REST
                        && i + (Bridge::REST as usize) < kind.len()
                    {
                        let (a, long) = (
                            j as i32 - edge + 1 - Bridge::REST,
                            (i - j) as i32 - 1 + 2 * Bridge::REST,
                        );
                        let middle = Vec2::new(a as f32 + long as f32 * 0.5, row as f32 + 2.);
                        let cost = long as f32 + 0.35 * middle.length();
                        if best.as_ref().is_none_or(|b| cost < b.0) {
                            let from = if east { (a, row) } else { (row, a) };
                            best = Some((
                                cost,
                                Bridge {
                                    from,
                                    long,
                                    east,
                                    ends: [0.; 2],
                                    rise: 0.,
                                },
                            ));
                        }
                    }
                    last = Some((i, k));
                }
            }
        }
        let Some((_, b)) = best else { break };
        // The land over there belongs to the town from now on.
        let mut next: Vec<(i32, i32)> = [0, b.long - 1]
            .into_iter()
            .map(|a| b.tile(a, 1))
            .filter(|&(x, z)| land[at(x, z)].is_some() && !near[at(x, z)])
            .collect();
        for &(x, z) in &next {
            near[at(x, z)] = true;
        }
        while let Some((x, z)) = next.pop() {
            for (c, d) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                if c.abs().max(d.abs()) <= n && !near[at(c, d)] && land[at(c, d)].is_some() {
                    near[at(c, d)] = true;
                    next.push((c, d));
                }
            }
        }
        out.push(b);
    }
    for (l, near) in land.iter_mut().zip(near) {
        if !near {
            *l = None;
        }
    }
    // Nobody builds where one steps on and off.
    for b in &out {
        for a in -3..b.long + 3 {
            for c in 0..Bridge::WIDE {
                let (x, z) = b.tile(a, c);
                if x.abs().max(z.abs()) <= n {
                    land[at(x, z)] = None;
                }
            }
        }
    }
    out
}

/// A new world that has room for a town: the best of a few.
pub(crate) fn new_seed(rank: Option<Standing>, belt: Option<crate::realm::Belt>) -> u64 {
    let mut best = (0., terrain::random_seed());
    for k in 0..24_u64 {
        let seed = terrain::random_seed() ^ (k.wrapping_mul(0x9E37_79B9) & 0xFFFF_FFFF);
        let seed = crate::realm::begin(seed, rank, belt);
        let room = room_for(seed);
        if room > best.0 {
            best = (room, seed);
        }
        if room > 0.82 {
            break;
        }
    }
    best.1
}

/// Streets, walls and bridges of a saved world, just as they were drawn when it
/// began. Only its houses are in the save. The roster of that world must be the
/// active one.
pub(crate) fn again(seed: u64, era: Era, culture: CultureKey) -> (Arc<Town>, Vec<Bridge>) {
    let mut control = direct::Control::default();
    let mut village = Village::default();
    found(&mut control, &mut village, seed, era, culture);
    let town = village.town.expect("a town was just founded");
    (town, village.bridges)
}

/// Draw the town, clear its ground and put up its houses.
pub(crate) fn found(
    control: &mut direct::Control,
    village: &mut Village,
    seed: u64,
    era: Era,
    culture: CultureKey,
) {
    crate::country::enter(era, culture);
    let region = terrain::Region(seed);
    let of = what(seed);
    let reach = Pattern::of(era).reach(of.0);
    let side = (2 * reach + 1) as usize;
    let mut high: Vec<Option<f32>> = (0..side * side)
        .map(|k| ground(region, (k % side) as i32 - reach, (k / side) as i32 - reach))
        .collect();
    let mut bridges = span(&mut high, reach);
    for b in &mut bridges {
        let last = b.long - 1;
        for (i, a) in [0, last].into_iter().enumerate() {
            let (x, z) = b.tile(a, 1);
            b.ends[i] = control.earth.height(x as f32 + 0.5, z as f32 + 1.) + 0.05;
        }
        // Boats and floods pass under it.
        let level = b
            .tiles()
            .filter(|&(x, z)| control.water.depth(x, z) > 0.05)
            .map(|(x, z)| control.earth.vertex(x, z) + control.water.depth(x, z))
            .fold(terrain::WATER, f32::max);
        let middle = (b.ends[0] + b.ends[1]) * 0.5;
        b.rise = (level + 1.0 - middle).clamp(0.35, b.long as f32 * 0.09);
    }
    let mut town = plan(seed, era, culture, of, &|x, z| {
        if x.abs().max(z.abs()) > reach {
            return None;
        }
        high[(z + reach) as usize * side + (x + reach) as usize]
    });
    // Where the people come for food and water.
    for (site, kind) in [
        (needs::WEST[0], ThingKind::Stall),
        (needs::WEST[1], ThingKind::Basin),
        (needs::EAST[0], ThingKind::Stall),
        (needs::EAST[1], ThingKind::Basin),
    ] {
        let kind = if town.pattern == Pattern::Camp && kind == ThingKind::Stall {
            ThingKind::HideRack
        } else {
            kind
        };
        let at = [
            scene_units(site.position.x),
            scene_units(site.position.z - 9),
        ];
        town.things.push(Thing {
            kind,
            at,
            facing: Facing::South,
            seed: seed ^ site.position.x as u64,
        });
    }
    // The fire in the middle, or what became of it in later days.
    let kind = match town.pattern {
        Pattern::Camp => ThingKind::Fire,
        Pattern::Grid => ThingKind::Column,
        Pattern::Grown => ThingKind::Barrels,
    };
    town.things.push(Thing {
        kind,
        at: [0., -2.6],
        facing: Facing::South,
        seed,
    });
    for b in &bridges {
        for a in (-3..Bridge::REST).chain(b.long - Bridge::REST..b.long + 3) {
            for c in 0..Bridge::WIDE {
                town.ways.insert(b.tile(a, c), Way::Main);
            }
        }
    }
    clear(control, &mut town);
    village.bridges = bridges;
    for house in &town.houses {
        let _ = village.ledger.settle(house.clone());
    }
    village.town = Some(Arc::new(town));
    rebuild_walk_area(control, village);
    // A house that nobody can get to does not stay.
    let seen = walkable(&control.area, reach);
    let shut: Vec<_> = village
        .ledger
        .buildings
        .iter()
        .filter(|(_, r)| !r.blueprint.interior_walk_points().iter().any(|p| seen(*p)))
        .map(|(id, r)| (*id, r.blueprint.origin))
        .collect();
    for (id, _) in &shut {
        village.ledger.buildings.remove(id);
    }
    if let Some(town) = village.town.as_mut().map(Arc::make_mut) {
        town.houses
            .retain(|h| !shut.iter().any(|(_, o)| *o == h.origin));
    }
}

/// Where one gets on foot from the middle, to the decimetre.
fn walkable(area: &chronicles_core::WalkArea, reach: i32) -> impl Fn(GroundPoint) -> bool + use<> {
    let n = 10 * (reach + 4);
    let side = 2 * n + 1;
    let at = move |x: i32, z: i32| ((z + n) * side + x + n) as usize;
    let mut state = vec![0_u8; (side * side) as usize];
    for r in &area.obstacles {
        let (a, b) = (r.min.x.max(-n), r.max.x.min(n));
        if a > b {
            continue;
        }
        for z in r.min.z.max(-n)..=r.max.z.min(n) {
            state[at(a, z)..=at(b, z)].fill(1);
        }
    }
    let start = (0..200)
        .flat_map(|r: i32| (-r..=r).flat_map(move |a| [(a, r), (a, -r), (r, a), (-r, a)]))
        .find(|&(x, z)| state[at(x, z)] == 0);
    let mut next: Vec<(i32, i32)> = start.into_iter().collect();
    while let Some((x, z)) = next.pop() {
        if x.abs().max(z.abs()) > n || state[at(x, z)] != 0 {
            continue;
        }
        state[at(x, z)] = 2;
        next.extend([(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]);
    }
    move |p| p.x.abs().max(p.z.abs()) <= n && state[at(p.x, p.z)] == 2
}

/// Trees and rocks go, and no grass grows where people walk.
fn clear(control: &mut direct::Control, town: &mut Town) {
    let mut under = BTreeSet::new();
    for h in &town.houses {
        let o = (h.origin.x / 10, h.origin.z / 10);
        under.extend(
            h.cells
                .keys()
                .map(|c| (o.0 + i32::from(c.0), o.1 + i32::from(c.1))),
        );
    }
    // The ground is trodden up to the walls and on under the floors, so that
    // nothing sprouts along a wall or through the boards.
    for &c in &under {
        town.ways.entry(c).or_insert(Way::Yard);
    }
    let town = &*town;
    let mut used: BTreeSet<(i32, i32)> = town.ways.keys().copied().collect();
    // No tree in the corner of a house that is not square either.
    let plots = town.houses.iter().filter_map(|h| h.footprint_rect(0));
    for r in town.obstacles().into_iter().chain(plots) {
        for x in r.min.x.div_euclid(10)..=r.max.x.div_euclid(10) {
            for z in r.min.z.div_euclid(10)..=r.max.z.div_euclid(10) {
                used.insert((x, z));
            }
        }
    }
    let gone: Vec<_> = control
        .sites
        .iter()
        .filter(|id| {
            let p = id.position();
            let c = (p.x.div_euclid(10), p.z.div_euclid(10));
            (-1..=1).any(|dx| (-1..=1).any(|dz| used.contains(&(c.0 + dx, c.1 + dz))))
                || crate::country::cleared(**id)
        })
        .copied()
        .collect();
    for id in gone {
        // What is no site any more does not grow again.
        control.sites.remove(&id);
        control.removed.insert(id);
    }
    // Only where the street hides the setts that are drawn there.
    control
        .paving
        .0
        .extend(town.ways.keys().copied().filter(|&(x, z)| {
            let covered = || {
                (0..3).all(|i| {
                    (0..3).all(|j| cover(town, 2 * x + i, 2 * z + j, &|_| true) > EARTH + 0.02)
                })
            };
            terrain::dry(x, z) && (under.contains(&(x, z)) || covered())
        }));
}

/// From here on the trodden ground is drawn.
const EARTH: f32 = 0.42;

/// How much of the ground round a point, in half metres, belongs to a street.
fn cover(town: &Town, i: i32, j: i32, of: &dyn Fn(Way) -> bool) -> f32 {
    let mut n = 0;
    for dx in [-2, -1, 0, 1] {
        for dz in [-2, -1, 0, 1] {
            let way = town.way_at((i + dx).div_euclid(2), (j + dz).div_euclid(2));
            n += i32::from(way.is_some_and(of));
        }
    }
    n as f32 / 16.
}

struct Laid {
    entity: Entity,
    at: GroundPoint,
    job: Option<Task<Mesh>>,
}

/// The streets as they are drawn now.
#[derive(Resource, Default)]
pub(super) struct Streets {
    of: Option<Arc<Town>>,
    laid: Vec<Laid>,
}

/// Everything that stands in one square, bridges included.
fn standing(
    town: &Arc<Town>,
    earth: &Arc<terrain::Earth>,
    bridges: &Arc<Vec<Bridge>>,
    (x, z): (i32, i32),
) -> Task<Mesh> {
    let (town, earth, bridges) = (town.clone(), earth.clone(), bridges.clone());
    AsyncComputeTaskPool::get().spawn(async move {
        let mut k = Kit::new(1., false, true);
        stand(&mut k, &town, &|u, v| earth.height(u, v), (x, z));
        let o = Vec3::new((x * PLOT) as f32, 0., (z * PLOT) as f32);
        for b in bridges.iter() {
            let c = b.at(b.long as f32 * 0.5) - o;
            if (0.0..PLOT as f32).contains(&c.x) && (0.0..PLOT as f32).contains(&c.z) {
                bridge(&mut k, b, o, town.pattern, &earth);
            }
        }
        k.mesh()
    })
}

pub(super) fn fire_ring(seed: u64) -> Mesh {
    let mut k = Kit::new(1., false, true);
    ring(&mut k, seed);
    k.mesh()
}

fn ring(k: &mut Kit, seed: u64) {
    let roll = |a: i32, b: i32| kit::roll(seed, a, b);
    for i in 0..9 {
        let a = (i as f32 + 0.3 * roll(i, 1)) * TAU / 9.;
        let at = v(a.cos() * 0.52, 0.04, a.sin() * 0.52);
        k.stone(
            at,
            v(0.15 + 0.05 * roll(i, 2), 0.12, 0.13),
            seed + i as u64,
            Stone,
            Vec3::splat(0.7 + 0.3 * roll(i, 3)),
        );
    }
    k.stone(
        v(0., 0.02, 0.),
        v(0.42, 0.05, 0.42),
        1,
        Earth,
        Vec3::splat(0.18),
    );
    for i in 0..5 {
        let a = i as f32 * TAU / 5. + roll(i, 4);
        let d = v(a.cos(), 0., a.sin());
        k.rod(
            d * 0.44 + Vec3::Y * 0.06,
            d * 0.05 + Vec3::Y * 0.34,
            [0.055, 0.040],
            6,
            Pole,
            Vec3::splat(0.35),
        );
    }
    flame(k, v(0., 0.10, 0.), 0.42, seed);
}

/// A fire and two seats round it, for a camp outside.
pub(super) fn campfire(seed: u64) -> Mesh {
    let mut k = Kit::new(1., false, true);
    let t = Thing {
        kind: ThingKind::Fire,
        at: [0.; 2],
        facing: Facing::South,
        seed,
    };
    thing(&mut k, &t, Pattern::Camp);
    k.stand(v(-2.6, 0., -1.4), 0.6);
    statue::crates(&mut k, seed);
    k.home();
    k.mesh()
}

/// Lay the streets of a town, and take them up when the world is another.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    mut village: ResMut<Village>,
    control: Res<direct::Control>,
    mats: Option<Res<Materials>>,
    mut streets: ResMut<Streets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut places: Query<&mut Transform>,
    mut plain: Query<(Entity, &mut Visibility), With<needs::VillageSiteProp>>,
) {
    let Some(mats) = mats else { return };
    // The town has better stalls and basins in the same places.
    if village.town.is_some() {
        for (e, mut v) in &mut plain {
            if v.set_if_neq(Visibility::Hidden) {
                // Or its food would be shown again.
                commands.entity(e).remove::<needs::SupplyDisplay>();
            }
        }
    }
    if village
        .town
        .as_ref()
        .is_some_and(|t| t.seed != terrain::land().0)
    {
        village.town = None;
    }
    // Only the squares where something broke are drawn anew.
    let toppled = std::mem::take(&mut village.toppled);
    if !toppled.is_empty()
        && !streets.laid.is_empty()
        && let Some(town) = village.town.clone()
    {
        let earth = Arc::new(control.earth.clone());
        let bridges = Arc::new(village.bridges.clone());
        let n = town.reach / PLOT + 1;
        let plots: BTreeSet<_> = toppled
            .iter()
            .map(|at| at.map(|v| (v.floor() as i32).div_euclid(PLOT)))
            .collect();
        for [x, z] in plots {
            let k = ((x + n) * 2 * n + z + n) * 2 + 1;
            if let Some(l) = usize::try_from(k)
                .ok()
                .and_then(|k| streets.laid.get_mut(k))
            {
                l.job = Some(standing(&town, &earth, &bridges, (x, z)));
            }
        }
        streets.of = Some(town);
    }
    let same = match (&streets.of, &village.town) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    if !same {
        for l in streets.laid.drain(..) {
            commands.entity(l.entity).despawn();
        }
        streets.of.clone_from(&village.town);
        if let Some(town) = &village.town {
            let earth = Arc::new(control.earth.clone());
            let bridges = Arc::new(village.bridges.clone());
            let n = town.reach / PLOT + 1;
            for x in -n..n {
                for z in -n..n {
                    for solid in [false, true] {
                        let job = if solid {
                            standing(town, &earth, &bridges, (x, z))
                        } else {
                            let (town, earth) = (town.clone(), earth.clone());
                            AsyncComputeTaskPool::get().spawn(async move {
                                let mut k = Kit::new(1., false, true);
                                pave(&mut k, &town, &earth, (x, z));
                                k.mesh()
                            })
                        };
                        let at = GroundPoint {
                            x: x * PLOT * 10,
                            z: z * PLOT * 10,
                        };
                        let entity = commands
                            .spawn((Transform::default(), Visibility::Visible))
                            .id();
                        streets.laid.push(Laid {
                            entity,
                            at,
                            job: Some(job),
                        });
                    }
                }
            }
        }
    }
    let flat = |k: usize| k % 2 == 0;
    for (k, l) in streets.laid.iter_mut().enumerate() {
        let p = control.local(l.at);
        if let Ok(mut t) = places.get_mut(l.entity)
            && (t.translation.x != p.x || t.translation.z != p.y)
        {
            t.translation = Vec3::new(p.x, 0., p.y);
        }
        if let Some(mesh) = l.job.as_mut().and_then(|t| block_on(poll_once(t))) {
            l.job = None;
            if mesh.count_vertices() == 0 {
                continue;
            }
            let mut e = commands.entity(l.entity);
            e.insert(stand::mesh_pair(meshes.add(mesh), &mats));
            if flat(k) {
                e.insert(bevy::pbr::NotShadowCaster);
            }
        }
    }
}

type Point = (Vec3, Vec3, Vec2, Vec3);

/// The surfaces of the streets in one square.
fn pave(k: &mut Kit, town: &Town, earth: &terrain::Earth, plot: (i32, i32)) {
    let great = |w: Way| matches!(w, Way::Square | Way::Main);
    let street = |w: Way| w != Way::Yard;
    let soil = match town.pattern {
        Pattern::Camp => Vec3::new(1.00, 0.92, 0.82),
        Pattern::Grid => Vec3::new(1.18, 1.06, 0.90),
        Pattern::Grown => Vec3::new(0.86, 0.78, 0.68),
    };
    layer(k, town, earth, plot, &|_| true, [EARTH, 0.025], Earth, soil);
    match town.pattern {
        Pattern::Camp => {}
        Pattern::Grid => {
            layer(
                k,
                town,
                earth,
                plot,
                &street,
                [0.5, 0.045],
                Flags,
                Vec3::new(0.86, 0.82, 0.76),
            );
            layer(
                k,
                town,
                earth,
                plot,
                &|w| w == Way::Square,
                [0.5, 0.065],
                Flags,
                Vec3::new(1.22, 1.17, 1.06),
            );
        }
        Pattern::Grown => {
            layer(
                k,
                town,
                earth,
                plot,
                &great,
                [0.5, 0.050],
                Rubble,
                Vec3::new(0.80, 0.78, 0.76),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn layer(
    k: &mut Kit,
    town: &Town,
    earth: &terrain::Earth,
    plot: (i32, i32),
    of: &dyn Fn(Way) -> bool,
    [from, lift]: [f32; 2],
    s: Surface,
    tint: Vec3,
) {
    let n = PLOT * 2;
    let (i0, j0) = (plot.0 * n, plot.1 * n);
    let wide = (n + 1) as usize;
    let full: Vec<f32> = (0..wide * wide)
        .map(|c| cover(town, i0 + (c % wide) as i32, j0 + (c / wide) as i32, of))
        .collect();
    if full.iter().all(|f| *f < from) {
        return;
    }
    let region = terrain::land();
    let point = |i: f32, j: f32, f: f32| -> Point {
        let (x, z) = ((i0 as f32 + i) * 0.5, (j0 as f32 + j) * 0.5);
        let y = earth.height(x, z);
        let n = Vec3::new(
            y - earth.height(x + 0.5, z),
            0.5,
            y - earth.height(x, z + 0.5),
        )
        .normalize();
        // Worn and swept in the middle, dirty along the edge.
        let edge = ((f - from) * 2.2).clamp(0., 1.);
        let tone = (0.78 + 0.22 * edge) * (0.84 + 0.32 * region.noise(x, z, 2.7, 811));
        (
            Vec3::new(i * 0.5, y + lift, j * 0.5),
            n,
            Vec2::new(x, z),
            tint * tone,
        )
    };
    for j in 0..n {
        for i in 0..n {
            let c = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
            let f = c.map(|(a, b)| full[b as usize * wide + a as usize]);
            if f.iter().all(|v| *v < from) {
                continue;
            }
            if f.iter().all(|v| *v >= from) {
                let p = [0, 1, 2, 3].map(|q| point(c[q].0 as f32, c[q].1 as f32, f[q]));
                // Cut the way the land below is cut.
                k.fan(&[p[0], p[1], p[3]], s);
                k.fan(&[p[3], p[1], p[2]], s);
                continue;
            }
            let mut line = Vec::with_capacity(6);
            for q in 0..4 {
                let r = (q + 1) % 4;
                let at = |t: f32| {
                    (
                        c[q].0 as f32 + (c[r].0 - c[q].0) as f32 * t,
                        c[q].1 as f32 + (c[r].1 - c[q].1) as f32 * t,
                    )
                };
                if f[q] >= from {
                    let a = at(0.);
                    line.push(point(a.0, a.1, f[q]));
                }
                if (f[q] >= from) != (f[r] >= from) {
                    let a = at((from - f[q]) / (f[r] - f[q]));
                    line.push(point(a.0, a.1, from));
                }
            }
            k.fan(&line, s);
        }
    }
}

/// How much of the way from one place to another, seen from above, a lens as
/// thick as `r` can go before the wall of the town or one of its towers. The
/// ways through it are open.
pub(super) fn unwalled(town: &Town, [from, to]: [Vec2; 2], r: f32) -> f32 {
    let way = to - from;
    let long = way.length();
    if long < 1e-4 {
        return 1.;
    }
    let mut most = 1_f32;
    let walls = town.wall.iter().filter(|s| !s.gate);
    for s in walls.map(|s| [Vec2::from(s.a), Vec2::from(s.b)]) {
        let along = s[1] - s[0];
        let across = way.perp_dot(along);
        if across.abs() < 1e-5 {
            continue;
        }
        let t = (s[0] - from).perp_dot(along) / across;
        let u = (s[0] - from).perp_dot(way) / across;
        if (0.0..=1.0).contains(&u) {
            // Half of the wall, seen as aslant as the way meets it.
            let thick = (0.9 + r) * along.length() / across.abs();
            if t > 0. && t - thick < 1. {
                most = most.min((t - thick).max(0.));
            }
        }
    }
    for c in town.towers.iter().map(|t| Vec2::from(*t) - from) {
        let wide = 2.6 + r;
        let mid = c.dot(way) / long;
        let off = c.length_squared() - mid * mid;
        // Whoever stands at its foot is let away from it.
        if off < wide * wide && mid > 0. && c.length() > wide {
            most = most.min((mid - (wide * wide - off).sqrt()) / long);
        }
    }
    most
}

/// Everything that stands in one square: things, and pieces of the wall.
pub(super) fn stand(k: &mut Kit, town: &Town, high: &dyn Fn(f32, f32) -> f32, plot: (i32, i32)) {
    let o = Vec2::new((plot.0 * PLOT) as f32, (plot.1 * PLOT) as f32);
    let here = |p: [f32; 2]| {
        let c = Vec2::from(p) - o;
        (0.0..PLOT as f32).contains(&c.x) && (0.0..PLOT as f32).contains(&c.y)
    };
    let foot = |p: [f32; 2]| Vec3::new(p[0] - o.x, high(p[0], p[1]), p[1] - o.y);
    for t in town.things.iter().filter(|t| here(t.at)) {
        k.stand(foot(t.at), t.facing.yaw());
        thing(k, t, town.pattern);
        k.home();
        k.glow = 0.;
    }
    let old = town.pattern == Pattern::Grid;
    for s in &town.wall {
        let (a, b) = (Vec2::from(s.a), Vec2::from(s.b));
        let n = if s.gate {
            1
        } else {
            (a.distance(b) / 2.4).ceil().max(1.) as usize
        };
        for i in 0..n {
            let at = |t: usize| <[f32; 2]>::from(a.lerp(b, t as f32 / n as f32));
            let (p, q) = (at(i), at(i + 1));
            if here([(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5]) {
                rampart(k, [foot(p), foot(q)], s, old, i as i32);
            }
        }
    }
    for (i, t) in town.towers.iter().enumerate().filter(|(_, t)| here(**t)) {
        tower(k, foot(*t), old, i as u64);
    }
}

/// Logs over the water in the oldest days, arches of stone in later ones.
fn bridge(k: &mut Kit, b: &Bridge, o: Vec3, pattern: Pattern, earth: &terrain::Earth) {
    let long = b.long as f32;
    let at = |a: f32| b.at(a) - o;
    let along = if b.east { Vec3::X } else { Vec3::Z };
    let side = along.cross(Vec3::Y);
    let roll = |i: i32, j: i32| kit::roll((b.from.0 * 977 + b.from.1) as u32 as u64, i, j);
    let half = Bridge::WIDE as f32 * 0.5;
    let bed = |a: f32| {
        let p = b.at(a);
        earth.height(p.x, p.z)
    };
    if pattern == Pattern::Camp {
        for s in [-1.25, 0., 1.25] {
            let line: Vec<_> = (0..=8)
                .map(|i| (at(long * i as f32 / 8.) + side * s - Vec3::Y * 0.30, 0.16))
                .collect();
            k.tube(&line, 9, Pole, Vec3::splat(0.8));
        }
        let n = (long / 0.21) as i32;
        for i in 0..n {
            let c = at((i as f32 + 0.5) * 0.21) - Vec3::Y * 0.09;
            let (l, r) = (half - 0.25 * roll(i, 1), half - 0.25 * roll(i, 2));
            let turn = along * 0.05 * (roll(i, 3) - 0.5);
            k.rod(
                c - side * l - turn,
                c + side * r + turn,
                [0.10, 0.09],
                7,
                Pole,
                Vec3::splat(0.78 + 0.4 * roll(i, 4)),
            );
        }
        for s in [-1., 1.] {
            let m = (long / 2.2).ceil() as i32;
            let top =
                |i: i32| at(long * i as f32 / m as f32) + side * s * (half - 0.12) + Vec3::Y * 0.85;
            for i in 0..=m {
                k.rod(
                    top(i) - Vec3::Y * 1.3,
                    top(i) + Vec3::Y * 0.12,
                    [0.06, 0.05],
                    7,
                    Pole,
                    Vec3::splat(0.9),
                );
                if i < m {
                    k.rod(top(i), top(i + 1), [0.035; 2], 6, Pole, Vec3::splat(1.05));
                }
            }
            // Trestles stand in the water.
            for i in 1..m {
                let a = long * i as f32 / m as f32;
                let p = at(a) + side * s * 1.35;
                k.rod(
                    p.with_y(bed(a) - 0.6) + side * s * 0.25,
                    p - Vec3::Y * 0.3,
                    [0.12, 0.10],
                    8,
                    Pole,
                    Vec3::splat(0.7),
                );
            }
        }
        return;
    }
    let old = pattern == Pattern::Grid;
    let (stone, tint) = stone_of(old);
    let spans = ((long - 2.) / 5.5).round().max(1.);
    let n = (long * 4.) as i32;
    let low = |a: f32| {
        let t = ((a - 1.) / (long - 2.) * spans).clamp(0., spans);
        let q = (t.fract() * 2. - 1.).abs() * 1.14;
        let foot = bed(a).min(at(a).y) - 0.5;
        if t <= 0. || t >= spans || q >= 1. {
            foot
        } else {
            let crown = at(a).y - 0.42;
            let spring = crown - ((long - 2.) / spans * 0.42).min(1.9);
            (spring + (crown - spring) * (1. - q * q).sqrt()).max(foot)
        }
    };
    let step = long / n as f32;
    for i in 0..n {
        let (a, c) = (i as f32 * step, (i + 1) as f32 * step);
        let (p, q) = (at(a), at(c));
        let (lp, lq) = (p.with_y(low(a)), q.with_y(low(c)));
        let mut put = |v: [Vec3; 4], uv: [Vec2; 4], out: Vec3, s: Surface, tint: Vec3| {
            if (v[2] - v[0]).cross(v[3] - v[1]).dot(out) > 0. {
                k.quad(v, uv, s, tint);
            } else {
                k.quad(
                    [v[3], v[2], v[1], v[0]],
                    [uv[3], uv[2], uv[1], uv[0]],
                    s,
                    tint,
                );
            }
        };
        for s in [-1., 1.] {
            let d = side * s * half;
            let uv = [
                Vec2::new(a, -lp.y),
                Vec2::new(c, -lq.y),
                Vec2::new(c, -q.y),
                Vec2::new(a, -p.y),
            ];
            put([lp + d, lq + d, q + d, p + d], uv, d, stone, tint * 0.95);
        }
        let d = side * half;
        let flat = [
            Vec2::new(a, 0.),
            Vec2::new(c, 0.),
            Vec2::new(c, 2. * half),
            Vec2::new(a, 2. * half),
        ];
        put(
            [lp - d, lq - d, lq + d, lp + d],
            flat,
            Vec3::NEG_Y,
            stone,
            tint * 0.7,
        );
        let road = if old { Flags } else { Rubble };
        put(
            [p - d, q - d, q + d, p + d],
            flat,
            Vec3::Y,
            road,
            Vec3::new(0.86, 0.82, 0.76),
        );
    }
    // A breast wall on both sides, and posts where it ends.
    let m = (long / 1.2).ceil() as i32;
    for s in [-1., 1.] {
        let edge = |i: i32| at(long * i as f32 / m as f32) + side * s * (half - 0.02);
        for i in 0..m {
            slab(k, [edge(i), edge(i + 1)], -0.05, 0.78, 0.15, stone, tint);
            slab(
                k,
                [edge(i), edge(i + 1)],
                0.78,
                0.88,
                0.21,
                stone,
                tint * 1.08,
            );
        }
        for i in [0, m] {
            let c = edge(i);
            k.block(
                c - Vec3::new(0.27, 0.6, 0.27),
                c + Vec3::new(0.27, 1.12, 0.27),
                stone,
                tint * 1.04,
            );
        }
    }
}

fn stone_of(old: bool) -> (Surface, Vec3) {
    if old {
        (Ashlar, Vec3::new(1.05, 0.98, 0.86))
    } else {
        (Rubble, Vec3::new(0.92, 0.90, 0.87))
    }
}

/// A slab from `a` to `b`, between two heights over each end.
fn slab(k: &mut Kit, [a, b]: [Vec3; 2], low: f32, high: f32, half: f32, s: Surface, tint: Vec3) {
    let u = (b - a).with_y(0.).normalize_or(Vec3::X);
    let side = u.cross(Vec3::Y) * half;
    let long = a.distance(b);
    let mut put = |p: [Vec3; 4], out: Vec3, w: f32, h: f32| {
        let uv = [
            Vec2::new(0., h),
            Vec2::new(w, h),
            Vec2::new(w, 0.),
            Vec2::ZERO,
        ];
        if (p[2] - p[0]).cross(p[3] - p[1]).dot(out) > 0. {
            k.quad(p, uv, s, tint);
        } else {
            k.quad(
                [p[1], p[0], p[3], p[2]],
                [uv[1], uv[0], uv[3], uv[2]],
                s,
                tint,
            );
        }
    };
    let (l, h) = (Vec3::Y * low, Vec3::Y * high);
    for d in [side, -side] {
        put(
            [a + d + l, b + d + l, b + d + h, a + d + h],
            d,
            long,
            high - low,
        );
    }
    put(
        [a - side + h, b - side + h, b + side + h, a + side + h],
        Vec3::Y,
        long,
        2. * half,
    );
    if low > 0. {
        put(
            [a - side + l, b - side + l, b + side + l, a + side + l],
            Vec3::NEG_Y,
            long,
            2. * half,
        );
    }
    put(
        [a - side + l, a + side + l, a + side + h, a - side + h],
        -u,
        2. * half,
        high - low,
    );
    put(
        [b - side + l, b + side + l, b + side + h, b - side + h],
        u,
        2. * half,
        high - low,
    );
}

fn rampart(k: &mut Kit, [a, b]: [Vec3; 2], s: &Stretch, old: bool, i: i32) {
    let (stone, tint) = stone_of(old);
    let high = if old { 3.6 } else { 4.1 };
    let u = (b - a).with_y(0.).normalize_or(Vec3::X);
    if s.gate {
        // Two towers, and a room over the way between them.
        let long = a.distance(b);
        let y = a.y.max(b.y);
        for (p, w) in [(a, u), (b, -u)] {
            let c = p - w * 0.5;
            slab(
                k,
                [c - w * 0.9, c + w * 0.9],
                -0.8,
                high + 1.9,
                1.1,
                stone,
                tint,
            );
            crown(
                k,
                [c - w * 0.95, c + w * 0.95],
                high + 1.9,
                1.15,
                stone,
                tint,
                3,
            );
        }
        let (p, q) = ((a + u * 0.35).with_y(y), (b - u * 0.35).with_y(y));
        slab(k, [p, q], 3.1, high + 0.9, 0.85, stone, tint * 0.97);
        crown(k, [p, q], high + 0.9, 0.9, stone, tint, (long / 1.1) as i32);
        let wood = Vec3::splat(0.5);
        for d in [-0.8, 0.8] {
            let side = u.cross(Vec3::Y) * d;
            k.beam(
                p + side + Vec3::Y * 3.05,
                q + side + Vec3::Y * 3.05,
                0.30,
                0.34,
                Vec3::Y,
                Timber,
                wood,
            );
        }
        // The leaves stand open inside.
        for (p, w) in [(p, u), (q, -u)] {
            let inward = u.cross(Vec3::Y) * 1.0;
            let o = p + w * 0.08 + inward;
            let far = inward * ((long * 0.5 - 0.6).clamp(0.6, 1.9));
            for m in 0..5 {
                let c = o + far * ((m as f32 + 0.5) / 5.);
                k.beam(
                    c + Vec3::Y * 0.05,
                    c + Vec3::Y * 2.9,
                    0.07,
                    far.length() / 5. - 0.01,
                    inward,
                    Timber,
                    wood * 1.1,
                );
            }
            for h in [0.5, 2.4] {
                k.beam(
                    o + Vec3::Y * h,
                    o + far + Vec3::Y * h,
                    0.12,
                    0.10,
                    Vec3::Y,
                    Metal,
                    Vec3::splat(0.5),
                );
            }
        }
        return;
    }
    // A little into its neighbours, so that no light comes through a bend.
    let (a, b) = (a - u * 0.05, b + u * 0.05);
    slab(
        k,
        [a, b],
        -0.9,
        high,
        0.55,
        stone,
        tint * (0.95 + 0.1 * kit::roll(7, i, a.x as i32)),
    );
    slab(k, [a, b], high, high + 0.10, 0.62, Stone, tint);
    crown(k, [a, b], high + 0.10, 0.62, stone, tint, 2);
}

/// Merlons along both edges.
fn crown(k: &mut Kit, [a, b]: [Vec3; 2], at: f32, half: f32, s: Surface, tint: Vec3, n: i32) {
    let u = (b - a).with_y(0.).normalize_or(Vec3::X);
    let side = u.cross(Vec3::Y) * (half - 0.14);
    for d in [side, -side] {
        slab(k, [a + d, b + d], at, at + 0.35, 0.14, s, tint);
        for i in 0..n.max(1) {
            let t = |v: f32| a.lerp(b, (i as f32 + v) / n.max(1) as f32) + d;
            slab(
                k,
                [t(0.2), t(0.75)],
                at + 0.35,
                at + 0.95,
                0.14,
                s,
                tint * 0.97,
            );
        }
    }
}

fn tower(k: &mut Kit, at: Vec3, old: bool, seed: u64) {
    let (stone, tint) = stone_of(old);
    let high = 6.2 + kit::roll(seed, 3, 1);
    let sides = if old { 4 } else { 14 };
    k.stand(at, if old { PI / 4. } else { 0. });
    let r = if old { 2.7 } else { 1.95 };
    let body = [
        (r * 1.10, -0.9),
        (r * 1.08, 0.3),
        (r, 0.9),
        (r, high - 0.3),
        (r * 1.12, high),
        (r * 1.12, high + 0.7),
        (0.02, high + 0.7),
    ];
    k.turned(Vec3::ZERO, &body, sides, 0., stone, tint);
    let roof = [
        (r * 1.32, high + 0.62),
        (r * 1.28, high + 0.72),
        (r * 0.62, high + if old { 1.35 } else { 2.3 }),
        (0.02, high + if old { 2.0 } else { 4.2 }),
    ];
    k.turned(
        Vec3::ZERO,
        &roof,
        sides,
        0.,
        Clay,
        if old { Vec3::ONE } else { Vec3::splat(0.72) },
    );
    // Slits on every side.
    k.stand(at, 0.);
    let face = if old { r * 0.72 } else { r };
    for i in 0..4 {
        let d = Quat::from_rotation_y(i as f32 * PI / 2.) * Vec3::Z;
        let side = d.cross(Vec3::Y);
        for h in [2.2, high - 1.6] {
            let c = d * (face + 0.01) + Vec3::Y * h;
            k.beam(
                c,
                c + Vec3::Y * 0.8,
                0.16,
                0.05,
                side,
                Stone,
                Vec3::splat(0.06),
            );
        }
    }
    k.home();
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const FLAME: Vec3 = Vec3::new(1.0, 0.42, 0.10);

fn flame(k: &mut Kit, at: Vec3, size: f32, seed: u64) {
    k.glow = 8.;
    for i in 0..5 {
        let r = |n: i32| kit::roll(seed, i, n);
        let p = at + v(r(1) - 0.5, 0., r(2) - 0.5) * size * 0.8;
        let h = size * (0.7 + 0.9 * r(3));
        let line = [
            (size * 0.16, 0.),
            (size * 0.24, h * 0.3),
            (size * 0.12, h * 0.7),
            (0.002, h),
        ];
        k.turned(
            p,
            &line,
            6,
            0.,
            Plaster,
            FLAME.lerp(Vec3::new(1., 0.75, 0.3), r(4) * 0.6),
        );
    }
    k.glow = 0.;
}

/// One thing, with its front towards +z.
pub(super) fn thing(k: &mut Kit, t: &Thing, pattern: Pattern) {
    let roll = |a: i32, b: i32| kit::roll(t.seed, a, b);
    let wood = |i: i32| Vec3::splat(0.62 + 0.36 * roll(i, 40));
    match t.kind {
        ThingKind::Fire => {
            ring(k, t.seed);
            for i in 0..3 {
                let a = i as f32 * TAU / 3. + roll(i, 5) * 1.2;
                let (d, u) = (v(a.cos(), 0., a.sin()), v(-a.sin(), 0., a.cos()));
                let c = d * 1.55 + Vec3::Y * 0.17;
                k.rod(c - u * 0.55, c + u * 0.55, [0.19, 0.17], 9, Pole, wood(i));
            }
        }
        ThingKind::HideRack => {
            for x in [-0.95, 0.95] {
                for z in [-0.35, 0.35] {
                    k.rod(
                        v(x, -0.2, z),
                        v(x, 1.75, -z * 0.12),
                        [0.038, 0.030],
                        6,
                        Pole,
                        wood(x as i32 + 3),
                    );
                }
            }
            k.rod(
                v(-1.1, 1.62, 0.),
                v(1.1, 1.62, 0.),
                [0.035, 0.030],
                6,
                Pole,
                wood(5),
            );
            let tone = Vec3::new(0.95, 0.78, 0.62) * (0.8 + 0.4 * roll(1, 6));
            k.sheet(
                [8, 8],
                Vec2::new(1.7, 1.4),
                |a, b| {
                    // Four legs and a neck, as it came off the beast.
                    let wide = 0.62 + 0.20 * (b * TAU).cos().abs();
                    let x = (a - 0.5) * 2. * wide;
                    v(
                        x,
                        1.60 - 1.35 * b - 0.10 * (a * TAU).sin().abs(),
                        0.05 + 0.06 * (a * 7. + b * 5.).sin(),
                    )
                },
                Hide,
                |a, b| tone * (0.72 + 0.4 * (a * 9. + b * 6.).sin().abs()),
            );
        }
        ThingKind::Bones => {
            let ivory = Vec3::new(1.12, 1.04, 0.88);
            for i in 0..5 {
                let a = roll(i, 7) * TAU;
                let d = v(a.cos(), 0., a.sin());
                let c = v(roll(i, 8) - 0.5, 0.06 + 0.05 * i as f32, roll(i, 9) - 0.5) * 0.7;
                let line: Vec<_> = (0..=5)
                    .map(|j| {
                        let s = j as f32 / 5. - 0.5;
                        (
                            c + d * s * 1.1 + Vec3::Y * (0.05 + 0.22 * (0.25 - s * s)),
                            0.045 * (1.2 - s),
                        )
                    })
                    .collect();
                k.tube(&line, 7, Marble, ivory * (0.8 + 0.2 * roll(i, 10)));
            }
            k.stone(
                v(0., 0.22, 0.),
                v(0.20, 0.17, 0.26),
                t.seed,
                Marble,
                ivory * 0.9,
            );
        }
        ThingKind::Menhir => {
            let h = 1.2 + 1.1 * roll(1, 11);
            let r = 0.24 + 0.10 * roll(1, 12);
            let lean = v(roll(1, 23) - 0.5, 0., roll(1, 24) - 0.5) * 0.3;
            let line: Vec<_> = [
                (-0.3, 0.95),
                (0.1, 1.1),
                (0.45, 1.0),
                (0.75, 0.82),
                (0.93, 0.50),
                (1.0, 0.10),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (y, w))| {
                (
                    lean * y + Vec3::Y * h * y,
                    r * w * (0.92 + 0.16 * roll(i as i32, 25)),
                )
            })
            .collect();
            k.tube(&line, 7, Stone, Vec3::splat(0.92));
        }
        ThingKind::Fountain => {
            let white = Vec3::new(1., 0.97, 0.91);
            let rim = [
                (1.62, -0.2),
                (1.62, 0.10),
                (1.50, 0.14),
                (1.50, 0.46),
                (1.60, 0.50),
                (1.60, 0.58),
                (1.30, 0.58),
                (1.30, 0.32),
                (0.02, 0.32),
            ];
            k.turned(Vec3::ZERO, &rim, 24, 0., Marble, white);
            let water = Vec3::new(0.24, 0.42, 0.46);
            k.turned(
                v(0., 0.44, 0.),
                &[(1.31, 0.), (0.02, 0.002)],
                24,
                0.,
                Glass,
                water,
            );
            let foot = [
                (0.34, 0.3),
                (0.30, 0.5),
                (0.15, 0.62),
                (0.13, 1.05),
                (0.24, 1.15),
                (0.66, 1.28),
                (0.72, 1.38),
                (0.62, 1.38),
                (0.02, 1.27),
            ];
            k.turned(Vec3::ZERO, &foot, 20, 0., Marble, white);
            k.turned(
                v(0., 1.34, 0.),
                &[(0.63, 0.), (0.02, 0.002)],
                20,
                0.,
                Glass,
                water,
            );
            k.turned(
                Vec3::ZERO,
                &[(0.09, 1.3), (0.06, 1.7), (0.16, 1.78), (0.02, 1.92)],
                12,
                0.,
                Marble,
                white,
            );
            for i in 0..6 {
                let a = i as f32 * TAU / 6.;
                let d = v(a.cos(), 0., a.sin());
                let line: Vec<_> = (0..=5)
                    .map(|j| {
                        let s = j as f32 / 5.;
                        (
                            d * (0.70 + 0.34 * s) + Vec3::Y * (1.38 - 0.94 * s * s),
                            0.018,
                        )
                    })
                    .collect();
                k.tube(&line, 5, Glass, Vec3::new(0.7, 0.86, 0.9));
            }
        }
        ThingKind::Statue => statue::statue(k, t.seed),
        ThingKind::Rider => statue::rider(k, t.seed),
        ThingKind::Bust => statue::bust(k, t.seed),
        ThingKind::Obelisk => statue::obelisk(k, t.seed),
        ThingKind::Cross => statue::cross(k, t.seed),
        ThingKind::Shrine => statue::shrine(k, t.seed, pattern == Pattern::Grid),
        ThingKind::Bench => statue::bench(k, t.seed, pattern == Pattern::Grid),
        ThingKind::Crates => statue::crates(k, t.seed),
        ThingKind::Totem => statue::totem(k, t.seed),
        ThingKind::Sundial => statue::sundial(k, t.seed),
        ThingKind::Altar => {
            statue::altar(k, t.seed);
            flame(k, v(0., 1.06, 0.), 0.34, t.seed);
        }
        ThingKind::Column => {
            let white = Vec3::new(1.02, 0.98, 0.92);
            let h = 3.1 + roll(1, 14);
            k.block(v(-0.36, -0.2, -0.36), v(0.36, 0.14, 0.36), Marble, white);
            let line = [
                (0.32, 0.14),
                (0.33, 0.22),
                (0.25, 0.30),
                (0.24, 0.4),
                (0.20, h - 0.2),
                (0.24, h - 0.12),
                (0.31, h),
                (0.31, h + 0.05),
            ];
            k.turned(Vec3::ZERO, &line, 20, 0.03, Marble, white);
            k.block(
                v(-0.33, h + 0.05, -0.33),
                v(0.33, h + 0.17, 0.33),
                Marble,
                white,
            );
            // A bowl of fire or an urn on top.
            let bowl = [
                (0.10, h + 0.17),
                (0.12, h + 0.27),
                (0.30, h + 0.44),
                (0.27, h + 0.44),
                (0.02, h + 0.36),
            ];
            k.turned(Vec3::ZERO, &bowl, 14, 0., Metal, Vec3::new(1.1, 0.72, 0.36));
        }
        ThingKind::Haystack => {
            let tone = Vec3::new(1.05, 0.98, 0.72) * (0.85 + 0.25 * roll(1, 8));
            let (r, h) = (0.98 + 0.12 * roll(2, 8), 2.0 + 0.5 * roll(3, 8));
            let ring = [
                (r * 0.92, -0.15),
                (r, 0.35),
                (r * 1.02, h * 0.42),
                (r * 0.72, h * 0.72),
                (r * 0.26, h * 0.97),
                (0.03, h),
            ];
            k.turned(Vec3::ZERO, &ring, 14, 0., Thatch, tone);
            k.rod(
                v(0., h - 0.3, 0.),
                v(0.02, h + 0.4, 0.),
                [0.04, 0.03],
                6,
                Pole,
                wood(1),
            );
        }
        ThingKind::Windmill => mill(k, t),
        ThingKind::Well => {
            let ring = [
                (0.95, -0.4),
                (0.95, 0.80),
                (1.0, 0.82),
                (1.0, 0.92),
                (0.66, 0.92),
                (0.66, -0.3),
                (0.02, -0.3),
            ];
            k.turned(Vec3::ZERO, &ring, 18, 0., Rubble, Vec3::splat(0.98));
            for x in [-0.86, 0.86] {
                k.beam(
                    v(x, 0.7, 0.),
                    v(x, 2.35, 0.),
                    0.14,
                    0.14,
                    Vec3::X,
                    Timber,
                    wood(1),
                );
            }
            k.rod(
                v(-0.95, 1.72, 0.),
                v(0.95, 1.72, 0.),
                [0.085, 0.085],
                10,
                Timber,
                wood(2),
            );
            k.rod(
                v(0.95, 1.72, 0.),
                v(1.12, 1.72, 0.),
                [0.025; 2],
                6,
                Metal,
                Vec3::splat(0.6),
            );
            k.rod(
                v(1.10, 1.72, 0.),
                v(1.10, 1.42, 0.),
                [0.022; 2],
                6,
                Metal,
                Vec3::splat(0.6),
            );
            k.rod(
                v(0.1, 1.72, 0.085),
                v(0.1, 1.12, 0.085),
                [0.014; 2],
                5,
                Cloth,
                Vec3::splat(0.8),
            );
            k.turned(
                v(0.1, 0.86, 0.085),
                &[(0.11, 0.), (0.15, 0.26), (0.13, 0.26), (0.02, 0.08)],
                10,
                0.,
                Timber,
                wood(3),
            );
            for s in [-1., 1.] {
                for (j, (h, o)) in [(2.12, 0.82), (2.32, 0.56), (2.52, 0.30)]
                    .into_iter()
                    .enumerate()
                {
                    let (a, b) = (v(-1.15, h, s * o), v(1.15, h, s * o));
                    k.beam(
                        a,
                        b,
                        0.42,
                        0.045,
                        v(0., 1., s * 0.75).normalize(),
                        Timber,
                        wood(j as i32 + 10),
                    );
                }
            }
        }
        ThingKind::Stall => stall(k, t),
        ThingKind::Forge => forge(k, t, pattern),
        ThingKind::Cart => {
            for x in [-0.62, 0.62] {
                let c = v(x, 0.52, 0.);
                let ring: Vec<_> = (0..=14)
                    .map(|i| {
                        let a = i as f32 * TAU / 14.;
                        (c + v(0., a.sin(), a.cos()) * 0.48, 0.045)
                    })
                    .collect();
                k.tube(&ring, 5, Timber, wood(1));
                for i in 0..4 {
                    let a = i as f32 * PI / 4.;
                    let d = v(0., a.sin(), a.cos()) * 0.46;
                    k.rod(c - d, c + d, [0.024; 2], 5, Timber, wood(2));
                }
                k.rod(
                    c - Vec3::X * 0.09,
                    c + Vec3::X * 0.09,
                    [0.085; 2],
                    8,
                    Timber,
                    wood(3),
                );
            }
            k.rod(
                v(-0.66, 0.52, 0.),
                v(0.66, 0.52, 0.),
                [0.045; 2],
                6,
                Timber,
                wood(4),
            );
            for i in 0..5 {
                let x = -0.40 + 0.20 * i as f32;
                k.beam(
                    v(x, 0.66, -0.95),
                    v(x, 0.66, 0.85),
                    0.19,
                    0.04,
                    Vec3::Y,
                    Timber,
                    wood(i + 5),
                );
            }
            for x in [-0.50, 0.50] {
                k.beam(
                    v(x, 0.60, -0.95),
                    v(x, 0.42, 1.75),
                    0.07,
                    0.09,
                    Vec3::Y,
                    Timber,
                    wood(11),
                );
                for h in [0.80, 0.98] {
                    k.beam(
                        v(x, h, -0.95),
                        v(x, h, 0.85),
                        0.03,
                        0.14,
                        Vec3::Y,
                        Timber,
                        wood(h as i32 + 12),
                    );
                }
            }
            if roll(1, 15) < 0.6 {
                for i in 0..7 {
                    let c = v(
                        (roll(i, 16) - 0.5) * 0.6,
                        0.86 + 0.16 * roll(i, 17),
                        (roll(i, 18) - 0.5) * 1.4,
                    );
                    k.stone(
                        c,
                        v(0.26, 0.17, 0.32),
                        t.seed + i as u64,
                        Thatch,
                        Vec3::splat(1.05),
                    );
                }
            }
        }
        ThingKind::Barrels => {
            let n = 2 + (roll(1, 19) * 2.99) as i32;
            for i in 0..n {
                let a = i as f32 * TAU / n as f32 + roll(1, 20);
                let at = v(a.cos() * 0.30, 0., a.sin() * 0.30);
                if pattern == Pattern::Grid {
                    // Amphorae, leaning against each other.
                    let line = [
                        (0.02, 0.),
                        (0.08, 0.14),
                        (0.19, 0.42),
                        (0.20, 0.62),
                        (0.08, 0.80),
                        (0.06, 0.94),
                        (0.09, 0.98),
                        (0.05, 0.98),
                        (0.02, 0.8),
                    ];
                    k.turned(
                        at,
                        &line,
                        14,
                        0.,
                        Clay,
                        Vec3::new(1.1, 1., 0.9) * (0.8 + 0.3 * roll(i, 21)),
                    );
                } else {
                    let line = [
                        (0.21, -0.05),
                        (0.22, 0.),
                        (0.27, 0.34),
                        (0.22, 0.70),
                        (0.19, 0.70),
                        (0.19, 0.66),
                        (0.02, 0.66),
                    ];
                    k.turned(at, &line, 14, 0., Timber, wood(i));
                    for h in [0.12, 0.56] {
                        k.turned(
                            at + Vec3::Y * h,
                            &[(0.256, 0.), (0.262, 0.05)],
                            14,
                            0.,
                            Metal,
                            Vec3::splat(0.5),
                        );
                    }
                }
            }
        }
        ThingKind::Woodpile => {
            for row in 0..4 {
                for i in 0..6 - row {
                    let x = (i as f32 - (5 - row) as f32 * 0.5) * 0.19;
                    let r = 0.075 + 0.02 * roll(i, row + 22);
                    let c = v(x, 0.08 + 0.165 * row as f32, 0.);
                    let d = v(0., 0., 0.42 + 0.06 * roll(i, row + 30));
                    k.rod(c - d, c + d, [r, r * 0.94], 7, Pole, wood(i + row * 7));
                }
            }
        }
        ThingKind::Garden => garden(k, t),
        ThingKind::Basin => {
            let (s, tint) = match pattern {
                Pattern::Grid => (Marble, Vec3::new(1., 0.97, 0.91)),
                _ => (Stone, Vec3::splat(0.95)),
            };
            if pattern == Pattern::Camp {
                // Stones round a spring.
                for i in 0..11 {
                    let a = (i as f32 + 0.4 * roll(i, 1)) * TAU / 11.;
                    let half = v(0.17 + 0.05 * roll(i, 2), 0.13 + 0.05 * roll(i, 3), 0.15);
                    k.stone(
                        v(a.cos() * 0.62, 0.05, a.sin() * 0.44),
                        half,
                        t.seed + i as u64,
                        Stone,
                        Vec3::splat(0.75 + 0.3 * roll(i, 4)),
                    );
                }
            } else {
                k.block(v(-0.80, -0.2, -0.48), v(0.80, 0.10, 0.48), s, tint * 0.9);
                for z in [-0.42, 0.42] {
                    k.block(v(-0.74, 0.10, z - 0.06), v(0.74, 0.56, z + 0.06), s, tint);
                }
                for x in [-0.68, 0.68] {
                    k.block(v(x - 0.06, 0.10, -0.36), v(x + 0.06, 0.56, 0.36), s, tint);
                }
            }
            let y = if pattern == Pattern::Camp { 0.07 } else { 0.47 };
            k.patch(
                v(-0.62, y, -0.40),
                Vec3::X,
                Vec3::Z,
                [0., 1.24],
                [0., 0.80],
                Vec3::Y,
                Glass,
                Vec3::new(0.24, 0.42, 0.46),
            );
        }
        ThingKind::Torch => {
            k.rod(
                v(0., -0.3, 0.),
                v(0., 1.62, 0.),
                [0.045, 0.034],
                7,
                Pole,
                wood(1),
            );
            k.turned(
                v(0., 1.56, 0.),
                &[(0.04, 0.), (0.10, 0.16), (0.11, 0.24), (0.02, 0.22)],
                8,
                0.,
                Metal,
                Vec3::splat(0.5),
            );
            flame(k, v(0., 1.76, 0.), 0.17, t.seed);
        }
    }
}

/// A table under a cloth, with what is sold on it.
fn mill(k: &mut Kit, t: &Thing) {
    let roll = |a: i32| kit::roll(t.seed, a, 71);
    let wood = |i: i32| Vec3::splat(0.60 + 0.30 * roll(i));
    let white = Vec3::splat(0.95);
    // A round tower that grows narrow, under a cap that turns.
    let ring = [(2.35, -0.6), (2.32, 0.9), (2.05, 4.2), (1.72, 7.6)];
    k.turned(
        Vec3::ZERO,
        &ring,
        18,
        0.,
        if roll(1) < 0.5 { Plaster } else { Rubble },
        white,
    );
    let cap = [(1.98, 7.5), (2.0, 7.7), (1.5, 8.7), (0.7, 9.4), (0.03, 9.6)];
    k.turned(Vec3::ZERO, &cap, 18, 0., Thatch, Vec3::splat(0.9));
    k.block(v(-0.5, 0., 2.05), v(0.5, 2.0, 2.42), Timber, wood(2));
    for y in [3.6, 6.0] {
        k.block(
            v(-0.28, y, 1.6),
            v(0.28, y + 0.7, 2.24 - y * 0.05),
            Timber,
            wood(3) * 0.5,
        );
    }
    let hub = v(0., 8.05, 2.55);
    k.rod(v(0., 8.05, 0.), hub, [0.16, 0.16], 8, Timber, wood(4));
    let turn = roll(5) * TAU;
    for i in 0..4 {
        let a = turn + i as f32 * TAU / 4.;
        let (d, side) = (v(a.cos(), a.sin(), 0.), v(-a.sin(), a.cos(), 0.));
        k.beam(hub, hub + d * 5.6, 0.13, 0.10, Vec3::Z, Timber, wood(6));
        for j in 0..9 {
            let c = hub + d * (1.1 + j as f32 * 0.55);
            k.beam(c, c + side * 1.15, 0.045, 0.04, Vec3::Z, Timber, wood(7));
        }
        let (p, q) = (
            hub + d * 1.1 + Vec3::Z * 0.04,
            hub + d * 5.5 + Vec3::Z * 0.04,
        );
        let sail = [p, q, q + side * 1.1, p + side * 1.1];
        let uv = [
            Vec2::ZERO,
            Vec2::X * 4.4,
            Vec2::new(4.4, 1.1),
            Vec2::Y * 1.1,
        ];
        let cloth = Vec3::new(0.98, 0.94, 0.84);
        k.quad(sail, uv, Cloth, cloth);
        k.quad(
            [3, 2, 1, 0].map(|n: usize| sail[n]),
            [3, 2, 1, 0].map(|n: usize| uv[n]),
            Cloth,
            cloth * 0.9,
        );
    }
}

fn stall(k: &mut Kit, t: &Thing) {
    let roll = |a: i32, b: i32| kit::roll(t.seed, a, b);
    let wood = Vec3::splat(0.75);
    let dyes = [
        Vec3::new(1.25, 0.34, 0.26),
        Vec3::new(0.36, 0.52, 1.05),
        Vec3::new(1.25, 0.86, 0.32),
        Vec3::new(0.42, 0.78, 0.42),
    ];
    let dye = dyes[(roll(1, 1) * 3.99) as usize];
    for (x, z, h) in [
        (-1.2, -0.7, 2.35),
        (1.2, -0.7, 2.35),
        (-1.2, 0.7, 2.0),
        (1.2, 0.7, 2.0),
    ] {
        k.rod(v(x, -0.2, z), v(x, h, z), [0.045, 0.038], 7, Pole, wood);
    }
    k.sheet(
        [18, 6],
        Vec2::new(2.7, 1.8),
        |a, b| {
            let sag = 0.13 * (a * PI).sin() * (b * PI).sin();
            v((a - 0.5) * 2.75, 2.38 - 0.42 * b - sag, -0.85 + 1.8 * b)
        },
        Cloth,
        |a, _| {
            if (a * 9.) as i32 % 2 == 0 {
                dye
            } else {
                Vec3::new(1.1, 1.04, 0.92)
            }
        },
    );
    for i in 0..4 {
        let z = -0.30 + 0.20 * i as f32;
        k.beam(
            v(-1.15, 0.80, z),
            v(1.15, 0.80, z),
            0.19,
            0.045,
            Vec3::Y,
            Timber,
            wood * (0.85 + 0.3 * roll(i, 2)),
        );
    }
    for x in [-1., 1.] {
        for z in [-0.28, 0.28] {
            k.beam(
                v(x, -0.1, z),
                v(x, 0.78, z),
                0.07,
                0.07,
                Vec3::X,
                Timber,
                wood,
            );
        }
    }
}

/// The anvil on its stump before a hearth of coals, water to quench in, and
/// a hammer. In the oldest days a flat stone among flakes of flint.
fn forge(k: &mut Kit, t: &Thing, pattern: Pattern) {
    let roll = |a: i32, b: i32| kit::roll(t.seed, a, b);
    if pattern == Pattern::Camp {
        k.stone(
            v(0., 0.20, 0.30),
            v(0.46, 0.30, 0.34),
            t.seed,
            Stone,
            Vec3::splat(0.86),
        );
        for i in 0..26 {
            let a = roll(i, 1) * TAU;
            let r = 0.45 + 0.5 * roll(i, 2);
            let flint = Vec3::new(0.40, 0.42, 0.46) * (0.7 + 0.6 * roll(i, 3));
            let size = 0.03 + 0.045 * roll(i, 4);
            k.stone(
                v(a.cos() * r, 0.015, 0.25 + a.sin() * r * 0.6),
                v(size, 0.014, size * 0.6),
                i as u64,
                Stone,
                flint,
            );
        }
        for i in 0..5 {
            let at = v(
                -0.72 + 0.2 * roll(i, 5),
                0.09 + 0.06 * (i / 3) as f32,
                -0.30 + 0.13 * i as f32,
            );
            k.stone(
                at,
                Vec3::splat(0.11),
                i as u64 + 40,
                Stone,
                Vec3::splat(0.55 + 0.2 * roll(i, 6)),
            );
        }
        return;
    }
    let (wall, tone) = if pattern == Pattern::Grid {
        (Brick, Vec3::new(1.05, 0.92, 0.82))
    } else {
        (Rubble, Vec3::splat(0.86))
    };
    let soot = Vec3::splat(0.16);
    k.block(v(-0.80, -0.2, -0.68), v(0.40, 0.62, -0.06), wall, tone);
    k.block(
        v(-0.80, 0.62, -0.68),
        v(0.40, 1.42, -0.50),
        wall,
        tone * 0.72,
    );
    k.block(v(-0.62, 0.61, -0.50), v(0.22, 0.66, -0.12), Earth, soot);
    // The hood takes the smoke.
    k.block(
        v(-0.62, 1.42, -0.68),
        v(0.22, 2.30, -0.36),
        wall,
        tone * 0.62,
    );
    for i in 0..22 {
        let at = v(-0.56 + 0.72 * roll(i, 1), 0.68, -0.47 + 0.30 * roll(i, 2));
        let hot = roll(i, 3) < 0.55;
        k.glow = if hot { 5. } else { 0. };
        let tint = if hot { FLAME } else { soot };
        k.stone(
            at,
            Vec3::splat(0.035 + 0.025 * roll(i, 4)),
            i as u64,
            Earth,
            tint,
        );
    }
    flame(k, v(-0.20, 0.69, -0.32), 0.17, t.seed);
    k.glow = 0.;
    // Anvil on a stump.
    let iron = Vec3::splat(0.34);
    k.rod(
        v(0., -0.2, 0.34),
        v(0., 0.46, 0.34),
        [0.25, 0.23],
        11,
        Pole,
        Vec3::splat(0.6),
    );
    k.block(v(-0.13, 0.46, 0.24), v(0.13, 0.52, 0.44), Metal, iron);
    k.block(v(-0.07, 0.52, 0.28), v(0.07, 0.62, 0.40), Metal, iron);
    k.block(
        v(-0.20, 0.62, 0.265),
        v(0.20, 0.73, 0.415),
        Metal,
        iron * 1.25,
    );
    k.rod(
        v(0.19, 0.685, 0.34),
        v(0.42, 0.70, 0.34),
        [0.058, 0.008],
        9,
        Metal,
        iron * 1.25,
    );
    // A piece that is being worked on.
    k.glow = 3.;
    k.block(v(-0.16, 0.73, 0.32), v(0.08, 0.752, 0.36), Metal, FLAME);
    k.glow = 0.;
    // The trough.
    let staves = [
        (0.17, 0.),
        (0.22, 0.22),
        (0.20, 0.46),
        (0.17, 0.46),
        (0.17, 0.38),
    ];
    k.turned(v(0.72, 0., 0.02), &staves, 13, 0., Timber, Vec3::splat(0.6));
    k.turned(
        v(0.72, 0.37, 0.02),
        &[(0.17, 0.), (0.001, 0.004)],
        12,
        0.,
        Glass,
        Vec3::splat(0.4),
    );
    // Tongs lean on the hearth.
    for s in [-0.03, 0.03] {
        k.rod(
            v(0.50 + s, 0., -0.02),
            v(0.46 - s, 0.74, -0.10),
            [0.012; 2],
            5,
            Metal,
            iron,
        );
    }
}

/// A hammer as it lies along the handle of an axe.
pub(super) fn hammer(pattern: Pattern) -> Mesh {
    let mut k = Kit::new(1., false, true);
    let (low, high) = (v(0., -0.10, 0.), v(0., 0.30, 0.));
    k.rod(low, high, [0.016, 0.014], 7, Timber, Vec3::splat(0.7));
    if pattern == Pattern::Camp {
        k.stone(high, v(0.055, 0.045, 0.075), 3, Stone, Vec3::splat(0.6));
    } else {
        k.block(
            v(-0.028, 0.27, -0.07),
            v(0.028, 0.33, 0.07),
            Metal,
            Vec3::splat(0.42),
        );
    }
    k.mesh()
}

/// A worker's pick or axe in the same grip as the other hand tools.
pub(super) fn field_tool(pattern: Pattern, pick: bool) -> Mesh {
    let mut k = Kit::new(1.,false,true);
    k.rod(v(0.,-0.28,0.), v(0.,0.59,0.),[0.019,0.015],9,Timber, Vec3::splat(0.74));
    let head = if pattern == Pattern::Camp {Stone} else {Metal};
    let tint = Vec3::splat(0.53);
    let socket = v(0.,0.53,0.);
    if pick {
        for side in [-1.,1.] {
            let bend=v(0.,0.515,side*0.16);
            k.rod(socket,bend,[0.044,0.026],8,head,tint);
            k.rod(bend,v(0.,0.47,side*0.25),[0.026,0.004],8,head,tint);
        }
    } else {
        k.rod(v(0.,0.53,0.055),v(0.,0.53,-0.095),[0.042,0.032],8,head,tint);
        for i in -3..=3 {
            let y=i as f32*0.024;
            k.rod(v(0.,0.53+y*0.24,-0.064),v(0.,0.53+y,-0.165+y*y*4.),
                [0.025,0.012],6,head,tint);
        }
    }
    k.mesh()
}

/// A blade across a long stick, held where an axe would be.
pub(super) fn hoe(pattern: Pattern) -> Mesh {
    let mut k = Kit::new(1., false, true);
    let (low, high) = (v(0., -0.55, 0.), v(0., 0.62, 0.));
    k.rod(low, high, [0.017, 0.015], 7, Timber, Vec3::splat(0.75));
    if pattern == Pattern::Camp {
        k.stone(high, v(0.05, 0.03, 0.12), 5, Stone, Vec3::splat(0.6));
    } else {
        let iron = Vec3::splat(0.42);
        k.block(v(-0.075, 0.595, -0.17), v(0.075, 0.61, 0.02), Metal, iron);
        k.block(v(-0.022, 0.58, -0.02), v(0.022, 0.63, 0.03), Metal, iron);
    }
    k.mesh()
}

/// What lies on the table of a stall by day, and the cloth over it by night.
pub(super) fn wares(t: &Thing, pattern: Pattern, open: bool) -> Mesh {
    let mut k = Kit::new(1., false, true);
    let roll = |a: i32, b: i32| kit::roll(t.seed, a, b);
    if open {
        spread(&mut k, t, pattern);
        return k.mesh();
    }
    let linen = Vec3::new(0.92, 0.84, 0.68) * (0.75 + 0.3 * roll(1, 5));
    k.sheet(
        [22, 12],
        Vec2::new(2.6, 1.7),
        |a, b| {
            // Over the edges it hangs down.
            let (x, z) = ((a - 0.5) * 2.86, (b - 0.5) * 1.62);
            let over = (x.abs() - 1.19).max(0.) + (z.abs() - 0.42).max(0.);
            let bump = 0.10 * ((a * 17.).sin() * (b * 5. + 1.).sin()).max(0.);
            let fold = 0.02 * ((a + b) * 46.).sin() * (over * 6.).min(1.);
            v(
                x.clamp(-1.21, 1.21) + fold,
                0.85 + bump * (1. - (over * 9.).min(1.)) - over * 1.05,
                z.clamp(-0.44, 0.44) + fold,
            )
        },
        Cloth,
        |_, b| linen * (0.85 + 0.15 * b),
    );
    k.mesh()
}

fn spread(k: &mut Kit, t: &Thing, pattern: Pattern) {
    let roll = |a: i32, b: i32| kit::roll(t.seed, a, b);
    let fruit = [
        Vec3::new(1.2, 0.30, 0.18),
        Vec3::new(1.2, 0.72, 0.2),
        Vec3::new(0.55, 0.85, 0.28),
        Vec3::new(0.75, 0.42, 0.62),
    ];
    for i in 0..5 {
        let c = v(-0.92 + 0.46 * i as f32, 0.83, 0.02);
        if roll(i, 3) < 0.30 {
            let (s, tone) = if pattern == Pattern::Grid {
                (Clay, Vec3::ONE)
            } else {
                (Clay, Vec3::new(0.7, 0.62, 0.55))
            };
            k.turned(
                c,
                &[
                    (0.08, 0.),
                    (0.14, 0.12),
                    (0.08, 0.26),
                    (0.10, 0.31),
                    (0.06, 0.31),
                    (0.02, 0.2),
                ],
                12,
                0.,
                s,
                tone,
            );
            continue;
        }
        k.turned(
            c,
            &[(0.15, 0.), (0.20, 0.12), (0.18, 0.12), (0.02, 0.05)],
            12,
            0.,
            Wattle,
            Vec3::ONE,
        );
        let tone = fruit[(roll(i, 4) * 3.99) as usize];
        for j in 0..7 {
            let a = j as f32 * TAU / 6.;
            let r = if j == 6 { 0. } else { 0.10 };
            let at = c + v(
                a.cos() * r,
                0.13 + if j == 6 { 0.05 } else { 0. },
                a.sin() * r,
            );
            k.stone(
                at,
                Vec3::splat(0.055),
                j as u64,
                Plaster,
                tone * (0.8 + 0.3 * roll(i * 7 + j, 5)),
            );
        }
    }
}

/// Three rows of greens in dark earth.
fn garden(k: &mut Kit, t: &Thing) {
    let roll = |a: i32, b: i32| kit::roll(t.seed, a, b);
    let kind = roll(1, 1);
    for row in 0..3 {
        let x = (row as f32 - 1.) * 0.85;
        k.sheet(
            [4, 8],
            Vec2::new(0.8, 2.6),
            |a, b| {
                v(
                    x + (a - 0.5) * 0.72,
                    0.16 * (a * PI).sin() - 0.02,
                    (0.5 - b) * 2.6,
                )
            },
            Earth,
            |_, _| Vec3::new(0.50, 0.42, 0.36),
        );
        for i in 0..6 {
            let at = v(
                x + 0.08 * (roll(row * 9 + i, 2) - 0.5),
                0.13,
                -1.1 + 0.44 * i as f32,
            );
            let size = 0.10 + 0.07 * roll(row * 9 + i, 3);
            let green = Vec3::new(0.34, 0.58, 0.20) * (0.7 + 0.5 * roll(row * 9 + i, 4));
            if kind < 0.5 {
                // Cabbages: leaves round a heart.
                k.stone(
                    at + Vec3::Y * size * 0.5,
                    Vec3::splat(size * 0.75),
                    i as u64,
                    Plaster,
                    green * 1.25,
                );
                for j in 0..5 {
                    let a = j as f32 * TAU / 5. + i as f32;
                    let d = v(a.cos(), 0., a.sin());
                    let side = d.cross(Vec3::Y);
                    k.sheet(
                        [2, 3],
                        Vec2::splat(0.2),
                        |a, b| {
                            let w = (b * PI * 0.8 + 0.4).sin() * size * 0.9;
                            at + d * size * 1.7 * b
                                + Vec3::Y * size * (0.2 + b * 0.9 - b * b * 0.6)
                                + side * (a * 2. - 1.) * w
                        },
                        Plaster,
                        |_, b| green * (0.7 + 0.4 * b),
                    );
                }
            } else {
                for j in 0..5 {
                    let a = roll(i * 5 + j, row + 5) * TAU;
                    let d = v(a.cos(), 0., a.sin());
                    let side = d.cross(Vec3::Y) * 0.022;
                    let h = 0.28 + 0.3 * roll(i * 5 + j, row + 9);
                    k.sheet(
                        [1, 3],
                        Vec2::new(0.05, 0.4),
                        |a, b| {
                            at + d * 0.17 * b * b
                                + Vec3::Y * h * b
                                + side * (a * 2. - 1.) * (1.05 - b)
                        },
                        Plaster,
                        |_, b| green * (0.6 + 0.6 * b),
                    );
                }
            }
        }
    }
}

/// A town is seen from one end to the other: half of the mist of open country.
pub(super) fn clear_air(
    village: Res<Village>,
    mut fog: Query<&mut DistanceFog, water_view::mirror::MainCamera>,
    mut last: Local<f32>,
) {
    if village.town.is_none() || crate::country::now().is_some() {
        return;
    }
    for mut fog in &mut fog {
        // Not twice, should the sky have left it as it was.
        if let FogFalloff::ExponentialSquared { density } = fog.falloff
            && density != *last
        {
            *last = density * 0.55;
            fog.falloff = FogFalloff::ExponentialSquared { density: *last };
        }
    }
}

/// `;` goes on to the next age, `'` to another world of the same age.
pub(super) fn travel(
    keys: Res<ButtonInput<KeyCode>>,
    roster: Option<Res<roster::Roster>>,
    planner: Res<Planner>,
    creation: Option<ResMut<creation::Creation>>,
) {
    let on = keys.just_pressed(KeyCode::Semicolon);
    if !(on || keys.just_pressed(KeyCode::Quote)) || planner.open || !wanted() {
        return;
    }
    let (Some(roster), Some(mut creation)) = (roster, creation) else {
        return;
    };
    if creation.open {
        return;
    }
    let era = if on { next_age(roster.era) } else { roster.era };
    let seed = new_seed(None, None);
    println!("Debug 005 | Kota {era:?} | --seed {seed}");
    creation.go(seed, era);
}

fn next_age(now: Era) -> Era {
    AGES.into_iter().find(|e| *e > now).unwrap_or(AGES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_lens_goes_through_the_town_wall() {
        let stretch = |a, b, gate| chronicles_build::town::Stretch { a, b, gate };
        let mut town = chronicles_build::town::lay_out(
            3,
            chronicles_mind::era::Era::Medieval,
            chronicles_mind::culture::CultureKey::RiverCurrent,
            &|_, _| Some(1.),
        );
        town.wall = vec![
            stretch([-10., 5.], [0., 5.], false),
            stretch([0., 5.], [4., 5.], true),
        ];
        town.towers = vec![[20., 5.]];
        let far = |a: [f32; 2], b: [f32; 2]| unwalled(&town, [a.into(), b.into()], 0.2);
        let share = far([-5., 0.], [-5., 10.]);
        assert!((0.36..0.42).contains(&share), "{share}");
        assert_eq!(far([2., 0.], [2., 10.]), 1., "the gate is open");
        assert_eq!(far([-5., 0.], [-5., 3.]), 1., "it is not reached");
        assert_eq!(far([-5., 6.5], [-5., 12.]), 1., "it is behind");
        assert!(far([20., 0.], [20., 10.]) < 0.3);
    }

    #[test]
    fn worlds_have_room_and_ages_go_round() {
        let t = std::time::Instant::now();
        // As many worlds as are looked through for a new town.
        let mut rooms: Vec<_> = (1..25_u64)
            .map(|k| room_for(k * 0x11_9E37_79B9 % (1 << 47)))
            .collect();
        rooms.sort_by(f32::total_cmp);
        println!("room {rooms:?} in {:?}", t.elapsed());
        assert!(rooms[23] > 0.7, "{rooms:?}");
        assert_eq!(
            AGES.map(next_age),
            [Era::Classical, Era::Medieval, Era::Paleolithic]
        );
    }

    /// The opening screen offers every age, and any number as a seed.
    #[test]
    fn a_town_wall_opens_for_rivers_and_not_for_ditches() {
        for seed in [3_261_732_030_123_081_805, 3_265_391_204_820_320_333] {
            terrain::elsewhere(Some(seed));
            let (town, _) = again(seed, Era::Medieval, CultureKey::NorthernMist);
            assert!(town.wall.len() > 20, "{}", town.wall.len());
            for w in town.wall.windows(2) {
                let hole = Vec2::from(w[0].b).distance(w[1].a.into());
                assert!(
                    !(0.1..5.).contains(&hole),
                    "{seed}: {hole} m at {:?}",
                    w[0].b
                );
            }
        }
        terrain::elsewhere(None);
    }

    #[test]
    fn every_age_and_every_land_gets_a_place_to_live() {
        for era in Era::ALL {
            let (r, _, _, v, _) =
                roster::build_procedural_world_with_options(roster::WorldOptions {
                    seed: profile::SEED,
                    era,
                    culture: None,
                    resident_count: 16,
                    player_name: None,
                    player_male: None,
                    city: true,
                });
            println!("{era:?}: {} houses", v.ledger.len());
            assert!(v.ledger.len() >= 16, "{era:?}: {}", v.ledger.len());
            assert!(r.entries.iter().skip(1).all(|e| e.home_building.is_some()));
        }
        roster::Roster::classic().activate();
        let culture = CultureKey::RiverCurrent;
        for seed in (1..13_u64).map(|k| k * 0x11_9E37_79B9 % (1 << 47)) {
            let region = terrain::Region(seed);
            let town = chronicles_build::town::lay_out(seed, Era::Medieval, culture, &|x, z| {
                ground(region, x, z)
            });
            println!("room {:.2}: {} houses", room_for(seed), town.houses.len());
        }
    }

    #[test]
    fn trees_boulders_and_a_cave_lie_within_a_walk_of_the_town() {
        use chronicles_core::harvest::Source;
        for era in AGES {
            let (_, _, c, v, _) =
                roster::build_procedural_world_with_options(roster::WorldOptions {
                    seed: profile::SEED,
                    era,
                    culture: None,
                    resident_count: 8,
                    player_name: None,
                    player_male: None,
                    city: true,
                });
            assert!(v.town.is_some());
            let near = |of: Source, far: i64| {
                c.sites
                    .iter()
                    .filter(|n| n.source == of && !c.removed.contains(n))
                    .filter(|n| {
                        let p = n.position();
                        i64::from(p.x).pow(2) + i64::from(p.z).pow(2) < (far * 10).pow(2)
                    })
                    .count()
            };
            let (trees, rocks) = (near(Source::Tree, 90), near(Source::Boulder, 90));
            let mouth = crate::cave::nearby(GroundPoint { x: 0, z: 0 });
            println!("{era:?}: {trees} trees, {rocks} boulders within 90 m");
            assert!(trees >= 20 && rocks >= 3, "{era:?}: {trees} {rocks}");
            assert!(mouth.is_some(), "no cave to go to");
        }
        roster::Roster::classic().activate();
    }

    #[test]
    fn a_town_stands_on_cleared_ground_and_its_people_can_walk() {
        // Other worlds would disturb the tests that run beside this one.
        let seed = profile::SEED;
        for era in AGES {
            let (r, eng, c, v, _) =
                roster::build_procedural_world_with_options(roster::WorldOptions {
                    seed,
                    era,
                    culture: None,
                    resident_count: 24,
                    player_name: None,
                    player_male: None,
                    city: true,
                });
            let town = v.town.clone().expect("a town");
            println!(
                "{era:?}: {} houses, {} walls, {} floors",
                town.houses.len(),
                c.building_obstacles.len(),
                c.building_floors.len()
            );
            assert!(town.houses.len() >= 24, "{era:?}: {}", town.houses.len());
            assert_eq!(v.ledger.len(), town.houses.len());
            for e in &r.entries {
                let p = eng.world().spatial_state(&e.id).unwrap().position();
                assert!(c.area.open(p), "{} stands in something", e.name);
            }
            for h in &town.houses {
                let rect = h.footprint_rect(0).unwrap();
                assert!(!c.sites.iter().any(|id| rect.contains(id.position())));
            }
            // Flax grows on meadows and not between the setts.
            let wild = (-15..15).flat_map(|i| (-15..15).map(move |j| (i, j)));
            for p in wild.filter_map(|(i, j)| materials::patch(&c, i, j)) {
                let at = (p.x.div_euclid(10), p.z.div_euclid(10));
                assert!(!c.paving.0.contains(&at), "{era:?}: {p:?} in a street");
            }
            // On foot one gets everywhere from the square.
            let mut seen = BTreeSet::new();
            let mut next = vec![
                eng.world()
                    .spatial_state(&r.entries[0].id)
                    .unwrap()
                    .position(),
            ];
            while let Some(p) = next.pop() {
                for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
                    let q = GroundPoint {
                        x: p.x + dx,
                        z: p.z + dz,
                    };
                    let half = GroundPoint {
                        x: p.x + dx / 2,
                        z: p.z + dz / 2,
                    };
                    if q.x.abs().max(q.z.abs()) < 640
                        && c.area.open(q)
                        && c.area.open(half)
                        && seen.insert((q.x, q.z))
                    {
                        next.push(q);
                    }
                }
            }
            let there = |p: GroundPoint| {
                (-1..=1).any(|x| (-1..=1).any(|z| seen.contains(&(p.x + x, p.z + z))))
            };
            let shut: Vec<_> = town
                .houses
                .iter()
                .filter(|h| !h.interior_walk_points().iter().any(|p| there(*p)))
                .map(|h| (h.name.clone(), h.origin))
                .collect();
            println!(
                "{era:?}: {} of {} houses cannot be entered: {shut:?}",
                shut.len(),
                town.houses.len()
            );
            assert!(shut.is_empty(), "{shut:?}");
            let near: Vec<_> = town.houses.iter().take(12).collect();
            let open = near
                .iter()
                .filter(|h| {
                    h.exterior_entries()
                        .iter()
                        .any(|e| c.area.open(h.cell_center(e.outside.0, e.outside.1)))
                })
                .count();
            assert!(open >= 11, "{era:?}: only {open} doors are free");
            let mut k = Kit::new(1., false, true);
            pave(&mut k, &town, &c.earth, (0, 0));
            stand(&mut k, &town, &|u, v| c.earth.height(u, v), (0, 0));
            let n = k.mesh().count_vertices();
            println!("{era:?}: {n} vertices in one square");
            assert!((500..140_000).contains(&n), "{n}");
        }
    }
}
