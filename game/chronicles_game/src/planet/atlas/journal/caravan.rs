//! Trade routes are planned in geographical coordinates, once at departure.
//! The simulation owns every step and the log, including when far off camera.
pub(crate) mod industry;
pub(crate) mod migration;
pub(crate) mod provisions;
use super::*;
use crate::{country, folk::Folk, life, ride, roster::Roster};
use chronicles_core::{WalkArea, harvest::stall::Ware};
use chronicles_mind::lang::Lang;
use chronicles_sim::caravan::commerce::{Commerce, Depot, HOME, Prospect};
use chronicles_sim::{
    SimulationEngine,
    caravan::{Log, Passage, Progress},
};

/// So many merchants of a town are under way at a time, and none in the
/// first two hours of a world.
const ABROAD: usize = 2;

fn nearby([x, z]: Point) -> bool {
    x.unsigned_abs().max(z.unsigned_abs()) <= country::FAR as u32
}

pub(super) fn market_exists(seed: u64, at: Point) -> bool {
    if nearby(at) {
        return terrain::land().0 == seed
            && country::now().is_some_and(|c| {
                c.trade_roads
                    .iter()
                    .any(|r| metres(r.market).to_array() == at)
            });
    }
    trade::cities(seed).iter().any(|c| c.at.to_array() == at)
}

pub(super) fn valid_track(seed: u64, p: &Passage) -> bool {
    if !p.valid(&planet::bounds())
        || p.market.x % 10 != 0
        || p.market.z % 10 != 0
        || !planet::home(p.road[0].x.div_euclid(10), p.road[0].z.div_euclid(10))
    {
        return false;
    }
    let at = metres(p.market).to_array();
    if nearby(at) {
        return terrain::land().0 == seed
            && country::now().is_some_and(|c| {
                c.trade_roads
                    .iter()
                    .any(|r| r.market == p.market && r.road.last() == p.road.last())
            });
    }
    market_exists(seed, at)
        && p.road.last().is_some_and(|gate| {
            gate.distance_squared(p.market)
                <= i128::from(country::STRAY + country::FAR).pow(2) * 200
        })
}

pub(crate) fn validate(
    folk: &Folk,
    roster: &Roster,
    sim: &SimulationEngine,
) -> Result<(), &'static str> {
    for (id, log) in &folk.caravans {
        if !roster.procedural
            || !roster.entries.iter().any(|e| e.id == *id)
            || !log.valid(id, &planet::bounds(), sim.tick())
            || !log
                .visited()
                .iter()
                .all(|p| valid_track(roster.world_seed, p))
            || log
                .current()
                .is_some_and(|j| !valid_track(roster.world_seed, j.passage()))
        {
            return Err("Invalid caravan itinerary");
        }
    }
    if !folk.migration.valid(folk, roster, sim) {
        return Err("Invalid household migration");
    }
    if !provisions::valid(folk, roster, sim) {
        return Err("Invalid food search");
    }
    if !folk.commerce.valid(&folk.caravans, sim, |p| {
        planet::bounds().bounds.contains(p)
            && p.x % 10 == 0
            && p.z % 10 == 0
            && market_exists(roster.world_seed, metres(p).to_array())
    }) {
        return Err("Invalid caravan cargo");
    }
    Ok(())
}

pub(crate) fn depot_name(seed: u64, p: GroundPoint, lang: Lang) -> String {
    if p == HOME {
        lang.pick("Home market", "Pasar asal").to_owned()
    } else {
        name(seed, metres(p).to_array(), lang)
    }
}

// Use the existing settlement and climatic region. Far cities need only
// their atlas entry, never their meshes, houses or a second population.
pub(crate) fn register(commerce: &mut Commerce, seed: u64, p: GroundPoint) {
    if commerce.depot(p).is_none()
        && let Some(depot) = opening_market(seed, p)
    {
        commerce.register(depot);
    }
}

