//! The contents of a sheet are fixed at quotation. A vendor can share their
//! speciality and journeys, never the entire catalogue or the buyer's fog.
use super::*;
use crate::{
    folk::Folk,
    needs,
    roster::{LifeRole, ResidentEntry, Roster},
};
use chronicles_core::{
    ResourceAction, TRADE_REACH,
    harvest::{Source, stall::Ware},
};
use chronicles_mind::{
    lang::Lang,
    lore::Level,
    rand::{hash_str, index},
    standing::Standing,
    work::{Job, Trade, job},
};
use chronicles_sim::SimulationEngine;
use planet::{continents::Globe, plates::City};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Kind {
    River,
    Timber,
    Stone,
    House,
    District,
    Gate,
    Market,
    Garden,
    Forge,
    Monument,
    Water,
}

impl Kind {
    pub(super) fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::River => lang.pick("river", "sungai"),
            Self::Timber => lang.pick("timber", "kayu"),
            Self::Stone => lang.pick("stone", "batu"),
            Self::House => lang.pick("house", "rumah"),
            Self::District => lang.pick("district", "permukiman"),
            Self::Gate => lang.pick("gate", "gerbang"),
            Self::Market => lang.pick("market", "pasar"),
            Self::Garden => lang.pick("farmland", "kebun"),
            Self::Forge => lang.pick("forge", "bengkel pandai besi"),
            Self::Monument => lang.pick("landmark", "penanda kota"),
            Self::Water => lang.pick("water", "tempat minum"),
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sheet {
    // Enum keys keep this JSON-compatible. These are reports, not visits.
    pub(super) places: BTreeMap<Kind, BTreeSet<Point>>,
    // Exact world coordinates, independent of the order of the city catalogue.
    pub(super) towns: BTreeSet<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) tracks: Vec<chronicles_sim::caravan::Passage>,
}

pub(super) fn cities(seed: u64) -> &'static [City] {
    Globe::new(terrain::Region(seed))
        .plates
        .map_or(&[], |p| p.cities())
}

impl Sheet {
    fn empty(&self) -> bool {
        self.places.is_empty() && self.towns.is_empty()
    }

    pub(super) fn valid(&self, seed: u64, valid: impl Fn(&Point) -> bool) -> bool {
        !self.empty()
            && self
                .places
                .values()
                .all(|points| !points.is_empty() && points.iter().all(&valid))
            && self
                .towns
                .iter()
                .all(|at| super::caravan::market_exists(seed, *at))
            && self.tracks.iter().all(|p| {
                self.towns.contains(&metres(p.market).to_array())
                    && super::caravan::valid_track(seed, p)
            })
    }

    fn remove_known(&mut self, notes: &Notes) {
        self.places.retain(|_, points| {
            points.retain(|at| {
                !notes.seen(*at)
                    && !notes.told.values().any(|stops| stops.contains(at))
                    && !notes
                        .bought
                        .values()
                        .any(|old| old.places.values().any(|s| s.contains(at)))
            });
            !points.is_empty()
        });
        // Seeing a market on arrival does not teach the road the seller used.
        // A prior purchase for that destination still prevents a second charge.
        self.towns
            .retain(|at| !notes.bought.values().any(|old| old.towns.contains(at)));
        self.tracks
            .retain(|p| self.towns.contains(&metres(p.market).to_array()));
    }

