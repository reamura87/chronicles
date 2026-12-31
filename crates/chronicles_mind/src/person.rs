//! A whole person: identity, inner life, family ties, livelihood and memory.
use crate::bond::{Bond, Kin};
use crate::conscience::Grievance;
use crate::culture::{Culture, CultureKey, FaithKey, NO_PEOPLE, culture, faith};
use crate::lang::{Bi, Lang};
use crate::memory::Memory;
use crate::personality::Psyche;
use crate::soul::{Affect, Disposition, Needs, Rank, Sex, Traits, Values, dispositions};
use crate::work::Place;
use chronicles_ids::CharacterId;
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Activity {
    Sleep,
    Eat,
    Work,
    Worship,
    Socialize,
    Court,
    Family,
    Leisure,
    Shop,
    Brood,
    Mourn,
    Petition,
    Scheme,
    Beg,
    Steal,
    Study,
    Play,
    /// Indoors, waiting out a storm, flood or lightning.
    Shelter,
    /// Tying down roofs, raising stores, bringing animals in before it comes.
    Prepare,
    /// Leaving home for higher ground.
    Flee,
    /// Helping neighbours in a disaster.
    Rescue,
    /// Mending what the weather broke.
    Repair,
    /// Carrying water from far off in a drought.
    FetchWater,
    /// Out watching the storm or the floodwater.
    Watch,
    /// In bed, ill or hurt.
    Ail,
    /// Looking after somebody who is.
    Nurse,
}

impl Activity {
    pub fn name(self) -> Bi {
        match self {
            Activity::Sleep => Bi::new("sleeping", "tidur"),
            Activity::Eat => Bi::new("eating", "makan"),
            Activity::Work => Bi::new("working", "bekerja"),
            Activity::Worship => Bi::new("praying", "beribadah"),
            Activity::Socialize => Bi::new("chatting with neighbours", "mengobrol dengan tetangga"),
            Activity::Court => Bi::new(
                "spending time with a sweetheart",
                "menghabiskan waktu dengan kekasih",
            ),
            Activity::Family => Bi::new("tending to family", "mengurus keluarga"),
            Activity::Leisure => Bi::new("taking it easy", "bersantai"),
            Activity::Shop => Bi::new("buying supplies", "berbelanja"),
            Activity::Brood => Bi::new("brooding alone", "termenung sendirian"),
            Activity::Mourn => Bi::new("mourning", "berkabung"),
            Activity::Petition => Bi::new("seeking justice", "mencari keadilan"),
            Activity::Scheme => Bi::new("meeting in secret", "bertemu diam-diam"),
            Activity::Beg => Bi::new("begging for help", "meminta-minta bantuan"),
            Activity::Steal => Bi::new(
                "looking for something to take",
                "mencari sesuatu untuk diambil",
            ),
            Activity::Study => Bi::new("studying", "belajar"),
            Activity::Play => Bi::new("playing", "bermain"),
            Activity::Shelter => Bi::new("sheltering indoors", "berlindung di dalam rumah"),
            Activity::Prepare => Bi::new(
                "making the house ready for bad weather",
                "menyiapkan rumah menghadapi cuaca buruk",
            ),
            Activity::Flee => Bi::new("fleeing to higher ground", "mengungsi ke tempat tinggi"),
            Activity::Rescue => Bi::new("helping neighbours", "menolong tetangga"),
            Activity::Repair => Bi::new("repairing the house", "memperbaiki rumah"),
            Activity::FetchWater => Bi::new("fetching water", "mengambil air"),
            Activity::Watch => Bi::new("watching the storm", "menonton badai"),
            Activity::Ail => Bi::new("lying ill", "berbaring sakit"),
            Activity::Nurse => Bi::new("nursing somebody", "merawat orang sakit"),
        }
    }

    /// Activities during which a person is willing to be interrupted for a chat.
    pub fn open_to_talk(self) -> f32 {
        match self {
            Activity::Sleep => 0.05,
            Activity::Scheme | Activity::Steal => 0.2,
            Activity::Work | Activity::Petition | Activity::Worship | Activity::Mourn => 0.45,
            Activity::Flee | Activity::Rescue => 0.25,
            Activity::Prepare | Activity::Repair | Activity::FetchWater => 0.5,
            Activity::Brood | Activity::Court => 0.35,
            Activity::Ail | Activity::Nurse => 0.6,
            _ => 0.9,
        }
    }
}

/// An inner thought worth telling the voice about, in both languages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thought {
    pub day: i64,
    pub en: String,
    pub id: String,
}

