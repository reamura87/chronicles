//! The other towns, how they stand to this one and to each other, and the
//! war this town begins itself.
//!
//! Every day something happens between two of them: a caravan is let
//! through, a well is quarrelled over, somebody marries. What has gone bad
//! enough ends in a war. Those who come against this town are
//! [`crate::army`]'s; here its own ruler names a cause, calls up the
//! garrison and through them one house after the other, and leads them out.
//! It ends when one of the two leaders gives the order to turn back, or is
//! taken.
use crate::Society;
use crate::army::{Cause, Grade, Service, Why};
use crate::culture::{CULTURES, culture};
use crate::era::{Age, Era};
use crate::lang::{Bi, Lang};
use crate::person::Person;
use crate::personality::{Moment, Theme};
use crate::politics::OfficeKind;
use crate::rand::{index, pick, roll};
use crate::soul::{Rank, Sex};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// So many other towns people here know of.
const CITIES: usize = 4;
/// At this there is war sooner or later.
const HATED: i32 = -55;
/// Days of peace after a war of their own.
const TRUCE: i64 = 12;
/// Coins of tribute from a town that was beaten.
const TRIBUTE: i64 = 400;
/// What somebody who fought gets of it, and for each they have beaten.
const SHARE: u64 = 80;
const PER_FOE: u64 = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    /// Who rules there.
    pub lord: String,
    pub soldiers: u32,
    /// How they stand to this town: -100 is hatred, 100 an alliance.
    pub tie: i32,
    /// The same to each of the others, in the order they are listed.
    pub ties: Vec<i32>,
    /// What stands between them and this town.
    pub quarrel: Cause,
    /// They have been beaten, and pay for it.
    #[serde(default)]
    pub vassal: bool,
}

/// What happened between two towns, for people to talk of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Event {
    Trade,
    Gift,
    Wedding,
    Border,
    Insult,
    Raid,
    /// One of them has beaten the other.
    War,
}

impl Event {
    const ALL: [Self; 6] = [
        Self::Trade,
        Self::Gift,
        Self::Wedding,
        Self::Border,
        Self::Insult,
        Self::Raid,
    ];

    fn weighs(self) -> i32 {
        match self {
            Self::Trade => 6,
            Self::Gift => 9,
            Self::Wedding => 14,
            Self::Border => -11,
            Self::Insult => -13,
            Self::Raid => -17,
            Self::War => 0,
        }
    }

    fn between(self, a: &str, b: &str, lang: Lang) -> String {
        match (self, lang) {
            (Self::Trade, Lang::En) => format!("A caravan from {a} was well received in {b}"),
            (Self::Trade, Lang::Id) => format!("Kafilah {a} disambut baik di {b}"),
            (Self::Gift, Lang::En) => format!("{a} sent gifts to {b}"),
            (Self::Gift, Lang::Id) => format!("{a} mengirim hadiah ke {b}"),
            (Self::Wedding, Lang::En) => format!("A wedding binds {a} and {b}"),
            (Self::Wedding, Lang::Id) => format!("Sebuah pernikahan mengikat {a} dan {b}"),
            (Self::Border, Lang::En) => format!("{a} and {b} quarrel over a border stone"),
            (Self::Border, Lang::Id) => format!("{a} dan {b} bersengketa soal batas tanah"),
            (Self::Insult, Lang::En) => format!("{a} turned an envoy of {b} away at the gate"),
            (Self::Insult, Lang::Id) => format!("{a} mengusir utusan {b} di gerbang"),
            (Self::Raid, Lang::En) => format!("Riders from {a} stole cattle from {b}"),
            (Self::Raid, Lang::Id) => format!("Penunggang dari {a} mencuri ternak {b}"),
            (Self::War, Lang::En) => format!("{a} has beaten {b} in the field"),
            (Self::War, Lang::Id) => format!("{a} mengalahkan {b} di medan perang"),
        }
    }
}

