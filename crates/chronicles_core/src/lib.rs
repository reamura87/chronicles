use std::collections::BTreeMap;

use chronicles_ids::{BeliefId, CharacterId, EventId, HealthConditionId, MemoryConsolidationId, ObservationId, VillageId};

mod belief;
mod event_memory;
mod evidence;
pub use evidence::{EvidenceLink, EvidenceTarget};
mod kinship;
mod memory_consolidation;
mod movement;
pub use movement::{
    GroundPoint, Lanes, NeedSite, NeedVisit, SpatialState, Tread, VisitOutcome, VisitPhase,
    WalkArea, WalkRect, WalkingRoute, WalkingStep, choose_need_site,
};
mod needs;
mod observation;
mod relationship;
mod resources;
pub mod farm;
pub mod harvest;
pub use resources::{
    FoodPurchase, FoodStall, Inventory, ProvisionPlan, ResourceAction, ResourceError, ResourceKind, ResourceLedger, ResourceOrder,
    ResourceReceipt, SiteUse, TRADE_REACH,
};
mod revision;
pub use revision::{BeliefPosition, BeliefRevision, RevisionKind, RevisionRecord};
mod settlement;
mod world_event;
use chronicles_time::GameDate;
pub use belief::{Belief, BeliefEntity, BeliefProvenance, BeliefThreadStatus, BeliefValue, Proposition, PropositionKind};
pub use event_memory::{EventKnowledgeSource, EventMemory};
pub use kinship::{KinshipKind, Parentage};
pub use memory_consolidation::{MemoryConsolidation, MemoryConsolidationSource, MemoryConsolidationStats};
pub use needs::{BiologicalNeedKind, BiologicalNeeds};
pub use observation::{Observation, ObservationChannel, ObservationSource};
pub use relationship::{Impression, SocialRelationship, TrustBeta};
use serde::{Deserialize, Serialize};
pub use settlement::{Village, VillageStatus, VillageTier};
pub use world_event::{WorldFactEvent, WorldFactKind};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: CharacterId,
    pub name: String,
    pub birth_date: GameDate,
    pub home_village: Option<VillageId>,
}

impl Character {
    /// Returns the character's completed age in years on the supplied date.
    /// Returns None when the character has not been born yet.
    pub fn age_at(&self, date: GameDate) -> Option<u64> {
        if date < self.birth_date {
            return None;
        }

        let mut years = i128::from(date.year) - i128::from(self.birth_date.year);
        if (date.month, date.day) < (self.birth_date.month, self.birth_date.day) {
            years -= 1;
        }

        u64::try_from(years).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterLife {
    /// Current health, from 1 (critical) to 100 (perfect).
    pub health: u8,
    /// None while alive; set to the world's current date when the character dies.
    pub death_date: Option<GameDate>,
}

impl Default for CharacterLife {
    fn default() -> Self {
        Self {
            health: 100,
            death_date: None,
        }
    }
}

impl CharacterLife {
    pub fn is_alive(&self) -> bool {
        self.death_date.is_none()
    }
}

/// Broad physical-condition categories. Mental-health dynamics are modelled separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HealthConditionKind {
    Illness,
    Injury,
    Chronic,
}

/// A persistent physical condition. Severity is descriptive (1–100), not a damage rate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthCondition {
    pub id: HealthConditionId,
    pub kind: HealthConditionKind,
    pub severity: u8,
    pub onset_date: GameDate,
    pub resolved_date: Option<GameDate>,
}

