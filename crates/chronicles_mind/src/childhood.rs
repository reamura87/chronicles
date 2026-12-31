//! Being young, and what a hard youth leaves behind.
//!
//! Up to three somebody is carried, up to ten they are a child, and until
//! they are of age they are half grown. [`stature`] and [`head`] say how the
//! body of that age compares with the one it will be.
//!
//! In bad times children are carried off and made to work. [`Bondage`] is the
//! story of that, told in chapters with a choice in each of them. It is a
//! story of endurance: what is told is hunger, work, fear, friendship and the
//! way home, and nothing that is done to a body is ever shown or described.
//! Whoever comes out of it is marked by how they went through it: their will,
//! what they learned and whom they looked after become part of the grown up.
use crate::lang::{Bi, Lang};
use crate::person::Person;
use crate::personality::{Moment, Theme};
use crate::rand::{clamp01, hash_str, roll};
use crate::society::Society;
use crate::soul::{Need, Rank};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// Nobody younger than this is grown up, whatever the rules of a world say.
pub const GROWN: u32 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Carried and minded.
    Infant,
    Child,
    Teen,
    Grown,
}

impl Stage {
    pub fn of(age: u32) -> Self {
        match age {
            0..=3 => Self::Infant,
            4..=10 => Self::Child,
            11..GROWN => Self::Teen,
            _ => Self::Grown,
        }
    }
}

/// Between the values for whole years.
fn along(table: &[f32], age: f32) -> f32 {
    let last = table.len() - 1;
    let at = age.clamp(0.0, last as f32);
    let k = (at as usize).min(last - 1);
    table[k] + (table[k + 1] - table[k]) * (at - k as f32)
}

/// How tall they are, as a share of what they will be.
pub fn stature(age: f32) -> f32 {
    // Median heights of growing children against those of grown people.
    const TALL: [f32; 19] = [
        0.29, 0.44, 0.51, 0.56, 0.60, 0.64, 0.68, 0.71, 0.745, 0.775, 0.805, 0.835, 0.87, 0.91,
        0.945, 0.97, 0.985, 0.995, 1.0,
    ];
    along(&TALL, age)
}

/// How large the head is against the rest of the body, next to a grown up's.
pub fn head(age: f32) -> f32 {
    const LARGE: [f32; 19] = [
        1.80, 1.62, 1.52, 1.45, 1.39, 1.34, 1.30, 1.26, 1.23, 1.20, 1.17, 1.15, 1.12, 1.09, 1.07,
        1.05, 1.03, 1.01, 1.0,
    ];
    along(&LARGE, age)
}

/// How long the legs are against the rest of the body, next to a grown up's.
/// They grow for longer than the trunk does, and last of all.
pub fn legs(age: f32) -> f32 {
    const LONG: [f32; 19] = [
        0.72, 0.77, 0.81, 0.84, 0.865, 0.885, 0.90, 0.915, 0.93, 0.942, 0.955, 0.967, 0.978, 0.987,
        0.993, 0.997, 1.0, 1.0, 1.0,
    ];
    along(&LONG, age)
}

/// How somebody goes through a day of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    /// Holds on to who they are.
    Defy,
    /// Learns whatever there is to learn.
    Learn,
    /// Looks after somebody who has it worse.
    Care,
}

impl Way {
    pub const ALL: [Self; 3] = [Self::Defy, Self::Learn, Self::Care];
}

/// How it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Freed {
    Escaped,
    Ransomed,
    Rescued,
}

/// Somebody who is held against their will, and made to work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bondage {
    pub since: i64,
    /// Who holds them.
    pub by: Option<CharacterId>,
    /// Chapters they have lived through.
    pub chapter: u8,
    /// What has not been broken, what they learned, and whom they have.
    pub will: f32,
    pub craft: f32,
    pub ties: f32,
    /// How they were seen before.
    pub rank: Rank,
}

