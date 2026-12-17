use chronicles_core::{BeliefThreadStatus, BiologicalNeedKind, HealthCondition, KinshipKind, SocialRelationship, EventMemory};
use chronicles_ids::{BeliefId, CharacterId, EventId, HealthConditionId, MemoryConsolidationId, ObservationId, VillageId};
use chronicles_time::GameDate;

use crate::life_course::LifeCourseEventKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldEvent {
    MaterialBought { buyer: CharacterId, seller: CharacterId, source: chronicles_core::harvest::Source },
    Crafted(chronicles_core::harvest::craft::Crafted),
    Gathered(chronicles_core::harvest::HarvestReceipt),
    SimulationPaused,
    SimulationResumed,
    ResourceOrderApplied(chronicles_core::ResourceReceipt),
    NeedVisitStarted {
        character: CharacterId,
        site: chronicles_core::NeedSite,
    },
    NeedVisitCompleted(chronicles_core::VisitOutcome),
    CharacterPlaced {
        character: CharacterId,
        position: chronicles_core::GroundPoint,
    },
    WalkingRouteChanged {
        character: CharacterId,
        active: bool,
    },
    CharacterStepped {
        character: CharacterId,
        step: chronicles_core::WalkingStep,
    },
    TickAdvanced {
        tick: u64,
    },
    DayAdvanced {
        date: GameDate,
    },
    VillageAdded {
        village: VillageId,
    },
    VillagePopulationChanged {
        village: VillageId,
        previous_people: u64,
        people: u64,
    },
    CharacterMovedToVillage {
        character: CharacterId,
        previous_village: Option<VillageId>,
        village: VillageId,
    },
    ParentageRecorded {
        parent: CharacterId,
        child: CharacterId,
        kind: KinshipKind,
    },
    WorldFactRecorded { event_id: EventId },
    EventMemoryRecorded { observer: CharacterId, event_id: EventId, previous: Option<EventMemory>, memory: EventMemory },
    MemoryConsolidationRecorded { observer: CharacterId, consolidation_id: MemoryConsolidationId, source_count: usize },
    BeliefRecorded { observer: CharacterId, belief_id: BeliefId },
    BeliefRevised {
        observer: CharacterId,
        belief_id: BeliefId,
        observation_id: ObservationId,
        version: u64,
        kind: chronicles_core::RevisionKind,
    },
    EvidenceLinked {
        observer: CharacterId,
        link: chronicles_core::EvidenceLink,
    },
    ObservationRecorded { observer: CharacterId, observation_id: ObservationId },
    BeliefThreadStatusChanged { observer: CharacterId, belief_id: BeliefId, previous: BeliefThreadStatus, status: BeliefThreadStatus },
    SocialRelationshipChanged {
        observer: CharacterId,
        target: CharacterId,
        previous: Option<SocialRelationship>,
        relationship: SocialRelationship,
    },
    CharacterAdded {
        character: CharacterId,
    },
    CharacterBorn {
        character: CharacterId,
        date: GameDate,
    },
    CharacterHealthChanged {
        character: CharacterId,
        health: u8,
    },
    HealthConditionAdded {
        character: CharacterId,
        condition: HealthCondition,
    },
    HealthConditionSeverityChanged {
        character: CharacterId,
        condition_id: HealthConditionId,
        previous_severity: u8,
        severity: u8,
        date: GameDate,
    },
    HealthConditionResolved {
        character: CharacterId,
        condition_id: HealthConditionId,
        date: GameDate,
    },
    BiologicalNeedLevelChanged {
        character: CharacterId,
        kind: BiologicalNeedKind,
        previous_level: u8,
        level: u8,
        date: GameDate,
    },
    CharacterDied {
        character: CharacterId,
        date: GameDate,
    },
    LifeCourseEventScheduled {
        character: CharacterId,
        kind: LifeCourseEventKind,
        date: GameDate,
    },
    LifeCourseEventCancelled {
        character: CharacterId,
        kind: LifeCourseEventKind,
    },
    LifeCourseCheckDue {
        character: CharacterId,
        kind: LifeCourseEventKind,
        scheduled_date: GameDate,
        evaluated_on: GameDate,
    },
    CharacterRemoved {
        character: CharacterId,
    },
}
