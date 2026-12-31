//! Cultures and faiths of the real-world ruleset. The six peoples and five
//! folk faiths come from the legacy Godot ruleset; later faiths appear with
//! the eras that historically produced universal teachings. All names are
//! in-world inventions so no living tradition is caricatured.
use crate::era::Era;
use crate::lang::{Bi, Lang};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CultureKey {
    BlueWave,
    JungleRoots,
    FirePeak,
    RiverCurrent,
    WindPlains,
    NorthernMist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FaithKey {
    Ancestors,
    ForestSpirits,
    DeepSea,
    HolyMountain,
    SkyAndSun,
    /// A contemplative teaching of the Axial Age.
    QuietHeart,
    /// A universal faith in one god, from Classical times on.
    OneLight,
    /// No religious practice; appears with the Industrial Age.
    Unbelief,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FaithForm {
    AncestorWorship,
    Animism,
    NatureWorship,
    Polytheism,
    Contemplative,
    Monotheism,
    Secular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Inheritance {
    /// Eldest child takes the house and its standing.
    Eldest,
    /// Property is divided among all children.
    Divided,
    /// Property passes through the mother's line.
    MothersLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Residence {
    /// The couple lives with the husband's family.
    HusbandsKin,
    /// The couple lives with the wife's family.
    WifesKin,
    /// The couple sets up a new household.
    NewHome,
}

/// A taboo: a way of speaking that offends in a given situation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taboo {
    pub when: TabooWhen,
    pub severity: f32,
    pub note: Bi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabooWhen {
    JokingWithMourner,
    ShamingInPublic,
    RudeToElder,
    CommandingInPublic,
    MockPraise,
}

pub struct Culture {
    pub key: CultureKey,
    pub name: Bi,
    pub people: Bi,
    pub about: Bi,
    /// Neutral politeness between equals, 0 casual to 1 formal.
    pub base_register: f32,
    /// How strongly a rank gap demands formal speech.
    pub deference: f32,
    pub conservatism: f32,
    /// How openly feelings are shown.
    pub expressiveness: f32,
    /// How much negative feeling is hidden behind a calm face.
    pub mask_negative: f32,
    /// Weight of face and family honour.
    pub honor: f32,
    /// How acceptable personal violence is to settle a wrong.
    pub violence_legitimacy: f32,
    /// Family and clan before the individual.
    pub collectivism: f32,
    pub hospitality: f32,
    /// Weight of the parents' voice in choosing a spouse.
    pub arranged_marriage: f32,
    pub residence: Residence,
    pub inheritance: Inheritance,
    pub taboos: &'static [Taboo],
    pub faiths: &'static [(FaithKey, u32)],
    pub male_names: &'static [&'static str],
    pub female_names: &'static [&'static str],
    pub house_words: &'static [&'static str],
    pub material: Bi,
}

const GRIEF_JOKE: Taboo = Taboo {
    when: TabooWhen::JokingWithMourner,
    severity: 0.8,
    note: Bi::new(
        "joking in front of someone who is grieving",
        "bercanda di depan orang yang sedang berduka",
    ),
};

pub const CULTURES: &[Culture] = &[
    Culture {
        key: CultureKey::BlueWave,
        name: Bi::new("Blue Wave", "Ombak Biru"),
        people: Bi::new("the Blue Wave people", "orang Ombak Biru"),
        about: Bi::new(
            "Sailors and fishers of the coasts and islands. The sea is a road, not a border.",
            "Pelaut dan nelayan pesisir dan kepulauan. Laut adalah jalan, bukan batas.",
        ),
        base_register: 0.3,
        deference: 0.6,
        conservatism: 0.35,
        expressiveness: 1.15,
        mask_negative: 0.15,
        honor: 0.45,
        violence_legitimacy: 0.35,
        collectivism: 0.55,
        hospitality: 0.85,
        arranged_marriage: 0.35,
        residence: Residence::WifesKin,
        inheritance: Inheritance::Divided,
        taboos: &[
            GRIEF_JOKE,
            Taboo {
                when: TabooWhen::ShamingInPublic,
                severity: 0.5,
                note: Bi::new(
                    "shaming someone in front of fellow sailors",
                    "mempermalukan orang di depan sesama pelaut",
                ),
            },
        ],
        faiths: &[(FaithKey::DeepSea, 4), (FaithKey::Ancestors, 1)],
        male_names: &[
            "Oliver", "Finn", "Harvey", "Declan", "Rowan", "Callum", "Ewan", "Nathan", "Connor",
            "Lewis", "Owen", "Marcus", "Elliot", "Adrian", "Dylan", "Ronan", "Gavin", "Trevor",
            "Colin", "Murray", "Angus", "Desmond", "Keiran", "Lachlan",
        ],
        female_names: &[
            "Isla", "Marina", "Fiona", "Erin", "Nerissa", "Sabrina", "Moira", "Coralie",
            "Bridget", "Caitlin", "Maeve", "Shannon", "Tessa", "Keira", "Nadine", "Morgan",
            "Delphine", "Lorna", "Ailsa", "Imogen", "Rhiannon", "Sinead", "Bronwyn", "Maren",
        ],
        house_words: &["Harrington", "Whitby", "Penrose", "Seaton", "Drake", "Fairfax"],
        material: Bi::new(
            "timber and palm thatch raised on stilts above the tide",
            "kayu dan atap nipah di atas tiang, di atas pasang laut",
        ),
    },
    Culture {
        key: CultureKey::JungleRoots,
        name: Bi::new("Jungle Roots", "Akar Rimba"),
        people: Bi::new("the Jungle Roots people", "orang Akar Rimba"),
        about: Bi::new(
            "Hunters and foragers of the deep forest. They know every track and every tree spirit.",
            "Pemburu dan peramu hutan dalam. Mereka kenal setiap jejak dan setiap roh pohon.",
        ),
        base_register: 0.4,
        deference: 0.8,
        conservatism: 0.55,
        expressiveness: 0.95,
        mask_negative: 0.3,
        honor: 0.5,
        violence_legitimacy: 0.3,
        collectivism: 0.75,
        hospitality: 0.6,
        arranged_marriage: 0.55,
        residence: Residence::WifesKin,
        inheritance: Inheritance::MothersLine,
        taboos: &[
            GRIEF_JOKE,
            Taboo {
                when: TabooWhen::RudeToElder,
                severity: 0.7,
                note: Bi::new(
                    "speaking rudely to the forest elders",
                    "berbicara kasar kepada tetua hutan",
                ),
            },
        ],
        faiths: &[(FaithKey::ForestSpirits, 4), (FaithKey::Ancestors, 1)],
        male_names: &[
            "Ethan", "Silas", "Jasper", "Logan", "Tristan", "Hunter", "Robin", "Sylvester",
            "Wesley", "Gareth", "Emrys", "Landon", "Bryce", "Leighton", "Ashton", "Linden",
            "Corwin", "Everett", "Alaric", "Merrick", "Percival", "Theodore", "Hayden", "Griffin",
        ],
        female_names: &[
            "Sylvia", "Willow", "Hazel", "Olivia", "Linnea", "Rosalind", "Bryony", "Juniper",
            "Aurelia", "Ophelia", "Eloise", "Laurel", "Beatrix", "Cecily", "Gwendolyn", "Tabitha",
            "Rowena", "Elowen", "Marigold", "Flora", "Daphne", "Phoebe", "Guinevere", "Miranda",
        ],
        house_words: &["Ashford", "Thornton", "Oakley", "Hawthorne", "Underwood", "Greenwood"],
        material: Bi::new(
            "bamboo and rattan on posts under broad leaf roofs",
            "bambu dan rotan di atas tiang beratap daun lebar",
        ),
    },
    Culture {
        key: CultureKey::FirePeak,
        name: Bi::new("Fire Peak", "Puncak Api"),
        people: Bi::new("the Fire Peak people", "orang Puncak Api"),
        about: Bi::new(
            "Dwellers of volcano slopes and highlands. Hard, patient, and loyal to their mountain.",
            "Penghuni lereng gunung api dan dataran tinggi. Keras, sabar, dan setia pada gunungnya.",
        ),
        base_register: 0.55,
        deference: 1.0,
        conservatism: 0.7,
        expressiveness: 0.8,
        mask_negative: 0.45,
        honor: 0.8,
        violence_legitimacy: 0.45,
        collectivism: 0.7,
        hospitality: 0.5,
        arranged_marriage: 0.7,
        residence: Residence::HusbandsKin,
        inheritance: Inheritance::Eldest,
        taboos: &[
            GRIEF_JOKE,
            Taboo {
                when: TabooWhen::RudeToElder,
                severity: 0.7,
                note: Bi::new(
                    "speaking carelessly to a mountain elder",
                    "berbicara sembarangan kepada tetua gunung",
                ),
            },
            Taboo {
                when: TabooWhen::MockPraise,
                severity: 0.6,
                note: Bi::new(
                    "praise given as a joke is taken as mockery",
                    "pujian yang dijadikan candaan dianggap ejekan",
                ),
            },
        ],
        faiths: &[(FaithKey::HolyMountain, 4), (FaithKey::Ancestors, 1)],
        male_names: &[
            "Lorenzo", "Matteo", "Stefan", "Lukas", "Dominic", "Leonardo", "Sebastian", "Conrad",
            "Friedrich", "Emilio", "Vincent", "Raphael", "Maximilian", "Anton", "Klaus",
            "Marcello", "Fabian", "Ulrich", "Tobias", "Bernhard", "Giovanni", "Rainer",
            "Dietrich", "Alessandro",
        ],
        female_names: &[
            "Bianca", "Lucia", "Heidi", "Greta", "Isabella", "Chiara", "Serafina", "Annika",
            "Valentina", "Ingrid", "Francesca", "Klara", "Sophia", "Leonie", "Carlotta",
            "Mathilda", "Elisa", "Romina", "Viviana", "Johanna", "Giulia", "Teresa", "Liesel",
            "Beatrice",
        ],
        house_words: &["Bergmann", "Steiner", "Montague", "Falkner", "Rossi", "Hohenberg"],
        material: Bi::new(
            "stone footings with steep thatched roofs against the cold",
            "pondasi batu dengan atap ijuk curam menahan dingin",
        ),
    },
    Culture {
        key: CultureKey::RiverCurrent,
        name: Bi::new("River Current", "Arus Sungai"),
        people: Bi::new("the River Current people", "orang Arus Sungai"),
        about: Bi::new(
            "Farmers and boat-folk on the banks of great rivers. The flood is both a blessing and a trial.",
            "Petani dan orang perahu di tepi sungai besar. Banjir adalah berkah sekaligus ujian.",
        ),
        base_register: 0.5,
        deference: 0.9,
        conservatism: 0.6,
        expressiveness: 0.9,
        mask_negative: 0.45,
        honor: 0.6,
        violence_legitimacy: 0.25,
        collectivism: 0.8,
        hospitality: 0.7,
        arranged_marriage: 0.65,
        residence: Residence::HusbandsKin,
        inheritance: Inheritance::Divided,
        taboos: &[
            GRIEF_JOKE,
            Taboo {
                when: TabooWhen::CommandingInPublic,
                severity: 0.5,
                note: Bi::new(
                    "ordering people about in public",
                    "memerintah-merintah orang di depan umum",
                ),
            },
        ],
        faiths: &[(FaithKey::DeepSea, 4), (FaithKey::Ancestors, 1)],
        male_names: &[
            "Arthur", "William", "Henry", "Edward", "Julian", "Benjamin", "Samuel", "Charles",
            "Thomas", "George", "Frederick", "Louis", "Gabriel", "Etienne", "Laurent", "Philippe",
            "Nicholas", "Daniel", "Christopher", "Alexander", "Jonathan", "Edmund", "Simon",
            "Gregory",
        ],
        female_names: &[
            "Emma", "Charlotte", "Eleanor", "Amelia", "Lucy", "Alice", "Juliette", "Camille",
            "Madeleine", "Elizabeth", "Catherine", "Margaret", "Emily", "Abigail", "Sophie",
            "Genevieve", "Clarissa", "Harriet", "Josephine", "Penelope", "Victoria", "Evelyn",
            "Annabelle", "Rebecca",
        ],
        house_words: &["Bradford", "Ellington", "Rivers", "Beaumont", "Wakefield", "Langley"],
        material: Bi::new(
            "mud brick and timber on raised earth above the flood line",
            "bata lumpur dan kayu di atas gundukan tanah di atas garis banjir",
        ),
    },
    Culture {
        key: CultureKey::WindPlains,
        name: Bi::new("Wind Plains", "Padang Angin"),
        people: Bi::new("the Wind Plains people", "orang Padang Angin"),
        about: Bi::new(
            "Wanderers of the grasslands and dry country. They move with the rains and the herds.",
            "Pengembara padang rumput dan tanah kering. Mereka berpindah mengikuti hujan dan ternak.",
        ),
        base_register: 0.25,
        deference: 0.5,
        conservatism: 0.3,
        expressiveness: 1.2,
        mask_negative: 0.1,
        honor: 0.85,
        violence_legitimacy: 0.6,
        collectivism: 0.65,
        hospitality: 0.95,
        arranged_marriage: 0.5,
        residence: Residence::HusbandsKin,
        inheritance: Inheritance::Divided,
        taboos: &[GRIEF_JOKE],
        faiths: &[(FaithKey::SkyAndSun, 4), (FaithKey::ForestSpirits, 1)],
        male_names: &[
            "Wyatt", "Austin", "Mason", "Carter", "Dallas", "Garrett", "Jackson", "Tyler", "Cody",
            "Travis", "Nikolai", "Viktor", "Roman", "Milan", "Damian", "Andrei", "Casper",
            "Marek", "Leon", "Oscar", "Hector", "Rhett", "Weston", "Quentin",
        ],
        female_names: &[
            "Natalie", "Savannah", "Vanessa", "Jessica", "Hannah", "Audrey", "Katarina", "Nadia",
            "Irina", "Milena", "Anastasia", "Tatiana", "Mila", "Sabina", "Daniela", "Rosalie",
            "Felicity", "Adriana", "Jocelyn", "Stephanie", "Veronica", "Cassandra", "Delaney",
            "Marissa",
        ],
        house_words: &["Holloway", "Sterling", "Caldwell", "Kowalski", "Petrov", "Ryder"],
        material: Bi::new(
            "felt and hide stretched over wooden frames that can be packed in a morning",
            "kain kempa dan kulit di atas rangka kayu yang bisa dibongkar dalam satu pagi",
        ),
    },
    Culture {
        key: CultureKey::NorthernMist,
        name: Bi::new("Northern Mist", "Kabut Utara"),
        people: Bi::new("the Northern Mist people", "orang Kabut Utara"),
        about: Bi::new(
            "Dwellers of the cold forests and frozen lands. Enduring is the highest virtue.",
            "Penghuni hutan dingin dan tanah beku. Ketabahan adalah kebajikan tertinggi.",
        ),
        base_register: 0.5,
        deference: 0.85,
        conservatism: 0.65,
        expressiveness: 0.75,
        mask_negative: 0.4,
        honor: 0.7,
        violence_legitimacy: 0.5,
        collectivism: 0.6,
        hospitality: 0.75,
        arranged_marriage: 0.45,
        residence: Residence::NewHome,
        inheritance: Inheritance::Eldest,
        taboos: &[
            GRIEF_JOKE,
            Taboo {
                when: TabooWhen::RudeToElder,
                severity: 0.6,
                note: Bi::new(
                    "joking while an elder is speaking",
                    "bercanda saat tetua sedang berbicara",
                ),
            },
        ],
        faiths: &[(FaithKey::Ancestors, 3), (FaithKey::SkyAndSun, 2)],
        male_names: &[
            "Erik", "Bjorn", "Leif", "Magnus", "Soren", "Gunnar", "Henrik", "Anders", "Sven",
            "Torsten", "Axel", "Lars", "Oskar", "Harald", "Nils", "Mikkel", "Ragnar", "Sigurd",
            "Halvard", "Jorgen", "Rasmus", "Viggo", "Emil", "Kristoffer",
        ],
        female_names: &[
            "Astrid", "Freya", "Sigrid", "Elsa", "Helga", "Signe", "Solveig", "Britta", "Karin",
            "Liv", "Annelise", "Kirsten", "Thora", "Hedda", "Ragnhild", "Linnea", "Ebba",
            "Gudrun", "Matilda", "Saga", "Tove", "Frida", "Runa", "Ylva",
        ],
        house_words: &["Lindqvist", "Nordstrom", "Halvorsen", "Eriksen", "Bergstrom", "Dahl"],
        material: Bi::new(
            "thick logs and turf roofs around a central hearth",
            "kayu gelondong tebal dan atap rumput di sekeliling tungku tengah",
        ),
    },
];

/// The customs of somebody who was raised in none: in the middle of all that
/// people hold, with nothing that is sacred or forbidden.
pub static NO_PEOPLE: Culture = Culture {
    key: CultureKey::RiverCurrent,
    name: Bi::new("no culture", "tanpa kebudayaan"),
    people: Bi::new("a stranger of no people", "orang tanpa kebudayaan"),
    about: Bi::new(
        "Grew up among nobody, and has yet to learn how people live here.",
        "Tidak tumbuh di tengah siapa pun, dan belum tahu cara orang hidup di sini.",
    ),
    base_register: 0.4,
    deference: 0.4,
    conservatism: 0.3,
    expressiveness: 1.0,
    mask_negative: 0.3,
    honor: 0.4,
    violence_legitimacy: 0.35,
    collectivism: 0.4,
    hospitality: 0.5,
    arranged_marriage: 0.0,
    residence: Residence::NewHome,
    inheritance: Inheritance::Divided,
    taboos: &[],
    faiths: &[(FaithKey::Unbelief, 1)],
    // Only for the elders they never knew.
    male_names: &["Rowan", "Ash", "Finn", "Reed"],
    female_names: &["Wren", "Hazel", "Ivy", "Fern"],
    house_words: &["Nobody"],
    material: Bi::new("whatever is at hand", "apa pun yang ada"),
};

pub fn culture(key: CultureKey) -> &'static Culture {
    CULTURES
        .iter()
        .find(|c| c.key == key)
        .expect("every culture key has an entry")
}

