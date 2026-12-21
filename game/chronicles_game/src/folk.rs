//! The village's minds (chronicles_mind) live beside the simulation. Each
//! fixed tick the weather front and the watershed tell them what the sky
//! and the water are doing, at each weather dawn they live a day, and the
//! preview residents they stand for walk home, or to high ground, when
//! they decide to. The player's resident is the player's to move.
use super::*;
use chronicles_core::WalkArea;
use chronicles_mind::Society;
use chronicles_mind::culture::CultureKey;
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::nature::{Conditions, Season, Sky, describe, outdoors};
use chronicles_mind::person::Activity;
use chronicles_mind::soul::Sex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The village the three residents belong to. Proposals the owner may tune:
/// a river people with monsoons and cyclones, in an age of wooden homes.
const ERA: Era = Era::Medieval;
const CULTURE: CultureKey = CultureKey::RiverCurrent;
const PEOPLE: usize = 40;
/// Days lived before play begins, so the village has a recent past.
const SETTLE_DAYS: u32 = 5;
const RESIDENT_COUNT: usize = RESIDENTS.len();

/// What a resident is doing about the weather, by the mind's decision.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Errand {
    #[default]
    Free,
    /// Taking cover at `at`. `patrol` is the walk given up for it.
    Cover {
        at: GroundPoint,
        patrol: Option<WalkingRoute>,
    },
    /// Walking back to the patrol, which goes on from waypoint `at`.
    Rejoin {
        at: GroundPoint,
        patrol: WalkingRoute,
    },
    /// Walking up to the player at `to`, to ask for something.
    Seek {
        to: GroundPoint,
        patrol: Option<WalkingRoute>,
    },
}

#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Folk {
    pub society: Society,
    /// The mind behind each preview resident, by resident index.
    minds: [CharacterId; RESIDENT_COUNT],
    errands: [Errand; RESIDENT_COUNT],
    /// The weather last reported to the minds. A load reports it afresh.
    #[serde(skip)]
    heard: Option<Conditions>,
}

impl Folk {
    pub fn new(engine: &SimulationEngine) -> Self {
        let mut society = Society::generate(profile::SEED, ERA, CULTURE, PEOPLE, Lang::Id);
        let looks = profile::build(engine.world(), profile::SEED, &studio::Edits::default());
        let minds = cast(&mut society, &looks, engine.date().year);
        for _ in 0..SETTLE_DAYS {
            society.tick_day();
        }
        Self {
            society,
            minds,
            errands: Default::default(),
            heard: None,
        }
    }

