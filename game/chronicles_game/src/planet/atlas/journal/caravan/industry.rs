//! Live shifts for the starting settlement. Distant markets retain only
//! their aggregate workforce, with no additional entities or world meshes.
use super::*;
use Ware::*;
use chronicles_core::harvest::{Source, load::Loose};
use chronicles_mind::{
    era::Era,
    work::{self, MarketDay, Trade},
};
use chronicles_sim::caravan::commerce::{self, Activity};
use chronicles_time::DeterministicRng;

fn zone(seed: u64, p: GroundPoint) -> Zone {
    let at = metres(p);
    planet::continents::current(terrain::Region(seed))
        .sample(at.x, at.y)
        .climate()
        .zone()
}

// One gathering action uses the same yield as a playable resource site.
fn shift(work: &mut Activity, land: Zone, key: &str, slots: u32) {
    use Zone::*;
    match key {
        "miner" => {
            let stone = if matches!(land, Alpine | Tundra | Badlands | Desert | Savanna) {
                Source::Boulder.yield_amount().stone
            } else {
                Loose::Stone.yields().stone
            };
            work.supply(Stone, slots * stone);
        }
        "labourer" | "gatherer" | "factory_hand" => match land {
            Taiga | Temperate | Cherry | WestEurope | Tropical | Rainforest => {
                work.supply(Wood, slots * Source::Tree.yield_amount().wood)
            }
            Mediterranean | Wetland | Savanna => {
                work.supply(Clay, slots * Loose::Clay.yields().clay)
            }
            Alpine | Tundra | Desert | Badlands => {
                work.supply(Stone, slots * Loose::Stone.yields().stone)
            }
            Plains | Grassland => work.supply(Fibre, slots * Loose::Fibre.yields().fibre),
            Polar => {}
        },
        "farmer" if !matches!(land, Polar | Alpine | Tundra | Desert | Badlands) => {
            work.supply(Fibre, slots * Loose::Fibre.yields().fibre)
        }
        "potter" => work.use_goods(Clay, slots),
        "weaver" | "healer" | "nurse" => work.use_goods(Fibre, slots),
        "carpenter" | "innkeeper" | "miller" => work.use_goods(Wood, slots),
        "smith" | "knapper" => work.smiths += slots,
        _ => {}
    }
}

// Resolve the same era-specific job weights used by Society once per town.
// Each resident consumes a portion. Workshops still need today's inputs.
fn district(seed: u64, era: Era, depot: &Depot) -> Activity {
    let p = depot.location();
    let land = zone(seed, p);
    let mut rng = DeterministicRng::new(seed ^ ((p.x as u32 as u64) << 32) ^ p.z as u32 as u64);
    let mut work = Activity::default();
    let population = depot.district_size();
    work.use_goods(Food, population);
    let jobs = || work::jobs_in(era).filter(|j| j.rank <= chronicles_mind::soul::Rank::Notable);
    let total = jobs().map(|j| j.weight).sum();
    let mut food = 0.;
    for _ in 0..population {
        let mut pick = rng.range_u32(0, total);
        for j in jobs() {
            if pick < j.weight {
                shift(&mut work, land, j.key, 1);
                let barren = matches!(
                    land,
                    Zone::Polar
                        | Zone::Alpine
                        | Zone::Tundra
                        | Zone::Desert
                        | Zone::Badlands
                        | Zone::Taiga
                );
                if j.trade == Trade::Food && !(barren && matches!(j.key, "farmer" | "miller")) {
                    food += work::food_yield(j.wage, 1., 1.);
                }
                break;
            }
            pick -= j.weight;
        }
    }
    work.supply(Food, food as u32);
    work
}

// Count just enough live sites for today's shifts. A clear-cut stand
// contributes nothing until the ecology simulation restores its sites.
fn limit_sources(work: &mut Activity, c: &direct::Control) {
    let (mut wood, mut stone) = (0, 0);
    for id in &c.sites {
        if wood >= work.planned(Wood) && stone >= work.planned(Stone) {
            break;
        }
        if c.removed.contains(id) {
            continue;
        }
        match id.source {
            Source::Tree if !c.water.forest.fallen(*id) => wood += id.source.yield_amount().wood,
            Source::Boulder => stone += id.source.yield_amount().stone,
            _ => {}
        }
    }
    work.limit(Wood, wood);
    work.limit(Stone, stone);
}

#[cfg(test)]
pub(crate) fn daily(f: &mut Folk, sim: &mut SimulationEngine, c: &direct::Control) {
    village_day(f, sim, c, None);
}

