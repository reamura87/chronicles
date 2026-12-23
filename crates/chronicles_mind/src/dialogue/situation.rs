//! Why a person is doing what they are doing, and what keeps them from
//! doing something else. Both the mind's own replies and the voice's brief
//! draw on this, so a person can explain themself and give real reasons
//! when they turn a suggestion down.
use super::lexicon::trade_words;
use crate::lang::Lang;
use crate::nature::Hazard;
use crate::person::{Activity, Person};
use crate::society::Society;
use crate::soul::Need;
use crate::work::{FOOD_PRICE, job};
use serde::{Deserialize, Serialize};

/// Age under which a child cannot be left alone.
const YOUNG: u32 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    /// Young children at home need them.
    Children(u32),
    /// Keeping the house, which no one else will do.
    Household,
    FoodShort,
    MoneyShort,
    /// Their work is what feeds the household.
    Livelihood,
    Hungry,
    Tired,
    Grieving,
    Faith,
    Troubled,
    Lonely,
    Sweetheart,
    Justice,
    Learning,
    /// They are a child.
    Young,
    /// The day's work is done.
    Done,
    /// They have no trade at all.
    NoTrade,
    /// The trade named is someone else's; holds the job keys.
    NotMyTrade {
        named: String,
        theirs: Option<String>,
    },
    /// The weather makes it unsafe; `level` is the danger in percent.
    Danger {
        hazard: Hazard,
        level: u8,
    },
    /// Getting ready before the weather breaks.
    Bracing(Hazard),
    /// Leaving for higher ground.
    Fleeing(Hazard),
    /// Neighbours are in trouble.
    Helping,
    /// The weather broke their home.
    Damaged,
    /// No rain for this many days.
    Drought {
        days: u32,
    },
    /// The weather is a sight to see.
    Spectacle(Hazard),
    /// They are ill, and with what.
    Ill(crate::body::Ailment),
    /// They are hurt, and where.
    Hurt(crate::body::Site),
    /// They have no strength left.
    Spent,
    /// Somebody of theirs needs them at the bedside.
    Nursing(String),
}

impl Reason {
    /// How strongly it holds them back, `[0, 1]`.
    pub fn weight(&self) -> f32 {
        match self {
            Reason::Grieving => 0.7,
            Reason::Children(_) | Reason::Young => 0.5,
            Reason::Hungry | Reason::Faith | Reason::Tired => 0.4,
            Reason::NoTrade | Reason::NotMyTrade { .. } => 1.0,
            Reason::Danger { level, .. } => 0.4 + *level as f32 / 100.0 * 0.7,
            Reason::Fleeing(_) => 0.9,
            Reason::Helping => 0.6,
            Reason::Bracing(_) => 0.5,
            Reason::Drought { .. } => 0.35,
            Reason::Damaged => 0.3,
            Reason::FoodShort | Reason::MoneyShort => 0.25,
            Reason::Ill(_) | Reason::Hurt(_) | Reason::Spent => 0.85,
            Reason::Nursing(_) => 0.75,
            _ => 0.15,
        }
    }

