//! What two people do with each other besides talking: a hand is given, arms
//! are opened, a kiss, a walk hand in hand, somebody is carried.
//!
//! Either may want it. The player asks in words ("boleh aku peluk kamu?") or
//! simply reaches out; the listener may do it of their own accord, as a wife
//! kisses her husband goodbye and somebody who was comforted falls into the
//! arms of a friend. Whether the other takes it is theirs to say: it depends
//! on how near they are, on what lies between them, on custom and on who is
//! looking. Nobody is touched who has said no.
//!
//! Nothing but a handshake or a bow over the hand happens with somebody who
//! is not grown up, and no lovers' kiss between kin.
use super::judge::{Scene, status};
use super::perform::facet_or;
use super::{Speaker, Stance};
use crate::act::Act;
use crate::bond::{Bond, Kin, Romance};
use crate::family::attraction;
use crate::lang::{Bi, Lang};
use crate::person::Person;
use crate::personality::Facet;
use crate::rand::{clamp01, roll};
use crate::society::Society;
use crate::soul::{Disposition, Emotion, Need, Sex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Touch {
    Handshake,
    /// The younger bows over the elder's hand and lays it to the forehead.
    Salim,
    Hug,
    KissCheek,
    KissBrow,
    KissLips,
    /// They walk on like that until one lets go.
    HandInHand,
    /// In the arms, until the other is put down.
    Carry,
}

impl Touch {
    pub const ALL: [Touch; 8] = [
        Touch::Handshake,
        Touch::Salim,
        Touch::Hug,
        Touch::KissCheek,
        Touch::KissBrow,
        Touch::KissLips,
        Touch::HandInHand,
        Touch::Carry,
    ];

    /// Whether it goes on until somebody ends it.
    pub fn lasts(self) -> bool {
        matches!(self, Touch::HandInHand | Touch::Carry)
    }

    pub fn name(self) -> Bi {
        match self {
            Touch::Handshake => Bi::new("handshake", "jabat tangan"),
            Touch::Salim => Bi::new("bow over the hand", "salim"),
            Touch::Hug => Bi::new("hug", "pelukan"),
            Touch::KissCheek => Bi::new("kiss on the cheek", "cium pipi"),
            Touch::KissBrow => Bi::new("kiss on the forehead", "cium kening"),
            Touch::KissLips => Bi::new("kiss", "ciuman"),
            Touch::HandInHand => Bi::new("holding hands", "bergandengan tangan"),
            Touch::Carry => Bi::new("carrying", "gendongan"),
        }
    }

    /// What the one who begins it does, as a stage direction.
    pub fn reaches(self) -> Bi {
        match self {
            Touch::Handshake => Bi::new("holds out a hand", "mengulurkan tangan"),
            Touch::Salim => Bi::new(
                "reaches for the hand to bow over it",
                "meraih tangan untuk salim",
            ),
            Touch::Hug => Bi::new("opens their arms", "membuka lengan hendak memeluk"),
            Touch::KissCheek => {
                Bi::new("leans in to kiss the cheek", "mendekat hendak mencium pipi")
            }
            Touch::KissBrow => Bi::new(
                "leans in to kiss the forehead",
                "mendekat hendak mencium kening",
            ),
            Touch::KissLips => Bi::new("leans in for a kiss", "mendekat hendak mencium"),
            Touch::HandInHand => Bi::new("reaches for their hand", "meraih tangan untuk digandeng"),
            Touch::Carry => Bi::new("bends to lift them up", "membungkuk hendak menggendong"),
        }
    }

    /// How near two have to be for it, from 0 to 1.
    fn asks(self) -> f32 {
        match self {
            Touch::Handshake => 0.0,
            Touch::Salim => 0.05,
            Touch::Hug => 0.36,
            Touch::KissCheek | Touch::KissBrow | Touch::HandInHand => 0.46,
            Touch::Carry => 0.50,
            Touch::KissLips => 0.52,
        }
    }

    /// How much good it does somebody who takes it gladly.
    fn warms(self) -> f32 {
        match self {
            Touch::Handshake => 0.010,
            Touch::Salim => 0.016,
            Touch::Hug => 0.035,
            Touch::KissCheek | Touch::KissBrow => 0.036,
            Touch::KissLips => 0.042,
            Touch::HandInHand => 0.028,
            Touch::Carry => 0.030,
        }
    }

    /// How far it goes when it is not wanted.
    fn offends(self) -> f32 {
        match self {
            Touch::Handshake | Touch::Salim => 0.0,
            Touch::HandInHand => 0.35,
            Touch::Hug => 0.45,
            Touch::Carry => 0.60,
            Touch::KissCheek | Touch::KissBrow => 0.75,
            Touch::KissLips => 1.0,
        }
    }
}

impl Wish {
    /// What the player does to begin it when no word is said.
    pub fn begins(&self, lang: Lang) -> &'static str {
        let (en, id) = match (self.touch, self.giver) {
            (Touch::Carry, Speaker::Npc) => (
                "holds out their arms to be carried",
                "merentangkan tangan minta digendong",
            ),
            (Touch::KissCheek | Touch::KissBrow | Touch::KissLips, Speaker::Npc) => (
                "tilts their face for a kiss",
                "mendekatkan wajah minta dicium",
            ),
            _ => return self.touch.reaches().get(lang),
        };
        lang.pick(en, id)
    }
}

/// Something one of the two wants to do with the other. `giver` is the one
/// who kisses, leads, carries or bows; for a hug and a handshake the one who
/// begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wish {
    pub touch: Touch,
    pub giver: Speaker,
    /// Only "a kiss" was said: which kind is for the two to know.
    #[serde(default)]
    pub open: bool,
}

/// Why somebody does not want it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// One of them is not grown up.
    Young,
    Kin,
    /// One of them is married to somebody else.
    Taken,
    /// Something lies between them.
    Sore,
    Afraid,
    /// They are not that near.
    Distant,
    /// They like them, but not like that.
    Unwilling,
    Watched,
    /// Not before the wedding.
    Unwed,
    Heavy,
    /// Again and again.
    Enough,
    /// Any other time: there is a storm, or it is a child of the house.
    Later,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Welcome {
    Gladly,
    Willing,
    Shy,
    Refused(Refusal),
}