/// One chapter: what happens, and three ways to meet it.
pub struct Chapter {
    pub told: Bi,
    pub ways: [Bi; 3],
}

/// Chapters before anybody can try to get away.
pub const ENDURES: u8 = 3;
/// Days between two chapters.
pub const EVERY: i64 = 2;

static CHAPTERS: [Chapter; 7] = [
    Chapter {
        told: Bi::new(
            "They took your name on the first day and called you 'boy' or 'girl'. In the dark you \
             say your own name to yourself.",
            "Di hari pertama mereka mengambil namamu dan hanya memanggilmu 'bocah'. Dalam gelap \
             kau mengucapkan namamu sendiri.",
        ),
        ways: [
            Bi::new("Say it aloud", "Ucapkan keras-keras"),
            Bi::new("Learn all their names", "Hafalkan nama mereka semua"),
            Bi::new("Ask the others theirs", "Tanyakan nama anak lain"),
        ],
    },
    Chapter {
        told: Bi::new(
            "Water, wood, water again. By evening the bucket is heavier than you are.",
            "Air, kayu, lalu air lagi. Menjelang malam ember itu lebih berat daripada tubuhmu.",
        ),
        ways: [
            Bi::new("Do not let them see you tire", "Jangan perlihatkan lelahmu"),
            Bi::new("Find the easier way to carry", "Cari cara memikul yang lebih ringan"),
            Bi::new("Carry a smaller one's share", "Pikul bagian anak yang lebih kecil"),
        ],
    },
    Chapter {
        told: Bi::new(
            "There is one bowl for four. The smallest one looks at it and says nothing.",
            "Hanya ada satu mangkuk untuk berempat. Yang paling kecil menatapnya tanpa bicara.",
        ),
        ways: [
            Bi::new("Demand more", "Tuntut lebih banyak"),
            Bi::new("Learn which plants can be eaten", "Pelajari tanaman yang bisa dimakan"),
            Bi::new("Give the smallest your half", "Berikan setengah bagianmu"),
        ],
    },
    Chapter {
        told: Bi::new(
            "An old captive mends harness by the fire. Her hands know things nobody here values.",
            "Seorang tawanan tua memperbaiki tali kekang di dekat api. Tangannya tahu hal-hal yang \
             tak dihargai siapa pun di sini.",
        ),
        ways: [
            Bi::new("Ask her how she endures", "Tanyakan caranya bertahan"),
            Bi::new("Learn the work from her", "Belajar kerajinan darinya"),
            Bi::new("Bring her wood for the night", "Bawakan kayu untuk malamnya"),
        ],
    },
    Chapter {
        told: Bi::new(
            "Something was stolen, and they want a name. They look at you.",
            "Ada yang dicuri, dan mereka menuntut sebuah nama. Mereka menatapmu.",
        ),
        ways: [
            Bi::new("Stay silent", "Tetap diam"),
            Bi::new("Talk your way out of it", "Berkelit dengan kata-kata"),
            Bi::new("Stand before the others", "Berdiri di depan yang lain"),
        ],
    },
    Chapter {
        told: Bi::new(
            "From the hill one sees smoke, as thin as a thread. It could be home.",
            "Dari atas bukit tampak asap setipis benang. Barangkali itu rumah.",
        ),
        ways: [
            Bi::new("Swear to go back", "Bersumpah akan kembali"),
            Bi::new("Remember the way and the stars", "Ingat jalannya dan bintang-bintang"),
            Bi::new("Tell the little ones of home", "Ceritakan rumah kepada yang kecil"),
        ],
    },
    Chapter {
        told: Bi::new(
            "It rains, and the one on watch has fallen asleep.",
            "Hujan turun, dan yang berjaga tertidur.",
        ),
        ways: [
            Bi::new("Wait no longer in fear", "Berhenti merasa takut"),
            Bi::new("Loosen the rope a little more", "Longgarkan tali sedikit lagi"),
            Bi::new("Whisper a plan to the others", "Bisikkan rencana kepada yang lain"),
        ],
    },
];