/// The war this town has begun.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    pub city: usize,
    pub town: String,
    /// Who leads the other side, and who they are once they are there.
    pub lord: String,
    pub cause: Cause,
    pub said: i64,
    /// Those who were called up for it and go home after it.
    #[serde(default)]
    pub levied: Vec<CharacterId>,
    #[serde(default)]
    pub king: Option<CharacterId>,
    /// What the player said when they were called.
    #[serde(default)]
    pub joined: Option<bool>,
    /// How many the player had beaten before it.
    #[serde(default)]
    pub felled: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Their leader is taken.
    Won,
    /// Ours is, or gave the order to turn back.
    Lost,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Foreign {
    pub cities: Vec<City>,
    pub campaign: Option<Campaign>,
    /// The last thing that happened: the day, what, and between whom. The
    /// town itself has the number of the cities.
    pub news: Option<(i64, Event, [usize; 2])>,
    pub won: u32,
    pub lost: u32,
}

impl Foreign {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What the one who leads a town to war is called.
pub fn title(era: Era) -> Bi {
    match era.age() {
        Age::Stone => Bi::new("chief", "kepala suku"),
        Age::Classical => Bi::new("consul", "konsul"),
        Age::Medieval => Bi::new("king", "raja"),
    }
}

impl Society {
    /// The towns around, thought up when somebody first asks.
    fn found_cities(&mut self) {
        if !self.foreign.cities.is_empty() || self.people.is_empty() {
            return;
        }
        let own = self.people[0].culture;
        let here = |w: &str| self.realm.name.contains(w) || self.houses.iter().any(|h| h.name == w);
        let mut names: Vec<&str> = Vec::new();
        let draw = |k: u64, n: usize| index(self.seed, &[0xF0E1, k], n);
        for k in 0..40 {
            let of = if k % 2 == 0 {
                culture(own)
            } else {
                &CULTURES[draw(k, CULTURES.len())]
            };
            let word = of.house_words[draw(k + 100, of.house_words.len())];
            if !here(word) && !names.contains(&word) {
                names.push(word);
            }
            if names.len() == CITIES {
                break;
            }
        }
        let n = names.len();
        let tie = |a: usize, b: usize| {
            let key = (a.min(b) * 8 + a.max(b)) as u64;
            (roll(self.seed, &[0xF0E2, key]) * 90.) as i32 - 40
        };
        let cities: Vec<City> = names
            .iter()
            .enumerate()
            .map(|(k, name)| {
                let of = culture(own);
                let given = of.male_names[draw(k as u64 + 200, of.male_names.len())];
                City {
                    name: (*name).to_owned(),
                    lord: given.to_owned(),
                    soldiers: 8 + draw(k as u64 + 300, 9) as u32,
                    // One of them is an old enemy.
                    tie: if k == 0 { -38 } else { tie(k, n) },
                    ties: (0..n).map(|o| if o == k { 0 } else { tie(k, o) }).collect(),
                    quarrel: *pick(self.seed, &[0xF0E3, k as u64], &Cause::ALL),
                    vassal: false,
                }
            })
            .collect();
        self.foreign.cities = cities;
    }