impl HealthCondition {
    pub fn is_active(&self) -> bool {
        self.resolved_date.is_none()
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct WorldState {
    #[serde(default)]
    pub resources: ResourceLedger,
    #[serde(default)]
    pub harvest: harvest::HarvestLedger,
    /// What people have planted.
    #[serde(default, skip_serializing_if = "farm::FarmLedger::is_empty")]
    pub farm: farm::FarmLedger,
    #[serde(default)]
    pub spatial: BTreeMap<CharacterId, SpatialState>,
    pub date: Option<GameDate>,
    /// Persistent settlements keyed by their world-stable IDs.
    #[serde(default)]
    pub villages: BTreeMap<VillageId, Village>,
    /// Directed persistent parent-to-child links. Missing in older saves.
    #[serde(default)]
    pub parentage: BTreeMap<CharacterId, BTreeMap<CharacterId, KinshipKind>>,
    /// Sparse directed observer-to-target social state; absent pairs are unknown/unrecorded.
    #[serde(default)]
    pub social_relationships: BTreeMap<CharacterId, BTreeMap<CharacterId, SocialRelationship>>,
    /// Deduplicated shared world facts; observer-specific memories store event IDs only.
    #[serde(default)]
    pub world_events: BTreeMap<EventId, WorldFactEvent>,
    /// Observer-specific memory references to shared events; missing in older saves.
    #[serde(default)]
    pub event_memories: BTreeMap<CharacterId, BTreeMap<EventId, EventMemory>>,
    /// Explicit observer-authored memory groupings; source memories remain intact.
    #[serde(default)]
    pub memory_consolidations: BTreeMap<CharacterId, BTreeMap<MemoryConsolidationId, MemoryConsolidation>>,
    /// Observer-specific claims; these are not authoritative world facts.
    #[serde(default)]
    pub beliefs: BTreeMap<CharacterId, BTreeMap<BeliefId, Belief>>,
    /// Observer-specific perception records; these are not interpreted automatically.
    #[serde(default)]
    pub observations: BTreeMap<CharacterId, BTreeMap<ObservationId, Observation>>,
    /// Explicit references scoped to the owner of both endpoints.
    #[serde(default)]
    pub evidence: BTreeMap<CharacterId, std::collections::BTreeSet<EvidenceLink>>,
    /// Ordered review histories, independent of the original acquisition ledger.
    #[serde(default)]
    pub belief_revisions: BTreeMap<CharacterId, BTreeMap<BeliefId, Vec<RevisionRecord>>>,
    pub characters: BTreeMap<CharacterId, Character>,
    #[serde(default)]
    pub character_life: BTreeMap<CharacterId, CharacterLife>,
    /// Persistent condition records, including resolved conditions.
    #[serde(default)]
    pub health_conditions: BTreeMap<CharacterId, BTreeMap<HealthConditionId, HealthCondition>>,
    /// Explicit biological satisfaction levels; no autonomous decay is applied.
    #[serde(default)]
    pub biological_needs: BTreeMap<CharacterId, BiologicalNeeds>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WorldError {
    #[error("character already has a different position: {0:?}")]
    CharacterAlreadyPlaced(CharacterId),
    #[error("character needs a position before walking: {0:?}")]
    CharacterNotPlaced(CharacterId),
    #[error("walking requires positive speed and nonempty axis-aligned legs")]
    InvalidWalkingRoute,
    #[error("village ID cannot be empty")]
    InvalidVillageId,
    #[error("village name cannot be empty")]
    InvalidVillageName,
    #[error("village already exists: {0:?}")]
    VillageAlreadyExists(VillageId),
    #[error("village not found: {0:?}")]
    VillageNotFound(VillageId),
    #[error("a character cannot be their own parent")]
    ParentageSelfReference,
    #[error("parentage already exists from {parent:?} to {child:?}")]
    ParentageAlreadyExists { parent: CharacterId, child: CharacterId },
    #[error("parentage from {parent:?} to {child:?} would create a lineage cycle")]
    ParentageWouldCreateCycle { parent: CharacterId, child: CharacterId },
    #[error("a biological parent cannot be born after their child")]
    BiologicalParentBornAfterChild,
    #[error("a character cannot have a social relationship with themselves")]
    SocialRelationshipSelfReference,
    #[error("trust Beta parameters must both be greater than zero")]
    InvalidTrustBetaParameters,
    #[error("social relationship dimensions must be between 0 and 100 and obligation balance between -100 and 100")]
    InvalidSocialRelationshipDimensions,
    #[error("social relationship interaction date cannot be in the future")]
    SocialRelationshipInteractionAfterWorldDate,
    #[error("world event ID cannot be empty")]
    InvalidWorldEventId,
    #[error("world event must have at least one participant")]
    WorldEventHasNoParticipants,
    #[error("world event participants must be unique")]
    DuplicateWorldEventParticipant,
    #[error("world event participant not found: {0:?}")]
    WorldEventParticipantNotFound(CharacterId),
    #[error("world event location not found: {0:?}")]
    WorldEventLocationNotFound(VillageId),
    #[error("world event date cannot be in the future")]
    WorldEventAfterWorldDate,
    #[error("world event severity must be between 1 and 100 when present")]
    InvalidWorldEventSeverity,
    #[error("world event already exists: {0:?}")]
    WorldEventAlreadyExists(EventId),
    #[error("event memory observer not found: {0:?}")]
    EventMemoryObserverNotFound(CharacterId),
    #[error("event memory references a missing world event: {0:?}")]
    EventMemoryEventNotFound(EventId),
    #[error("event memory source character not found: {0:?}")]
    EventMemorySourceNotFound(CharacterId),
    #[error("an observer cannot be their own information source")]
    EventMemorySelfSource,
    #[error("event memory valence must be between -100 and 100")]
    InvalidEventMemoryValence,
    #[error("event memory interpretation cannot be empty")]
    EmptyEventMemoryInterpretation,
    #[error("memory consolidation ID cannot be empty")]
    InvalidMemoryConsolidationId,
    #[error("memory consolidation observer not found: {0:?}")]
    MemoryConsolidationObserverNotFound(CharacterId),
    #[error("memory consolidation must contain at least one source")]
    MemoryConsolidationHasNoSources,
    #[error("memory consolidation contains a duplicate source")]
    DuplicateMemoryConsolidationSource,
    #[error("memory consolidation references an event not remembered by its observer: {0:?}")]
    MemoryConsolidationEventMemoryNotFound(EventId),
    #[error("memory consolidation references an unknown prior consolidation: {0:?}")]
    MemoryConsolidationSourceNotFound(MemoryConsolidationId),
    #[error("memory consolidation date cannot precede one of its sources")]
    MemoryConsolidationBeforeSource,
    #[error("memory consolidation date cannot be in the future")]
    MemoryConsolidationAfterWorldDate,
    #[error("memory consolidation summary cannot be empty")]
    EmptyMemoryConsolidationSummary,
    #[error("memory consolidation ID already exists with different content: {0:?}")]
    MemoryConsolidationAlreadyExists(MemoryConsolidationId),
    #[error("memory consolidation not found: {0:?}")]
    MemoryConsolidationNotFound(MemoryConsolidationId),
    #[error("belief ID cannot be empty")]
    InvalidBeliefId,
    #[error("belief observer not found: {0:?}")]
    BeliefObserverNotFound(CharacterId),
    #[error("belief confidence must be finite and between 0 and 1")]
    InvalidBeliefConfidence,
    #[error("belief predicate cannot be empty")]
    EmptyBeliefPredicate,
    #[error("belief text value cannot be empty")]
    EmptyBeliefTextValue,
    #[error("belief entity does not exist: {0:?}")]
    BeliefEntityNotFound(BeliefEntity),
    #[error("belief provenance source character not found: {0:?}")]
    BeliefProvenanceSourceNotFound(CharacterId),
    #[error("an observer cannot be their own belief source")]
    BeliefSelfSource,
    #[error("belief source event not found: {0:?}")]
    BeliefSourceEventNotFound(EventId),
    #[error("belief source event occurred after the belief was learned")]
    BeliefSourceEventAfterLearnedAt,
    #[error("belief was learned after the current world date")]
    BeliefLearnedAfterWorldDate,
    #[error("belief contains a duplicate causal event reference")]
    DuplicateBeliefCause,
    #[error("belief causal event not found: {0:?}")]
    BeliefCauseNotFound(EventId),
    #[error("belief already exists with different content: {0:?}")]
    BeliefAlreadyExists(BeliefId),
    #[error("belief not found: {0:?}")]
    BeliefNotFound(BeliefId),
    #[error("belief thread status is unchanged: {0:?}")]
    BeliefThreadStatusUnchanged(BeliefId),
    #[error("observation ID cannot be empty")]
    InvalidObservationId,
    #[error("observation observer not found: {0:?}")]
    ObservationObserverNotFound(CharacterId),
    #[error("observation description cannot be empty")]
    EmptyObservationDescription,
    #[error("observation subject does not exist: {0:?}")]
    ObservationSubjectNotFound(BeliefEntity),
    #[error("observation source character not found: {0:?}")]
    ObservationSourceNotFound(CharacterId),
    #[error("an observer cannot report an observation to themselves")]
    ObservationSelfSource,
    #[error("observation date cannot be in the future")]
    ObservationAfterWorldDate,
    #[error("observation predates its event subject")]
    ObservationBeforeEvent,
    #[error("observer has no observation {0:?}")]
    EvidenceObservationNotFound(ObservationId),
    #[error("observer has no memory of event {0:?}")]
    EvidenceMemoryNotFound(EventId),
    #[error("observation predates the remembered event")]
    EvidenceBeforeEvent,
    #[error("observation postdates belief acquisition")]
    EvidenceAfterBelief,
    #[error("revision version conflicts with the accepted history")]
    RevisionVersionMismatch,
    #[error("reopen the belief thread before adding a review")]
    RevisionThreadClosed,
    #[error("revision evidence predates belief acquisition")]
    RevisionEvidenceBeforeBelief,
    #[error("review must follow the signal and previous review and cannot be in the future")]
    InvalidRevisionDate,
    #[error("this belief already uses that observation")]
    RevisionEvidenceAlreadyUsed,
    #[error("confidence change disagrees with revision direction")]
    InvalidRevisionDirection,
    #[error("observation already exists with different content: {0:?}")]
    ObservationAlreadyExists(ObservationId),
    #[error("character ID cannot be empty")]
    InvalidCharacterId,
    #[error("character name cannot be empty")]
    InvalidCharacterName,
    #[error("character already exists: {0:?}")]
    CharacterAlreadyExists(CharacterId),
    #[error("character not found: {0:?}")]
    CharacterNotFound(CharacterId),
    #[error("character birth date is after the current world date: {0:?}")]
    BirthDateAfterWorldDate(CharacterId),
    #[error("character birth must occur on the current world date: {0:?}")]
    BirthDateNotToday(CharacterId),
    #[error("character has already died: {0:?}")]
    CharacterAlreadyDead(CharacterId),
    #[error("health must be between 1 and 100")]
    InvalidHealth,
    #[error("world date is not initialized")]
    WorldDateNotInitialized,
    #[error("health condition ID cannot be empty")]
    InvalidHealthConditionId,
    #[error("health condition severity must be between 1 and 100")]
    InvalidHealthConditionSeverity,
    #[error("health condition onset date cannot be in the future")]
    HealthConditionOnsetAfterWorldDate,
    #[error("health condition already exists: {0:?}")]
    HealthConditionAlreadyExists(HealthConditionId),
    #[error("health condition not found: {0:?}")]
    HealthConditionNotFound(HealthConditionId),
    #[error("health condition has already been resolved: {0:?}")]
    HealthConditionAlreadyResolved(HealthConditionId),
    #[error("new health conditions must be active when created")]
    HealthConditionMustStartActive,
    #[error("health condition severity is unchanged: {0:?}")]
    HealthConditionSeverityUnchanged(HealthConditionId),
    #[error("health condition cannot be resolved before its onset date")]
    HealthConditionResolutionBeforeOnset,
    #[error("biological need level must be between 0 and 100")]
    InvalidBiologicalNeedLevel,
    #[error("biological need level is unchanged")]
    BiologicalNeedLevelUnchanged,
}

impl WorldState {
    /// Adds a persistent settlement record. Ordinary residents remain an aggregate
    /// count until a resident is explicitly materialized as a Character.
    pub fn add_village(&mut self, village: Village) -> Result<(), WorldError> {
        if village.id.0.trim().is_empty() {
            return Err(WorldError::InvalidVillageId);
        }
        if village.name.trim().is_empty() {
            return Err(WorldError::InvalidVillageName);
        }
        if self.villages.contains_key(&village.id) {
            return Err(WorldError::VillageAlreadyExists(village.id));
        }
        self.villages.insert(village.id.clone(), village);
        Ok(())
    }

    pub fn village(&self, id: &VillageId) -> Result<&Village, WorldError> {
        self.villages
            .get(id)
            .ok_or_else(|| WorldError::VillageNotFound(id.clone()))
    }

    /// Changes only the aggregate ordinary-resident count. It does not create
    /// or delete individual Character records.
    pub fn set_village_population(
        &mut self,
        id: &VillageId,
        people: u64,
    ) -> Result<u64, WorldError> {
        let village = self
            .villages
            .get_mut(id)
            .ok_or_else(|| WorldError::VillageNotFound(id.clone()))?;
        let previous = village.people;
        village.people = people;
        Ok(previous)
    }

    /// Assigns an existing character's current home village.
    pub fn move_character_to_village(
        &mut self,
        character_id: &CharacterId,
        village_id: &VillageId,
    ) -> Result<Option<VillageId>, WorldError> {
        if !self.villages.contains_key(village_id) {
            return Err(WorldError::VillageNotFound(village_id.clone()));
        }
        let character = self
            .characters
            .get_mut(character_id)
            .ok_or_else(|| WorldError::CharacterNotFound(character_id.clone()))?;
        let previous = character.home_village.replace(village_id.clone());
        Ok(previous)
    }

    /// Records one directed parentage fact. All kinds are checked for cycles;
    /// biological links additionally respect birth chronology.
    pub fn add_parentage(&mut self, parent: &CharacterId, child: &CharacterId, kind: KinshipKind) -> Result<(), WorldError> {
        if parent == child { return Err(WorldError::ParentageSelfReference); }
        let parent_record = self.character(parent)?;
        let child_record = self.character(child)?;
        if kind == KinshipKind::Biological && parent_record.birth_date > child_record.birth_date { return Err(WorldError::BiologicalParentBornAfterChild); }
        if self.parentage.get(parent).is_some_and(|children| children.contains_key(child)) {
            return Err(WorldError::ParentageAlreadyExists { parent: parent.clone(), child: child.clone() });
        }
        if self.has_parentage_path(child, parent) {
            return Err(WorldError::ParentageWouldCreateCycle { parent: parent.clone(), child: child.clone() });
        }
        self.parentage.entry(parent.clone()).or_default().insert(child.clone(), kind);
        Ok(())
    }

    pub fn parents_of(&self, child: &CharacterId) -> Result<Vec<Parentage>, WorldError> {
        self.character(child)?;
        Ok(self.parentage.iter().filter_map(|(parent, children)| children.get(child).map(|kind| Parentage {
            parent: parent.clone(), child: child.clone(), kind: *kind,
        })).collect())
    }

    pub fn children_of(&self, parent: &CharacterId) -> Result<Vec<Parentage>, WorldError> {
        self.character(parent)?;
        Ok(self.parentage.get(parent).into_iter().flat_map(|children| {
            children.iter().map(|(child, kind)| Parentage {
                parent: parent.clone(), child: child.clone(), kind: *kind,
            })
        }).collect())
    }

    fn has_parentage_path(&self, start: &CharacterId, target: &CharacterId) -> bool {
        let mut pending = vec![start.clone()];
        let mut visited = std::collections::BTreeSet::new();
        while let Some(current) = pending.pop() {
            if &current == target { return true; }
            if !visited.insert(current.clone()) { continue; }
            if let Some(children) = self.parentage.get(&current) { pending.extend(children.keys().cloned()); }
        }
        false
    }
    /// Records one shared factual event exactly once at world level.
    /// Participants and location are validated against the current world; the record
    /// is retained as history if a participant is later removed.
    pub fn record_world_event(&mut self, event: WorldFactEvent) -> Result<(), WorldError> {
        if event.id.0.trim().is_empty() {
            return Err(WorldError::InvalidWorldEventId);
        }
        if self.world_events.contains_key(&event.id) {
            return Err(WorldError::WorldEventAlreadyExists(event.id));
        }
        if event.participants.is_empty() {
            return Err(WorldError::WorldEventHasNoParticipants);
        }
        let mut unique = std::collections::BTreeSet::new();
        for participant in &event.participants {
            if !unique.insert(participant) {
                return Err(WorldError::DuplicateWorldEventParticipant);
            }
            self.character(participant).map_err(|_| WorldError::WorldEventParticipantNotFound(participant.clone()))?;
        }
        if let Some(location) = &event.location
            && !self.villages.contains_key(location)
        {
            return Err(WorldError::WorldEventLocationNotFound(location.clone()));
        }
        if self.date.is_some_and(|date| event.occurred_on > date) {
            return Err(WorldError::WorldEventAfterWorldDate);
        }
        if event.severity.is_some_and(|severity| !(1..=100).contains(&severity)) {
            return Err(WorldError::InvalidWorldEventSeverity);
        }
        self.world_events.insert(event.id.clone(), event);
        Ok(())
    }

    /// Retrieves a shared event by its stable world-level ID.
    pub fn world_event(&self, id: &EventId) -> Option<&WorldFactEvent> {
        self.world_events.get(id)
    }

    /// Records or replaces one observer's memory reference to a shared event.
    /// No salience, appraisal, decay, or relationship changes are inferred.
    pub fn record_event_memory(
        &mut self,
        observer: &CharacterId,
        event_id: &EventId,
        memory: EventMemory,
    ) -> Result<Option<EventMemory>, WorldError> {
        if !self.characters.contains_key(observer) {
            return Err(WorldError::EventMemoryObserverNotFound(observer.clone()));
        }
        if !self.world_events.contains_key(event_id) {
            return Err(WorldError::EventMemoryEventNotFound(event_id.clone()));
        }
        if memory.valence.is_some_and(|value| !(-100..=100).contains(&value)) {
            return Err(WorldError::InvalidEventMemoryValence);
        }
        if memory.interpretation.as_ref().is_some_and(|value| value.trim().is_empty()) {
            return Err(WorldError::EmptyEventMemoryInterpretation);
        }
        if let EventKnowledgeSource::HeardFrom(source) = &memory.source {
            if source == observer {
                return Err(WorldError::EventMemorySelfSource);
            }
            if !self.characters.contains_key(source) {
                return Err(WorldError::EventMemorySourceNotFound(source.clone()));
            }
        }
        Ok(self.event_memories.entry(observer.clone()).or_default().insert(event_id.clone(), memory))
    }

    /// Returns one observer's event memories in stable event-ID order.
    pub fn event_memories_of(
        &self,
        observer: &CharacterId,
    ) -> Result<Vec<(EventId, EventMemory)>, WorldError> {
        self.character(observer)?;
        Ok(self.event_memories.get(observer).into_iter()
            .flat_map(|memories| memories.iter().map(|(id, memory)| (id.clone(), memory.clone())))
            .collect())
    }

    /// Adds an explicit consolidation of memories already held by one observer.
    ///
    /// Repeating the exact same record is a no-op (Ok(false)), which makes
    /// command retries idempotent. Reusing an ID for different content is rejected.
    /// Source memories and earlier consolidations are never deleted or rewritten.
    pub fn record_memory_consolidation(
        &mut self,
        consolidation: MemoryConsolidation,
    ) -> Result<bool, WorldError> {
        if consolidation.id.0.trim().is_empty() {
            return Err(WorldError::InvalidMemoryConsolidationId);
        }
        if let Some(existing) = self.memory_consolidations.get(&consolidation.observer)
            .and_then(|records| records.get(&consolidation.id))
        {
            return if existing == &consolidation {
                Ok(false)
            } else {
                Err(WorldError::MemoryConsolidationAlreadyExists(consolidation.id))
            };
        }
        if !self.characters.contains_key(&consolidation.observer) {
            return Err(WorldError::MemoryConsolidationObserverNotFound(
                consolidation.observer,
            ));
        }
        if consolidation.sources.is_empty() {
            return Err(WorldError::MemoryConsolidationHasNoSources);
        }
        if consolidation.summary.trim().is_empty() {
            return Err(WorldError::EmptyMemoryConsolidationSummary);
        }
        if self.date.is_some_and(|date| consolidation.created_on > date) {
            return Err(WorldError::MemoryConsolidationAfterWorldDate);
        }

        let mut unique_sources = std::collections::BTreeSet::new();
        for source in &consolidation.sources {
            if !unique_sources.insert(source) {
                return Err(WorldError::DuplicateMemoryConsolidationSource);
            }
            match source {
                MemoryConsolidationSource::Event(event_id) => {
                    if !self.event_memories.get(&consolidation.observer)
                        .is_some_and(|memories| memories.contains_key(event_id))
                    {
                        return Err(WorldError::MemoryConsolidationEventMemoryNotFound(
                            event_id.clone(),
                        ));
                    }
                    let event = self.world_events.get(event_id)
                        .expect("event memory references an existing world event");
                    if event.occurred_on > consolidation.created_on {
                        return Err(WorldError::MemoryConsolidationBeforeSource);
                    }
                }
                MemoryConsolidationSource::Consolidation(source_id) => {
                    let Some(source_record) = self.memory_consolidations.get(&consolidation.observer)
                        .and_then(|records| records.get(source_id))
                    else {
                        return Err(WorldError::MemoryConsolidationSourceNotFound(
                            source_id.clone(),
                        ));
                    };
                    if source_record.created_on > consolidation.created_on {
                        return Err(WorldError::MemoryConsolidationBeforeSource);
                    }
                }
            }
        }

        self.memory_consolidations.entry(consolidation.observer.clone())
            .or_default()
            .insert(consolidation.id.clone(), consolidation);
        Ok(true)
    }

    /// Returns one observer's consolidation records in stable ID order.
    pub fn memory_consolidations_of(
        &self,
        observer: &CharacterId,
    ) -> Result<Vec<MemoryConsolidation>, WorldError> {
        self.character(observer)?;
        Ok(self.memory_consolidations.get(observer).into_iter()
            .flat_map(|records| records.values().cloned())
            .collect())
    }

    /// Retrieves one consolidation owned by the specified observer.
    pub fn memory_consolidation(
        &self,
        observer: &CharacterId,
        id: &MemoryConsolidationId,
    ) -> Result<Option<&MemoryConsolidation>, WorldError> {
        self.character(observer)?;
        Ok(self.memory_consolidations.get(observer)
            .and_then(|records| records.get(id)))
    }

    /// Expands a consolidation graph to unique event IDs in first-seen order.
    ///
    /// This is a read-only iterative traversal. It never changes source records
    /// or invents event memories, and repeated references are returned only once.
    /// An explicit stack avoids call-stack growth for long consolidation histories.
    pub fn expanded_memory_event_sources(
        &self,
        observer: &CharacterId,
        id: &MemoryConsolidationId,
    ) -> Result<Vec<EventId>, WorldError> {
        self.character(observer)?;
        let Some(root) = self.memory_consolidations.get(observer)
            .and_then(|records| records.get(id))
        else {
            return Err(WorldError::MemoryConsolidationNotFound(id.clone()));
        };

        let mut pending: Vec<MemoryConsolidationSource> = root.sources.iter().rev().cloned().collect();
        let mut visited_records = std::collections::BTreeSet::new();
        let mut visited_events = std::collections::BTreeSet::new();
        let mut ordered_events = Vec::new();

        while let Some(source) = pending.pop() {
            match source {
                MemoryConsolidationSource::Event(event_id) => {
                    if visited_events.insert(event_id.clone()) {
                        ordered_events.push(event_id);
                    }
                }
                MemoryConsolidationSource::Consolidation(record_id) => {
                    if !visited_records.insert(record_id.clone()) {
                        continue;
                    }
                    if let Some(record) = self.memory_consolidations.get(observer)
                        .and_then(|records| records.get(&record_id))
                    {
                        pending.extend(record.sources.iter().rev().cloned());
                    }
                }
            }
        }
        Ok(ordered_events)
    }

    /// Returns consolidation records whose expanded source graph contains an event.
    pub fn memory_consolidations_containing_event(
        &self,
        observer: &CharacterId,
        event_id: &EventId,
    ) -> Result<Vec<MemoryConsolidation>, WorldError> {
        self.character(observer)?;
        let mut matches = Vec::new();
        for record in self.memory_consolidations.get(observer).into_iter()
            .flat_map(|records| records.values())
        {
            if self.expanded_memory_event_sources(observer, &record.id)?
                .iter().any(|source_id| source_id == event_id)
            {
                matches.push(record.clone());
            }
        }
        Ok(matches)
    }

    /// Reports graph size without assigning salience, retention classes, or budgets.
    pub fn memory_consolidation_stats(
        &self,
        observer: &CharacterId,
    ) -> Result<MemoryConsolidationStats, WorldError> {
        self.character(observer)?;
        let records = self.memory_consolidations.get(observer);
        let mut stats = MemoryConsolidationStats {
            consolidation_count: records.map_or(0, BTreeMap::len),
            ..MemoryConsolidationStats::default()
        };
        let mut unique_events = std::collections::BTreeSet::new();
        for record in records.into_iter().flat_map(BTreeMap::values) {
            stats.direct_event_references += record.direct_event_count();
            stats.prior_consolidation_references += record.prior_consolidation_count();
            unique_events.extend(self.expanded_memory_event_sources(observer, &record.id)?);
        }
        stats.unique_referenced_events = unique_events.len();
        Ok(stats)
    }

    /// Records one observer-owned perception without interpreting it as a fact or belief.
    ///
    /// Identical retries are no-ops. Conflicting reuse of an observer-local ID is rejected.
    /// The core does not infer visibility, range, attention, or whether the description is true.
    pub fn record_observation(&mut self, observation: Observation) -> Result<bool, WorldError> {
        if observation.id.0.trim().is_empty() {
            return Err(WorldError::InvalidObservationId);
        }
        if let Some(existing) = self.observations.get(&observation.observer)
            .and_then(|records| records.get(&observation.id))
        {
            return if existing == &observation {
                Ok(false)
            } else {
                Err(WorldError::ObservationAlreadyExists(observation.id))
            };
        }
        if !self.characters.contains_key(&observation.observer) {
            return Err(WorldError::ObservationObserverNotFound(observation.observer));
        }
        if observation.description.trim().is_empty() {
            return Err(WorldError::EmptyObservationDescription);
        }
        if self.date.is_some_and(|date| observation.observed_at > date) {
            return Err(WorldError::ObservationAfterWorldDate);
        }
        if let Some(subject) = &observation.subject {
            let exists = match subject {
                BeliefEntity::Character(id) => self.characters.contains_key(id),
                BeliefEntity::Event(id) => match self.world_events.get(id) {
                    Some(event) if observation.observed_at < event.occurred_on => {
                        return Err(WorldError::ObservationBeforeEvent);
                    }
                    Some(_) => true,
                    None => false,
                },
                BeliefEntity::Village(id) => self.villages.contains_key(id),
            };
            if !exists {
                return Err(WorldError::ObservationSubjectNotFound(subject.clone()));
            }
        }
        if let ObservationSource::ReportedFrom(source) = &observation.source {
            if source == &observation.observer {
                return Err(WorldError::ObservationSelfSource);
            }
            if !self.characters.contains_key(source) {
                return Err(WorldError::ObservationSourceNotFound(source.clone()));
            }
        }
        self.observations.entry(observation.observer.clone())
            .or_default()
            .insert(observation.id.clone(), observation);
        Ok(true)
    }

    /// Returns an observer's observations in stable ObservationId order.
    pub fn observations_of(
        &self,
        observer: &CharacterId,
    ) -> Result<Vec<Observation>, WorldError> {
        self.character(observer)?;
        Ok(self.observations.get(observer).into_iter()
            .flat_map(|records| records.values().cloned())
            .collect())
    }

    /// Returns observations whose optional subject matches the requested entity.
    pub fn observations_about(
        &self,
        observer: &CharacterId,
        subject: &BeliefEntity,
    ) -> Result<Vec<Observation>, WorldError> {
        self.character(observer)?;
        Ok(self.observations.get(observer).into_iter()
            .flat_map(|records| records.values())
            .filter(|observation| observation.subject.as_ref() == Some(subject))
            .cloned()
            .collect())
    }

    /// Looks up one observer-local observation by its stable ID.
    pub fn observation(
        &self,
        observer: &CharacterId,
        id: &ObservationId,
    ) -> Result<Option<&Observation>, WorldError> {
        self.character(observer)?;
        Ok(self.observations.get(observer).and_then(|records| records.get(id)))
    }

    /// Records one observer-held proposition without asserting it as world truth.
    ///
    /// Identical retries are no-ops. A conflicting reuse of the same observer-local
    /// ID is rejected. Confidence and provenance are caller-authored metadata.
    pub fn record_belief(&mut self, belief: Belief) -> Result<bool, WorldError> {
        if belief.id.0.trim().is_empty() {
            return Err(WorldError::InvalidBeliefId);
        }
        if let Some(existing) = self.beliefs.get(&belief.observer)
            .and_then(|records| records.get(&belief.id))
        {
            return if existing == &belief {
                Ok(false)
            } else {
                Err(WorldError::BeliefAlreadyExists(belief.id))
            };
        }
        if !self.characters.contains_key(&belief.observer) {
            return Err(WorldError::BeliefObserverNotFound(belief.observer));
        }
        if !belief.confidence.is_finite() || !(0.0..=1.0).contains(&belief.confidence) {
            return Err(WorldError::InvalidBeliefConfidence);
        }
        if belief.proposition.predicate.trim().is_empty() {
            return Err(WorldError::EmptyBeliefPredicate);
        }
        if self.date.is_some_and(|date| belief.learned_at > date) {
            return Err(WorldError::BeliefLearnedAfterWorldDate);
        }
        match &belief.provenance {
            BeliefProvenance::Witnessed | BeliefProvenance::Inferred => {}
            BeliefProvenance::HeardFrom(source) => {
                if source == &belief.observer {
                    return Err(WorldError::BeliefSelfSource);
                }
                if !self.characters.contains_key(source) {
                    return Err(WorldError::BeliefProvenanceSourceNotFound(source.clone()));
                }
            }
        }
        self.validate_belief_entity(&belief.proposition.subject)?;
        if let Some(BeliefValue::Entity(entity)) = &belief.proposition.object {
            self.validate_belief_entity(entity)?;
        }
        if let Some(BeliefValue::Text(value)) = &belief.proposition.object
            && value.trim().is_empty()
        {
            return Err(WorldError::EmptyBeliefTextValue);
        }
        if let Some(source_event_id) = &belief.source_event {
            let source_event = self.world_events.get(source_event_id)
                .ok_or_else(|| WorldError::BeliefSourceEventNotFound(source_event_id.clone()))?;
            if source_event.occurred_on > belief.learned_at {
                return Err(WorldError::BeliefSourceEventAfterLearnedAt);
            }
        }
        let mut unique_causes = std::collections::BTreeSet::new();
        for cause_id in &belief.proposition.causes {
            if !unique_causes.insert(cause_id) {
                return Err(WorldError::DuplicateBeliefCause);
            }
            let cause = self.world_events.get(cause_id)
                .ok_or_else(|| WorldError::BeliefCauseNotFound(cause_id.clone()))?;
            if cause.occurred_on > belief.learned_at {
                return Err(WorldError::BeliefSourceEventAfterLearnedAt);
            }
        }
        self.beliefs.entry(belief.observer.clone())
            .or_default()
            .insert(belief.id.clone(), belief);
        Ok(true)
    }

    fn validate_belief_entity(&self, entity: &BeliefEntity) -> Result<(), WorldError> {
        let exists = match entity {
            BeliefEntity::Character(id) => self.characters.contains_key(id),
            BeliefEntity::Event(id) => self.world_events.contains_key(id),
            BeliefEntity::Village(id) => self.villages.contains_key(id),
        };
        if exists { Ok(()) } else { Err(WorldError::BeliefEntityNotFound(entity.clone())) }
    }

    /// Returns an observer's beliefs in stable BeliefId order.
    pub fn beliefs_of(&self, observer: &CharacterId) -> Result<Vec<Belief>, WorldError> {
        self.character(observer)?;
        Ok(self.beliefs.get(observer).into_iter()
            .flat_map(|records| records.values().cloned())
            .collect())
    }

    /// Looks up one observer-local belief.
    pub fn belief(
        &self,
        observer: &CharacterId,
        id: &BeliefId,
    ) -> Result<Option<&Belief>, WorldError> {
        self.character(observer)?;
        Ok(self.beliefs.get(observer).and_then(|records| records.get(id)))
    }

    /// Returns beliefs whose subject or entity object matches the target.
    pub fn beliefs_about(
        &self,
        observer: &CharacterId,
        entity: &BeliefEntity,
    ) -> Result<Vec<Belief>, WorldError> {
        self.character(observer)?;
        Ok(self.beliefs.get(observer).into_iter()
            .flat_map(|records| records.values())
            .filter(|belief| {
                &belief.proposition.subject == entity
                    || matches!(&belief.proposition.object, Some(BeliefValue::Entity(object)) if object == entity)
            })
            .cloned()
            .collect())
    }

    /// Explicitly opens or closes a belief thread; no automatic resolution is inferred.
    pub fn set_belief_thread_status(
        &mut self,
        observer: &CharacterId,
        id: &BeliefId,
        status: BeliefThreadStatus,
    ) -> Result<BeliefThreadStatus, WorldError> {
        let belief = self.beliefs.get_mut(observer)
            .and_then(|records| records.get_mut(id))
            .ok_or_else(|| WorldError::BeliefNotFound(id.clone()))?;
        if belief.thread == status {
            return Err(WorldError::BeliefThreadStatusUnchanged(id.clone()));
        }
        let previous = belief.thread;
        belief.thread = status;
        Ok(previous)
    }

    /// Lists shared events in stable ID order.
    pub fn world_events(&self) -> impl Iterator<Item = &WorldFactEvent> {
        self.world_events.values()
    }

    /// Replaces or inserts one directed observer→target relationship record.
    /// This operation does not mirror the record or apply behavioural update rules.
    pub fn set_social_relationship(
        &mut self,
        observer: &CharacterId,
        target: &CharacterId,
        relationship: SocialRelationship,
    ) -> Result<Option<SocialRelationship>, WorldError> {
        if observer == target {
            return Err(WorldError::SocialRelationshipSelfReference);
        }
        self.character(observer)?;
        self.character(target)?;
        if relationship.trust.alpha == 0 || relationship.trust.beta == 0 {
            return Err(WorldError::InvalidTrustBetaParameters);
        }
        if !relationship.has_valid_dimensions() {
            return Err(WorldError::InvalidSocialRelationshipDimensions);
        }
        if self.date.is_some_and(|date| relationship.last_interaction.is_some_and(|last| last > date)) {
            return Err(WorldError::SocialRelationshipInteractionAfterWorldDate);
        }
        Ok(self.social_relationships.entry(observer.clone()).or_default().insert(target.clone(), relationship))
    }

    /// Returns one observer's record for a target; the reverse direction is independent.
    pub fn social_relationship(
        &self,
        observer: &CharacterId,
        target: &CharacterId,
    ) -> Result<Option<&SocialRelationship>, WorldError> {
        self.character(observer)?;
        self.character(target)?;
        Ok(self.social_relationships.get(observer).and_then(|targets| targets.get(target)))
    }

    /// Lists only recorded targets, in stable ID order; no records are synthesized.
    pub fn social_relationships_of(
        &self,
        observer: &CharacterId,
    ) -> Result<Vec<(CharacterId, SocialRelationship)>, WorldError> {
        self.character(observer)?;
        Ok(self.social_relationships.get(observer).into_iter().flat_map(|targets| {
            targets.iter().map(|(target, relationship)| (target.clone(), relationship.clone()))
        }).collect())
    }
    pub fn add_character(&mut self, character: Character) -> Result<(), WorldError> {
        if character.id.0.trim().is_empty() {
            return Err(WorldError::InvalidCharacterId);
        }
        if character.name.trim().is_empty() {
            return Err(WorldError::InvalidCharacterName);
        }
        if self.characters.contains_key(&character.id) {
            return Err(WorldError::CharacterAlreadyExists(character.id));
        }
        if self.date.is_some_and(|date| character.birth_date > date) {
            return Err(WorldError::BirthDateAfterWorldDate(character.id));
        }

        let id = character.id.clone();
        self.characters.insert(id.clone(), character);
        self.character_life
            .insert(id.clone(), CharacterLife::default());
        self.health_conditions.entry(id.clone()).or_default();
        self.biological_needs.insert(id, BiologicalNeeds::default());
        Ok(())
    }

    pub fn birth_character(&mut self, character: Character) -> Result<(), WorldError> {
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        if character.birth_date != date {
            return Err(WorldError::BirthDateNotToday(character.id));
        }
        self.add_character(character)
    }

    /// Somebody begins anew where they stand: no family, nobody they know,
    /// nothing remembered, and empty hands. What they own is gone with them,
    /// as when they leave the world. A trader keeps the stall.
    pub fn begin_anew(&mut self, id: &CharacterId) -> Result<(), WorldError> {
        if !self.character_life(id)?.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()));
        }
        self.parentage.remove(id);
        for children in self.parentage.values_mut() { children.remove(id); }
        self.parentage.retain(|_, children| !children.is_empty());
        self.event_memories.remove(id);
        self.memory_consolidations.remove(id);
        self.beliefs.remove(id);
        self.observations.remove(id);
        self.evidence.remove(id);
        self.belief_revisions.remove(id);
        self.social_relationships.remove(id);
        for targets in self.social_relationships.values_mut() { targets.remove(id); }
        self.social_relationships.retain(|_, targets| !targets.is_empty());
        self.resources.empty_hands(id);
        self.harvest.release(id);
        self.farm.release(id);
        Ok(())
    }