/// What comes of it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub wish: Wish,
    /// Who wanted it.
    pub by: Speaker,
    pub welcome: Welcome,
    /// How dear the two are to each other, from 0 to 1.
    pub warmth: f32,
    /// How much one of them needs to be held, from 0 to 1.
    pub comfort: f32,
    /// How often they have said no today already.
    #[serde(default)]
    pub pressed: u32,
}

impl Answer {
    pub fn accepted(&self) -> bool {
        !matches!(self.welcome, Welcome::Refused(_))
    }

    /// True when a stronger player can physically lift an unwilling NPC into a
    /// struggling carry (all refusals except `Heavy`, which means too heavy).
    pub fn can_overpower(&self, society: &Society, giver: &Person, target: &Person) -> bool {
        self.wish.touch == Touch::Carry
            && self.wish.giver == Speaker::Player
            && matches!(self.welcome, Welcome::Refused(why) if why != Refusal::Heavy)
            && lifts(society, giver, target)
    }

    /// Somebody who was told no, and goes on.
    pub fn forced(&self) -> bool {
        self.pressed > 0
            && self.wish.touch.offends() > 0.3
            && matches!(
                self.welcome,
                Welcome::Refused(
                    Refusal::Young
                        | Refusal::Kin
                        | Refusal::Taken
                        | Refusal::Sore
                        | Refusal::Afraid
                        | Refusal::Distant
                        | Refusal::Unwilling
                )
            )
    }
}

/// Words that tell of another time.
const TOLD: &[&str] = &[
    "kemarin",
    "tadi",
    "pernah",
    "sempat",
    "yesterday",
    "once",
    "ago",
    "was",
    "were",
    "used",
    "did",
    "had",
];
const ME: &[&str] = &["aku", "saya", "hamba", "gue", "gua", "daku"];
const YOU: &[&str] = &["kamu", "kau", "engkau", "anda", "lu", "lo", "you"];
/// Words that turn it round when they come before the verb.
const NOT: &[&str] = &[
    "jangan", "tidak", "tak", "nggak", "gak", "enggak", "ogah", "stop", "berhenti", "don't",
    "dont", "not", "never", "won't", "can't", "no", "lepaskan",
];

/// What the words ask for, if they ask to touch. `named` when they speak of
/// somebody else.
pub(super) fn heard(tokens: &[String], named: bool) -> Option<Wish> {
    if named {
        return None;
    }
    let has = |w: &str| tokens.iter().any(|t| t == w);
    // "Did you" asks of the past; "boleh aku peluk dulu" does not tell of it.
    let asks = [
        "boleh", "bolehkah", "mau", "maukah", "may", "can", "sini", "ayo", "yuk", "let",
    ]
    .iter()
    .any(|w| has(w));
    if !asks && TOLD.iter().any(|w| tokens.iter().any(|t| t == w)) {
        return None;
    }
    let find = |roots: &[&str]| {
        tokens
            .iter()
            .position(|t| roots.iter().any(|r| t.contains(r)))
    };
    let exact = |words: &[&str]| tokens.iter().position(|t| words.contains(&t.as_str()));
    let near = |words: &[&str]| {
        tokens
            .iter()
            .any(|t| words.iter().any(|w| t.starts_with(w)))
    };
    let hand = near(&["tangan", "hand", "jemari"]);

    let (touch, at, open) = if let Some(at) = find(&["gendong"])
        .or_else(|| exact(&["carry"]))
        .or_else(|| exact(&["lift", "pick"]).filter(|_| has("up")))
    {
        (Touch::Carry, at, false)
    } else if let Some(at) = find(&["gandeng"]) {
        (Touch::HandInHand, at, false)
    } else if let Some(at) = find(&["cium", "kecup"])
        .or_else(|| exact(&["kiss"]))
        .filter(|_| !near(&["bau", "aroma", "wangi", "harum", "busuk", "asap", "goodbye"]))
    {
        if hand {
            (Touch::Salim, at, false)
        } else if near(&["pipi", "cheek"]) {
            (Touch::KissCheek, at, false)
        } else if near(&["kening", "dahi", "forehead", "brow"]) {
            (Touch::KissBrow, at, false)
        } else {
            (
                Touch::KissLips,
                at,
                !near(&["bibir", "lip", "mulut", "mouth"]),
            )
        }
    } else if let Some(at) = exact(&["salim", "sungkem"]) {
        (Touch::Salim, at, false)
    } else if let Some(at) = find(&["peluk", "dekap", "rangkul"])
        .or_else(|| exact(&["hug", "embrace", "cuddle"]))
        .or_else(|| exact(&["hold"]).filter(|&i| tokens.get(i + 1).is_some_and(|t| t == "me")))
    {
        (Touch::Hug, at, false)
    } else if let Some(at) = find(&["jabat"])
        .filter(|_| hand)
        .or_else(|| exact(&["salaman", "bersalaman", "handshake"]))
        .or_else(|| exact(&["shake"]).filter(|_| hand))
    {
        (Touch::Handshake, at, false)
    } else {
        let at = find(&["pegang", "genggam"])
            .or_else(|| exact(&["hold", "take"]))
            .filter(|_| hand)?;
        (Touch::HandInHand, at, false)
    };
    // "Dulu aku menggendongmu" tells of the past; "salaman dulu" does not.
    let earlier = !asks && tokens[..at].iter().any(|t| t == "dulu");
    if earlier
        || tokens[at.saturating_sub(3)..at]
            .iter()
            .any(|t| NOT.contains(&t.as_str()))
    {
        return None;
    }
    let word = tokens[at].as_str();
    let next = tokens.get(at + 1).map_or("", String::as_str);
    let before = at.checked_sub(1).map_or("", |i| tokens[i].as_str());
    let mine = |t: &str| ME.contains(&t) || t == "i";
    let yours = |t: &str| YOU.contains(&t);
    let first = tokens[..at].iter().rev().find(|t| mine(t) || yours(t));
    let passive = word.starts_with("di") && word.len() > 6;
    let giver = if passive {
        // "Aku mau digendong", "minta dipeluk"; but "mau digendong?" offers.
        if first.is_some_and(|t| mine(t)) || has("minta") || has("ingin") {
            Speaker::Npc
        } else {
            Speaker::Player
        }
    } else if next == "me" || (mine(next) && next != "i") && !mine(before) {
        Speaker::Npc
    } else {
        Speaker::Player
    };
    Some(Wish { touch, giver, open })
}

