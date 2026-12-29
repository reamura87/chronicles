//! A 3x3 moving window of 16 m squares. Only harvested positions outlive the window.
use super::*;
use chronicles_core::harvest::load::Loose;
use std::collections::BTreeMap;
type Key = (i32, i32);

#[derive(Default)]
pub(super) struct Window {
    pub picked: BTreeMap<Key, Kind>,
    pub starter: usize,
    center: Option<Key>,
    tiles: BTreeMap<Key, Vec<Find>>,
    clock: u64,
}

impl Window {
    pub(super) fn from_save(starter: usize, picked: Vec<(i32, i32, Kind)>) -> Self {
        Self {
            starter,
            picked: picked.into_iter().map(|(x, z, k)| ((x, z), k)).collect(),
            ..default()
        }
    }
}

pub(super) fn delta(a: GroundPoint, b: GroundPoint) -> (i32, i32) {
    (
        (a.x - b.x + planet::EAST).rem_euclid(2 * planet::EAST) - planet::EAST,
        a.z - b.z,
    )
}
pub(super) fn distance(a: GroundPoint, b: GroundPoint) -> i64 {
    let (x, z) = delta(a, b);
    i64::from(x).pow(2) + i64::from(z).pow(2)
}
pub(super) fn depth(c: &direct::Control, p: GroundPoint) -> f32 {
    let (x, z) = (p.x.div_euclid(10), p.z.div_euclid(10));
    if planet::home(x, z) {
        c.water.depth(x, z)
    } else {
        c.surface(IVec2::new(x, z)).site.water
    }
}

/// What lies loose at a place of the ordinary world.
pub(crate) fn wild(c: &direct::Control, x: i32, z: i32) -> Option<Loose> {
    match candidate(c, x, z, terrain::land())? {
        Branch => Some(Loose::Branch),
        Stone => Some(Loose::Stone),
        Fruit => Some(Loose::Fruit),
        // Tall stands of it grow there already.
        Fibre => None,
    }
}

fn candidate(c: &direct::Control, x: i32, z: i32, land: terrain::Region) -> Option<Kind> {
    let roll = land.hash(x, z, 1764);
    let (climate, zone, bank, rocky) = if planet::home(x, z) {
        let (u, v) = (x as f32, z as f32);
        if !c.area.open(point(x, z)) || land.ocean(u, v) < 0. {
            return None;
        }
        let climate = biome::climate(u, v);
        (
            climate,
            climate.zone(),
            land.river_edge_dist(u, v) < 5. || land.lake_distance(u, v) < 4.,
            c.earth.vertex(x, z) > 4.,
        )
    } else {
        let s = c.surface(IVec2::new(x, z));
        if s.site.ocean || cave::at(IVec2::new(x, z)).is_some_and(|v| v.mouth_clear(point(x, z))) {
            return None;
        }
        let d = IVec2::new(3, 2);
        let near = c.surface(IVec2::new(planet::wrap(x + d.x), z + d.y));
        if s.site.summit.ice > 0.15
            || s.site.summit.lava > 0.1
            || s.site.summit.scorch > 0.5
            || s.site.summit.ash > 0.48
            || s.site.summit.trail > 0.5
        {
            return None;
        }
        if s.site.bed > crate::highlands::FOOT && !s.channel && !s.flood && s.site.water <= 0. {
            let h = crate::highlands::habitat(c, IVec2::new(x, z), s.site);
            if land.hash(x, z, 9825) < h.weight {
                return match roll {
                    _ if h.rock > 0.61 || h.frost > 0.82 => (roll < 0.75).then_some(Stone),
                    _ if roll < 0.18 + 0.35 * h.rock => Some(Stone),
                    _ if h.forest > 0.28 && roll < 0.58 => Some(Branch),
                    _ if h.grass > 0.5 && s.site.climate.temp > 5. && roll > 0.9 => Some(Fruit),
                    _ if h.grass > 0.2 => Some(Fibre),
                    _ => None,
                };
            }
        }
        (
            s.site.climate,
            s.site.zone(),
            s.channel || near.channel || near.site.water > 0.06 || near.site.ocean,
            s.site.bed > 1500. || s.wear > 0.1 || (near.site.bed - s.site.bed).abs() > 1.2,
        )
    };
    use biome::Zone::*;
    let damp = bank || climate.moisture > 0.33;
    let stony = bank || rocky || zone.bare() || matches!(zone, Alpine | Tundra);
    let woods = matches!(
        zone,
        Taiga | WestEurope | Cherry | Temperate | Tropical | Rainforest | Mediterranean
    );
    match roll {
        r if r < if stony { 0.46 } else { 0.14 } => Some(Stone),
        _ if matches!(zone, Polar | Alpine) => None,
        _ if bank && roll < 0.63 => Some(Branch),
        _ if zone.bare() && !bank => None,
        _ if damp && !zone.bare() && climate.temp > 6. && roll > 0.86 => Some(Fruit),
        _ if damp && roll > 0.62 || matches!(zone, Grassland | Savanna | Plains) && roll > 0.48 => {
            Some(Fibre)
        }
        _ if woods || bank || matches!(zone, Savanna | Wetland) && roll < 0.32 => Some(Branch),
        _ => None,
    }
}

