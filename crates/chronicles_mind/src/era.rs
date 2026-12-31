//! Real-world eras. Each era fixes what people can know, how they pay,
//! who judges disputes and how they speak.
use crate::lang::{Bi, Lang, stem_id};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Era {
    Paleolithic,
    Neolithic,
    BronzeAge,
    IronAge,
    AxialAge,
    Classical,
    Medieval,
    Renaissance,
    Industrial,
    Modern,
}

/// The three ages the game is played in. Every [`Era`] belongs to one of them:
/// it says which look things have and which eras are offered for a new world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Age {
    #[default]
    Stone,
    Classical,
    Medieval,
}

impl Age {
    pub const ALL: [Age; 3] = [Age::Stone, Age::Classical, Age::Medieval];

    /// The era a new world of this age starts in.
    pub fn era(self) -> Era {
        match self {
            Age::Stone => Era::Paleolithic,
            Age::Classical => Era::Classical,
            Age::Medieval => Era::Medieval,
        }
    }

    pub fn name(self) -> Bi {
        match self {
            Age::Stone => Bi::new("Stone Age", "Zaman Batu"),
            _ => self.era().name(),
        }
    }
}

/// How value changes hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Currency {
    /// Sharing and gift debts; no prices.
    Gift,
    /// Grain, cattle or shells as measures of value.
    Commodity,
    /// Weighed silver or struck coins.
    Coin,
    /// Coins plus bills of exchange and bank notes.
    Paper,
    /// Bank money, wages by transfer.
    Fiat,
}

/// Who a wronged person can turn to instead of taking revenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Justice {
    ElderCircle,
    ChiefJudgment,
    TempleLaw,
    RoyalCourt,
    Magistrate,
    PoliceAndCourts,
}

impl Era {
    pub const ALL: [Era; 10] = [
        Era::Paleolithic,
        Era::Neolithic,
        Era::BronzeAge,
        Era::IronAge,
        Era::AxialAge,
        Era::Classical,
        Era::Medieval,
        Era::Renaissance,
        Era::Industrial,
        Era::Modern,
    ];

    /// The age this era is played as. The eras between them stay in the world:
    /// older saves and `--era` still know all ten.
    pub fn age(self) -> Age {
        match self {
            Era::Paleolithic | Era::Neolithic => Age::Stone,
            Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical => Age::Classical,
            Era::Medieval | Era::Renaissance | Era::Industrial | Era::Modern => Age::Medieval,
        }
    }

    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> Bi {
        match self {
            Era::Paleolithic => Bi::new("Paleolithic", "Paleolitikum"),
            Era::Neolithic => Bi::new("Neolithic", "Neolitikum"),
            Era::BronzeAge => Bi::new("Bronze Age", "Zaman Perunggu"),
            Era::IronAge => Bi::new("Iron Age", "Zaman Besi"),
            Era::AxialAge => Bi::new("Axial Age", "Zaman Aksial"),
            Era::Classical => Bi::new("Classical Antiquity", "Zaman Klasik"),
            Era::Medieval => Bi::new("Middle Ages", "Abad Pertengahan"),
            Era::Renaissance => Bi::new("Renaissance", "Zaman Renaisans"),
            Era::Industrial => Bi::new("Industrial Age", "Zaman Industri"),
            Era::Modern => Bi::new("Modern Age", "Zaman Modern"),
        }
    }

    /// Typical calendar year used to anchor generated histories.
    pub fn anchor_year(self) -> i64 {
        match self {
            Era::Paleolithic => -20_000,
            Era::Neolithic => -6_000,
            Era::BronzeAge => -2_000,
            Era::IronAge => -900,
            Era::AxialAge => -500,
            Era::Classical => 150,
            Era::Medieval => 1250,
            Era::Renaissance => 1520,
            Era::Industrial => 1860,
            Era::Modern => 2025,
        }
    }

    pub fn currency(self) -> Currency {
        match self {
            Era::Paleolithic => Currency::Gift,
            Era::Neolithic | Era::BronzeAge => Currency::Commodity,
            Era::IronAge | Era::AxialAge | Era::Classical | Era::Medieval => Currency::Coin,
            Era::Renaissance | Era::Industrial => Currency::Paper,
            Era::Modern => Currency::Fiat,
        }
    }

    /// Name of one unit of value in speech.
    pub fn money(self) -> Bi {
        match self {
            Era::Paleolithic => Bi::new("shares of meat", "bagian daging"),
            Era::Neolithic => Bi::new("baskets of grain", "keranjang gabah"),
            Era::BronzeAge => Bi::new("silver pieces", "keping perak"),
            Era::IronAge | Era::AxialAge => Bi::new("coins", "keping uang"),
            Era::Classical => Bi::new("silver coins", "koin perak"),
            Era::Medieval => Bi::new("pennies", "kepeng"),
            Era::Renaissance => Bi::new("ducats", "dukat"),
            Era::Industrial => Bi::new("shillings", "gulden"),
            Era::Modern => Bi::new("dollars", "rupiah"),
        }
    }