    /// Rebuild lookups after a load and check that each resident has a mind.
    pub fn restored(mut self) -> Result<Self, &'static str> {
        self.society.after_load();
        let distinct = self
            .minds
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if distinct != RESIDENT_COUNT || self.minds.iter().any(|id| self.society.get(id).is_none())
        {
            return Err("Invalid village");
        }
        Ok(self)
    }

    /// One fixed tick, after the watershed: hear the weather, live a day at
    /// each weather dawn, and walk the residents the minds sent for cover.
    pub fn tick(
        &mut self,
        engine: &mut SimulationEngine,
        control: &direct::Control,
        player: usize,
    ) {
        let now = measure(control);
        if self.heard != Some(now) {
            self.heard = Some(now);
            self.society.weather(now);
        }
        if engine.tick() % u64::from(engine.ticks_per_day()) == 0 {
            self.society.tick_day();
        }
        let rules = &self.society.rules.nature;
        let danger = self.society.nature.severity(rules).acute() >= rules.shelter_danger;
        for i in 0..RESIDENT_COUNT {
            self.steer(engine, control, i, player, danger);
        }
    }

    /// The mind behind a resident.
    pub fn mind(&self, index: usize) -> &CharacterId {
        &self.minds[index]
    }

    /// Residents waiting out the weather where they took cover, or on their
    /// way to the player: the needs planner leaves their walk alone.
    pub fn held(&self) -> Vec<usize> {
        (0..RESIDENT_COUNT)
            .filter(|&i| matches!(self.errands[i], Errand::Cover { .. } | Errand::Seek { .. }))
            .collect()
    }

    /// Whether the weather is dangerous enough to send people under a roof.
    pub fn danger(&self) -> bool {
        let rules = &self.society.rules.nature;
        self.society.nature.severity(rules).acute() >= rules.shelter_danger
    }

    /// Whether a resident is free of errands, so it may walk over to the player.
    pub fn free(&self, index: usize) -> bool {
        self.errands[index] == Errand::Free
    }

    /// Whether a resident is walking up to the player.
    pub fn seeking(&self, index: usize) -> bool {
        matches!(self.errands[index], Errand::Seek { .. })
    }

    /// Send a free resident to `to`, or send one already on its way somewhere
    /// new. Returns false when the weather or another errand has it.
    pub fn seek(&mut self, engine: &mut SimulationEngine, area: &WalkArea, index: usize, to: GroundPoint) -> bool {
        let Some(state) = engine.world().spatial_state(&direct::actor(index)) else {
            return false;
        };
        let errand = match std::mem::take(&mut self.errands[index]) {
            Errand::Free => Errand::Seek {
                to,
                patrol: state.route().cloned(),
            },
            Errand::Seek { patrol, .. } => Errand::Seek { to, patrol },
            other => {
                self.errands[index] = other;
                return false;
            }
        };
        if state.position() != to {
            go(engine, area, index, to);
        }
        self.errands[index] = errand;
        true
    }

    /// Stop walking up to the player: go back to the patrol, or stay put.
    pub fn release(&mut self, engine: &mut SimulationEngine, area: &WalkArea, index: usize) {
        let Errand::Seek { patrol, .. } = std::mem::take(&mut self.errands[index]) else {
            return;
        };
        let at = engine
            .world()
            .spatial_state(&direct::actor(index))
            .map(|s| s.position());
        self.errands[index] = match (patrol, at) {
            (Some(patrol), Some(at)) => {
                let to = nearest(&patrol, at);
                go(engine, area, index, to);
                Errand::Rejoin { at: to, patrol }
            }
            _ => {
                let _ = engine.execute(SimulationCommand::SetWalkingRoute {
                    character: direct::actor(index),
                    route: None,
                });
                Errand::Free
            }
        };
    }

    /// The home a resident sleeps in.
    pub fn home(index: usize) -> GroundPoint {
        home(index)
    }

    #[cfg(test)]
    pub fn errand(&self, index: usize) -> &Errand {
        &self.errands[index]
    }

    /// What the mind behind a resident is doing, for the inspect line.
    pub fn doing(&self, index: usize) -> String {
        self.society
            .get(&self.minds[index])
            .map_or_else(String::new, |p| {
                format!("  |  {}", p.doing.name().get(Lang::En))
            })
    }

    /// The weather as the village feels it, for the panel.
    pub fn village(&self) -> String {
        let s = &self.society;
        let sky = describe(&s.nature, &s.rules.nature, Lang::En).get(Lang::En);
        let mut line = format!("\nVillage  {}{}", sky[..1].to_uppercase(), &sky[1..]);
        let adults: Vec<_> = s
            .living()
            .filter(|p| p.age(s.date) >= s.rules.adult_age)
            .collect();
        let cover = adults
            .iter()
            .filter(|p| matches!(p.doing, Activity::Shelter | Activity::Flee))
            .count();
        if cover > 0 {
            line += &format!("  |  {cover} of {} in cover", adults.len());
        }
        for f in s.favours.iter().filter(|f| f.open()) {
            let who = s.get(&f.asker).map_or("?", |p| p.name.as_str());
            line += &format!(
                "\nRequest  {who}: {} ({:?})",
                f.plea.describe(s, Lang::Id),
                f.answer
            );
        }
        line
    }

    /// The hamlet has no hall, shrine or workshop, so in dangerous weather
    /// a mind that chose any roof sends its resident home. Those who chose
    /// to watch or to help stay out.
    fn steer(
        &mut self,
        engine: &mut SimulationEngine,
        control: &direct::Control,
        i: usize,
        player: usize,
        danger: bool,
    ) {
        let area = &control.area;
        let id = direct::actor(i);
        let Some(state) = engine.world().spatial_state(&id) else {
            return;
        };
        let (at, idle, route) = (
            state.position(),
            state.destination().is_none(),
            state.route().cloned(),
        );
        if i == player || !identity::alive(engine, &id) {
            self.errands[i] = Errand::Free;
            return;
        }
        let goal = self
            .society
            .get(&self.minds[i])
            .filter(|p| p.alive())
            .and_then(|p| match p.doing {
                Activity::Flee => Some(refuge(control, i)),
                Activity::Shelter | Activity::Prepare => Some(home(i)),
                _ if danger && !outdoors(p.place) => Some(home(i)),
                _ => None,
            });
        self.errands[i] = match (std::mem::take(&mut self.errands[i]), goal) {
            (Errand::Free, None) => Errand::Free,
            (Errand::Free, Some(to)) => {
                go(engine, area, i, to);
                Errand::Cover {
                    at: to,
                    patrol: route,
                }
            }
            (Errand::Cover { at: was, patrol }, Some(to)) => {
                // A new place, or a walk cut short: set out again.
                if to != was || (idle && at != to) {
                    go(engine, area, i, to);
                }
                Errand::Cover { at: to, patrol }
            }
            (Errand::Rejoin { patrol, .. }, Some(to)) => {
                go(engine, area, i, to);
                Errand::Cover {
                    at: to,
                    patrol: Some(patrol),
                }
            }
            // The weather comes first: they will ask another time.
            (Errand::Seek { patrol, .. }, Some(to)) => {
                go(engine, area, i, to);
                Errand::Cover { at: to, patrol }
            }
            (Errand::Seek { to, patrol }, None) => {
                if idle && at != to {
                    go(engine, area, i, to);
                }
                Errand::Seek { to, patrol }
            }
            (Errand::Cover { patrol: None, .. }, None) => Errand::Free,
            (
                Errand::Cover {
                    patrol: Some(patrol),
                    ..
                },
                None,
            ) => {
                let to = nearest(&patrol, at);
                go(engine, area, i, to);
                Errand::Rejoin { at: to, patrol }
            }
            (Errand::Rejoin { at: to, patrol }, None) if at == to => {
                resume(engine, i, to, patrol);
                Errand::Free
            }
            (Errand::Rejoin { at: to, patrol }, None) => {
                if idle {
                    go(engine, area, i, to);
                }
                Errand::Rejoin { at: to, patrol }
            }
        };
    }
}

