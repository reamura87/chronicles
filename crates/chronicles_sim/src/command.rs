use chronicles_core::Character;
use chronicles_ids::CharacterId;

#[derive(Debug, Clone, PartialEq)]
pub enum SimulationCommand {
    Pause,
    Resume,
    AddCharacter(Character),
    BirthCharacter(Character),
    SetCharacterHealth { character: CharacterId, health: u8 },
    KillCharacter(CharacterId),
    RemoveCharacter(CharacterId),
}
