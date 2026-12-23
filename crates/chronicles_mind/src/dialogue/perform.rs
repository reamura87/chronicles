//! How a line is performed: the faces a person shows while saying it, and
//! where they stop for a moment, to think, laugh or sigh, before going on.
//!
//! The voice may mark its reply with short tags in square brackets right
//! before the words they colour (`[smile] Ah, you came. [sad] But...`); a
//! stage direction between asterisks (`*tersenyum*`) is read the same way.
//! The mind takes them only as proposals ([`plan`]): a face that does not fit
//! the person's state is softened or turned into one that does, how strongly
//! any face shows follows how openly this person shows what they feel, and
//! how long they stop to think follows their wits. A reply without tags, such
//! as one from the mind's own templates, is given faces from the stance, the
//! feelings and the words themselves.
//!
//! Nothing here is saved. The game turns each [`Cue`] into this person's own
//! face.
use super::Stance;
use super::passage::{Feeling, Passage, bright, dark};
use crate::bond::Bond;
use crate::lang::{Bi, tokenize};
use crate::person::Person;
use crate::personality::Facet;
use crate::rand::roll;
use crate::soul::Emotion;
use crate::wits::{self, Wit};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

/// A face a person can show, or a movement of the head.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cue {
    Calm,
    Smile,
    Laugh,
    Smirk,
    Sad,
    Cry,
    Angry,
    Annoyed,
    Afraid,
    Worried,
    Surprised,
    Love,
    Shy,
    Jealous,
    Disgust,
    Ashamed,
    Proud,
    Grateful,
    Relieved,
    Think,
    Doubt,
    Confused,
    Curious,
    Pleading,
    Tired,
    Cold,
    Determined,
    /// Something hurts, in the body.
    Pain,
    Nod,
    Shake,
    /// A cough that breaks into the words.
    Cough,
}

/// Words that name a cue in a tag or a stage direction, in English and
/// Indonesian. Matched on word boundaries; the earliest match wins, and the
/// longer phrase where two start together ("malu-malu" before "malu").
const WORDS: &[(Cue, &[&str])] = &[
    (
        Cue::Calm,
        &[
            "calm", "calmly", "neutral", "relaxed", "tenang", "datar", "santai",
        ],
    ),
    (
        Cue::Smile,
        &[
            "smile",
            "smiles",
            "smiling",
            "smiled",
            "grin",
            "grins",
            "grinning",
            "beam",
            "beams",
            "beaming",
            "warm",
            "warmly",
            "senyum",
            "tersenyum",
            "senyuman",
            "nyengir",
        ],
    ),
    (
        Cue::Laugh,
        &[
            "laugh",
            "laughs",
            "laughing",
            "laughed",
            "laughter",
            "chuckle",
            "chuckles",
            "chuckling",
            "giggle",
            "giggles",
            "giggling",
            "tertawa",
            "ketawa",
            "tawa",
            "terkekeh",
            "terkikik",
            "cekikikan",
            "terbahak",
            "terpingkal",
            "haha",
            "hehe",
        ],
    ),
    (
        Cue::Smirk,
        &[
            "smirk",
            "smirks",
            "smirking",
            "sneer",
            "sneers",
            "wry",
            "wryly",
            "mocking",
            "seringai",
            "menyeringai",
            "sinis",
            "mencibir",
            "mengejek",
        ],
    ),
    (
        Cue::Sad,
        &[
            "sad",
            "sadly",
            "sorrowful",
            "sorrowfully",
            "sigh",
            "sighs",
            "sighing",
            "glum",
            "downcast",
            "sedih",
            "murung",
            "sendu",
            "pilu",
            "menghela",
            "mendesah",
        ],
    ),
    (
        Cue::Cry,
        &[
            "cry",
            "cries",
            "crying",
            "tearful",
            "tearfully",
            "tears",
            "teary",
            "weep",
            "weeps",
            "weeping",
            "sob",
            "sobs",
            "sobbing",
            "menangis",
            "tangis",
            "terisak",
            "isak",
            "berkaca",
            "air mata",
        ],
    ),
    (
        Cue::Angry,
        &[
            "angry",
            "angrily",
            "anger",
            "furious",
            "furiously",
            "rage",
            "glare",
            "glares",
            "glaring",
            "scowl",
            "scowls",
            "marah",
            "murka",
            "geram",
            "melotot",
            "membentak",
            "berang",
        ],
    ),
    (
        Cue::Annoyed,
        &[
            "annoyed",
            "irritated",
            "exasperated",
            "frown",
            "frowns",
            "frowning",
            "huff",
            "huffs",
            "kesal",
            "jengkel",
            "sebal",
            "cemberut",
            "mendengus",
            "dongkol",
        ],
    ),
    (
        Cue::Afraid,
        &[
            "afraid",
            "fear",
            "fearful",
            "fearfully",
            "scared",
            "frightened",
            "terrified",
            "trembling",
            "trembles",
            "takut",
            "ketakutan",
            "ngeri",
            "gemetar",
            "gentar",
        ],
    ),
    (
        Cue::Worried,
        &[
            "worried",
            "worry",
            "worries",
            "anxious",
            "anxiously",
            "nervous",
            "nervously",
            "uneasy",
            "uneasily",
            "concerned",
            "cemas",
            "khawatir",
            "gelisah",
            "gugup",
            "resah",
            "was was",
        ],
    ),
    (
        Cue::Surprised,
        &[
            "surprised",
            "surprise",
            "shocked",
            "startled",
            "astonished",
            "amazed",
            "gasp",
            "gasps",
            "gasping",
            "terkejut",
            "kaget",
            "tercengang",
            "terperanjat",
            "terbelalak",
            "takjub",
        ],
    ),
    (
        Cue::Love,
        &[
            "love",
            "loving",
            "lovingly",
            "tender",
            "tenderly",
            "fond",
            "fondly",
            "affectionate",
            "affectionately",
            "adoring",
            "adoringly",
            "cinta",
            "sayang",
            "mesra",
            "rindu",
            "penuh kasih",
        ],
    ),
    (
        Cue::Shy,
        &[
            "shy",
            "shyly",
            "bashful",
            "bashfully",
            "blush",
            "blushes",
            "blushing",
            "flustered",
            "coy",
            "coyly",
            "tersipu",
            "malu malu",
            "salah tingkah",
            "salting",
            "merona",
        ],
    ),
    (
        Cue::Jealous,
        &[
            "jealous",
            "jealously",
            "jealousy",
            "envious",
            "enviously",
            "envy",
            "cemburu",
            "iri",
            "dengki",
        ],
    ),
    (
        Cue::Pain,
        &[
            "pain",
            "pained",
            "painfully",
            "wince",
            "winces",
            "wincing",
            "groan",
            "groans",
            "groaning",
            "moan",
            "moans",
            "meringis",
            "mengerang",
            "merintih",
            "kesakitan",
            "menahan sakit",
            "nyeri",
        ],
    ),
    (
        Cue::Cough,
        &[
            "cough", "coughs", "coughing", "coughed", "batuk", "terbatuk", "uhuk",
        ],
    ),
    (
        Cue::Disgust,
        &[
            "disgust",
            "disgusted",
            "grimace",
            "grimaces",
            "revolted",
            "jijik",
            "muak",
        ],
    ),
    (
        Cue::Ashamed,
        &[
            "ashamed",
            "shame",
            "guilty",
            "guiltily",
            "sheepish",
            "sheepishly",
            "remorseful",
            "embarrassed",
            "malu",
            "bersalah",
            "menyesal",
            "tertunduk",
            "menunduk",
        ],
    ),
    (
        Cue::Proud,
        &[
            "proud", "proudly", "smug", "smugly", "haughty", "bangga", "angkuh", "sombong",
            "pongah",
        ],
    ),
    (
        Cue::Grateful,
        &[
            "grateful",
            "gratefully",
            "thankful",
            "moved",
            "touched",
            "terharu",
            "bersyukur",
            "berterima kasih",
        ],
    ),
    (Cue::Relieved, &["relieved", "relief", "lega", "plong"]),
    (
        Cue::Think,
        &[
            "think",
            "thinks",
            "thinking",
            "thought",
            "thoughtful",
            "thoughtfully",
            "ponder",
            "ponders",
            "pondering",
            "pause",
            "pauses",
            "pausing",
            "hmm",
            "consider",
            "considers",
            "musing",
            "berpikir",
            "pikir",
            "merenung",
            "termenung",
            "menimbang",
            "terdiam",
            "jeda",
            "sejenak",
        ],
    ),
    (
        Cue::Doubt,
        &[
            "doubt",
            "doubtful",
            "doubtfully",
            "skeptical",
            "sceptical",
            "suspicious",
            "suspiciously",
            "wary",
            "warily",
            "unconvinced",
            "ragu",
            "curiga",
            "sangsi",
            "menyipit",
            "menyipitkan",
        ],
    ),
    (
        Cue::Confused,
        &[
            "confused",
            "puzzled",
            "bewildered",
            "perplexed",
            "bingung",
            "heran",
            "bengong",
            "linglung",
        ],
    ),
    (
        Cue::Curious,
        &[
            "curious",
            "curiously",
            "interested",
            "intrigued",
            "eager",
            "eagerly",
            "penasaran",
            "tertarik",
            "ingin tahu",
            "antusias",
        ],
    ),
    (
        Cue::Pleading,
        &[
            "pleading",
            "plead",
            "pleads",
            "begging",
            "beg",
            "begs",
            "imploring",
            "hopeful",
            "hopefully",
            "memohon",
            "mengiba",
            "memelas",
            "berharap",
        ],
    ),
    (
        Cue::Tired,
        &[
            "tired",
            "tiredly",
            "weary",
            "wearily",
            "exhausted",
            "sleepy",
            "yawn",
            "yawns",
            "lelah",
            "letih",
            "capek",
            "lesu",
            "mengantuk",
            "menguap",
        ],
    ),
    (
        Cue::Cold,
        &[
            "cold", "coldly", "cool", "coolly", "aloof", "distant", "icy", "dingin", "ketus",
            "acuh",
        ],
    ),
    (
        Cue::Determined,
        &[
            "determined",
            "firm",
            "firmly",
            "stern",
            "sternly",
            "serious",
            "seriously",
            "resolute",
            "defiant",
            "defiantly",
            "tegas",
            "serius",
            "mantap",
            "yakin",
            "bertekad",
        ],
    ),
    (
        Cue::Nod,
        &[
            "nod",
            "nods",
            "nodding",
            "nodded",
            "mengangguk",
            "angguk",
            "manggut",
        ],
    ),
    (
        Cue::Shake,
        &["shake", "shakes", "menggeleng", "geleng", "gelengkan"],
    ),
];