pub(crate) fn opening_market(seed: u64, p: GroundPoint) -> Option<Depot> {
    use crate::realm::{self, Belt};
    use Ware::*;
    use chronicles_mind::standing::Standing;
    let home = realm::read(seed)?;
    let at = metres(p);
    let (rank, belt) = if p == HOME {
        (home.standing, home.belt)
    } else if nearby(at.to_array()) {
        let local = country::now()?;
        let q = local.neighbours.iter().find(|q| q.at == at)?;
        (q.town.standing, home.belt)
    } else {
        let city = trade::cities(seed).iter().find(|c| c.at == at)?;
        (city.standing, city.belt)
    };
    // Forests supply timber, wet fields fibre and food, arid towns minerals.
    // Larger centres produce tools and require provisions for their trades.
    let (produce, import) = match belt {
        Belt::Boreal => ([Wood, Fibre], [Food, Axe]),
        Belt::Temperate => ([Food, Wood], [Stone, Pick]),
        Belt::Mediterranean => ([Food, Clay], [Wood, Fibre]),
        Belt::Savanna => ([Stone, Clay], [Food, Wood]),
        Belt::Monsoon => ([Fibre, Food], [Stone, Axe]),
    };
    let (makers, needs) = if rank >= Standing::Town {
        ([Axe, Pick, Sword], [Wood, Stone, Food])
    } else {
        ([Wood, Food, Fibre], [Axe, Pick, Sword])
    };
    // Each town specialises in one of the trades its climate and size
    // already support. The extra work also consumes the corresponding input.
    let trades = [produce[0], produce[1], makers[0], makers[1], makers[2]];
    let specialty =
        trades[chronicles_mind::rand::index(seed, &[p.x as u64, p.z as u64], trades.len())];
    let required = match specialty {
        Wood => Axe,
        Stone => Pick,
        Food | Fibre => Clay,
        Clay => Wood,
        Axe | Pick | Sword => Stone,
    };
    Some(Depot::new(
        p,
        rank as u8,
        &[
            produce[0], produce[1], makers[0], makers[1], makers[2], specialty,
        ],
        &[import[0], import[1], needs[0], needs[1], needs[2], required],
    ))
}

pub(super) fn name(seed: u64, at: Point, lang: Lang) -> String {
    if nearby(at) {
        let rank = country::now()
            .and_then(|c| {
                c.neighbours
                    .iter()
                    .find(|q| q.at.to_array() == at)
                    .map(|q| q.town.standing.name().get(lang))
            })
            .unwrap_or(lang.pick("settlement", "permukiman"));
        let p = IVec2::from_array(at).as_vec2();
        return format!(
            "{rank} · {} ({} m)",
            terrain::Geo::compass_id(p),
            p.length().round()
        );
    }
    trade::cities(seed)
        .iter()
        .find(|c| c.at.to_array() == at)
        .map_or_else(String::new, |c| c.name.clone())
}

pub(crate) fn report(r: &Roster, f: &Folk, i: usize, lang: Lang) -> Option<String> {
    let log = f.caravans.get(&r.entries.get(i)?.id)?;
    let j = log.current()?;
    let market = j.passage().market;
    let place = name(r.world_seed, metres(market).to_array(), lang);
    let first = !log.visited().iter().any(|p| p.market == market);
    Some(match (lang, j.returning(), first) {
        (Lang::Id, true, _) => format!("Aku sudah sampai di {place} dan mencatat jalurnya."),
        (Lang::En, true, _) => format!("I've reached {place} and noted the route."),
        (Lang::Id, _, true) => format!(
            "Ini perjalanan pertamaku ke {place}. Jalurnya baru bisa kugambar setelah tiba."
        ),
        (Lang::En, _, true) => {
            format!("It's my first trip to {place}. I can draw the route once I arrive.")
        }
        (Lang::Id, _, _) => format!("Aku menuju {place} lagi."),
        (Lang::En, _, _) => format!("I'm on my way back to {place}."),
    })
}

// Join the public road from the merchant's actual position. The complete
// path out of town is found once, not rediscovered for every walking tick.
pub(crate) fn join(start: GroundPoint, area: &WalkArea, p: &Passage) -> Option<Passage> {
    let (k, &gate) = p.road.iter().enumerate().find(|(_, pt)| area.open(**pt))?;
    let mut road = vec![start];
    road.extend(area.route_far(start, gate)?);
    road.extend(
        p.road[k + 1..]
            .iter()
            .copied()
            .filter(|&pt| !area.bounds.contains(pt) || area.open(pt)),
    );
    road.dedup();
    (road.len() >= 2 && road.last() == p.road.last()).then_some(Passage {
        market: p.market,
        road,
    })
}

