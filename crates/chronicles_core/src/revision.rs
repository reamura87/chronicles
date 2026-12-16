//! Explicit, observer-local updates. The caller interprets the signal and
//! chooses the new confidence. The core only validates the transition.

use chronicles_ids::{BeliefId, CharacterId, ObservationId};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

use crate::{Belief, BeliefThreadStatus, EvidenceLink, EvidenceTarget, Observation, WorldError, WorldState};

/// Direction is relative to the observer's position immediately before review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevisionKind {
    Reinforce,
    Weaken,
    Reverse,
}

/// The confidence applies to the stated polarity, including after a reversal.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BeliefPosition {
    pub polarity: bool,
    pub confidence: f32,
}

/// A zero-based version identifies one transition within one observer's belief.
/// Persisting the request also permits exact retries after subsequent revisions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeliefRevision {
    pub expected_version: u64,
    pub observation_id: ObservationId,
    pub reviewed_at: GameDate,
    pub kind: RevisionKind,
    pub confidence: f32,
}

/// The validated result is stored to avoid replaying history on every read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevisionRecord {
    pub revision: BeliefRevision,
    pub position: BeliefPosition,
}

impl From<&Belief> for BeliefPosition {
    fn from(belief: &Belief) -> Self {
        Self {
            polarity: belief.proposition.polarity,
            confidence: belief.confidence,
        }
    }
}

impl WorldState {
    fn review_state(
        &self,
        observer: &CharacterId,
        id: &BeliefId,
    ) -> Result<(&Belief, &[RevisionRecord]), WorldError> {
        let belief = self
            .belief(observer, id)?
            .ok_or_else(|| WorldError::BeliefNotFound(id.clone()))?;
        let history = self
            .belief_revisions
            .get(observer)
            .and_then(|by_id| by_id.get(id))
            .map(Vec::as_slice)
            .unwrap_or_default();
        Ok((belief, history))
    }

    /// The acquisition record returned by belief() remains unchanged.
    pub fn revision_history(
        &self,
        observer: &CharacterId,
        id: &BeliefId,
    ) -> Result<&[RevisionRecord], WorldError> {
        Ok(self.review_state(observer, id)?.1)
    }

    /// Current confidence and polarity for use by decision systems.
    pub fn belief_position(
        &self,
        observer: &CharacterId,
        id: &BeliefId,
    ) -> Result<BeliefPosition, WorldError> {
        let (belief, history) = self.review_state(observer, id)?;
        Ok(history.last().map_or_else(|| belief.into(), |last| last.position))
    }

    /// End-of-day view. Same-day reviews are ordered by accepted version.
    pub fn belief_position_on(
        &self,
        observer: &CharacterId,
        id: &BeliefId,
        day: GameDate,
    ) -> Result<Option<BeliefPosition>, WorldError> {
        let (belief, history) = self.review_state(observer, id)?;
        if day < belief.learned_at {
            return Ok(None);
        }
        let count = history.partition_point(|record| record.revision.reviewed_at <= day);
        match history[..count].last() {
            Some(record) => Ok(Some(record.position)),
            None => Ok(Some(belief.into())),
        }
    }

    /// Resolve the original signals, including their sources, in review order.
    pub fn revision_observations(
        &self,
        observer: &CharacterId,
        id: &BeliefId,
    ) -> Result<Vec<&Observation>, WorldError> {
        self.revision_history(observer, id)?
            .iter()
            .map(|record| {
                let source = &record.revision.observation_id;
                self.observation(observer, source)?
                    .ok_or_else(|| WorldError::EvidenceObservationNotFound(source.clone()))
            })
            .collect()
    }

    /// Validate before allocating any observer partition. Exact retries return
    /// false even when the thread was later closed or the position changed.
    pub fn revise_belief(
        &mut self,
        observer: &CharacterId,
        id: &BeliefId,
        revision: BeliefRevision,
    ) -> Result<bool, WorldError> {
        let (belief, history) = self.review_state(observer, id)?;
        let version = usize::try_from(revision.expected_version)
            .map_err(|_| WorldError::RevisionVersionMismatch)?;
        if let Some(record) = history.get(version) {
            return if record.revision == revision {
                Ok(false)
            } else {
                Err(WorldError::RevisionVersionMismatch)
            };
        }
        if version != history.len() {
            return Err(WorldError::RevisionVersionMismatch);
        }
        if belief.thread == BeliefThreadStatus::Closed {
            return Err(WorldError::RevisionThreadClosed);
        }
        let observation = self
            .observation(observer, &revision.observation_id)?
            .ok_or_else(|| WorldError::EvidenceObservationNotFound(revision.observation_id.clone()))?;
        if observation.observed_at < belief.learned_at {
            return Err(WorldError::RevisionEvidenceBeforeBelief);
        }
        if revision.reviewed_at < observation.observed_at
            || history.last().is_some_and(|last| last.revision.reviewed_at > revision.reviewed_at)
            || self.date.is_some_and(|today| revision.reviewed_at > today)
        {
            return Err(WorldError::InvalidRevisionDate);
        }
        if self.evidence.get(observer).is_some_and(|links| {
            links.contains(&EvidenceLink {
                observation_id: revision.observation_id.clone(),
                target: EvidenceTarget::Belief(id.clone()),
            })
        }) || history.iter().any(|record| record.revision.observation_id == revision.observation_id)
        {
            return Err(WorldError::RevisionEvidenceAlreadyUsed);
        }
        if !(0.0..=1.0).contains(&revision.confidence) {
            return Err(WorldError::InvalidBeliefConfidence);
        }
        let previous = history.last().map_or_else(|| BeliefPosition::from(belief), |last| last.position);
        let polarity = match revision.kind {
            RevisionKind::Reinforce if revision.confidence > previous.confidence => previous.polarity,
            RevisionKind::Weaken if revision.confidence < previous.confidence => previous.polarity,
            RevisionKind::Reverse => !previous.polarity,
            _ => return Err(WorldError::InvalidRevisionDirection),
        };
        let position = BeliefPosition {
            polarity,
            confidence: revision.confidence,
        };
        self.belief_revisions
            .entry(observer.clone())
            .or_default()
            .entry(id.clone())
            .or_default()
            .push(RevisionRecord { revision, position });
        Ok(true)
    }
}