/// Words that make a named face faint ("tersenyum tipis")...
const FAINT: &[&str] = &[
    "slightly", "slight", "a little", "faintly", "faint", "softly", "small", "barely", "sedikit",
    "tipis", "kecil", "pelan", "agak", "samar",
];
/// ...or strong ("tertawa lepas").
const STRONG: &[&str] = &[
    "broadly",
    "broad",
    "loudly",
    "loud",
    "very",
    "wide",
    "widely",
    "hard",
    "big",
    "lebar",
    "keras",
    "terbahak",
    "terpingkal",
    "sangat",
    "amat",
    "sekali",
    "lepas",
];

/// A person's own laughter written out, which needs no laugh before it.
const LAUGHTER: &[&str] = &[
    "haha", "hahaha", "hahahaha", "hehe", "hehehe", "hihi", "hihihi", "wkwk", "wkwkwk", "ha", "he",
];
/// Words a person fills a pause with while they think.
const FILLERS: &[&str] = &[
    "hmm", "hm", "hmmm", "ehm", "em", "emm", "eh", "anu", "umm", "um", "uh", "er", "erm", "well",
    "yah", "nah", "aduh",
];
/// Short answers that nod, and those that shake the head.
const YES: &[&str] = &[
    "ya",
    "iya",
    "yes",
    "baik",
    "baiklah",
    "tentu",
    "boleh",
    "betul",
    "benar",
    "setuju",
    "oke",
    "ok",
    "okay",
    "sure",
    "certainly",
    "indeed",
    "aye",
    "inggih",
    "nggih",
];
const NO: &[&str] = &[
    "tidak", "tak", "bukan", "jangan", "enggak", "nggak", "ndak", "no", "nope", "never", "nay",
];
/// Words that turn a reply back from a courtesy to what the person feels:
/// "Thank you. But I will not take it."
const CONTRAST: &[&str] = &["tapi", "tetapi", "namun", "but", "however", "yet"];

/// The feelings sentences carry in their words, for replies with no tags.
const SPOKEN: &[(Cue, &[&str])] = &[
    // "Sayang sekali" is a pity, not love.
    (Cue::Sad, &["sayang sekali", "sayangnya"]),
    (
        Cue::Laugh,
        &["haha", "hahaha", "hehe", "hehehe", "hihi", "wkwk", "wkwkwk"],
    ),
    (
        Cue::Relieved,
        &[
            "syukurlah",
            "untunglah",
            "lega",
            "thank goodness",
            "what a relief",
            "fiuh",
            "phew",
        ],
    ),
    (
        Cue::Grateful,
        &[
            "terima kasih",
            "makasih",
            "matur nuwun",
            "thank you",
            "thanks",
            "grateful",
            "bersyukur",
        ],
    ),
    (
        Cue::Ashamed,
        &[
            "maaf",
            "maafkan",
            "mohon maaf",
            "sorry",
            "forgive me",
            "my fault",
            "salahku",
            "salah saya",
        ],
    ),
    (
        Cue::Love,
        &[
            "sayang", "cinta", "kasihku", "rindu", "love you", "my love", "darling",
        ],
    ),
    (
        Cue::Pleading,
        &[
            "tolonglah",
            "kumohon",
            "tolong",
            "please",
            "i beg",
            "help me",
        ],
    ),
    (
        Cue::Pain,
        &["aduh", "perih", "nyeri", "ouch", "it hurts", "aches"],
    ),
    (
        Cue::Afraid,
        &["takut", "ngeri", "bahaya", "afraid", "scared", "danger"],
    ),
    (
        Cue::Worried,
        &[
            "khawatir",
            "cemas",
            "gelisah",
            "worried",
            "worry",
            "anxious",
            "semoga saja",
            "sakit",
            "demam",
            "sick",
            "fever",
        ],
    ),
    (
        Cue::Sad,
        &[
            "sedih",
            "duka",
            "meninggal",
            "wafat",
            "kasihan",
            "sad",
            "died",
            "passed away",
            "grieve",
        ],
    ),
    (
        Cue::Angry,
        &[
            "marah",
            "kurang ajar",
            "keterlaluan",
            "beraninya",
            "how dare",
            "angry",
        ],
    ),
    (Cue::Annoyed, &["sudahlah", "lagi lagi", "stop it"]),
    (
        Cue::Surprised,
        &[
            "astaga",
            "ya ampun",
            "ya tuhan",
            "benarkah",
            "oh my",
            "good heavens",
            "goodness",
        ],
    ),
    (Cue::Jealous, &["cemburu", "iri", "jealous"]),
    (
        Cue::Disgust,
        &["jijik", "menjijikkan", "disgusting", "gross"],
    ),
    (Cue::Proud, &["bangga", "proud"]),
    (
        Cue::Confused,
        &[
            "bingung",
            "apa maksud",
            "maksudmu",
            "confused",
            "what do you mean",
        ],
    ),
    (
        Cue::Tired,
        &["capek", "lelah", "letih", "ngantuk", "tired", "exhausted"],
    ),
];

/// At most this many faces from the voice in one reply.
const MOST_CUES: usize = 5;
/// The longest a reply may stop, all its pauses together, in seconds.
const MOST_PAUSE: f32 = 2.2;
/// The same for the slow-witted.
const MOST_PAUSE_SLOW: f32 = 3.6;

const LEAK: u64 = 0x7e1a;
const HESITATE: u64 = 0x7e1b;
const LENGTH: u64 = 0x7e1c;
const BREAKS: u64 = 0x7e1d;

fn padded(text: &str) -> String {
    format!(" {} ", tokenize(text).join(" "))
}

fn has(padded: &str, phrase: &str) -> bool {
    padded.contains(&format!(" {} ", phrase.replace('-', " ")))
}

impl Cue {
    pub const ALL: [Cue; 31] = [
        Cue::Calm,
        Cue::Smile,
        Cue::Laugh,
        Cue::Smirk,
        Cue::Sad,
        Cue::Cry,
        Cue::Angry,
        Cue::Annoyed,
        Cue::Afraid,
        Cue::Worried,
        Cue::Surprised,
        Cue::Love,
        Cue::Shy,
        Cue::Jealous,
        Cue::Disgust,
        Cue::Ashamed,
        Cue::Proud,
        Cue::Grateful,
        Cue::Relieved,
        Cue::Think,
        Cue::Doubt,
        Cue::Confused,
        Cue::Curious,
        Cue::Pleading,
        Cue::Tired,
        Cue::Cold,
        Cue::Determined,
        Cue::Pain,
        Cue::Nod,
        Cue::Shake,
        Cue::Cough,
    ];