/// Give three people of the village the residents' names. The two west
/// residents share the west home, so they come from one household.
fn cast(
    society: &mut Society,
    looks: &BTreeMap<CharacterId, profile::Profile>,
    year: i64,
) -> [CharacterId; RESIDENT_COUNT] {
    let today = society.date;
    let adults: Vec<usize> = (0..society.people.len())
        .filter(|&k| {
            let p = &society.people[k];
            p.alive() && !p.is_player && (18..=45).contains(&p.age(today))
        })
        .collect();
    let fit = |k: usize, i: usize| -> u64 {
        let p = &society.people[k];
        let resident = &RESIDENTS[i];
        let broad = looks
            .get(&CharacterId::from(resident.id))
            .is_some_and(|l| l.broad);
        let sex = if broad { Sex::Male } else { Sex::Female };
        let age = u64::try_from(year - resident.birth_year).unwrap_or(0);
        u64::from(p.age(today)).abs_diff(age) + if p.sex == sex { 0 } else { 100 }
    };
    let house = |k: usize| society.people[k].household;
    let side = |i: usize| RESIDENTS[i].position.x < 10;
    let mut pair: Option<(u64, usize, usize)> = None;
    for &a in &adults {
        for &c in &adults {
            if a != c && (side(0) != side(2) || house(a) == house(c)) {
                let score = fit(a, 0) + fit(c, 2);
                if pair.is_none_or(|best| score < best.0) {
                    pair = Some((score, a, c));
                }
            }
        }
    }
    let (_, a, c) = pair.expect("the village has two adults");
    let b = adults
        .iter()
        .copied()
        .filter(|&k| k != a && k != c)
        .min_by_key(|&k| {
            fit(k, 1)
                + if side(1) != side(0) && house(k) == house(a) {
                    1000
                } else {
                    0
                }
        })
        .expect("the village has three adults");
    let chosen = [a, b, c];
    for (i, &k) in chosen.iter().enumerate() {
        society.people[k].name = RESIDENTS[i].name.into();
    }
    chosen.map(|k| society.people[k].id.clone())
}

