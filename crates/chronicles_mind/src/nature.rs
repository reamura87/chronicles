//! Weather and natural disasters as people live them.
//!
//! The host (the game) reports the sky over the settlement with
//! [`Society::weather`]: rain, wind, standing water, drought. This module
//! turns that into danger, then into what each person feels and does,
//! through their facets, coping style, attachment, beliefs and experience:
//! the fearful shelter early, the prudent tie down roofs when the sky turns,
//! the curious go to watch the waves, the kind pull neighbours from the
//! water, the devout pray for rain. Damage reaches homes, stores and fields;
//! rulers answer with relief or are blamed; great disasters enter family
//! lore and the life stories of those who lived through them.
//!
//! Without a host report nothing here acts, so a society that never hears
//! of the weather lives exactly as before.
use crate::culture::{FaithForm, faith};
use crate::deed::Deed;
use crate::family::{Legend, LegendKind};
use crate::lang::{Bi, Lang};
use crate::person::Activity;
use crate::personality::{Attachment, Blame, Coping, Facet, Theme, divine};
use crate::politics::OfficeKind;
use crate::rand::{clamp01, hash_str, index, roll};
use crate::rules::NatureRules;
use crate::society::{DayReport, Event, Society, Witnesses};
use crate::soul::{Emotion, Need};
use crate::work::{FOOD_PRICE, Place, Trade, job};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// What the sky is doing (the game's weather kinds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Sky {
    #[default]
    Clear,
    Overcast,
    Rain,
    /// Thunderstorm.
    Storm,
    Fog,
    Snow,
}

/// The pattern of the season (the game's weather fronts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Season {
    #[default]
    Normal,
    Monsoon,
    Cyclone,
    Drought,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Hazard {
    /// Wind.
    Storm,
    Flood,
    Drought,
    Lightning,
    Cold,
}

impl Hazard {
    pub const COUNT: usize = 5;
    pub const ALL: [Hazard; 5] = [
        Hazard::Storm,
        Hazard::Flood,
        Hazard::Drought,
        Hazard::Lightning,
        Hazard::Cold,
    ];

    pub fn plural(self, lang: Lang) -> &'static str {
        match self {
            Hazard::Storm => lang.pick("storms", "badai"),
            Hazard::Flood => lang.pick("floods", "banjir"),
            Hazard::Drought => lang.pick("droughts", "kemarau"),
            Hazard::Lightning => lang.pick("lightning", "petir"),
            Hazard::Cold => lang.pick("the cold", "dingin"),
        }
    }

    /// "the great flood of 1250".
    pub fn disaster(self, great: bool, year: i64, lang: Lang) -> String {
        let (en, id) = match self {
            Hazard::Storm => ("storm", "badai"),
            Hazard::Flood => ("flood", "banjir"),
            Hazard::Drought => ("drought", "kemarau"),
            Hazard::Lightning => ("thunderstorm", "badai petir"),
            Hazard::Cold => ("frost", "musim dingin"),
        };
        match (great, lang) {
            (true, Lang::En) => format!("the great {en} of {year}"),
            (false, Lang::En) => format!("the {en} of {year}"),
            (true, Lang::Id) if self == Hazard::Drought => format!("kemarau panjang tahun {year}"),
            (true, Lang::Id) => format!("{id} besar tahun {year}"),
            (false, Lang::Id) => format!("{id} tahun {year}"),
        }
    }
}

/// The weather over the settlement, as the host measures it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    pub sky: Sky,
    pub season: Season,
    /// Rainfall, `[0, 1]`.
    pub rain: f32,
    /// Sustained wind at the settlement, m/s.
    pub wind: f32,
    /// Standing or flowing water around homes, metres.
    pub flood: f32,
    /// The host's own measure of drought, `[0, 1]`; 0 when unknown.
    pub drought: f32,
    pub lightning: bool,
}

impl Conditions {
    pub fn clear() -> Self {
        Self::default()
    }

    pub fn rain(amount: f32) -> Self {
        Self {
            sky: Sky::Rain,
            rain: amount,
            ..Self::default()
        }
    }

    /// A thunderstorm with this wind.
    pub fn storm(wind: f32) -> Self {
        Self {
            sky: Sky::Storm,
            rain: 1.0,
            wind,
            lightning: true,
            ..Self::default()
        }
    }

    /// A cyclone at the settlement with this wind.
    pub fn cyclone(wind: f32) -> Self {
        Self {
            season: Season::Cyclone,
            ..Self::storm(wind)
        }
    }

    /// Rain with water this deep around homes.
    pub fn flood(depth: f32) -> Self {
        Self {
            season: Season::Monsoon,
            flood: depth,
            ..Self::rain(0.8)
        }
    }

    pub fn drought(level: f32) -> Self {
        Self {
            season: Season::Drought,
            drought: level,
            ..Self::default()
        }
    }

    /// The worse of two readings, field by field.
    fn worst(self, other: Self) -> Self {
        let rank = |s: Sky| match s {
            Sky::Clear => 0,
            Sky::Overcast | Sky::Fog => 1,
            Sky::Rain | Sky::Snow => 2,
            Sky::Storm => 3,
        };
        Self {
            sky: if rank(other.sky) > rank(self.sky) {
                other.sky
            } else {
                self.sky
            },
            season: if other.season != Season::Normal {
                other.season
            } else {
                self.season
            },
            rain: self.rain.max(other.rain),
            wind: self.wind.max(other.wind),
            flood: self.flood.max(other.flood),
            drought: self.drought.max(other.drought),
            lightning: self.lightning || other.lightning,
        }
    }
}

/// Severity of each hazard, `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Severity(pub [f32; Hazard::COUNT]);