/// Moral leanings of a faith, each in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tenets {
    /// Mercy is a duty; holding grudges is a sin.
    pub forgiveness: f32,
    /// A wrong must be repaid in kind.
    pub retribution: f32,
    pub charity: f32,
    pub kinship: f32,
    /// How much daily life is bound by rites.
    pub piety: f32,
    pub openness: f32,
    pub war: f32,
    /// Restraint in love and marriage.
    pub chastity: f32,
}

pub struct Faith {
    pub key: FaithKey,
    pub name: Bi,
    pub form: FaithForm,
    pub about: Bi,
    pub powers: Bi,
    pub tenets: Tenets,
    /// A rite day comes every this many days.
    pub rite_every: u32,
    pub sacred_place: Bi,
    pub clergy: Bi,
    pub oath: Bi,
    pub since: Era,
}

pub const FAITHS: &[Faith] = &[
    Faith {
        key: FaithKey::Ancestors,
        name: Bi::new("the Way of the Ancestors", "Jalan Leluhur"),
        form: FaithForm::AncestorWorship,
        about: Bi::new(
            "The spirits of the forebears watch over their descendants from behind standing stones and hearths.",
            "Roh para leluhur menjaga keturunannya dari balik batu tegak dan perapian.",
        ),
        powers: Bi::new(
            "the Ancestors, Nini Wangi and Aki Tuah",
            "para Leluhur, Nini Wangi dan Aki Tuah",
        ),
        tenets: Tenets {
            forgiveness: 0.45,
            retribution: 0.5,
            charity: 0.5,
            kinship: 0.95,
            piety: 0.6,
            openness: 0.35,
            war: 0.3,
            chastity: 0.5,
        },
        rite_every: 7,
        sacred_place: Bi::new(
            "the standing stones and the ancestor shrine",
            "batu tegak dan pundhen leluhur",
        ),
        clergy: Bi::new("the keeper of the stones", "juru kunci"),
        oath: Bi::new("by my grandmothers' bones", "demi tulang nenek moyangku"),
        since: Era::Paleolithic,
    },
    Faith {
        key: FaithKey::ForestSpirits,
        name: Bi::new("the Path of the Forest Spirits", "Jalan Roh Hutan"),
        form: FaithForm::Animism,
        about: Bi::new(
            "Every tree, stream and animal has a spirit. A hunter asks leave before taking.",
            "Setiap pohon, sungai dan hewan punya roh. Pemburu meminta izin sebelum mengambil.",
        ),
        powers: Bi::new(
            "the Forest Warden and Mother Deer",
            "Penjaga Hutan dan Ibu Rusa",
        ),
        tenets: Tenets {
            forgiveness: 0.55,
            retribution: 0.35,
            charity: 0.6,
            kinship: 0.7,
            piety: 0.5,
            openness: 0.7,
            war: 0.2,
            chastity: 0.3,
        },
        rite_every: 10,
        sacred_place: Bi::new("the sacred grove", "hutan keramat"),
        clergy: Bi::new("the spirit-speaker", "dukun"),
        oath: Bi::new("by the old tree", "demi pohon tua"),
        since: Era::Paleolithic,
    },
    Faith {
        key: FaithKey::DeepSea,
        name: Bi::new("Reverence of the Deep Sea", "Pemujaan Laut Dalam"),
        form: FaithForm::NatureWorship,
        about: Bi::new(
            "The waters give and take lives. Offerings are set adrift so that storms and floods stay away.",
            "Air memberi dan mengambil nyawa. Sesaji dihanyutkan agar badai dan banjir menjauh.",
        ),
        powers: Bi::new(
            "the Queen of the Waves and the Lord of the Reef",
            "Ratu Ombak dan Penguasa Karang",
        ),
        tenets: Tenets {
            forgiveness: 0.5,
            retribution: 0.45,
            charity: 0.55,
            kinship: 0.7,
            piety: 0.55,
            openness: 0.75,
            war: 0.3,
            chastity: 0.35,
        },
        rite_every: 14,
        sacred_place: Bi::new("the offering pier", "dermaga sesaji"),
        clergy: Bi::new("the tide-priest", "pawang laut"),
        oath: Bi::new("by the deep water", "demi air yang dalam"),
        since: Era::Paleolithic,
    },
    Faith {
        key: FaithKey::HolyMountain,
        name: Bi::new("the Teaching of the Holy Mountain", "Ajaran Gunung Suci"),
        form: FaithForm::NatureWorship,
        about: Bi::new(
            "The mountain is a stair to the sky. The fire at its peak is wrath and blessing at once.",
            "Gunung adalah tangga ke langit. Api di puncaknya adalah murka sekaligus berkah.",
        ),
        powers: Bi::new(
            "Hyang Giri and the Crater Goddess",
            "Hyang Giri dan Dewi Kawah",
        ),
        tenets: Tenets {
            forgiveness: 0.35,
            retribution: 0.6,
            charity: 0.45,
            kinship: 0.75,
            piety: 0.85,
            openness: 0.25,
            war: 0.45,
            chastity: 0.6,
        },
        rite_every: 7,
        sacred_place: Bi::new(
            "the terraced sanctuary on the slope",
            "punden berundak di lereng",
        ),
        clergy: Bi::new("the mountain priest", "resi gunung"),
        oath: Bi::new("by the mountain's fire", "demi api gunung"),
        since: Era::Paleolithic,
    },
    Faith {
        key: FaithKey::SkyAndSun,
        name: Bi::new("the Faith of Sky and Sun", "Iman Langit dan Matahari"),
        form: FaithForm::Polytheism,
        about: Bi::new(
            "The sun sees everything, and the wind carries its will across the plains.",
            "Matahari melihat segalanya, dan angin membawa kehendaknya melintasi padang.",
        ),
        powers: Bi::new(
            "Sol the Sun, Zephyr the Wanderer and the Rain Goddess",
            "Sol Sang Matahari, Zephyr Sang Pengembara dan Dewi Hujan",
        ),
        tenets: Tenets {
            forgiveness: 0.3,
            retribution: 0.7,
            charity: 0.45,
            kinship: 0.8,
            piety: 0.6,
            openness: 0.4,
            war: 0.75,
            chastity: 0.45,
        },
        rite_every: 7,
        sacred_place: Bi::new("the sun altar", "altar matahari"),
        clergy: Bi::new("the sun-seer", "peramal matahari"),
        oath: Bi::new("under the eye of the sun", "di bawah mata matahari"),
        since: Era::Paleolithic,
    },
    Faith {
        key: FaithKey::QuietHeart,
        name: Bi::new("the Teaching of the Quiet Heart", "Ajaran Hati Hening"),
        form: FaithForm::Contemplative,
        about: Bi::new(
            "Craving and anger are fires that burn the one who holds them. Calm, compassion and right action free the heart.",
            "Nafsu dan amarah adalah api yang membakar pemiliknya. Ketenangan, welas asih dan laku benar membebaskan hati.",
        ),
        powers: Bi::new(
            "the teachers who woke before us",
            "para guru yang telah tercerahkan",
        ),
        tenets: Tenets {
            forgiveness: 0.9,
            retribution: 0.1,
            charity: 0.8,
            kinship: 0.5,
            piety: 0.55,
            openness: 0.7,
            war: 0.1,
            chastity: 0.6,
        },
        rite_every: 8,
        sacred_place: Bi::new(
            "the hermitage and its meditation hall",
            "pertapaan dan balai heningnya",
        ),
        clergy: Bi::new("the teacher", "guru"),
        oath: Bi::new("on my vow of right speech", "atas sumpah tutur benarku"),
        since: Era::AxialAge,
    },
    Faith {
        key: FaithKey::OneLight,
        name: Bi::new("the Faith of the One Light", "Iman Cahaya Tunggal"),
        form: FaithForm::Monotheism,
        about: Bi::new(
            "One maker of all things judges every soul. Charity, prayer and justice are owed to Him; vengeance belongs to Him alone.",
            "Satu pencipta segala sesuatu mengadili setiap jiwa. Sedekah, doa dan keadilan wajib bagi-Nya; pembalasan hanya milik-Nya.",
        ),
        powers: Bi::new("the One Light", "Sang Cahaya Tunggal"),
        tenets: Tenets {
            forgiveness: 0.7,
            retribution: 0.35,
            charity: 0.85,
            kinship: 0.65,
            piety: 0.8,
            openness: 0.35,
            war: 0.35,
            chastity: 0.85,
        },
        rite_every: 7,
        sacred_place: Bi::new("the house of prayer", "rumah ibadah"),
        clergy: Bi::new("the preacher", "pemuka agama"),
        oath: Bi::new("before the One Light", "demi Cahaya Tunggal"),
        since: Era::Classical,
    },
    Faith {
        key: FaithKey::Unbelief,
        name: Bi::new("no faith", "tanpa agama"),
        form: FaithForm::Secular,
        about: Bi::new(
            "Lives without rites, trusting reason, law and conscience.",
            "Hidup tanpa ritual, percaya pada nalar, hukum dan hati nurani.",
        ),
        powers: Bi::new(
            "nothing beyond this world",
            "tidak ada apa pun di luar dunia ini",
        ),
        tenets: Tenets {
            forgiveness: 0.5,
            retribution: 0.4,
            charity: 0.45,
            kinship: 0.5,
            piety: 0.0,
            openness: 0.8,
            war: 0.3,
            chastity: 0.2,
        },
        rite_every: 0,
        sacred_place: Bi::new("nowhere in particular", "tidak ada tempat khusus"),
        clergy: Bi::new("nobody", "tidak ada"),
        oath: Bi::new("on my honour", "demi kehormatanku"),
        since: Era::Industrial,
    },
];

