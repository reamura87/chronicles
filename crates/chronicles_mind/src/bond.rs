//! Directed bonds: how one person feels about another. Every change
//! saturates, harm outweighs kindness, and repetition wears thin.
use crate::act::Act;
use crate::lang::Bi;
use crate::rules::SoulRules;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kin {
    Parent,
    Child,
    Sibling,
    Spouse,
    Grandparent,
    Grandchild,
    ParentInLaw,
    ChildInLaw,
}

impl Kin {
    pub fn name(self, female: bool) -> Bi {
        match (self, female) {
            (Kin::Parent, true) => Bi::new("mother", "ibu"),
            (Kin::Parent, false) => Bi::new("father", "ayah"),
            (Kin::Child, true) => Bi::new("daughter", "anak perempuan"),
            (Kin::Child, false) => Bi::new("son", "anak laki-laki"),
            (Kin::Sibling, true) => Bi::new("sister", "saudari"),
            (Kin::Sibling, false) => Bi::new("brother", "saudara"),
            (Kin::Spouse, true) => Bi::new("wife", "istri"),
            (Kin::Spouse, false) => Bi::new("husband", "suami"),
            (Kin::Grandparent, true) => Bi::new("grandmother", "nenek"),
            (Kin::Grandparent, false) => Bi::new("grandfather", "kakek"),
            (Kin::Grandchild, _) => Bi::new("grandchild", "cucu"),
            (Kin::ParentInLaw, true) => Bi::new("mother-in-law", "ibu mertua"),
            (Kin::ParentInLaw, false) => Bi::new("father-in-law", "ayah mertua"),
            (Kin::ChildInLaw, true) => Bi::new("daughter-in-law", "menantu perempuan"),
            (Kin::ChildInLaw, false) => Bi::new("son-in-law", "menantu laki-laki"),
        }
    }