impl Bondage {
    /// What happens to them now.
    pub fn now(&self) -> &'static Chapter {
        &CHAPTERS[usize::from(self.chapter) % CHAPTERS.len()]
    }

    /// Whether they know enough of the place to try to get away.
    pub fn ready(&self) -> bool {
        self.chapter >= ENDURES
    }

    /// How likely it is that they get away tonight. Those who know the way
    /// and those who help each other get farther than the merely brave.
    pub fn chance(&self) -> f32 {
        if !self.ready() {
            return 0.0;
        }
        (0.10 + 0.30 * self.will + 0.35 * self.craft + 0.25 * self.ties).clamp(0.0, 0.9)
    }

    fn lives(&mut self, way: Way) {
        let grow = |x: &mut f32, by: f32| *x = clamp01(*x + by * (1.0 - *x));
        match way {
            Way::Defy => grow(&mut self.will, 0.30),
            Way::Learn => grow(&mut self.craft, 0.30),
            Way::Care => grow(&mut self.ties, 0.30),
        }
        // Every day of it wears somebody down; whoever is not alone, less.
        self.will = clamp01(self.will - 0.05 * (1.0 - 0.7 * self.ties));
        self.chapter = self.chapter.saturating_add(1);
    }

    /// What has carried them through.
    fn strongest(&self) -> Way {
        let all = [
            (self.will, Way::Defy),
            (self.craft, Way::Learn),
            (self.ties, Way::Care),
        ];
        let first = |a: (f32, Way), b: (f32, Way)| if b.0 > a.0 { b } else { a };
        all.into_iter().reduce(first).expect("three of them").1
    }
}

impl Society {
    /// Too young for love, for war and for a sword drawn on them.
    pub fn minor(&self, who: &CharacterId) -> bool {
        self.get(who).is_some_and(|p| p.age(self.date) < GROWN)
    }

    pub fn stage(&self, who: &CharacterId) -> Option<Stage> {
        self.get(who).map(|p| Stage::of(p.age(self.date)))
    }

    /// The living infants who are carried by `who`: by their mother if she is
    /// among `here`, and else by their father.
    pub fn minds_infant(&self, who: &CharacterId, here: &[CharacterId]) -> Option<&Person> {
        let p = self.get(who).filter(|p| p.alive())?;
        p.children.iter().find_map(|id| {
            let c = self.get(id)?;
            if !c.alive() || Stage::of(c.age(self.date)) != Stage::Infant {
                return None;
            }
            let present = |id: &&CharacterId| here.contains(id) && self.get(id).is_some_and(|p| p.alive());
            let mut parents: Vec<&CharacterId> = c.parents.iter().filter(present).collect();
            parents.sort_by_key(|id| self.get(id).map(|p| p.sex != crate::soul::Sex::Female));
            (parents.first() == Some(&who)).then_some(c)
        })
    }

    /// A child of `parent`, `years` old, who has been here all along. For
    /// places whose people were made without any.
    pub fn raise(&mut self, parent: &CharacterId, years: u32) -> Option<CharacterId> {
        let i = self.idx(parent)?;
        let p = &self.people[i];
        let other = p.spouse.as_ref().and_then(|s| self.idx(s));
        let old = |k: usize| self.people[k].age(self.date) >= years + GROWN;
        if !p.alive() || !old(i) || other.is_some_and(|k| !old(k)) {
            return None;
        }
        let (people, house, home, faith) = (p.culture, p.house, p.household, p.faith);
        let house = if (house as usize) < self.houses.len() { house } else { 0 };
        let key = [0xB0F, hash_str(&parent.0), u64::from(years), self.people.len() as u64];
        let sex = if roll(self.seed, &key) < 0.5 {
            crate::soul::Sex::Female
        } else {
            crate::soul::Sex::Male
        };
        let mut parents = vec![i];
        parents.extend(other);
        let born = self.date.year - i64::from(years);
        let child = self.spawn(people, house, home, sex, born, faith, parents, None);
        // Their birthday this year may still be to come.
        if self.people[child].age(self.date) < years {
            self.people[child].birth.year -= 1;
        }
        Some(self.people[child].id.clone())
    }

