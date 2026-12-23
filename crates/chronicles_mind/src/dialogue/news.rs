//! Terrible news, and what it does to whoever hears it.
//!
//! "Your son went under in the river!" is nothing to weigh with a hand at
//! the chin. This module finds such news in a line, holds it against what
//! the listener knows, and says how they take it: the ground goes from under
//! them, an old grief opens again, they do not believe a word of it, or, when
//! the trouble is the player's own, they feel with them. "I cried all night"
//! is such news as well. And they stay with it for as long as the player
//! does, instead of asking about the weather.
//!
//! What they were told stays with them until they have seen for themselves
//! ([`Society::look_into`]). News that was true makes whoever brought it
//! somebody to rely on. News that was not is a lie about the ones they love,
//! and they will ask about it.
use super::Stance;
use super::analyze::{Analysis, Names};
use super::lexicon::{NEGATION, QUESTION_WORDS};
use super::touch;
use crate::act::Act;
use crate::bond::{Bond, Kin, Romance};
use crate::deed::Deed;
use crate::lang::{Lang, stem_id, tokenize};
use crate::memory::{Hearsay, same_words};
use crate::person::Person;
use crate::rand::index;
use crate::rules::NewsRules;
use crate::society::{Society, Witnesses};
use crate::soul::{Disposition, Emotion, Sex};
use chronicles_ids::CharacterId;
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

/// What is said to have happened, the gravest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum What {
    /// The speaker does not want to live any more.
    Despair,
    Died,
    /// Drowning, burning, buried, attacked.
    Danger,
    /// A house or a whole village.
    Ruin,
    Lost,
    Hurt,
    Ill,
    /// The speaker is afraid.
    Afraid,
    /// The speaker is sad, lonely, or misses somebody.
    Low,
}

impl What {
    /// Whether it is only in the speaker's heart.
    pub fn within(self) -> bool {
        matches!(self, What::Afraid | What::Low)
    }
}

/// How somebody belongs to somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tie {
    Child,
    Mother,
    Father,
    Parents,
    Spouse,
    Sweetheart,
    Sibling,
    Grandparent,
    Grandchild,
    Family,
    Friend,
    Beast,
    Home,
}

/// Whom it happened to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Whom {
    /// The speaker.
    Me,
    /// Somebody of the speaker's.
    Mine(Tie),
    /// Somebody of the listener's.
    Yours(Tie),
    /// Somebody of the village by name.
    Named(CharacterId),
    /// Whoever it is.
    Somebody,
}

/// Where it is said to have happened, as far as one can run there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    River,
    Lake,
    Well,
    Market,
    Woods,
    Home,
    /// The house of whoever says so.
    Theirs,
}

impl Place {
    /// "At the river".
    pub fn at(self, lang: Lang) -> &'static str {
        match self {
            Self::River => lang.pick("at the river", "di sungai"),
            Self::Lake => lang.pick("at the lake", "di danau"),
            Self::Well => lang.pick("at the well", "di sumur"),
            Self::Market => lang.pick("at the market", "di pasar"),
            Self::Woods => lang.pick("in the woods", "di hutan"),
            Self::Home => lang.pick("at home", "di rumah"),
            Self::Theirs => lang.pick("at your house", "di rumahmu"),
        }
    }
}

/// Terrible news, as the line tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    pub what: What,
    pub whom: Whom,
    /// The word for them: "anak", "mother", a name.
    pub word: String,
    /// The speaker says that they did it themselves.
    pub own_doing: bool,
    /// It happened long ago.
    pub old: bool,
    #[serde(default)]
    pub place: Option<Place>,
}

/// How the listener takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Take {
    /// Somebody of theirs, and they believe it.
    Struck,
    /// They cannot stay: they go and see for themselves.
    Going,
    /// They still doubt it, and go all the same.
    Persuaded,
    /// They lost them already.
    Mourning,
    /// They know who is ill or hurt, and look after them.
    Aware,
    Unbelieved,
    /// They have nobody like that.
    Nobody,
    /// The trouble is the speaker's, and they feel with them.
    Caring,
    /// Somebody else's trouble: they want to help.
    Alarmed,
    /// They bear too much of a grudge to care.
    Unmoved,
    /// It was made up, and the speaker says so.
    Fooled,
}

/// The news, and what it is to the one who hears it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tidings {
    pub news: News,
    pub take: Take,
    /// Whom it can be about, as far as they know them.
    pub people: Vec<CharacterId>,
    /// How near it goes, `[0, 1]`.
    pub near: f32,
    /// How many days ago they lost them, where they know.
    pub days: Option<i64>,
    /// How many lines they have stayed with it since.
    #[serde(default)]
    pub again: u32,
}

/// Terrible news somebody was told and has not seen for themselves yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tiding {
    pub by: CharacterId,
    pub words: String,
    pub what: What,
    pub people: Vec<CharacterId>,
    pub near: f32,
    pub believed: bool,
    /// Where they were told that it happened.
    #[serde(default)]
    pub place: Option<Place>,
}

/// From here on somebody is one of theirs.
const DEAR: f32 = 0.35;

/// Days for which news of a death is no news.
const FRESH: i64 = 40;

/// Lines for which they stay with it when nothing new is said about it.
const STAYS: u32 = 6;

impl Tidings {
    /// Whether they drop everything and go when they believe it.
    fn calls(&self) -> bool {
        self.near >= DEAR && self.news.what != What::Ill && !self.news.what.within()
    }

    /// Whether there is something to be done about it at once.
    pub fn urgent(&self) -> bool {
        matches!(self.take, Take::Caring | Take::Alarmed)
            && matches!(self.news.what, What::Danger | What::Lost | What::Ruin)
    }

    /// Whether they are on their way: to their own, or to help where they
    /// were told.
    pub fn leaves(&self) -> bool {
        matches!(self.take, Take::Going | Take::Persuaded) || self.helps()
    }

    /// Whether they know where somebody needs them.
    fn helps(&self) -> bool {
        let far = !matches!(self.news.whom, Whom::Me | Whom::Mine(Tie::Beast));
        self.urgent() && far && self.news.place.is_some()
    }

    /// Whether every second counts to them. A death takes the words away.
    pub(super) fn hurries(&self) -> bool {
        let struck = self.take == Take::Struck && self.calls() && self.news.what != What::Died;
        self.leaves() || self.urgent() || struck && !self.news.own_doing
    }

    /// The one it is about, when there is only one.
    fn who(&self) -> Option<&CharacterId> {
        match self.people.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }
}

impl Tiding {
    /// Whether it lets them wait until the next day to see for themselves.
    pub fn urgent(&self) -> bool {
        let danger = matches!(self.what, What::Danger | What::Ruin | What::Lost);
        self.believed && (danger || self.near >= DEAR && self.what != What::Ill)
    }
}

// Finding it in a line.

/// The words for what happens to people, the gravest first. A word that is
/// part of a longer one here stands after it.
const EVENTS: &[(What, &[&str])] = &[
    (
        What::Despair,
        &[
            "bunuh diri",
            "ingin mati",
            "mau mati",
            "pengen mati",
            "pingin mati",
            "lebih baik aku mati",
            "lebih baik saya mati",
            "mending aku mati",
            "mending mati",
            "tidak ingin hidup",
            "tak ingin hidup",
            "tidak mau hidup",
            "nggak mau hidup",
            "gak mau hidup",
            "lelah hidup",
            "capek hidup",
            "mengakhiri hidup",
            "mengakhiri hidupku",
            "akhiri hidupku",
            "kill myself",
            "want to die",
            "wish i were dead",
            "wish i was dead",
            "end my life",
            "end it all",
            "don't want to live",
            "do not want to live",
            "no reason to live",
        ],
    ),
    (
        What::Died,
        &[
            "meninggal dunia",
            "meninggal",
            "wafat",
            "tewas",
            "gugur",
            "mati",
            "telah tiada",
            "sudah tiada",
            "berpulang",
            "tidak tertolong",
            "tak tertolong",
            "dibunuh",
            "terbunuh",
            "died",
            "dead",
            "passed away",
            "drowned",
            "was killed",
            "were killed",
            "been killed",
            "got killed",
            "was murdered",
            "been murdered",
        ],
    ),
    (
        What::Danger,
        &[
            "tenggelam",
            "hanyut",
            "terseret",
            "sekarat",
            "tertimbun",
            "tertimpa",
            "terkubur",
            "terbakar",
            "diserang",
            "diterkam",
            "ditusuk",
            "dipukuli",
            "keracunan",
            "digigit ular",
            "terperosok",
            "terjatuh",
            "jatuh dari",
            "jatuh ke",
            "kecelakaan",
            "drowning",
            "dying",
            "went under",
            "going under",
            "swept away",
            "buried",
            "trapped",
            "attacked",
            "stabbed",
            "poisoned",
            "on fire",
            "burning",
            "fell from",
            "fell into",
            "fell off",
            "bitten by a snake",
        ],
    ),
    (
        What::Ruin,
        &[
            "kebakaran",
            "terbakar",
            "dibakar",
            "roboh",
            "ambruk",
            "runtuh",
            "hancur",
            "hanyut",
            "kebanjiran",
            "terendam",
            "dijarah",
            "diserang",
            "on fire",
            "burning",
            "burnt down",
            "burned down",
            "collapsed",
            "destroyed",
            "flooded",
            "washed away",
            "attacked",
            "there's a fire",
            "there is a fire",
        ],
    ),
    (
        What::Lost,
        &[
            "hilang",
            "menghilang",
            "diculik",
            "tersesat",
            "belum pulang",
            "tidak pulang",
            "tak pulang",
            "nggak pulang",
            "gak pulang",
            "missing",
            "kidnapped",
            "vanished",
            "disappeared",
            "is lost",
            "got lost",
            "am lost",
            "i'm lost",
            "not come home",
            "never came home",
            "is gone",
        ],
    ),
    (
        What::Hurt,
        &[
            "terluka",
            "luka",
            "berdarah",
            "cedera",
            "pingsan",
            "patah kaki",
            "patah tangan",
            "patah tulang",
            "hurt",
            "wounded",
            "injured",
            "bleeding",
            "fainted",
        ],
    ),
    (
        What::Ill,
        &[
            "sakit", "demam", "lumpuh", "muntah", "wabah", "ill", "sick", "fever", "plague",
        ],
    ),
    (
        What::Afraid,
        &[
            "aku takut",
            "saya takut",
            "takut sekali",
            "ketakutan",
            "terrified",
            "scared",
            "i'm afraid",
            "so afraid",
        ],
    ),
    (What::Low, MISSING),
    (
        What::Low,
        &[
            "sedih",
            "menangis",
            "nangis",
            "kesepian",
            "putus asa",
            "patah hati",
            "sakit hati",
            "hatiku hancur",
            "hatiku sakit",
            "hancur hatiku",
            "tidak sanggup",
            "tak sanggup",
            "nggak sanggup",
            "gak sanggup",
            "tidak kuat lagi",
            "nggak kuat lagi",
            "gak kuat lagi",
            "tidak tahu harus bagaimana",
            "tidak tahu harus gimana",
            "nggak tahu harus gimana",
            "gak tau harus gimana",
            "tidak punya siapa",
            "aku sendirian",
            "saya sendirian",
            "merasa sendirian",
            "hidup sendirian",
            "terpuruk",
            "hampa",
            "sad",
            "crying",
            "cried",
            "lonely",
            "heartbroken",
            "hopeless",
            "miserable",
            "all alone",
            "can't go on",
            "don't know what to do",
        ],
    ),
];

/// Whoever says these misses whoever is named after them.
const MISSING: &[&str] = &["rindu", "merindukan", "kangen", "miss", "missing"];