/// Strength against weight, both against a grown man's.
pub fn lifts(society: &Society, who: &Person, whom: &Person) -> bool {
    if who.body.vigour < 0.35 {
        return false;
    }
    let build = |p: &Person| if p.sex == Sex::Female { 0.80 } else { 1.0 };
    let age = who.age(society.date) as f32;
    let years = if age < 50.0 {
        1.0
    } else {
        (1.0 - (age - 50.0) * 0.016).max(0.4)
    };
    let strong = if who.sex == Sex::Female { 0.72 } else { 1.0 };
    1.15 * strong * years >= build(whom)
}

/// How near the other is to this person.
pub(super) fn nearness(b: &Bond) -> f32 {
    let tie = match (b.kin, b.romance) {
        (Some(Kin::Spouse), _) | (_, Romance::Married) => 0.26,
        (_, Romance::Courting | Romance::Betrothed) => 0.18,
        (Some(k), _) => 0.16 * k.closeness(),
        _ => 0.0,
    };
    clamp01(0.72 * b.affection.max(0.0) + 0.22 * b.familiarity + tie)
}

/// They take somebody who has lost somebody into their arms, when the two are
/// near enough and it is their way.
pub(super) fn consoles(
    society: &Society,
    npc: &Person,
    player: &Person,
    scene: &Scene,
) -> Option<Answer> {
    let near = nearness(npc.bonds.get(&player.id)?);
    let warm = 0.5 * facet_or(npc, Facet::Sentimentality, npc.traits.emotionality)
        + 0.5 * facet_or(npc, Facet::Gentleness, npc.traits.agreeableness);
    if roll(scene.seed, &[0x7043_4801, 9]) >= 0.2 + 0.6 * warm + 0.6 * (near - 0.3) {
        return None;
    }
    let wish = Wish {
        touch: Touch::Hug,
        giver: Speaker::Npc,
        open: false,
    };
    let times = npc.memory.touched(&player.id, Touch::Hug, society.day);
    let welcome = welcome(society, npc, player, wish, times, scene.audience);
    if matches!(welcome, Welcome::Refused(_)) {
        return None;
    }
    Some(Answer {
        wish,
        by: Speaker::Npc,
        welcome,
        warmth: near,
        comfort: distress(npc),
        pressed: 0,
    })
}

/// How low somebody is, and in want of an arm around them.
pub fn distress(p: &Person) -> f32 {
    let a = &p.affect;
    clamp01(
        a.get(Emotion::Grief)
            .max(a.get(Emotion::Sadness))
            .max(0.8 * a.get(Emotion::Fear))
            + 0.3 * (a.stress - 0.4).max(0.0),
    )
}

/// Which kiss is meant when only "a kiss" was said.
fn settle(npc: &Person, player: &Person, wish: Wish) -> Wish {
    if !wish.open {
        return wish;
    }
    let b = npc.bonds.get(&player.id);
    let family = b.is_some_and(|b| b.kin.is_some_and(|k| k != Kin::Spouse));
    Wish {
        touch: if family { Touch::KissCheek } else { wish.touch },
        open: false,
        ..wish
    }
}

/// Whether `npc` takes it from `other`. `times` is how often the two have
/// done just this today, `audience` how many are looking.
pub fn welcome(
    society: &Society,
    npc: &Person,
    other: &Person,
    wish: Wish,
    times: u32,
    audience: f32,
) -> Welcome {
    use Welcome::{Gladly, Refused, Shy, Willing};
    let rules = &society.rules;
    let today = society.date;
    let t = wish.touch;
    let b = npc.bonds.get(&other.id).cloned().unwrap_or_default();
    let grown = rules.adult_age.max(18);
    let hands = matches!(t, Touch::Handshake | Touch::Salim);
    if !hands && (npc.age(today) < grown || other.age(today) < grown) {
        // A child of the house is only told to wait.
        let house = b.kin.is_some() && !matches!(t, Touch::KissLips | Touch::KissCheek);
        return Refused(if house {
            Refusal::Later
        } else {
            Refusal::Young
        });
    }
    let spouse = b.kin == Some(Kin::Spouse) || b.romance == Romance::Married;
    let family = b.kin.is_some() && !spouse;
    let lovers = spouse || matches!(b.romance, Romance::Courting | Romance::Betrothed);
    let low = distress(npc);
    if b.fear > 0.45 && !hands {
        return Refused(Refusal::Afraid);
    }
    let grudge = npc
        .grievances
        .iter()
        .any(|g| g.against == other.id && g.open());
    let sore = b.resentment + if grudge { 0.25 } else { 0.0 };
    // A hand held out over a quarrel may still be taken.
    if sore > if hands { 0.55 } else { 0.30 } || b.affection < if hands { -0.45 } else { -0.10 } {
        return Refused(Refusal::Sore);
    }
    if family && t == Touch::KissLips {
        return Refused(Refusal::Kin);
    }
    let taken = npc.spouse.as_ref().is_some_and(|s| *s != other.id)
        || other.spouse.as_ref().is_some_and(|s| *s != npc.id);
    let tender = !hands && t != Touch::Hug && !family;
    if tender && !lovers && taken {
        return Refused(Refusal::Taken);
    }
    let custom = npc.values.tradition;
    if t == Touch::KissLips && !spouse {
        let pull = attraction(society.seed, npc, other, today).max(b.attraction);
        if pull < 0.35 || b.romance == Romance::Spurned {
            return Refused(Refusal::Unwilling);
        }
        if custom > 0.64 && lovers {
            return Refused(Refusal::Unwed);
        }
        if !lovers && !(b.romance == Romance::Interested && b.affection > 0.5) {
            return Refused(Refusal::Distant);
        }
    }
    if tender && audience > 0.5 && custom > 0.55 && !(spouse && t == Touch::HandInHand) {
        return Refused(Refusal::Watched);
    }
    if t == Touch::Carry {
        let able = match wish.giver {
            Speaker::Npc => lifts(society, npc, other),
            Speaker::Player => lifts(society, other, npc),
        };
        if !able {
            return Refused(Refusal::Heavy);
        }
    }
    if super::situation::danger(society).is_some()
        && !matches!(t, Touch::Hug | Touch::HandInHand | Touch::Carry)
    {
        return Refused(Refusal::Later);
    }
    if times >= if hands { 2 } else { 4 } {
        return Refused(Refusal::Enough);
    }
    let traits = &npc.traits;
    let shy = npc.has(Disposition::Shy);
    let mixed = npc.sex != other.sex && !family && !lovers;
    let asks = t.asks()
        - 0.12 * (facet_or(npc, Facet::Sociability, traits.extraversion) - 0.5)
        - 0.12 * (facet_or(npc, Facet::Sentimentality, traits.emotionality) - 0.5)
        + if shy && !lovers { 0.05 } else { 0.0 }
        + if mixed && !hands { 0.14 * custom } else { 0.0 }
        + if hands { 0.0 } else { 0.10 * audience * custom }
        // Whoever is low takes comfort where they can trust.
        - if t == Touch::Hug && b.trust() > 0.45 { 0.28 * low } else { 0.0 };
    let margin = nearness(&b) - asks;
    if margin < 0.0 && !hands {
        return Refused(Refusal::Distant);
    }
    let bold = facet_or(npc, Facet::SocialBoldness, traits.extraversion);
    let blushes = tender && !spouse || t == Touch::KissLips && bold < 0.35;
    if blushes && (shy || bold < 0.55 || audience > 0.3) {
        Shy
    } else if margin > 0.16 || t == Touch::Hug && low > 0.45 {
        Gladly
    } else {
        Willing
    }
}

