use chronicles_core::{Belief, BeliefThreadStatus, BiologicalNeedKind, Character, HealthCondition, KinshipKind, SocialRelationship, Village, WorldFactEvent, EventMemory, MemoryConsolidation, Observation};
use chronicles_ids::{BeliefId, CharacterId, EventId, HealthConditionId, VillageId};
use chronicles_time::GameDate;

use crate::life_course::LifeCourseEventKind;

#[derive(Debug, Clone, PartialEq)]
pub enum SimulationCommand {
    Pause,
    Resume,
    AddCharacter(Character),
    AddVillage(Village),
    SetVillagePopulation {
        village: VillageId,
        people: u64,
    },
    MoveCharacterToVillage {
        character: CharacterId,
        village: VillageId,
    },
    RecordParentage {
        parent: CharacterId,
        child: CharacterId,
        kind: KinshipKind,
    },
    RecordWorldEvent(WorldFactEvent),
    RecordEventMemory { observer: CharacterId, event_id: EventId, memory: EventMemory },
    RecordMemoryConsolidation(MemoryConsolidation),
    RecordBelief(Belief),
    ReviseBelief {
        observer: CharacterId,
        belief_id: BeliefId,
        revision: chronicles_core::BeliefRevision,
    },
    ResourceOrder(chronicles_core::ResourceOrder),
    SeekNeeds {
        character: CharacterId,
        known_sites: Vec<chronicles_core::NeedSite>,
        units_per_tick: u32,
    },
    PlaceCharacter {
        character: CharacterId,
        position: chronicles_core::GroundPoint,
    },
    SetWalkingRoute {
        character: CharacterId,
        route: Option<chronicles_core::WalkingRoute>,
    },
    SampleEncounters {
        policy: crate::perception::VisualPolicy,
        barriers: Vec<crate::perception::SightBarrier>,
    },
    ScanVision {
        observer: CharacterId,
        scene: crate::perception::VisualScene,
        policy: crate::perception::VisualPolicy,
        sample: String,
    },
    RecordObservation(Observation),
    LinkEvidence {
        observer: CharacterId,
        link: chronicles_core::EvidenceLink,
    },
    SetBeliefThreadStatus { observer: CharacterId, belief_id: BeliefId, status: BeliefThreadStatus },
    SetSocialRelationship {
        observer: CharacterId,
        target: CharacterId,
        relationship: SocialRelationship,
    },
    BirthCharacter(Character),
    SetCharacterHealth {
        character: CharacterId,
        health: u8,
    },
    AddHealthCondition {
        character: CharacterId,
        condition: HealthCondition,
    },
    UpdateHealthConditionSeverity {
        character: CharacterId,
        condition_id: HealthConditionId,
        severity: u8,
    },
    ResolveHealthCondition {
        character: CharacterId,
        condition_id: HealthConditionId,
    },
    SetBiologicalNeedLevel {
        character: CharacterId,
        kind: BiologicalNeedKind,
        level: u8,
    },
    KillCharacter(CharacterId),
    ScheduleLifeCourseEvent {
        date: GameDate,
        character: CharacterId,
        kind: LifeCourseEventKind,
    },
    CancelLifeCourseEvent {
        character: CharacterId,
        kind: LifeCourseEventKind,
    },
    RemoveCharacter(CharacterId),
}