/// What somebody does to somebody else: whoever it happens to comes after.
const DEEDS: &[(What, &[&str])] = &[
    (
        What::Died,
        &["membunuh", "bunuh", "kubunuh", "killed", "murdered"],
    ),
    (
        What::Ruin,
        &["membakar", "kubakar", "burned", "burnt", "set fire to"],
    ),
    (What::Lost, &["menculik", "kuculik", "kidnapped"]),
    (
        What::Hurt,
        &["melukai", "menusuk", "kulukai", "kutusuk", "stabbed"],
    ),
];

/// What a word means nothing of the kind before: "sakit hati", "mati rasa".
const NOT_SO: &[(&str, &[&str])] = &[
    (
        "mati",
        &[
            "rasa",
            "lampu",
            "listrik",
            "gaya",
            "kutu",
            "matian",
            "suri",
            "bosan",
            "kebosanan",
            "kelaparan",
            "lapar",
            "ketawa",
            "tertawa",
            "penasaran",
            "malu",
            "langkah",
        ],
    ),
    ("sakit", &["hati", "jiwa"]),
    ("luka", &["hati", "batin", "lama"]),
    (
        "hilang",
        &["akal", "semangat", "kesabaran", "sabar", "harapan", "rasa"],
    ),
    ("hancur", &["hati", "hatiku"]),
    ("dead", &["tired", "serious", "wrong", "end", "sure", "of"]),
    ("sick", &["of"]),
    ("ill", &["at", "mannered", "tempered"]),
    ("hurt", &["you", "him", "her", "them", "your"]),
    ("dying", &["to", "of"]),
    ("burning", &["with"]),
];

/// Only imagined, hoped or feared.
const IMAGINED: &[&str] = &[
    "kalau",
    "kalo",
    "jika",
    "bila",
    "andai",
    "andaikan",
    "andaikata",
    "seandainya",
    "misalnya",
    "seumpama",
    "semoga",
    "mudahan",
    "takut",
    "khawatir",
    "mimpi",
    "bermimpi",
    "siapa",
    "kapan",
    "seperti",
    "kayak",
    "ibarat",
    "if",
    "unless",
    "hope",
    "wish",
    "afraid",
    "fear",
    "dreamt",
    "dreamed",
    "dream",
    "imagine",
    "suppose",
    "like",
    "who",
];

/// It did not happen, or only ought to.
const NOT_YET: &[&str] = &[
    "jangan", "hampir", "nyaris", "pantas", "layak", "patut", "harus", "almost", "nearly",
    "deserved", "deserves", "should", "must",
];

/// It has not happened yet.
const AHEAD: &[&str] = &[
    "akan", "bakal", "mau", "ingin", "bisa", "dapat", "hendak", "will", "going", "gonna", "might",
    "may", "could", "would", "can", "about",
];

/// It happened long ago.
const LONG_AGO: &[&str] = &[
    "dulu",
    "tahun lalu",
    "tahun yang lalu",
    "bertahun",
    "sudah lama",
    "sejak lama",
    "waktu aku kecil",
    "waktu saya kecil",
    "years ago",
    "long ago",
    "last year",
    "when i was",
];

/// Whoever says one of these takes it back.
const JOKES: &[&str] = &[
    "bercanda",
    "becanda",
    "canda",
    "bohong",
    "berbohong",
    "bohongan",
    "boong",
    "ngibul",
    "iseng",
    "kidding",
    "joking",
    "joke",
    "lying",
    "lied",
];

const TIES: &[(Tie, &[&str])] = &[
    (
        Tie::Child,
        &[
            "anak", "putra", "putri", "bayi", "son", "daughter", "child", "children", "kid",
            "kids", "baby",
        ],
    ),
    (
        Tie::Mother,
        &[
            "ibu", "mak", "emak", "bunda", "mama", "mother", "mom", "mum",
        ],
    ),
    (
        Tie::Father,
        &["bapak", "ayah", "bapa", "abah", "papa", "father", "dad"],
    ),
    (Tie::Parents, &["orangtua", "parents"]),
    (
        Tie::Spouse,
        &["istri", "isteri", "suami", "bini", "husband", "wife"],
    ),
    (
        Tie::Sweetheart,
        &[
            "kekasih",
            "pacar",
            "tunangan",
            "lover",
            "beloved",
            "betrothed",
        ],
    ),
    (
        Tie::Sibling,
        &[
            "adik", "kakak", "abang", "saudara", "saudari", "brother", "sister", "sibling",
        ],
    ),
    (
        Tie::Grandparent,
        &[
            "kakek",
            "nenek",
            "eyang",
            "mbah",
            "grandfather",
            "grandmother",
            "grandpa",
            "grandma",
        ],
    ),
    (
        Tie::Grandchild,
        &["cucu", "grandson", "granddaughter", "grandchild"],
    ),
    (
        Tie::Family,
        &[
            "keluarga",
            "kerabat",
            "paman",
            "bibi",
            "keponakan",
            "sepupu",
            "mertua",
            "family",
            "uncle",
            "aunt",
            "cousin",
            "nephew",
            "niece",
        ],
    ),
    (
        Tie::Friend,
        &[
            "teman",
            "sahabat",
            "kawan",
            "tetangga",
            "friend",
            "neighbour",
            "neighbor",
        ],
    ),
    (
        Tie::Beast,
        &[
            "kucing", "anjing", "kambing", "sapi", "kerbau", "kuda", "ayam", "ternak", "cat",
            "dog", "goat", "cow", "buffalo", "horse", "cattle",
        ],
    ),
    (
        Tie::Home,
        &["rumah", "gubuk", "pondok", "house", "home", "hut"],
    ),
];

/// Whoever was spoken of before.
const PRONOUNS: &[&str] = &["dia", "ia", "beliau", "he", "she", "him", "her"];

/// Between the word for somebody and whose they are: "adik kecilku".
const KINDS: &[&str] = &[
    "perempuan",
    "laki",
    "lelaki",
    "kecil",
    "sulung",
    "bungsu",
    "pertama",
    "kedua",
    "tunggal",
    "kandung",
    "tiri",
    "tersayang",
    "tercinta",
];

const SOMEBODY: &[&str] = &[
    "seseorang",
    "orang",
    "bocah",
    "warga",
    "penduduk",
    "someone",
    "somebody",
    "people",
    "man",
    "woman",
    "boy",
    "girl",
];
const PLACES: &[&str] = &[
    "desa", "kampung", "dusun", "lumbung", "ladang", "sawah", "pasar", "village", "barn", "fields",
    "market",
];

/// The words for where something happens.
const WHERE: &[(Place, &[&str])] = &[
    (
        Place::River,
        &["sungai", "kali", "jembatan", "river", "stream", "bridge"],
    ),
    (Place::Lake, &["danau", "telaga", "kolam", "lake", "pond"]),
    (Place::Well, &["sumur", "well"]),
    (
        Place::Market,
        &["pasar", "lapak", "warung", "market", "stall"],
    ),
    (Place::Woods, &["hutan", "forest", "woods"]),
    (Place::Home, &["rumah", "home", "house"]),
];

/// The words that stand before a place.
const AT: &[&str] = &[
    "di", "ke", "dekat", "pinggir", "tepi", "dalam", "dasar", "at", "in", "into", "by", "near",
    "to",
];

/// Whoever goes under does so in the water.
const UNDER: &[&str] = &["tenggelam", "hanyut", "drowning", "drowned", "drowns"];

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Me,
    You,
    Other,
}

fn owner(word: &str) -> Option<Owner> {
    Some(match word {
        "aku" | "saya" | "gue" | "gua" | "hamba" | "kita" | "kami" | "my" | "our" => Owner::Me,
        "kamu" | "kau" | "anda" | "engkau" | "lu" | "elo" | "your" => Owner::You,
        "dia" | "beliau" | "mereka" | "his" | "her" | "their" => Owner::Other,
        _ => return None,
    })
}

/// A word without "-ku", "-mu" or "-nya", and whose that makes it.
fn owned(word: &str) -> (&str, Option<Owner>) {
    for (suffix, owner) in [("ku", Owner::Me), ("mu", Owner::You), ("nya", Owner::Other)] {
        if let Some(stem) = word.strip_suffix(suffix).filter(|s| s.len() >= 3) {
            return (stem, Some(owner));
        }
    }
    (word, None)
}

/// Whether a word speaks to the listener: "kau", "padamu".
fn yours(word: &str) -> bool {
    owner(word).or(owned(word).1) == Some(Owner::You) || word == "you"
}

/// The words of a sentence, and after which of them the speaker stops.
struct Sentence {
    words: Vec<String>,
    stops: Vec<bool>,
    asks: bool,
}

fn sentences(text: &str) -> Vec<Sentence> {
    let ends = |c: char| matches!(c, '.' | '!' | '?' | ';' | '…' | '\n');
    let mut all = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(|c| !ends(c)) {
        rest = &rest[start..];
        let (body, tail) = rest.split_at(rest.find(ends).unwrap_or(rest.len()));
        let run = tail.find(|c| !ends(c)).unwrap_or(tail.len());
        let mut s = Sentence {
            words: Vec::new(),
            stops: Vec::new(),
            asks: tail[..run].contains('?'),
        };
        for clause in body.split([',', ':', '(', ')', '—']) {
            s.words.extend(tokenize(clause));
            s.stops.resize(s.words.len(), false);
            if let Some(last) = s.stops.last_mut() {
                *last = true;
            }
        }
        if let Some(first) = s.words.first() {
            s.asks |= QUESTION_WORDS.contains(&first.as_str());
            all.push(s);
        }
        rest = &tail[run..];
    }
    all
}

/// Somebody a sentence speaks of.
#[derive(Clone)]
struct Subject {
    from: usize,
    to: usize,
    /// Nothing when it is the listener themself.
    whom: Option<Whom>,
    word: String,
    /// "He", "she": whoever was spoken of before.
    back: bool,
    /// A house or a village.
    place: bool,
}

impl Sentence {
    fn word(&self, i: usize) -> &str {
        self.words.get(i).map_or("", String::as_str)
    }

    /// Whose somebody named at `from..=to` is, and the last word that says so.
    fn whose(&self, from: usize, to: usize) -> (Option<Owner>, usize) {
        let mut at = to;
        while !self.stops[at] && at < to + 2 {
            at += 1;
            let word = self.word(at);
            // "Your" and "her" stand before.
            if let Some(o) = owner(word).filter(|_| !matches!(word, "my" | "your" | "our" | "her"))
            {
                return (Some(o), at);
            }
            let (stem, o) = owned(word);
            if !KINDS.contains(&stem) {
                break;
            }
            if o.is_some() {
                return (o, at);
            }
        }
        for at in (from.saturating_sub(3)..from).rev() {
            if self.stops[at] {
                break;
            }
            let word = self.word(at);
            if matches!(word, "my" | "your" | "our" | "his" | "her" | "their") {
                return (owner(word), to);
            }
        }
        (None, to)
    }

