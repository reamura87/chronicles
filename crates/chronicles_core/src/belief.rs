use chronicles_ids::{BeliefId, CharacterId, EventId, VillageId};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

/// The broad semantic category of an observer-held proposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PropositionKind {
    Event,
    State,
    Relation,
    Causal,
    Capability,
    Invention,
}

/// A typed reference to an entity that can appear in a proposition.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BeliefEntity {
    Character(CharacterId),
    Event(EventId),
    Village(VillageId),
}

/// A deliberately small, serializable value vocabulary for proposition objects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeliefValue {
    Entity(BeliefEntity),
    Text(String),
    Integer(i64),
    Boolean(bool),
}

/// A proposition is a claim held by an observer, not a statement of world truth.
///
/// Predicate text is supplied by the caller. The core validates its presence but
/// does not interpret it or infer consequences from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposition {
    pub kind: PropositionKind,
    pub subject: BeliefEntity,
    pub predicate: String,
    pub object: Option<BeliefValue>,
    pub polarity: bool,
    pub magnitude: Option<i64>,
    pub time: Option<GameDate>,
    pub causes: Vec<EventId>,
}

/// How the observer acquired the belief.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeliefProvenance {
    Witnessed,
    HeardFrom(CharacterId),
    Inferred,
}

/// Whether a question or claim remains open for later review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BeliefThreadStatus {
    Open,
    Closed,
}

/// One observer-specific claim about the world.
///
/// Confidence is a caller-supplied normalized value in [0, 1]. It is stored
/// without Bayesian updates, evidence weighting, or automatic recalculation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Belief {
    pub id: BeliefId,
    pub observer: CharacterId,
    pub proposition: Proposition,
    pub confidence: f32,
    pub provenance: BeliefProvenance,
    pub learned_at: GameDate,
    pub source_event: Option<EventId>,
    pub thread: BeliefThreadStatus,
}