impl Thought {
    pub fn text(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => &self.en,
            Lang::Id => &self.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: CharacterId,
    pub name: String,
    pub sex: Sex,
    pub birth: GameDate,
    #[serde(default)]
    pub death: Option<GameDate>,
    pub culture: CultureKey,
    pub faith: FaithKey,
    /// Personal devotion, `[0, 1]`.
    pub piety: f32,
    /// Index of the person's lineage in the society's houses.
    pub house: u32,
    pub household: u32,
    pub traits: Traits,
    pub values: Values,
    pub needs: Needs,
    pub affect: Affect,
    pub rank: Rank,
    pub job: Option<String>,
    pub skill: f32,
    /// Appearance genes, mixed from both parents.
    pub looks: u64,
    pub beauty: f32,
    pub attracted_to: Vec<Sex>,
    pub wants_children: f32,
    pub spouse: Option<CharacterId>,
    pub parents: Vec<CharacterId>,
    pub children: Vec<CharacterId>,
    pub bonds: BTreeMap<CharacterId, Bond>,
    pub memory: Memory,
    pub grievances: Vec<Grievance>,
    pub thoughts: Vec<Thought>,
    pub doing: Activity,
    pub place: Place,
    pub dispositions: Vec<Disposition>,
    #[serde(default)]
    pub is_player: bool,
    /// Of no people: nobody taught them any customs. `culture` then only says
    /// among whom they are.
    #[serde(default)]
    pub rootless: bool,
    /// Facets, coping, attachment, beliefs about fate, dreads and life story.
    #[serde(default)]
    pub psyche: Psyche,
    /// Weight, strength, wounds and illness.
    #[serde(default)]
    pub body: crate::body::Body,
    /// Held against their will, and since when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bondage: Option<crate::childhood::Bondage>,
}

impl Person {
    pub fn alive(&self) -> bool {
        self.death.is_none()
    }

    /// The customs they were raised in, if any.
    pub fn customs(&self) -> &'static Culture {
        if self.rootless {
            &NO_PEOPLE
        } else {
            culture(self.culture)
        }
    }

    pub fn age(&self, today: GameDate) -> u32 {
        let mut years = today.year - self.birth.year;
        if (today.month, today.day) < (self.birth.month, self.birth.day) {
            years -= 1;
        }
        years.max(0) as u32
    }

    pub fn bond(&mut self, other: &CharacterId) -> &mut Bond {
        // Look up first: most bonds exist, and `entry` would clone the key every time.
        if !self.bonds.contains_key(other) {
            self.bonds.insert(other.clone(), Bond::default());
        }
        self.bonds.get_mut(other).expect("inserted above")
    }

    pub fn kin_of(&self, other: &CharacterId) -> Option<Kin> {
        self.bonds.get(other).and_then(|b| b.kin)
    }

    pub fn has(&self, d: Disposition) -> bool {
        self.dispositions.contains(&d)
    }

    pub fn refresh_dispositions(&mut self) {
        let c = self.customs();
        let f = faith(self.faith);
        self.dispositions = dispositions(
            &self.traits,
            &self.values,
            self.piety,
            c.honor,
            f.tenets.forgiveness,
        );
    }

    pub fn think(&mut self, day: i64, en: String, id: String) {
        if self.thoughts.last().is_some_and(|t| t.en == en) {
            return;
        }
        self.thoughts.push(Thought { day, en, id });
        if self.thoughts.len() > 10 {
            self.thoughts.remove(0);
        }
    }

    /// How strongly this person resists doing harm, `[0, 1]`.
    pub fn conscience(&self) -> f32 {
        let f = faith(self.faith);
        (self.traits.honesty * 0.4
            + self.traits.agreeableness * 0.3
            + f.tenets.forgiveness * self.piety.max(0.3) * 0.3)
            .clamp(0.0, 1.0)
    }

    /// Weights for need urgency, shaped by temperament and values.
    pub fn need_weights(&self) -> [f32; 9] {
        let t = &self.traits;
        let v = &self.values;
        [
            1.6,
            1.2,
            0.8 + v.security * 0.6 + t.emotionality * 0.3,
            0.6 + t.extraversion * 0.6 + t.agreeableness * 0.2,
            0.5 + v.achievement * 0.4 + v.power * 0.4,
            0.4 + t.emotionality * 0.3 + v.pleasure * 0.3,
            0.4 + t.conscientiousness * 0.4 + v.achievement * 0.3,
            self.piety * 1.2,
            0.3 + v.pleasure * 0.5 + v.security * 0.2,
        ]
    }

    pub fn pronoun(&self, lang: Lang) -> &'static str {
        match (lang, self.sex) {
            (Lang::En, Sex::Female) => "she",
            (Lang::En, Sex::Male) => "he",
            (Lang::Id, _) => "dia",
        }
    }
}