fn generate(c: &direct::Control, key: Key) -> Vec<Find> {
    let land = terrain::land();
    let mut tile = Vec::new();
    // Jitter one sample per 4 m cell. Neighbours never share an ID, even at the dateline.
    for i in 0..16 {
        let (a, b) = (key.0 * 16 + 4 * (i % 4), key.1 * 16 + 4 * (i / 4));
        if b.abs() >= planet::POLE / 10 || land.hash(a, b, 1761) > 0.47 {
            continue;
        }
        let x = a + 1 + (land.hash(a, b, 1762) * 3.) as i32;
        let z = b + 1 + (land.hash(a, b, 1763) * 3.) as i32;
        if let Some(kind) = candidate(c, x, z, land) {
            tile.push(Find {
                point: point(x, z),
                kind,
                taken: false,
            });
        }
    }
    tile
}
impl Camp {
    pub(super) fn refresh(&mut self, c: &direct::Control, p: GroundPoint) {
        let center = (p.x.div_euclid(160), p.z.div_euclid(160));
        let w = &mut self.window;
        let moved = w.center != Some(center);
        if !moved && w.clock == c.water.clock / 8 {
            return;
        }
        // Preserve the index of the target until the interaction resolves.
        if matches!(self.motion.as_ref().map(|m| &m.work), Some(Work::Reach(_))) {
            return;
        }
        let period = crate::DAY as u64 / 6;
        let season = w.clock.saturating_mul(8) / period != c.water.clock / period;
        if season {
            w.tiles.clear();
        }
        if moved || season {
            w.tiles.retain(|&(x, z), _| {
                planet::wrap((x - center.0) * 16).abs() <= 16 && (z - center.1).abs() <= 1
            });
            for i in -1..=1 {
                for j in -1..=1 {
                    let key = (planet::wrap((center.0 + i) * 16) / 16, center.1 + j);
                    w.tiles.entry(key).or_insert_with(|| generate(c, key));
                }
            }
            w.center = Some(center);
        }
        w.clock = c.water.clock / 8;
        self.finds.truncate(w.starter);
        for f in w.tiles.values().flatten() {
            let g = IVec2::new(f.point.x.div_euclid(10), f.point.z.div_euclid(10));
            if !planet::home(g.x, g.y) {
                let terrain = c.surface(g).site.summit;
                if terrain.scorch > 0.5
                    || terrain.lava > 0.1
                    || terrain.ash > 0.48
                    || terrain.ice > 0.15
                {
                    continue;
                }
            }
            if w.picked.contains_key(&(f.point.x, f.point.z)) || depth(c, f.point) > 0.04 {
                continue;
            }
            if self.finds[..w.starter]
                .iter()
                .any(|s| distance(s.point, f.point) < 400)
            {
                continue;
            }
            self.finds.push(f.clone());
        }
    }
}
pub(crate) fn stream(
    mut timber: ResMut<timber::Timber>,
    c: Res<direct::Control>,
    session: Res<SimulationSession>,
) {
    if c.rushing() {
        return;
    }
    if let Some(n) = timber.night.as_mut()
        && let Some(s) = session.0.world().spatial_state(&direct::actor(0))
    {
        n.refresh(&c, s.position());
    }
}