    pub fn justice(self) -> Justice {
        match self {
            Era::Paleolithic => Justice::ElderCircle,
            Era::Neolithic => Justice::ChiefJudgment,
            Era::BronzeAge => Justice::TempleLaw,
            Era::IronAge | Era::AxialAge | Era::Medieval => Justice::RoyalCourt,
            Era::Classical | Era::Renaissance => Justice::Magistrate,
            Era::Industrial | Era::Modern => Justice::PoliceAndCourts,
        }
    }

    /// Whether formal honour duels are a recognised way to settle a grievance.
    pub fn duels_recognised(self) -> bool {
        matches!(
            self,
            Era::IronAge | Era::AxialAge | Era::Classical | Era::Medieval | Era::Renaissance
        )
    }

    /// Whether ordinary people can read and leave written records.
    pub fn writing(self) -> bool {
        self >= Era::BronzeAge
    }

    /// Style notes handed to a voice for this era, in English for the model.
    pub fn speech_guide(self) -> &'static str {
        match self {
            Era::Paleolithic => {
                "A small band of foragers. Speak in short, concrete sentences about game, weather, seasons, \
                 kin and spirits. No money, kings, writing, metal, farming or cities exist. Count on fingers, \
                 measure time in moons and seasons. Strangers are rare and frightening."
            }
            Era::Neolithic => {
                "An early farming village. Talk of fields, herds, granaries, pottery, the village headman and \
                 the ancestors. Grain is wealth. No writing, metal tools are unknown, cities are a rumour at most."
            }
            Era::BronzeAge => {
                "A temple-palace society with scribes, bronze tools and weighed silver. Speak with reverence of \
                 the gods and the king. Debts, harvest tribute and omens matter. Iron and coins do not exist yet."
            }
            Era::IronAge => {
                "Chiefdoms and young kingdoms with iron tools and first coins. Honour, kin and oaths are sacred. \
                 Raids and feuds are part of life. Formal address is owed to chiefs and priests."
            }
            Era::AxialAge => {
                "A time of sages and new teachings: philosophers, prophets and wandering ascetics question old \
                 rites. People argue about virtue, fate and the right way to live, while kings tax and wage war."
            }
            Era::Classical => {
                "Great empires and city-states with roads, law courts, coinage and written law. Citizens speak of \
                 magistrates, legions, markets and philosophy. Social rank shapes every greeting."
            }
            Era::Medieval => {
                "A feudal world of lords, vassals, guilds and devout faith. Commoners address nobles as 'my lord' \
                 or 'Paduka', speak humbly of themselves and swear by God or the gods. Gunpowder is a rare marvel, \
                 printing does not exist yet."
            }
            Era::Renaissance => {
                "Merchant cities, printed books, banking houses and the first ocean voyages. Courtiers speak with \
                 elaborate courtesy, merchants with shrewd politeness. Science is new and controversial."
            }
            Era::Industrial => {
                "Factories, railways, telegraphs and newspapers. Workers talk of wages, shifts, unions and rent; \
                 the gentry of manners and investments. Electricity is spreading; telephones are new."
            }
            Era::Modern => {
                "The present day with phones, the internet, cars, salaries and elections. Speech is casual among \
                 equals and polite with officials and elders. Use natural contemporary phrasing."
            }
        }
    }
}

/// A piece of technology or knowledge that marks when talk of it makes sense.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Technology {
    pub id: &'static str,
    pub since: Era,
    pub name: Bi,
    pub words: &'static [&'static str],
}

macro_rules! tech {
    ($id:literal, $era:ident, $en:literal, $idn:literal, [$($word:literal),*]) => {
        Technology { id: $id, since: Era::$era, name: Bi::new($en, $idn), words: &[$($word),*] }
    };
}