/// How the player's wish is answered.
pub(super) fn answer(
    society: &Society,
    npc: &Person,
    player: &Person,
    wish: Wish,
    audience: f32,
) -> Answer {
    let wish = settle(npc, player, wish);
    // Nobody bows over the hand of somebody younger.
    let elder = npc.age(society.date) as i32 - player.age(society.date) as i32;
    let wish = if wish.touch == Touch::Salim && npc.kin_of(&player.id) != Some(Kin::Spouse) {
        let above = status(society, npc) - status(society, player);
        let giver = if elder as f32 + 40.0 * above >= 0.0 {
            Speaker::Player
        } else {
            Speaker::Npc
        };
        Wish { giver, ..wish }
    } else {
        wish
    };
    let times = npc.memory.touched(&player.id, wish.touch, society.day);
    let b = npc.bonds.get(&player.id);
    Answer {
        wish,
        by: Speaker::Player,
        welcome: welcome(society, npc, player, wish, times, audience),
        warmth: b.map_or(0.0, nearness),
        comfort: distress(npc),
        pressed: npc.memory.pressed(&player.id, society.day),
    }
}

/// What it does to the bond and the heart: affection, trust, resentment, fear.
pub(super) fn weigh(npc: &Person, player: &Person, a: &Answer) -> [f32; 4] {
    let t = a.wish.touch;
    let b = npc.bonds.get(&player.id).cloned().unwrap_or_default();
    match a.welcome {
        Welcome::Gladly => [
            t.warms() * (1.0 + 0.6 * a.comfort),
            0.25 + 0.3 * a.comfort,
            0.0,
            0.0,
        ],
        Welcome::Willing => [0.6 * t.warms(), 0.12, 0.0, 0.0],
        Welcome::Shy => [0.8 * t.warms(), 0.15, 0.0, 0.0],
        Welcome::Refused(why) => {
            // Coming from somebody near it is only the wrong moment.
            let far = 1.0 - 0.8 * nearness(&b);
            let k = match why {
                Refusal::Heavy
                | Refusal::Enough
                | Refusal::Watched
                | Refusal::Unwed
                | Refusal::Later => 0.0,
                Refusal::Sore | Refusal::Afraid => 0.6,
                Refusal::Young | Refusal::Kin | Refusal::Taken => 1.0,
                Refusal::Distant | Refusal::Unwilling => 0.8,
            };
            let cost = t.offends() * k * far * if a.forced() { 1.8 } else { 1.0 };
            [
                -0.05 * cost,
                -0.5 * cost,
                0.035 * cost,
                if why == Refusal::Afraid {
                    0.06 * t.offends()
                } else {
                    0.02 * cost
                },
            ]
        }
    }
}

/// What being held, or having to push somebody away, does to the heart.
pub(super) fn felt(npc: &mut Person, a: &Answer) {
    let near = !matches!(a.wish.touch, Touch::Handshake | Touch::Salim);
    match a.welcome {
        Welcome::Refused(why) => {
            if !matches!(why, Refusal::Later | Refusal::Heavy | Refusal::Enough)
                && a.wish.giver == Speaker::Player
            {
                let bonus = if a.wish.touch == Touch::Carry {
                    0.16
                } else {
                    0.0
                };
                npc.affect
                    .feel(Emotion::Anger, (0.22 + bonus) * a.wish.touch.offends());
            }
            if a.forced() || why == Refusal::Afraid {
                npc.affect
                    .feel(Emotion::Fear, 0.12 * a.wish.touch.offends());
                npc.affect
                    .feel(Emotion::Anger, 0.15 * a.wish.touch.offends());
            }
        }
        _ => {
            let k = if near { 1.0 } else { 0.3 };
            npc.needs.add(Need::Belonging, 0.10 * k);
            npc.affect.feel(Emotion::Joy, 0.05 * k * (0.4 + a.warmth));
            if near {
                npc.needs.add(Need::Intimacy, 0.14);
                npc.needs.add(Need::Comfort, 0.05);
                npc.affect.stress *= 0.90;
            }
            if matches!(a.wish.touch, Touch::KissLips | Touch::HandInHand) {
                npc.affect.feel(Emotion::Love, 0.10);
            }
        }
    }
}

