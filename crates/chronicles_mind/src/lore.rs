//! Where somebody comes from: their family tree, whether they are bound to
//! anybody, how they came to their trade, and their life year by year.
//!
//! Nothing here is stored. All of it is read from the people, the houses and
//! the seed, so an old save has it too, and it is the same every time it is
//! asked for. What the simulation knows comes first; only what it never held
//! (the parents of the founders) is filled in, from the ancestors of the
//! house where one of them fits.
use crate::Society;
use crate::bond::{Kin, Romance};
use crate::culture::culture;
use crate::lang::{Bi, Lang, tokenize};
use crate::person::Person;
use crate::personality::Theme;
use crate::rand::{hash_str, index, pick, roll};
use crate::soul::Sex;
use crate::work::{Job, Trade, job};
use chronicles_ids::CharacterId;

/// Somebody in a family tree. Those with an `id` are people of the society.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relative {
    pub id: Option<CharacterId>,
    pub name: String,
    pub sex: Sex,
    pub born: i64,
    pub died: Option<i64>,
    pub kin: Kin,
    /// Key of their trade, where it is known.
    pub job: Option<String>,
}

/// Whether somebody is bound to somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Marital {
    Single,
    Courting,
    Betrothed,
    Married,
    Widowed,
}

impl Marital {
    pub fn name(self, female: bool) -> Bi {
        match (self, female) {
            (Self::Single, _) => Bi::new("unmarried", "lajang"),
            (Self::Courting, _) => Bi::new("in love", "berpacaran"),
            (Self::Betrothed, _) => Bi::new("betrothed", "bertunangan"),
            (Self::Married, _) => Bi::new("married", "menikah"),
            (Self::Widowed, true) => Bi::new("widow", "janda"),
            (Self::Widowed, false) => Bi::new("widower", "duda"),
        }
    }
}

/// The family of one person, each generation with the eldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    pub marital: Marital,
    /// Whom they are married, betrothed or close to, or were married to.
    pub partner: Option<Relative>,
    pub grandparents: Vec<Relative>,
    pub parents: Vec<Relative>,
    pub siblings: Vec<Relative>,
    pub children: Vec<Relative>,
    pub grandchildren: Vec<Relative>,
    pub in_laws: Vec<Relative>,
}

/// How far somebody has come in their trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Apprentice,
    Journeyman,
    Master,
}

impl Level {
    pub fn name(self) -> Bi {
        match self {
            Self::Apprentice => Bi::new("apprentice", "pemula"),
            Self::Journeyman => Bi::new("skilled hand", "terampil"),
            Self::Master => Bi::new("master", "ahli"),
        }
    }
}

/// Their trade, since when, and from whom they have it.
#[derive(Clone)]
pub struct Career {
    pub job: &'static Job,
    pub since: i64,
    pub years: i64,
    pub level: Level,
    pub teacher: String,
    /// The teacher is their father or mother.
    pub inherited: Option<Kin>,
}

/// What a page of somebody's life is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chapter {
    Birth,
    Work,
    Wedding,
    Child,
    Death,
    Arms,
    Moment(Theme),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub year: i64,
    pub chapter: Chapter,
    pub en: String,
    pub id: String,
}

impl Page {
    pub fn text(&self, lang: Lang) -> &str {
        lang.pick(&self.en, &self.id)
    }
}

/// What somebody wants to know about the one they talk to, or the town.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ask {
    Father,
    Mother,
    Parents,
    Grandparents,
    Siblings,
    Partner,
    Children,
    Marital,
    Life,
    Craft,
    Ruler,
    /// Who leads those who keep watch, and how many they are.
    Guard,
    War,
    /// How one speaks to those who rule.
    Manners,
}

