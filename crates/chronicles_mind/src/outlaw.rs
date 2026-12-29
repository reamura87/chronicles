//! How somebody came to live off others.
//!
//! Nobody is born a bandit. Each of them comes from a house with ancestors,
//! had a father, a trade and a place in the world, and something took it from
//! them. That is part of their life story like anybody else's: it shapes what
//! is left of their honesty and their kindness, what they say when they stop
//! somebody on the road, and what they answer when they are asked about it.
use crate::Society;
use crate::bond::{Bond, Kin};
use crate::era::Era;
use crate::family::{Ancestor, found_house};
use crate::lang::Lang;
use crate::person::Person;
use crate::personality::{Moment, Psyche, Theme};
use crate::rand::{pick, roll};
use crate::soul::{Rank, Sex};
use crate::work::{Job, Place, Trade, job, jobs_in};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// What took their old life from them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fall {
    /// They owed more than they had.
    Debt,
    /// Nothing grew, and there were mouths to feed.
    Hunger,
    /// They were driven out for something they had done.
    Banished,
    /// They fought for somebody who had no more use for them.
    Soldier,
    /// Others burned down what they had.
    Burned,
    /// They did not let their own go alone.
    Kin,
}

/// The past of an outlaw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Past {
    pub fall: Fall,
    /// Key of the trade they had, in [`crate::work::JOBS`].
    pub trade: String,
    pub father: String,
    pub year: i64,
    /// Whom they went with.
    #[serde(default)]
    pub with: Option<CharacterId>,
}

impl Fall {
    const ALONE: [Self; 5] = [
        Self::Debt,
        Self::Hunger,
        Self::Banished,
        Self::Soldier,
        Self::Burned,
    ];

    /// What is left of their honesty and of their kindness.
    fn leaves(self) -> [f32; 2] {
        match self {
            Self::Debt => [0.5, 0.5],
            Self::Hunger => [0.7, 0.8],
            Self::Banished => [0.25, 0.4],
            Self::Soldier => [0.5, 0.3],
            Self::Burned => [0.6, 0.45],
            Self::Kin => [0.55, 0.75],
        }
    }

    /// As it stands in their life story.
    fn moment(self, lang: Lang, trade: &str, with: &str) -> String {
        match (self, lang) {
            (Self::Debt, Lang::En) => {
                format!("everything they had as a {trade} went to pay a debt")
            }
            (Self::Debt, Lang::Id) => {
                format!("semua milik mereka sebagai {trade} habis untuk membayar utang")
            }
            (Self::Hunger, Lang::En) => {
                format!("a year without food, when the work of a {trade} fed nobody")
            }
            (Self::Hunger, Lang::Id) => {
                format!("tahun paceklik, saat kerja {trade} tidak memberi makan siapa pun")
            }
            (Self::Banished, Lang::En) => {
                format!("being driven from home for a theft, a {trade} no longer")
            }
            (Self::Banished, Lang::Id) => {
                format!("diusir dari kampung karena mencuri, tak lagi menjadi {trade}")
            }
            (Self::Soldier, Lang::En) => {
                format!("a {trade} sent to fight, and sent away without pay")
            }
            (Self::Soldier, Lang::Id) => {
                format!("seorang {trade} dikirim berperang, lalu dibuang tanpa upah")
            }
            (Self::Burned, Lang::En) => {
                format!("the night raiders burned the home of a {trade}")
            }
            (Self::Burned, Lang::Id) => {
                format!("malam ketika penjarah membakar rumah seorang {trade}")
            }
            (Self::Kin, Lang::En) => {
                format!("leaving the life of a {trade} so that {with} would not go alone")
            }
            (Self::Kin, Lang::Id) => {
                format!("meninggalkan hidup sebagai {trade} agar {with} tidak pergi sendirian")
            }
        }
    }
}

/// A trade somebody can lose: nothing one is born to or chosen for.
fn trade(seed: u64, key: u64, era: Era) -> Option<&'static Job> {
    let all: Vec<_> = jobs_in(era)
        .filter(|j| j.rank == Rank::Commoner && j.trade != Trade::Rule)
        .collect();
    (!all.is_empty()).then(|| *pick(seed, &[0xBA31, key], &all))
}

