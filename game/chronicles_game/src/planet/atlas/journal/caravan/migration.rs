//! Decisions are made at the daily market close. Only families actually
//! travelling need movement updates. Households share a pantry at both ends.
use super::*;
use chronicles_core::{Village, VillageStatus, VillageTier};
use chronicles_ids::VillageId;
use chronicles_mind::{standing::Standing, work::STORE_DAYS};
use chronicles_sim::{SimulationCommand, caravan::Journey};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Migration {
    shortage: BTreeMap<u32, u32>,
    last_day: Option<u64>,
    // Household index in Society, stable across births and deaths.
    pub(crate) towns: BTreeMap<u32, GroundPoint>,
    groups: Vec<Group>,
    /// A gate-to-yard walk in the receiving town, independent of trader maps.
    streets: BTreeMap<CharacterId, Log>,
    /// Those the player took over on the way. They go where the player
    /// goes, and still live here when their family has settled elsewhere.
    stayed: BTreeSet<CharacterId>,
    pub(crate) refresh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    house: u32,
    market: GroundPoint,
    walkers: Vec<(CharacterId, Log)>,
}

fn village_id(at: GroundPoint) -> VillageId {
    VillageId(format!("market-{}-{}", at.x, at.z))
}

impl Migration {
    pub(crate) fn street(&self, id: &CharacterId) -> Option<&Journey> {
        self.streets.get(id)?.current()
    }

    pub(crate) fn walking(&self) -> bool {
        !self.groups.is_empty()
    }
    pub(crate) fn journey(&self, id: &CharacterId) -> Option<&Journey> {
        self.groups
            .iter()
            .flat_map(|g| &g.walkers)
            .find(|(who, _)| who == id)?
            .1
            .current()
    }
    pub(crate) fn walking_id(&self, id: &CharacterId) -> bool {
        self.journey(id).is_some()
    }
    pub(super) fn gathering(&self, house: u32) -> bool {
        self.shortage
            .get(&house)
            .is_some_and(|&days| days >= STORE_DAYS)
    }
    pub(super) fn en_route(&self, house: u32) -> bool {
        self.groups.iter().any(|g| g.house == house)
    }
    /// Whether this member of the household is under way with the others.
    pub(super) fn leaving(&self, house: u32, who: &CharacterId) -> bool {
        self.en_route(house) && !self.stayed.contains(who)
    }
    pub(crate) fn settled(&self, house: u32) -> bool {
        self.towns.contains_key(&house)
    }
    /// Whether this member of the household lives in the other town.
    pub(crate) fn moved(&self, house: u32, who: &CharacterId) -> bool {
        self.settled(house) && !self.stayed.contains(who)
    }

    pub(super) fn valid(&self, f: &Folk, r: &Roster, sim: &SimulationEngine) -> bool {
        let house = |h: &u32| (*h as usize) < f.society.households.len();
        let market = |at: &GroundPoint| {
            *at != HOME && nearby(metres(*at).to_array()) && f.commerce.depot(*at).is_some()
        };
        let mut people = BTreeSet::new();
        let mut houses = BTreeSet::new();
        self.streets.iter().all(|(id, l)| {
            r.entries.iter().find(|e| &e.id == id).is_some_and(|e| {
                l.current().is_none_or(|j| {
                    j.passage().market == e.home
                        && j.passage().road == e.waypoints
                        && l.valid(id, &planet::bounds(), sim.tick())
                })
            })
        }) && self.stayed.iter().all(|who| f.society.get(who).is_some())
            && self.shortage.keys().all(house)
            && self.towns.iter().all(|(h, at)| {
                house(h) && market(at) && sim.world().village(&village_id(*at)).is_ok()
            })
            && self.groups.iter().all(|g| {
                house(&g.house)
                    && houses.insert(g.house)
                    && !self.settled(g.house)
                    && market(&g.market)
                    && !g.walkers.is_empty()
                    && g.walkers.iter().all(|(id, l)| {
                        people.insert(id)
                            && r.entries.iter().any(|e| e.id == *id)
                            && !f.provisions.contains_key(id)
                            && f.caravans.get(id).is_none_or(|l| l.current().is_none())
                            && l.valid(id, &planet::bounds(), sim.tick())
                            && l.current().is_some_and(|j| {
                                j.passage().market == g.market
                                    && valid_track(r.world_seed, j.passage())
                            })
                    })
            })
    }
}