impl Severity {
    pub fn get(&self, h: Hazard) -> f32 {
        self.0[h as usize]
    }

    /// Danger to life and limb right now.
    pub fn acute(&self) -> f32 {
        self.get(Hazard::Storm)
            .max(self.get(Hazard::Flood))
            .max(self.get(Hazard::Lightning))
            .max(self.get(Hazard::Cold))
    }

    pub fn worst_acute(&self) -> (Hazard, f32) {
        [
            Hazard::Storm,
            Hazard::Flood,
            Hazard::Lightning,
            Hazard::Cold,
        ]
        .into_iter()
        .map(|h| (h, self.get(h)))
        .fold((Hazard::Storm, 0.0), |a, b| if b.1 > a.1 { b } else { a })
    }

    /// The worst of the hazards that make a disaster.
    pub fn worst_disaster(&self) -> (Hazard, f32) {
        [Hazard::Flood, Hazard::Storm, Hazard::Drought]
            .into_iter()
            .map(|h| (h, self.get(h)))
            .fold((Hazard::Storm, 0.0), |a, b| if b.1 > a.1 { b } else { a })
    }
}

/// Piecewise-linear interpolation through `(x, y)` points, clamped at the ends.
fn ramp(x: f32, points: &[(f32, f32)]) -> f32 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if x <= first.0 {
        return first.1;
    }
    for w in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0).max(1e-6);
        }
    }
    last.1
}

/// How dangerous the weather is, by hazard.
pub fn severity(c: &Conditions, dry_days: u32, r: &NatureRules) -> Severity {
    let mut s = [0.0; Hazard::COUNT];
    s[Hazard::Storm as usize] = ramp(
        c.wind,
        &[
            (r.wind_strong, 0.0),
            (r.wind_gale, 0.25),
            (r.wind_storm, 0.6),
            (r.wind_hurricane, 0.9),
            (r.wind_hurricane * 1.5, 1.0),
        ],
    );
    s[Hazard::Flood as usize] = ramp(
        c.flood,
        &[
            (0.0, 0.0),
            (r.flood_wade, 0.2),
            (r.flood_deep, 0.65),
            (r.flood_deadly, 1.0),
        ],
    );
    let by_days = if dry_days < r.dry_spell_days {
        0.0
    } else {
        ramp(
            dry_days as f32,
            &[
                (r.dry_spell_days as f32, 0.15),
                (r.drought_days as f32, 0.5),
                (r.famine_days as f32, 1.0),
            ],
        )
    };
    let season = if c.season == Season::Drought {
        0.5
    } else {
        0.0
    };
    s[Hazard::Drought as usize] = c.drought.max(by_days).max(season).min(1.0);
    s[Hazard::Lightning as usize] = if c.lightning {
        0.45
    } else if c.sky == Sky::Storm {
        0.3
    } else {
        0.0
    };
    s[Hazard::Cold as usize] = if c.sky == Sky::Snow { 0.3 } else { 0.0 };
    Severity(s)
}

/// A disaster the community lives through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Disaster {
    pub hazard: Hazard,
    pub began: i64,
    pub ended: Option<i64>,
    pub year: i64,
    pub peak: f32,
    /// Households whose home was badly hit.
    pub homes_hit: u32,
    pub dead: Vec<CharacterId>,
    pub rescuers: Vec<CharacterId>,
    /// The ruler sent relief.
    pub aided: bool,
}

impl Disaster {
    pub fn great(&self, rules: &NatureRules) -> bool {
        self.peak >= rules.legend_severity
    }

    pub fn name(&self, rules: &NatureRules, lang: Lang) -> String {
        self.hazard.disaster(self.great(rules), self.year, lang)
    }
}

/// What happened during today's slots, gathered for the day's reckoning.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DayLog {
    /// Slots each person spent outdoors in danger.
    pub exposed: Vec<u8>,
    /// Slots each household spent preparing.
    pub prepared: Vec<u8>,
    pub rescuers: Vec<usize>,
}

/// The community's weather and its memory of disasters.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Nature {
    /// The host has reported the weather at least once.
    pub reported: bool,
    pub now: Conditions,
    /// The worst reading since the day began.
    pub peak: Conditions,
    pub dry_days: u32,
    pub wet_days: u32,
    /// Lingering harm to fields and stores, `[0, 1]`.
    pub damage: f32,
    pub ongoing: Option<Disaster>,
    pub history: Vec<Disaster>,
    /// A disaster already announced by [`Society::weather`], not yet recorded.
    pub announced: bool,
    /// The danger everyone last took cover from; 0 once the all-clear came.
    /// A host that reports often sees danger creep up in small steps, so
    /// people re-decide against this, not against the previous report.
    pub braced: f32,
    #[serde(skip)]
    pub log: DayLog,
}

impl Nature {
    pub fn severity(&self, rules: &NatureRules) -> Severity {
        severity(&self.now, self.dry_days, rules)
    }

    /// Share of a food producer's yield that survives today.
    pub fn harvest(&self) -> f32 {
        1.0 - self.damage
    }

    /// Signs of a coming storm or flood before it arrives.
    pub fn warning(&self, rules: &NatureRules) -> Option<(Hazard, f32)> {
        let s = self.severity(rules);
        if self.now.season == Season::Cyclone && s.get(Hazard::Storm) < 0.25 {
            Some((Hazard::Storm, 0.5))
        } else if (self.now.season == Season::Monsoon || self.wet_days >= 3)
            && self.now.rain > 0.5
            && s.get(Hazard::Flood) < 0.2
        {
            Some((Hazard::Flood, (0.2 + self.wet_days as f32 * 0.1).min(0.6)))
        } else {
            None
        }
    }

