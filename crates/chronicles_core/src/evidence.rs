use chronicles_ids::{BeliefId, CharacterId, EventId, ObservationId};
use serde::{Deserialize, Serialize};

use crate::{Observation, WorldError, WorldState};

/// A record owned by the same observer as the cited observation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EvidenceTarget {
    EventMemory(EventId),
    Belief(BeliefId),
}

/// A citation only. Neither endpoint is copied or reinterpreted.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EvidenceLink {
    pub observation_id: ObservationId,
    pub target: EvidenceTarget,
}

impl WorldState {
    /// Cite an observation already held by this observer. A memory citation
    /// follows the event ID even when its subjective annotations are edited.
    pub fn link_evidence(
        &mut self,
        observer: &CharacterId,
        link: EvidenceLink,
    ) -> Result<bool, WorldError> {
        let observation = self
            .observation(observer, &link.observation_id)?
            .ok_or_else(|| WorldError::EvidenceObservationNotFound(link.observation_id.clone()))?;
        match &link.target {
            EvidenceTarget::EventMemory(id) => {
                if !self
                    .event_memories
                    .get(observer)
                    .is_some_and(|memories| memories.contains_key(id))
                {
                    return Err(WorldError::EvidenceMemoryNotFound(id.clone()));
                }
                let event = self
                    .world_event(id)
                    .ok_or_else(|| WorldError::EventMemoryEventNotFound(id.clone()))?;
                if observation.observed_at < event.occurred_on {
                    return Err(WorldError::EvidenceBeforeEvent);
                }
            }
            EvidenceTarget::Belief(id) => {
                let belief = self
                    .belief(observer, id)?
                    .ok_or_else(|| WorldError::BeliefNotFound(id.clone()))?;
                if observation.observed_at > belief.learned_at {
                    return Err(WorldError::EvidenceAfterBelief);
                }
                if self.revision_history(observer, id)?.iter().any(|record| {
                    record.revision.observation_id == link.observation_id
                }) {
                    return Err(WorldError::RevisionEvidenceAlreadyUsed);
                }
            }
        }
        Ok(self.evidence.entry(observer.clone()).or_default().insert(link))
    }

    /// Resolve citations in observation ID order without cloning descriptions.
    pub fn evidence_for(
        &self,
        observer: &CharacterId,
        target: &EvidenceTarget,
    ) -> Result<Vec<&Observation>, WorldError> {
        self.character(observer)?;
        self.evidence
            .get(observer)
            .into_iter()
            .flatten()
            .filter(|link| &link.target == target)
            .map(|link| {
                self.observation(observer, &link.observation_id)?
                    .ok_or_else(|| WorldError::EvidenceObservationNotFound(link.observation_id.clone()))
            })
            .collect()
    }

    /// Reverse lookup in stable target order, restricted to one observer.
    pub fn evidence_targets(
        &self,
        observer: &CharacterId,
        observation_id: &ObservationId,
    ) -> Result<Vec<&EvidenceTarget>, WorldError> {
        self.character(observer)?;
        Ok(self
            .evidence
            .get(observer)
            .into_iter()
            .flatten()
            .filter(|link| &link.observation_id == observation_id)
            .map(|link| &link.target)
            .collect())
    }
}