// Families can compare a road's actual market with home. Price captures
// demand relative to stores. Spare meals and a shorter road break ties.
fn candidates(
    f: &Folk,
    roads: &[Passage],
    size: usize,
    day: u64,
    populations: &[usize],
) -> impl Iterator<Item = usize> + use<> {
    let local = f
        .commerce
        .depot(HOME)
        .map_or(0, |home| home.price(Ware::Food, day));
    let mut ranked: Vec<_> = roads
        .iter()
        .enumerate()
        .filter_map(|(k, p)| {
            let d = f.commerce.depot(p.market)?;
            let price = d.price(Ware::Food, day);
            let moving: usize = f
                .migration
                .groups
                .iter()
                .filter(|g| g.market == p.market)
                .map(|g| populations[g.house as usize])
                .sum();
            let stock = d.available(Ware::Food, day) as usize;
            (stock.saturating_sub(moving) >= size && price < local && !d.scarce(Ware::Food))
                .then_some((
                    (
                        price,
                        std::cmp::Reverse(stock.saturating_sub(moving)),
                        HOME.distance_squared(p.market),
                    ),
                    k,
                ))
        })
        .collect();
    ranked.sort_unstable();
    ranked.into_iter().map(|(_, k)| k)
}

pub(super) fn daily(
    f: &mut Folk,
    sim: &mut SimulationEngine,
    r: &Roster,
    c: &direct::Control,
    portions: &[Option<f32>],
) {
    let today = chronicles_sim::caravan::commerce::day(sim);
    if f.migration.last_day.is_some_and(|day| day >= today) {
        return;
    }
    if f.migration
        .last_day
        .is_some_and(|day| day.saturating_add(1) != today)
    {
        f.migration.shortage.clear();
    }
    f.migration.last_day = Some(today);
    if !f.commerce.depot(HOME).is_some_and(|d| d.scarce(Ware::Food)) {
        f.migration.shortage.clear();
        return;
    }
    let mut affected = BTreeSet::new();
    let mut populations = vec![0usize; f.society.households.len()];
    let mut protected = BTreeSet::new();
    for (p, meal) in f.society.people.iter().zip(portions) {
        if !p.alive() {
            continue;
        }
        populations[p.household as usize] += 1;
        if p.is_player || f.society.player.as_ref() == Some(&p.id) {
            protected.insert(p.household);
        }
        if meal.is_some_and(|n| n < 1.) && !f.migration.settled(p.household) {
            affected.insert(p.household);
        }
    }
    // Only households with an embodied resident have a physical departure.
    let mut present = BTreeMap::<u32, Vec<usize>>::new();
    for i in 0..r.entries.len().min(f.minds_slice().len()) {
        let Some(p) = f.society.get(f.mind(i)).filter(|p| p.alive()) else {
            continue;
        };
        if affected.contains(&p.household)
            && !protected.contains(&p.household)
            && !f.migration.en_route(p.household)
        {
            present.entry(p.household).or_default().push(i);
        }
    }
    f.migration.shortage.retain(|h, _| present.contains_key(h));
    for (h, indices) in present {
        let days = f.migration.shortage.entry(h).or_default();
        *days = days.saturating_add(1);
        if *days < STORE_DAYS {
            continue;
        }
        let active: Vec<_> = indices.into_iter().map(|i| (i, &r.entries[i])).collect();
        if !active.iter().any(|(i, _)| !f.minor(*i))
            || active.iter().any(|(i, e)| {
                !f.free(*i)
                    || f.bound(*i)
                    || f.condition(*i).faint
                    || f.works(*i) != crate::folk::Works::No
                    || !sim
                        .world()
                        .character_life(&e.id)
                        .is_ok_and(|l| l.is_alive())
            })
        {
            if !active.iter().any(|(_, e)| {
                f.provisions
                    .get(&e.id)
                    .is_some_and(|s| s.journey().is_some())
            }) {
                f.migration.shortage.insert(h, STORE_DAYS - 1);
            }
            continue;
        }
        let Some(country) = country::now() else {
            f.migration.shortage.insert(h, STORE_DAYS - 1);
            continue;
        };
        let roads = &country.trade_roads;
        for road in roads {
            register(&mut f.commerce, r.world_seed, road.market);
        }
        // A closed gate or a blocked approach for one family member
        // disqualifies that route for all of them. Try the next market.
        let mut options = candidates(f, roads, populations[h as usize], today, &populations);
        let Some((road, paths)) = options.find_map(|k| {
            let road = &roads[k];
            let paths: Option<Vec<_>> = active
                .iter()
                .map(|(_, e)| {
                    let at = sim.world().spatial_state(&e.id)?.position();
                    join(at, &c.area, road).filter(|p| valid_track(r.world_seed, p))
                })
                .collect();
            paths.map(|paths| (road, paths))
        }) else {
            // No viable destination. Continue short trips for meals.
            f.migration.shortage.insert(h, STORE_DAYS - 1);
            continue;
        };
        let mut group = Group {
            house: h,
            market: road.market,
            walkers: Vec::with_capacity(active.len()),
        };
        for ((_, e), path) in active.iter().zip(paths) {
            let mut log = Log::default();
            if !log.depart(sim, &e.id, path, &planet::bounds()) {
                break;
            }
            group.walkers.push((e.id.clone(), log));
        }
        if group.walkers.len() == active.len() {
            for (id, _) in &group.walkers {
                f.provisions.remove(id);
            }
            for (i, _) in &active {
                let who = f.mind(*i).clone();
                f.migration.stayed.remove(&who);
            }
            f.migration.groups.push(group);
            f.migration.shortage.remove(&h);
        }
    }
}

