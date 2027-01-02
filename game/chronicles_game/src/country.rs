//! The country round a town: open fields and meadows where the forest was
//! cleared, and roads through what is left of it to the places next to it.
//! All of it follows from the seed and the age, and nothing of it is saved.
//! Worlds from before `realm` have none, so their woods stay as they were.
//!
//! The town where a world begins has one, and so has every other place on the
//! map; those are laid out when somebody comes near. Points are measured from
//! the middle of the place, or a metre would be lost far round the world.
use super::*;
use chronicles_build::Facing;
use chronicles_build::town::{Pattern, Thing, ThingKind, Town, plan};
use chronicles_core::{GroundPoint, WalkRect};
use chronicles_mind::culture::{CULTURES, CultureKey};
use chronicles_mind::{era::Era, standing::Standing};
use planet::home;
use planet::plates::{City, Plates};
use realm::Belt;
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use terrain::{Region, land, smooth};

/// Nothing is laid out farther from the middle than this, in metres.
pub const FAR: i32 = 768;
/// What is known of the land is kept by the square, this many metres wide.
const CELL: i32 = 4;
const SIDE: i32 = 2 * FAR / CELL + 1;
/// Half the width of a road.
pub const ROAD: f32 = 1.9;
/// The way from one place to the next is sought in steps of this length.
const STEP: i32 = 8;
/// How far a place may move from where the map has it, to lie on good land.
pub(super) const STRAY: i32 = 1400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crop {
    Wheat,
    Barley,
    Sprouts,
    Fallow,
    Stubble,
    Cabbage,
    Flax,
    /// Under water, with young plants in it.
    Paddy,
    /// The same some months later.
    Rice,
    Millet,
    Vine,
    Hay,
    Pasture,
}
use Crop::*;

