//! Livelihoods. People work for wages (or shares of the hunt), pool money in
//! households, buy food, pay tithes and taxes, and spend what is left.
//! Values are in abstract units where one person eats 2 units a day.
use crate::era::Era;
use crate::lang::Bi;
use crate::soul::Rank;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Place {
    Home,
    Fields,
    Workshop,
    Market,
    Shrine,
    Gathering,
    Court,
    Wilds,
    Water,
}

impl Place {
    pub const ALL: [Place; 9] = [
        Place::Home,
        Place::Fields,
        Place::Workshop,
        Place::Market,
        Place::Shrine,
        Place::Gathering,
        Place::Court,
        Place::Wilds,
        Place::Water,
    ];

    pub fn name(self, era: Era) -> Bi {
        match self {
            Place::Home => Bi::new("home", "rumah"),
            Place::Fields if era == Era::Paleolithic => {
                Bi::new("the gathering grounds", "tempat meramu")
            }
            Place::Fields if era >= Era::Industrial => Bi::new("the factory", "pabrik"),
            Place::Fields => Bi::new("the fields", "ladang"),
            Place::Workshop if era >= Era::Modern => Bi::new("the office", "kantor"),
            Place::Workshop => Bi::new("the workshop", "bengkel"),
            Place::Market => Bi::new("the market", "pasar"),
            Place::Shrine => Bi::new("the shrine", "tempat ibadah"),
            Place::Gathering if era <= Era::Neolithic => Bi::new("the fire circle", "api unggun"),
            Place::Gathering if era >= Era::Modern => Bi::new("the coffee stall", "warung kopi"),
            Place::Gathering => Bi::new("the tavern", "kedai"),
            Place::Court if era <= Era::Neolithic => Bi::new("the elders' circle", "lingkar tetua"),
            Place::Court if era >= Era::Industrial => Bi::new("the town hall", "balai kota"),
            Place::Court => Bi::new("the hall of the ruler", "balairung"),
            Place::Wilds => Bi::new("the wilds", "hutan belantara"),
            Place::Water => Bi::new("the water", "perairan"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Trade {
    Food,
    Craft,
    Commerce,
    Faith,
    Rule,
    Arms,
    Learning,
    Care,
    Labour,
}

pub struct Job {
    pub key: &'static str,
    pub name: Bi,
    pub trade: Trade,
    pub rank: Rank,
    /// Income for a day of work, in units.
    pub wage: i64,
    pub place: Place,
    pub since: Era,
    pub until: Era,
    /// Relative frequency among working adults.
    pub weight: u32,
}

macro_rules! job {
    ($key:literal, $en:literal, $id:literal, $trade:ident, $rank:ident, $wage:literal, $place:ident, $since:ident, $until:ident, $w:literal) => {
        Job {
            key: $key,
            name: Bi::new($en, $id),
            trade: Trade::$trade,
            rank: Rank::$rank,
            wage: $wage,
            place: Place::$place,
            since: Era::$since,
            until: Era::$until,
            weight: $w,
        }
    };
}

pub const JOBS: &[Job] = &[
    job!(
        "hunter",
        "hunter",
        "pemburu",
        Food,
        Commoner,
        3,
        Wilds,
        Paleolithic,
        Neolithic,
        6
    ),
    job!(
        "gatherer",
        "gatherer",
        "peramu",
        Food,
        Commoner,
        3,
        Fields,
        Paleolithic,
        Paleolithic,
        6
    ),
    job!(
        "knapper",
        "toolmaker",
        "pembuat perkakas batu",
        Craft,
        Skilled,
        4,
        Workshop,
        Paleolithic,
        Neolithic,
        2
    ),
    job!(
        "fisher",
        "fisher",
        "nelayan",
        Food,
        Commoner,
        3,
        Water,
        Paleolithic,
        Modern,
        3
    ),
    job!(
        "healer",
        "healer",
        "tabib",
        Care,
        Skilled,
        4,
        Home,
        Paleolithic,
        Renaissance,
        1
    ),
    job!(
        "farmer", "farmer", "petani", Food, Commoner, 3, Fields, Neolithic, Industrial, 10
    ),
    job!(
        "herder",
        "herder",
        "penggembala",
        Food,
        Commoner,
        3,
        Wilds,
        Neolithic,
        Industrial,
        4
    ),
    job!(
        "potter",
        "potter",
        "pembuat gerabah",
        Craft,
        Skilled,
        4,
        Workshop,
        Neolithic,
        Renaissance,
        2
    ),
    job!(
        "weaver", "weaver", "penenun", Craft, Skilled, 4, Workshop, Neolithic, Industrial, 2
    ),
    job!(
        "smith",
        "smith",
        "pandai besi",
        Craft,
        Skilled,
        5,
        Workshop,
        BronzeAge,
        Industrial,
        2
    ),
    job!(
        "scribe",
        "scribe",
        "juru tulis",
        Learning,
        Notable,
        6,
        Court,
        BronzeAge,
        Renaissance,
        1
    ),
    job!(
        "trader", "trader", "pedagang", Commerce, Notable, 6, Market, BronzeAge, Modern, 3
    ),
    job!(
        "soldier", "soldier", "prajurit", Arms, Commoner, 4, Court, BronzeAge, Modern, 3
    ),
    job!(
        "labourer", "labourer", "kuli", Labour, Commoner, 3, Fields, BronzeAge, Modern, 4
    ),
    job!(
        "servant",
        "servant",
        "abdi",
        Care,
        Unfree,
        1,
        Court,
        BronzeAge,
        Renaissance,
        2
    ),
    job!(
        "carpenter",
        "carpenter",
        "tukang kayu",
        Craft,
        Skilled,
        4,
        Workshop,
        IronAge,
        Modern,
        2
    ),
    job!(
        "sage",
        "sage",
        "pertapa bijak",
        Learning,
        Notable,
        4,
        Shrine,
        AxialAge,
        Classical,
        1
    ),
    job!(
        "teacher", "teacher", "guru", Learning, Skilled, 5, Workshop, Classical, Modern, 2
    ),
    job!(
        "innkeeper",
        "innkeeper",
        "pemilik kedai",
        Commerce,
        Skilled,
        5,
        Gathering,
        Classical,
        Modern,
        1
    ),
    job!(
        "miller",
        "miller",
        "penggiling",
        Food,
        Skilled,
        5,
        Workshop,
        Medieval,
        Industrial,
        1
    ),
    job!(
        "guard", "guard", "penjaga", Arms, Commoner, 4, Court, Medieval, Industrial, 2
    ),
    job!(
        "banker",
        "banker",
        "bankir",
        Commerce,
        Noble,
        12,
        Market,
        Renaissance,
        Modern,
        1
    ),
    job!(
        "printer",
        "printer",
        "pencetak",
        Craft,
        Skilled,
        5,
        Workshop,
        Renaissance,
        Modern,
        1
    ),
    job!(
        "factory_hand",
        "factory worker",
        "buruh pabrik",
        Labour,
        Commoner,
        4,
        Fields,
        Industrial,
        Modern,
        9
    ),
    job!(
        "miner",
        "miner",
        "penambang",
        Labour,
        Commoner,
        4,
        Wilds,
        BronzeAge,
        Modern,
        2
    ),
    job!(
        "clerk",
        "clerk",
        "juru tulis kantor",
        Learning,
        Skilled,
        5,
        Workshop,
        Industrial,
        Modern,
        2
    ),
    job!(
        "constable",
        "police officer",
        "polisi",
        Arms,
        Skilled,
        5,
        Court,
        Industrial,
        Modern,
        1
    ),
    job!(
        "nurse", "nurse", "perawat", Care, Skilled, 6, Workshop, Industrial, Modern, 2
    ),
    job!(
        "driver", "driver", "sopir", Labour, Commoner, 4, Market, Modern, Modern, 3
    ),
    job!(
        "shopkeeper",
        "shopkeeper",
        "pemilik warung",
        Commerce,
        Skilled,
        5,
        Market,
        Medieval,
        Modern,
        3
    ),
    job!(
        "office_worker",
        "office worker",
        "karyawan kantor",
        Learning,
        Skilled,
        6,
        Workshop,
        Modern,
        Modern,
        5
    ),
    job!(
        "programmer",
        "programmer",
        "pemrogram",
        Learning,
        Notable,
        9,
        Workshop,
        Modern,
        Modern,
        1
    ),
    job!(
        "priest",
        "priest",
        "pemuka agama",
        Faith,
        Notable,
        4,
        Shrine,
        Paleolithic,
        Modern,
        1
    ),
];

/// Jobs that exist in an era.
pub fn jobs_in(era: Era) -> impl Iterator<Item = &'static Job> {
    JOBS.iter()
        .filter(move |j| j.since <= era && era <= j.until)
}

pub fn job(key: &str) -> Option<&'static Job> {
    JOBS.iter().find(|j| j.key == key)
}

/// A shared home and purse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Household {
    pub id: u32,
    pub name: String,
    pub wallet: i64,
    /// Stored food in person-days.
    pub food: f32,
    /// Condition of the home, `[0, 1]`.
    pub comfort: f32,
}

/// Units one person eats per day.
pub const FOOD_PRICE: i64 = 2;

/// What a household does with its money at the end of a day.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Spending {
    pub food_bought: f32,
    pub upkeep: i64,
    pub tithe: i64,
    pub leisure: i64,
    pub shortfall: f32,
}