    fn extend(&mut self, other: Sheet) {
        self.tracks.extend(other.tracks);
        for (kind, places) in other.places {
            self.places.entry(kind).or_default().extend(places);
        }
        self.towns.extend(other.towns);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Profile {
    // Daily work in the active settlement and a lifelong profession are
    // independent. A guard can also tend a garden.
    role: LifeRole,
    job: Option<&'static Job>,
    level: Level,
    years: i64,
}

impl Profile {
    pub(super) fn of(npc: &ResidentEntry, folk: &Folk, i: usize) -> Self {
        let career = folk
            .minds_slice()
            .get(i)
            .and_then(|id| folk.society.career(id));
        Self {
            role: npc.role,
            job: career.as_ref().map(|c| c.job),
            level: career.as_ref().map_or(Level::Apprentice, |c| c.level),
            years: career.map_or(0, |c| c.years),
        }
    }

    pub(super) fn travels(self) -> bool {
        self.role == LifeRole::Merchant
            || self
                .job
                .is_some_and(|j| matches!(j.key, "trader" | "driver"))
    }

    // An additional familiar place or circuit at each existing career grade.
    pub(super) fn breadth(self) -> usize {
        match self.level {
            Level::Apprentice => 1,
            Level::Journeyman => 2,
            Level::Master => 3,
        }
    }
}

fn offset(a: IVec2, b: IVec2) -> IVec2 {
    IVec2::new(planet::wrap(b.x - a.x), b.y - a.y)
}

fn distance(a: IVec2, b: IVec2) -> i64 {
    offset(a, b).as_i64vec2().length_squared()
}

// The closest trading centre in each direction is a possible circuit.
// Stable preferences differ between traders and persist on promotion.
pub(super) fn circuits(seed: u64, npc: &ResidentEntry) -> Vec<Point> {
    let home = metres(npc.home);
    let globe = Globe::new(terrain::Region(seed));
    let Some(plates) = globe.plates else {
        return Vec::new();
    };
    let mass = usize::from(globe.province(home.x, home.y).mass);
    let mut markets = BTreeMap::new();
    for city in plates
        .cities()
        .iter()
        .filter(|c| c.continent == mass && c.standing >= Standing::Town)
    {
        let bearing = terrain::Geo::compass_id(offset(home, city.at).as_vec2());
        let candidate = (distance(home, city.at), city.at.to_array());
        let best = markets.entry(bearing).or_insert(candidate);
        *best = (*best).min(candidate);
    }
    let mut candidates: Vec<_> = markets.into_values().collect();
    candidates.sort_unstable();
    (0..candidates.len())
        .map(|leg| {
            let choice = index(seed, &[hash_str(&npc.id.0), leg as u64], candidates.len());
            candidates.remove(choice).1
        })
        .collect()
}

struct Survey<'a> {
    npc: &'a ResidentEntry,
    seed: u64,
    profile: Profile,
    stops: Option<&'a BTreeSet<Point>>,
}

impl Survey<'_> {
    fn describe(
        &self,
        sim: &SimulationEngine,
        control: &direct::Control,
        town: Option<&Town>,
    ) -> Sheet {
        use LifeRole::*;
        let mut sheet = Sheet::default();
        let work = metres(self.npc.work_spot);
        let mut mark = |kind: Kind, at: IVec2| {
            sheet.places.entry(kind).or_default().insert(centre(at));
        };
        let role = self.profile.role;
        let breadth = self.profile.breadth();
        let trade = self.profile.job.map(|j| j.trade);
        let work_key = self.profile.job.map_or("", |j| j.key);
        if matches!(role, Farmer | Forager) || trade == Some(Trade::Food) {
            let region = terrain::Region(self.seed);
            for p in [self.npc.work_spot, self.npc.hangout_spot, self.npc.home]
                .into_iter()
                .take(breadth)
            {
                let z = metres(p).y;
                mark(
                    Kind::River,
                    IVec2::new(region.river(z as f32).round() as i32, z),
                );
            }
        }
        for (familiar, resource, kind) in [
            (
                role == Forager || matches!(work_key, "carpenter" | "gatherer"),
                Source::Tree,
                Kind::Timber,
            ),
            (
                role == Builder || matches!(work_key, "knapper" | "miner"),
                Source::Boulder,
                Kind::Stone,
            ),
        ] {
            if !familiar {
                continue;
            }
            let mut sites = BTreeSet::new();
            for site in &control.sites {
                if site.source != resource
                    || site.seed != self.seed
                    || sim.world().harvest.removed().contains(site)
                {
                    continue;
                }
                let cell = centre(metres(site.position()));
                let visited = self.stops.is_some_and(|s| s.contains(&cell));
                sites.insert((!visited, distance(work, IVec2::from_array(cell)), cell));
                if sites.len() > breadth {
                    sites.pop_last();
                }
            }
            for (_, _, cell) in sites {
                mark(kind, IVec2::from_array(cell));
            }
        }
        if let Some(t) = town {
            use chronicles_build::town::ThingKind as Thing;
            let mut landmarks = BTreeSet::new();
            for thing in &t.things {
                let kind = match (role, thing.kind) {
                    (Farmer, Thing::Garden | Thing::Haystack | Thing::Windmill) => Kind::Garden,
                    (Merchant, Thing::Stall) => Kind::Market,
                    (Builder, Thing::Forge) => Kind::Forge,
                    (Homemaker, Thing::Well | Thing::Basin) => Kind::Water,
                    (
                        Scholar,
                        Thing::Menhir
                        | Thing::Statue
                        | Thing::Obelisk
                        | Thing::Sundial
                        | Thing::Shrine,
                    ) => Kind::Monument,
                    (_, Thing::Garden | Thing::Windmill) if trade == Some(Trade::Food) => {
                        Kind::Garden
                    }
                    (_, Thing::Stall) if trade == Some(Trade::Commerce) => Kind::Market,
                    (_, Thing::Forge) if trade == Some(Trade::Craft) => Kind::Forge,
                    (_, Thing::Well | Thing::Basin) if trade == Some(Trade::Care) => Kind::Water,
                    (_, Thing::Shrine | Thing::Altar | Thing::Cross)
                        if trade == Some(Trade::Faith) =>
                    {
                        Kind::Monument
                    }
                    _ => continue,
                };
                let at = Vec2::from_array(thing.at).round().as_ivec2();
                let cell = centre(at);
                let visited = self.stops.is_some_and(|s| s.contains(&cell));
                landmarks.insert((
                    !visited,
                    distance(work, IVec2::from_array(cell)),
                    kind,
                    cell,
                ));
                if landmarks.len() > breadth {
                    landmarks.pop_last();
                }
            }
            for (_, _, kind, cell) in landmarks {
                mark(kind, IVec2::from_array(cell));
            }
            for (familiar, kind, points) in [
                (
                    self.profile.travels() || trade == Some(Trade::Arms),
                    Kind::Gate,
                    &t.gates,
                ),
                (
                    role == Scholar || matches!(trade, Some(Trade::Learning | Trade::Rule)),
                    Kind::District,
                    &t.quarters,
                ),
            ] {
                if !familiar {
                    continue;
                }
                let mut places: Vec<_> = points
                    .iter()
                    .map(|&p| Vec2::from_array(p).round().as_ivec2())
                    .collect();
                places.sort_by_key(|&p| distance(work, p));
                for p in places.into_iter().take(breadth) {
                    mark(kind, p);
                }
            }
            if matches!(role, Builder | Homemaker) {
                let mut houses: Vec<_> = t.houses.iter().map(|h| metres(h.origin)).collect();
                houses.sort_by_key(|&p| distance(work, p));
                for p in houses.into_iter().take(breadth) {
                    mark(Kind::House, p);
                }
            }
        }
        if matches!(role, Homemaker | Scholar) {
            for side in [needs::EAST, needs::WEST] {
                mark(Kind::Water, metres(side[1].position));
            }
        }
        if role == Merchant && town.is_none() {
            mark(Kind::Market, metres(self.npc.work_spot));
        }
        sheet
    }
}