    /// Once a day: what happens between the towns, and whether one of them
    /// or this one has had enough.
    pub(crate) fn foreign_day(&mut self) {
        self.found_cities();
        let n = self.foreign.cities.len();
        if n == 0 {
            return;
        }
        let day = self.day as u64;
        let draw = |k: u64| roll(self.seed, &[0xF0E4, k, day]);
        let (a, b) = {
            let a = (draw(1) * n as f32) as usize % n;
            // Every other day it is this town.
            let b = (a + 1 + (draw(2) * (n - 1) as f32) as usize) % n;
            (a, if draw(3) < 0.5 || b == a { n } else { b })
        };
        let was = if b == n {
            self.foreign.cities[a].tie
        } else {
            self.foreign.cities[a].ties[b]
        };
        // Those who hate each other find a reason.
        let bad = draw(4) < 0.45 - was as f32 * 0.004;
        let k = (draw(5) * 3.) as usize % 3 + if bad { 3 } else { 0 };
        let event = Event::ALL[k];
        let now = (was + event.weighs()).clamp(-100, 100);
        self.foreign.news = Some((self.day, event, [a, b]));
        if b == n {
            let c = &mut self.foreign.cities[a];
            c.tie = now;
            if c.vassal && now < HATED {
                // They have had enough of paying.
                c.vassal = false;
            }
        } else {
            let cities = &mut self.foreign.cities;
            (cities[a].ties[b], cities[b].ties[a]) = (now, now);
            if now < HATED - 10 {
                let strong = |c: &City, k: u64| c.soldiers as f32 * (0.6 + 0.8 * draw(k));
                let wins = strong(&cities[a], 6) >= strong(&cities[b], 7);
                let (w, l) = if wins { (a, b) } else { (b, a) };
                cities[w].soldiers = (cities[w].soldiers + 1).min(20);
                cities[l].soldiers = cities[l].soldiers.saturating_sub(3).max(6);
                (cities[a].ties[b], cities[b].ties[a]) = (-20, -20);
                self.foreign.news = Some((self.day, Event::War, [w, l]));
            }
        }
        self.weighs_war();
    }

    /// Whether what stands between this town and the worst of its enemies is
    /// bad enough, and which of the two begins.
    fn weighs_war(&mut self) {
        let alive = |id: &CharacterId| self.get(id).is_some_and(Person::alive);
        let ready = self.army.men.keys().filter(|id| alive(id)).count() >= 2
            && self.army.war.is_none()
            && self.foreign.campaign.is_none()
            && self.army.quiet > 0
            && self.day >= self.army.quiet;
        let Some(k) = self.worst().filter(|_| ready) else {
            return;
        };
        let c = &self.foreign.cities[k];
        if c.tie > HATED {
            return;
        }
        let bold = self
            .warlord()
            .and_then(|id| self.get(&id))
            .map_or(0.5, Person::stoic);
        if roll(self.seed, &[0xF0E5, self.day as u64]) < 0.35 + 0.5 * bold {
            self.wages_war(k);
        } else {
            self.declare(2);
        }
    }

    /// The town that likes this one least.
    pub fn worst(&self) -> Option<usize> {
        let all = self.foreign.cities.iter().enumerate();
        all.min_by_key(|(_, c)| c.tie).map(|(k, _)| k)
    }

    /// Who leads this town to war: whoever rules it, or whoever leads the
    /// garrison if nobody does or can.
    pub fn warlord(&self) -> Option<CharacterId> {
        let rules = self.realm.holder(OfficeKind::Ruler);
        let fit = |id: &&CharacterId| {
            Some(*id) != self.player.as_ref() && self.get(id).is_some_and(|p| p.alive())
        };
        rules.filter(fit).or_else(|| self.commander()).cloned()
    }

    /// The ruler names a cause, and it is war with the `k`th of the towns.
    pub fn wages_war(&mut self, k: usize) -> Option<&Campaign> {
        self.found_cities();
        let c = self.foreign.cities.get(k)?.clone();
        let felled = self
            .player
            .as_ref()
            .and_then(|p| self.army.men.get(p))
            .map_or(0, |s| s.felled);
        self.realm.unrest = (self.realm.unrest + 0.05).min(1.);
        Some(self.foreign.campaign.insert(Campaign {
            city: k,
            town: c.name,
            lord: c.lord,
            cause: c.quarrel,
            said: self.day,
            levied: Vec::new(),
            king: None,
            joined: None,
            felled,
        }))
    }

    /// Somebody who works in the fields or at a bench is called up.
    pub fn calls_up(&mut self, who: &CharacterId) -> bool {
        if self.foreign.campaign.is_none()
            || self.army.men.contains_key(who)
            || self.outlaw(who)
            || self.foe(who)
        {
            return false;
        }
        let service = Service {
            grade: Grade::Recruit,
            night: false,
            since: self.date.year,
            why: Why::Levy,
            father: String::new(),
            watches: 0,
            felled: 0,
        };
        self.army.men.insert(who.clone(), service);
        if let Some(c) = &mut self.foreign.campaign {
            c.levied.push(who.clone());
        }
        true
    }