    /// Carries `who` off to work for `by`. Only somebody who is no longer
    /// carried, and not yet grown, and not held already.
    pub fn capture(&mut self, who: &CharacterId, by: Option<CharacterId>) -> bool {
        let (day, date) = (self.day, self.date);
        let Some(p) = self.get_mut(who) else {
            return false;
        };
        let stage = Stage::of(p.age(date));
        if !p.alive() || p.bondage.is_some() || !matches!(stage, Stage::Child | Stage::Teen) {
            return false;
        }
        p.bondage = Some(Bondage {
            since: day,
            by,
            chapter: 0,
            will: clamp01(0.35 + 0.35 * (1.0 - p.traits.emotionality)),
            craft: 0.1 + 0.2 * p.traits.openness,
            ties: 0.1 + 0.2 * p.traits.agreeableness,
            rank: p.rank,
        });
        p.rank = Rank::Unfree;
        p.needs.add(Need::Safety, -0.5);
        p.needs.add(Need::Belonging, -0.4);
        true
    }

    /// They live through one chapter in this way.
    pub fn endure(&mut self, who: &CharacterId, way: Way) -> bool {
        let Some(p) = self.get_mut(who) else {
            return false;
        };
        let Some(b) = &mut p.bondage else {
            return false;
        };
        b.lives(way);
        p.needs.add(Need::Hunger, -0.08);
        p.needs.add(Need::Rest, -0.10);
        true
    }

    /// They try to get away: true if they are free now. Whoever is caught has
    /// lost some courage, and learned something about the place.
    pub fn flee_bondage(&mut self, who: &CharacterId) -> bool {
        let (seed, key) = (self.seed, hash_str(&who.0));
        let Some(b) = self.get_mut(who).and_then(|p| p.bondage.as_mut()) else {
            return false;
        };
        let luck = roll(seed, &[0xB0D, key, u64::from(b.chapter)]);
        if luck < b.chance() {
            return self.set_free(who, Freed::Escaped);
        }
        b.will = clamp01(b.will - 0.08);
        b.craft = clamp01(b.craft + 0.08);
        b.chapter = b.chapter.saturating_add(1);
        false
    }

    /// Coins asked for the freedom of somebody.
    pub fn ransom(&self, who: &CharacterId) -> Option<u64> {
        let p = self.get(who)?;
        let b = p.bondage.as_ref()?;
        Some(12 + 6 * (b.rank as u64) + (20.0 * b.craft) as u64)
    }

    /// They are free, and take with them what the time has made of them.
    pub fn set_free(&mut self, who: &CharacterId, how: Freed) -> bool {
        let (day, date) = (self.day, self.date);
        let keep = self.rules.personality.moments.max(3);
        let Some(p) = self.get_mut(who) else {
            return false;
        };
        let Some(b) = p.bondage.take() else {
            return false;
        };
        p.rank = b.rank;
        let t = &mut p.traits;
        let toward = |x: &mut f32, to: f32, by: f32| *x = clamp01(*x + (to - *x) * by);
        // A will that held makes steady, one that broke leaves afraid.
        toward(&mut t.emotionality, 1.0 - b.will, 0.45);
        toward(&mut t.conscientiousness, 1.0, 0.30 * b.craft);
        toward(&mut t.openness, 1.0, 0.20 * b.craft);
        toward(&mut t.agreeableness, 1.0, 0.45 * b.ties);
        toward(&mut p.values.freedom, 1.0, 0.7);
        toward(&mut p.values.benevolence, 1.0, 0.6 * b.ties);
        toward(&mut p.values.achievement, 1.0, 0.4 * b.craft);
        toward(&mut p.values.security, 1.0, 0.3 * (1.0 - b.will));
        p.skill = clamp01(p.skill + 0.25 * b.craft);
        p.needs.add(Need::Safety, 0.4);
        p.needs.add(Need::Esteem, 0.3 * b.will);
        p.refresh_dispositions();
        let (en, id) = b.strongest().ends(how);
        p.think(day, en.to_owned(), id.to_owned());
        p.psyche.remember(
            Moment {
                day,
                year: date.year,
                theme: match how {
                    Freed::Escaped => Theme::Survival,
                    Freed::Ransomed => Theme::Love,
                    Freed::Rescued => Theme::Kindness,
                },
                // Nothing in a life weighs more.
                weight: 0.97,
                en: en.to_owned(),
                id: id.to_owned(),
            },
            keep,
        );
        true
    }