    fn subjects(&self, names: Names) -> Vec<Subject> {
        let mut all = Vec::new();
        let mut at = 0;
        while at < self.words.len() {
            let from = at;
            at += 1;
            let word = self.word(from);
            let mut push = |to: usize, whom: Option<Whom>, word: &str, back: bool, place: bool| {
                all.push(Subject {
                    from,
                    to,
                    whom,
                    word: word.to_owned(),
                    back,
                    place,
                });
            };
            let (stem, own) = owned(word);
            // "Orang tua" is one word here.
            let parents = word == "orang" && owned(self.word(from + 1)).0 == "tua";
            let tie = TIES.iter().find_map(|(tie, words)| {
                words
                    .iter()
                    .find(|w| **w == word || **w == stem)
                    .map(|w| (*tie, *w))
            });
            if let Some((tie, name)) = tie.or(parents.then_some((Tie::Parents, "orang tua"))) {
                let to = from + usize::from(parents);
                let own = if parents {
                    owned(self.word(to)).1
                } else if name == word {
                    None
                } else {
                    own
                };
                let (own, to) = own.map_or_else(|| self.whose(from, to), |o| (Some(o), to));
                let whom = match (own, tie) {
                    (Some(Owner::Me), _) => Whom::Mine(tie),
                    (Some(Owner::You), _) => Whom::Yours(tie),
                    // "A child", "the house".
                    (Some(Owner::Other), _) | (None, Tie::Child | Tie::Home) => Whom::Somebody,
                    // "Ibu sakit": whoever says no more means their own.
                    (None, _) => Whom::Mine(tie),
                };
                push(to, Some(whom), name, false, tie == Tie::Home);
                at = to + 1;
            } else if let Some((_, id)) = names.iter().find(|(name, _)| {
                let first = name.split_whitespace().next().unwrap_or(name);
                !first.is_empty() && (first == word || first == stem)
            }) {
                let name = if stem.len() < word.len() && names.iter().any(|(n, _)| n == stem) {
                    stem
                } else {
                    word
                };
                push(from, Some(Whom::Named(id.clone())), name, false, false);
            } else {
                match word {
                    "aku" | "saya" | "gue" | "gua" | "hamba" | "i" | "i'm" | "i've" => {
                        push(from, Some(Whom::Me), word, false, false);
                    }
                    "kamu" | "kau" | "anda" | "engkau" | "lu" | "you" | "you're" => {
                        push(from, None, word, false, false);
                    }
                    "dia" | "ia" | "beliau" | "he" | "she" | "him" | "her" | "he's" | "she's" => {
                        push(from, Some(Whom::Somebody), word, true, false);
                    }
                    "ada" if self.word(from + 1) == "yang" => {
                        push(from + 1, Some(Whom::Somebody), "", false, false);
                    }
                    _ if SOMEBODY.contains(&word) => {
                        push(from, Some(Whom::Somebody), "", false, false);
                    }
                    _ if PLACES.contains(&stem) => {
                        push(from, Some(Whom::Somebody), stem, false, true);
                    }
                    _ => {}
                }
            }
        }
        all
    }

    /// The place this sentence speaks of: the first one after `from`, or else
    /// the last one before it.
    fn place(&self, from: usize) -> Option<Place> {
        let named = |at: usize| {
            let word = self.word(at);
            let (stem, whose) = owned(word);
            let (place, _) = WHERE
                .iter()
                .find(|(_, words)| words.contains(&word) || words.contains(&stem))?;
            let mut before = self.words[..at].iter().rev().map(String::as_str);
            let first = before.next().unwrap_or_default();
            let (second, third) = (before.next(), before.next());
            // "Sekali", "kali ini" and "as well" are no places.
            let stands = match word {
                "kali" => matches!(first, "di" | "ke"),
                "well" => first == "the",
                "home" => true,
                _ => {
                    let near = [Some(first), second].into_iter().flatten();
                    // "Di mana?" "Sungai!"
                    near.clone().any(|w| AT.contains(&w)) || self.words.len() <= 2
                }
            };
            let not = [Some(first), second, third]
                .into_iter()
                .flatten()
                .any(|w| NEGATION.contains(&w));
            // "Rumahku", "rumah saya", "my house".
            let next = self.word(at + 1);
            let mine = |w: &str| matches!(w, "my" | "our" | "aku" | "saya" | "kami" | "gue");
            let theirs = whose == Some(Owner::Me) || mine(first) || mine(next);
            let place = match place {
                Place::Home if theirs => Place::Theirs,
                p => *p,
            };
            (stands && !not).then_some(place)
        };
        let from = from.min(self.words.len());
        (from..self.words.len())
            .find_map(named)
            .or_else(|| (0..from).rev().find_map(named))
    }

    /// Where a phrase stands, if anywhere.
    fn find(&self, phrase: &str) -> Option<(usize, usize)> {
        let parts: Vec<&str> = phrase.split(' ').collect();
        (0..self.words.len()).find_map(|at| {
            let to = at + parts.len();
            let fits = to <= self.words.len()
                && parts
                    .iter()
                    .zip(&self.words[at..to])
                    .all(|(p, w)| w == p || stem_id(w) == *p);
            fits.then_some((at, to))
        })
    }

    /// The gravest thing this sentence says has happened.
    /// `last` is whoever was spoken of before.
    fn tells(&self, names: Names, last: &mut Option<Subject>) -> Option<News> {
        let subjects = self.subjects(names);
        let mut told = None;
        if !self.asks {
            told = self
                .deed(&subjects)
                .or_else(|| self.event(&subjects, last.as_ref()));
        }
        if let Some(s) = subjects
            .into_iter()
            .rfind(|s| !s.back && !s.word.is_empty())
        {
            *last = Some(s);
        }
        told
    }

    /// Whether what stands at `at` is only imagined, feared or denied.
    fn unreal(&self, at: usize) -> bool {
        let before = &self.words[..at];
        before.iter().any(|w| IMAGINED.contains(&w.as_str()))
            || before[at.saturating_sub(2)..].iter().any(|w| {
                NEGATION.contains(&w.as_str())
                    || NOT_YET.contains(&w.as_str())
                    || matches!(w.as_str(), "isn't" | "wasn't" | "aren't")
            })
    }

    fn ahead(&self, at: usize) -> bool {
        self.words[at.saturating_sub(2)..at]
            .iter()
            .any(|w| AHEAD.contains(&w.as_str()))
    }

    fn long_ago(&self) -> bool {
        LONG_AGO.iter().any(|p| self.find(p).is_some())
    }

    /// Somebody did it to somebody.
    fn deed(&self, subjects: &[Subject]) -> Option<News> {
        for (what, words) in DEEDS {
            for word in *words {
                let Some((at, to)) = self.find(word) else {
                    continue;
                };
                let victim = subjects.iter().find(|s| s.from >= to && s.from < to + 3);
                let Some((victim, whom)) = victim.and_then(|v| Some((v, v.whom.clone()?))) else {
                    continue;
                };
                let theirs = matches!(whom, Whom::Yours(_) | Whom::Mine(_) | Whom::Named(_));
                let actor = subjects.iter().rfind(|s| s.to < at);
                // "Kubunuh": I did, or I will.
                let mine = word.starts_with("ku");
                let done = ["sudah", "telah", "tadi", "barusan", "already", "just"]
                    .iter()
                    .any(|w| self.find(w).is_some());
                let own_doing = mine || actor.is_some_and(|a| a.whom == Some(Whom::Me));
                // "Dibunuh" and "was killed" are told below.
                let passive = matches!(self.word(at.wrapping_sub(1)), "was" | "were" | "been");
                if !theirs
                    || passive
                    || self.unreal(at)
                    || self.ahead(at)
                    || (*what == What::Ruin) != victim.place
                    || (mine || *word == "bunuh") && !done
                    // Whoever has no doer here is told of by the events.
                    || actor.is_none() && !mine
                {
                    continue;
                }
                return Some(News {
                    what: *what,
                    whom,
                    word: victim.word.clone(),
                    own_doing,
                    old: self.long_ago(),
                    place: self.place(to),
                });
            }
        }
        None
    }

    /// Something happened to somebody.
    fn event(&self, subjects: &[Subject], last: Option<&Subject>) -> Option<News> {
        for (what, phrases) in EVENTS {
            for phrase in *phrases {
                let Some((at, to)) = self.find(phrase) else {
                    continue;
                };
                let after = self.word(to);
                let key = phrase.rsplit(' ').next().unwrap_or(phrase);
                let idiom = NOT_SO
                    .iter()
                    .any(|(word, then)| *word == key && then.contains(&after));
                if idiom || self.unreal(at) {
                    continue;
                }
                if what.within() {
                    if let Some(news) = self.within(*what, phrase, (at, to), subjects) {
                        return Some(news);
                    }
                    continue;
                }
                if let Some(news) = self.befalls(*what, (at, to), subjects, last) {
                    return Some(news);
                }
            }
        }
        None
    }

    /// What goes on in the speaker's own heart.
    fn within(
        &self,
        what: What,
        phrase: &str,
        (at, to): (usize, usize),
        subjects: &[Subject],
    ) -> Option<News> {
        let me = match subjects.iter().rfind(|s| s.from <= at) {
            Some(s) => s.whom == Some(Whom::Me),
            // "Hatiku hancur", "rasanya mau menangis", but not "sedih ya".
            None => phrase.contains(' ') || at > 0 && self.word(0) == "rasanya",
        };
        // Whoever misses or fears the one they talk to means something else.
        let about = subjects.iter().find(|s| s.from >= to && s.from < to + 3);
        let them = self.words.iter().skip(to).take(3).any(|w| yours(w));
        let missed = about.filter(|_| MISSING.contains(&phrase));
        let whole = me && !them && (missed.is_some() || !MISSING.contains(&phrase));
        whole.then(|| News {
            what,
            whom: Whom::Me,
            word: missed.map(|s| s.word.clone()).unwrap_or_default(),
            own_doing: false,
            old: false,
            place: None,
        })
    }

    /// Whom what stands at `at..to` happened to.
    fn befalls(
        &self,
        what: What,
        (at, to): (usize, usize),
        subjects: &[Subject],
        last: Option<&Subject>,
    ) -> Option<News> {
        let filler = |w: &String| {
            matches!(
                w.as_str(),
                "sudah" | "telah" | "baru" | "tadi" | "ternyata" | "dan" | "lalu" | "tapi" | "has"
            )
        };
        let found = subjects
            .iter()
            .rfind(|s| s.to < at)
            .or_else(|| subjects.iter().find(|s| s.from >= to && s.from < to + 3))
            .cloned();
        let mut s = match found {
            // "Anakmu tidak bisa berenang, dia tenggelam!"
            Some(s) if s.back => subjects
                .iter()
                .rfind(|o| o.to < s.from && !o.back && !o.place && !o.word.is_empty())
                .filter(|o| !matches!(o.whom, None | Some(Whom::Me)))
                .or(last)
                .cloned()
                .unwrap_or(s),
            Some(s) => s,
            None if what == What::Despair => Subject {
                from: at,
                to,
                whom: Some(Whom::Me),
                word: String::new(),
                back: false,
                place: false,
            },
            // "He was at the river. Drowned."
            None if self.words[..at].iter().all(filler) && last.is_some() => last.cloned()?,
            // "Fire! Fire!"
            None if what == What::Ruin && matches!(self.word(at), "kebakaran" | "there's") => {
                Subject {
                    from: at,
                    to,
                    whom: Some(Whom::Somebody),
                    word: String::new(),
                    back: false,
                    place: true,
                }
            }
            None => return None,
        };
        let whom = s.whom.take()?;
        let ahead = self.ahead(at);
        let what = match (&whom, what) {
            (Whom::Me, What::Despair) => What::Despair,
            // Somebody else who wants to die is in danger.
            (Whom::Mine(_) | Whom::Yours(_) | Whom::Named(_), What::Despair) => What::Danger,
            (_, What::Despair) => return None,
            // The house and the village are not ill, and people do not fall in.
            (_, What::Ruin) if !s.place => return None,
            (_, w) if s.place && w != What::Ruin => return None,
            // Whoever is about to die is alive.
            (Whom::Me | Whom::Mine(_), What::Died) if ahead => What::Danger,
            (Whom::Me, What::Died) => return None,
            // "Your son will die" is a threat or a prophecy, and no news.
            _ if ahead => return None,
            // Somebody is always ill somewhere.
            (Whom::Somebody, What::Hurt | What::Ill) => return None,
            (_, w) => w,
        };
        Some(News {
            what,
            whom,
            word: s.word,
            own_doing: false,
            old: self.long_ago(),
            place: self.place(to),
        })
    }
}

