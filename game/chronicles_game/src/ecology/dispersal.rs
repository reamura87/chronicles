//! Establish new permanent resource sites beyond the original forest.
use super::*;
const CAP: usize = 4096;
const TRIALS: usize = 24;

impl Ecosystem {
    pub fn valid_colonies(&self) -> bool {
        self.colonies.len() <= CAP
            && self.colonies.windows(2).all(|w| w[0] < w[1])
            && self.colonies.iter().all(|id| {
                id.source == Source::Tree
                    && id.seed == land().0
                    && id.x.unsigned_abs() < planet::EAST as u32
                    && id.z.unsigned_abs() < planet::POLE as u32
            })
    }
    pub fn established(&self, id: NodeId) -> bool {
        self.colonies.binary_search(&id).is_ok()
    }
    pub fn mature(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.colonies
            .iter()
            .copied()
            .filter(|&id| self.stage(id).is_none())
    }
    pub fn colonists(&self, corner: IVec2) -> impl Iterator<Item = terrain::Prop> + '_ {
        let span = terrain::SIDE * 10;
        let start = self.colonies.partition_point(|id| id.x < corner.x * 10);
        self.colonies[start..]
            .iter()
            .take_while(move |id| id.x < corner.x * 10 + span)
            .filter(move |id| {
                id.z >= corner.y * 10 && id.z < corner.y * 10 + span && self.stage(**id) != Some(0)
            })
            .map(|id| terrain::Prop {
                x: id.x,
                z: id.z,
                rock: false,
                size: 0.8 + 0.42 * land().hash(id.x, id.z, 8321),
                tint: land().hash(id.x, id.z, 8322),
            })
    }
    pub fn count(&self) -> usize {
        self.colonies.len()
    }
}

// Follow the measured current, falling back to channel direction only in
// still water. Stagnant ponds, open ocean and ungrounded seeds are sinks.
fn drift(c: &direct::Control, mut p: IVec2, salt: u64) -> Option<IVec2> {
    if !planet::home(p.x, p.y) {
        return drift_surface(|q|c.surface(q), p, salt);
    }
    for n in 0..24 {
        if p.abs().max_element() >= terrain::HALF - 1 || land().ocean(p.x as f32, p.y as f32) <= 0. {
            return None;
        }
        let i = hydro::index(p.x, p.y);
        if c.water.litres[i] < 12 {
            return Some(p);
        }
        let [x, z] = c.motion.flux.get(i).copied().unwrap_or([0, 0]);
        let dir = if x.abs() + z.abs() > 1 {
            Vec2::new(x as f32, z as f32).normalize()
        } else {
            let v = p.y as f32;
            if (p.x as f32 - land().river(v)).abs() > land().width(v) + 1. {
                return None;
            }
            Vec2::new(land().river(v + 1.) - land().river(v), 1.).normalize()
        };
        let eddy = (land().hash(p.x, p.y, salt + n) - 0.5) * 1.55;
        let next = p + (dir + dir.perp() * eddy).round().as_ivec2();
        if c.earth.vertex(next.x, next.y)
            > c.earth.vertex(p.x, p.y) + c.water.litres[i] as f32 / 1000. + 0.4
        {
            return None;
        }
        p = next;
    }
    None
}

// Follow the very same vector field used by the surface streaks. Gradual
// cross-stream drift strands buoyant seeds on the receding margin.
pub(super) fn drift_world(time: hydro::world::Epoch, p: IVec2, salt: u64) -> Option<IVec2> {
    drift_surface(|q|time.at(q.x,q.y),p,salt)
}
fn drift_surface(sample:impl Fn(IVec2)->hydro::world::Sample,mut p:IVec2,salt:u64)->Option<IVec2>{
    let side = if land().hash(p.x, p.y, salt) > 0.5 {
        1.
    } else {
        -1.
    };
    let mut residual = Vec2::ZERO;
    for n in 0..24 {
        if p.y.abs() >= planet::POLE / 10 || planet::home(p.x, p.y) {
            return None;
        }
        let water = sample(p);
        if water.site.ocean {
            return None;
        }
        if water.site.water < 0.012 {
            return Some(p);
        }
        if water.flow.length_squared() < 0.01 {
            return None;
        }
        let direction = water.flow.normalize();
        let cross = side * (0.19 + 0.39 * land().hash(p.x, p.y, salt.wrapping_add(n)));
        residual += direction + direction.perp() * cross;
        let delta = residual.round();
        residual -= delta;
        p += delta.as_ivec2();
        p.x = planet::wrap(p.x);
    }
    None
}

