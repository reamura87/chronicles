use chronicles_ids::{CharacterId, VillageId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameDate {
    pub year: i64,
    pub day_of_year: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WorldPosition {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSnapshot {
    pub id: CharacterId,
    pub display_name: String,
    pub home_village: Option<VillageId>,
    pub position: WorldPosition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WorldEvent {
    CharacterBorn { character: CharacterId },
    CharacterDied { character: CharacterId },
    CharacterMoved { character: CharacterId, position: WorldPosition },
}
