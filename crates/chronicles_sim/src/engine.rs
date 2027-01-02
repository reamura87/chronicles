use std::collections::VecDeque;

use chronicles_core::{WorldError, WorldState};
use chronicles_time::{DeterministicRng, GameDate, SimulationClock};
use thiserror::Error;

use crate::{command::SimulationCommand, event::WorldEvent, life_course::LifeCourseScheduler};

#[derive(Debug, Error, PartialEq)]
pub enum SimulationError {
    #[error(transparent)]
    World(#[from] WorldError),
    #[error(transparent)]
    Resource(#[from] chronicles_core::ResourceError),
    #[error(transparent)]
    Perception(#[from] crate::perception::PerceptionError),
    #[error("life-course checks must be scheduled after the current world date")]
    LifeCourseEventMustBeInFuture,
}

/// Notifications are consumed at the frame boundary. Restoring a checkpoint
/// never delivers historical commands or events a second time.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "EngineCheckpoint")]
pub struct SimulationEngine {
    world: WorldState,
    clock: SimulationClock,
    rng: DeterministicRng,
    life_course: LifeCourseScheduler,
    #[serde(skip)]
    events: VecDeque<WorldEvent>,
    contacts: crate::perception::Contacts,
    #[serde(default)]
    direct_steps: std::collections::BTreeSet<chronicles_ids::CharacterId>,
    #[serde(default)]
    pub(crate) wildlife: crate::wildlife::Wildlife,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct EngineCheckpoint {
    world: WorldState,
    clock: SimulationClock,
    rng: DeterministicRng,
    life_course: Vec<crate::ScheduledLifeCourseEvent>,
    contacts: crate::perception::Contacts,
    #[serde(default)]
    direct_steps: std::collections::BTreeSet<chronicles_ids::CharacterId>,
    #[serde(default)]
    pub(crate) wildlife: crate::wildlife::Wildlife,
}

impl TryFrom<EngineCheckpoint> for SimulationEngine {
    type Error = &'static str;

    fn try_from(data: EngineCheckpoint) -> Result<Self, Self::Error> {
        let EngineCheckpoint { world, clock, rng, life_course, contacts, direct_steps, wildlife } = data;
        let today = world.date.ok_or("missing world date")?;
        let valid_date = |d: GameDate| GameDate::new(d.year, d.month, d.day).is_ok();
        if !clock.is_consistent() || !valid_date(today) || today.year == i64::MAX {
            return Err("invalid clock or date");
        }
        if direct_steps.iter().any(|id| !world.spatial.contains_key(id)) {
            return Err("unplaced direct walker");
        }
        if !contacts.valid_for(&world) {
            return Err("invalid sight contact");
        }
        for (id, character) in &world.characters {
            if id != &character.id || !valid_date(character.birth_date)
                || !world.character_life.contains_key(id)
                || !world.biological_needs.get(id).is_some_and(|n| n.is_valid())
            {
                return Err("incomplete character state");
            }
        }
        if world.spatial.keys().any(|id| !world.characters.contains_key(id)) {
            return Err("orphaned spatial state");
        }
        if wildlife.pastures.iter().any(|(&id, pen)| !pen.valid(id)) {
            return Err("invalid livestock yard");
        }
        if !world.harvest_valid() {return Err("invalid harvested material balances");}
        let mut scheduler = LifeCourseScheduler::default();
        let mut seen = std::collections::BTreeSet::new();
        for check in life_course {
            if !valid_date(check.date) || check.date <= today
                || !world.character_life(&check.character).is_ok_and(|life| life.is_alive())
                || !seen.insert((check.character.clone(), check.kind))
            {
                return Err("invalid scheduled check");
            }
            scheduler.schedule(check.date, check.character, check.kind);
        }
        Ok(Self { world, clock, rng, life_course: scheduler, events: VecDeque::new(), contacts, direct_steps, wildlife })
    }
}

impl SimulationEngine {
    pub fn rescale_day(&mut self, period: u32) -> Option<()> {
        self.clock.rescale(period)
    }

    pub fn ticks_per_day(&self) -> u32 {
        self.clock.ticks_per_day()
    }

    pub fn new(start_date: GameDate, seed: u64, ticks_per_day: u32) -> Self {
        let world = WorldState {
            date: Some(start_date),
            ..WorldState::default()
        };

        Self {
            world,
            clock: SimulationClock::new(ticks_per_day),
            rng: DeterministicRng::new(seed),
            life_course: LifeCourseScheduler::default(),
            events: VecDeque::new(),
            contacts: crate::perception::Contacts::default(),
            direct_steps: Default::default(),
            wildlife: Default::default(),
        }
    }

    pub fn date(&self) -> GameDate {
        self.world.date.expect("simulation world always has a date")
    }

    pub fn buy_material(&mut self, buyer: &chronicles_ids::CharacterId,
        seller: &chronicles_ids::CharacterId, source: chronicles_core::harvest::Source)
        -> Result<(), chronicles_core::ResourceError> {
        if self.is_paused() { return Err(chronicles_core::ResourceError::TradingPaused); }
        self.world.buy_material(buyer, seller, source)?;
        self.events.push_back(WorldEvent::MaterialBought {
            buyer: buyer.clone(), seller: seller.clone(), source,
        });
        Ok(())
    }

    pub fn craft(&mut self, actor: &chronicles_ids::CharacterId,
        recipe: chronicles_core::harvest::craft::Recipe)
        -> Result<chronicles_core::harvest::craft::Crafted, chronicles_core::harvest::craft::CraftError> {
        if self.is_paused() {
            return Err(chronicles_core::harvest::craft::CraftError::Paused);
        }
        let receipt = self.world.craft(actor, recipe)?;
        self.events.push_back(WorldEvent::Crafted(receipt.clone()));
        Ok(receipt)
    }

    /// See [`chronicles_core::WorldState::farm`].
    pub fn farm(
        &mut self,
        actor: &chronicles_ids::CharacterId,
        at: (i32, i32),
        crop: chronicles_core::farm::Crop,
    ) -> Result<chronicles_core::farm::Yield, chronicles_core::farm::FarmError> {
        if self.is_paused() {
            return Err(chronicles_core::farm::FarmError::Paused);
        }
        self.world.farm(actor, at, crop)
    }

    /// See [`chronicles_core::WorldState::abandon`].
    pub fn abandon_bed(&mut self, actor: &chronicles_ids::CharacterId, at: (i32, i32)) -> bool {
        !self.is_paused() && self.world.abandon(actor, at)
    }

    /// Whatever was planted grows up to this hour of the world.
    pub fn grow_beds(&mut self, sky: impl FnOnce() -> (f32, bool)) {
        let hour = self.tick() * 24 / u64::from(self.ticks_per_day()) + 1;
        self.world.farm.grow(hour, sky);
    }

    pub fn grow_fields(&mut self, sky: impl FnMut((i32,i32)) -> (f32,bool)) {
        if !self.is_paused() {
            let hour = self.tick() * 24 / u64::from(self.ticks_per_day()) + 1;
            self.world.farm.grow_fields(hour, sky);
        }
    }

    pub fn issue_food(&mut self, building: u64, requested: u32) -> u32 {
        if self.is_paused() { return 0; }
        self.world.issue_food(building, requested)
    }

    pub(crate) fn tend_livestock(&mut self, who: &chronicles_ids::CharacterId, feed: u32, meals: u32) -> bool {
        !self.is_paused() && self.world.tend_livestock(who,feed,meals)
    }

    /// See [`chronicles_core::WorldState::use_bandage`].
    pub fn use_bandage(&mut self, actor: &chronicles_ids::CharacterId) -> bool {
        !self.is_paused() && self.world.use_bandage(actor)
    }

    pub fn mine_deposit(
        &mut self,
        actor: &chronicles_ids::CharacterId,
        node: chronicles_core::harvest::NodeId,
        catalog: impl FnOnce(chronicles_core::harvest::NodeId) -> Option<chronicles_core::harvest::minerals::Mineral>,
    ) -> Result<chronicles_core::harvest::minerals::Mineral, chronicles_core::harvest::HarvestError> {
        if self.is_paused() {return Err(chronicles_core::harvest::HarvestError::Paused);}
        self.world.mine_deposit(actor, node, catalog)
    }

    pub fn renew_tree(&mut self,node:chronicles_core::harvest::NodeId)->bool {
        !self.is_paused() && self.world.renew_tree(node)
    }

    pub fn gather(&mut self,actor:&chronicles_ids::CharacterId,node:chronicles_core::harvest::NodeId,
        sites:&std::collections::BTreeSet<chronicles_core::harvest::NodeId>)
        ->Result<chronicles_core::harvest::HarvestReceipt,chronicles_core::harvest::HarvestError> {
        if self.is_paused() {return Err(chronicles_core::harvest::HarvestError::Paused);}
        let receipt=self.world.gather(actor,node,sites)?;
        self.events.push_back(WorldEvent::Gathered(receipt.clone()));
        Ok(receipt)
    }

    /// Take what a patch of clay or fibre has; it is back after `rest` ticks.
    pub fn pick(&mut self, actor: &chronicles_ids::CharacterId,
        patch: chronicles_core::harvest::load::Patch, rest: u64)
        -> Option<chronicles_core::harvest::load::Load> {
        if self.is_paused() { return None; }
        let now = self.tick();
        self.world.pick(actor, patch, now, now.saturating_add(rest))
    }

    pub(crate) fn give_ore(&mut self,from:&chronicles_ids::CharacterId,to:&chronicles_ids::CharacterId,node:chronicles_core::harvest::NodeId,reach:u32)->bool {
        !self.is_paused() && self.world.give_ore(from,to,node,reach)
    }

    pub(crate) fn store_haul(&mut self, who:&chronicles_ids::CharacterId,place:chronicles_core::harvest::warehouse::Warehouse,
        stock:chronicles_core::harvest::warehouse::Stock,ore:Option<chronicles_core::harvest::NodeId>)->bool{
        !self.is_paused() && self.world.store_haul(who,place,stock,ore)
    }

    pub fn take_stock(&mut self, who:&chronicles_ids::CharacterId,place:chronicles_core::harvest::warehouse::Warehouse,
        want:Option<chronicles_core::harvest::load::Load>)->Option<chronicles_core::harvest::warehouse::Stock>{
        if self.is_paused(){return None;}
        self.world.take_stock(who,place,want)
    }

    pub(crate) fn pack_fruit(&mut self, actor: &chronicles_ids::CharacterId,
        patch: chronicles_core::harvest::load::Patch, rest: u64) -> bool {
        let now = self.tick();
        !self.is_paused() && self.world.pack_fruit(actor, patch, now, now.saturating_add(rest))
    }

    pub(crate) fn pass_haul(&mut self, from: &chronicles_ids::CharacterId, to: &chronicles_ids::CharacterId,
        materials: chronicles_core::harvest::load::Load, food: u32, reach: u32) -> bool {
        !self.is_paused() && self.world.pass_haul(from, to, materials, food, reach)
    }

    /// Spend one piece of carried wood, only on a running clock.
    pub fn burn_firewood(&mut self, actor: &chronicles_ids::CharacterId) -> bool {
        !self.is_paused() && self.world.burn_firewood(actor)
    }

    /// Give what somebody carries to a building, as far as it is wanted.
    pub fn hand_over(&mut self, actor: &chronicles_ids::CharacterId,
        want: chronicles_core::harvest::load::Load) -> chronicles_core::harvest::load::Load {
        self.world.hand_over(actor, want)
    }

    pub fn hand_back(&mut self, actor: &chronicles_ids::CharacterId,
        load: chronicles_core::harvest::load::Load) -> chronicles_core::harvest::load::Load {
        self.world.hand_back(actor, load)
    }

    pub fn world(&self) -> &WorldState {
        &self.world
    }

    pub fn tick(&self) -> u64 {
        self.clock.tick()
    }

    pub fn is_paused(&self) -> bool {
        self.clock.paused()
    }

    pub fn rng(&mut self) -> &mut DeterministicRng {
        &mut self.rng
    }

    pub fn execute(&mut self, command: SimulationCommand) -> Result<(), SimulationError> {
        match command {
            SimulationCommand::Pause => {
                if !self.clock.paused() {
                    self.clock.set_paused(true);
                    self.events.push_back(WorldEvent::SimulationPaused);
                }
            }
            SimulationCommand::Resume => {
                if self.clock.paused() {
                    self.clock.set_paused(false);
                    self.events.push_back(WorldEvent::SimulationResumed);
                }
            }
            SimulationCommand::AddVillage(village) => {
                let id = village.id.clone();
                self.world.add_village(village)?;
                self.events
                    .push_back(WorldEvent::VillageAdded { village: id });
            }
            SimulationCommand::SetVillagePopulation { village, people } => {
                let previous_people = self.world.set_village_population(&village, people)?;
                self.events.push_back(WorldEvent::VillagePopulationChanged {
                    village,
                    previous_people,
                    people,
                });
            }
            SimulationCommand::MoveCharacterToVillage { character, village } => {
                let previous_village =
                    self.world.move_character_to_village(&character, &village)?;
                self.events.push_back(WorldEvent::CharacterMovedToVillage {
                    character,
                    previous_village,
                    village,
                });
            }
            SimulationCommand::RecordParentage { parent, child, kind } => {
                self.world.add_parentage(&parent, &child, kind)?;
                self.events.push_back(WorldEvent::ParentageRecorded { parent, child, kind });
            }
            SimulationCommand::RecordWorldEvent(event) => {
                let event_id = event.id.clone();
                self.world.record_world_event(event)?;
                self.events.push_back(WorldEvent::WorldFactRecorded { event_id });
            }
            SimulationCommand::RecordEventMemory { observer, event_id, memory } => {
                let previous = self.world.record_event_memory(&observer, &event_id, memory.clone())?;
                self.events.push_back(WorldEvent::EventMemoryRecorded {
                    observer,
                    event_id,
                    previous,
                    memory,
                });
            }
            SimulationCommand::RecordMemoryConsolidation(consolidation) => {
                let observer = consolidation.observer.clone();
                let consolidation_id = consolidation.id.clone();
                let source_count = consolidation.source_count();
                if self.world.record_memory_consolidation(consolidation)? {
                    self.events.push_back(WorldEvent::MemoryConsolidationRecorded {
                        observer,
                        consolidation_id,
                        source_count,
                    });
                }
            }
            SimulationCommand::RecordBelief(belief) => {
                let observer = belief.observer.clone();
                let belief_id = belief.id.clone();
                if self.world.record_belief(belief)? {
                    self.events.push_back(WorldEvent::BeliefRecorded { observer, belief_id });
                }
            }
            SimulationCommand::ReviseBelief { observer, belief_id, revision } => {
                let observation_id = revision.observation_id.clone();
                let kind = revision.kind;
                let previous = revision.expected_version;
                if self.world.revise_belief(&observer, &belief_id, revision)? {
                    self.events.push_back(WorldEvent::BeliefRevised {
                        observer,
                        belief_id,
                        observation_id,
                        version: previous + 1,
                        kind,
                    });
                }
            }
            SimulationCommand::LinkEvidence { observer, link } => {
                if self.world.link_evidence(&observer, link.clone())? {
                    self.events.push_back(WorldEvent::EvidenceLinked { observer, link });
                }
            }
            SimulationCommand::ResourceOrder(order) => {
                if let Some(receipt) = self.world.apply_resource_order(order)? {
                    if let (
                        chronicles_core::ResourceAction::Consume { character, kind, target_level },
                        Some(previous_level),
                    ) = (&receipt.order.action, receipt.previous_level) {
                        self.events.push_back(WorldEvent::BiologicalNeedLevelChanged {
                            character: character.clone(),
                            kind: kind.need(),
                            previous_level,
                            level: *target_level,
                            date: receipt.date,
                        });
                    }
                    if let (
                        chronicles_core::ResourceAction::UseSite { character, site },
                        Some(previous_level),
                    ) = (&receipt.order.action, receipt.previous_level) {
                        self.events.push_back(WorldEvent::BiologicalNeedLevelChanged {
                            character: character.clone(),
                            kind: site.kind,
                            previous_level,
                            level: site.target_level,
                            date: receipt.date,
                        });
                    }
                    self.events.push_back(WorldEvent::ResourceOrderApplied(receipt));
                }
            }
            SimulationCommand::SeekNeeds { character, known_sites, units_per_tick } => {
                if let Some(site) = self.world.seek_needs(&character, &known_sites, units_per_tick)? {
                    self.events.push_back(WorldEvent::NeedVisitStarted { character, site });
                }
            }
            SimulationCommand::PlaceCharacter { character, position } => {
                if self.world.place_character(&character, position)? {
                    self.events.push_back(WorldEvent::CharacterPlaced { character, position });
                }
            }
            SimulationCommand::SetWalkingRoute { character, route } => {
                let active = route.is_some();
                if self.world.set_walking_route(&character, route)? {
                    self.events.push_back(WorldEvent::WalkingRouteChanged { character, active });
                }
            }
            SimulationCommand::SampleEncounters { policy, barriers } => {
                let scene = crate::perception::VisualScene::from_world(&self.world, barriers);
                let (next, pending) = self.contacts.prepare(
                    &self.world, &scene, policy, self.tick(), self.date(),
                )?;
                for observation in pending {
                    self.execute(SimulationCommand::RecordObservation(observation))?;
                }
                self.contacts = next;
            }
            SimulationCommand::ScanVision { observer, scene, policy, sample } => {
                let pending = scene.prepare(&self.world, &observer, policy, &sample, self.date())?;
                for observation in pending {
                    self.execute(SimulationCommand::RecordObservation(observation))?;
                }
            }
            SimulationCommand::RecordObservation(observation) => {
                let observer = observation.observer.clone();
                let observation_id = observation.id.clone();
                if self.world.record_observation(observation)? {
                    self.events.push_back(WorldEvent::ObservationRecorded { observer, observation_id });
                }
            }
            SimulationCommand::SetBeliefThreadStatus { observer, belief_id, status } => {
                let previous = self.world.set_belief_thread_status(&observer, &belief_id, status)?;
                self.events.push_back(WorldEvent::BeliefThreadStatusChanged {
                    observer,
                    belief_id,
                    previous,
                    status,
                });
            }
            SimulationCommand::SetSocialRelationship { observer, target, relationship } => {
                let previous = self.world.set_social_relationship(&observer, &target, relationship.clone())?;
                self.events.push_back(WorldEvent::SocialRelationshipChanged {
                    observer, target, previous, relationship,
                });
            }
            SimulationCommand::AddCharacter(character) => {
                let id = character.id.clone();
                self.world.add_character(character)?;
                self.events
                    .push_back(WorldEvent::CharacterAdded { character: id });
            }
            SimulationCommand::BirthCharacter(character) => {
                let id = character.id.clone();
                let date = self.date();
                self.world.birth_character(character)?;
                self.events.push_back(WorldEvent::CharacterBorn {
                    character: id,
                    date,
                });
            }
            SimulationCommand::SetCharacterHealth { character, health } => {
                self.world.set_character_health(&character, health)?;
                self.events
                    .push_back(WorldEvent::CharacterHealthChanged { character, health });
            }
            SimulationCommand::AddHealthCondition {
                character,
                condition,
            } => {
                self.world
                    .add_health_condition(&character, condition.clone())?;
                self.events.push_back(WorldEvent::HealthConditionAdded {
                    character,
                    condition,
                });
            }
            SimulationCommand::UpdateHealthConditionSeverity {
                character,
                condition_id,
                severity,
            } => {
                let (date, previous_severity) = self.world.update_health_condition_severity(
                    &character,
                    &condition_id,
                    severity,
                )?;
                self.events
                    .push_back(WorldEvent::HealthConditionSeverityChanged {
                        character,
                        condition_id,
                        previous_severity,
                        severity,
                        date,
                    });
            }
            SimulationCommand::SetBiologicalNeedLevel {
                character,
                kind,
                level,
            } => {
                let (date, previous_level) = self
                    .world
                    .set_biological_need_level(&character, kind, level)?;
                self.events
                    .push_back(WorldEvent::BiologicalNeedLevelChanged {
                        character,
                        kind,
                        previous_level,
                        level,
                        date,
                    });
            }
            SimulationCommand::ResolveHealthCondition {
                character,
                condition_id,
            } => {
                let date = self
                    .world
                    .resolve_health_condition(&character, &condition_id)?;
                self.events.push_back(WorldEvent::HealthConditionResolved {
                    character,
                    condition_id,
                    date,
                });
            }
            SimulationCommand::KillCharacter(id) => {
                let date = self.world.kill_character(&id)?;
                self.life_course.cancel_character(&id);
                self.contacts.forget(&id);
                self.events.push_back(WorldEvent::CharacterDied {
                    character: id,
                    date,
                });
            }
            SimulationCommand::ScheduleLifeCourseEvent {
                date,
                character,
                kind,
            } => {
                if date <= self.date() {
                    return Err(SimulationError::LifeCourseEventMustBeInFuture);
                }
                let life = self.world.character_life(&character)?;
                if !life.is_alive() {
                    return Err(WorldError::CharacterAlreadyDead(character).into());
                }
                self.life_course.schedule(date, character.clone(), kind);
                self.events.push_back(WorldEvent::LifeCourseEventScheduled {
                    character,
                    kind,
                    date,
                });
            }
            SimulationCommand::CancelLifeCourseEvent { character, kind } => {
                if self.life_course.cancel(&character, kind) {
                    self.events
                        .push_back(WorldEvent::LifeCourseEventCancelled { character, kind });
                }
            }
            SimulationCommand::RemoveCharacter(id) => {
                self.world.remove_character(&id)?;
                self.direct_steps.remove(&id);
                self.life_course.cancel_character(&id);
                self.contacts.forget(&id);
                self.events
                    .push_back(WorldEvent::CharacterRemoved { character: id });
            }
        }

        Ok(())
    }

    /// Multiple motor steps between world ticks count as a single active
    /// walking interval. A blocked or paused attempt has no side effects.
    pub fn step_controlled(
        &mut self,
        actor: &chronicles_ids::CharacterId,
        delta: chronicles_core::GroundPoint,
        area: &chronicles_core::WalkArea,
    ) -> Result<bool, SimulationError> {
        self.step_on_map(actor,delta,area,false)
    }

    pub fn step_on_map(
        &mut self,
        actor: &chronicles_ids::CharacterId,
        delta: chronicles_core::GroundPoint,
        area: &chronicles_core::WalkArea,
        wrap: bool,
    ) -> Result<bool, SimulationError> {
        if self.is_paused() { return Ok(false); }
        let Some(step) = self.world.step_on_map(actor, delta, area, wrap)? else {
            return Ok(false);
        };
        self.direct_steps.insert(actor.clone());
        self.events.push_back(WorldEvent::CharacterStepped { character: actor.clone(), step });
        Ok(true)
    }

    pub(crate) fn follow_road(
        &mut self,
        actor: &chronicles_ids::CharacterId,
        goal: chronicles_core::GroundPoint,
        pace: u32,
        area: &chronicles_core::WalkArea,
    ) -> Option<chronicles_core::WalkingStep> {
        if self.is_paused() {
            return None;
        }
        let step = self.world.follow_road(actor, goal, pace, area).ok()??;
        self.direct_steps.insert(actor.clone());
        self.events.push_back(WorldEvent::CharacterStepped {
            character: actor.clone(),
            step,
        });
        Some(step)
    }

    /// See [`chronicles_core::WorldState::begin_anew`].
    pub fn begin_anew(&mut self, id: &chronicles_ids::CharacterId) -> Result<(), SimulationError> {
        Ok(self.world.begin_anew(id)?)
    }

    pub fn relocate_debug(&mut self,actor:&chronicles_ids::CharacterId,to:chronicles_core::GroundPoint,
        area:&chronicles_core::WalkArea)->Result<bool,SimulationError>{
        if self.is_paused(){return Ok(false);}
        Ok(self.world.relocate_debug(actor,to,area)?)
    }

    pub fn move_body(
        &mut self,
        actor: &chronicles_ids::CharacterId,
        to: chronicles_core::GroundPoint,
        area: &chronicles_core::WalkArea,
    ) -> Result<bool, SimulationError> {
        if self.is_paused() {
            return Ok(false);
        }
        Ok(self.world.move_body(actor, to, area)?)
    }

    /// Legacy scenarios have no implicit biological clock.
    pub fn advance(&mut self) -> bool {
        self.advance_with_needs(crate::metabolism::NeedPolicy::default())
    }

    /// Every completed tick charges elapsed time and actual walking once.
    /// Apply costs before arrival service, so a drink on this step restores
    /// the advertised satisfaction level even after a long walk.
    pub fn advance_with_needs(&mut self, policy: crate::metabolism::NeedPolicy) -> bool {
        self.advance_in(policy,None)
    }

    /// A scenario can share one obstacle map between manual and autonomous steps.
    pub fn advance_in(&mut self,policy:crate::metabolism::NeedPolicy,area:Option<&chronicles_core::WalkArea>)->bool {
        let day_completed = self.clock.advance();

        if self.clock.paused() || self.clock.tick() == 0 {
            return false;
        }

        self.events.push_back(WorldEvent::TickAdvanced {
            tick: self.clock.tick(),
        });

        if day_completed {
            let mut date = self.date();
            date.next_day();
            self.world.date = Some(date);
            self.events.push_back(WorldEvent::DayAdvanced { date });
            for scheduled in self.life_course.drain_due(date) {
                let is_alive = self
                    .world
                    .character_life(&scheduled.character)
                    .is_ok_and(|life| life.is_alive());
                if is_alive {
                    self.events.push_back(WorldEvent::LifeCourseCheckDue {
                        character: scheduled.character,
                        kind: scheduled.kind,
                        scheduled_date: scheduled.date,
                        evaluated_on: date,
                    });
                }
            }
        }

        let mut moved = std::mem::take(&mut self.direct_steps);
        for (character, step) in self.world.advance_walking_in(area) {
            if policy.walking_extra != crate::metabolism::NeedCost::default() && step.from != step.to {
                moved.insert(character.clone());
            }
            self.events.push_back(WorldEvent::CharacterStepped { character, step });
        }
        if policy != crate::metabolism::NeedPolicy::default() {
            let changes = policy.changes(&self.world, &moved);
            for command in changes {
                self.execute(command).expect("validated reductions for live residents");
            }
        }
        for outcome in self.world.resolve_need_visits() {
            if outcome.level != outcome.previous_level {
                self.events.push_back(WorldEvent::BiologicalNeedLevelChanged {
                    character: outcome.character.clone(),
                    kind: outcome.site.kind,
                    previous_level: outcome.previous_level,
                    level: outcome.level,
                    date: outcome.date,
                });
            }
            self.events.push_back(WorldEvent::NeedVisitCompleted(outcome));
        }
        true
    }

    pub fn drain_events(&mut self) -> Vec<WorldEvent> {
        self.events.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life_course::LifeCourseEventKind;
    use chronicles_core::{Belief, BeliefEntity, BeliefProvenance, BeliefThreadStatus, BeliefValue, Proposition, PropositionKind, BiologicalNeedKind, Character, KinshipKind, SocialRelationship, TrustBeta, Village, VillageStatus, VillageTier, WorldFactEvent, WorldFactKind, EventKnowledgeSource, EventMemory, MemoryConsolidation, MemoryConsolidationSource};
    use chronicles_ids::{BeliefId, CharacterId, EventId, VillageId};

    fn create_engine() -> SimulationEngine {
        SimulationEngine::new(GameDate::new(2026, 1, 1).unwrap(), 12345, 4)
    }

    fn sample_village(id: &str) -> Village {
        Village {
            id: VillageId::from(id),
            name: "Watu Lor".into(),
            people: 9,
            tier: VillageTier::Camp,
            status: VillageStatus::Alive,
            founded: -120,
            culture: None,
            religion: None,
            chief: None,
        }
    }

    fn sample_character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: "Aru".into(),
            birth_date: GameDate::new(2026, 1, 1).unwrap(),
            home_village: None,
        }
    }


    fn sample_relationship() -> SocialRelationship {
        SocialRelationship {
            trust: TrustBeta { alpha: 2, beta: 3 },
            affection: 20,
            fear: 10,
            resentment: 5,
            dependence: 0,
            respect: 30,
            perceived_power: 40,
            familiarity: 15,
            obligation_balance: 0,
            romantic_interest: 0,
            rationalization: 0,
            believed_reciprocity: 10,
            bond_strength: 5,
            last_interaction: None,
            impression: None,
        }
    }

    #[test]
    fn engine_advances_ticks() {
        let mut engine = create_engine();
        assert!(engine.advance());
        assert_eq!(engine.tick(), 1);
    }

    #[test]
    fn engine_advances_world_date_after_required_ticks() {
        let mut engine = create_engine();
        for _ in 0..4 {
            engine.advance();
        }
        assert_eq!(engine.date(), GameDate::new(2026, 1, 2).unwrap());
        assert_eq!(engine.world().date, Some(engine.date()));
    }

    #[test]
    fn pause_stops_simulation() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::Pause).unwrap();
        assert!(!engine.advance());
        assert_eq!(engine.tick(), 0);
    }

    #[test]
    fn resume_continues_simulation() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::Pause).unwrap();
        engine.execute(SimulationCommand::Resume).unwrap();
        assert!(engine.advance());
        assert_eq!(engine.tick(), 1);
    }

    #[test]
    fn completed_day_generates_event() {
        let mut engine = create_engine();
        for _ in 0..4 {
            engine.advance();
        }
        let events = engine.drain_events();
        assert!(events.iter().any(|event| matches!(
            event,
            WorldEvent::DayAdvanced { date }
                if *date == GameDate::new(2026, 1, 2).unwrap()
        )));
    }

    #[test]
    fn adding_character_updates_world_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_000001");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_000001",
            )))
            .unwrap();

        assert!(engine.world().character(&id).is_ok());
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::CharacterAdded { character: id })
        );
    }

    #[test]
    fn duplicate_character_command_returns_error_without_event() {
        let mut engine = create_engine();
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_000001",
            )))
            .unwrap();
        engine.drain_events();

        let result = engine.execute(SimulationCommand::AddCharacter(sample_character(
            "chr_000001",
        )));
        assert!(matches!(
            result,
            Err(SimulationError::World(WorldError::CharacterAlreadyExists(
                _
            )))
        ));
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn removing_character_updates_world_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_000001");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_000001",
            )))
            .unwrap();
        engine.drain_events();

        engine
            .execute(SimulationCommand::RemoveCharacter(id.clone()))
            .unwrap();

        assert!(engine.world().character(&id).is_err());
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::CharacterRemoved { character: id })
        );
    }

    #[test]
    fn removing_missing_character_returns_error() {
        let mut engine = create_engine();
        let id = CharacterId::from("missing");
        assert!(matches!(
            engine.execute(SimulationCommand::RemoveCharacter(id)),
            Err(SimulationError::World(WorldError::CharacterNotFound(_)))
        ));
    }

    #[test]
    fn birth_command_adds_character_and_emits_birth_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_baby");
        let character = Character {
            birth_date: engine.date(),
            ..sample_character("chr_baby")
        };

        engine
            .execute(SimulationCommand::BirthCharacter(character))
            .unwrap();

        assert!(engine.world().character(&id).is_ok());
        assert!(engine.drain_events().contains(&WorldEvent::CharacterBorn {
            character: id,
            date: GameDate::new(2026, 1, 1).unwrap(),
        }));
    }

    #[test]
    fn birth_command_rejects_non_current_birth_date() {
        let mut engine = create_engine();
        let mut character = sample_character("chr_future");
        character.birth_date = GameDate::new(2026, 1, 2).unwrap();

        assert!(
            engine
                .execute(SimulationCommand::BirthCharacter(character))
                .is_err()
        );
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn health_command_updates_character_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_health");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_health",
            )))
            .unwrap();
        engine.drain_events();

        engine
            .execute(SimulationCommand::SetCharacterHealth {
                character: id.clone(),
                health: 65,
            })
            .unwrap();

        assert_eq!(engine.world().character_life(&id).unwrap().health, 65);
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::CharacterHealthChanged {
                    character: id,
                    health: 65,
                })
        );
    }

    #[test]
    fn kill_command_records_death_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_dead");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_dead",
            )))
            .unwrap();
        engine.drain_events();

        engine
            .execute(SimulationCommand::KillCharacter(id.clone()))
            .unwrap();

        assert!(!engine.world().character_life(&id).unwrap().is_alive());
        assert!(engine.drain_events().contains(&WorldEvent::CharacterDied {
            character: id,
            date: GameDate::new(2026, 1, 1).unwrap(),
        }));
    }

    #[test]
    fn scheduled_life_course_check_is_emitted_on_its_due_date() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_scheduled");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_scheduled",
            )))
            .unwrap();
        engine.drain_events();

        let due = GameDate::new(2026, 1, 3).unwrap();
        engine
            .execute(SimulationCommand::ScheduleLifeCourseEvent {
                date: due,
                character: id.clone(),
                kind: LifeCourseEventKind::MortalityCheck,
            })
            .unwrap();

        for _ in 0..8 {
            engine.advance();
        }
        let events = engine.drain_events();
        assert!(events.contains(&WorldEvent::LifeCourseCheckDue {
            character: id,
            kind: LifeCourseEventKind::MortalityCheck,
            scheduled_date: due,
            evaluated_on: due,
        }));
    }

    #[test]
    fn life_course_check_cannot_be_scheduled_for_today_or_the_past() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_invalid_date");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_invalid_date",
            )))
            .unwrap();
        engine.drain_events();

        let result = engine.execute(SimulationCommand::ScheduleLifeCourseEvent {
            date: engine.date(),
            character: id,
            kind: LifeCourseEventKind::IllnessCheck,
        });
        assert_eq!(result, Err(SimulationError::LifeCourseEventMustBeInFuture));
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn killing_character_cancels_pending_life_course_checks() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_cancel_on_death");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_cancel_on_death",
            )))
            .unwrap();
        engine
            .execute(SimulationCommand::ScheduleLifeCourseEvent {
                date: GameDate::new(2026, 1, 2).unwrap(),
                character: id.clone(),
                kind: LifeCourseEventKind::MortalityCheck,
            })
            .unwrap();
        engine.drain_events();

        engine
            .execute(SimulationCommand::KillCharacter(id.clone()))
            .unwrap();
        for _ in 0..4 {
            engine.advance();
        }

        assert!(!engine.drain_events().iter().any(|event| matches!(
            event,
            WorldEvent::LifeCourseCheckDue { character, .. } if character == &id
        )));
    }

    #[test]
    fn cancelling_life_course_check_emits_event_only_when_present() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_cancel");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_cancel",
            )))
            .unwrap();
        engine
            .execute(SimulationCommand::ScheduleLifeCourseEvent {
                date: GameDate::new(2026, 1, 2).unwrap(),
                character: id.clone(),
                kind: LifeCourseEventKind::RecoveryCheck,
            })
            .unwrap();
        engine.drain_events();

        engine
            .execute(SimulationCommand::CancelLifeCourseEvent {
                character: id.clone(),
                kind: LifeCourseEventKind::RecoveryCheck,
            })
            .unwrap();
        engine
            .execute(SimulationCommand::CancelLifeCourseEvent {
                character: id,
                kind: LifeCourseEventKind::RecoveryCheck,
            })
            .unwrap();

        let events = engine.drain_events();
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, WorldEvent::LifeCourseEventCancelled { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn health_condition_commands_update_world_and_emit_events() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_condition_command");
        let condition_id = chronicles_ids::HealthConditionId::from("cond_command");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_condition_command",
            )))
            .unwrap();
        engine.drain_events();

        let condition = chronicles_core::HealthCondition {
            id: condition_id.clone(),
            kind: chronicles_core::HealthConditionKind::Illness,
            severity: 42,
            onset_date: engine.date(),
            resolved_date: None,
        };
        engine
            .execute(SimulationCommand::AddHealthCondition {
                character: character.clone(),
                condition: condition.clone(),
            })
            .unwrap();
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::HealthConditionAdded {
                    character: character.clone(),
                    condition,
                })
        );

        let date = engine.date();
        engine
            .execute(SimulationCommand::ResolveHealthCondition {
                character: character.clone(),
                condition_id: condition_id.clone(),
            })
            .unwrap();
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::HealthConditionResolved {
                    character,
                    condition_id,
                    date,
                })
        );
    }

    #[test]
    fn invalid_health_condition_command_does_not_emit_event() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_invalid_condition_command");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_invalid_condition_command",
            )))
            .unwrap();
        engine.drain_events();

        let condition = chronicles_core::HealthCondition {
            id: chronicles_ids::HealthConditionId::from("cond_invalid_command"),
            kind: chronicles_core::HealthConditionKind::Injury,
            severity: 0,
            onset_date: engine.date(),
            resolved_date: None,
        };
        assert!(
            engine
                .execute(SimulationCommand::AddHealthCondition {
                    character,
                    condition,
                })
                .is_err()
        );
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn health_condition_progression_command_emits_before_and_after_severity() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_condition_progress_command");
        let condition_id = chronicles_ids::HealthConditionId::from("cond_progress_command");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_condition_progress_command",
            )))
            .unwrap();
        engine
            .execute(SimulationCommand::AddHealthCondition {
                character: character.clone(),
                condition: chronicles_core::HealthCondition {
                    id: condition_id.clone(),
                    kind: chronicles_core::HealthConditionKind::Injury,
                    severity: 60,
                    onset_date: engine.date(),
                    resolved_date: None,
                },
            })
            .unwrap();
        engine.drain_events();

        let date = engine.date();
        engine
            .execute(SimulationCommand::UpdateHealthConditionSeverity {
                character: character.clone(),
                condition_id: condition_id.clone(),
                severity: 25,
            })
            .unwrap();

        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::HealthConditionSeverityChanged {
                    character,
                    condition_id,
                    previous_severity: 60,
                    severity: 25,
                    date,
                })
        );
    }

    #[test]
    fn invalid_health_condition_progression_does_not_emit_event() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_condition_progress_invalid_command");
        let condition_id = chronicles_ids::HealthConditionId::from("cond_progress_invalid_command");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_condition_progress_invalid_command",
            )))
            .unwrap();
        engine
            .execute(SimulationCommand::AddHealthCondition {
                character: character.clone(),
                condition: chronicles_core::HealthCondition {
                    id: condition_id.clone(),
                    kind: chronicles_core::HealthConditionKind::Illness,
                    severity: 40,
                    onset_date: engine.date(),
                    resolved_date: None,
                },
            })
            .unwrap();
        engine.drain_events();

        assert!(
            engine
                .execute(SimulationCommand::UpdateHealthConditionSeverity {
                    character,
                    condition_id,
                    severity: 0,
                })
                .is_err()
        );
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn same_seed_produces_same_random_values() {
        let mut first = create_engine();
        let mut second = create_engine();
        for _ in 0..100 {
            assert_eq!(first.rng().next_u64(), second.rng().next_u64());
        }
    }

    #[test]
    fn biological_need_command_updates_state_and_emits_before_after_event() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_needs_command");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_needs_command",
            )))
            .unwrap();
        engine.drain_events();
        engine
            .execute(SimulationCommand::SetBiologicalNeedLevel {
                character: character.clone(),
                kind: BiologicalNeedKind::Water,
                level: 42,
            })
            .unwrap();
        assert_eq!(
            engine.world().biological_needs(&character).unwrap().water,
            42
        );
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::BiologicalNeedLevelChanged {
                    character,
                    kind: BiologicalNeedKind::Water,
                    previous_level: 100,
                    level: 42,
                    date: GameDate::new(2026, 1, 1).unwrap(),
                })
        );
    }

    #[test]
    fn invalid_biological_need_command_emits_no_event() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_needs_invalid_command");
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_needs_invalid_command",
            )))
            .unwrap();
        engine.drain_events();
        assert!(
            engine
                .execute(SimulationCommand::SetBiologicalNeedLevel {
                    character,
                    kind: BiologicalNeedKind::Sleep,
                    level: 101,
                })
                .is_err()
        );
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn village_commands_update_world_and_emit_events() {
        let mut engine = create_engine();
        let village_id = VillageId::from("vil_0007");
        engine
            .execute(SimulationCommand::AddVillage(sample_village("vil_0007")))
            .unwrap();
        assert!(engine.world().village(&village_id).is_ok());
        assert!(engine.drain_events().contains(&WorldEvent::VillageAdded {
            village: village_id.clone(),
        }));

        engine
            .execute(SimulationCommand::SetVillagePopulation {
                village: village_id.clone(),
                people: 14,
            })
            .unwrap();
        assert_eq!(engine.world().village(&village_id).unwrap().people, 14);
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::VillagePopulationChanged {
                    village: village_id,
                    previous_people: 9,
                    people: 14,
                })
        );
    }

    #[test]
    fn failed_village_command_does_not_emit_an_event() {
        let mut engine = create_engine();
        let village = sample_village("vil_duplicate");
        engine
            .execute(SimulationCommand::AddVillage(village.clone()))
            .unwrap();
        engine.drain_events();

        assert!(
            engine
                .execute(SimulationCommand::AddVillage(village))
                .is_err()
        );
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn character_village_assignment_emits_previous_and_new_location() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_migrant");
        let first = VillageId::from("vil_first");
        let second = VillageId::from("vil_second");
        engine
            .execute(SimulationCommand::AddVillage(sample_village("vil_first")))
            .unwrap();
        engine
            .execute(SimulationCommand::AddVillage(sample_village("vil_second")))
            .unwrap();
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_migrant",
            )))
            .unwrap();
        engine.drain_events();

        engine
            .execute(SimulationCommand::MoveCharacterToVillage {
                character: character.clone(),
                village: first.clone(),
            })
            .unwrap();
        engine.drain_events();
        engine
            .execute(SimulationCommand::MoveCharacterToVillage {
                character: character.clone(),
                village: second.clone(),
            })
            .unwrap();

        assert_eq!(
            engine.world().characters[&character].home_village,
            Some(second.clone())
        );
        assert!(
            engine
                .drain_events()
                .contains(&WorldEvent::CharacterMovedToVillage {
                    character,
                    previous_village: Some(first),
                    village: second,
                })
        );
    }

    #[test]
    fn moving_character_to_unknown_village_is_rejected_without_event() {
        let mut engine = create_engine();
        engine
            .execute(SimulationCommand::AddCharacter(sample_character(
                "chr_migrant",
            )))
            .unwrap();
        engine.drain_events();

        assert!(
            engine
                .execute(SimulationCommand::MoveCharacterToVillage {
                    character: CharacterId::from("chr_migrant"),
                    village: VillageId::from("vil_missing"),
                })
                .is_err()
        );
        assert!(engine.drain_events().is_empty());
    }
    #[test]
    fn parentage_command_updates_world_and_emits_event() {
        let mut engine = create_engine();
        let parent = CharacterId::from("chr_parent");
        let child = CharacterId::from("chr_child");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_parent"))).unwrap();
        let mut child_record = sample_character("chr_child");
        child_record.birth_date = GameDate::new(2026, 1, 1).unwrap();
        engine.execute(SimulationCommand::BirthCharacter(child_record)).unwrap();
        let _ = engine.drain_events();
        engine.execute(SimulationCommand::RecordParentage {
            parent: parent.clone(), child: child.clone(), kind: KinshipKind::Biological,
        }).unwrap();
        assert_eq!(engine.world().parents_of(&child).unwrap()[0].parent, parent);
        assert_eq!(engine.drain_events(), vec![WorldEvent::ParentageRecorded {
            parent: CharacterId::from("chr_parent"), child: CharacterId::from("chr_child"),
            kind: KinshipKind::Biological,
        }]);
    }

    #[test]
    fn invalid_parentage_command_does_not_emit_an_event() {
        let mut engine = create_engine();
        assert!(engine.execute(SimulationCommand::RecordParentage {
            parent: CharacterId::from("chr_missing_parent"),
            child: CharacterId::from("chr_missing_child"),
            kind: KinshipKind::Biological,
        }).is_err());
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn social_relationship_command_records_only_the_requested_direction() {
        let mut engine = create_engine();
        let observer = CharacterId::from("chr_observer");
        let target = CharacterId::from("chr_target");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_observer"))).unwrap();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_target"))).unwrap();
        let _ = engine.drain_events();
        let relationship = sample_relationship();
        engine.execute(SimulationCommand::SetSocialRelationship {
            observer: observer.clone(), target: target.clone(), relationship: relationship.clone(),
        }).unwrap();
        assert_eq!(engine.world().social_relationship(&observer, &target).unwrap(), Some(&relationship));
        assert_eq!(engine.world().social_relationship(&target, &observer).unwrap(), None);
        assert_eq!(engine.drain_events(), vec![WorldEvent::SocialRelationshipChanged {
            observer, target, previous: None, relationship,
        }]);
    }

    #[test]
    fn invalid_social_relationship_command_does_not_emit_an_event() {
        let mut engine = create_engine();
        let character = CharacterId::from("chr_self");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_self"))).unwrap();
        let _ = engine.drain_events();
        assert!(engine.execute(SimulationCommand::SetSocialRelationship {
            observer: character.clone(), target: character, relationship: sample_relationship(),
        }).is_err());
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn world_event_command_persists_one_shared_fact_and_emits_reference() {
        let mut engine = create_engine();
        let participant = CharacterId::from("chr_event");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_event"))).unwrap();
        engine.drain_events();

        let event = WorldFactEvent {
            id: EventId::from("evt_social_001"),
            kind: WorldFactKind::SocialRelationshipChanged,
            participants: vec![participant.clone()],
            location: None,
            occurred_on: engine.date(),
            severity: Some(20),
        };
        engine.execute(SimulationCommand::RecordWorldEvent(event.clone())).unwrap();

        assert_eq!(engine.world().world_event(&event.id), Some(&event));
        assert_eq!(engine.drain_events(), vec![WorldEvent::WorldFactRecorded {
            event_id: EventId::from("evt_social_001"),
        }]);
    }

    #[test]
    fn invalid_world_event_command_is_rejected_without_emitting_event() {
        let mut engine = create_engine();
        let event = WorldFactEvent {
            id: EventId::from("evt_invalid"),
            kind: WorldFactKind::CharacterDied,
            participants: vec![CharacterId::from("chr_missing")],
            location: None,
            occurred_on: engine.date(),
            severity: None,
        };
        assert!(engine.execute(SimulationCommand::RecordWorldEvent(event)).is_err());
        assert!(engine.drain_events().is_empty());
        assert!(engine.world().world_events.is_empty());
    }

    #[test]
    fn event_memory_command_records_observer_specific_reference() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_observer"))).unwrap();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_subject"))).unwrap();
        engine.drain_events();

        let event = WorldFactEvent {
            id: EventId::from("evt_memory"),
            kind: WorldFactKind::CharacterBorn,
            participants: vec![CharacterId::from("chr_subject")],
            location: None,
            occurred_on: engine.date(),
            severity: None,
        };
        engine.execute(SimulationCommand::RecordWorldEvent(event)).unwrap();
        engine.drain_events();

        let memory = EventMemory {
            source: EventKnowledgeSource::Witnessed,
            valence: Some(25),
            interpretation: Some("Observed directly".to_owned()),
        };
        engine.execute(SimulationCommand::RecordEventMemory {
            observer: CharacterId::from("chr_observer"),
            event_id: EventId::from("evt_memory"),
            memory: memory.clone(),
        }).unwrap();

        assert_eq!(
            engine.world().event_memories_of(&CharacterId::from("chr_observer")).unwrap(),
            vec![(EventId::from("evt_memory"), memory.clone())]
        );
        assert_eq!(
            engine.drain_events(),
            vec![WorldEvent::EventMemoryRecorded {
                observer: CharacterId::from("chr_observer"),
                event_id: EventId::from("evt_memory"),
                previous: None,
                memory,
            }]
        );
    }

    #[test]
    fn invalid_event_memory_command_emits_no_notification() {
        let mut engine = create_engine();
        let memory = EventMemory {
            source: EventKnowledgeSource::Inferred,
            valence: None,
            interpretation: None,
        };
        assert!(engine.execute(SimulationCommand::RecordEventMemory {
            observer: CharacterId::from("chr_missing"),
            event_id: EventId::from("evt_missing"),
            memory,
        }).is_err());
        assert!(engine.drain_events().is_empty());
    }


    #[test]
    fn memory_consolidation_command_records_and_notifies_once() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_memory_observer"))).unwrap();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_memory_subject"))).unwrap();
        engine.drain_events();

        let event = WorldFactEvent {
            id: EventId::from("evt_consolidation"),
            kind: WorldFactKind::CharacterBorn,
            participants: vec![CharacterId::from("chr_memory_subject")],
            location: None,
            occurred_on: engine.date(),
            severity: None,
        };
        engine.execute(SimulationCommand::RecordWorldEvent(event)).unwrap();
        engine.drain_events();
        engine.execute(SimulationCommand::RecordEventMemory {
            observer: CharacterId::from("chr_memory_observer"),
            event_id: EventId::from("evt_consolidation"),
            memory: EventMemory {
                source: EventKnowledgeSource::Witnessed,
                valence: Some(15),
                interpretation: Some("Remembered directly".to_owned()),
            },
        }).unwrap();
        engine.drain_events();

        let consolidation = MemoryConsolidation {
            id: chronicles_ids::MemoryConsolidationId::from("memc_engine"),
            observer: CharacterId::from("chr_memory_observer"),
            sources: vec![MemoryConsolidationSource::Event(EventId::from("evt_consolidation"))],
            summary: "A concise observer-authored recollection.".to_owned(),
            created_on: engine.date(),
        };
        engine.execute(SimulationCommand::RecordMemoryConsolidation(consolidation.clone())).unwrap();
        assert_eq!(engine.world().memory_consolidation(
            &CharacterId::from("chr_memory_observer"),
            &consolidation.id,
        ).unwrap(), Some(&consolidation));
        assert_eq!(engine.drain_events(), vec![WorldEvent::MemoryConsolidationRecorded {
            observer: CharacterId::from("chr_memory_observer"),
            consolidation_id: consolidation.id.clone(),
            source_count: 1,
        }]);

        engine.execute(SimulationCommand::RecordMemoryConsolidation(consolidation)).unwrap();
        assert!(engine.drain_events().is_empty());
        assert_eq!(engine.world().event_memories_of(&CharacterId::from("chr_memory_observer")).unwrap().len(), 1);
    }

    #[test]
    fn invalid_memory_consolidation_command_does_not_emit_event() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_memory_observer"))).unwrap();
        engine.drain_events();

        let consolidation = MemoryConsolidation {
            id: chronicles_ids::MemoryConsolidationId::from("memc_invalid"),
            observer: CharacterId::from("chr_memory_observer"),
            sources: vec![MemoryConsolidationSource::Event(EventId::from("evt_unknown"))],
            summary: "This source is not in the observer memory.".to_owned(),
            created_on: engine.date(),
        };
        assert!(engine.execute(SimulationCommand::RecordMemoryConsolidation(consolidation)).is_err());
        assert!(engine.drain_events().is_empty());
        assert!(engine.world().memory_consolidations_of(&CharacterId::from("chr_memory_observer")).unwrap().is_empty());
    }



    #[test]
    fn belief_commands_record_once_and_explicitly_close_threads() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_belief_observer"))).unwrap();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_belief_subject"))).unwrap();
        engine.drain_events();

        let event = WorldFactEvent {
            id: EventId::from("evt_belief_source"),
            kind: WorldFactKind::CharacterBorn,
            participants: vec![CharacterId::from("chr_belief_subject")],
            location: None,
            occurred_on: engine.date(),
            severity: None,
        };
        engine.execute(SimulationCommand::RecordWorldEvent(event)).unwrap();
        engine.drain_events();

        let belief = Belief {
            id: BeliefId::from("bel_engine"),
            observer: CharacterId::from("chr_belief_observer"),
            proposition: Proposition {
                kind: PropositionKind::State,
                subject: BeliefEntity::Character(CharacterId::from("chr_belief_subject")),
                predicate: "is_known_to".to_owned(),
                object: Some(BeliefValue::Text("the observer".to_owned())),
                polarity: true,
                magnitude: None,
                time: Some(engine.date()),
                causes: vec![],
            },
            confidence: 0.6,
            provenance: BeliefProvenance::Witnessed,
            learned_at: engine.date(),
            source_event: Some(EventId::from("evt_belief_source")),
            thread: BeliefThreadStatus::Open,
        };
        engine.execute(SimulationCommand::RecordBelief(belief.clone())).unwrap();
        assert_eq!(engine.drain_events(), vec![WorldEvent::BeliefRecorded {
            observer: belief.observer.clone(),
            belief_id: belief.id.clone(),
        }]);

        engine.execute(SimulationCommand::RecordBelief(belief.clone())).unwrap();
        assert!(engine.drain_events().is_empty());

        engine.execute(SimulationCommand::SetBeliefThreadStatus {
            observer: belief.observer.clone(),
            belief_id: belief.id.clone(),
            status: BeliefThreadStatus::Closed,
        }).unwrap();
        assert_eq!(engine.drain_events(), vec![WorldEvent::BeliefThreadStatusChanged {
            observer: belief.observer.clone(),
            belief_id: belief.id.clone(),
            previous: BeliefThreadStatus::Open,
            status: BeliefThreadStatus::Closed,
        }]);
        assert_eq!(engine.world().belief(&belief.observer, &belief.id).unwrap().unwrap().thread,
            BeliefThreadStatus::Closed);
    }

    #[test]
    fn observation_command_records_and_notifies_once() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_observer"))).unwrap();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_subject"))).unwrap();
        engine.drain_events();

        let observation = chronicles_core::Observation {
            id: chronicles_ids::ObservationId::from("obs_engine"),
            observer: CharacterId::from("chr_observer"),
            subject: Some(chronicles_core::BeliefEntity::Character(CharacterId::from("chr_subject"))),
            description: "A person entered the settlement.".to_owned(),
            channel: chronicles_core::ObservationChannel::Visual,
            source: chronicles_core::ObservationSource::Direct,
            observed_at: engine.date(),
        };
        engine.execute(SimulationCommand::RecordObservation(observation.clone())).unwrap();
        assert_eq!(engine.world().observation(&observation.observer, &observation.id).unwrap(), Some(&observation));
        assert_eq!(engine.drain_events(), vec![WorldEvent::ObservationRecorded {
            observer: observation.observer.clone(),
            observation_id: observation.id.clone(),
        }]);

        engine.execute(SimulationCommand::RecordObservation(observation)).unwrap();
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn invalid_observation_command_emits_no_notification() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_observer"))).unwrap();
        engine.drain_events();
        let observation = chronicles_core::Observation {
            id: chronicles_ids::ObservationId::from("obs_invalid"),
            observer: CharacterId::from("chr_observer"),
            subject: None,
            description: "  ".to_owned(),
            channel: chronicles_core::ObservationChannel::Auditory,
            source: chronicles_core::ObservationSource::Direct,
            observed_at: engine.date(),
        };
        assert!(engine.execute(SimulationCommand::RecordObservation(observation)).is_err());
        assert!(engine.drain_events().is_empty());
        assert!(engine.world().observations_of(&CharacterId::from("chr_observer")).unwrap().is_empty());
    }

    #[test]
    fn invalid_belief_command_emits_no_notification() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_belief_observer"))).unwrap();
        engine.drain_events();

        let mut belief = Belief {
            id: BeliefId::from("bel_invalid_engine"),
            observer: CharacterId::from("chr_belief_observer"),
            proposition: Proposition {
                kind: PropositionKind::State,
                subject: BeliefEntity::Character(CharacterId::from("chr_belief_observer")),
                predicate: "believes".to_owned(),
                object: None,
                polarity: true,
                magnitude: None,
                time: None,
                causes: vec![],
            },
            confidence: 1.5,
            provenance: BeliefProvenance::Inferred,
            learned_at: engine.date(),
            source_event: None,
            thread: BeliefThreadStatus::Open,
        };
        assert!(engine.execute(SimulationCommand::RecordBelief(belief.clone())).is_err());
        assert!(engine.drain_events().is_empty());
        belief.confidence = 0.5;
        engine.execute(SimulationCommand::RecordBelief(belief.clone())).unwrap();
        assert_eq!(engine.world().beliefs_of(&belief.observer).unwrap().len(), 1);
    }

    #[test]
    fn evidence_command_only_notifies_on_insert() {
        use chronicles_core::{EvidenceLink, EvidenceTarget, Observation, ObservationChannel, ObservationSource};
        use chronicles_ids::ObservationId;

        let mut engine = create_engine();
        let observer = CharacterId::from("chr_belief_observer");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_belief_observer"))).unwrap();
        let link = EvidenceLink {
            observation_id: ObservationId::from("obs_engine"),
            target: EvidenceTarget::Belief(BeliefId::from("bel_engine")),
        };
        let command = SimulationCommand::LinkEvidence {
            observer: observer.clone(),
            link: link.clone(),
        };
        engine.drain_events();
        assert!(engine.execute(command.clone()).is_err());
        assert!(engine.drain_events().is_empty());

        engine.execute(SimulationCommand::RecordObservation(Observation {
            id: link.observation_id.clone(),
            observer: observer.clone(),
            subject: None,
            description: "A voice nearby.".to_owned(),
            channel: ObservationChannel::Auditory,
            source: ObservationSource::Direct,
            observed_at: engine.date(),
        })).unwrap();
        engine.drain_events();
        assert!(engine.execute(command.clone()).is_err());
        assert!(engine.drain_events().is_empty());

        engine.execute(SimulationCommand::RecordBelief(Belief {
            id: BeliefId::from("bel_engine"),
            observer: observer.clone(),
            proposition: Proposition {
                kind: PropositionKind::State,
                subject: BeliefEntity::Character(observer.clone()),
                predicate: "has_company".to_owned(),
                object: None,
                polarity: true,
                magnitude: None,
                time: None,
                causes: vec![],
            },
            confidence: 0.5,
            provenance: BeliefProvenance::Inferred,
            learned_at: engine.date(),
            source_event: None,
            thread: BeliefThreadStatus::Open,
        })).unwrap();
        engine.drain_events();
        engine.execute(command.clone()).unwrap();
        engine.execute(command).unwrap();
        assert_eq!(engine.world().evidence_for(&observer, &link.target).unwrap().len(), 1);
        assert_eq!(engine.drain_events(), vec![WorldEvent::EvidenceLinked { observer, link }]);
    }

    #[test]
    fn simulation_emits_one_notification_per_accepted_review() {
        use chronicles_core::{BeliefRevision, Observation, ObservationChannel, ObservationSource, RevisionKind};
        use chronicles_ids::ObservationId;

        let mut engine = create_engine();
        let observer = CharacterId::from("chr_review");
        let belief_id = BeliefId::from("bel_review");
        let observation_id = ObservationId::from("obs_review");
        let today = engine.date();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_review"))).unwrap();
        engine.execute(SimulationCommand::RecordBelief(Belief {
            id: belief_id.clone(),
            observer: observer.clone(),
            proposition: Proposition {
                kind: PropositionKind::State,
                subject: BeliefEntity::Character(observer.clone()),
                predicate: "is_alone".to_owned(),
                object: None,
                polarity: true,
                magnitude: None,
                time: None,
                causes: vec![],
            },
            confidence: 0.6,
            provenance: BeliefProvenance::Inferred,
            learned_at: today,
            source_event: None,
            thread: BeliefThreadStatus::Open,
        })).unwrap();
        engine.drain_events();
        let command = |confidence| SimulationCommand::ReviseBelief {
            observer: observer.clone(),
            belief_id: belief_id.clone(),
            revision: BeliefRevision {
                observation_id: observation_id.clone(),
                expected_version: 0,
                reviewed_at: today,
                kind: RevisionKind::Reverse,
                confidence,
            },
        };
        assert!(engine.execute(command(0.9)).is_err());
        assert!(engine.drain_events().is_empty());
        engine.execute(SimulationCommand::RecordObservation(Observation {
            id: observation_id.clone(),
            observer: observer.clone(),
            subject: None,
            description: "Footsteps behind the door.".to_owned(),
            channel: ObservationChannel::Auditory,
            source: ObservationSource::Direct,
            observed_at: today,
        })).unwrap();
        assert!(engine.world().belief_position(&observer, &belief_id).unwrap().polarity);
        engine.drain_events();
        engine.execute(command(0.9)).unwrap();
        engine.execute(command(0.9)).unwrap();
        assert!(engine.execute(command(0.8)).is_err());
        assert!(!engine.world().belief_position(&observer, &belief_id).unwrap().polarity);
        assert_eq!(engine.drain_events(), vec![WorldEvent::BeliefRevised {
            observer,
            belief_id,
            observation_id,
            version: 1,
            kind: RevisionKind::Reverse,
        }]);
    }

    #[test]
    fn on_site_visit_waits_for_an_active_tick_and_notifies_once() {
        use chronicles_core::{BiologicalNeedKind, GroundPoint, NeedSite};
        let mut engine = create_engine();
        let character = CharacterId::from("chr_visitor");
        let position = GroundPoint { x: 0, z: 0 };
        let site = NeedSite { kind: BiologicalNeedKind::Water, position, target_level: 80 };
        engine.execute(SimulationCommand::ResourceOrder(chronicles_core::ResourceOrder {
            sequence: 1,
            action: chronicles_core::ResourceAction::Restock {
                kind: chronicles_core::ResourceKind::Water,
                position,
                quantity: 1,
            },
        })).unwrap();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_visitor"))).unwrap();
        engine.execute(SimulationCommand::PlaceCharacter { character: character.clone(), position }).unwrap();
        engine.execute(SimulationCommand::SetBiologicalNeedLevel {
            character: character.clone(), kind: site.kind, level: 15,
        }).unwrap();
        engine.drain_events();
        let seek = SimulationCommand::SeekNeeds {
            character: character.clone(), known_sites: vec![site], units_per_tick: 1,
        };
        engine.execute(seek.clone()).unwrap();
        engine.execute(seek.clone()).unwrap();
        assert_eq!(engine.drain_events(), vec![WorldEvent::NeedVisitStarted { character: character.clone(), site }]);
        engine.execute(SimulationCommand::Pause).unwrap();
        assert!(!engine.advance());
        assert_eq!(engine.world().biological_needs(&character).unwrap().water, 15);
        engine.execute(SimulationCommand::Resume).unwrap();
        engine.drain_events();
        engine.advance();
        let events = engine.drain_events();
        assert_eq!(events.len(), 3);
        assert!(matches!(events[0], WorldEvent::TickAdvanced { .. }));
        assert!(matches!(events[1], WorldEvent::BiologicalNeedLevelChanged { previous_level: 15, level: 80, .. }));
        assert!(matches!(events[2], WorldEvent::NeedVisitCompleted(_)));
        assert_eq!(engine.world().biological_needs(&character).unwrap().water, 80);
        engine.execute(seek).unwrap();
        assert!(engine.drain_events().is_empty());
        assert!(engine.world().spatial_state(&character).unwrap().need_visit().is_none());
    }

    #[test]
    fn resource_orders_emit_only_committed_changes() {
        use chronicles_core::{BiologicalNeedKind, GroundPoint, ResourceAction, ResourceKind, ResourceOrder};
        let mut engine = create_engine();
        let character = CharacterId::from("chr_bag");
        let position = GroundPoint { x: 3, z: 9 };
        let kind = ResourceKind::Water;
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_bag"))).unwrap();
        engine.execute(SimulationCommand::PlaceCharacter { character: character.clone(), position }).unwrap();
        engine.execute(SimulationCommand::SetBiologicalNeedLevel {
            character: character.clone(), kind: BiologicalNeedKind::Water, level: 10,
        }).unwrap();
        engine.drain_events();
        let command = |sequence, action| SimulationCommand::ResourceOrder(ResourceOrder { sequence, action });
        let restock = command(1, ResourceAction::Restock { position, kind, quantity: 1 });
        engine.execute(restock.clone()).unwrap();
        engine.execute(restock).unwrap();
        assert!(matches!(engine.drain_events().as_slice(), [WorldEvent::ResourceOrderApplied(_)]));
        let collect = |quantity| command(2, ResourceAction::Collect {
            character: character.clone(), position, kind, quantity,
        });
        assert!(engine.execute(collect(2)).is_err());
        assert!(engine.drain_events().is_empty());
        engine.execute(collect(1)).unwrap();
        assert!(matches!(engine.drain_events().as_slice(), [WorldEvent::ResourceOrderApplied(_)]));
        let consume = command(3, ResourceAction::Consume {
            character: character.clone(), kind, target_level: 95,
        });
        engine.execute(consume.clone()).unwrap();
        engine.execute(consume).unwrap();
        assert!(matches!(engine.drain_events().as_slice(), [
            WorldEvent::BiologicalNeedLevelChanged {
                kind: BiologicalNeedKind::Water, previous_level: 10, level: 95, ..
            },
            WorldEvent::ResourceOrderApplied(_),
        ]));
        assert_eq!(engine.world().resources.stock(position).water, 0);
        assert_eq!(engine.world().resources.carried(&character).water, 0);
    }

    fn activity_policy() -> crate::metabolism::NeedPolicy {
        use crate::metabolism::{NeedCost, NeedPolicy};
        NeedPolicy {
            elapsed: NeedCost { food: 2, water: 1, sleep: 3 },
            walking_extra: NeedCost { food: 0, water: 4, sleep: 0 },
        }
    }

    #[test]
    fn only_real_steps_cost_extra_and_the_last_step_counts() {
        use chronicles_core::{GroundPoint, WalkingRoute, BiologicalNeeds};
        let mut engine = create_engine();
        let walker = CharacterId::from("walker");
        let idle = CharacterId::from("idle");
        for name in ["walker", "idle"] {
            engine.execute(SimulationCommand::AddCharacter(sample_character(name))).unwrap();
        }
        engine.execute(SimulationCommand::PlaceCharacter {
            character: walker.clone(), position: GroundPoint { x: 0, z: 0 },
        }).unwrap();
        engine.execute(SimulationCommand::SetWalkingRoute {
            character: walker.clone(), route: Some(WalkingRoute {
                waypoints: vec![GroundPoint { x: 1, z: 0 }], units_per_tick: 1, repeat: false,
            }),
        }).unwrap();
        engine.drain_events();
        assert!(engine.advance_with_needs(activity_policy()));
        assert_eq!(engine.world().biological_needs(&walker).unwrap(),
            &BiologicalNeeds { food: 98, water: 95, sleep: 97 });
        assert_eq!(engine.world().biological_needs(&idle).unwrap().water, 99);
        let changes: Vec<_> = engine.drain_events().into_iter().filter_map(|event| {
            if let WorldEvent::BiologicalNeedLevelChanged { character, kind, .. } = event {
                Some((character, kind))
            } else { None }
        }).collect();
        assert_eq!(changes.len(), 6);
        assert_eq!(changes[0], (idle, BiologicalNeedKind::Food));
        assert_eq!(changes[4], (walker.clone(), BiologicalNeedKind::Water));
        engine.advance_with_needs(activity_policy());
        assert_eq!(engine.world().biological_needs(&walker).unwrap().water, 94);
    }

    #[test]
    fn legacy_ticks_pause_and_death_do_not_charge_needs() {
        let mut engine = create_engine();
        let id = CharacterId::from("paused");
        engine.execute(SimulationCommand::AddCharacter(sample_character("paused"))).unwrap();
        engine.advance();
        engine.execute(SimulationCommand::Pause).unwrap();
        engine.drain_events();
        assert!(!engine.advance_with_needs(activity_policy()));
        assert!(engine.drain_events().is_empty());
        assert_eq!(engine.tick(), 1);
        engine.execute(SimulationCommand::Resume).unwrap();
        engine.execute(SimulationCommand::KillCharacter(id.clone())).unwrap();
        engine.drain_events();
        engine.advance_with_needs(activity_policy());
        assert_eq!(engine.world().biological_needs(&id).unwrap(), &chronicles_core::BiologicalNeeds::default());
        assert!(!engine.drain_events().iter().any(|e| matches!(e, WorldEvent::BiologicalNeedLevelChanged { .. })));
    }

    #[test]
    fn zero_floor_suppresses_duplicate_notifications_and_does_not_damage_health() {
        use crate::metabolism::{NeedPolicy, NeedCost};
        let mut engine = create_engine();
        let id = CharacterId::from("hungry");
        engine.execute(SimulationCommand::AddCharacter(sample_character("hungry"))).unwrap();
        engine.drain_events();
        let policy = NeedPolicy {
            elapsed: NeedCost { food: 255, ..Default::default() },
            ..Default::default()
        };
        for _ in 0..8 { engine.advance_with_needs(policy); }
        let levels = engine.world().biological_needs(&id).unwrap();
        assert_eq!((levels.food, levels.water, levels.sleep), (0, 100, 100));
        assert_eq!(engine.world().character_life(&id).unwrap().health, 100);
        assert_eq!(engine.drain_events().iter().filter(|e| matches!(e,
            WorldEvent::BiologicalNeedLevelChanged { previous_level: 100, level: 0, .. }
        )).count(), 1);
    }

    #[test]
    fn arrival_restores_after_costs_and_emits_both_changes_on_the_new_date() {
        use chronicles_core::{GroundPoint, NeedSite};
        let mut engine = create_engine();
        let id = CharacterId::from("sleepy");
        let position = GroundPoint { x: 1, z: 0 };
        engine.execute(SimulationCommand::AddCharacter(sample_character("sleepy"))).unwrap();
        engine.execute(SimulationCommand::PlaceCharacter { character: id.clone(), position }).unwrap();
        for _ in 0..3 { engine.advance(); }
        let kind = BiologicalNeedKind::Sleep;
        engine.execute(SimulationCommand::SetBiologicalNeedLevel {
            character: id.clone(), kind, level: 30,
        }).unwrap();
        engine.execute(SimulationCommand::SeekNeeds {
            character: id.clone(), known_sites: vec![NeedSite { position, kind, target_level: 100 }],
            units_per_tick: 1,
        }).unwrap();
        engine.drain_events();
        engine.advance_with_needs(activity_policy());
        let tomorrow = GameDate::new(2026, 1, 2).unwrap();
        let transitions: Vec<_> = engine.drain_events().into_iter().filter_map(|event| match event {
            WorldEvent::BiologicalNeedLevelChanged {
                kind: BiologicalNeedKind::Sleep, previous_level, level, date, ..
            } => Some((previous_level, level, date)),
            _ => None,
        }).collect();
        assert_eq!(transitions, [(30, 27, tomorrow), (27, 100, tomorrow)]);
        assert_eq!(engine.world().biological_needs(&id).unwrap().sleep, 100);
    }

    #[test]
    fn checkpoint_preserves_rng_pause_and_due_checks_without_replaying_events() {
        let mut engine = create_engine();
        let id = CharacterId::from("saved");
        engine.execute(SimulationCommand::AddCharacter(sample_character("saved"))).unwrap();
        engine.execute(SimulationCommand::ScheduleLifeCourseEvent {
            character: id, date: GameDate::new(2026, 1, 2).unwrap(),
            kind: LifeCourseEventKind::IllnessCheck,
        }).unwrap();
        engine.rng().next_u64();
        for _ in 0..3 { engine.advance(); }
        engine.execute(SimulationCommand::Pause).unwrap();
        let bytes = serde_json::to_vec(&engine).unwrap();
        let mut restored: SimulationEngine = serde_json::from_slice(&bytes).unwrap();
        assert!(restored.drain_events().is_empty());
        assert!(!restored.advance());
        assert_eq!(engine.rng().next_u64(), restored.rng().next_u64());
        engine.drain_events();
        for session in [&mut engine, &mut restored] {
            session.execute(SimulationCommand::Resume).unwrap();
            session.advance();
        }
        let events = restored.drain_events();
        assert_eq!(engine.drain_events(), events);
        assert_eq!(events.iter().filter(|e| matches!(e, WorldEvent::LifeCourseCheckDue { .. })).count(), 1);
        assert_eq!(serde_json::to_vec(&engine).unwrap(), serde_json::to_vec(&restored).unwrap());
    }

    #[test]
    fn checkpoint_rejects_bad_calendar_clock_and_incomplete_character() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("saved"))).unwrap();
        let value = serde_json::to_value(&engine).unwrap();
        for pointer in ["/clock/ticks_per_day", "/world/date/month"] {
            let mut bad = value.clone();
            *bad.pointer_mut(pointer).unwrap() = serde_json::json!(0);
            assert!(serde_json::from_value::<SimulationEngine>(bad).is_err());
        }
        let mut bad = value;
        bad["world"]["biological_needs"] = serde_json::json!({});
        assert!(serde_json::from_value::<SimulationEngine>(bad).is_err());
    }
}