    /// Those of the other town take the field: `n` of them, and first of all
    /// the one who leads them.
    pub fn opposes(&mut self, n: usize) -> Vec<CharacterId> {
        let Some(c) = self.foreign.campaign.clone() else {
            return Vec::new();
        };
        // Whoever came another time stays out of it.
        self.army.foes.clear();
        let out = self.levy(n.max(2), true);
        if let Some(first) = out.first() {
            if let Some(s) = self.army.foes.get_mut(first) {
                s.grade = Grade::Captain;
            }
            if let Some(p) = self.get_mut(first) {
                p.name.clone_from(&c.lord);
                p.sex = Sex::Male;
                p.rank = Rank::Sovereign;
            }
            if let Some(c) = &mut self.foreign.campaign {
                c.king = Some(first.clone());
            }
        }
        out
    }

    /// More of them, who had stayed behind the walls.
    pub fn reinforces(&mut self, n: usize) -> Vec<CharacterId> {
        self.levy(n, true)
    }

    /// What people say of the towns round theirs.
    pub fn tells_ties(&self, lang: Lang) -> Option<String> {
        if let Some(c) = &self.foreign.campaign {
            let why = c.cause.name().get(lang);
            return Some(match lang {
                Lang::En => format!("We are at war with {}: {why}.", c.town),
                Lang::Id => format!("Kita berperang dengan {}: {why}.", c.town),
            });
        }
        let worst = &self.foreign.cities[self.worst()?];
        let best = self.foreign.cities.iter().max_by_key(|c| c.tie)?;
        let mut said = match (lang, worst.tie) {
            (Lang::En, ..=-45) => format!("It smells of war with {}.", worst.name),
            (Lang::Id, ..=-45) => format!("Dengan {} baunya sudah perang.", worst.name),
            (Lang::En, ..=-10) => format!("We are on bad terms with {}.", worst.name),
            (Lang::Id, ..=-10) => format!("Hubungan kita dengan {} buruk.", worst.name),
            (Lang::En, _) => "No town means us harm.".to_owned(),
            (Lang::Id, _) => "Tak ada kota yang memusuhi kita.".to_owned(),
        };
        if best.tie > 20 {
            said.push_str(&match lang {
                Lang::En => format!(" {} is a friend.", best.name),
                Lang::Id => format!(" {} bersahabat.", best.name),
            });
        }
        if let Some(news) = self.news_of_towns(lang) {
            said.push(' ');
            said.push_str(&news);
            said.push('.');
        }
        Some(said)
    }

    /// The war is over. Everybody who was called up goes home; what is
    /// theirs of the spoils is what the player gets.
    pub fn ends_campaign(&mut self, outcome: Outcome) -> u64 {
        let Some(c) = self.foreign.campaign.take() else {
            return 0;
        };
        let me = self.player.clone();
        let mine = me.as_ref().and_then(|p| self.army.men.get(p));
        let beaten = mine.map_or(0, |s| s.felled.saturating_sub(c.felled));
        let fought = c.joined == Some(true) || mine.is_some() && c.joined != Some(false);
        let (day, year, keep) = (
            self.day,
            self.date.year,
            self.rules.personality.moments.max(3),
        );
        let won = outcome == Outcome::Won;
        let (en, id) = if won {
            (
                format!("the day {} of {} knelt before us", c.lord, c.town),
                format!(
                    "hari ketika {} dari {} berlutut di depan kami",
                    c.lord, c.town
                ),
            )
        } else {
            (
                format!("the road home after {} had beaten us", c.town),
                format!("jalan pulang setelah {} mengalahkan kami", c.town),
            )
        };
        for who in self.army.men.keys().cloned().collect::<Vec<_>>() {
            if let Some(p) = self.get_mut(&who).filter(|p| p.alive()) {
                let moment = Moment {
                    day,
                    year,
                    theme: if won { Theme::Joy } else { Theme::Loss },
                    weight: 0.85,
                    en: en.clone(),
                    id: id.clone(),
                };
                p.psyche.remember(moment, keep);
            }
        }
        for who in &c.levied {
            self.army.men.remove(who);
        }
        self.army.foes.clear();
        self.army.quiet = self.day + TRUCE;
        if let Some(city) = self.foreign.cities.get_mut(c.city) {
            (city.tie, city.vassal) = (if won { 5 } else { -25 }, won);
            if won {
                city.soldiers = city.soldiers.saturating_sub(4).max(6);
            }
        }
        let realm = &mut self.realm;
        if won {
            self.foreign.won += 1;
            realm.treasury += TRIBUTE;
            realm.unrest = (realm.unrest - 0.2).max(0.);
            realm.legitimacy = (realm.legitimacy + 0.12).min(1.);
        } else {
            self.foreign.lost += 1;
            realm.treasury -= realm.treasury.max(0) / 3;
            realm.unrest = (realm.unrest + 0.15).min(1.);
            realm.legitimacy = (realm.legitimacy - 0.12).max(0.);
        }
        if !fought || !won {
            return 0;
        }
        self.earns_praise(12);
        let pay = SHARE + PER_FOE * u64::from(beaten);
        self.realm.treasury -= pay as i64;
        pay
    }