    /// How close the tie is, used to weigh harm done to kin.
    pub fn closeness(self) -> f32 {
        match self {
            Kin::Child | Kin::Spouse => 1.0,
            Kin::Parent => 0.9,
            Kin::Sibling => 0.75,
            Kin::Grandchild => 0.7,
            Kin::Grandparent => 0.6,
            Kin::ParentInLaw | Kin::ChildInLaw => 0.45,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum Romance {
    #[default]
    None,
    Interested,
    Courting,
    Betrothed,
    Married,
    Spurned,
    Estranged,
}

/// What two have promised each other as friends. Feelings come and go under
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum Friendship {
    #[default]
    None,
    Friend,
    Close,
}

impl Friendship {
    pub fn is_none(&self) -> bool {
        *self == Friendship::None
    }
}

impl Romance {
    /// More than a wish.
    pub fn couple(&self) -> bool {
        matches!(self, Self::Courting | Self::Betrothed | Self::Married)
    }

    pub fn is_none(&self) -> bool {
        *self == Romance::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Habit {
    pub act: Act,
    pub day: i64,
    pub count: u8,
}

fn is_zero(x: &f32) -> bool {
    *x == 0.0
}

fn is_one(x: &f32) -> bool {
    *x == 1.0
}

fn is_half(x: &f32) -> bool {
    *x == 0.5
}

fn is_unset_day(x: &i64) -> bool {
    *x == i64::MIN / 2
}

/// Most bonds are casual acquaintances whose fields keep their defaults;
/// those are left out of saves and restored from `Default` on load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bond {
    /// Evidence of reliability and of betrayal (Beta counts).
    #[serde(skip_serializing_if = "is_one")]
    pub trust_good: f32,
    #[serde(skip_serializing_if = "is_one")]
    pub trust_bad: f32,
    /// Liking, `[-1, 1]`.
    pub affection: f32,
    /// Esteem for their worth or standing, `[-1, 1]`.
    #[serde(skip_serializing_if = "is_zero")]
    pub respect: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub fear: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub resentment: f32,
    pub familiarity: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub attraction: f32,
    /// Belief that their kind words are meant, `[0, 1]`.
    #[serde(skip_serializing_if = "is_half")]
    pub sincerity: f32,
    /// What I owe them, `[-1, 1]`; negative when they owe me.
    #[serde(skip_serializing_if = "is_zero")]
    pub obligation: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kin: Option<Kin>,
    #[serde(skip_serializing_if = "Romance::is_none")]
    pub romance: Romance,
    #[serde(skip_serializing_if = "Friendship::is_none")]
    pub friendship: Friendship,
    pub last_day: i64,
    pub contact_days: u32,
    #[serde(skip_serializing_if = "is_unset_day")]
    pub talk_day: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub talk_gain: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub habits: Vec<Habit>,
}

impl Default for Bond {
    fn default() -> Self {
        Self {
            trust_good: 1.0,
            trust_bad: 1.0,
            affection: 0.0,
            respect: 0.0,
            fear: 0.0,
            resentment: 0.0,
            familiarity: 0.0,
            attraction: 0.0,
            sincerity: 0.5,
            obligation: 0.0,
            kin: None,
            romance: Romance::None,
            friendship: Friendship::None,
            last_day: i64::MIN / 2,
            contact_days: 0,
            talk_day: i64::MIN / 2,
            talk_gain: 0.0,
            habits: Vec::new(),
        }
    }
}

/// Move `value` toward a bound with diminishing returns near the bound.
pub fn push(value: &mut f32, delta: f32, lo: f32, hi: f32) {
    if delta > 0.0 {
        *value += delta * (hi - *value) / (hi - lo);
    } else {
        *value += delta * (*value - lo) / (hi - lo);
    }
    *value = value.clamp(lo, hi);
}

impl Bond {
    pub fn kin(kin: Kin, affection: f32) -> Self {
        Self {
            kin: Some(kin),
            affection,
            familiarity: 0.9,
            trust_good: 6.0,
            sincerity: 0.8,
            romance: if kin == Kin::Spouse {
                Romance::Married
            } else {
                Romance::None
            },
            ..Self::default()
        }
    }

    pub fn trust(&self) -> f32 {
        self.trust_good / (self.trust_good + self.trust_bad)
    }

    /// Overall regard in `[-1, 1]`.
    pub fn regard(&self) -> f32 {
        (self.affection * 0.5 + self.respect * 0.2 + (self.trust() * 2.0 - 1.0) * 0.3
            - self.resentment * 0.5)
            .clamp(-1.0, 1.0)
    }

    pub fn closeness(&self) -> f32 {
        self.kin
            .map_or(0.0, Kin::closeness)
            .max(self.affection.max(0.0) * self.familiarity)
    }

    /// Evidence that they can be relied on, scaled by how much it mattered.
    pub fn reliable(&mut self, weight: f32) {
        self.trust_good += weight.max(0.0);
    }

    /// Evidence of betrayal; harm weighs `negativity_bias` times as much.
    pub fn betrayed(&mut self, weight: f32, rules: &SoulRules) {
        self.trust_bad += weight.max(0.0) * rules.negativity_bias;
    }

    /// Register meaningful contact; the first contact of a day deepens familiarity.
    pub fn contact(&mut self, day: i64, rules: &SoulRules) {
        if self.last_day != day {
            self.contact_days += 1;
            push(
                &mut self.familiarity,
                rules.familiarity_per_contact_day,
                0.0,
                1.0,
            );
            self.last_day = day;
        }
    }

    /// Affection gained by words alone is capped per day and by familiarity:
    /// people warm to someone over many days, not over many sentences.
    pub fn talk_affection(&mut self, wanted: f32, day: i64, rules: &SoulRules) -> f32 {
        if wanted <= 0.0 {
            push(&mut self.affection, wanted, -1.0, 1.0);
            return wanted;
        }
        if self.talk_day != day {
            self.talk_day = day;
            self.talk_gain = 0.0;
        }
        let room_today = (rules.daily_talk_affection_cap - self.talk_gain).max(0.0);
        let ceiling = self.familiarity * rules.talk_affection_ceiling + rules.talk_affection_floor;
        let room_total = (ceiling - self.affection).max(0.0);
        let granted = wanted.min(room_today).min(room_total);
        self.talk_gain += granted;
        push(&mut self.affection, granted, -1.0, 1.0);
        granted
    }

    /// Effect multiplier for repeating an act: full until the tolerance,
    /// then fading; past twice the tolerance it starts to irritate (negative).
    pub fn habituate(&mut self, act: Act, day: i64, rules: &SoulRules) -> f32 {
        self.habits
            .retain(|h| day - h.day < rules.habit_window_days);
        let count = match self.habits.iter_mut().find(|h| h.act == act) {
            Some(h) => {
                h.count = h.count.saturating_add(1);
                h.day = day;
                h.count
            }
            None => {
                self.habits.push(Habit { act, day, count: 1 });
                1
            }
        } as i32;
        let over = count - rules.habituation_tolerance as i32;
        if over <= 0 {
            1.0
        } else if over as u32 <= rules.habituation_tolerance {
            rules.habituation_keep.powi(over)
        } else {
            -0.3 * (over as f32 - rules.habituation_tolerance as f32).min(3.0)
        }
    }

    pub fn repeats(&self, act: Act) -> u8 {
        self.habits
            .iter()
            .find(|h| h.act == act)
            .map_or(0, |h| h.count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saturation_and_negativity_bias() {
        let rules = SoulRules::default();
        let mut b = Bond::default();
        for _ in 0..100 {
            push(&mut b.affection, 0.3, -1.0, 1.0);
        }
        assert!(b.affection <= 1.0 && b.affection > 0.99);
        let mut c = Bond::default();
        c.reliable(1.0);
        let up = c.trust();
        c.betrayed(1.0, &rules);
        assert!(c.trust() < 0.5 && up > 0.5);
    }

    #[test]
    fn talking_alone_cannot_buy_affection() {
        let rules = SoulRules::default();
        let mut b = Bond::default();
        let mut total = 0.0;
        for _ in 0..50 {
            total += b.talk_affection(0.05, 1, &rules);
        }
        assert!(total <= rules.daily_talk_affection_cap + 1e-6);
        // Even across many days, words without shared days stop at the ceiling.
        for day in 2..200 {
            b.talk_affection(0.05, day, &rules);
        }
        assert!(b.affection <= rules.talk_affection_floor + 1e-3);
    }

    #[test]
    fn repetition_fades_then_irritates() {
        let rules = SoulRules::default();
        let mut b = Bond::default();
        let effects: Vec<f32> = (0..7)
            .map(|_| b.habituate(Act::Compliment, 5, &rules))
            .collect();
        assert_eq!(effects[0], 1.0);
        assert!(effects[3] < 1.0 && effects[3] > 0.0);
        assert!(effects[6] < 0.0);
        // A different day outside the window resets the habit.
        assert_eq!(b.habituate(Act::Compliment, 50, &rules), 1.0);
    }
}
