use chronicles_core::Character;
use chronicles_ids::CharacterId;
use chronicles_time::GameDate;

use crate::life_course::LifeCourseEventKind;

#[derive(Debug, Clone, PartialEq)]
pub enum SimulationCommand {
    Pause,
    Resume,
    AddCharacter(Character),
    BirthCharacter(Character),
    SetCharacterHealth { character: CharacterId, health: u8 },
    KillCharacter(CharacterId),
    ScheduleLifeCourseEvent { date: GameDate, character: CharacterId, kind: LifeCourseEventKind },
    CancelLifeCourseEvent { character: CharacterId, kind: LifeCourseEventKind },
    RemoveCharacter(CharacterId),
}
