//! One square metre per sample. A litre is a millimetre of depth.
//! Fixed world ticks, four simultaneous outflows per donor, open sea.
use super::terrain::{Earth, land, WATER};
use super::{gathering, vegetation, weather};
use serde::{Deserialize, Serialize};
mod watershed;
pub mod world;
pub mod lod;

pub const R: i32 = 40;
pub const EXTENT: i32 = super::terrain::LIMIT / 10;
const N: usize = (2 * EXTENT + 1) as usize;
const COUNT: usize = N * N;
pub fn index(x: i32, z: i32) -> usize {
    (z + EXTENT) as usize * N + (x + EXTENT) as usize
}
pub fn point(i: usize) -> (i32, i32) {
    ((i % N) as i32 - EXTENT, (i / N) as i32 - EXTENT)
}

fn basin(i: usize) -> u32 {
    let (x, z) = point(i);
    if x == EXTENT {
        return 0;
    }
    let r = land();
    if !r.is_classic() {
        let bed = r.vertex(x, z);
        return r
            .water_level(x as f32, z as f32)
            .map_or(0, |lvl| ((lvl - bed) * 1000.).round().max(0.) as u32);
    }
    if x.abs().max(z.abs()) > R {
        return (r.outer_depth(x, z, r.vertex(x, z)) * 1000.).round() as u32;
    }
    ((WATER - r.vertex(x, z)) * 1000.).round().max(0.) as u32
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    #[serde(default)]
    pub seed: Option<u64>,
    pub litres: Vec<u32>,
    // None is unworked ground. Some stores irrigation water in the root zone.
    fields: Vec<Option<u32>>,
    pub vapor: u32,
    pub desert: bool,
    pub clock: u64,
    #[serde(default)]
    pub history: world::History,
    #[serde(default)]
    pub lod:lod::Ledger,
    #[serde(default)]
    pub mode: weather::Pattern,
    #[serde(default)]
    pub since: u64,
    #[serde(default)]
    pub forest: vegetation::Windfall,
    #[serde(default)]
    pub ecology: crate::ecology::Ecosystem,
    #[serde(default)]
    pub(super) soil: Vec<u8>,
    #[serde(default)]
    exchange: i64,
    #[serde(default)]
    upstream: u32,
    /// Where a bridge carries people over the water.
    #[serde(skip)]
    pub decks: std::collections::BTreeSet<(i32, i32)>,
    /// Ticks from midnight to where this clock began.
    #[serde(skip)]
    pub lag: u64,
}

impl Default for Water {
    fn default() -> Self {
        Self {
            seed: Some(land().0),
            fields: vec![None; COUNT],
            litres: (0..COUNT).map(basin).collect(),
            vapor: 0,
            desert: false,
            clock: 0,
            history: Default::default(),
            lod:Default::default(),
            mode: Default::default(),
            since: 0,
            forest: Default::default(),
            ecology: Default::default(),
            soil: vec![0; COUNT],
            exchange: 0,
            upstream: 0,
            decks: Default::default(),
            lag: 0,
        }
    }
}

#[derive(Default)]
pub struct Motion {
    pub lod:lod::Scratch,
    pub interval: u64,
    pub before: Vec<u32>,
    pub previous_flux: Vec<[i32; 2]>,
    pub flux: Vec<[i32; 2]>,
    pub rain: u32,
    pub discharge: i32,
    heads: Vec<i32>,
    outflow:Vec<u32>,
}