/// What the line asks for, if it asks for any of it. A line about the
/// speaker's own family asks for nothing.
pub fn asked(text: &str, question: bool) -> Option<Ask> {
    let words = tokenize(text);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let tells = has(&[
        "ceritakan",
        "ceritain",
        "cerita",
        "ceritalah",
        "kenalkan",
        "sebutkan",
        "jelaskan",
        "tell",
        "describe",
    ]);
    if !question && !tells {
        return None;
    }
    let you = |w: &str| {
        matches!(
            w,
            "kau"
                | "kamu"
                | "mu"
                | "anda"
                | "engkau"
                | "tuan"
                | "nyonya"
                | "tuanku"
                | "you"
                | "your"
                | "lu"
                | "lo"
                | "elu"
        )
    };
    // "ayahmu", "ayah kamu", "your father", "punya kakak?".
    let own = |list: &[&str]| {
        words.iter().enumerate().any(|(i, w)| {
            let bare = w.strip_suffix("mu").unwrap_or(w);
            if !list.contains(&bare) {
                return false;
            }
            if words.get(i + 1).is_some_and(|w| w == "aku" || w == "saya") {
                return false;
            }
            let near = |k: Option<usize>| k.and_then(|k| words.get(k)).is_some_and(|w| you(w));
            bare.len() < w.len()
                || near(i.checked_sub(1))
                || near(i.checked_sub(2))
                || near(Some(i + 1))
                || near(Some(i + 2))
                || has(&["punya", "have"]) && !has(&["aku", "saya", "my", "i"])
        })
    };
    let pair = |a: &[&str], b: &[&str]| {
        words
            .windows(2)
            .any(|w| a.contains(&w[0].as_str()) && b.contains(&w[1].as_str()))
    };
    if has(&[
        "perang",
        "berperang",
        "diserang",
        "penyerbu",
        "war",
        "invaders",
    ]) || pair(&["pasukan"], &["musuh"])
    {
        return Some(Ask::War);
    }
    if has(&[
        "prajurit", "tentara", "pasukan", "pengawal", "penjaga", "garnisun", "soldiers", "guards",
        "garrison", "army",
    ]) && has(&[
        "siapa",
        "berapa",
        "pemimpin",
        "kepala",
        "komandan",
        "kapten",
        "who",
        "how",
        "many",
        "leads",
        "captain",
        "commander",
    ]) || pair(&["kepala"], &["pengawal", "prajurit", "penjaga"])
    {
        return Some(Ask::Guard);
    }
    if has(&[
        "bangsawan",
        "nobles",
        "noble",
        "raja",
        "ratu",
        "king",
        "queen",
        "lord",
        "adipati",
    ]) && has(&[
        "bicara",
        "berbicara",
        "menyapa",
        "sapa",
        "panggil",
        "memanggil",
        "sopan",
        "address",
        "speak",
        "talk",
        "greet",
        "manners",
    ]) {
        return Some(Ask::Manners);
    }
    if has(&[
        "memerintah",
        "berkuasa",
        "pemimpin",
        "penguasa",
        "rules",
        "ruler",
        "ruling",
    ]) && has(&["siapa", "who"])
    {
        return Some(Ask::Ruler);
    }
    if own(&["ayah", "bapak", "bapa", "father", "dad"]) {
        return Some(Ask::Father);
    }
    if own(&["ibu", "ibunda", "mama", "mother", "mom", "mum"]) {
        return Some(Ask::Mother);
    }
    if own(&["orangtua", "parents"])
        || pair(&["orang"], &["tuamu"])
        || pair(&["orang"], &["tua"]) && pair(&["tua"], &["kau", "kamu", "anda", "engkau", "tuan"])
    {
        return Some(Ask::Parents);
    }
    if own(&[
        "kakek",
        "nenek",
        "grandfather",
        "grandmother",
        "grandparents",
    ]) {
        return Some(Ask::Grandparents);
    }
    if own(&[
        "saudara", "saudari", "kakak", "adik", "brother", "brothers", "sister", "sisters",
        "sibling", "siblings",
    ]) {
        return Some(Ask::Siblings);
    }
    if own(&["istri", "suami", "wife", "husband", "spouse", "pasangan"]) {
        return Some(Ask::Partner);
    }
    if own(&[
        "anak",
        "children",
        "kids",
        "son",
        "daughter",
        "sons",
        "daughters",
    ]) {
        return Some(Ask::Children);
    }
    if has(&[
        "menikah",
        "nikah",
        "lajang",
        "berkeluarga",
        "bujang",
        "married",
        "single",
    ]) && !has(&["aku", "saya", "me", "i"])
    {
        return Some(Ask::Marital);
    }
    if pair(&["sejak", "dari"], &["kapan"]) && has(&["kerja", "bekerja", "jadi", "menjadi"])
        || has(&["mengajarimu", "gurumu", "mengajari"])
        || pair(&["berapa"], &["lama"]) && has(&["kerja", "bekerja", "jadi", "menjadi"])
        || pair(&["how"], &["long"]) && has(&["work", "worked", "working", "been"])
        || pair(&["who"], &["taught"])
    {
        return Some(Ask::Craft);
    }
    let life = own(&[
        "diri", "dirimu", "hidup", "riwayat", "life", "story", "past", "yourself", "kisah", "asal",
        "asalusul",
    ]) || has(&["dirimu", "yourself"])
        || pair(&["masa"], &["lalumu", "lalu"])
        || pair(&["asal"], &["usulmu", "usul"])
        || pair(&["siapa"], &["kau", "kamu", "anda", "engkau"])
        || pair(&["who"], &["are"]) && words.last().is_some_and(|w| w == "you")
        || pair(&["are"], &["you"]) && pair(&["you"], &["from"]);
    life.then_some(Ask::Life)
}

