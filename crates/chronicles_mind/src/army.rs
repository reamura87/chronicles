//! Those who keep watch over the town, and the wars it has with others.
//!
//! A soldier is somebody like everybody else: they have a house, a father, a
//! reason to carry a blade, and a grade they have earned. The same is true of
//! those who come against the town. A war has a cause and is known some days
//! before anybody comes, so there is time to stand at the gate. The player
//! may join: they are paid for each watch, and rise by what they do.
use crate::Society;
use crate::bond::{Bond, Kin};
use crate::era::{Age, Era};
use crate::family::found_house;
use crate::lang::{Bi, Lang, tokenize};
use crate::person::Person;
use crate::personality::{Moment, Psyche, Theme};
use crate::politics::OfficeKind;
use crate::rand::{index, pick, roll};
use crate::soul::{Rank, Sex};
use crate::standing::Standing;
use crate::work::{Place, Trade, job, jobs_in};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Days between the word of a war and the day they come.
const WARNING: i64 = 2;
/// Days of peace after a war, at the least.
const QUIET: i64 = 14;
/// How likely a war is on a day of peace after that.
const RISK: f32 = 0.06;

/// How high somebody stands among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Grade {
    Recruit,
    Soldier,
    Sergeant,
    Captain,
}

impl Grade {
    pub fn name(self, era: Era) -> Bi {
        match (era.age(), self) {
            (Age::Stone, Self::Recruit) => Bi::new("young spear", "tombak muda"),
            (Age::Stone, Self::Soldier) => Bi::new("warrior", "pejuang"),
            (Age::Stone, Self::Sergeant) => Bi::new("first spear", "tombak utama"),
            (Age::Stone, Self::Captain) => Bi::new("war chief", "kepala perang"),
            (Age::Classical, Self::Recruit) => Bi::new("tiro", "tiro"),
            (Age::Classical, Self::Soldier) => Bi::new("legionary", "legiuner"),
            (Age::Classical, Self::Sergeant) => Bi::new("optio", "optio"),
            (Age::Classical, Self::Captain) => Bi::new("centurion", "senturion"),
            (Age::Medieval, Self::Recruit) => Bi::new("recruit", "calon prajurit"),
            (Age::Medieval, Self::Soldier) => Bi::new("man-at-arms", "prajurit"),
            (Age::Medieval, Self::Sergeant) => Bi::new("sergeant", "sersan"),
            (Age::Medieval, Self::Captain) => Bi::new("captain", "kapten"),
        }
    }

    /// Coins for one watch.
    pub fn wage(self) -> i64 {
        let day = job("soldier").map_or(4, |j| j.wage);
        day * match self {
            Self::Recruit | Self::Soldier => 1,
            Self::Sergeant => 2,
            Self::Captain => 3,
        }
    }
}

/// Why they carry a blade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Why {
    /// Their father did before them.
    Father,
    /// It fed them when nothing else did.
    Bread,
    /// Raiders took somebody from them.
    Grief,
    /// They were called up, and stayed.
    Levy,
    /// They wanted to be somebody.
    Glory,
}

impl Why {
    const ALL: [Self; 5] = [
        Self::Father,
        Self::Bread,
        Self::Grief,
        Self::Levy,
        Self::Glory,
    ];

    pub fn of_the_father(self) -> bool {
        self == Self::Father
    }

    fn moment(self, dad: &str, work: Bi) -> (Theme, String, String) {
        match self {
            Self::Father => (
                Theme::Love,
                format!("the day their father {dad} put his own blade into their hand"),
                format!("hari ketika ayahnya, {dad}, menaruh pedangnya sendiri di tangan anaknya"),
            ),
            Self::Bread => (
                Theme::Survival,
                format!("the winter the work of a {} fed nobody", work.en),
                format!(
                    "musim dingin saat kerja {} tidak memberi makan siapa pun",
                    work.id
                ),
            ),
            Self::Grief => (
                Theme::Loss,
                format!("the night raiders came and their father {dad} did not return"),
                format!("malam penyerbu datang dan ayahnya, {dad}, tidak pernah kembali"),
            ),
            Self::Levy => (
                Theme::Survival,
                "the morning a drum called up every third house".to_owned(),
                "pagi ketika genderang memanggil satu orang dari tiap tiga rumah".to_owned(),
            ),
            Self::Glory => (
                Theme::Joy,
                "watching the riders come home while everybody cheered".to_owned(),
                "melihat para penunggang pulang saat semua orang bersorak".to_owned(),
            ),
        }
    }
}