    /// The reason in the person's own words.
    pub fn say(&self, lang: Lang) -> String {
        let s = |en: &str, id: &str| lang.pick(en, id).to_owned();
        match self {
            Reason::Children(1) => s(
                "My little one needs me, and who else will look after them?",
                "Anakku masih kecil, siapa lagi yang mengurusnya?",
            ),
            Reason::Children(_) => s(
                "The little ones need feeding, and who else will do it?",
                "Anak-anak masih kecil; siapa lagi yang menyuapi mereka?",
            ),
            Reason::Household => s(
                "This house won't keep itself.",
                "Rumah ini tidak akan beres sendiri.",
            ),
            Reason::FoodShort => s(
                "We're running short of food at home.",
                "Persediaan makanan di rumah tinggal sedikit.",
            ),
            Reason::MoneyShort => s(
                "Money is tight. If I don't work, we don't eat.",
                "Uang kami tinggal sedikit. Kalau tidak bekerja, kami tidak makan.",
            ),
            Reason::Livelihood => s(
                "This work is what keeps food on our table.",
                "Dari pekerjaan inilah dapur kami tetap berasap.",
            ),
            Reason::Hungry => s(
                "I've had nothing to eat since morning.",
                "Perutku kosong sejak pagi.",
            ),
            Reason::Tired => s(
                "I'm worn out. I need to rest.",
                "Badanku sudah remuk, aku perlu istirahat.",
            ),
            Reason::Grieving => s("I am in mourning.", "Aku sedang berkabung."),
            Reason::Faith => s(
                "It is the hour of prayer, and that cannot wait.",
                "Sudah waktunya beribadah, dan itu tidak bisa ditunda.",
            ),
            Reason::Troubled => s(
                "Something is weighing on my mind.",
                "Ada yang mengganjal di pikiranku.",
            ),
            Reason::Lonely => s(
                "A person needs someone to talk to now and then.",
                "Sesekali orang perlu teman bicara.",
            ),
            Reason::Sweetheart => s(
                "There is someone I wish to see.",
                "Ada seseorang yang ingin kutemui.",
            ),
            Reason::Justice => s(
                "I am seeking justice for what was done.",
                "Aku menuntut keadilan atas apa yang terjadi.",
            ),
            Reason::Learning => s(
                "Learning doesn't come by itself.",
                "Ilmu tidak datang sendiri.",
            ),
            Reason::Young => s("I'm only a child.", "Aku kan masih anak-anak."),
            Reason::Done => s(
                "The day's work is done.",
                "Pekerjaan hari ini sudah selesai.",
            ),
            Reason::NoTrade => s(
                "I have no trade of that kind.",
                "Aku tidak punya pekerjaan semacam itu.",
            ),
            Reason::Danger { hazard, level } => {
                let wild = *level >= 60;
                match (hazard, wild) {
                    (Hazard::Flood, true) => s(
                        "The water's chest-high out there. Nobody goes out in this.",
                        "Air di luar sudah setinggi dada. Tak ada yang berani keluar.",
                    ),
                    (Hazard::Flood, false) => s(
                        "The water's still rising. I'm not wading out in that.",
                        "Airnya masih terus naik. Aku tak mau menerjang banjir.",
                    ),
                    (Hazard::Storm, true) => s(
                        "In wind like this? Roofs are flying off out there!",
                        "Dengan angin sekencang ini? Atap-atap rumah pada beterbangan!",
                    ),
                    (Hazard::Storm, false) => s(
                        "Listen to that wind. I'm not going out until it drops.",
                        "Dengar angin itu. Aku tak keluar sampai anginnya reda.",
                    ),
                    (Hazard::Lightning, _) => s(
                        "Not under this lightning. I value my life.",
                        "Tidak di bawah petir begini. Aku masih sayang nyawa.",
                    ),
                    (Hazard::Cold, _) => s(
                        "It's bitter out there. I'm staying by the fire.",
                        "Di luar dingin menusuk. Aku tetap di dekat api.",
                    ),
                    (Hazard::Drought, _) => s(
                        "The heat out there would kill you.",
                        "Panas di luar bisa membunuh orang.",
                    ),
                }
            }
            Reason::Bracing(Hazard::Flood) => s(
                "The river's rising. We're moving everything up high before it comes in.",
                "Sungai mulai naik. Kami memindahkan barang ke tempat tinggi sebelum air masuk.",
            ),
            Reason::Bracing(_) => s(
                "The sky's turning. I have to tie the roof down before the storm hits.",
                "Langit mulai berubah. Atap harus kuikat sebelum badai datang.",
            ),
            Reason::Fleeing(Hazard::Flood) => s(
                "The water's in the house. We're going up to higher ground.",
                "Air sudah masuk rumah. Kami mengungsi ke tempat yang lebih tinggi.",
            ),
            Reason::Fleeing(_) => s(
                "The house won't hold in this. We're getting out while we can.",
                "Rumah ini tak akan kuat. Kami pergi selagi masih bisa.",
            ),
            Reason::Helping => s(
                "Our neighbours are in trouble. I can't just sit here.",
                "Tetangga sedang kesusahan. Aku tak bisa diam saja.",
            ),
            Reason::Damaged => s(
                "The weather wrecked our house. It won't mend itself.",
                "Cuaca buruk merusak rumah kami. Tidak akan beres sendiri.",
            ),
            Reason::Drought { days } if *days > 0 => match lang {
                Lang::En => format!(
                    "Not a drop of rain in {days} days. Every hand is needed to carry water."
                ),
                Lang::Id => format!(
                    "Sudah {days} hari tak setetes hujan pun. Semua tangan dibutuhkan untuk mengangkut air."
                ),
            },
            Reason::Drought { .. } => s(
                "The wells are drying up. Every hand is needed to carry water.",
                "Sumur-sumur mulai kering. Semua tangan dibutuhkan untuk mengangkut air.",
            ),
            Reason::Ill(kind) => match lang {
                Lang::En => format!("I'm ill. It's {}.", kind.name().en),
                Lang::Id => format!("Aku sedang sakit, kena {}.", kind.name().id),
            },
            Reason::Hurt(site) => match lang {
                Lang::En => format!("My {} still hurts. I can hardly move.", site.name().en),
                Lang::Id => {
                    format!(
                        "Luka di {}ku masih sakit. Bergerak saja susah.",
                        site.name().id
                    )
                }
            },
            Reason::Spent => s(
                "I can hardly stand up.",
                "Berdiri saja aku hampir tidak kuat.",
            ),
            Reason::Nursing(name) => match lang {
                Lang::En => format!("{name} is ill. I can't leave them alone."),
                Lang::Id => format!("{name} sedang sakit. Aku tidak bisa meninggalkannya."),
            },
            Reason::Spectacle(Hazard::Flood) => s(
                "I've never seen the river this high!",
                "Belum pernah kulihat sungai setinggi ini!",
            ),
            Reason::Spectacle(_) => s(
                "Look at those waves! I've never seen the like.",
                "Lihat ombak itu! Belum pernah kulihat yang seperti ini.",
            ),
            Reason::NotMyTrade { named, theirs } => {
                let name =
                    |key: &str| job(key).map_or(key.to_owned(), |j| j.name.get(lang).to_owned());
                match (theirs, lang) {
                    (Some(t), Lang::En) => format!("I'm no {}. I'm a {}.", name(named), name(t)),
                    (Some(t), Lang::Id) => format!("Aku bukan {}. Aku {}.", name(named), name(t)),
                    (None, Lang::En) => format!("I'm no {}.", name(named)),
                    (None, Lang::Id) => format!("Aku bukan {}.", name(named)),
                }
            }
        }
    }
}