    /// The last disaster of this kind the community remembers.
    pub fn remembered(&self, hazard: Hazard) -> Option<&Disaster> {
        self.history.iter().rev().find(|d| d.hazard == hazard)
    }
}

/// Places open to the sky.
pub fn outdoors(place: Place) -> bool {
    matches!(
        place,
        Place::Fields | Place::Wilds | Place::Water | Place::Market | Place::Gathering
    )
}

/// What weather adds to a person's choices in one slot: shelter, preparing,
/// fleeing, helping, watching, praying, fetching water and repairs, and how
/// it changes the ordinary choices already on the list.
pub(crate) fn weigh(
    society: &Society,
    i: usize,
    sev: &Severity,
    options: &mut Vec<(Activity, Place, f32)>,
) {
    let r = &society.rules.nature;
    let nature = &society.nature;
    if !nature.reported {
        return;
    }
    let p = &society.people[i];
    let ps = &p.psyche;
    let f = |x: Facet| ps.facet(x);
    let age = p.age(society.date);
    let acute = sev.acute();
    let (hazard, _) = sev.worst_acute();
    let fear = acute
        * (0.3 + 0.7 * f(Facet::Fearfulness))
        * (1.0 + ps.dread(hazard))
        * (1.0 - ps.composure(hazard, age, &society.rules));
    let fog = nature.now.sky == Sky::Fog;
    let rite_rain = nature.now.rain > r.wet_day_rain && acute < 0.15;
    let job_place = p.job.as_deref().and_then(job).map(|j| j.place);

    // The ordinary day bends around the weather.
    for o in options.iter_mut() {
        if outdoors(o.1) {
            o.2 -= acute * 2.0;
        } else if o.0 == Activity::Work && acute > r.shelter_danger {
            // Even indoor work means a walk through it.
            o.2 -= acute * 0.8;
        }
        if fog && o.0 == Activity::Work && o.1 == Place::Water {
            o.2 -= 0.5;
        }
        if o.0 == Activity::Play && rite_rain && nature.now.rain < 0.7 {
            // Children run out to play in the rain.
            o.2 += 0.35;
            o.1 = Place::Fields;
        }
    }
    let young = age < society.work_age();
    if young {
        if acute > r.shelter_danger {
            options.push((Activity::Family, Place::Home, 1.0 + acute * 2.0));
        }
        return;
    }

    if acute > r.shelter_danger {
        options.push((
            Activity::Shelter,
            Place::Home,
            acute * (0.9 + fear * 0.8 + f(Facet::Prudence) * 0.3),
        ));
    }
    // Reading the sky: the prudent and the experienced see it coming.
    let modern = society.era >= crate::era::Era::Industrial;
    if let Some((h, warn)) = nature.warning(r) {
        let seen = if modern {
            1.0
        } else {
            0.4 + ps.composure(h, age, &society.rules) + f(Facet::Prudence) * 0.3
        };
        options.push((
            Activity::Prepare,
            Place::Home,
            warn * seen * (0.8 + f(Facet::Prudence) * 0.5 + f(Facet::Organization) * 0.2)
                + if ps.coping == Coping::Act { 0.2 } else { 0.0 },
        ));
    } else if (0.2..0.55).contains(&acute) {
        options.push((
            Activity::Prepare,
            Place::Home,
            acute * (0.8 + f(Facet::Prudence) * 0.6 + f(Facet::Diligence) * 0.2),
        ));
    }
    let flood = sev.get(Hazard::Flood);
    let storm = sev.get(Hazard::Storm);
    let weak_home = 1.0 - r.shelter[society.era as usize];
    let flight = (flood - 0.45).max(storm * weak_home - 0.4);
    if flight > 0.0 {
        let kids = p.children.len().min(3) as f32 * 0.15;
        options.push((
            Activity::Flee,
            Place::Shrine,
            1.2 + flight * 2.0 + fear * 0.5 + kids,
        ));
    }
    let hit_neighbours = acute > 0.3
        || nature
            .ongoing
            .as_ref()
            .is_some_and(|d| d.homes_hit > 0 && d.hazard != Hazard::Drought);
    if hit_neighbours {
        let kind = p.values.benevolence * 0.5
            + f(Facet::SocialBoldness) * 0.3
            + (1.0 - f(Facet::Fearfulness)) * 0.4
            + f(Facet::Sentimentality) * 0.2;
        options.push((
            Activity::Rescue,
            Place::Home,
            kind - 0.35 + acute * 0.3 - fear * 0.5,
        ));
    }
    if (0.3..0.85).contains(&acute) {
        let curious = f(Facet::Inquisitiveness) * 0.6 + (1.0 - f(Facet::Fearfulness)) * 0.6
            - f(Facet::Prudence) * 0.5;
        options.push((Activity::Watch, Place::Water, curious * acute + 0.1));
    }
    let worst = sev.acute().max(sev.get(Hazard::Drought));
    if worst > 0.2 && p.piety > 0.2 {
        let pray = if ps.coping == Coping::Pray {
            0.35
        } else if ps.fallback == Coping::Pray {
            0.15
        } else {
            0.0
        };
        // Rites for rain in a drought; prayers for mercy in a storm.
        options.push((
            Activity::Worship,
            if acute > r.shelter_danger {
                Place::Home
            } else {
                Place::Shrine
            },
            worst * p.piety * 0.9 + pray,
        ));
    }
    let drought = sev.get(Hazard::Drought);
    if drought > 0.25 && acute < 0.2 {
        options.push((
            Activity::FetchWater,
            Place::Water,
            drought * (0.5 + f(Facet::Diligence) * 0.3)
                + if job_place == Some(Place::Fields) {
                    0.2
                } else {
                    0.0
                },
        ));
    }
    let comfort = society.households[p.household as usize].comfort;
    if comfort < 0.6 && acute < 0.2 {
        options.push((
            Activity::Repair,
            Place::Home,
            (1.0 - comfort) * (0.7 + f(Facet::Diligence) * 0.4 + f(Facet::Organization) * 0.2),
        ));
    }
    // Turning to others: family first for those who need it.
    if acute > r.shelter_danger
        && (ps.coping == Coping::Seek || matches!(ps.attachment, Attachment::Anxious))
        && (p.spouse.is_some() || !p.children.is_empty())
    {
        options.push((Activity::Family, Place::Home, 0.9 + acute + fear * 0.4));
    }
}

