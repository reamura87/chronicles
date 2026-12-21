//! Soul ruleset v1: every tunable number of the mind lives here.
//!
//! The project forbids silently invented calibration. These values were
//! introduced on 21 December 2026 at the project owner's direct request for
//! living NPCs, and are recorded as a *proposed* calibration in
//! `docs/PROJECT_CONTEXT.md`. Changing any value changes behaviour, so the
//! ruleset is versioned and stored inside every society save.
use serde::{Deserialize, Serialize};

pub const SOUL_RULES_VERSION: u32 = 2;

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
    /// Added in v2: weather and natural disasters.
    #[serde(default)]
    pub nature: NatureRules,
    /// Added in v2: facets, coping and the life story.
    #[serde(default)]
    pub personality: PersonalityRules,
}

/// How weather and disasters reach people. The thresholds marked as
/// references come from published scales; the rest are proposals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NatureRules {
    /// Reference, WMO Beaufort scale: strong breeze (force 6), gale (8),
    /// storm (10) and hurricane force (12), lower bounds in m/s.
    pub wind_strong: f32,
    pub wind_gale: f32,
    pub wind_storm: f32,
    pub wind_hurricane: f32,
    /// Reference, US National Weather Service: 0.15 m of moving water
    /// knocks an adult down and 0.6 m carries a car away. Beyond
    /// `flood_deadly` (a proposal) a flood is at full severity.
    pub flood_wade: f32,
    pub flood_deep: f32,
    pub flood_deadly: f32,
    /// Reference, UK Met Office: an "absolute drought" is 15 days in a
    /// row without measurable rain. The longer marks are proposals.
    pub dry_spell_days: u32,
    pub drought_days: u32,
    pub famine_days: u32,
    /// Rain level above which a day counts as wet.
    pub wet_day_rain: f32,
    /// Share of a food producer's yield lost at full drought, flood and storm.
    pub crop_loss_drought: f32,
    pub crop_loss_flood: f32,
    pub crop_loss_storm: f32,
    /// Daily share of damage to fields and stores that remains.
    pub damage_keep: f32,
    /// How much of a storm or flood a home turns away, by era from the
    /// Paleolithic to the Modern age.
    pub shelter: [f32; 10],
    /// Share of the damage a household avoids when one of its people
    /// spends a part of the day preparing.
    pub preparation: f32,
    /// Danger at which people start to take shelter.
    pub shelter_danger: f32,
    /// Severity at which weather counts as a disaster, and enters house lore.
    pub disaster_severity: f32,
    pub legend_severity: f32,
    /// Fear felt per unit of danger by the most fearful person.
    pub fear_gain: f32,
    /// Fear experience takes away per disaster lived through, and its cap.
    pub seasoning: f32,
    pub seasoning_cap: f32,
    /// Dread learned from a loss, per unit of loss, and its daily fade.
    pub dread_gain: f32,
    pub dread_fade: f32,
    /// Daily chance that someone out in a full-force storm or flood dies.
    pub exposure_death: f32,
    /// Daily chance that someone out in a full-force storm or flood is hurt.
    pub exposure_injury: f32,
    /// Share of the treasury a ruler with full relief law spends on a disaster day.
    pub relief_share: f32,
    /// Legitimacy lost per unit of an unanswered disaster.
    pub blame: f32,
    /// Disasters remembered by the community.
    pub history: usize,
}

impl Default for NatureRules {
    fn default() -> Self {
        Self {
            wind_strong: 10.8,
            wind_gale: 17.2,
            wind_storm: 24.5,
            wind_hurricane: 32.7,
            flood_wade: 0.15,
            flood_deep: 0.6,
            flood_deadly: 1.5,
            dry_spell_days: 15,
            drought_days: 30,
            famine_days: 60,
            wet_day_rain: 0.1,
            crop_loss_drought: 0.8,
            crop_loss_flood: 0.6,
            crop_loss_storm: 0.4,
            damage_keep: 0.93,
            shelter: [0.2, 0.3, 0.35, 0.4, 0.45, 0.5, 0.5, 0.55, 0.65, 0.8],
            preparation: 0.4,
            shelter_danger: 0.2,
            disaster_severity: 0.35,
            legend_severity: 0.7,
            fear_gain: 0.6,
            seasoning: 0.1,
            seasoning_cap: 0.5,
            dread_gain: 0.5,
            dread_fade: 0.004,
            exposure_death: 0.01,
            exposure_injury: 0.15,
            relief_share: 0.2,
            blame: 0.05,
            history: 12,
        }
    }
}

/// Proposals for the deeper layers of personality.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonalityRules {
    /// How far a facet may stray from its factor.
    pub facet_spread: f32,
    /// Facet score that counts as marked, high or low.
    pub marked: f32,
    /// Self-defining moments kept in a life story.
    pub moments: usize,
    /// Years of life that make an adult as composed as experience can.
    pub composure_years: f32,
}

impl Default for PersonalityRules {
    fn default() -> Self {
        Self {
            facet_spread: 0.22,
            marked: 0.72,
            moments: 5,
            composure_years: 60.0,
        }
    }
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
            nature: NatureRules::default(),
            personality: PersonalityRules::default(),
        }
    }
}
