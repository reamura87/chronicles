//! The body a person lives in: how heavy they are, how much strength they
//! have left, what hurts, and what they are ill with.
//!
//! Harm comes from outside, through [`Society::hurt`], the weather, or an
//! illness that goes round. Each day does the rest: wounds close or fester,
//! an illness rises and falls, food and sickness move the weight, and
//! strength follows all of it. At the end of their strength people faint,
//! and they can die of it. Whoever is nursed recovers sooner.
//!
//! The player lives in a body like everyone else's, with one difference: it
//! brings them to their knees but never kills them. What death means for a
//! player is for the game to decide.
use crate::deed::Deed;
use crate::dialogue::perform::Cue;
use crate::lang::{Bi, Lang};
use crate::person::{Activity, Person};
use crate::personality::Facet;
use crate::rand::{around, clamp01, hash_str, roll};
use crate::rules::{BodyRules, NatureRules};
use crate::society::{DayReport, Event, Society, Witnesses};
use crate::soul::{Emotion, Need};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// Where it hurts. Left and right are the person's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Site {
    Head,
    Chest,
    Belly,
    Back,
    RightArm,
    LeftArm,
    RightLeg,
    LeftLeg,
}

impl Site {
    pub const ALL: [Site; 8] = [
        Site::Head,
        Site::Chest,
        Site::Belly,
        Site::Back,
        Site::RightArm,
        Site::LeftArm,
        Site::RightLeg,
        Site::LeftLeg,
    ];

    pub fn name(self) -> Bi {
        match self {
            Site::Head => Bi::new("head", "kepala"),
            Site::Chest => Bi::new("ribs", "rusuk"),
            Site::Belly => Bi::new("belly", "perut"),
            Site::Back => Bi::new("back", "punggung"),
            Site::RightArm => Bi::new("right arm", "lengan kanan"),
            Site::LeftArm => Bi::new("left arm", "lengan kiri"),
            Site::RightLeg => Bi::new("right leg", "kaki kanan"),
            Site::LeftLeg => Bi::new("left leg", "kaki kiri"),
        }
    }

    /// Share of the body's strength that sits there.
    fn vital(self) -> f32 {
        match self {
            Site::Head | Site::Belly => 1.0,
            Site::Chest => 0.95,
            Site::Back => 0.8,
            Site::RightLeg | Site::LeftLeg => 0.65,
            Site::RightArm | Site::LeftArm => 0.5,
        }
    }
}

/// What did it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Cause {
    Blow,
    Blade,
    Fall,
    Fire,
    /// Swept away and beaten about by water.
    Flood,
    /// Struck by what the wind tore loose.
    Storm,
    Lightning,
}

impl Cause {
    pub const ALL: [Cause; 7] = [
        Cause::Blow,
        Cause::Blade,
        Cause::Fall,
        Cause::Fire,
        Cause::Flood,
        Cause::Storm,
        Cause::Lightning,
    ];

    /// How it came about, said by whoever has the wound.
    pub fn tale(self) -> Bi {
        match self {
            Cause::Blow => Bi::new("I was struck", "aku dipukul"),
            Cause::Blade => Bi::new("I was cut", "kena sabetan pisau"),
            Cause::Fall => Bi::new("I fell", "aku terjatuh"),
            Cause::Fire => Bi::new("I was burned", "terbakar api"),
            Cause::Flood => Bi::new(
                "the flood threw me against something",
                "aku terbentur waktu terseret banjir",
            ),
            Cause::Storm => Bi::new(
                "a branch came down on me in the storm",
                "tertimpa dahan waktu badai",
            ),
            Cause::Lightning => Bi::new("the lightning struck close", "tersambar petir"),
        }
    }

