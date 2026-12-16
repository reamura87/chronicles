use chronicles_ids::CharacterId;
use chronicles_time::GameDate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldEvent {
    SimulationPaused,
    SimulationResumed,
    TickAdvanced { tick: u64 },
    DayAdvanced { date: GameDate },
    CharacterAdded { character: CharacterId },
    CharacterBorn { character: CharacterId, date: GameDate },
    CharacterHealthChanged { character: CharacterId, health: u8 },
    CharacterDied { character: CharacterId, date: GameDate },
    CharacterRemoved { character: CharacterId },
}