pub fn faith(key: FaithKey) -> &'static Faith {
    FAITHS
        .iter()
        .find(|f| f.key == key)
        .expect("every faith key has an entry")
}

/// Faiths a person of `culture` may hold in `era`, with weights. Universal
/// teachings spread in the eras that produced them; unbelief grows late.
pub fn faith_weights(culture: &Culture, era: Era) -> Vec<(FaithKey, u32)> {
    let mut weights: Vec<(FaithKey, u32)> =
        culture.faiths.iter().map(|&(k, w)| (k, w * 3)).collect();
    if era >= Era::AxialAge {
        weights.push((
            FaithKey::QuietHeart,
            if era >= Era::Classical { 3 } else { 2 },
        ));
    }
    if era >= Era::Classical {
        let w = match era {
            Era::Classical => 2,
            Era::Medieval | Era::Renaissance => 7,
            _ => 6,
        };
        weights.push((FaithKey::OneLight, w));
    }
    if era >= Era::Industrial {
        weights.push((FaithKey::Unbelief, if era == Era::Modern { 6 } else { 1 }));
    }
    if era >= Era::Medieval {
        // Folk faiths survive as minority traditions.
        for entry in weights.iter_mut().take(culture.faiths.len()) {
            entry.1 = (entry.1 / 3).max(1);
        }
    }
    weights
}

