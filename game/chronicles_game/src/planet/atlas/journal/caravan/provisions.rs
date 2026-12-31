//! An unmet household meal can send an adult out on foot. These journeys
//! do not spawn a wagon or give the traveller a merchant's maps.
use super::*;
use chronicles_core::{
    BiologicalNeedKind,
    harvest::load::{Loose, Patch},
};
use chronicles_mind::soul::Need;
use chronicles_sim::{
    SimulationCommand,
    caravan::{Journey, commerce::day},
};

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Search {
    log: Option<Log>,
    fruit: Option<Patch>,
}

impl Search {
    pub(crate) fn journey(&self) -> Option<&Journey> {
        self.log.as_ref()?.current()
    }

    pub(crate) fn activity(&self) -> &'static str {
        match self.journey() {
            None => "Kelaparan, mencari makanan",
            Some(j) if j.returning() => "Pulang dari mencari makanan",
            Some(_) if self.fruit.is_some() => "Mencari buah liar",
            Some(_) => "Mencari makan di pasar tetangga",
        }
    }

    pub(crate) fn label(&self) -> &'static str {
        if self.journey().is_some_and(Journey::returning) {
            "Pulang · "
        } else {
            "Mencari makan · "
        }
    }
}

pub(super) fn valid(f: &Folk, r: &Roster, sim: &SimulationEngine) -> bool {
    f.provisions.iter().all(|(id, s)| {
        if !r.procedural
            || !r.entries.iter().any(|e| e.id == *id)
            || f.caravans
                .get(id)
                .is_some_and(|log| log.current().is_some())
        {
            return false;
        }
        let Some(log) = &s.log else {
            return s.fruit.is_none();
        };
        let Some(j) = log.current() else { return false };
        let p = j.passage();
        log.valid(id, &planet::bounds(), sim.tick())
            && match s.fruit {
                Some(fruit) => {
                    fruit.kind == Loose::Fruit
                        && fruit.position() == p.market
                        && p.road.last() == Some(&p.market)
                }
                None => {
                    nearby(metres(p.market).to_array())
                        && valid_track(r.world_seed, p)
                        && f.commerce.depot(p.market).is_some()
                }
            }
    })
}

/// Apply only a real shortfall or the recovery of a hungry household.
/// Do not override the ordinary metabolism of a well supplied resident.
pub(super) fn rations(f: &mut Folk, sim: &mut SimulationEngine, r: &Roster, meals: &[Option<f32>]) {
    for (i, e) in r.entries.iter().enumerate().take(f.minds_slice().len()) {
        let Some(k) = f.society.idx(f.mind(i)) else {
            continue;
        };
        let Some(fed) = meals.get(k).copied().flatten() else {
            continue;
        };
        let id = &e.id;
        if f.migration.walking_id(id) || f.provisions.get(id).is_some_and(|s| s.journey().is_some())
        {
            continue;
        }
        if f.migration.settled(f.society.people[k].household) {
            if let Ok(n) = sim.world().biological_needs(id) {
                let level = (fed * 100.).round() as u8;
                if n.food != level {
                    let _ = sim.execute(SimulationCommand::SetBiologicalNeedLevel {
                        character: id.clone(),
                        kind: BiologicalNeedKind::Food,
                        level,
                    });
                }
            }
            continue;
        }
        if !f.lives(i) || f.society.player.as_ref() == Some(f.mind(i)) {
            f.provisions.remove(id);
            continue;
        }
        let Ok(n) = sim.world().biological_needs(id) else {
            continue;
        };
        let level = if fed < 1. {
            let level = n.food.min((fed * 100.).round() as u8);
            if level <= crate::needs::threshold(BiologicalNeedKind::Food) && !f.minor(i) {
                f.provisions.entry(id.clone()).or_default();
            }
            level
        } else if f.provisions.remove(id).is_some() {
            100
        } else {
            continue;
        };
        if level != n.food {
            let _ = sim.execute(SimulationCommand::SetBiologicalNeedLevel {
                character: id.clone(),
                kind: BiologicalNeedKind::Food,
                level,
            });
        }
    }
}