impl Society {
    /// `n` people who have left the law behind, some of them of one blood.
    pub(crate) fn fall_out(&mut self, n: usize) -> Vec<CharacterId> {
        let mut out: Vec<CharacterId> = Vec::new();
        let Some((culture, faith)) = self.people.first().map(|p| (p.culture, p.faith)) else {
            return out;
        };
        let mut last: Option<(u32, u32, Ancestor)> = None;
        for k in 0..n {
            let key = self.next_person;
            let draw = |salt: u64| roll(self.seed, &[salt, key]);
            let age = 22 + (draw(0xBA2D) * 20.) as i64;
            let sex = if draw(0xBA2E) < 0.7 {
                Sex::Male
            } else {
                Sex::Female
            };
            // The second of them has often come with the first.
            let kin = k == 1 && draw(0xBA2F) < 0.6;
            let fall = if kin {
                Fall::Kin
            } else {
                *pick(self.seed, &[0xBA30, key], &Fall::ALONE)
            };
            let since = 1 + (draw(0xBA32) * 5.) as i64;
            let year = self.date.year - since;
            let (house, home, father) = match last.clone().filter(|_| kin) {
                Some(l) => l,
                None => {
                    let id = self.houses.len() as u32;
                    let house =
                        found_house(self.seed, id, culture, self.era, self.date.year, id + 1);
                    let father = house.ancestors.iter().find(|a| a.sex == Sex::Male).cloned();
                    let name = house.name.clone();
                    self.houses.push(house);
                    let home = self.new_household(&name);
                    let h = &mut self.households[home as usize];
                    (h.wallet, h.food, h.comfort) = (0, 0.0, 0.0);
                    let Some(father) = father else { continue };
                    (id, home, father)
                }
            };
            last = Some((house, home, father.clone()));
            let born = self.date.year - age;
            let i = self.spawn(culture, house, home, sex, born, faith, vec![], None);
            let trade = trade(self.seed, key, self.era);
            let with = out.first().filter(|_| kin).cloned();
            let whose = with
                .as_ref()
                .and_then(|id| self.get(id))
                .map_or(String::new(), |p| p.name.clone());
            let work = |lang: Lang| {
                let own = lang.pick("labourer", "pekerja");
                trade.map_or(own, |j| j.name.get(lang)).to_lowercase()
            };
            let seed = self.seed;
            let day = self.day;
            let p = &mut self.people[i];
            p.job = None;
            p.rank = Rank::Commoner;
            p.place = Place::Wilds;
            let [honest, kind] = fall.leaves();
            p.traits.honesty *= honest;
            p.traits.agreeableness *= kind;
            p.refresh_dispositions();
            p.psyche = Psyche::form(seed, p, &self.rules.personality);
            let keep = self.rules.personality.moments.max(3);
            let mut moment = |year: i64, theme, weight, en, id| {
                let day = day - (self.date.year - year) * 365;
                let moment = Moment {
                    day,
                    year,
                    theme,
                    weight,
                    en,
                    id,
                };
                p.psyche.remember(moment, keep);
            };
            let dad = &father.name;
            moment(
                born + 9,
                Theme::Love,
                0.5,
                format!("learning to work beside their father {dad}"),
                format!("belajar bekerja di sisi ayahnya, {dad}"),
            );
            moment(
                year,
                Theme::Loss,
                0.95,
                fall.moment(Lang::En, &work(Lang::En), &whose),
                fall.moment(Lang::Id, &work(Lang::Id), &whose),
            );
            moment(
                year,
                Theme::Survival,
                0.6,
                "the first winter on the road, by a fire with strangers".to_owned(),
                "musim dingin pertama di jalanan, di dekat api bersama orang asing".to_owned(),
            );
            let id = p.id.clone();
            let past = Past {
                fall,
                trade: trade.map_or(String::new(), |j| j.key.to_owned()),
                father: father.name,
                year,
                with,
            };
            self.board.pasts.insert(id.clone(), past);
            out.push(id);
        }
        // They know each other and nobody else.
        for a in &out {
            for b in out.iter().filter(|b| *b != a) {
                let of = |id: &CharacterId| self.get(id).map(|p| p.house);
                let bond = if of(a) == of(b) {
                    Bond::kin(Kin::Sibling, 0.7)
                } else {
                    Bond {
                        familiarity: 0.6,
                        affection: 0.3,
                        ..Bond::default()
                    }
                };
                if let Some(p) = self.get_mut(a) {
                    p.bonds.insert(b.clone(), bond);
                }
            }
        }
        out
    }

