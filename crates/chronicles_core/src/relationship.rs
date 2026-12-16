use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

/// Beta-distribution evidence for one observer's trust in one target.
/// Both parameters are explicit accumulated evidence; no automatic update rule is implied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustBeta {
    pub alpha: u64,
    pub beta: u64,
}

/// An observer's belief about another character, not an objective reputation score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Impression {
    /// Normalized descriptive dimensions stored as percentage points (0..=100).
    pub warmth: u8,
    pub competence: u8,
    pub honesty: u8,
    pub danger: u8,
    pub confidence: u8,
}

/// Sparse, directed social state: this observer's view of a single target.
/// Every 0..=100 field is a storage scale, not a simulation threshold or update coefficient.
/// Relationships are never mirrored automatically; A→B and B→A are independent records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialRelationship {
    pub trust: TrustBeta,
    pub affection: u8,
    pub fear: u8,
    pub resentment: u8,
    pub dependence: u8,
    pub respect: u8,
    pub perceived_power: u8,
    pub familiarity: u8,
    /// Signed balance: positive means the observer believes they owe the target.
    pub obligation_balance: i16,
    pub romantic_interest: u8,
    pub rationalization: u8,
    pub believed_reciprocity: u8,
    pub bond_strength: u8,
    pub last_interaction: Option<GameDate>,
    pub impression: Option<Impression>,
}

impl SocialRelationship {
    pub(crate) fn has_valid_dimensions(&self) -> bool {
        [
            self.affection, self.fear, self.resentment, self.dependence, self.respect,
            self.perceived_power, self.familiarity, self.romantic_interest,
            self.rationalization, self.believed_reciprocity, self.bond_strength,
        ]
        .into_iter()
        .all(|value| value <= 100)
            && (-100..=100).contains(&self.obligation_balance)
            && self.impression.as_ref().is_none_or(|impression| {
                [
                    impression.warmth, impression.competence, impression.honesty,
                    impression.danger, impression.confidence,
                ]
                .into_iter()
                .all(|value| value <= 100)
            })
    }
}
