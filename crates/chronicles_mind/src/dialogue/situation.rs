//! Why a person is doing what they are doing, and what keeps them from
//! doing something else. Both the mind's own replies and the voice's brief
//! draw on this, so a person can explain themself and give real reasons
//! when they turn a suggestion down.
use super::lexicon::trade_words;
use crate::lang::Lang;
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
}

impl Reason {
    /// How strongly it holds them back, `[0, 1]`.
    pub fn weight(&self) -> f32 {
        match self {
            Reason::Grieving => 0.7,
            Reason::Children(_) | Reason::Young => 0.5,
            Reason::Hungry | Reason::Faith | Reason::Tired => 0.4,
            Reason::NoTrade | Reason::NotMyTrade { .. } => 1.0,
            Reason::FoodShort | Reason::MoneyShort => 0.25,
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

/// Why they are doing what they are doing now.
pub fn why_doing(society: &Society, p: &Person) -> Reason {
    let (food_short, money_short) = larder(society, p);
    let kids = young_children(society, p);
    match p.doing {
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
    };
    lang.pick(en, id).to_owned()
}

/// What their work is done with, as they would say it ("my loom").
pub fn tools(p: &Person, lang: Lang) -> Option<&'static str> {
    p.job
        .as_deref()
        .and_then(trade_words)
        .map(|t| t.tools.get(lang))
}