impl Water {
    /// The time of the day as people have it.
    pub fn day(&self) -> crate::daylight::Day {
        crate::daylight::Day::sample(self.clock + self.lag, crate::DAY, 0.)
    }
    pub fn upgrade(&mut self) {
        if self.seed.is_none() && land().0 == crate::profile::SEED {
            self.seed = Some(land().0);
            if self.litres.len() == COUNT {
                // Replace the original border and coastal volume, retaining
                // the old save's balance error if any, so valid() can reject it.
                for i in 0..COUNT {
                    let (x, z) = point(i);
                    if x.abs() < 85 {
                        continue;
                    }
                    let old = (land().outer_depth(x, z, crate::terrain::historic_base(x, z)) * 1000.)
                        .round() as u32;
                    self.exchange += i64::from(old) - i64::from(basin(i));
                    if x == EXTENT || land().gulf(x as f32, z as f32) <= 0. {
                        self.exchange += i64::from(basin(i)) - i64::from(self.litres[i]);
                        self.litres[i] = basin(i);
                    }
                }
            }
        }
        if self.litres.len() != 81 * 81 || self.fields.len() != 81 * 81 || !self.soil.is_empty() {
            return;
        }
        let mut full = Self::default();
        for z in -R..=R {
            for x in -R..=R {
                let k = ((z + R) * 81 + x + R) as usize;
                full.litres[index(x, z)] = self.litres[k];
                full.fields[index(x, z)] = self.fields[k];
            }
        }
        self.litres = full.litres;
        self.fields = full.fields;
        self.soil = full.soil;
    }
    pub fn valid(&self) -> bool {
        self.seed == Some(land().0)
            && self.litres.len() == COUNT
            && self.fields.len() == COUNT
            && self.soil.len() == COUNT
            && self.soil.iter().all(|&v| v <= 40)
            && self.litres.iter().all(|&v| v <= 60000)
            && self.upstream <= 100000
            && self.exchange.unsigned_abs() <= 4_000_000_000
            && self.vapor <= 10_000_000
            && self.since <= self.clock
            && self.history.valid(self.clock)
            && self.lod.valid(self.clock)
            && self.forest.valid(self.clock)
            && self.fields.iter().flatten().all(|&n| n <= 120)
            && self
                .fields
                .iter()
                .flatten()
                .map(|&n| i64::from(n))
                .sum::<i64>()
                + self.litres.iter().map(|&v| i64::from(v)).sum::<i64>()
                + self.soil.iter().map(|&v| i64::from(v)).sum::<i64>()
                + i64::from(self.vapor)
                + i64::from(self.upstream)
                == self.exchange + (0..COUNT).map(|i| i64::from(basin(i))).sum::<i64>()
    }
    pub fn at(&self, x: i32, z: i32) -> u32 {
        let x = crate::terrain::wrap(x);
        if x.unsigned_abs().max(z.unsigned_abs()) > EXTENT as u32 {
            0
        } else {
            self.litres[index(x, z)]
        }
    }
    pub fn field(&self, x: i32, z: i32) -> Option<u32> {
        if x.unsigned_abs().max(z.unsigned_abs()) >= EXTENT as u32 {
            return None;
        }
        self.fields[index(x, z)]
    }
    /// Removing a field returns its retained litres to the same cell.
    pub(crate) fn irrigate(&mut self, (x, z): (i32, i32), active: bool) {
        if x.unsigned_abs().max(z.unsigned_abs()) >= EXTENT as u32 {
            return;
        }
        let i = index(x, z);
        if active {
            self.fields[i].get_or_insert(0);
        } else if let Some(stored) = self.fields[i].take() {
            self.litres[i] += stored;
        }
    }