#[derive(Clone, Debug)]
pub(crate) struct Circuits {
    home: GroundPoint,
    breadth: usize,
    options: Vec<(GroundPoint, Option<Prospect>)>,
}

// Appraise by the distance between markets before requesting a route. Only
// the best candidate and any fallbacks for closed roads need pathfinding.
fn plan(
    sim: &SimulationEngine,
    f: &mut Folk,
    resident: &roster::ResidentEntry,
    profile: trade::Profile,
    start: GroundPoint,
    area: &WalkArea,
    seed: u64,
) -> Option<Passage> {
    let home = country::now()?;
    let commerce = &mut f.commerce;
    // Appraise the same market list until a promotion or a move changes
    // the trader's range. A day without a viable sale needs no allocation.
    if f.circuits
        .get(&resident.id)
        .is_none_or(|c| c.home != resident.home || c.breadth != profile.breadth())
    {
        register(commerce, seed, HOME);
        let local = home.trade_roads.iter().map(|p| p.market);
        let distant = trade::circuits(seed, resident)
            .into_iter()
            .filter(|at| !nearby(*at))
            .take(profile.breadth())
            .map(|[x, z]| GroundPoint {
                x: x * 10,
                z: z * 10,
            });
        let mut options = Vec::with_capacity(home.trade_roads.len() + profile.breadth());
        for at in local.chain(distant) {
            register(commerce, seed, at);
            options.push((at, None));
        }
        f.circuits.insert(
            resident.id.clone(),
            Circuits {
                home: resident.home,
                breadth: profile.breadth(),
                options,
            },
        );
    }
    let candidates = &mut f.circuits.get_mut(&resident.id)?.options;
    for (at, score) in candidates.iter_mut() {
        *score = commerce.prospect(sim, *at, start.distance_squared(*at).isqrt() as u64);
    }
    loop {
        let (k, _) = candidates
            .iter()
            .enumerate()
            .filter_map(|(k, (_, score))| Some((k, (*score)?)))
            .reduce(|a, b| if b.1.beats(a.1) { b } else { a })?;
        candidates[k].1 = None;
        let market = candidates[k].0;
        let at = metres(market).to_array();
        let path = if nearby(at) {
            home.trade_roads
                .iter()
                .find(|p| p.market == market)
                .and_then(|p| join(start, area, p))
        } else {
            home.market_road(at, || distant_road(seed, &home, at))
                .and_then(|p| join(start, area, &p))
        };
        if path.is_some() {
            return path;
        }
    }
}

fn distant_road(seed: u64, home: &country::Country, at: Point) -> Option<Passage> {
    let globe = planet::continents::Globe::new(terrain::Region(seed));
    let mut road = route::overland(globe, at)?;
    let (k, city) = trade::cities(seed)
        .iter()
        .enumerate()
        .find(|(_, c)| c.at.to_array() == at)?;
    *road.last_mut()? = country::trade_gate(k, city)?;
    let market = GroundPoint {
        x: at[0] * 10,
        z: at[1] * 10,
    };
    let mut path = Vec::new();
    if let Some(link) = home
        .trade_roads
        .iter()
        .min_by_key(|r| r.market.distance_squared(road[0]))
    {
        path.extend_from_slice(&link.road);
    } else {
        let dir = IVec2::from_array(at).as_vec2().normalize_or_zero();
        let gate = home
            .exits
            .iter()
            .max_by(|a, b| a.dot(dir).total_cmp(&b.dot(dir)))?;
        let g = (*gate * 10.).round().as_ivec2();
        path.push(GroundPoint { x: g.x, z: g.y });
    }
    path.extend(road);
    Some(Passage { market, road: path })
}