    fn past(&self, id: &CharacterId) -> Option<(&Person, &Past)> {
        Some((self.get(id)?, self.board.pasts.get(id)?))
    }

    /// How one of them asks for `sum` coins, and politely.
    pub fn robs(&self, id: &CharacterId, sum: u64, lang: Lang) -> String {
        let en = lang == Lang::En;
        let Some((p, past)) = self.past(id) else {
            return if en {
                format!("Greetings, friend. Leave {sum} coins with us, and you pass in safety.")
            } else {
                format!(
                    "Salam, kawan. Titipkan {sum} koin pada kami, dan kau lewat dengan selamat."
                )
            };
        };
        let name = &p.name;
        match (past.fall, en) {
            (Fall::Debt, true) => format!(
                "Greetings, friend. I am {name}. Others took all I had, and politely too. {sum} coins, and you pass in safety."
            ),
            (Fall::Debt, false) => format!(
                "Salam, kawan. Aku {name}. Dulu hartaku juga diambil orang dengan sopan. {sum} koin, dan kau lewat dengan selamat."
            ),
            (Fall::Hunger, true) => format!(
                "Forgive me. I am {name}, and we have not eaten in days. {sum} coins, please, and nobody gets hurt."
            ),
            (Fall::Hunger, false) => format!(
                "Maafkan aku. Aku {name}, dan kami sudah berhari-hari tidak makan. Tolong, {sum} koin saja, dan tidak ada yang terluka."
            ),
            (Fall::Banished, true) => format!(
                "Easy now. They call me {name}, and no town will have me. Leave {sum} coins, and we have never met."
            ),
            (Fall::Banished, false) => format!(
                "Tenang saja. Namaku {name}, tidak ada kampung yang mau menerimaku. Tinggalkan {sum} koin, dan kita tidak pernah bertemu."
            ),
            (Fall::Soldier, true) => format!(
                "Halt, traveller. {name}, once a soldier. Nobody paid me for my blood, so you will: {sum} coins, and I keep the road safe for you."
            ),
            (Fall::Soldier, false) => format!(
                "Berhenti dulu. Aku {name}, bekas prajurit. Darahku tak pernah dibayar, jadi kaulah yang membayar: {sum} koin, dan jalan ini aman bagimu."
            ),
            (Fall::Burned, true) => format!(
                "Good day. I am {name}. My house is ash, and yours still stands. {sum} coins is little to ask of you."
            ),
            (Fall::Burned, false) => format!(
                "Selamat bertemu. Aku {name}. Rumahku tinggal abu, sedangkan rumahmu masih berdiri. {sum} koin tidak banyak bagimu."
            ),
            (Fall::Kin, true) => format!(
                "Please, no trouble. I am {name}, and I look after my own out here. {sum} coins, and we part as friends."
            ),
            (Fall::Kin, false) => format!(
                "Tolong, jangan cari masalah. Aku {name}, dan aku menjaga keluargaku di sini. {sum} koin, lalu kita berpisah baik-baik."
            ),
        }
    }