/// The terrible news in a line, if there is any: the gravest of it.
pub fn heard(text: &str, names: Names) -> Option<News> {
    let mut last = None;
    let all = sentences(text);
    let (at, mut news) = all
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Some((i, s.tells(names, &mut last)?)))
        .min_by_key(|(_, n)| n.what)?;
    // "Anakmu tenggelam! Di sungai!" and "Anakmu di sungai. Dia tenggelam!"
    let near = all[at + 1..].iter().chain(all[..at].iter().rev());
    let under = || {
        let goes = |s: &Sentence| UNDER.iter().any(|w| s.find(w).is_some());
        goes(&all[at]).then_some(Place::River)
    };
    news.place = news
        .place
        .or_else(|| near.into_iter().find_map(|s| s.place(0)))
        .filter(|_| !news.what.within())
        .or_else(under);
    Some(news)
}

/// The place a line names, if any: what somebody answers to "where?".
fn named(text: &str) -> Option<Place> {
    sentences(text).iter().rev().find_map(|s| s.place(0))
}

// Holding it against what they know.

/// How dear somebody is to them.
fn dear(p: &Person, other: &CharacterId) -> f32 {
    p.bonds.get(other).map_or(0.0, |b| {
        let love = match b.romance {
            Romance::Married => 1.0,
            Romance::Courting | Romance::Betrothed => 0.8,
            _ => 0.0,
        };
        b.closeness().max(love)
    })
}

/// Whoever belongs to `p` by this tie, the dead as well; never `but`.
fn theirs<'a>(society: &'a Society, p: &Person, tie: Tie, but: &CharacterId) -> Vec<&'a Person> {
    let sex = |q: &Person, s: Sex| q.sex == s;
    let fits = |b: &Bond, q: &Person| match tie {
        Tie::Child => b.kin == Some(Kin::Child),
        Tie::Mother => b.kin == Some(Kin::Parent) && sex(q, Sex::Female),
        Tie::Father => b.kin == Some(Kin::Parent) && sex(q, Sex::Male),
        Tie::Parents => b.kin == Some(Kin::Parent),
        Tie::Spouse => b.kin == Some(Kin::Spouse) || b.romance == Romance::Married,
        Tie::Sweetheart => {
            b.kin == Some(Kin::Spouse)
                || matches!(
                    b.romance,
                    Romance::Courting | Romance::Betrothed | Romance::Married
                )
        }
        Tie::Sibling => b.kin == Some(Kin::Sibling),
        Tie::Grandparent => b.kin == Some(Kin::Grandparent),
        Tie::Grandchild => b.kin == Some(Kin::Grandchild),
        Tie::Family => b.kin.is_some(),
        Tie::Friend => b.kin.is_none() && b.closeness() > DEAR,
        Tie::Beast | Tie::Home => false,
    };
    p.bonds
        .iter()
        .filter(|(id, _)| *id != but)
        .filter_map(|(id, b)| society.get(id).filter(|q| fits(b, q)))
        .collect()
}

/// About how many days lie between two dates.
fn days(from: GameDate, to: GameDate) -> i64 {
    let of = |d: GameDate| {
        let (year, month) = (d.year as f64, f64::from(d.month) - 1.0);
        year * 365.25 + month * 30.44 + f64::from(d.day)
    };
    (of(to) - of(from)).round().max(0.0) as i64
}

/// What a line brings, or what follows in it on what was spoken of before.
pub(super) fn takes(
    society: &Society,
    npc: &Person,
    player: &Person,
    a: &Analysis,
    before: Option<&Tidings>,
) -> Option<Tidings> {
    let follows = || after(npc, before?, a);
    match &a.news {
        // "I cried all night" is still about the one who died.
        Some(n) if n.what.within() && before.is_some_and(|b| b.take == Take::Caring) => {
            follows().or_else(|| Some(taken(society, npc, player, n, before)))
        }
        Some(n) => Some(taken(society, npc, player, n, before)),
        None => follows(),
    }
}

/// How they take what they were just told. `before` is what was spoken of in
/// the line before.
fn taken(
    society: &Society,
    npc: &Person,
    player: &Person,
    news: &News,
    before: Option<&Tidings>,
) -> Tidings {
    let rules = &society.rules.news;
    // "Dia sudah meninggal!": whoever was spoken of before.
    let back = PRONOUNS.contains(&news.word.as_str()) && news.whom == Whom::Somebody;
    let told_of = before.filter(|b| back && b.news.whom != Whom::Me);
    let news = &told_of.map_or_else(
        || news.clone(),
        |b| News {
            whom: b.news.whom.clone(),
            word: b.news.word.clone(),
            ..news.clone()
        },
    );
    let stranger = Bond::default();
    let bond = npc.bonds.get(&player.id).unwrap_or(&stranger);
    let told = |take: Take, people: &[&Person], near: f32, days: Option<i64>| Tidings {
        news: news.clone(),
        take,
        people: people.iter().map(|q| q.id.clone()).collect(),
        near: near.clamp(0.0, 1.0),
        days,
        again: 0,
    };
    let lies = npc.memory.player.count(Deed::Lie).min(3) as f32;
    let believed = if bond.trust() - rules.lied * lies >= rules.believe {
        Take::Struck
    } else {
        Take::Unbelieved
    };
    let people: Vec<&Person> = match &news.whom {
        Whom::Me | Whom::Somebody => Vec::new(),
        Whom::Yours(tie) => theirs(society, npc, *tie, &player.id),
        // What is the player's may be the listener's as well.
        Whom::Mine(tie) => theirs(society, player, *tie, &npc.id)
            .into_iter()
            .filter(|q| dear(npc, &q.id) >= DEAR)
            .collect(),
        // Of two who share a name they think of the one they know.
        Whom::Named(id) => {
            let name = society.name_of(id);
            let same = society.people.iter().filter(|q| q.name == name);
            same.filter(|q| q.id != npc.id && q.id != player.id)
                .max_by(|a, b| {
                    let known = |q: &Person| (dear(npc, &q.id), q.alive());
                    let ((a, x), (b, y)) = (known(a), known(b));
                    a.total_cmp(&b).then(x.cmp(&y))
                })
                .into_iter()
                .collect()
        }
    };
    let home = matches!(news.whom, Whom::Yours(Tie::Home))
        || news.whom == Whom::Mine(Tie::Home) && npc.household == player.household;
    if home {
        return told(believed, &[], 0.75, None);
    }
    if people.is_empty() {
        return match news.whom {
            Whom::Me | Whom::Mine(_) => {
                let sore = bond.resentment > 0.5
                    || bond.regard() < -0.25 && npc.traits.agreeableness < 0.65;
                let cold = sore && news.what != What::Despair;
                let take = if cold { Take::Unmoved } else { Take::Caring };
                told(take, &[], touch::nearness(bond), None)
            }
            // Everybody had a mother.
            Whom::Yours(Tie::Mother | Tie::Father | Tie::Parents | Tie::Grandparent) => {
                told(Take::Mourning, &[], 0.5, None)
            }
            Whom::Yours(_) => told(Take::Nobody, &[], 0.0, None),
            Whom::Named(_) | Whom::Somebody => told(Take::Alarmed, &[], 0.3, None),
        };
    }
    let near = |list: &[&Person]| list.iter().map(|q| dear(npc, &q.id)).fold(0.0, f32::max);
    let (alive, dead): (Vec<&Person>, Vec<&Person>) = people.into_iter().partition(|q| q.alive());
    let lost = dead
        .iter()
        .filter_map(|q| Some((days(q.death?, society.date), *q)))
        .min_by_key(|(d, _)| *d);
    if let Some((since, q)) = lost
        && (alive.is_empty() || news.what == What::Died && since <= FRESH)
    {
        return told(Take::Mourning, &[q], near(&[q]), Some(since));
    }
    let near = near(&alive);
    // What began before today they have seen for themselves.
    let seen = |q: &Person| {
        q.body.need_of_care() > 0.15
            && (q.body.wounds.iter().any(|w| w.day < society.day)
                || q.body.illness.as_ref().is_some_and(|i| i.day < society.day))
    };
    let known = matches!(news.what, What::Ill | What::Hurt) && near >= DEAR;
    if let Some(q) = alive.iter().find(|q| known && seen(q)) {
        return told(Take::Aware, &[q], near, None);
    }
    if near >= DEAR {
        return told(believed, &alive, near, None);
    }
    let enemy = alive
        .iter()
        .all(|q| npc.bonds.get(&q.id).is_some_and(|b| b.regard() < -0.3));
    let take = if enemy { Take::Unmoved } else { Take::Alarmed };
    told(take, &alive, near.max(0.2), None)
}

/// Whether a line owns up to having made something up: "aku cuma bercanda",
/// but not "aku tidak bohong" nor "kau bohong".
fn takes_back(text: &str) -> bool {
    let other = |w: &str| {
        NEGATION.contains(&w) || owner(w) == Some(Owner::You) || matches!(w, "jangan" | "you")
    };
    sentences(text).iter().filter(|s| !s.asks).any(|s| {
        (0..s.words.len())
            .filter(|&i| JOKES.contains(&s.word(i)))
            .any(|i| {
                let before = (i.saturating_sub(2)..i).rev();
                !before
                    .take_while(|&k| !s.stops[k])
                    .any(|k| other(s.word(k)))
            })
    })
}

/// Whether a line is still about the same trouble, as far as one can tell:
/// it asks, tells, thanks or answers, and does nothing else. Where there is
/// something to be done about it, `urgent`, it may ask for that.
fn stays(a: &Analysis, urgent: bool) -> bool {
    let to_them = a.tokens.iter().any(|t| yours(t));
    let about_it = |act: Act| match act {
        // "Aku rindu dia" is no advance on the listener.
        Act::Flirt | Act::Confess => !to_them,
        Act::SmallTalk
        | Act::Thank
        | Act::Confide
        | Act::Ask
        | Act::Tell
        | Act::Complain
        | Act::Warn
        | Act::Entreat
        | Act::Comfort
        | Act::Accept
        | Act::Refuse
        | Act::Deflect
        | Act::Claim
        | Act::Admit => true,
        Act::Command | Act::Request | Act::Invite | Act::Persuade => urgent,
        _ => false,
    };
    a.wound == 0.0 && a.acts.iter().all(|(act, _)| about_it(*act))
}

/// What follows on terrible news: whoever was struck cannot stay, whoever
/// took it back has fooled them, and as long as the player speaks of it they
/// speak of nothing else. Held without a word they stay as they are.
fn after(npc: &Person, before: &Tidings, a: &Analysis) -> Option<Tidings> {
    if a.touch.is_some() || before.leaves() {
        return None;
    }
    let what = before.news.what;
    let deaf = matches!(before.take, Take::Mourning | Take::Nobody | Take::Unmoved);
    let take = if !deaf && before.take != Take::Fooled && !what.within() && takes_back(&a.text) {
        Take::Fooled
    } else if before.take == Take::Struck && before.calls() {
        Take::Going
    } else if before.again >= STAYS || !stays(a, before.urgent()) {
        return None;
    } else {
        match before.take {
            // Whoever insists is believed, once.
            Take::Unbelieved if npc.memory.player.count(Deed::Lie) == 0 && before.calls() => {
                Take::Persuaded
            }
            Take::Nobody if !matches!(what, What::Ill | What::Ruin) => Take::Alarmed,
            // Ill: they will look in on them.
            Take::Struck => Take::Aware,
            Take::Unmoved => return None,
            t => t,
        }
    };
    let mut news = before.news.clone();
    news.place = named(&a.text).or(news.place);
    Some(Tidings {
        news,
        take,
        again: before.again + 1,
        ..before.clone()
    })
}

fn hot(npc: &Person) -> bool {
    npc.has(Disposition::HotTempered) || npc.traits.agreeableness < 0.35
}