    pub fn remove_character(&mut self, id: &CharacterId) -> Result<Character, WorldError> {
        let character = self
            .characters
            .remove(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        self.character_life.remove(id);
        self.health_conditions.remove(id);
        self.biological_needs.remove(id);
        self.parentage.remove(id);
        for children in self.parentage.values_mut() { children.remove(id); }
        self.parentage.retain(|_, children| !children.is_empty());
        self.social_relationships.remove(id);
        self.event_memories.remove(id);
        self.memory_consolidations.remove(id);
        self.beliefs.remove(id);
        self.observations.remove(id);
        self.evidence.remove(id);
        self.spatial.remove(id);
        self.resources.remove_owner(id);
        self.harvest.release(id);
        self.farm.release(id);
        self.belief_revisions.remove(id);
        for targets in self.social_relationships.values_mut() { targets.remove(id); }
        self.social_relationships.retain(|_, targets| !targets.is_empty());
        Ok(character)
    }

    pub fn character(&self, id: &CharacterId) -> Result<&Character, WorldError> {
        self.characters
            .get(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))
    }

    /// Backfills life records when loading worlds serialized before character life
    /// state was introduced. Existing records are preserved.
    ///
    /// Call this once after deserializing a world save.
    pub fn migrate_character_life_defaults(&mut self) -> usize {
        let mut inserted = 0;
        for id in self.characters.keys() {
            if !self.character_life.contains_key(id) {
                self.character_life
                    .insert(id.clone(), CharacterLife::default());
                inserted += 1;
            }
            self.health_conditions.entry(id.clone()).or_default();
            self.biological_needs.entry(id.clone()).or_default();
        }
        inserted
    }

    /// Returns the persistent biological need state for a character.
    pub fn biological_needs(&self, id: &CharacterId) -> Result<&BiologicalNeeds, WorldError> {
        if !self.characters.contains_key(id) {
            return Err(WorldError::CharacterNotFound(id.clone()));
        }
        Ok(self
            .biological_needs
            .get(id)
            .expect("character biological needs are initialized"))
    }