/// What somebody in arms has behind them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Service {
    pub grade: Grade,
    /// They have the watch by night.
    #[serde(default)]
    pub night: bool,
    /// The year they joined.
    pub since: i64,
    pub why: Why,
    /// Their father's name; empty for the player, who has a family of their
    /// own.
    #[serde(default)]
    pub father: String,
    /// Watches stood and enemies beaten, as far as anybody counted.
    #[serde(default)]
    pub watches: u32,
    #[serde(default)]
    pub felled: u32,
}

/// What a war is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Cause {
    Border,
    Water,
    Tribute,
    Insult,
    Hunger,
}

impl Cause {
    pub(crate) const ALL: [Self; 5] = [
        Self::Border,
        Self::Water,
        Self::Tribute,
        Self::Insult,
        Self::Hunger,
    ];

    pub fn name(self) -> Bi {
        match self {
            Self::Border => Bi::new(
                "they say our fields are theirs",
                "mereka mengaku ladang kita milik mereka",
            ),
            Self::Water => Bi::new("they want the river", "mereka menginginkan sungai kita"),
            Self::Tribute => Bi::new(
                "we would not pay them tribute",
                "kita menolak membayar upeti",
            ),
            Self::Insult => Bi::new(
                "a betrothal was broken off, and they call it an insult",
                "sebuah pertunangan dibatalkan, dan mereka merasa terhina",
            ),
            Self::Hunger => Bi::new(
                "their harvest failed, and ours did not",
                "panen mereka gagal, sedangkan panen kita tidak",
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    /// The town that comes against this one, and who leads it.
    pub town: String,
    pub cause: Cause,
    /// The day it was said, and the day they come.
    pub said: i64,
    pub comes: i64,
    /// They have been seen.
    #[serde(default)]
    pub here: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Army {
    /// Everybody who serves the town, the player as well if they joined.
    #[serde(default)]
    pub men: BTreeMap<CharacterId, Service>,
    /// Those who came against it, with what they have behind them.
    #[serde(default)]
    pub foes: BTreeMap<CharacterId, Service>,
    #[serde(default)]
    pub war: Option<War>,
    /// The town those who live among them are from. They come again.
    #[serde(default)]
    pub rival: Option<String>,
    /// No war before this day.
    #[serde(default)]
    pub quiet: i64,
    #[serde(default)]
    pub won: u32,
    #[serde(default)]
    pub lost: u32,
}

impl Army {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// How many keep watch over a place of that size.
pub fn garrison(standing: Standing) -> usize {
    match standing {
        Standing::Hamlet => 2,
        Standing::Village => 3,
        Standing::Town => 4,
        Standing::LargeTown => 6,
        Standing::City => 8,
        Standing::Capital => 10,
    }
}

/// What the player wants of whoever is in arms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Join,
    Leave,
}

/// Whether a line asks to be taken into the watch, or let go.
pub fn wish(text: &str) -> Option<Wish> {
    let words = tokenize(text);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let arms = has(&[
        "prajurit", "tentara", "pasukan", "pengawal", "penjaga", "garnisun", "pejuang", "legiuner",
        "soldier", "guard", "guards", "army", "watch", "garrison", "legion", "warrior",
    ]);
    if !arms {
        return None;
    }
    if has(&["berhenti", "keluar", "mundur", "quit", "leave", "resign"]) {
        return Some(Wish::Leave);
    }
    let me = has(&["aku", "saya", "hamba", "i", "me", "ku"]);
    let wants = has(&[
        "jadi",
        "menjadi",
        "bergabung",
        "gabung",
        "ikut",
        "masuk",
        "mendaftar",
        "daftar",
        "join",
        "enlist",
        "become",
        "serve",
        "mengabdi",
    ]);
    // "Kenapa kau jadi prajurit?" is no wish.
    let theirs = has(&[
        "kau", "kamu", "anda", "engkau", "you", "kenapa", "why", "siapa", "who",
    ]);
    (wants && (me || !theirs)).then_some(Wish::Join)
}

/// What came of asking to join.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    Yes(Grade),
    /// They serve already.
    Already(Grade),
    /// This one has no say in it.
    NotMine,
    /// Not with what they have done.
    Refused,
}

impl Society {
    /// Whether somebody serves the town in arms.
    pub fn serves(&self, who: &CharacterId) -> Option<&Service> {
        self.army.men.get(who)
    }

    pub fn foe(&self, who: &CharacterId) -> bool {
        self.army.foes.contains_key(who)
    }

    /// Who leads them: the highest of those who live.
    pub fn commander(&self) -> Option<&CharacterId> {
        self.army
            .men
            .iter()
            .filter(|(id, _)| self.get(id).is_some_and(Person::alive))
            .max_by(|a, b| a.1.grade.cmp(&b.1.grade).then_with(|| b.0.cmp(a.0)))
            .map(|(id, _)| id)
    }

    /// `n` people in arms. Those of the town come from its houses; those who
    /// come against it from a house of their own.
    pub(crate) fn levy(&mut self, n: usize, foes: bool) -> Vec<CharacterId> {
        let mut out = Vec::new();
        let Some((culture, faith)) = self.people.first().map(|p| (p.culture, p.faith)) else {
            return out;
        };
        let theirs = foes.then(|| {
            let id = self.houses.len() as u32;
            self.houses.push(found_house(
                self.seed,
                id,
                culture,
                self.era,
                self.date.year,
                id + 1,
            ));
            id
        });
        let arms = match self.era.age() {
            Age::Stone => "hunter",
            _ => "soldier",
        };
        let old = self.houses.len() as u32;
        let home = self.new_household(if foes { "Camp" } else { "Barracks" });
        for k in 0..n {
            let key = self.next_person;
            let own = self.seed;
            let draw = |salt: u64| roll(own, &[salt, key]);
            let grade = match k {
                0 if !foes && self.commander().is_none() => Grade::Captain,
                0 | 1 => Grade::Sergeant,
                _ if draw(0xA2B0) < 0.25 => Grade::Recruit,
                _ => Grade::Soldier,
            };
            let age = match grade {
                Grade::Captain => 38 + (draw(0xA2B1) * 14.) as i64,
                Grade::Sergeant => 29 + (draw(0xA2B1) * 14.) as i64,
                Grade::Soldier => 22 + (draw(0xA2B1) * 14.) as i64,
                Grade::Recruit => 18 + (draw(0xA2B1) * 3.) as i64,
            };
            let sex = if draw(0xA2B2) < 0.8 {
                Sex::Male
            } else {
                Sex::Female
            };
            let house =
                theirs.unwrap_or_else(|| index(self.seed, &[0xA2B3, key], old as usize) as u32);
            let born = self.date.year - age;
            let i = self.spawn(culture, house, home, sex, born, faith, vec![], None);
            let why = *pick(self.seed, &[0xA2B4, key], &Why::ALL);
            let id = self.people[i].id.clone();
            let since = (born + 17 + (draw(0xA2B5) * 4.) as i64).min(self.date.year);
            let dad = self
                .tree(&id)
                .and_then(|t| t.parents.into_iter().find(|r| r.sex == Sex::Male))
                .map_or(String::new(), |r| r.name);
            let trades: Vec<_> = jobs_in(self.era)
                .filter(|j| {
                    j.rank == Rank::Commoner && !matches!(j.trade, Trade::Rule | Trade::Arms)
                })
                .collect();
            let work = if trades.is_empty() {
                Bi::new("labourer", "kuli")
            } else {
                pick(self.seed, &[0xA2B6, key], &trades).name
            };
            let (theme, en, idn) = why.moment(&dad, work);
            let (seed, day, now) = (self.seed, self.day, self.date.year);
            let keep = self.rules.personality.moments.max(3);
            let p = &mut self.people[i];
            p.job = Some(arms.to_owned());
            p.rank = match grade {
                Grade::Captain => Rank::Elite,
                Grade::Sergeant => Rank::Skilled,
                _ => Rank::Commoner,
            };
            p.place = Place::Court;
            p.skill = (p.skill + 0.12 * f32::from(grade as u8)).min(1.);
            // One does not last long in it without some of both.
            p.traits.conscientiousness = 0.4 + 0.6 * p.traits.conscientiousness;
            p.traits.emotionality *= 0.7;
            p.refresh_dispositions();
            p.psyche = Psyche::form(seed, p, &self.rules.personality);
            p.psyche.remember(
                Moment {
                    day: day - (now - since) * 365,
                    year: since,
                    theme,
                    weight: 0.9,
                    en,
                    id: idn,
                },
                keep,
            );
            let service = Service {
                grade,
                night: k % 2 == 1,
                since,
                why,
                father: dad,
                watches: ((now - since) * 180) as u32,
                felled: 0,
            };
            if foes {
                self.army.foes.insert(id.clone(), service);
            } else {
                self.army.men.insert(id.clone(), service);
            }
            out.push(id);
        }
        // They have stood many nights together.
        for a in &out {
            for b in out.iter().filter(|b| *b != a) {
                let warm = 0.15
                    + 0.35
                        * roll(
                            self.seed,
                            &[
                                0xA2B7,
                                crate::rand::hash_str(&a.0),
                                crate::rand::hash_str(&b.0),
                            ],
                        );
                if let Some(p) = self.get_mut(a) {
                    p.bonds.entry(b.clone()).or_insert_with(|| Bond {
                        familiarity: 0.55,
                        affection: warm,
                        respect: 0.2,
                        ..Bond::default()
                    });
                }
            }
        }
        self.reindex();
        out
    }

    /// Brings the garrison up to `n` people who live. Returns the new ones.
    /// Whoever leads them holds the office for it, unless one of `present`
    /// does.
    pub fn muster(&mut self, n: usize, present: &[CharacterId]) -> Vec<CharacterId> {
        let player = self.player.clone();
        let there = self
            .army
            .men
            .keys()
            .filter(|id| Some(*id) != player.as_ref())
            .filter(|id| self.get(id).is_some_and(Person::alive))
            .count();
        if there >= n {
            return Vec::new();
        }
        let out = self.levy(n - there, false);
        let held = self
            .realm
            .holder(OfficeKind::Captain)
            .is_some_and(|c| present.contains(c) && self.get(c).is_some_and(Person::alive));
        if !held && let Some(leads) = self.commander().cloned() {
            let day = self.day;
            let mut all = self.realm.offices.iter_mut();
            if let Some(o) = all.find(|o| o.kind == OfficeKind::Captain) {
                (o.holder, o.since) = (Some(leads), day);
            }
        }
        // Those who live here have seen them at the gate.
        for id in &out {
            for at in present {
                if let Some(p) = self.get_mut(at) {
                    p.bonds.entry(id.clone()).or_insert_with(|| Bond {
                        familiarity: 0.25,
                        respect: 0.15,
                        ..Bond::default()
                    });
                }
            }
        }
        out
    }

    /// Those of the other town come: up to `n` of them. Returns the new ones.
    pub fn invade(&mut self, n: usize) -> Vec<CharacterId> {
        let Some(war) = &mut self.army.war else {
            return Vec::new();
        };
        war.here = true;
        let at_large = self
            .army
            .foes
            .keys()
            .filter(|id| self.get(id).is_some_and(Person::alive))
            .count();
        self.levy(n.saturating_sub(at_large), true)
    }

    /// Another town means war, and comes in `days` days.
    pub fn declare(&mut self, days: i64) -> &War {
        let key = self.day as u64;
        let words = crate::culture::culture(
            self.people
                .first()
                .map_or(crate::culture::CultureKey::RiverCurrent, |p| p.culture),
        )
        .house_words;
        // Not a house of this town, if there is another name.
        let own = |w: &&&str| self.houses.iter().any(|h| h.name == ***w);
        let free: Vec<_> = words.iter().filter(|w| !own(w)).collect();
        let town = if free.is_empty() {
            (*pick(self.seed, &[0xA2C0, key], words)).to_owned()
        } else {
            (**pick(self.seed, &[0xA2C0, key], &free)).to_owned()
        };
        let alive = |id: &CharacterId| self.get(id).is_some_and(Person::alive);
        let again = self.army.rival.clone();
        // Of the towns people know, the one that hates them most.
        let hates = self.worst().map(|k| &self.foreign.cities[k]);
        let cause = hates.map_or_else(
            || *pick(self.seed, &[0xA2C1, key], &Cause::ALL),
            |c| c.quarrel,
        );
        let town = again
            .filter(|_| self.army.foes.keys().any(alive))
            .or_else(|| hates.map(|c| c.name.clone()))
            .unwrap_or(town);
        self.army.rival = Some(town.clone());
        let war = War {
            town,
            cause,
            said: self.day,
            comes: self.day + days,
            here: false,
        };
        self.realm.unrest = (self.realm.unrest + 0.08).min(1.);
        self.army.war.insert(war)
    }

    /// Once a day: whether anybody means war. Only where there is somebody to
    /// stand against them.
    pub(crate) fn war_day(&mut self) {
        if self.army.men.is_empty() || self.army.war.is_some() {
            return;
        }
        if self.army.quiet == 0 {
            // The first days are quiet.
            self.army.quiet = self.day + QUIET / 2;
        }
        let calm = self.foreign.campaign.is_none();
        let due = calm && self.day >= self.army.quiet;
        if due && roll(self.seed, &[0xA2C2, self.day as u64]) < RISK {
            self.declare(WARNING);
        }
    }

    /// Whether they should be at the gate by now.
    pub fn besieged(&self) -> bool {
        self.army
            .war
            .as_ref()
            .is_some_and(|w| w.here || self.day >= w.comes)
    }

    /// The fighting is over. Those of the other town who live go home, and
    /// may come again.
    pub fn settle_war(&mut self, won: bool) -> Option<War> {
        let war = self.army.war.take()?;
        self.army.quiet = self.day + QUIET;
        let mut all = self.foreign.cities.iter_mut();
        if let Some(c) = all.find(|c| c.name == war.town) {
            c.tie = c.tie.max(-25);
        }
        let mut foes = std::mem::take(&mut self.army.foes);
        foes.retain(|id, _| self.get(id).is_some_and(Person::alive));
        self.army.foes = foes;
        let realm = &mut self.realm;
        if won {
            self.army.won += 1;
            realm.unrest = (realm.unrest - 0.15).max(0.);
            realm.legitimacy = (realm.legitimacy + 0.08).min(1.);
        } else {
            self.army.lost += 1;
            realm.treasury -= realm.treasury.max(0) / 2;
            realm.unrest = (realm.unrest + 0.2).min(1.);
            realm.legitimacy = (realm.legitimacy - 0.1).max(0.);
        }
        let (day, year, keep) = (
            self.day,
            self.date.year,
            self.rules.personality.moments.max(3),
        );
        let town = &war.town;
        let (en, id) = if won {
            (
                format!("standing at the gate when those of {town} turned and ran"),
                format!("berdiri di gerbang saat pasukan {town} berbalik dan lari"),
            )
        } else {
            (
                format!("the day those of {town} walked through the gate"),
                format!("hari ketika pasukan {town} berjalan melewati gerbang"),
            )
        };
        for who in self.army.men.keys().cloned().collect::<Vec<_>>() {
            if let Some(p) = self.get_mut(&who).filter(|p| p.alive()) {
                let theme = if won { Theme::Joy } else { Theme::Loss };
                let moment = Moment {
                    day,
                    year,
                    theme,
                    weight: 0.8,
                    en: en.clone(),
                    id: id.clone(),
                };
                p.psyche.remember(moment, keep);
            }
        }
        Some(war)
    }

    /// Somebody falls in the war. Nobody has killed a neighbour here.
    pub fn falls(&mut self, by: &CharacterId, of: &CharacterId) {
        if self.foe(of)
            && let Some(s) = self.army.men.get_mut(by)
        {
            s.felled += 1;
        }
        self.die(of, None);
    }

    /// Asks one of them, or whoever rules, to be taken in.
    pub fn enlist(&mut self, npc: &CharacterId, who: &CharacterId) -> Joined {
        if let Some(s) = self.army.men.get(who) {
            return Joined::Already(s.grade);
        }
        let speaks = self
            .army
            .men
            .get(npc)
            .is_some_and(|s| s.grade >= Grade::Sergeant)
            || matches!(
                self.realm.office_of(npc),
                Some(OfficeKind::Ruler | OfficeKind::Captain)
            );
        if !speaks {
            return Joined::NotMine;
        }
        let murder = |p: &Person| {
            p.memory
                .episodes
                .iter()
                .any(|e| e.deed == crate::deed::Deed::Murder && &e.actor == who)
        };
        let hates = self
            .get(npc)
            .and_then(|p| p.bonds.get(who))
            .is_some_and(|b| b.resentment > 0.45);
        if hates || self.outlaw(who) || self.get(npc).is_some_and(murder) {
            return Joined::Refused;
        }
        let service = Service {
            grade: Grade::Recruit,
            night: false,
            since: self.date.year,
            why: Why::Glory,
            father: String::new(),
            watches: 0,
            felled: 0,
        };
        self.army.men.insert(who.clone(), service);
        Joined::Yes(Grade::Recruit)
    }

    pub fn discharge(&mut self, who: &CharacterId) -> bool {
        self.army.men.remove(who).is_some()
    }

    /// A watch is over: the pay for it, which leaves the treasury, and the
    /// grade they have risen to.
    pub fn stood_watch(&mut self, who: &CharacterId) -> Option<(i64, Option<Grade>)> {
        let s = self.army.men.get_mut(who)?;
        s.watches += 1;
        let pay = s.grade.wage().min(self.realm.treasury.max(0));
        let next = match s.grade {
            Grade::Recruit if s.watches >= 2 || s.felled >= 1 => Some(Grade::Soldier),
            Grade::Soldier if s.watches >= 6 && s.felled >= 3 => Some(Grade::Sergeant),
            _ => None,
        };
        if let Some(g) = next {
            s.grade = g;
        }
        self.realm.treasury -= pay;
        Some((pay, next))
    }

    /// How they came to carry a blade, in their own words.
    pub(crate) fn tells_service(&self, who: &CharacterId, lang: Lang) -> Option<String> {
        let army = &self.army;
        let s = army.men.get(who).or_else(|| army.foes.get(who))?;
        if s.father.is_empty() {
            return None;
        }
        let p = self.get(who)?;
        let (name, dad) = (&p.name, &s.father);
        let grade = s.grade.name(self.era).get(lang);
        let years = (self.date.year - s.since).max(1);
        Some(match (s.why, lang) {
            (Why::Father, Lang::En) => format!(
                "{name}, {grade}. My father {dad} stood on this wall before me. {years} years now that I carry his blade."
            ),
            (Why::Father, Lang::Id) => format!(
                "Aku {name}, {grade}. Ayahku, {dad}, dulu berjaga di sini sebelum aku. Sudah {years} tahun pedangnya kubawa."
            ),
            (Why::Bread, Lang::En) => format!(
                "{name}, {grade}. I will not lie to you: I came for the bread, {years} years ago. I stayed for those beside me."
            ),
            (Why::Bread, Lang::Id) => format!(
                "Aku {name}, {grade}. Jujur saja, {years} tahun lalu aku datang demi roti. Aku bertahan demi teman-teman di sampingku."
            ),
            (Why::Grief, Lang::En) => format!(
                "{name}, {grade}. Raiders took my father {dad}. I was not there that night. Now I am there every night."
            ),
            (Why::Grief, Lang::Id) => format!(
                "Aku {name}, {grade}. Penyerbu merenggut ayahku, {dad}. Malam itu aku tidak ada. Sekarang aku ada setiap malam."
            ),
            (Why::Levy, Lang::En) => format!(
                "{name}, {grade}. A drum called, and it was our house's turn. That was {years} years ago. Nobody ever called me back."
            ),
            (Why::Levy, Lang::Id) => format!(
                "Aku {name}, {grade}. Genderang memanggil, dan giliran rumah kami. Itu {years} tahun lalu. Tak ada yang memanggilku pulang."
            ),
            (Why::Glory, Lang::En) => format!(
                "{name}, {grade}. As a child I saw them ride home and wanted to be one of them. In {years} years I have mostly stood in the rain."
            ),
            (Why::Glory, Lang::Id) => format!(
                "Aku {name}, {grade}. Waktu kecil kulihat mereka pulang dan aku ingin jadi seperti itu. {years} tahun kemudian, kebanyakan aku cuma berdiri kehujanan."
            ),
        })
    }

    pub(crate) fn tells_guard(&self, npc: &Person, lang: Lang) -> Option<String> {
        let leads = self.commander()?;
        let n = self
            .army
            .men
            .keys()
            .filter(|id| self.get(id).is_some_and(Person::alive))
            .count();
        let grade = self.army.men[leads].grade.name(self.era).get(lang);
        let name = self.name_of(leads);
        let kin = npc.kin_of(leads).map(|k| {
            let female = self.get(leads).is_some_and(|p| p.sex == Sex::Female);
            k.name(female).get(lang)
        });
        let kin = kin.filter(|_| npc.kin_of(leads) != Some(Kin::Sibling));
        Some(match (leads == &npc.id, lang, kin) {
            (true, Lang::En, _) => format!("I do. There are {n} of us, by day and by night."),
            (true, Lang::Id, _) => {
                format!("Aku sendiri. Kami {n} orang, bergantian siang dan malam.")
            }
            (false, Lang::En, Some(k)) => {
                format!("My {k} {name}, the {grade}. {n} of them keep watch.")
            }
            (false, Lang::En, None) => {
                format!("The {grade}, {name}. {n} of them keep watch, by day and by night.")
            }
            (false, Lang::Id, _) => {
                let mut title = grade.to_owned();
                if let Some(c) = title.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                format!(
                    "{title} {name} yang memimpin. Semuanya {n} orang, bergantian siang dan malam."
                )
            }
        })
    }

    pub(crate) fn tells_war(&self, npc: &Person, lang: Lang) -> String {
        let brave = self.army.men.contains_key(&npc.id);
        let Some(war) = &self.army.war else {
            let (w, l) = (self.army.won, self.army.lost);
            if let Some(told) = self.tells_ties(lang) {
                return told;
            }
            return match (lang, w + l) {
                (Lang::En, 0) => "No war, thank heaven. May it stay so.".to_owned(),
                (Lang::Id, 0) => "Tidak ada perang, syukurlah. Semoga tetap begitu.".to_owned(),
                (Lang::En, _) => format!("It is quiet now. We held {w} times and lost {l}."),
                (Lang::Id, _) => {
                    format!("Sekarang tenang. Kami menang {w} kali dan kalah {l} kali.")
                }
            };
        };
        let (town, why) = (&war.town, war.cause.name().get(lang));
        let days = (war.comes - self.day).max(0);
        let feel = match (brave, lang) {
            (true, Lang::En) => "We will be at the gate.",
            (true, Lang::Id) => "Kami akan berdiri di gerbang.",
            (false, Lang::En) => "I sleep badly.",
            (false, Lang::Id) => "Tidurku tak nyenyak.",
        };
        match (lang, days) {
            (Lang::En, 0) => format!("{town} has come for us: {why}. {feel}"),
            (Lang::Id, 0) => format!("Pasukan {town} sudah datang: {why}. {feel}"),
            (Lang::En, n) => format!("{town} means war: {why}. They say {n} more days. {feel}"),
            (Lang::Id, n) => {
                format!("{town} mengumumkan perang: {why}. Kabarnya {n} hari lagi. {feel}")
            }
        }
    }

    /// The answer to somebody who asks to join, or to leave.
    pub fn joined_line(&self, joined: Joined, lang: Lang) -> String {
        let name = |g: Grade| g.name(self.era).get(lang);
        let en = lang == Lang::En;
        match joined {
            Joined::Yes(g) if en => format!(
                "Good. From today you are a {}. Stand with us at the gate; each watch is paid.",
                name(g)
            ),
            Joined::Yes(g) => format!(
                "Bagus. Mulai hari ini kau {}. Berdirilah bersama kami di gerbang, setiap giliran jaga dibayar.",
                name(g)
            ),
            Joined::Already(g) if en => format!("You are one of us already, {}.", name(g)),
            Joined::Already(g) => format!("Kau sudah bagian dari kami, {}.", name(g)),
            Joined::NotMine => match self.commander().map(|c| self.name_of(c)) {
                Some(c) if en => format!("Not mine to say. Speak to {c}."),
                Some(c) => format!("Itu bukan wewenangku. Bicaralah pada {c}."),
                None if en => "There is nobody here to join.".to_owned(),
                None => "Di sini tidak ada pasukan.".to_owned(),
            },
            Joined::Refused if en => "After what you did? No.".to_owned(),
            Joined::Refused => "Setelah apa yang kau perbuat? Tidak.".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use std::collections::BTreeSet;

    fn town(seed: u64, era: Era) -> Society {
        Society::generate(seed, era, CultureKey::RiverCurrent, 24, Lang::Id)
    }

    #[test]
    fn those_in_arms_come_from_somewhere_and_one_leads() {
        let mut whys = BTreeSet::new();
        for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
            for seed in 1..6 {
                let mut s = town(seed, era);
                let all: Vec<_> = s.people.iter().map(|p| p.id.clone()).take(12).collect();
                let new = s.muster(6, &all);
                assert_eq!(new.len(), 6);
                assert!(s.muster(6, &all).is_empty(), "twice");
                let grades: Vec<_> = new.iter().map(|id| s.army.men[id].grade).collect();
                assert_eq!(grades.iter().filter(|g| **g == Grade::Captain).count(), 1);
                assert!(new.iter().any(|id| s.army.men[id].night));
                for id in &new {
                    let sv = &s.army.men[id];
                    whys.insert(sv.why);
                    let tree = s.tree(id).unwrap();
                    assert!(tree.parents.iter().any(|r| r.name == sv.father));
                    let p = s.get(id).unwrap();
                    assert!(p.age(s.date) >= 17 && sv.since <= s.date.year);
                    assert!((p.house as usize) < s.houses.len());
                    assert!(!p.psyche.moments.is_empty());
                    for lang in [Lang::En, Lang::Id] {
                        let t = s.tells_service(id, lang).unwrap();
                        assert!(t.contains(&p.name) && t.len() < 220, "{t}");
                    }
                }
                let asked = s.get(&all[0]).unwrap();
                assert!(s.tells_guard(asked, Lang::Id).unwrap().contains('6'));
                // It goes into a save and out again.
                let text = serde_json::to_string(&s.army).unwrap();
                assert_eq!(serde_json::from_str::<Army>(&text).unwrap(), s.army);
            }
        }
        assert_eq!(whys.len(), 5);
    }

    #[test]
    fn a_war_is_said_before_it_comes_and_has_an_end() {
        let mut s = town(77, Era::Medieval);
        // Without a garrison nobody comes, however long it takes.
        for _ in 0..60 {
            s.tick_day();
        }
        assert!(s.army.is_empty());
        s.muster(4, &[]);
        let mut days = 0;
        while s.army.war.is_none() && days < 200 {
            s.tick_day();
            // This is about the wars that others begin.
            s.foreign.campaign = None;
            days += 1;
        }
        let war = s.army.war.clone().expect("somebody comes in the end");
        assert!(days >= 7, "{days}");
        assert!(war.comes > s.day && !s.besieged());
        let npc = s.people[0].clone();
        assert!(s.tells_war(&npc, Lang::Id).contains(&war.town));
        while !s.besieged() {
            s.tick_day();
        }
        let foes = s.invade(4);
        assert_eq!(foes.len(), 4);
        assert!(s.invade(4).is_empty());
        let me = s.army.men.keys().next().unwrap().clone();
        assert!(foes.iter().all(|f| s.foe(f) && s.outlaw(f)));
        s.falls(&me, &foes[0]);
        assert_eq!(s.army.men[&me].felled, 1);
        assert!(!s.get(&foes[0]).unwrap().alive());
        let told = |p: &Person| {
            p.memory
                .episodes
                .iter()
                .any(|e| e.deed == crate::deed::Deed::Murder)
        };
        assert!(!s.get(&foes[1]).is_some_and(told));
        s.settle_war(true).unwrap();
        assert!(s.army.war.is_none() && s.army.foes.len() == 3 && s.army.won == 1);
        assert!(!s.foe(&foes[0]) && s.army.quiet > s.day);
        // The same people come again, with new ones for those who fell.
        assert_eq!(s.declare(1).town, war.town);
        assert_eq!(s.invade(4).len(), 1);
    }

    #[test]
    fn whoever_joins_is_paid_and_rises_by_what_they_do() {
        let mut s = town(9, Era::Classical);
        let new = s.muster(4, &[]);
        let me = s.people[3].id.clone();
        let by = |s: &Society, g: Grade| {
            new.iter()
                .find(|id| s.army.men[*id].grade == g)
                .unwrap()
                .clone()
        };
        let low = new
            .iter()
            .find(|id| s.army.men[*id].grade <= Grade::Soldier)
            .unwrap();
        assert_eq!(s.enlist(low, &me), Joined::NotMine);
        let leads = by(&s, Grade::Captain);
        assert_eq!(s.enlist(&leads, &me), Joined::Yes(Grade::Recruit));
        assert_eq!(s.enlist(&leads, &me), Joined::Already(Grade::Recruit));
        let had = s.realm.treasury;
        assert_eq!(s.stood_watch(&me), Some((4, None)));
        assert_eq!(s.stood_watch(&me), Some((4, Some(Grade::Soldier))));
        assert_eq!(s.realm.treasury, had - 8);
        s.army.men.get_mut(&me).unwrap().felled = 3;
        for _ in 0..3 {
            assert_eq!(s.stood_watch(&me), Some((4, None)));
        }
        assert_eq!(s.stood_watch(&me), Some((4, Some(Grade::Sergeant))));
        assert!(s.discharge(&me) && s.serves(&me).is_none());
        for (text, want) in [
            ("Aku mau jadi prajurit.", Some(Wish::Join)),
            ("Boleh aku bergabung dengan pasukan?", Some(Wish::Join)),
            ("I want to join the guard", Some(Wish::Join)),
            ("Kenapa kau jadi prajurit?", None),
            ("Siapa pemimpin pasukan?", None),
            ("Aku mau berhenti jadi prajurit.", Some(Wish::Leave)),
            ("Aku mau jadi petani", None),
        ] {
            assert_eq!(wish(text), want, "{text}");
        }
    }
}