pub(crate) struct Offer {
    seed: u64,
    buyer: CharacterId,
    seller: CharacterId,
    sheet: Sheet,
    profile: Profile,
    price: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Unavailable,
    Known,
    Insufficient,
}

impl Journal {
    pub(crate) fn quote(
        &self,
        roster: &Roster,
        [me, other]: [usize; 2],
        folk: &Folk,
        sim: &SimulationEngine,
        control: &direct::Control,
        town: Option<&Town>,
    ) -> Result<Offer, Refusal> {
        let buyer = &roster.entries.get(me).ok_or(Refusal::Unavailable)?.id;
        let npc = roster.entries.get(other).ok_or(Refusal::Unavailable)?;
        let seed = roster.world_seed;
        let profile = Profile::of(npc, folk, other);
        let same = self.seed == seed;
        let stops = self.journeys.get(&npc.id).filter(|_| same);
        let mut sheet = Survey {
            npc,
            seed,
            profile,
            stops,
        }
        .describe(sim, control, town);
        // Candidate routes are private plans. Only a committed arrival
        // makes a traversed road available to a customer.
        if let Some(log) = folk.caravans.get(&npc.id) {
            for passage in log.visited() {
                sheet.towns.insert(metres(passage.market).to_array());
                sheet.tracks.push(passage.clone());
            }
        }
        if buyer == &npc.id || sheet.empty() {
            return Err(Refusal::Unavailable);
        }
        if let Some(notes) = self.notes.get(buyer).filter(|_| same) {
            sheet.remove_known(notes);
        }
        if sheet.empty() {
            return Err(Refusal::Known);
        }
        // Reuse the existing market and scribe prices, without a new currency.
        let price = if sheet.towns.is_empty() {
            Ware::MEAL
        } else {
            job("scribe")
                .and_then(|j| u64::try_from(j.wage).ok())
                .ok_or(Refusal::Unavailable)?
        };
        Ok(Offer {
            seed,
            buyer: buyer.clone(),
            seller: npc.id.clone(),
            sheet,
            profile,
            price,
        })
    }