fn young_children(society: &Society, p: &Person) -> u32 {
    p.children
        .iter()
        .filter_map(|c| society.get(c))
        .filter(|c| c.alive() && c.age(society.date) < YOUNG)
        .count() as u32
}

/// Days of food in the house per mouth, and its money.
fn larder(society: &Society, p: &Person) -> (bool, bool) {
    society
        .households
        .get(p.household as usize)
        .map_or((false, false), |h| {
            let food_short = h.food < 4.0;
            let money_short = h.wallet < FOOD_PRICE * 10;
            (food_short, money_short)
        })
}

/// The worst danger the weather poses now, if any.
pub fn danger(society: &Society) -> Option<Reason> {
    let rules = &society.rules.nature;
    let s = society.nature.severity(rules);
    let (hazard, level) = s.worst_acute();
    (society.nature.reported && level >= rules.shelter_danger).then(|| Reason::Danger {
        hazard,
        level: (level * 100.0).round() as u8,
    })
}

fn drought(society: &Society) -> Reason {
    Reason::Drought {
        days: society.nature.dry_days,
    }
}

/// What keeps them in bed, if anything does.
fn ails(p: &Person) -> Option<Reason> {
    let b = &p.body;
    if b.need_of_care() < 0.35 {
        return None;
    }
    let (ill, pain) = (b.ill(), b.pain());
    Some(match (&b.illness, b.worst()) {
        (Some(x), _) if ill >= pain => Reason::Ill(x.kind),
        (_, Some(w)) if pain > 0.2 => Reason::Hurt(w.site),
        _ => Reason::Spent,
    })
}