/// How somebody stands who takes it so.
pub(super) fn stance(npc: &Person, a: &Answer) -> Stance {
    if a.forced() {
        let timid = npc.has(Disposition::Timid) || npc.has(Disposition::Shy);
        return match a.pressed {
            1 if timid => Stance::Afraid,
            1 => Stance::Angry,
            _ => Stance::Leaving,
        };
    }
    match (a.welcome, a.wish.touch) {
        (Welcome::Refused(why), touch) => match why {
            Refusal::Heavy | Refusal::Enough | Refusal::Later => Stance::Warm,
            Refusal::Watched | Refusal::Unwed => Stance::Flustered,
            Refusal::Afraid => Stance::Afraid,
            Refusal::Sore if npc.has(Disposition::HotTempered) => Stance::Angry,
            Refusal::Sore => Stance::Cold,
            Refusal::Taken
            | Refusal::Distant
            | Refusal::Unwilling
            | Refusal::Kin
            | Refusal::Young
                if a.wish.giver == Speaker::Player =>
            {
                if matches!(
                    touch,
                    Touch::Hug
                        | Touch::Carry
                        | Touch::KissCheek
                        | Touch::KissBrow
                        | Touch::KissLips
                ) {
                    Stance::Angry
                } else {
                    Stance::Offended
                }
            }
            _ => Stance::Uncomfortable,
        },
        (_, Touch::Handshake | Touch::Salim) => Stance::Warm,
        (_, Touch::Hug) if a.comfort > 0.35 => Stance::Moved,
        (Welcome::Shy, _) => Stance::Flustered,
        (Welcome::Gladly, _) => Stance::Pleased,
        (Welcome::Willing, _) => Stance::Warm,
    }
}

/// What the listener does of their own accord as they answer, if anything.
pub(super) fn moved_to(
    society: &Society,
    npc: &Person,
    player: &Person,
    acts: &[Act],
    stance: Stance,
    scene: &Scene,
) -> Option<Answer> {
    let (audience, turn, seed) = (scene.audience, scene.turn, scene.seed);
    let b = npc.bonds.get(&player.id)?;
    let near = nearness(b);
    let spouse = b.kin == Some(Kin::Spouse) || b.romance == Romance::Married;
    let lovers = spouse || matches!(b.romance, Romance::Courting | Romance::Betrothed);
    let low = distress(npc);
    let elder = player.age(society.date) as i32 - npc.age(society.date) as i32;
    let reveres = match b.kin {
        Some(Kin::Parent | Kin::Grandparent | Kin::ParentInLaw) => true,
        // Wives bow over their husband's hand where custom is strong.
        Some(Kin::Spouse) => npc.sex == Sex::Female && npc.values.tradition > 0.5,
        _ => elder >= 25 && b.respect > 0.15 && npc.values.tradition > 0.5,
    };
    let warm = 0.5 * facet_or(npc, Facet::Sentimentality, npc.traits.emotionality)
        + 0.5 * facet_or(npc, Facet::Liveliness, npc.traits.extraversion);
    let at = |key: u64| roll(seed, &[0x7043_4801, key]);
    let kiss = |key: u64| match (at(key), npc.sex) {
        (x, _) if x < 0.45 => Touch::KissCheek,
        (_, Sex::Male) => Touch::KissBrow,
        (x, _) if x < 0.75 && lovers => Touch::KissLips,
        _ => Touch::KissCheek,
    };
    let has = |a: Act| acts.contains(&a);
    let good = matches!(
        stance,
        Stance::Warm | Stance::Polite | Stance::Pleased | Stance::Engaged | Stance::Moved
    );
    if stance.is_hostile() {
        return None;
    }
    let touch = if has(Act::Farewell) && b.resentment < 0.2 && turn > 0 {
        if spouse && at(1) < 0.75 {
            if reveres && at(2) < 0.55 {
                Touch::Salim
            } else {
                kiss(3)
            }
        } else if reveres && at(1) < 0.8 {
            Touch::Salim
        } else if near > 0.55 && at(1) < 0.45 * warm + 0.2 {
            Touch::Hug
        } else {
            return None;
        }
    } else if stance == Stance::Moved {
        // Held in for a long time, and now somebody is kind.
        let pull = 0.25 + 0.5 * warm + 0.5 * low + 0.5 * (near - 0.4);
        if at(4) >= pull {
            return None;
        }
        if lovers && low < 0.3 && at(5) < 0.35 {
            kiss(6)
        } else {
            Touch::Hug
        }
    } else if has(Act::Greet) && turn == 0 && good {
        if reveres && !spouse && at(7) < 0.8 {
            Touch::Salim
        } else if b.familiarity < 0.08 && b.kin.is_none() && at(7) < 0.35 + 0.3 * warm {
            Touch::Handshake
        } else if near > 0.62 && at(7) < 0.35 * warm {
            Touch::Hug
        } else {
            return None;
        }
    } else if stance == Stance::Softening && near > 0.5 && at(8) < 0.3 * warm + 0.25 {
        Touch::Hug
    } else {
        return None;
    };
    let wish = Wish {
        touch,
        giver: Speaker::Npc,
        open: false,
    };
    let times = npc.memory.touched(&player.id, touch, society.day);
    if times > 0 && touch != Touch::Hug {
        return None;
    }
    let welcome = welcome(society, npc, player, wish, times, audience);
    if matches!(welcome, Welcome::Refused(_)) {
        return None;
    }
    Some(Answer {
        wish,
        by: Speaker::Npc,
        welcome,
        warmth: near,
        comfort: low,
        pressed: 0,
    })
}

type Pair = (&'static str, &'static str);

