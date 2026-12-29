//! Slow habitat memory and succession. Cells sample actual storage and
//! inundation independently of the active camera. No render entities in saves.
use super::*;
use biome::Zone;
use chronicles_core::harvest::{NodeId, Source};
use serde::{Deserialize, Serialize};
use terrain::land;
mod dispersal;
pub(super) mod wild;

const WIDTH: i32 = 32;
const CELLS: usize = (WIDTH * WIDTH) as usize;
const MATURE: u16 = 1200;
const PERIOD: u64 = DAY as u64 / 6;

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ecosystem {
    #[serde(default)]
    colonies: Vec<NodeId>,
    moisture: Vec<i16>,
    // Heat and water limited growth units, sorted by permanent resource ID.
    growth: Vec<(NodeId, u16)>,
}

fn index(x: f32, z: f32) -> usize {
    let u = (terrain::wrap(x.floor() as i32) + 128) / 8;
    let v = (z.floor() as i32 + 128).clamp(0, 255) / 8;
    (v * WIDTH + u) as usize
}

impl Ecosystem {
    pub fn valid(&self, sites: &gathering::Sites) -> bool {
        self.valid_colonies()
            && (self.moisture.is_empty() || self.moisture.len() == CELLS)
            && self.moisture.iter().all(|m| (-1000..=1000).contains(m))
            && self.growth.windows(2).all(|w| w[0].0 < w[1].0)
            && self.growth.iter().all(|&(id, n)| {
                n < MATURE
                    && id.source == Source::Tree
                    && (sites.contains(&id) || self.established(id) || planet::saved_tree(id))
            })
    }
    pub fn saplings(&self) -> usize {
        self.growth.iter().filter(|(_, age)| *age >= 120).count()
    }
    fn stage(&self, id: NodeId) -> Option<u16> {
        self.growth
            .binary_search_by_key(&id, |entry| entry.0)
            .ok()
            .map(|k| self.growth[k].1 / 120)
    }
    pub fn sprouted(&self, id: NodeId) -> bool {
        self.stage(id).is_some_and(|n| n > 0)
    }
    pub fn tree(&self, mut prop: terrain::Prop) -> terrain::Prop {
        if let Some(n) = self.stage(prop.id()) {
            prop.size *= 0.11 + 0.089 * f32::from(n);
        }
        prop
    }
    fn band(&self, k: usize) -> i16 {
        self.moisture.get(k).copied().unwrap_or(0) / 250
    }
    pub fn zone(&self, forced: Option<Zone>, x: f32, z: f32) -> Zone {
        if let Some(z) = forced {
            return z;
        }
        let mut c = biome::climate(x, z);
        let band = self.band(index(x, z));
        // A cold desert stays cold. Wet tropical forest can open into
        // savanna, a flooded lowland into marsh, and steppe can recover.
        c.moisture = (c.moisture + f32::from(band) * 0.115).clamp(0., 1.);
        c.zone()
    }
    pub fn dirty(&self, old: &Self) -> std::collections::BTreeSet<(i32, i32)> {
        let mut dirty = std::collections::BTreeSet::new();
        if self.colonies != old.colonies {
            for id in self.colonies.iter().chain(&old.colonies) {
                dirty.insert((id.x.div_euclid(160), id.z.div_euclid(160)));
            }
        }
        for k in 0..CELLS {
            if self.band(k) != old.band(k) {
                let x = (k as i32 % WIDTH) * 8 - 128;
                let z = (k as i32 / WIDTH) * 8 - 128;
                for i in [x - 2, x + 10] {
                    for j in [z - 2, z + 10] {
                        dirty.insert(terrain::tile((i.div_euclid(16), j.div_euclid(16))));
                    }
                }
            }
        }
        for &(id, _) in self.growth.iter().chain(&old.growth) {
            if self.stage(id) != old.stage(id) {
                dirty.insert((id.x.div_euclid(160), id.z.div_euclid(160)));
            }
        }
        dirty
    }
}

fn vitality(zone: Zone, temp: f32, moisture: f32, water: u32) -> u16 {
    use Zone::*;
    if zone == Polar || temp < -3. || water > if zone == Wetland { 550 } else { 170 } {
        return 0;
    }
    let (speed, minimum) = match zone {
        Rainforest | Tropical => (20., 0.35),
        Wetland => (15., 0.35),
        Temperate | WestEurope | Cherry => (12., 0.23),
        Mediterranean | Savanna => (9., 0.10),
        Taiga => (7., 0.17),
        Tundra | Alpine => (3., 0.11),
        Desert | Badlands => (3., 0.035),
        Grassland | Plains => (8., 0.14),
        Polar => return 0,
    };
    let heat = ((temp + 3.) / 12.).clamp(0., 1.);
    (speed * heat * ((moisture - minimum) / 0.23).clamp(0., 1.)).round() as u16
}

