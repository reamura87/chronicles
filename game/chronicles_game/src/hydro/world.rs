//! A random-access drainage model. Downhill edges are shared at global
//! lattice nodes. Only a moving window of metre samples lives in the game.
use crate::{
    terrain::{land, WATER, smooth},
    weather::{Kind, Pattern},
    *,
};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::VecDeque};

const SPAN: i32 = 128;
const R: i32 = 5;
const WIDTH: usize = (2 * R + 1) as usize;
const N: usize = WIDTH * WIDTH;
const STEP: u64 = 30;
const PERIOD: u64 = DAY as u64 / 6;

// Manual weather affects remote catchments even when nobody is nearby.
// Rain persists after a storm and drains gradually. Dry periods pause
// colonisation. These integrals do not depend on loaded render chunks.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    wet: u64,
    dry: u64,
    storage: i16,
    #[serde(default)]
    cyclone: u64,
    #[serde(default)]
    surge: u8,
}
impl History {
    pub(super) fn valid(self, clock: u64) -> bool {
        self.wet
            .checked_add(self.dry)
            .and_then(|t| t.checked_add(self.cyclone))
            .is_some_and(|t| t <= clock)
            && self.surge <= 120
            && (-120..=120).contains(&self.storage)
    }
    pub(super) fn step(&mut self, mode: Pattern, desert: bool) {
        self.surge = self
            .surge
            .saturating_sub(if mode == Pattern::Drought { 4 } else { 1 });
        match mode {
            Pattern::Drought => self.drying(),
            Pattern::Auto if desert => self.drying(),
            Pattern::Auto => self.storage -= self.storage.signum(),
            Pattern::Cyclone => {
                self.cyclone = self.cyclone.saturating_add(1);
                self.storage -= self.storage.signum();
                self.surge = (self.surge + 6).min(120);
            }
            Pattern::Monsoon => {
                self.wet = self.wet.saturating_add(1);
                self.storage = (self.storage + 3).min(120);
            }
        }
    }
    fn drying(&mut self) {
        self.dry = self.dry.saturating_add(1);
        self.storage = (self.storage - 4).max(-120);
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Epoch {
    pub(crate) tick: u64,
    storage: i16,
    storms: u64,
    cyclone: u64,
    surge: u8,
    pub wear: u64,
    pub growth: u64,
}
impl super::Water {
    pub fn epoch(&self) -> Epoch {
        let h = self.history;
        let ordinary = self
            .clock
            .saturating_sub(h.dry)
            .saturating_sub(h.wet)
            .saturating_sub(h.cyclone);
        Epoch {
            tick: self.clock / STEP * STEP,
            storage: h.storage / 6 * 6,
            storms: h.wet / 30,
            cyclone: h.cyclone / 30,
            surge: h.surge / 6 * 6,
            wear: ordinary / PERIOD + h.wet / 30 + h.cyclone / 30,
            growth: self.clock.saturating_sub(h.dry) / PERIOD,
        }
    }
}

// Use the same meteorology for runoff, recruitment, HUD and visible rain.
// Upwind relief adds a local rain shadow, even on an unvisited continent.
pub fn climate_at(x: i32, z: i32, s: planet::Site, tick: u64) -> biome::Climate {
    let lat = planet::latitude(z);
    let ocean = climate::Ocean::sample(land(), highlands::season_tick(z,tick));
    let mut c = s.seasonal(x, z, ocean);
    if !planet::validating_old_sites() && !planet::original() {
        return highlands::wind::Barrier::at(IVec2::new(x,z)).air(c);
    }
    let wind = climate::circulation(lat).normalize_or_zero();
    let mut lift = 0.0_f32;
    let mut lee = 0.0_f32;
    for d in [1200., 5200., 16000.] {
        let up = planet::site(x - (wind.x * d) as i32, z - (wind.y * d) as i32);
        let rise = (s.bed.max(0.) - up.bed.max(0.)) / (80. + 0.026 * d);
        lift = lift.max(rise);
        lee = lee.max(-rise);
    }
    c.temp += 3.8 * smooth(lee) - 1.2 * smooth(lift);
    c.moisture = (c.moisture + 0.26 * smooth(lift) - 0.36 * smooth(lee)).clamp(0., 1.);
    c
}

// Distance to a warm source ocean limits the manual cyclone footprint.
// Static geography keeps accumulated bank wear independent of the season.
fn exposure(x: i32, z: i32) -> f32 {
    let lat = planet::latitude(z).abs();
    if !(5.0..=30.0).contains(&lat) {
        return 0.;
    }
    let s = planet::site(x, z);
    if s.climate.temp < 18. || s.climate.moisture < 0.27 {
        return 0.;
    }
    if s.ocean {
        return 1.;
    }
    for radius in [12000, 48000, 120000] {
        for (dx, dz) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
        ] {
            let coast = planet::site(x + dx * radius, z + dz * radius);
            if coast.ocean && coast.climate.temp >= 25. {
                return 1. - radius as f32 / 200000.;
            }
        }
    }
    0.
}

impl super::Water {
    pub(crate) fn remote_pattern(&self) -> Pattern {
        if self.desert && self.mode == Pattern::Auto {
            Pattern::Drought
        } else {
            self.mode
        }
    }
}

pub fn sky(
    x: i32,
    z: i32,
    s: planet::Site,
    tick: u64,
    mode: Pattern,
    day: daylight::Day,
) -> Kind {
    if mode == Pattern::Drought {
        return Kind::Clear;
    }
    let c = climate_at(x, z, s, tick);
    weather_at(x, z, s.zone(), c, tick, mode, day)
}

pub(crate) fn weather_at(
    x: i32,
    z: i32,
    zone: biome::Zone,
    c: biome::Climate,
    tick: u64,
    mode: Pattern,
    day: daylight::Day,
) -> Kind {
    let air = weather::pressure(x, z, tick);
    under(air, (x, z), zone, c, tick, mode, day)
}

/// The weather that shaped the land of long ago came and went more quickly.
/// What it has worn away stays as it is.
fn bygone(x: i32, z: i32, zone: biome::Zone, c: biome::Climate, tick: u64) -> Kind {
    let air = weather::pressure_by(x, z, tick, 180);
    let day = daylight::Day::sample(tick, DAY, 0.);
    under(air, (x, z), zone, c, tick, Pattern::Auto, day)
}

fn under(
    air: f32,
    (x, z): (i32, i32),
    zone: biome::Zone,
    c: biome::Climate,
    tick: u64,
    mode: Pattern,
    day: daylight::Day,
) -> Kind {
    if mode == Pattern::Drought {
        return Kind::Clear;
    }
    let lat = planet::latitude(z);
    let ocean = climate::Ocean::sample(land(), tick);
    let mut front = air + 0.27 * climate::horse(lat)
        - 0.31 * climate::convergence(lat, ocean.axis);
    if mode == Pattern::Monsoon {
        front = 0.;
    }
    if mode == Pattern::Cyclone && (5.0..=30.0).contains(&lat.abs()) && exposure(x, z) > 0. {
        return Kind::Storm;
    }
    weather::forecast(c, zone, day, front)
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub site: planet::Site,
    pub flow: Vec2,
    pub soil: f32,
    pub channel: bool,
    pub flood: bool,
    pub wear: f32,
    pub discharge: f32,
}
impl Sample {
    fn plain(site: planet::Site, z: i32) -> Self {
        Self {
            site,
            flow: if site.ocean {
                climate::circulation(planet::latitude(z)) * 16.
            } else {
                Vec2::ZERO
            },
            soil: site.climate.moisture,
            channel: false,
            flood: false,
            wear: 0.,
            discharge: 0.,
        }
    }
}

// Each node drains to its steepest lower neighbour. The bounded area
// estimate counts contributing cells up to two edges upstream. An extra
// halo supplies identical outlet decisions on both sides of every tile.
#[derive(Clone, Copy, Default)]
struct Node {
    pos: IVec2,
    head: f32,
    next: usize,
    area: f32,
}
fn nodes(base: IVec2) -> [Node; N] {
    let mut nodes = std::array::from_fn(|i| {
        let grid = IVec2::new((i % WIDTH) as i32 - R, (i / WIDTH) as i32 - R);
        let p = base + grid * SPAN;
        let jitter = |key| (land().hash(planet::wrap(p.x), p.y, key) * 40.) as i32 - 20;
        let pos = p + IVec2::new(jitter(9301), jitter(9302));
        let s = planet::site(pos.x, pos.y);
        Node {
            pos,
            head: s.bed.max(WATER),
            next: i,
            area: 1.,
        }
    });
    for index in 0..N {
        if index % WIDTH == 0 || index % WIDTH == WIDTH - 1 || !(WIDTH..N - WIDTH).contains(&index)
        {
            continue;
        }
        let n = nodes[index];
        let mut best = 0.;
        for i in [index - WIDTH, index, index + WIDTH] {
            for j in i - 1..=i + 1 {
                let drop = n.head - nodes[j].head;
                if drop <= 0. {
                    continue;
                }
                let slope = drop / (nodes[j].pos - n.pos).as_vec2().length();
                if slope > best {
                    nodes[index].next = j;
                    best = slope;
                }
            }
        }
    }
    for i in 0..N {
        let j = nodes[i].next;
        if j == i {
            continue;
        }
        nodes[j].area += 1.;
        let k = nodes[j].next;
        if k != j {
            nodes[k].area += 1.;
        }
    }
    nodes
}

#[derive(Clone, Copy)]
struct Runoff {
    rain: f32,
    soil: f32,
    wear: f32,
}
impl Runoff {
    fn new(p: IVec2, time: Epoch) -> Self {
        let x = planet::wrap(p.x);
        let mut s = planet::site(x, p.y);
        highlands::activity::apply(&mut s,IVec2::new(x,p.y),time.tick);
        let c = climate_at(x, p.y, s, time.tick);
        // Delayed response to recent storms. Snow releases water on thaw.
        let mut rain = 0.;
        let mut weight = 0.;
        let old = planet::validating_old_sites() || planet::original();
        for k in 0..12 {
            let past = time.tick.saturating_sub(k * 60);
            let w = (12 - k) as f32;
            let day = daylight::Day::sample(past, DAY, 0.);
            let kind = if old {
                bygone(x, p.y, s.zone(), c, past)
            } else {
                weather_at(x, p.y, s.zone(), c, past, Pattern::Auto, day)
            };
            rain += w * match kind {
                Kind::Storm => 1.0,
                Kind::Rain => 0.58,
                Kind::Snow => 0.45 * smooth(c.temp / 7.),
                _ => 0.,
            };
            weight += w;
        }
        let coast = if time.surge > 0 || time.cyclone > 0 {
            exposure(x, p.y)
        } else {
            0.
        };
        let storage = (time.storage as f32 + time.surge as f32 * coast) / 120.;
        // Snowmelt feeds the regional source, never the resident litre
        // ledger directly. Ash and cooling lava suppress infiltration.
        let melt=s.summit.melt;
        let soil = (c.moisture * 0.67 + rain / weight * 0.78 + storage
            +0.34*melt-0.12*s.summit.ash-0.35*s.summit.lava
            - 0.12 * smooth(c.temp / 30.))
        .clamp(0., 1.);
        let rain = ((0.025 + 0.37 * soil + 0.81 * rain / weight + storage)
            * smooth((c.temp + 6.) / 10.) + 0.45*melt)
        .clamp(0., 1.4);
        // Irreversible erosion potential, bounded by the rock substrate.
        // Sample past fronts at fixed intervals. After the first 24 samples
        // use their mean to bound the cost of revisiting centuries-old land.
        let periods = time.wear - time.storms - time.cyclone;
        let mut energy = 0.;
        let samples = periods.min(24);
        let terrain_air = if samples > 0 && !planet::validating_old_sites() && !planet::original() {
            highlands::wind::Barrier::at(IVec2::new(x, p.y))
        } else {
            highlands::wind::Barrier::default()
        };
        for k in 0..samples {
            let t = k * PERIOD + PERIOD / 2;
            let local = terrain_air.air(s.seasonal(x, p.y, climate::Ocean::sample(land(), t)));
            energy += match bygone(x, p.y, s.zone(), local, t) {
                Kind::Storm => 1.8,
                Kind::Rain => 0.72,
                _ => 0.,
            };
        }
        let events = time.storms as f32
            + time.cyclone as f32 * coast
            + energy * periods as f32 / samples.max(1) as f32;
        let wear = 1. - (-0.014 * events * (0.13 + s.climate.moisture)).exp();
        Self { rain, soil, wear }
    }
    fn mix(self, b: Self, t: f32) -> Self {
        Self {
            rain: self.rain.lerp(b.rain, t),
            soil: self.soil.lerp(b.soil, t),
            wear: self.wear.lerp(b.wear, t),
        }
    }
}

// Local coordinates are formed before float conversion, including at ±180°.
struct Reach {
    a: Vec2,
    ab: Vec2,
    normal: Vec2,
    bend: f32,
    head: f32,
    drop: f32,
    area: f32,
    gain: f32,
    lake: bool,
    /// How high it runs at even steps along its bent way.
    bank: [f32; BANKS],
}
/// The land between two nodes is looked at this often.
const BANKS: usize = 17;
/// How far a stream may cut into the land, and how far it may stand over it.
const CUT: f32 = 2.4;
const RISE: f32 = 0.2;

impl Reach {
    /// Keep to the land. The straight line from node to node passes high over
    /// every hollow on the way, and the stream would run along a dam.
    fn settle(&mut self, base: IVec2) {
        let last = (BANKS - 1) as f32;
        let land = |q: Vec2| {
            let p = base + q.round().as_ivec2();
            planet::site(planet::wrap(p.x), p.y).bed.max(WATER)
        };
        if self.lake {
            // Its shore is as high as the lowest land around it.
            let rim = (0..8)
                .map(|k| land(self.a + Vec2::from_angle(k as f32 * 0.785) * 9.))
                .fold(self.head, f32::min);
            self.bank = [self.head.min(rim + RISE); BANKS];
            return;
        }
        let raw: [f32; BANKS] = std::array::from_fn(|k| {
            let t = k as f32 / last;
            let bend = t * (1. - t) * 4. * self.bend;
            let ground = land(self.a + self.ab * t + self.normal * bend);
            ground + (self.head - self.drop * t - ground).clamp(-CUT, RISE)
        });
        self.bank = raw;
        for k in 1..BANKS - 1 {
            // Never so smooth that it stands over a dip again.
            let even = 0.25 * raw[k - 1] + 0.5 * raw[k] + 0.25 * raw[k + 1];
            self.bank[k] = even.min(raw[k] + RISE);
        }
    }
    fn level(&self, t: f32) -> f32 {
        let at = t.clamp(0., 1.) * (BANKS - 1) as f32;
        let k = (at as usize).min(BANKS - 2);
        self.bank[k].lerp(self.bank[k + 1], at - k as f32)
    }
}
struct Basin {
    base: IVec2,
    reaches: Vec<Reach>,
    runoff: [Runoff; 4],
}
impl Basin {
    fn new(base: IVec2, time: Epoch) -> Self {
        let mut reaches = Vec::new();
        let grid = nodes(base);
        for n in &grid {
            let a = (n.pos - base).as_vec2();
            if n.head <= WATER || a.min_element() < -200. || a.max_element() > SPAN as f32 + 200. {
                continue;
            }
            let b = grid[n.next];
            let lake = n.pos == b.pos;
            let end = (b.pos - base).as_vec2();
            if a.max(end).min_element() < -32. || a.min(end).max_element() > SPAN as f32 + 32. {
                continue;
            }
            let ab = end - a;
            let bend = (land().hash(planet::wrap(n.pos.x), n.pos.y, 9394) - 0.5) * 19.;
            let mut reach = Reach {
                a,
                ab,
                normal: ab.normalize_or_zero().perp(),
                bend,
                head: n.head,
                drop: n.head - b.head,
                area: n.area,
                gain: b.area - n.area,
                lake,
                bank: std::array::from_fn(|k| {
                    n.head - (n.head - b.head) * k as f32 / (BANKS - 1) as f32
                }),
            };
            // Worlds from before keep the drainage their finds were made with.
            if !planet::validating_old_sites() && !planet::original() {
                reach.settle(base);
            }
            reaches.push(reach);
        }
        let runoff = std::array::from_fn(|i| {
            Runoff::new(base + IVec2::new(i as i32 % 2, i as i32 / 2) * SPAN, time)
        });
        Self {
            base,
            reaches,
            runoff,
        }
    }
    fn sample(&self, p: IVec2, site: planet::Site) -> Sample {
        let mut out = Sample::plain(site, p.y);
        if site.ocean || p.abs().max_element() <= HALF_SAFE {
            return out;
        }
        let q = (p - self.base).as_vec2();
        let [a, b, c, d] = self.runoff;
        let u = q.x / SPAN as f32;
        let runoff = a.mix(b, u).mix(c.mix(d, u), q.y / SPAN as f32);
        out.soil = runoff.soil;
        // Streams run underneath permanent ice. Do not replace the
        // glacier's exposed surface with the coarse river-bed chord.
        let exposed = 1. - smooth(site.summit.ice / 0.20);
        if exposed == 0. {
            out.site.bed += highlands::relief(p, site.bed, 1.) * (1. - 0.88 * site.summit.ice);
            return out;
        }
        // On a mountain the 128 m drainage chord can be tens of metres
        // above a saddle or under a spur. Follow the local folded bed there
        // and limit the stream's incision instead of building vertical walls.
        let mountain = smooth(site.summit.lift / 28.);
        let mut ground = site.bed;
        if mountain > 0. {
            ground += mountain * (highlands::relief(p,site.bed,1.) + site.summit.grading)
                * (1.-0.88*site.summit.ice);
            out.site.bed = ground;
        }
        let mut nearest = 1.;
        for r in &self.reaches {
            let t = if r.lake {
                0.
            } else {
                ((q - r.a).dot(r.ab) / r.ab.length_squared()).clamp(0., 1.)
            };
            let bend = t * (1. - t) * 4. * r.bend;
            let offset = q - (r.a + r.ab * t + r.normal * bend);
            let area = r.area + r.gain * t;
            let width = 1.13 + 0.72 * area.sqrt();
            let radius = if r.lake { width * 2.05 } else { width };
            let distance = offset.length();
            let extent = radius * 2.4 + 6.;
            if distance >= extent * nearest {
                continue;
            }
            nearest = distance / extent;
            let chord = r.level(t);
            let y = chord.lerp(ground + (chord-ground).clamp(-1.45,0.3),mountain);
            let slope = r.drop / r.ab.length().max(1.);
            let shear = (area.sqrt() * 0.36 + slope * 5.).min(1.6);
            let bank = distance / radius;
            let wash = runoff.wear * shear;
            // Incision on the outside bend and deposition in the slack water.
            let bend_side = (offset.dot(r.normal) * r.bend).signum();
            let wear = wash
                * (0.47 * (1. - smooth(bank / 1.32))
                    + 0.18 * bend_side * (1. - smooth((bank - 1.).abs() / 0.64)));
            let cross = -0.72 + 0.89 * smooth(bank) + 0.29 * (bank - 1.).max(0.);
            let bed = y + cross - wear;
            let bank_mix = smooth((distance - 1.95 * radius) / (extent - 1.95 * radius));
            let blend = (1. - exposed) + exposed * bank_mix;
            out.site.bed = bed.lerp(ground, blend);
            out.wear = wear * (1. - blend);
            let supply = runoff.rain * (0.76 + 0.13 * area.sqrt());
            let level = (y - 0.80 + 1.18 * supply.min(1.29)).max(WATER);
            let depth = if supply < 0.035 {
                0.
            } else {
                (level - out.site.bed).max(0.) * (1. - blend)
            };
            out.site.water = depth.max(WATER - out.site.bed);
            out.channel = bank <= 1. && exposed > 0.5;
            out.flood = bank > 1. && depth > 0.025;
            out.soil =
                (runoff.soil + 0.4 * (1. - smooth(bank / 2.2)) * smooth(supply / 0.27)).min(1.);
            out.site.climate.moisture =
                (site.climate.moisture + 0.24 * (1. - smooth(bank / 2.35))).min(1.);
            let speed = (0.32 + 3.3 * slope.sqrt()) * smooth(depth / 0.38) * smooth(supply / 0.47);
            out.flow =
                (r.ab + 4. * r.bend * (1. - 2. * t) * r.normal).normalize_or_zero() * speed * 52.;
            out.discharge = if r.lake {
                0.
            } else {
                speed * depth * width * 1.46
            };
        }
        // Preserve the entire wet cross-section, including the floodplain.
        // A dry, stable apron fades up into the fractured mountain surface.
        if mountain<1. && !out.channel && !out.flood && out.site.water <= 0. && !planet::validating_old_sites() && !planet::original() {
            let bank=(1. - exposed) + exposed * smooth((nearest - 0.74) / 0.26);
            let fine=highlands::relief(p,site.bed,bank)+site.summit.grading*bank;
            out.site.bed += fine * (1.-0.88*site.summit.ice) * (1.-mountain);
        }
        if out.channel || out.flood {
            out.site.summit.ice=0.;
        } else if out.site.summit.lift > 0. {
            highlands::snow::settle(&mut out.site, p);
        }
        out
    }
}
const HALF_SAFE: i32 = terrain::HALF + 24;

// Bounded per-worker memo. No locks on the parallel terrain path, no
// dependence of simulation state on which worker generated a tile.
thread_local! {
    static BASINS:RefCell<VecDeque<CachedBasin>>=const { RefCell::new(VecDeque::new()) };
}
type CachedBasin = ((u64, bool, bool), Epoch, Basin);
impl Epoch {
    pub fn growing_season(period: u64) -> Self {
        Self {
            tick: period.saturating_mul(PERIOD),
            storage: 0,
            storms: 0,
            cyclone: 0,
            surge: 0,
            wear: period,
            growth: period,
        }
    }
    pub fn at(self, x: i32, z: i32) -> Sample {
        let mut sample=self.regional(x,z);
        sample.site.water=super::lod::litres(sample.site.water) as f32*0.001;
        sample
    }
    fn regional(self, x:i32,z:i32)->Sample{
        let p = IVec2::new(planet::wrap(x), z);
        let mut s = planet::site(p.x, p.y);
        if s.ocean || p.abs().max_element() <= HALF_SAFE {
            return Sample::plain(s, z);
        }
        highlands::activity::apply(&mut s,p,self.tick);
        let base = IVec2::new(p.x.div_euclid(SPAN), p.y.div_euclid(SPAN)) * SPAN;
        BASINS.with_borrow_mut(|cache| {
            let seed=(land().0,planet::validating_old_sites(),planet::original());
            if let Some((_,_, b)) = cache.iter().find(|(s,key, b)| *s==seed && *key == self && b.base == base) {
                return b.sample(p, s);
            }
            let b = Basin::new(base, self);
            let result = b.sample(p, s);
            if cache.len() >= 12 {
                cache.pop_back();
            }
            cache.push_front((seed,self, b));
            result
        })
    }
}

const SIDE: i32 = terrain::SIDE * 5 + 5;
#[derive(Default)]
pub struct Window {
    key: Option<(IVec2, Epoch)>,
    cells: Vec<Sample>,
    wet_tiles: u32,
}
impl Window {
    pub fn update(&mut self, p: GroundPoint, time: Epoch) {
        let base =
            IVec2::new(p.x.div_euclid(160), p.z.div_euclid(160)) * terrain::SIDE - IVec2::splat(34);
        if self.key == Some((base, time)) {
            return;
        }
        if p.x.abs().max(p.z.abs()) < 720 {
            self.key = None;
            return;
        }
        let old = self.key;
        let old_cells = &self.cells;
        let rows: Vec<i32> = (0..SIDE).step_by(8).collect();
        let parts = landscape::parallel(&rows, |&row| {
            let end = (row + 8).min(SIDE);
            let mut cells = Vec::with_capacity(((end - row) * SIDE) as usize);
            for j in row..end {
                for i in 0..SIDE {
                    let g = base + IVec2::new(i, j);
                    let prior = old.and_then(|(origin, t)| {
                        if t != time {
                            return None;
                        }
                        Self::index(origin, g).map(|k| old_cells[k])
                    });
                    cells.push(prior.unwrap_or_else(|| time.at(g.x, g.y)));
                }
            }
            cells
        });
        self.cells.clear();
        self.cells.reserve((SIDE * SIDE) as usize);
        for part in parts {
            self.cells.extend(part);
        }
        self.wet_tiles = 0;
        for j in 0..5 {
            for i in 0..5 {
                let start = (2 + 16 * j) * SIDE + 2 + 16 * i;
                if (0..=16).any(|row| {
                    let k = (start + row * SIDE) as usize;
                    self.cells[k..k + 17].iter().any(|s| s.site.water >= 0.0005)
                }) {
                    self.wet_tiles |= 1 << (i + 5 * j);
                }
            }
        }
        self.key = Some((base, time));
    }
    fn index(base: IVec2, g: IVec2) -> Option<usize> {
        let x = planet::wrap(g.x - base.x);
        let z = g.y - base.y;
        ((0..SIDE).contains(&x) && (0..SIDE).contains(&z)).then(|| (z * SIDE + x) as usize)
    }
}

impl direct::Control {
    pub fn water_tiles(&self, center: (i32, i32)) -> Option<u32> {
        let g = self.tile_origin(center);
        (g.abs().max_element() > terrain::HALF + 50
            && self.window.key.is_some_and(|(base, t)| {
                t == self.water.epoch() && Window::index(base, g) == Some((34 * SIDE + 34) as usize)
            }))
        .then(|| self.water.lod.mask((g.x,g.y)).unwrap_or(self.window.wet_tiles))
    }
    pub fn dry_window(&self, center: (i32, i32)) -> bool {
        self.water_tiles(center) == Some(0)
    }
    pub fn surface(&self, g: IVec2) -> Sample {
        let time = self.water.epoch();
        if let Some((base, t)) = self.window.key
            && t == time
            && let Some(k) = Window::index(base, g)
        {
            return self.water.lod.apply(g,self.window.cells[k]);
        }
        self.water.lod.apply(g,time.at(g.x, g.y))
    }
}

// Find a flowing reach directly from the seed, without a graphics device.
pub(crate) fn example() -> IVec2 {
    for k in 0..320 {
        let p = IVec2::new(planet::wrap(3_000_000 + k * 125_000), -855_000);
        let s = planet::site(p.x, p.y);
        if s.ocean || s.bed < 30. || s.climate.temp < 12. {
            continue;
        }
        let base = IVec2::new(p.x.div_euclid(SPAN), p.y.div_euclid(SPAN)) * SPAN;
        let basin = Basin::new(base, Epoch::default());
        for r in &basin.reaches {
            let q = (r.a + r.ab * 0.5 + r.normal * r.bend).round().as_ivec2();
            if q.min_element() < 6 || q.max_element() > SPAN - 6 {
                continue;
            }
            let pos = base + q;
            let water = Epoch::default().at(pos.x, pos.y);
            if water.discharge > 0.32 && !water.flood {
                return pos;
            }
        }
    }
    let p = planet::expedition();
    IVec2::new(p.x / 10, p.z / 10)
}
pub fn preview() -> GroundPoint {
    let p = example();
    for radius in 3_i32..=12 {
        for j in -radius..=radius {
            for i in [-radius, radius] {
                let q = p + IVec2::new(i, j);
                let sample = Epoch::default().at(q.x, q.y);
                if !sample.channel && sample.site.water == 0. {
                    return GroundPoint {
                        x: q.x * 10,
                        z: q.y * 10,
                    };
                }
            }
        }
    }
    GroundPoint {
        x: p.x * 10,
        z: p.y * 10,
    }
}

pub fn profile() {
    let p = example();
    let mut c = direct::Control::default();
    let at = GroundPoint {
        x: 10 * p.x,
        z: 10 * p.y,
    };
    let epoch = c.water.epoch();
    c.origin = planet::origin(at);
    c.window.update(at, epoch);
    let sum = |cached: bool| {
        let mut result = 0.;
        let origin = IVec2::new(p.x.div_euclid(16), p.y.div_euclid(16)) * 16;
        for j in -32..=48 {
            for i in -32..=48 {
                let q = origin + IVec2::new(i, j);
                let sample = if cached {
                    c.surface(q)
                } else {
                    epoch.at(q.x, q.y)
                };
                result += sample.site.water + sample.flow.length() + sample.site.bed;
            }
        }
        result
    };
    let expected = sum(false);
    for cached in [false, true] {
        let mut times = [0; 21];
        for t in &mut times {
            let start = std::time::Instant::now();
            assert_eq!(std::hint::black_box(sum(cached)), expected);
            *t = start.elapsed().as_micros();
        }
        times.sort_unstable();
        println!(
            "river={p:?} samples=6561 cached={cached} median_us={} p95_us={} window_bytes={}",
            times[10],
            times[19],
            c.window.cells.capacity() * std::mem::size_of::<Sample>()
        );
    }
    let center = terrain::chunk(c.local(at).x, c.local(at).y);
    let mesh = water_view::remote_mesh(&c, center);
    let land = landscape::sample_remote(&c, center);
    println!(
        "water_vertices={} land_vertices={} active_water_tiles={}",
        mesh.count_vertices(),
        land.count_vertices(),
        c.water_tiles(center).unwrap().count_ones()
    );
    for mode in ["steady", "crossing", "rain", "jump"] {
        let mut times = [0; 21];
        for (i, t) in times.iter_mut().enumerate() {
            let mut q = at;
            if mode == "crossing" {
                q.x += 160 * (i as i32 % 2);
            }
            if mode == "rain" {
                for _ in 0..2 {
                    c.water.clock += 1;
                    c.water.history.step(Pattern::Monsoon, false);
                }
            }
            if mode == "jump" {
                q.x = planet::destination(at, GroundPoint { x: 1, z: 0 }, i as i64 * 3000000).x;
            }
            let start = std::time::Instant::now();
            c.window.update(q, c.water.epoch());
            *t = start.elapsed().as_nanos();
        }
        times.sort_unstable();
        println!(
            "window={mode} median_us={:.2} p95_us={:.2}",
            times[10] as f64 / 1000.,
            times[19] as f64 / 1000.
        );
    }
    super::lod::profile(at);
}

#[cfg(test)]
mod tests;
