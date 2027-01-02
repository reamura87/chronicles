//! What can be done for a body besides waiting: a dressing, a night in a
//! bed, and somebody whose trade it is.
//!
//! None of it is a wonder. A dressing closes one wound sooner and keeps it
//! clean, sleep is worth some days of mending, and a healer sees to all of it
//! at once for the wage of a day or two.
use crate::body::FallState;
use crate::lang::tokenize;
use crate::era::Era;
use crate::lang::Lang;
use crate::person::Person;
use crate::rand::{clamp01, hash_str, index};
use crate::society::Society;
use crate::soul::{Emotion, Need, Rank};
use crate::work::{Trade, job};
use chronicles_ids::CharacterId;

/// Share still to heal after professional care.
const DRESSED: f32 = 0.45;

/// What a line has to do with being healed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plea {
    /// They are to look after the player.
    Treat,
    /// Who does that here, and where they are.
    Where,
}

/// What somebody says to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Care {
    /// Seen to, for so many coins.
    Done(u64),
    /// It costs more than the player has.
    Short(u64),
    /// Nothing is the matter with them.
    Well,
    /// Not their trade. Who it is, and whereabouts.
    Elsewhere(String, String),
    /// There is no healer here.
    Nobody,
}

/// Whether a line asks to be healed, or for somebody who heals. That somebody
/// else is hurt, or that the player is, is only talk.
pub fn plea(text: &str) -> Option<Plea> {
    let words = tokenize(text);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let heals = has(&[
        "obati",
        "obatilah",
        "mengobati",
        "mengobatiku",
        "sembuhkan",
        "menyembuhkan",
        "menyembuhkanku",
        "balut",
        "membalut",
        "heal",
        "treat",
        "cure",
        "bandage",
    ]);
    let me = has(&[
        "aku",
        "saya",
        "ku",
        "lukaku",
        "luka",
        "mengobatiku",
        "menyembuhkanku",
        "sakitku",
        "me",
        "my",
        "wound",
        "wounds",
    ]);
    // "Did you treat them badly", "my mother".
    let others = has(&[
        "dia", "ibuku", "ayahku", "anakku", "istriku", "suamiku", "temanku", "him", "her", "them",
        "mother", "father", "wife", "husband", "friend",
    ]);
    if heals && me && !others {
        return Some(Plea::Treat);
    }
    let trade = has(&["tabib", "dokter", "perawat", "healer", "doctor", "nurse"]);
    let seeks = has(&[
        "mana", "dimana", "siapa", "cari", "mencari", "butuh", "perlu", "where", "who", "find",
        "need",
    ]);
    (trade && seeks).then_some(Plea::Where)
}

fn heals(p: &Person) -> bool {
    let trade = p.job.as_deref().and_then(job).map(|j| j.trade);
    trade == Some(Trade::Care)
}

impl Society {
    pub fn is_healer(&self, who: &CharacterId) -> bool {
        self.get(who)
            .is_some_and(|p| p.alive() && !p.is_player && heals(p))
    }

    /// Whoever of these has healing for a trade.
    pub fn healer(&self, among: &[CharacterId]) -> Option<CharacterId> {
        among.iter().find(|id| self.is_healer(id)).cloned()
    }

    /// The same, but where nobody does it one of them takes it up: every
    /// place has somebody people go to with their wounds.
    pub fn sure_healer(&mut self, among: &[CharacterId]) -> Option<CharacterId> {
        if let Some(id) = self.healer(among) {
            return Some(id);
        }
        let trade = |p: &Person| p.job.as_deref().and_then(job).map(|j| j.trade);
        let id = among
            .iter()
            .filter(|id| self.player.as_ref() != Some(id))
            .filter_map(|id| self.get(id))
            .filter(|p| p.alive() && !p.is_player && p.age(self.date) >= self.rules.adult_age)
            .filter(|p| p.rank < Rank::Noble && !self.army.men.contains_key(&p.id))
            .filter(|p| !self.outlaw(&p.id) && !self.foe(&p.id))
            .min_by_key(|p| {
                let last = match trade(p) {
                    None => 0,
                    Some(Trade::Labour | Trade::Food) => 1,
                    Some(Trade::Craft | Trade::Learning) => 2,
                    _ => 3,
                };
                (last, index(self.seed, &[0x4EA1, hash_str(&p.id.0)], 1 << 20))
            })?
            .id
            .clone();
        let key = if self.era <= Era::Renaissance { "healer" } else { "nurse" };
        let p = self.get_mut(&id)?;
        p.job = Some(key.to_owned());
        p.rank = p.rank.max(Rank::Skilled);
        Some(id)
    }

    /// Strength comes back by as much as `days` of rest would give, as far
    /// as the wounds allow.
    fn regains(&mut self, who: &CharacterId, days: f32) {
        let (rules, today) = (self.rules.body.clone(), self.date);
        let Some(p) = self.get_mut(who) else { return };
        let holds = p.body.holds(p.needs.get(Need::Hunger), p.years(today), &rules);
        let more = (holds - p.body.vigour).clamp(0.0, rules.rises * days);
        p.body.vigour = clamp01(p.body.vigour + more);
    }

