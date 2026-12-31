//! A living community: everyone in it, their houses and households, the
//! realm that rules them, and the stories that pass between them.
use crate::bond::{Bond, Kin, Romance, push};
use crate::conscience::{Intent, wronged};
use crate::culture::{CultureKey, culture, faith, faith_weights};
use crate::deed::Deed;
use crate::era::Era;
use crate::family::{House, beauty, child_name, found_house, temperament, upbringing};
use crate::lang::Lang;
use crate::memory::{Episode, Learned, Source};
use crate::person::{Activity, Person};
use crate::politics::{Law, Office, OfficeKind, Realm, Rumour, Scheme, Succession};
use crate::rand::{around, bits, clamp01, hash_str, index, roll};
use crate::rules::SoulRules;
use crate::soul::{Affect, Emotion, Needs, Rank, Sex};
use crate::work::{Household, Place, jobs_in};
use chronicles_ids::CharacterId;
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SOCIETY_VERSION: u32 = 1;

/// Something that happened today that the game may want to show or act on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Born {
        child: CharacterId,
        mother: CharacterId,
        father: CharacterId,
    },
    Died {
        who: CharacterId,
        killer: Option<CharacterId>,
    },
    Courting {
        a: CharacterId,
        b: CharacterId,
    },
    Married {
        a: CharacterId,
        b: CharacterId,
    },
    Spurned {
        suitor: CharacterId,
        by: CharacterId,
    },
    Resolved {
        who: CharacterId,
        against: CharacterId,
        response: crate::conscience::Response,
    },
    /// A physical act the game must play out and report with `resolve_intent`.
    Intent {
        index: usize,
        intent: Intent,
    },
    Petition {
        who: CharacterId,
        against: CharacterId,
        judge: CharacterId,
    },
    Verdict {
        judge: CharacterId,
        petitioner: CharacterId,
        accused: CharacterId,
        guilty: bool,
    },
    SchemeFormed {
        id: u32,
        leader: CharacterId,
        target: CharacterId,
    },
    SchemeJoined {
        id: u32,
        who: CharacterId,
    },
    SchemeExposed {
        id: u32,
        by: CharacterId,
    },
    SchemeSucceeded {
        id: u32,
    },
    OfficeChanged {
        office: OfficeKind,
        holder: Option<CharacterId>,
    },
    Theft {
        thief: CharacterId,
        victim: CharacterId,
        amount: i64,
    },
    Loan {
        lender: CharacterId,
        borrower: CharacterId,
        amount: i64,
    },
    Unrest {
        level: f32,
    },
    /// Somebody fell ill, or got over it.
    Sickness {
        who: CharacterId,
        began: bool,
    },
    /// Somebody's strength gave out.
    Collapsed {
        who: CharacterId,
    },
    /// A storm, flood or drought began or ended.
    Disaster {
        hazard: crate::nature::Hazard,
        severity: f32,
        began: bool,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DayReport {
    pub day: i64,
    pub events: Vec<Event>,
}

/// Who saw a deed.
pub enum Witnesses {
    /// Everyone at the actor's current place.
    Nearby,
    These(Vec<CharacterId>),
    Nobody,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Society {
    pub version: u32,
    pub rules: SoulRules,
    pub seed: u64,
    pub era: Era,
    pub lang: Lang,
    pub date: GameDate,
    pub day: i64,
    pub people: Vec<Person>,
    pub houses: Vec<House>,
    pub households: Vec<Household>,
    pub realm: Realm,
    pub rumours: Vec<Rumour>,
    pub schemes: Vec<Scheme>,
    /// Physical intents waiting for the game to play them out.
    pub pending: Vec<Intent>,
    pub player: Option<CharacterId>,
    pub next_story: u64,
    pub next_person: u64,
    /// The weather as the host reports it, and disasters remembered.
    #[serde(default)]
    pub nature: crate::nature::Nature,
    /// What people asked the player, and what became of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub favours: Vec<crate::favour::Favour>,
    /// Work the player was given, and the outlaws of the land.
    #[serde(default, skip_serializing_if = "crate::hire::Board::is_empty")]
    pub board: crate::hire::Board,
    /// Those who keep watch over the place, and its wars.
    #[serde(default, skip_serializing_if = "crate::army::Army::is_empty")]
    pub army: crate::army::Army,
    /// The towns around, and the war this one has begun.
    #[serde(default, skip_serializing_if = "crate::foreign::Foreign::is_empty")]
    pub foreign: crate::foreign::Foreign,
    /// What the town holds against the player.
    #[serde(default, skip_serializing_if = "crate::crime::Record::is_empty")]
    pub record: crate::crime::Record,
    /// Current in-game time of day in minutes since midnight (`0..1440`),
    /// synced from the host simulation clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_minutes: Option<u16>,
    /// How great the place is they live in, where that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<crate::standing::Standing>,
    /// What the host has reported of meals and sleep since the last dawn.
    #[serde(skip)]
    pub(crate) fed: BTreeMap<CharacterId, (f32, f32)>,
    #[serde(skip)]
    index: BTreeMap<CharacterId, usize>,
}

/// Mutable access to two different people at once.
pub fn pair_mut(people: &mut [Person], a: usize, b: usize) -> (&mut Person, &mut Person) {
    assert_ne!(a, b);
    if a < b {
        let (left, right) = people.split_at_mut(b);
        (&mut left[a], &mut right[0])
    } else {
        let (left, right) = people.split_at_mut(a);
        (&mut right[0], &mut left[b])
    }
}

impl Society {
    /// Generate a village of roughly `population` people with three living
    /// generations, remembered ancestors, households, jobs and a ruler.
    pub fn generate(
        seed: u64,
        era: Era,
        culture_key: CultureKey,
        population: usize,
        lang: Lang,
    ) -> Society {
        Self::populate(seed, era, culture_key, population, lang, false)
    }

    /// One adult with no invented relatives, offices or prior relationships.
    pub fn solitary(seed: u64, era: Era, culture_key: CultureKey, lang: Lang) -> Society {
        Self::populate(seed, era, culture_key, 1, lang, true)
    }

    fn populate(seed: u64, era: Era, culture_key: CultureKey, population: usize, lang: Lang, solo: bool) -> Society {
        let c = culture(culture_key);
        let year = era.anchor_year();
        let houses_n = (population / 7).clamp(2, 40) as u32;
        let houses: Vec<House> = (0..houses_n)
            .map(|h| found_house(seed, h, culture_key, era, year, houses_n))
            .collect();
        let realm_name = format!(
            "{} {}",
            houses[0].name,
            crate::rand::pick(seed, &[0xC0], c.house_words)
        );
        let mut s = Society {
            version: SOCIETY_VERSION,
            rules: SoulRules::default(),
            seed,
            era,
            lang,
            date: GameDate::new(year, 3, 1).expect("valid start date"),
            day: 0,
            people: Vec::new(),
            houses,
            households: Vec::new(),
            realm: Realm {
                name: realm_name,
                succession: Succession::of(era),
                offices: OfficeKind::ALL
                    .iter()
                    .map(|&kind| Office {
                        kind,
                        holder: None,
                        since: 0,
                    })
                    .collect(),
                laws: Default::default(),
                treasury: 200,
                legitimacy: 0.6,
                unrest: 0.1,
            },
            rumours: Vec::new(),
            schemes: Vec::new(),
            pending: Vec::new(),
            player: None,
            next_story: 1,
            next_person: 1,
            nature: Default::default(),
            favours: Vec::new(),
            board: Default::default(),
            army: Default::default(),
            foreign: Default::default(),
            record: Default::default(),
            clock_minutes: None,
            seat: None,
            fed: BTreeMap::new(),
            index: BTreeMap::new(),
        };
        let faiths = faith_weights(c, era);
        if solo {
            let hh = s.new_household(&s.houses[0].name.clone());
            let sex = if seed & 1 == 0 { Sex::Female } else { Sex::Male };
            let i = s.spawn(culture_key, 0, hh, sex, year - 23,
                weighted(seed, &[0xC1, 0], &faiths), vec![], None);
            s.people[i].job = None;
            s.reindex();
            return s;
        }
        // Elders, their adult children and grandchildren, house by house.
        let mut made = 0usize;
        let mut h = 0u32;
        while made < population {
            let house = h % houses_n;
            let key = h as u64;
            let house_faith = weighted(seed, &[0xC1, key], &faiths);
            let elder_age = 52 + index(seed, &[0xC2, key], 14) as i64;
            let hh = s.new_household(&s.houses[house as usize].name.clone());
            let grandpa = s.spawn(
                culture_key,
                house,
                hh,
                Sex::Male,
                year - elder_age,
                house_faith,
                vec![],
                None,
            );
            let grandma = s.spawn(
                culture_key,
                house,
                hh,
                Sex::Female,
                year - elder_age + 3,
                house_faith,
                vec![],
                None,
            );
            s.wed(grandpa, grandma);
            made += 2;
            let kids = 2 + index(seed, &[0xC3, key], 3);
            for k in 0..kids {
                if made >= population {
                    break;
                }
                let sex = if roll(seed, &[0xC4, key, k as u64]) < 0.5 {
                    Sex::Female
                } else {
                    Sex::Male
                };
                let born = year - (elder_age - 24 - 3 * k as i64);
                let child = s.spawn(
                    culture_key,
                    house,
                    hh,
                    sex,
                    born,
                    house_faith,
                    vec![grandpa, grandma],
                    None,
                );
                made += 1;
                if s.age_of(child) >= 24
                    && roll(seed, &[0xC5, key, k as u64]) < 0.75
                    && made < population
                {
                    // Married adult child with their own household and children.
                    let other_house = (house
                        + 1
                        + index(seed, &[0xC6, key, k as u64], houses_n.max(2) as usize - 1) as u32)
                        % houses_n;
                    let spouse_sex = if sex == Sex::Female {
                        Sex::Male
                    } else {
                        Sex::Female
                    };
                    let own = s.new_household(&s.houses[house as usize].name.clone());
                    let spouse = s.spawn(
                        culture_key,
                        other_house,
                        own,
                        spouse_sex,
                        born - 2 + index(seed, &[0xC7, key, k as u64], 5) as i64,
                        house_faith,
                        vec![],
                        None,
                    );
                    s.move_household(child, own);
                    s.wed(child, spouse);
                    made += 1;
                    let (mother, father) = if sex == Sex::Female {
                        (child, spouse)
                    } else {
                        (spouse, child)
                    };
                    let grandkids = index(seed, &[0xC8, key, k as u64], 4);
                    let child_house = match c.inheritance {
                        crate::culture::Inheritance::MothersLine => s.people[mother].house,
                        _ => s.people[father].house,
                    };
                    for g in 0..grandkids {
                        if made >= population {
                            break;
                        }
                        let gsex = if roll(seed, &[0xC9, key, k as u64, g as u64]) < 0.5 {
                            Sex::Female
                        } else {
                            Sex::Male
                        };
                        let gborn = born + 22 + 3 * g as i64;
                        if gborn > year {
                            break;
                        }
                        s.spawn(
                            culture_key,
                            child_house,
                            own,
                            gsex,
                            gborn,
                            house_faith,
                            vec![mother, father],
                            None,
                        );
                        made += 1;
                    }
                }
            }
            h += 1;
        }
        s.reindex();
        s.seat_offices();
        s.acquaint();
        s
    }

    pub fn reindex(&mut self) {
        self.index = self
            .people
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();
    }

    /// Restore lookups after loading a save.
    pub fn after_load(&mut self) {
        self.reindex();
        // Saves from before ruleset v2 lack the deeper layers; draw them now.
        self.rules.version = self.rules.version.max(crate::rules::SOUL_RULES_VERSION);
        for i in 0..self.people.len() {
            if !self.people[i].psyche.formed {
                self.people[i].psyche = crate::personality::Psyche::form(
                    self.seed,
                    &self.people[i],
                    &self.rules.personality,
                );
            }
        }
        // Couples from before there was a rule about them.
        self.settle_couples();
    }

    pub fn idx(&self, id: &CharacterId) -> Option<usize> {
        if self.index.len() != self.people.len() {
            return self.people.iter().position(|p| &p.id == id);
        }
        self.index.get(id).copied()
    }

    pub fn get(&self, id: &CharacterId) -> Option<&Person> {
        self.idx(id).map(|i| &self.people[i])
    }

    pub fn get_mut(&mut self, id: &CharacterId) -> Option<&mut Person> {
        self.idx(id).map(move |i| &mut self.people[i])
    }

    /// The words of a line but for the names of people in it: who is talked
    /// to is not what is talked about.
    pub fn without_names(&self, tokens: &[String]) -> Vec<String> {
        let named = |t: &String| {
            self.people
                .iter()
                .any(|p| p.name.split_whitespace().any(|n| n.to_lowercase() == *t))
        };
        tokens.iter().filter(|t| !named(t)).cloned().collect()
    }

    /// Whether this can be said in "we talked about ...".
    pub fn speakable(&self, topic: &str) -> bool {
        let tokens = self.without_names(&crate::lang::tokenize(topic));
        crate::memory::extract_topic(&format!("about {topic}"), &tokens).is_some_and(|(label, _)| label == topic)
    }

    pub fn name_of(&self, id: &CharacterId) -> String {
        self.get(id)
            .map_or_else(|| id.0.clone(), |p| p.name.clone())
    }

    pub fn age_of(&self, i: usize) -> u32 {
        self.people[i].age(self.date)
    }

    pub fn living(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|p| p.alive())
    }

    pub(crate) fn new_household(&mut self, name: &str) -> u32 {
        let id = self.households.len() as u32;
        self.households.push(Household {
            id,
            name: name.to_owned(),
            wallet: 30,
            food: 6.0,
            comfort: 0.5,
        });
        id
    }

    fn move_household(&mut self, person: usize, household: u32) {
        self.people[person].household = household;
    }

    /// Set the current in-game clock in minutes since midnight (`0..1440`).
    pub fn set_clock_minutes(&mut self, minutes: u16) {
        self.clock_minutes = Some(minutes % 1440);
    }

    /// Set the current in-game clock from a 24-hour floating hour `[0, 24)`.
    pub fn set_clock(&mut self, hour: f32) {
        if hour.is_finite() {
            let mins = (hour.rem_euclid(24.0) * 60.0).floor() as u16 % 1440;
            self.clock_minutes = Some(mins);
        }
    }

    pub fn household_members(&self, household: u32) -> Vec<usize> {
        self.people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.alive() && p.household == household)
            .map(|(i, _)| i)
            .collect()
    }

    /// Create a person. Temperament is chance and culture; values come from
    /// the parents given (or from custom alone for founders).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn(
        &mut self,
        culture_key: CultureKey,
        house: u32,
        household: u32,
        sex: Sex,
        born_year: i64,
        faith_key: crate::culture::FaithKey,
        parents: Vec<usize>,
        name: Option<String>,
    ) -> usize {
        let c = culture(culture_key);
        let n = self.next_person;
        self.next_person += 1;
        let key = hash_str(&format!("p{n}")) ^ self.seed;
        let id = CharacterId::from(format!("npc_{n:05}"));
        let traits = temperament(self.seed, key, c);
        let piety = around(
            self.seed,
            &[0xD0, key],
            faith(faith_key).tenets.piety * 0.8 + 0.1,
            0.3,
        );
        let parent_values: Vec<_> = parents.iter().map(|&p| self.people[p].values).collect();
        let parent_refs: Vec<&_> = parent_values.iter().collect();
        let values = upbringing(self.seed, key, &parent_refs, c, piety);
        let looks = if parents.len() == 2 {
            crate::family::mix_looks(
                self.seed,
                key,
                self.people[parents[0]].looks,
                self.people[parents[1]].looks,
            )
        } else {
            bits(self.seed, &[0xD1, key])
        };
        let name = name.unwrap_or_else(|| {
            let ancestor = self.houses[house as usize]
                .ancestors
                .first()
                .map(|a| a.name.clone());
            let taken = |candidate: &str| self.people.iter().any(|p| p.name == candidate);
            child_name(self.seed, key, c, sex, &taken, ancestor.as_deref())
        });
        let month = 1 + index(self.seed, &[0xD2, key], 12) as u8;
        let day = 1 + index(self.seed, &[0xD3, key], 28) as u8;
        let mut attracted_to = vec![if sex == Sex::Female {
            Sex::Male
        } else {
            Sex::Female
        }];
        if self.rules.same_sex_couples && roll(self.seed, &[0xD4, key]) < 0.06 {
            attracted_to = vec![sex];
        }
        let mut person = Person {
            id: id.clone(),
            name,
            sex,
            birth: GameDate::new(born_year, month, day).expect("valid birth date"),
            death: None,
            culture: culture_key,
            faith: faith_key,
            piety,
            house,
            household,
            traits,
            values,
            needs: Needs::default(),
            affect: Affect::default(),
            rank: Rank::Commoner,
            job: None,
            skill: around(self.seed, &[0xD5, key], 0.5, 0.3),
            looks,
            beauty: beauty(looks),
            attracted_to,
            wants_children: around(
                self.seed,
                &[0xD6, key],
                0.4 + values.tradition * 0.3 + faith(faith_key).tenets.kinship * 0.2,
                0.25,
            ),
            spouse: None,
            parents: parents.iter().map(|&p| self.people[p].id.clone()).collect(),
            children: Vec::new(),
            bonds: BTreeMap::new(),
            memory: Default::default(),
            grievances: Vec::new(),
            thoughts: Vec::new(),
            doing: Activity::Leisure,
            place: Place::Home,
            dispositions: Vec::new(),
            is_player: false,
            rootless: false,
            psyche: Default::default(),
            body: crate::body::Body::of(crate::body::build(self.seed, key)),
            bondage: None,
        };
        person.refresh_dispositions();
        person.psyche =
            crate::personality::Psyche::form(self.seed, &person, &self.rules.personality);
        let me = self.people.len();
        self.people.push(person);
        self.index.insert(id.clone(), me);
        if self.age_of(me) >= self.work_age() {
            self.assign_job(me);
        }
        for &p in &parents {
            let parent_id = self.people[p].id.clone();
            let warmth = 0.55 + self.people[p].traits.agreeableness * 0.35;
            self.people[p].children.push(id.clone());
            self.people[p]
                .bonds
                .insert(id.clone(), Bond::kin(Kin::Child, warmth));
            self.people[me].bonds.insert(
                parent_id.clone(),
                Bond::kin(Kin::Parent, 0.5 + traits.agreeableness * 0.3),
            );
            // Siblings and grandparents.
            let siblings: Vec<CharacterId> = self.people[p]
                .children
                .iter()
                .filter(|c| **c != id)
                .cloned()
                .collect();
            for sib in siblings {
                if let Some(si) = self.idx(&sib) {
                    self.people[si]
                        .bonds
                        .entry(id.clone())
                        .or_insert_with(|| Bond::kin(Kin::Sibling, 0.5));
                    self.people[me]
                        .bonds
                        .entry(sib)
                        .or_insert_with(|| Bond::kin(Kin::Sibling, 0.5));
                }
            }
            for gp in self.people[p].parents.clone() {
                if let Some(gi) = self.idx(&gp) {
                    self.people[gi]
                        .bonds
                        .entry(id.clone())
                        .or_insert_with(|| Bond::kin(Kin::Grandchild, 0.7));
                    self.people[me]
                        .bonds
                        .entry(gp)
                        .or_insert_with(|| Bond::kin(Kin::Grandparent, 0.6));
                }
            }
        }
        me
    }

    pub fn work_age(&self) -> u32 {
        if self.era >= Era::Modern { 18 } else { 14 }
    }

    fn assign_job(&mut self, i: usize) {
        let key = hash_str(&self.people[i].id.0) ^ self.seed;
        let options: Vec<_> = jobs_in(self.era)
            .filter(|j| j.rank <= Rank::Notable)
            .collect();
        let total: u32 = options.iter().map(|j| j.weight).sum();
        let mut pick = (roll(self.seed, &[0xD7, key]) * total as f32) as u32;
        // Children of skilled parents tend to follow their trade.
        let parent_job = self.people[i]
            .parents
            .iter()
            .filter_map(|p| self.get(p))
            .find_map(|p| p.job.clone());
        if let Some(pj) = parent_job {
            if roll(self.seed, &[0xD8, key]) < 0.45 {
                if let Some(job) = options.iter().find(|j| j.key == pj) {
                    self.people[i].job = Some(job.key.to_owned());
                    self.people[i].rank = self.people[i].rank.max(job.rank);
                    return;
                }
            }
        }
        for job in options {
            if pick < job.weight {
                self.people[i].job = Some(job.key.to_owned());
                self.people[i].rank = self.people[i].rank.max(job.rank);
                return;
            }
            pick -= job.weight;
        }
    }

    /// Marry two people: spouse bonds, in-laws and a shared household.
    pub fn wed(&mut self, a: usize, b: usize) {
        let (ida, idb) = (self.people[a].id.clone(), self.people[b].id.clone());
        let affection = 0.55 + roll(self.seed, &[0xD9, hash_str(&ida.0), hash_str(&idb.0)]) * 0.35;
        self.people[a].spouse = Some(idb.clone());
        self.people[b].spouse = Some(ida.clone());
        let mut ba = Bond::kin(Kin::Spouse, affection);
        ba.attraction = 0.6;
        self.people[a].bonds.insert(idb.clone(), ba.clone());
        self.people[b].bonds.insert(ida.clone(), ba);
        let household = self.people[a].household;
        self.people[b].household = household;
        self.join_families(a, b);
    }

    /// Parents of one of the two become parents-in-law of the other.
    pub(crate) fn join_families(&mut self, a: usize, b: usize) {
        for (x, y) in [(a, b), (b, a)] {
            let yid = self.people[y].id.clone();
            for parent in self.people[x].parents.clone() {
                if let Some(pi) = self.idx(&parent) {
                    self.people[pi]
                        .bonds
                        .entry(yid.clone())
                        .or_insert_with(|| Bond::kin(Kin::ChildInLaw, 0.3));
                    self.people[y]
                        .bonds
                        .entry(parent)
                        .or_insert_with(|| Bond::kin(Kin::ParentInLaw, 0.3));
                }
            }
        }
    }

    /// Fill offices from the most senior members of the first house.
    fn seat_offices(&mut self) {
        let adults: Vec<usize> = (0..self.people.len())
            .filter(|&i| self.age_of(i) >= self.rules.adult_age)
            .collect();
        let mut by_seniority = adults.clone();
        by_seniority.sort_by_key(|&i| {
            (
                self.people[i].house != 0,
                self.people[i].birth,
                self.people[i].id.clone(),
            )
        });
        let ruler = by_seniority[0];
        self.people[ruler].rank = Rank::Sovereign;
        let mut used = vec![ruler];
        self.realm.offices[0].holder = Some(self.people[ruler].id.clone());
        for o in 1..self.realm.offices.len() {
            let kind = self.realm.offices[o].kind;
            let candidate =
                adults
                    .iter()
                    .copied()
                    .filter(|i| !used.contains(i))
                    .max_by(|&x, &y| {
                        let score = |i: usize| {
                            let p = &self.people[i];
                            let fit = match kind {
                                OfficeKind::Judge => p.traits.honesty + p.traits.conscientiousness,
                                OfficeKind::HighPriest => p.piety * 2.0,
                                OfficeKind::Treasurer => p.traits.conscientiousness * 2.0,
                                OfficeKind::Captain => (1.0 - p.traits.emotionality) * 2.0,
                                _ => p.age(self.date) as f32 / 40.0,
                            };
                            fit + (p.house == 0) as u8 as f32 * 0.5
                        };
                        score(x).total_cmp(&score(y))
                    });
            if let Some(i) = candidate {
                used.push(i);
                self.people[i].rank = self.people[i].rank.max(Rank::Elite);
                self.realm.offices[o].holder = Some(self.people[i].id.clone());
            }
        }
        for i in 0..self.people.len() {
            if self.people[i].house == 0
                && self.people[i].rank < Rank::Noble
                && self.age_of(i) >= self.rules.adult_age
            {
                self.people[i].rank = self.people[i].rank.max(Rank::Noble);
            }
        }
    }

    /// What a person is called for their rank. Who rules a hamlet is no king.
    pub fn title_of(&self, p: &Person) -> crate::lang::Bi {
        match self.seat {
            Some(seat) if p.rank == Rank::Sovereign => {
                seat.ruler(self.era, p.sex == crate::soul::Sex::Male)
            }
            _ => p.rank.title(self.era),
        }
    }

    /// Everyone in a small community knows of everyone; neighbours and old
    /// house feuds colour first impressions.
    fn acquaint(&mut self) {
        let n = self.people.len();
        for a in 0..n {
            for b in 0..n {
                if a == b || self.people[a].bonds.contains_key(&self.people[b].id) {
                    continue;
                }
                let k = [
                    hash_str(&self.people[a].id.0),
                    hash_str(&self.people[b].id.0),
                ];
                let close = roll(self.seed, &[0xDA, k[0], k[1]]);
                if close < 0.35 || self.people[a].household == self.people[b].household {
                    let feud =
                        self.houses[self.people[a].house as usize].feud_with(self.people[b].house);
                    let bond = Bond {
                        familiarity: 0.2 + close,
                        affection: (close - 0.15) * 0.6 - feud * 0.4,
                        resentment: feud * 0.3,
                        respect: (self.people[b].rank.status() - 0.2) * 0.5,
                        ..Bond::default()
                    };
                    let bid = self.people[b].id.clone();
                    self.people[a].bonds.insert(bid, bond);
                }
            }
        }
    }

    /// Add the player as a member of the community.
    pub fn add_player(
        &mut self,
        name: &str,
        sex: Sex,
        age: u32,
        rank: Rank,
        job: Option<&str>,
    ) -> CharacterId {
        let c = culture(
            self.people
                .first()
                .map_or(CultureKey::RiverCurrent, |p| p.culture),
        );
        let hh = self.new_household(name);
        let faith_key = self
            .people
            .first()
            .map_or(crate::culture::FaithKey::Ancestors, |p| p.faith);
        let i = self.spawn(
            c.key,
            0,
            hh,
            sex,
            self.date.year - age as i64,
            faith_key,
            vec![],
            Some(name.to_owned()),
        );
        let p = &mut self.people[i];
        p.is_player = true;
        p.rank = rank;
        p.job = job.map(str::to_owned);
        p.id = CharacterId::from("player");
        p.house = u32::MAX;
        self.households[hh as usize].wallet = 100;
        let id = p.id.clone();
        self.player = Some(id.clone());
        self.reindex();
        id
    }

    pub fn is_player(&self, id: &CharacterId) -> bool {
        self.player.as_ref() == Some(id)
    }

    /// Whether this is the body the player lives in, be it one of their own
    /// or a villager's they have taken over.
    pub(crate) fn played(&self, p: &Person) -> bool {
        p.is_player || self.is_player(&p.id)
    }

    /// Tell the society where someone is, so witnesses can be found.
    pub fn set_place(&mut self, who: &CharacterId, place: Place) {
        if let Some(p) = self.get_mut(who) {
            p.place = place;
        }
    }

    pub(crate) fn story(&mut self) -> u64 {
        self.next_story += 1;
        self.next_story
    }

    /// Record a deed. The target and witnesses remember it first-hand; the
    /// rest of the community will hear of it through gossip. Returns the
    /// story id.
    pub fn deed(
        &mut self,
        actor: &CharacterId,
        deed: Deed,
        target: Option<&CharacterId>,
        witnesses: Witnesses,
        note: &str,
    ) -> u64 {
        let story = self.story();
        let actor_place = self.get(actor).map(|p| p.place);
        let mut seen: Vec<CharacterId> = match witnesses {
            Witnesses::Nearby => self
                .living()
                .filter(|p| Some(p.place) == actor_place && &p.id != actor)
                .map(|p| p.id.clone())
                .collect(),
            Witnesses::These(list) => list,
            Witnesses::Nobody => Vec::new(),
        };
        if let Some(t) = target {
            if !seen.contains(t) {
                seen.push(t.clone());
            }
        }
        for who in seen {
            let source = if Some(&who) == target {
                Source::Suffered
            } else {
                Source::Witnessed
            };
            let episode = Episode {
                story,
                day: self.day,
                deed,
                actor: actor.clone(),
                target: target.cloned(),
                source,
                certainty: 1.0,
                salience: 0.6 + deed.spec().harm.max(deed.spec().benefit) * 0.4,
                feeling: 0.0,
                permanent: deed.is_grave(),
                note: note.to_owned(),
            };
            self.inform(&who, episode);
        }
        if deed == Deed::Murder {
            if let Some(t) = target {
                self.die(t, Some(actor.clone()));
            }
        }
        story
    }

    /// Let someone learn of an episode and react to it: feelings, bonds and,
    /// for wrongs that touch them, a grievance to deliberate over.
    pub fn inform(&mut self, listener: &CharacterId, mut episode: Episode) {
        let Some(li) = self.idx(listener) else { return };
        if self.people[li].is_player || !self.people[li].alive() || &episode.actor == listener {
            return;
        }
        let spec = episode.deed.spec();
        let f = faith(self.people[li].faith);
        let c = self.people[li].customs();
        let wrong = episode.deed.wrongness(f, c);
        // How much this touches me: myself, my kin, my friends, or a stranger.
        let touch = match &episode.target {
            Some(t) if t == listener => 1.0,
            Some(t) => {
                let b = self.people[li].bonds.get(t);
                b.map_or(0.0, |b| {
                    b.kin
                        .map_or(0.0, Kin::closeness)
                        .max(b.affection.max(0.0) * 0.6)
                })
            }
            None => 0.0,
        };
        let harm = spec.harm * touch;
        let benefit = spec.benefit * touch;
        episode.feeling = (benefit - harm - wrong * 0.3 * (1.0 - touch)).clamp(-1.0, 1.0);
        if touch > 0.5 {
            episode.permanent |= spec.harm >= 0.5 || spec.benefit >= 0.6;
        }
        let player = self.player.clone();
        let learned = self.people[li]
            .memory
            .learn(episode.clone(), player.as_ref());
        if matches!(learned, Learned::Ignored) {
            return;
        }
        let rules = self.rules.clone();
        let certainty = episode.certainty;
        let actor = episode.actor.clone();
        let day = self.day;
        let p = &mut self.people[li];
        let fresh = matches!(learned, Learned::New);
        let scale = if fresh { 1.0 } else { 0.25 };
        let bond = p.bond(&actor);
        if spec.harm > 0.0 {
            let blow = (harm + wrong * 0.25) * certainty * scale;
            push(
                &mut bond.affection,
                -blow * 0.8 * rules.negativity_bias / 2.0,
                -1.0,
                1.0,
            );
            push(&mut bond.resentment, blow * 0.9, 0.0, 1.0);
            bond.betrayed(blow, &rules);
            if spec.physical {
                push(&mut bond.fear, blow * 0.6, 0.0, 1.0);
            }
            push(
                &mut bond.respect,
                -wrong * 0.3 * certainty * scale,
                -1.0,
                1.0,
            );
            if harm * wrong > 0.05 && certainty > 0.2 {
                let victim = episode.target.clone().filter(|t| t != listener);
                wronged(
                    p,
                    &actor,
                    victim,
                    episode.deed,
                    episode.story,
                    harm.max(wrong * 0.15),
                    wrong,
                    certainty,
                    day,
                );
            } else if wrong > 0.4 {
                p.affect.feel(Emotion::Disgust, wrong * 0.3 * certainty);
            }
        } else if spec.benefit > 0.0 {
            let gift = (benefit + spec.benefit * 0.15) * certainty * scale;
            push(&mut bond.affection, gift * 0.6, -1.0, 1.0);
            push(&mut bond.respect, gift * 0.3, -1.0, 1.0);
            bond.reliable(gift * 2.0);
            if touch >= 1.0 {
                push(&mut bond.obligation, spec.benefit * 0.5, -1.0, 1.0);
                p.affect.feel(Emotion::Gratitude, spec.benefit);
            }
            // Amends ease an open grievance.
            if matches!(
                episode.deed,
                Deed::Compensation | Deed::Apology | Deed::Mercy
            ) {
                let forgiveness = f.tenets.forgiveness;
                if let Some(g) = p
                    .grievances
                    .iter_mut()
                    .find(|g| g.against == actor && g.open())
                {
                    crate::conscience::apology(g, 0.6, spec.benefit * 0.5, forgiveness);
                }
            }
        }
    }

    /// Someone dies. Kin grieve, the house remembers, offices fall vacant.
    pub fn die(&mut self, who: &CharacterId, killer: Option<CharacterId>) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(i) = self.idx(who) else {
            return events;
        };
        if !self.people[i].alive() {
            return events;
        }
        self.people[i].death = Some(self.date);
        let name = self.people[i].name.clone();
        let (born, sex, house) = (
            self.people[i].birth.year,
            self.people[i].sex,
            self.people[i].house,
        );
        if let Some(h) = self.houses.get_mut(house as usize) {
            let remembered_for = killer
                .as_ref()
                .map_or_else(String::new, |k| format!("killed by {}", k.0));
            h.ancestors.insert(
                0,
                crate::family::Ancestor {
                    name: name.clone(),
                    sex,
                    generation: 0,
                    born,
                    died: self.date.year,
                    remembered_for,
                },
            );
        }
        if let Some(spouse) = self.people[i].spouse.clone() {
            if let Some(si) = self.idx(&spouse) {
                self.people[si].spouse = None;
                if let Some(b) = self.people[si].bonds.get_mut(who) {
                    b.romance = Romance::None;
                }
            }
        }
        let mourners: Vec<(usize, f32)> = self
            .people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.alive())
            .filter_map(|(m, p)| p.bonds.get(who).map(|b| (m, b.closeness())))
            .filter(|(_, c)| *c > 0.2)
            .collect();
        for (m, closeness) in mourners {
            self.people[m].affect.feel(Emotion::Grief, closeness);
            let (en, id) = (
                format!("{name} is gone. I keep expecting to hear their voice."),
                format!("{name} sudah tiada. Aku masih saja menunggu suaranya."),
            );
            let day = self.day;
            self.people[m].think(day, en, id);
        }
        for office in &mut self.realm.offices {
            if office.holder.as_ref() == Some(who) {
                office.holder = None;
                events.push(Event::OfficeChanged {
                    office: office.kind,
                    holder: None,
                });
            }
        }
        events.push(Event::Died {
            who: who.clone(),
            killer,
        });
        events.extend(self.succeed());
        events
    }

    /// Fill a vacant ruler's seat by the realm's succession custom.
    pub(crate) fn succeed(&mut self) -> Vec<Event> {
        if self.realm.holder(OfficeKind::Ruler).is_some() {
            return Vec::new();
        }
        let adult = self.rules.adult_age;
        let candidates: Vec<usize> = (0..self.people.len())
            .filter(|&i| {
                self.people[i].alive() && !self.people[i].is_player && self.age_of(i) >= adult
            })
            .collect();
        let choice = match self.realm.succession {
            Succession::Hereditary => candidates
                .iter()
                .copied()
                .filter(|&i| self.people[i].house == 0)
                .min_by_key(|&i| self.people[i].birth),
            Succession::Elders => candidates
                .iter()
                .copied()
                .max_by_key(|&i| (self.age_of(i) / 5, self.people[i].rank)),
            Succession::Election => candidates
                .iter()
                .copied()
                .max_by(|&a, &b| self.popularity(a).total_cmp(&self.popularity(b))),
        }
        .or_else(|| candidates.first().copied());
        let Some(heir) = choice else {
            return Vec::new();
        };
        let id = self.people[heir].id.clone();
        self.people[heir].rank = Rank::Sovereign;
        for office in &mut self.realm.offices {
            if office.holder.as_ref() == Some(&id) {
                office.holder = None;
            }
        }
        self.realm.offices[0].holder = Some(id.clone());
        self.realm.offices[0].since = self.day;
        self.realm.legitimacy = (self.realm.legitimacy * 0.5 + 0.35).min(1.0);
        vec![Event::OfficeChanged {
            office: OfficeKind::Ruler,
            holder: Some(id),
        }]
    }

    /// Mean regard of everyone who knows this person.
    pub fn popularity(&self, i: usize) -> f32 {
        let id = &self.people[i].id;
        let (sum, n) = self
            .living()
            .filter_map(|p| p.bonds.get(id))
            .fold((0.0, 0), |(s, n), b| (s + b.regard(), n + 1));
        if n == 0 { 0.0 } else { sum / n as f32 }
    }

    /// The ruler (anyone, the player included) changes a law. Everyone weighs
    /// the change against their own interests and the ruler's standing shifts.
    pub fn decree(&mut self, by: &CharacterId, law: Law, value: f32) -> Result<f32, &'static str> {
        if self.realm.holder(OfficeKind::Ruler) != Some(by) {
            return Err("only the ruler can change the law");
        }
        let laws_before = self.realm.laws;
        let before = self.realm.set(law, value);
        let laws_after = self.realm.laws;
        let day = self.day;
        for p in self.people.iter_mut().filter(|p| p.alive() && !p.is_player) {
            let faction = crate::politics::Faction::of(
                p.rank,
                p.job.as_deref().and_then(crate::work::job).map(|j| j.trade),
            );
            let delta = faction.content_with(&laws_after) - faction.content_with(&laws_before);
            let bond = p.bond(by);
            push(&mut bond.affection, delta * 0.5, -1.0, 1.0);
            push(&mut bond.respect, delta * 0.3, -1.0, 1.0);
            if delta < -0.08 {
                let (en, id) = (
                    "The new law hurts people like me.".to_owned(),
                    "Hukum baru itu menyusahkan orang seperti aku.".to_owned(),
                );
                p.think(day, en, id);
            }
        }
        if law == Law::Tax && value >= 0.35 && value > before {
            let ids: Vec<CharacterId> = self
                .living()
                .filter(|p| !p.is_player && p.rank <= Rank::Skilled)
                .map(|p| p.id.clone())
                .take(12)
                .collect();
            let story = self.story();
            for who in ids {
                let ep = Episode {
                    story,
                    day,
                    deed: Deed::Oppression,
                    actor: by.clone(),
                    target: Some(who.clone()),
                    source: Source::Suffered,
                    certainty: 1.0,
                    salience: 0.6,
                    feeling: -0.4,
                    permanent: false,
                    note: "crushing taxes".into(),
                };
                self.inform(&who, ep);
            }
        }
        Ok(before)
    }

    /// The ruler grants an office. The new holder owes them; rivals resent it.
    pub fn appoint(
        &mut self,
        by: &CharacterId,
        office: OfficeKind,
        who: &CharacterId,
    ) -> Result<(), &'static str> {
        if self.realm.holder(OfficeKind::Ruler) != Some(by) || office == OfficeKind::Ruler {
            return Err("only the ruler can appoint, and not to the throne");
        }
        let Some(slot) = self.realm.offices.iter_mut().find(|o| o.kind == office) else {
            return Err("no such office");
        };
        slot.holder = Some(who.clone());
        slot.since = self.day;
        if let Some(p) = self.get_mut(who) {
            p.rank = p.rank.max(Rank::Elite);
            let b = p.bond(by);
            push(&mut b.obligation, 0.5, -1.0, 1.0);
            push(&mut b.affection, 0.2, -1.0, 1.0);
        }
        self.deed(
            by,
            Deed::Employment,
            Some(who),
            Witnesses::Nobody,
            "appointed to office",
        );
        Ok(())
    }

    /// Start a false story about someone. It spreads like any other.
    pub fn plant_rumour(
        &mut self,
        origin: &CharacterId,
        about: &CharacterId,
        deed: Deed,
        victim: Option<&CharacterId>,
        told_to: &CharacterId,
    ) -> u64 {
        let story = self.story();
        self.rumours.push(Rumour {
            story,
            about: about.clone(),
            victim: victim.cloned(),
            deed,
            truth: false,
            origin: origin.clone(),
            day: self.day,
            reach: 1,
        });
        let trust = self
            .get(told_to)
            .and_then(|p| p.bonds.get(origin))
            .map_or(0.4, Bond::trust);
        let doubt = self
            .get(told_to)
            .and_then(|p| p.bonds.get(about))
            .map_or(0.0, |b| b.affection.max(0.0) * 0.6);
        let ep = Episode {
            story,
            day: self.day,
            deed,
            actor: about.clone(),
            target: victim.cloned(),
            source: Source::Told(origin.clone()),
            certainty: clamp01(trust * self.rules.hearsay_discount * (1.0 - doubt) + 0.1),
            salience: 0.6,
            feeling: 0.0,
            permanent: false,
            note: String::new(),
        };
        self.inform(told_to, ep);
        story
    }

    /// Play out a physical intent the game resolved.
    pub fn resolve_intent(&mut self, index: usize, success: bool) -> Option<u64> {
        if index >= self.pending.len() {
            return None;
        }
        let intent = self.pending.remove(index);
        let deed = match intent.response {
            crate::conscience::Response::Ambush => Deed::Assault,
            crate::conscience::Response::Duel => Deed::Assault,
            _ => Deed::Vandalism,
        };
        if let Some(p) = self.get_mut(&intent.who) {
            if let Some(g) = p
                .grievances
                .iter_mut()
                .find(|g| g.against == intent.against && g.open())
            {
                g.acted = true;
                if success {
                    g.stage = crate::conscience::Stage::Resolved;
                }
            }
        }
        success.then(|| {
            self.deed(
                &intent.who,
                deed,
                Some(&intent.against),
                Witnesses::Nearby,
                "revenge",
            )
        })
    }

    pub fn active_schemes_of(&self, who: &CharacterId) -> impl Iterator<Item = &Scheme> {
        let who = who.clone();
        self.schemes
            .iter()
            .filter(move |s| s.active() && s.involves(&who))
    }
}

fn weighted<T: Copy>(seed: u64, parts: &[u64], options: &[(T, u32)]) -> T {
    let total: u32 = options.iter().map(|(_, w)| *w).sum();
    let mut pick = (roll(seed, parts) * total as f32) as u32;
    for (item, w) in options {
        if pick < *w {
            return *item;
        }
        pick -= *w;
    }
    options[0].0
}
