use chronicles_ids::{CharacterId, EventId, VillageId};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

/// Closed set of factual event categories currently supported by the Rust simulation.
/// New categories must be deliberately added as their domain contracts are migrated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WorldFactKind {
    CharacterBorn,
    CharacterDied,
    CharacterMoved,
    ParentageEstablished,
    HealthConditionStarted,
    HealthConditionResolved,
    SocialRelationshipChanged,
}

/// One shared world-level fact. Observer-specific interpretation belongs in a
/// future memory layer and must reference this event rather than duplicate it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldFactEvent {
    pub id: EventId,
    pub kind: WorldFactKind,
    pub participants: Vec<CharacterId>,
    pub location: Option<VillageId>,
    pub occurred_on: GameDate,
    /// Descriptive severity only; no automatic appraisal or consequence is implied.
    pub severity: Option<u8>,
}