pub(super) fn stance(npc: &Person, t: &Tidings) -> Stance {
    match t.take {
        Take::Struck if t.news.own_doing => {
            if npc.traits.emotionality > 0.6 && !hot(npc) {
                Stance::Afraid
            } else {
                Stance::Angry
            }
        }
        Take::Struck | Take::Going | Take::Persuaded => Stance::Shaken,
        Take::Mourning if t.near >= DEAR => Stance::Grieving,
        Take::Mourning | Take::Caring | Take::Alarmed => Stance::Caring,
        Take::Aware => Stance::Moved,
        Take::Unbelieved if hot(npc) || npc.memory.player.count(Deed::Lie) > 0 => Stance::Angry,
        Take::Unbelieved => Stance::Doubtful,
        Take::Nobody => Stance::Confused,
        Take::Unmoved => Stance::Cold,
        Take::Fooled if t.near < DEAR => Stance::Offended,
        Take::Fooled if hot(npc) => Stance::Angry,
        Take::Fooled => Stance::Hurt,
    }
}

/// What it does to the bond with whoever brought it: affection, trust,
/// resentment, fear. Nobody is blamed for news that is true.
pub(super) fn weigh(rules: &NewsRules, t: &Tidings) -> [f32; 4] {
    let k = t.near;
    match t.take {
        // To stay with somebody brings two people closer, a little.
        Take::Caring if t.again > 0 => [0.3 * rules.shared, 0.05, 0.0, 0.0],
        _ if t.again > 0 && t.take != Take::Fooled => [0.0; 4],
        Take::Fooled if t.again > 1 => [0.0; 4],
        Take::Struck if t.news.own_doing => [-0.35 * k, -1.5 * k, 0.45 * k, 0.35 * k],
        Take::Caring => [rules.shared * (0.5 + 0.5 * k), 0.3, 0.0, 0.0],
        Take::Aware => [0.5 * rules.shared, 0.1, 0.0, 0.0],
        Take::Unbelieved => [-0.02, -0.2, 0.02, 0.0],
        Take::Fooled => {
            let k = k.max(0.25);
            [-rules.lie_affection * k, -k, rules.lie_resentment * k, 0.0]
        }
        _ => [0.0; 4],
    }
}

/// What it does to them, and what they keep of it until they know.
pub(super) fn felt(society: &mut Society, i: usize, by: &CharacterId, words: &str, t: &Tidings) {
    let rules = society.rules.news.clone();
    let p = &mut society.people[i];
    let k = t.near;
    // They may have asked where, and were told.
    for x in p.memory.tidings.iter_mut() {
        if x.by == *by && x.what == t.news.what && x.people == t.people {
            x.place = t.news.place.or(x.place);
        }
    }
    match t.take {
        Take::Persuaded => {
            p.affect.feel(Emotion::Fear, 0.5 * rules.fear * k);
            for x in p.memory.tidings.iter_mut().filter(|x| x.by == *by) {
                x.believed = true;
            }
        }
        _ if t.again > 0 && t.take != Take::Fooled => {}
        Take::Caring if t.news.what.within() => {
            p.affect.feel(Emotion::Sadness, 0.03 + 0.1 * k);
        }
        Take::Struck => {
            p.affect.feel(Emotion::Fear, rules.fear * k);
            if t.news.what == What::Died {
                p.affect.feel(Emotion::Grief, rules.grief * k);
            } else {
                p.affect.feel(Emotion::Sadness, 0.3 * k);
            }
        }
        Take::Unbelieved => p.affect.feel(Emotion::Fear, 0.15 * k),
        Take::Mourning => p.affect.feel(Emotion::Grief, 0.25 * k),
        Take::Caring if t.news.what == What::Despair => {
            p.affect.feel(Emotion::Fear, 0.1 + 0.3 * k);
        }
        Take::Caring => p.affect.feel(Emotion::Sadness, 0.05 + 0.2 * k),
        Take::Alarmed => p.affect.feel(Emotion::Fear, 0.12),
        Take::Fooled => {
            p.affect.calm(Emotion::Fear, rules.relief);
            p.affect.calm(Emotion::Grief, rules.relief);
            p.affect.feel(Emotion::Anger, 0.5 * k);
            p.memory.tidings.retain(|x| x.by != *by);
        }
        Take::Going | Take::Aware | Take::Nobody | Take::Unmoved => {}
    }
    let proves = !t.people.is_empty() || t.news.what == What::Ruin || t.helps();
    let told = matches!(t.take, Take::Struck | Take::Unbelieved | Take::Alarmed);
    if (t.again == 0 && told || t.helps()) && proves {
        // Told twice it is still one thing to look into.
        p.memory
            .tidings
            .retain(|x| x.by != *by || x.people != t.people || x.what != t.news.what);
        p.memory.tidings.push(Tiding {
            by: by.clone(),
            words: words.to_owned(),
            what: t.news.what,
            people: t.people.clone(),
            near: k,
            believed: t.take != Take::Unbelieved,
            place: t.news.place,
        });
    }
}

impl Society {
    /// Whether they have found out that `by` lied to them about the ones they
    /// love, and have not asked about it yet.
    pub fn deceived(&self, who: &CharacterId, by: &CharacterId) -> bool {
        let lie = |h: &Hearsay| {
            h.from == *who
                && h.by == *by
                && !h.asked
                && self.day - h.day <= self.rules.among.ask_days
        };
        self.get(who)
            .is_some_and(|p| p.alive() && p.memory.hearsay.iter().any(lie))
    }

    /// Whether what they were told is so.
    fn holds(&self, t: &Tiding) -> bool {
        let danger = self.nature.severity(&self.rules.nature).acute();
        if t.people.is_empty() {
            return danger >= self.rules.nature.shelter_danger;
        }
        t.people.iter().filter_map(|id| self.get(id)).any(|p| {
            !p.alive() || t.what != What::Died && (p.body.need_of_care() > 0.1 || danger > 0.5)
        })
    }

    /// They have had the time to see for themselves whether the terrible
    /// news they were told is true. Returns whether it was, or nothing when
    /// they were told none.
    pub fn look_into(&mut self, who: &CharacterId) -> Option<bool> {
        let i = self.idx(who).filter(|&i| self.people[i].alive())?;
        let told = std::mem::take(&mut self.people[i].memory.tidings);
        let mut proved = None;
        for t in told {
            let so = self.holds(&t);
            proved = Some(so);
            if so {
                self.proved(i, &t);
            } else {
                self.found_out(i, &t);
            }
        }
        proved
    }

    fn proved(&mut self, i: usize, t: &Tiding) {
        let weight = self.rules.news.proved * (0.5 + 0.5 * t.near);
        let (day, name) = (self.day, self.name_of(&t.by));
        let p = &mut self.people[i];
        p.bond(&t.by).reliable(weight);
        let (en, id) = if t.believed {
            (
                format!("{name} was the one who came and told me."),
                format!("{name} yang datang memberitahuku."),
            )
        } else {
            (
                format!("{name} told me the truth, and I would not believe it."),
                format!("{name} berkata benar, dan aku tidak mau percaya."),
            )
        };
        p.think(day, en, id);
    }

    /// Nothing had happened. That is a lie about somebody they love, and they
    /// will want to hear why.
    fn found_out(&mut self, i: usize, t: &Tiding) {
        let rules = self.rules.clone();
        let (day, name) = (self.day, self.name_of(&t.by));
        let id = self.people[i].id.clone();
        self.deed(&t.by, Deed::Lie, Some(&id), Witnesses::Nobody, &t.words);
        let k = t.near * if t.believed { 1.0 } else { 0.4 };
        let p = &mut self.people[i];
        p.affect.calm(Emotion::Fear, rules.news.relief);
        p.affect.calm(Emotion::Grief, rules.news.relief);
        p.affect.feel(Emotion::Anger, 0.5 * k);
        let b = p.bond(&t.by);
        b.affection = (b.affection - rules.news.lie_affection * k).max(-1.0);
        b.resentment = (b.resentment + rules.news.lie_resentment * k).min(1.0);
        b.betrayed(0.4 * k, &rules);
        // The words are what they were from now on, not what they seemed.
        if let Some(said) = p.memory.said.get_mut(&t.by) {
            for s in said.iter_mut().filter(|s| same_words(&s.words, &t.words)) {
                s.felt = -0.9 * k;
                s.live = 0.9 * k;
                s.stance = Stance::Hurt;
            }
        }
        p.memory.hears_of(Hearsay {
            from: id,
            by: t.by.clone(),
            words: t.words.clone(),
            felt: -k.max(0.2),
            sweet: false,
            day,
            asked: false,
        });
        p.think(
            day,
            format!("{name} lied to me about the ones I love. Who does such a thing?"),
            format!("{name} membohongiku soal orang yang kusayangi. Tega sekali."),
        );
    }
}

// What they say.

type Pair = (&'static str, &'static str);