impl Society {
    /// Report the weather over the settlement. Call it whenever the
    /// weather changes, as often as you like; people react at once.
    pub fn weather(&mut self, now: Conditions) -> Vec<Event> {
        let r = self.rules.nature.clone();
        let before = self.nature.severity(&r);
        let was_dry = before.get(Hazard::Drought);
        if !self.nature.reported {
            self.nature.reported = true;
            self.nature.peak = now;
        }
        self.nature.now = now;
        self.nature.peak = self.nature.peak.worst(now);
        let after = self.nature.severity(&r);
        let mut events = Vec::new();

        // Rain at last.
        if was_dry >= 0.3 && now.rain >= r.wet_day_rain {
            self.nature.dry_days = 0;
            self.rain_returns();
        }
        // Danger rising: everyone re-decides now, not at the next slot.
        let rise = after.acute() - self.nature.braced;
        if after.acute() >= r.shelter_danger && rise > 0.05 {
            // Fear grows with the new part of the danger, so a storm that
            // creeps up frightens no more than one that strikes at once.
            let share = (rise / after.acute()).clamp(0.0, 1.0);
            self.nature.braced = after.acute();
            let (hazard, level) = after.worst_acute();
            for i in 0..self.people.len() {
                if !self.people[i].alive() || self.people[i].is_player {
                    continue;
                }
                let current = self.people[i].doing;
                let place = self.people[i].place;
                let stay = 0.6
                    - if outdoors(place) {
                        after.acute() * 2.0
                    } else {
                        0.0
                    };
                let mut options = vec![(current, place, stay)];
                weigh(self, i, &after, &mut options);
                let (activity, place, _) =
                    options
                        .into_iter()
                        .fold(
                            (current, place, f32::MIN),
                            |a, b| if b.2 > a.2 { b } else { a },
                        );
                let age = self.age_of(i);
                let p = &mut self.people[i];
                let fear = level
                    * r.fear_gain
                    * (0.3 + 0.7 * p.psyche.facet(Facet::Fearfulness))
                    * (1.0 + p.psyche.dread(hazard))
                    * (1.0 - p.psyche.composure(hazard, age, &self.rules));
                p.affect.feel(Emotion::Fear, fear * share);
                p.doing = activity;
                p.place = place;
            }
            if self.nature.ongoing.is_none()
                && !self.nature.announced
                && after.worst_disaster().1 >= r.disaster_severity
            {
                let (h, s) = after.worst_disaster();
                self.nature.announced = true;
                events.push(Event::Disaster {
                    hazard: h,
                    severity: s,
                    began: true,
                });
            }
        }
        // The all-clear: those in cover come out to mend and get on with the day.
        if self.nature.braced > 0.0
            && after.acute() < r.shelter_danger * 0.5
            && self.nature.warning(&r).is_none()
        {
            self.nature.braced = 0.0;
            self.all_clear();
        }
        events
    }

    fn all_clear(&mut self) {
        let r = &self.rules.nature;
        let peak = severity(&self.nature.peak, self.nature.dry_days, r);
        let damaged = peak.get(Hazard::Storm).max(peak.get(Hazard::Flood)) >= r.disaster_severity;
        let (today, work_age) = (self.date, self.work_age());
        for p in self.people.iter_mut().filter(|p| p.alive() && !p.is_player) {
            if !matches!(
                p.doing,
                Activity::Shelter | Activity::Flee | Activity::Prepare
            ) {
                continue;
            }
            let trade = p.job.as_deref().and_then(job).map(|j| j.place);
            (p.doing, p.place) = if p.age(today) < work_age {
                (Activity::Family, Place::Home)
            } else if damaged {
                (Activity::Repair, Place::Home)
            } else if let Some(place) = trade {
                (Activity::Work, place)
            } else {
                (Activity::Leisure, Place::Home)
            };
            p.affect.calm(Emotion::Fear, 0.6);
        }
    }

    fn rain_returns(&mut self) {
        let day = self.day;
        for p in self.people.iter_mut().filter(|p| p.alive() && !p.is_player) {
            p.affect.feel(Emotion::Joy, 0.45);
            p.affect.calm(Emotion::Fear, 0.6);
            if p.piety > 0.3 {
                p.affect.feel(Emotion::Gratitude, p.piety * 0.6);
            }
            let powers = divine(p, Lang::En);
            let kuasa = divine(p, Lang::Id);
            let (en, id) = match p.psyche.control.main() {
                Blame::Fate
                    if !matches!(
                        faith(p.faith).form,
                        FaithForm::Secular | FaithForm::Contemplative
                    ) =>
                {
                    (
                        format!("Rain at last. {} heard us.", capital(powers)),
                        format!("Akhirnya hujan. {} mendengar doa kita.", capital(kuasa)),
                    )
                }
                _ => (
                    "Rain at last! The fields can breathe again.".to_owned(),
                    "Akhirnya hujan! Sawah bisa bernapas lagi.".to_owned(),
                ),
            };
            p.think(day, en, id);
        }
    }

