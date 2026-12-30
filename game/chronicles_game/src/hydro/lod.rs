//! Finite-volume water around the traveller. Every live cell owns one m²,
//! so millimetres of depth and litres have the same integer value.
//! Tiles change update frequency without resampling their contents.
use super::world::{Epoch, Sample};
use crate::{
    weather::{Kind, Pattern},
    *,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const S: usize = terrain::SIDE as usize;
const CELLS: usize = S * S;
const R: i32 = 4;
const W: usize = 2 * R as usize + 1;
const COUNT: usize = W * W;
const SOIL: u8 = 40;
const LIMIT: u32 = 8_000_000; // 8 km, including the seabed
const RECOVERY: u64 = 1200; // four in-game hours to return to the regional solution
type Key = (i32, i32);

fn shift((x, z): Key, i: i32, j: i32) -> Key {
    (planet::wrap(x + i * terrain::SIDE), z + j * terrain::SIDE)
}
fn key(center: Key, k: usize) -> Key {
    shift(center, (k % W) as i32 - R, (k / W) as i32 - R)
}
fn address((x, z): Key) -> i64 {
    (i64::from(z) << 32) | i64::from(x as u32)
}
fn decode(code: i64) -> Key {
    (code as i32, (code >> 32) as i32)
}
fn valid_key((x, z): Key) -> bool {
    x % 16 == 0
        && z % 16 == 0
        && (-planet::WIDTH / 2..planet::WIDTH / 2).contains(&x)
        && z.unsigned_abs() <= planet::POLE as u32 / 10 + R as u32 * S as u32
}
fn tile(p: GroundPoint) -> Key {
    (p.x.div_euclid(160) * 16, p.z.div_euclid(160) * 16)
}
fn slot(center: Key, (x, z): Key) -> Option<usize> {
    let i = planet::wrap(x - center.0).div_euclid(16) + R;
    let j = (z - center.1).div_euclid(16) + R;
    if i < 0 || j < 0 || i >= W as i32 || j >= W as i32 {
        return None;
    }
    Some(j as usize * W + i as usize)
}
fn interval(k: usize) -> u64 {
    match ((k % W) as i32 - R).abs().max(((k / W) as i32 - R).abs()) {
        0..=2 => 1,
        3 => 4,
        _ => 12,
    }
}
fn point((x, z): Key, i: usize) -> (i32, i32) {
    (x + (i % S) as i32, z + (i / S) as i32)
}
fn outside((x, z): Key) -> bool {
    planet::home(x, z) || z.abs() > planet::POLE / 10
}

// Compact tuples keep the save independent of transient elevation and scratch buffers.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Column(u32, u8, i16, i16); // surface L, soil L, net x/z flux
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Page {
    cells: Vec<Column>,
    reference: [u64; 2],
    last_update: u64,
}
impl Page {
    fn totals(&self) -> [u64; 2] {
        self.cells
            .iter()
            .fold([0, 0], |[l, s], c| [l + u64::from(c.0), s + u64::from(c.1)])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Reserve(u64, [u64; 2], [u64; 2]); // last tick, actual storage and reference storage
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    center: Option<Key>,
    pages: Vec<Page>,
    reserves: BTreeMap<i64, Reserve>,
    // Signed exchanges across the boundary with the regional model, including
    // introduction/retirement of materialised tiles. Internal flux is zero sum.
    regional: i64,
    rain: u64,
    loss: u64,
}

#[derive(Default, Clone, Copy)]
struct Bed {
    mm: i32,
    target: u32,
    soil: u8,
    ocean: bool,
    channel: bool,
    excluded: bool,
}
#[derive(Default)]
struct Terrain {
    cells: Vec<Bed>,
    reference: [u64; 2],
}
impl Terrain {
    fn build(origin: Key, time: Epoch) -> Self {
        let mut out = Self {
            cells: Vec::with_capacity(CELLS),
            reference: [0; 2],
        };
        for i in 0..CELLS {
            let p = point(origin, i);
            if outside(p) {
                out.cells.push(Bed {
                    excluded: true,
                    ..default()
                });
                continue;
            }
            let q = time.at(p.0, p.1);
            let target = litres(q.site.water);
            let soil = if q.site.ocean {
                0
            } else {
                (q.soil * f32::from(SOIL)).round() as u8
            };
            out.cells.push(Bed {
                mm: (q.site.bed * 1000.).round() as i32,
                target,
                soil,
                ocean: q.site.ocean,
                channel: q.channel,
                excluded: false,
            });
            out.reference[0] += u64::from(target);
            out.reference[1] += u64::from(soil);
        }
        out
    }
}
pub(super) fn litres(depth: f32) -> u32 {
    ((depth * 1000.).round() as u32).min(LIMIT)
}
fn sum(v: [u64; 2]) -> i64 {
    (v[0] + v[1]) as i64
}

#[derive(Default, Clone, Copy)]
struct Delta {
    volume: i32,
    x: i32,
    z: i32,
}
#[derive(Default)]
pub struct Scratch {
    key: Option<(Key, Epoch)>,
    ground: Vec<Terrain>,
    changes: Vec<Delta>,
}

impl Scratch {
    fn prepare(&mut self, center: Key, time: Epoch) {
        if self.key == Some((center, time)) {
            return;
        }
        let mut old = std::mem::take(&mut self.ground);
        let mut missing = Vec::new();
        self.ground = (0..COUNT)
            .map(|k| {
                let origin = key(center, k);
                if let Some((last, t)) = self.key
                    && t == time
                    && let Some(i) = slot(last, origin)
                {
                    return std::mem::take(&mut old[i]);
                }
                missing.push((k, origin));
                Terrain::default()
            })
            .collect();
        let generated = landscape::parallel(&missing, |&(_, origin)| Terrain::build(origin, time));
        for ((k, _), ground) in missing.into_iter().zip(generated) {
            self.ground[k] = ground;
        }
        self.key = Some((center, time));
    }
}

// On refinement start with the current river profile. Spread an integer
// residual over eligible cells. Carry division remainders to the next cell
// so even a single excess litre survives a round trip.
fn scatter(cells: &mut [Column], bed: &[Bed], soil: bool, delta: i64) {
    if delta == 0 {
        return;
    }
    let room = |i: usize, c: Column| {
        if bed[i].excluded {
            return 0;
        }
        let (amount, max) = if soil {
            (u32::from(c.1), u32::from(SOIL))
        } else {
            (c.0, LIMIT)
        };
        i64::from(if delta > 0 { max - amount } else { amount })
    };
    let mut capacity: i64 = cells.iter().enumerate().map(|(i, &v)| room(i, v)).sum();
    let mut left = delta.abs().min(capacity);
    for (i, c) in cells.iter_mut().enumerate() {
        if left == 0 {
            break;
        }
        let available = room(i, *c);
        if available == 0 {
            continue;
        }
        let take = (i128::from(left) * i128::from(available) / i128::from(capacity)) as i64;
        if soil {
            c.1 = (i64::from(c.1) + delta.signum() * take) as u8;
        } else {
            c.0 = (i64::from(c.0) + delta.signum() * take) as u32;
        }
        capacity -= available;
        left -= take;
    }
}

impl Ledger {
    fn wake(&mut self, origin: Key, guide: &Terrain, clock: u64) -> Page {
        let mut page = Page {
            cells: guide
                .cells
                .iter()
                .map(|b| Column(b.target, b.soil, 0, 0))
                .collect(),
            reference: guide.reference,
            last_update: clock.saturating_sub(1),
        };
        if let Some(Reserve(last, total, reference)) = self.reserves.remove(&address(origin)) {
            let elapsed = clock.saturating_sub(last).min(RECOVERY);
            for n in 0..2 {
                let excess = total[n] as i64 - reference[n] as i64;
                let delta = excess - excess * elapsed as i64 / RECOVERY as i64;
                scatter(&mut page.cells, &guide.cells, n == 1, delta);
            }
            self.regional += sum(page.totals()) - sum(total);
        } else {
            self.regional += sum(page.reference);
        }
        page
    }
    fn move_to(&mut self, center: Option<Key>, cache: &Scratch, clock: u64) {
        if self.center == center {
            return;
        }
        let mut previous = std::mem::take(&mut self.pages);
        if let Some(old) = self.center {
            for (k, page) in previous.iter().enumerate() {
                let origin = key(old, k);
                if center.is_some_and(|c| slot(c, origin).is_some()) {
                    continue;
                }
                let actual = page.totals();
                if actual == page.reference {
                    self.regional -= sum(actual);
                } else {
                    self.reserves
                        .insert(address(origin), Reserve(clock, actual, page.reference));
                }
            }
        }
        if let Some(c) = center {
            for (i, ground) in cache.ground.iter().enumerate() {
                let origin = key(c, i);
                let page = if let Some(k) = self.center.and_then(|old| slot(old, origin)) {
                    std::mem::take(&mut previous[k])
                } else {
                    self.wake(origin, ground, clock)
                };
                self.pages.push(page);
            }
        }
        self.center = center;
    }
    fn expire(&mut self, clock: u64) {
        if clock % 60 != 0 {
            return;
        }
        self.reserves.retain(|_, r| {
            if clock.saturating_sub(r.0) < RECOVERY {
                return true;
            }
            self.regional -= sum(r.1);
            false
        });
    }

    fn total(&self) -> i64 {
        self.pages.iter().map(|p| sum(p.totals())).sum::<i64>()
            + self.reserves.values().map(|r| sum(r.1)).sum::<i64>()
    }
    pub(super) fn valid(&self, clock: u64) -> bool {
        let ok = |a: [u64; 2]| {
            a[0] <= u64::from(LIMIT) * CELLS as u64 && a[1] <= u64::from(SOIL) * CELLS as u64
        };
        if self.pages.len() != self.center.map_or(0, |_| COUNT)
            || self
                .center
                .is_some_and(|p| !valid_key(p) || p.1.abs() > planet::POLE / 10)
            || self.reserves.len() > COUNT * (RECOVERY as usize + 60)
            || self.regional.unsigned_abs() > 1 << 60
            || self.rain > 1 << 60
            || self.loss > 1 << 60
        {
            return false;
        }
        for (k, page) in self.pages.iter().enumerate() {
            let base = key(self.center.unwrap(), k);
            if page.cells.len() != CELLS
                || page.last_update > clock
                || !ok(page.reference)
                || page.cells.iter().enumerate().any(|(i, c)| {
                    c.0 > LIMIT
                        || c.1 > SOIL
                        || (outside(point(base, i)) && *c != Column::default())
                })
            {
                return false;
            }
        }
        for (&id, r) in &self.reserves {
            let p = decode(id);
            if !valid_key(p)
                || self.center.is_some_and(|c| slot(c, p).is_some())
                || r.0 > clock
                || !ok(r.1)
                || !ok(r.2)
            {
                return false;
            }
        }
        self.total() == self.regional + self.rain as i64 - self.loss as i64
    }

    fn get(&self, g: IVec2) -> Option<Column> {
        let k = slot(self.center?, (g.x, g.y))?;
        let i = (g.y.rem_euclid(16) * 16 + g.x.rem_euclid(16)) as usize;
        Some(self.pages[k].cells[i])
    }
    pub fn here(&self, g: IVec2) -> Option<(u32, u8, u64)> {
        let c = self.get(g)?;
        Some((c.0, c.1, interval(slot(self.center?, (g.x, g.y))?)))
    }
    pub fn apply(&self, g: IVec2, mut s: Sample) -> Sample {
        if planet::home(g.x, g.y) {
            return s;
        }
        let Some(Column(amount, soil, x, z)) = self.get(g) else {
            return s;
        };
        let h = amount as f32 * 0.001;
        let direction = Vec2::new(x as f32, z as f32) * 0.5;
        if !s.site.ocean {
            s.soil = f32::from(soil) / f32::from(SOIL);
            s.flood = !s.channel && amount > 25;
            let ratio = (h / s.site.water.max(0.02)).min(2.);
            s.flow = (s.flow * ratio * 0.65 + direction * 0.35).clamp_length_max(160.);
            s.discharge = s.discharge * ratio + direction.length() * 0.002;
            if amount == 0 {
                s.flow = Vec2::ZERO;
                s.discharge = 0.;
            }
        }
        s.site.water = h;
        s
    }

    // The water mesh also samples vertices on each tile's east and south
    // edges. Include the neighbouring tile when a boundary becomes wet.
    pub fn mask(&self, origin: Key) -> Option<u32> {
        let c = self.center?;
        if c != origin {
            return Some(u32::MAX);
        }
        let mut mask = 0;
        for j in -2..=3 {
            for i in -2..=3 {
                let page = &self.pages[(j + R) as usize * W + (i + R) as usize];
                if !page.cells.iter().any(|cell| cell.0 > 0) {
                    continue;
                }
                for z in [j - 1, j] {
                    for x in [i - 1, i] {
                        if (-2..=2).contains(&x) && (-2..=2).contains(&z) {
                            mask |= 1 << ((z + 2) * 5 + x + 2);
                        }
                    }
                }
            }
        }
        Some(mask)
    }

    fn weather(&mut self, center: Key, cache: &Scratch, tick: u64, mode: Pattern) {
        for (k, page) in self.pages.iter_mut().enumerate() {
            let dt = interval(k);
            if tick % dt != 0 {
                continue;
            }
            let origin = key(center, k);
            let guide = &cache.ground[k];
            page.reference = guide.reference;
            let pulse = mode != Pattern::Auto || tick % 60 == 0;
            let sky = if pulse {
                let (x, z) = (origin.0 + 8, origin.1 + 8);
                // Whether it is foggy means nothing to the ground.
                let day = crate::daylight::Day::sample(tick, crate::DAY, 0.);
                super::world::sky(x, z, planet::site(x, z), tick, mode, day)
            } else {
                Kind::Clear
            };
            // A tile can change cadence while the player walks. Never bill
            // twelve rain pulses to a tile that just ran on the inner ring.
            let dt = tick.saturating_sub(page.last_update).min(12) as u32;
            page.last_update = tick;
            let steps = if mode == Pattern::Auto { 1 } else { dt };
            for (i, (c, b)) in page.cells.iter_mut().zip(&guide.cells).enumerate() {
                if b.excluded {
                    continue;
                }
                c.2 = 0;
                c.3 = 0;
                if b.ocean {
                    self.regional += i64::from(b.target) - i64::from(c.0);
                    c.0 = b.target;
                    continue;
                }
                if pulse {
                    let rain = steps
                        * match sky {
                            Kind::Storm => 3,
                            Kind::Rain => 1,
                            _ => 0,
                        };
                    self.rain += u64::from(rain);
                    c.0 += rain;
                    let soak = c.0.min(2 * steps).min(u32::from(SOIL - c.1));
                    c.0 -= soak;
                    c.1 += soak as u8;
                    let loss = if mode == Pattern::Drought {
                        7 * steps
                    } else if rain == 0 && (i as u64 + tick / 60) % 5 == 0 {
                        1
                    } else {
                        0
                    };
                    let evaporated = loss.min(c.0);
                    c.0 -= evaporated;
                    let dried = (loss - evaporated).min(u32::from(c.1));
                    c.1 -= dried as u8;
                    self.loss += u64::from(evaporated + dried);
                }
                // Regional hydrograph supplies upstream discharge and drains
                // receding floods. Bound exchange so a puddle cannot vanish
                // merely because the player crossed a tile.
                let rate = if b.channel || b.target > 0 {
                    if mode == Pattern::Auto { 6 } else { 48 }
                } else if mode == Pattern::Drought {
                    8
                } else if c.0 > 40 {
                    1
                } else {
                    0
                };
                let limit = (rate * dt) as i64;
                let exchange = (i64::from(b.target) - i64::from(c.0)).clamp(-limit, limit);
                c.0 = (i64::from(c.0) + exchange) as u32;
                self.regional += exchange;
            }
        }
    }

    fn route(&mut self, cache: &mut Scratch, tick: u64) {
        cache.changes.clear();
        cache.changes.resize(COUNT * CELLS, Delta::default());
        for (k, page) in self.pages.iter().enumerate() {
            let dt = interval(k);
            if tick % dt != 0 {
                continue;
            }
            for (i, cell) in page.cells.iter().enumerate() {
                let bed = cache.ground[k].cells[i];
                if bed.excluded {
                    continue;
                }
                // Visit every face once. At a cadence boundary transfer over
                // the slower interval, debiting and crediting on the same tick.
                for axis in 0..2 {
                    let (j, n) = if axis == 0 {
                        if i % S + 1 < S {
                            (k, i + 1)
                        } else if k % W + 1 < W {
                            (k + 1, i + 1 - S)
                        } else {
                            continue;
                        }
                    } else if i + S < CELLS {
                        (k, i + S)
                    } else if k + W < COUNT {
                        (k + W, i + S - CELLS)
                    } else {
                        continue;
                    };
                    let elapsed = if k == j { dt } else { dt.max(interval(j)) };
                    if tick % elapsed != 0 {
                        continue;
                    }
                    let other = self.pages[j].cells[n];
                    if cell.0 == 0 && other.0 == 0 {
                        continue;
                    }
                    let b = cache.ground[j].cells[n];
                    if b.excluded || (b.ocean && bed.ocean) {
                        continue;
                    }
                    let diff = bed.mm + cell.0 as i32 - b.mm - other.0 as i32;
                    if diff.abs() <= 1 {
                        continue;
                    }
                    let supply = if diff > 0 { cell.0 } else { other.0 };
                    // Reserve at most a quarter for each face. No downstream
                    // cell may spend its incoming water this same step.
                    let q = (diff.unsigned_abs() / 8)
                        .max(1)
                        .min(supply / 4)
                        .min(60 * elapsed as u32) as i32
                        * diff.signum();
                    if q == 0 {
                        continue;
                    }
                    let a = k * CELLS + i;
                    let b = j * CELLS + n;
                    cache.changes[a].volume -= q;
                    cache.changes[b].volume += q;
                    for idx in [a, b] {
                        if axis == 0 {
                            cache.changes[idx].x += q;
                        } else {
                            cache.changes[idx].z += q;
                        }
                    }
                }
            }
        }
        for (k, p) in self.pages.iter_mut().enumerate() {
            if tick % interval(k) != 0 {
                continue;
            }
            for (i, c) in p.cells.iter_mut().enumerate() {
                let d = cache.changes[k * CELLS + i];
                let amount = (c.0 as i32 + d.volume) as u32;
                self.regional -= i64::from(amount.saturating_sub(LIMIT));
                c.0 = amount.min(LIMIT);
                c.2 = d.x as i16;
                c.3 = d.z as i16;
            }
        }
    }

    fn step(
        &mut self,
        cache: &mut Scratch,
        center: Option<Key>,
        time: Epoch,
        tick: u64,
        mode: Pattern,
    ) {
        self.expire(tick);
        if let Some(c) = center {
            cache.prepare(c, time);
        }
        self.move_to(center, cache, tick);
        if let Some(c) = center {
            self.weather(c, cache, tick, mode);
            self.route(cache, tick);
        }
    }
}

impl direct::Control {
    pub fn advance_water_lod(&mut self, p: GroundPoint) {
        let center = (p.x.abs().max(p.z.abs()) >= 720 && !self.rushing()).then(|| tile(p));
        let mode = if self.water.desert && self.water.mode == Pattern::Auto {
            Pattern::Drought
        } else {
            self.water.mode
        };
        let epoch = self.water.epoch();
        self.water
            .lod
            .step(&mut self.motion.lod, center, epoch, self.water.clock, mode);
    }
}

pub fn profile(p: GroundPoint) {
    let mut c = direct::Control::default();
    let mut tick = 0u64;
    for scenario in ["steady", "crossing", "rain", "jump"] {
        let mut times = [0; 36];
        for (i, t) in times.iter_mut().enumerate() {
            tick += 1;
            c.water.clock = tick;
            c.water.mode = if scenario == "rain" {
                Pattern::Monsoon
            } else {
                Pattern::Auto
            };
            c.water.history.step(c.water.mode, false);
            let step = match scenario {
                "crossing" => 160 * (i as i64 % 2),
                "jump" => i as i64 * 3000000,
                _ => 0,
            };
            let at = planet::destination(p, GroundPoint { x: 1, z: 0 }, step);
            let start = std::time::Instant::now();
            c.advance_water_lod(at);
            *t = start.elapsed().as_nanos();
            assert!(c.water.lod.valid(tick));
        }
        times.sort_unstable();
        let ledger = &c.water.lod;
        println!(
            "litre_solver={scenario} median_us={:.1} p95_us={:.1} active={} sleeping={} saved_bytes={}",
            times[18] as f64 / 1000.,
            times[34] as f64 / 1000.,
            ledger.pages.len() * CELLS,
            ledger.reserves.len(),
            serde_json::to_vec(ledger).unwrap().len()
        );
    }
}

#[cfg(test)]
mod tests;