pub(crate) fn advance(
    sim: &mut SimulationEngine,
    r: &Roster,
    f: &mut Folk,
    c: &direct::Control,
    player: usize,
) {
    if !r.procedural
        || !crate::realm::folded(r.world_seed)
        || sim.is_paused()
        || terrain::land().0 != r.world_seed
    {
        return;
    }
    let tick = sim.tick();
    let day = u64::from(sim.ticks_per_day());
    let open = !life::night(sim) && !f.alert && !f.danger();
    let Some(here) = r
        .entries
        .get(player)
        .and_then(|e| sim.world().spatial_state(&e.id))
        .map(|p| p.position())
    else {
        return;
    };
    let bounds = planet::bounds();
    migration::advance(sim, r, f, c, player, open);
    if !f.provisions.is_empty() {
        provisions::advance(sim, r, f, c, player, open);
    }
    let mut abroad = f
        .caravans
        .values()
        .filter(|l| l.current().is_some())
        .count();
    let settled = tick >= day / 12;
    for (i, e) in r.entries.iter().enumerate() {
        if i == player || i >= f.minds_slice().len() {
            continue;
        }
        let id = &e.id;
        if f.provisions.contains_key(id) || f.migration.walking_id(id) || f.resettled(i) {
            continue;
        }
        let active = f.caravans.get(id).is_some_and(|l| l.current().is_some());
        if !active {
            // The existing clock spreads departures across the hour. No
            // generation, path search or career query on ordinary ticks.
            let hour = (day / 24).max(1);
            if !open
                || !settled
                || abroad >= ABROAD
                || tick % hour != i as u64 % hour
                || !f.without_errand(i)
                || f.bound(i)
                || f.works(i) != crate::folk::Works::No
                || f.caravans.get(id).is_some_and(|l| !l.ready(tick))
                || !sim
                    .world()
                    .character_life(id)
                    .is_ok_and(|life| life.is_alive())
            {
                continue;
            }
            let profile = trade::Profile::of(e, f, i);
            if !profile.travels() {
                continue;
            }
            let Some(state) = sim.world().spatial_state(id) else {
                continue;
            };
            if let Some(path) = plan(sim, f, e, profile, state.position(), &c.area, r.world_seed) {
                let log = f.caravans.entry(id.clone()).or_default();
                if log.depart(sim, id, path, &bounds) {
                    f.commerce.load(sim, id, log);
                    abroad += 1;
                }
            }
            continue;
        }
        let walk = open
            && f.without_errand(i)
            && !f.bound(i)
            && f.works(i) == crate::folk::Works::No
            && f.society
                .get(f.mind(i))
                .is_some_and(|p| !p.body.cold.collapsed);
        let log = f.caravans.get_mut(id).unwrap();
        let j = log.current().unwrap();
        let at = j.position();
        let local = c.area.bounds.contains(at) && c.area.bounds.contains(j.target());
        // Distant travel uses elapsed world time. Inside the visible range
        // one tick covers half a real second at the existing horse walk.
        let seen = at.distance_squared(here) <= i128::from(ride::CARAVAN_RANGE * 10).pow(2);
        let seconds = if seen || local {
            crate::TICK_SECONDS
        } else {
            86_400. / day as f32
        };
        let pace = if walk {
            (ride::drive::WALK * 10. * seconds).round().max(1.) as u32
        } else {
            0
        };
        let area = if local { &c.area } else { &bounds };
        match log.advance(sim, id, pace, area) {
            Progress::Blocked if local => {
                log.rejoin(area);
            }
            p @ (Progress::Market | Progress::Home | Progress::Interrupted) => {
                f.commerce.arrived(sim, id, log, p);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realm;
    use chronicles_mind::{culture::CultureKey, era::Era, standing::Standing};

    #[test]
    fn timber_is_cheaper_in_a_forest_than_in_a_dry_city_of_the_same_size() {
        let market = |belt| {
            let seed = realm::begin(1068, Some(Standing::City), Some(belt));
            opening_market(seed, HOME).unwrap()
        };
        let forest = market(realm::Belt::Boreal);
        let dry = market(realm::Belt::Savanna);
        assert!(forest.available(Ware::Wood, 0) > dry.available(Ware::Wood, 0));
        assert!(forest.price(Ware::Wood, 0) < dry.price(Ware::Wood, 0));
        assert!(dry.available(Ware::Stone, 0) > forest.available(Ware::Stone, 0));
    }

    #[test]
    fn caravan_reaches_a_generated_market_using_real_resident_positions() {
        let seed = realm::begin(1068, Some(Standing::City), Some(realm::Belt::Temperate));
        terrain::elsewhere(Some(seed));
        let (r, mut sim, c, village, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: Era::Medieval,
                culture: Some(CultureKey::FirePeak),
                resident_count: 4,
                city: true,
                player_name: None,
                player_male: None,
            });
        let home = country::now().unwrap();
        assert!(!home.trade_roads.is_empty());
        let id = &r.entries[2].id;
        let mut moved = false;
        let mut chores = crate::build::chores::Chores::default();
        for _ in 0..sim.ticks_per_day() / 2 {
            assert!(
                f.caravans
                    .values()
                    .filter(|l| l.current().is_some())
                    .count()
                    <= ABROAD
            );
            assert!(crate::needs::advance(&mut sim, Some(&c.area)));
            f.tick_with_village(&mut sim, &c, 0, Some(&village));
            advance(&mut sim, &r, &mut f, &c, 0);
            life::tick_lives(&mut sim, &r, &f, &c, Some(&village), 0);
            crate::needs::plan(&mut sim, 0, true, &f.kept());
            chores.step(
                &mut sim,
                &mut f,
                &r,
                village.town.as_deref(),
                &c.area,
                0,
                crate::TICK_SECONDS,
            );
            sim.drain_events();
            let Some(log) = f.caravans.get(id) else {
                continue;
            };
            let j = log.current().unwrap();
            assert_eq!(f.works(2), crate::folk::Works::No);
            assert_eq!(
                sim.world().spatial_state(id).unwrap().position(),
                j.position()
            );
            if !moved && j.position() != j.previous() {
                moved = true;
                assert!(log.visited().is_empty());
                assert!(!f.free(2) && f.kept().along.contains(&2));
                assert!(report(&r, &f, 2, Lang::Id).unwrap().contains("pertamaku"));
                let copy: Folk = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
                validate(&copy, &r, &sim).unwrap();
                assert_eq!(copy.commerce.route(id), Some([HOME, j.passage().market]));
                let available = |folk: &Folk| {
                    Ware::ALL.map(|w| {
                        folk.commerce.quote(
                            &sim,
                            &r.entries[0].id,
                            id,
                            chronicles_sim::caravan::commerce::Side::Buy,
                            w,
                        )
                    })
                };
                let before = available(&f);
                assert!(before.iter().any(Option::is_some));
                assert_eq!(available(&copy), before);
                assert_eq!(
                    copy.caravans[id].current().unwrap().position(),
                    j.position()
                );
            }
            if let Some(p) = log.visited().first() {
                assert!(moved && j.returning());
                assert!(report(&r, &f, 2, Lang::Id).unwrap().contains("mencatat"));
                assert!(
                    home.trade_roads
                        .iter()
                        .any(|r| r.market == p.market && r.road.last() == Some(&j.position()))
                );
                validate(&f, &r, &sim).unwrap();
                // A named intercity road is still available for appraisal, but
                // the merchant no longer has to alternate between destinations.
                let second = trade::circuits(seed, &r.entries[2])
                    .into_iter()
                    .filter(|at| !nearby(*at))
                    .find_map(|at| {
                        distant_road(seed, &home, at)
                            .and_then(|road| join(p.road[0], &c.area, &road))
                    })
                    .unwrap();
                assert!(valid_track(seed, &second));
                let k = trade::cities(seed)
                    .iter()
                    .position(|city| city.at == metres(second.market))
                    .unwrap();
                assert_eq!(country::gate(k).as_ref(), second.road.last());
                assert_eq!(log.visited(), std::slice::from_ref(p));
                return;
            }
        }
        panic!(
            "Merchant failed to arrive: free={} danger={} position={:?} goal={:?}",
            f.free(2),
            f.danger(),
            sim.world().spatial_state(id).unwrap().position(),
            f.caravans
                .get(id)
                .and_then(Log::current)
                .map(|j| j.target())
        );
    }
}
