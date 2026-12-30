//! What people wear, piece by piece: a ready set of clothes, and what is
//! changed about it. In the middle of every setting is what goes with the
//! set, their age and their rank, so that older saves look as they did.
use super::*;
use chronicles_mind::era::Era;

/// How many settings there were before these.
pub const HEADWEAR_COUNT: usize = 133;
pub const SLEEVES: usize = 133;
pub const SKIRT: usize = 134;
pub const OVER: usize = 135;
pub const PATTERN: usize = 136;
pub const BELT: usize = 137;
pub const JEWEL: usize = 138;
pub const CLOAK: usize = 139;

/// Ready sets of clothes to an age, for women and for men.
pub const SETS: usize = 12;
const SET_STOPS: usize = SETS + 1;
/// Which of them each place on the slider stands for. The first four are the
/// oldest, and lie where they always did.
const SET_AT: [usize; SET_STOPS] = [0, 4, 5, 1, 6, 7, SETS, 8, 9, 2, 10, 11, 3];

/// What is on the head, in the order of the slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hat {
    Bare,
    Headband,
    Flowers,
    Laurel,
    Feathers,
    Kerchief,
    Circlet,
    Tiara,
    Coif,
    Veil,
    Wimple,
    Hood,
    /// What they are entitled to.
    Rank,
    Turban,
    Felt,
    Beret,
    Straw,
    Broad,
    Crown,
    Fur,
    Antlers,
    Hennin,
    Mail,
    Kettle,
    Helmet,
}

pub const HATS: [(Hat, &str); 25] = [
    (Hat::Bare, "Bare"),
    (Hat::Headband, "Headband"),
    (Hat::Flowers, "Flower wreath"),
    (Hat::Laurel, "Laurel wreath"),
    (Hat::Feathers, "Feathers"),
    (Hat::Kerchief, "Kerchief"),
    (Hat::Circlet, "Circlet"),
    (Hat::Tiara, "Tiara"),
    (Hat::Coif, "Linen coif"),
    (Hat::Veil, "Veil"),
    (Hat::Wimple, "Wimple"),
    (Hat::Hood, "Hood"),
    (Hat::Rank, "By rank"),
    (Hat::Turban, "Turban"),
    (Hat::Felt, "Felt cap"),
    (Hat::Beret, "Flat cap"),
    (Hat::Straw, "Straw hat"),
    (Hat::Broad, "Broad hat"),
    (Hat::Crown, "Crown"),
    (Hat::Fur, "Fur hat"),
    (Hat::Antlers, "Antlers"),
    (Hat::Hennin, "Hennin"),
    (Hat::Mail, "Mail coif"),
    (Hat::Kettle, "Kettle hat"),
    (Hat::Helmet, "Helmet"),
];

pub const SLEEVE_CUTS: [&str; 7] = ["None", "Cap", "Short", "As cut", "Elbow", "Long", "Wide"];
pub const SKIRT_CUTS: [&str; 7] = [
    "Thigh",
    "Knee",
    "Below knee",
    "As cut",
    "Calf",
    "Ankle",
    "Floor",
];
/// Every other one is armour that came later: the older ones lie where they
/// always did.
pub const OVERS: [&str; 25] = [
    "Nothing",
    "Mail shirt",
    "Mantle",
    "Gambeson",
    "Shoulder cape",
    "Mail hauberk",
    "Hooded cape",
    "Brigandine",
    "Surcoat",
    "Scale armour",
    "Jerkin",
    "Lamellar",
    "As cut",
    "Studded leather",
    "Apron",
    "Linen cuirass",
    "Overfold",
    "Hide armour",
    "Fur collar",
    "Bone armour",
    "Shawl",
    "Banded cuirass",
    "Breastplate",
    "Plate harness",
    "Sash",
];
pub const PATTERNS: [&str; 11] = [
    "Plain", "Edged", "Stripes", "Checks", "Zigzag", "As woven", "Rings", "Flowers", "Key", "Gold",
    "Ermine",
];
pub const BELTS: [&str; 7] = [
    "Cord",
    "Beaded cord",
    "Cloth sash",
    "As cut",
    "Leather",
    "Studded",
    "Gold plates",
];
pub const JEWELS: [&str; 9] = [
    "Beads",
    "Shells",
    "Fangs",
    "Torc",
    "None",
    "Pendant",
    "Pearls",
    "Gold chain",
    "Brooch",
];
pub const CLOAKS: [&str; 5] = ["None", "Cloak", "By rank", "Fur cloak", "Royal cloak"];