fn settle(sim: &mut SimulationEngine, r: &Roster, g: &Group, commerce: &Commerce) -> bool {
    let id = village_id(g.market);
    if sim.world().village(&id).is_err() {
        let Some(country) = country::now() else {
            return false;
        };
        let Some(q) = country.neighbours.iter().find(|q| q.at == metres(g.market)) else {
            return false;
        };
        let tier = match q.town.standing {
            Standing::Hamlet => VillageTier::Hamlet,
            Standing::Village => VillageTier::Village,
            Standing::Town | Standing::LargeTown => VillageTier::Town,
            _ => VillageTier::City,
        };
        let village = Village {
            id: id.clone(),
            name: depot_name(r.world_seed, g.market, Lang::Id),
            people: commerce
                .depot(g.market)
                .map_or(0, |d| u64::from(d.district_size())),
            tier,
            status: VillageStatus::Alive,
            founded: sim.date().year,
            culture: None,
            religion: None,
            chief: None,
        };
        if sim.execute(SimulationCommand::AddVillage(village)).is_err() {
            return false;
        }
    }
    if !sim
        .world()
        .village(&id)
        .is_ok_and(|v| v.status == VillageStatus::Alive)
    {
        return false;
    }
    for (who, _) in &g.walkers {
        if sim
            .execute(SimulationCommand::MoveCharacterToVillage {
                character: who.clone(),
                village: id.clone(),
            })
            .is_err()
        {
            return false;
        }
    }
    true
}

/// Whoever the player has become walks by the player's will alone. The rest
/// of the family goes on without them.
fn release(r: &Roster, f: &mut Folk, player: usize) {
    if !f.migration.walking() {
        return;
    }
    let Some(e) = r.entries.get(player) else {
        return;
    };
    if !f.migration.walking_id(&e.id) {
        return;
    }
    for g in &mut f.migration.groups {
        g.walkers.retain(|(id, _)| *id != e.id);
    }
    f.migration.groups.retain(|g| !g.walkers.is_empty());
    let who = f.mind(player).clone();
    f.migration.stayed.insert(who);
}