/// The father or mother of somebody whose parents were never people here.
struct Elder {
    name: String,
    sex: Sex,
    born: i64,
    died: i64,
}

impl Society {
    /// The house somebody was born into. A couple of one house has one who
    /// married in.
    fn born_into(&self, p: &Person) -> u32 {
        let n = self.houses.len() as u32;
        let widowed = || {
            let of = p.bonds.iter().find(|(_, b)| b.kin == Some(Kin::Spouse));
            of.map(|(id, _)| id)
        };
        let other = p.spouse.as_ref().or_else(widowed).and_then(|s| self.get(s));
        let Some(other) = other.filter(|o| o.house == p.house && n > 1) else {
            return p.house;
        };
        let came = match (p.parents.is_empty(), other.parents.is_empty()) {
            (true, false) => true,
            (false, _) => false,
            (true, true) if p.sex == other.sex => p.id > other.id,
            (true, true) => p.sex == Sex::Female,
        };
        if !came {
            return p.house;
        }
        let key = hash_str(&p.id.0);
        (p.house + 1 + index(self.seed, &[0x10E0, key], n as usize - 1) as u32) % n
    }

    /// A couple who could be the parents of somebody of `house` born in
    /// `born`: ancestors of the house if they are of the right age.
    fn forebears(&self, p: &Person, house: u32, born: i64, key: u64) -> [Elder; 2] {
        let known = |sex: Sex, generation: u32| {
            let all = self.houses.get(house as usize)?;
            let a = all
                .ancestors
                .iter()
                .find(|a| a.generation == generation && a.sex == sex)?;
            let gap = born - a.born;
            let oldest = if sex == Sex::Female { 43 } else { 52 };
            ((17..=oldest).contains(&gap) && a.died > born).then(|| Elder {
                name: a.name.clone(),
                sex,
                born: a.born,
                died: a.died,
            })
        };
        for g in 1..=6 {
            if let (Some(father), Some(mother)) = (known(Sex::Male, g), known(Sex::Female, g)) {
                return [father, mother];
            }
        }
        let c = culture(p.culture);
        let draw = |k: u64| roll(self.seed, &[0x10E1, key, k]);
        let hers = born - 19 - (draw(1) * 14.) as i64;
        let his = hers - (draw(2) * 7.) as i64;
        let make = |sex: Sex, born: i64, k: u64| Elder {
            name: (*pick(
                self.seed,
                &[0x10E2, key, k],
                if sex == Sex::Male {
                    c.male_names
                } else {
                    c.female_names
                },
            ))
            .to_owned(),
            sex,
            born,
            died: born + 49 + (draw(k) * 32.) as i64,
        };
        [make(Sex::Male, his, 3), make(Sex::Female, hers, 4)]
    }

    fn relative(&self, id: &CharacterId, kin: Kin) -> Option<Relative> {
        let p = self.get(id)?;
        Some(Relative {
            id: Some(id.clone()),
            name: p.name.clone(),
            sex: p.sex,
            born: p.birth.year,
            died: p.death.map(|d| d.year),
            kin,
            job: p.job.clone(),
        })
    }

    fn elder(&self, e: Elder, kin: Kin, trade: Option<String>) -> Relative {
        Relative {
            id: None,
            died: (e.died <= self.date.year).then_some(e.died),
            name: e.name,
            sex: e.sex,
            born: e.born,
            kin,
            job: trade,
        }
    }

