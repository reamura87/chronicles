use chronicles_core::{BiologicalNeedKind, HealthCondition};
use chronicles_ids::{CharacterId, HealthConditionId};
use chronicles_time::GameDate;

use crate::life_course::LifeCourseEventKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldEvent {
    SimulationPaused,
    SimulationResumed,
    TickAdvanced {
        tick: u64,
    },
    DayAdvanced {
        date: GameDate,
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