pub(super) fn advance(
    sim: &mut SimulationEngine,
    r: &Roster,
    f: &mut Folk,
    c: &direct::Control,
    player: usize,
    open: bool,
) {
    if !f.migration.streets.is_empty() {
        routines(sim, r, f, player, open);
    }
    release(r, f, player);
    if !open || !f.migration.walking() {
        return;
    }
    let mut groups = std::mem::take(&mut f.migration.groups);
    groups.retain_mut(|g| {
        g.walkers
            .retain(|(id, _)| sim.world().character_life(id).is_ok_and(|l| l.is_alive()));
        if g.walkers.is_empty() {
            return false;
        }
        let mut pace = crate::needs::PACE;
        for (id, log) in &g.walkers {
            let Some(i) = r.entries.iter().position(|e| e.id == *id) else {
                return false;
            };
            if sim
                .world()
                .spatial_state(id)
                .is_none_or(|s| Some(s.position()) != log.current().map(Journey::position))
            {
                return false;
            }
            if !f.without_errand(i) || f.condition(i).faint {
                return true;
            }
            pace = pace.min(f.pace(i));
        }
        let bounds = planet::bounds();
        // Members join from different homes. Wait at each common road
        // junction for those who have a longer approach or need a detour.
        let remaining = g
            .walkers
            .iter()
            .filter_map(|(_, l)| l.current())
            .filter(|j| !j.returning())
            .map(|j| j.passage().road.len() - j.leg())
            .max()
            .unwrap_or(0);
        for (id, log) in &mut g.walkers {
            let Some(j) = log.current() else { return false };
            if j.returning() || j.passage().road.len() - j.leg() < remaining {
                continue;
            }
            let area = if c.area.bounds.contains(j.position()) && c.area.bounds.contains(j.target())
            {
                &c.area
            } else {
                &bounds
            };
            match log.advance(sim, id, pace, area) {
                Progress::Interrupted => return false,
                Progress::Blocked => {
                    log.rejoin(area);
                }
                _ => {}
            }
        }
        if g.walkers
            .iter()
            .any(|(_, l)| !l.current().is_some_and(Journey::returning))
        {
            return true;
        }
        if !settle(sim, r, g, &f.commerce) {
            return true;
        }
        for (id, _) in &g.walkers {
            f.migration.streets.insert(id.clone(), Log::default());
        }
        f.migration.towns.insert(g.house, g.market);
        f.migration.refresh = true;
        false
    });
    f.migration.groups = groups;
}

// The starting settlement's navigation grid ends at its outskirts.
// In another town, follow the surveyed street from the gate to the new
// home, rest there at night, and return to work during market hours.
fn routines(sim: &mut SimulationEngine, r: &Roster, f: &mut Folk, player: usize, open: bool) {
    let bounds = planet::bounds();
    let work = open && life::market_hours(sim);
    let tick = sim.tick();
    for (i, e) in r.entries.iter().enumerate().take(f.minds_slice().len()) {
        if i == player
            || !f.migration.streets.contains_key(&e.id)
            || !f.lives(i)
            || !f.without_errand(i)
            || f.condition(i).faint
        {
            continue;
        }
        let Some(at) = sim.world().spatial_state(&e.id).map(|s| s.position()) else {
            continue;
        };
        let pace = f.pace(i);
        let Some(log) = f.migration.streets.get_mut(&e.id) else {
            continue;
        };
        if let Some(j) = log.current() {
            if (!j.returning() || work)
                && log.errand_step(sim, &e.id, pace, &bounds) == Progress::Home
            {
                // Local residents can leave work the same evening.
                *log = Log::default();
            }
        } else if !work
            && log.ready(tick)
            && e.waypoints.len() > 1
            && e.waypoints.first() == Some(&at)
        {
            log.depart(
                sim,
                &e.id,
                Passage {
                    market: e.home,
                    road: e.waypoints.clone(),
                },
                &bounds,
            );
        }
        if at == e.home || (at == e.hangout_spot && e.waypoints.len() == 1) {
            use chronicles_core::BiologicalNeedKind::{Sleep, Water};
            for kind in [Water, Sleep] {
                if (kind == Water || life::night(sim))
                    && sim
                        .world()
                        .biological_needs(&e.id)
                        .is_ok_and(|n| n.level(kind) <= crate::needs::threshold(kind))
                {
                    let _ = sim.execute(SimulationCommand::SetBiologicalNeedLevel {
                        character: e.id.clone(),
                        kind,
                        level: 100,
                    });
                }
            }
        }
    }
}