    pub(crate) fn buy(
        &mut self,
        roster: &Roster,
        [me, other]: [usize; 2],
        sim: &mut SimulationEngine,
        offer: Offer,
    ) -> Result<u64, Refusal> {
        if offer.seed != roster.world_seed
            || offer.buyer == offer.seller
            || roster.entries.get(me).is_none_or(|e| e.id != offer.buyer)
            || roster
                .entries
                .get(other)
                .is_none_or(|e| e.id != offer.seller)
        {
            return Err(Refusal::Unavailable);
        }
        let world = sim.world();
        let position = |id: &CharacterId| {
            if !world.character_life(id).is_ok_and(|life| life.is_alive()) {
                return Err(Refusal::Unavailable);
            }
            world
                .spatial_state(id)
                .map(|s| s.position())
                .ok_or(Refusal::Unavailable)
        };
        if position(&offer.buyer)?.distance_squared(position(&offer.seller)?)
            > i128::from(TRADE_REACH).pow(2)
        {
            return Err(Refusal::Unavailable);
        }
        if let Some(notes) = self
            .notes
            .get(&offer.buyer)
            .filter(|_| self.seed == offer.seed)
        {
            let mut remaining = offer.sheet.clone();
            remaining.remove_known(notes);
            if remaining != offer.sheet {
                return Err(Refusal::Known);
            }
        }
        if world.resources.balance(&offer.buyer).unwrap_or(0) < offer.price {
            return Err(Refusal::Insufficient);
        }
        if !needs::tries(
            sim,
            ResourceAction::Pay {
                from: offer.buyer.clone(),
                to: offer.seller.clone(),
                amount: offer.price,
            },
        ) {
            return Err(Refusal::Unavailable);
        }
        // Payment is the only fallible mutation. The receipt goes to this buyer alone.
        self.for_actor(offer.seed, &offer.buyer)
            .bought
            .entry(offer.seller)
            .or_default()
            .extend(offer.sheet);
        Ok(offer.price)
    }
}

impl Offer {
    pub(crate) fn price(&self) -> u64 {
        self.price
    }