    /// What one of them answers when they are asked how it came to this.
    pub fn confesses(&self, id: &CharacterId, lang: Lang) -> Option<String> {
        let (_, past) = self.past(id)?;
        let own = lang.pick("labourer", "pekerja");
        let work = job(&past.trade)
            .map_or(own, |j| j.name.get(lang))
            .to_lowercase();
        let dad = &past.father;
        let years = (self.date.year - past.year).max(1);
        let with = past.with.as_ref().and_then(|id| self.get(id));
        let with = with.map_or(lang.pick("my own", "saudaraku"), |p| p.name.as_str());
        let en = lang == Lang::En;
        Some(match (past.fall, en) {
            (Fall::Debt, true) => format!(
                "I was a {work}, like my father {dad}. A debt ate it all, {years} years ago. Nobody asked me then how I would live."
            ),
            (Fall::Debt, false) => format!(
                "Dulu aku {work}, seperti ayahku, {dad}. Utang menelan semuanya {years} tahun lalu. Waktu itu tak ada yang bertanya aku harus hidup dari apa."
            ),
            (Fall::Hunger, true) => format!(
                "I was a {work}. Then came the hungry year, and I buried my father {dad} in it. Since then I take what I need."
            ),
            (Fall::Hunger, false) => format!(
                "Dulu aku {work}. Lalu datang tahun paceklik, dan di tahun itu kukuburkan ayahku, {dad}. Sejak itu kuambil apa yang kubutuhkan."
            ),
            (Fall::Banished, true) => format!(
                "I stole, once, when I was a {work}. They drove me out, and my father {dad} looked away. A thief they wanted, a thief they got."
            ),
            (Fall::Banished, false) => format!(
                "Aku pernah mencuri, sekali, waktu masih jadi {work}. Aku diusir, dan ayahku, {dad}, memalingkan muka. Mereka mau pencuri, ya inilah aku."
            ),
            (Fall::Soldier, true) => format!(
                "They took me from my work as a {work} and put a blade in my hand. When the fighting was over there was no pay and no way home. The blade I kept."
            ),
            (Fall::Soldier, false) => format!(
                "Aku {work}, lalu mereka menaruh senjata di tanganku. Setelah perang usai tidak ada upah, tidak ada jalan pulang. Senjatanya kusimpan."
            ),
            (Fall::Burned, true) => format!(
                "Raiders burned our house {years} years ago, with my father {dad} in it. I was a {work}. Nobody came to help. So tell me about the law."
            ),
            (Fall::Burned, false) => format!(
                "Penjarah membakar rumah kami {years} tahun lalu, ayahku, {dad}, ada di dalamnya. Aku cuma {work}. Tak ada yang menolong. Jadi jangan bicara soal hukum."
            ),
            (Fall::Kin, true) => format!(
                "I had a good life as a {work}. But {with} had to go, and we are of one blood. Our father {dad} would have wanted it so."
            ),
            (Fall::Kin, false) => format!(
                "Hidupku baik sebagai {work}. Tapi {with} harus pergi, dan kami sedarah. Ayah kami, {dad}, pasti ingin begitu."
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;

    #[test]
    fn everyone_on_the_road_comes_from_somewhere() {
        let mut falls = std::collections::BTreeMap::new();
        let mut siblings = 0;
        for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
            for seed in (0..16_u64).map(|k| k * 0x9E37_79B9 + 5) {
                let make = || {
                    let mut s =
                        Society::generate(seed, era, CultureKey::RiverCurrent, 12, Lang::Id);
                    let band = s.fall_out(3);
                    (s, band)
                };
                let (s, band) = make();
                assert_eq!(band.len(), 3);
                let (again, _) = make();
                for id in &band {
                    let p = s.get(id).unwrap();
                    let past = &s.board.pasts[id];
                    assert_eq!(again.board.pasts[id], *past);
                    assert_eq!(p.psyche.moments.len(), 3, "a childhood, a loss, a road");
                    assert!(p.psyche.formed && job(&past.trade).is_some());
                    let house = &s.houses[p.house as usize];
                    assert!(house.ancestors.iter().any(|a| a.name == past.father));
                    assert!(past.year > p.birth.year + 14 && past.year < s.date.year);
                    for lang in [Lang::En, Lang::Id] {
                        let asks = s.robs(id, 7, lang);
                        assert!(asks.contains(&p.name) && asks.contains('7'), "{asks}");
                        let tells = s.confesses(id, lang).unwrap();
                        assert!(!tells.contains("  ") && tells.len() < 260, "{tells}");
                        let old = &p.psyche.moments[0];
                        assert!(!old.text(lang).contains("  "), "{old:?}");
                    }
                    if past.fall == Fall::Kin {
                        siblings += 1;
                        let of = past.with.as_ref().unwrap();
                        assert_eq!(p.kin_of(of), Some(Kin::Sibling));
                        assert_eq!(s.get(of).unwrap().house, p.house);
                    }
                    *falls.entry(format!("{:?}", past.fall)).or_insert(0) += 1;
                }
            }
        }
        println!("{siblings} of 48: {falls:?}");
        assert_eq!(falls.len(), 6, "{falls:?}");
        assert!(siblings > 8, "{siblings}");
    }
}