/// The same for the screen where a world begins.
pub const HATS_ID: [&str; 25] = [
    "Tanpa Penutup",
    "Ikat Kepala",
    "Mahkota Bunga",
    "Mahkota Laurel",
    "Bulu Burung",
    "Kerudung Ikat",
    "Lingkar Emas",
    "Tiara",
    "Tudung Linen",
    "Selubung",
    "Wimpel",
    "Tudung Wol",
    "Sesuai Pangkat",
    "Serban",
    "Topi Laken",
    "Baret",
    "Caping Jerami",
    "Topi Lebar",
    "Mahkota",
    "Topi Bulu",
    "Tanduk Rusa",
    "Hennin",
    "Tudung Zirah",
    "Topi Besi",
    "Helm",
];
pub const OVERS_ID: [&str; 25] = [
    "Tanpa Lapisan",
    "Baju Rantai",
    "Selempang Lebar",
    "Gambeson",
    "Jubah Bahu",
    "Zirah Rantai Panjang",
    "Jubah Bertudung",
    "Brigandin",
    "Surkot",
    "Zirah Sisik",
    "Rompi Kulit",
    "Zirah Lamelar",
    "Sesuai Potongan",
    "Kulit Berpaku",
    "Celemek",
    "Zirah Linen",
    "Lipatan Atas",
    "Zirah Kulit Tebal",
    "Kerah Bulu",
    "Zirah Tulang",
    "Selendang",
    "Zirah Bilah",
    "Zirah Dada",
    "Zirah Pelat",
    "Selempang",
];
pub const CLOAKS_ID: [&str; 5] = [
    "Tanpa Jubah",
    "Jubah Wol",
    "Sesuai Pangkat",
    "Jubah Bulu",
    "Jubah Raja",
];

/// The names of what can be picked on a page, if it is a list of pieces.
pub fn pieces(field: usize) -> Option<&'static [&'static str]> {
    Some(match field {
        SLEEVES => &SLEEVE_CUTS,
        SKIRT => &SKIRT_CUTS,
        OVER => &OVERS,
        PATTERN => &PATTERNS,
        BELT => &BELTS,
        JEWEL => &JEWELS,
        CLOAK => &CLOAKS,
        _ => return None,
    })
}

/// How many places the slider of a piece of clothing has.
pub fn dress_stops(field: usize) -> Option<usize> {
    match field {
        OUTFIT => Some(SET_STOPS),
        HEADWEAR => Some(HATS.len()),
        _ => pieces(field).or_else(|| paints(field)).map(<[_]>::len),
    }
}

/// The place on the slider of a ready set.
pub fn set_slot(set: usize) -> u8 {
    let at = SET_AT.iter().position(|&s| s == set % SETS).unwrap_or(0);
    slot(at, SET_STOPS)
}

pub fn hat_slot(hat: Hat) -> u8 {
    let at = HATS.iter().position(|(h, _)| *h == hat).unwrap_or(0);
    slot(at, HATS.len())
}