pub fn advance(c: &mut direct::Control, engine: &mut SimulationEngine) -> bool {
    if c.water.clock % PERIOD != 0 {
        return false;
    }
    let front = weather::Front::new(&c.water);
    dispersal::scatter(c, engine, front);
    let time = c.water.epoch();
    let lod=&c.water.lod;
    let eco = &mut c.water.ecology;
    eco.moisture.resize(CELLS, 0);
    for (k, memory) in eco.moisture.iter_mut().enumerate() {
        let x = (k as i32 % WIDTH) * 8 - 124;
        let z = (k as i32 / WIDTH) * 8 - 124;
        let p = Vec2::new(x as f32, z as f32);
        if land().ocean(p.x, p.y) <= 0. {
            continue;
        }
        let base = biome::climate(p.x, p.y);
        let local = front.ocean.local(p, base);
        let mut stored = 0.;
        for (a, b) in [
            (x - 2, z - 2),
            (x + 2, z - 2),
            (x - 2, z + 2),
            (x + 2, z + 2),
        ] {
            let i = hydro::index(a, b);
            stored +=
                ((c.water.soil[i] as f32 + c.water.litres[i] as f32 * 0.45) / 26.).min(1.) * 0.25;
        }
        let anomaly = if front.pattern == weather::Pattern::Drought {
            -1.
        } else {
            1.4 * (local.moisture - base.moisture) + stored * 0.84 - 0.27
        };
        let target = (1000. * anomaly.clamp(-1., 1.)) as i16;
        *memory += (target - *memory) / 36;
    }
    for id in c
        .removed
        .iter()
        .copied()
        .filter(|id| id.source == Source::Tree && (c.sites.contains(id) || planet::natural(*id)))
        .chain(c.water.forest.toppled().map(|(id, _, _)| id))
    {
        if let Err(k) = eco.growth.binary_search_by_key(&id, |entry| entry.0) {
            eco.growth.insert(k, (id, 0));
        }
    }
    let mut restored = false;
    let mut pending = std::mem::take(&mut eco.growth);
    pending.retain_mut(|(id, age)| {
        let (x, z) = (id.x.div_euclid(10), id.z.div_euclid(10));
        let (zone, temp, available, water) = if planet::home(x, z) {
            let p = Vec2::new(scene_units(id.x), scene_units(id.z));
            let i = hydro::index(x, z);
            let local = front.ocean.local(p, biome::climate(p.x, p.y));
            (
                eco.zone(None, p.x, p.y),
                local.temp,
                local.moisture * 0.52 + 0.48 * (c.water.soil[i] as f32 / 22.).min(1.),
                c.water.litres[i],
            )
        } else {
            let sample = lod.apply(IVec2::new(x,z),time.at(x,z));
            let s = sample.site;
            let local = hydro::world::climate_at(x, z, s, front.tick);
            (
                s.zone(),
                local.temp,
                local.moisture * 0.6 + 0.4 * sample.soil,
                (s.water * 1000.) as u32,
            )
        };
        if front.pattern != weather::Pattern::Drought && !c.paving.0.contains(&(x, z)) {
            *age += vitality(zone, temp, available, water);
        }
        if *age >= 120 {
            c.water.forest.decay(*id);
        }
        if *age < MATURE {
            return true;
        }
        // Delay solid trunks until all residents have stepped clear.
        if engine
            .world()
            .positions()
            .any(|(_, p)| id.position().distance_squared(p) <= 64)
            || (c.removed.contains(id) && !engine.renew_tree(*id))
        {
            *age = MATURE - 1;
            return true;
        }
        if eco.established(*id) {
            c.sites.insert(*id);
        }
        restored |= c.removed.remove(id) || eco.established(*id);
        false
    });
    eco.growth = pending;
    restored
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn growth_limits_differ_across_biomes() {
        use Zone::*;
        assert_eq!(vitality(Polar, 8., 0.9, 0), 0);
        assert_eq!(vitality(Taiga, -8., 0.8, 0), 0);
        assert_eq!(vitality(Rainforest, 30., 0.12, 0), 0);
        assert!(vitality(Desert, 30., 0.2, 0) > 0);
        assert!(vitality(Wetland, 25., 0.9, 250) > 0);
        assert_eq!(vitality(Plains, 25., 0.9, 250), 0);
        assert!(vitality(Tropical, 26., 0.9, 0) > vitality(Tundra, 6., 0.9, 0));
    }

    #[test]
    fn dry_spell_halts_regrowth_then_a_tree_can_be_harvested_again() {
        let mut sim = preview_engine(true);
        direct::initialize(&mut sim);
        let mut c = direct::Control::default();
        for (x, z, s) in [(0, -1, 0.55), (-1, 0, 6.55), (0, 1, 1.25)] {
            c.direction = GroundPoint { x, z };
            c.walk(0, &mut sim, s);
        }
        let actor = direct::actor(0);
        let p = sim.world().spatial_state(&actor).unwrap().position();
        let id = sim.world().harvest.nearest(p, &c.sites).unwrap();
        sim.gather(&actor, id, &c.sites).unwrap();
        c.removed.insert(id);
        c.water.mode = weather::Pattern::Drought;
        for _ in 0..48 {
            c.water.clock += PERIOD;
            advance(&mut c, &mut sim);
        }
        assert_eq!(c.water.ecology.stage(id), Some(0));
        assert!(c.water.ecology.band(index(-13., 3.)) < 0);
        c.water.mode = weather::Pattern::Monsoon;
        c.water.soil.fill(22);
        let mut sprouts = false;
        for _ in 0..480 {
            c.water.clock += PERIOD;
            let restored = advance(&mut c, &mut sim);
            if c.water.ecology.sprouted(id) {
                sprouts = true;
                assert!(sim.gather(&actor, id, &c.sites).is_err());
            }
            if restored && !c.removed.contains(&id) {
                break;
            }
        }
        assert!(sprouts && !c.removed.contains(&id));
        assert!(sim.world().harvest_valid());
        sim.gather(&actor, id, &c.sites).unwrap();
        assert_eq!(sim.world().harvest.carried(&actor).wood, 6);
        assert!(sim.world().harvest_valid());
    }
}