/// Built environment of a people in an era: dwelling, sacred and civic places.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Architecture {
    pub dwelling: String,
    pub sacred: String,
    pub civic: String,
}

pub fn architecture(culture: &Culture, faith: &Faith, era: Era, lang: Lang) -> Architecture {
    let form = match era {
        Era::Paleolithic => Bi::new(
            "rock shelters and seasonal huts",
            "ceruk batu dan gubuk musiman",
        ),
        Era::Neolithic => Bi::new("village longhouses", "rumah panjang desa"),
        Era::BronzeAge => Bi::new(
            "walled compounds around a palace-temple",
            "kompleks berpagar di sekitar istana-kuil",
        ),
        Era::IronAge => Bi::new(
            "hill-fort houses behind palisades",
            "rumah benteng bukit di balik pagar kayu",
        ),
        Era::AxialAge => Bi::new(
            "town houses around a market square",
            "rumah kota di sekitar alun-alun pasar",
        ),
        Era::Classical => Bi::new(
            "courtyard houses along paved streets",
            "rumah berhalaman di sepanjang jalan berbatu",
        ),
        Era::Medieval => Bi::new(
            "crowded houses below a lord's keep",
            "rumah berdesakan di bawah benteng tuan tanah",
        ),
        Era::Renaissance => Bi::new(
            "merchant town houses with tiled roofs",
            "rumah saudagar beratap genteng",
        ),
        Era::Industrial => Bi::new(
            "brick row houses near the works",
            "rumah petak bata dekat pabrik",
        ),
        Era::Modern => Bi::new(
            "concrete houses and apartment blocks",
            "rumah beton dan blok apartemen",
        ),
    };
    let civic = match era {
        Era::Paleolithic => Bi::new(
            "the fire circle where the band meets",
            "lingkar api tempat kelompok berkumpul",
        ),
        Era::Neolithic => Bi::new(
            "the headman's house and the granary",
            "rumah kepala desa dan lumbung",
        ),
        Era::BronzeAge => Bi::new(
            "the palace storerooms and scribal court",
            "gudang istana dan balai juru tulis",
        ),
        Era::IronAge => Bi::new("the chief's hall", "balairung kepala suku"),
        Era::AxialAge => Bi::new(
            "the royal hall and the open teaching grounds",
            "balai raja dan tanah lapang tempat berguru",
        ),
        Era::Classical => Bi::new(
            "the forum, the law court and the baths",
            "forum, balai pengadilan dan pemandian",
        ),
        Era::Medieval => Bi::new(
            "the keep, the guild hall and the market cross",
            "benteng, balai serikat dan tugu pasar",
        ),
        Era::Renaissance => Bi::new(
            "the town hall, banks and printing shops",
            "balai kota, bank dan percetakan",
        ),
        Era::Industrial => Bi::new(
            "the mill, the railway station and the town hall",
            "pabrik, stasiun kereta dan balai kota",
        ),
        Era::Modern => Bi::new(
            "the municipal office, the school and the clinic",
            "kantor desa, sekolah dan puskesmas",
        ),
    };
    Architecture {
        dwelling: format!(
            "{} {} {}",
            form.get(lang),
            lang.pick("of", "dari"),
            culture.material.get(lang)
        ),
        sacred: faith.sacred_place.get(lang).to_owned(),
        civic: civic.get(lang).to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registries_are_complete_and_faiths_follow_history() {
        for c in CULTURES {
            assert_eq!(culture(c.key).key, c.key);
            assert!(!c.male_names.is_empty() && !c.female_names.is_empty());
        }
        let early = faith_weights(culture(CultureKey::FirePeak), Era::IronAge);
        assert!(early.iter().all(|(k, _)| faith(*k).since <= Era::IronAge));
        let modern = faith_weights(culture(CultureKey::FirePeak), Era::Modern);
        assert!(modern.iter().any(|(k, _)| *k == FaithKey::Unbelief));
        let home = architecture(
            culture(CultureKey::BlueWave),
            faith(FaithKey::DeepSea),
            Era::Medieval,
            Lang::Id,
        );
        assert!(home.dwelling.contains("nipah"));
    }
}