pub const TECHNOLOGIES: &[Technology] = &[
    tech!(
        "farming",
        Neolithic,
        "farming",
        "bercocok tanam",
        [
            "farm", "farming", "plough", "plow", "sawah", "bertani", "membajak"
        ]
    ),
    tech!(
        "pottery",
        Neolithic,
        "pottery",
        "gerabah",
        ["pottery", "gerabah", "tembikar"]
    ),
    tech!(
        "bronze",
        BronzeAge,
        "bronze",
        "perunggu",
        ["bronze", "perunggu"]
    ),
    tech!(
        "writing",
        BronzeAge,
        "writing",
        "tulisan",
        [
            "write", "writing", "letter", "book", "menulis", "tulisan", "surat", "buku", "prasasti"
        ]
    ),
    tech!(
        "wheel",
        BronzeAge,
        "the wheel",
        "roda",
        ["wheel", "cart", "chariot", "roda", "gerobak", "kereta"]
    ),
    tech!(
        "iron",
        IronAge,
        "iron",
        "besi",
        ["iron", "steel", "besi", "baja"]
    ),
    tech!(
        "coins",
        IronAge,
        "coins",
        "uang logam",
        ["coin", "coins", "koin", "uang"]
    ),
    tech!("paper", Classical, "paper", "kertas", ["paper", "kertas"]),
    tech!(
        "gunpowder",
        Medieval,
        "gunpowder",
        "mesiu",
        ["gunpowder", "cannon", "mesiu", "meriam"]
    ),
    tech!(
        "printing",
        Renaissance,
        "the printing press",
        "mesin cetak",
        ["printing", "printed", "newspaper", "cetak", "koran"]
    ),
    tech!(
        "firearm",
        Renaissance,
        "firearms",
        "senjata api",
        [
            "gun", "guns", "musket", "rifle", "pistol", "senapan", "bedil", "pistol"
        ]
    ),
    tech!(
        "telescope",
        Renaissance,
        "the telescope",
        "teleskop",
        ["telescope", "teleskop", "teropong"]
    ),
    tech!(
        "steam",
        Industrial,
        "steam engines",
        "mesin uap",
        ["steam", "engine", "uap", "mesin"]
    ),
    tech!(
        "railway",
        Industrial,
        "railways",
        "kereta api",
        ["train", "railway", "locomotive", "lokomotif"]
    ),
    tech!(
        "telegraph",
        Industrial,
        "the telegraph",
        "telegraf",
        ["telegraph", "telegram", "telegraf"]
    ),
    tech!(
        "factory",
        Industrial,
        "factories",
        "pabrik",
        ["factory", "factories", "pabrik"]
    ),
    tech!(
        "electricity",
        Industrial,
        "electricity",
        "listrik",
        ["electricity", "electric", "listrik", "lampu"]
    ),
    tech!(
        "telephone",
        Industrial,
        "the telephone",
        "telepon",
        ["telephone", "telepon"]
    ),
    tech!(
        "car",
        Modern,
        "cars",
        "mobil",
        ["car", "cars", "automobile", "mobil", "motor"]
    ),
    tech!(
        "aircraft",
        Modern,
        "aircraft",
        "pesawat",
        ["airplane", "aeroplane", "plane", "pesawat"]
    ),
    tech!(
        "radio",
        Modern,
        "radio and television",
        "radio dan televisi",
        ["radio", "television", "tv", "televisi"]
    ),
    tech!(
        "computer",
        Modern,
        "computers",
        "komputer",
        ["computer", "laptop", "komputer"]
    ),
    tech!(
        "internet",
        Modern,
        "the internet",
        "internet",
        ["internet", "online", "website", "email", "wifi", "medsos"]
    ),
    tech!(
        "phone",
        Modern,
        "mobile phones",
        "ponsel",
        [
            "phone",
            "smartphone",
            "cellphone",
            "hp",
            "ponsel",
            "handphone",
            "whatsapp"
        ]
    ),
    tech!(
        "nuclear",
        Modern,
        "nuclear power",
        "nuklir",
        ["nuclear", "atomic", "nuklir", "atom"]
    ),
];

/// Technologies a speaker mentions that do not yet exist in `era`, earliest first.
pub fn anachronisms(tokens: &[String], era: Era) -> Vec<&'static Technology> {
    let mut found: Vec<&'static Technology> = TECHNOLOGIES
        .iter()
        .filter(|tech| tech.since > era)
        .filter(|tech| {
            tokens
                .iter()
                .any(|t| tech.words.contains(&t.as_str()) || tech.words.contains(&stem_id(t)))
        })
        .collect();
    found.sort_by_key(|tech| (tech.since, tech.id));
    found.dedup_by_key(|tech| tech.id);
    found
}

/// Short human description of how far ahead a technology is.
pub fn distance_words(tech: &Technology, era: Era, lang: Lang) -> &'static str {
    match tech.since.index().saturating_sub(era.index()) {
        0 | 1 => lang.pick("strange and new", "aneh dan baru"),
        2 | 3 => lang.pick("unheard of", "belum pernah terdengar"),
        _ => lang.pick("like sorcery", "seperti sihir"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::tokenize;

    #[test]
    fn three_ages_are_played_and_no_era_is_lost() {
        for age in Age::ALL {
            assert_eq!(age.era().age(), age);
        }
        assert!(Era::ALL.windows(2).all(|w| w[0].age() <= w[1].age()));
    }

    #[test]
    fn eras_are_ordered_and_anachronisms_are_relative() {
        assert!(Era::Paleolithic < Era::Modern);
        let tokens = tokenize("I will call you on my phone, or send a telegram by train");
        let medieval: Vec<_> = anachronisms(&tokens, Era::Medieval)
            .iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(medieval, ["railway", "telegraph", "phone"]);
        assert!(anachronisms(&tokens, Era::Modern).is_empty());
        let id = tokenize("Aku punya ponsel dan mobil");
        assert_eq!(anachronisms(&id, Era::IronAge).len(), 2);
        assert_eq!(Era::Paleolithic.currency(), Currency::Gift);
        assert_eq!(Era::Modern.money().get(Lang::Id), "rupiah");
    }
}