    /// Father and mother, whoever of them is known or can be told of.
    fn parents_of(&self, p: &Person) -> Vec<Relative> {
        let known: Vec<_> = p
            .parents
            .iter()
            .filter_map(|id| self.relative(id, Kin::Parent))
            .collect();
        if !known.is_empty() {
            return known;
        }
        let key = hash_str(&p.id.0);
        let [mut father, mother] = self.forebears(p, self.born_into(p), p.birth.year, key);
        // What an outlaw or a soldier says of their father is so.
        let told = self
            .board
            .pasts
            .get(&p.id)
            .map(|past| (&past.father, None))
            .or_else(|| {
                let s = self.army.men.get(&p.id)?;
                (!s.father.is_empty()).then(|| {
                    (
                        &s.father,
                        s.why.of_the_father().then(|| "soldier".to_owned()),
                    )
                })
            });
        let mut trade = None;
        if let Some((name, his)) = told {
            father.name.clone_from(name);
            trade = his;
        }
        // Many learned what their father did.
        if trade.is_none()
            && !self.army.men.contains_key(&p.id)
            && roll(self.seed, &[0x10E3, key]) < 0.55
        {
            trade.clone_from(&p.job);
        }
        vec![
            self.elder(father, Kin::Parent, trade),
            self.elder(mother, Kin::Parent, None),
        ]
    }

    fn grandparents_of(&self, p: &Person, parents: &[Relative]) -> Vec<Relative> {
        let mut out = Vec::new();
        for parent in parents {
            if let Some(q) = parent.id.as_ref().and_then(|id| self.get(id)) {
                out.extend(self.parents_of(q).into_iter().map(|r| Relative {
                    kin: Kin::Grandparent,
                    ..r
                }));
            } else if parent.sex == Sex::Male {
                // Only the line of the father is told of that far back.
                let key = hash_str(&parent.name) ^ parent.born as u64;
                let pair = self.forebears(p, self.born_into(p), parent.born, key);
                out.extend(pair.map(|e| self.elder(e, Kin::Grandparent, None)));
            }
        }
        out
    }

    pub fn marital(&self, p: &Person) -> Marital {
        if p.spouse.is_some() {
            return Marital::Married;
        }
        let bound = |r: Romance| {
            p.bonds
                .iter()
                .any(|(id, b)| b.romance == r && self.get(id).is_some_and(Person::alive))
        };
        if bound(Romance::Betrothed) {
            Marital::Betrothed
        } else if bound(Romance::Courting) {
            Marital::Courting
        } else if self.late_spouse(p).is_some() {
            Marital::Widowed
        } else {
            Marital::Single
        }
    }