    /// The day's reckoning: wet and dry days, damage to fields, homes and
    /// people, rescues, relief or blame, and disasters that begin or end.
    /// What a storm or a flood does to somebody it catches outside.
    fn wounded(&mut self, i: usize, hazard: Hazard, force: f32) {
        use crate::body::{Cause, Site, Wound};
        let key = hash_str(&self.people[i].id.0);
        let draw = |k: u64| roll(self.seed, &[0xA5, key, self.day as u64, k]);
        let site = Site::ALL[(draw(0) * Site::ALL.len() as f32) as usize % Site::ALL.len()];
        let cause = match hazard {
            Hazard::Flood => Cause::Flood,
            Hazard::Lightning => Cause::Lightning,
            _ => Cause::Storm,
        };
        let depth = (0.15 + 0.6 * draw(1) * draw(2) + 0.25 * (force - 0.6)).clamp(0.1, 0.95);
        self.wound(
            i,
            Wound {
                site,
                cause,
                depth,
                open: 1.0,
                day: self.day,
                by: None,
                bound: false,
            },
        );
    }

    /// How wet and cold it was today, `[0, 1]`, and in how many parts of the
    /// day each one was out in it.
    pub(crate) fn weathered(&self) -> (f32, Vec<u8>) {
        let r = &self.rules.nature;
        if !self.nature.reported {
            return (0.0, Vec::new());
        }
        let peak = self.nature.peak;
        let sev = severity(&peak, self.nature.dry_days, r);
        let wet: f32 = match peak.sky {
            Sky::Storm => 0.8,
            Sky::Snow => 0.7,
            Sky::Rain => 0.5,
            _ => 0.0,
        };
        let raw = clamp01(
            wet.max(0.8 * peak.rain)
                .max(sev.get(Hazard::Cold))
                .max(sev.get(Hazard::Flood)),
        );
        let out = self.people.iter().map(|p| u8::from(outdoors(p.place)) * 2);
        (raw, out.collect())
    }