    /// Explicitly sets a biological need satisfaction level (0–100).
    /// This does not apply decay, health effects, or autonomous recovery.
    pub fn set_biological_need_level(
        &mut self,
        id: &CharacterId,
        kind: BiologicalNeedKind,
        level: u8,
    ) -> Result<(GameDate, u8), WorldError> {
        if level > 100 {
            return Err(WorldError::InvalidBiologicalNeedLevel);
        }
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        let life = self
            .character_life
            .get(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()));
        }
        let needs = self
            .biological_needs
            .get_mut(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        let previous = needs.level(kind);
        if previous == level {
            return Err(WorldError::BiologicalNeedLevelUnchanged);
        }
        needs.set_level(kind, level);
        Ok((date, previous))
    }

    pub fn character_life(&self, id: &CharacterId) -> Result<&CharacterLife, WorldError> {
        self.character_life
            .get(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))
    }

    pub fn set_character_health(&mut self, id: &CharacterId, health: u8) -> Result<(), WorldError> {
        if !(1..=100).contains(&health) {
            return Err(WorldError::InvalidHealth);
        }
        let life = self
            .character_life
            .get_mut(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()));
        }
        life.health = health;
        Ok(())
    }

    pub fn health_conditions(
        &self,
        id: &CharacterId,
    ) -> Result<&BTreeMap<HealthConditionId, HealthCondition>, WorldError> {
        if !self.characters.contains_key(id) {
            return Err(WorldError::CharacterNotFound(id.clone()));
        }
        Ok(self
            .health_conditions
            .get(id)
            .expect("character condition map is initialized"))
    }

    /// Records a physical condition without applying automatic health changes.
    pub fn add_health_condition(
        &mut self,
        character: &CharacterId,
        condition: HealthCondition,
    ) -> Result<(), WorldError> {
        if condition.id.0.trim().is_empty() {
            return Err(WorldError::InvalidHealthConditionId);
        }
        if !(1..=100).contains(&condition.severity) {
            return Err(WorldError::InvalidHealthConditionSeverity);
        }
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        if condition.onset_date > date {
            return Err(WorldError::HealthConditionOnsetAfterWorldDate);
        }
        if condition.resolved_date.is_some() {
            return Err(WorldError::HealthConditionMustStartActive);
        }
        let life = self
            .character_life
            .get(character)
            .ok_or_else(|| WorldError::CharacterNotFound(character.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(character.clone()));
        }
        let conditions = self.health_conditions.entry(character.clone()).or_default();
        if conditions.contains_key(&condition.id) {
            return Err(WorldError::HealthConditionAlreadyExists(condition.id));
        }
        conditions.insert(condition.id.clone(), condition);
        Ok(())
    }

    /// Updates the descriptive severity of an active condition.
    /// This records a state change; it does not apply an automatic health delta.
    pub fn update_health_condition_severity(
        &mut self,
        character: &CharacterId,
        condition_id: &HealthConditionId,
        severity: u8,
    ) -> Result<(GameDate, u8), WorldError> {
        if !(1..=100).contains(&severity) {
            return Err(WorldError::InvalidHealthConditionSeverity);
        }
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        let life = self
            .character_life
            .get(character)
            .ok_or_else(|| WorldError::CharacterNotFound(character.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(character.clone()));
        }
        let condition = self
            .health_conditions
            .get_mut(character)
            .and_then(|conditions| conditions.get_mut(condition_id))
            .ok_or_else(|| WorldError::HealthConditionNotFound(condition_id.clone()))?;
        if !condition.is_active() {
            return Err(WorldError::HealthConditionAlreadyResolved(
                condition_id.clone(),
            ));
        }
        if condition.severity == severity {
            return Err(WorldError::HealthConditionSeverityUnchanged(
                condition_id.clone(),
            ));
        }
        let previous_severity = condition.severity;
        condition.severity = severity;
        Ok((date, previous_severity))
    }

    /// Marks a condition resolved while preserving its history.
    pub fn resolve_health_condition(
        &mut self,
        character: &CharacterId,
        condition_id: &HealthConditionId,
    ) -> Result<GameDate, WorldError> {
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        let life = self
            .character_life
            .get(character)
            .ok_or_else(|| WorldError::CharacterNotFound(character.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(character.clone()));
        }
        let condition = self
            .health_conditions
            .get_mut(character)
            .and_then(|conditions| conditions.get_mut(condition_id))
            .ok_or_else(|| WorldError::HealthConditionNotFound(condition_id.clone()))?;
        if !condition.is_active() {
            return Err(WorldError::HealthConditionAlreadyResolved(
                condition_id.clone(),
            ));
        }
        if date < condition.onset_date {
            return Err(WorldError::HealthConditionResolutionBeforeOnset);
        }
        condition.resolved_date = Some(date);
        Ok(date)
    }

    pub fn kill_character(&mut self, id: &CharacterId) -> Result<GameDate, WorldError> {
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        let life = self
            .character_life
            .get_mut(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()));
        }
        life.death_date = Some(date);
        self.stop_walking(id);
        Ok(date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i64, month: u8, day: u8) -> GameDate {
        GameDate::new(year, month, day).unwrap()
    }

    fn sample_character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: "Aru".into(),
            birth_date: date(1, 1, 1),
            home_village: None,
        }
    }

    #[test]
    fn age_is_calculated_from_completed_birthdays() {
        let character = sample_character("chr_age");
        assert_eq!(character.age_at(date(21, 1, 1)), Some(20));
        assert_eq!(character.age_at(date(20, 12, 31)), Some(19));
    }

    #[test]
    fn age_is_none_before_birth() {
        let mut character = sample_character("chr_future");
        character.birth_date = date(10, 2, 1);
        assert_eq!(character.age_at(date(10, 1, 31)), None);
    }

    #[test]
    fn new_character_starts_with_full_health() {
        let mut world = WorldState {
            date: Some(date(10, 1, 1)),
            ..Default::default()
        };
        let id = CharacterId::from("chr_new");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_new")
            })
            .unwrap();
        assert_eq!(world.character_life(&id).unwrap().health, 100);
        assert!(world.character_life(&id).unwrap().is_alive());
    }

    #[test]
    fn legacy_world_save_backfills_missing_character_life_records() {
        let legacy_json = r#"{
            "date": {"year": 10, "month": 1, "day": 1},
            "characters": {
                "chr_legacy": {
                    "id": "chr_legacy",
                    "name": "Aru",
                    "birth_date": {"year": 1, "month": 1, "day": 1},
                    "home_village": null
                }
            }
        }"#;

        let mut world: WorldState = serde_json::from_str(legacy_json).unwrap();
        assert!(
            world
                .character_life(&CharacterId::from("chr_legacy"))
                .is_err()
        );

        assert_eq!(world.migrate_character_life_defaults(), 1);
        assert_eq!(world.migrate_character_life_defaults(), 0);
        assert!(
            world
                .health_conditions(&CharacterId::from("chr_legacy"))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            world
                .biological_needs(&CharacterId::from("chr_legacy"))
                .unwrap(),
            &BiologicalNeeds::default()
        );

        let life = world
            .character_life(&CharacterId::from("chr_legacy"))
            .unwrap();
        assert_eq!(life.health, 100);
        assert!(life.is_alive());
    }

    #[test]
    fn birth_requires_current_world_date() {
        let mut world = WorldState {
            date: Some(date(10, 1, 1)),
            ..Default::default()
        };
        let mut character = sample_character("chr_baby");
        character.birth_date = date(10, 1, 2);
        assert_eq!(
            world.birth_character(character),
            Err(WorldError::BirthDateNotToday(CharacterId::from("chr_baby")))
        );
    }

    #[test]
    fn health_is_bounded_and_dead_characters_cannot_be_healed() {
        let mut world = WorldState {
            date: Some(date(10, 1, 1)),
            ..Default::default()
        };
        let id = CharacterId::from("chr_health");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_health")
            })
            .unwrap();
        assert_eq!(
            world.set_character_health(&id, 0),
            Err(WorldError::InvalidHealth)
        );
        world.kill_character(&id).unwrap();
        assert_eq!(
            world.set_character_health(&id, 80),
            Err(WorldError::CharacterAlreadyDead(id))
        );
    }

    fn sample_condition(id: &str, onset_date: GameDate) -> HealthCondition {
        HealthCondition {
            id: HealthConditionId::from(id),
            kind: HealthConditionKind::Injury,
            severity: 35,
            onset_date,
            resolved_date: None,
        }
    }

    #[test]
    fn health_condition_is_recorded_and_resolved_without_changing_health() {
        let today = date(10, 1, 1);
        let mut world = WorldState {
            date: Some(today),
            ..Default::default()
        };
        let character = CharacterId::from("chr_condition");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_condition")
            })
            .unwrap();

        world
            .add_health_condition(&character, sample_condition("cond_wound", today))
            .unwrap();
        let condition_id = HealthConditionId::from("cond_wound");
        assert!(world.health_conditions(&character).unwrap()[&condition_id].is_active());
        assert_eq!(world.character_life(&character).unwrap().health, 100);

        assert_eq!(
            world.resolve_health_condition(&character, &condition_id),
            Ok(today)
        );
        let condition = &world.health_conditions(&character).unwrap()[&condition_id];
        assert_eq!(condition.resolved_date, Some(today));
        assert!(!condition.is_active());
        assert_eq!(world.character_life(&character).unwrap().health, 100);
    }

    #[test]
    fn health_condition_rejects_invalid_severity_and_future_onset() {
        let today = date(10, 1, 1);
        let mut world = WorldState {
            date: Some(today),
            ..Default::default()
        };
        let character = CharacterId::from("chr_condition_validation");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_condition_validation")
            })
            .unwrap();

        let mut invalid = sample_condition("cond_bad", today);
        invalid.severity = 0;
        assert_eq!(
            world.add_health_condition(&character, invalid),
            Err(WorldError::InvalidHealthConditionSeverity)
        );

        let future = sample_condition("cond_future", date(10, 1, 2));
        assert_eq!(
            world.add_health_condition(&character, future),
            Err(WorldError::HealthConditionOnsetAfterWorldDate)
        );
    }

    #[test]
    fn resolving_missing_or_already_resolved_condition_returns_error() {
        let today = date(10, 1, 1);
        let mut world = WorldState {
            date: Some(today),
            ..Default::default()
        };
        let character = CharacterId::from("chr_condition_resolve");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_condition_resolve")
            })
            .unwrap();
        let condition_id = HealthConditionId::from("cond_missing");
        assert_eq!(
            world.resolve_health_condition(&character, &condition_id),
            Err(WorldError::HealthConditionNotFound(condition_id.clone()))
        );

        world
            .add_health_condition(&character, sample_condition("cond_missing", today))
            .unwrap();
        assert_eq!(
            world.resolve_health_condition(&character, &condition_id),
            Ok(today)
        );
        assert_eq!(
            world.resolve_health_condition(&character, &condition_id),
            Err(WorldError::HealthConditionAlreadyResolved(condition_id))
        );
    }

    #[test]
    fn health_condition_severity_can_progress_in_either_direction() {
        let today = date(10, 1, 2);
        let mut world = WorldState {
            date: Some(today),
            ..Default::default()
        };
        let character = CharacterId::from("chr_condition_progress");
        let condition_id = HealthConditionId::from("cond_progress");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_condition_progress")
            })
            .unwrap();
        world
            .add_health_condition(
                &character,
                sample_condition("cond_progress", date(10, 1, 1)),
            )
            .unwrap();

        assert_eq!(
            world.update_health_condition_severity(&character, &condition_id, 20),
            Ok((today, 35))
        );
        assert_eq!(
            world.health_conditions(&character).unwrap()[&condition_id].severity,
            20
        );

        assert_eq!(
            world.update_health_condition_severity(&character, &condition_id, 50),
            Ok((today, 20))
        );
        assert_eq!(
            world.health_conditions(&character).unwrap()[&condition_id].severity,
            50
        );
        assert_eq!(world.character_life(&character).unwrap().health, 100);
    }

    #[test]
    fn health_condition_severity_rejects_invalid_unchanged_or_resolved_updates() {
        let today = date(10, 1, 1);
        let mut world = WorldState {
            date: Some(today),
            ..Default::default()
        };
        let character = CharacterId::from("chr_condition_progress_invalid");
        let condition_id = HealthConditionId::from("cond_progress_invalid");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_condition_progress_invalid")
            })
            .unwrap();
        world
            .add_health_condition(&character, sample_condition("cond_progress_invalid", today))
            .unwrap();

        assert_eq!(
            world.update_health_condition_severity(&character, &condition_id, 0),
            Err(WorldError::InvalidHealthConditionSeverity)
        );
        assert_eq!(
            world.update_health_condition_severity(&character, &condition_id, 35),
            Err(WorldError::HealthConditionSeverityUnchanged(
                condition_id.clone()
            ))
        );
        world
            .resolve_health_condition(&character, &condition_id)
            .unwrap();
        assert_eq!(
            world.update_health_condition_severity(&character, &condition_id, 20),
            Err(WorldError::HealthConditionAlreadyResolved(condition_id))
        );
    }

    #[test]
    fn death_is_recorded_once_using_world_date() {
        let mut world = WorldState {
            date: Some(date(10, 1, 1)),
            ..Default::default()
        };
        let id = CharacterId::from("chr_dead");
        world
            .add_character(Character {
                birth_date: date(1, 1, 1),
                ..sample_character("chr_dead")
            })
            .unwrap();
        assert_eq!(world.kill_character(&id), Ok(date(10, 1, 1)));
        assert_eq!(
            world.character_life(&id).unwrap().death_date,
            Some(date(10, 1, 1))
        );
        assert_eq!(
            world.kill_character(&id),
            Err(WorldError::CharacterAlreadyDead(id))
        );
    }

    #[test]
    fn biological_need_levels_update_explicitly_and_preserve_other_needs() {
        let today = date(10, 1, 1);
        let mut world = WorldState {
            date: Some(today),
            ..Default::default()
        };
        let id = CharacterId::from("chr_needs");
        world.add_character(sample_character("chr_needs")).unwrap();
        assert_eq!(
            world.biological_needs(&id).unwrap(),
            &BiologicalNeeds::default()
        );
        assert_eq!(
            world.set_biological_need_level(&id, BiologicalNeedKind::Food, 0),
            Ok((today, 100))
        );
        let needs = world.biological_needs(&id).unwrap();
        assert_eq!(needs.food, 0);
        assert_eq!(needs.water, 100);
        assert_eq!(needs.sleep, 100);
        assert_eq!(world.character_life(&id).unwrap().health, 100);
    }

    #[test]
    fn biological_need_updates_reject_invalid_unchanged_and_dead_character() {
        let mut world = WorldState {
            date: Some(date(10, 1, 1)),
            ..Default::default()
        };
        let id = CharacterId::from("chr_needs_invalid");
        world
            .add_character(sample_character("chr_needs_invalid"))
            .unwrap();
        assert_eq!(
            world.set_biological_need_level(&id, BiologicalNeedKind::Food, 101),
            Err(WorldError::InvalidBiologicalNeedLevel)
        );
        assert_eq!(
            world.set_biological_need_level(&id, BiologicalNeedKind::Food, 100),
            Err(WorldError::BiologicalNeedLevelUnchanged)
        );
        world.kill_character(&id).unwrap();
        assert_eq!(
            world.set_biological_need_level(&id, BiologicalNeedKind::Food, 50),
            Err(WorldError::CharacterAlreadyDead(id))
        );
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

    #[test]
    fn village_records_preserve_legacy_settlement_fields() {
        let mut world = WorldState::default();
        world.add_village(sample_village("vil_0007")).unwrap();

        let village = world.village(&VillageId::from("vil_0007")).unwrap();
        assert_eq!(village.people, 9);
        assert_eq!(village.tier, VillageTier::Camp);
        assert_eq!(village.status, VillageStatus::Alive);
        assert_eq!(village.founded, -120);
    }

    #[test]
    fn village_creation_rejects_empty_identity_and_duplicate_ids() {
        let mut world = WorldState::default();
        let mut invalid_id = sample_village("");
        assert_eq!(
            world.add_village(invalid_id.clone()),
            Err(WorldError::InvalidVillageId)
        );

        invalid_id.id = VillageId::from("vil_valid");
        invalid_id.name = "  ".into();
        assert_eq!(
            world.add_village(invalid_id),
            Err(WorldError::InvalidVillageName)
        );

        world.add_village(sample_village("vil_valid")).unwrap();
        assert_eq!(
            world.add_village(sample_village("vil_valid")),
            Err(WorldError::VillageAlreadyExists(VillageId::from(
                "vil_valid"
            )))
        );
    }

    #[test]
    fn ordinary_population_is_an_aggregate_separate_from_named_characters() {
        let mut world = WorldState::default();
        let village_id = VillageId::from("vil_population");
        world.add_village(sample_village("vil_population")).unwrap();
        world.add_character(sample_character("chr_named")).unwrap();

        assert_eq!(world.set_village_population(&village_id, 12), Ok(9));
        assert_eq!(world.village(&village_id).unwrap().people, 12);
        assert_eq!(world.characters.len(), 1);
    }

    #[test]
    fn character_can_move_between_existing_villages() {
        let mut world = WorldState::default();
        let character_id = CharacterId::from("chr_migrant");
        let first = VillageId::from("vil_first");
        let second = VillageId::from("vil_second");
        world.add_village(sample_village("vil_first")).unwrap();
        world.add_village(sample_village("vil_second")).unwrap();
        world
            .add_character(sample_character("chr_migrant"))
            .unwrap();

        assert_eq!(
            world.move_character_to_village(&character_id, &first),
            Ok(None)
        );
        assert_eq!(
            world.move_character_to_village(&character_id, &second),
            Ok(Some(first))
        );
        assert_eq!(world.characters[&character_id].home_village, Some(second));
    }

    #[test]
    fn old_world_saves_without_village_map_still_deserialize() {
        let world: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(world.villages.is_empty());
    }
}

#[cfg(test)]
mod kinship_tests {
    use super::*;

    fn date(year: i64) -> GameDate { GameDate::new(year, 1, 1).unwrap() }
    fn character(id: &str, year: i64) -> Character {
        Character { id: CharacterId::from(id), name: id.into(), birth_date: date(year), home_village: None }
    }

    #[test]
    fn parentage_is_directed_and_queries_are_deterministic() {
        let mut world = WorldState { date: Some(date(30)), ..Default::default() };
        world.add_character(character("chr_parent_b", 1)).unwrap();
        world.add_character(character("chr_parent_a", 1)).unwrap();
        world.add_character(character("chr_child", 10)).unwrap();
        world.add_parentage(&CharacterId::from("chr_parent_b"), &CharacterId::from("chr_child"), KinshipKind::Biological).unwrap();
        world.add_parentage(&CharacterId::from("chr_parent_a"), &CharacterId::from("chr_child"), KinshipKind::Adoptive).unwrap();
        let parents = world.parents_of(&CharacterId::from("chr_child")).unwrap();
        assert_eq!(parents.iter().map(|p| p.parent.0.as_str()).collect::<Vec<_>>(), vec!["chr_parent_a", "chr_parent_b"]);
        assert_eq!(world.children_of(&CharacterId::from("chr_parent_b")).unwrap()[0].child, CharacterId::from("chr_child"));
        assert!(world.children_of(&CharacterId::from("chr_child")).unwrap().is_empty());
    }

    #[test]
    fn parentage_rejects_self_duplicate_cycles_and_invalid_biological_chronology() {
        let mut world = WorldState { date: Some(date(30)), ..Default::default() };
        for (id, year) in [("chr_a", 1), ("chr_b", 10), ("chr_c", 20)] {
            world.add_character(character(id, year)).unwrap();
        }
        let a = CharacterId::from("chr_a");
        let b = CharacterId::from("chr_b");
        let c = CharacterId::from("chr_c");
        assert_eq!(world.add_parentage(&a, &a, KinshipKind::Biological), Err(WorldError::ParentageSelfReference));
        world.add_parentage(&a, &b, KinshipKind::Biological).unwrap();
        assert_eq!(world.add_parentage(&a, &b, KinshipKind::Biological), Err(WorldError::ParentageAlreadyExists { parent: a.clone(), child: b.clone() }));
        world.add_parentage(&b, &c, KinshipKind::Foster).unwrap();
        assert_eq!(world.add_parentage(&c, &a, KinshipKind::Adoptive), Err(WorldError::ParentageWouldCreateCycle { parent: c.clone(), child: a.clone() }));
        assert_eq!(world.add_parentage(&c, &a, KinshipKind::Biological), Err(WorldError::BiologicalParentBornAfterChild));
    }

    #[test]
    fn removing_character_cleans_up_incident_parentage_edges() {
        let mut world = WorldState { date: Some(date(30)), ..Default::default() };
        world.add_character(character("chr_parent", 1)).unwrap();
        world.add_character(character("chr_child", 10)).unwrap();
        let parent = CharacterId::from("chr_parent");
        let child = CharacterId::from("chr_child");
        world.add_parentage(&parent, &child, KinshipKind::Biological).unwrap();
        world.remove_character(&parent).unwrap();
        assert!(world.parentage.is_empty());
        assert!(world.parents_of(&child).unwrap().is_empty());
    }

    #[test]
    fn legacy_world_saves_without_parentage_still_deserialize() {
        let world: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(world.parentage.is_empty());
    }
}

#[cfg(test)]
mod social_relationship_tests {
    use super::*;

    fn date(year: i64) -> GameDate {
        GameDate::new(year, 1, 1).unwrap()
    }