    /// How the ruler names the cause before everybody.
    pub fn casus_belli(&self, lang: Lang) -> Option<String> {
        let c = self.foreign.campaign.as_ref()?;
        let why = c.cause.name().get(lang);
        Some(match lang {
            Lang::En => format!(
                "People of {}! Hear me: {why}. This is war with {}!",
                self.realm.name, c.town
            ),
            Lang::Id => format!(
                "Rakyat {}! Dengarkan: {why}. Mulai hari ini kita berperang dengan {}!",
                self.realm.name, c.town
            ),
        })
    }

    /// A few words before they march: short, so that nobody grows cold.
    pub fn speech(&self, lang: Lang) -> Vec<String> {
        let Some(c) = &self.foreign.campaign else {
            return Vec::new();
        };
        let id = lang == Lang::Id;
        let wrong = match (c.cause, id) {
            (Cause::Border, true) => "Ladang itu dibajak kakek kita, bukan kakek mereka.",
            (Cause::Border, false) => "Our grandfathers ploughed those fields, not theirs.",
            (Cause::Water, true) => "Sungai itu memberi minum anak-anak kita.",
            (Cause::Water, false) => "That river gives our children to drink.",
            (Cause::Tribute, true) => "Mereka minta upeti. Mereka akan dapat besi.",
            (Cause::Tribute, false) => "They asked for tribute. They shall have iron.",
            (Cause::Insult, true) => "Mereka menghina keluarga kita di depan semua orang.",
            (Cause::Insult, false) => "They shamed one of our own before everybody.",
            (Cause::Hunger, true) => "Mereka mengincar lumbung yang kita isi dengan keringat.",
            (Cause::Hunger, false) => "They want the barns that we filled with our sweat.",
        };
        let heart = match (roll(self.seed, &[0xF0E6, c.said as u64]) * 3.) as u32 {
            0 if id => "Aku juga takut. Tapi aku berdiri di barisan terdepan.",
            0 => "I am afraid as well. And I stand in the first row.",
            1 if id => "Lihat orang di sampingmu. Hari ini dialah tembokmu.",
            1 => "Look at whoever stands beside you. Today they are your wall.",
            _ if id => "Jangan cari kematian. Carilah jalan pulang, bersama-sama.",
            _ => "Do not look for death. Look for the way home, together.",
        };
        let last = if id {
            format!("Ikuti panjiku! Untuk {}!", self.realm.name)
        } else {
            format!("Follow my banner! For {}!", self.realm.name)
        };
        vec![wrong.to_owned(), heart.to_owned(), last]
    }

    /// The last thing that happened between the towns, in a line.
    pub fn news_of_towns(&self, lang: Lang) -> Option<String> {
        let (day, event, [a, b]) = self.foreign.news?;
        if self.day - day > 3 {
            return None;
        }
        let name = |k: usize| {
            let city = self.foreign.cities.get(k);
            city.map_or(self.realm.name.as_str(), |c| c.name.as_str())
        };
        Some(event.between(name(a), name(b), lang))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;

    fn town(seed: u64) -> Society {
        let mut s = Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 24, Lang::Id);
        s.player = Some(s.people[0].id.clone());
        s
    }