fn destination(
    sim: &SimulationEngine,
    r: &Roster,
    f: &mut Folk,
    c: &direct::Control,
    i: usize,
    at: GroundPoint,
) -> Option<(Passage, Option<Patch>)> {
    let h = f.society.get(f.mind(i))?.household as usize;
    let purse = f.society.households.get(h)?.wallet;
    if purse > 0
        && let Some(home) = country::now()
    {
        let mut best = None;
        for road in &home.trade_roads {
            if !road
                .road
                .last()
                .is_some_and(|&p| !c.area.bounds.contains(p) || c.area.open(p))
            {
                continue;
            }
            register(&mut f.commerce, r.world_seed, road.market);
            let Some(market) = f.commerce.depot(road.market) else {
                continue;
            };
            let price = market.price(Ware::Food, day(sim)) as i64;
            if price > purse || market.available(Ware::Food, day(sim)) == 0 {
                continue;
            }
            // No more walkers than there are meals. This is not a reservation:
            // a real sale or consumption on the way can exhaust this stock.
            let bound = f
                .provisions
                .values()
                .filter_map(Search::journey)
                .filter(|j| !j.returning() && j.passage().market == road.market)
                .count();
            if bound >= market.available(Ware::Food, day(sim)) as usize {
                continue;
            }
            let key = (price, road.market.distance_squared(at));
            if best.is_none_or(|(prior, _)| key < prior) {
                best = Some((key, road));
            }
        }
        if let Some((_, road)) = best
            && let Some(path) = join(at, &c.area, road)
        {
            return Some((path, None));
        }
    }
    let fruit = build::fruit_near(c, sim, at, |p| {
        f.provisions.values().any(|s| s.fruit == Some(p))
    })?;
    let market = fruit.position();
    let mut road = vec![at];
    road.extend(c.area.route_far(at, market)?);
    Some((Passage { market, road }, Some(fruit)))
}

fn eat(sim: &mut SimulationEngine, f: &mut Folk, c: &direct::Control, i: usize, id: &CharacterId) {
    let search = &f.provisions[id];
    let Some(k) = f.society.idx(f.mind(i)) else {
        return;
    };
    let h = f.society.people[k].household as usize;
    let before = sim.world().biological_needs(id).map_or(0, |n| n.food);
    let ate = match search.fruit {
        Some(p) => build::ripe(c, p) && build::eat_fruit(sim, id, p).is_ok(),
        None => f.commerce.eat_at_gate(
            sim,
            id,
            search.log.as_ref().unwrap(),
            &mut f.society.households[h].wallet,
        ),
    };
    if ate && let Ok(n) = sim.world().biological_needs(id) {
        let eaten = if search.fruit.is_some() {
            f32::from(n.food.saturating_sub(before)) / 100.
        } else {
            1.
        };
        f.society.people[k].body.nutrition.supplement(eaten);
        f.society.people[k]
            .needs
            .set(Need::Hunger, f32::from(n.food) / 100.);
    }
}

