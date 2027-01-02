//! The village's minds (chronicles_mind) live beside the simulation. Each
//! fixed tick the weather front and the watershed tell them what the sky
//! and the water are doing, at each weather dawn they live a day, and the
//! preview residents they stand for walk home, or to high ground, when
//! they decide to. The player's resident is the player's to move.
use super::*;
use chronicles_core::{HealthCondition, HealthConditionKind, WalkArea};
use chronicles_ids::HealthConditionId;
use chronicles_mind::Society;
use chronicles_mind::body::{Body, Condition};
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
/// Steps of the world a tick for somebody who runs, and for whoever is not so
/// quick any more. Below that lies the briskest walk.
const RUNS: [u32; 2] = [16, 14];
const BRISK: u32 = 8;
/// Ticks between two looks at how well fed and rested the residents are.
const LOOKS: u64 = 60;
/// Years there are at least between a parent and a child.
const GENERATION: i64 = 16;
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
    /// Walking up to somebody at `to`, to ask for something, or running in
    /// `haste` to help them. Whoever has a bone to pick walks `brisk`ly.
    Seek {
        to: GroundPoint,
        patrol: Option<WalkingRoute>,
        #[serde(default)]
        haste: bool,
        #[serde(default)]
        brisk: bool,
        /// Who lies in the way, from one end to the other.
        #[serde(default)]
        over: Option<[GroundPoint; 2]>,
    },
    /// Going along with somebody who takes them there.
    Along { patrol: Option<WalkingRoute> },
}

/// What somebody has had to eat and to sleep since the last weather dawn, on
/// average, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Fare {
    food: f32,
    rest: f32,
    looks: u16,
}

impl Fare {
    fn look(&mut self, food: f32, rest: f32) {
        self.looks = self.looks.saturating_add(1);
        let k = 1. / f32::from(self.looks);
        self.food += (food - self.food) * k;
        self.rest += (rest - self.rest) * k;
    }

    /// The same as the mind has it. Nobody is full all day, and whoever eats
    /// when it is time to lacks nothing.
    fn told(self) -> (f32, f32) {
        ((1.15 * self.food).min(1.), (1.3 * self.rest).min(1.))
    }
}

#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Folk {
    pub society: Society,
    #[serde(default, skip_serializing_if = "chronicles_sim::company::Company::is_empty")]
    pub company: chronicles_sim::company::Company,
    #[serde(skip)]
    pub escort: followers::Escort,
    #[serde(default)]
    pub warmth: cold::Warmth,
    /// What everybody has on and carries that can be taken.
    #[serde(default)]
    pub gear: gear::Store,
    /// What the player has done to people since the watch last heard of it.
    #[serde(skip)]
    pub crimes: Vec<(chronicles_mind::crime::Crime, usize)>,
    /// The mind behind each active resident, by resident index.
    minds: Vec<CharacterId>,
    errands: Vec<Errand>,
    #[serde(default)]
    fare: Vec<Fare>,
    /// The weather last reported to the minds. A load reports it afresh.
    #[serde(skip)]
    heard: Option<Conditions>,
    /// Who is on an errand in town, by resident index.
    #[serde(skip)]
    pub works: Vec<Works>,
    #[serde(default)]
    tends: Vec<Option<GroundPoint>>,
    /// It is dark, and everybody is at home; the market is closed.
    #[serde(skip)]
    pub dark: bool,
    #[serde(skip)]
    pub shut: bool,
    /// There is war at the gate: whoever does not fight stays at home.
    #[serde(skip)]
    pub alert: bool,
    /// Who of the garrison is on duty, by resident index.
    #[serde(skip)]
    pub duty: std::collections::BTreeSet<usize>,
    /// Whether the children of this place have been looked for.
    #[serde(default)]
    pub raised: bool,
    /// One real traveller and one log per merchant. The player never owns
    /// knowledge from this field until a purchase is committed.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub caravans: std::collections::BTreeMap<CharacterId, chronicles_sim::caravan::Log>,
    #[serde(default, skip_serializing_if = "chronicles_sim::caravan::commerce::Commerce::is_empty")]
    pub commerce: chronicles_sim::caravan::commerce::Commerce,
    /// Geography is stable, market prices are not. Rebuild after loading.
    #[serde(skip)]
    pub(crate) circuits: BTreeMap<CharacterId, planet::atlas::journal::caravan::Circuits>,
    /// Unmet household meals, including any walk already under way.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provisions: BTreeMap<CharacterId, planet::atlas::journal::caravan::provisions::Search>,
    #[serde(default)]
    pub migration: planet::atlas::journal::caravan::migration::Migration,
}

/// Whether somebody is on an errand, and has something in their hands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Works {
    #[default]
    No,
    Empty,
    Laden,
}

impl Folk {
    pub fn new(engine: &SimulationEngine) -> Self {
        let mut society = Society::generate(profile::SEED, ERA, CULTURE, PEOPLE, Lang::Id);
        let looks = profile::build(engine.world(), profile::SEED, &studio::Edits::default());
        let minds = cast(&mut society, &looks, engine.date().year).to_vec();
        for _ in 0..SETTLE_DAYS {
            society.tick_day();
        }
        // Whatever those days have brought, play begins with them in health
        // and built as they were made.
        for id in &minds {
            if let Some(p) = society.get_mut(id) {
                p.body = Body::of(0.);
            }
        }
        let n = minds.len();
        Self {
            society,
            minds,
            errands: vec![Errand::default(); n],
            fare: vec![Fare::default(); n],
            warmth: default(),
            gear: default(),
            crimes: default(),
            heard: None,
            works: Vec::new(),
            tends: Vec::new(),
            dark: false,
            shut: false,
            alert: false,
            duty: default(),
            raised: false,
            caravans: default(),
            company: default(),
            escort: default(),
            commerce: default(),
            circuits: default(),
            provisions: default(),
            migration: default(),
        }
    }

    /// Clean `--debug-001` village fixture: keeps only the 3 active residents
    /// (`Arthur`, `Selena`, `Luna`) with no phantom jobs, horses, children, offscreen
    /// relatives, favours, or pre-baked memories. All memories developed during
    /// play are stored in this world's save file (`saves/debug-001/player.json`).
    pub fn new_debug_001(engine: &SimulationEngine) -> Self {
        use chronicles_mind::soul::Need;
        let mut folk = Self::new(engine);
        let active: Vec<CharacterId> = folk.minds.clone();
        for id in &active {
            if let Some(p) = folk.society.get_mut(id) {
                p.job = None;
                p.children.clear();
                p.bonds.retain(|other, _| active.contains(other));
                for b in p.bonds.values_mut() {
                    if b.kin == Some(chronicles_mind::bond::Kin::Child) {
                        b.kin = None;
                    }
                }
                p.memory = chronicles_mind::memory::Memory::default();
                p.thoughts.clear();
                p.grievances.clear();
                p.doing = Activity::Leisure;
                p.body = Body::of(0.);
                p.needs.set(Need::Hunger, 0.9);
                p.needs.set(Need::Rest, 0.9);
                p.needs.set(Need::Comfort, 0.9);
                p.needs.set(Need::Safety, 0.9);
            }
        }
        folk.society.favours.clear();
        folk.society.rumours.clear();
        folk.society.nature.ongoing = None;
        folk.society.nature.history.clear();
        let day = daylight::Day::sample(engine.tick(), engine.ticks_per_day(), 0.);
        folk.society.set_clock(day.hour);
        folk
    }

    /// Clean `--debug-002` midday 3-person scenario fixture:
    /// - Clock fixed at `12:00` (midday).
    /// - `[0: Arthur, 1: Selena, 2: Luna]` with zero phantom jobs, children, or memories.
    /// - Arthur <-> Luna: married spouse (`affection = 0.85`).
    /// - Arthur <-> Selena: friendly acquaintance (`affection = 0.25`, non-romantic).
    /// - Luna <-> Selena: close friends (`affection = 0.65`).
    pub fn new_debug_002(engine: &SimulationEngine) -> Self {
        use chronicles_mind::bond::{Kin, Romance};
        let mut folk = Self::new_debug_001(engine);
        let [aru, sena, luma] = [
            folk.minds[0].clone(),
            folk.minds[1].clone(),
            folk.minds[2].clone(),
        ];
        if let Some(p) = folk.society.get_mut(&aru) {
            p.spouse = Some(luma.clone());
            p.bonds.clear();
            let bl = p.bond(&luma);
            bl.kin = Some(Kin::Spouse);
            bl.romance = Romance::Married;
            bl.affection = 0.85;
            bl.familiarity = 0.90;
            bl.respect = 0.70;
            bl.trust_good = 8.0;
            bl.trust_bad = 0.5;
            let bs = p.bond(&sena);
            bs.kin = None;
            bs.romance = Romance::None;
            bs.affection = 0.25;
            bs.familiarity = 0.55;
            bs.respect = 0.35;
            bs.trust_good = 4.0;
            bs.trust_bad = 1.0;
        }
        if let Some(p) = folk.society.get_mut(&luma) {
            p.spouse = Some(aru.clone());
            p.bonds.clear();
            let ba = p.bond(&aru);
            ba.kin = Some(Kin::Spouse);
            ba.romance = Romance::Married;
            ba.affection = 0.85;
            ba.familiarity = 0.90;
            ba.respect = 0.70;
            ba.trust_good = 8.0;
            ba.trust_bad = 0.5;
            let bs = p.bond(&sena);
            bs.kin = None;
            bs.romance = Romance::None;
            bs.affection = 0.65;
            bs.familiarity = 0.80;
            bs.respect = 0.55;
            bs.trust_good = 6.0;
            bs.trust_bad = 0.5;
        }
        if let Some(p) = folk.society.get_mut(&sena) {
            p.spouse = None;
            p.bonds.clear();
            let ba = p.bond(&aru);
            ba.kin = None;
            ba.romance = Romance::None;
            ba.affection = 0.25;
            ba.familiarity = 0.55;
            ba.respect = 0.35;
            ba.trust_good = 4.0;
            ba.trust_bad = 1.0;
            let bl = p.bond(&luma);
            bl.kin = None;
            bl.romance = Romance::None;
            bl.affection = 0.65;
            bl.familiarity = 0.80;
            bl.respect = 0.55;
            bl.trust_good = 6.0;
            bl.trust_bad = 0.5;
        }
        folk.society.set_clock_minutes(12 * 60);
        folk
    }