/// The ready sets of an age. The studio and the first screen show the same.
pub fn set_names(era: Era, male: bool) -> [&'static str; SETS] {
    match (era, male) {
        (Era::Paleolithic, true) => [
            "Jubah Bulu",
            "Rompi Pemburu",
            "Kulit Rusa",
            "Tunik Kulit",
            "Parka Bulu",
            "Mantel Kulit",
            "Jubah Panjang",
            "Kulit Berumbai",
            "Jubah Bahu",
            "Tudung Kulit",
            "Selendang Tetua",
            "Tunik Pendek",
        ],
        (Era::Paleolithic, false) => [
            "Kulit Rusa",
            "Tunik Kulit",
            "Jubah Bulu",
            "Rompi Pemburu",
            "Parka Bulu",
            "Mantel Kulit",
            "Gaun Kulit",
            "Kulit Berumbai",
            "Jubah Bahu",
            "Tudung Kulit",
            "Selendang Tetua",
            "Tunik Pendek",
        ],
        (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, true) => [
            "Tunika",
            "Toga",
            "Klamis",
            "Tunika Kerja",
            "Himation",
            "Toga Praetexta",
            "Dalmatika",
            "Paenula",
            "Tunika Panjang",
            "Eksomis",
            "Lorika",
            "Tunika Selempang",
        ],
        (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, false) => [
            "Khiton",
            "Stola",
            "Peplos",
            "Palla",
            "Khiton Ionia",
            "Himation",
            "Khiton Pendek",
            "Selendang",
            "Tunika Ikat",
            "Klamis Wanita",
            "Gaun Berlengan",
            "Kolobion",
        ],
        (Era::Medieval, true) => [
            "Cote",
            "Cote Bertudung",
            "Tabard",
            "Jaket Kulit",
            "Houppelande",
            "Tunik Panjang",
            "Gambeson",
            "Doublet",
            "Cote Selempang",
            "Jubah Biarawan",
            "Zirah Dada",
            "Cote Celemek",
        ],
        (Era::Medieval, false) => [
            "Kirtle",
            "Gaun Celemek",
            "Surkot",
            "Gaun Bertudung",
            "Houppelande",
            "Bliaut",
            "Cotehardie",
            "Kirtle Selendang",
            "Rompi Kulit",
            "Kirtle Pendek",
            "Gaun Jubah Bahu",
            "Pelisse",
        ],
        (_, true) => [
            "Kemeja",
            "Rompi",
            "Tunik",
            "Rompi Terbuka",
            "Tunik Panjang",
            "Tunik Pendek",
            "Mantel Bulu",
            "Rompi Kulit",
            "Tunik Bertudung",
            "Tunik Selempang",
            "Baju Celemek",
            "Jubah Rumah",
        ],
        (_, false) => [
            "Gaun",
            "Rok Lipit",
            "Rok Bertingkat",
            "Atasan Pendek",
            "Gaun Panjang",
            "Gaun Musim Panas",
            "Gaun Selendang",
            "Gaun Celemek",
            "Gaun Kerah Bulu",
            "Tunik & Hose",
            "Gaun Pesta",
            "Gaun Bertudung",
        ],
    }
}

/// What somebody nobody chose has on their head, `t` from 0 to 1.
pub(super) fn born_hat(era: Era, male: bool, t: f32) -> Hat {
    use Hat::*;
    let all: &[(Hat, u8)] = match (era, male) {
        (Era::Paleolithic, true) => &[(Headband, 18), (Feathers, 10), (Fur, 9), (Antlers, 3)],
        (Era::Paleolithic, false) => &[(Headband, 22), (Feathers, 8), (Flowers, 8), (Fur, 5)],
        (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, true) => &[
            (Headband, 8),
            (Broad, 8),
            (Felt, 9),
            (Straw, 5),
            (Laurel, 3),
        ],
        (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, false) => {
            &[(Veil, 13), (Headband, 13), (Flowers, 7), (Kerchief, 6)]
        }
        (Era::Medieval, true) => &[
            (Coif, 11),
            (Hood, 11),
            (Felt, 9),
            (Beret, 9),
            (Straw, 8),
            (Broad, 4),
        ],
        (Era::Medieval, false) => &[
            (Coif, 11),
            (Veil, 13),
            (Kerchief, 11),
            (Wimple, 7),
            (Straw, 5),
            (Flowers, 4),
        ],
        _ => &[],
    };
    let mut left = 100. * t;
    for &(hat, share) in all {
        left -= f32::from(share);
        if left < 0. {
            return hat;
        }
    }
    Rank
}