    fn character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: id.into(),
            birth_date: date(1),
            home_village: None,
        }
    }

    fn relationship() -> SocialRelationship {
        SocialRelationship {
            trust: TrustBeta { alpha: 2, beta: 2 },
            affection: 0,
            fear: 0,
            resentment: 0,
            dependence: 0,
            respect: 0,
            perceived_power: 0,
            familiarity: 0,
            obligation_balance: 0,
            romantic_interest: 0,
            rationalization: 0,
            believed_reciprocity: 0,
            bond_strength: 0,
            last_interaction: None,
            impression: None,
        }
    }

    #[test]
    fn social_relationships_are_sparse_directed_and_deterministically_listed() {
        let mut world = WorldState { date: Some(date(10)), ..Default::default() };
        for id in ["chr_a", "chr_b", "chr_c"] {
            world.add_character(character(id)).unwrap();
        }
        let a = CharacterId::from("chr_a");
        let b = CharacterId::from("chr_b");
        let c = CharacterId::from("chr_c");
        world.set_social_relationship(&a, &c, relationship()).unwrap();
        world.set_social_relationship(&a, &b, relationship()).unwrap();

        assert!(world.social_relationship(&b, &a).unwrap().is_none());
        assert!(world.social_relationship(&c, &a).unwrap().is_none());
        let targets = world.social_relationships_of(&a).unwrap();
        assert_eq!(targets.iter().map(|(id, _)| id.0.as_str()).collect::<Vec<_>>(), vec!["chr_b", "chr_c"]);
        assert!(world.social_relationships_of(&b).unwrap().is_empty());
    }

    #[test]
    fn social_relationship_replacement_returns_previous_record() {
        let mut world = WorldState { date: Some(date(10)), ..Default::default() };
        world.add_character(character("chr_a")).unwrap();
        world.add_character(character("chr_b")).unwrap();
        let a = CharacterId::from("chr_a");
        let b = CharacterId::from("chr_b");
        let first = relationship();
        world.set_social_relationship(&a, &b, first.clone()).unwrap();
        let mut second = first.clone();
        second.affection = 75;
        assert_eq!(world.set_social_relationship(&a, &b, second.clone()).unwrap(), Some(first));
        assert_eq!(world.social_relationship(&a, &b).unwrap(), Some(&second));
    }

    #[test]
    fn invalid_social_relationship_records_are_rejected_without_storage() {
        let mut world = WorldState { date: Some(date(10)), ..Default::default() };
        world.add_character(character("chr_a")).unwrap();
        world.add_character(character("chr_b")).unwrap();
        let a = CharacterId::from("chr_a");
        let b = CharacterId::from("chr_b");

        assert_eq!(
            world.set_social_relationship(&a, &a, relationship()),
            Err(WorldError::SocialRelationshipSelfReference),
        );
        let mut invalid = relationship();
        invalid.trust.alpha = 0;
        assert_eq!(
            world.set_social_relationship(&a, &b, invalid),
            Err(WorldError::InvalidTrustBetaParameters),
        );
        let mut invalid = relationship();
        invalid.affection = 101;
        assert_eq!(
            world.set_social_relationship(&a, &b, invalid),
            Err(WorldError::InvalidSocialRelationshipDimensions),
        );
        let mut invalid = relationship();
        invalid.obligation_balance = 101;
        assert_eq!(
            world.set_social_relationship(&a, &b, invalid),
            Err(WorldError::InvalidSocialRelationshipDimensions),
        );
        let mut invalid = relationship();
        invalid.impression = Some(Impression {
            warmth: 101, competence: 0, honesty: 0, danger: 0, confidence: 0,
        });
        assert_eq!(
            world.set_social_relationship(&a, &b, invalid),
            Err(WorldError::InvalidSocialRelationshipDimensions),
        );
        let mut invalid = relationship();
        invalid.last_interaction = Some(date(11));
        assert_eq!(
            world.set_social_relationship(&a, &b, invalid),
            Err(WorldError::SocialRelationshipInteractionAfterWorldDate),
        );
        assert!(world.social_relationship(&a, &b).unwrap().is_none());
    }

    #[test]
    fn removing_character_cleans_up_incoming_and_outgoing_social_relationships() {
        let mut world = WorldState { date: Some(date(10)), ..Default::default() };
        for id in ["chr_a", "chr_b", "chr_c"] {
            world.add_character(character(id)).unwrap();
        }
        let a = CharacterId::from("chr_a");
        let b = CharacterId::from("chr_b");
        let c = CharacterId::from("chr_c");
        world.set_social_relationship(&a, &b, relationship()).unwrap();
        world.set_social_relationship(&b, &c, relationship()).unwrap();
        world.set_social_relationship(&c, &a, relationship()).unwrap();
        world.remove_character(&b).unwrap();
        assert!(world.social_relationships_of(&a).unwrap().is_empty());
        let c_targets = world.social_relationships_of(&c).unwrap();
        assert_eq!(c_targets.len(), 1);
        assert_eq!(c_targets[0].0, a);
        assert_eq!(world.social_relationships.len(), 1);
    }

    #[test]
    fn legacy_world_saves_without_social_relationships_still_deserialize() {
        let world: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(world.social_relationships.is_empty());
    }
}


#[cfg(test)]
mod world_event_tests {
    use super::*;

    fn date() -> GameDate { GameDate::new(20, 1, 1).unwrap() }

    fn character(id: &str) -> Character {
        Character { id: CharacterId::from(id), name: id.into(), birth_date: date(), home_village: None }
    }

    fn event(id: &str, participants: Vec<CharacterId>) -> WorldFactEvent {
        WorldFactEvent {
            id: EventId::from(id),
            kind: WorldFactKind::SocialRelationshipChanged,
            participants,
            location: None,
            occurred_on: date(),
            severity: None,
        }
    }

    #[test]
    fn shared_world_events_are_stored_once_and_listed_by_stable_id() {
        let mut world = WorldState { date: Some(date()), ..Default::default() };
        world.add_character(character("chr_a")).unwrap();
        world.add_character(character("chr_b")).unwrap();
        let first = event("evt_z", vec![CharacterId::from("chr_a"), CharacterId::from("chr_b")]);
        let second = event("evt_a", vec![CharacterId::from("chr_b")]);
        world.record_world_event(first.clone()).unwrap();
        world.record_world_event(second.clone()).unwrap();

        assert_eq!(world.world_event(&EventId::from("evt_z")), Some(&first));
        assert_eq!(world.world_events().map(|entry| entry.id.0.as_str()).collect::<Vec<_>>(), vec!["evt_a", "evt_z"]);
    }

    #[test]
    fn duplicate_or_invalid_world_event_records_are_rejected() {
        let mut world = WorldState { date: Some(date()), ..Default::default() };
        world.add_character(character("chr_a")).unwrap();
        let a = CharacterId::from("chr_a");

        let duplicate_participant = event("evt_duplicate_participant", vec![a.clone(), a.clone()]);
        assert_eq!(world.record_world_event(duplicate_participant), Err(WorldError::DuplicateWorldEventParticipant));

        let missing_participant = event("evt_missing", vec![CharacterId::from("chr_missing")]);
        assert_eq!(world.record_world_event(missing_participant), Err(WorldError::WorldEventParticipantNotFound(CharacterId::from("chr_missing"))));

        let mut future = event("evt_future", vec![a.clone()]);
        future.occurred_on = GameDate::new(21, 1, 1).unwrap();
        assert_eq!(world.record_world_event(future), Err(WorldError::WorldEventAfterWorldDate));

        let mut invalid_severity = event("evt_severity", vec![a.clone()]);
        invalid_severity.severity = Some(0);
        assert_eq!(world.record_world_event(invalid_severity), Err(WorldError::InvalidWorldEventSeverity));

        let valid = event("evt_once", vec![a]);
        world.record_world_event(valid.clone()).unwrap();
        assert_eq!(world.record_world_event(valid), Err(WorldError::WorldEventAlreadyExists(EventId::from("evt_once"))));
        assert_eq!(world.world_events.len(), 1);
    }

    #[test]
    fn world_event_history_survives_participant_removal_and_legacy_saves_load() {
        let mut world = WorldState { date: Some(date()), ..Default::default() };
        world.add_character(character("chr_a")).unwrap();
        let record = event("evt_history", vec![CharacterId::from("chr_a")]);
        world.record_world_event(record.clone()).unwrap();
        world.remove_character(&CharacterId::from("chr_a")).unwrap();
        assert_eq!(world.world_event(&EventId::from("evt_history")), Some(&record));

        let legacy: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(legacy.world_events.is_empty());
    }
}


#[cfg(test)]
mod event_memory_tests {
    use super::*;

    fn date() -> GameDate {
        GameDate::new(20, 1, 1).unwrap()
    }

    fn character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: id.to_owned(),
            birth_date: date(),
            home_village: None,
        }
    }

    fn event(id: &str, participant: &str) -> WorldFactEvent {
        WorldFactEvent {
            id: EventId::from(id),
            kind: WorldFactKind::CharacterBorn,
            participants: vec![CharacterId::from(participant)],
            location: None,
            occurred_on: date(),
            severity: None,
        }
    }

    #[test]
    fn event_memories_are_observer_specific_references_to_one_shared_fact() {
        let mut world = WorldState { date: Some(date()), ..Default::default() };
        for id in ["chr_a", "chr_b", "chr_c"] {
            world.add_character(character(id)).unwrap();
        }
        world.record_world_event(event("evt_birth", "chr_c")).unwrap();

        let a_memory = EventMemory {
            source: EventKnowledgeSource::Witnessed,
            valence: Some(35),
            interpretation: Some("A meaningful event".to_owned()),
        };
        let b_memory = EventMemory {
            source: EventKnowledgeSource::HeardFrom(CharacterId::from("chr_a")),
            valence: Some(-10),
            interpretation: Some("A second-hand account".to_owned()),
        };

        world.record_event_memory(&CharacterId::from("chr_a"), &EventId::from("evt_birth"), a_memory.clone()).unwrap();
        world.record_event_memory(&CharacterId::from("chr_b"), &EventId::from("evt_birth"), b_memory.clone()).unwrap();

        assert_eq!(world.world_events.len(), 1);
        assert_eq!(world.event_memories_of(&CharacterId::from("chr_a")).unwrap(), vec![(EventId::from("evt_birth"), a_memory)]);
        assert_eq!(world.event_memories_of(&CharacterId::from("chr_b")).unwrap(), vec![(EventId::from("evt_birth"), b_memory)]);
    }

    #[test]
    fn event_memory_rejects_missing_references_invalid_valence_and_empty_interpretation() {
        let mut world = WorldState { date: Some(date()), ..Default::default() };
        world.add_character(character("chr_a")).unwrap();
        world.record_world_event(event("evt_birth", "chr_a")).unwrap();

        let memory = EventMemory {
            source: EventKnowledgeSource::Inferred,
            valence: None,
            interpretation: None,
        };
        assert_eq!(
            world.record_event_memory(&CharacterId::from("chr_missing"), &EventId::from("evt_birth"), memory.clone()),
            Err(WorldError::EventMemoryObserverNotFound(CharacterId::from("chr_missing")))
        );
        assert_eq!(
            world.record_event_memory(&CharacterId::from("chr_a"), &EventId::from("evt_missing"), memory.clone()),
            Err(WorldError::EventMemoryEventNotFound(EventId::from("evt_missing")))
        );

        let mut invalid_valence = memory.clone();
        invalid_valence.valence = Some(101);
        assert_eq!(
            world.record_event_memory(&CharacterId::from("chr_a"), &EventId::from("evt_birth"), invalid_valence),
            Err(WorldError::InvalidEventMemoryValence)
        );

        let mut empty_interpretation = memory.clone();
        empty_interpretation.interpretation = Some("  ".to_owned());
        assert_eq!(
            world.record_event_memory(&CharacterId::from("chr_a"), &EventId::from("evt_birth"), empty_interpretation),
            Err(WorldError::EmptyEventMemoryInterpretation)
        );
    }

    #[test]
    fn heard_from_provenance_is_validated_and_observer_removal_cleans_own_memories() {
        let mut world = WorldState { date: Some(date()), ..Default::default() };
        world.add_character(character("chr_a")).unwrap();
        world.add_character(character("chr_b")).unwrap();
        world.record_world_event(event("evt_birth", "chr_b")).unwrap();

        let self_source = EventMemory {
            source: EventKnowledgeSource::HeardFrom(CharacterId::from("chr_a")),
            valence: None,
            interpretation: None,
        };
        assert_eq!(
            world.record_event_memory(&CharacterId::from("chr_a"), &EventId::from("evt_birth"), self_source),
            Err(WorldError::EventMemorySelfSource)
        );

        let missing_source = EventMemory {
            source: EventKnowledgeSource::HeardFrom(CharacterId::from("chr_missing")),
            valence: None,
            interpretation: None,
        };
        assert_eq!(
            world.record_event_memory(&CharacterId::from("chr_a"), &EventId::from("evt_birth"), missing_source),
            Err(WorldError::EventMemorySourceNotFound(CharacterId::from("chr_missing")))
        );

        let valid = EventMemory {
            source: EventKnowledgeSource::Witnessed,
            valence: None,
            interpretation: None,
        };
        world.record_event_memory(&CharacterId::from("chr_a"), &EventId::from("evt_birth"), valid).unwrap();
        world.remove_character(&CharacterId::from("chr_a")).unwrap();
        assert!(!world.event_memories.contains_key(&CharacterId::from("chr_a")));
        assert!(world.world_event(&EventId::from("evt_birth")).is_some());
    }

    #[test]
    fn legacy_world_saves_without_event_memories_remain_loadable() {
        let legacy: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(legacy.event_memories.is_empty());
    }
}


#[cfg(test)]
mod memory_consolidation_graph_tests {
    use super::*;

    fn date(day: u8) -> GameDate { GameDate::new(30, 1, day).unwrap() }

    fn character(id: &str) -> Character {
        Character { id: CharacterId::from(id), name: id.to_owned(), birth_date: date(1), home_village: None }
    }

    fn event(id: &str) -> WorldFactEvent {
        WorldFactEvent {
            id: EventId::from(id),
            kind: WorldFactKind::CharacterBorn,
            participants: vec![CharacterId::from("chr_subject")],
            location: None,
            occurred_on: date(2),
            severity: None,
        }
    }

    fn setup() -> WorldState {
        let mut world = WorldState { date: Some(date(10)), ..WorldState::default() };
        world.add_character(character("chr_observer")).unwrap();
        world.add_character(character("chr_subject")).unwrap();
        for id in ["evt_a", "evt_b", "evt_c"] {
            world.record_world_event(event(id)).unwrap();
            world.record_event_memory(
                &CharacterId::from("chr_observer"),
                &EventId::from(id),
                EventMemory { source: EventKnowledgeSource::Witnessed, valence: None, interpretation: None },
            ).unwrap();
        }
        world
    }

    fn record(id: &str, sources: Vec<MemoryConsolidationSource>, day: u8) -> MemoryConsolidation {
        MemoryConsolidation {
            id: MemoryConsolidationId::from(id),
            observer: CharacterId::from("chr_observer"),
            sources,
            summary: id.to_owned(),
            created_on: date(day),
        }
    }

    #[test]
    fn expansion_walks_nested_records_and_deduplicates_event_references() {
        let mut world = setup();
        let first = record("memc_graph_first", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_a")),
            MemoryConsolidationSource::Event(EventId::from("evt_b")),
        ], 3);
        world.record_memory_consolidation(first.clone()).unwrap();
        let second = record("memc_graph_second", vec![
            MemoryConsolidationSource::Consolidation(first.id.clone()),
            MemoryConsolidationSource::Event(EventId::from("evt_c")),
            MemoryConsolidationSource::Event(EventId::from("evt_a")),
        ], 4);
        world.record_memory_consolidation(second.clone()).unwrap();