    pub(crate) fn nature_day(&mut self, report: &mut DayReport) {
        if !self.nature.reported {
            return;
        }
        let r = self.rules.nature.clone();
        let peak = self.nature.peak;
        let wet =
            peak.rain >= r.wet_day_rain || matches!(peak.sky, Sky::Rain | Sky::Storm | Sky::Snow);
        let dry_before = self.nature.dry_days;
        if wet {
            self.nature.wet_days += 1;
            self.nature.dry_days = 0;
        } else {
            self.nature.dry_days += 1;
            self.nature.wet_days = 0;
        }
        let sev = severity(&peak, self.nature.dry_days, &r);
        let crops = (sev.get(Hazard::Drought) * r.crop_loss_drought)
            .max(sev.get(Hazard::Flood) * r.crop_loss_flood)
            .max(sev.get(Hazard::Storm) * r.crop_loss_storm);
        self.nature.damage = (self.nature.damage * r.damage_keep).max(crops);
        if wet && dry_before >= r.dry_spell_days && sev.get(Hazard::Drought) < 0.3 {
            self.rain_returns();
        }

        // Homes.
        let log = std::mem::take(&mut self.nature.log);
        let force = sev.get(Hazard::Storm).max(sev.get(Hazard::Flood));
        let shelter = r.shelter[self.era as usize];
        let mut hit = vec![0.0f32; self.households.len()];
        if force > 0.05 {
            for (h, house) in self.households.iter_mut().enumerate() {
                let ready = if log.prepared.get(h).copied().unwrap_or(0) > 0 {
                    r.preparation
                } else {
                    0.0
                };
                let luck = 0.6 + roll(self.seed, &[0xA0, h as u64, self.day as u64]) * 0.8;
                let damage = clamp01(force * (1.0 - shelter) * (1.0 - ready) * luck);
                if damage < 0.03 {
                    continue;
                }
                hit[h] = damage;
                house.comfort = clamp01(house.comfort - damage * 0.6);
                house.food *= 1.0 - sev.get(Hazard::Flood) * damage;
            }
        }

        // People.
        let (acute_h, acute) = sev.worst_acute();
        let drought = sev.get(Hazard::Drought);
        let today = self.date;
        let year = self.date.year;
        let mut dead = Vec::new();
        let mut hurt: Vec<(usize, Hazard, f32)> = Vec::new();
        for i in 0..self.people.len() {
            let age = self.people[i].age(today);
            let key = hash_str(&self.people[i].id.0);
            let land = self.people[i]
                .job
                .as_deref()
                .and_then(job)
                .is_some_and(|j| j.trade == Trade::Food);
            let p = &mut self.people[i];
            if !p.alive() || p.is_player {
                continue;
            }
            let f = |x: Facet| p.psyche.facet(x);
            if acute > 0.05 {
                let kin_worry = if matches!(
                    p.psyche.attachment,
                    Attachment::Anxious | Attachment::Fearful
                ) && (p.spouse.is_some() || !p.children.is_empty())
                {
                    acute * 0.15
                } else {
                    0.0
                };
                let fear = acute
                    * r.fear_gain
                    * (0.3 + 0.7 * f(Facet::Fearfulness))
                    * (1.0 + p.psyche.dread(acute_h))
                    * (1.0 - p.psyche.composure(acute_h, age, &self.rules));
                p.affect.feel(Emotion::Fear, fear + kin_worry);
                p.needs.add(Need::Safety, -acute * 0.3);
            }
            if drought > 0.1 {
                let worry =
                    drought * (0.1 + 0.3 * f(Facet::Anxiety)) * if land { 1.5 } else { 1.0 };
                p.affect.feel(Emotion::Fear, worry * 0.5);
            }
            let home = hit.get(p.household as usize).copied().unwrap_or(0.0);
            if home > 0.0 {
                p.needs.add(Need::Safety, -home);
                p.affect.feel(
                    Emotion::Sadness,
                    home * (0.3 + 0.7 * f(Facet::Sentimentality)),
                );
                if home > 0.4 {
                    let amount = home * r.dread_gain * (0.5 + 0.5 * f(Facet::Sentimentality));
                    let h = if sev.get(Hazard::Flood) > sev.get(Hazard::Storm) {
                        Hazard::Flood
                    } else {
                        Hazard::Storm
                    };
                    p.psyche.learn_dread(h, amount, year);
                }
            }
            let out = log.exposed.get(i).copied().unwrap_or(0);
            if out > 0 && acute > 0.6 {
                let x = ((acute - 0.6) / 0.4).powi(2) * out as f32;
                let draw = roll(self.seed, &[0xA1, key, self.day as u64]);
                if draw < r.exposure_death * x {
                    dead.push(p.id.clone());
                } else if draw < (r.exposure_death + r.exposure_injury) * x {
                    p.psyche.learn_dread(acute_h, r.dread_gain * 0.6, year);
                    let (en, id) = match acute_h {
                        Hazard::Flood => (
                            "The water swept my legs from under me. I was lucky to get out.",
                            "Arus menyapu kakiku. Untung aku masih bisa keluar.",
                        ),
                        _ => (
                            "A branch came down on me in the wind. I can still feel it.",
                            "Dahan patah menimpaku saat angin kencang. Masih terasa sakitnya.",
                        ),
                    };
                    p.think(self.day, en.to_owned(), id.to_owned());
                    hurt.push((i, acute_h, acute));
                }
            }
            p.psyche.fade_dreads(r.dread_fade);
        }

        for (i, hazard, force) in hurt {
            self.wounded(i, hazard, force);
        }

        // Rescues: the brave go from house to house.
        let damaged: Vec<usize> = (0..hit.len()).filter(|&h| hit[h] > 0.1).collect();
        let mut rescuers: Vec<usize> = log.rescuers.clone();
        rescuers.sort_unstable();
        rescuers.dedup();
        let what = if sev.get(Hazard::Flood) > sev.get(Hazard::Storm) {
            "during the flood"
        } else {
            "during the storm"
        };
        let mut rescued_by = Vec::new();
        if !damaged.is_empty() {
            for &k in rescuers.iter().take(30) {
                let home = self.people[k].household as usize;
                let options: Vec<usize> = damaged.iter().copied().filter(|&h| h != home).collect();
                if options.is_empty() {
                    continue;
                }
                let h = options[index(
                    self.seed,
                    &[0xA2, hash_str(&self.people[k].id.0), self.day as u64],
                    options.len(),
                )];
                let members = self.household_members(h as u32);
                let Some(&first) = members.first() else {
                    continue;
                };
                let rescuer = self.people[k].id.clone();
                let target = self.people[first].id.clone();
                let seen: Vec<CharacterId> =
                    members.iter().map(|&m| self.people[m].id.clone()).collect();
                self.deed(
                    &rescuer,
                    Deed::Rescue,
                    Some(&target),
                    Witnesses::These(seen),
                    what,
                );
                let p = &mut self.people[k];
                p.affect.feel(Emotion::Pride, 0.3);
                p.needs.add(Need::Esteem, 0.15);
                rescued_by.push(rescuer);
            }
        }

        // Disasters begin, go on, and end.
        let (worst_h, worst) = sev.worst_disaster();
        let homes_hit = damaged.len() as u32;
        let mut started = false;
        match &mut self.nature.ongoing {
            None if worst >= r.disaster_severity => {
                self.nature.ongoing = Some(Disaster {
                    hazard: worst_h,
                    began: self.day,
                    ended: None,
                    year,
                    peak: worst,
                    homes_hit,
                    dead: Vec::new(),
                    rescuers: Vec::new(),
                    aided: false,
                });
                if !std::mem::take(&mut self.nature.announced) {
                    report.events.push(Event::Disaster {
                        hazard: worst_h,
                        severity: worst,
                        began: true,
                    });
                }
                started = true;
            }
            Some(d) => {
                d.peak = d.peak.max(sev.get(d.hazard));
                d.homes_hit = d.homes_hit.max(homes_hit);
                for who in rescued_by {
                    if !d.rescuers.contains(&who) {
                        d.rescuers.push(who);
                    }
                }
            }
            None => {}
        }
        if started {
            self.interpret(worst_h);
        } else if self.nature.ongoing.is_none() {
            // Announced, but it passed before it did harm.
            self.nature.announced = false;
        }
        if let Some(d) = self.nature.ongoing.as_mut() {
            d.dead.extend(dead.iter().cloned());
        }
        for who in dead {
            report.events.extend(self.die(&who, None));
        }
        if self.nature.ongoing.is_some() {
            self.answer_disaster(&sev, &hit, &r);
        }
        // Over when the weather now, not the worst of the day, has eased.
        let now = self.nature.severity(&r);
        let over = self
            .nature
            .ongoing
            .as_ref()
            .is_some_and(|d| now.get(d.hazard) < r.disaster_severity * 0.5);
        if over {
            self.end_disaster(report);
        }
        self.nature.peak = self.nature.now;
    }