fn house_route(
    q: &country::Neighbour,
    c: &direct::Control,
    at: GroundPoint,
    gate: GroundPoint,
    house: u32,
) -> Vec<GroundPoint> {
    let houses = &q.town.houses;
    let yard = houses
        .get(house as usize % houses.len().max(1))
        .and_then(|b| b.porch_or_yard_point())
        .map(|v| GroundPoint {
            x: at.x + v.x,
            z: at.z + v.z,
        })
        .filter(|&a| !c.area.bounds.contains(a) || c.area.open(a))
        .unwrap_or(at);
    let mut area = planet::bounds();
    let shift = |p: GroundPoint| GroundPoint {
        x: at.x + p.x,
        z: at.z + p.z,
    };
    area.obstacles = q
        .town
        .obstacles()
        .into_iter()
        .chain(houses.iter().filter_map(|h| h.footprint_rect(2)))
        .map(|rect| chronicles_core::WalkRect {
            min: shift(rect.min),
            max: shift(rect.max),
        })
        .collect();
    // Use the open street closest to the selected home.
    let point = q
        .town
        .ways
        .keys()
        .map(|&(x, z)| {
            shift(GroundPoint {
                x: x * 10,
                z: z * 10,
            })
        })
        .filter(|&p| p != gate && area.open(p))
        .min_by_key(|p| p.distance_squared(yard));
    let path = point
        .and_then(|p| area.route_far(gate, p))
        .filter(|path| !path.is_empty());

    let mut points = vec![gate];
    if let Some(path) = path {
        points.extend(path);
    }
    points
}