/// A household sells stores beyond this many person-days per member.
pub const STORE_DAYS: u32 = 8;

/// A town's food counter for one settlement day. Work slots reuse the
/// schedule's existing buffer and are indexed like Society::people.
#[derive(Default)]
pub struct MarketDay {
    pub meals: f64,
    pub price: i64,
    pub repairs: u32,
    pub worked: Vec<u8>,
    /// Share actually eaten by each person at home. Travellers have no ration here.
    pub rations: Vec<Option<f32>>,
    /// Households that have moved share a single counter at each destination.
    pub residents: std::collections::BTreeMap<u32, usize>,
    pub towns: Vec<MarketDay>,
    /// Actual intake of people away from any household kitchen.
    pub road_meals: Vec<(usize, f32)>,
    pub away: Vec<usize>,
    pub field_hands: Vec<usize>,
}

pub fn food_yield(wage: i64, effort: f32, harvest: f32) -> f32 {
    wage as f32 * 1.6 * effort * harvest
}

/// Feed the household and spend by its values. `members` eat today;
/// `thrift` in `[0, 1]` saves money; `pleasure` and `piety` spend it.
pub fn spend_day(
    house: &mut Household,
    members: usize,
    thrift: f32,
    pleasure: f32,
    tithe_rate: f32,
    rite_day: bool,
) -> Spending {
    spend_at(house, members, thrift, pleasure, tithe_rate, rite_day, None)
}