    /// The ruler sends relief, or is blamed for not sending it.
    fn answer_disaster(&mut self, sev: &Severity, hit: &[f32], r: &NatureRules) {
        let Some(hazard) = self.nature.ongoing.as_ref().map(|d| d.hazard) else {
            return;
        };
        let level = sev.get(hazard);
        if level < r.disaster_severity {
            return;
        }
        let ruler = self.realm.holder(OfficeKind::Ruler).cloned();
        let mut needy: Vec<usize> = (0..self.households.len())
            .filter(|&h| {
                hit.get(h).copied().unwrap_or(0.0) > 0.1
                    || (hazard == Hazard::Drought && self.households[h].food < 4.0)
            })
            .filter(|&h| !self.household_members(h as u32).is_empty())
            .collect();
        needy.truncate(40);
        let budget = (self.realm.treasury as f32 * self.realm.laws.relief * r.relief_share) as i64;
        if let (Some(ruler), true) = (ruler.clone(), budget > 0 && !needy.is_empty()) {
            let share = (budget / needy.len() as i64).max(1);
            for &h in &needy {
                if self.realm.treasury < share {
                    break;
                }
                self.realm.treasury -= share;
                self.households[h].food += share as f32 / FOOD_PRICE as f32;
                let members = self.household_members(h as u32);
                if let Some(&head) = members.first() {
                    let who = self.people[head].id.clone();
                    self.deed(
                        &ruler,
                        Deed::Charity,
                        Some(&who),
                        Witnesses::Nobody,
                        "relief after the disaster",
                    );
                }
            }
            if let Some(d) = self.nature.ongoing.as_mut() {
                d.aided = true;
            }
            return;
        }
        // No relief: those who look to the powerful blame them.
        self.realm.legitimacy = clamp01(self.realm.legitimacy - level * r.blame / 30.0);
        let Some(ruler) = ruler else {
            return;
        };
        for p in self
            .people
            .iter_mut()
            .filter(|p| p.alive() && !p.is_player && p.id != ruler)
        {
            let blame = p.psyche.control.powers * level;
            if blame > 0.25 {
                let b = p.bond(&ruler);
                crate::bond::push(&mut b.resentment, blame * 0.03, 0.0, 1.0);
                p.affect.feel(Emotion::Anger, blame * 0.15);
            }
        }
    }

    /// When a disaster begins, each adult makes sense of it in their own way.
    fn interpret(&mut self, hazard: Hazard) {
        let day = self.day;
        let adult = self.rules.adult_age;
        let today = self.date;
        let past = self.nature.remembered(hazard).map(|d| {
            (
                d.name(&self.rules.nature, Lang::En),
                d.name(&self.rules.nature, Lang::Id),
                d.year,
            )
        });
        for p in self
            .people
            .iter_mut()
            .filter(|p| p.alive() && !p.is_player && p.age(today) >= adult)
        {
            let powers = divine(p, Lang::En);
            let kuasa = divine(p, Lang::Id);
            let form = faith(p.faith).form;
            let blame = match (p.psyche.control.main(), form) {
                (Blame::Fate, FaithForm::Secular) => Blame::Own,
                (b, _) => b,
            };
            let (en, id) = match (p.psyche.coping, blame, hazard) {
                (Coping::Avoid, _, _) => (
                    "It'll blow over. It always does.".to_owned(),
                    "Ah, nanti juga reda sendiri.".to_owned(),
                ),
                (_, Blame::Fate, _) if form == FaithForm::Contemplative => (
                    "Perhaps this is the fruit of what we have all done.".to_owned(),
                    "Mungkin ini buah perbuatan kita semua.".to_owned(),
                ),
                (_, Blame::Fate, Hazard::Drought) => (
                    format!(
                        "{} are holding back the rain. We must pray harder.",
                        capital(powers)
                    ),
                    format!(
                        "{} menahan hujan. Kita harus lebih tekun berdoa.",
                        capital(kuasa)
                    ),
                ),
                (_, Blame::Fate, _) => (
                    format!("Are {powers} angry with us?"),
                    format!("Apakah {kuasa} sedang murka pada kita?"),
                ),
                (_, Blame::Powers, Hazard::Drought) => (
                    "The granaries of the great are full while ours stand empty.".to_owned(),
                    "Lumbung para penguasa penuh, sementara lumbung kami kosong.".to_owned(),
                ),
                (_, Blame::Powers, _) => (
                    "If those in power cared, our homes would not be this flimsy.".to_owned(),
                    "Kalau penguasa peduli, rumah kami tak akan serapuh ini.".to_owned(),
                ),
                (_, Blame::Own, Hazard::Flood) => (
                    "Next year we raise the floor of the house.".to_owned(),
                    "Tahun depan lantai rumah harus ditinggikan.".to_owned(),
                ),
                (_, Blame::Own, Hazard::Drought) => (
                    "We should have dug the well deeper and stored more water.".to_owned(),
                    "Mestinya sumur digali lebih dalam dan air ditampung sejak dulu.".to_owned(),
                ),
                (_, Blame::Own, _) => (
                    "I should have tied the roof down properly long ago.".to_owned(),
                    "Mestinya atap itu kuikat lebih kuat sejak dulu.".to_owned(),
                ),
            };
            p.think(day, en, id);
            if let Some((past_en, past_id, past_year)) = &past {
                if p.birth.year < *past_year - 10 {
                    p.think(
                        day,
                        format!("This is nothing next to {past_en}."),
                        format!("Ini belum seberapa dibanding {past_id}."),
                    );
                }
            }
        }
    }

