//! Soul ruleset v1: every tunable number of the mind lives here.
//!
//! The project forbids silently invented calibration. These values were
//! introduced on 21 December 2026 at the project owner's direct request for
//! living NPCs, and are recorded as a *proposed* calibration in
//! `docs/PROJECT_CONTEXT.md`. Changing any value changes behaviour, so the
//! ruleset is versioned and stored inside every society save.
use serde::{Deserialize, Serialize};

pub const SOUL_RULES_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoulRules {
    pub version: u32,
    /// Harm moves trust this many times harder than an equal kindness.
    pub negativity_bias: f32,
    /// Each repeat of the same social act within the habit window keeps this share of its effect.
    pub habituation_keep: f32,
    /// Repeats of one act tolerated per day before it starts to irritate.
    pub habituation_tolerance: u32,
    /// Days after which the habit counter for an act fully resets.
    pub habit_window_days: i64,
    /// Upper bound of affection that conversation alone can add in one day.
    pub daily_talk_affection_cap: f32,
    /// Familiarity added for the first meaningful contact on a new day.
    pub familiarity_per_contact_day: f32,
    /// Affection cannot exceed `familiarity * ceiling + floor` through talk.
    pub talk_affection_ceiling: f32,
    pub talk_affection_floor: f32,
    /// Conversation patience in abstract units at full energy.
    pub patience: f32,
    /// Non-permanent memories kept per soul before the least salient are folded away.
    pub memory_budget: usize,
    /// Active bonds kept per soul before weak acquaintances are pruned.
    pub bond_budget: usize,
    /// Minimum days a grievance must be brooded on before any physical act.
    pub min_deliberation_days: i64,
    /// Grievance intensity needed before physical revenge is even considered.
    pub physical_revenge_intensity: f32,
    /// Grievances weaker than this fade instead of being acted on.
    pub grievance_floor: f32,
    /// Certainty needed before a heard rumour can drive a response.
    pub certainty_to_act: f32,
    /// Daily fade of an unruminated grievance.
    pub grievance_fade: f32,
    /// Discount applied to every second-hand report.
    pub hearsay_discount: f32,
    /// Chance that two co-located souls exchange a rumour in one slot (scaled by sociability).
    pub gossip_rate: f32,
    /// Age of adulthood for unions and harmful acts. Engine invariant, not culture data.
    pub adult_age: u32,
    pub fertile_from: u32,
    pub fertile_until: u32,
    /// Yearly chance of a birth for a fertile couple that wants children.
    pub yearly_birth_chance: f32,
    /// Mutual attraction needed before courtship starts.
    pub courtship_attraction: f32,
    /// Mutual affection needed before a proposal.
    pub proposal_affection: f32,
    /// Desperation needed before theft is weighed against conscience.
    pub theft_desperation: f32,
    /// Ruler approval below which unrest grows.
    pub unrest_approval: f32,
    /// Daily chance that a scheme member lets something slip, scaled by indiscretion.
    pub scheme_leak: f32,
}

impl Default for SoulRules {
    fn default() -> Self {
        Self {
            version: SOUL_RULES_VERSION,
            negativity_bias: 3.0,
            habituation_keep: 0.55,
            habituation_tolerance: 2,
            habit_window_days: 3,
            daily_talk_affection_cap: 0.06,
            familiarity_per_contact_day: 0.035,
            talk_affection_ceiling: 0.75,
            talk_affection_floor: 0.12,
            patience: 10.0,
            memory_budget: 160,
            bond_budget: 60,
            min_deliberation_days: 4,
            physical_revenge_intensity: 0.72,
            grievance_floor: 0.08,
            certainty_to_act: 0.7,
            grievance_fade: 0.012,
            hearsay_discount: 0.7,
            gossip_rate: 0.35,
            adult_age: 18,
            fertile_from: 18,
            fertile_until: 44,
            yearly_birth_chance: 0.32,
            courtship_attraction: 0.45,
            proposal_affection: 0.62,
            theft_desperation: 0.6,
            unrest_approval: 0.35,
            scheme_leak: 0.03,
        }
    }
}