/// Who they are looking after.
fn nurses(society: &Society, p: &Person) -> Option<Reason> {
    let i = society.idx(&p.id)?;
    let ailing: Vec<usize> = (0..society.people.len())
        .filter(|&k| society.people[k].body.need_of_care() > 0.2)
        .collect();
    let (k, _) = society.ward(i, &ailing)?;
    Some(Reason::Nursing(society.people[k].name.clone()))
}

/// Why they are doing what they are doing now.
pub fn why_doing(society: &Society, p: &Person) -> Reason {
    let (food_short, money_short) = larder(society, p);
    let kids = young_children(society, p);
    let hazard = || {
        let s = society.nature.severity(&society.rules.nature);
        s.worst_acute().0
    };
    match p.doing {
        Activity::Shelter => danger(society).unwrap_or(Reason::Danger {
            hazard: hazard(),
            level: 30,
        }),
        Activity::Prepare => Reason::Bracing(
            society
                .nature
                .warning(&society.rules.nature)
                .map_or_else(hazard, |w| w.0),
        ),
        Activity::Flee => Reason::Fleeing(hazard()),
        Activity::Rescue => Reason::Helping,
        Activity::Repair => Reason::Damaged,
        Activity::FetchWater => drought(society),
        Activity::Watch => Reason::Spectacle(hazard()),
        Activity::Ail => ails(p).unwrap_or(Reason::Tired),
        Activity::Nurse => nurses(society, p).unwrap_or(Reason::Household),
        Activity::Family if kids > 0 => Reason::Children(kids),
        Activity::Family | Activity::Shop if food_short => Reason::FoodShort,
        Activity::Family | Activity::Shop => Reason::Household,
        Activity::Work if money_short => Reason::MoneyShort,
        Activity::Work if food_short => Reason::FoodShort,
        Activity::Work => Reason::Livelihood,
        Activity::Eat => Reason::Hungry,
        Activity::Sleep => Reason::Tired,
        Activity::Leisure if p.needs.get(Need::Rest) < 0.4 => Reason::Tired,
        Activity::Leisure => Reason::Done,
        Activity::Worship => Reason::Faith,
        Activity::Mourn => Reason::Grieving,
        Activity::Brood | Activity::Scheme | Activity::Steal => Reason::Troubled,
        Activity::Socialize => Reason::Lonely,
        Activity::Court => Reason::Sweetheart,
        Activity::Petition => Reason::Justice,
        Activity::Study => Reason::Learning,
        Activity::Play => Reason::Young,
        Activity::Beg if food_short => Reason::FoodShort,
        Activity::Beg => Reason::MoneyShort,
    }
}

/// What stands in the way of switching to `target`, if anything. `trade`
/// is the job named by the speaker, when one was.
pub fn objection(
    society: &Society,
    p: &Person,
    target: Activity,
    trade: Option<&str>,
) -> Option<Reason> {
    if let Some(named) = trade {
        if p.job.as_deref() != Some(named) {
            return Some(Reason::NotMyTrade {
                named: named.to_owned(),
                theirs: p.job.clone(),
            });
        }
    }
    if target == p.doing {
        return None;
    }
    // Whoever is ill or hurt does nothing but rest.
    let rest = matches!(
        target,
        Activity::Leisure | Activity::Sleep | Activity::Eat | Activity::Ail
    );
    if let Some(r) = ails(p).filter(|_| !rest) {
        return Some(r);
    }
    // In a storm or flood nobody goes out for ordinary business.
    let safe = matches!(
        target,
        Activity::Shelter
            | Activity::Flee
            | Activity::Family
            | Activity::Leisure
            | Activity::Sleep
            | Activity::Eat
            | Activity::Prepare
    );
    if !safe {
        if let Some(d) = danger(society) {
            if target != Activity::Rescue || matches!(d, Reason::Danger { level: 60.., .. }) {
                return Some(d);
            }
        }
    }
    if matches!(
        p.doing,
        Activity::Flee | Activity::Rescue | Activity::Prepare
    ) && target != Activity::Shelter
    {
        return Some(why_doing(society, p));
    }
    if target == Activity::Work && p.job.is_none() {
        return Some(if p.age(society.date) < 14 {
            Reason::Young
        } else {
            Reason::NoTrade
        });
    }
    let kids = young_children(society, p);
    let held = match p.doing {
        Activity::Family if kids > 0 && target != Activity::Eat => Some(Reason::Children(kids)),
        Activity::Eat => Some(Reason::Hungry),
        Activity::Mourn => Some(Reason::Grieving),
        Activity::Sleep => Some(Reason::Tired),
        Activity::Worship => Some(Reason::Faith),
        _ => None,
    };
    held.or_else(|| {
        let (food_short, money_short) = larder(society, p);
        match target {
            Activity::Work | Activity::Shop | Activity::Worship | Activity::Study
                if p.needs.get(Need::Rest) < 0.25 =>
            {
                Some(Reason::Tired)
            }
            Activity::Leisure | Activity::Play | Activity::Socialize | Activity::Sleep
                if p.job.is_some() && money_short =>
            {
                Some(Reason::MoneyShort)
            }
            Activity::Leisure | Activity::Play | Activity::Socialize if food_short => {
                Some(Reason::FoodShort)
            }
            _ => None,
        }
    })
}