    fn end_disaster(&mut self, report: &mut DayReport) {
        let Some(mut d) = self.nature.ongoing.take() else {
            return;
        };
        let r = self.rules.nature.clone();
        let keep = self.rules.personality.moments;
        d.ended = Some(self.day);
        report.events.push(Event::Disaster {
            hazard: d.hazard,
            severity: d.peak,
            began: false,
        });
        let great = d.great(&r);
        let (name_en, name_id) = (d.name(&r, Lang::En), d.name(&r, Lang::Id));
        let today = self.date;
        let households = self.households.clone();
        for p in self.people.iter_mut().filter(|p| p.alive() && !p.is_player) {
            if p.age(today) >= 3 {
                let slot = &mut p.psyche.weathered[d.hazard as usize];
                *slot = slot.saturating_add(1);
            }
            if !great {
                continue;
            }
            let lost_home = households
                .get(p.household as usize)
                .is_some_and(|h| h.comfort < 0.4);
            let saved = d.rescuers.contains(&p.id);
            let (theme, en, id) = if saved {
                (
                    Theme::Kindness,
                    format!("Going from house to house in {name_en}"),
                    format!("Menolong tetangga dari rumah ke rumah dalam {name_id}"),
                )
            } else if lost_home {
                (
                    Theme::Loss,
                    format!("Losing our home in {name_en}"),
                    format!("Kehilangan rumah dalam {name_id}"),
                )
            } else {
                (
                    Theme::Survival,
                    format!("Living through {name_en}"),
                    format!("Selamat melewati {name_id}"),
                )
            };
            p.psyche.remember(
                crate::personality::Moment {
                    day: self.day,
                    year: d.year,
                    theme,
                    weight: d.peak,
                    en,
                    id,
                },
                keep,
            );
        }
        if great {
            let dead = d.dead.len();
            for h in 0..self.houses.len() {
                let elder = self
                    .people
                    .iter()
                    .filter(|p| p.alive() && p.house == h as u32)
                    .min_by_key(|p| p.birth.year)
                    .map(|p| p.name.clone());
                let Some(elder) = elder else {
                    continue;
                };
                let house = &mut self.houses[h];
                if house
                    .legends
                    .iter()
                    .any(|l| l.kind == LegendKind::Disaster && l.year == d.year)
                {
                    continue;
                }
                let (en, id) = if dead > 0 {
                    (
                        format!(
                            "The {} family lived through {name_en}, which took {dead} lives.",
                            house.name
                        ),
                        format!(
                            "Keluarga {} selamat dari {name_id}, yang merenggut {dead} nyawa.",
                            house.name
                        ),
                    )
                } else {
                    (
                        format!("The {} family lived through {name_en}.", house.name),
                        format!("Keluarga {} selamat melewati {name_id}.", house.name),
                    )
                };
                house.legends.push(Legend {
                    kind: LegendKind::Disaster,
                    ancestor: elder,
                    year: d.year,
                    honour: 0.0,
                    other_house: None,
                    en,
                    id,
                });
            }
        }
        self.nature.history.push(d);
        let cap = r.history.max(1);
        if self.nature.history.len() > cap {
            let excess = self.nature.history.len() - cap;
            self.nature.history.drain(..excess);
        }
    }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// How someone would describe the weather now, in a few words.
pub fn describe(nature: &Nature, rules: &NatureRules, lang: Lang) -> Bi {
    let _ = lang;
    let s = nature.severity(rules);
    let (h, level) = s.worst_acute();
    let drought = s.get(Hazard::Drought);
    if level >= 0.6 {
        match h {
            Hazard::Flood => Bi::new("a dangerous flood", "banjir yang berbahaya"),
            Hazard::Storm if nature.now.season == Season::Cyclone => {
                Bi::new("a raging cyclone", "angin topan yang mengamuk")
            }
            _ => Bi::new("a violent storm", "badai yang ganas"),
        }
    } else if level >= rules.shelter_danger {
        match h {
            Hazard::Flood => Bi::new("rising floodwater", "air banjir yang terus naik"),
            Hazard::Lightning => Bi::new("a thunderstorm", "hujan badai berpetir"),
            Hazard::Cold => Bi::new("bitter cold and snow", "dingin menusuk dan salju"),
            _ => Bi::new("a strong gale", "angin kencang"),
        }
    } else if drought >= 0.5 {
        Bi::new("a long drought", "kemarau panjang")
    } else if drought >= 0.15 {
        Bi::new("a dry spell", "musim kering")
    } else {
        match nature.now.sky {
            Sky::Rain if nature.now.rain > 0.6 => Bi::new("heavy rain", "hujan deras"),
            Sky::Rain => Bi::new("rain", "hujan"),
            Sky::Storm => Bi::new("a thunderstorm", "hujan badai berpetir"),
            Sky::Fog => Bi::new("thick fog", "kabut tebal"),
            Sky::Snow => Bi::new("snow", "salju"),
            Sky::Overcast => Bi::new("grey skies", "langit mendung"),
            Sky::Clear => Bi::new("fair weather", "cuaca cerah"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_follows_the_reference_scales() {
        let r = NatureRules::default();
        let s = |c: Conditions| severity(&c, 0, &r);
        assert_eq!(s(Conditions::clear()).acute(), 0.0);
        assert_eq!(s(Conditions::storm(17.2)).get(Hazard::Storm), 0.25);
        assert!((s(Conditions::storm(32.7)).get(Hazard::Storm) - 0.9).abs() < 1e-5);
        assert!(s(Conditions::storm(60.0)).get(Hazard::Storm) >= 1.0);
        assert!((s(Conditions::flood(0.6)).get(Hazard::Flood) - 0.65).abs() < 1e-5);
        assert_eq!(
            severity(&Conditions::clear(), 14, &r).get(Hazard::Drought),
            0.0
        );
        assert!((severity(&Conditions::clear(), 30, &r).get(Hazard::Drought) - 0.5).abs() < 1e-5);
        assert_eq!(s(Conditions::drought(0.8)).get(Hazard::Drought), 0.8);
    }
}