    /// Puts a clean dressing on the worst wound that has none. Returns
    /// whether there was one.
    pub fn bind(&mut self, who: &CharacterId) -> bool {
        let Some(p) = self.get_mut(who).filter(|p| p.alive()) else {
            return false;
        };
        let bare = p.body.wounds.iter_mut().filter(|w| !w.bound);
        let Some(w) = bare.max_by(|a, b| a.pain().total_cmp(&b.pain())) else {
            return false;
        };
        w.bound = true;
        w.open *= 0.75;
        p.body.shock *= 0.85;
        self.regains(who, 1.0);
        true
    }

    /// Somebody has slept in a bed; `share` of a whole night, `[0, 1]`.
    pub fn slept(&mut self, who: &CharacterId, share: f32) {
        let rules = self.rules.body.clone();
        let days = rules.night * clamp01(share);
        let today = self.day;
        let Some(p) = self.get_mut(who).filter(|p| p.alive() && days > 0.0) else {
            return;
        };
        let b = &mut p.body;
        let closes = rules.close * days * (0.6 + 0.4 * b.vigour);
        for w in &mut b.wounds {
            let dressed = if w.bound { rules.dressing } else { 0.0 };
            w.open = (w.open - closes * (1.0 + dressed) / (0.35 + w.depth)).max(0.0);
        }
        b.wounds.retain(|w| w.open > 0.03);
        if let Some(x) = b.illness.as_mut().filter(|x| x.turned) {
            x.level -= rules.recover * days * 0.5;
            if x.level < 0.04 {
                b.illness = None;
                b.mended = Some(today);
            }
        }
        b.shock *= 1.0 - 0.3 * clamp01(share);
        self.regains(who, days);
    }

    /// What a healer asks for looking after somebody: from half the wage of
    /// a day to two and a half, by how bad it is.
    pub fn fee(&self, who: &CharacterId) -> Option<u64> {
        let b = &self.get(who)?.body;
        let need = b.need_of_care();
        if b.wounds.is_empty() && b.illness.is_none() && need < 0.1 {
            return None;
        }
        let wage = job("healer").map_or(4, |j| j.wage) as f32;
        Some((wage * (0.5 + 2.0 * need)).round().max(1.0) as u64)
    }

    /// Emergency care only sets the broken leg. This is not a paid
    /// consultation and does not treat unrelated wounds or diseases.
    pub fn splint(&mut self, healer: &CharacterId, who: &CharacterId) -> bool {
        if healer == who || !self.is_healer(healer) || self.condition(healer).faint {
            return false;
        }
        let Some(i) = self.idx(who).filter(|&i| self.people[i].alive()) else {
            return false;
        };
        let b = &mut self.people[i].body;
        if b.fall != FallState::Stabilized {
            return false;
        }
        let mut helped = false;
        for w in b.wounds.iter_mut().filter(|w| w.fracture(&self.rules.body)) {
            w.bound = true;
            w.open *= DRESSED;
            helped = true;
        }
        if helped {
            self.wake_from_fall(who);
            self.regains(who, 1.0);
        }
        helped
    }

    /// A healer sees to everything that is the matter with somebody.
    pub fn treat(&mut self, who: &CharacterId) {
        let Some(p) = self.get_mut(who).filter(|p| p.alive()) else {
            return;
        };
        let b = &mut p.body;
        for w in &mut b.wounds {
            w.bound = true;
            w.open *= DRESSED;
        }
        b.wounds.retain(|w| w.open > 0.05);
        if let Some(x) = &mut b.illness {
            // It is past its worst from here on.
            x.turned = true;
            x.level *= 0.5;
        }
        b.shock *= 0.4;
        b.ash *= 0.5;
        p.affect.calm(Emotion::Fear, 0.6);
        p.needs.add(Need::Comfort, 0.2);
        b.fall = FallState::Clear;
        self.regains(who, 4.0);
    }
}