    #[test]
    fn towns_have_names_and_their_ties_go_both_ways() {
        let mut s = town(5);
        for day in 0..40 {
            s.tick_day();
            let f = &s.foreign;
            assert_eq!(f.cities.len(), CITIES, "{day}");
            for (a, c) in f.cities.iter().enumerate() {
                assert!(!c.name.is_empty() && !c.lord.is_empty());
                assert!((-100..=100).contains(&c.tie));
                for b in 0..CITIES {
                    assert_eq!(c.ties[b], f.cities[b].ties[a]);
                }
            }
            assert!(s.news_of_towns(Lang::Id).is_some());
            for lang in [Lang::En, Lang::Id] {
                let told = s.tells_ties(lang).unwrap();
                assert!(told.ends_with('.') && told.len() < 240, "{told}");
            }
        }
        // Without anybody in arms there is no war.
        assert!(s.foreign.campaign.is_none() && s.army.war.is_none());
        let again = {
            let mut t = town(5);
            (0..40).for_each(|_| drop(t.tick_day()));
            t.foreign
        };
        assert_eq!(again, s.foreign, "the same for the same world");
    }

    #[test]
    fn hatred_becomes_war_of_one_kind_or_the_other() {
        let (mut ours, mut theirs) = (0, 0);
        for seed in 1..13 {
            let mut s = town(seed);
            s.muster(4, &[]);
            for _ in 0..90 {
                s.tick_day();
                if s.foreign.campaign.is_some() {
                    ours += 1;
                    break;
                }
                if let Some(w) = &s.army.war {
                    assert!(s.foreign.cities.iter().any(|c| c.name == w.town));
                    theirs += 1;
                    break;
                }
            }
        }
        assert!(ours > 1 && theirs > 1, "{ours} {theirs}");
    }

    #[test]
    fn a_war_calls_people_up_and_sends_them_home_again() {
        let mut s = town(9);
        s.muster(4, &[]);
        let me = s.player.clone().unwrap();
        s.wages_war(0).unwrap();
        assert!(s.calls_up(&me) && !s.calls_up(&me));
        let farmer = s.people[3].id.clone();
        assert!(s.calls_up(&farmer));
        s.foreign.campaign.as_mut().unwrap().joined = Some(true);
        let foes = s.opposes(9);
        assert_eq!(foes.len(), 9);
        let king = s.foreign.campaign.as_ref().unwrap().king.clone().unwrap();
        assert_eq!(s.get(&king).unwrap().name, s.foreign.cities[0].lord);
        for lang in [Lang::En, Lang::Id] {
            assert!(
                s.casus_belli(lang)
                    .unwrap()
                    .contains(&s.foreign.cities[0].name)
            );
            let words = s.speech(lang);
            assert!(words.len() == 3 && words.iter().all(|w| w.len() < 90));
        }
        s.falls(&me, &foes[4]);
        // In the middle of it, saved and loaded.
        let text = serde_json::to_string(&s).unwrap();
        let mut s: Society = serde_json::from_str(&text).unwrap();
        assert_eq!(s.foreign.campaign.as_ref().unwrap().levied.len(), 2);

        let pay = s.ends_campaign(Outcome::Won);
        assert_eq!(pay, SHARE + PER_FOE);
        assert!(s.serves(&me).is_none() && s.serves(&farmer).is_none());
        assert_eq!(s.army.men.len(), 4);
        assert!(s.foreign.cities[0].vassal && s.army.foes.is_empty());
        assert_eq!(s.ends_campaign(Outcome::Won), 0, "once");

        s.wages_war(1);
        assert_eq!(s.ends_campaign(Outcome::Lost), 0);
        assert_eq!((s.foreign.won, s.foreign.lost), (1, 1));
    }
}