/// What the sky and the water are doing over the homes now.
fn measure(control: &direct::Control) -> Conditions {
    let front = weather::Front::new(&control.water);
    let homes = [needs::WEST[2].position, needs::EAST[2].position]
        .map(|p| Vec2::new(scene_units(p.x), scene_units(p.z)));
    let centre = (homes[0] + homes[1]) * 0.5;
    let climate = biome::climate(centre.x, centre.y);
    let zone = control.zone().unwrap_or_else(|| climate.zone());
    let kind = front.kind(centre, climate, zone);
    let wind = homes
        .iter()
        .map(|&p| weather::vortex(front.storm, p).length())
        .fold(0., f32::max);
    let flood = homes
        .iter()
        .map(|p| control.water.depth(p.x.round() as i32, p.y.round() as i32))
        .fold(0., f32::max);
    use weather::{Kind, Pattern};
    Conditions {
        sky: match kind {
            Kind::Clear => Sky::Clear,
            Kind::Cloud => Sky::Overcast,
            Kind::Rain => Sky::Rain,
            Kind::Storm => Sky::Storm,
            Kind::Fog => Sky::Fog,
            Kind::Snow => Sky::Snow,
        },
        season: match front.pattern {
            Pattern::Auto => Season::Normal,
            Pattern::Monsoon => Season::Monsoon,
            Pattern::Cyclone => Season::Cyclone,
            Pattern::Drought => Season::Drought,
        },
        rain: kind.levels().y,
        // Coarse steps keep the minds from re-hearing every gust.
        wind: (wind * 2.).round() / 2.,
        flood: (flood * 100.).round() / 100.,
        drought: 0.,
        lightning: kind == Kind::Storm,
    }
}

/// The sites on the resident's side of the hamlet, the same ones
/// needs::plan sends it to.
fn sites(i: usize) -> [chronicles_core::NeedSite; 3] {
    if RESIDENTS[i].position.x < 10 {
        needs::WEST
    } else {
        needs::EAST
    }
}

/// Beside the resident's own bed, apart from a housemate.
fn home(i: usize) -> GroundPoint {
    let bed = sites(i)[2].position;
    GroundPoint {
        x: bed.x + [-4, 0, 4][i % 3],
        z: bed.z,
    }
}