/// What they say to it without a voice, by how they take it. `{a}` is how
/// they address the player.
pub(super) fn words(a: &Answer) -> &'static [Pair] {
    use Touch::*;
    use Welcome::{Gladly, Refused, Shy};
    if a.forced() {
        return &[
            ("I said no!", "Sudah kubilang tidak!"),
            (
                "What part of no do you not understand?",
                "Bagian mana dari kata tidak yang kau tak mengerti?",
            ),
            ("Keep your hands to yourself!", "Jauhkan tanganmu dariku!"),
        ];
    }
    if let Refused(why) = a.welcome {
        return refusal(why, a.wish);
    }
    let given = a.wish.giver == Speaker::Npc;
    let own = a.by == Speaker::Npc;
    match (a.wish.touch, a.welcome) {
        (Handshake, _) => &[
            ("Well met, {a}.", "Salam kenal, {a}."),
            ("Your hand is warm, {a}.", "Tanganmu hangat, {a}."),
            ("Good. Let us get along.", "Baik. Semoga kita akur."),
        ],
        (Salim, _) if given => &[
            ("Your blessing, {a}.", "Mohon restunya, {a}."),
            ("Let me have your hand, {a}.", "Sini tanganmu, {a}."),
        ],
        (Salim, _) => &[
            ("Be well, {a}. Always.", "Sehat selalu, {a}."),
            (
                "May your road be easy, {a}.",
                "Semoga langkahmu dimudahkan, {a}.",
            ),
        ],
        (Hug, _) if a.comfort > 0.4 => &[
            (
                "Don't let go yet... just a little longer.",
                "Jangan dilepas dulu... sebentar lagi saja.",
            ),
            (
                "I needed this more than I knew.",
                "Ternyata ini yang kubutuhkan.",
            ),
            (
                "Stay. Please, stay like this.",
                "Tetaplah begini. Sebentar saja.",
            ),
        ],
        (Hug, Shy) => &[
            (
                "Oh... all right. Only a moment.",
                "Eh... baiklah. Sebentar saja, ya.",
            ),
            (
                "If people see us... never mind.",
                "Kalau ada yang lihat... ah, biarlah.",
            ),
        ],
        (Hug, _) if own => &[
            ("Come here, {a}.", "Sini, {a}."),
            (
                "I am so glad you are here.",
                "Aku senang sekali kau ada di sini.",
            ),
        ],
        (Hug, Gladly) => &[
            ("Come here, {a}.", "Kemarilah, {a}."),
            (
                "I was hoping you would.",
                "Aku memang berharap kau melakukannya.",
            ),
        ],
        (Hug, _) => &[
            ("All right, {a}. Come.", "Baiklah, {a}. Sini."),
            ("There. That is better, isn't it?", "Nah. Lebih baik, kan?"),
        ],
        (KissLips, Shy) => &[
            ("Close your eyes first...", "Pejamkan matamu dulu..."),
            ("My heart is racing, {a}.", "Jantungku berdebar, {a}."),
        ],
        (KissLips, _) => &[
            (
                "I have been waiting for that.",
                "Aku menunggu itu dari tadi.",
            ),
            ("Come closer.", "Mendekatlah."),
        ],
        (KissCheek | KissBrow, Shy) => &[
            (
                "Oh! You... now I am blushing.",
                "Eh! Kau ini... pipiku jadi panas.",
            ),
            ("Do not look at me now, {a}.", "Jangan lihat aku dulu, {a}."),
        ],
        (KissCheek | KissBrow, _) if own => &[
            ("Take care of yourself, {a}.", "Jaga dirimu, {a}."),
            ("That is for you, {a}.", "Itu untukmu, {a}."),
        ],
        (KissCheek | KissBrow, _) => &[
            ("How gentle you are today.", "Lembut sekali kau hari ini."),
            ("Hey... do that again tomorrow.", "Hei... besok lagi, ya."),
        ],
        (HandInHand, Shy) => &[
            (
                "All right... but walk slowly. My hand is cold.",
                "Baiklah... tapi pelan-pelan, ya. Tanganku dingin.",
            ),
            (
                "If anyone asks, you began it.",
                "Kalau ada yang tanya, kau yang mulai.",
            ),
        ],
        (HandInHand, _) => &[
            ("Come on. Where shall we go?", "Ayo. Kita mau ke mana?"),
            (
                "Don't walk too fast, {a}.",
                "Jangan jalan terlalu cepat, {a}.",
            ),
            ("Your hand is warm.", "Tanganmu hangat."),
        ],
        (Carry, _) if given => &[
            (
                "Come, I'll carry you. Hold on tight.",
                "Sini, biar kugendong. Pegangan yang erat.",
            ),
            (
                "Up you go. You weigh nothing at all.",
                "Hup. Ringan sekali kau ini.",
            ),
        ],
        (Carry, Shy) => &[
            (
                "P-put your arm there. Not so fast!",
                "Ta-tanganmu di situ. Jangan cepat-cepat!",
            ),
            (
                "People are going to talk, {a}.",
                "Nanti orang membicarakan kita, {a}.",
            ),
        ],
        (Carry, _) => &[
            (
                "Ha! Do not drop me, {a}!",
                "Ha! Jangan sampai aku jatuh, {a}!",
            ),
            ("Are you sure you can manage?", "Kau yakin kuat?"),
        ],
    }
}

fn refusal(why: Refusal, wish: Wish) -> &'static [Pair] {
    if wish.giver == Speaker::Player
        && !matches!(why, Refusal::Heavy | Refusal::Later | Refusal::Enough)
        && wish.touch == Touch::Carry
    {
        return &[
            (
                "Let go—let go of me! Put me down right now!",
                "Lepaskan—lepaskan aku! Turunkan aku sekarang!",
            ),
            (
                "Hey! Put me down! Stop holding me!",
                "Hei! Turunkan aku! Lepaskan tanganmu!",
            ),
        ];
    }
    if wish.giver == Speaker::Player
        && !matches!(
            why,
            Refusal::Heavy | Refusal::Later | Refusal::Enough | Refusal::Afraid
        )
        && matches!(
            wish.touch,
            Touch::Hug | Touch::KissCheek | Touch::KissBrow | Touch::KissLips | Touch::HandInHand
        )
    {
        return &[
            (
                "Let go—let go of me! Don't touch me!",
                "Lepaskan—lepaskan aku! Jangan sentuh aku!",
            ),
            (
                "Back off! Stop grabbing me!",
                "Menjauh! Jangan pegang-pegang aku!",
            ),
        ];
    }
    match why {
        Refusal::Young => &[("No. That would not be right.", "Tidak. Itu tidak pantas.")],
        Refusal::Kin => &[(
            "We are family. Do not joke like that.",
            "Kita ini keluarga. Jangan bercanda begitu.",
        )],
        Refusal::Taken => &[
            (
                "Don't. There is somebody else to think of.",
                "Jangan. Ada orang lain yang harus kita pikirkan.",
            ),
            ("This is not for us, {a}.", "Itu bukan untuk kita, {a}."),
        ],
        Refusal::Sore => &[
            (
                "Do not touch me. Not now.",
                "Jangan sentuh aku. Jangan sekarang.",
            ),
            (
                "After what happened? No.",
                "Setelah semua yang terjadi? Tidak.",
            ),
        ],
        Refusal::Afraid => &[(
            "P-please... stay where you are.",
            "To-tolong... jangan mendekat.",
        )],
        Refusal::Distant => &[
            (
                "Sorry... we are not that close.",
                "Maaf... kita belum sedekat itu.",
            ),
            (
                "Let us get to know each other first.",
                "Kita saling kenal dulu saja.",
            ),
        ],
        Refusal::Unwilling => &[
            (
                "No, {a}. I do not want that.",
                "Tidak, {a}. Aku tidak ingin itu.",
            ),
            (
                "I like you, but not in that way.",
                "Aku suka padamu, tapi bukan seperti itu.",
            ),
        ],
        Refusal::Watched => &[
            (
                "Not here. People are watching.",
                "Jangan di sini. Banyak orang.",
            ),
            (
                "Later, when we are alone.",
                "Nanti saja, kalau kita berdua.",
            ),
        ],
        Refusal::Unwed => &[(
            "Wait until we are married, {a}.",
            "Tunggu sampai kita menikah, {a}.",
        )],
        Refusal::Heavy if wish.giver == Speaker::Npc => &[(
            "Ha! I could never lift you, {a}.",
            "Ha! Mana kuat aku menggendongmu, {a}.",
        )],
        Refusal::Heavy => &[(
            "Ha! You would break your back, {a}.",
            "Ha! Nanti pinggangmu patah, {a}.",
        )],
        Refusal::Later => &[(
            "Later, all right? Not now.",
            "Nanti saja, ya. Jangan sekarang.",
        )],
        Refusal::Enough => &[
            (
                "All right, all right. Enough for now.",
                "Sudah, sudah. Cukup dulu.",
            ),
            (
                "Again? You are like a child today.",
                "Lagi? Manja sekali kau hari ini.",
            ),
        ],
    }
}