/// What they say as the talk stays with it. `{L}` is somebody they have lost
/// themselves, when `lost`.
fn staying(t: &Tidings, a: &Analysis, lost: bool) -> Vec<Pair> {
    let n = &t.news;
    let mut list: Vec<Pair> = Vec::new();
    let mut say = |pairs: &[Pair]| list.extend_from_slice(pairs);
    match t.take {
        Take::Caring if a.has(Act::Thank) => say(&[
            (
                "Don't thank me. Come whenever you need to.",
                "Tidak usah berterima kasih. Datanglah kapan saja.",
            ),
            (
                "You would do the same for me.",
                "Kau juga akan melakukannya untukku.",
            ),
        ]),
        Take::Caring if matches!(n.what, What::Danger | What::Lost | What::Ruin) => say(&[
            (
                "Show me the way. I'm right behind you.",
                "Tunjukkan jalannya. Aku di belakangmu.",
            ),
            (
                "Don't lose any more time. I'm coming with you.",
                "Jangan buang waktu lagi. Aku ikut denganmu.",
            ),
        ]),
        Take::Caring if matches!(n.what, What::Hurt | What::Ill) => {
            if n.whom == Whom::Me && a.question {
                say(&[
                    (
                        "Don't talk like that. You will get well.",
                        "Jangan bicara begitu. Kau akan sembuh.",
                    ),
                    (
                        "I'm no healer, {a}. But I won't leave you alone with it.",
                        "Aku bukan tabib, {a}. Tapi kau tidak akan kubiarkan sendirian.",
                    ),
                ]);
            } else if n.whom == Whom::Me {
                say(&[
                    (
                        "Don't move about so much. I'll bring you some water.",
                        "Jangan banyak bergerak dulu. Kuambilkan air.",
                    ),
                    (
                        "If it gets worse, tell me at once. Promise me.",
                        "Kalau makin parah, langsung bilang padaku. Janji?",
                    ),
                ]);
            } else {
                say(&[
                    (
                        "I'll look in on {y} later. You need to rest as well.",
                        "Nanti aku tengok {y}. Kau juga perlu istirahat.",
                    ),
                    (
                        "Ginger tea helps with most things. Shall I bring some?",
                        "Rebusan jahe biasanya membantu. Mau kubawakan?",
                    ),
                ]);
            }
        }
        Take::Caring if n.what == What::Afraid => say(&[
            (
                "As long as you are here, nobody will hurt you.",
                "Selama kau di sini, tidak ada yang akan menyakitimu.",
            ),
            (
                "Did you hear something? Or see it?",
                "Kau dengar sesuatu? Atau melihatnya?",
            ),
            (
                "Don't be alone tonight. Stay with us.",
                "Malam ini jangan sendirian. Menginaplah di sini.",
            ),
        ]),
        Take::Caring if a.question => {
            say(&[
                (
                    "One day at a time. Eat something. Sleep. The rest can wait.",
                    "Satu hari dulu. Makan. Tidur. Sisanya bisa menunggu.",
                ),
                (
                    "I don't know. But you don't have to work it out alone.",
                    "Aku tidak tahu. Tapi kau tidak harus memikirkannya sendirian.",
                ),
            ]);
            if lost {
                say(&[(
                    "I lost {L} {ago}. It never quite goes away. It only gets quieter.",
                    "Aku kehilangan {L} {ago}. Sakitnya tidak pernah benar-benar hilang. Hanya jadi lebih pelan.",
                )]);
            }
        }
        Take::Caring => {
            say(&[
                (
                    "Take your time. I'm listening.",
                    "Pelan-pelan saja. Aku dengar.",
                ),
                (
                    "Cry if you need to. I'm not going anywhere.",
                    "Menangislah kalau perlu. Aku tidak ke mana-mana.",
                ),
                (
                    "You don't have to be strong in front of me.",
                    "Di depanku kau tidak perlu kuat.",
                ),
                (
                    "Have you eaten? I'll bring you something tonight.",
                    "Kau sudah makan? Nanti malam kubawakan sesuatu.",
                ),
            ]);
            if n.what == What::Died && !matches!(n.whom, Whom::Mine(Tie::Beast | Tie::Home)) {
                say(&[(
                    "Tell me about {y}. What were they like?",
                    "Ceritakan tentang {y}. Seperti apa orangnya?",
                )]);
            }
            if lost && n.what == What::Died {
                say(&[(
                    "When {L} died I was like that too, for days on end. One breath at a time, {a}.",
                    "Waktu {L} tiada, aku juga begitu. Berhari-hari. Pelan-pelan saja, {a}.",
                )]);
            }
        }
        Take::Alarmed if matches!(n.what, What::Danger | What::Lost | What::Ruin) => say(&[
            (
                "Whoever it is, we have to help. Show me the way!",
                "Siapa pun itu, kita harus menolongnya. Tunjukkan jalannya!",
            ),
            ("Come on, I'm right behind you!", "Ayo, aku di belakangmu!"),
        ]),
        Take::Alarmed => say(&[
            (
                "Somebody should be with the family now.",
                "Harus ada yang menemani keluarganya sekarang.",
            ),
            (
                "I'll go there later. Thank you for telling me.",
                "Nanti aku ke sana. Terima kasih sudah memberi tahu.",
            ),
        ]),
        Take::Aware if n.what == What::Ill && t.again == 1 => say(&[(
            "I'll go and see {N} today. Thank you, {a}.",
            "Aku akan menengok {N} hari ini. Terima kasih, {a}.",
        )]),
        Take::Aware => say(&[
            ("Pray that {N} gets well soon.", "Doakan {N} lekas sembuh."),
            (
                "Once the fever breaks I'll be able to sleep again.",
                "Kalau panasnya sudah turun, baru aku bisa tidur.",
            ),
        ]),
        Take::Mourning if t.days.is_some() && t.near >= DEAR => say(&[
            (
                "Sometimes I still call {N} without thinking.",
                "Kadang aku masih memanggil {N} tanpa sadar.",
            ),
            (
                "Enough, {a}. Please. Not today.",
                "Cukup, {a}. Kumohon. Jangan hari ini.",
            ),
        ]),
        Take::Mourning => say(&[(
            "It is all a long time ago, {a}.",
            "Semua itu sudah lama sekali, {a}.",
        )]),
        Take::Nobody => say(&[(
            "I don't know whom you mean, {a}.",
            "Aku tidak tahu siapa yang kau maksud, {a}.",
        )]),
        Take::Unbelieved => say(&[
            (
                "Enough. I don't want to hear any more of it.",
                "Cukup. Aku tidak mau dengar lagi.",
            ),
            (
                "I told you: I won't run a second time.",
                "Sudah kubilang, aku tidak akan berlari dua kali.",
            ),
        ]),
        Take::Persuaded => say(&[
            (
                "If this is a lie, {a}, I will never forgive you.",
                "Kalau ini bohong, {a}, aku tidak akan pernah memaafkanmu.",
            ),
            (
                "Swear it. ...No, never mind, I'm going!",
                "Kau berani sumpah? ...Sudahlah, aku ke sana!",
            ),
        ]),
        Take::Fooled if t.again > 1 => say(&[
            (
                "It isn't funny, {a}. Not at all.",
                "Itu tidak lucu, {a}. Sama sekali tidak.",
            ),
            (
                "Don't talk to me for a while. My heart is still pounding.",
                "Jangan bicara padaku dulu. Jantungku masih berdebar.",
            ),
        ]),
        Take::Struck | Take::Going | Take::Unmoved | Take::Fooled => {}
    }
    list
}

/// What they say when the player is afraid.
const CALMING: &[Pair] = &[
    (
        "Afraid of what? Come, sit close to me.",
        "Takut apa? Sini, duduk di dekatku.",
    ),
    ("You're shaking. What is it?", "Kau gemetar. Ada apa?"),
];

/// What they say when the player is low. `{y}` is whoever the player misses.
fn low(misses: bool, gruff: bool) -> &'static [Pair] {
    match (misses, gruff) {
        (true, false) => &[
            (
                "You miss {y}, don't you. Tell me about them.",
                "Kau rindu {y}, ya. Ceritakan padaku.",
            ),
            (
                "That kind of longing sits heavy in the chest. Sit with me a while.",
                "Rindu seperti itu berat di dada. Duduklah sebentar denganku.",
            ),
        ],
        (true, true) => &[(
            "Hm. Then tell me about {y}. It helps.",
            "Hm. Kalau begitu ceritakan tentang {y}. Biasanya membantu.",
        )],
        (false, false) => &[
            (
                "What is it? Sit down. Tell me.",
                "Kenapa? Duduklah. Ceritakan padaku.",
            ),
            ("Come here. What happened?", "Sini. Ada apa?"),
            (
                "I could see it in your face, {a}. What's wrong?",
                "Sudah kelihatan dari wajahmu, {a}. Ada apa?",
            ),
        ],
        (false, true) => &[
            (
                "Hm. We all have such days. Sit down for now.",
                "Hm. Semua orang punya hari seperti itu. Duduk saja dulu.",
            ),
            ("What's the matter, then?", "Memangnya ada apa?"),
        ],
    }
}