    /// The tag the voice writes: the English name, whatever the language.
    pub fn key(self) -> &'static str {
        self.name().en
    }

    pub fn name(self) -> Bi {
        match self {
            Cue::Calm => Bi::new("calm", "tenang"),
            Cue::Smile => Bi::new("smile", "senyum"),
            Cue::Laugh => Bi::new("laugh", "tertawa"),
            Cue::Smirk => Bi::new("smirk", "seringai"),
            Cue::Sad => Bi::new("sad", "sedih"),
            Cue::Cry => Bi::new("cry", "menangis"),
            Cue::Angry => Bi::new("angry", "marah"),
            Cue::Annoyed => Bi::new("annoyed", "kesal"),
            Cue::Afraid => Bi::new("afraid", "takut"),
            Cue::Worried => Bi::new("worried", "cemas"),
            Cue::Surprised => Bi::new("surprised", "terkejut"),
            Cue::Love => Bi::new("love", "cinta"),
            Cue::Shy => Bi::new("shy", "tersipu"),
            Cue::Jealous => Bi::new("jealous", "cemburu"),
            Cue::Disgust => Bi::new("disgust", "jijik"),
            Cue::Ashamed => Bi::new("ashamed", "malu"),
            Cue::Proud => Bi::new("proud", "bangga"),
            Cue::Grateful => Bi::new("grateful", "terharu"),
            Cue::Relieved => Bi::new("relieved", "lega"),
            Cue::Think => Bi::new("think", "berpikir"),
            Cue::Doubt => Bi::new("doubt", "ragu"),
            Cue::Confused => Bi::new("confused", "bingung"),
            Cue::Curious => Bi::new("curious", "penasaran"),
            Cue::Pleading => Bi::new("pleading", "memohon"),
            Cue::Tired => Bi::new("tired", "lelah"),
            Cue::Cold => Bi::new("cold", "dingin"),
            Cue::Determined => Bi::new("determined", "tegas"),
            Cue::Pain => Bi::new("pain", "kesakitan"),
            Cue::Nod => Bi::new("nod", "mengangguk"),
            Cue::Shake => Bi::new("shake", "menggeleng"),
            Cue::Cough => Bi::new("cough", "batuk"),
        }
    }

    /// A nod, a shake or a cough: the body moves and the face goes back to
    /// what it was.
    pub fn gesture(self) -> bool {
        matches!(self, Cue::Nod | Cue::Shake | Cue::Cough)
    }

    /// Shown only while it is held: after a moment's thought, a nod, a shake
    /// or a cough, the face from before comes back.
    pub fn passing(self) -> bool {
        matches!(self, Cue::Think | Cue::Nod | Cue::Shake | Cue::Cough)
    }

    /// The face of a feeling.
    pub fn of_emotion(e: Emotion) -> Cue {
        match e {
            Emotion::Joy => Cue::Smile,
            Emotion::Sadness => Cue::Sad,
            Emotion::Anger => Cue::Angry,
            Emotion::Fear => Cue::Afraid,
            Emotion::Shame | Emotion::Guilt => Cue::Ashamed,
            Emotion::Love => Cue::Love,
            Emotion::Disgust => Cue::Disgust,
            Emotion::Grief => Cue::Cry,
            Emotion::Pride => Cue::Proud,
            Emotion::Jealousy => Cue::Jealous,
            Emotion::Gratitude => Cue::Grateful,
        }
    }

    /// The feeling a face shows, if it shows one.
    pub fn emotion(self) -> Option<Emotion> {
        match self {
            Cue::Smile | Cue::Laugh | Cue::Relieved => Some(Emotion::Joy),
            Cue::Sad => Some(Emotion::Sadness),
            Cue::Cry => Some(Emotion::Grief),
            Cue::Angry | Cue::Annoyed => Some(Emotion::Anger),
            Cue::Afraid | Cue::Worried => Some(Emotion::Fear),
            Cue::Love | Cue::Shy => Some(Emotion::Love),
            Cue::Jealous => Some(Emotion::Jealousy),
            Cue::Disgust => Some(Emotion::Disgust),
            Cue::Ashamed => Some(Emotion::Shame),
            Cue::Proud | Cue::Smirk => Some(Emotion::Pride),
            Cue::Grateful => Some(Emotion::Gratitude),
            _ => None,
        }
    }

    /// The face of someone taking a line this way, and how strongly it shows.
    pub fn of_stance(s: Stance) -> (Cue, f32) {
        match s {
            Stance::Warm => (Cue::Smile, 0.6),
            Stance::Polite => (Cue::Calm, 0.6),
            Stance::Cold => (Cue::Cold, 0.65),
            Stance::Pleased => (Cue::Smile, 0.9),
            Stance::Engaged => (Cue::Curious, 0.55),
            Stance::Moved => (Cue::Grateful, 0.75),
            Stance::Intrigued => (Cue::Curious, 0.8),
            Stance::Agreeable => (Cue::Smile, 0.45),
            Stance::Obeying => (Cue::Ashamed, 0.4),
            Stance::Flustered => (Cue::Shy, 0.8),
            Stance::Softening => (Cue::Relieved, 0.55),
            Stance::Doubtful => (Cue::Doubt, 0.6),
            Stance::Suspicious => (Cue::Doubt, 0.85),
            Stance::Unconvinced => (Cue::Doubt, 0.5),
            Stance::Uncomfortable => (Cue::Worried, 0.55),
            Stance::Confused => (Cue::Confused, 0.75),
            Stance::Inquiring => (Cue::Doubt, 0.45),
            Stance::Irritated => (Cue::Annoyed, 0.7),
            Stance::Offended => (Cue::Annoyed, 0.95),
            Stance::Defiant => (Cue::Determined, 0.8),
            Stance::Refusing => (Cue::Determined, 0.5),
            Stance::Confronting => (Cue::Angry, 0.65),
            Stance::Angry => (Cue::Angry, 0.95),
            Stance::Afraid => (Cue::Afraid, 0.85),
            Stance::Leaving => (Cue::Calm, 0.5),
            Stance::Hurt => (Cue::Sad, 0.85),
            Stance::Shaken => (Cue::Afraid, 0.9),
            Stance::Grieving => (Cue::Sad, 0.9),
            Stance::Caring => (Cue::Worried, 0.75),
        }
    }

    /// The cue a tag or a stage direction names, and how strongly, relative
    /// to a plain mention: "tersenyum tipis" is a faint smile, "laughs
    /// loudly" a big laugh. A whole sentence is not a cue.
    pub fn parse(text: &str) -> Option<(Cue, f32)> {
        let tokens = tokenize(text);
        if tokens.is_empty() || tokens.len() > 8 {
            return None;
        }
        let padded = format!(" {} ", tokens.join(" "));
        let mut best: Option<(usize, usize, Cue)> = None;
        for (cue, words) in WORDS {
            for word in *words {
                let Some(at) = padded.find(&format!(" {} ", word.replace('-', " "))) else {
                    continue;
                };
                let better =
                    best.is_none_or(|(pos, len, _)| at < pos || (at == pos && word.len() > len));
                if better {
                    best = Some((at, word.len(), *cue));
                }
            }
        }
        let (_, _, cue) = best?;
        let scale = if FAINT.iter().any(|w| has(&padded, w)) {
            0.6
        } else if STRONG.iter().any(|w| has(&padded, w)) {
            1.25
        } else {
            1.0
        };
        Some((cue, scale))
    }
}

/// A face, or a pause, in a reply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub cue: Cue,
    /// How strongly the face shows, in `(0, 1]`.
    pub strength: f32,
    /// Seconds of silence held here before the words go on.
    pub pause: f32,
    /// Proposed by the voice rather than added by the mind.
    pub voiced: bool,
}

/// Words to say, and the faces and pauses between them, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Words(String),
    Mark(Mark),
}

/// A reply as it is to be performed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Performance {
    pub pieces: Vec<Piece>,
    /// Stage directions the voice wrote into the reply that name no face,
    /// such as "*looks at the river*", taken out of the words.
    pub asides: Vec<String>,
}