pub(crate) fn spend_at(
    house: &mut Household,
    members: usize,
    thrift: f32,
    pleasure: f32,
    tithe_rate: f32,
    rite_day: bool,
    mut market: Option<&mut MarketDay>,
) -> Spending {
    let price = market.as_ref().map_or(FOOD_PRICE, |m| m.price.max(1));
    let mut out = Spending::default();
    let eaters = members.max(1) as f32;
    // Keep a few days of food in store, more for thrifty households.
    let wanted_store = eaters * (2.0 + thrift * 3.0);
    if house.food < wanted_store {
        let affordable = (house.wallet.max(0) / price) as f32;
        let mut buy = (wanted_store - house.food).min(affordable);
        if let Some(m) = market.as_deref_mut() {
            buy = buy.min(m.meals as f32);
            m.meals = (m.meals - f64::from(buy)).max(0.);
        }
        house.wallet -= (buy * price as f32).ceil() as i64;
        house.food += buy;
        out.food_bought = buy;
    }
    // Producers sell what they cannot store.
    let surplus = house.food - eaters * STORE_DAYS as f32;
    if surplus > 0.0 {
        house.food -= surplus;
        if let Some(m) = market.as_deref_mut() {
            m.meals += f64::from(surplus);
        }
        house.wallet += (surplus * price as f32 * 0.75) as i64;
    }
    let eaten = eaters.min(house.food);
    house.food -= eaten;
    out.shortfall = (eaters - eaten) / eaters;
    if rite_day && tithe_rate > 0.0 && house.wallet > 0 {
        out.tithe = ((house.wallet as f32) * tithe_rate * 0.05).round() as i64;
        house.wallet -= out.tithe;
    }
    let comfortable = (eaters * 10.0) as i64;
    if house.wallet > comfortable {
        let spare = house.wallet - comfortable;
        out.upkeep = ((spare as f32) * 0.1 * (1.0 - house.comfort)).round() as i64;
        out.leisure = ((spare as f32) * 0.15 * pleasure * (1.0 - thrift * 0.6)).round() as i64;
        house.wallet -= out.upkeep + out.leisure;
        house.comfort = (house.comfort + out.upkeep as f32 * 0.01).min(1.0);
    }
    if let Some(m) = market {
        m.repairs += u32::from(out.upkeep > 0);
    }
    house.comfort = (house.comfort - 0.001).max(0.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_era_has_work_and_ranks_pay_more() {
        for era in Era::ALL {
            assert!(jobs_in(era).count() >= 5, "{era:?} needs livelihoods");
        }
        assert!(job("banker").unwrap().wage > job("farmer").unwrap().wage);
    }

    #[test]
    fn a_household_needs_physical_food_and_can_sell_surplus_back() {
        let mut h = Household {
            id: 0,
            name: String::new(),
            wallet: 10,
            food: 0.,
            comfort: 1.,
        };
        let mut m = MarketDay {
            price: 4,
            meals: 0.5,
            ..Default::default()
        };
        let spend =
            |h: &mut Household, m: &mut MarketDay| spend_at(h, 1, 0., 0., 0., false, Some(m));
        assert_eq!(spend(&mut h, &mut m).shortfall, 0.5);
        assert_eq!((h.wallet, m.meals), (8, 0.));
        assert_eq!(spend(&mut h, &mut m).shortfall, 1.);
        assert_eq!(h.wallet, 8);
        h.food = 10.;
        spend(&mut h, &mut m);
        assert_eq!(m.meals, 2.);
        assert_eq!(h.food, 7.);
    }

    #[test]
    fn poor_households_go_hungry_and_rich_ones_spend() {
        let mut poor = Household {
            id: 0,
            name: "a".into(),
            wallet: 2,
            food: 0.0,
            comfort: 0.5,
        };
        let s = spend_day(&mut poor, 3, 0.5, 0.5, 0.0, false);
        assert!(s.shortfall > 0.5);
        let mut rich = Household {
            id: 1,
            name: "b".into(),
            wallet: 500,
            food: 0.0,
            comfort: 0.5,
        };
        let s = spend_day(&mut rich, 3, 0.2, 0.9, 0.5, true);
        assert_eq!(s.shortfall, 0.0);
        assert!(s.leisure > 0 && s.tithe > 0);
        assert!(rich.wallet < 500);
    }
}
