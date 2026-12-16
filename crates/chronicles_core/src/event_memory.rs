use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// How an observer acquired knowledge of a shared world event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKnowledgeSource {
    /// The observer witnessed the event directly.
    Witnessed,
    /// The observer learned about the event from another character.
    HeardFrom(CharacterId),
    /// The observer inferred the event from available evidence.
    Inferred,
}

/// One observer's subjective memory pointer to a shared world event.
///
/// This stores provenance and optional subjective annotations only. It does not
/// calculate salience, appraisal, distortion, memory strength, or decay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventMemory {
    pub source: EventKnowledgeSource,
    /// Optional subjective valence on a signed -100..=100 scale.
    pub valence: Option<i8>,
    /// Optional concise interpretation retained by this observer.
    pub interpretation: Option<String>,
}