    fn late_spouse<'a>(&self, p: &'a Person) -> Option<&'a CharacterId> {
        let of = |(id, b): &(&CharacterId, &crate::bond::Bond)| {
            b.kin == Some(Kin::Spouse) && self.get(id).is_some_and(|q| !q.alive())
        };
        p.bonds.iter().find(of).map(|(id, _)| id)
    }

    /// The family of somebody.
    pub fn tree(&self, who: &CharacterId) -> Option<Tree> {
        let p = self.get(who)?;
        let all = |ids: &[CharacterId], kin: Kin| {
            let mut out: Vec<_> = ids.iter().filter_map(|id| self.relative(id, kin)).collect();
            out.sort_by_key(|r| r.born);
            out
        };
        let marital = self.marital(p);
        let with = |r: Romance| {
            let mut all = p.bonds.iter();
            let of = |b: &crate::bond::Bond| b.romance == r;
            all.find(|(id, b)| of(b) && self.get(id).is_some_and(Person::alive))
                .map(|(id, _)| id)
        };
        let partner = match marital {
            Marital::Single => None,
            Marital::Married => p.spouse.as_ref(),
            Marital::Widowed => self.late_spouse(p),
            Marital::Betrothed => with(Romance::Betrothed),
            Marital::Courting => with(Romance::Courting),
        };
        let parents = self.parents_of(p);
        let mut siblings: Vec<CharacterId> = p
            .bonds
            .iter()
            .filter(|(_, b)| b.kin == Some(Kin::Sibling))
            .map(|(id, _)| id.clone())
            .collect();
        let shared = self
            .people
            .iter()
            .filter(|q| q.id != p.id && q.parents.iter().any(|x| p.parents.contains(x)));
        for q in shared {
            if !siblings.contains(&q.id) {
                siblings.push(q.id.clone());
            }
        }
        let grandchildren: Vec<CharacterId> = p
            .children
            .iter()
            .filter_map(|c| self.get(c))
            .flat_map(|c| c.children.iter().cloned())
            .collect();
        let in_laws = match partner.filter(|_| marital >= Marital::Married) {
            Some(s) => self.get(s).map_or_else(Vec::new, |s| {
                let of = |r| Relative {
                    kin: Kin::ParentInLaw,
                    ..r
                };
                self.parents_of(s).into_iter().map(of).collect()
            }),
            None => Vec::new(),
        };
        Some(Tree {
            marital,
            partner: partner.and_then(|id| self.relative(id, Kin::Spouse)),
            grandparents: self.grandparents_of(p, &parents),
            parents,
            siblings: all(&siblings, Kin::Sibling),
            children: all(&p.children, Kin::Child),
            grandchildren: all(&grandchildren, Kin::Grandchild),
            in_laws,
        })
    }

    /// Their trade and how they came to it. Children and those without a
    /// trade have none.
    pub fn career(&self, who: &CharacterId) -> Option<Career> {
        let p = self.get(who)?;
        let job = p.job.as_deref().and_then(job)?;
        let key = hash_str(&p.id.0);
        let draw = |k: u64| roll(self.seed, &[0x10E4, key, k]);
        let now = self.date.year;
        let first = if job.trade == Trade::Arms { 17. } else { 12. };
        let since = match self.army.men.get(who) {
            Some(s) => s.since,
            None => p.birth.year + (first + 5. * draw(1)) as i64,
        };
        let since = since.min(now);
        let years = now - since;
        let level = if years < 4 {
            Level::Apprentice
        } else if years >= 14 && p.skill > 0.45 {
            Level::Master
        } else {
            Level::Journeyman
        };
        let parent = self
            .parents_of(p)
            .into_iter()
            .find(|r| r.job.as_deref() == Some(job.key));
        let c = culture(p.culture);
        let (teacher, inherited) = match parent {
            Some(r) => (r.name, (r.sex == Sex::Male).then_some(Kin::Parent)),
            None => {
                let names = if draw(2) < 0.6 {
                    c.male_names
                } else {
                    c.female_names
                };
                let name = (*pick(self.seed, &[0x10E5, key], names)).to_owned();
                return Some(Career {
                    job,
                    since,
                    years,
                    level,
                    teacher: name,
                    inherited: None,
                });
            }
        };
        Some(Career {
            job,
            since,
            years,
            level,
            teacher,
            inherited: inherited.or(Some(Kin::Parent)),
        })
    }

    /// The year two were married: before the first child, and once both were
    /// of age.
    fn wedding(&self, p: &Person, s: &Person) -> i64 {
        let child = p
            .children
            .iter()
            .filter(|c| s.children.contains(c))
            .filter_map(|c| self.get(c))
            .map(|c| c.birth.year - 1)
            .min();
        child.unwrap_or_else(|| {
            let key = hash_str(&p.id.0) ^ hash_str(&s.id.0);
            let of_age = p.birth.year.max(s.birth.year) + 18;
            (of_age + (roll(self.seed, &[0x10E6, key]) * 6.) as i64).min(self.date.year)
        })
    }

    /// Their life so far, year by year.
    pub fn chronicle(&self, who: &CharacterId) -> Vec<Page> {
        let Some((p, tree)) = self.get(who).zip(self.tree(who)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut page = |year: i64, chapter, en: String, id: String| {
            out.push(Page {
                year,
                chapter,
                en,
                id,
            });
        };
        let (born, now) = (p.birth.year, self.date.year);
        let house = self.houses.get(p.house as usize);
        let of = |sex: Sex| tree.parents.iter().find(|r| r.sex == sex);
        let (dad, mum) = (of(Sex::Male), of(Sex::Female));
        if let (Some(dad), Some(mum)) = (dad, mum) {
            let line = house.map_or("", |h| h.name.as_str());
            page(
                born,
                Chapter::Birth,
                format!(
                    "born to {} and {}, of the house of {line}",
                    dad.name, mum.name
                ),
                format!(
                    "lahir dari {} dan {}, keluarga besar {line}",
                    dad.name, mum.name
                ),
            );
        }
        if let Some(c) = self.career(who) {
            let (en, id) = (c.job.name.en, c.job.name.id);
            let from = &c.teacher;
            let arms = c.job.trade == Trade::Arms;
            page(
                c.since,
                if arms { Chapter::Arms } else { Chapter::Work },
                match (arms, c.inherited.is_some()) {
                    (true, _) => format!("took up arms as a {en}"),
                    (_, true) => format!("learned the work of a {en} at home, from {from}"),
                    _ => format!("apprenticed to {from}, a {en}"),
                },
                match (arms, c.inherited.is_some()) {
                    (true, _) => format!("mengangkat senjata sebagai {id}"),
                    (_, true) => format!("belajar menjadi {id} di rumah, dari {from}"),
                    _ => format!("berguru pada {from}, seorang {id}"),
                },
            );
        }
        // A wedding with the player is in their memory, and not long ago.
        let spouse = tree.partner.as_ref().and_then(|r| r.id.as_ref());
        let spouse = spouse.and_then(|id| self.get(id));
        if let Some(s) =
            spouse.filter(|s| tree.marital >= Marital::Married && !s.is_player && !p.is_player)
        {
            let name = &s.name;
            page(
                self.wedding(p, s),
                Chapter::Wedding,
                format!("married {name}"),
                format!("menikah dengan {name}"),
            );
        }
        for c in &tree.children {
            let name = &c.name;
            page(
                c.born,
                Chapter::Child,
                format!("{name} was born to them"),
                format!("{name}, anaknya, lahir"),
            );
        }
        let lost = tree
            .parents
            .iter()
            .chain(&tree.siblings)
            .chain(&tree.children)
            .chain(tree.partner.as_ref());
        for r in lost {
            let Some(year) = r.died.filter(|y| *y >= born) else {
                continue;
            };
            let kin = r.kin.name(r.sex == Sex::Female);
            page(
                year,
                Chapter::Death,
                format!("lost their {} {}", kin.en, r.name),
                format!("kehilangan {} mereka, {}", kin.id, r.name),
            );
        }
        for m in &p.psyche.moments {
            page(m.year, Chapter::Moment(m.theme), m.en.clone(), m.id.clone());
        }
        out.retain(|p| p.year <= now);
        out.sort_by_key(|p| p.year);
        out
    }

    /// The same in the words of whoever is asked.
    pub fn tells(&self, npc: &Person, ask: Ask, lang: Lang) -> Option<String> {
        let en = lang == Lang::En;
        let now = self.date.year;
        let tree = self.tree(&npc.id)?;
        let trade = |r: &Relative| {
            r.job
                .as_deref()
                .and_then(job)
                .map(|j| j.name.get(lang).to_owned())
        };
        let parent = |sex: Sex| {
            let r = tree.parents.iter().find(|r| r.sex == sex)?;
            let own = match (sex, en) {
                (Sex::Male, true) => "My father",
                (Sex::Female, true) => "My mother",
                (Sex::Male, false) => "Ayahku",
                (Sex::Female, false) => "Ibuku",
            };
            let name = &r.name;
            let was = match (trade(r), r.died, en) {
                (Some(t), Some(_), true) => format!("{own} {name} was a {t}."),
                (Some(t), None, true) => format!("{own} {name} is a {t}."),
                (Some(t), _, false) => format!("{own}, {name}, seorang {t}."),
                (None, Some(_), true) => format!("{own} was called {name}."),
                (None, None, true) => format!("{own} is called {name}."),
                (None, _, false) => format!("{own} bernama {name}."),
            };
            let end = match (r.died, r.id.is_some(), en) {
                (Some(y), _, true) if y >= npc.birth.year => match now - y {
                    0 => " We buried them this year.".to_owned(),
                    1 => " Dead a year now.".to_owned(),
                    n => format!(" Dead these {n} years."),
                },
                (Some(y), _, false) if y >= npc.birth.year => match now - y {
                    0 => " Baru tahun ini berpulang.".to_owned(),
                    n => format!(" Sudah {n} tahun berpulang."),
                },
                (Some(_), _, true) => " I never knew them.".to_owned(),
                (Some(_), _, false) => " Aku tak sempat mengenalnya.".to_owned(),
                (None, true, _) => String::new(),
                (None, false, true) => " Still alive, in another village.".to_owned(),
                (None, false, false) => " Masih hidup, di kampung lain.".to_owned(),
            };
            Some(was + &end)
        };
        let list = |all: &[&Relative]| {
            let names: Vec<&str> = all.iter().map(|r| r.name.as_str()).collect();
            match names.split_last() {
                None => String::new(),
                Some((last, [])) => (*last).to_owned(),
                Some((last, rest)) => {
                    format!("{} {} {last}", rest.join(", "), lang.pick("and", "dan"))
                }
            }
        };
        let living = |all: &'_ [Relative]| -> Vec<Relative> {
            all.iter().filter(|r| r.died.is_none()).cloned().collect()
        };
        Some(match ask {
            Ask::Father => parent(Sex::Male)?,
            Ask::Mother => parent(Sex::Female)?,
            Ask::Parents => format!("{} {}", parent(Sex::Male)?, parent(Sex::Female)?),
            Ask::Grandparents => {
                let r = tree.grandparents.first()?;
                let (name, line) = (
                    &r.name,
                    self.houses.get(npc.house as usize).map_or("", |h| &h.name),
                );
                let legend = self
                    .houses
                    .get(npc.house as usize)
                    .and_then(|h| h.legends.first())
                    .map_or(String::new(), |l| format!(" {}", lang.pick(&l.en, &l.id)));
                if en {
                    format!("My grandfather was {name}, of the house of {line}.{legend}")
                } else {
                    format!("Kakekku {name}, dari keluarga besar {line}.{legend}")
                }
            }
            Ask::Siblings => {
                let there = living(&tree.siblings);
                let refs: Vec<&Relative> = there.iter().collect();
                match (refs.len(), en) {
                    (0, true) => "I have no brothers or sisters left. Just me.".to_owned(),
                    (0, false) => "Aku tidak punya saudara. Hanya aku sendiri.".to_owned(),
                    (1, true) => {
                        let kin = refs[0].kin.name(refs[0].sex == Sex::Female).en;
                        format!("One {kin}, {}.", refs[0].name)
                    }
                    (1, false) => {
                        let older = refs[0].born < npc.birth.year;
                        let kin = if older { "kakak" } else { "adik" };
                        format!("Aku punya satu {kin}, {}.", refs[0].name)
                    }
                    (n, true) => format!("There are {n} besides me: {}.", list(&refs)),
                    (n, false) => format!("Saudaraku {n} orang: {}.", list(&refs)),
                }
            }
            Ask::Children => {
                let there = living(&tree.children);
                let refs: Vec<&Relative> = there.iter().collect();
                match (refs.len(), en) {
                    (0, true) => "No children. Not yet, at least.".to_owned(),
                    (0, false) => "Aku belum punya anak.".to_owned(),
                    (1, true) => format!(
                        "One child, {}, {} years old.",
                        refs[0].name,
                        now - refs[0].born
                    ),
                    (1, false) => format!(
                        "Anakku satu, {}, umurnya {} tahun.",
                        refs[0].name,
                        now - refs[0].born
                    ),
                    (n, true) => format!("{n} of them: {}.", list(&refs)),
                    (n, false) => format!("Anakku {n} orang: {}.", list(&refs)),
                }
            }
            Ask::Partner | Ask::Marital => {
                let name = tree.partner.as_ref().map_or("", |r| r.name.as_str());
                let female = tree.partner.as_ref().is_some_and(|r| r.sex == Sex::Female);
                let kin = Kin::Spouse.name(female);
                let years = tree
                    .partner
                    .as_ref()
                    .and_then(|r| self.get(r.id.as_ref()?))
                    .filter(|s| !s.is_player)
                    .map(|s| now - self.wedding(npc, s))
                    .filter(|n| *n > 1);
                match (tree.marital, en) {
                    (Marital::Single, true) => "I am not married. Why do you ask?".to_owned(),
                    (Marital::Single, false) => "Aku masih lajang. Kenapa bertanya?".to_owned(),
                    (Marital::Courting, true) => format!("Not yet. But there is {name}."),
                    (Marital::Courting, false) => {
                        format!("Belum. Tapi hatiku sudah ada pada {name}.")
                    }
                    (Marital::Betrothed, true) => format!("Not yet. {name} and I are betrothed."),
                    (Marital::Betrothed, false) => {
                        format!("Belum, tapi aku dan {name} sudah bertunangan.")
                    }
                    (Marital::Married, true) => match years {
                        Some(n) => format!("{name} is my {}. {n} years together.", kin.en),
                        None => format!("{name} is my {}.", kin.en),
                    },
                    (Marital::Married, false) => match years {
                        Some(n) => format!("{name} {}ku. Sudah {n} tahun kami bersama.", kin.id),
                        None => format!("{name} {}ku.", kin.id),
                    },
                    (Marital::Widowed, true) => {
                        format!("I was. {name}, my {}, is dead.", kin.en)
                    }
                    (Marital::Widowed, false) => {
                        format!("Pernah. {name}, {}ku, sudah tiada.", kin.id)
                    }
                }
            }
            Ask::Craft => {
                let c = self.career(&npc.id)?;
                let (name, from, n) = (c.job.name.get(lang), &c.teacher, c.years);
                match (c.inherited, en) {
                    (Some(_), true) => {
                        format!("I have been a {name} for {n} years. {from} taught me, at home.")
                    }
                    (Some(_), false) => {
                        format!(
                            "Aku jadi {name} sudah {n} tahun. {from} yang mengajariku di rumah."
                        )
                    }
                    (None, true) => {
                        format!("I have been a {name} for {n} years. I learned it from {from}.")
                    }
                    (None, false) => {
                        format!("Aku jadi {name} sudah {n} tahun. Dulu aku berguru pada {from}.")
                    }
                }
            }
            Ask::Life => self.tells_life(npc, &tree, lang),
            Ask::Ruler => {
                let id = self.realm.holder(crate::politics::OfficeKind::Ruler)?;
                let r = self.get(id)?;
                let title = self.title_of(r).get(lang);
                match (id == &npc.id, en) {
                    (true, true) => format!("You are looking at them. I am the {title} here."),
                    (true, false) => {
                        format!("Kau sedang berbicara dengannya. Akulah {title} di sini.")
                    }
                    (false, true) => format!("{title} {} rules here.", r.name),
                    (false, false) => format!("{title} {} yang memerintah di sini.", r.name),
                }
            }
            Ask::Guard => self.tells_guard(npc, lang)?,
            Ask::War => self.tells_war(npc, lang),
            Ask::Manners => self.tells_manners(lang),
        })
    }

    fn tells_life(&self, npc: &Person, tree: &Tree, lang: Lang) -> String {
        if let Some(tells) = self.confesses(&npc.id, lang) {
            return tells;
        }
        if let Some(tells) = self.tells_service(&npc.id, lang) {
            return tells;
        }
        let en = lang == Lang::En;
        let line = self.houses.get(npc.house as usize).map_or("", |h| &h.name);
        let dad = tree.parents.iter().find(|r| r.sex == Sex::Male);
        let of = match (dad, npc.sex, en) {
            (Some(d), Sex::Male, true) => format!(", son of {}", d.name),
            (Some(d), Sex::Female, true) => format!(", daughter of {}", d.name),
            (Some(d), _, false) => format!(", anak {}", d.name),
            (None, ..) => String::new(),
        };
        let work = match (npc.job.as_deref().and_then(job), en) {
            (Some(j), true) => format!(" I am a {} here.", j.name.en),
            (Some(j), false) => format!(" Di sini aku bekerja sebagai {}.", j.name.id),
            (None, _) => String::new(),
        };
        // What has marked them the most.
        let moment = npc.psyche.moments.first().map_or(String::new(), |m| {
            let text = m.text(lang);
            if en {
                format!(" I have never forgotten {text}.")
            } else {
                format!(" Yang tak pernah kulupakan: {text}.")
            }
        });
        let name = &npc.name;
        if en {
            format!("I am {name}{of}, of the house of {line}.{work}{moment}")
        } else {
            format!("Aku {name}{of}, dari keluarga besar {line}.{work}{moment}")
        }
    }
}

#[cfg(test)]
mod tests;
