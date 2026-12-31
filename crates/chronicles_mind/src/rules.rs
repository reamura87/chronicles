//! Soul ruleset v1: every tunable number of the mind lives here.
//!
//! The project forbids silently invented calibration. These values were
//! introduced on 21 December 2026 at the project owner's direct request for
//! living NPCs, and are recorded as a *proposed* calibration in
//! `docs/PROJECT_CONTEXT.md`. Changing any value changes behaviour, so the
//! ruleset is versioned and stored inside every society save.
use serde::{Deserialize, Serialize};

pub const SOUL_RULES_VERSION: u32 = 3;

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
    /// Whether two men or two women can be a couple. In the game itself a
    /// couple is a man and a woman; whoever builds on it may choose.
    #[serde(default)]
    pub same_sex_couples: bool,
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
    /// Added in v3: every word is remembered and goes on working.
    #[serde(default)]
    pub words: WordRules,
    /// Added in v3: villagers talk to each other, also about the player.
    #[serde(default)]
    pub among: AmongRules,
    /// Added in v3: terrible news, and lies about it.
    #[serde(default)]
    pub news: NewsRules,
    /// Added in v3: wounds, illness, weight, strength and old age.
    #[serde(default)]
    pub body: BodyRules,
}

/// What happens to a body in a day. All proposals. Strength, weight and
/// illness are shares of a whole; a toll is the share of the strength that
/// is lost when it is at its worst.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BodyRules {
    /// Strength below which the legs give way.
    pub faint: f32,
    /// Strength below which somebody may die, and how likely in a day.
    pub deadly: f32,
    pub dies: f32,
    /// The least strength the player is always left with.
    pub spared: f32,
    pub wound_toll: f32,
    pub illness_toll: f32,
    pub hunger_toll: f32,
    pub wasted_toll: f32,
    pub age_toll: f32,
    /// Strength that is gone at once, and fright that stays, for a wound as
    /// deep as can be.
    pub blow: f32,
    pub shock: f32,
    /// Share of that fright left after a day, for the most tender person.
    pub shock_keep: f32,
    /// How much strength can go and come back in a day.
    pub falls: f32,
    pub rises: f32,
    /// How much of a wound closes in a day, and how likely it goes bad.
    pub close: f32,
    pub fester: f32,
    /// Wounds that are kept count of.
    pub wounds: usize,
    /// How much sooner somebody mends who is looked after.
    pub care: f32,
    /// How much sooner a wound closes under a clean dressing.
    pub dressing: f32,
    /// How many days of mending a whole night in a bed is worth.
    pub night: f32,
    /// How much an illness eases in a day once it has turned.
    pub recover: f32,
    /// Chance in a day to fall ill for no reason that shows, from being out
    /// in bad weather, from each ill person in the house, and from those
    /// outside it.
    pub chill: f32,
    pub soaked: f32,
    pub house: f32,
    pub about: f32,
    /// Share of illnesses that stay for months.
    pub wasting: f32,
    /// Chance in a day that a cold goes to the chest of somebody weak.
    pub settles: f32,
    /// Days after an illness for which another one hardly catches.
    pub immune: f32,
    /// How much good food puts on, and how much weight can change in a day.
    pub plenty: f32,
    pub thinner: f32,
    pub fatter: f32,
    /// Weight an illness at its worst, and starving, take in a day.
    pub waste: f32,
    pub starve: f32,
}

impl Default for BodyRules {
    fn default() -> Self {
        Self {
            faint: 0.25,
            deadly: 0.16,
            dies: 0.15,
            spared: 0.16,
            wound_toll: 0.9,
            illness_toll: 1.0,
            hunger_toll: 0.5,
            wasted_toll: 0.35,
            age_toll: 0.35,
            blow: 0.6,
            shock: 0.8,
            shock_keep: 0.95,
            falls: 0.3,
            rises: 0.12,
            close: 0.055,
            fester: 0.05,
            wounds: 6,
            care: 0.6,
            dressing: 0.6,
            night: 1.5,
            recover: 0.11,
            chill: 0.0025,
            soaked: 0.03,
            house: 0.06,
            about: 0.05,
            wasting: 0.012,
            settles: 0.06,
            immune: 45.0,
            plenty: 0.5,
            thinner: 0.02,
            fatter: 0.015,
            waste: 0.06,
            starve: 0.04,
        }
    }
}