/// What they say to it. `{O}` is whoever it is about as theirs, `{Y}` as the
/// player's, `{N}` by name, `{W}` the word alone, `{a}` the player.
fn lines(t: &Tidings, spited: bool, lied: bool) -> &'static [Pair] {
    let n = &t.news;
    let known = t.days.is_some();
    match (t.take, n.what) {
        (Take::Struck, _) if n.own_doing => &[
            (
                "You... what? What have you done?!",
                "Kau... apa? Apa yang kau lakukan?!",
            ),
            (
                "You're lying. Tell me you're lying!",
                "Kau bohong. Bilang kalau kau bohong!",
            ),
        ],
        (Take::Struck, What::Died) => &[
            (
                "{O}...? No. No, that can't be.",
                "{O}...? Tidak. Tidak, tidak mungkin.",
            ),
            (
                "Don't... don't say that. Only this morning all was well.",
                "Jangan... jangan bilang begitu. Tadi pagi semuanya masih baik-baik saja.",
            ),
            (
                "What are you saying? Where? Take me there. Please.",
                "Kau bilang apa? Di mana? Antar aku ke sana. Tolong.",
            ),
        ],
        (Take::Struck, What::Danger | What::Despair | What::Afraid | What::Low) => &[
            (
                "{O}?! Where? Show me, quick!",
                "{O}?! Di mana? Tunjukkan padaku, cepat!",
            ),
            (
                "No, no, no... Where is {N} now?",
                "Tidak, tidak, tidak... Di mana {N} sekarang?",
            ),
            (
                "{O}...! Is anybody there? Is anybody helping?",
                "{O}...! Ada orang di sana? Ada yang menolong?",
            ),
        ],
        (Take::Struck, What::Lost) => &[
            (
                "Gone? Since when? Who saw {N} last?",
                "Hilang? Sejak kapan? Siapa yang terakhir melihat {N}?",
            ),
            (
                "That can't be... Where have you looked?",
                "Tidak mungkin... Kalian sudah cari di mana saja?",
            ),
        ],
        (Take::Struck, What::Hurt) => &[
            (
                "Hurt? How badly? Where is {N}?",
                "Terluka? Separah apa? Di mana {N}?",
            ),
            (
                "{O}...! What happened? Who did this?",
                "{O}...! Apa yang terjadi? Siapa yang melakukannya?",
            ),
        ],
        (Take::Struck, What::Ill) => &[
            (
                "Ill? Nobody told me... I must look in on {N}.",
                "Sakit? Tidak ada yang bilang padaku... Aku harus menengok {N}.",
            ),
            (
                "Since when? Is there a fever?",
                "Sejak kapan? Badannya panas?",
            ),
        ],
        (Take::Struck, What::Ruin) => &[
            (
                "{O}...? Is everybody out? Is anyone still inside?",
                "{O}...? Semua sudah keluar? Masih ada orang di dalam?",
            ),
            (
                "No... everything we have is in there!",
                "Tidak... semua yang kami punya ada di sana!",
            ),
        ],
        (Take::Going, What::Ruin) => &[
            (
                "I have to go. Bring the others!",
                "Aku harus ke sana. Panggil yang lain!",
            ),
            (
                "Water. We need water... I'm going!",
                "Air. Kita butuh air... Aku ke sana!",
            ),
        ],
        (Take::Going | Take::Persuaded, _) => &[
            ("I have to go. Now.", "Aku harus ke sana. Sekarang juga."),
            (
                "Let me through. I must get to {N}.",
                "Minggir. Aku harus menemui {N}.",
            ),
            (
                "Call the others. I'm going ahead!",
                "Panggil yang lain. Aku ke sana duluan!",
            ),
        ],
        (Take::Mourning, _) if t.near < DEAR => &[(
            "Yes, I heard. That poor family.",
            "Ya, aku sudah dengar. Kasihan keluarganya.",
        )],
        (Take::Mourning, _) if t.days.is_some_and(|d| d <= 1) => &[
            (
                "I know... I still can't take it in.",
                "Aku tahu... Aku masih belum bisa percaya.",
            ),
            (
                "I know, {a}. Let me be for a while. Please.",
                "Aku tahu, {a}. Biarkan aku sendiri dulu. Kumohon.",
            ),
        ],
        (Take::Mourning, _) if known => &[
            (
                "I know... That was {when}. I still listen for the voice.",
                "Aku tahu... Itu {when}. Aku masih saja menunggu suaranya.",
            ),
            (
                "Don't speak of {N} now, {a}. Please.",
                "Jangan sebut {N} sekarang, {a}. Kumohon.",
            ),
        ],
        (Take::Mourning, _) => &[(
            "{O} has been gone a long time, {a}. You must mean somebody else.",
            "{O} sudah lama tiada, {a}. Mungkin maksudmu orang lain.",
        )],
        (Take::Aware, _) => &[
            (
                "I know. I've been looking after {N}. Thank you for telling me.",
                "Aku tahu. Aku yang merawat {N}. Terima kasih sudah memberi tahu.",
            ),
            (
                "Yes... {N} is no better yet. I hardly sleep.",
                "Ya... {N} belum juga membaik. Aku hampir tidak tidur.",
            ),
        ],
        (Take::Unbelieved, _) if lied => &[
            (
                "You have lied to me about such things before. I won't run a second time.",
                "Kau pernah membohongiku soal seperti ini. Aku tidak akan berlari dua kali.",
            ),
            (
                "Again? You think I still believe you?",
                "Lagi? Kau kira aku masih percaya padamu?",
            ),
        ],
        (Take::Unbelieved, _) => &[
            (
                "Don't joke about such things.",
                "Jangan main-main dengan hal seperti itu.",
            ),
            (
                "I don't believe you. What are you after?",
                "Aku tidak percaya. Apa maumu sebenarnya?",
            ),
        ],
        (Take::Nobody, _) => &[(
            "{W}? I have none, {a}. You must mean somebody else.",
            "{W}? Aku tidak punya {w}, {a}. Mungkin maksudmu orang lain.",
        )],
        (Take::Unmoved, _) => &[
            ("I see.", "Begitu."),
            (
                "And what do you want me to say?",
                "Lalu kau ingin aku bilang apa?",
            ),
        ],
        (Take::Fooled, _) if t.near < DEAR => &[(
            "You joke about a thing like that?",
            "Hal seperti itu kau jadikan bercanda?",
        )],
        (Take::Fooled, _) => &[
            (
                "A joke...? Do you know what you just did to me?",
                "Bercanda...? Kau tahu apa yang baru saja kau lakukan padaku?",
            ),
            (
                "Never do that again. My heart stopped.",
                "Jangan pernah lakukan itu lagi. Jantungku hampir berhenti.",
            ),
        ],
        (Take::Alarmed, What::Died) => &[
            (
                "{N}...? Oh, no. How could that happen?",
                "{N}...? Ya ampun. Bagaimana bisa?",
            ),
            (
                "Oh, no... Does the family know?",
                "Ya ampun... Keluarganya sudah tahu?",
            ),
        ],
        (Take::Alarmed, What::Danger | What::Despair) => &[
            (
                "Where?! Come, we have to help!",
                "Di mana?! Ayo, kita harus menolongnya!",
            ),
            (
                "Call the others! I'll bring a rope!",
                "Panggil yang lain! Aku bawa tali!",
            ),
        ],
        (Take::Alarmed, What::Lost) => &[(
            "Since when? We should look before it gets dark.",
            "Sejak kapan? Kita harus mencarinya sebelum gelap.",
        )],
        (Take::Alarmed, What::Ruin) => &[
            (
                "Where?! Is anybody hurt? Come, quickly!",
                "Di mana?! Ada yang terluka? Ayo, cepat!",
            ),
            (
                "Call everybody! Bring water!",
                "Panggil semua orang! Ambil air!",
            ),
        ],
        (Take::Alarmed, _) => &[(
            "Poor {N}. Is anybody looking after them?",
            "Kasihan {N}. Sudah ada yang merawatnya?",
        )],
        (Take::Caring, What::Despair) if spited => &[
            (
                "I'm angry with you. I still don't want you dead. Sit down.",
                "Aku marah padamu. Tapi aku tidak mau kau mati. Duduklah.",
            ),
            (
                "Whatever lies between us, I never wanted that. Tell me what happened.",
                "Apa pun yang ada di antara kita, bukan itu yang kuinginkan. Ada apa?",
            ),
        ],
        (Take::Caring, What::Despair) => &[
            (
                "No. Please don't say that. Sit here with me. I'm not going anywhere.",
                "Jangan. Tolong jangan bicara begitu. Duduklah di sini. Aku tidak akan ke mana-mana.",
            ),
            (
                "Look at me, {a}. Tell me what happened. All of it. I'm listening.",
                "Lihat aku, {a}. Ceritakan apa yang terjadi. Semuanya. Aku dengar.",
            ),
        ],
        (Take::Caring, _) if n.whom == Whom::Mine(Tie::Beast) => &[(
            "Oh, no. You had had it a long time, hadn't you?",
            "Aduh, kasihan. Sudah lama kau memeliharanya, ya?",
        )],
        (Take::Caring, What::Lost) if n.whom == Whom::Mine(Tie::Beast) => &[
            (
                "They mostly come home when they are hungry. I'll help you look later.",
                "Biasanya pulang sendiri kalau lapar. Nanti kubantu mencarinya.",
            ),
            (
                "It can't be far. I'll keep my eyes open.",
                "Pasti belum jauh. Aku ikut memasang mata.",
            ),
        ],
        (Take::Caring, What::Died) if n.old => &[
            (
                "That never quite heals, does it. You must still miss {y}.",
                "Luka seperti itu tidak pernah benar-benar sembuh, ya. Kau pasti masih merindukan {y}.",
            ),
            (
                "I'm sorry, {a}. Tell me about {y}, if you like.",
                "Aku ikut sedih, {a}. Ceritakan tentang {y}, kalau kau mau.",
            ),
        ],
        (Take::Caring, What::Died) => &[
            (
                "Oh, {a}... I'm so sorry. Sit down with me.",
                "Ya ampun, {a}... Aku turut berduka. Duduklah dulu di sini.",
            ),
            (
                "I don't know what to say. I'm here. You're not alone in this.",
                "Aku tidak tahu harus bilang apa. Aku di sini. Kau tidak sendirian.",
            ),
            (
                "{Y}...? Oh, no. Has anybody been with you?",
                "{Y}...? Ya ampun. Sudah ada yang menemanimu?",
            ),
        ],
        (Take::Caring, What::Danger) if n.whom == Whom::Me => &[(
            "Don't say that. Stay with me, I'll call somebody.",
            "Jangan bicara begitu. Bertahanlah, aku panggilkan orang.",
        )],
        (Take::Caring, What::Danger) => &[
            ("Where? Come, I'll help you!", "Di mana? Ayo, aku bantu!"),
            (
                "We need more hands. I'm coming with you!",
                "Kita butuh lebih banyak orang. Aku ikut denganmu!",
            ),
        ],
        (Take::Caring, What::Lost) if n.whom == Whom::Me => &[(
            "You've lost your way? Where do you need to go?",
            "Kau tersesat? Memangnya mau ke mana?",
        )],
        (Take::Caring, What::Lost) => &[(
            "Where did you last see {y}? I'll help you look.",
            "Di mana terakhir kau melihat {y}? Aku bantu mencarinya.",
        )],
        (Take::Caring, What::Ruin) => &[
            (
                "Is everybody safe? The rest can be built again.",
                "Semua selamat? Yang lain bisa dibangun lagi.",
            ),
            (
                "You won't sleep outside tonight. We'll find you a roof.",
                "Malam ini kau tidak akan tidur di luar. Kita cari atap untukmu.",
            ),
        ],
        (Take::Caring, What::Hurt) if n.whom == Whom::Me => &[
            (
                "Let me see. Does it hurt much?",
                "Coba kulihat. Sakit sekali?",
            ),
            (
                "You're hurt? Hold still, I'll find a cloth.",
                "Kau terluka? Diam dulu, kucarikan kain.",
            ),
        ],
        (Take::Caring, _) if n.whom == Whom::Me => &[
            (
                "You are? Sit down. Have you eaten anything today?",
                "Kau sakit? Duduklah dulu. Sudah makan hari ini?",
            ),
            (
                "You should be lying down, {a}, not walking about.",
                "Kau seharusnya berbaring, {a}, bukan berjalan ke sana kemari.",
            ),
        ],
        (Take::Caring, _) => &[
            (
                "Poor {y}... Is anybody looking after them?",
                "Kasihan {y}... Sudah ada yang merawatnya?",
            ),
            (
                "I hope it passes soon. Tell me if you need anything.",
                "Semoga lekas sembuh. Kalau butuh apa-apa, bilang padaku.",
            ),
        ],
    }
}

/// What they say to it when they were told where, `{P}`.
fn there(t: &Tidings, which: bool) -> &'static [Pair] {
    match t.take {
        Take::Struck if which => &[
            ("Which one?! {P}? Tell me!", "Yang mana?! {P}? Katakan!"),
            (
                "{P}...? No. No, no, no...",
                "{P}...? Tidak. Tidak, tidak...",
            ),
        ],
        Take::Struck => &[
            (
                "{O}?! {P}? Is anybody there?!",
                "{O}?! {P}? Ada orang di sana?!",
            ),
            (
                "{P}...? No. No, no, no...",
                "{P}...? Tidak. Tidak, tidak...",
            ),
        ],
        Take::Alarmed | Take::Caring => &[
            ("{P}? Come, quickly!", "{P}? Ayo, cepat!"),
            (
                "{P}?! Call the others, I'm on my way!",
                "{P}?! Panggil yang lain, aku ke sana!",
            ),
        ],
        _ => &[],
    }
}

/// Somebody of their own they have lost, and how many days ago.
fn lost<'a>(society: &'a Society, npc: &Person) -> Option<(&'a Person, i64)> {
    npc.bonds
        .iter()
        .filter(|(_, b)| b.kin.is_some())
        .filter_map(|(id, b)| Some((b.closeness(), society.get(id)?)))
        .filter_map(|(near, p)| Some((near, p, days(p.death?, society.date))))
        .max_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)))
        .map(|(_, p, since)| (p, since))
}

/// What they say to it without a voice.
pub(super) fn words(
    society: &Society,
    (npc, player): (&Person, &Person),
    (t, a): (&Tidings, &Analysis),
    (addr, lang): (&str, Lang),
    seed: u64,
    avoid: Option<&str>,
) -> String {
    let spited = npc
        .bonds
        .get(&player.id)
        .is_some_and(|b| b.resentment > 0.4);
    let own_loss = lost(society, npc);
    let lied = npc.memory.player.count(Deed::Lie) > 0;
    let w = t.news.word.as_str();
    let shared = matches!(t.news.whom, Whom::Mine(_))
        || t.people.iter().any(|id| player.children.contains(id));
    let name = match &t.news.whom {
        Whom::Named(id) => Some(society.name_of(id)),
        _ => t.who().map(|id| society.name_of(id)),
    };
    let own = match (&t.news.whom, lang) {
        (Whom::Named(id), _) => society.name_of(id),
        (_, Lang::En) if shared => format!("our {w}"),
        (_, Lang::Id) if shared => format!("{w} kita"),
        (_, Lang::En) => format!("my {w}"),
        (_, Lang::Id) => format!("{w}ku"),
    };
    let yours = match lang {
        _ if PRONOUNS.contains(&w) => lang.pick("them", "dia").to_owned(),
        Lang::En => format!("your {w}"),
        Lang::Id => format!("{w}mu"),
    };
    let name = name.unwrap_or_else(|| lang.pick("them", "dia").to_owned());
    let when = super::reply::ago(t.days, lang);
    let mut list: Vec<Pair> = if t.again > 0 {
        staying(t, a, own_loss.is_some())
    } else if t.news.what == What::Afraid && t.take == Take::Caring {
        CALMING.to_vec()
    } else if t.news.what == What::Low && t.take == Take::Caring {
        let gruff = npc.traits.agreeableness < 0.4;
        low(!w.is_empty(), gruff).to_vec()
    } else {
        Vec::new()
    };
    if list.is_empty() {
        list = lines(t, spited, lied).to_vec();
    }
    // They have more than one.
    let danger = matches!(
        t.news.what,
        What::Died | What::Danger | What::Lost | What::Hurt
    );
    let which = t.people.len() > 1 && danger && !t.news.own_doing;
    if t.take == Take::Struck && which {
        list.push((
            "Which one?! Where? Tell me!",
            "Yang mana?! Di mana? Katakan!",
        ));
    }
    // Who was told where does not ask for it.
    let burns = t.news.what == What::Ruin && t.take != Take::Struck;
    let place = t
        .news
        .place
        .filter(|p| (danger || burns) && *p != Place::Home);
    let struck = t.take == Take::Struck && t.again == 0 && !t.news.own_doing;
    if place.is_some() && (struck || t.helps()) {
        // On the second thought they are on their way already.
        list.retain(|(_, id)| t.again == 0 && !id.contains("Di mana"));
        list.extend_from_slice(there(t, which));
    }
    let place = place.map_or("", |p| p.at(lang));
    let start = index(seed, &[0xF6, society.day as u64], list.len());
    let (gone, since) = own_loss.map_or(("", None), |(p, d)| (p.name.as_str(), Some(d)));
    let say = |(en, id): Pair| {
        let text = lang
            .pick(en, id)
            .replace("{L}", gone)
            .replace("{ago}", &super::reply::ago(since, lang))
            .replace("{O}", &super::reply::capital(&own))
            .replace("{Y}", &super::reply::capital(&yours))
            .replace("{y}", &yours)
            .replace("{N}", &name)
            .replace("{P}", &super::reply::capital(place))
            .replace("{W}", &super::reply::capital(w))
            .replace("{w}", w)
            .replace("{when}", &when)
            .replace("{a}", addr);
        super::reply::capital(&text)
    };
    (0..list.len())
        .map(|k| say(list[(start + k) % list.len()]))
        .find(|text| Some(text.as_str()) != avoid)
        .unwrap_or_else(|| say(list[start]))
}