impl Performance {
    /// The words alone, as they are said aloud.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for piece in &self.pieces {
            if let Piece::Words(w) = piece {
                out.push_str(w);
            }
        }
        out
    }

    pub fn marks(&self) -> impl Iterator<Item = &Mark> {
        self.pieces.iter().filter_map(|p| match p {
            Piece::Mark(m) => Some(m),
            Piece::Words(_) => None,
        })
    }

    /// The face the reply ends with, and how strongly.
    pub fn last_face(&self) -> Option<(Cue, f32)> {
        self.marks()
            .filter(|m| !m.cue.passing())
            .last()
            .map(|m| (m.cue, m.strength))
    }

    /// Seconds of silence held inside the reply.
    pub fn pauses(&self) -> f32 {
        self.marks().map(|m| m.pause).sum()
    }

    /// The reply with its faces written in, for the debug panel:
    /// `[smile .72] Ah, kamu datang. [think .8s] Mungkin besok.`
    pub fn script(&self) -> String {
        let mut out = String::new();
        for piece in &self.pieces {
            match piece {
                Piece::Words(w) => out.push_str(w),
                Piece::Mark(m) => {
                    if !out.is_empty() && !out.ends_with(' ') {
                        out.push(' ');
                    }
                    out.push('[');
                    out.push_str(m.cue.key());
                    if m.cue.passing() && m.pause > 0.0 {
                        out.push_str(&format!(" {:.1}s", m.pause));
                    } else {
                        out.push_str(&format!(" {:.2}", m.strength));
                        if m.pause > 0.0 {
                            out.push_str(&format!(" +{:.1}s", m.pause));
                        }
                    }
                    if m.voiced {
                        out.push('*');
                    }
                    out.push_str("] ");
                }
            }
        }
        out.trim_end().to_owned()
    }
}

/// A reply cut into words and the cues written in it, as the voice wrote
/// them. Strengths here are relative to a plain mention.
#[derive(Debug, Default)]
struct Split {
    pieces: Vec<Piece>,
    asides: Vec<String>,
}

/// Cut a reply into words and cues. `[tag]`, `{tag}` and `<tag>` are always
/// taken out of the words, named or not; `*stage direction*` too, unless it
/// is a single word, which is emphasis; `(...)` only when it names a cue.
/// While the reply is still `open`, an unfinished tag at its end is held
/// back with everything after it.
fn split(raw: &str, open: bool) -> Split {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Split::default();
    let mut words = String::new();
    let mut i = 0;
    fn flush(words: &mut String, out: &mut Split) {
        if !words.is_empty() {
            out.pieces.push(Piece::Words(std::mem::take(words)));
        }
    }
    while i < chars.len() {
        let c = chars[i];
        let (close, reach) = match c {
            '[' => (']', 40),
            '{' => ('}', 40),
            '<' => ('>', 40),
            '*' => ('*', 80),
            '(' => (')', 60),
            _ => {
                words.push(c);
                i += 1;
                continue;
            }
        };
        let end = chars[i + 1..]
            .iter()
            .take(reach)
            .position(|&x| x == close || x == '\n')
            .map(|k| i + 1 + k)
            .filter(|&k| chars[k] == close);
        let Some(end) = end else {
            if open && chars.len() - i <= reach {
                // Unfinished: wait for the rest before saying any of it.
                break;
            }
            if c != '*' {
                words.push(c);
            }
            i += 1;
            continue;
        };
        let inner: String = chars[i + 1..end].iter().collect();
        match (c, Cue::parse(&inner)) {
            (_, Some((cue, scale))) => {
                flush(&mut words, &mut out);
                out.pieces.push(Piece::Mark(Mark {
                    cue,
                    strength: scale,
                    pause: 0.0,
                    voiced: true,
                }));
            }
            ('[' | '{' | '<', None) => {}
            ('*', None) if inner.split_whitespace().count() >= 2 => {
                out.asides.push(inner.trim().to_owned());
            }
            ('*', None) => words.push_str(inner.trim()),
            (_, None) => {
                // Brackets that name nothing are part of the words.
                words.push(c);
                i += 1;
                continue;
            }
        }
        i = end + 1;
    }
    flush(&mut words, &mut out);
    out
}

/// The words with whitespace collapsed, and where each mark stands in them.
struct Draft {
    text: Vec<char>,
    marks: Vec<(usize, Mark)>,
}

impl Draft {
    fn of(pieces: &[Piece]) -> Self {
        let mut text: Vec<char> = Vec::new();
        let mut marks = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Words(w) => {
                    for c in w.chars() {
                        if c.is_whitespace() {
                            if text.last().is_some_and(|l| *l != ' ') {
                                text.push(' ');
                            }
                        } else {
                            text.push(c);
                        }
                    }
                }
                Piece::Mark(m) => marks.push((text.len(), *m)),
            }
        }
        while text.last() == Some(&' ') {
            text.pop();
        }
        for (at, _) in &mut marks {
            *at = (*at).min(text.len());
        }
        Draft { text, marks }
    }

    /// Quotation marks around the whole reply are not said.
    fn unquote(&mut self, open: bool) {
        let quote = |c: char| matches!(c, '"' | '\u{201C}' | '\u{201D}' | '\'');
        if !self.text.first().is_some_and(|&c| quote(c)) {
            return;
        }
        self.text.remove(0);
        while self.text.first() == Some(&' ') {
            self.text.remove(0);
            self.shift(1);
        }
        self.shift(1);
        if !open && self.text.last().is_some_and(|&c| quote(c)) {
            self.text.pop();
            let len = self.text.len();
            for (at, _) in &mut self.marks {
                *at = (*at).min(len);
            }
        }
    }

    fn shift(&mut self, by: usize) {
        for (at, _) in &mut self.marks {
            *at = at.saturating_sub(by);
        }
    }

    fn word_at(&self, at: usize) -> String {
        self.text[at.min(self.text.len())..]
            .iter()
            .take_while(|c| c.is_alphanumeric() || **c == '\'')
            .flat_map(|c| c.to_lowercase())
            .collect()
    }

    /// Where each sentence begins: the start, and the first letter after a
    /// sentence's closing mark and a space.
    fn sentences(&self) -> Vec<usize> {
        let mut out = vec![0];
        out.extend((2..self.text.len()).filter(|&i| {
            self.text[i - 1] == ' ' && matches!(self.text[i - 2], '.' | '!' | '?' | '\u{2026}')
        }));
        out
    }

    /// Where a clause begins after a comma, a semicolon or a sentence end.
    fn clauses(&self) -> Vec<usize> {
        (2..self.text.len())
            .filter(|&i| {
                self.text[i - 1] == ' '
                    && matches!(
                        self.text[i - 2],
                        ',' | ';' | ':' | '.' | '!' | '?' | '\u{2026}'
                    )
            })
            .collect()
    }

    /// The sentence that begins at `start`, as words.
    fn sentence(&self, start: usize) -> String {
        let mut end = start;
        while end < self.text.len() {
            let c = self.text[end];
            end += 1;
            if matches!(c, '.' | '!' | '?' | '\u{2026}')
                && self.text.get(end).is_none_or(|n| *n == ' ')
            {
                break;
            }
        }
        self.text[start..end].iter().collect()
    }

    /// The face standing at `at`: the last lasting face at or before it.
    fn face_at(&self, at: usize) -> Option<Cue> {
        self.marks
            .iter()
            .filter(|(pos, m)| *pos <= at && !m.cue.passing())
            .max_by_key(|(pos, _)| *pos)
            .map(|(_, m)| m.cue)
    }

    /// The face the words before `at` are said with.
    fn face_before(&self, at: usize) -> Option<Mark> {
        self.marks
            .iter()
            .filter(|(pos, m)| *pos < at && !m.cue.passing())
            .max_by_key(|(pos, _)| *pos)
            .map(|(_, m)| *m)
    }

    fn insert(&mut self, at: usize, mark: Mark) {
        let k = self.marks.partition_point(|(pos, _)| *pos <= at);
        self.marks.insert(k, (at, mark));
    }

    fn pieces(&self) -> Vec<Piece> {
        let mut marks = self.marks.clone();
        marks.sort_by_key(|(at, _)| *at);
        let mut out = Vec::new();
        let mut from = 0;
        for (at, mark) in marks {
            if at > from {
                out.push(Piece::Words(self.text[from..at].iter().collect()));
                from = at;
            }
            out.push(Piece::Mark(mark));
        }
        if from < self.text.len() {
            out.push(Piece::Words(self.text[from..].iter().collect()));
        }
        out
    }
}

/// Who is speaking, as their face needs them.
pub struct Performer<'a> {
    pub person: &'a Person,
    /// How they regard the one they are talking to.
    pub bond: Option<&'a Bond>,
    pub today: GameDate,
    /// How they take the moment, from the mind's judgement.
    pub stance: Stance,
    /// The feelings that go through them, in their order. The reply is said
    /// with those that have not passed before it.
    pub passage: &'a Passage,
}

pub(super) fn facet_or(p: &Person, facet: Facet, broad: f32) -> f32 {
    if p.psyche.formed {
        p.psyche.facet(facet)
    } else {
        broad
    }
}