/// The ready set a place on the slider stands for.
pub fn chosen_set(value: u8) -> Option<usize> {
    let set = SET_AT[choice(value, SET_STOPS)];
    (set < SETS).then_some(set)
}

impl Profile {
    /// Which ready set they chose, or none if it is left to their own taste.
    pub fn set(self) -> Option<usize> {
        chosen_set(self.sliders[OUTFIT])
    }

    /// What the set is called.
    pub fn set_name(self) -> &'static str {
        self.set()
            .map_or("Own choice", |set| set_names(self.era, self.broad)[set])
    }

    /// Puts on what somebody else has on, or had.
    pub fn dress_as(&mut self, values: &Values) {
        for at in [OUTFIT, HEADWEAR].into_iter().chain(SLEEVES..DRESS_COUNT) {
            self.sliders[at] = values[at];
        }
    }

    pub fn headwear(self) -> Hat {
        HATS[choice(self.sliders[HEADWEAR], HATS.len())].0
    }

    /// Which piece they chose, counted without the middle one, that leaves it
    /// to the rest of what they wear.
    pub fn piece(self, field: usize) -> Option<usize> {
        let count = dress_stops(field)?;
        let (at, middle) = (choice(self.sliders[field], count), count / 2);
        (at != middle).then_some(if at > middle { at - 1 } else { at })
    }

    /// Dresses somebody nobody chose the clothes of.
    pub fn born_dressed(&mut self) {
        let own = |key| chronicles_motion::math::unit(self.seed ^ 0xD2E5, key);
        let hat = born_hat(self.era, self.broad, own(1));
        let jewel = match own(2) {
            t if t > if self.broad { 0.16 } else { 0.42 } => 4,
            _ => {
                let all: [usize; 3] = match self.era {
                    Era::Paleolithic => [0, 1, 2],
                    Era::Medieval => [5, 0, 8],
                    _ => [3, 5, 6],
                };
                all[(own(3) * 2.999) as usize]
            }
        };
        // Nobody goes about their day in armour.
        let set = (own(4) * SETS as f32) as usize % SETS;
        let armour = self.broad && set == 10 && self.era <= Era::Medieval;
        self.sliders[OUTFIT] = set_slot(if armour && self.era > Era::Neolithic {
            0
        } else {
            set
        });
        self.sliders[HEADWEAR] = hat_slot(hat);
        self.sliders[JEWEL] = slot(jewel, JEWELS.len());
        self.born_painted(own(5), own(6), own(7));
    }
}

#[test]
fn clothes_of_older_saves_stay_what_they_were() {
    let mut p = Profile::from_origin(
        SEED,
        &direct::actor(0),
        Origin {
            lineage: 0,
            region: 0,
        },
    );
    for (value, set) in [
        (0, Some(0)),
        (25, Some(1)),
        (50, None),
        (75, Some(2)),
        (100, Some(3)),
    ] {
        p.sliders[OUTFIT] = value;
        assert_eq!(p.set(), set);
    }
    for (value, hat) in [
        (0, Hat::Bare),
        (25, Hat::Circlet),
        (50, Hat::Rank),
        (75, Hat::Crown),
        (100, Hat::Helmet),
    ] {
        p.sliders[HEADWEAR] = value;
        assert_eq!(p.headwear(), hat);
    }
    for set in 0..SETS {
        p.sliders[OUTFIT] = set_slot(set);
        assert_eq!(p.set(), Some(set));
    }
    for (hat, _) in HATS {
        p.sliders[HEADWEAR] = hat_slot(hat);
        assert_eq!(p.headwear(), hat);
    }
    for field in SLEEVES..DRESS_COUNT {
        let count = pieces(field).unwrap().len();
        p.sliders[field] = 50;
        assert_eq!(p.piece(field), None);
        let all: std::collections::BTreeSet<_> = (0..count)
            .filter_map(|i| {
                p.sliders[field] = slot(i, count);
                p.piece(field)
            })
            .collect();
        assert_eq!(all.len(), count - 1);
    }
}