/// For the voice: what was said, and what it is to them.
pub(super) fn describe(society: &Society, npc: &Person, t: &Tidings) -> String {
    let n = &t.news;
    let me = &npc.name;
    let names: Vec<String> = t.people.iter().map(|id| society.name_of(id)).collect();
    let whom = match &n.whom {
        Whom::Me => "the player themself".to_owned(),
        Whom::Mine(_) => format!("the player's own {}", n.word),
        Whom::Yours(_) if names.is_empty() => format!("{me}'s {}", n.word),
        Whom::Yours(_) => format!("{me}'s {} ({})", n.word, names.join(" or ")),
        Whom::Named(id) => society.name_of(id),
        Whom::Somebody => "somebody in the village".to_owned(),
    };
    let what = match n.what {
        What::Despair => "does not want to live any more",
        What::Died if n.old => "died long ago",
        What::Died => "has died",
        What::Danger => "is in mortal danger",
        What::Ruin => "is burning or destroyed",
        What::Lost => "is missing",
        What::Hurt => "is hurt",
        What::Ill => "is ill",
        What::Afraid => "is afraid",
        What::Low if n.word.is_empty() => "is sad or lonely",
        What::Low => "misses somebody",
    };
    let doing = if n.own_doing {
        " and that it was the player who did it"
    } else {
        ""
    };
    let days = t.days;
    let place = n
        .place
        .map_or_else(String::new, |p| format!(" {}", p.at(Lang::En)));
    let take = match t.take {
        Take::Struck => format!(
            "believes it, and it is a shock. Nothing else exists for them now: a few short, broken \
             sentences, the name, {}. No politeness, no advice, no small talk",
            if place.is_empty() {
                "where, when"
            } else {
                "how, the place they were just told"
            }
        ),
        Take::Going => "cannot stay a moment longer and leaves to see for themself: one or two \
             breathless sentences"
            .to_owned(),
        Take::Persuaded => "still doubts it and goes to see all the same, with a warning to the \
             player: one or two breathless sentences"
            .to_owned(),
        Take::Caring if t.again > 0 => {
            let own = lost(society, npc).map_or_else(String::new, |(p, d)| {
                format!(
                    "; may tell of {}, whom they lost {}",
                    p.name,
                    super::reply::ago(Some(d), Lang::En)
                )
            });
            format!(
                "stays with the player's trouble: listens, answers what was just said, asks about \
                 it{own}. No lecture and no change of subject"
            )
        }
        Take::Mourning if days.is_some() => format!(
            "knows it already: that was {}, and it is an open wound",
            super::reply::ago(days, Lang::En)
        ),
        Take::Mourning => "lost them long ago, and says so quietly".to_owned(),
        Take::Aware => "knows it already and looks after them: worried, tired, and grateful that \
             the player cares"
            .to_owned(),
        Take::Unbelieved => "does not believe it, and finds it no thing to joke about".to_owned(),
        Take::Nobody => format!("has no {}, and says so, puzzled", n.word),
        Take::Caring if n.what == What::Despair => "takes it seriously and does not leave the \
             player alone with it: no reproach and no lecture; asks them to sit down and tell what \
             happened, and stays"
            .to_owned(),
        Take::Caring => "feels with the player: simple, human words and no wisdom; asks one small \
             thing or offers one small help"
            .to_owned(),
        Take::Alarmed => "wants to help at once".to_owned(),
        Take::Unmoved => {
            "bears too much of a grudge to feel much about it, and it shows".to_owned()
        }
        Take::Fooled => "now hears that it was made up: relief for the length of a breath, and \
             then anger or hurt"
            .to_owned(),
    };
    let head = match n.what {
        What::Afraid | What::Low => "THE PLAYER NEEDS SOMEBODY.",
        _ => "TERRIBLE NEWS.",
    };
    let still = if t.again > 0 {
        "They still speak of it: t"
    } else {
        "T"
    };
    format!("{head} {still}he player said that {whom} {what}{place}{doing}. {me} {take}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Option<(What, Whom)> {
        let sena = CharacterId::from("npc.sena");
        heard(line, &[("sena".to_owned(), sena)]).map(|n| (n.what, n.whom))
    }

    #[test]
    fn news_is_told_from_talk() {
        use Tie::*;
        use What::*;
        use Whom::{Me, Mine, Somebody, Yours};
        let sena = || Whom::Named(CharacterId::from("npc.sena"));
        for (line, what, whom) in [
            ("Anakmu tenggelam di sungai!", Danger, Yours(Child)),
            ("Ibumu baru saja meninggal...", Died, Yours(Mother)),
            ("Suami kamu jatuh dari pohon", Danger, Yours(Spouse)),
            ("Adik perempuanmu hilang sejak pagi.", Lost, Yours(Sibling)),
            ("Rumahmu kebakaran! Cepat!", Ruin, Yours(Home)),
            ("Orang tuamu terluka", Hurt, Yours(Parents)),
            ("Tenggelam anakmu di sungai!", Danger, Yours(Child)),
            ("Kamu tahu? Anakmu dibunuh orang.", Died, Yours(Child)),
            ("Anakmu di sungai. Dia tenggelam!", Danger, Yours(Child)),
            (
                "Anakmu tidak bisa berenang, dia tenggelam!",
                Danger,
                Yours(Child),
            ),
            ("Aku dengar Sena sakit parah", Ill, sena()),
            ("Sena sudah tiada.", Died, sena()),
            ("Ada yang tenggelam di sungai!", Danger, Somebody),
            ("Kebakaran! Kebakaran!", Ruin, Somebody),
            ("Desa kita diserang!", Ruin, Somebody),
            ("Ibuku meninggal semalam.", Died, Mine(Mother)),
            ("Ibu saya sakit keras", Ill, Mine(Mother)),
            ("Ibu, saya sakit", Ill, Me),
            ("Istriku mau meninggal", Danger, Mine(Spouse)),
            ("Kucingku mati", Died, Mine(Beast)),
            ("Aku terluka", Hurt, Me),
            ("Aku ingin mati saja", Despair, Me),
            ("rasanya mau bunuh diri", Despair, Me),
            ("Your son drowned in the river!", Died, Yours(Child)),
            ("Your little sister is missing", Lost, Yours(Sibling)),
            ("My mother passed away last night", Died, Mine(Mother)),
            ("Someone is drowning!", Danger, Somebody),
            ("Your house is on fire!", Ruin, Yours(Home)),
            ("I'm bleeding", Hurt, Me),
            ("I want to die", Despair, Me),
            ("Aku menangis semalaman", Low, Me),
            ("Aku sedih sekali hari ini", Low, Me),
            ("Hatiku hancur", Low, Me),
            ("Aku rindu ibuku", Low, Me),
            ("Aku takut", Afraid, Me),
            ("Aku takut gelap", Afraid, Me),
            ("Aku kangen dia", Low, Me),
            ("Rasanya sedih sekali", Low, Me),
            ("I miss my father so much", Low, Me),
            ("I cried all night", Low, Me),
        ] {
            assert_eq!(read(line), Some((what, whom)), "{line}");
        }
        for line in [
            "Apakah ibumu sakit?",
            "Ibumu sehat?",
            "Anakmu tidak sakit, kan",
            "Kalau anakmu sakit, panggil aku",
            "Semoga ibumu tidak meninggal",
            "Anakku hampir tenggelam",
            "Anakmu akan mati di tanganku",
            "Kubunuh anakmu!",
            "Mati kau!",
            "Mati saja kau",
            "Aku rindu kamu",
            "Aku takut padamu",
            "Aku melihatnya masuk ke hutan sendirian",
            "Aku rindu senyummu",
            "Kamu sedih?",
            "Sedih ya ceritanya",
            "Dia menangis",
            "Dia pantas mati",
            "Aku tidak sedih",
            "I miss you",
            "Aku mati rasa",
            "Lampunya mati",
            "Matahari tenggelam di balik bukit",
            "Cincin itu hilang",
            "Aku lelah sekali hari ini",
            "Selamat pagi, bagaimana kabarmu?",
            "You hurt me",
            "I'm sick of this rain",
            "Anakmu lucu sekali",
            "Aku mau mati-matian membantumu",
            "Orang sakit perlu banyak istirahat",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
    }

    #[test]
    fn the_place_is_heard_as_well() {
        use Place::*;
        let at = |line: &str| heard(line, &[]).unwrap_or_else(|| panic!("{line}")).place;
        for (line, place) in [
            ("Anakmu tenggelam di sungai!", Some(River)),
            ("Anakmu tenggelam! Di sungai!", Some(River)),
            ("Anakmu di danau. Dia tenggelam!", Some(Lake)),
            // Where else, when nobody says so.
            ("Anakmu tenggelam!", Some(River)),
            ("Your son is drowning!", Some(River)),
            ("Anakmu jatuh ke dalam sumur", Some(Well)),
            ("Tadi aku di pasar dan anakmu jatuh ke sumur!", Some(Well)),
            ("Aku baru dari pasar. Suamimu terluka di hutan", Some(Woods)),
            ("Istrimu terluka parah di dekat sungai", Some(River)),
            ("Your husband fell into the well!", Some(Well)),
            (
                "Bandit itu orang jahat, dia membunuh anakmu di pasar",
                Some(Market),
            ),
            ("Suamimu tidak di rumah, dia terluka di pasar", Some(Market)),
            ("Rumahku kebakaran!", Some(Theirs)),
            ("Rumahmu kebakaran! Cepat!", Some(Home)),
            ("Anakmu terluka di rumah saya", Some(Theirs)),
            ("Kebakaran di pasar!", Some(Market)),
            ("Anakmu terluka sekali", None),
            ("Anakmu hilang, sudah kali ini kucari", None),
            ("Your mother is hurt as well", None),
            ("Adikmu hilang sejak pagi", None),
            ("Aku sedih sekali hari ini di sungai", None),
        ] {
            assert_eq!(at(line), place, "{line}");
        }
        for (line, place) in [
            ("Di sungai!", Some(River)),
            ("Sungai! Cepat!", Some(River)),
            ("Bukan di sungai, di sumur!", Some(Well)),
            ("Di rumah", Some(Home)),
            ("Cepat!", None),
            ("Aku tidak tahu", None),
            ("Sekali lagi, cepat", None),
        ] {
            assert_eq!(named(line), place, "{line}");
        }
    }

    #[test]
    fn whoever_did_it_is_heard_too() {
        let own = |line: &str| heard(line, &[]).map(|n| (n.what, n.whom, n.own_doing));
        let child = Whom::Yours(Tie::Child);
        assert_eq!(
            own("Aku membunuh anakmu"),
            Some((What::Died, child.clone(), true))
        );
        assert_eq!(
            own("Sudah kubunuh anakmu"),
            Some((What::Died, child.clone(), true))
        );
        assert_eq!(
            own("I killed your daughter"),
            Some((What::Died, child.clone(), true))
        );
        assert_eq!(
            own("Bandit itu orang jahat, dia membunuh anakmu"),
            Some((What::Died, child, false))
        );
        assert_eq!(own("Aku akan membunuh anakmu"), None);
        for (line, back) in [
            ("Haha, aku cuma bercanda kok", true),
            ("Nggak, bercanda", true),
            ("Maaf, aku bohong", true),
            ("I was only joking", true),
            ("Aku tidak bohong!", false),
            ("Ini bukan bercanda", false),
            ("Kau bohong", false),
            ("Bercanda?", false),
            ("Jangan bercanda", false),
            ("Cepat, dia di sungai!", false),
        ] {
            assert_eq!(takes_back(line), back, "{line}");
        }
        let old = heard("Ibuku meninggal waktu aku kecil", &[]).unwrap();
        assert!(old.old && old.what == What::Died);
    }
}
