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
    /// The mind behind each active resident, by resident index.
    minds: Vec<CharacterId>,
    errands: Vec<Errand>,
    #[serde(default)]
    fare: Vec<Fare>,
    /// The weather last reported to the minds. A load reports it afresh.
    #[serde(skip)]
    heard: Option<Conditions>,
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
            heard: None,
        }
    }

    /// Clean `--debug-001` village fixture: keeps only the 3 active residents
    /// (`Aru`, `Sena`, `Luma`) with no phantom jobs, horses, children, offscreen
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
    /// - `[0: Aru, 1: Sena, 2: Luma]` with zero phantom jobs, children, or memories.
    /// - Aru <-> Luma: married spouse (`affection = 0.85`).
    /// - Aru <-> Sena: friendly acquaintance (`affection = 0.25`, non-romantic).
    /// - Luma <-> Sena: close friends (`affection = 0.65`).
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
    pub fn from_procedural(society: Society, minds: Vec<CharacterId>) -> Self {
        let n = minds.len();
        Self {
            society,
            minds,
            errands: vec![Errand::default(); n],
            fare: vec![Fare::default(); n],
            heard: None,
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
        let distinct = self
            .minds
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if self.minds.len() != expected
            || distinct != expected
            || self.minds.iter().any(|id| self.society.get(id).is_none())
        {
            return Err("Invalid village");
        }
        self.errands.resize(expected, Errand::default());
        self.fare.resize(expected, Fare::default());
        Ok(self)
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
            self.society.tick_day();
        }
        let rules = &self.society.rules.nature;
        let danger = self.society.nature.severity(rules).acute() >= rules.shelter_danger;
        let shelters: Vec<GroundPoint> = village
            .map(|v| {
                v.ledger
                    .completed_interior_spots()
                    .into_iter()
                    .map(|(_, p)| p)
                    .collect()
            })
            .unwrap_or_default();
        let count = self.minds.len();
        for i in 0..count {
            self.mirror(engine, i);
            self.steer(engine, control, i, player, danger, &shelters);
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
    fn mirror(&mut self, engine: &mut SimulationEngine, i: usize) {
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
        let now = (1. + 99. * p.body.vigour).round() as u8;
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
        if let Some(x) = &p.body.illness {
            let key = HealthConditionId(format!("illness-{}", x.day));
            has.insert(key, (HealthConditionKind::Illness, severity(x.level)));
        }
        if let Ok(known) = engine.world().health_conditions(&id) {
            for (key, c) in known {
                let ours = key.0.starts_with("wound-") || key.0.starts_with("illness-");
                let (character, condition_id) = (id.clone(), key.clone());
                match has.remove(key) {
                    Some((_, severity)) if c.is_active() && severity != c.severity => {
                        orders.push(SimulationCommand::UpdateHealthConditionSeverity {
                            character,
                            condition_id,
                            severity,
                        });
                    }
                    None if ours && c.is_active() => {
                        orders.push(SimulationCommand::ResolveHealthCondition {
                            character,
                            condition_id,
                        });
                    }
                    _ => {}
                }
            }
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

    /// Steps of the world a tick that a resident goes.
    fn pace(&self, index: usize) -> u32 {
        let body = self.condition(index);
        let (haste, brisk) = match self.errands[index] {
            Errand::Seek { haste, brisk, .. } => (haste, brisk),
            _ => (false, false),
        };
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

    /// What keeps the residents from the trips their needs call for.
    pub fn kept(&self) -> needs::Kept {
        needs::Kept {
            held: self.held(),
            along: self.company(),
            pace: (0..self.minds.len()).map(|i| self.pace(i)).collect(),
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
        let with = |&i: &usize| self.along(i) || self.seeking(i);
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

    /// Whether a resident goes along with somebody.
    pub fn along(&self, index: usize) -> bool {
        self.errands
            .get(index)
            .is_some_and(|e| matches!(e, Errand::Along { .. }))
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

    /// One fixed tick, in the order advance_simulation runs it, with Aru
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
        // Aru and Luma share the west bed, Sena sleeps east.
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
        // Luma lies ill, and Aru, who is hers, is played by nobody here.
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
            assert!(p.children.is_empty(), "{} should have no phantom children", p.name);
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
        let expected_mins =
            (daylight::Day::sample(engine.tick(), engine.ticks_per_day(), 0.).hour.rem_euclid(24.)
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
