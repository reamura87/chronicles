use chronicles_ids::{CharacterId, CultureId, ReligionId, VillageId};
use serde::{Deserialize, Serialize};

/// Settlement development category from the legacy world-file contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VillageTier {
    Camp,
    Hamlet,
    Village,
    Town,
    City,
}

/// A settlement remains in world history after it is razed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VillageStatus {
    Alive,
    Razed,
}

/// Persistent settlement data. `people` counts ordinary residents only;
/// named characters are stored separately in WorldState::characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Village {
    pub id: VillageId,
    pub name: String,
    pub people: u64,
    pub tier: VillageTier,
    pub status: VillageStatus,
    /// Signed world year, allowing settlements founded before year zero.
    pub founded: i64,
    #[serde(default)]
    pub culture: Option<CultureId>,
    #[serde(default)]
    pub religion: Option<ReligionId>,
    #[serde(default)]
    pub chief: Option<CharacterId>,
}