fn wind_target(id: NodeId, front: weather::Front, salt: u64) -> IVec2 {
    let p = IVec2::new(id.x.div_euclid(10), id.z.div_euclid(10));
    let air = if planet::home(p.x, p.y) {
        breeze::velocity(p.as_vec2(), (front.tick % 4096) as f32)
            + weather::vortex(front.storm, p.as_vec2()) * 0.18
    } else {
        climate::circulation(planet::latitude(p.y))
    };
    let q = air.normalize_or_zero();
    let offset = q * (3. + (air.length() * 11.).min(45.) * land().hash(id.x, id.z, salt))
        + q.perp() * (land().hash(id.z, id.x, salt + 1) - 0.5) * 4.;
    let out = p + offset.round().as_ivec2();
    IVec2::new(planet::wrap(out.x), out.y)
}

fn viable(c: &direct::Control, p: IVec2, front: weather::Front) -> bool {
    if p.y.abs() >= planet::POLE / 10 - 1 || c.paving.0.contains(&(p.x, p.y)) {
        return false;
    }
    let (zone, temp, moist) = if planet::home(p.x, p.y) {
        let pt = p.as_vec2();
        if pt.length() < 12.
            || land().path(pt.x, pt.y) < 2.
            || c.water.at(p.x, p.y) > 16
            || c.earth.steps(p.x, p.y) != 0
            || land().ocean(pt.x, pt.y) < 2.
        {
            return false;
        }
        let local = front.ocean.local(pt, biome::climate(pt.x, pt.y));
        let wet = c.water.soil[hydro::index(p.x, p.y)] as f32 / 26.;
        (
            c.water.ecology.zone(None, pt.x, pt.y),
            local.temp,
            local.moisture * 0.6 + 0.4 * wet,
        )
    } else {
        let sample = c.surface(p);
        let s = sample.site;
        let local = hydro::world::climate_at(p.x, p.y, s, front.tick);
        if s.ocean || s.bed < 0.18 || s.water > 0.016 || sample.channel || s.summit.growth()<0.4 {
            return false;
        }
        (
            s.zone(),
            local.temp,
            0.6 * local.moisture + 0.4 * sample.soil,
        )
    };
    vitality(zone, temp, moist, 0) > 0
}