pub(crate) fn village_day(f: &mut Folk, sim: &mut SimulationEngine, c: &direct::Control, village: Option<&build::Village>) {
    let supplied = build::warehouse::distribute(f,sim,village);
    let seed = roster::world_seed();
    if !roster::is_procedural()
        || !crate::realm::folded(seed)
        || (f.society.seat.is_none() && f.commerce.is_empty())
    {
        f.society.tick_village(None, &supplied);
        return;
    }
    register(&mut f.commerce, seed, HOME);
    let Some(home) = f.commerce.depot(HOME) else {
        f.society.tick_village(None, &supplied);
        return;
    };
    let today = commerce::day(sim);
    let mut market = MarketDay {
        meals: home.meals(),
        price: home.price(Food, today) as i64,
        ..Default::default()
    };
    let mut towns = Vec::new();
    for (&house, &at) in &f.migration.towns {
        let Some(d) = f.commerce.depot(at) else {
            continue;
        };
        let index = towns
            .iter()
            .position(|&(city, _, _)| city == at)
            .unwrap_or_else(|| {
                let work = Activity::default();
                let location = zone(seed, at);
                market.towns.push(MarketDay {
                    meals: d.meals(),
                    price: d.price(Food, today) as i64,
                    ..Default::default()
                });
                towns.push((at, location, work));
                towns.len() - 1
            });
        market.residents.insert(house, index);
    }
    // Family members without a rendered actor travel too. They cannot
    // work at the old market or draw from a second pantry on the road.
    if f.migration.walking() {
        for (k, p) in f.society.people.iter().enumerate() {
            if p.alive() && f.migration.leaving(p.household, &p.id) {
                market.away.push(k);
                market.road_meals.push((k, 0.));
            }
        }
    }
    roster::with_active(|r| {
        for (i, entry) in r.entries.iter().enumerate().take(f.minds_slice().len()) {
            let Some(k) = f.society.idx(f.mind(i)) else {
                continue;
            };
            if f.migration.leaving(f.society.people[k].household, f.mind(i)) {
                continue;
            }
            if f.travelling(&entry.id) || f.society.player.as_ref() == Some(f.mind(i)) {
                market.away.push(k);
                if f.provisions.contains_key(&entry.id) {
                    market.road_meals.push((k, 0.));
                }
            } else if !f.resettled(i)
                && f.society.people[k].job.as_deref() == Some("farmer")
                && sim.world().farm.beds().iter().any(|b| b.owner == entry.id)
            {
                market.field_hands.push(k);
            }
        }
    });
    f.society.tick_village(Some(&mut market), &supplied);
    roster::with_active(|r| provisions::rations(f, sim, r, &market.rations));
    let land = c.water.ecology.zone(None, 0., 0.);
    let mut work = Activity::default();
    work.use_goods(Wood, market.repairs);
    work.use_goods(Stone, market.repairs);
    for (p, slots) in f.society.people.iter().zip(market.worked) {
        if slots > 0
            && p.alive()
            && let Some(key) = p.job.as_deref()
        {
            if let Some(&k) = market.residents.get(&p.household) {
                let (_, zone, activity) = &mut towns[k];
                shift(activity, *zone, key, u32::from(slots));
            } else {
                shift(&mut work, land, key, u32::from(slots));
            }
        }
    }
    for ((at, _, mut work), m) in towns.into_iter().zip(market.towns) {
        work.use_goods(Wood, m.repairs);
        work.use_goods(Stone, m.repairs);
        f.commerce.newcomers(today, at, m.meals, work);
    }
    limit_sources(&mut work, c);
    let era = f.society.era;
    f.commerce
        .close_day(today, work, market.meals, |d| district(seed, era, d));
    roster::with_active(|r| migration::daily(f, sim, r, c, &market.rations));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_mind::{culture::CultureKey, standing::Standing};

    #[test]
    fn harvest_requires_a_worker_and_a_standing_resource() {
        let mut c = direct::Control::default();
        let tree = chronicles_core::harvest::NodeId {
            seed: 1,
            x: 0,
            z: 0,
            source: Source::Tree,
        };
        c.sites.clear();
        c.sites.insert(tree);
        let mut work = Activity::default();
        shift(&mut work, Zone::Taiga, "labourer", 0);
        assert_eq!(work.planned(Wood), 0);
        shift(&mut work, Zone::Taiga, "labourer", 2);
        limit_sources(&mut work, &c);
        assert_eq!(work.planned(Wood), Source::Tree.yield_amount().wood);
        c.removed.insert(tree);
        limit_sources(&mut work, &c);
        assert_eq!(work.planned(Wood), 0);
        shift(&mut work, Zone::Wetland, "labourer", 1);
        assert_eq!(work.planned(Clay), Loose::Clay.yields().clay);
    }

    #[test]
    fn a_saved_city_rebuilds_the_same_distant_workforce_at_daybreak() {
        let seed = crate::realm::begin(
            1068,
            Some(Standing::City),
            Some(crate::realm::Belt::Temperate),
        );
        terrain::elsewhere(Some(seed));
        let (_, mut sim, c, _, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: Era::Medieval,
                culture: Some(CultureKey::FirePeak),
                resident_count: 4,
                city: true,
                player_name: None,
                player_male: None,
            });
        let market = country::now().unwrap().trade_roads[0].market;
        register(&mut f.commerce, seed, market);
        register(&mut f.commerce, seed, HOME);
        assert!(f.commerce.depot(market).is_some());
        for _ in 0..sim.ticks_per_day() {
            sim.advance();
        }
        daily(&mut f, &mut sim, &c);
        let mut copy = f.clone();
        copy.commerce = serde_json::from_str(&serde_json::to_string(&f.commerce).unwrap()).unwrap();
        for _ in 0..sim.ticks_per_day() {
            sim.advance();
        }
        daily(&mut f, &mut sim, &c);
        daily(&mut copy, &mut sim, &c);
        for at in [market, HOME] {
            let before = f.commerce.depot(at).unwrap();
            let restored = copy.commerce.depot(at).unwrap();
            for w in Ware::ALL {
                assert_eq!(before.available(w, 2), restored.available(w, 2));
                assert_eq!(before.price(w, 2), restored.price(w, 2));
            }
        }
    }
}