/// For the voice: what is happening between them as they speak.
pub(super) fn describe(a: &Answer, name: &str) -> String {
    let what = a.wish.touch.name().en;
    let who = match (a.by, a.wish.giver) {
        (Speaker::Npc, _) => {
            return format!(
                "As they say this, {name} does something of their own accord: {} ({what}). \
             The words go with it and need not mention it.",
                a.wish.touch.reaches().en
            );
        }
        (_, Speaker::Npc) => format!("The player wants this from {name}"),
        _ => "The player reaches out".to_owned(),
    };
    let how = match a.welcome {
        Welcome::Gladly => "they take it gladly, and it is happening now as they speak",
        Welcome::Willing => "they let it happen, and it is happening now as they speak",
        Welcome::Shy => "they are shy about it but want it, and it is happening now as they speak",
        Welcome::Refused(why) => {
            if a.wish.giver == Speaker::Player
                && !matches!(why, Refusal::Later | Refusal::Heavy | Refusal::Enough)
            {
                let action = if a.wish.touch == Touch::Carry {
                    format!(
                        "The player is physically lifting {name} against their will right now; {name} is actively struggling, kicking, and pushing at the player's chest while shouting angrily to be let go and put down (e.g., \"Lepaskan—lepaskan aku! Turunkan aku sekarang!\")."
                    )
                } else {
                    format!(
                        "The player physically reaches in to grab {name} ({what}) despite refusal; {name} is actively blocking, resisting, and shoving the player back right now while shouting angrily in the middle of the struggle (e.g., \"Lepaskan! Jangan sentuh aku!\")."
                    )
                };
                return format!(
                    "{action} Reason refused: {}. React furiously right in the middle of the action.",
                    match why {
                        Refusal::Young => "one of the two is not grown up",
                        Refusal::Kin => "the two are kin",
                        Refusal::Taken => "one of the two is bound to somebody else",
                        Refusal::Sore => "they are still hurt or angry",
                        Refusal::Afraid => "they are afraid of the player",
                        Refusal::Distant => "they are not that close",
                        Refusal::Unwilling => "they do not feel that way",
                        Refusal::Watched => "people are watching",
                        Refusal::Unwed => "not before they are married",
                        _ => "unwelcome physical contact",
                    }
                ) + if a.forced() {
                    " The player was told no before and goes on: they are past being polite."
                } else {
                    ""
                };
            }
            return format!(
                "{who}: {what}. They do not want it and draw back: {}. Nothing happens; the reply turns it down.",
                match why {
                    Refusal::Young => "one of the two is not grown up",
                    Refusal::Kin => "the two are kin",
                    Refusal::Taken => "one of the two is bound to somebody else",
                    Refusal::Sore => "they are still hurt or angry",
                    Refusal::Afraid => "they are afraid of the player",
                    Refusal::Distant => "they are not that close",
                    Refusal::Unwilling => "they do not feel that way",
                    Refusal::Watched => "people are watching",
                    Refusal::Unwed => "not before they are married",
                    Refusal::Heavy => "it would be too heavy; they laugh about it",
                    Refusal::Enough => "it has been enough for today; they say so kindly",
                    Refusal::Later => "this is not the moment; they say so kindly",
                }
            ) + if a.forced() {
                " The player was told no before and goes on: they are past being polite."
            } else {
                ""
            };
        }
    };
    format!("{who}: {what}; {how}. One short sentence is enough.")
}