        assert_eq!(
            world.expanded_memory_event_sources(&second.observer, &second.id).unwrap(),
            vec![EventId::from("evt_a"), EventId::from("evt_b"), EventId::from("evt_c")],
        );
    }

    #[test]
    fn expansion_preserves_first_seen_order_across_multiple_prior_records() {
        let mut world = setup();
        let first = record("memc_order_first", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_b")),
        ], 3);
        let second = record("memc_order_second", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_a")),
        ], 3);
        world.record_memory_consolidation(first.clone()).unwrap();
        world.record_memory_consolidation(second.clone()).unwrap();
        let root = record("memc_order_root", vec![
            MemoryConsolidationSource::Consolidation(second.id),
            MemoryConsolidationSource::Consolidation(first.id),
            MemoryConsolidationSource::Event(EventId::from("evt_c")),
        ], 4);
        world.record_memory_consolidation(root.clone()).unwrap();

        assert_eq!(
            world.expanded_memory_event_sources(&root.observer, &root.id).unwrap(),
            vec![EventId::from("evt_a"), EventId::from("evt_b"), EventId::from("evt_c")],
        );
    }

    #[test]
    fn expansion_reports_missing_record_and_missing_observer() {
        let world = setup();
        assert_eq!(
            world.expanded_memory_event_sources(
                &CharacterId::from("chr_observer"),
                &MemoryConsolidationId::from("memc_unknown"),
            ),
            Err(WorldError::MemoryConsolidationNotFound(MemoryConsolidationId::from("memc_unknown"))),
        );
        assert_eq!(
            world.expanded_memory_event_sources(
                &CharacterId::from("chr_unknown"),
                &MemoryConsolidationId::from("memc_unknown"),
            ),
            Err(WorldError::CharacterNotFound(CharacterId::from("chr_unknown"))),
        );
    }

    #[test]
    fn reverse_lookup_finds_direct_and_transitive_event_references() {
        let mut world = setup();
        let first = record("memc_reverse_first", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_a")),
        ], 3);
        world.record_memory_consolidation(first.clone()).unwrap();
        let second = record("memc_reverse_second", vec![
            MemoryConsolidationSource::Consolidation(first.id),
            MemoryConsolidationSource::Event(EventId::from("evt_b")),
        ], 4);
        world.record_memory_consolidation(second.clone()).unwrap();

        let matches = world.memory_consolidations_containing_event(
            &CharacterId::from("chr_observer"),
            &EventId::from("evt_a"),
        ).unwrap();
        assert_eq!(matches.iter().map(|record| record.id.clone()).collect::<Vec<_>>(),
            vec![MemoryConsolidationId::from("memc_reverse_first"), MemoryConsolidationId::from("memc_reverse_second")]);
    }

    #[test]
    fn reverse_lookup_returns_empty_for_unreferenced_event() {
        let world = setup();
        assert!(world.memory_consolidations_containing_event(
            &CharacterId::from("chr_observer"),
            &EventId::from("evt_c"),
        ).unwrap().is_empty());
    }

    #[test]
    fn reverse_lookup_validates_observer() {
        let world = setup();
        assert_eq!(
            world.memory_consolidations_containing_event(
                &CharacterId::from("chr_unknown"),
                &EventId::from("evt_a"),
            ),
            Err(WorldError::CharacterNotFound(CharacterId::from("chr_unknown"))),
        );
    }

    #[test]
    fn stats_report_graph_references_without_collapsing_source_records() {
        let mut world = setup();
        let first = record("memc_stats_first", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_a")),
            MemoryConsolidationSource::Event(EventId::from("evt_b")),
        ], 3);
        world.record_memory_consolidation(first.clone()).unwrap();
        let second = record("memc_stats_second", vec![
            MemoryConsolidationSource::Consolidation(first.id),
            MemoryConsolidationSource::Event(EventId::from("evt_c")),
        ], 4);
        world.record_memory_consolidation(second).unwrap();

        assert_eq!(world.memory_consolidation_stats(&CharacterId::from("chr_observer")).unwrap(),
            MemoryConsolidationStats {
                consolidation_count: 2,
                direct_event_references: 3,
                prior_consolidation_references: 1,
                unique_referenced_events: 3,
            });
        assert_eq!(world.event_memories_of(&CharacterId::from("chr_observer")).unwrap().len(), 3);
    }

    #[test]
    fn stats_for_observer_without_consolidations_are_zeroed() {
        let mut world = setup();
        world.add_character(character("chr_empty")).unwrap();
        assert_eq!(world.memory_consolidation_stats(&CharacterId::from("chr_empty")).unwrap(),
            MemoryConsolidationStats::default());
    }

    #[test]
    fn stats_validate_observer_existence() {
        let world = setup();
        assert_eq!(
            world.memory_consolidation_stats(&CharacterId::from("chr_unknown")),
            Err(WorldError::CharacterNotFound(CharacterId::from("chr_unknown"))),
        );
    }

    #[test]
    fn expansion_does_not_mutate_any_persisted_record() {
        let mut world = setup();
        let first = record("memc_immutable_first", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_a")),
        ], 3);
        world.record_memory_consolidation(first.clone()).unwrap();
        let before = world.memory_consolidations.clone();
        let _ = world.expanded_memory_event_sources(&first.observer, &first.id).unwrap();
        assert_eq!(world.memory_consolidations, before);
    }
}

#[cfg(test)]
mod belief_ledger_tests {
    use super::*;

    fn date(day: u8) -> GameDate { GameDate::new(2026, 1, day).unwrap() }

    fn character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: id.to_owned(),
            birth_date: date(1),
            home_village: None,
        }
    }

    fn event(id: &str, day: u8) -> WorldFactEvent {
        WorldFactEvent {
            id: EventId::from(id),
            kind: WorldFactKind::CharacterBorn,
            participants: vec![CharacterId::from("chr_subject")],
            location: None,
            occurred_on: date(day),
            severity: None,
        }
    }

    fn setup() -> WorldState {
        let mut world = WorldState { date: Some(date(10)), ..WorldState::default() };
        for id in ["chr_observer", "chr_source", "chr_subject"] {
            world.add_character(character(id)).unwrap();
        }
        world.record_world_event(event("evt_claim", 2)).unwrap();
        world.record_world_event(event("evt_cause", 3)).unwrap();
        world
    }

    fn belief(id: &str) -> Belief {
        Belief {
            id: BeliefId::from(id),
            observer: CharacterId::from("chr_observer"),
            proposition: Proposition {
                kind: PropositionKind::State,
                subject: BeliefEntity::Character(CharacterId::from("chr_subject")),
                predicate: "works_at".to_owned(),
                object: Some(BeliefValue::Text("the river camp".to_owned())),
                polarity: true,
                magnitude: None,
                time: Some(date(2)),
                causes: vec![EventId::from("evt_cause")],
            },
            confidence: 0.75,
            provenance: BeliefProvenance::Witnessed,
            learned_at: date(4),
            source_event: Some(EventId::from("evt_claim")),
            thread: BeliefThreadStatus::Open,
        }
    }

    #[test]
    fn records_observer_belief_without_changing_shared_world_facts() {
        let mut world = setup();
        let claim = belief("bel_001");
        let events_before = world.world_events.clone();
        assert_eq!(world.record_belief(claim.clone()), Ok(true));
        assert_eq!(world.belief(&claim.observer, &claim.id).unwrap(), Some(&claim));
        assert_eq!(world.world_events, events_before);
    }

    #[test]
    fn identical_belief_retry_is_idempotent() {
        let mut world = setup();
        let claim = belief("bel_retry");
        assert_eq!(world.record_belief(claim.clone()), Ok(true));
        assert_eq!(world.record_belief(claim), Ok(false));
        assert_eq!(world.beliefs_of(&CharacterId::from("chr_observer")).unwrap().len(), 1);
    }

    #[test]
    fn conflicting_observer_local_id_is_rejected() {
        let mut world = setup();
        let original = belief("bel_collision");
        world.record_belief(original.clone()).unwrap();
        let mut changed = original;
        changed.confidence = 0.5;
        assert_eq!(
            world.record_belief(changed),
            Err(WorldError::BeliefAlreadyExists(BeliefId::from("bel_collision"))),
        );
    }

    #[test]
    fn beliefs_are_isolated_between_observers() {
        let mut world = setup();
        let mut other = belief("bel_other");
        other.observer = CharacterId::from("chr_source");
        other.provenance = BeliefProvenance::Inferred;
        world.record_belief(other).unwrap();
        assert!(world.beliefs_of(&CharacterId::from("chr_observer")).unwrap().is_empty());
        assert_eq!(world.beliefs_of(&CharacterId::from("chr_source")).unwrap().len(), 1);
    }

    #[test]
    fn rejects_empty_ids_predicates_and_text_objects() {
        let mut world = setup();
        assert_eq!(world.record_belief(belief("")), Err(WorldError::InvalidBeliefId));

        let mut empty_predicate = belief("bel_empty_predicate");
        empty_predicate.proposition.predicate = "  ".to_owned();
        assert_eq!(world.record_belief(empty_predicate), Err(WorldError::EmptyBeliefPredicate));

        let mut empty_text = belief("bel_empty_text");
        empty_text.proposition.object = Some(BeliefValue::Text(" \t ".to_owned()));
        assert_eq!(world.record_belief(empty_text), Err(WorldError::EmptyBeliefTextValue));
    }

    #[test]
    fn confidence_must_be_finite_and_within_normalized_bounds() {
        let mut world = setup();
        for confidence in [-0.01, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut claim = belief(&format!("bel_invalid_{confidence:?}"));
            claim.confidence = confidence;
            assert_eq!(world.record_belief(claim), Err(WorldError::InvalidBeliefConfidence));
        }
        let mut zero = belief("bel_zero_confidence");
        zero.confidence = 0.0;
        assert_eq!(world.record_belief(zero), Ok(true));
        let mut one = belief("bel_full_confidence");
        one.confidence = 1.0;
        assert_eq!(world.record_belief(one), Ok(true));
    }

    #[test]
    fn observer_and_hearsay_source_must_exist_and_be_distinct() {
        let mut world = setup();
        let mut missing_observer = belief("bel_missing_observer");
        missing_observer.observer = CharacterId::from("chr_missing");
        assert_eq!(
            world.record_belief(missing_observer),
            Err(WorldError::BeliefObserverNotFound(CharacterId::from("chr_missing"))),
        );

        let mut self_source = belief("bel_self_source");
        self_source.provenance = BeliefProvenance::HeardFrom(CharacterId::from("chr_observer"));
        assert_eq!(world.record_belief(self_source), Err(WorldError::BeliefSelfSource));

        let mut missing_source = belief("bel_missing_source");
        missing_source.provenance = BeliefProvenance::HeardFrom(CharacterId::from("chr_missing"));
        assert_eq!(
            world.record_belief(missing_source),
            Err(WorldError::BeliefProvenanceSourceNotFound(CharacterId::from("chr_missing"))),
        );

        let mut hearsay = belief("bel_hearsay");
        hearsay.provenance = BeliefProvenance::HeardFrom(CharacterId::from("chr_source"));
        assert_eq!(world.record_belief(hearsay), Ok(true));
    }

    #[test]
    fn proposition_entity_references_are_validated() {
        let mut world = setup();
        let mut subject = belief("bel_missing_subject");
        subject.proposition.subject = BeliefEntity::Character(CharacterId::from("chr_missing"));
        assert_eq!(
            world.record_belief(subject),
            Err(WorldError::BeliefEntityNotFound(BeliefEntity::Character(CharacterId::from("chr_missing")))),
        );

        let mut object = belief("bel_missing_object");
        object.proposition.object = Some(BeliefValue::Entity(BeliefEntity::Village(VillageId::from("vil_missing"))));
        assert_eq!(
            world.record_belief(object),
            Err(WorldError::BeliefEntityNotFound(BeliefEntity::Village(VillageId::from("vil_missing")))),
        );

        let mut valid_event_subject = belief("bel_event_subject");
        valid_event_subject.proposition.subject = BeliefEntity::Event(EventId::from("evt_claim"));
        assert_eq!(world.record_belief(valid_event_subject), Ok(true));
    }

    #[test]
    fn source_event_must_exist_and_precede_learning_date() {
        let mut world = setup();
        let mut missing = belief("bel_missing_event");
        missing.source_event = Some(EventId::from("evt_missing"));
        assert_eq!(
            world.record_belief(missing),
            Err(WorldError::BeliefSourceEventNotFound(EventId::from("evt_missing"))),
        );

        world.record_world_event(event("evt_future", 8)).unwrap();
        let mut future = belief("bel_future_source");
        future.source_event = Some(EventId::from("evt_future"));
        future.learned_at = date(4);
        assert_eq!(
            world.record_belief(future),
            Err(WorldError::BeliefSourceEventAfterLearnedAt),
        );
    }

    #[test]
    fn causal_event_references_must_exist_be_unique_and_precede_learning() {
        let mut world = setup();
        let mut missing = belief("bel_missing_cause");
        missing.proposition.causes = vec![EventId::from("evt_unknown")];
        assert_eq!(
            world.record_belief(missing),
            Err(WorldError::BeliefCauseNotFound(EventId::from("evt_unknown"))),
        );

        let mut duplicate = belief("bel_duplicate_cause");
        duplicate.proposition.causes = vec![EventId::from("evt_cause"), EventId::from("evt_cause")];
        assert_eq!(world.record_belief(duplicate), Err(WorldError::DuplicateBeliefCause));

        world.record_world_event(event("evt_after_learning", 8)).unwrap();
        let mut future = belief("bel_future_cause");
        future.proposition.causes = vec![EventId::from("evt_after_learning")];
        assert_eq!(
            world.record_belief(future),
            Err(WorldError::BeliefSourceEventAfterLearnedAt),
        );
    }

    #[test]
    fn belief_cannot_be_learned_after_world_date() {
        let mut world = setup();
        let mut future = belief("bel_learned_future");
        future.learned_at = date(11);
        assert_eq!(world.record_belief(future), Err(WorldError::BeliefLearnedAfterWorldDate));
    }

    #[test]
    fn queries_return_stable_id_order_and_match_subject_or_entity_object() {
        let mut world = setup();
        for id in ["bel_z", "bel_a", "bel_m"] {
            world.record_belief(belief(id)).unwrap();
        }
        let all = world.beliefs_of(&CharacterId::from("chr_observer")).unwrap();
        assert_eq!(all.iter().map(|item| item.id.clone()).collect::<Vec<_>>(),
            vec![BeliefId::from("bel_a"), BeliefId::from("bel_m"), BeliefId::from("bel_z")]);

        let about = world.beliefs_about(
            &CharacterId::from("chr_observer"),
            &BeliefEntity::Character(CharacterId::from("chr_subject")),
        ).unwrap();
        assert_eq!(about.len(), 3);
    }

    #[test]
    fn thread_status_changes_are_explicit_and_reject_noops() {
        let mut world = setup();
        let claim = belief("bel_thread");
        world.record_belief(claim.clone()).unwrap();
        assert_eq!(
            world.set_belief_thread_status(&claim.observer, &claim.id, BeliefThreadStatus::Closed),
            Ok(BeliefThreadStatus::Open),
        );
        assert_eq!(
            world.set_belief_thread_status(&claim.observer, &claim.id, BeliefThreadStatus::Closed),
            Err(WorldError::BeliefThreadStatusUnchanged(claim.id.clone())),
        );
        assert_eq!(world.belief(&claim.observer, &claim.id).unwrap().unwrap().thread,
            BeliefThreadStatus::Closed);
    }

    #[test]
    fn missing_belief_thread_update_is_rejected() {
        let mut world = setup();
        assert_eq!(
            world.set_belief_thread_status(
                &CharacterId::from("chr_observer"),
                &BeliefId::from("bel_missing"),
                BeliefThreadStatus::Closed,
            ),
            Err(WorldError::BeliefNotFound(BeliefId::from("bel_missing"))),
        );
    }

    #[test]
    fn removing_observer_removes_own_beliefs_but_preserves_other_observers_claims() {
        let mut world = setup();
        world.record_belief(belief("bel_owner")).unwrap();
        let mut other = belief("bel_other_owner");
        other.observer = CharacterId::from("chr_source");
        other.provenance = BeliefProvenance::Inferred;
        world.record_belief(other).unwrap();

        world.remove_character(&CharacterId::from("chr_observer")).unwrap();
        assert!(!world.beliefs.contains_key(&CharacterId::from("chr_observer")));
        assert_eq!(world.beliefs_of(&CharacterId::from("chr_source")).unwrap().len(), 1);
        assert!(world.world_event(&EventId::from("evt_claim")).is_some());
    }

    #[test]
    fn beliefs_round_trip_through_serialization() {
        let mut world = setup();
        let claim = belief("bel_serde");
        world.record_belief(claim.clone()).unwrap();
        let encoded = serde_json::to_string(&world).unwrap();
        let decoded: WorldState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.belief(&claim.observer, &claim.id).unwrap(), Some(&claim));
    }

    #[test]
    fn legacy_world_without_beliefs_remains_loadable() {
        let legacy: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(legacy.beliefs.is_empty());
    }
    #[test]
    fn observer_local_ids_can_be_reused_by_different_observers() {
        let mut world = setup();
        let shared_id = BeliefId::from("bel_local_namespace");
        let first = belief("bel_local_namespace");
        let mut second = belief("bel_local_namespace");
        second.observer = CharacterId::from("chr_source");
        second.provenance = BeliefProvenance::Inferred;

        assert_eq!(first.id, shared_id);
        assert_eq!(world.record_belief(first), Ok(true));
        assert_eq!(world.record_belief(second), Ok(true));
        assert_eq!(world.beliefs_of(&CharacterId::from("chr_observer")).unwrap().len(), 1);
        assert_eq!(world.beliefs_of(&CharacterId::from("chr_source")).unwrap().len(), 1);
    }

    #[test]
    fn entity_object_is_included_in_beliefs_about_query() {
        let mut world = setup();
        let mut claim = belief("bel_object_target");
        claim.proposition.subject = BeliefEntity::Character(CharacterId::from("chr_observer"));
        claim.proposition.object = Some(BeliefValue::Entity(
            BeliefEntity::Character(CharacterId::from("chr_subject")),
        ));
        world.record_belief(claim).unwrap();

        let matches = world.beliefs_about(
            &CharacterId::from("chr_observer"),
            &BeliefEntity::Character(CharacterId::from("chr_subject")),
        ).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, BeliefId::from("bel_object_target"));
    }

    #[test]
    fn integer_and_boolean_values_are_preserved_as_distinct_types() {
        let mut world = setup();
        let mut integer = belief("bel_integer");
        integer.proposition.object = Some(BeliefValue::Integer(-42));
        world.record_belief(integer.clone()).unwrap();

        let mut boolean = belief("bel_boolean");
        boolean.proposition.object = Some(BeliefValue::Boolean(false));
        world.record_belief(boolean.clone()).unwrap();

        assert_eq!(
            world.belief(&integer.observer, &integer.id).unwrap().unwrap().proposition.object,
            Some(BeliefValue::Integer(-42)),
        );
        assert_eq!(
            world.belief(&boolean.observer, &boolean.id).unwrap().unwrap().proposition.object,
            Some(BeliefValue::Boolean(false)),
        );
    }

    #[test]
    fn all_proposition_categories_are_stored_without_interpreting_them() {
        let mut world = setup();
        let kinds = [
            PropositionKind::Event,
            PropositionKind::State,
            PropositionKind::Relation,
            PropositionKind::Causal,
            PropositionKind::Capability,
            PropositionKind::Invention,
        ];
        for (index, kind) in kinds.into_iter().enumerate() {
            let mut claim = belief(&format!("bel_kind_{index}"));
            claim.proposition.kind = kind;
            claim.proposition.polarity = index % 2 == 0;
            claim.proposition.magnitude = Some(index as i64 - 2);
            world.record_belief(claim.clone()).unwrap();
            assert_eq!(
                world.belief(&claim.observer, &claim.id).unwrap().unwrap().proposition.kind,
                kind,
            );
        }
    }

    #[test]
    fn belief_without_event_provenance_is_valid_when_other_references_are_valid() {
        let mut world = setup();
        let mut claim = belief("bel_no_event_source");
        claim.source_event = None;
        claim.proposition.causes.clear();
        claim.provenance = BeliefProvenance::Inferred;
        assert_eq!(world.record_belief(claim), Ok(true));
    }

    #[test]
    fn belief_date_is_not_compared_to_world_when_world_date_is_uninitialized() {
        let mut world = WorldState::default();
        world.add_character(character("chr_observer")).unwrap();
        world.add_character(character("chr_subject")).unwrap();
        let mut claim = belief("bel_without_world_date");
        claim.proposition.causes.clear();
        claim.source_event = None;
        claim.learned_at = date(9);
        assert_eq!(world.record_belief(claim), Ok(true));
    }

    #[test]
    fn removing_a_referenced_character_preserves_another_observers_claim() {
        let mut world = setup();
        let mut claim = belief("bel_historical_subject");
        claim.observer = CharacterId::from("chr_source");
        claim.provenance = BeliefProvenance::HeardFrom(CharacterId::from("chr_observer"));
        claim.proposition.subject = BeliefEntity::Character(CharacterId::from("chr_subject"));
        world.record_belief(claim.clone()).unwrap();

        world.remove_character(&CharacterId::from("chr_subject")).unwrap();
        assert_eq!(world.belief(&claim.observer, &claim.id).unwrap(), Some(&claim));
        assert!(world.world_event(&EventId::from("evt_claim")).is_some());
    }

    #[test]
    fn closing_thread_preserves_the_claim_and_confidence() {
        let mut world = setup();
        let claim = belief("bel_close_preserve");
        world.record_belief(claim.clone()).unwrap();
        world.set_belief_thread_status(
            &claim.observer,
            &claim.id,
            BeliefThreadStatus::Closed,
        ).unwrap();

        let stored = world.belief(&claim.observer, &claim.id).unwrap().unwrap();
        assert_eq!(stored.proposition, claim.proposition);
        assert_eq!(stored.confidence, claim.confidence);
        assert_eq!(stored.provenance, claim.provenance);
        assert_eq!(stored.thread, BeliefThreadStatus::Closed);
    }

    #[test]
    fn belief_lookup_for_unknown_observer_returns_character_not_found() {
        let world = setup();
        assert_eq!(
            world.beliefs_of(&CharacterId::from("chr_missing")),
            Err(WorldError::CharacterNotFound(CharacterId::from("chr_missing"))),
        );
        assert_eq!(
            world.belief(
                &CharacterId::from("chr_missing"),
                &BeliefId::from("bel_unknown"),
            ),
            Err(WorldError::CharacterNotFound(CharacterId::from("chr_missing"))),
        );
    }

    #[test]
    fn invalid_belief_write_does_not_mutate_existing_ledger() {
        let mut world = setup();
        let valid = belief("bel_atomic_valid");
        world.record_belief(valid.clone()).unwrap();
        let before = world.beliefs.clone();

        let mut invalid = belief("bel_atomic_invalid");
        invalid.proposition.causes = vec![EventId::from("evt_missing")];
        assert_eq!(
            world.record_belief(invalid),
            Err(WorldError::BeliefCauseNotFound(EventId::from("evt_missing"))),
        );
        assert_eq!(world.beliefs, before);
    }

    #[test]
    fn proposition_serialization_preserves_polarity_magnitude_time_and_causes() {
        let mut world = setup();
        let mut claim = belief("bel_proposition_roundtrip");
        claim.proposition.polarity = false;
        claim.proposition.magnitude = Some(-17);
        claim.proposition.time = Some(date(3));
        world.record_belief(claim.clone()).unwrap();

        let encoded = serde_json::to_string(&world).unwrap();
        let decoded: WorldState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.belief(&claim.observer, &claim.id).unwrap(), Some(&claim));
    }

    #[test]
    fn heard_from_provenance_is_preserved_when_source_character_is_removed() {
        let mut world = setup();
        let mut claim = belief("bel_removed_source");
        claim.provenance = BeliefProvenance::HeardFrom(CharacterId::from("chr_source"));
        world.record_belief(claim.clone()).unwrap();

        world.remove_character(&CharacterId::from("chr_source")).unwrap();
        assert_eq!(world.belief(&claim.observer, &claim.id).unwrap(), Some(&claim));
    }

    #[test]
    fn event_and_village_subjects_and_entity_objects_are_supported() {
        let mut world = setup();
        world.add_village(Village {
            id: VillageId::from("vil_belief"),
            name: "Belief Village".to_owned(),
            people: 0,
            tier: VillageTier::Camp,
            status: VillageStatus::Alive,
            founded: 2026,
            culture: None,
            religion: None,
            chief: None,
        }).unwrap();

        let mut event_subject = belief("bel_event_entity_subject");
        event_subject.proposition.subject = BeliefEntity::Event(EventId::from("evt_claim"));
        event_subject.proposition.object = Some(BeliefValue::Entity(
            BeliefEntity::Village(VillageId::from("vil_belief")),
        ));
        world.record_belief(event_subject.clone()).unwrap();

        let mut village_subject = belief("bel_village_entity_subject");
        village_subject.proposition.subject = BeliefEntity::Village(VillageId::from("vil_belief"));
        village_subject.proposition.object = Some(BeliefValue::Entity(
            BeliefEntity::Event(EventId::from("evt_cause")),
        ));
        world.record_belief(village_subject.clone()).unwrap();

        assert_eq!(world.beliefs_about(
            &event_subject.observer,
            &BeliefEntity::Village(VillageId::from("vil_belief")),
        ).unwrap().len(), 2);
    }

    #[test]
    fn missing_event_entity_reference_is_rejected() {
        let mut world = setup();
        let mut claim = belief("bel_missing_event_entity");
        claim.proposition.subject = BeliefEntity::Event(EventId::from("evt_missing"));
        assert_eq!(
            world.record_belief(claim),
            Err(WorldError::BeliefEntityNotFound(BeliefEntity::Event(EventId::from("evt_missing")))),
        );
    }

    #[test]
    fn belief_source_event_and_cause_validation_are_atomic() {
        let mut world = setup();
        let valid = belief("bel_atomic_source_valid");
        world.record_belief(valid).unwrap();
        let before = world.beliefs.clone();

        let mut missing_source = belief("bel_atomic_source_invalid");
        missing_source.source_event = Some(EventId::from("evt_not_recorded"));
        assert_eq!(
            world.record_belief(missing_source),
            Err(WorldError::BeliefSourceEventNotFound(EventId::from("evt_not_recorded"))),
        );
        assert_eq!(world.beliefs, before);
    }

    #[test]
    fn beliefs_about_does_not_return_unrelated_propositions() {
        let mut world = setup();
        let mut claim = belief("bel_subject_only");
        claim.proposition.subject = BeliefEntity::Character(CharacterId::from("chr_subject"));
        claim.proposition.object = Some(BeliefValue::Text("unrelated text".to_owned()));
        world.record_belief(claim).unwrap();

        assert!(world.beliefs_about(
            &CharacterId::from("chr_observer"),
            &BeliefEntity::Character(CharacterId::from("chr_source")),
        ).unwrap().is_empty());
    }

    #[test]
    fn thread_can_be_reopened_without_rewriting_the_proposition() {
        let mut world = setup();
        let claim = belief("bel_reopen");
        world.record_belief(claim.clone()).unwrap();
        world.set_belief_thread_status(&claim.observer, &claim.id, BeliefThreadStatus::Closed).unwrap();
        assert_eq!(
            world.set_belief_thread_status(&claim.observer, &claim.id, BeliefThreadStatus::Open),
            Ok(BeliefThreadStatus::Closed),
        );
        let stored = world.belief(&claim.observer, &claim.id).unwrap().unwrap();
        assert_eq!(stored.proposition, claim.proposition);
        assert_eq!(stored.thread, BeliefThreadStatus::Open);
    }

    #[test]
    fn removing_observer_cleans_only_their_belief_partition() {
        let mut world = setup();
        let first = belief("bel_partition_first");
        let mut second = belief("bel_partition_second");
        second.observer = CharacterId::from("chr_source");
        second.provenance = BeliefProvenance::Inferred;
        world.record_belief(first).unwrap();
        world.record_belief(second.clone()).unwrap();

        world.remove_character(&CharacterId::from("chr_observer")).unwrap();
        assert_eq!(world.beliefs_of(&second.observer).unwrap(), vec![second]);
        assert!(world.beliefs.contains_key(&CharacterId::from("chr_source")));
    }

}