/// How openly a person shows what they feel, from 0.2 (a closed book) to 1
/// (everything shows): the lively, the bold and the sentimental show more,
/// the guarded less.
pub fn expressiveness(p: &Person) -> f32 {
    let t = &p.traits;
    let lively = facet_or(p, Facet::Liveliness, t.extraversion);
    let bold = facet_or(p, Facet::SocialBoldness, t.extraversion);
    let sentimental = facet_or(p, Facet::Sentimentality, t.emotionality);
    let prudent = facet_or(p, Facet::Prudence, t.conscientiousness);
    (0.25 + 0.35 * lively + 0.15 * bold + 0.25 * sentimental - 0.2 * (prudent - 0.5))
        .clamp(0.2, 1.0)
}

/// Seconds a person stops mid-reply to think: the slow longest, the sharp
/// barely, fear and shame a little longer, anger hardly at all.
pub fn thinking(p: &Person, today: GameDate, draw: f32) -> f32 {
    let quick = wits::quickness(p, today);
    let slow = 1.0 - quick;
    let a = &p.affect;
    let mut t = 0.35 + 1.25 * slow * slow + 0.25 * slow;
    t += 0.35 * a.get(Emotion::Fear).max(a.get(Emotion::Shame)) - 0.25 * a.get(Emotion::Anger);
    t *= 0.8 + 0.4 * draw;
    let longest = if Wit::of(quick) == Wit::Slow {
        2.2
    } else {
        1.3
    };
    t.clamp(0.25, longest)
}

/// How strongly a face shows on this person: how openly they show what they
/// feel, and how much of the feeling they have.
pub(super) fn gain(p: &Person, show: f32, cue: Cue, base: f32) -> f32 {
    let felt = cue.emotion().map_or(1.0, |e| 0.8 + 0.4 * p.affect.get(e));
    (base * (0.6 + 0.5 * show) * felt).clamp(0.15, 1.0)
}

/// A face proposed for this person, made to fit how they are: nobody bursts
/// out laughing in deep grief, love does not show to a stranger (shyness
/// may), and the mildly cross look cross, not furious. Also how much of it
/// fits.
fn temper(who: &Performer, cue: Cue) -> (Cue, f32) {
    if who.passage.spoken().iter().any(|f| f.cue == cue) {
        return (cue, 1.0);
    }
    let a = &who.person.affect;
    let body = &who.person.body;
    let low = a.get(Emotion::Grief).max(a.get(Emotion::Sadness));
    let hostile = who.stance.is_hostile();
    let close = who.bond.is_some_and(|b| {
        b.affection >= 0.35 || b.kin.is_some() || !b.romance.is_none() || b.attraction > 0.3
    });
    match cue {
        Cue::Laugh if low > 0.55 || a.get(Emotion::Fear) > 0.6 => (Cue::Smile, 0.5),
        Cue::Laugh | Cue::Smile if hostile => (Cue::Smirk, 0.8),
        Cue::Love if !close && a.get(Emotion::Love) < 0.3 => (Cue::Smile, 0.7),
        Cue::Jealous
            if a.get(Emotion::Jealousy) < 0.15 && who.bond.is_none_or(|b| b.romance.is_none()) =>
        {
            (Cue::Annoyed, 0.7)
        }
        Cue::Angry if a.get(Emotion::Anger) < 0.2 && !hostile => (Cue::Annoyed, 0.85),
        Cue::Afraid if a.get(Emotion::Fear) < 0.15 && who.stance != Stance::Afraid => {
            (Cue::Worried, 0.85)
        }
        Cue::Cry if low < 0.35 && body.pain().max(body.shock) < 0.3 => (Cue::Sad, 0.85),
        // Whoever is not hurt says "ouch" out of worry.
        Cue::Pain if body.pain() < 0.06 && body.ill() < 0.3 => (Cue::Worried, 0.85),
        Cue::Laugh | Cue::Smile if body.pain() > 0.55 => (Cue::Smile, 0.45),
        _ => (cue, 1.0),
    }
}

/// The face a person wears in a stance, and so the face a reply opens
/// with: the stance's own, unless it is a neutral one and a strong feeling
/// shows through it.
pub fn bearing(who: &Performer) -> (Cue, f32) {
    let (cue, strength) = Cue::of_stance(who.stance);
    // What hurts shows through a face that has nothing else to say.
    if matches!(cue, Cue::Calm | Cue::Curious | Cue::Smile)
        && let Some((ails, k)) = crate::body::shows(who.person, 0.5)
        && k > 0.42
    {
        return (ails, k);
    }
    if matches!(cue, Cue::Calm | Cue::Curious)
        && let Some((e, level)) = who.person.affect.dominant()
        && level >= 0.45
    {
        return (Cue::of_emotion(e), 0.35 + 0.5 * level);
    }
    (cue, strength)
}

/// The face a reply opens with when its first words name no feeling,
/// fitted to the person: what the voice is told they begin with.
pub fn first_face(who: &Performer) -> Cue {
    match who.passage.spoken().first() {
        Some(f) => f.cue,
        None => temper(who, bearing(who).0).0,
    }
}

/// An Indonesian word without its clitic, the commonest endings and the
/// ke-...-an frame, so "khawatirkan", "kekhawatiranku" and "sakitnya" are
/// heard as "khawatir" and "sakit".
fn stem(word: &str) -> &str {
    let bare = crate::lang::stem_id(word);
    let root = ["kan", "an"]
        .iter()
        .find_map(|end| bare.strip_suffix(end).filter(|r| r.len() >= 4))
        .unwrap_or(bare);
    match root.strip_prefix("ke") {
        Some(inner) if bare.ends_with("an") && inner.len() >= 4 => inner,
        _ => root,
    }
}

/// The feeling a sentence carries in its words, if any.
fn spoken(sentence: &str) -> Option<Cue> {
    let padded = padded(sentence);
    let words = tokenize(sentence);
    let stems = format!(
        " {} ",
        words.iter().map(|w| stem(w)).collect::<Vec<_>>().join(" ")
    );
    SPOKEN
        .iter()
        .find(|(_, said)| said.iter().any(|w| has(&padded, w) || has(&stems, w)))
        .map(|(cue, _)| *cue)
}

/// Lay the feelings that go through somebody on the words they say. The first
/// opens the reply; each of the others comes where the voice put it, or else
/// with the next sentence, or where the breath is drawn in a long one, or, in
/// a short reply, when the words are out. Faces of the voice that would go
/// against them are left out.
fn lead(d: &mut Draft, feelings: &[Feeling], starts: &[usize], open: bool) {
    let sad = feelings.iter().any(|f| dark(f.cue));
    let glad = feelings.iter().any(|f| bright(f.cue));
    let has = |cue: Cue| feelings.iter().any(|f| f.cue == cue);
    d.marks.retain(|(at, m)| {
        let against = sad && !glad && bright(m.cue) || glad && !sad && dark(m.cue);
        m.cue.passing()
            || !against && !(*at == 0 && m.cue != feelings[0].cue)
            || has(m.cue) && *at > 0
    });
    let len = d.text.len();
    let clauses = d.clauses();
    let mut from = 0;
    for (i, f) in feelings.iter().enumerate() {
        let mark = |at: usize| {
            (
                at,
                Mark {
                    cue: f.cue,
                    strength: f.strength,
                    pause: 0.0,
                    voiced: true,
                },
            )
        };
        if i == 0 {
            if len > 0 && d.face_at(0).is_none() {
                let (at, m) = mark(0);
                d.insert(at, m);
            }
            continue;
        }
        if let Some((at, _)) = d.marks.iter().find(|(at, m)| m.cue == f.cue && *at > from) {
            from = *at;
            continue;
        }
        let sentence = starts.iter().copied().find(|&s| s > from && s < len);
        let place = match sentence {
            Some(s) => s,
            // More of it is still to come.
            None if open => break,
            None => clauses
                .iter()
                .copied()
                .find(|&c| c > from && c * 5 > len * 2 && c + 4 < len)
                .unwrap_or(len),
        };
        // A sentence the voice has painted itself keeps its face until the
        // feeling breaks through at its end.
        let (at, m) = mark(place);
        d.marks.retain(|(pos, x)| *pos != at || x.cue.passing());
        d.insert(at, m);
        from = place;
    }
}