/// How to say "do <activity>" for this person: their trade's verb for work.
pub fn verb(p: &Person, activity: Activity, lang: Lang) -> String {
    if activity == Activity::Work {
        if let Some(t) = p.job.as_deref().and_then(trade_words) {
            return t.verb.get(lang).to_owned();
        }
    }
    let (en, id) = match activity {
        Activity::Sleep => ("sleep", "tidur"),
        Activity::Eat => ("eat", "makan"),
        Activity::Work => ("work", "bekerja"),
        Activity::Worship => ("pray", "beribadah"),
        Activity::Socialize => ("go and chat", "mengobrol"),
        Activity::Court => ("go courting", "berkencan"),
        Activity::Family => ("look after the house", "mengurus rumah"),
        Activity::Leisure => ("rest", "beristirahat"),
        Activity::Shop => ("buy supplies", "berbelanja"),
        Activity::Study => ("study", "belajar"),
        Activity::Play => ("play", "bermain"),
        Activity::Brood => ("sit alone", "menyendiri"),
        Activity::Mourn => ("mourn", "berkabung"),
        Activity::Petition => ("seek justice", "menuntut keadilan"),
        Activity::Scheme => ("meet in secret", "bertemu diam-diam"),
        Activity::Beg => ("beg", "meminta-minta"),
        Activity::Steal => ("steal", "mencuri"),
        Activity::Shelter => ("take shelter", "berteduh"),
        Activity::Prepare => ("get the house ready", "bersiap-siap"),
        Activity::Flee => ("leave for higher ground", "mengungsi"),
        Activity::Rescue => ("help the neighbours", "menolong tetangga"),
        Activity::Repair => ("mend the house", "memperbaiki rumah"),
        Activity::FetchWater => ("fetch water", "mengambil air"),
        Activity::Watch => ("watch the storm", "menonton badai"),
        Activity::Ail => ("lie down", "berbaring"),
        Activity::Nurse => ("look after the sick", "merawat yang sakit"),
    };
    lang.pick(en, id).to_owned()
}

/// Where an activity takes a person, when it is clear.
pub fn place_for(p: &Person, activity: Activity) -> Option<crate::work::Place> {
    use crate::work::Place;
    match activity {
        Activity::Work => p.job.as_deref().and_then(job).map(|j| j.place),
        Activity::Shelter
        | Activity::Prepare
        | Activity::Repair
        | Activity::Family
        | Activity::Sleep
        | Activity::Rescue
        | Activity::Ail
        | Activity::Nurse
        | Activity::Leisure => Some(Place::Home),
        Activity::Flee | Activity::Worship | Activity::Mourn => Some(Place::Shrine),
        Activity::FetchWater | Activity::Watch => Some(Place::Water),
        Activity::Shop => Some(Place::Market),
        _ => None,
    }
}

/// What their work is done with, as they would say it ("my loom").
pub fn tools(p: &Person, lang: Lang) -> Option<&'static str> {
    p.job
        .as_deref()
        .and_then(trade_words)
        .map(|t| t.tools.get(lang))
}