    /// Those who are held and not played live through it in their own way,
    /// and some of them get away.
    pub(crate) fn daily_bondage(&mut self) {
        let held: Vec<(CharacterId, Way, bool)> = self
            .people
            .iter()
            .filter(|p| p.alive() && !p.is_player)
            .filter_map(|p| {
                let b = p.bondage.as_ref()?;
                let due = self.day > b.since && (self.day - b.since) % EVERY == 0;
                let t = &p.traits;
                let key = [0xB0E, hash_str(&p.id.0), self.day as u64];
                let r = roll(self.seed, &key) * (1.5 + t.openness + t.agreeableness);
                let way = match r {
                    r if r < 1.0 - 0.5 * t.emotionality => Way::Defy,
                    r if r < 1.5 + t.openness - 0.5 * t.emotionality => Way::Learn,
                    _ => Way::Care,
                };
                due.then(|| (p.id.clone(), way, b.ready()))
            })
            .collect();
        for (id, way, ready) in held {
            self.endure(&id, way);
            if ready {
                self.flee_bondage(&id);
            }
        }
        // With whoever held them gone, nobody holds them any more.
        let dead = |id: &CharacterId| self.get(id).is_none_or(|p| !p.alive());
        let left: Vec<CharacterId> = self
            .people
            .iter()
            .filter(|p| p.bondage.as_ref().and_then(|b| b.by.as_ref()).is_some_and(dead))
            .map(|p| p.id.clone())
            .collect();
        for id in left {
            self.set_free(&id, Freed::Rescued);
        }
    }
}

impl Way {
    /// What they will say of it when they are asked who they are.
    fn ends(self, how: Freed) -> (&'static str, &'static str) {
        match (self, how) {
            (Self::Defy, Freed::Escaped) => (
                "I was a captive as a child. They never broke me, and one night I walked away.",
                "Waktu kecil aku pernah ditawan. Mereka tak pernah mematahkanku, dan suatu malam aku pergi.",
            ),
            (Self::Learn, Freed::Escaped) => (
                "As a captive child I learned all their ways, and then I used them to get out.",
                "Sebagai anak tawanan aku mempelajari semua kebiasaan mereka, lalu memakainya untuk kabur.",
            ),
            (Self::Care, Freed::Escaped) => (
                "We were captive children together. I did not leave until the smallest could come too.",
                "Kami sama-sama anak tawanan. Aku tak pergi sebelum yang paling kecil bisa ikut.",
            ),
            (Self::Defy, Freed::Ransomed) => (
                "Somebody paid for my freedom when I was a child. I never bowed to anyone again.",
                "Ada yang menebus kebebasanku waktu aku kecil. Sejak itu aku tak pernah tunduk lagi.",
            ),
            (Self::Learn, Freed::Ransomed) => (
                "I was bought free as a child, with a trade in my hands that nobody could take.",
                "Aku ditebus waktu kecil, dengan keterampilan di tangan yang tak bisa dirampas siapa pun.",
            ),
            (Self::Care, Freed::Ransomed) => (
                "I was bought free as a child. I still think of those who stayed behind.",
                "Aku ditebus waktu kecil. Sampai kini aku masih memikirkan mereka yang tertinggal.",
            ),
            (Self::Defy, Freed::Rescued) => (
                "They held me as a child, until somebody came. I had not given up.",
                "Mereka menawanku waktu kecil, sampai ada yang datang. Aku belum pernah menyerah.",
            ),
            (Self::Learn, Freed::Rescued) => (
                "I was a captive child until somebody came for us. What I learned there feeds me now.",
                "Aku anak tawanan sampai seseorang datang. Yang kupelajari di sana kini menghidupiku.",
            ),
            (Self::Care, Freed::Rescued) => (
                "Somebody came for us when we were captive children. Now I am the one who comes.",
                "Seseorang datang menolong kami, anak-anak tawanan. Kini akulah yang datang menolong.",
            ),
        }
    }
}