/// The body breaks into the words: a cough that will not wait, a stab of
/// pain that stops the breath for a moment.
fn breaks_in(p: &Person, d: &mut Draft, starts: &[usize], seed: u64) {
    let len = d.text.len();
    let cough = p.body.illness.as_ref().map_or(0.0, |x| {
        if x.kind == crate::body::Ailment::WoundFever {
            0.3 * x.level
        } else {
            x.level
        }
    });
    let pain = p.body.pain();
    // A cough the voice wrote needs its time too.
    for (at, m) in &mut d.marks {
        if m.cue == Cue::Cough && *at < len {
            m.pause = 0.9 + 0.7 * cough;
            m.strength = (0.4 + 0.7 * cough).min(1.0);
        }
    }
    if cough < 0.08 && pain < 0.2 || len < 6 {
        return;
    }
    let written = d.marks.iter().filter(|(_, m)| m.cue == Cue::Cough).count();
    let (mut coughs, mut winces) = (written, 0);
    // Between sentences, and in the middle of a long one.
    let mut places: Vec<usize> = starts.iter().copied().chain(d.clauses()).collect();
    places.sort_unstable();
    places.dedup();
    for at in places {
        if at >= len || at > 0 && at < 8 {
            continue;
        }
        let first = if at == 0 { 0.6 } else { 1.0 };
        let draw = |k: u64| roll(seed, &[BREAKS, at as u64, k]);
        if coughs < 2 && draw(0) < (0.12 + 0.75 * cough) * first && cough > 0.08 {
            coughs += 1;
            d.insert(
                at,
                Mark {
                    cue: Cue::Cough,
                    strength: (0.4 + 0.7 * cough).min(1.0),
                    pause: 0.9 + 0.7 * cough + 0.4 * draw(1),
                    voiced: false,
                },
            );
        } else if winces < 2 && at > 0 && draw(2) < 0.15 + 0.6 * pain && pain > 0.2 {
            winces += 1;
            let back = d.face_before(at);
            let k = pain * (1.15 - 0.45 * p.stoic());
            d.insert(
                at,
                Mark {
                    cue: Cue::Pain,
                    strength: (0.35 + 0.7 * k).min(1.0),
                    pause: 0.35 + 0.45 * pain,
                    voiced: false,
                },
            );
            // It passes, and what they were saying goes on.
            if let Some(m) = back
                && !d
                    .marks
                    .iter()
                    .any(|(pos, m)| *pos == at && m.cue != Cue::Pain && !m.cue.passing())
            {
                d.insert(at, Mark { pause: 0.0, ..m });
            }
        }
    }
}

