//! Families: houses with their ancestors and legends, attraction,
//! eligibility for marriage, and the birth and upbringing of children.
//! Children inherit looks, never character: temperament is chance and
//! culture, values are learned at home.
use crate::bond::Kin;
use crate::culture::{Culture, CultureKey, culture};
use crate::era::Era;
use crate::lang::{Bi, Lang};
use crate::person::Person;
use crate::rand::{around, clamp01, hash_str, index, pick, roll};
use crate::rules::SoulRules;
use crate::soul::{Sex, Traits, Values};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LegendKind {
    Founding,
    GreatHunt,
    Disaster,
    Feud,
    Betrayal,
    Defense,
    Healer,
    Fortune,
    Exile,
    Pilgrimage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ancestor {
    pub name: String,
    pub sex: Sex,
    /// 1 for the parents of the oldest living generation, 2 for theirs, and so on.
    pub generation: u32,
    pub born: i64,
    pub died: i64,
    #[serde(default)]
    pub remembered_for: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Legend {
    pub kind: LegendKind,
    pub ancestor: String,
    pub year: i64,
    /// Honour or shame it brings the house, `[-1, 1]`.
    pub honour: f32,
    pub other_house: Option<u32>,
    pub en: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct House {
    pub id: u32,
    pub name: String,
    pub culture: CultureKey,
    pub honour: f32,
    pub ancestors: Vec<Ancestor>,
    pub legends: Vec<Legend>,
    /// Old grudges with other houses: (house, strength).
    pub feuds: Vec<(u32, f32)>,
}

impl House {
    pub fn title(&self, lang: Lang) -> String {
        match lang {
            Lang::En => format!("the house of {}", self.name),
            Lang::Id => format!("keluarga besar {}", self.name),
        }
    }

    pub fn feud_with(&self, other: u32) -> f32 {
        self.feuds
            .iter()
            .find(|(h, _)| *h == other)
            .map_or(0.0, |(_, s)| *s)
    }
}

fn era_flavour(era: Era) -> (Bi, Bi, Bi) {
    // (danger, wealth, raid)
    match era {
        Era::Paleolithic => (
            Bi::new("a great cave bear", "beruang gua raksasa"),
            Bi::new("a rich hunting ground", "tanah perburuan yang kaya"),
            Bi::new("a rival band", "kelompok saingan"),
        ),
        Era::Neolithic => (
            Bi::new("the long drought", "kemarau panjang"),
            Bi::new(
                "the largest herd in the valley",
                "ternak terbanyak di lembah",
            ),
            Bi::new("raiders from the hills", "perampok dari bukit"),
        ),
        Era::BronzeAge | Era::IronAge => (
            Bi::new(
                "the year the river swallowed the fields",
                "tahun sungai menelan ladang",
            ),
            Bi::new(
                "a trade in copper and salt",
                "perdagangan tembaga dan garam",
            ),
            Bi::new("the chariot raiders", "penyerbu berkereta"),
        ),
        Era::AxialAge | Era::Classical => (
            Bi::new("the plague year", "tahun wabah"),
            Bi::new("a fleet of trading ships", "armada kapal dagang"),
            Bi::new("an invading army", "tentara penyerbu"),
        ),
        Era::Medieval | Era::Renaissance => (
            Bi::new("the black fever", "demam hitam"),
            Bi::new("a charter from the crown", "piagam dari raja"),
            Bi::new("the bandit lords", "para tuan perampok"),
        ),
        Era::Industrial => (
            Bi::new("the mine collapse", "runtuhnya tambang"),
            Bi::new("a share in the new railway", "saham di jalur kereta baru"),
            Bi::new("the strikebreakers", "para pemukul mogok"),
        ),
        Era::Modern => (
            Bi::new("the great flood", "banjir besar"),
            Bi::new(
                "a family business that grew into a company",
                "usaha keluarga yang tumbuh menjadi perusahaan",
            ),
            Bi::new("a crooked developer", "pengembang curang"),
        ),
    }
}

/// Build a house with three to five remembered generations and its legends.
pub fn found_house(
    seed: u64,
    id: u32,
    culture_key: CultureKey,
    era: Era,
    year_now: i64,
    houses: u32,
) -> House {
    let c = culture(culture_key);
    let k = id as u64;
    let name = pick(seed, &[0xA0, k], c.house_words).to_string();
    let generations = 3 + index(seed, &[0xA1, k], 3) as u32;
    let mut ancestors = Vec::new();
    for g in 1..=generations {
        for sex in [Sex::Female, Sex::Male] {
            let pool = if sex == Sex::Female {
                c.female_names
            } else {
                c.male_names
            };
            let born = year_now
                - 45
                - (g as i64) * 26
                - index(seed, &[0xA2, k, g as u64, sex as u64], 8) as i64;
            ancestors.push(Ancestor {
                name: pick(seed, &[0xA3, k, g as u64, sex as u64], pool).to_string(),
                sex,
                generation: g,
                born,
                died: born + 38 + index(seed, &[0xA4, k, g as u64, sex as u64], 35) as i64,
                remembered_for: String::new(),
            });
        }
    }
    let (danger, wealth, raid) = era_flavour(era);
    let mut legends = Vec::new();
    let mut feuds = Vec::new();
    let count = 2 + index(seed, &[0xA5, k], 3);
    let kinds = [
        LegendKind::Founding,
        LegendKind::GreatHunt,
        LegendKind::Disaster,
        LegendKind::Feud,
        LegendKind::Betrayal,
        LegendKind::Defense,
        LegendKind::Healer,
        LegendKind::Fortune,
        LegendKind::Exile,
        LegendKind::Pilgrimage,
    ];
    for n in 0..count {
        let kind = if n == 0 {
            LegendKind::Founding
        } else {
            *pick(seed, &[0xA6, k, n as u64], &kinds[1..])
        };
        if legends.iter().any(|l: &Legend| l.kind == kind) {
            continue;
        }
        let a = &ancestors[index(seed, &[0xA7, k, n as u64], ancestors.len())];
        let year = a.born + 25;
        let other = if houses > 1 {
            let o = index(seed, &[0xA8, k, n as u64], houses as usize - 1) as u32;
            Some(if o >= id { o + 1 } else { o })
        } else {
            None
        };
        let an = &a.name;
        let (honour, en, idn, other_house) = match kind {
            LegendKind::Founding => (
                0.3,
                format!("{an} led the first families here and lit the first hearth of {name}."),
                format!(
                    "{an} memimpin keluarga-keluarga pertama ke sini dan menyalakan tungku pertama {name}."
                ),
                None,
            ),
            LegendKind::GreatHunt => (
                0.4,
                format!(
                    "{an} faced {} alone and fed the whole village for a season.",
                    danger.en
                ),
                format!(
                    "{an} seorang diri menghadapi {} dan memberi makan seluruh kampung selama semusim.",
                    danger.id
                ),
                None,
            ),
            LegendKind::Disaster => (
                0.2,
                format!(
                    "In {}, {an} kept the family alive when others perished.",
                    danger.en
                ),
                format!(
                    "Saat {}, {an} menjaga keluarga tetap hidup ketika yang lain binasa.",
                    danger.id
                ),
                None,
            ),
            LegendKind::Feud => {
                if let Some(o) = other {
                    feuds.push((o, 0.35));
                }
                (
                    0.0,
                    format!(
                        "{an} was wronged by another house over land and water; the grudge was never settled."
                    ),
                    format!(
                        "{an} pernah dizalimi keluarga lain soal tanah dan air; dendam itu tak pernah tuntas."
                    ),
                    other,
                )
            }
            LegendKind::Betrayal => {
                if let Some(o) = other {
                    feuds.push((o, 0.5));
                }
                (
                    -0.2,
                    format!(
                        "{an} trusted a sworn friend from another house and was betrayed to {}.",
                        raid.en
                    ),
                    format!(
                        "{an} memercayai sahabat sumpah dari keluarga lain dan dikhianati kepada {}.",
                        raid.id
                    ),
                    other,
                )
            }
            LegendKind::Defense => (
                0.5,
                format!("{an} held the gate against {} until help came.", raid.en),
                format!(
                    "{an} bertahan di gerbang melawan {} sampai bantuan datang.",
                    raid.id
                ),
                None,
            ),
            LegendKind::Healer => (
                0.35,
                format!("{an} knew the healing herbs and saved many children."),
                format!("{an} paham ramuan penyembuh dan menyelamatkan banyak anak."),
                None,
            ),
            LegendKind::Fortune => (
                0.3,
                format!("{an} built the family's fortune through {}.", wealth.en),
                format!("{an} membangun kekayaan keluarga lewat {}.", wealth.id),
                None,
            ),
            LegendKind::Exile => (
                -0.3,
                format!("{an} was cast out for a crime the family still argues about."),
                format!(
                    "{an} diusir karena kejahatan yang sampai kini masih diperdebatkan keluarga."
                ),
                None,
            ),
            LegendKind::Pilgrimage => (
                0.3,
                format!("{an} walked to the holiest place of the faith and came back changed."),
                format!(
                    "{an} berjalan ke tempat paling suci dan pulang sebagai orang yang berbeda."
                ),
                None,
            ),
        };
        legends.push(Legend {
            kind,
            ancestor: an.clone(),
            year,
            honour,
            other_house,
            en,
            id: idn,
        });
    }
    for legend in &legends {
        if let Some(a) = ancestors
            .iter_mut()
            .find(|a| a.name == legend.ancestor && a.remembered_for.is_empty())
        {
            a.remembered_for = legend.en.clone();
        }
    }
    let honour = legends
        .iter()
        .map(|l| l.honour)
        .sum::<f32>()
        .clamp(-1.0, 1.0);
    House {
        id,
        name,
        culture: culture_key,
        honour,
        ancestors,
        legends,
        feuds,
    }
}

/// Temperament at birth: chance around the culture's leanings.
pub fn temperament(seed: u64, key: u64, c: &Culture) -> Traits {
    let s = 0.28;
    Traits {
        honesty: around(seed, &[0xB0, key], 0.55, s),
        emotionality: around(seed, &[0xB1, key], 0.5, s),
        extraversion: around(seed, &[0xB2, key], 0.35 + c.expressiveness * 0.15, s),
        agreeableness: around(seed, &[0xB3, key], 0.55 - c.violence_legitimacy * 0.1, s),
        conscientiousness: around(seed, &[0xB4, key], 0.45 + c.conservatism * 0.1, s),
        openness: around(seed, &[0xB5, key], 0.65 - c.conservatism * 0.3, s),
    }
}

/// Values taught by a household: the parents' average pulled toward custom.
pub fn upbringing(seed: u64, key: u64, parents: &[&Values], c: &Culture, piety: f32) -> Values {
    let avg = |f: fn(&Values) -> f32, custom: f32| {
        let home = if parents.is_empty() {
            custom
        } else {
            parents.iter().map(|v| f(v)).sum::<f32>() / parents.len() as f32
        };
        home * 0.55 + custom * 0.25 + 0.1
    };
    let jitter = |n: u64| (roll(seed, &[0xB6, key, n]) - 0.5) * 0.4;
    Values {
        security: clamp01(avg(|v| v.security, 0.5) + jitter(0)),
        tradition: clamp01(avg(|v| v.tradition, c.conservatism) + jitter(1) + piety * 0.1),
        benevolence: clamp01(avg(|v| v.benevolence, c.collectivism * 0.7) + jitter(2)),
        achievement: clamp01(avg(|v| v.achievement, 0.45) + jitter(3)),
        power: clamp01(avg(|v| v.power, c.honor * 0.4) + jitter(4) - 0.05),
        pleasure: clamp01(avg(|v| v.pleasure, 0.45) + jitter(5)),
        freedom: clamp01(avg(|v| v.freedom, 1.0 - c.collectivism) + jitter(6)),
    }
}

/// Mix two parents' looks bit by bit, with a little mutation.
pub fn mix_looks(seed: u64, key: u64, a: u64, b: u64) -> u64 {
    let mask = crate::rand::bits(seed, &[0xB7, key]);
    let mutation = 1u64 << index(seed, &[0xB9, key], 64);
    ((a & mask) | (b & !mask)) ^ mutation
}

/// Beauty as others see it, from the looks genes.
pub fn beauty(looks: u64) -> f32 {
    let ones = (looks & 0x0000_FFFF_FFFF_0000).count_ones() as f32;
    clamp01(0.15 + ones / 32.0 * 0.7)
}

/// How drawn `a` is to `b`, `[0, 1]`. Zero when orientation does not match.
pub fn attraction(seed: u64, a: &Person, b: &Person, today: GameDate) -> f32 {
    if !a.attracted_to.contains(&b.sex) {
        return 0.0;
    }
    let va = &a.values;
    let vb = &b.values;
    let value_gap = ((va.security - vb.security).abs()
        + (va.tradition - vb.tradition).abs()
        + (va.benevolence - vb.benevolence).abs()
        + (va.pleasure - vb.pleasure).abs()
        + (va.freedom - vb.freedom).abs())
        / 5.0;
    let age_gap = (a.age(today) as f32 - b.age(today) as f32).abs();
    let rank_gap = (a.rank.status() - b.rank.status()).abs();
    let chemistry = roll(seed, &[0xBA, hash_str(&a.id.0), hash_str(&b.id.0)]);
    clamp01(
        b.beauty * 0.35 + (1.0 - value_gap) * 0.3 + chemistry * 0.3 + b.traits.extraversion * 0.05
            - (age_gap / 40.0)
            - rank_gap * 0.15,
    )
}

/// Whether two people may court: adults, alive, unmarried and not close kin.
pub fn may_court(a: &Person, b: &Person, today: GameDate, rules: &SoulRules) -> bool {
    a.id != b.id
        && a.alive()
        && b.alive()
        && a.age(today) >= rules.adult_age
        && b.age(today) >= rules.adult_age
        && rules.pairs(a.sex, b.sex)
        && a.spouse.is_none()
        && b.spouse.is_none()
        && !a.is_player
        && !matches!(
            a.kin_of(&b.id),
            Some(Kin::Parent | Kin::Child | Kin::Sibling | Kin::Grandparent | Kin::Grandchild)
        )
        && !a.parents.iter().any(|p| b.parents.contains(p))
}

/// A child's given name from the culture's pool, avoiding names in use.
pub fn child_name(
    seed: u64,
    key: u64,
    c: &Culture,
    sex: Sex,
    taken: &dyn Fn(&str) -> bool,
    ancestor: Option<&str>,
) -> String {
    let pool = if sex == Sex::Female {
        c.female_names
    } else {
        c.male_names
    };
    for attempt in 0..pool.len() as u64 {
        let name = pick(seed, &[0xBB, key, attempt], pool);
        if !taken(name) {
            return name.to_string();
        }
    }
    let base = pick(seed, &[0xBC, key], pool);
    match ancestor {
        Some(a) => format!("{base} {a}"),
        None => format!("{base} {}", 2 + index(seed, &[0xBD, key], 7)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn houses_have_lore_and_feuds_point_elsewhere() {
        for id in 0..12 {
            let h = found_house(9, id, CultureKey::FirePeak, Era::Medieval, 1250, 12);
            assert!(!h.legends.is_empty() && h.legends[0].kind == LegendKind::Founding);
            assert!(h.ancestors.len() >= 6);
            assert!(h.feuds.iter().all(|(o, _)| *o != id && *o < 12));
            assert_eq!(
                h,
                found_house(9, id, CultureKey::FirePeak, Era::Medieval, 1250, 12)
            );
        }
    }

    #[test]
    fn looks_mix_but_character_is_not_inherited() {
        let c = culture(CultureKey::BlueWave);
        let t1 = temperament(1, 10, c);
        let t2 = temperament(1, 11, c);
        assert_ne!(t1, t2);
        let child = mix_looks(1, 5, 0xFFFF_0000_FFFF_0000, 0x0000_FFFF_0000_FFFF);
        assert!((0.0..=1.0).contains(&beauty(child)));
    }
}