/// The stage direction that goes with it.
pub(super) fn gesture(a: &Answer, lang: Lang) -> &'static str {
    let (en, id) = match (a.welcome, a.wish.touch) {
        (Welcome::Refused(Refusal::Later), _) => ("shakes their head gently", "menggeleng pelan"),
        (Welcome::Refused(Refusal::Heavy | Refusal::Enough), _) => {
            ("laughs and shakes their head", "tertawa sambil menggeleng")
        }
        (Welcome::Refused(Refusal::Sore), _) => ("draws back", "menarik diri"),
        (Welcome::Refused(_), _) => ("takes a step back", "mundur selangkah"),
        (_, Touch::Handshake) => ("takes the hand", "menjabat tangan"),
        (_, Touch::Salim) => ("bows over the hand", "menunduk di atas tangan"),
        (_, Touch::Hug) => ("holds the player close", "memeluk erat"),
        (_, Touch::KissCheek | Touch::KissBrow | Touch::KissLips) => {
            ("leans closer", "mendekatkan wajah")
        }
        (_, Touch::HandInHand) => (
            "closes their fingers round the player's",
            "menggenggam jemarimu",
        ),
        (_, Touch::Carry) => ("holds on tight", "berpegangan erat"),
    };
    lang.pick(en, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::tokenize;

    fn wish(text: &str) -> Option<(Touch, Speaker)> {
        heard(&tokenize(text), false).map(|w| (w.touch, w.giver))
    }

    #[test]
    fn words_ask_for_a_touch_in_both_languages() {
        use Speaker::{Npc, Player};
        use Touch::*;
        for (text, touch, giver) in [
            ("Boleh aku peluk kamu?", Hug, Player),
            ("sini kupeluk", Hug, Player),
            ("Peluk aku.", Hug, Npc),
            ("aku mau dipeluk", Hug, Npc),
            ("Can I hug you?", Hug, Player),
            ("hold me", Hug, Npc),
            ("Mari berjabat tangan", Handshake, Player),
            ("salaman dulu dong", Handshake, Player),
            ("Let's shake hands", Handshake, Player),
            ("Sini salim dulu", Salim, Player),
            ("Boleh kucium tanganmu?", Salim, Player),
            ("Boleh aku cium keningmu?", KissBrow, Player),
            ("cium pipiku", KissCheek, Player),
            ("Kucium pipimu ya", KissCheek, Player),
            ("may I kiss you?", KissLips, Player),
            ("Kiss me", KissLips, Npc),
            ("Ayo gandengan tangan", HandInHand, Player),
            ("pegang tanganku", HandInHand, Player),
            ("take my hand", HandInHand, Player),
            ("Sini aku gendong kamu", Carry, Player),
            ("Gendong aku dong", Carry, Npc),
            ("aku minta digendong", Carry, Npc),
            ("mau digendong?", Carry, Player),
            ("Let me carry you", Carry, Player),
        ] {
            let found = wish(text);
            assert_eq!(found.map(|w| w.0), Some(touch), "{text}");
            // Whoever gives matters only where the two do different things.
            if !matches!(touch, Hug | Handshake | HandInHand | Salim) {
                assert_eq!(found.map(|w| w.1), Some(giver), "{text}");
            }
        }
    }

    #[test]
    fn talk_about_touching_is_no_wish_to_touch() {
        for text in [
            "Kemarin aku memeluk ibuku",
            "Jangan peluk aku",
            "aku tidak mau dipeluk",
            "Don't touch my hand",
            "Aku mencium bau asap",
            "Bunga ini harum, coba cium wanginya",
            "Did you ever carry water?",
            "She was holding the rope",
            "Tolong pegang tali ini",
            "Halo, apa kabar?",
            "",
        ] {
            assert_eq!(wish(text), None, "{text}");
        }
        assert_eq!(heard(&tokenize("peluk dia"), true), None);
    }

    #[test]
    fn everything_that_can_happen_has_words_and_a_gesture() {
        let refusals = [
            Refusal::Young,
            Refusal::Kin,
            Refusal::Taken,
            Refusal::Sore,
            Refusal::Afraid,
            Refusal::Distant,
            Refusal::Unwilling,
            Refusal::Watched,
            Refusal::Unwed,
            Refusal::Heavy,
            Refusal::Enough,
            Refusal::Later,
        ];
        for touch in Touch::ALL {
            for giver in [Speaker::Player, Speaker::Npc] {
                for by in [Speaker::Player, Speaker::Npc] {
                    let welcomes = [Welcome::Gladly, Welcome::Willing, Welcome::Shy]
                        .into_iter()
                        .chain(refusals.map(Welcome::Refused));
                    for welcome in welcomes {
                        for (comfort, pressed) in [(0.0, 0), (0.8, 0), (0.0, 1)] {
                            let a = Answer {
                                wish: Wish {
                                    touch,
                                    giver,
                                    open: false,
                                },
                                by,
                                welcome,
                                warmth: 0.5,
                                comfort,
                                pressed,
                            };
                            assert!(!words(&a).is_empty());
                            assert!(
                                words(&a)
                                    .iter()
                                    .all(|(en, id)| !en.is_empty() && !id.is_empty())
                            );
                            assert!(!gesture(&a, Lang::Id).is_empty());
                            assert!(!describe(&a, "Sena").is_empty());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn refused_hug_and_overpowered_carry_yield_angry_stance_and_struggle_brief() {
        use crate::culture::CultureKey;
        use crate::era::Era;
        let mut s = Society::generate(42, Era::Medieval, CultureKey::RiverCurrent, 12, Lang::Id);
        let aru_idx = s.people.iter().position(|p| p.sex == Sex::Male && p.age(s.date) >= 20).unwrap();
        let sena_idx = s.people.iter().position(|p| p.sex == Sex::Female && p.age(s.date) >= 20 && p.id != s.people[aru_idx].id).unwrap();
        let aru = s.people[aru_idx].clone();
        let mut sena = s.people[sena_idx].clone();
        sena.bonds.clear();

        let carry = Answer {
            wish: Wish {
                touch: Touch::Carry,
                giver: Speaker::Player,
                open: false,
            },
            by: Speaker::Player,
            welcome: Welcome::Refused(Refusal::Distant),
            warmth: 0.0,
            comfort: 0.0,
            pressed: 0,
        };
        assert!(carry.can_overpower(&s, &aru, &sena), "healthy male Aru should overpower Sena");
        assert_eq!(stance(&sena, &carry), Stance::Angry);
        let desc = describe(&carry, "Sena");
        assert!(!desc.contains("Nothing happens"), "{desc}");
        assert!(desc.contains("struggling") && desc.contains("kicking"), "{desc}");

        let hug = Answer {
            wish: Wish {
                touch: Touch::Hug,
                giver: Speaker::Player,
                open: false,
            },
            by: Speaker::Player,
            welcome: Welcome::Refused(Refusal::Unwilling),
            warmth: 0.0,
            comfort: 0.0,
            pressed: 0,
        };
        assert_eq!(stance(&sena, &hug), Stance::Angry);
        let hdesc = describe(&hug, "Sena");
        assert!(!hdesc.contains("Nothing happens"), "{hdesc}");
        assert!(hdesc.contains("shoving") || hdesc.contains("blocking"), "{hdesc}");
        let mut s_copy = s.clone();
        felt(&mut s_copy.people[sena_idx], &hug);
        assert!(s_copy.people[sena_idx].affect.get(Emotion::Anger) > 0.0);
        let _ = &mut s;
    }
}
