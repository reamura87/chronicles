use chronicles_ids::{CharacterId, ObservationId};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

use crate::BeliefEntity;

/// The sensory channel attributed to an observation.
/// This is descriptive metadata; the core does not simulate sensory range or attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ObservationChannel {
    Visual,
    Auditory,
    Tactile,
    Olfactory,
    Other,
}

/// Whether an observation was directly acquired or reported by another character.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObservationSource {
    Direct,
    ReportedFrom(CharacterId),
}

/// One observer-owned record of a perceived signal.
///
/// The description is a neutral, caller-authored record of what was perceived.
/// It is not a world fact, event memory, or belief, and is never interpreted
/// automatically by the domain core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub id: ObservationId,
    pub observer: CharacterId,
    pub subject: Option<BeliefEntity>,
    pub description: String,
    pub channel: ObservationChannel,
    pub source: ObservationSource,
    pub observed_at: GameDate,
}