/// The open place with the least water, the highest of those, on the
/// resident's own side, so the well and the bed stay near.
fn refuge(control: &direct::Control, i: usize) -> GroundPoint {
    let water = |p: GroundPoint| {
        let (x, z) = (scene_units(p.x), scene_units(p.z));
        let depth = control.water.depth(x.round() as i32, z.round() as i32);
        ((depth * 100.).round(), -biome::climate(x, z).elevation)
    };
    sites(i)
        .into_iter()
        .map(|s| s.position)
        .chain([home(i)])
        .filter(|p| control.area.open(*p))
        .min_by(|a, b| {
            water(*a)
                .partial_cmp(&water(*b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or_else(|| home(i))
}

/// A walk of at most two straight legs. In the player scenario the engine
/// paths around obstacles toward each waypoint, so only the corner must be
/// open ground.
fn go(engine: &mut SimulationEngine, area: &WalkArea, i: usize, to: GroundPoint) {
    let id = direct::actor(i);
    let Some(from) = engine.world().spatial_state(&id).map(|s| s.position()) else {
        return;
    };
    let route = (from != to).then(|| {
        let mut waypoints = Vec::new();
        if from.x != to.x && from.z != to.z {
            let corners = [
                GroundPoint { x: to.x, z: from.z },
                GroundPoint { x: from.x, z: to.z },
            ];
            waypoints.push(
                corners
                    .into_iter()
                    .find(|c| area.open(*c))
                    .unwrap_or(corners[0]),
            );
        }
        waypoints.push(to);
        WalkingRoute {
            waypoints,
            units_per_tick: 3,
            repeat: false,
        }
    });
    // A refused walk leaves the resident where it is; the next tick retries.
    let _ = engine.execute(SimulationCommand::SetWalkingRoute {
        character: id,
        route,
    });
}

/// The patrol's waypoint nearest to `at`.
fn nearest(patrol: &WalkingRoute, at: GroundPoint) -> GroundPoint {
    *patrol
        .waypoints
        .iter()
        .min_by_key(|w| u64::from(w.x.abs_diff(at.x)) + u64::from(w.z.abs_diff(at.z)))
        .expect("a valid route has a waypoint")
}

/// Go on round the patrol from waypoint `at`, as if it had never stopped.
fn resume(engine: &mut SimulationEngine, i: usize, at: GroundPoint, patrol: WalkingRoute) {
    let next = patrol
        .waypoints
        .iter()
        .position(|w| *w == at)
        .map_or(0, |k| k + 1);
    let mut waypoints = patrol.waypoints.clone();
    let route = if patrol.repeat {
        let len = waypoints.len();
        waypoints.rotate_left(next % len);
        Some(WalkingRoute {
            waypoints,
            ..patrol
        })
    } else {
        let rest = waypoints.split_off(next.min(waypoints.len()));
        (!rest.is_empty()).then_some(WalkingRoute {
            waypoints: rest,
            ..patrol
        })
    };
    let _ = engine.execute(SimulationCommand::SetWalkingRoute {
        character: direct::actor(i),
        route,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn village() -> (SimulationEngine, direct::Control, Folk) {
        let mut engine = preview_engine(true);
        direct::initialize(&mut engine);
        let folk = Folk::new(&engine);
        (engine, direct::Control::default(), folk)
    }

    /// One fixed tick, in the order advance_simulation runs it, with Aru
    /// (resident 0) in the player's hands.
    fn tick(engine: &mut SimulationEngine, c: &mut direct::Control, folk: &mut Folk) {
        if needs::advance(engine, Some(&c.area)) {
            if c.water.simulate(&mut c.earth, &mut c.motion, &c.removed) {
                c.area = direct::area(&c.removed, &c.earth, &c.water);
            }
            folk.tick(engine, c, 0);
            needs::pack_spares(engine);
            needs::plan(engine, 0, true, &folk.held());
        }
        engine.drain_events();
    }

    fn at(engine: &SimulationEngine, i: usize) -> GroundPoint {
        engine
            .world()
            .spatial_state(&direct::actor(i))
            .unwrap()
            .position()
    }

    #[test]
    fn the_residents_are_three_villagers_and_the_village_is_the_same_every_time() {
        let (engine, _, folk) = village();
        let again = Folk::new(&engine);
        assert_eq!(
            serde_json::to_string(&folk).unwrap(),
            serde_json::to_string(&again).unwrap()
        );
        let looks = profile::build(engine.world(), profile::SEED, &studio::Edits::default());
        let minds = folk
            .minds
            .each_ref()
            .map(|id| folk.society.get(id).unwrap());
        for (i, mind) in minds.iter().enumerate() {
            assert_eq!(mind.name, RESIDENTS[i].name);
            let broad = looks[&direct::actor(i)].broad;
            assert_eq!(mind.sex == Sex::Male, broad, "{}", mind.name);
        }
        // Aru and Luma share the west bed, Sena sleeps east.
        assert_eq!(minds[0].household, minds[2].household);
        assert_ne!(minds[0].household, minds[1].household);
    }

    #[test]
    fn a_cyclone_sends_the_neighbours_home_and_they_walk_their_rounds_after() {
        let (mut engine, mut c, mut folk) = village();
        let rounds = [1, 2].map(|i| {
            engine
                .world()
                .spatial_state(&direct::actor(i))
                .unwrap()
                .route()
                .cloned()
                .unwrap()
        });
        c.water.mode = weather::Pattern::Cyclone;
        let mut covered = [false; 3];
        for t in 1..=360u64 {
            // The cyclone day ends; the sky goes back to its own course.
            if t == 120 {
                c.water.mode = weather::Pattern::Auto;
            }
            tick(&mut engine, &mut c, &mut folk);
            for i in [1, 2] {
                if let Errand::Cover { at: to, .. } = folk.errand(i) {
                    covered[i] |= at(&engine, i) == *to;
                }
            }
            if t == 60 {
                // Hurricane-force wind: no neighbour is out on its rounds.
                assert!(folk.village().contains("in cover"), "{}", folk.village());
                assert_eq!(folk.held(), [1, 2]);
            }
            // The player's resident is never moved for them.
            assert_eq!(*folk.errand(0), Errand::Free);
            assert_eq!(at(&engine, 0), RESIDENTS[0].position);
        }
        assert_eq!(covered, [false, true, true]);
        for (k, i) in [1, 2].into_iter().enumerate() {
            assert_eq!(*folk.errand(i), Errand::Free);
            let route = engine
                .world()
                .spatial_state(&direct::actor(i))
                .unwrap()
                .route()
                .cloned()
                .unwrap();
            let sorted = |r: &WalkingRoute| {
                let mut w = r.waypoints.clone();
                w.sort_by_key(|p| (p.x, p.z));
                (w, r.repeat, r.units_per_tick)
            };
            assert_eq!(sorted(&route), sorted(&rounds[k]), "{}", RESIDENTS[i].name);
        }
    }
}