pub(super) fn scatter(c: &mut direct::Control, engine: &SimulationEngine, front: weather::Front) {
    if front.pattern == weather::Pattern::Drought || c.water.ecology.count() >= CAP {
        return;
    }
    let mut sources: Vec<_> = c
        .sites
        .iter()
        .copied()
        .filter(|id| {
            id.source == Source::Tree
                && (id.x.abs().max(id.z.abs()) <= terrain::LIMIT
                    || c.water.ecology.established(*id))
                && !c.removed.contains(id)
                && !c.water.forest.fallen(*id)
        })
        .collect();
    // Sample distant forests around actual residents, never the survey camera.
    for (_, at) in engine.world().positions() {
        if at.x.abs().max(at.z.abs()) <= terrain::LIMIT {
            continue;
        }
        let key = IVec2::new(at.x.div_euclid(160), at.z.div_euclid(160));
        for i in -2..=2 {
            for j in -2..=2 {
                let origin = (key + IVec2::new(i, j)) * 16;
                sources.extend(
                    c.woodland(origin, true)
                        .into_iter()
                        .map(|p| p.id())
                        .filter(|id| !c.removed.contains(id)),
                );
            }
        }
    }
    sources.sort_unstable();
    sources.dedup();
    if sources.is_empty() {
        return;
    }
    let epoch = front.tick / PERIOD;
    let mut established = 0;
    for n in 0..TRIALS {
        if established >= 3 || c.water.ecology.count() >= CAP {
            break;
        }
        let salt = epoch.wrapping_mul(128) + n as u64 * 3;
        let id =
            sources[(land().hash(n as i32, 1, salt) * sources.len() as f32) as usize % sources.len()];
        let mut p = wind_target(id, front, salt);
        if !planet::home(p.x, p.y) || c.water.at(p.x, p.y) >= 12 {
            let Some(bank) = drift(c, p, salt) else {
                continue;
            };
            p = bank;
        }
        if !viable(c, p, front) {
            continue;
        }
        let node = NodeId {
            seed: land().0,
            x: p.x * 10 + 3,
            z: p.y * 10 + 3,
            source: Source::Tree,
        };
        let close = |q: &NodeId| {
            let dx = (node.x - q.x).abs();
            let dx = dx.min(2 * planet::EAST - dx);
            let dz = (node.z - q.z).abs();
            dx < 28 && dz < 28 && dx * dx + dz * dz < 28 * 28
        };
        if sources.iter().any(close)
            || c.sites.iter().any(close)
            || c.water.ecology.colonies.iter().any(close)
            || engine
                .world()
                .positions()
                .any(|(_, at)| node.position().distance_squared(at) < 25 * 25)
        {
            continue;
        }
        if !planet::home(p.x, p.y) {
            let tile = IVec2::new(p.x.div_euclid(16), p.y.div_euclid(16));
            if (-1..=1).any(|i| {
                (-1..=1).any(|j| {
                    c.woodland((tile + IVec2::new(i, j)) * 16, false)
                        .iter()
                        .any(|t| close(&t.id()))
                })
            }) {
                continue;
            }
        }
        let eco = &mut c.water.ecology;
        let k = eco.colonies.partition_point(|q| *q < node);
        eco.colonies.insert(k, node);
        let k = eco.growth.partition_point(|q| q.0 < node);
        eco.growth.insert(k, (node, 0));
        established += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn water_transport_tracks_measured_flow_to_dry_banks() {
        let mut c = direct::Control::default();
        let pool = IVec2::new(-8, 2);
        let i = hydro::index(pool.x, pool.y);
        c.water.litres.fill(0);
        c.water.litres[i] = 2000;
        c.motion.flux.resize(c.water.litres.len(), [0, 0]);
        for sign in [-1, 1] {
            c.motion.flux[i] = [100 * sign, 0];
            let bank = drift(&c, pool, 12).unwrap();
            assert_eq!(bank.x, pool.x + sign);
            assert_eq!(c.water.at(bank.x, bank.y), 0);
        }
    }
    #[test]
    fn trade_winds_cross_the_date_line() {
        let c = direct::Control::default();
        let front = weather::Front::new(&c.water);
        let id = NodeId {
            seed: land().0,
            x: -planet::EAST + 2,
            z: 0,
            source: Source::Tree,
        };
        let p = wind_target(id, front, 0);
        assert!((planet::WIDTH / 2 - 60..planet::WIDTH / 2).contains(&p.x));
    }
    #[test]
    fn world_rivers_carry_seeds_downstream_and_deposit_them() {
        let p = hydro::world::example();
        let time = hydro::world::Epoch::default();
        let flow = time.at(p.x, p.y).flow;
        assert!(
            (0..32).any(|salt| drift_world(time, p, salt).is_some_and(|q| time
                .at(q.x, q.y)
                .site
                .water
                < 0.012
                && (q - p).as_vec2().dot(flow) > 0.))
        );
    }

    #[test]
    fn unharvested_forest_establishes_persistent_new_sites() {
        let mut sim = preview_engine(true);
        direct::initialize(&mut sim);
        let mut c = direct::Control::default();
        c.water.soil.fill(25);
        c.water.mode = weather::Pattern::Monsoon;
        for _ in 0..12 {
            c.water.clock += PERIOD;
            advance(&mut c, &mut sim);
        }
        let eco = &c.water.ecology;
        assert!(eco.count() > 0 && eco.count() <= 36 && eco.valid(&c.sites));
        assert!(eco.colonies.iter().all(|id| !c.sites.contains(id)));
        let loaded: Ecosystem = serde_json::from_str(&serde_json::to_string(eco).unwrap()).unwrap();
        assert_eq!(eco, &loaded);
    }
}