impl Crop {
    /// The colour of the ground with it seen from some way off.
    fn pigment(self) -> Vec3 {
        match self {
            Wheat => Vec3::new(0.60, 0.42, 0.12),
            Barley => Vec3::new(0.42, 0.45, 0.13),
            Sprouts => Vec3::new(0.15, 0.32, 0.07),
            Fallow => Vec3::new(0.21, 0.135, 0.078),
            Stubble => Vec3::new(0.50, 0.39, 0.19),
            Cabbage => Vec3::new(0.15, 0.24, 0.10),
            Flax => Vec3::new(0.17, 0.27, 0.20),
            Paddy => Vec3::new(0.095, 0.175, 0.125),
            Rice => Vec3::new(0.36, 0.42, 0.085),
            Millet => Vec3::new(0.46, 0.36, 0.12),
            Vine => Vec3::new(0.27, 0.24, 0.12),
            Hay => Vec3::new(0.40, 0.42, 0.13),
            Pasture => Vec3::new(0.23, 0.38, 0.09),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Land {
    /// As it grows by itself.
    Wild,
    Meadow,
    /// How far from its middle, in metres.
    Road(f32),
    /// The grass between two fields.
    Baulk,
    Field(Plot),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub crop: Crop,
    /// Metres along the furrows, and across them from the edge of the strip.
    pub along: f32,
    pub across: f32,
    pub width: f32,
    /// Which way the furrows run.
    pub dir: Vec2,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    /// How much of the forest is gone, how much of it is farmed, and whether
    /// a plough could go there; each out of 255.
    open: u8,
    farm: u8,
    level: u8,
}

/// A place at the end of a road.
#[derive(Clone, Debug)]
pub struct Neighbour {
    pub at: IVec2,
    pub town: Town,
}

type MarketRoads = BTreeMap<[i32; 2], Option<Arc<chronicles_sim::caravan::Passage>>>;

pub struct Country {
    seed: u64,
    /// Which one of the places on the map, if it is not the first.
    city: Option<usize>,
    /// Where in the world it is.
    pub middle: IVec2,
    /// What its fields and groves are thrown with.
    own: Region,
    era: Era,
    culture: CultureKey,
    belt: Belt,
    cells: Vec<Cell>,
    /// Which pieces of which road come near a square of 32 metres.
    near: BTreeMap<(i32, i32), Vec<(Vec2, Vec2)>>,
    pub neighbours: Vec<Neighbour>,
    /// Connected market roads only, in the same order as the home gates.
    pub trade_roads: Vec<chronicles_sim::caravan::Passage>,
    pub exits: Vec<Vec2>,
    /// Metres from the middle of the town at home to its farthest wall.
    pub reach: f32,
    // Reuse the remote gate and sampled route, including impassable routes.
    // Each country's lifetime already follows the seed, era and culture.
    far_roads: Mutex<MarketRoads>,
    pub things: Vec<Thing>,
    /// What one can not walk through, by squares of eight metres.
    solid: BTreeMap<(i32, i32), Vec<WalkRect>>,
}

type Kept = Vec<Arc<Country>>;
thread_local! {
    static LOCAL: std::cell::RefCell<Kept> = const { std::cell::RefCell::new(Vec::new()) };
}
static SHARED: RwLock<Kept> = RwLock::new(Vec::new());
/// Only one is laid out at a time, and whoever wants the same one waits.
static BUSY: Mutex<()> = Mutex::new(());
/// As many places are kept as one can have seen in one walk.
const KEPT: usize = 4;
static ERA: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const ERAS: [Era; 10] = [
    Era::Paleolithic,
    Era::Neolithic,
    Era::BronzeAge,
    Era::IronAge,
    Era::AxialAge,
    Era::Classical,
    Era::Medieval,
    Era::Renaissance,
    Era::Industrial,
    Era::Modern,
];

/// The age decides what is farmed, and how large its towns are.
pub fn enter(era: Era, culture: CultureKey) {
    let k = ERAS.iter().position(|e| *e == era).unwrap_or(0);
    let c = CULTURES.iter().position(|c| c.key == culture).unwrap_or(0);
    #[cfg(test)]
    tests::AGE.set(Some((era, culture)));
    ERA.store((k + 16 * c) as u8, std::sync::atomic::Ordering::Release);
}

fn age() -> (Era, CultureKey) {
    #[cfg(test)]
    if let Some(a) = tests::AGE.get() {
        return a;
    }
    let k = ERA.load(std::sync::atomic::Ordering::Acquire) as usize;
    (ERAS[k % 16], CULTURES[k / 16].key)
}

/// The one asked for, if somebody has laid it out before.
fn known(city: Option<usize>) -> Option<Arc<Country>> {
    let seed = land().0;
    let (era, culture) = age();
    let fits = |c: &&Arc<Country>| {
        c.seed == seed && c.city == city && c.era == era && (city.is_some() || c.culture == culture)
    };
    if let Some(c) = LOCAL.with_borrow(|c| c.iter().find(fits).cloned()) {
        return Some(c);
    }
    let all = SHARED.read().unwrap_or_else(PoisonError::into_inner);
    let c = all.iter().find(fits).cloned()?;
    LOCAL.with_borrow_mut(|l| {
        l.truncate(KEPT - 1);
        l.insert(0, c.clone());
    });
    Some(c)
}

fn get(city: Option<usize>) -> Option<Arc<Country>> {
    let realm = realm::read(land().0)?;
    if let Some(c) = known(city) {
        return Some(c);
    }
    // Threads of its own do the work. One of the shared ones might pick up a
    // tile in the meantime that waits for this very place.
    let _busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(c) = known(city) {
        return Some(c);
    }
    let seed = land().0;
    let (era, culture) = age();
    let c = Arc::new(match city {
        None => Country::new(seed, era, culture, realm, None),
        Some(k) => {
            let c = plates()?.cities().get(k)?;
            let realm = realm::Realm {
                standing: c.standing,
                belt: c.belt,
            };
            Country::new(seed, era, c.culture, realm, Some((k, c)))
        }
    });
    let mut all = SHARED.write().unwrap_or_else(PoisonError::into_inner);
    // The town where the world began is never let go for another place.
    if all.len() >= KEPT {
        let old = all.iter().rposition(|c| c.city.is_some() || c.seed != seed);
        all.remove(old.unwrap_or(KEPT - 1));
    }
    all.insert(0, c.clone());
    Some(c)
}

fn plates() -> Option<&'static Plates> {
    planet::continents::current(land()).plates
}

/// The country round the town where the world began.
pub fn now() -> Option<Arc<Country>> {
    get(None)
}

/// Only the selected city needs a full plan. Run on a worker, never from
/// pointer motion. The cartographic point can be up to STRAY metres away.
pub(crate) fn survey_city(seed: u64, index: usize) -> Option<IVec2> {
    if land().0 != seed {
        return None;
    }
    get(Some(index))
        .filter(|c| c.seed == seed)
        .map(|c| c.middle)
}

/// The country a point of the world belongs to. Out in the wilds it is the
/// first one, which knows where the forest has holes.
pub fn at(g: IVec2) -> Option<Arc<Country>> {
    let far = || {
        let c = get(Some(plates()?.about(g)?))?;
        (c.own(g).abs().max_element() < FAR as f32).then_some(c)
    };
    far().or_else(now)
}

/// The same for whoever can not wait: the place nearby is laid out by the
/// time one gets there.
pub fn soon(g: IVec2) -> Option<Arc<Country>> {
    let Some(k) = plates().and_then(|p| p.about(g)) else {
        return now().filter(|c| c.own(g).length() < 3000.);
    };
    let ready = known(Some(k));
    if ready.is_none() {
        let mut wanted = WANTED.lock().unwrap_or_else(PoisonError::into_inner);
        if *wanted != Some((land().0, k)) {
            *wanted = Some((land().0, k));
            bevy::tasks::AsyncComputeTaskPool::get()
                .spawn(async move { drop(get(Some(k))) })
                .detach();
        }
    }
    ready
}
static WANTED: Mutex<Option<(u64, usize)>> = Mutex::new(None);

// Resolve the same entrance as gate() without building the distant town,
// its meshes, all its farms and its roads. Only used when planning a journey.
pub(super) fn trade_gate(k: usize, city: &City) -> Option<GroundPoint> {
    let era = age().0;
    let centre = seat(city.at, Pattern::of(era).reach(city.standing) as f32);
    let gates = chronicles_build::town::gates(town_region(land().0, k).0, era, city.standing);
    let g = (Vec2::from(*gates.first()?) * 1.12).round().as_ivec2() + centre;
    Some(GroundPoint {
        x: planet::wrap(g.x) * 10,
        z: g.y * 10,
    })
}

fn town_region(seed: u64, k: usize) -> Region {
    Region(seed ^ (k as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 16)
}

/// Where one stands before the gate of a place on the map.
pub fn gate(city: usize) -> Option<GroundPoint> {
    let c = get(Some(city).filter(|k| *k < plates().map_or(0, |p| p.cities().len())))?;
    let town = &c.neighbours.last()?.town;
    let g = chronicles_build::town::gates(town.seed, c.era, town.standing);
    let g = (Vec2::from(*g.first()?) * 1.12).round().as_ivec2() + c.middle;
    Some(GroundPoint {
        x: planet::wrap(g.x) * 10,
        z: g.y * 10,
    })
}

/// Work through rows on a few threads that do nothing else.
fn rows<T: Sync, R: Send>(items: &[T], build: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let each = items.len().div_ceil(6).max(1);
    let build = &build;
    #[cfg(test)]
    let here = land().0;
    std::thread::scope(|s| {
        let all: Vec<_> = items
            .chunks(each)
            .map(|c| {
                s.spawn(move || {
                    #[cfg(test)]
                    terrain::elsewhere(Some(here));
                    c.iter().map(build).collect::<Vec<_>>()
                })
            })
            .collect();
        all.into_iter()
            .flat_map(|t| t.join().expect("a row of land"))
            .collect()
    })
}

/// The best land about a point on the map: level, dry and wide enough.
fn seat(about: IVec2, reach: f32) -> IVec2 {
    const STEP: i32 = 56;
    let n = STRAY / STEP;
    let lines: Vec<i32> = (-n..=n).collect();
    let high = rows(&lines, |&j| {
        lines
            .iter()
            .map(|&i| ground(about.x + i * STEP, about.y + j * STEP))
            .collect::<Vec<_>>()
    });
    let get = |i: i32, j: i32| *high.get((j + n) as usize)?.get((i + n) as usize)?;
    let good = |i: i32, j: i32| -> f32 {
        let Some(h) = get(i, j) else { return -1.2 };
        let rise = [(1, 0), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .map(|(a, b)| get(i + a, j + b).map_or(6., |k| (k - h).abs()))
            .fold(0., f32::max);
        1. - (rise / STEP as f32 / 0.09).powi(2).min(2.)
    };
    let wide = ((reach + 70.) / STEP as f32).ceil() as i32;
    let mut best = (f32::MIN, IVec2::ZERO);
    for j in -n + wide..=n - wide {
        for i in -n + wide..=n - wide {
            let mut sum = 0.;
            for b in -wide..=wide {
                for a in -wide..=wide {
                    if a * a + b * b <= wide * wide {
                        sum += good(i + a, j + b);
                    }
                }
            }
            let sum = sum / (wide * wide) as f32 - 0.01 * IVec2::new(i, j).as_vec2().length();
            if sum > best.0 {
                best = (sum, IVec2::new(i, j) * STEP);
            }
        }
    }
    let p = about + best.1;
    IVec2::new(planet::wrap(p.x), p.y)
}

/// The height of the land in the open, and whether water runs there.
fn ground(x: i32, z: i32) -> Option<f32> {
    let r = land();
    if home(x, z) {
        let (u, v) = (x as f32, z as f32);
        let h = r.vertex(x, z);
        let dry = h > terrain::WATER + 0.3
            && r.river_edge_dist(u, v) > 1.4
            && r.lake_distance(u, v) > 1.4
            && r.coast(u, v) > 5.;
        return dry.then_some(h);
    }
    let s = hydro::world::Epoch::default().at(x, z);
    (!s.channel && !s.site.ocean && s.site.bed > terrain::WATER + 0.5).then_some(s.site.bed)
}

fn to_line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
    p.distance(a + d * t)
}

impl Country {
    pub(super) fn market_road(
        &self,
        at: [i32; 2],
        plan: impl FnOnce() -> Option<chronicles_sim::caravan::Passage>,
    ) -> Option<Arc<chronicles_sim::caravan::Passage>> {
        let mut roads = self
            .far_roads
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        roads
            .entry(at)
            .or_insert_with(|| plan().map(Arc::new))
            .clone()
    }

    fn new(
        seed: u64,
        era: Era,
        culture: CultureKey,
        realm: realm::Realm,
        city: Option<(usize, &City)>,
    ) -> Self {
        let pattern = Pattern::of(era);
        let standing = realm.standing;
        let reach = pattern.reach(standing) as f32;
        let middle = city.map_or(IVec2::ZERO, |(_, c)| seat(c.at, reach));
        let own = city.map_or(land(), |(k, _)| town_region(seed, k));
        let ground = |x: i32, z: i32| ground(planet::wrap(middle.x + x), middle.y + z);
        // Heights by the step, for the ways and the fields.
        let n = FAR / STEP;
        let side = 2 * n + 1;
        let lines: Vec<i32> = (-n..=n).collect();
        let high: Vec<Option<f32>> = rows(&lines, |&j| {
            (-n..=n)
                .map(|i| ground(i * STEP, j * STEP))
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        let at = |i: i32, j: i32| ((j + n) * side + i + n) as usize;
        let steep = |i: i32, j: i32| -> f32 {
            let Some(h) = high[at(i, j)] else { return 9. };
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .filter(|&(a, b)| (i + a).abs().max((j + b).abs()) <= n)
                .map(|(a, b)| high[at(i + a, j + b)].map_or(9., |k| (k - h).abs() / STEP as f32))
                .fold(0., f32::max)
        };
        let slope: Vec<f32> = (0..side * side)
            .map(|k| steep(k % side - n, k / side - n))
            .collect();
        let gates: Vec<Vec2> = chronicles_build::town::gates(own.0, era, standing)
            .into_iter()
            .map(Vec2::from)
            .collect();
        let hash = |a: i32, b: i32, k: u64| own.hash(a, b, 0xC0_0000 + k);

        // Smaller places lie some way off, each in its own direction.
        let mut found: Vec<(IVec2, Standing)> = Vec::new();
        let count = 2 + standing as usize / 2;
        let turn = hash(1, 0, 1) * TAU;
        for k in 0..count {
            let mut best: Option<(f32, IVec2)> = None;
            for t in 0..40 {
                let a = turn + (k as f32 + 0.7 * (hash(k as i32, t, 2) - 0.5)) * TAU / count as f32;
                let r = 330. + 190. * hash(k as i32, t, 3);
                let p = (Vec2::from_angle(a) * r / STEP as f32).round().as_ivec2();
                let mut good = 0.;
                for i in -5..=5 {
                    for j in -5..=5 {
                        good += f32::from(u8::from(slope[at(p.x + i, p.y + j)] < 0.10));
                    }
                }
                let good = good / 121.;
                let apart = found
                    .iter()
                    .all(|q| (q.0 - p * STEP).as_vec2().length() > 230.);
                if apart && good > 0.62 && best.is_none_or(|b| good > b.0) {
                    best = Some((good, p * STEP));
                }
            }
            if let Some((_, at)) = best {
                // One place in three is as great as that of a lord may be.
                let less = if hash(k as i32, 0, 4) < 0.34 { 1 } else { 0 };
                let rank = (less + usize::from(standing > Standing::Town)).min(standing as usize);
                found.push((at, Standing::ALL[rank.min(2)]));
            }
        }
        let clime = realm.belt.clime();
        // Far from home the middle is a place like those at the ends.
        if city.is_some() {
            found.insert(0, (IVec2::ZERO, standing));
        }
        let mut neighbours: Vec<Neighbour> = rows(&found, |&(at, standing)| {
            let r = pattern.reach(standing);
            // Every other metre is near enough to keep out of the water.
            let n = r / 2 + 1;
            let side = 2 * n + 1;
            let land: Vec<_> = (0..side * side)
                .map(|k| ground(at.x + 2 * (k % side - n), at.y + 2 * (k / side - n)))
                .collect();
            let high = |x: i32, z: i32| {
                let (a, b) = (x.div_euclid(2), z.div_euclid(2));
                let of = |a: i32, b: i32| {
                    let inside = a.abs().max(b.abs()) <= n;
                    inside.then(|| land[((b + n) * side + a + n) as usize])?
                };
                of(a + x.rem_euclid(2), b + z.rem_euclid(2)).and(of(a, b))
            };
            let of = own.0 ^ (at.x as u32 as u64) << 20 ^ at.y as u32 as u64;
            let town = plan(of, era, culture, (standing, clime), &high);
            Neighbour { at, town }
        });

        let itself = city.is_some().then(|| neighbours.remove(0));

        // From every gate to the place it looks at, and from there on.
        let mut roads = Vec::new();
        let mut used = vec![false; (side * side) as usize];
        let inner = (reach - 3.) / STEP as f32;
        let entries = |q: &Neighbour| -> Vec<Vec2> {
            chronicles_build::town::gates(q.town.seed, era, q.town.standing)
                .into_iter()
                .map(|g| q.at.as_vec2() + Vec2::from(g))
                .collect()
        };
        let lived = |p: IVec2| {
            neighbours.iter().any(|q| {
                let d = (p * STEP - q.at).as_vec2().length();
                d < q.town.reach as f32 + 2.
            })
        };
        let mut connections = Vec::new();
        for g in &gates {
            let ahead = |q: &&Neighbour| {
                let d = q.at.as_vec2() - *g;
                d.length() * (1.6 - d.normalize_or_zero().dot(g.normalize_or_zero()))
            };
            let neighbour = neighbours
                .iter()
                .min_by(|a, b| ahead(a).total_cmp(&ahead(b)));
            let goal = neighbour.and_then(|q| {
                entries(q)
                    .into_iter()
                    .min_by(|a, b| a.distance(*g).total_cmp(&b.distance(*g)))
            });
            let start = (*g / STEP as f32).round().as_ivec2();
            // Out to the land beyond, if there is nobody.
            let to = goal.map(|g| (g / STEP as f32).round().as_ivec2());
            let way = way(own, start, to, &high, &slope, &mut used, |p| {
                p.as_vec2().length() < inner || Some(p) != to && lived(p)
            });
            if let Some(mut way) = way {
                way[0] = *g;
                if let Some(g) = goal {
                    *way.last_mut().unwrap() = g;
                    if city.is_none()
                        && let Some(q) = neighbour
                    {
                        connections.push((roads.len(), q.at));
                    }
                }
                roads.push(way);
            }
        }
        for q in &neighbours {
            // The gate that looks away from the middle.
            let Some(g) = entries(q)
                .into_iter()
                .max_by(|a, b| a.length().total_cmp(&b.length()))
            else {
                continue;
            };
            let start = (g / STEP as f32).round().as_ivec2();
            let way = way(own, start, None, &high, &slope, &mut used, |p| {
                p.as_vec2().length() < inner + 20. || lived(p)
            });
            if let Some(mut way) = way {
                way[0] = g;
                roads.push(way);
            }
        }
        for r in &mut roads {
            for _ in 0..3 {
                let mut next = vec![r[0]];
                for w in r.windows(2) {
                    next.push(w[0].lerp(w[1], 0.25));
                    next.push(w[0].lerp(w[1], 0.75));
                }
                next.push(r[r.len() - 1]);
                *r = next;
            }
        }
        let mut near: BTreeMap<(i32, i32), Vec<(Vec2, Vec2)>> = BTreeMap::new();
        for w in roads.iter().flat_map(|r| r.windows(2)) {
            let (lo, hi) = (w[0].min(w[1]) - 40., w[0].max(w[1]) + 40.);
            for i in (lo.x / 32.).floor() as i32..=(hi.x / 32.).floor() as i32 {
                for j in (lo.y / 32.).floor() as i32..=(hi.y / 32.).floor() as i32 {
                    near.entry((i, j)).or_default().push((w[0], w[1]));
                }
            }
        }

        // Keep the centre lines that were actually laid down. The extra
        // smoothing samples are for the renderer, not extra movement ticks.
        let trade_roads = connections
            .into_iter()
            .filter_map(|(k, town)| {
                let line = &roads[k];
                let mut road = Vec::new();
                for &p in line {
                    let d = (p * 10.).round().as_ivec2();
                    let at = GroundPoint { x: d.x, z: d.y };
                    if road
                        .last()
                        .is_none_or(|prev: &GroundPoint| prev.distance_squared(at) >= 100)
                    {
                        road.push(at);
                    }
                }
                let end = (*line.last()? * 10.).round().as_ivec2();
                let end = GroundPoint { x: end.x, z: end.y };
                if road.last() != Some(&end) {
                    road.push(end);
                }
                (road.len() > 1).then_some(chronicles_sim::caravan::Passage {
                    market: GroundPoint {
                        x: town.x * 10,
                        z: town.y * 10,
                    },
                    road,
                })
            })
            .collect();
        let mut c = Self {
            far_roads: Mutex::default(),
            trade_roads,
            exits: gates,
            reach,
            seed,
            city: city.map(|c| c.0),
            middle,
            own,
            era,
            culture,
            belt: realm.belt,
            cells: Vec::new(),
            near,
            neighbours,
            things: Vec::new(),
            solid: BTreeMap::new(),
        };
        // How far the fields go: more people eat more.
        let wide = [95., 125., 150., 185., 215., 240.];
        let farms = match era {
            Era::Paleolithic => 0.,
            Era::Neolithic => 0.55,
            _ => 1.,
        };
        let square = pattern == Pattern::Grid;
        let mut places = vec![(Vec2::ZERO, reach, wide[standing as usize], square)];
        for q in &c.neighbours {
            let r = q.town.reach as f32;
            places.push((
                q.at.as_vec2(),
                r,
                0.72 * wide[q.town.standing as usize],
                square,
            ));
        }
        let lines: Vec<i32> = (0..SIDE).collect();
        c.cells = rows(&lines, |&j| {
            (0..SIDE)
                .map(|i| {
                    let p = Vec2::new((i * CELL - FAR) as f32, (j * CELL - FAR) as f32);
                    let (u, v) = (p / STEP as f32 + n as f32).into();
                    let k = |a: i32, b: i32| {
                        let (a, b) = ((u as i32 + a).min(side - 1), (v as i32 + b).min(side - 1));
                        slope[(b * side + a) as usize]
                    };
                    let s = k(0, 0).max(k(1, 0)).max(k(0, 1)).max(k(1, 1));
                    let level = 1. - smooth((s - 0.10) / 0.10);
                    let (mut open, mut farm) = (c.glade(p), 0_f32);
                    let bend = own.noise(p.x, p.y, 47., 0xC011) - 0.5;
                    for &(at, r, wide, square) in &places {
                        let d = p - at;
                        let round = d.length();
                        let edge = r + wide * (1. + 0.75 * bend);
                        open = open.max(1. - smooth((round - edge) / 22.));
                        let out = if square { d.abs().max_element() } else { round };
                        if out > r + 2. {
                            farm = farm.max(1. - smooth((round - edge + 34.) / 12.));
                        }
                    }
                    let inside = places.iter().any(|&(at, r, _, square)| {
                        let d = p - at;
                        (if square {
                            d.abs().max_element()
                        } else {
                            d.length()
                        }) <= r + 2.
                    });
                    if inside {
                        farm = 0.;
                    }
                    let road = c.road(p);
                    open = open.max(1. - smooth((road - 13. - 11. * bend) / 9.));
                    let byte = |v: f32| (v.clamp(0., 1.) * 255.) as u8;
                    Cell {
                        open: byte(open),
                        farm: byte(farm * farms),
                        level: byte(level),
                    }
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        c.neighbours.extend(itself);
        c.stock(reach, wide[standing as usize]);
        c.fence();
        c
    }

    /// Where a point of the world is, seen from the middle of the place.
    pub fn own(&self, g: IVec2) -> Vec2 {
        self.square(g).as_vec2()
    }

    fn square(&self, g: IVec2) -> IVec2 {
        IVec2::new(planet::wrap(g.x - self.middle.x), g.y - self.middle.y)
    }

    /// Forests have holes in them where the soil is thin or something burnt.
    fn glade(&self, p: Vec2) -> f32 {
        let r = land();
        // These are wide enough to be told apart anywhere on the globe, and
        // go on from the country of one place into the wilds beyond.
        let p = p + self.middle.as_vec2();
        let n = 0.7 * r.noise(p.x, p.y, 121., 0xC015) + 0.3 * r.noise(p.x, p.y, 37., 0xC016);
        smooth((n - 0.54) / 0.07)
    }

    fn ground(&self, x: i32, z: i32) -> Option<f32> {
        ground(planet::wrap(self.middle.x + x), self.middle.y + z)
    }

    pub fn pattern(&self) -> Pattern {
        Pattern::of(self.era)
    }

    /// Remember where the way is barred.
    fn fence(&mut self) {
        let mut all = self.of_things();
        for q in &self.neighbours {
            let by = |p: GroundPoint| GroundPoint {
                x: p.x + q.at.x * 10,
                z: p.z + q.at.y * 10,
            };
            let houses = q.town.houses.iter().filter_map(|h| h.footprint_rect(2));
            all.extend(
                q.town
                    .obstacles()
                    .into_iter()
                    .chain(houses)
                    .map(|r| WalkRect {
                        min: by(r.min),
                        max: by(r.max),
                    }),
            );
        }
        for r in all {
            for x in r.min.x.div_euclid(80)..=r.max.x.div_euclid(80) {
                for z in r.min.z.div_euclid(80)..=r.max.z.div_euclid(80) {
                    self.solid.entry((x, z)).or_default().push(r);
                }
            }
        }
    }

    fn of_things(&self) -> Vec<WalkRect> {
        self.things
            .iter()
            .map(|t| {
                let (a, b) = t.kind.half();
                let half = a.max(b) + 2;
                let p = t.at.map(|v| (v * 10.).round() as i32);
                WalkRect {
                    min: GroundPoint {
                        x: p[0] - half,
                        z: p[1] - half,
                    },
                    max: GroundPoint {
                        x: p[0] + half,
                        z: p[1] + half,
                    },
                }
            })
            .collect()
    }

    /// Project the nearby collision buckets into world decimetres for a
    /// walking party, using the same wrapped coordinates as blocked().
    pub(crate) fn obstacles_near(&self, p: GroundPoint, out: &mut Vec<WalkRect>) {
        let cell = IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10));
        let local = self.square(cell);
        if local.abs().max_element() > FAR + 200 {
            return;
        }
        let shift = (cell - local) * 10;
        let world = |q: GroundPoint| GroundPoint { x: q.x + shift.x, z: q.z + shift.y };
        let x = local.x.div_euclid(8);
        let z = local.y.div_euclid(8);
        for i in x-1..=x+1 {
            for j in z-1..=z+1 {
                if let Some(bucket) = self.solid.get(&(i, j)) {
                    out.extend(bucket.iter().map(|r| WalkRect { min: world(r.min), max: world(r.max) }));
                }
            }
        }
    }

    /// Whether a mill, a stack or somebody's wall stands there.
    pub fn blocked(&self, p: GroundPoint) -> bool {
        let m = self.middle;
        let c = self.square(IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10)));
        if c.abs().max_element() > FAR + 200 {
            return false;
        }
        let p = GroundPoint {
            x: c.x * 10 + p.x.rem_euclid(10),
            z: p.z - m.y * 10,
        };
        self.solid
            .get(&(p.x.div_euclid(80), p.z.div_euclid(80)))
            .is_some_and(|v| v.iter().any(|r| r.contains(p)))
    }

    /// What of it lies on the land round the town.
    pub fn near_home(&self) -> Vec<WalkRect> {
        let mut all = self.of_things();
        all.retain(|r| r.min.x.abs().max(r.min.z.abs()) <= terrain::LIMIT + 40);
        all
    }

    /// The land as it lies there before anybody digs.
    pub fn height(&self, p: Vec2) -> f32 {
        let c = p.floor();
        let (u, v) = (p - c).into();
        let at = |a: i32, b: i32| {
            let (x, z) = (c.x as i32 + a, c.y as i32 + b);
            let (x, z) = (planet::wrap(x + self.middle.x), z + self.middle.y);
            if home(x, z) {
                land().vertex(x, z)
            } else {
                planet::site(x, z).bed
            }
        };
        let north = at(0, 0) + (at(1, 0) - at(0, 0)) * u;
        let south = at(0, 1) + (at(1, 1) - at(0, 1)) * u;
        north + (south - north) * v
    }

    /// Mills where the wind is, and hay on the fields it came from.
    fn stock(&mut self, reach: f32, wide: f32) {
        let hash = |k: i32, s: u64| self.own.hash(k, 77, 0xC0_0100 + s);
        let mut mills = Vec::new();
        if matches!(self.era, Era::Medieval | Era::Renaissance) {
            for k in 0..60 {
                let a = hash(k, 1) * TAU;
                let p = Vec2::from_angle(a) * (reach + 14. + (wide * 0.6) * hash(k, 2));
                let (x, z) = (p.x.round() as i32, p.y.round() as i32);
                let high = |x: i32, z: i32| self.ground(x, z);
                let level = |d: IVec2| {
                    let (a, b) = (high(x, z), high(x + d.x, z + d.y));
                    a.zip(b).is_some_and(|(a, b)| (a - b).abs() < 0.5)
                };
                let apart = mills.iter().all(|q: &Vec2| q.distance(p) > 60.);
                if apart
                    && self.road(p) > 9.
                    && [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y].map(|d| level(d * 3)) == [true; 4]
                {
                    mills.push(p);
                    if mills.len() > self.neighbours.len() {
                        break;
                    }
                }
            }
        }
        let mut things: Vec<_> = mills
            .iter()
            .enumerate()
            .map(|(k, p)| Thing {
                kind: ThingKind::Windmill,
                at: (*p).into(),
                facing: Facing::South,
                seed: self.seed ^ k as u64,
            })
            .collect();
        let far = (reach + wide) as i32;
        for x in (-far..far).step_by(11) {
            for z in (-far..far).step_by(11) {
                let r = self.own.hash(x, z, 0xC0_0200);
                let p = Vec2::new(
                    x as f32 + 6. * self.own.hash(x, z, 0xC0_0201),
                    z as f32 + 6. * self.own.hash(x, z, 0xC0_0202),
                );
                let Land::Field(f) = self.at(p) else { continue };
                let hay = match f.crop {
                    Hay => 0.42,
                    Stubble => 0.30,
                    _ => 0.,
                };
                if r < hay
                    && f.across > 1.6
                    && f.width - f.across > 1.6
                    && mills.iter().all(|m| m.distance(p) > 8.)
                {
                    things.push(Thing {
                        kind: ThingKind::Haystack,
                        at: p.into(),
                        facing: Facing::South,
                        seed: self.seed ^ (x * 7919 + z) as u64,
                    });
                }
            }
        }
        self.things = things;
    }

    /// How far it is to the middle of the nearest road, up to 40 metres.
    pub fn road(&self, p: Vec2) -> f32 {
        let key = ((p.x / 32.).floor() as i32, (p.y / 32.).floor() as i32);
        self.near.get(&key).map_or(99., |v| {
            v.iter().map(|&(a, b)| to_line(p, a, b)).fold(99., f32::min)
        })
    }

    fn cell(&self, p: Vec2) -> Option<[f32; 3]> {
        let q = (p + FAR as f32) / CELL as f32;
        let (i, j) = (q.x.floor() as i32, q.y.floor() as i32);
        if i.min(j) < 0 || i.max(j) >= SIDE - 1 {
            return None;
        }
        let (u, v) = (q.x - i as f32, q.y - j as f32);
        let at = |a: i32, b: i32| {
            let c = self.cells[((j + b) * SIDE + i + a) as usize];
            Vec3::new(f32::from(c.open), f32::from(c.farm), f32::from(c.level)) / 255.
        };
        let north = at(0, 0).lerp(at(1, 0), u);
        Some(north.lerp(at(0, 1).lerp(at(1, 1), u), v).to_array())
    }

    /// How much of the forest is gone, from 0 to 1.
    pub fn open(&self, p: Vec2) -> f32 {
        self.cell(p).map_or_else(|| self.glade(p), |c| c[0])
    }

    /// Whether it lies among the houses of another place.
    fn settled(&self, p: Vec2) -> bool {
        self.neighbours.iter().any(|q| {
            let d = p - q.at.as_vec2();
            d.length() < q.town.reach as f32 + 2.
        })
    }

    /// Whether something tall stays where it would grow. `luck` is its own.
    pub fn keeps(&self, p: Vec2, luck: f32) -> bool {
        let open = self.open(p);
        if open < 0.02 {
            return true;
        }
        let mill = |t: &Thing| {
            t.kind == ThingKind::Windmill && Vec2::from(t.at).distance_squared(p) < 100.
        };
        if self.things.iter().any(mill) || self.settled(p) {
            return false;
        }
        match self.at(p) {
            Land::Road(_) => false,
            Land::Field(f) => f.crop == Pasture && luck < 0.05,
            // Hedges, and a tree here and there to lie under.
            Land::Baulk => luck < 0.30,
            Land::Meadow | Land::Wild => {
                let grove = self.own.noise(p.x, p.y, 29., 0xC012);
                let few = 0.05 + 0.75 * smooth((grove - 0.74) / 0.08);
                luck < (1. - open).max(few)
            }
        }
    }

    /// Whether a tile has anything on it that is lost in the colour of its
    /// corners. Far tiles are drawn finer there, and so are their neighbours
    /// along the edge between them, so this must not depend on the eye.
    pub fn worked(&self, corner: IVec2) -> bool {
        const SIDE: f32 = terrain::SIDE as f32;
        let corner = self.own(corner);
        let mid = corner + SIDE / 2.;
        if mid.abs().max_element() > 620. {
            return false;
        }
        let farmed = [0., 0.5, 1.].iter().any(|a| {
            [0., 0.5, 1.].iter().any(|b| {
                let p = corner + Vec2::new(*a, *b) * SIDE;
                self.cell(p).is_some_and(|c| c[0] > 0.5 && c[1] > 0.5)
            })
        });
        farmed || self.road(mid) < SIDE * 0.71 + ROAD
    }

    pub fn at(&self, p: Vec2) -> Land {
        let Some([open, farm, level]) = self.cell(p) else {
            return if self.glade(p) > 0.5 {
                Land::Meadow
            } else {
                Land::Wild
            };
        };
        if open > 0.5 {
            let street = |q: &Neighbour| {
                let d = (p - q.at.as_vec2()).floor().as_ivec2();
                d.abs().max_element() <= q.town.reach && q.town.way_at(d.x, d.y).is_some()
            };
            if self.neighbours.iter().any(street) {
                return Land::Road(0.);
            }
            let road = self.road(p);
            if road < ROAD {
                return Land::Road(road);
            }
            if farm > 0.5 && level > 0.75 && road > ROAD + 1.3 {
                return self.field(p);
            }
            return Land::Meadow;
        }
        Land::Wild
    }

    /// The plough went to and fro in furlongs, each lying another way.
    fn field(&self, p: Vec2) -> Land {
        const WIDE: f32 = 58.;
        let hash = |c: IVec2, k: u64| self.own.hash(c.x, c.y, 0xC0_0300 + k);
        let base = (p / WIDE).floor().as_ivec2();
        let (mut first, mut second) = ((f32::MAX, IVec2::ZERO, Vec2::ZERO), f32::MAX);
        for i in -1..=1 {
            for j in -1..=1 {
                let c = base + IVec2::new(i, j);
                let q = (c.as_vec2() + 0.14 + 0.72 * Vec2::new(hash(c, 0), hash(c, 1))) * WIDE;
                let d = p.distance(q);
                if d < first.0 {
                    second = first.0;
                    first = (d, c, q);
                } else if d < second {
                    second = d;
                }
            }
        }
        if second - first.0 < 2.6 {
            return Land::Baulk;
        }
        let (_, c, q) = first;
        let quarter = if hash(c, 2) < 0.5 { 0. } else { TAU / 4. };
        let turn = q.to_angle() + quarter + 0.5 * (hash(c, 3) - 0.5);
        let d = Vec2::from_angle(-turn).rotate(p - q);
        let dir = Vec2::from_angle(turn);
        let wet = matches!(self.belt, Belt::Monsoon);
        let kind = hash(c, 4);
        // Beasts have to graze somewhere as well.
        let grazed = match self.belt {
            Belt::Boreal => 0.40,
            Belt::Savanna => 0.34,
            Belt::Monsoon => 0.08,
            _ => 0.20,
        };
        if kind < grazed {
            return Land::Field(Plot {
                crop: if hash(c, 5) < 0.45 { Hay } else { Pasture },
                along: d.x,
                across: 8.,
                width: 16.,
                dir,
            });
        }
        // Between two paddies runs a bank all the way round.
        let (width, long) = if wet {
            (9. + 4. * hash(c, 6), 15. + 8. * hash(c, 7))
        } else {
            (6. + 3. * hash(c, 6), 1000.)
        };
        let strip = (d.y / width).floor();
        let across = d.y - strip * width;
        let part = (d.x / long).floor();
        let along = d.x - part * long;
        if wet && (across < 0.8 || along < 0.8) {
            return Land::Baulk;
        }
        let own = self.own.hash(
            c.x * 4099 + strip as i32,
            c.y * 4099 + part as i32,
            0xC0_0400,
        );
        let of: &[Crop] = match self.belt {
            Belt::Boreal => &[Barley, Barley, Fallow, Sprouts, Cabbage, Stubble],
            Belt::Temperate => &[
                Wheat, Wheat, Barley, Fallow, Sprouts, Cabbage, Wheat, Flax, Stubble,
            ],
            Belt::Mediterranean if hash(c, 8) < 0.36 => &[Vine],
            Belt::Mediterranean => &[Wheat, Wheat, Stubble, Fallow, Barley],
            Belt::Savanna => &[Millet, Millet, Fallow, Stubble, Millet],
            // A valley is planted at one time, but not every paddy.
            Belt::Monsoon if hash(c, 8) < 0.45 => &[Paddy, Paddy, Paddy, Sprouts, Rice],
            Belt::Monsoon => &[Rice, Rice, Rice, Paddy, Stubble],
        };
        Land::Field(Plot {
            crop: of[(own * of.len() as f32) as usize % of.len()],
            along,
            across,
            width,
            dir,
        })
    }

    /// The ground as people left it, instead of what grew there. `pitch` is
    /// how far apart the points are that ask.
    pub fn tint(&self, p: Vec2, wild: Vec3, meadow: Vec3, pitch: i32) -> Vec3 {
        let open = self.open(p);
        if open < 0.02 {
            return wild;
        }
        let r = self.own;
        let patch = r.noise(p.x, p.y, 13., 0xC013);
        let small = r.noise(p.x, p.y, 2.7, 0xC014);
        let green =
            meadow.lerp(Vec3::new(0.24, 0.40, 0.085), 0.45) * (0.66 + 0.34 * patch + 0.20 * small);
        let green = green.lerp(
            Vec3::new(0.44, 0.41, 0.15),
            0.32 * smooth((patch - 0.5) * 3.),
        );
        let kind = self.at(p);
        let here = match kind {
            Land::Wild => return wild.lerp(green, open),
            Land::Meadow => green,
            Land::Baulk => green * 0.86,
            Land::Road(d) => {
                let rut = (1. - ((d - 0.85).abs() / 0.45).min(1.)) * 0.22;
                Vec3::new(0.37, 0.275, 0.165) * (0.82 + 0.30 * small - rut)
            }
            Land::Field(f) => {
                let edge = f.across.min(f.width - f.across);
                let furrow = if pitch < 2 {
                    0.62 + 0.38 * smooth(edge / 0.9)
                } else {
                    0.96
                };
                let own = f.crop.pigment() * (0.80 + 0.26 * patch + 0.14 * small);
                if matches!(f.crop, Pasture | Hay) {
                    green.lerp(own, 0.6)
                } else {
                    own * furrow
                }
            }
        };
        // Vertex light in this palette is a little darker than the crops.
        wild.lerp(here, smooth((open - 0.1) / 0.5))
    }
}

/// Where the forest was cut or never stood, nothing tall keeps growing.
pub fn cleared(id: chronicles_core::harvest::NodeId) -> bool {
    let g = IVec2::new(id.x.div_euclid(10), id.z.div_euclid(10));
    at(g).is_some_and(|c| {
        let part = Vec2::new(id.x.rem_euclid(10) as f32, id.z.rem_euclid(10) as f32) / 10.;
        let p = c.own(g) + part;
        !c.keeps(p, land().hash(id.x, id.z, 0xC0_0500))
    })
}

/// The easiest way over the land from one step of the grid to another, or to
/// its rim. It joins what others have trodden before.
fn way(
    own: Region,
    start: IVec2,
    goal: Option<IVec2>,
    high: &[Option<f32>],
    slope: &[f32],
    used: &mut [bool],
    shut: impl Fn(IVec2) -> bool,
) -> Option<Vec<Vec2>> {
    use std::cmp::Reverse;
    let n = FAR / STEP;
    let side = 2 * n + 1;
    let at = |p: IVec2| ((p.y + n) * side + p.x + n) as usize;
    let left = |p: IVec2| match goal {
        Some(g) => (g - p).as_vec2().length(),
        None => (n - p.abs().max_element()) as f32,
    };
    let mut cost = vec![f32::MAX; high.len()];
    let mut from = vec![usize::MAX; high.len()];
    let mut next = std::collections::BinaryHeap::new();
    cost[at(start)] = 0.;
    next.push((Reverse((left(start) * 64.) as i64), at(start)));
    let mut end = None;
    while let Some((_, k)) = next.pop() {
        let p = IVec2::new(k as i32 % side - n, k as i32 / side - n);
        if left(p) < 0.5 {
            end = Some(k);
            break;
        }
        for d in [
            IVec2::X,
            IVec2::Y,
            -IVec2::X,
            -IVec2::Y,
            IVec2::ONE,
            -IVec2::ONE,
            IVec2::new(1, -1),
            IVec2::new(-1, 1),
        ] {
            let q = p + d;
            if q.abs().max_element() > n || shut(q) && q != start {
                continue;
            }
            let i = at(q);
            // Through water only where it can not be helped.
            let hard = if high[i].is_none() {
                26.
            } else {
                1. + 60. * slope[i].min(0.6).powi(2) + 9. * slope[i].min(0.6)
            };
            let bend = 1. + 0.55 * own.noise(q.x as f32, q.y as f32, 7., 0xC017);
            let easy = if used[i] { 0.42 } else { bend };
            let c = cost[k] + d.as_vec2().length() * hard * easy;
            if c < cost[i] {
                cost[i] = c;
                from[i] = k;
                next.push((Reverse(((c + 0.42 * left(q)) * 64.) as i64), i));
            }
        }
    }
    let mut k = end?;
    let mut out = Vec::new();
    while k != usize::MAX {
        used[k] = true;
        let p = IVec2::new(k as i32 % side - n, k as i32 / side - n);
        out.push((p * STEP).as_vec2());
        k = from[k];
    }
    out.reverse();
    (out.len() > 2).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        pub(super) static AGE: std::cell::Cell<Option<(Era, CultureKey)>> = const { std::cell::Cell::new(None) };
    }

    fn begin(seed: u64, rank: Standing, belt: Belt, era: Era) -> Arc<Country> {
        terrain::elsewhere(Some(realm::begin(seed, Some(rank), Some(belt))));
        enter(era, CultureKey::FirePeak);
        now().unwrap()
    }

    #[test]
    fn fields_lie_round_a_town_and_roads_lead_through_the_woods() {
        for (k, belt) in Belt::ALL.into_iter().enumerate() {
            let c = begin(77 + k as u64 * 991, Standing::Town, belt, Era::Medieval);
            assert!(Arc::ptr_eq(&c, &now().unwrap()));
            let (mut fields, mut woods, mut wet) = (0, 0, 0);
            for i in -60..60 {
                for j in -60..60 {
                    let p = Vec2::new(i as f32, j as f32) * 5.;
                    match c.at(p) {
                        Land::Field(f) => {
                            assert!(f.across <= f.width, "{f:?}");
                            assert!(f.dir.is_normalized());
                            fields += 1;
                            wet += i32::from(matches!(f.crop, Paddy | Rice));
                            assert!(p.length() > 50., "a field in the town at {p}");
                        }
                        Land::Wild => woods += 1,
                        _ => {}
                    }
                }
            }
            assert!(fields > 150, "{belt:?}: {fields}");
            assert!(woods > 100, "{belt:?}: {woods}");
            assert_eq!(wet > 0, belt == Belt::Monsoon);
            assert!(!c.near.is_empty());
        }
        // People who hunt do not plough, but they do have paths.
        let c = begin(77, Standing::Town, Belt::Temperate, Era::Paleolithic);
        assert!((0..4000).all(|k| {
            let p = Vec2::from_angle(k as f32) * (40. + k as f32 * 0.1);
            !matches!(c.at(p), Land::Field(_))
        }));
        // An older world keeps its forest.
        terrain::elsewhere(Some(4242));
        assert!(now().is_none());
    }

    #[test]
    fn one_walks_along_a_road_but_not_through_a_wall() {
        let c = begin(1068, Standing::City, Belt::Temperate, Era::Medieval);
        assert!(!c.neighbours.is_empty());
        let dm = |p: Vec2| GroundPoint {
            x: (p.x * 10.).round() as i32,
            z: (p.y * 10.).round() as i32,
        };
        for q in &c.neighbours {
            assert!(q.town.houses.len() > 5, "{:?}", q.at);
            for h in &q.town.houses {
                let k = h.cells.keys().next().unwrap();
                let p = h.cell_center(k.0, k.1);
                let at = GroundPoint {
                    x: p.x + q.at.x * 10,
                    z: p.z + q.at.y * 10,
                };
                assert!(c.blocked(at));
            }
            assert!(
                !c.blocked(GroundPoint {
                    x: q.at.x * 10 + 40,
                    z: q.at.y * 10
                }),
                "well"
            );
        }
        let parts: Vec<_> = c.near.values().flatten().collect();
        let shut = parts.iter().filter(|(a, _)| c.blocked(dm(*a))).count();
        assert!(shut * 40 < parts.len(), "{shut} of {}", parts.len());
        for (a, _) in &parts {
            assert!(
                !c.keeps(*a, 0.) || c.open(*a) < 0.5,
                "{a} {:?} {}",
                c.at(*a),
                c.open(*a)
            );
        }
    }

    #[test]
    fn far_places_stand_where_the_map_has_them() {
        begin(5000, Standing::Village, Belt::Temperate, Era::Medieval);
        let all = plates().unwrap();
        let mut seen = 0;
        for (k, city) in all.cities().iter().enumerate().step_by(181) {
            assert_eq!(all.about(city.at), Some(k));
            let t = std::time::Instant::now();
            let c = get(Some(k)).unwrap();
            println!(
                "F {k} {} {:?} {:?} {:?} {:?} at {:?} houses {} in {:?}",
                city.name,
                city.standing,
                city.belt,
                city.culture,
                planet::site(c.middle.x, c.middle.y).zone(),
                c.middle,
                c.neighbours.last().unwrap().town.houses.len(),
                t.elapsed()
            );
            assert_eq!(c.own(c.middle), Vec2::ZERO);
            assert!(Arc::ptr_eq(&c, &at(c.middle).unwrap()));
            assert!(Arc::ptr_eq(&c, &soon(c.middle).unwrap()));
            let town = &c.neighbours.last().unwrap().town;
            assert_eq!(town.standing, city.standing);
            assert!(!town.houses.is_empty(), "{} is empty", city.name);
            let h = &town.houses[0];
            let k = h.cells.keys().next().unwrap();
            let p = h.cell_center(k.0, k.1);
            assert!(c.blocked(GroundPoint {
                x: c.middle.x * 10 + p.x,
                z: c.middle.y * 10 + p.z,
            }));
            seen += 1;
        }
        assert!(seen > 4);
        // Nobody lives out here, and nothing is in the way.
        assert!(!now().unwrap().blocked(GroundPoint {
            x: 90_000_000,
            z: 0
        }));
    }

    #[test]
    #[ignore = "prints the country of a few worlds"]
    fn draw() {
        for (k, belt) in Belt::ALL.into_iter().enumerate() {
            let seed = realm::begin(77 + k as u64 * 991, Some(Standing::ALL[k + 1]), Some(belt));
            terrain::elsewhere(Some(seed));
            enter(Era::Medieval, CultureKey::FirePeak);
            let t = std::time::Instant::now();
            let c = now().unwrap();
            println!(
                "C {belt:?} {:?} roads {} near {:?} things {} zone {:?}",
                t.elapsed(),
                c.near.len(),
                c.neighbours
                    .iter()
                    .map(|n| (n.at, n.town.standing, n.town.houses.len()))
                    .collect::<Vec<_>>(),
                c.things.len(),
                planet::site(300, 0).zone(),
            );
            let mut out = format!("P6 {FAR} {FAR} 255\n").into_bytes();
            for j in 0..FAR {
                for i in 0..FAR {
                    let p = Vec2::new((i * 2 - FAR) as f32, (j * 2 - FAR) as f32);
                    let g = ground(p.x as i32, p.y as i32);
                    let col = match g {
                        None => Vec3::new(0.05, 0.12, 0.25),
                        Some(_) => c.tint(
                            p,
                            Vec3::new(0.02, 0.06, 0.02),
                            planet::site(p.x as i32, p.y as i32).zone().flora().0,
                            2,
                        ),
                    };
                    out.extend(
                        col.to_array()
                            .map(|v| (v.max(0.).powf(0.4545) * 255.) as u8),
                    );
                }
            }
            std::fs::write(format!("../../../tmp/negeri-{k}.ppm"), out).unwrap();
        }
    }
}
