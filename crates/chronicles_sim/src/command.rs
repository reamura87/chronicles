use chronicles_core::Character;
use chronicles_ids::CharacterId;

#[derive(Debug, Clone, PartialEq)]
pub enum SimulationCommand {
    Pause,
    Resume,
    AddCharacter(Character),
    RemoveCharacter(CharacterId),
}