    /// How easily such a wound festers.
    fn dirty(self) -> f32 {
        match self {
            Cause::Fire | Cause::Flood => 1.6,
            Cause::Blade => 1.0,
            Cause::Storm => 0.9,
            Cause::Fall => 0.6,
            Cause::Blow | Cause::Lightning => 0.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wound {
    pub site: Site,
    pub cause: Cause,
    /// How bad it was when it was new, `[0, 1]`.
    pub depth: f32,
    /// How much of it has not healed yet, `[0, 1]`.
    pub open: f32,
    pub day: i64,
    /// Who did it, if somebody did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<CharacterId>,
    /// It has a clean dressing ([`crate::mend`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bound: bool,
}

impl Wound {
    /// A deep impact on a weight-bearing leg. A dressing or splint helps
    /// it mend, but it remains broken until the wound has closed.
    pub fn fracture(&self, rules: &BodyRules) -> bool {
        self.cause == Cause::Fall
            && matches!(self.site, Site::LeftLeg | Site::RightLeg)
            && self.depth >= rules.blow
            && self.open > 0.0
    }

    /// How much it hurts now, `[0, 1]`: the last of it hardly at all.
    pub fn pain(&self) -> f32 {
        clamp01(self.depth) * clamp01(self.open).powf(0.7)
    }
}

/// What a person is ill with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Ailment {
    /// A few bad days.
    Cold,
    /// Fever and a cough from deep down: it can kill.
    LungFever,
    /// A cough that stays for months and eats the body away.
    Wasting,
    /// Fever from a wound that has gone bad.
    WoundFever,
}

impl Ailment {
    pub const ALL: [Ailment; 4] = [
        Ailment::Cold,
        Ailment::LungFever,
        Ailment::Wasting,
        Ailment::WoundFever,
    ];

    pub fn name(self) -> Bi {
        match self {
            Ailment::Cold => Bi::new("a bad cold", "masuk angin dan batuk"),
            Ailment::LungFever => Bi::new("lung fever", "demam paru-paru"),
            Ailment::Wasting => Bi::new("the wasting cough", "batuk menahun"),
            Ailment::WoundFever => Bi::new("wound fever", "demam karena luka"),
        }
    }

    /// How much of it is cough, and how much fever.
    fn signs(self) -> (f32, f32) {
        match self {
            Ailment::Cold => (1.0, 0.45),
            Ailment::LungFever => (1.0, 1.0),
            Ailment::Wasting => (1.1, 0.35),
            Ailment::WoundFever => (0.25, 1.1),
        }
    }

    /// Whether it goes from one person to another.
    fn catching(self) -> bool {
        matches!(self, Ailment::Cold | Ailment::LungFever)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Illness {
    pub kind: Ailment,
    /// How ill they are today, `[0, 1]`.
    pub level: f32,
    /// How ill it makes them at its worst.
    pub peak: f32,
    /// The day it began.
    pub day: i64,
    /// Whether the worst is over.
    #[serde(default)]
    pub turned: bool,
}

/// Local air controls condensation immediately. Only the accumulated
/// heat deficit survives a journey to shelter or a save/load boundary.
/// Both are unit intervals, not measurements of core body temperature.
#[derive(Debug, Default, Copy, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cold {
    pub load: f32,
    pub air: f32,
    /// Once down, even a brief improvement must not put them on their feet.
    pub collapsed: bool,
    /// Game hours spent unconscious without getting warmer.
    pub critical: f32,
}

impl Cold {
    pub fn valid(self) -> bool {
        (0.0..=1.0).contains(&self.load)
            && (0.0..=1.0).contains(&self.air)
            && (0.0..=1.0).contains(&self.critical)
            && (self.collapsed || self.critical == 0.0)
    }

    /// One game hour of full exposure fills one unit. At milder
    /// temperatures the deficit builds more slowly and has a lower ceiling.
    pub fn advance(&mut self, air: f32, exposure: f32, hours: f32) {
        if hours <= 0.0 || !hours.is_finite() || !air.is_finite() || !exposure.is_finite() {
            return;
        }
        self.air = clamp01(air);
        let target = clamp01(exposure);
        self.load = if self.load < target {
            (self.load + hours * exposure).min(target)
        } else {
            (self.load - hours).max(target)
        };
    }

    pub fn hypothermia(self, rules: &NatureRules) -> f32 {
        let onset = rules.disaster_severity;
        clamp01((self.load - onset) / (1.0 - onset).max(f32::EPSILON))
    }

    pub fn shiver(self, rules: &NatureRules) -> f32 {
        if self.collapsed {
            return 0.0;
        }
        let onset = rules.shelter_danger.max(f32::EPSILON);
        let chilled = clamp01(self.load / onset);
        // A spent but conscious character still trembles at the limit.
        chilled / (1.0 + self.hypothermia(rules).powi(2))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    /// From −1, wasted to the bone, over 0 to 1, very stout.
    pub weight: f32,
    /// The weight they return to when life leaves them alone.
    pub build: f32,
    /// Strength left, `[0, 1]`.
    pub vigour: f32,
    pub wounds: Vec<Wound>,
    /// A collapse caused specifically by landing. Saved independently of
    /// the presentation's transient pose, helper and route.
    pub fall: FallState,
    pub illness: Option<Illness>,
    /// Accumulated missing daily portions. Malnutrition can coexist with infection.
    #[serde(default)]
    pub nutrition: Nutrition,
    /// Transient irritation from breathing ash. It cannot start an epidemic.
    pub ash: f32,
    /// Environmental cooling is independent of contagious illnesses.
    pub cold: Cold,
    /// Fright that is still in the body after harm, `[0, 1]`.
    pub shock: f32,
    /// The day they last got over an illness: for a while it does not return.
    pub mended: Option<i64>,
}

/// An untreated critical fall has a finite rescue window. Its remaining
/// fraction advances on world ticks, even if the body isn't being drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum FallState {
    #[default]
    Clear,
    Down,
    Critical(f32),
    Stabilized,
}

impl FallState {
    pub fn valid(self) -> bool {
        match self {
            Self::Critical(left) => (0.0..=1.0).contains(&left),
            _ => true,
        }
    }

    pub fn critical(self) -> bool {
        matches!(self, Self::Critical(_))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Nutrition {
    pub missed: f32,
    pub illness: f32,
    pub onset: i64,
    /// Food found between daily household settlements.
    extra: f32,
}

impl Nutrition {
    pub fn valid(self) -> bool {
        self.missed.is_finite()
            && self.missed >= 0.
            && (0.0..=1.0).contains(&self.illness)
            && (0.0..=1.0).contains(&self.extra)
    }

    pub fn supplement(&mut self, portion: f32) {
        self.extra = clamp01(self.extra + portion);
    }

    /// Use the existing pantry horizon, wasting and recovery rules.
    /// A meal arrests the decline before the body has fully recovered.
    pub fn ration(&mut self, portion: f32, rules: &BodyRules, day: i64) {
        let before = self.illness;
        let fed = clamp01(portion + std::mem::take(&mut self.extra));
        if fed >= 1. {
            self.missed = (self.missed - 1.).max(0.);
            self.illness = (self.illness - rules.recover).max(0.);
        } else {
            let missing = 1. - fed;
            self.missed += missing;
            let exposed = (self.missed - crate::work::STORE_DAYS as f32).clamp(0., missing);
            self.illness = clamp01(self.illness + rules.starve * exposed);
        }
        if self.illness == 0. {
            self.onset = 0;
        } else if before == 0. {
            self.onset = day;
        }
    }
}

impl Default for Body {
    fn default() -> Self {
        Self {
            weight: 0.0,
            build: 0.0,
            vigour: 1.0,
            wounds: Vec::new(),
            fall: FallState::Clear,
            illness: None,
            nutrition: Nutrition::default(),
            ash: 0.0,
            cold: Cold::default(),
            shock: 0.0,
            mended: None,
        }
    }
}

/// How people are built: most in the middle, few very thin or very stout.
pub(crate) fn build(seed: u64, key: u64) -> f32 {
    (2.6 * around(seed, &[0xB0D1, key], 0.52, 0.3) - 1.3).clamp(-0.6, 0.85)
}

/// What the years take: nothing up to fifty, all of it at a hundred.
pub fn frailty(years: f32) -> f32 {
    clamp01((years - 50.0) / 50.0).powf(1.2)
}

impl Body {
    pub fn of(build: f32) -> Self {
        Self {
            weight: build,
            build,
            ..Self::default()
        }
    }

    /// Reversible loss of strength. Warming cannot heal a wound.
    pub fn strength(&self, rules: &crate::rules::SoulRules) -> f32 {
        let cold = self.cold.hypothermia(&rules.nature);
        self.vigour * (1.0 - cold * (1.0 - rules.body.spared))
    }

    /// How much everything together hurts, `[0, 1]`.
    pub fn pain(&self) -> f32 {
        1.0 - self.wounds.iter().map(|w| 1.0 - w.pain()).product::<f32>()
    }

    /// The wound that hurts most.
    pub fn worst(&self) -> Option<&Wound> {
        self.wounds
            .iter()
            .max_by(|a, b| a.pain().total_cmp(&b.pain()))
    }

    /// How ill they are, `[0, 1]`.
    pub fn ill(&self) -> f32 {
        self.infection().max(self.nutrition.illness)
    }

    fn infection(&self) -> f32 {
        self.illness.as_ref().map_or(0.0, |i| i.level)
    }

    /// How much they need a bed and somebody to look after them, `[0, 1]`.
    pub fn need_of_care(&self) -> f32 {
        let weak = clamp01((0.6 - self.vigour) / 0.5);
        clamp01((1.1 * self.ill()).max(0.9 * self.pain()).max(weak))
    }

    /// Whether they have no strength left to stay on their feet.
    pub fn faint(&self, rules: &BodyRules) -> bool {
        self.vigour < rules.faint
    }

    fn wound_load(&self) -> f32 {
        let load = |w: &Wound| w.site.vital() * w.depth * w.open;
        1.0 - self.wounds.iter().map(|w| 1.0 - load(w)).product::<f32>()
    }

    /// The strength they would have if nothing changed any more.
    pub(crate) fn holds(&self, food: f32, years: f32, rules: &BodyRules) -> f32 {
        let starved = clamp01((0.35 - food) / 0.35);
        let wasted = clamp01((-0.45 - self.weight) / 0.55);
        clamp01(
            (1.0 - rules.age_toll * frailty(years))
                * (1.0 - rules.wound_toll * self.wound_load())
                * (1.0 - rules.illness_toll * self.ill().powf(1.3))
                * (1.0 - rules.hunger_toll * starved)
                * (1.0 - rules.wasted_toll * wasted),
        )
    }

    /// Lay a new wound on them, and take the strength it costs at once.
    fn struck(&mut self, wound: Wound, rules: &BodyRules) {
        let deep = wound.depth;
        self.vigour = clamp01(self.vigour - rules.blow * deep * wound.site.vital());
        self.shock = clamp01(self.shock + rules.shock * deep * (1.0 - self.shock));
        self.wounds.push(wound);
        // Old scratches make room: nobody keeps count of them.
        while self.wounds.len() > rules.wounds {
            let least = (0..self.wounds.len())
                .min_by(|&a, &b| self.wounds[a].pain().total_cmp(&self.wounds[b].pain()));
            self.wounds.remove(least.unwrap_or(0));
        }
    }

    /// Fall ill, unless they are ill already with something at least as bad.
    fn sicken(&mut self, kind: Ailment, peak: f32, day: i64) -> bool {
        if self.illness.as_ref().is_some_and(|i| i.peak >= peak) {
            return false;
        }
        let level = self.infection().max(0.12);
        self.illness = Some(Illness {
            kind,
            level,
            peak: clamp01(peak),
            day,
            turned: false,
        });
        true
    }
}

/// How the body shows from outside, all of it `[0, 1]` unless it says so.
/// What the game draws and moves a person by.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Condition {
    pub pain: f32,
    /// Where it hurts most.
    pub site: Option<Site>,
    pub cough: f32,
    pub fever: f32,
    /// How much blood has left the face.
    pub pale: f32,
    /// How worn out the eyes are.
    pub worn: f32,
    /// How little strength is left: they stoop, and walk slowly.
    pub weak: f32,
    pub shock: f32,
    /// Whether their legs give way.
    pub faint: bool,
    pub fall: FallState,
    /// Unhealed share of the worst broken leg, including after splinting.
    pub fracture: f32,
    /// Unconscious until the heat deficit has fallen below onset.
    pub freezing: bool,
    /// From −1 to 1, as [`Body::weight`].
    pub weight: f32,
    /// Years, with the part of the year that has passed.
    pub years: f32,
}

impl Condition {
    /// Whether anything is the matter with them.
    pub fn suffers(&self) -> bool {
        self.pain > 0.08 || self.cough > 0.08 || self.weak > 0.35 || self.shock > 0.15
    }

    /// How much slower than others they walk: at 1 they hardly get along.
    pub fn slow(&self) -> f32 {
        let legs = match self.site {
            Some(Site::LeftLeg | Site::RightLeg) => 1.0,
            Some(Site::Back | Site::Belly) => 0.8,
            Some(_) => 0.35,
            None => 0.0,
        };
        let most = (legs * self.pain)
            .max(self.fracture)
            .max(0.9 * self.weak)
            .max(0.6 * self.fever);
        clamp01(most.max(0.75 * frailty(self.years)))
    }
}

impl Person {
    /// Years, with the part of the year that has passed.
    pub fn years(&self, today: chronicles_time::GameDate) -> f32 {
        let of = |d: chronicles_time::GameDate| {
            (f32::from(d.month) - 1.0) / 12.0 + (f32::from(d.day) - 1.0) / 365.0
        };
        let whole = (today.year - self.birth.year) as f32;
        (whole + of(today) - of(self.birth)).max(0.0)
    }

    /// How a person bears what hurts: the proud and the seasoned in silence.
    pub fn stoic(&self) -> f32 {
        let of = |f: Facet, broad: f32| {
            if self.psyche.formed {
                self.psyche.facet(f)
            } else {
                broad
            }
        };
        let tender = of(Facet::Sentimentality, self.traits.emotionality);
        let anxious = of(Facet::Anxiety, self.traits.emotionality);
        let fearful = of(Facet::Fearfulness, self.traits.emotionality);
        clamp01(1.05 - 0.4 * tender - 0.35 * anxious - 0.35 * fearful)
    }
}

impl Society {
    /// Advance environmental cold on the world clock. At the ordinary faint
    /// reserve the legs give way. The remaining share of one exposure hour
    /// is the window for rescue, even in a storm or a pre-existing cold save.
    /// Return true only on the transition to death.
    pub fn chill(&mut self, who: &CharacterId, air: f32, exposure: f32, hours: f32) -> bool {
        if hours <= 0.0 || !hours.is_finite() || !air.is_finite() || !exposure.is_finite() {
            return false;
        }
        let reserve = clamp01(self.rules.body.faint);
        let onset = self.rules.nature.disaster_severity;
        let Some(person) = self.get_mut(who).filter(|p| p.alive()) else {
            return false;
        };
        let cold = &mut person.body.cold;
        let before = cold.load;
        cold.advance(air, exposure, hours);
        if cold.load <= onset {
            cold.collapsed = false;
            cold.critical = 0.0;
        } else if cold.collapsed {
            if cold.load < before {
                cold.critical = (cold.critical - hours).max(0.0);
            } else {
                // Stalled above onset is still dangerous. A partially
                // protected body must never remain unconscious indefinitely.
                cold.critical = (cold.critical + hours).min(1.0);
                if cold.critical >= reserve {
                    self.die(who, None);
                    return true;
                }
            }
        } else if cold.load >= 1.0 - reserve {
            cold.collapsed = true;
        }
        false
    }

    /// How somebody's body shows from outside.
    pub fn condition(&self, who: &CharacterId) -> Condition {
        let Some(p) = self.get(who) else {
            return Condition::default();
        };
        let rules = &self.rules.body;
        let b = &p.body;
        let pain = b.pain();
        let ill = b.ill();
        let (cough, fever) = b.illness.as_ref().map_or((0.0, 0.0), |i| i.kind.signs());
        let cold = b.cold.hypothermia(&self.rules.nature);
        let weak = clamp01((0.75 - b.vigour) / 0.6).max(cold);
        Condition {
            pain,
            site: b.worst().filter(|w| w.pain() > 0.04).map(|w| w.site),
            cough: clamp01(1.5 * cough * b.infection()).max(b.ash),
            fever: clamp01(1.2 * fever * b.infection()),
            pale: clamp01(0.75 * pain + 0.65 * ill + 0.6 * weak + 0.35 * b.shock),
            worn: clamp01(0.95 * ill + 0.55 * pain + 0.7 * weak + 0.4 * b.shock),
            weak: weak.max(b.ash),
            shock: b.shock,
            faint: (b.faint(rules) || b.cold.collapsed || b.fall != FallState::Clear) && p.alive(),
            fall: b.fall,
            fracture: b
                .wounds
                .iter()
                .filter(|w| w.fracture(rules))
                .map(|w| w.open)
                .fold(0., f32::max),
            freezing: b.cold.collapsed && p.alive(),
            weight: b.weight,
            years: p.years(self.date),
        }
    }

    /// Charge the ordinary local injury once. Above the full-blow threshold
    /// the impact also shocks the whole body. Existing reserves decide
    /// whether the victim stays awake, faints or needs urgent help.
    pub fn land_fall(&mut self, who: &CharacterId, site: Site, depth: f32) {
        if !depth.is_finite() || depth <= 0.0 || !matches!(site, Site::LeftLeg | Site::RightLeg) {
            return;
        }
        let Some(i) = self.idx(who).filter(|&i| self.people[i].alive()) else {
            return;
        };
        let depth = clamp01(depth);
        self.hurt(who, site, depth, Cause::Fall, None, Witnesses::Nearby);
        let rules = &self.rules.body;
        let b = &mut self.people[i].body;
        if depth >= rules.blow {
            b.vigour = clamp01(b.vigour - rules.shock * depth);
        }
        if !b.fall.critical() {
            if b.vigour < rules.deadly {
                b.fall = FallState::Critical(1.0);
            } else if b.faint(rules) {
                b.fall = FallState::Down;
            }
        }
    }

    /// The ordinary daily protection for the player does not postpone an
    /// untreated fatal impact. A helper can stop this before transport.
    pub fn advance_fall(&mut self, who: &CharacterId, elapsed: f32) -> bool {
        if !elapsed.is_finite() || elapsed <= 0.0 {
            return false;
        }
        let Some(p) = self.get_mut(who).filter(|p| p.alive()) else {
            return false;
        };
        let FallState::Critical(left) = &mut p.body.fall else {
            return false;
        };
        *left = (*left - elapsed).max(0.0);
        if *left > 0.0 {
            return false;
        }
        self.die(who, None);
        true
    }

    /// After a nonfatal faint the victim can stand again. The actual
    /// fracture, pain and impediment remain until the leg mends.
    pub fn wake_from_fall(&mut self, who: &CharacterId) {
        let faint = self.rules.body.faint;
        if let Some(p) = self
            .get_mut(who)
            .filter(|p| p.alive() && matches!(p.body.fall, FallState::Down | FallState::Stabilized))
        {
            p.body.fall = FallState::Clear;
            p.body.vigour = p.body.vigour.max(faint);
        }
    }

    /// Continuous contact deepens the same burn. A single incident must not
    /// evict unrelated wounds or create a new story at every clock step.
    pub fn lava_contact(&mut self, who: &CharacterId, dose: f32) -> bool {
        let Some(i) = self.idx(who) else { return false };
        let p = &mut self.people[i];
        if !p.alive() || p.body.vigour <= 0.0 || !dose.is_finite() || dose <= 0.0 {
            return false;
        }
        let mut dose = dose.min(1.0);
        for site in [Site::LeftLeg, Site::RightLeg, Site::Belly] {
            let body = &mut self.people[i].body;
            let existing = body.wounds.iter_mut().find(|w| {
                w.site == site && w.cause == Cause::Fire && w.by.is_none() && w.day == self.day
            });
            if let Some(w) = existing {
                let deep = (1.0 - w.depth * w.open).min(dose);
                w.depth = w.depth * w.open + deep;
                w.open = 1.0;
                let rules = &self.rules.body;
                body.vigour = clamp01(body.vigour - rules.blow * deep * site.vital());
                body.shock = clamp01(body.shock + rules.shock * deep * (1.0 - body.shock));
                dose -= deep;
                if dose <= 0.0 {
                    break;
                }
            } else {
                self.wound(
                    i,
                    Wound {
                        site,
                        cause: Cause::Fire,
                        depth: dose,
                        open: 1.0,
                        day: self.day,
                        by: None,
                        bound: false,
                    },
                );
                break;
            }
        }
        true
    }

    /// Somebody is hurt. When another person did it, it is a deed that they
    /// and whoever saw it remember, and the one who was hurt comes to fear
    /// them. Returns the story id of that deed.
    pub fn hurt(
        &mut self,
        who: &CharacterId,
        site: Site,
        depth: f32,
        cause: Cause,
        by: Option<&CharacterId>,
        witnesses: Witnesses,
    ) -> Option<u64> {
        let i = self.idx(who)?;
        if !self.people[i].alive() || depth <= 0.0 {
            return None;
        }
        let depth = clamp01(depth);
        self.wound(
            i,
            Wound {
                site,
                cause,
                depth,
                open: 1.0,
                day: self.day,
                by: by.cloned(),
                bound: false,
            },
        );
        let doer = by.filter(|d| *d != who)?;
        let story = self.deed(doer, Deed::Assault, Some(who), witnesses, "");
        let p = &mut self.people[i];
        if !p.is_player {
            let tough = p.stoic();
            let bond = p.bond(doer);
            bond.fear = clamp01(bond.fear + (0.35 + 0.5 * depth) * (1.2 - 0.6 * tough));
        }
        Some(story)
    }

    /// The wound itself, and what it does to somebody's feelings.
    pub(crate) fn wound(&mut self, i: usize, wound: Wound) {
        let rules = self.rules.body.clone();
        let day = self.day;
        let p = &mut self.people[i];
        let tough = p.stoic();
        let deep = wound.depth;
        p.needs.add(Need::Safety, -0.5 * deep);
        p.needs.add(Need::Comfort, -0.7 * deep);
        p.needs.add(Need::Rest, -0.4 * deep);
        p.affect.feel(Emotion::Fear, deep * (1.0 - 0.6 * tough));
        p.affect
            .feel(Emotion::Sadness, 0.5 * deep * (1.0 - 0.5 * tough));
        if !p.is_player {
            let (site, tale) = (wound.site.name(), wound.cause.tale());
            p.think(
                day,
                format!("My {} hurts: {}.", site.en, tale.en),
                format!("Sakit sekali {}ku: {}.", site.id, tale.id),
            );
        }
        p.body.struck(wound, &rules);
    }

    /// Somebody falls ill; `peak` is how ill it makes them at its worst.
    pub fn sicken(&mut self, who: &CharacterId, kind: Ailment, peak: f32) -> bool {
        let day = self.day;
        self.get_mut(who)
            .filter(|p| p.alive())
            .is_some_and(|p| p.body.sicken(kind, peak, day))
    }

    /// Everything that ails somebody is over. Their weight stays.
    pub fn heal(&mut self, who: &CharacterId) {
        let day = self.day;
        if let Some(p) = self.get_mut(who) {
            p.body.wounds.clear();
            p.body.fall = FallState::Clear;
            if p.body.illness.take().is_some() {
                p.body.mended = Some(day);
            }
            p.body.vigour = 1.0;
            p.body.nutrition = Nutrition::default();
            p.body.shock = 0.0;
            p.body.ash = 0.0;
        }
    }

    /// The host reports what somebody it moves has had to eat and to sleep,
    /// `[0, 1]` each. It counts for the day that comes to its end next. The
    /// others see to themselves.
    pub fn nourish(&mut self, who: &CharacterId, food: f32, rest: f32) {
        if let Some(p) = self.get_mut(who) {
            p.needs.set(Need::Hunger, food);
            p.needs.set(Need::Rest, rest);
            self.fed.insert(who.clone(), (food, rest));
        }
    }

    /// Somebody looks after a person who lies ill, hurt or in a faint, here
    /// and now. It gives back a little strength and takes some of the fright,
    /// and nobody forgets who it was. More than once a day it is a comfort,
    /// no more. Returns whether there was anything to look after.
    pub fn tend(&mut self, carer: &CharacterId, who: &CharacterId) -> bool {
        let rules = self.rules.body.clone();
        let (Some(c), Some(i)) = (self.idx(carer), self.idx(who)) else {
            return false;
        };
        let fainted =
            self.people[i].body.faint(&rules) || self.people[i].body.fall != FallState::Clear;
        let need = self.people[i].body.need_of_care();
        if c == i || !self.people[c].alive() || !self.people[i].alive() || (need < 0.1 && !fainted)
        {
            return false;
        }
        let day = self.day;
        let deed = if fainted || need > 0.45 {
            Deed::Healing
        } else {
            Deed::Help
        };
        let before = self.people[i].memory.episodes.iter().any(|e| {
            e.day == day && e.actor == *carer && matches!(e.deed, Deed::Healing | Deed::Help)
        });
        let name = self.people[c].name.clone();
        let p = &mut self.people[i];
        p.affect.calm(Emotion::Fear, 0.6);
        p.needs.add(Need::Belonging, 0.1);
        // Repeat aid still saves a life even when the good deed has
        // already been remembered today.
        if p.body.fall != FallState::Clear {
            p.body.fall = FallState::Stabilized;
            p.body.vigour = p.body.vigour.max(rules.faint);
        }
        if before {
            return true;
        }
        p.body.vigour = (p.body.vigour + 0.4 * rules.rises).max((rules.faint + 0.06).min(1.0));
        p.body.shock *= 0.75;
        if !p.is_player && fainted {
            p.think(
                day,
                format!("When I came to, {name} was there."),
                format!("Waktu aku siuman, {name} ada di sampingku."),
            );
        }
        self.deed(carer, deed, Some(who), Witnesses::Nearby, "");
        true
    }

    /// Who somebody would look after today: one of their household, or the
    /// closest friend, whoever needs it most.
    pub(crate) fn ward(&self, i: usize, ailing: &[usize]) -> Option<(usize, f32)> {
        let p = &self.people[i];
        ailing
            .iter()
            .filter(|&&k| k != i && self.people[k].alive())
            .filter_map(|&k| {
                let q = &self.people[k];
                let bond = p.bonds.get(&q.id);
                let near = bond.map_or(0.0, |b| b.closeness().max(0.0));
                let own = q.household == p.household;
                let kin = bond.is_some_and(|b| b.kin.is_some());
                let tie = near + if own { 0.45 } else { 0.0 } + if kin { 0.3 } else { 0.0 };
                (tie > 0.4).then(|| (k, clamp01(tie) * q.body.need_of_care()))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// One day of everybody's body. `worst` is how wet and cold it was today
    /// for whoever was out in it, and `out` who that was.
    pub(crate) fn body_day(&mut self, worst: f32, out: &[u8], report: &mut DayReport) {
        let rules = self.rules.body.clone();
        let (seed, day, today) = (self.seed, self.day, self.date);
        for (who, (food, rest)) in std::mem::take(&mut self.fed) {
            if let Some(p) = self.get_mut(&who) {
                p.needs.set(Need::Hunger, food);
                p.needs.set(Need::Rest, rest);
            }
        }
        let player = self.player.clone();
        let ailing: Vec<usize> = (0..self.people.len())
            .filter(|&i| self.people[i].alive() && self.people[i].body.need_of_care() > 0.2)
            .collect();
        // Who has somebody at their bed today.
        let mut nursed = vec![false; self.people.len()];
        for i in 0..self.people.len() {
            let p = &self.people[i];
            if !p.alive() || p.is_player || p.doing != Activity::Nurse {
                continue;
            }
            if let Some((k, _)) = self.ward(i, &ailing) {
                nursed[k] = true;
                self.nurses(i, k);
            }
        }
        // What goes round: how much of it there is in each house, and outside.
        let mut air = vec![0.0f32; self.households.len()];
        let mut about = 0.0;
        for p in self.people.iter().filter(|p| p.alive()) {
            let Some(x) = p.body.illness.as_ref().filter(|x| x.kind.catching()) else {
                continue;
            };
            about += x.level;
            if let Some(a) = air.get_mut(p.household as usize) {
                *a += x.level;
            }
        }
        let about = about / self.people.len().max(1) as f32;

        let mut dead = Vec::new();
        for (i, (p, nursed)) in self.people.iter_mut().zip(nursed).enumerate() {
            if !p.alive() {
                continue;
            }
            let key = hash_str(&p.id.0);
            let draw = |k: u64| roll(seed, &[0xB0D2, key, day as u64, k]);
            let years = p.years(today);
            let frail = frailty(years);
            let food = p.needs.get(Need::Hunger);
            let tough = p.stoic();
            let care = if nursed { rules.care } else { 0.0 };
            let was = p.body.need_of_care();
            let b = &mut p.body;

            // Wounds close, unless they go bad.
            let closes = rules.close * (0.6 + 0.4 * b.vigour) * (1.0 - 0.5 * frail) * (1.0 + care);
            let mut foul = 0.0f32;
            for w in &mut b.wounds {
                let dressed = if w.bound { rules.dressing } else { 0.0 };
                w.open = (w.open - closes * (1.0 + dressed) / (0.35 + w.depth)).max(0.0);
                let k = 10 + w.site as u64;
                let chance = rules.fester * w.cause.dirty() * w.depth * w.open;
                if draw(k) < chance * (1.0 - 0.5 * care) * (1.0 - 0.8 * dressed) {
                    foul = foul.max(0.45 + 0.5 * w.depth);
                }
            }
            b.wounds.retain(|w| w.open > 0.03);
            if foul > 0.0 {
                b.sicken(Ailment::WoundFever, foul, day);
            }

            // An illness rises to its worst, and turns if there is strength.
            if let Some(x) = &mut b.illness {
                let since = (day - x.day) as f32;
                if x.turned {
                    let well = rules.recover * (0.5 + 0.7 * b.vigour) * (1.0 - 0.45 * frail);
                    x.level -= well
                        * (1.0 + care)
                        * if x.kind == Ailment::Wasting {
                            0.25
                        } else {
                            1.0
                        };
                } else {
                    let speed = if x.kind == Ailment::Wasting {
                        0.06
                    } else {
                        0.42
                    };
                    x.level += (x.peak - x.level) * speed;
                    let days = match x.kind {
                        Ailment::Cold => 2.0,
                        Ailment::LungFever => 5.0,
                        Ailment::WoundFever => 4.0,
                        Ailment::Wasting => 40.0,
                    };
                    let turns = 0.12 + 0.45 * b.vigour + care * 0.25 - 0.08 * frail;
                    if since >= days && draw(2) < turns {
                        x.turned = true;
                    } else if x.kind == Ailment::Cold
                        && since >= days
                        && draw(3) < rules.settles * (1.0 - b.vigour + frail)
                    {
                        // It has gone to the chest.
                        x.kind = Ailment::LungFever;
                        x.peak = 0.65 + 0.3 * draw(4);
                    }
                }
                if x.level < 0.04 {
                    b.illness = None;
                    b.mended = Some(day);
                }
            } else {
                let fresh = b
                    .mended
                    .map_or(0.0, |d| (-((day - d) as f32) / rules.immune).exp());
                let wet = worst * f32::from(out.get(i).copied().unwrap_or(0).min(3)) / 3.0;
                let house = air.get(p.household as usize).copied().unwrap_or(0.0);
                let weak = 1.0 + 1.5 * (1.0 - b.vigour) + 1.2 * frail + 1.5 * (0.4 - food).max(0.0);
                let chance =
                    (rules.chill + rules.soaked * wet + rules.house * house + rules.about * about)
                        * weak
                        * (1.0 - 0.95 * fresh);
                if draw(5) < chance {
                    let (kind, peak) = match draw(6) {
                        x if x < rules.wasting => (Ailment::Wasting, 0.45 + 0.35 * draw(7)),
                        x if x < 0.1 + 0.25 * frail => (Ailment::LungFever, 0.6 + 0.35 * draw(7)),
                        _ => (Ailment::Cold, 0.25 + 0.25 * draw(7)),
                    };
                    b.sicken(kind, peak, day);
                }
            }

            // Weight follows food, and an illness eats it away.
            let ill = b.ill();
            let aim = b.build + rules.plenty * (food - 0.8);
            let towards = (aim - b.weight).clamp(-rules.thinner, rules.fatter);
            let eats = if b
                .illness
                .as_ref()
                .is_some_and(|x| x.kind == Ailment::Wasting)
            {
                0.7
            } else {
                1.0
            };
            let gain = if ill > 0.2 { towards.min(0.0) } else { towards };
            let starves = rules.starve * clamp01((0.25 - food) / 0.25);
            b.weight = (b.weight + gain - rules.waste * eats * ill - starves).clamp(-1.0, 1.0);

            // Strength follows it all: it goes quickly and comes back slowly.
            let holds = b.holds(food, years, &rules);
            let step = if holds < b.vigour {
                rules.falls
            } else {
                rules.rises * (1.0 + care)
            };
            b.vigour += (holds - b.vigour).clamp(-step, step);
            b.shock *= rules.shock_keep - 0.08 * tough;
            if b.shock < 0.02 {
                b.shock = 0.0;
            }

            let (pain, vigour, now) = (b.pain(), b.vigour, b.need_of_care());
            let kind = b.illness.as_ref().map(|x| x.kind);
            p.needs.add(Need::Comfort, -0.25 * now);
            p.needs.add(Need::Rest, -0.2 * now);
            let frets = 1.0 - 0.7 * tough;
            p.affect
                .feel(Emotion::Sadness, 0.25 * frets * pain.max(ill));
            if vigour < 0.35 {
                p.affect.feel(Emotion::Fear, 0.4 * frets);
            }
            let played = p.is_player || player.as_ref() == Some(&p.id);
            if played {
                // It never takes the player's last strength.
                p.body.vigour = p.body.vigour.max(rules.spared);
            }
            if p.is_player {
                continue;
            }
            if was < 0.25 && now >= 0.25 {
                if let Some(kind) = kind {
                    let n = kind.name();
                    p.think(
                        day,
                        format!("It's {}. My whole body aches.", n.en),
                        format!("Aku kena {}. Sekujur badanku pegal.", n.id),
                    );
                }
            }
            if !played && vigour < rules.deadly && draw(8) < rules.dies * (1.0 - 0.5 * care) {
                let by = if p.body.nutrition.illness > p.body.wound_load() {
                    None
                } else {
                    p.body.worst().and_then(|w| w.by.clone())
                };
                dead.push((p.id.clone(), by));
            }
        }
        for (who, by) in dead {
            // Whoever dealt the wound they die of has killed them.
            let fatal = by.filter(|k| *k != who);
            let events = self.die(&who, fatal);
            report.events.extend(events);
        }
        self.trembles();
    }

    /// `i` sits with `k` today: both of them remember it.
    fn nurses(&mut self, i: usize, k: usize) {
        let day = self.day;
        let (carer, patient) = (self.people[i].id.clone(), self.people[k].id.clone());
        let name = self.people[i].name.clone();
        let q = &mut self.people[k];
        q.needs.add(Need::Belonging, 0.15);
        q.affect.feel(Emotion::Gratitude, 0.15);
        q.affect.calm(Emotion::Fear, 0.8);
        if !q.is_player {
            let bond = q.bond(&carer);
            crate::bond::push(&mut bond.affection, 0.012, -1.0, 1.0);
            crate::bond::push(&mut bond.obligation, 0.02, 0.0, 1.0);
            if day % 3 == 0 {
                q.think(
                    day,
                    format!("{name} sat with me all day. I won't forget it."),
                    format!("Seharian {name} menungguiku. Aku tidak akan lupa."),
                );
            }
        }
        let grave = self.people[k].body.need_of_care();
        let p = &mut self.people[i];
        p.affect
            .feel(Emotion::Fear, 0.2 * grave * (0.4 + p.traits.emotionality));
        p.needs.add(Need::Purpose, 0.08);
        p.needs.add(Need::Rest, -0.1);
        let bond = p.bond(&patient);
        crate::bond::push(&mut bond.affection, 0.006, -1.0, 1.0);
    }

    /// Fright that stays in the body feeds the fear of whoever caused it.
    fn trembles(&mut self) {
        for p in self.people.iter_mut().filter(|p| p.alive() && !p.is_player) {
            if p.body.shock > 0.05 {
                let shaken = p.body.shock * (1.0 - 0.5 * p.stoic());
                p.affect.feel(Emotion::Fear, 0.35 * shaken);
                p.needs.add(Need::Safety, -0.1 * shaken);
            }
        }
    }

    /// Reported once a day for whoever fell ill, got over it, or fainted.
    pub(crate) fn body_events(&self, before: &[(bool, bool)], report: &mut DayReport) {
        for (p, (ill, faint)) in self.people.iter().zip(before) {
            if !p.alive() {
                continue;
            }
            let now = p.body.illness.is_some() || p.body.nutrition.illness > 0.;
            if now != *ill {
                report.events.push(Event::Sickness {
                    who: p.id.clone(),
                    began: now,
                });
            }
            if p.body.faint(&self.rules.body) && !faint {
                report.events.push(Event::Collapsed { who: p.id.clone() });
            }
        }
    }

    /// Who is ill now, and who has no strength to stand.
    pub(crate) fn body_marks(&self) -> Vec<(bool, bool)> {
        self.people
            .iter()
            .map(|p| {
                (
                    p.body.illness.is_some() || p.body.nutrition.illness > 0.,
                    p.body.faint(&self.rules.body),
                )
            })
            .collect()
    }
}

/// The face somebody has whose body gives them no peace, and how strongly it
/// shows; `None` when nothing is the matter. People bear the same thing
/// differently, and nobody bears it the same way all day: `draw`, in
/// `[0, 1)`, picks among the ways that are this person's.
pub fn shows(p: &Person, draw: f32) -> Option<(Cue, f32)> {
    let b = &p.body;
    let (pain, ill, shock) = (b.pain(), b.ill(), b.shock);
    let weak = clamp01((0.75 - b.vigour) / 0.6);
    let most = pain.max(ill).max(0.9 * shock).max(0.8 * weak);
    if most < 0.1 {
        return None;
    }
    let tough = p.stoic();
    let soft = (1.0 - tough).powf(1.5);
    let done = b.wounds.iter().any(|w| w.by.is_some() && w.open > 0.4);
    let ways = [
        (Cue::Pain, 1.4 * pain * (1.15 - 0.5 * tough)),
        (Cue::Determined, 1.1 * pain * tough),
        (Cue::Cry, 1.5 * (0.8 * pain + 0.7 * shock) * soft),
        (Cue::Afraid, 1.2 * shock * (1.0 - 0.6 * tough)),
        (Cue::Sad, 0.35 * (ill + pain) + 0.3 * shock),
        (Cue::Tired, 1.3 * ill + 0.8 * weak),
        (
            Cue::Angry,
            if done {
                0.6 * pain * (1.0 - p.traits.agreeableness)
            } else {
                0.0
            },
        ),
    ];
    let sum: f32 = ways.iter().map(|w| w.1).sum();
    let mut left = clamp01(draw) * sum;
    let mut cue = Cue::Tired;
    for (c, w) in ways {
        cue = c;
        left -= w;
        if left <= 0.0 && w > 0.0 {
            break;
        }
    }
    // What they hold back shows less, but not much less.
    let held = 1.0 - 0.3 * tough;
    Some((cue, clamp01((0.28 + 0.75 * most) * held).max(0.2)))
}

/// How somebody would describe what ails them, in their own words; `None`
/// when nothing does. Asked again, with another `turn`, they put it otherwise.
pub fn complaint(society: &Society, p: &Person, lang: Lang, turn: usize) -> Option<String> {
    let b = &p.body;
    let day = society.day;
    let since = |from: i64| match (day - from, lang) {
        (..=0, Lang::En) => "since today".to_owned(),
        (..=0, Lang::Id) => "sejak hari ini".to_owned(),
        (1, Lang::En) => "since yesterday".to_owned(),
        (1, Lang::Id) => "sejak kemarin".to_owned(),
        (n, Lang::En) => format!("for {n} days now"),
        (n, Lang::Id) => format!("sudah {n} hari"),
    };
    let choose = |list: &[(&str, &str)], from: i64| {
        let (en, id) = list[turn % list.len()];
        lang.pick(en, id).replace("{when}", &since(from))
    };
    if b.nutrition.illness > b.infection() {
        return Some(
            lang.pick(
                "We've gone hungry for days. I hardly have the strength to stand.",
                "Kami sudah berhari-hari kekurangan makan. Berdiri saja rasanya berat.",
            )
            .to_owned(),
        );
    }
    if let Some(x) = b.illness.as_ref().filter(|x| x.level > 0.1) {
        let list: &[(&str, &str)] = match (x.kind, x.turned) {
            (Ailment::Cold, true) => &[
                (
                    "Only a cold, {when}. It's getting better.",
                    "Cuma masuk angin, {when}. Sekarang sudah mendingan.",
                ),
                (
                    "The cough is nearly gone.",
                    "Batuknya sudah jauh berkurang.",
                ),
            ],
            (Ailment::Cold, false) => &[
                (
                    "I've caught a cold, {when}. This cough won't stop.",
                    "Aku masuk angin, {when}. Batuknya tidak mau berhenti.",
                ),
                (
                    "My head is heavy. I've been coughing, {when}.",
                    "Kepalaku berat. Batuk-batuk, {when}.",
                ),
                (
                    "It's only a cough. Don't you worry.",
                    "Cuma batuk biasa. Jangan khawatir.",
                ),
            ],
            (Ailment::LungFever, true) => &[
                (
                    "My chest has been bad, {when}. The worst is behind me, I think.",
                    "Dadaku sakit, {when}. Rasanya yang terburuk sudah lewat.",
                ),
                (
                    "The fever broke in the night. I'm still coughing, though.",
                    "Panasnya turun semalam. Tinggal batuknya.",
                ),
            ],
            (Ailment::LungFever, false) => &[
                (
                    "I'm burning up, {when}. Every breath hurts.",
                    "Badanku panas, {when}. Setiap tarikan napas terasa sakit.",
                ),
                (
                    "It's like knives in my chest when I cough.",
                    "Dadaku seperti ditusuk-tusuk kalau batuk.",
                ),
                (
                    "I shivered all night. No blanket is enough.",
                    "Semalaman aku menggigil sambil batuk. Selimut pun tidak menolong.",
                ),
            ],
            (Ailment::Wasting, _) => &[
                (
                    "This cough has been with me {when}. My clothes hang loose on me.",
                    "Batuk ini tidak pergi-pergi, {when}. Bajuku sampai kedodoran.",
                ),
                (
                    "I am used to the cough. It's the others who are not.",
                    "Aku sudah terbiasa dengan batuk ini. Orang lain yang belum.",
                ),
                (
                    "There is blood in it, sometimes. Tell no one.",
                    "Batuknya kadang berdarah. Jangan bilang siapa-siapa.",
                ),
            ],
            (Ailment::WoundFever, _) => &[
                (
                    "The wound has gone bad. I'm shivering, {when}.",
                    "Lukanya meradang. Aku menggigil, {when}.",
                ),
                (
                    "It's hot and swollen. I'm afraid to look at it.",
                    "Lukanya panas dan bengkak. Aku takut melihatnya.",
                ),
            ],
        };
        return Some(choose(list, x.day));
    }
    if let Some(w) = b.worst().filter(|w| w.pain() > 0.06) {
        let (site, tale) = (w.site.name(), w.cause.tale());
        if w.fracture(&society.rules.body) {
            return Some(match lang {
                Lang::Id => format!(
                    "Tulang {}ku patah waktu aku jatuh. Aku masih sulit berjalan.",
                    site.id
                ),
                Lang::En => format!(
                    "I broke my {} in a fall. I still have trouble walking.",
                    site.en
                ),
            });
        }
        let by = w.by.as_ref().map(|k| society.name_of(k));
        let list: &[(&str, &str)] = match (&by, w.open < 0.5) {
            (Some(_), _) => &[
                (
                    "My {site} hurts, {when}. It was {by}.",
                    "{Site}ku sakit, {when}. {by} yang melakukannya.",
                ),
                (
                    "{by} did this. My {site} throbs whenever I think of it.",
                    "Ini perbuatan {by}. {Site}ku berdenyut setiap kali kuingat.",
                ),
            ],
            (None, true) => &[
                (
                    "My {site}, {when}: {tale}. It's closing now.",
                    "{Site}ku, {when}: {tale}. Lukanya mulai menutup.",
                ),
                (
                    "My {site} is mending. It only itches now.",
                    "{Site}ku sudah membaik. Tinggal gatalnya.",
                ),
            ],
            (None, false) => &[
                (
                    "My {site} hurts, {when}: {tale}.",
                    "{Site}ku sakit, {when}: {tale}.",
                ),
                (
                    "It throbs, my {site}, worst of all at night.",
                    "{Site}ku berdenyut-denyut, apalagi kalau malam.",
                ),
                (
                    "As long as I don't move it, my {site} is bearable.",
                    "Asal tidak digerakkan, {site}ku masih bisa kutahan.",
                ),
            ],
        };
        let site = lang.pick(site.en, site.id);
        return Some(
            choose(list, w.day)
                .replace("{Site}", &capital(site))
                .replace("{site}", site)
                .replace("{tale}", lang.pick(tale.en, tale.id))
                .replace("{by}", by.as_deref().unwrap_or("")),
        );
    }
    (b.vigour < 0.45).then(|| {
        choose(
            &[
                (
                    "I've no strength left. Everything goes dark when I stand up.",
                    "Badanku lemas sekali. Setiap berdiri, pandanganku gelap.",
                ),
                (
                    "My legs hardly carry me.",
                    "Kakiku hampir tidak kuat menopangku.",
                ),
            ],
            day,
        )
    })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// What the voice should know about somebody's body, in English.
pub fn describe(society: &Society, p: &Person) -> Option<String> {
    let b = &p.body;
    let c = society.condition(&p.id);
    let mut parts: Vec<String> = Vec::new();
    let build = match b.weight {
        w if w > 0.65 => Some("very stout"),
        w if w > 0.35 => Some("stout"),
        w if w < -0.7 => Some("wasted to skin and bone"),
        w if w < -0.4 => Some("very thin"),
        _ => None,
    };
    if let Some(build) = build {
        parts.push(format!("they are {build}"));
    }
    if b.nutrition.illness > 0. {
        parts.push("they are ill from prolonged hunger".to_owned());
    }
    if b.weight < b.build - 0.25 {
        parts.push("they have lost much weight lately".to_owned());
    }
    for w in b.wounds.iter().filter(|w| w.pain() > 0.06) {
        let how = match w.pain() {
            _ if w.fracture(&society.rules.body) => "a fracture",
            x if x > 0.6 => "a grave wound",
            x if x > 0.3 => "a painful wound",
            _ => "a wound that still smarts",
        };
        let by = w.by.as_ref().map_or(String::new(), |k| {
            format!(", dealt by {}", society.name_of(k))
        });
        let days = society.day - w.day;
        parts.push(format!(
            "{how} at the {} ({days} days old{by})",
            w.site.name().en
        ));
    }
    if let Some(x) = &b.illness {
        let how = match x.level {
            l if l > 0.65 => "gravely ill with",
            l if l > 0.35 => "ill with",
            _ => "still has",
        };
        let days = society.day - x.day;
        parts.push(format!(
            "{how} {} for {days} days, coughing",
            x.kind.name().en
        ));
    }
    if c.faint {
        parts.push("at the end of their strength, close to fainting".to_owned());
    } else if c.weak > 0.4 {
        parts.push("weak and worn out".to_owned());
    }
    if b.shock > 0.25 {
        parts
            .push("still shaken by what was done to them: jumpy, and tears come easily".to_owned());
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

#[cfg(test)]
mod fall_tests {
    use super::*;
    use crate::{culture::CultureKey, era::Era};

    fn village() -> (Society, [CharacterId; 3]) {
        let mut s = Society::generate(4, Era::Medieval, CultureKey::NorthernMist, 8, Lang::Id);
        let ids = [0, 1, 2].map(|i| {
            let p = &mut s.people[i];
            p.body = Body::default();
            p.is_player = i == 0;
            p.job = (i == 2).then(|| "healer".into());
            p.id.clone()
        });
        (s, ids)
    }

    #[test]
    fn height_and_existing_vigour_decide_the_outcome_for_either_victim() {
        for i in 0..2 {
            let (mut s, ids) = village();
            let who = &ids[i];
            s.land_fall(who, Site::LeftLeg, f32::NAN);
            s.land_fall(who, Site::LeftLeg, 0.);
            assert!(s.people[i].body.wounds.is_empty());
            s.land_fall(who, Site::LeftLeg, 0.32);
            let mild = s.condition(who);
            assert!(!mild.faint && mild.fracture == 0.);
            s.heal(who);
            s.land_fall(who, Site::RightLeg, 0.66);
            let severe = s.condition(who);
            assert_eq!(severe.fall, FallState::Down);
            assert!(severe.faint && severe.fracture > 0. && severe.slow() > mild.slow());
            assert!(!s.advance_fall(who, 1.));
            s.wake_from_fall(who);
            assert!(!s.condition(who).faint);
            s.land_fall(who, Site::RightLeg, 0.66);
            assert!(s.condition(who).fall.critical());
            s.wake_from_fall(who);
            assert!(s.advance_fall(who, 1.));
            assert!(!s.people[i].alive());
            assert!(!s.advance_fall(who, 1.));
        }
    }

    #[test]
    fn rescue_window_survives_reload_and_treatment_only_sets_the_broken_leg_once() {
        let (mut s, [who, aid, healer]) = village();
        s.hurt(
            &who,
            Site::Chest,
            0.1,
            Cause::Blade,
            None,
            Witnesses::Nearby,
        );
        s.land_fall(&who, Site::LeftLeg, 1.);
        assert!(!s.advance_fall(&who, 0.75));
        let b = &mut s.people[0].body;
        let mut save = serde_json::to_value(&*b).unwrap();
        *b = serde_json::from_value(save.clone()).unwrap();
        assert_eq!(b.fall, FallState::Critical(0.25));
        save.as_object_mut().unwrap().remove("fall");
        let old: Body = serde_json::from_value(save).unwrap();
        assert_eq!(old.fall, FallState::Clear);
        assert!(s.clone().advance_fall(&who, 0.25));
        assert!(!s.splint(&healer, &who));
        assert!(s.tend(&aid, &who));
        assert!(!s.advance_fall(&who, 1.));
        assert!(!s.splint(&aid, &who));
        assert!(s.splint(&healer, &who));
        assert!(!s.splint(&healer, &who));
        let b = &s.people[0].body;
        assert!(!b.wounds[0].bound && b.wounds[0].open == 1.);
        assert!(b.wounds[1].bound && b.wounds[1].open < 1.);
        assert!(!s.condition(&who).faint);
        s.land_fall(&who, Site::RightLeg, 1.);
        assert!(s.tend(&aid, &who));
        assert!(!s.advance_fall(&who, 1.));
        s.heal(&who);
        assert_eq!(s.condition(&who).fracture, 0.);
    }
}

#[cfg(test)]
mod nutrition_tests {
    use super::*;
    use crate::{culture::CultureKey, era::Era, work::STORE_DAYS};

    #[test]
    fn prolonged_shortage_weakens_then_kills_without_spreading_an_infection() {
        let mut s = Society::generate(4, Era::Medieval, CultureKey::NorthernMist, 8, Lang::Id);
        let k = s
            .people
            .iter()
            .position(|p| p.alive() && !p.is_player)
            .unwrap();
        let id = s.people[k].id.clone();
        s.people[k].body = Body::default();
        s.rules.body.chill = 0.;
        s.rules.body.about = 0.;
        s.rules.body.house = 0.;
        s.rules.body.dies = 1.;
        let mut collapsed = false;
        for d in 1..=s.rules.nature.famine_days {
            s.day += 1;
            let p = &mut s.people[k];
            p.needs.set(Need::Hunger, 0.);
            p.body.nutrition.ration(0., &s.rules.body, s.day);
            if d <= STORE_DAYS {
                assert_eq!(p.body.ill(), 0.);
            } else {
                assert!(p.body.ill() > 0.);
            }
            assert_eq!(s.condition(&id).cough, 0.);
            s.body_day(0., &[], &mut DayReport::default());
            collapsed |= s.people[k].body.faint(&s.rules.body);
            if !s.people[k].alive() {
                break;
            }
        }
        assert!(collapsed && !s.people[k].alive());
    }

    #[test]
    fn a_market_day_charges_the_right_pantry_and_counts_food_on_the_road_once() {
        use crate::work::MarketDay;
        let mut s = Society::generate(4, Era::Medieval, CultureKey::NorthernMist, 8, Lang::Id);
        let k = s
            .people
            .iter()
            .position(|p| p.alive() && !p.is_player)
            .unwrap();
        let h = s.people[k].household;
        for p in &mut s.people {
            p.job = None;
        }
        let mut market = MarketDay {
            price: 1,
            meals: 100.,
            residents: [(h, 0)].into(),
            towns: vec![MarketDay {
                price: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        s.households[h as usize].food = 0.;
        s.households[h as usize].wallet = 100;
        s.people[k].body.nutrition.missed = STORE_DAYS as f32;
        s.tick_market(Some(&mut market));
        assert_eq!(market.rations[k], Some(0.));
        assert!(s.people[k].body.nutrition.illness > 0.);
        market.away.push(k);
        market.road_meals.push((k, 0.));
        s.people[k].body.nutrition.supplement(1.);
        s.tick_market(Some(&mut market));
        assert_eq!(s.people[k].body.nutrition.illness, 0.);
        assert_eq!(market.worked[k], 0);
        s.tick_market(Some(&mut market));
        assert!(s.people[k].body.nutrition.illness > 0.);
        market.away.clear();
        market.road_meals.clear();
        market.towns[0].meals = 100.;
        s.tick_market(Some(&mut market));
        assert_eq!(market.rations[k], Some(1.));
        assert!(market.towns[0].meals < 100.);
        assert_eq!(s.people[k].body.nutrition.illness, 0.);
    }

    #[test]
    fn a_supplement_counts_once_and_recovery_takes_time() {
        let r = BodyRules::default();
        let mut n = Nutrition::default();
        for _ in 0..STORE_DAYS {
            n.ration(0., &r, 1);
        }
        n.supplement(0.5);
        n.ration(0.5, &r, 1);
        assert_eq!(n.illness, 0.);
        for _ in 0..STORE_DAYS {
            n.ration(0., &r, 1);
        }
        let peak = n.illness;
        n.ration(1., &r, 1);
        assert!(n.illness > 0. && n.illness < peak);
        for _ in 0..(STORE_DAYS * 2) {
            n.ration(1., &r, 1);
        }
        assert_eq!(n, Nutrition::default());
    }
}