/// Change routine anchors only when the last family member has arrived.
pub(crate) fn refresh(r: &mut Roster, f: &mut Folk, c: &direct::Control, sim: &SimulationEngine) {
    let Some(country) = country::now() else {
        return;
    };
    // One survey and path search per newly settled household, even
    // when several family members arrive in the same tick.
    let mut routes = BTreeMap::new();
    for (i, e) in r.entries.iter_mut().enumerate().take(f.minds_slice().len()) {
        let Some(p) = f.society.get(f.mind(i)) else {
            continue;
        };
        let Some(&at) = f.migration.towns.get(&p.household) else {
            continue;
        };
        let Some(q) = country.neighbours.iter().find(|q| q.at == metres(at)) else {
            continue;
        };
        if !p.alive() || !f.migration.streets.contains_key(&e.id) || e.work_spot == at {
            continue;
        }
        let gate = sim
            .world()
            .spatial_state(&e.id)
            .map_or(at, |s| s.position());
        let path = routes
            .entry(p.household)
            .or_insert_with(|| house_route(q, c, at, gate, p.household));
        e.waypoints.clone_from(path);
        e.home = path.last().copied().unwrap_or(gate);
        e.home_building = None;
        e.yard_spot = Some(e.home);
        e.work_spot = at;
        e.hangout_spot = gate;
        e.routine_spots.clear();
    }
    r.activate();
    f.migration.refresh = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realm;
    use chronicles_mind::{culture::CultureKey, era::Era};
    use chronicles_sim::caravan::commerce::Activity;

    /// A family of two, residents 1 and 2, on the road to another town.
    fn departed() -> (Roster, SimulationEngine, direct::Control, Folk, u32) {
        let seed = realm::begin(1068, Some(Standing::City), Some(realm::Belt::Temperate));
        terrain::elsewhere(Some(seed));
        let (r, mut sim, c, _, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: Era::Medieval,
                culture: Some(CultureKey::FirePeak),
                resident_count: 4,
                city: true,
                player_name: None,
                player_male: None,
            });
        f.society.player = Some(f.mind(0).clone());
        let h = f.society.households.len() as u32;
        let mut home = f.society.households[0].clone();
        home.id = h;
        f.society.households.push(home);
        register(&mut f.commerce, seed, HOME);
        let country = country::now().unwrap();
        let mut group = None;
        for road in &country.trade_roads {
            let paths: Option<Vec<_>> = [1, 2]
                .iter()
                .map(|&i| {
                    let at = sim.world().spatial_state(&r.entries[i].id)?.position();
                    join(at, &c.area, road).filter(|p| valid_track(seed, p))
                })
                .collect();
            let Some(paths) = paths else { continue };
            register(&mut f.commerce, seed, road.market);
            let mut walkers = Vec::new();
            for (i, path) in [1, 2].into_iter().zip(paths) {
                let mut log = Log::default();
                assert!(log.depart(&mut sim, &r.entries[i].id, path, &planet::bounds()));
                walkers.push((r.entries[i].id.clone(), log));
            }
            group = Some(Group { house: h, market: road.market, walkers });
            break;
        }
        for i in [1, 2] {
            let k = f.society.idx(f.mind(i)).unwrap();
            f.society.people[k].household = h;
        }
        f.migration.groups.push(group.expect("a road out of town"));
        (r, sim, c, f, h)
    }

    #[test]
    fn a_family_goes_on_when_the_player_becomes_one_of_them() {
        let (mut r, mut sim, c, mut f, h) = departed();
        sim.advance();
        advance(&mut sim, &r, &mut f, &c, 0, true);
        assert_eq!(f.migration.groups[0].walkers.len(), 2);
        // The player takes over the first of them, on the way.
        f.society.player = Some(f.mind(1).clone());
        sim.advance();
        advance(&mut sim, &r, &mut f, &c, 1, true);
        assert!(!f.travelling(&r.entries[1].id), "the player walks freely");
        assert!(f.travelling(&r.entries[2].id), "the other one goes on");
        assert!(f.migration.valid(&f, &r, &sim));
        for _ in 0..sim.ticks_per_day() * 3 {
            sim.advance();
            advance(&mut sim, &r, &mut f, &c, 1, true);
            sim.drain_events();
            if f.migration.refresh {
                break;
            }
        }
        assert!(f.migration.settled(h), "the journey ends in the other town");
        let home = r.entries[1].home;
        refresh(&mut r, &mut f, &c, &sim);
        assert!(f.resettled(2));
        // Whoever was left behind keeps their home and their days in it,
        // also once the player has become somebody else.
        assert!(!f.resettled(1));
        assert_eq!(r.entries[1].home, home);
        let copy: Folk = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert!(copy.migration.valid(&copy, &r, &sim) && !copy.resettled(1));
    }

    #[test]
    fn nobody_is_left_to_travel_when_the_player_was_alone() {
        let (r, mut sim, c, mut f, h) = departed();
        f.migration.groups[0].walkers.pop();
        advance(&mut sim, &r, &mut f, &c, 1, false);
        assert!(!f.migration.walking() && !f.migration.settled(h));
        assert!(f.migration.valid(&f, &r, &sim));
    }

    #[test]
    fn crisis_moves_a_household_once_after_everyone_reaches_the_gate() {
        let seed = realm::begin(1068, Some(Standing::City), Some(realm::Belt::Temperate));
        terrain::elsewhere(Some(seed));
        let (mut r, mut sim, c, _, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: Era::Medieval,
                culture: Some(CultureKey::FirePeak),
                resident_count: 4,
                city: true,
                player_name: None,
                player_male: None,
            });
        f.society.player = Some(f.mind(0).clone());
        let h = f.society.households.len() as u32;
        let mut home = f.society.households[0].clone();
        home.id = h;
        home.food = 0.;
        home.wallet = 100;
        f.society.households.push(home);
        let mut portions = vec![None; f.society.people.len()];
        for i in [1, 2] {
            let k = f.society.idx(f.mind(i)).unwrap();
            f.society.people[k].household = h;
            portions[k] = Some(0.);
        }
        let player = f.society.idx(f.mind(0)).unwrap();
        portions[player] = Some(0.);
        register(&mut f.commerce, seed, HOME);
        let amount = f.commerce.depot(HOME).unwrap().available(Ware::Food, 0);
        assert_eq!(
            f.commerce
                .issue(&mut sim, &r.entries[0].id, Ware::Food, amount),
            amount
        );
        let roads = country::now().unwrap();
        // A sound market has enough to feed this family. Also test that
        // a city that is just as hungry cannot be picked instead.
        let mut hungry = f.clone();
        for road in &roads.trade_roads {
            hungry
                .commerce
                .register(Depot::new(road.market, 1, &[], &[Ware::Food]));
            f.commerce
                .register(Depot::new(road.market, 1, &[Ware::Food], &[]));
        }
        assert!(
            candidates(&hungry, &roads.trade_roads, 2, 0, &[])
                .next()
                .is_none()
        );
        assert!(
            candidates(&f, &roads.trade_roads, usize::MAX, 0, &[])
                .next()
                .is_none()
        );
        let period = sim.ticks_per_day();
        sim.rescale_day(24).unwrap();
        // A recovered household starts over, even in a scarce town.
        daily(&mut f, &mut sim, &r, &c, &portions);
        assert_eq!(f.migration.shortage.get(&h), Some(&1));
        for _ in 0..24 {
            sim.advance();
        }
        daily(&mut f, &mut sim, &r, &c, &vec![Some(1.); portions.len()]);
        assert!(f.migration.shortage.is_empty());
        for _ in 0..24 {
            sim.advance();
        }
        for _ in 1..STORE_DAYS {
            daily(&mut f, &mut sim, &r, &c, &portions);
            daily(&mut f, &mut sim, &r, &c, &portions);
            assert!(!f.migration.walking());
            for _ in 0..24 {
                sim.advance();
            }
        }
        sim.rescale_day(period).unwrap();
        daily(&mut f, &mut sim, &r, &c, &portions);
        assert_eq!(f.migration.groups.len(), 1);
        let at = f.migration.groups[0].market;
        assert_eq!(f.migration.groups[0].walkers.len(), 2);
        assert!(!f.travelling(&r.entries[0].id));
        let initial = sim
            .world()
            .spatial_state(&r.entries[1].id)
            .unwrap()
            .position();
        sim.advance();
        advance(&mut sim, &r, &mut f, &c, 0, false);
        assert_eq!(
            sim.world()
                .spatial_state(&r.entries[1].id)
                .unwrap()
                .position(),
            initial
        );
        let mut resumed = false;
        for _ in 0..sim.ticks_per_day() * 3 {
            sim.advance();
            advance(&mut sim, &r, &mut f, &c, 0, true);
            sim.drain_events();
            if f.migration.refresh {
                break;
            }
            if !resumed
                && sim
                    .world()
                    .spatial_state(&r.entries[1].id)
                    .unwrap()
                    .position()
                    != initial
            {
                (f, sim) =
                    serde_json::from_str(&serde_json::to_string(&(&f, &sim)).unwrap()).unwrap();
                super::super::validate(&f, &r, &sim).unwrap();
                for i in [1, 2] {
                    assert!(
                        sim.world()
                            .character(&r.entries[i].id)
                            .unwrap()
                            .home_village
                            .is_none()
                    );
                }
                resumed = true;
            }
        }
        assert!(resumed && f.migration.refresh);
        refresh(&mut r, &mut f, &c, &sim);
        for i in [1, 2] {
            assert!(f.resettled(i));
            assert_eq!(r.entries[i].work_spot, at);
            assert_eq!(
                sim.world()
                    .character(&r.entries[i].id)
                    .unwrap()
                    .home_village
                    .as_ref(),
                Some(&village_id(at))
            );
            assert!(!f.travelling(&r.entries[i].id));
        }
        assert_eq!(r.entries[1].home, r.entries[2].home);
        assert_eq!(r.entries[1].waypoints, r.entries[2].waypoints);
        assert!(!f.resettled(0));
        assert!(f.migration.valid(&f, &r, &sim));
        // The routine also survives an overnight save at the receiving town.
        sim.advance();
        advance(&mut sim, &r, &mut f, &c, 0, false);
        let copy: Folk = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        super::super::validate(&copy, &r, &sim).unwrap();
        // A subsequent day spends the destination's pantry.
        let before = f.commerce.depot(at).unwrap().meals();
        for i in [1, 2] {
            let k = f.society.idx(f.mind(i)).unwrap();
            f.society.people[k].job = None;
        }
        let day = chronicles_sim::caravan::commerce::day(&sim);
        f.commerce
            .close_day(day, Activity::default(), 0., |_| Activity::default());
        for _ in 0..sim.ticks_per_day() {
            sim.advance();
        }
        industry::daily(&mut f, &mut sim, &c);
        let after = f.commerce.depot(at).unwrap().meals();
        assert!(
            after < before,
            "market {before} -> {after}, day {day}, pantry {:?}, households {:?}, procedural {} folded {}",
            f.society.households[h as usize],
            [1, 2].map(|i| f.society.get(f.mind(i)).unwrap().household),
            r.procedural,
            crate::realm::folded(r.world_seed)
        );
    }
}