/// Plan how a person says a reply: the faces it is said with, where they
/// change, and where the person stops to think, laugh or sigh. `raw` may
/// carry the voice's tags; `open` means more of it is still to come, and
/// the plan of what has arrived does not change when the rest comes.
pub fn plan(who: &Performer, raw: &str, seed: u64, open: bool) -> Performance {
    let Split { pieces, asides } = split(raw, open);
    let mut d = Draft::of(&pieces);
    d.unquote(open);
    let p = who.person;
    let show = expressiveness(p);
    let quick = wits::quickness(p, who.today);
    let a = &p.affect;

    // The voice's own faces, made to fit the person. A calm face is the
    // voice saying nothing shows; when the words carry a feeling, they win.
    let starts = d.sentences();
    let sentence_of = |d: &Draft, at: usize| {
        let begun = starts
            .iter()
            .rev()
            .find(|&&s| s <= at)
            .copied()
            .unwrap_or(0);
        d.sentence(begun)
    };
    let mut voiced = 0;
    let mut last: Option<Cue> = None;
    let mut kept = Vec::with_capacity(d.marks.len());
    for (at, m) in std::mem::take(&mut d.marks) {
        let proposed = match m.cue {
            Cue::Calm => spoken(&sentence_of(&d, at)).unwrap_or(Cue::Calm),
            cue => cue,
        };
        let (cue, fit) = temper(who, proposed);
        if !cue.gesture() {
            if voiced >= MOST_CUES || (last == Some(cue) && !cue.passing()) {
                continue;
            }
            voiced += 1;
            if !cue.passing() {
                last = Some(cue);
            }
        }
        let strength = gain(p, show, cue, (0.85 * m.strength * fit).min(1.0));
        kept.push((
            at,
            Mark {
                cue,
                strength,
                pause: 0.0,
                voiced: true,
            },
        ));
    }
    // Nobody coughs in a reply whose chest is clear, and whoever has to run
    // does not stop to think.
    let ails = p.body.illness.is_some();
    let hurry = who.passage.hurry;
    kept.retain(|(_, m)| match m.cue {
        Cue::Cough => ails,
        Cue::Think => !hurry,
        _ => true,
    });
    d.marks = kept;
    let feelings = who.passage.spoken();
    if !feelings.is_empty() {
        lead(&mut d, feelings, &starts, open);
    }

    // The face they begin with.
    if !d.text.is_empty() && d.face_at(0).is_none() {
        let first = d.sentence(0);
        let (cue, base) = spoken(&first).map_or_else(|| bearing(who), |c| (c, 0.8));
        let (cue, fit) = temper(who, cue);
        d.insert(
            0,
            Mark {
                cue,
                strength: gain(p, show, cue, base * fit),
                pause: 0.0,
                voiced: false,
            },
        );
    }

    // Where the voice put no face, the face follows the words: a sentence
    // that says a feeling shows it, and one that begins with a "but" goes
    // back to how the person stands. With no faces from the voice beyond the
    // first, a question looks curious and a strong feeling may show through
    // once.
    let starts = d.sentences();
    let voiced_faces = d
        .marks
        .iter()
        .filter(|(_, m)| m.voiced && !m.cue.passing())
        .count();
    let free = voiced_faces <= 1;
    // Where feelings go through them one after another, the faces are theirs.
    if feelings.len() < 2 && !feelings.iter().any(|f| dark(f.cue)) {
        let mut leaked = false;
        for (i, &start) in starts.iter().enumerate().skip(1) {
            let end = starts.get(i + 1).copied().unwrap_or(usize::MAX);
            let painted = d
                .marks
                .iter()
                .any(|(at, m)| m.voiced && !m.cue.passing() && (start..end).contains(at));
            if painted {
                continue;
            }
            let sentence = d.sentence(start);
            let current = d.face_at(start);
            let mut next = spoken(&sentence).map(|c| (c, 0.8));
            // Only a stance with a feeling of its own has a face to go back
            // to; after a polite "but" the worry goes on.
            let (stands, k) = bearing(who);
            if next.is_none()
                && CONTRAST.contains(&d.word_at(start).as_str())
                && !matches!(stands, Cue::Calm | Cue::Curious)
            {
                next = Some((stands, k));
            }
            if free
                && next.is_none()
                && sentence.trim_end().ends_with('?')
                && !who.stance.is_hostile()
                && !matches!(
                    who.stance,
                    Stance::Shaken | Stance::Grieving | Stance::Caring
                )
            {
                next = Some((Cue::Curious, 0.5));
            }
            if free
                && next.is_none()
                && !leaked
                && let Some((e, level)) = a.dominant()
                && level >= 0.4
                && roll(seed, &[LEAK, start as u64]) < 0.25 + 0.5 * level * p.traits.emotionality
            {
                leaked = true;
                next = Some((Cue::of_emotion(e), 0.35 + 0.5 * level));
            }
            let Some((cue, base)) = next else { continue };
            let (cue, fit) = temper(who, cue);
            if Some(cue) != current {
                d.insert(
                    start,
                    Mark {
                        cue,
                        strength: gain(p, show, cue, base * fit),
                        pause: 0.0,
                        voiced: false,
                    },
                );
            }
        }
    }

    // Stopping to think: where the voice said so, after a trailing "..."
    // or a filler such as "hmm", and otherwise now and then at a comma, more
    // often for the slow, the frightened and the ashamed, hardly ever in
    // anger.
    let think = |draw: f32, scale: f32| Mark {
        cue: Cue::Think,
        strength: (0.55 + 0.35 * (1.0 - quick)).min(1.0),
        pause: thinking(p, who.today, draw) * scale,
        voiced: false,
    };
    let mut thought = d.marks.iter().any(|(_, m)| m.cue == Cue::Think);
    let len = d.text.len();
    for at in d.clauses() {
        // Where the voice already put a face, that face takes the pause.
        if at >= len || d.marks.iter().any(|(pos, _)| *pos == at) {
            continue;
        }
        let begun = starts.iter().rev().find(|&&s| s < at).copied().unwrap_or(0);
        let head: String = d.text[begun..at].iter().collect();
        let filler = tokenize(&head).len() == 1 && FILLERS.contains(&d.word_at(begun).as_str());
        let dots = d.text[..at - 1].ends_with(&['.', '.', '.']) || d.text[at - 2] == '\u{2026}';
        if !(dots || filler) || hurry {
            continue;
        }
        let draw = roll(seed, &[LENGTH, at as u64]);
        d.insert(at, think(draw, if filler { 0.8 } else { 0.6 }));
        thought = true;
    }
    if !thought && !hurry && !who.stance.is_hostile() {
        let fear = a.get(Emotion::Fear).max(a.get(Emotion::Shame));
        let chance = (0.08 + 0.55 * (1.0 - quick).powi(2) + 0.3 * fear + 0.15 * a.stress
            - 0.35 * a.get(Emotion::Anger))
        .clamp(0.0, 0.85);
        let most = if Wit::of(quick) == Wit::Slow { 2 } else { 1 };
        let mut taken = 0;
        for at in d.clauses() {
            if taken >= most || at < 12 || at + 8 >= len {
                continue;
            }
            if roll(seed, &[HESITATE, at as u64]) < chance * 0.6 {
                let draw = roll(seed, &[LENGTH, at as u64]);
                d.insert(at, think(draw, 1.0));
                taken += 1;
            }
        }
    }

    // A nod for a yes, a shake for a no.
    if !d.marks.iter().any(|(_, m)| m.cue.gesture()) {
        let first = d.word_at(0);
        let gesture = if YES.contains(&first.as_str()) && !who.stance.is_hostile() {
            Some(Cue::Nod)
        } else if NO.contains(&first.as_str()) {
            Some(Cue::Shake)
        } else {
            match who.stance {
                Stance::Agreeable => Some(Cue::Nod),
                Stance::Refusing | Stance::Defiant => Some(Cue::Shake),
                _ => None,
            }
        };
        if let Some(cue) = gesture
            && !d.text.is_empty()
        {
            d.insert(
                0,
                Mark {
                    cue,
                    strength: (0.45 + 0.45 * show).min(1.0),
                    pause: 0.0,
                    voiced: false,
                },
            );
        }
    }

    // Pauses: a laugh or a sigh before the words go on, a gasp, and a short
    // beat wherever the face changes between sentences, so it can be seen.
    let marks = std::mem::take(&mut d.marks);
    let mut timed = Vec::with_capacity(marks.len());
    for (at, mut m) in marks {
        let words_follow = at < len;
        let laughs_aloud = LAUGHTER.contains(&d.word_at(at).as_str());
        let sentence_start = starts.contains(&at);
        let draw = roll(seed, &[LENGTH, at as u64, m.cue as u64]);
        if m.cue == Cue::Think {
            if m.pause == 0.0 {
                m.pause = thinking(p, who.today, draw);
            }
            if at == 0 {
                // They have thought already, before answering.
                m.pause = m.pause.min(0.4);
            }
            if !words_follow {
                m.pause = 0.0;
            }
        } else {
            m.pause = match m.cue {
                _ if !words_follow || m.cue.gesture() => 0.0,
                Cue::Laugh if !laughs_aloud => (0.3 + 0.7 * show * m.strength) * (0.8 + 0.4 * draw),
                Cue::Sad if sentence_start => {
                    0.25 + 0.5 * a.get(Emotion::Sadness).max(m.strength * 0.5)
                }
                Cue::Cry => 0.5 + 0.6 * a.get(Emotion::Grief).max(0.3),
                Cue::Surprised => 0.25 + 0.15 * draw,
                _ if at > 0 && sentence_start => 0.12 + 0.16 * draw,
                _ => 0.0,
            };
        }
        if !words_follow && m.cue.gesture() {
            continue;
        }
        timed.push((at, m));
    }
    d.marks = timed;
    let most = if Wit::of(quick) == Wit::Slow {
        MOST_PAUSE_SLOW
    } else {
        MOST_PAUSE
    };
    let total: f32 = d.marks.iter().map(|(_, m)| m.pause).sum();
    if total > most {
        for (_, m) in &mut d.marks {
            m.pause *= most / total;
        }
    }
    breaks_in(p, &mut d, &starts, seed);
    Performance {
        pieces: d.pieces(),
        asides,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Society;
    use crate::culture::CultureKey;
    use crate::era::Era;
    use crate::lang::Lang;

    fn society() -> Society {
        Society::generate(11, Era::Medieval, CultureKey::RiverCurrent, 60, Lang::Id)
    }

    fn calm(mut p: Person) -> Person {
        p.affect.emotions = [0.0; 12];
        p.affect.stress = 0.1;
        p
    }

    fn perform(p: &Person, today: GameDate, stance: Stance, raw: &str) -> Performance {
        let who = Performer {
            person: p,
            bond: None,
            today,
            stance,
            passage: &Passage::default(),
        };
        plan(&who, raw, 7, false)
    }

    fn faces(perf: &Performance) -> Vec<Cue> {
        perf.marks()
            .filter(|m| !m.cue.passing())
            .map(|m| m.cue)
            .collect()
    }

    #[test]
    fn tags_and_stage_directions_name_faces_in_both_languages() {
        assert_eq!(Cue::parse("smile"), Some((Cue::Smile, 1.0)));
        assert_eq!(Cue::parse("Tersenyum tipis"), Some((Cue::Smile, 0.6)));
        assert_eq!(Cue::parse("tertawa lepas"), Some((Cue::Laugh, 1.25)));
        assert_eq!(Cue::parse("menghela napas"), Some((Cue::Sad, 1.0)));
        assert_eq!(
            Cue::parse("tersenyum malu-malu").map(|c| c.0),
            Some(Cue::Smile)
        );
        assert_eq!(Cue::parse("malu-malu").map(|c| c.0), Some(Cue::Shy));
        assert_eq!(Cue::parse("cemburu").map(|c| c.0), Some(Cue::Jealous));
        assert_eq!(Cue::parse("glares").map(|c| c.0), Some(Cue::Angry));
        assert_eq!(Cue::parse("looks at the river"), None);
        assert_eq!(
            Cue::parse("this is a whole sentence and not a face at all, really"),
            None
        );
        // Every key reads back as itself, and every name is its own.
        for cue in Cue::ALL {
            assert_eq!(Cue::parse(cue.key()).map(|c| c.0), Some(cue), "{cue:?}");
        }
        let keys: std::collections::BTreeSet<_> = Cue::ALL.iter().map(|c| c.key()).collect();
        assert_eq!(keys.len(), Cue::ALL.len());
    }

    #[test]
    fn tags_leave_the_words_and_an_unfinished_one_waits() {
        let s = split(
            "[smile] Ah, kamu datang! *menghela napas* Tapi [sad] anakku *sangat* sakit. [blah] *melihat ke sungai* (tersenyum) (dulu)",
            false,
        );
        let d = Draft::of(&s.pieces);
        let text: String = d.text.iter().collect();
        assert_eq!(text, "Ah, kamu datang! Tapi anakku sangat sakit. (dulu)");
        let cues: Vec<Cue> = d.marks.iter().map(|(_, m)| m.cue).collect();
        assert_eq!(cues, [Cue::Smile, Cue::Sad, Cue::Sad, Cue::Smile]);
        assert_eq!(d.marks[0].0, 0);
        assert_eq!(s.asides, ["melihat ke sungai"]);
        // While it arrives, half a tag is never shown.
        let live = Draft::of(&split("Ya, [sen", true).pieces);
        assert_eq!(live.text.iter().collect::<String>(), "Ya,");
        assert!(live.marks.is_empty());
        let done = Draft::of(&split("Ya, [sen", false).pieces);
        assert_eq!(done.text.iter().collect::<String>(), "Ya, [sen");
    }

    #[test]
    fn a_reply_keeps_its_words_and_opens_with_a_face() {
        let s = society();
        let p = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        let perf = perform(
            &p,
            s.date,
            Stance::Warm,
            "\"[smile] Selamat pagi, Kisanak.\"",
        );
        assert_eq!(perf.text(), "Selamat pagi, Kisanak.");
        assert_eq!(faces(&perf)[0], Cue::Smile);
        // No tags at all: the stance still shows from the first word.
        let plain = perform(&p, s.date, Stance::Irritated, "Sudah kubilang tadi.");
        assert_eq!(plain.text(), "Sudah kubilang tadi.");
        assert_eq!(faces(&plain)[0], Cue::Annoyed);
        for m in plain.marks().chain(perf.marks()) {
            assert!(m.strength > 0.0 && m.strength <= 1.0);
            assert!(m.pause >= 0.0);
        }
    }

    #[test]
    fn faces_change_with_the_words_when_the_voice_gives_none() {
        let s = society();
        let p = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        let perf = perform(
            &p,
            s.date,
            Stance::Polite,
            "Terima kasih banyak, Kisanak. Tapi aku takut banjir datang lagi.",
        );
        // Thanks, then fear; with no fear felt yet it is worry, not terror.
        assert_eq!(faces(&perf), [Cue::Grateful, Cue::Worried]);
        // The change waits a beat at the sentence, so it can be seen.
        let worried = perf.marks().find(|m| m.cue == Cue::Worried).unwrap();
        assert!(worried.pause > 0.1 && worried.pause < 0.3);
    }

    #[test]
    fn a_face_that_does_not_fit_the_person_is_turned_into_one_that_does() {
        let s = society();
        let p = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        let laugh = "[laugh] Itu lucu sekali.";
        assert_eq!(
            faces(&perform(&p, s.date, Stance::Warm, laugh))[0],
            Cue::Laugh
        );
        let mut grieving = p.clone();
        grieving.affect.emotions[Emotion::Grief as usize] = 0.9;
        assert_eq!(
            faces(&perform(&grieving, s.date, Stance::Warm, laugh))[0],
            Cue::Smile
        );
        // A stranger does not get a lover's face, nor a jealous one.
        let love = perform(&p, s.date, Stance::Warm, "[love] Senang bertemu denganmu.");
        assert_eq!(faces(&love)[0], Cue::Smile);
        let jealous = perform(&p, s.date, Stance::Polite, "[jealous] Oh, dia lagi.");
        assert_eq!(faces(&jealous)[0], Cue::Annoyed);
        // But someone in love may show it.
        let mut fond = p.clone();
        fond.affect.emotions[Emotion::Love as usize] = 0.7;
        let shown = perform(
            &fond,
            s.date,
            Stance::Warm,
            "[love] Senang bertemu denganmu.",
        );
        assert_eq!(faces(&shown)[0], Cue::Love);
    }

    #[test]
    fn a_voice_that_only_opens_with_a_face_still_changes_face_with_the_words() {
        let s = society();
        let p = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        // What the local voice tends to do: one calm tag, then talk.
        let perf = perform(
            &p,
            s.date,
            Stance::Polite,
            "[calm] Hujan deras seperti ini, aku khawatir sungai meluap. Juga banyak petani belum siap. Terima kasih sudah bertanya.",
        );
        assert_eq!(
            faces(&perf),
            [Cue::Worried, Cue::Grateful],
            "{}",
            perf.script()
        );
        // A face the voice did choose for a sentence is kept.
        let kept = perform(
            &p,
            s.date,
            Stance::Polite,
            "[smile] Pagi. [sad] Aku khawatir sekali.",
        );
        assert_eq!(faces(&kept), [Cue::Smile, Cue::Sad], "{}", kept.script());
        // "Thank you. But no": the courtesy, then the refusal's own face.
        let but = perform(
            &p,
            s.date,
            Stance::Defiant,
            "Terima kasih atas tawaranmu. Tapi aku tidak menerima bantuan dari orang asing.",
        );
        let cues = faces(&but);
        assert_eq!(cues, [Cue::Grateful, Cue::Determined], "{}", but.script());
        let worse = perform(
            &p,
            s.date,
            Stance::Polite,
            "Aku khawatir sungai meluap. Tapi lebih parah lagi, jalan ke pasar terputus.",
        );
        assert_eq!(faces(&worse), [Cue::Worried], "{}", worse.script());
        // Words with their endings still name the feeling.
        assert_eq!(
            spoken("Itu yang paling aku khawatirkan."),
            Some(Cue::Worried)
        );
        assert_eq!(spoken("Kekhawatiranku besar."), Some(Cue::Worried));
        assert_eq!(spoken("Sakitnya belum hilang."), Some(Cue::Worried));
        assert_eq!(stem("makan"), "makan", "too short to be an ending");
    }

    #[test]
    fn a_reply_can_change_face_and_stop_to_think_in_the_middle() {
        let s = society();
        let p = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        let perf = perform(
            &p,
            s.date,
            Stance::Warm,
            "[smile] Wah, kamu datang juga. [think] Soal itu... [sad] anakku masih sakit.",
        );
        assert_eq!(
            perf.text(),
            "Wah, kamu datang juga. Soal itu... anakku masih sakit."
        );
        let cues: Vec<Cue> = perf.marks().map(|m| m.cue).collect();
        assert!(cues.starts_with(&[Cue::Smile]));
        assert!(cues.contains(&Cue::Think) && cues.contains(&Cue::Sad));
        let think = perf.marks().find(|m| m.cue == Cue::Think).unwrap();
        assert!(think.pause >= 0.25, "{}", perf.script());
        // The voice's tags are kept where it put them.
        let words: Vec<&str> = perf
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Words(w) => Some(w.as_str()),
                Piece::Mark(_) => None,
            })
            .collect();
        assert_eq!(words[0], "Wah, kamu datang juga. ");
    }

    #[test]
    fn the_slow_stop_to_think_longer_than_the_sharp() {
        let s = society();
        let living: Vec<&Person> = s.people.iter().filter(|p| p.alive()).collect();
        let by = |p: &&Person| wits::quickness(p, s.date);
        let slow = calm(
            (*living
                .iter()
                .min_by(|a, b| by(a).total_cmp(&by(b)))
                .unwrap())
            .clone(),
        );
        let sharp = calm(
            (*living
                .iter()
                .max_by(|a, b| by(a).total_cmp(&by(b)))
                .unwrap())
            .clone(),
        );
        let line = "Hmm, mungkin besok saja kita ke pasar, kalau hujan sudah reda.";
        let pause = |p: &Person| {
            perform(p, s.date, Stance::Polite, line)
                .marks()
                .filter(|m| m.cue == Cue::Think)
                .map(|m| m.pause)
                .sum::<f32>()
        };
        assert!(
            pause(&slow) > pause(&sharp) + 0.3,
            "{} vs {}",
            pause(&slow),
            pause(&sharp)
        );
        // However long, a reply never stalls for long.
        for p in &living {
            let total = perform(p, s.date, Stance::Polite, line).pauses();
            assert!(total <= MOST_PAUSE_SLOW + 0.01, "{total}");
        }
    }

    #[test]
    fn yes_nods_and_no_shakes_the_head() {
        let s = society();
        let p = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        let yes = perform(&p, s.date, Stance::Agreeable, "Ya, tentu saja.");
        assert!(yes.marks().any(|m| m.cue == Cue::Nod));
        let no = perform(&p, s.date, Stance::Polite, "Tidak, aku tidak mau.");
        assert!(no.marks().any(|m| m.cue == Cue::Shake));
        assert!(!no.marks().any(|m| m.cue == Cue::Nod));
    }

    #[test]
    fn the_open_book_shows_more_than_the_closed_one() {
        let s = society();
        let mut open = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        open.psyche.formed = false;
        let mut closed = open.clone();
        open.traits.extraversion = 0.95;
        open.traits.emotionality = 0.9;
        open.traits.conscientiousness = 0.2;
        closed.traits.extraversion = 0.05;
        closed.traits.emotionality = 0.1;
        closed.traits.conscientiousness = 0.95;
        assert!(expressiveness(&open) > expressiveness(&closed) + 0.4);
        let smile = |p: &Person| {
            perform(p, s.date, Stance::Warm, "[smile] Halo.")
                .marks()
                .find(|m| m.cue == Cue::Smile)
                .unwrap()
                .strength
        };
        assert!(smile(&open) > smile(&closed) + 0.2);
    }

    #[test]
    fn planning_is_repeatable_and_holds_still_as_the_reply_arrives() {
        let s = society();
        let p = calm(s.people.iter().find(|p| p.alive()).unwrap().clone());
        let who = Performer {
            person: &p,
            bond: None,
            today: s.date,
            stance: Stance::Warm,
            passage: &Passage::default(),
        };
        let whole =
            "[smile] Ah, kamu. [laugh] Lucu sekali! [think] Tapi... [worried] hujan belum reda.";
        assert_eq!(plan(&who, whole, 3, false), plan(&who, whole, 3, false));
        let done = plan(&who, whole, 3, false);
        let text = done.text();
        let mut seen = 0;
        for cut in (0..whole.len()).filter(|&i| whole.is_char_boundary(i)) {
            let part = plan(&who, &whole[..cut], 3, true);
            let said = part.text();
            assert!(
                text.starts_with(&said),
                "{said:?} is not how {text:?} begins"
            );
            assert!(said.chars().count() >= seen || said.is_empty());
            seen = seen.max(said.chars().count());
            assert!(!said.contains('['));
        }
        assert!(
            done.marks()
                .filter(|m| m.voiced && !m.cue.passing())
                .count()
                <= MOST_CUES
        );
    }
}