/// A small thing a child says, by what is on its mind.
pub fn chatter(age: u32, draw: u64, lang: Lang) -> &'static str {
    static SMALL: [Bi; 8] = [
        Bi::new("Look, I found a snail!", "Lihat, aku menemukan siput!"),
        Bi::new("Are you big enough to lift a horse?", "Kau kuat angkat kuda tidak?"),
        Bi::new("I can count to twenty. Almost.", "Aku bisa menghitung sampai dua puluh. Hampir."),
        Bi::new("Why is the sky up there?", "Kenapa langit ada di atas?"),
        Bi::new("I lost a tooth. See?", "Gigiku copot. Lihat?"),
        Bi::new("Catch me if you can!", "Kejar aku kalau bisa!"),
        Bi::new("My stick is a sword. Yours is only a stick.", "Tongkatku ini pedang. Punyamu cuma tongkat."),
        Bi::new("Mother says I ask too much. Do I?", "Kata Ibu aku terlalu banyak tanya. Masa?"),
    ];
    static HALF: [Bi; 7] = [
        Bi::new("I am not a child any more, you know.", "Aku sudah bukan anak kecil lagi, tahu."),
        Bi::new("Everybody tells me what to do. Do they tell you?", "Semua orang menyuruhku. Kau juga disuruh-suruh?"),
        Bi::new("One day I will see what lies behind those hills.", "Suatu hari aku mau lihat apa di balik bukit itu."),
        Bi::new("Can you teach me something? Anything useful.", "Ajari aku sesuatu, dong. Apa saja yang berguna."),
        Bi::new("I did half the work and got none of the thanks.", "Setengahnya aku yang kerjakan, tapi tak ada yang berterima kasih."),
        Bi::new("Were you afraid of things at my age?", "Waktu seumurku, kau takut apa?"),
        Bi::new("Do not tell my father I was up on the roof.", "Jangan bilang ayahku kalau aku naik ke atap."),
    ];
    let all: &[Bi] = if age <= 10 { &SMALL } else { &HALF };
    all[(draw % all.len() as u64) as usize].get(lang)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{culture::CultureKey, era::Era};

    fn village(seed: u64) -> Society {
        Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id)
    }

    fn aged(s: &mut Society, k: usize, years: i64) -> CharacterId {
        let p = &mut s.people[k].birth;
        (p.year, p.month, p.day) = (s.date.year - years, 1, 1);
        s.people[k].id.clone()
    }

    #[test]
    fn bodies_grow_up_without_a_jump() {
        let mut last = (0.0, 9.0);
        for k in 0..=200 {
            let age = k as f32 / 10.0;
            let now = (stature(age), head(age));
            assert!(now.0 >= last.0 && now.1 <= last.1, "{age}");
            assert!(k == 0 || now.0 - last.0 < 0.02, "{age}");
            last = now;
        }
        assert_eq!(last, (1.0, 1.0));
        use Stage::*;
        assert_eq!([3, 4, 10, 11, 17, 18].map(Stage::of), [Infant, Child, Child, Teen, Teen, Grown]);
    }

    #[test]
    fn only_the_young_are_carried_off_and_never_the_infants() {
        let mut s = village(4);
        for (years, taken) in [(2, false), (4, true), (12, true), (17, true), (18, false), (40, false)] {
            let who = aged(&mut s, 5, years);
            s.people[5].bondage = None;
            assert_eq!(s.capture(&who, None), taken, "{years}");
            assert!(!taken || !s.capture(&who, None), "twice");
        }
    }

    #[test]
    fn how_they_went_through_it_is_who_they_become() {
        let after = |way: Way| {
            let mut s = village(7);
            let who = aged(&mut s, 6, 12);
            let before = s.get(&who).unwrap().clone();
            assert!(s.capture(&who, None));
            assert_eq!(s.get(&who).unwrap().rank, Rank::Unfree);
            assert!(s.get(&who).unwrap().bondage.as_ref().unwrap().chance() == 0.0);
            for _ in 0..6 {
                assert!(s.endure(&who, way));
            }
            assert!(s.get(&who).unwrap().bondage.as_ref().unwrap().chance() > 0.35);
            assert!(s.set_free(&who, Freed::Rescued) && !s.set_free(&who, Freed::Rescued));
            let p = s.get(&who).unwrap().clone();
            assert!(p.bondage.is_none() && p.rank == before.rank);
            assert!(p.psyche.moments.iter().any(|m| m.theme == Theme::Kindness && m.weight > 0.9));
            assert!(p.values.freedom > before.values.freedom);
            (before, p)
        };
        let (b, defy) = after(Way::Defy);
        let (_, learn) = after(Way::Learn);
        let (_, care) = after(Way::Care);
        assert!(defy.traits.emotionality < care.traits.emotionality);
        assert!(learn.skill > b.skill + 0.1 && learn.skill > defy.skill);
        assert!(care.traits.agreeableness > defy.traits.agreeableness);
    }

    #[test]
    fn those_who_are_held_find_their_way_home() {
        let mut home = 0;
        for seed in 1..9 {
            let mut s = village(seed);
            let who = aged(&mut s, 8, 9);
            assert!(s.capture(&who, None));
            for _ in 0..60 {
                s.tick_day();
            }
            home += usize::from(s.get(&who).is_some_and(|p| p.bondage.is_none()));
        }
        assert!(home >= 6, "{home} of 8");
    }

    #[test]
    fn nobody_is_held_by_the_dead() {
        let mut s = village(3);
        let (who, by) = (aged(&mut s, 5, 8), aged(&mut s, 0, 40));
        assert!(s.capture(&who, Some(by)));
        s.people[0].death = Some(s.date);
        s.tick_day();
        assert!(s.get(&who).unwrap().bondage.is_none());
    }

    #[test]
    fn a_child_that_is_raised_has_parents_old_enough() {
        let mut s = village(5);
        let parent = aged(&mut s, 0, 40);
        s.people[0].spouse = None;
        assert_eq!(s.raise(&parent, 30), None);
        let child = s.raise(&parent, 7).unwrap();
        let p = s.get(&child).unwrap();
        assert_eq!((p.age(s.date), p.parents.as_slice()), (7, &[parent.clone()][..]));
        assert!(s.get(&parent).unwrap().children.contains(&child));
        assert!(s.minor(&child) && p.job.is_none());
        // Whoever is carried is carried by one of them.
        let small = s.raise(&parent, 1).unwrap();
        let here = [parent.clone()];
        assert_eq!(s.minds_infant(&parent, &here).map(|c| c.id.clone()), Some(small));
        assert!(s.minds_infant(&child, &here).is_none());
    }

    #[test]
    fn older_saves_know_nothing_of_it() {
        let s = village(2);
        let mut v = serde_json::to_value(&s.people[0]).unwrap();
        assert!(v.as_object().unwrap().get("bondage").is_none());
        v.as_object_mut().unwrap().remove("bondage");
        assert_eq!(serde_json::from_value::<Person>(v).unwrap(), s.people[0]);
    }
}
