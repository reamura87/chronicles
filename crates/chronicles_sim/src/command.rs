use chronicles_core::{Character, HealthCondition};
use chronicles_ids::{CharacterId, HealthConditionId};
use chronicles_time::GameDate;

use crate::life_course::LifeCourseEventKind;

#[derive(Debug, Clone, PartialEq)]
pub enum SimulationCommand {
    Pause,
    Resume,
    AddCharacter(Character),
    BirthCharacter(Character),
    SetCharacterHealth { character: CharacterId, health: u8 },
    AddHealthCondition { character: CharacterId, condition: HealthCondition },
    UpdateHealthConditionSeverity { character: CharacterId, condition_id: HealthConditionId, severity: u8 },
    ResolveHealthCondition { character: CharacterId, condition_id: HealthConditionId },
    KillCharacter(CharacterId),
    ScheduleLifeCourseEvent { date: GameDate, character: CharacterId, kind: LifeCourseEventKind },
    CancelLifeCourseEvent { character: CharacterId, kind: LifeCourseEventKind },
    RemoveCharacter(CharacterId),
}