    pub(crate) fn describe(&self, lang: Lang) -> String {
        use std::fmt::Write;
        let mut list = self
            .sheet
            .places
            .keys()
            .map(|kind| kind.label(lang))
            .collect::<Vec<_>>()
            .join(", ");
        if !self.sheet.towns.is_empty() {
            if !list.is_empty() {
                list.push_str(lang.pick(" and ", " dan "));
            }
            list.push_str(lang.pick("routes to ", "rute menuju "));
            for (i, &at) in self.sheet.towns.iter().enumerate() {
                if i > 0 {
                    list.push_str(", ");
                }
                list.push_str(&super::caravan::name(self.seed, at, lang));
            }
        }
        let years = self.profile.years;
        let price = self.price;
        let experience = self.profile.level.name().get(lang);
        let mut reply = match (self.profile.job, lang, years) {
            (None, _, _) => lang
                .pick(
                    "I can mark a few familiar places.",
                    "Ada beberapa tempat yang kukenal.",
                )
                .to_owned(),
            (Some(job), Lang::Id, 0) => format!("Aku baru mulai bekerja sebagai {}.", job.name.id),
            (Some(job), Lang::Id, _) => {
                format!("Sudah {years} tahun aku bekerja sebagai {}.", job.name.id)
            }
            (Some(job), Lang::En, 0) => format!("I'm new to my trade as a {}.", job.name.en),
            (Some(job), Lang::En, _) => format!(
                "I'm a {} ({experience}) with {years} years of experience.",
                job.name.en
            ),
        };
        match lang {
            Lang::Id => {
                let _ = write!(
                    reply,
                    " Petaku memuat {list}. Harganya {price} koin. Ketik “Setuju beli peta” untuk membeli."
                );
            }
            Lang::En => {
                let _ = write!(
                    reply,
                    " My map covers {list}. It costs {price} coins. Type “Confirm map purchase” to buy it."
                );
            }
        }
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{realm, tests::direct_app};

    #[test]
    fn a_local_commerce_job_is_distinct_from_a_travelling_trade() {
        let innkeeper = Profile {
            role: LifeRole::Homemaker,
            job: Some(job("innkeeper").unwrap()),
            level: Level::Master,
            years: 16,
        };
        assert!(!innkeeper.travels());
        assert!(
            Profile {
                job: Some(job("trader").unwrap()),
                ..innkeeper
            }
            .travels()
        );
        assert!(
            Profile {
                role: LifeRole::Merchant,
                job: None,
                ..innkeeper
            }
            .travels()
        );
    }

    #[test]
    fn candidate_circuits_grow_with_experience_and_refer_to_real_cities() {
        let seed = realm::begin(4217, Some(Standing::Village), Some(realm::Belt::Monsoon));
        let roster = Roster::classic();
        let npc = &roster.entries[2];
        let book = |level| {
            let profile = Profile {
                level,
                years: 0,
                job: Some(job("trader").unwrap()),
                role: LifeRole::Merchant,
            };
            let mut sheet = Sheet::default();
            sheet
                .towns
                .extend(circuits(seed, npc).into_iter().take(profile.breadth()));
            sheet
        };
        let novice = book(Level::Apprentice);
        let expert = book(Level::Master);
        assert_eq!(novice.towns.len(), 1);
        assert!(expert.towns.len() > 1 && novice.towns.is_subset(&expert.towns));
        assert_eq!(book(Level::Master), expert);
        assert!(expert.valid(seed, |_| true));
        assert!(!expert.valid(roster.world_seed, |_| true));
        let globe = Globe::new(terrain::Region(seed));
        for &at in &expert.towns {
            assert!(
                cities(seed)
                    .iter()
                    .any(|c| c.at.to_array() == at && c.standing >= Standing::Town)
            );
            assert!(globe.province(at[0], at[1]).bed > 0.);
        }
    }

    #[test]
    fn caravan_sales_require_arrival_and_preserve_the_sellers_road() {
        use chronicles_sim::caravan::{Passage, Progress};
        let mut app = direct_app();
        let mut sim = app
            .world_mut()
            .remove_resource::<SimulationSession>()
            .unwrap()
            .0;
        let control = app.world().resource::<direct::Control>();
        let mut roster = Roster::classic();
        let seed = realm::begin(4217, Some(Standing::Village), Some(realm::Belt::Monsoon));
        roster.world_seed = seed;
        let mut folk = Folk::new(&sim);
        let mut maps = Journal::default();
        let npc = &roster.entries[2];
        let me = &roster.entries[0].id;
        let start = GroundPoint { x: 10, z: 0 };
        assert!(sim.relocate_debug(&npc.id, start, &control.area).unwrap());
        let city = cities(seed)
            .iter()
            .find(|c| c.standing >= Standing::Town)
            .unwrap();
        let market = GroundPoint {
            x: city.at.x * 10,
            z: city.at.y * 10,
        };
        let via = GroundPoint {
            x: market.x / 3,
            z: market.z / 2,
        };
        let path = Passage {
            market,
            road: vec![start, via, market],
        };
        let area = planet::bounds();
        let log = folk.caravans.entry(npc.id.clone()).or_default();
        assert!(log.depart(&mut sim, &npc.id, path.clone(), &area));
        sim.advance();
        assert_eq!(
            log.advance(&mut sim, &npc.id, u32::MAX, &area),
            Progress::Moved
        );
        assert!(
            maps.quote(&roster, [0, 2], &folk, &sim, control, None)
                .unwrap()
                .sheet
                .towns
                .is_empty()
        );
        sim.advance();
        assert_eq!(
            folk.caravans
                .get_mut(&npc.id)
                .unwrap()
                .advance(&mut sim, &npc.id, u32::MAX, &area),
            Progress::Market
        );
        maps.for_actor(seed, me).record(centre(city.at), None);
        let offer = maps
            .quote(&roster, [0, 2], &folk, &sim, control, None)
            .unwrap();
        assert!(offer.describe(Lang::Id).contains("rute menuju"));
        assert_eq!(offer.sheet.tracks, std::slice::from_ref(&path));
        assert_eq!(offer.sheet.towns, BTreeSet::from([city.at.to_array()]));
        assert!(sim.relocate_debug(me, market, &area).unwrap());
        assert_eq!(maps.buy(&roster, [0, 2], &mut sim, offer), Ok(6));
        assert_eq!(sim.world().resources.balance(me), Some(2));
        assert_eq!(sim.world().resources.balance(&npc.id), Some(6));
        assert_eq!(maps.notes[me].count(), 1);
        assert!(maps.valid(&roster));
        assert!(matches!(
            maps.quote(&roster, [0, 2], &folk, &sim, control, None),
            Err(Refusal::Known)
        ));
        let copy: Journal = serde_json::from_str(&serde_json::to_string(&maps).unwrap()).unwrap();
        assert!(copy.valid(&roster));
        assert_eq!(copy.notes[me].bought[&npc.id].tracks, [path]);
        assert!(!copy.notes.contains_key(&roster.entries[1].id));
    }

    #[test]
    fn the_guides_stops_and_trade_belong_to_the_right_resident() {
        let app = direct_app();
        let sim = &app.world().resource::<SimulationSession>().0;
        let control = app.world().resource::<direct::Control>();
        let roster = Roster::classic();
        let mut log = Journal::default();
        let npc = &roster.entries[1];
        log.enter(roster.world_seed);
        log.journeys
            .insert(npc.id.clone(), BTreeSet::from([[88, 56]]));
        let describe = |role| {
            Survey {
                seed: roster.world_seed,
                npc,
                profile: Profile {
                    role,
                    level: Level::Master,
                    years: 20,
                    job: None,
                },
                stops: log.journeys.get(&npc.id),
            }
            .describe(sim, control, None)
        };
        assert!(describe(LifeRole::Farmer).places.contains_key(&Kind::River));
        assert!(
            describe(LifeRole::Forager)
                .places
                .contains_key(&Kind::Timber)
        );
        assert!(
            describe(LifeRole::Builder)
                .places
                .contains_key(&Kind::Stone)
        );
        assert!(
            describe(LifeRole::Merchant)
                .places
                .contains_key(&Kind::Market)
        );
        assert!(describe(LifeRole::Merchant).towns.is_empty());
        assert!(log.notes.is_empty());
        log.directions(&roster, [0, 2]).unwrap();
        log.directions(&roster, [0, 1]).unwrap();
        let notes = &log.notes[&roster.entries[0].id];
        assert!(!notes.told[&roster.entries[2].id].contains(&[88, 56]));
        assert!(notes.told[&npc.id].contains(&[88, 56]));
        assert!(!notes.seen([88, 56]));
        assert!(log.valid(&roster));
    }

    #[test]
    fn stale_duplicate_or_unaffordable_maps_cannot_move_coins_or_give_knowledge() {
        let mut app = direct_app();
        let mut sim = app
            .world_mut()
            .remove_resource::<SimulationSession>()
            .unwrap()
            .0;
        let control = app.world().resource::<direct::Control>();
        let roster = Roster::classic();
        let folk = Folk::new(&sim);
        let mut maps = Journal::default();
        let who = [0, 1];
        let a = &roster.entries[0].id;
        let b = &roster.entries[1].id;
        let quote = |log: &Journal, sim: &SimulationEngine| {
            log.quote(&roster, who, &folk, sim, control, None)
        };
        let purse =
            |sim: &SimulationEngine| [a, b].map(|id| sim.world().resources.balance(id).unwrap());
        let before = purse(&sim);
        let offer = quote(&maps, &sim).unwrap();
        assert_eq!(
            maps.buy(&roster, [0, 2], &mut sim, offer),
            Err(Refusal::Unavailable)
        );
        let offer = quote(&maps, &sim).unwrap();
        sim.relocate_debug(b, GroundPoint { x: 80, z: 0 }, &control.area)
            .unwrap();
        assert_eq!(
            maps.buy(&roster, who, &mut sim, offer),
            Err(Refusal::Unavailable)
        );
        assert_eq!(before, purse(&sim));
        sim.relocate_debug(b, GroundPoint { x: 10, z: 0 }, &control.area)
            .unwrap();
        assert!(needs::tries(
            &mut sim,
            ResourceAction::Pay {
                from: a.clone(),
                to: b.clone(),
                amount: before[0]
            }
        ));
        let offer = quote(&maps, &sim).unwrap();
        let broke = purse(&sim);
        assert_eq!(
            maps.buy(&roster, who, &mut sim, offer),
            Err(Refusal::Insufficient)
        );
        assert_eq!(broke, purse(&sim));
        assert!(maps.is_empty());
        assert!(needs::tries(
            &mut sim,
            ResourceAction::Pay {
                from: b.clone(),
                to: a.clone(),
                amount: before[0]
            }
        ));
        let first = quote(&maps, &sim).unwrap();
        let duplicate = quote(&maps, &sim).unwrap();
        let paid = maps.buy(&roster, who, &mut sim, first).unwrap();
        assert_eq!(purse(&sim), [before[0] - paid, before[1] + paid]);
        assert!(maps.notes[a].visited.is_empty());
        assert!(maps.notes[a].bought.contains_key(b));
        assert!(!maps.notes.contains_key(b));
        assert_eq!(
            maps.buy(&roster, who, &mut sim, duplicate),
            Err(Refusal::Known)
        );
        assert!(matches!(quote(&maps, &sim), Err(Refusal::Known)));
        assert_eq!(purse(&sim), [before[0] - paid, before[1] + paid]);
    }
}