impl Care {
    /// What they say, and what they do with it.
    pub fn line(&self, lang: Lang) -> (String, String) {
        let (text, does) = match (self, lang) {
            (Self::Done(fee), Lang::Id) => (
                format!(
                    "Tahan sebentar, ini perih. Sudah, lukamu bersih dan terbalut. {fee} koin, dan jangan banyak bergerak dulu."
                ),
                "membersihkan dan membalut lukamu",
            ),
            (Self::Done(fee), Lang::En) => (
                format!(
                    "Hold still, this will sting. There, it's clean and bound. That's {fee} coins, and go easy for a while."
                ),
                "cleans and binds your wounds",
            ),
            (Self::Short(fee), Lang::Id) => (
                format!(
                    "Obatnya {fee} koin, dan koinmu belum cukup. Balut dulu dengan serat, lalu tidurlah. Itu pun menolong."
                ),
                "melihat lukamu",
            ),
            (Self::Short(fee), Lang::En) => (
                format!(
                    "That takes {fee} coins, and you don't have them. Bind it with fibre and sleep. That helps too."
                ),
                "looks at your wounds",
            ),
            (Self::Well, Lang::Id) => (
                "Kau sehat. Simpan saja koinmu.".to_owned(),
                "memeriksamu sebentar",
            ),
            (Self::Well, Lang::En) => (
                "There's nothing wrong with you. Keep your coins.".to_owned(),
                "looks you over",
            ),
            (Self::Elsewhere(name, place), Lang::Id) => (
                format!("Aku bukan tabib. Temui {name}, {place}."),
                "menunjuk",
            ),
            (Self::Elsewhere(name, place), Lang::En) => (
                format!("I'm no healer. Go and see {name}, {place}."),
                "points",
            ),
            (Self::Nobody, Lang::Id) => (
                "Di sini tidak ada tabib. Balut lukamu dan banyaklah tidur.".to_owned(),
                "menggeleng",
            ),
            (Self::Nobody, Lang::En) => (
                "There's no healer here. Bind it and get some sleep.".to_owned(),
                "shakes their head",
            ),
        };
        (text, does.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Ailment, Cause, Site};
    use crate::culture::CultureKey;
    use crate::society::Witnesses;

    fn hurt(seed: u64) -> (Society, CharacterId) {
        let mut s = Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id);
        let today = s.date;
        let grown = |p: &&Person| p.alive() && (20..50).contains(&p.age(today));
        let who = s.people.iter().find(grown).unwrap().id.clone();
        for site in [Site::Chest, Site::LeftArm] {
            s.hurt(&who, site, 0.6, Cause::Blade, None, Witnesses::Nobody);
        }
        (s, who)
    }

    fn open(s: &Society, who: &CharacterId) -> f32 {
        s.get(who).unwrap().body.wounds.iter().map(|w| w.open).sum()
    }

    #[test]
    fn a_dressing_covers_one_wound_and_helps_at_once() {
        let (mut s, who) = hurt(3);
        let (was, weak) = (open(&s, &who), s.get(&who).unwrap().body.vigour);
        assert!(s.bind(&who));
        assert!(open(&s, &who) < was);
        assert!(s.get(&who).unwrap().body.vigour >= weak);
        assert!(s.bind(&who), "the second wound");
        assert!(!s.bind(&who), "nothing is left to bind");
        let saved = serde_json::to_string(&s.get(&who).unwrap().body).unwrap();
        assert!(saved.contains("bound"));
    }

    #[test]
    fn whoever_is_bound_or_sleeps_is_well_sooner() {
        let days = |binds: bool, sleeps: bool| {
            let (mut s, who) = hurt(5);
            if binds {
                while s.bind(&who) {}
            }
            for day in 0..60 {
                if s.get(&who).unwrap().body.wounds.is_empty() {
                    return day;
                }
                s.nourish(&who, 1.0, 1.0);
                if sleeps {
                    s.slept(&who, 1.0);
                }
                s.tick_day();
            }
            60
        };
        let (none, bound, slept, both) = (
            days(false, false),
            days(true, false),
            days(false, true),
            days(true, true),
        );
        assert!(bound < none && slept < none && both < bound.min(slept));
        println!("days until whole: {none} alone, {bound} bound, {slept} asleep, {both} both");
    }

    #[test]
    fn a_healer_costs_more_the_worse_it_is_and_does_more_than_a_dressing() {
        let (mut s, who) = hurt(7);
        s.sicken(&who, Ailment::WoundFever, 0.6);
        let dear = s.fee(&who).unwrap();
        let weak = s.get(&who).unwrap().body.vigour;
        s.treat(&who);
        let b = &s.get(&who).unwrap().body;
        assert!(b.vigour > weak && b.wounds.iter().all(|w| w.bound));
        assert!(b.illness.as_ref().unwrap().turned);
        assert!(s.fee(&who).unwrap() <= dear);
        s.heal(&who);
        assert_eq!(s.fee(&who), None);
    }

    #[test]
    fn every_place_has_one_healer_and_keeps_them() {
        for seed in 0..12 {
            for era in [Era::Neolithic, Era::Medieval, Era::Modern] {
                let mut s = Society::generate(seed, era, CultureKey::RiverCurrent, 40, Lang::Id);
                let all: Vec<_> = s.people.iter().map(|p| p.id.clone()).collect();
                let one = s.sure_healer(&all).expect("a healer");
                assert_eq!(s.sure_healer(&all), Some(one.clone()));
                assert!(!s.get(&one).unwrap().is_player);
            }
        }
    }

    #[test]
    fn only_a_plea_is_one() {
        for t in ["Tolong obati lukaku", "Bisa sembuhkan aku?", "Can you heal me?"] {
            assert_eq!(plea(t), Some(Plea::Treat), "{t}");
        }
        for t in ["Di mana tabib?", "Aku butuh tabib", "Where is the healer?"] {
            assert_eq!(plea(t), Some(Plea::Where), "{t}");
        }
        for t in [
            "Aku terluka.",
            "Ibuku sakit, siapa yang bisa obati dia?",
            "Kau tabib yang hebat.",
            "Kenapa kau sedih?",
        ] {
            assert_eq!(plea(t), None, "{t}");
        }
    }
}