    /// Sync the host clock hour `[0, 24)` into the minds' society state.
    pub fn sync_clock(&mut self, hour: f32) {
        self.society.set_clock(hour);
    }

    /// Build a `Folk` resource from a procedurally generated society & mind list.
    pub fn from_procedural(mut society: Society, minds: Vec<CharacterId>) -> Self {
        let n = minds.len();
        if n > 3 {
            // Whoever is played is the first, and is told nothing of it.
            society.sure_healer(&minds[1..]);
        }
        Self {
            society,
            minds,
            errands: vec![Errand::default(); n],
            fare: vec![Fare::default(); n],
            warmth: default(),
            gear: default(),
            crimes: default(),
            heard: None,
            works: Vec::new(),
            tends: Vec::new(),
            dark: false,
            shut: false,
            alert: false,
            duty: default(),
            raised: false,
            caravans: default(),
            company: default(),
            escort: default(),
            commerce: default(),
            circuits: default(),
            provisions: default(),
            migration: default(),
        }
    }

    pub fn minds_slice(&self) -> &[CharacterId] {
        &self.minds
    }

    pub fn add_mind(&mut self, id: CharacterId) {
        self.minds.push(id);
        self.errands.push(Errand::default());
        self.fare.push(Fare::default());
    }

    /// Rebuild lookups after a load and check that each resident has a mind.
    pub fn restored(mut self, expected: usize) -> Result<Self, &'static str> {
        self.society.after_load();
        // Not where only the fixed cast of the test village lives.
        if self.minds.len() > 3 {
            let minds = self.minds.clone();
            self.society.sure_healer(&minds);
        }
        let distinct = self
            .minds
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if self
            .warmth
            .fire
            .is_some_and(|f| !planet::bounds().open(f.at))
            || self.minds.len() != expected
            || distinct != expected
            || self.minds.iter().any(|id| {
                self.society.get(id).is_none_or(|p| {
                    !p.body.nutrition.valid()
                        || !p.body.fall.valid()
                        || !p.body.cold.valid()
                        || !(0.0..=1.0).contains(&p.body.ash)
                })
            })
        {
            return Err("Invalid village");
        }
        self.errands.resize(expected, Errand::default());
        self.fare.resize(expected, Fare::default());
        Ok(self)
    }

    /// Reuse the same outfit selection as the visible body, even off camera.
    /// Inherited facial measurements do not change what they wear.
    pub fn dress(&mut self, roster: &roster::Roster, edits: &studio::Edits) {
        self.warmth.clothes.clear();
        for (i, r) in roster.entries.iter().take(self.minds.len()).enumerate() {
            let broad = if roster.procedural {
                self.society.get(&self.minds[i]).map(|p| p.sex == Sex::Male)
            } else {
                None
            };
            let mut p = profile::Profile::founder_with_sex(roster.world_seed, &r.id, broad);
            if roster.procedural {
                p.era = roster.era;
                if i > 0 && p.era > Era::Paleolithic {
                    p.noble = self.nobility(i);
                    p.arms = self.arms(i);
                }
            }
            p.born_dressed();
            if let Some(values) = edits.0.get(&r.id) {
                p.dress_as(values);
            }
            if self.society.bandit(&self.minds[i]) {
                self.gear.outfits(&r.id, p);
            }
            self.gear.dresses(&r.id, &mut p);
            self.warmth.clothes.push(figure::insulation(p));
        }
        self.gear.warm = self.gear.turn;
    }

    /// Sample committed positions once per world tick, independently of the
    /// camera, visibility and which resident is currently controlled.
    pub fn exposure(
        &mut self,
        engine: &mut SimulationEngine,
        control: &mut direct::Control,
        roster: &roster::Roster,
        player: usize,
    ) {
        control.wind.ash = 0.;
        control.wind.lava = false;
        control.wind.cold = default();
        control.wind.hypothermia = 0.;
        control.wind.warming = false;
        control.wind.froze = false;
        control.wind.fire = false;
        control.wind.thick = false;
        self.warmth.expire(control);
        self.warmth.bandits = build::hired::camp_site(self, roster);
        let front = weather::Front::new(&control.water);
        let hours = 24. / engine.ticks_per_day().max(1) as f32;
        for (i, resident) in roster.entries.iter().take(self.minds.len()).enumerate() {
            let Some(state) = engine.world().spatial_state(&resident.id) else {
                continue;
            };
            let p = state.position();
            let g = IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10));
            let me = i == player;
            let source = if me && control.cave.is_some() {
                None
            } else {
                highlands::activity::Hazard::at(g, control.water.clock)
            };
            let id = &self.minds[i];
            let Some(person) = self.society.get_mut(id) else {
                continue;
            };
            let before = person.body.cold;
            if !person.alive() {
                if me {
                    control.wind.froze =
                        before.collapsed && before.critical >= self.society.rules.body.faint;
                }
                continue;
            }
            let person = if person.body.fall.critical() {
                if self
                    .society
                    .advance_fall(id, TICK_SECONDS / talk::ailing::RESCUE_WINDOW)
                {
                    self.mirror(engine, i);
                    continue;
                }
                self.society.get_mut(id).expect("active resident")
            } else {
                person
            };
            let sheltered = me && control.cave.is_some() || control.upstairs(i);
            let clothes = self.warmth.clothes.get(i).copied().unwrap_or_default();
            let (air, loss) = cold::sample(control, &front, p, sheltered, clothes);
            let fire = if !sheltered && (me || air > 0.) {
                self.warmth.heat(p)
            } else {
                0.
            };
            // Warm residents skip the heat index and the second mind lookup.
            let person = if air > 0. || before.load > 0. || before.air > 0. {
                if self.society.chill(id, air, loss * (1. - fire), hours) {
                    if me {
                        control.wind.froze = true;
                    }
                    // Solo skips the village scheduler.
                    self.mirror(engine, i);
                    continue;
                }
                self.society.get_mut(id).expect("active resident")
            } else {
                person
            };
            let cold = person.body.cold;
            let air = source.map_or(0., |s| s.ash(g));
            person.body.ash = sprint::Wind::breathe(person.body.ash, air, TICK_SECONDS);
            let heat = if control.upstairs(i) {
                0.
            } else {
                source.map_or(0., |s| s.heat(g))
            };
            if me {
                control.wind.ash = person.body.ash;
                control.wind.lava = heat > 0.;
                control.wind.cold = cold;
                control.wind.warming = cold.load < before.load;
                control.wind.fire = fire > 0.;
                control.wind.thick = clothes >= 1.;
                control.wind.hypothermia = cold.hypothermia(&self.society.rules.nature);
            }
            let dose =
                heat * TICK_SECONDS / chronicles_sim::wildlife::Casualty::COLLAPSE.as_secs_f32();
            let burned = dose > 0. && self.society.lava_contact(id, dose);
            if terrain::solo() {
                // Solo skips the village scheduler. Avoid rebuilding the full
                // wound ledger for reversible changes to body temperature.
                if burned {
                    self.mirror(engine, i);
                } else if (before.load > 0. || cold.load > 0.)
                    && let Some(person) = self.society.get(id)
                    && let Ok(life) = engine.world().character_life(&resident.id)
                {
                    let health =
                        (1. + 99. * person.body.strength(&self.society.rules)).round() as u8;
                    if life.health != health && life.is_alive() {
                        let _ = engine.execute(SimulationCommand::SetCharacterHealth {
                            character: resident.id.clone(),
                            health,
                        });
                    }
                }
            }
        }
    }

    /// One fixed tick, after the watershed: hear the weather, live a day at
    /// each weather dawn, and walk the residents the minds sent for cover
    /// or to bed (entering completed village buildings when available).
    #[allow(dead_code)]
    pub fn tick(
        &mut self,
        engine: &mut SimulationEngine,
        control: &direct::Control,
        player: usize,
    ) {
        self.tick_with_village(engine, control, player, None);
    }

    pub fn tick_with_village(
        &mut self,
        engine: &mut SimulationEngine,
        control: &direct::Control,
        player: usize,
        village: Option<&build::Village>,
    ) {
        let now = measure(control);
        if self.heard != Some(now) {
            self.heard = Some(now);
            self.society.weather(now);
        }
        let day = daylight::Day::sample(engine.tick(), engine.ticks_per_day(), 0.);
        self.sync_clock(day.hour);
        if self.society.player.as_ref() != Some(&self.minds[player]) {
            self.society.player = Some(self.minds[player].clone());
        }
        if engine.tick() % LOOKS == 0 {
            for (i, fare) in self.fare.iter_mut().enumerate() {
                if let Ok(n) = engine.world().biological_needs(&direct::actor(i)) {
                    let level = |x: u8| f32::from(x) / 100.;
                    fare.look(level(n.food.min(n.water)), level(n.sleep));
                }
            }
        }
        if engine.tick() % u64::from(engine.ticks_per_day()) == 0 {
            for (fare, id) in self.fare.iter_mut().zip(&self.minds) {
                let fare = std::mem::take(fare);
                if fare.looks > 0 {
                    let (food, rest) = fare.told();
                    self.society.nourish(id, food, rest);
                }
            }
            crate::planet::atlas::journal::caravan::industry::village_day(self, engine, control, village);
        }
        let rules = &self.society.rules.nature;
        let danger = self.society.nature.severity(rules).acute() >= rules.shelter_danger;
        // The walk area and its reachable interior points change together.
        let shelters = village.map_or(&[][..], |_| control.roofs.shelters.as_slice());
        let count = self.minds.len();
        for i in 0..count {
            self.mirror(engine, i);
            if self.on_road(i) || (i != player && self.resettled(i)) {
                continue;
            }
            self.steer(engine, control, i, player, danger, shelters);
            if i != player {
                self.keep_pace(engine, &control.area, i);
            }
        }
    }

    /// Lets a resident go on where they are going as fast as they can now.
    fn keep_pace(&self, engine: &mut SimulationEngine, area: &WalkArea, i: usize) {
        let pace = self.pace(i);
        let Errand::Seek { to, over, .. } = &self.errands[i] else {
            stride(engine, i, pace);
            return;
        };
        // Round an obstacle they are off their way, so they set out anew.
        let state = engine.world().spatial_state(&direct::actor(i));
        let route = state.and_then(|s| s.route());
        if route.is_some_and(|r| r.units_per_tick != pace) {
            go_past(engine, area, i, *to, *over, pace);
        }
    }

    /// Keeps the world's own record of a resident's body true to the mind's,
    /// and tells either of a death the other knows of.
    pub(crate) fn mirror(&mut self, engine: &mut SimulationEngine, i: usize) {
        let id = direct::actor(i);
        let Ok(life) = engine.world().character_life(&id) else {
            return;
        };
        let (lives, health) = (life.is_alive(), life.health);
        let Some(p) = self.society.get(&self.minds[i]) else {
            return;
        };
        match (lives, p.alive()) {
            (true, true) => {}
            (true, false) => {
                let _ = engine.execute(SimulationCommand::KillCharacter(id));
                return;
            }
            (false, true) => {
                let mind = self.minds[i].clone();
                self.society.die(&mind, None);
                return;
            }
            (false, false) => return,
        }
        let mut orders = Vec::new();
        let now = (1. + 99. * p.body.strength(&self.society.rules)).round() as u8;
        if now != health {
            orders.push(SimulationCommand::SetCharacterHealth {
                character: id.clone(),
                health: now,
            });
        }
        let severity = |x: f32| (100. * x).round().clamp(1., 100.) as u8;
        let mut has: BTreeMap<HealthConditionId, (HealthConditionKind, u8)> = BTreeMap::new();
        for w in &p.body.wounds {
            let key = HealthConditionId(format!("wound-{}-{:?}", w.day, w.site));
            let at = has.entry(key).or_insert((HealthConditionKind::Injury, 1));
            at.1 = at.1.max(severity(w.depth * w.open));
        }
        // A nutritional episode changes once a day. Reuse the world's
        // existing key throughout the intervening movement ticks.
        let nutrition = p.body.nutrition;
        let mut hunger = (nutrition.illness > 0.).then(|| severity(nutrition.illness));
        if let Some(x) = &p.body.illness {
            let key = HealthConditionId(format!("illness-{}", x.day));
            has.insert(key, (HealthConditionKind::Illness, severity(x.level)));
        }
        if let Ok(known) = engine.world().health_conditions(&id) {
            for (key, c) in known {
                let ours = key.0.starts_with("wound-") || key.0.starts_with("illness-");
                if !c.is_active() { continue; }
                let level = if hunger.is_some()
                    && key.0.strip_prefix("illness-hunger-").and_then(|s| s.parse().ok()) == Some(nutrition.onset)
                {
                    hunger.take()
                } else {
                    has.remove(key).map(|(_, level)| level)
                };
                match level {
                    Some(severity) if severity != c.severity => {
                        orders.push(SimulationCommand::UpdateHealthConditionSeverity {
                            character: id.clone(),
                            condition_id: key.clone(),
                            severity,
                        });
                    }
                    None if ours => {
                        orders.push(SimulationCommand::ResolveHealthCondition {
                            character: id.clone(),
                            condition_id: key.clone(),
                        });
                    }
                    _ => {}
                }
            }
        }
        if let Some(level) = hunger {
            let key = HealthConditionId(format!("illness-hunger-{}", nutrition.onset));
            has.insert(key, (HealthConditionKind::Illness, level));
        }
        orders.extend(has.into_iter().map(|(key, (kind, severity))| {
            SimulationCommand::AddHealthCondition {
                character: id.clone(),
                condition: HealthCondition {
                    id: key,
                    kind,
                    severity,
                    onset_date: engine.date(),
                    resolved_date: None,
                },
            }
        }));
        for order in orders {
            let _ = engine.execute(order);
        }
    }

    /// How the body of a resident is now.
    pub fn condition(&self, index: usize) -> Condition {
        self.society.condition(&self.minds[index])
    }

    pub fn frost(&self, index: usize) -> (f32, f32) {
        let Some(person) = self.minds.get(index).and_then(|id| self.society.get(id)) else {
            return (0., 0.);
        };
        if !person.alive() {
            return (0., 0.);
        }
        let cold = person.body.cold;
        (cold.shiver(&self.society.rules.nature), cold.air)
    }

    /// Steps of the world a tick that a resident goes.
    pub(crate) fn pace(&self, index: usize) -> u32 {
        let (haste, brisk) = match self.errands[index] {
            Errand::Seek { haste, brisk, .. } => (haste, brisk),
            _ => (false, false),
        };
        self.walking_pace(index, haste, brisk)
    }

    pub(crate) fn walking_pace(&self, index: usize, haste: bool, brisk: bool) -> u32 {
        let body = self.condition(index);
        // Even who can hardly walk drags themselves along faster then.
        let hurry = 1 + u32::from(haste);
        match body.slow() {
            x if x > 0.75 => hurry,
            x if x > 0.35 => 2 * hurry,
            x if haste => {
                // Years and pounds take the breath, and so does being unwell.
                let years = (body.years - 45.) / 25.;
                let pounds = 1.1 * (body.weight - 0.15);
                match years.max(pounds).max(2. * x) {
                    l if l < 0.35 => RUNS[0],
                    l if l < 0.80 => RUNS[1],
                    _ => BRISK,
                }
            }
            _ if brisk => BRISK,
            _ => needs::PACE,
        }
    }

    pub(crate) fn resettled(&self, i: usize) -> bool {
        !self.migration.towns.is_empty()
            && self.minds.get(i).and_then(|id| self.society.get(id))
                .is_some_and(|p| self.migration.moved(p.household, &p.id))
    }

    pub fn travelling(&self, id: &CharacterId) -> bool {
        self.journey(id).is_some()
    }

    pub(crate) fn journey(&self, id: &CharacterId) -> Option<&chronicles_sim::caravan::Journey> {
        self.caravans.get(id).and_then(|log| log.current())
            .or_else(|| self.provisions.get(id)?.journey())
            .or_else(|| self.migration.journey(id))
    }

    pub(crate) fn on_road(&self, i: usize) -> bool {
        (!self.caravans.is_empty() || !self.provisions.is_empty() || self.migration.walking())
            && roster::with_active(|r| r.entries.get(i).is_some_and(|e| self.travelling(&e.id)))
    }

    /// What keeps the residents from the trips their needs call for.
    pub fn kept(&self) -> needs::Kept {
        needs::Kept {
            held: if self.dark {
                (0..self.minds.len()).collect()
            } else {
                self.held()
            },
            shut: self.shut,
            dark: self.dark,
            along: self.company(),
            local_pace: (0..self.minds.len())
                .map(|i| (!self.resettled(i)).then(|| self.pace(i)))
                .collect(),
        }
    }

    /// Whether a resident lies ill at home, or sits with somebody who does.
    fn abed(&self, index: usize) -> bool {
        self.society
            .get(&self.minds[index])
            .is_some_and(|p| matches!(p.doing, Activity::Ail | Activity::Nurse))
    }

    /// The mind behind a resident.
    pub fn mind(&self, index: usize) -> &CharacterId {
        &self.minds[index]
    }

    /// Residents waiting out the weather where they took cover: the needs
    /// planner sends them no farther than their own bed. Whoever lies ill
    /// still drags themselves to the well.
    pub fn held(&self) -> Vec<usize> {
        let held = |&i: &usize| matches!(self.errands[i], Errand::Cover { .. }) && !self.abed(i);
        (0..self.minds.len()).filter(held).collect()
    }

    /// Residents who are with somebody, or on their way to them. Not even
    /// their bed calls them away before that is over: a visit to it would
    /// lead them back to where they broke off.
    pub fn company(&self) -> Vec<usize> {
        let with = |&i: &usize| self.along(i) || self.seeking(i) || self.on_road(i);
        (0..self.minds.len()).filter(with).collect()
    }

    /// Whoever is on the way to somebody goes as fast as they can.
    pub fn hasten(&mut self, index: usize) {
        if let Errand::Seek { haste, brisk, .. } = &mut self.errands[index] {
            (*haste, *brisk) = (true, false);
        }
    }

    /// Whoever is on the way to somebody does not run any more, but walks as
    /// if they had something to say.
    pub fn march(&mut self, index: usize) {
        if let Errand::Seek { haste, brisk, .. } = &mut self.errands[index] {
            (*haste, *brisk) = (false, true);
        }
    }

    /// They have all the time in the world.
    pub fn stroll(&mut self, index: usize) {
        if let Errand::Seek { haste, brisk, .. } = &mut self.errands[index] {
            (*haste, *brisk) = (false, false);
        }
    }

    /// Whether they go where they go on their own account, and nobody has to
    /// send them back to their day: those outside of the law, and the watch.
    pub fn bound(&self, index: usize) -> bool {
        self.duty.contains(&index) || self.society.outlaw(&self.minds[index]) || self.follower(index).is_some()
    }

    pub fn follower(&self, index: usize) -> Option<chronicles_sim::company::Role> {
        if self.company.is_empty() { return None; }
        roster::with_active(|r| self.company.role(&r.entries.get(index)?.id))
    }

    pub fn disband(&mut self, engine: &mut SimulationEngine, area: &WalkArea) {
        if self.company.is_empty() { return; }
        for i in 0..self.minds.len() {
            if self.follower(i).is_some() && !self.duty.contains(&i) {
                self.release(engine, area, i);
            }
        }
        self.company = default();
        self.escort = default();
    }

    /// Whether the weather is dangerous enough to send people under a roof.
    pub fn danger(&self) -> bool {
        let rules = &self.society.rules.nature;
        self.society.nature.severity(rules).acute() >= rules.shelter_danger
    }

    /// Whether a resident is free of errands, so it may walk over to the player.
    pub fn free(&self, index: usize) -> bool {
        self.without_errand(index) && !self.on_road(index)
    }

    pub fn without_errand(&self, index: usize) -> bool {
        self.errands[index] == Errand::Free && self.follower(index).is_none()
    }

    /// What the hands of a resident are about.
    pub fn works(&self, index: usize) -> Works {
        self.works.get(index).copied().unwrap_or_default()
    }

    /// Not of age: nobody to draw a sword on, to court or to undress.
    pub fn minor(&self, index: usize) -> bool {
        self.minds.get(index).is_some_and(|m| self.society.minor(m))
    }

    /// The first from `from` on who is of age.
    pub fn grown_from(&self, from: usize, count: usize) -> usize {
        let all = (0..count).map(|k| (from + k) % count.max(1));
        all.into_iter().find(|&i| !self.minor(i)).unwrap_or(from)
    }

    pub fn lives(&self, index: usize) -> bool {
        let mind = self.minds.get(index);
        mind.and_then(|m| self.society.get(m)).is_some_and(|p| p.alive())
    }

    /// Where on their field somebody wants to be.
    pub fn tended(&self, index: usize) -> Option<GroundPoint> {
        self.tends.get(index).copied().flatten()
    }

    pub fn tend(&mut self, index: usize, at: Option<GroundPoint>) {
        if self.tends.len() <= index {
            self.tends.resize(index + 1, None);
        }
        self.tends[index] = at;
    }

    /// Whether a resident is walking up to the player.
    pub fn seeking(&self, index: usize) -> bool {
        matches!(self.errands[index], Errand::Seek { .. })
    }

    /// Send a resident to somebody who lies from one of `over` to the other,
    /// by whichever corner keeps clear of them.
    pub fn seek_past(
        &mut self,
        engine: &mut SimulationEngine,
        area: &WalkArea,
        index: usize,
        to: GroundPoint,
        over: [GroundPoint; 2],
    ) -> bool {
        self.set_out(engine, area, index, to, Some(over))
    }

    /// Send a free resident to `to`, or send one already on its way somewhere
    /// new. Returns false when the weather or another errand has it.
    pub fn seek(
        &mut self,
        engine: &mut SimulationEngine,
        area: &WalkArea,
        index: usize,
        to: GroundPoint,
    ) -> bool {
        self.set_out(engine, area, index, to, None)
    }

    /// Whatever has them, they drop it and run to `to`, if there is a way.
    /// It is looked for once and not at every step: many run at a time.
    pub fn bolt(
        &mut self,
        engine: &mut SimulationEngine,
        area: &WalkArea,
        index: usize,
        to: GroundPoint,
    ) -> bool {
        self.bolt_by(engine, area, index, to, false)
    }

    /// Like [`Self::bolt`]; if `far` also by a way that leads a long way
    /// round. Looking for one takes a while: not for every frame.
    pub fn bolt_by(
        &mut self,
        engine: &mut SimulationEngine,
        area: &WalkArea,
        index: usize,
        to: GroundPoint,
        far: bool,
    ) -> bool {
        let id = direct::actor(index);
        let from = engine.world().spatial_state(&id).map(|s| s.position());
        let way = |from| {
            if far {
                area.route_far(from, to)
            } else {
                area.route(from, to, 48)
            }
        };
        let Some(waypoints) = from.and_then(way) else {
            return false;
        };
        if waypoints.is_empty() || index >= self.errands.len() {
            return false;
        }
        self.take(engine, index);
        if let Errand::Along { patrol } = &mut self.errands[index] {
            self.errands[index] = Errand::Seek {
                to,
                patrol: patrol.take(),
                haste: true,
                brisk: false,
                over: None,
            };
        }
        let route = WalkingRoute {
            waypoints,
            units_per_tick: self.pace(index),
            repeat: false,
        };
        let set_out = engine.execute(SimulationCommand::SetWalkingRoute {
            character: id,
            route: Some(route),
        });
        set_out.is_ok()
    }

    fn set_out(
        &mut self,
        engine: &mut SimulationEngine,
        area: &WalkArea,
        index: usize,
        to: GroundPoint,
        over: Option<[GroundPoint; 2]>,
    ) -> bool {
        if index >= self.errands.len() {
            return false;
        }
        let Some(state) = engine.world().spatial_state(&direct::actor(index)) else {
            return false;
        };
        let errand = match std::mem::take(&mut self.errands[index]) {
            Errand::Free => Errand::Seek {
                to,
                patrol: state.route().cloned(),
                haste: false,
                brisk: false,
                over,
            },
            Errand::Seek {
                patrol,
                haste,
                brisk,
                ..
            } => Errand::Seek {
                to,
                patrol,
                haste,
                brisk,
                over,
            },
            other => {
                self.errands[index] = other;
                return false;
            }
        };
        self.errands[index] = errand;
        // Who is there already stops.
        go_past(engine, area, index, to, over, self.pace(index));
        true
    }

    /// Winds a bandage about the worst wound of whoever plays.
    pub(crate) fn bandage(&mut self, engine: &mut SimulationEngine, me: usize) -> String {
        let (id, who) = (direct::actor(me), self.mind(me).clone());
        if engine.world().harvest.goods(&id).bandages == 0 {
            return "Belum ada perban. Buat dari 2 serat.".into();
        }
        if !self.society.bind(&who) {
            return "Tidak ada luka yang perlu dibalut.".into();
        }
        engine.use_bandage(&id);
        self.mirror(engine, me);
        "Lukamu terbalut dan akan lebih cepat sembuh.".into()
    }

    /// Somebody got up from a bed, after so much of a night. Whether it did
    /// anything for what hurts them.
    pub(crate) fn rests(&mut self, me: usize, share: f32) -> bool {
        let who = self.mind(me).clone();
        let ails = self.society.fee(&who).is_some();
        self.society.slept(&who, share);
        ails
    }

    /// Whether a resident goes along with somebody.
    pub fn along(&self, index: usize) -> bool {
        self.errands
            .get(index)
            .is_some_and(|e| matches!(e, Errand::Along { .. }))
    }

    /// Whether they are of those who rule: 1 for a noble, 2 for a king or an
    /// emperor and for whoever is married to one.
    pub fn nobility(&self, index: usize) -> u8 {
        use chronicles_mind::soul::Rank;
        let rank = |id: &CharacterId| self.society.get(id).map(|p| p.rank);
        let Some(p) = self.minds.get(index).and_then(|m| self.society.get(m)) else {
            return 0;
        };
        let wed = p.spouse.as_ref().and_then(rank);
        if p.rank == Rank::Sovereign || wed == Some(Rank::Sovereign) {
            2
        } else {
            u8::from(p.rank == Rank::Noble)
        }
    }

    /// Whether they are in arms: 1 to 3 for those who keep the watch, by how
    /// high they stand, and 5 to 7 for those who came against the town.
    pub fn arms(&self, index: usize) -> u8 {
        let army = &self.society.army;
        let Some(who) = self.minds.get(index) else {
            return 0;
        };
        let own = army.men.get(who).map(|s| (s, 0));
        let Some((s, side)) = own.or_else(|| army.foes.get(who).map(|s| (s, 4))) else {
            return 0;
        };
        side + (s.grade as u8).max(1)
    }

    /// Somebody of the town was hurt or killed by `by`. Only what the player
    /// does is kept, for the watch ([`crate::talk::guard`]).
    pub(crate) fn wrongs(&mut self, by: &CharacterId, of: usize, kills: bool) {
        use chronicles_mind::crime::Crime;
        let whom = self.mind(of);
        if self.society.player.as_ref() != Some(by)
            || self.society.outlaw(whom)
            || self.society.foe(whom)
        {
            return;
        }
        let watch = self.society.serves(whom).is_some();
        let crime = match (kills, watch) {
            (true, true) => Crime::Mutiny,
            (true, false) => Crime::Murder,
            _ => Crime::Assault,
        };
        self.crimes.push((crime, of));
    }

    /// Somebody takes a resident along, whatever it was about to do.
    pub fn take(&mut self, engine: &mut SimulationEngine, index: usize) {
        if index >= self.errands.len() {
            return;
        }
        let id = direct::actor(index);
        let route = engine
            .world()
            .spatial_state(&id)
            .and_then(|s| s.route().cloned());
        let patrol = match std::mem::take(&mut self.errands[index]) {
            Errand::Free => route,
            Errand::Cover { patrol, .. }
            | Errand::Seek { patrol, .. }
            | Errand::Along { patrol } => patrol,
            Errand::Rejoin { patrol, .. } => Some(patrol),
        };
        self.errands[index] = Errand::Along { patrol };
        let _ = engine.execute(SimulationCommand::SetWalkingRoute {
            character: id,
            route: None,
        });
    }

    /// Somebody who was with another one goes this way, and takes them along.
    pub fn lead(&mut self, engine: &mut SimulationEngine, index: usize, way: &[GroundPoint]) {
        if index >= self.errands.len() {
            return;
        }
        let Some(to) = way.last().copied() else {
            return;
        };
        let Errand::Along { patrol } = &mut self.errands[index] else {
            return;
        };
        self.errands[index] = Errand::Seek {
            to,
            patrol: patrol.take(),
            haste: false,
            brisk: false,
            over: None,
        };
        // A refused walk leaves them where they are.
        let _ = engine.execute(SimulationCommand::SetWalkingRoute {
            character: direct::actor(index),
            route: Some(WalkingRoute {
                waypoints: way.to_vec(),
                units_per_tick: self.pace(index),
                repeat: false,
            }),
        });
    }

    /// Stop walking up to the player or along with somebody: go back to the
    /// patrol, or stay put.
    pub fn release(&mut self, engine: &mut SimulationEngine, area: &WalkArea, index: usize) {
        if index >= self.errands.len() {
            return;
        }
        let patrol = match std::mem::take(&mut self.errands[index]) {
            Errand::Seek { patrol, .. } | Errand::Along { patrol } => patrol,
            other => {
                self.errands[index] = other;
                return;
            }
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

    pub fn errand(&self, index: usize) -> &Errand {
        &self.errands[index]
    }

    /// What the mind behind a resident is doing, for the inspect line.
    pub fn doing(&self, index: usize) -> String {
        self.society
            .get(&self.minds[index])
            .map_or_else(String::new, |p| {
                if p.body.nutrition.illness > 0. {
                    format!("  |  {} · Malnutrisi {:.0}%", p.doing.name().get(Lang::En), 100. * p.body.nutrition.illness)
                } else {
                    format!("  |  {}", p.doing.name().get(Lang::En))
                }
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

    /// The resident whom resident `i` would sit with: whoever lies ill at
    /// home and is dearest to them.
    fn patient(&self, i: usize) -> Option<usize> {
        let me = self.society.get(&self.minds[i])?;
        (0..self.minds.len())
            .filter(|&k| k != i)
            .filter_map(|k| {
                let p = self.society.get(&self.minds[k])?;
                let near = me.bonds.get(&p.id).map_or(0., |b| b.closeness());
                let near = near
                    + if p.household == me.household {
                        0.45
                    } else {
                        0.
                    };
                let lies = p.alive() && p.doing == Activity::Ail;
                (lies && near > 0.4).then_some((k, near))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    /// When a completed village building stands nearby, residents seeking cover
    /// walk through its doorway into the real interior; otherwise they return to
    /// their home bed.
    fn steer(
        &mut self,
        engine: &mut SimulationEngine,
        control: &direct::Control,
        i: usize,
        player: usize,
        danger: bool,
        shelters: &[GroundPoint],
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
        if self.society.get(&self.minds[i]).is_some_and(|p| {
            p.body.cold.collapsed || p.body.fall != chronicles_mind::body::FallState::Clear
        }) {
            if !self.along(i) {
                self.take(engine, i);
            }
            return;
        }
        let indoor_shelter = || {
            if roster::is_procedural() {
                let own = home(i);
                if area.open(own) {
                    return own;
                }
            }
            shelters
                .iter()
                .copied()
                .filter(|&p| area.open(p))
                .min_by_key(|&p| p.distance_squared(at))
                .unwrap_or_else(|| home(i))
        };
        let cold_cover = |cold: chronicles_mind::body::Cold| {
            // Finish warming before resuming a patrol. Never send somebody
            // from a safe room back out to a different shelter.
            if cold.load <= 0.
                || (cold.load < self.society.rules.nature.shelter_danger
                    && !matches!(self.errands[i], Errand::Cover { .. }))
            {
                return None;
            }
            if control.roofs.covers(at) || self.warmth.heat(at) >= 1. {
                return Some(at);
            }
            if let Errand::Cover { at: goal, .. } = self.errands[i]
                && area.open(goal)
                && control.roofs.covers(goal)
            {
                return Some(goal);
            }
            shelters
                .iter()
                .copied()
                .chain(self.warmth.firesides(at))
                .filter(|&p| area.open(p))
                .min_by_key(|&p| p.distance_squared(at))
        };
        let goal = self
            .society
            .get(&self.minds[i])
            .filter(|p| p.alive())
            .and_then(|p| match p.doing {
                // Not from the well, or on the way there.
                Activity::Ail | Activity::Nurse if state.need_visit().is_some() => None,
                Activity::Ail => Some(indoor_shelter()),
                Activity::Nurse => self.patient(i).map(|k| beside(k, i)),
                Activity::Flee => Some(refuge(control, i)),
                Activity::Shelter | Activity::Prepare => Some(indoor_shelter()),
                _ if danger && !outdoors(p.place) => Some(indoor_shelter()),
                _ if state.need_visit().is_none() => cold_cover(p.body.cold),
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
            // They stay with whoever has them by the hand.
            (Errand::Along { patrol }, _) => Errand::Along { patrol },
            // The weather comes first: they will ask another time.
            (Errand::Seek { patrol, .. }, Some(to)) => {
                go(engine, area, i, to);
                Errand::Cover { at: to, patrol }
            }
            (
                Errand::Seek {
                    to,
                    patrol,
                    haste,
                    brisk,
                    over,
                },
                None,
            ) => {
                if idle && at != to {
                    go_past(engine, area, i, to, over, needs::PACE);
                }
                Errand::Seek {
                    to,
                    patrol,
                    haste,
                    brisk,
                    over,
                }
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
        age(society, k, year - RESIDENTS[i].birth_year);
    }
    chosen.map(|k| society.people[k].id.clone())
}

/// The residents were given their years with their names: whoever takes the
/// name takes the years too, as far as their own family allows it.
fn age(society: &mut Society, k: usize, years: i64) {
    let today = society.date;
    let birth = GameDate {
        year: today.year - years,
        ..today
    };
    let p = &society.people[k];
    let born = |id: &CharacterId| society.get(id).map(|q| q.birth.year);
    let after = p
        .parents
        .iter()
        .filter_map(born)
        .all(|y| birth.year - y >= GENERATION);
    let before = p
        .children
        .iter()
        .filter_map(born)
        .all(|y| y - birth.year >= GENERATION);
    if after && before {
        society.people[k].birth = birth;
    }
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
pub(super) fn sites(i: usize) -> [chronicles_core::NeedSite; 3] {
    if roster::entry(i).spawn.x < 10 {
        needs::WEST
    } else {
        needs::EAST
    }
}

/// Beside the resident's own bed (classic) or inside their procedural home.
fn home(i: usize) -> GroundPoint {
    if roster::is_procedural() {
        return roster::home(i);
    }
    let bed = sites(i)[2].position;
    GroundPoint {
        x: bed.x + [-4, 0, 4][i % 3],
        z: bed.z,
    }
}

/// Where resident `i` sits with resident `k`, who lies ill at home.
fn beside(k: usize, i: usize) -> GroundPoint {
    let bed = home(k);
    GroundPoint {
        x: bed.x + if i < k { -9 } else { 9 },
        z: bed.z + 2,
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

/// How near two straight lines come to each other, in units of the ground.
fn apart(one: [GroundPoint; 2], other: [GroundPoint; 2]) -> f32 {
    let flat = |p: GroundPoint| Vec2::new(p.x as f32, p.z as f32);
    let ([a, b], [c, d]) = (one.map(flat), other.map(flat));
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    if side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0. {
        return 0.;
    }
    let far = |p: Vec2, q: Vec2, r: Vec2| {
        let way = q - p;
        let t = (r - p).dot(way) / way.length_squared().max(1e-6);
        (p + way * t.clamp(0., 1.)).distance(r)
    };
    let ends = [far(a, b, c), far(a, b, d), far(c, d, a), far(c, d, b)];
    ends.into_iter().fold(f32::MAX, f32::min)
}

/// How far out of their way, in decimetres, two go to have room beside them.
const ROUND: i32 = 60;

/// The way two go side by side from `from` to `to`: in straight legs, as the
/// world walks, with room for both, and past whatever stands about rather
/// than up to it and round it. The world finds one where there is none.
pub(super) fn way_for_two(area: &WalkArea, from: GroundPoint, to: GroundPoint) -> Vec<GroundPoint> {
    let at = |x: i32, z: i32| GroundPoint { x, z };
    let clear = |a: GroundPoint, b: GroundPoint, room: i32| {
        let (x, z) = if a.x == b.x { (room, 0) } else { (0, room) };
        let lo = at(a.x.min(b.x) - x, a.z.min(b.z) - z);
        let hi = at(a.x.max(b.x) + x, a.z.max(b.z) + z);
        let meets = |r: &chronicles_core::WalkRect| {
            r.min.x <= hi.x && r.max.x >= lo.x && r.min.z <= hi.z && r.max.z >= lo.z
        };
        area.open(a) && area.open(b) && !area.obstacles.iter().any(meets)
    };
    // They go on, across, and on again, wherever they turn.
    let turns = |a: i32, b: i32| {
        let round = (a.min(b) - ROUND..=a.max(b) + ROUND).step_by(5);
        [a, b].into_iter().chain(round)
    };
    let along = turns(from.x, to.x).map(|x| [from, at(x, from.z), at(x, to.z), to]);
    let across = turns(from.z, to.z).map(|z| [from, at(from.x, z), at(to.x, z), to]);
    let mut ways: Vec<_> = along.chain(across).collect();
    // A corner is worth a little detour.
    ways.sort_by_key(|w| {
        let legs = w.windows(2).filter(|l| l[0] != l[1]);
        legs.map(|l| l[0].x.abs_diff(l[1].x) + l[0].z.abs_diff(l[1].z) + 15)
            .sum::<u32>()
    });
    let free = |w: &&[GroundPoint; 4], room: i32| {
        let mut legs = w.windows(2).filter(|l| l[0] != l[1]);
        legs.all(|l| clear(l[0], l[1], room))
    };
    let way = [7, 4, 0].into_iter();
    let way = way.filter_map(|room| ways.iter().find(|w| free(w, room)));
    let mut way = way.map(|w| w[1..].to_vec()).next().unwrap_or(vec![to]);
    way.dedup();
    way.retain(|p| *p != from);
    way
}

/// A walk of at most two straight legs. In the player scenario the engine
/// paths around obstacles toward each waypoint, so only the corner must be
/// open ground.
fn go(engine: &mut SimulationEngine, area: &WalkArea, i: usize, to: GroundPoint) {
    go_past(engine, area, i, to, None, needs::PACE);
}

/// The same at another pace, by the corner that stays farther from what is
/// at `over`.
fn go_past(
    engine: &mut SimulationEngine,
    area: &WalkArea,
    i: usize,
    to: GroundPoint,
    over: Option<[GroundPoint; 2]>,
    pace: u32,
) {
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
            let near =
                |c: GroundPoint| over.map_or(0., |o| -apart([from, c], o).min(apart([c, to], o)));
            waypoints.push(
                corners
                    .into_iter()
                    .filter(|c| area.open(*c))
                    .min_by(|a, b| near(*a).total_cmp(&near(*b)))
                    .unwrap_or(corners[0]),
            );
        }
        waypoints.push(to);
        WalkingRoute {
            waypoints,
            units_per_tick: pace,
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

/// Lets a resident go on where they are going at `pace`.
fn stride(engine: &mut SimulationEngine, i: usize, pace: u32) {
    let id = direct::actor(i);
    let Some(state) = engine.world().spatial_state(&id) else {
        return;
    };
    let (Some(route), None) = (state.route(), state.need_visit()) else {
        return;
    };
    if route.units_per_tick == pace {
        return;
    }
    let mut waypoints = route.waypoints.clone();
    let next = state.destination();
    let k = waypoints.iter().position(|w| Some(*w) == next).unwrap_or(0);
    if route.repeat {
        waypoints.rotate_left(k);
    } else {
        waypoints.drain(..k);
    }
    let route = WalkingRoute {
        waypoints,
        units_per_tick: pace,
        repeat: route.repeat,
    };
    let _ = engine.execute(SimulationCommand::SetWalkingRoute {
        character: id,
        route: Some(route),
    });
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

    #[test]
    fn two_go_past_what_stands_in_the_way_and_not_up_to_it() {
        let at = |x: i32, z: i32| GroundPoint { x, z };
        let mut area = direct::Control::default().area;
        area.obstacles = vec![chronicles_core::WalkRect {
            min: at(-6, 40),
            max: at(6, 52),
        }];
        assert_eq!(way_for_two(&area, at(20, 0), at(20, 90)), [at(20, 90)]);
        let way = way_for_two(&area, at(0, 0), at(0, 90));
        assert_eq!(way.last(), Some(&at(0, 90)));
        let (mut from, mut long) = (at(0, 0), 0);
        for to in way {
            assert!(from.x == to.x || from.z == to.z, "{from:?} to {to:?}");
            let past = from.z.min(to.z) <= 52 && from.z.max(to.z) >= 40;
            assert!(!past || to.x.abs() > 12, "too near at {to:?}");
            long += from.x.abs_diff(to.x) + from.z.abs_diff(to.z);
            from = to;
        }
        assert!(long < 130, "{long} dm round a tree");
    }

    fn village() -> (SimulationEngine, direct::Control, Folk) {
        let mut engine = preview_engine(true);
        direct::initialize(&mut engine);
        let folk = Folk::new(&engine);
        (engine, direct::Control::default(), folk)
    }

    /// One fixed tick, in the order advance_simulation runs it, with Arthur
    /// (resident 0) in the player's hands.
    fn tick(engine: &mut SimulationEngine, c: &mut direct::Control, folk: &mut Folk) {
        if needs::advance(engine, Some(&c.area)) {
            if c.water.simulate(&mut c.earth, &mut c.motion, &c.removed) {
                c.area = direct::area(&c.removed, &c.earth, &c.water);
            }
            folk.tick(engine, c, 0);
            needs::pack_spares(engine);
            needs::plan(engine, 0, true, &folk.kept());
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
        let minds: Vec<_> = folk
            .minds
            .iter()
            .map(|id| folk.society.get(id).unwrap())
            .collect();
        for (i, mind) in minds.iter().enumerate() {
            assert_eq!(mind.name, RESIDENTS[i].name);
            let broad = looks[&direct::actor(i)].broad;
            assert_eq!(mind.sex == Sex::Male, broad, "{}", mind.name);
        }
        // Arthur and Luna share the west bed, Selena sleeps east.
        assert_eq!(minds[0].household, minds[2].household);
        assert_ne!(minds[0].household, minds[1].household);
    }

    #[test]
    fn whoever_runs_does_so_right_away_also_round_obstacles() {
        let (mut engine, mut c, mut folk) = village();
        tick(&mut engine, &mut c, &mut folk);
        let ways = [
            // From one side of her bed, and from the other.
            ((-10, 26), (41, 3)),
            ((-30, 26), (20, 8)),
            // Round the wells, the stall and the other bed.
            ((-56, 0), (-20, 8)),
            ((30, -32), (30, 6)),
            ((58, -20), (20, 8)),
            ((-20, 8), (42, 36)),
        ];
        for (from, to) in ways {
            let [from, to] = [from, to].map(|(x, z)| GroundPoint { x, z });
            let _ = engine.execute(SimulationCommand::SetWalkingRoute {
                character: direct::actor(2),
                route: None,
            });
            let put = engine.relocate_debug(&direct::actor(2), from, &c.area);
            assert!(put.unwrap() && c.area.open(to), "no room: {from:?}, {to:?}");
            folk.errands[2] = Errand::Free;
            assert!(folk.seek(&mut engine, &c.area, 2, to));
            folk.hasten(2);
            let mut ticks = 0;
            while at(&engine, 2) != to {
                tick(&mut engine, &mut c, &mut folk);
                ticks += 1;
                assert!(ticks < 30, "still at {:?}", at(&engine, 2));
                let route = engine.world().spatial_state(&direct::actor(2));
                let route = route.unwrap().route();
                if let Some(route) = route {
                    assert!(route.units_per_tick > 12, "{from:?}: a stroll");
                }
            }
            let far = from.x.abs_diff(to.x) + from.z.abs_diff(to.z);
            assert!(ticks <= far / 14 + 4, "{from:?} to {to:?}: {ticks} ticks");
        }
    }

    #[test]
    fn cold_reaches_both_residents_and_roofs_allow_recovery() {
        terrain::elsewhere(Some(4217));
        let (mut engine, mut c, mut folk) = village();
        let roster = roster::Roster::classic();
        let g = IVec2::new(7131206, -3863245);
        let peak = GroundPoint {
            x: g.x * 10,
            z: g.y * 10,
        };
        let home = GroundPoint { x: 0, z: 0 };
        c.origin = planet::origin(peak);
        for (i, p) in [peak, peak, home].into_iter().enumerate() {
            engine
                .relocate_debug(&direct::actor(i), p, &planet::bounds())
                .unwrap();
        }
        let half_hour = engine.ticks_per_day() / 48;
        for _ in 0..half_hour {
            folk.exposure(&mut engine, &mut c, &roster, 0);
        }
        assert!(c.wind.hypothermia > 0. && c.wind.warning().is_some());
        assert_eq!(folk.frost(0), folk.frost(1));
        assert!(folk.frost(1).0 > 0. && folk.condition(1).slow() > 0.);
        assert_eq!(folk.frost(2), (0., 0.));
        for i in 0..2 {
            folk.mirror(&mut engine, i);
            assert!(
                engine
                    .world()
                    .character_life(&direct::actor(i))
                    .unwrap()
                    .health
                    < 100
            );
        }
        let saved = serde_json::to_vec(&folk).unwrap();
        let restored = serde_json::from_slice::<Folk>(&saved)
            .unwrap()
            .restored(3)
            .unwrap();
        assert_eq!(folk.frost(1), restored.frost(1));
        let mut village = build::Village::default();
        // Build to one side, so only the resident going indoors is sheltered.
        build::lava_preview(&mut village, g + IVec2::X * 16);
        c.roofs.rebuild(&village.ledger);
        let room = village.ledger.completed_interior_spots()[0].1;
        assert!(c.roofs.covers(room) && !c.roofs.covers(peak));
        c.area = planet::bounds();
        let npc = folk.mind(1).clone();
        folk.society.get_mut(&npc).unwrap().doing = Activity::Leisure;
        folk.steer(&mut engine, &c, 1, 0, false, &c.roofs.shelters);
        assert!(matches!(folk.errand(1), Errand::Cover { at, .. } if *at == room));
        engine
            .relocate_debug(&direct::actor(1), room, &planet::bounds())
            .unwrap();
        // Controlling somebody else must not exchange the two deficits.
        for _ in 0..=half_hour * 2 {
            folk.exposure(&mut engine, &mut c, &roster, 1);
        }
        assert_eq!(folk.frost(1), (0., 0.));
        assert_eq!(c.wind.hypothermia, 0.);
        assert!(folk.condition(0).weak > folk.condition(1).weak);
        assert!(
            folk.society
                .get(folk.mind(0))
                .unwrap()
                .body
                .illness
                .is_none()
        );
        terrain::elsewhere(None);
    }

    #[test]
    fn cold_protection_uses_the_actual_cloak_and_retains_breath() {
        terrain::elsewhere(Some(4217));
        let (_, mut c, mut folk) = village();
        let roster = roster::Roster::classic();
        let mut edits = studio::Edits::default();
        let mut cast = figure::Cast::default();
        let peak = GroundPoint {
            x: 71312060,
            z: -38632450,
        };
        c.origin = planet::origin(peak);
        for i in 0..2 {
            let id = &roster.entries[i].id;
            let mut p = profile::Profile::founder(roster.world_seed, id);
            p.sliders[profile::OUTFIT] = profile::set_slot(0);
            p.sliders[profile::CLOAK] = 0;
            edits.0.insert(id.clone(), p.sliders);
            cast.profiles.insert(id.clone(), p);
        }
        folk.dress(&roster, &edits);
        let base = folk.warmth.clothes.clone();
        for (i, entry) in roster.entries.iter().enumerate().take(2) {
            cold::dress(i, &cast, &mut edits);
            let id = &entry.id;
            let mut expected = cast.profiles[id].sliders;
            expected[profile::CLOAK] = profile::slot(3, profile::CLOAKS.len());
            assert_eq!(edits.0[id], expected);
        }
        let edits: studio::Edits =
            serde_json::from_slice(&serde_json::to_vec(&edits).unwrap()).unwrap();
        folk.dress(&roster, &edits);
        for (i, &light) in base.iter().enumerate().take(2) {
            let sample =
                |layer| cold::sample(&c, &weather::Front::new(&c.water), peak, false, layer);
            let (air, loss) = sample(folk.warmth.clothes[i]);
            assert_eq!(air, 1.);
            assert!(loss < sample(light).1);
            assert_eq!(loss, 0.);
        }
        terrain::elsewhere(None);
    }

    #[test]
    fn fallen_residents_keep_their_rescue_window_and_only_the_unaided_die() {
        let roster = roster::Roster::classic();
        for saved in [0, 1] {
            let (mut engine, mut c, mut folk) = village();
            let [player, npc, helper] = [0, 1, 2].map(|i| folk.mind(i).clone());
            for who in [&player, &npc] {
                folk.society
                    .land_fall(who, chronicles_mind::body::Site::RightLeg, 1.);
            }
            let ticks = (talk::ailing::RESCUE_WINDOW / TICK_SECONDS) as usize;
            for _ in 0..ticks / 2 {
                folk.exposure(&mut engine, &mut c, &roster, 0);
            }
            let bytes = serde_json::to_vec(&folk).unwrap();
            let mut folk = serde_json::from_slice::<Folk>(&bytes)
                .unwrap()
                .restored(3)
                .unwrap();
            assert!(folk.condition(0).fall.critical() && folk.condition(1).fall.critical());
            let who = folk.mind(saved).clone();
            assert!(folk.society.tend(&helper, &who));
            for _ in ticks / 2..=ticks {
                folk.exposure(&mut engine, &mut c, &roster, 0);
            }
            for i in 0..2 {
                assert_eq!(folk.lives(i), i == saved);
                assert_eq!(identity::alive(&engine, &direct::actor(i)), i == saved);
            }
        }
    }

    #[test]
    fn cold_collapse_rescue_and_death_reach_both_worlds() {
        terrain::elsewhere(Some(4217));
        let roster = roster::Roster::classic();
        let peak = GroundPoint {
            x: 71312060,
            z: -38632450,
        };
        for rescued in [0, 1] {
            let (mut engine, mut c, mut folk) = village();
            engine.rescale_day(DAY).unwrap();
            c.origin = planet::origin(peak);
            for i in 0..2 {
                engine
                    .relocate_debug(&direct::actor(i), peak, &planet::bounds())
                    .unwrap();
            }
            let hour = engine.ticks_per_day() / 24;
            for _ in 0..hour * 4 / 5 {
                folk.exposure(&mut engine, &mut c, &roster, 0);
            }
            assert!(c.wind.cold.collapsed && folk.condition(1).freezing);
            assert!(folk.society.get(folk.mind(1)).unwrap().body.cold.critical > 0.);
            let victim = 1 - rescued;
            let away = GroundPoint {
                x: peak.x + 60,
                ..peak
            };
            engine
                .relocate_debug(&direct::actor(victim), away, &planet::bounds())
                .unwrap();
            folk.warmth.fire = Some(cold::Fire {
                at: peak,
                until: c.water.clock + u64::from(hour),
            });
            let bytes = serde_json::to_vec(&folk).unwrap();
            let mut folk = serde_json::from_slice::<Folk>(&bytes)
                .unwrap()
                .restored(3)
                .unwrap();
            for _ in 0..hour {
                folk.exposure(&mut engine, &mut c, &roster, 0);
            }
            for i in 0..3 {
                let alive = i != victim;
                assert_eq!(folk.society.get(folk.mind(i)).unwrap().alive(), alive);
                assert_eq!(
                    engine
                        .world()
                        .character_life(&direct::actor(i))
                        .unwrap()
                        .is_alive(),
                    alive
                );
            }
            assert!(!folk.condition(rescued).freezing);
            assert_eq!(folk.frost(rescued), (0., 1.));
            assert_eq!(folk.frost(victim), (0., 0.));
            c.water.clock += u64::from(hour);
            folk.exposure(&mut engine, &mut c, &roster, 0);
            assert!(folk.warmth.fire.is_none());
            assert!(folk.frost(rescued).0 > 0.);
        }
        terrain::elsewhere(None);
    }

    #[test]
    fn lava_hurts_player_and_npc_and_ash_clears_without_infection() {
        terrain::elsewhere(Some(4217));
        let (mut engine, mut c, mut folk) = village();
        let roster = roster::Roster::classic();
        let (hot, air, tick) = highlands::activity::test_flow();
        c.water.clock = tick;
        for (i, g) in [hot, hot, air].into_iter().enumerate() {
            let p = GroundPoint {
                x: g.x * 10,
                z: g.y * 10,
            };
            engine
                .relocate_debug(&direct::actor(i), p, &planet::bounds())
                .unwrap();
        }
        for _ in 0..4 {
            folk.exposure(&mut engine, &mut c, &roster, 0);
        }
        assert!(c.wind.lava);
        for i in 0..2 {
            folk.mirror(&mut engine, i);
            let body = &folk.society.get(folk.mind(i)).unwrap().body;
            assert_eq!(body.wounds.len(), 1);
            assert_eq!(body.wounds[0].cause, chronicles_mind::body::Cause::Fire);
            assert!(body.wounds[0].depth > 0.5);
            assert!(
                engine
                    .world()
                    .character_life(&direct::actor(i))
                    .unwrap()
                    .health
                    < 100
            );
        }
        assert!(folk.condition(2).cough > 0.);
        assert!(
            folk.society
                .get(folk.mind(2))
                .unwrap()
                .body
                .illness
                .is_none()
        );
        c.water.clock += u64::from(DAY);
        for _ in 0..16 {
            folk.exposure(&mut engine, &mut c, &roster, 0);
        }
        assert!(!c.wind.lava);
        assert_eq!(folk.condition(2).cough, 0.);
        terrain::elsewhere(None);
    }

    #[test]
    fn malnutrition_survives_saving_and_resolves_independently_of_infection() {
        use chronicles_mind::{body::Ailment, work::STORE_DAYS};
        let (mut engine, _, mut folk) = village();
        let (id, mind) = (direct::actor(1), folk.mind(1).clone());
        let rules = folk.society.rules.body.clone();
        let body = &mut folk.society.get_mut(&mind).unwrap().body;
        for day in 0..=STORE_DAYS {
            body.nutrition.ration(0., &rules, i64::from(day));
        }
        assert!(folk.society.sicken(&mind, Ailment::Cold, 0.4));
        folk.mirror(&mut engine, 1);
        let mut folk: Folk = serde_json::from_str(&serde_json::to_string(&folk).unwrap()).unwrap();
        let active = |sim: &SimulationEngine| sim.world().health_conditions(&id).unwrap()
            .values().filter(|c| c.is_active()).count();
        folk.mirror(&mut engine, 1);
        assert_eq!(active(&engine), 2);
        let body = &mut folk.society.get_mut(&mind).unwrap().body;
        body.nutrition.ration(1., &rules, i64::from(STORE_DAYS) + 1);
        assert_eq!(body.nutrition.illness, 0.);
        folk.mirror(&mut engine, 1);
        assert_eq!(active(&engine), 1);
        let known = engine.world().health_conditions(&id).unwrap();
        assert!(known.iter().any(|(key, c)| key.0.starts_with("illness-hunger-") && !c.is_active()));
    }

    #[test]
    fn what_happens_to_a_body_is_in_the_worlds_own_record() {
        use chronicles_mind::body::{Ailment, Cause, Site};
        use chronicles_mind::society::Witnesses;
        let (mut engine, mut c, mut folk) = village();
        let (id, mind) = (direct::actor(1), folk.mind(1).clone());
        for i in 0..RESIDENT_COUNT {
            // The mind and the world agree on how old everybody is.
            let born = engine.world().characters[&direct::actor(i)].birth_date.year;
            let p = folk.society.get(folk.mind(i)).unwrap();
            let years = i64::from(p.age(folk.society.date));
            assert_eq!(years, engine.date().year - born, "{}", p.name);
        }
        tick(&mut engine, &mut c, &mut folk);
        let kept = |e: &SimulationEngine| -> Vec<(HealthConditionKind, u8, bool)> {
            let known = e.world().health_conditions(&id).unwrap();
            known
                .values()
                .map(|c| (c.kind, c.severity, c.is_active()))
                .collect()
        };
        let health = |e: &SimulationEngine| e.world().character_life(&id).unwrap().health;
        assert!(kept(&engine).is_empty());
        let well = health(&engine);
        folk.society.hurt(
            &mind,
            Site::LeftArm,
            0.6,
            Cause::Fall,
            None,
            Witnesses::Nobody,
        );
        assert!(folk.society.sicken(&mind, Ailment::LungFever, 0.7));
        folk.society.get_mut(&mind).unwrap().body.vigour = 0.5;
        tick(&mut engine, &mut c, &mut folk);
        let has = kept(&engine);
        assert_eq!(has.len(), 2, "{has:?}");
        assert!(
            has.contains(&(HealthConditionKind::Injury, 60, true)),
            "{has:?}"
        );
        assert!(
            has.iter()
                .any(|c| c.0 == HealthConditionKind::Illness && c.2)
        );
        assert!(health(&engine) < well);
        // It heals: the record says so, and forgets nothing.
        folk.society.heal(&mind);
        tick(&mut engine, &mut c, &mut folk);
        assert!(kept(&engine).iter().all(|c| !c.2) && kept(&engine).len() == 2);
        assert_eq!(health(&engine), 100);
        // Whoever dies in the mind is dead in the world.
        folk.society.die(&mind, None);
        tick(&mut engine, &mut c, &mut folk);
        assert!(!identity::alive(&engine, &id));
        assert!(identity::alive(&engine, &direct::actor(2)));
    }

    #[test]
    fn the_ill_keep_to_their_bed_and_the_dearest_sits_with_them() {
        let (mut engine, mut c, mut folk) = village();
        // No storm that would send them home as well.
        c.water.mode = weather::Pattern::Drought;
        let doing = |folk: &mut Folk, i: usize, what: Activity| {
            let id = folk.mind(i).clone();
            folk.society.get_mut(&id).unwrap().doing = what;
        };
        // Luna lies ill, and Arthur, who is hers, is played by nobody here.
        let id = folk.mind(2).clone();
        folk.society.get_mut(&id).unwrap().body.vigour = 0.5;
        let slow = folk.pace(2);
        assert!(slow < needs::PACE, "{slow}");
        for _ in 0..160 {
            doing(&mut folk, 2, Activity::Ail);
            tick(&mut engine, &mut c, &mut folk);
        }
        assert_eq!(at(&engine, 2), home(2));
        assert_eq!(
            folk.held(),
            [] as [usize; 0],
            "she may still go to the well"
        );
        let id = folk.mind(1).clone();
        let luma = folk.mind(2).clone();
        folk.society.get_mut(&id).unwrap().bond(&luma).kin =
            Some(chronicles_mind::bond::Kin::Sibling);
        // She has to eat and sleep as well, but most of the time she is there.
        let (mut there, mut same, mut places) = (0, 0, Vec::new());
        const LONG: usize = 900;
        for k in 0..LONG {
            doing(&mut folk, 2, Activity::Ail);
            doing(&mut folk, 1, Activity::Nurse);
            tick(&mut engine, &mut c, &mut folk);
            let (a, b) = (at(&engine, 1), at(&engine, 2));
            same += usize::from(a == b);
            there += usize::from((a.x - b.x).abs().max((a.z - b.z).abs()) <= 20);
            if k % 30 == 0 {
                places.push((k, a.x, a.z, b.x, b.z));
            }
        }
        assert!(
            there * 2 > LONG && same < 20,
            "{there}, {same} of {LONG}: {places:?}"
        );
        let a = at(&engine, 1);
        // Well again, both go back to their rounds.
        for _ in 0..260 {
            for i in [1, 2] {
                doing(&mut folk, i, Activity::Leisure);
                let id = folk.mind(i).clone();
                let p = folk.society.get_mut(&id).unwrap();
                p.body = chronicles_mind::body::Body::of(0.);
                p.place = chronicles_mind::work::Place::Gathering;
            }
            tick(&mut engine, &mut c, &mut folk);
        }
        assert_eq!(
            (folk.errand(1), folk.errand(2)),
            (&Errand::Free, &Errand::Free)
        );
        assert!(at(&engine, 2) != home(2) || at(&engine, 1) != a);
    }

    #[test]
    fn what_they_eat_and_sleep_is_told_the_way_the_mind_has_it() {
        let mut fare = Fare::default();
        for x in [0.9, 0.7, 0.5] {
            fare.look(x, 0.2);
        }
        let (food, rest) = fare.told();
        assert!((food - 0.805).abs() < 1e-4 && (rest - 0.26).abs() < 1e-4);
        let mut full = Fare::default();
        full.look(1., 1.);
        assert_eq!(full.told(), (1., 1.));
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
                (w, r.repeat)
            };
            assert_eq!(sorted(&route), sorted(&rounds[k]), "{}", RESIDENTS[i].name);
            // Three days without a meal in this test: they may be slower.
            assert_eq!(route.units_per_tick, folk.pace(i));
        }
    }

    #[test]
    fn debug_001_fixture_starts_clean_without_phantom_jobs_children_or_memories() {
        let engine = crate::preview_engine(true);
        let folk = Folk::new_debug_001(&engine);
        assert_eq!(folk.minds_slice().len(), RESIDENTS.len());
        for id in folk.minds_slice() {
            let p = folk.society.get(id).expect("active mind exists");
            assert!(p.job.is_none(), "{} should have no phantom job", p.name);
            assert!(
                p.children.is_empty(),
                "{} should have no phantom children",
                p.name
            );
            assert!(
                p.memory.said.is_empty()
                    && p.memory.topics.is_empty()
                    && p.memory.episodes.is_empty(),
                "{} should start with clean memory",
                p.name
            );
            assert!(
                p.bonds.keys().all(|b| folk.minds_slice().contains(b)),
                "{} should not bond to offscreen villagers",
                p.name
            );
        }
        assert!(folk.society.favours.is_empty());
        assert!(folk.society.rumours.is_empty());
        let expected_mins = (daylight::Day::sample(engine.tick(), engine.ticks_per_day(), 0.)
            .hour
            .rem_euclid(24.)
            * 60.)
            .floor() as u16
            % 1440;
        assert_eq!(folk.society.clock_minutes, Some(expected_mins));

        let mut folk = folk;
        folk.sync_clock(0.02);
        assert_eq!(folk.society.clock_minutes, Some(1));
    }

    #[test]
    fn debug_002_fixture_is_midday_with_married_luma_and_friendly_sena() {
        use chronicles_mind::bond::{Kin, Romance};
        let engine = crate::preview_engine(true);
        let folk = Folk::new_debug_002(&engine);
        assert_eq!(folk.society.clock_minutes, Some(12 * 60));
        let [aru, sena, luma] = [folk.mind(0), folk.mind(1), folk.mind(2)];

        let aru_p = folk.society.get(aru).unwrap();
        let luma_p = folk.society.get(luma).unwrap();
        let sena_p = folk.society.get(sena).unwrap();

        assert_eq!(aru_p.bonds.get(luma).unwrap().kin, Some(Kin::Spouse));
        assert_eq!(luma_p.bonds.get(aru).unwrap().romance, Romance::Married);
        assert_eq!(aru_p.bonds.get(sena).unwrap().romance, Romance::None);
        assert_eq!(sena_p.bonds.get(aru).unwrap().romance, Romance::None);
        assert!(luma_p.bonds.get(sena).unwrap().affection > 0.5);
        for p in [aru_p, luma_p, sena_p] {
            assert!(p.job.is_none());
            assert!(p.children.is_empty());
            assert!(p.memory.topics.is_empty() && p.memory.said.is_empty());
        }
    }
}