    pub fn toggle(&mut self, x: i32, z: i32) -> &'static str {
        if x.unsigned_abs().max(z.unsigned_abs()) >= EXTENT as u32
            || x * x + z * z < 49
            || land().vertex(x, z) <= WATER
        {
            return "Choose inland ground";
        }
        let slot = &mut self.fields[index(x, z)];
        match slot {
            None => {
                *slot = Some(0);
                "Irrigation plot marked"
            }
            Some(0) => {
                *slot = None;
                "Plot removed"
            }
            Some(_) => "Wait for dry soil",
        }
    }

    pub fn depth(&self, x: i32, z: i32) -> f32 {
        let x = crate::terrain::basin_x(x);
        if x.abs().max(z.abs()) > EXTENT {
            if land().ocean(x as f32, z as f32) <= 0. {
                (WATER - super::terrain::base(x, z)).max(0.)
            } else {
                0.
            }
        } else {
            self.at(x, z) as f32 * 0.001
        }
    }
    pub fn blocked(&self, x: i32, z: i32) -> bool {
        [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
            .into_iter()
            .any(|(i, j)| self.depth(i, j) >= if crate::terrain::solo() { 0.78 } else { 0.18 })
    }
    #[cfg(test)]
    pub fn total(&self) -> u32 {
        self.litres.iter().sum()
    }

    fn prepare(&mut self, earth: &Earth, m: &mut Motion) {
        m.before.clone_from(&self.litres);
        std::mem::swap(&mut m.previous_flux, &mut m.flux);
        m.flux.clear();
        m.flux.resize(COUNT, [0; 2]);
        m.rain = 0;
        m.heads.clear();
        m.heads.extend((0..COUNT).map(|i| {
            let (x, z) = point(i);
            (earth.vertex(x, z) * 1000.).round() as i32
        }));
    }

    pub fn simulate(
        &mut self,
        earth: &mut Earth,
        m: &mut Motion,
        removed: &gathering::Sites,
    ) -> bool {
        self.clock = self.clock.saturating_add(1);
        self.history.step(self.mode,self.desert);
        let front = weather::Front::new(self);
        // Weather forcing is metered in game time. F12 demonstrations keep
        // their accelerated pace. Irrigation still routes after earthworks.
        let interval = if self.mode != weather::Pattern::Auto || self.desert {
            1
        } else if front.pattern == weather::Pattern::Cyclone {
            3
        } else {
            60
        };
        let pulse = self.clock % interval == 0;
        if !pulse && !earth.edited() && !self.fields.iter().any(Option::is_some) {
            return false;
        }
        self.prepare(earth, m);
        m.interval = if earth.edited() || self.fields.iter().any(Option::is_some) {
            1
        } else {
            interval
        };
        if pulse {
            self.rainfall(front, m);
            self.boundaries(front, m);
            self.forest
                .advance(front, removed, &self.soil, &self.litres);
        }
        let blocked = self.flow(m);
        (pulse && self.erode(earth, m, front)) || blocked
    }

    // Exercise the same routing in an isolated reservoir.
    #[cfg(test)]
    fn advance(&mut self, earth: &Earth, m: &mut Motion) -> bool {
        self.clock += 1;
        self.prepare(earth, m);
        self.flow(m)
    }

    fn flow(&mut self, m: &mut Motion) -> bool {
        for _ in 0..2 {
            self.route(m);
        }
        for (i, depth) in self.fields.iter_mut().enumerate() {
            if let Some(stored) = depth {
                let soak = (120 - *stored).min(6).min(self.litres[i]);
                self.litres[i] -= soak;
                *stored += soak;
                // Wet banks can supply the same infiltration allowance.
                // No lifting water out of a deep, nearly empty trench.
                if soak < 6 && *stored < 120 {
                    let (x, z) = point(i);
                    for (a, b) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                        if a.abs().max(b.abs()) > EXTENT {
                            continue;
                        }
                        let j = index(a, b);
                        let head = m.heads[j] + self.litres[j] as i32;
                        if self.litres[j] == 0 || head < m.heads[i] - 250 {
                            continue;
                        }
                        let take = (6 - soak).min(120 - *stored).min(self.litres[j]);
                        self.litres[j] -= take;
                        *stored += take;
                        break;
                    }
                }
            }
        }
        self.litres
            .iter()
            .zip(&m.before)
            .any(|(&a, &b)| (a >= 180) != (b >= 180))
    }

    fn route(&mut self, m: &mut Motion) {
        // Alternate donor and recipient buffers between substeps.
        m.outflow.clone_from(&self.litres);
        let next=&mut m.outflow;
        for (i, &available) in self.litres.iter().enumerate() {
            if available == 0 {
                continue;
            }
            let (x, z) = point(i);
            let head = m.heads[i] + available as i32;
            let mut left = available;
            for k in 0..4 {
                let (dx, dz) =
                    [(1, 0), (0, 1), (-1, 0), (0, -1)][(k + self.clock as usize % 4) % 4];
                let (u, v) = (crate::terrain::wrap(x + dx), z + dz);
                if u.abs().max(v.abs()) > EXTENT {
                    continue;
                }
                let j = index(u, v);
                let lower = m.heads[j] + self.litres[j] as i32;
                let diff = head - lower;
                if diff <= 1 {
                    continue;
                }
                let mut q = ((diff as u32 / 8).max(1))
                    .min(available.div_ceil(4))
                    .min(left)
                    .min(60);
                // A rock sill retains the upper pool. The six-metre drop
                // itself must not suck the entire reach dry in a few ticks.
                if z == crate::relief::FALL as i32 - 1 && v == z + 1 && diff > 2000 {
                    let sill = (land().stage(z as f32) * 1000.).round() as i32 - 140;
                    q = q.min(((head - sill).max(0) as u32).div_ceil(16));
                }
                next[i] -= q;
                next[j] += q;
                left -= q;
                for n in [i, j] {
                    m.flux[n][0] += dx * q as i32;
                    m.flux[n][1] += dz * q as i32;
                }
            }
        }
        std::mem::swap(&mut self.litres,next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pool() -> Water {
        let mut water = Water::default();
        water.litres.fill(0);
        water.litres[index(0, 0)] = 400;
        water
    }

    #[test]
    fn a_wet_ditch_supplies_only_nearby_roots_and_returns_the_water_on_clear() {
        let mut w = pool();
        let mut m = Motion::default();
        w.prepare(&Earth::default(), &mut m);
        w.irrigate((1, 0), true);
        m.heads.fill(1000);
        m.heads[index(0, 0)] = 350;
        w.flow(&mut m);
        assert_eq!(w.field(1, 0), Some(6));
        assert_eq!(w.at(1, 0), 0);
        assert_eq!(w.at(0, 0), 394);
        w.flow(&mut m);
        assert_eq!(w.field(1, 0), Some(6));
        w.irrigate((1, 0), false);
        assert_eq!(w.field(1, 0), None);
        assert_eq!(w.at(1, 0), 6);
        assert_eq!(w.total(), 400);
    }

    #[test]
    fn four_outlets_share_stock_and_never_multiply_it() {
        let mut w = pool();
        let mut m = Motion::default();
        w.advance(&Earth::default(), &mut m);
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            assert!(w.at(x, z) > 0);
        }
        assert_eq!(w.total(), 400);
        assert!(w.at(0, 0) < 400);
    }

    #[test]
    fn dry_ground_returns_legacy_vapor_before_importing_rain() {
        let mut w = Water::default();
        let mut m = Motion::default();
        let mut e = Earth::default();
        let i = index(-19, -7);
        w.litres[i] -= 100;
        w.vapor = 100;
        assert!(w.valid());
        w.desert = true;
        w.simulate(&mut e, &mut m, &Default::default());
        assert_eq!(w.vapor, 100);
        assert_eq!(m.rain, 0);
        w.mode = weather::Pattern::Monsoon;
        w.simulate(&mut e, &mut m, &Default::default());
        assert!(m.rain >= 100);
        assert_eq!(w.vapor, 0);
        assert!(w.valid());
    }

    #[test]
    fn old_basin_migrates_without_resetting_irrigation_or_soil() {
        let original = Water::default();
        let mut w = Water {
            litres: (-R..=R)
                .flat_map(|z| (-R..=R).map(move |x| basin(index(x, z))))
                .collect(),
            ..Water::default()
        };
        w.fields = vec![None; 81 * 81];
        w.soil.clear();
        w.upgrade();
        assert_eq!(original, w);
        assert!(w.valid());
        let e: Earth = serde_json::from_str("[[8,0,-2]]").unwrap();
        assert!(e.valid());
        assert_eq!(e.soil(), 2);
    }

    #[test]
    fn lowered_channel_crosses_seam_and_fill_stops_transfer() {
        let mut w = pool();
        w.litres.fill(0);
        w.litres[index(15, 0)] = 300;
        let mut e = Earth::default();
        for _ in 0..4 {
            e.change((15, 0), false).unwrap();
        }
        for _ in 0..6 {
            e.change((16, 0), false).unwrap();
        }
        for _ in 0..8 {
            e.change((17, 0), false).unwrap();
        }
        w.toggle(17, 0);
        let mut m = Motion::default();
        for _ in 0..6 {
            w.advance(&e, &mut m);
        }
        assert!(w.at(17, 0) > 0);
        let stored = w.field(17, 0).unwrap();
        assert!(stored > 0);
        assert_eq!(w.total() + stored, 300);
        for _ in 0..7 {
            e.change((16, 0), true).unwrap();
        }
        w.litres.fill(0);
        w.litres[index(15, 0)] = 300;
        for _ in 0..6 {
            w.advance(&e, &mut m);
        }
        assert_eq!(w.at(17, 0), 0);
        assert_eq!(w.at(15, 0), 300);
        assert_eq!(w.field(17, 0), Some(stored));
    }

    #[test]
    fn restore_replays_flux_and_rejects_invented_water() {
        let mut w = Water::default();
        w.toggle(14, -2);
        let mut m = Motion::default();
        let earth = Earth::default();
        w.clock = 80;
        for _ in 0..10 {
            w.advance(&earth, &mut m);
        }
        assert!(w.valid());
        let mut restored: Water = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
        let mut other = Motion::default();
        w.advance(&earth, &mut m);
        restored.advance(&earth, &mut other);
        assert_eq!(w, restored);
        assert_eq!(m.flux, other.flux);
        restored.litres[0] += 1;
        assert!(!restored.valid());
    }
}