/// How remembered words work on a bond. All proposals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WordRules {
    /// Days after which words that hardly touched count a third.
    pub tone_days: f32,
    /// The same for words that went as deep as words can.
    pub tone_deep_days: f32,
    /// How soon the sum of all words fills the scale.
    pub tone_gain: f32,
    /// What the tone of all words before does to how sincere new ones sound.
    pub tone_trust: f32,
    /// Affection a line moves each day it comes to mind, at full depth.
    pub echo: f32,
    /// Share of a line that still works after it came to mind.
    pub echo_keep: f32,
    /// Depth at which a line comes to mind by itself.
    pub echo_from: f32,
    /// How much deeper words cut that break kind ones said before.
    pub broken: f32,
    /// How much less kind words do while cruel ones are still fresh.
    pub doubted: f32,
    /// Familiarity gained by being talked to, for each line.
    pub familiar: f32,
}

impl Default for WordRules {
    fn default() -> Self {
        Self {
            tone_days: 40.0,
            tone_deep_days: 700.0,
            tone_gain: 0.45,
            tone_trust: 0.18,
            echo: 0.012,
            echo_keep: 0.8,
            echo_from: 0.15,
            broken: 0.45,
            doubted: 0.7,
            familiar: 0.0015,
        }
    }
}

/// What terrible news does to people, and what lies about it cost. All
/// proposals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewsRules {
    /// Trust it takes to be believed when somebody dear is said to have died.
    pub believe: f32,
    /// Trust that every lie they know of takes off that.
    pub lied: f32,
    /// Grief and fear at the full blow.
    pub grief: f32,
    pub fear: f32,
    /// Share of them that is left once they know that nothing happened.
    pub relief: f32,
    /// What a lie about somebody dear costs, on top of its being a lie.
    pub lie_affection: f32,
    pub lie_resentment: f32,
    /// Trust gained by whoever brought news that was true.
    pub proved: f32,
    /// Affection for whoever shares their own trouble with them.
    pub shared: f32,
}

impl Default for NewsRules {
    fn default() -> Self {
        Self {
            believe: 0.3,
            lied: 0.2,
            grief: 0.75,
            fear: 0.65,
            relief: 0.2,
            lie_affection: 0.15,
            lie_resentment: 0.25,
            proved: 0.6,
            shared: 0.02,
        }
    }
}

/// What villagers talk about with each other. All proposals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AmongRules {
    /// How much small talk presses, against what is on somebody's mind.
    pub weather: f32,
    pub work: f32,
    /// How much two who love each other want to say so.
    pub love: f32,
    /// Distress in the other one that is noticed.
    pub care_from: f32,
    /// Resentment that is not kept silent.
    pub grudge_from: f32,
    /// How much what somebody did, and what somebody said, wants telling.
    pub news: f32,
    pub tell: f32,
    /// How deep words must have gone to be told on, and for how many days.
    pub tell_from: f32,
    /// The same for kind words, which are told sooner than a wound is shown.
    pub tell_kind: f32,
    /// How much it weighs to tell somebody that the one they love has said
    /// sweet words to another.
    pub tell_love: f32,
    pub tell_days: i64,
    /// Trust and nearness it takes to be told.
    pub trust_to_tell: f32,
    pub near_to_tell: f32,
    /// Share of the hurt that is left when somebody has listened.
    pub relief: f32,
    /// What words said to a friend do to the bond with whoever said them.
    pub hearsay: f32,
    /// Days for which they still want to ask about what they were told.
    pub ask_days: i64,
    /// Lines of each other that villagers keep. The player's are all kept.
    pub keep_lines: usize,
    /// How likely two who love each other are to go a little way hand in
    /// hand after a talk, and for how many seconds of play.
    pub stroll: f32,
    pub stroll_seconds: f32,
}

impl Default for AmongRules {
    fn default() -> Self {
        Self {
            weather: 0.22,
            work: 0.2,
            love: 0.75,
            care_from: 0.4,
            grudge_from: 0.3,
            news: 0.7,
            tell: 1.7,
            tell_from: 0.12,
            tell_kind: 0.03,
            tell_love: 0.5,
            tell_days: 20,
            trust_to_tell: 0.42,
            near_to_tell: 0.18,
            relief: 0.7,
            hearsay: 0.16,
            ask_days: 12,
            keep_lines: 24,
            stroll: 0.75,
            stroll_seconds: 60.0,
        }
    }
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
            same_sex_couples: false,
            theft_desperation: 0.6,
            unrest_approval: 0.35,
            scheme_leak: 0.03,
            nature: NatureRules::default(),
            personality: PersonalityRules::default(),
            words: WordRules::default(),
            among: AmongRules::default(),
            news: NewsRules::default(),
            body: BodyRules::default(),
        }
    }
}