pub(super) fn advance(
    sim: &mut SimulationEngine,
    r: &Roster,
    f: &mut Folk,
    c: &direct::Control,
    player: usize,
    open: bool,
) {
    let hour = u64::from((sim.ticks_per_day() / 24).max(1));
    let bounds = planet::bounds();
    for (i, e) in r.entries.iter().enumerate().take(f.minds_slice().len()) {
        let id = &e.id;
        let Some(search) = f.provisions.get(id) else {
            continue;
        };
        if i == player || !f.lives(i) || !sim.world().character_life(id).is_ok_and(|l| l.is_alive())
        {
            f.provisions.remove(id);
            continue;
        }
        let Some(state) = sim.world().spatial_state(id) else {
            continue;
        };
        let at = state.position();
        let walking = search.journey();
        if walking.is_none() && sim.tick() % hour != i as u64 % hour {
            continue;
        }
        if !open
            || !f.without_errand(i)
            || f.bound(i)
            || f.works(i) != crate::folk::Works::No
            || f.society
                .get(f.mind(i))
                .is_none_or(|p| p.body.cold.collapsed || p.body.faint(&f.society.rules.body))
        {
            continue;
        }
        let hungry = || {
            sim.world()
                .biological_needs(id)
                .is_ok_and(|n| n.food <= crate::needs::threshold(BiologicalNeedKind::Food))
        };
        if let Some(j) = walking {
            let area = if c.area.bounds.contains(at) && c.area.bounds.contains(j.target()) {
                &c.area
            } else {
                &bounds
            };
            let pace = f.pace(i);
            let log = f.provisions.get_mut(id).unwrap().log.as_mut().unwrap();
            match log.errand_step(sim, id, pace, area) {
                Progress::Blocked => {
                    if !log.rejoin(area) {
                        *f.provisions.get_mut(id).unwrap() = Search::default();
                    }
                }
                Progress::Market => eat(sim, f, c, i, id),
                Progress::Home | Progress::Interrupted => {
                    if sim
                        .world()
                        .biological_needs(id)
                        .is_ok_and(|n| n.food <= crate::needs::threshold(BiologicalNeedKind::Food))
                    {
                        *f.provisions.get_mut(id).unwrap() = Search::default();
                    } else {
                        f.provisions.remove(id);
                    }
                }
                _ => {}
            }
        } else if !hungry() {
            f.provisions.remove(id);
        } else if state.need_visit().is_none()
            && !f.minor(i)
            && !f
                .society
                .get(f.mind(i))
                .is_some_and(|p| f.migration.gathering(p.household))
            && let Some((road, fruit)) = destination(sim, r, f, c, i, at)
        {
            let mut log = Log::default();
            if log.depart(sim, id, road, &bounds) {
                *f.provisions.get_mut(id).unwrap() = Search {
                    log: Some(log),
                    fruit,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realm;
    use chronicles_mind::{culture::CultureKey, era::Era, standing::Standing};

    #[test]
    fn penniless_walkers_share_the_players_fruit_supply() {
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
        let i = (1..r.entries.len())
            .find(|&i| !f.minor(i) && !f.bound(i))
            .unwrap();
        let id = &r.entries[i].id;
        let h = f.society.get(f.mind(i)).unwrap().household as usize;
        f.society.households[h].wallet = 0;
        let fruit = build::loose_near(&c, HOME, Loose::Fruit).unwrap();
        let start = [-1, 1]
            .into_iter()
            .map(|dx| GroundPoint {
                x: fruit.x + dx,
                z: fruit.z,
            })
            .find(|&pt| c.area.open(pt))
            .unwrap();
        assert!(sim.relocate_debug(id, start, &c.area).unwrap());
        sim.execute(SimulationCommand::SetBiologicalNeedLevel {
            character: id.clone(),
            kind: BiologicalNeedKind::Food,
            level: 0,
        })
        .unwrap();
        f.provisions.insert(id.clone(), Search::default());
        for _ in 0..(sim.ticks_per_day() / 24 + 3) {
            sim.advance();
            advance(&mut sim, &r, &mut f, &c, 0, true);
            if sim.world().biological_needs(id).unwrap().food > 0 {
                break;
            }
        }
        let p = f.provisions[id].fruit.expect("walk to a ripe patch");
        assert!(sim.world().harvest.is_picked(p, sim.tick()));
        let meal = sim.world().biological_needs(id).unwrap().food;
        assert!((1..100).contains(&meal));
        assert!(build::eat_fruit(&mut sim, id, p).is_err());
        assert_eq!(sim.world().biological_needs(id).unwrap().food, meal);
        assert_eq!(f.society.households[h].wallet, 0);
    }

    #[test]
    fn an_empty_larder_sends_a_resident_to_a_real_market_and_back() {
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
        let i = (1..r.entries.len())
            .find(|&i| !f.minor(i) && !f.bound(i))
            .unwrap();
        let id = &r.entries[i].id;
        let k = f.society.idx(f.mind(i)).unwrap();
        let h = f.society.people[k].household as usize;
        f.society.player = Some(f.mind(0).clone());
        for p in &mut f.society.people {
            p.job = None;
        }
        for house in &mut f.society.households {
            house.food = 0.;
            house.wallet = 100;
        }
        register(&mut f.commerce, seed, HOME);
        let quantity = f.commerce.depot(HOME).unwrap().available(Ware::Food, 0);
        assert_eq!(
            f.commerce
                .issue(&mut sim, &r.entries[0].id, Ware::Food, quantity),
            quantity
        );
        for _ in 0..sim.ticks_per_day() {
            sim.advance();
        }
        industry::daily(&mut f, &mut sim, &c);
        assert!(f.provisions.contains_key(id));
        assert!(!f.provisions.contains_key(&r.entries[0].id));
        assert_eq!(sim.world().biological_needs(id).unwrap().food, 0);
        assert_eq!(f.society.households[h].food, 0.);
        f.provisions.retain(|key, _| key == id);
        let purse = f.society.households[h].wallet;
        let home = sim.world().spatial_state(id).unwrap().position();
        let mut target = None;
        let mut served = false;
        for _ in 0..sim.ticks_per_day() * 3 {
            sim.advance();
            advance(&mut sim, &r, &mut f, &c, 0, true);
            sim.drain_events();
            let Some(j) = f.journey(id) else {
                if served {
                    break;
                }
                continue;
            };
            assert!(!f.caravans.contains_key(id));
            assert!(!f.free(i));
            let at = j.passage().market;
            let shop = f.commerce.depot(at).unwrap();
            if j.returning() {
                let (market, meals, price) = target.unwrap();
                assert_eq!(at, market);
                assert_eq!(shop.meals() + 1., meals);
                assert_eq!(f.society.households[h].wallet, purse - price);
                assert_eq!(sim.world().biological_needs(id).unwrap().food, 100);
                served = true;
            } else if target.is_none() {
                assert_eq!(f.society.households[h].wallet, purse);
                target = Some((at, shop.meals(), shop.price(Ware::Food, 1) as i64));
                f = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
                super::super::validate(&f, &r, &sim).unwrap();
            }
        }
        assert!(served && !f.provisions.contains_key(id));
        assert_eq!(sim.world().spatial_state(id).unwrap().position(), home);
    }
}