#[cfg(test)]
mod observation_tests {
    use super::*;

    fn date(day: u8) -> GameDate { GameDate::new(2026, 1, day).unwrap() }

    fn character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: id.to_owned(),
            birth_date: date(1),
            home_village: None,
        }
    }

    fn setup() -> WorldState {
        let mut world = WorldState { date: Some(date(10)), ..WorldState::default() };
        for id in ["chr_observer", "chr_source", "chr_subject"] {
            world.add_character(character(id)).unwrap();
        }
        world
    }

    fn observation(id: &str) -> Observation {
        Observation {
            id: ObservationId::from(id),
            observer: CharacterId::from("chr_observer"),
            subject: Some(BeliefEntity::Character(CharacterId::from("chr_subject"))),
            description: "A person crossed the settlement square.".to_owned(),
            channel: ObservationChannel::Visual,
            source: ObservationSource::Direct,
            observed_at: date(4),
        }
    }

    #[test]
    fn records_observer_owned_observation_without_changing_world_truth() {
        let mut world = setup();
        let item = observation("obs_001");
        let characters_before = world.characters.clone();
        let events_before = world.world_events.clone();
        assert_eq!(world.record_observation(item.clone()), Ok(true));
        assert_eq!(world.observation(&item.observer, &item.id).unwrap(), Some(&item));
        assert_eq!(world.characters, characters_before);
        assert_eq!(world.world_events, events_before);
    }

    #[test]
    fn identical_observation_retry_is_idempotent() {
        let mut world = setup();
        let item = observation("obs_retry");
        assert_eq!(world.record_observation(item.clone()), Ok(true));
        assert_eq!(world.record_observation(item), Ok(false));
        assert_eq!(world.observations_of(&CharacterId::from("chr_observer")).unwrap().len(), 1);
    }

    #[test]
    fn conflicting_observer_local_id_is_rejected() {
        let mut world = setup();
        let item = observation("obs_collision");
        world.record_observation(item.clone()).unwrap();
        let mut changed = item;
        changed.description = "A different description.".to_owned();
        assert_eq!(
            world.record_observation(changed),
            Err(WorldError::ObservationAlreadyExists(ObservationId::from("obs_collision"))),
        );
    }

    #[test]
    fn observations_are_isolated_between_observers() {
        let mut world = setup();
        let mut item = observation("obs_other");
        item.observer = CharacterId::from("chr_source");
        item.source = ObservationSource::ReportedFrom(CharacterId::from("chr_observer"));
        world.record_observation(item).unwrap();
        assert!(world.observations_of(&CharacterId::from("chr_observer")).unwrap().is_empty());
        assert_eq!(world.observations_of(&CharacterId::from("chr_source")).unwrap().len(), 1);
    }

    #[test]
    fn rejects_empty_id_and_description() {
        let mut world = setup();
        assert_eq!(world.record_observation(observation("")), Err(WorldError::InvalidObservationId));
        let mut item = observation("obs_empty_description");
        item.description = "  \t ".to_owned();
        assert_eq!(world.record_observation(item), Err(WorldError::EmptyObservationDescription));
    }

    #[test]
    fn observer_and_report_source_must_exist_and_be_distinct() {
        let mut world = setup();
        let mut missing_observer = observation("obs_missing_observer");
        missing_observer.observer = CharacterId::from("chr_missing");
        assert_eq!(
            world.record_observation(missing_observer),
            Err(WorldError::ObservationObserverNotFound(CharacterId::from("chr_missing"))),
        );
        let mut self_source = observation("obs_self_source");
        self_source.source = ObservationSource::ReportedFrom(CharacterId::from("chr_observer"));
        assert_eq!(world.record_observation(self_source), Err(WorldError::ObservationSelfSource));
        let mut missing_source = observation("obs_missing_source");
        missing_source.source = ObservationSource::ReportedFrom(CharacterId::from("chr_missing"));
        assert_eq!(
            world.record_observation(missing_source),
            Err(WorldError::ObservationSourceNotFound(CharacterId::from("chr_missing"))),
        );
    }

    #[test]
    fn subject_references_are_validated() {
        let mut world = setup();
        let mut item = observation("obs_missing_subject");
        item.subject = Some(BeliefEntity::Character(CharacterId::from("chr_missing")));
        assert_eq!(
            world.record_observation(item),
            Err(WorldError::ObservationSubjectNotFound(BeliefEntity::Character(CharacterId::from("chr_missing")))),
        );
        let mut no_subject = observation("obs_no_subject");
        no_subject.subject = None;
        assert_eq!(world.record_observation(no_subject), Ok(true));
    }

    #[test]
    fn observation_cannot_be_dated_after_world_date() {
        let mut world = setup();
        let mut item = observation("obs_future");
        item.observed_at = date(11);
        assert_eq!(world.record_observation(item), Err(WorldError::ObservationAfterWorldDate));
    }

    #[test]
    fn queries_return_stable_id_order_and_filter_subject() {
        let mut world = setup();
        for id in ["obs_z", "obs_a", "obs_m"] {
            world.record_observation(observation(id)).unwrap();
        }
        let all = world.observations_of(&CharacterId::from("chr_observer")).unwrap();
        assert_eq!(
            all.iter().map(|item| item.id.clone()).collect::<Vec<_>>(),
            vec![ObservationId::from("obs_a"), ObservationId::from("obs_m"), ObservationId::from("obs_z")],
        );
        assert_eq!(
            world.observations_about(
                &CharacterId::from("chr_observer"),
                &BeliefEntity::Character(CharacterId::from("chr_subject")),
            ).unwrap().len(),
            3,
        );
    }

    #[test]
    fn observations_round_trip_through_serialization_and_legacy_saves_load() {
        let mut world = setup();
        let item = observation("obs_serde");
        world.record_observation(item.clone()).unwrap();
        let encoded = serde_json::to_string(&world).unwrap();
        let decoded: WorldState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.observation(&item.observer, &item.id).unwrap(), Some(&item));

        let legacy: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(legacy.observations.is_empty());
        assert!(legacy.evidence.is_empty());
        assert!(legacy.belief_revisions.is_empty());
    }

    #[test]
    fn removing_observer_removes_only_their_observations() {
        let mut world = setup();
        world.record_observation(observation("obs_owner")).unwrap();
        let mut other = observation("obs_other_owner");
        other.observer = CharacterId::from("chr_source");
        other.source = ObservationSource::Direct;
        world.record_observation(other.clone()).unwrap();

        world.remove_character(&CharacterId::from("chr_observer")).unwrap();
        assert!(!world.observations.contains_key(&CharacterId::from("chr_observer")));
        assert_eq!(world.observations_of(&other.observer).unwrap(), vec![other]);
    }

    #[test]
    fn observations_about_unknown_observer_returns_character_not_found() {
        let world = setup();
        assert_eq!(
            world.observations_about(
                &CharacterId::from("chr_missing"),
                &BeliefEntity::Character(CharacterId::from("chr_subject")),
            ),
            Err(WorldError::CharacterNotFound(CharacterId::from("chr_missing"))),
        );
    }

    #[test]
    fn failed_observation_write_does_not_mutate_ledger() {
        let mut world = setup();
        world.record_observation(observation("obs_valid")).unwrap();
        let before = world.observations.clone();
        let mut invalid = observation("obs_invalid");
        invalid.description.clear();
        assert_eq!(world.record_observation(invalid), Err(WorldError::EmptyObservationDescription));
        assert_eq!(world.observations, before);
    }

    fn memory_world() -> WorldState {
        let mut world = setup();
        let owner = CharacterId::from("chr_observer");
        let event = EventId::from("evt_square");
        world.record_world_event(WorldFactEvent {
            id: event.clone(),
            kind: WorldFactKind::CharacterMoved,
            participants: vec![CharacterId::from("chr_subject")],
            location: None,
            occurred_on: date(4),
            severity: None,
        }).unwrap();
        world.record_event_memory(&owner, &event, EventMemory {
            source: EventKnowledgeSource::Witnessed,
            valence: None,
            interpretation: None,
        }).unwrap();
        world
    }

    fn citation(id: &str) -> EvidenceLink {
        EvidenceLink {
            observation_id: ObservationId::from(id),
            target: EvidenceTarget::EventMemory(EventId::from("evt_square")),
        }
    }

    fn inferred(owner: &CharacterId) -> Belief {
        Belief {
            id: BeliefId::from("bel_square"),
            observer: owner.clone(),
            proposition: Proposition {
                kind: PropositionKind::State,
                subject: BeliefEntity::Character(CharacterId::from("chr_subject")),
                predicate: "is_near_square".to_owned(),
                object: None,
                polarity: true,
                magnitude: None,
                time: None,
                causes: vec![],
            },
            confidence: 0.5,
            provenance: BeliefProvenance::Inferred,
            learned_at: date(5),
            source_event: None,
            thread: BeliefThreadStatus::Open,
        }
    }

    #[test]
    fn citations_preserve_records_and_resolve_in_stable_order_after_reload() {
        let mut world = memory_world();
        let direct = observation("obs_z");
        let owner = &direct.observer;
        let mut report = observation("obs_a");
        report.source = ObservationSource::ReportedFrom(CharacterId::from("chr_source"));
        report.observed_at = date(5);
        world.record_observation(direct.clone()).unwrap();
        world.record_observation(report.clone()).unwrap();
        let belief = inferred(owner);
        world.record_belief(belief.clone()).unwrap();
        let original: WorldState = serde_json::from_str(&serde_json::to_string(&world).unwrap()).unwrap();
        let memory = citation("obs_z");
        let claim = EvidenceLink {
            observation_id: report.id.clone(),
            target: EvidenceTarget::Belief(belief.id.clone()),
        };
        for link in [memory.clone(), citation("obs_a"), claim.clone()] {
            assert_eq!(world.link_evidence(owner, link.clone()), Ok(true));
            assert_eq!(world.link_evidence(owner, link), Ok(false));
        }
        let encoded = serde_json::to_string(&world).unwrap();
        let restored: WorldState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(restored.evidence_for(owner, &memory.target).unwrap(), vec![&report, &direct]);
        assert_eq!(restored.evidence_for(owner, &claim.target).unwrap(), vec![&report]);
        assert_eq!(
            restored.evidence_targets(owner, &report.id).unwrap(),
            vec![&memory.target, &claim.target],
        );
        assert_eq!(restored.beliefs, original.beliefs);
        assert_eq!(restored.world_events, original.world_events);
        assert_eq!(restored.event_memories, original.event_memories);
        assert_eq!(restored.observations, original.observations);
    }

    #[test]
    fn chronology_rejections_do_not_create_evidence_partitions() {
        let mut world = memory_world();
        let mut early = observation("obs_early");
        let owner = early.observer.clone();
        early.observed_at = date(3);
        early.subject = Some(BeliefEntity::Event(EventId::from("evt_square")));
        assert_eq!(world.record_observation(early.clone()), Err(WorldError::ObservationBeforeEvent));
        assert!(world.observations.is_empty());
        early.subject = None;
        world.record_observation(early).unwrap();
        assert_eq!(world.link_evidence(&owner, citation("obs_early")), Err(WorldError::EvidenceBeforeEvent));

        let mut late = observation("obs_late");
        late.observed_at = date(6);
        world.record_observation(late.clone()).unwrap();
        let belief = inferred(&owner);
        let link = EvidenceLink {
            observation_id: late.id,
            target: EvidenceTarget::Belief(belief.id.clone()),
        };
        assert_eq!(world.link_evidence(&owner, link.clone()), Err(WorldError::BeliefNotFound(belief.id.clone())));
        world.record_belief(belief).unwrap();
        assert_eq!(world.link_evidence(&owner, link), Err(WorldError::EvidenceAfterBelief));
        assert!(world.evidence.is_empty());
    }

    #[test]
    fn shared_ids_cannot_cross_observer_partitions() {
        let mut world = memory_world();
        let mut item = observation("obs_shared");
        let first = item.observer.clone();
        let second = CharacterId::from("chr_source");
        world.record_observation(item.clone()).unwrap();
        let link = citation("obs_shared");
        world.link_evidence(&first, link.clone()).unwrap();
        assert_eq!(world.link_evidence(&second, link.clone()), Err(WorldError::EvidenceObservationNotFound(item.id.clone())));
        item.observer = second.clone();
        item.description = "Another perspective.".to_owned();
        world.record_observation(item.clone()).unwrap();
        assert_eq!(world.link_evidence(&second, link.clone()), Err(WorldError::EvidenceMemoryNotFound(EventId::from("evt_square"))));
        assert!(world.evidence_targets(&second, &item.id).unwrap().is_empty());
        world.record_event_memory(&second, &EventId::from("evt_square"), EventMemory {
            source: EventKnowledgeSource::Inferred,
            valence: None,
            interpretation: None,
        }).unwrap();
        world.link_evidence(&second, link.clone()).unwrap();
        world.remove_character(&first).unwrap();
        assert!(!world.evidence.contains_key(&first));
        assert!(world.evidence_for(&first, &link.target).is_err());
        assert_eq!(world.evidence_for(&second, &link.target).unwrap(), vec![&item]);
    }

    fn review_world() -> (WorldState, CharacterId, BeliefId) {
        let mut world = setup();
        let owner = CharacterId::from("chr_observer");
        let belief = inferred(&owner);
        let id = belief.id.clone();
        world.record_belief(belief).unwrap();
        for (name, day) in [("early", 4), ("initial", 5), ("seen", 6), ("report", 7), ("later", 8)] {
            let mut item = observation(name);
            item.observed_at = date(day);
            if name == "report" {
                item.source = ObservationSource::ReportedFrom(CharacterId::from("chr_source"));
            }
            world.record_observation(item).unwrap();
        }
        (world, owner, id)
    }

    fn review(version: u64, signal: &str, day: u8, kind: RevisionKind, confidence: f32) -> BeliefRevision {
        BeliefRevision {
            expected_version: version,
            observation_id: ObservationId::from(signal),
            reviewed_at: date(day),
            kind,
            confidence,
        }
    }

    #[test]
    fn review_history_tracks_position_without_rewriting_acquisition() {
        let (mut world, owner, id) = review_world();
        let original = inferred(&owner);
        let initial = BeliefPosition::from(&original);
        assert_eq!(world.belief_position(&owner, &id), Ok(initial));
        assert_eq!(world.belief_position_on(&owner, &id, date(4)), Ok(None));
        let first = review(0, "seen", 6, RevisionKind::Reinforce, 0.9);
        let second = review(1, "report", 8, RevisionKind::Weaken, 0.2);
        let third = review(2, "later", 8, RevisionKind::Reverse, 0.8);
        for request in [first.clone(), second, third] {
            assert_eq!(world.revise_belief(&owner, &id, request), Ok(true));
        }
        assert_eq!(world.revise_belief(&owner, &id, first), Ok(false));
        assert_eq!(world.belief(&owner, &id), Ok(Some(&original)));
        assert_eq!(world.belief_position_on(&owner, &id, date(5)), Ok(Some(initial)));
        let stronger = BeliefPosition { polarity: true, confidence: 0.9 };
        assert_eq!(world.belief_position_on(&owner, &id, date(7)), Ok(Some(stronger)));
        let reversed = BeliefPosition { polarity: false, confidence: 0.8 };
        assert_eq!(world.belief_position_on(&owner, &id, date(8)), Ok(Some(reversed)));
        assert_eq!(world.belief_position(&owner, &id), Ok(reversed));
        let history = world.revision_history(&owner, &id).unwrap();
        assert_eq!(history.len(), 3);
        assert_eq!(history[1].position, BeliefPosition { polarity: true, confidence: 0.2 });
        let signals = world.revision_observations(&owner, &id).unwrap();
        assert_eq!(signals[0].source, ObservationSource::Direct);
        assert_eq!(signals[1].source, ObservationSource::ReportedFrom(CharacterId::from("chr_source")));
        assert!(world.evidence.is_empty());
        assert!(world.world_events.is_empty());
        assert!(world.event_memories.is_empty());
    }

    #[test]
    fn invalid_confidence_and_direction_leave_no_history() {
        let (mut world, owner, id) = review_world();
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 1.1] {
            let request = review(0, "seen", 6, RevisionKind::Reverse, value);
            assert_eq!(world.revise_belief(&owner, &id, request), Err(WorldError::InvalidBeliefConfidence));
        }
        for (kind, value) in [
            (RevisionKind::Reinforce, 0.4),
            (RevisionKind::Reinforce, 0.5),
            (RevisionKind::Weaken, 0.5),
            (RevisionKind::Weaken, 0.6),
        ] {
            let request = review(0, "seen", 6, kind, value);
            assert_eq!(world.revise_belief(&owner, &id, request), Err(WorldError::InvalidRevisionDirection));
        }
        assert!(world.belief_revisions.is_empty());
        let upper = review(0, "seen", 6, RevisionKind::Reinforce, 1.0);
        let lower = review(1, "report", 7, RevisionKind::Weaken, 0.0);
        assert_eq!(world.revise_belief(&owner, &id, upper), Ok(true));
        assert_eq!(world.revise_belief(&owner, &id, lower), Ok(true));
    }

    #[test]
    fn review_validates_dates_and_rejects_stale_or_skipped_versions() {
        let (mut world, owner, id) = review_world();
        let early = review(0, "early", 6, RevisionKind::Reverse, 0.5);
        assert_eq!(world.revise_belief(&owner, &id, early), Err(WorldError::RevisionEvidenceBeforeBelief));
        for day in [5, 11] {
            let request = review(0, "seen", day, RevisionKind::Reverse, 0.5);
            assert_eq!(world.revise_belief(&owner, &id, request), Err(WorldError::InvalidRevisionDate));
        }
        let first = review(0, "seen", 8, RevisionKind::Reverse, 0.5);
        world.revise_belief(&owner, &id, first).unwrap();
        let before = world.belief_revisions.clone();
        for version in [0, 2, u64::MAX] {
            let request = review(version, "report", 8, RevisionKind::Reinforce, 0.6);
            assert_eq!(world.revise_belief(&owner, &id, request), Err(WorldError::RevisionVersionMismatch));
        }
        let late = review(1, "report", 7, RevisionKind::Reverse, 0.5);
        assert_eq!(world.revise_belief(&owner, &id, late), Err(WorldError::InvalidRevisionDate));
        let duplicate = review(1, "seen", 9, RevisionKind::Reverse, 0.5);
        assert_eq!(world.revise_belief(&owner, &id, duplicate), Err(WorldError::RevisionEvidenceAlreadyUsed));
        assert_eq!(world.belief_revisions, before);
    }

    #[test]
    fn acquisition_and_revision_cannot_double_count_same_day_observation() {
        for acquisition_first in [true, false] {
            let (mut world, owner, id) = review_world();
            let request = review(0, "initial", 5, RevisionKind::Weaken, 0.3);
            let link = EvidenceLink {
                observation_id: request.observation_id.clone(),
                target: EvidenceTarget::Belief(id.clone()),
            };
            if acquisition_first {
                world.link_evidence(&owner, link).unwrap();
                assert_eq!(world.revise_belief(&owner, &id, request), Err(WorldError::RevisionEvidenceAlreadyUsed));
                assert!(world.belief_revisions.is_empty());
            } else {
                world.revise_belief(&owner, &id, request).unwrap();
                assert_eq!(world.link_evidence(&owner, link), Err(WorldError::RevisionEvidenceAlreadyUsed));
                assert!(world.evidence.is_empty());
            }
        }
    }

    #[test]
    fn closed_threads_allow_retries_and_resume_after_save_reload() {
        let (mut world, owner, id) = review_world();
        let first = review(0, "seen", 6, RevisionKind::Reverse, 0.7);
        world.revise_belief(&owner, &id, first.clone()).unwrap();
        world.set_belief_thread_status(&owner, &id, BeliefThreadStatus::Closed).unwrap();
        let json = serde_json::to_string(&world).unwrap();
        let mut loaded: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.belief_revisions, world.belief_revisions);
        assert_eq!(loaded.revise_belief(&owner, &id, first), Ok(false));
        let second = review(1, "report", 7, RevisionKind::Reinforce, 0.8);
        assert_eq!(loaded.revise_belief(&owner, &id, second.clone()), Err(WorldError::RevisionThreadClosed));
        loaded.set_belief_thread_status(&owner, &id, BeliefThreadStatus::Open).unwrap();
        assert_eq!(loaded.revise_belief(&owner, &id, second), Ok(true));
        assert_eq!(loaded.belief_position(&owner, &id), Ok(BeliefPosition { polarity: false, confidence: 0.8 }));
        let third = review(2, "later", 8, RevisionKind::Reverse, 0.8);
        assert_eq!(loaded.revise_belief(&owner, &id, third), Ok(true));
        assert!(loaded.belief_position(&owner, &id).unwrap().polarity);
    }

    #[test]
    fn revision_keys_are_observer_local_and_removed_with_owner() {
        let (mut world, owner, id) = review_world();
        let other = CharacterId::from("chr_source");
        let request = review(0, "seen", 6, RevisionKind::Reverse, 0.7);
        assert_eq!(world.revise_belief(&other, &id, request.clone()), Err(WorldError::BeliefNotFound(id.clone())));
        world.record_belief(inferred(&other)).unwrap();
        assert_eq!(world.revise_belief(&other, &id, request.clone()), Err(WorldError::EvidenceObservationNotFound(request.observation_id.clone())));
        let mut own = observation("seen");
        own.observer = other.clone();
        own.observed_at = date(6);
        world.record_observation(own).unwrap();
        world.revise_belief(&owner, &id, request.clone()).unwrap();
        assert!(world.revision_history(&other, &id).unwrap().is_empty());
        world.revise_belief(&other, &id, request).unwrap();
        world.remove_character(&owner).unwrap();
        assert!(!world.belief_revisions.contains_key(&owner));
        assert_eq!(world.belief_position(&owner, &id), Err(WorldError::CharacterNotFound(owner)));
        assert_eq!(world.revision_history(&other, &id).unwrap().len(), 1);
    }
}
