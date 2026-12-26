//! Asking the player for help.
//!
//! People do not only answer. Someone with a difficulty the player could
//! ease, who knows the player well enough to ask, may come up and ask:
//!
//! - a shy person, a word with the one they love;
//! - a wife or husband, food from the market or an eye on the children;
//! - a neighbour, hands to mend a home after a storm;
//! - someone at odds with a friend of the player, a word of peace;
//! - a mourner, company.
//!
//! What was asked and what the player said is kept. A promise kept is
//! thanked, a promise broken is remembered, and nobody asks again soon
//! after asking. The host decides when a person may walk over; this module
//! decides what they would ask, and how much they want to.
use crate::Society;
use crate::act::Act;
use crate::bond::{Kin, Romance, push};
use crate::dialogue::Stance;
use crate::lang::Lang;
use crate::nature::Hazard;
use crate::person::{Activity, Person};
use crate::soul::{Emotion, Need};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// Days after asking before a person asks the player anything again.
pub const GAP_DAYS: i64 = 1;
/// Days a promise may wait before it counts as broken.
pub const DUE_DAYS: i64 = 2;
/// Days before the same thing is asked again after a refusal or a broken promise.
pub const AFTER_REFUSAL_DAYS: i64 = 4;
/// How much a person must want to ask before they walk over.
pub const THRESHOLD: f32 = 0.3;
/// Days of favours remembered.
const MEMORY_DAYS: i64 = 30;
/// Food in days per member below which a household starts to worry.
const LOW_FOOD_DAYS: f32 = 4.0;

/// What a person asks the player to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plea {
    /// Too shy to speak of their love for `beloved`, whom the player knows:
    /// a good word on their behalf.
    Matchmaking { beloved: CharacterId },
    /// The household's food is running low: buy food at the market.
    Errand,
    /// The asker is busy or worn out: mind `child` at home for a while.
    Childcare { child: CharacterId },
    /// The weather damaged the home: help mend it.
    Mending { hazard: Hazard },
    /// At odds with `other`, a friend of the player: a word of peace.
    Peacemaking { other: CharacterId },
    /// Grieving or lonely: stay and listen.
    Solace,
}

/// How a favour is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed<'a> {
    /// Talk with this person and speak of the asker.
    Talk(&'a CharacterId),
    /// Buy food at the market.
    Buy,
    /// Spend a while at the asker's home.
    Visit,
    /// Listen, here and now.
    Here,
}

impl Plea {
    /// Another person the favour concerns.
    pub fn subject(&self) -> Option<&CharacterId> {
        match self {
            Plea::Matchmaking { beloved: who }
            | Plea::Childcare { child: who }
            | Plea::Peacemaking { other: who } => Some(who),
            _ => None,
        }
    }

    pub fn deed(&self) -> Deed<'_> {
        match self {
            Plea::Matchmaking { beloved: who } | Plea::Peacemaking { other: who } => Deed::Talk(who),
            Plea::Errand => Deed::Buy,
            Plea::Childcare { .. } | Plea::Mending { .. } => Deed::Visit,
            Plea::Solace => Deed::Here,
        }
    }

    /// The same kind of request, whoever it concerns.
    pub fn same_kind(&self, other: &Plea) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// What they are asking for, for the voice's brief or the debug panel.
    pub fn describe(&self, society: &Society, lang: Lang) -> String {
        let name = |id: &CharacterId| society.get(id).map_or("someone", |p| p.name.as_str()).to_owned();
        match (self, lang) {
            (Plea::Matchmaking { beloved }, Lang::En) => format!(
                "they are in love with {} but too shy to say so, and want the player, who knows {} well, to speak to {} for them",
                name(beloved),
                name(beloved),
                name(beloved)
            ),
            (Plea::Matchmaking { beloved }, _) => format!("comblang dengan {}", name(beloved)),
            (Plea::Errand, Lang::En) => "the household is running out of food; they want the player to buy food at the market".to_owned(),
            (Plea::Errand, _) => "belanja makanan di pasar".to_owned(),
            (Plea::Childcare { child }, Lang::En) => format!(
                "they are busy and worn out, and want the player to look after {} at home for a while",
                name(child)
            ),
            (Plea::Childcare { child }, _) => format!("menjaga {} di rumah", name(child)),
            (Plea::Mending { hazard }, Lang::En) => format!(
                "the {} damaged their home; they want the player's hands to mend it",
                hazard.plural(Lang::En)
            ),
            (Plea::Mending { .. }, _) => "membantu memperbaiki rumah".to_owned(),
            (Plea::Peacemaking { other }, Lang::En) => format!(
                "they have fallen out with {} and regret it; they want the player, a friend of {}, to speak to {} for peace",
                name(other),
                name(other),
                name(other)
            ),
            (Plea::Peacemaking { other }, _) => format!("mendamaikan dengan {}", name(other)),
            (Plea::Solace, Lang::En) => "their heart is heavy; they want someone to listen".to_owned(),
            (Plea::Solace, _) => "ditemani dan didengarkan".to_owned(),
        }
    }

    /// How the asker looks while asking.
    pub fn stance(&self, kin: bool) -> Stance {
        match self {
            Plea::Matchmaking { .. } => Stance::Flustered,
            Plea::Errand | Plea::Childcare { .. } if kin => Stance::Warm,
            Plea::Errand | Plea::Childcare { .. } => Stance::Polite,
            Plea::Mending { .. } | Plea::Peacemaking { .. } => Stance::Uncomfortable,
            Plea::Solace => Stance::Softening,
        }
    }
}

/// What has become of a favour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    /// Asked; the player has not said yes or no.
    Pending,
    Promised,
    Refused,
    Kept,
    /// Promised and not done in time.
    Broken,
    /// The player did not stop to listen, or never answered.
    PutOff,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Favour {
    pub id: u64,
    pub asker: CharacterId,
    pub player: CharacterId,
    pub plea: Plea,
    /// How pressing it was, `[0, 1]`.
    pub urgency: f32,
    /// The day it was asked.
    pub day: i64,
    pub answer: Answer,
    /// The day the answer last changed.
    pub settled: i64,
}

impl Favour {
    /// Asked and not yet done or let go.
    pub fn open(&self) -> bool {
        matches!(self.answer, Answer::Pending | Answer::Promised)
    }
}

/// What the host can make possible: the people the player can walk up to,
/// and whether there is a market to buy food at.
pub struct Reach<'a> {
    pub people: &'a [CharacterId],
    pub market: bool,
}

/// What a person would come over to ask, and how much they want to.
#[derive(Debug, Clone, PartialEq)]
pub struct Wish {
    pub plea: Plea,
    /// How pressing the difficulty is, `[0, 1]`.
    pub urgency: f32,
    /// Urgency weighed by their readiness to ask and to talk now.
    pub score: f32,
}

/// How readily someone asks the player for help, `[0, 1]`: close kin
/// readily, friends who trust the player when they are outgoing or need
/// support, and acquaintances not at all.
pub fn willingness(asker: &Person, player: &CharacterId) -> f32 {
    let Some(b) = asker.bonds.get(player) else {
        return 0.0;
    };
    if b.resentment > 0.4 || b.fear > 0.5 || b.romance == Romance::Estranged {
        return 0.0;
    }
    let kin = b.kin.map_or(0.0, Kin::closeness);
    let married = if b.romance == Romance::Married { 1.0 } else { 0.0 };
    let friend = (0.45 * b.affection.max(0.0) + 0.3 * b.trust() + 0.25 * b.familiarity).clamp(0.0, 1.0);
    let close = kin.max(married).max(friend);
    if close < 0.35 {
        return 0.0;
    }
    let t = &asker.traits;
    let manner = 0.7 + 0.3 * t.extraversion + 0.2 * t.emotionality;
    (close * manner).clamp(0.0, 1.0)
}

fn spouse_of(asker: &Person, player: &CharacterId) -> bool {
    asker.spouse.as_ref() == Some(player)
        || asker
            .bonds
            .get(player)
            .is_some_and(|b| b.kin == Some(Kin::Spouse) || b.romance == Romance::Married)
}

/// Every difficulty the player could ease for `asker`, with how pressing it is.
pub fn wishes(society: &Society, asker: &Person, player: &Person, reach: &Reach) -> Vec<(Plea, f32)> {
    let today = society.date;
    let mut out = Vec::new();
    let present = |id: &CharacterId| reach.people.contains(id) && *id != player.id && *id != asker.id;
    let alive = |id: &CharacterId| society.get(id).is_some_and(Person::alive);
    let knows = |id: &CharacterId| {
        player
            .bonds
            .get(id)
            .is_some_and(|b| b.familiarity >= 0.3 && b.affection >= 0.1)
    };
    let household = |p: &Person| society.households.get(p.household as usize);
    let family = spouse_of(asker, &player.id) || asker.household == player.household;

    // A love they cannot bring themselves to speak of.
    if asker.spouse.is_none() {
        for (id, b) in &asker.bonds {
            let Some(beloved) = society.get(id) else {
                continue;
            };
            if b.romance == Romance::Interested
                && present(id)
                && alive(id)
                && beloved.spouse.is_none()
                && knows(id)
            {
                let shy = 1.0 - 0.6 * asker.traits.extraversion;
                out.push((Plea::Matchmaking { beloved: id.clone() }, (b.attraction.max(0.4) * shy).clamp(0.0, 1.0)));
            }
        }
    }

    // A household short of food.
    if family
        && reach.market
        && let Some(h) = household(asker)
    {
        let members = society
            .people
            .iter()
            .filter(|p| p.alive() && p.household == asker.household)
            .count()
            .max(1) as f32;
        let days = h.food / members;
        let hunger = 1.0 - asker.needs.get(Need::Hunger);
        let short = ((LOW_FOOD_DAYS - days) / LOW_FOOD_DAYS).clamp(0.0, 1.0);
        let urgency = (short * 0.8 + hunger * 0.4).clamp(0.0, 1.0);
        if urgency > 0.0 {
            out.push((Plea::Errand, urgency));
        }
    }

    // Children to mind while the asker works or rests.
    if family {
        let child = asker
            .children
            .iter()
            .filter_map(|id| society.get(id))
            .filter(|c| c.alive() && c.age(today) < 10 && c.household == asker.household)
            .min_by_key(|c| c.age(today));
        if let Some(child) = child {
            let working = if asker.doing == Activity::Work { 0.35 } else { 0.0 };
            let tired = 0.5 * (1.0 - asker.needs.get(Need::Rest)) + 0.3 * asker.affect.stress;
            if tired >= 0.35 || (working > 0.0 && tired >= 0.25) {
                let small = if child.age(today) < 5 { 1.0 } else { 0.75 };
                out.push((
                    Plea::Childcare {
                        child: child.id.clone(),
                    },
                    ((working + tired) * small * 0.85).clamp(0.0, 1.0),
                ));
            }
        }
    }

    // A home the weather has hurt.
    let r = &society.rules.nature;
    let recent = society
        .nature
        .history
        .iter()
        .rev()
        .chain(society.nature.ongoing.iter())
        .filter(|d| matches!(d.hazard, Hazard::Storm | Hazard::Flood) && d.great(r))
        .find(|d| society.day - d.ended.unwrap_or(society.day) <= 3);
    if let (Some(d), Some(h)) = (recent, household(asker)) {
        let worn = (1.0 - h.comfort).clamp(0.0, 1.0);
        let urgency = (0.5 * worn + 0.5 * society.nature.damage).clamp(0.0, 1.0);
        if urgency > 0.15 {
            out.push((Plea::Mending { hazard: d.hazard }, urgency));
        }
    }

    // A quarrel they would like to end.
    for (id, b) in &asker.bonds {
        if b.resentment >= 0.3 && b.affection > -0.3 && present(id) && alive(id) && knows(id) {
            let urgency = (b.resentment * (0.4 + 0.6 * asker.traits.agreeableness)).clamp(0.0, 1.0);
            out.push((Plea::Peacemaking { other: id.clone() }, urgency));
        }
    }

    // A heavy heart.
    let grief = asker.affect.get(Emotion::Grief).max(asker.affect.get(Emotion::Sadness) * 0.8);
    let lonely = 1.0 - asker.needs.get(Need::Belonging);
    let heavy = grief.max(lonely * 0.7);
    if heavy > 0.35 {
        out.push((Plea::Solace, heavy.clamp(0.0, 1.0)));
    }
    out
}

/// Has this person asked the player recently, or is something still open?
fn recently(society: &Society, asker: &CharacterId, player: &CharacterId, plea: &Plea) -> bool {
    let today = society.day;
    society
        .favours
        .iter()
        .filter(|f| f.asker == *asker && f.player == *player)
        .any(|f| {
            f.open()
                || today - f.day < GAP_DAYS
                || (matches!(plea, Plea::Childcare { .. })
                    && f.plea.same_kind(plea)
                    && today - f.settled < 3)
                || (f.plea.same_kind(plea)
                    && matches!(f.answer, Answer::Refused | Answer::Broken)
                    && today - f.settled < AFTER_REFUSAL_DAYS)
        })
}

/// What `asker` would come over to ask `player` now, if anything.
pub fn wish(society: &Society, asker: &CharacterId, player: &CharacterId, reach: &Reach) -> Option<Wish> {
    let a = society.get(asker)?;
    let p = society.get(player)?;
    if !a.alive() || !p.alive() || a.is_player || asker == player || a.age(society.date) < 14 {
        return None;
    }
    let willing = willingness(a, player);
    if willing <= 0.0 {
        return None;
    }
    let open = 0.5 + 0.5 * a.doing.open_to_talk();
    wishes(society, a, p, reach)
        .into_iter()
        .filter(|(plea, _)| !recently(society, asker, player, plea))
        .map(|(plea, urgency)| Wish {
            score: urgency * willing * open,
            plea,
            urgency,
        })
        .filter(|w| w.score >= THRESHOLD)
        .max_by(|x, y| x.score.total_cmp(&y.score))
}

/// Record that `asker` asked `player`; the answer is pending.
pub fn raise(society: &mut Society, asker: &CharacterId, player: &CharacterId, plea: Plea, urgency: f32) -> u64 {
    let id = society.favours.iter().map(|f| f.id + 1).max().unwrap_or(1);
    let day = society.day;
    society.favours.push(Favour {
        id,
        asker: asker.clone(),
        player: player.clone(),
        plea,
        urgency: urgency.clamp(0.0, 1.0),
        day,
        answer: Answer::Pending,
        settled: day,
    });
    id
}

/// The player walked on, or said not now: they will not ask again today.
pub fn put_off(society: &mut Society, asker: &CharacterId, player: &CharacterId, plea: Plea, urgency: f32) {
    let id = raise(society, asker, player, plea, urgency);
    settle(society, id, Answer::PutOff);
}

pub fn get(society: &Society, id: u64) -> Option<&Favour> {
    society.favours.iter().find(|f| f.id == id)
}

fn settle(society: &mut Society, id: u64, answer: Answer) {
    let day = society.day;
    if let Some(f) = society.favours.iter_mut().find(|f| f.id == id) {
        f.answer = answer;
        f.settled = day;
    }
}

/// The asker hears the player's answer in the acts of their line. Returns
/// the new answer if the line settled it.
pub fn answer(society: &mut Society, id: u64, acts: &[Act]) -> Option<Answer> {
    let f = get(society, id)?.clone();
    if f.answer != Answer::Pending {
        return None;
    }
    let yes = acts
        .iter()
        .any(|a| matches!(a, Act::Accept | Act::Promise | Act::Offer));
    let no = acts.iter().any(|a| matches!(a, Act::Refuse));
    let kind = acts
        .iter()
        .any(|a| matches!(a, Act::Comfort | Act::Confide | Act::Compliment | Act::Thank));
    let cruel = acts.iter().any(|a| matches!(a, Act::Mock | Act::Insult));
    let new = match (&f.plea, yes, no) {
        (Plea::Solace, _, _) if cruel => Answer::Refused,
        // Listening is the favour itself.
        (Plea::Solace, _, false) if yes || kind => Answer::Kept,
        (_, true, false) => Answer::Promised,
        (_, _, true) => Answer::Refused,
        _ => return None,
    };
    settle(society, id, new);
    let rules = society.rules.clone();
    let player = f.player.clone();
    let Some(asker) = society.get_mut(&f.asker) else {
        return Some(new);
    };
    match new {
        Answer::Promised => {
            push(&mut asker.bond(&player).affection, 0.04 * f.urgency, -1.0, 1.0);
            asker.affect.feel(Emotion::Joy, 0.15 * f.urgency);
        }
        Answer::Refused => {
            push(&mut asker.bond(&player).affection, -0.03 * f.urgency, -1.0, 1.0);
            asker.affect.feel(Emotion::Sadness, 0.2 * f.urgency);
        }
        Answer::Kept => {
            thank(asker, &player, f.urgency, &rules);
            ease(society, &f, 1.0);
        }
        _ => {}
    }
    Some(new)
}

fn thank(asker: &mut Person, player: &CharacterId, urgency: f32, rules: &crate::rules::SoulRules) {
    let b = asker.bond(player);
    push(&mut b.affection, 0.06 + 0.06 * urgency, -1.0, 1.0);
    push(&mut b.obligation, 0.15 + 0.15 * urgency, -1.0, 1.0);
    b.reliable(1.0 + urgency);
    let _ = rules;
    asker.affect.feel(Emotion::Gratitude, 0.3 + 0.4 * urgency);
}

/// What the deed changes in the world of the minds. `amount` is the size of
/// the deed: portions of food bought, or 1.
fn ease(society: &mut Society, f: &Favour, amount: f32) {
    let player = f.player.clone();
    match &f.plea {
        Plea::Matchmaking { beloved } => {
            // A good word from someone the beloved likes carries.
            let liking = society
                .get(beloved)
                .and_then(|b| b.bonds.get(&player))
                .map_or(0.0, |b| b.affection.max(0.0));
            if let Some(b) = society.get_mut(beloved) {
                let bond = b.bond(&f.asker);
                push(&mut bond.familiarity, 0.12, 0.0, 1.0);
                push(&mut bond.affection, 0.04 + 0.08 * liking, -1.0, 1.0);
            }
        }
        Plea::Errand => {
            if let Some(h) = society
                .get(&f.asker)
                .map(|p| p.household as usize)
                .and_then(|h| society.households.get_mut(h))
            {
                h.food += amount.max(1.0);
            }
        }
        Plea::Childcare { .. } => {
            if let Some(a) = society.get_mut(&f.asker) {
                a.needs.add(Need::Rest, 0.3);
                a.affect.stress = (a.affect.stress - 0.15).max(0.0);
            }
        }
        Plea::Mending { .. } => {
            if let Some(h) = society
                .get(&f.asker)
                .map(|p| p.household as usize)
                .and_then(|h| society.households.get_mut(h))
            {
                h.comfort = (h.comfort + 0.25).min(1.0);
            }
        }
        Plea::Peacemaking { other } => {
            let asker = f.asker.clone();
            if let Some(o) = society.get_mut(other) {
                let b = o.bond(&asker);
                b.resentment = (b.resentment - 0.15).max(0.0);
            }
            if let Some(a) = society.get_mut(&asker) {
                let b = a.bond(other);
                b.resentment = (b.resentment - 0.15).max(0.0);
            }
        }
        Plea::Solace => {
            if let Some(a) = society.get_mut(&f.asker) {
                a.needs.add(Need::Belonging, 0.25);
                a.affect.calm(Emotion::Grief, 0.8);
                a.affect.calm(Emotion::Sadness, 0.7);
            }
        }
    }
}

/// The player did what they promised. `amount` is the size of the deed
/// (portions of food bought), or 1. Returns false if it was not promised.
pub fn keep(society: &mut Society, id: u64, amount: f32) -> bool {
    let Some(f) = get(society, id).cloned() else {
        return false;
    };
    if !f.open() {
        return false;
    }
    settle(society, id, Answer::Kept);
    let rules = society.rules.clone();
    if let Some(asker) = society.get_mut(&f.asker) {
        thank(asker, &f.player, f.urgency, &rules);
    }
    ease(society, &f, amount);
    true
}

/// Promises the player has made and not yet kept.
pub fn promised<'a>(society: &'a Society, player: &'a CharacterId) -> impl Iterator<Item = &'a Favour> {
    society
        .favours
        .iter()
        .filter(move |f| f.player == *player && f.answer == Answer::Promised)
}

/// The player talks with `partner` and names `mentions`: a promised word on
/// someone's behalf is kept when the partner is the one it was for and the
/// asker is named. Returns the favours kept.
pub fn spoken_for(society: &mut Society, player: &CharacterId, partner: &CharacterId, mentions: &[CharacterId]) -> Vec<u64> {
    let due: Vec<u64> = promised(society, player)
        .filter(|f| f.plea.deed() == Deed::Talk(partner) && mentions.contains(&f.asker))
        .map(|f| f.id)
        .collect();
    due.into_iter().filter(|id| keep(society, *id, 1.0)).collect()
}

/// A day passes: promises not kept in time are broken, questions never
/// answered are let go, and old favours are forgotten.
pub fn lapse(society: &mut Society) {
    let today = society.day;
    let rules = society.rules.clone();
    let mut broken = Vec::new();
    for f in &mut society.favours {
        match f.answer {
            Answer::Promised if today - f.settled > DUE_DAYS => {
                f.answer = Answer::Broken;
                f.settled = today;
                broken.push(f.clone());
            }
            Answer::Pending if today - f.day > DUE_DAYS => {
                f.answer = Answer::PutOff;
                f.settled = today;
            }
            _ => {}
        }
    }
    for f in broken {
        if let Some(asker) = society.get_mut(&f.asker) {
            let b = asker.bond(&f.player);
            push(&mut b.affection, -0.04 - 0.04 * f.urgency, -1.0, 1.0);
            b.betrayed(0.5 + 0.5 * f.urgency, &rules);
            asker.affect.feel(Emotion::Sadness, 0.2 * f.urgency);
        }
    }
    society.favours.retain(|f| today - f.settled <= MEMORY_DAYS);
}

/// What the asker says to open, when the voice is not there to word it.
pub fn opening_line(society: &Society, asker: &Person, player: &Person, plea: &Plea, lang: Lang) -> (String, String) {
    let to = crate::dialogue::reply::address(society, asker, player, lang);
    let name = |id: &CharacterId| society.get(id).map_or("dia", |p| p.name.as_str()).to_owned();
    let en = lang == Lang::En;
    match plea {
        Plea::Matchmaking { beloved } => {
            let b = name(beloved);
            if en {
                (
                    format!("{to}, may I ask you something? It is awkward... I have feelings for {b}. You know {b} well. Would you speak to {b} for me, say a kind word about me?"),
                    "looks down and twists a sleeve".to_owned(),
                )
            } else {
                (
                    format!("{to}, boleh aku minta tolong? Ini agak memalukan... aku menaruh hati pada {b}. Kau dekat dengan {b}. Maukah kau bicara padanya dan menyebut namaku dengan baik?"),
                    "menunduk sambil memilin ujung lengan baju".to_owned(),
                )
            }
        }
        Plea::Errand => {
            if en {
                (
                    format!("{to}, our food is nearly gone. Could you go to the market and buy some today?"),
                    "glances toward the kitchen".to_owned(),
                )
            } else {
                (
                    format!("{to}, persediaan makan kita hampir habis. Bisakah kau ke pasar membeli makanan hari ini?"),
                    "melirik ke arah dapur".to_owned(),
                )
            }
        }
        Plea::Childcare { child } => {
            let c = name(child);
            if en {
                (
                    format!("{to}, I still have so much to do and I am worn out. Could you look after {c} at home for a while?"),
                    "rubs a tired neck".to_owned(),
                )
            } else {
                (
                    format!("{to}, pekerjaanku masih banyak dan aku lelah sekali. Bisakah kau menjaga {c} di rumah sebentar?"),
                    "memijat tengkuknya yang pegal".to_owned(),
                )
            }
        }
        Plea::Mending { hazard } => {
            let what = hazard.plural(lang);
            if en {
                (
                    format!("{to}, the {what} left our home in a bad way. If you have a little time, would you help me mend it?"),
                    "points back toward the house".to_owned(),
                )
            } else {
                (
                    format!("{to}, {what} kemarin membuat rumah kami rusak. Kalau kau ada waktu, maukah kau membantu memperbaikinya?"),
                    "menunjuk ke arah rumahnya".to_owned(),
                )
            }
        }
        Plea::Peacemaking { other } => {
            let o = name(other);
            if en {
                (
                    format!("{to}, {o} and I have quarrelled, and I regret it. You are close to {o}. Would you speak to {o} for me?"),
                    "sighs and looks away".to_owned(),
                )
            } else {
                (
                    format!("{to}, aku berselisih dengan {o}, dan aku menyesal. Kau dekat dengannya. Maukah kau bicara pada {o} untukku?"),
                    "menghela napas dan membuang pandang".to_owned(),
                )
            }
        }
        Plea::Solace => {
            if en {
                (format!("{to}... may I talk with you a while? My heart is heavy."), "sits down slowly".to_owned())
            } else {
                (
                    format!("{to}... boleh aku bicara sebentar denganmu? Hatiku sedang berat."),
                    "duduk perlahan".to_owned(),
                )
            }
        }
    }
}

/// What the asker says to the player's answer, when the voice is not there.
pub fn answer_line(society: &Society, asker: &Person, player: &Person, answer: Answer, lang: Lang) -> Option<(String, String)> {
    let to = crate::dialogue::reply::address(society, asker, player, lang);
    let en = lang == Lang::En;
    Some(match (answer, en) {
        (Answer::Promised, true) => (format!("Thank you, {to}. I will not forget it."), "smiles with relief".to_owned()),
        (Answer::Promised, false) => (format!("Terima kasih, {to}. Aku tidak akan melupakannya."), "tersenyum lega".to_owned()),
        (Answer::Kept, true) => (format!("Thank you for listening, {to}. It helps."), "breathes more easily".to_owned()),
        (Answer::Kept, false) => (format!("Terima kasih sudah mendengarkan, {to}. Rasanya lebih ringan."), "bernapas lebih lega".to_owned()),
        (Answer::Refused, true) => (format!("Ah... I see. Never mind, {to}."), "nods, a little hurt".to_owned()),
        (Answer::Refused, false) => (format!("Oh... begitu. Ya sudah, {to}."), "mengangguk, sedikit kecewa".to_owned()),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use crate::era::Era;
    use crate::soul::{Rank, Sex};

    fn village() -> (Society, CharacterId) {
        let mut s = Society::generate(21, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id);
        let player = s.add_player("Aru", Sex::Male, 28, Rank::Commoner, Some("farmer"));
        (s, player)
    }

    /// Two villagers who know the player well, and each other.
    fn friends(s: &mut Society, player: &CharacterId) -> (CharacterId, CharacterId) {
        let adults: Vec<CharacterId> = s
            .living()
            .filter(|p| !p.is_player && p.spouse.is_none() && (18..40).contains(&p.age(s.date)))
            .map(|p| p.id.clone())
            .take(2)
            .collect();
        let (a, b) = (adults[0].clone(), adults[1].clone());
        for (x, y) in [(&a, player), (&b, player), (player, &a), (player, &b), (&a, &b), (&b, &a)] {
            let bond = s.get_mut(x).unwrap().bond(y);
            bond.affection = 0.5;
            bond.familiarity = 0.7;
            bond.trust_good = 4.0;
        }
        (a, b)
    }

    #[test]
    fn a_shy_lover_asks_a_friend_of_both_to_put_in_a_word() {
        let (mut s, player) = village();
        let (a, b) = friends(&mut s, &player);
        let reach = Reach {
            people: &[a.clone(), b.clone(), player.clone()],
            market: true,
        };
        assert!(wish(&s, &a, &player, &reach).is_none_or(|w| !matches!(w.plea, Plea::Matchmaking { .. })));
        {
            let p = s.get_mut(&a).unwrap();
            p.traits.extraversion = 0.2;
            p.doing = Activity::Leisure;
            let bond = p.bond(&b);
            bond.romance = Romance::Interested;
            bond.attraction = 0.8;
        }
        let w = wish(&s, &a, &player, &reach).expect("a wish");
        assert_eq!(w.plea, Plea::Matchmaking { beloved: b.clone() });
        // Nobody can be matched with someone the player cannot reach.
        let far = Reach {
            people: &[a.clone(), player.clone()],
            market: true,
        };
        assert!(wish(&s, &a, &player, &far).is_none_or(|w| !matches!(w.plea, Plea::Matchmaking { .. })));

        // Asked, promised, and kept by speaking of them to the beloved.
        let before = s.get(&b).unwrap().bonds.get(&a).unwrap().affection;
        let id = raise(&mut s, &a, &player, w.plea.clone(), w.urgency);
        assert!(wish(&s, &a, &player, &reach).is_none(), "nothing more while it is open");
        assert_eq!(answer(&mut s, id, &[Act::Accept]), Some(Answer::Promised));
        assert!(spoken_for(&mut s, &player, &b, &[]).is_empty(), "the asker must be named");
        assert_eq!(spoken_for(&mut s, &player, &b, std::slice::from_ref(&a)), vec![id]);
        assert_eq!(get(&s, id).unwrap().answer, Answer::Kept);
        assert!(s.get(&b).unwrap().bonds.get(&a).unwrap().affection > before);
        assert!(s.get(&a).unwrap().affect.get(Emotion::Gratitude) > 0.0);
    }

    #[test]
    fn a_spouse_asks_for_food_and_minding_the_children_only_when_it_is_needed() {
        let (mut s, _) = village();
        // A married player with young children.
        let (wife, player) = s
            .living()
            .filter(|p| p.sex == Sex::Female)
            .find_map(|p| {
                let husband = p.spouse.clone()?;
                let young = p.children.iter().filter_map(|c| s.get(c)).any(|c| c.age(s.date) < 5);
                young.then(|| (p.id.clone(), husband))
            })
            .expect("a young family");
        s.player = Some(player.clone());
        s.get_mut(&player).unwrap().is_player = true;
        let reach = Reach {
            people: &[wife.clone(), player.clone()],
            market: true,
        };
        let household = s.get(&wife).unwrap().household as usize;
        {
            let w = s.get_mut(&wife).unwrap();
            w.doing = Activity::Leisure;
            w.needs.set(Need::Rest, 1.0);
            w.needs.set(Need::Hunger, 1.0);
            w.affect.stress = 0.0;
        }
        s.households[household].food = 100.0;
        assert_eq!(wish(&s, &wife, &player, &reach), None, "a full larder and rested");
        s.households[household].food = 1.0;
        let w = wish(&s, &wife, &player, &reach).expect("food runs out");
        assert_eq!(w.plea, Plea::Errand);
        let no_market = Reach {
            people: reach.people,
            market: false,
        };
        assert!(wish(&s, &wife, &player, &no_market).is_none_or(|w| w.plea != Plea::Errand));
        let id = raise(&mut s, &wife, &player, Plea::Errand, w.urgency);
        answer(&mut s, id, &[Act::Promise]);
        assert!(keep(&mut s, id, 3.0));
        assert!(s.households[household].food >= 4.0);

        // The next day, worn out at work, she asks for the children instead.
        s.day += GAP_DAYS;
        s.households[household].food = 100.0;
        {
            let w = s.get_mut(&wife).unwrap();
            w.doing = Activity::Work;
            w.needs.set(Need::Rest, 0.3);
        }
        let w = wish(&s, &wife, &player, &reach).expect("tired");
        assert!(matches!(w.plea, Plea::Childcare { .. }), "{w:?}");
    }

    #[test]
    fn strangers_do_not_ask_and_nobody_asks_twice_in_a_day() {
        let (mut s, player) = village();
        let stranger = s
            .living()
            .find(|p| !p.is_player && !p.bonds.contains_key(&player))
            .map(|p| p.id.clone())
            .unwrap();
        {
            let p = s.get_mut(&stranger).unwrap();
            p.affect.feel(Emotion::Grief, 1.0);
            p.doing = Activity::Leisure;
        }
        let reach = Reach {
            people: &[stranger.clone(), player.clone()],
            market: true,
        };
        assert_eq!(wish(&s, &stranger, &player, &reach), None);
        // A friend in grief asks for company once, and not again soon after
        // the player walked past.
        {
            let p = s.get_mut(&stranger).unwrap();
            let b = p.bond(&player);
            b.affection = 0.6;
            b.familiarity = 0.8;
            b.trust_good = 5.0;
        }
        let w = wish(&s, &stranger, &player, &reach).expect("grief");
        assert_eq!(w.plea, Plea::Solace);
        put_off(&mut s, &stranger, &player, w.plea, w.urgency);
        assert_eq!(wish(&s, &stranger, &player, &reach), None);
        s.day += GAP_DAYS;
        assert!(wish(&s, &stranger, &player, &reach).is_some());
    }

    #[test]
    fn a_broken_promise_hurts_and_a_refusal_is_not_asked_again_soon() {
        let (mut s, player) = village();
        let (a, _) = friends(&mut s, &player);
        let id = raise(&mut s, &a, &player, Plea::Solace, 0.8);
        // Listening kindly is the favour itself.
        assert_eq!(answer(&mut s, id, &[Act::Comfort]), Some(Answer::Kept));

        let trust = s.get(&a).unwrap().bonds.get(&player).unwrap().trust();
        let id = raise(&mut s, &a, &player, Plea::Errand, 0.8);
        answer(&mut s, id, &[Act::Accept]);
        for _ in 0..=DUE_DAYS {
            s.day += 1;
            lapse(&mut s);
        }
        assert_eq!(get(&s, id).unwrap().answer, Answer::Broken);
        assert!(s.get(&a).unwrap().bonds.get(&player).unwrap().trust() < trust);

        let id = raise(&mut s, &a, &player, Plea::Solace, 0.8);
        assert_eq!(answer(&mut s, id, &[Act::Refuse]), Some(Answer::Refused));
        assert!(recently(&s, &a, &player, &Plea::Solace));
        s.day += AFTER_REFUSAL_DAYS;
        assert!(!recently(&s, &a, &player, &Plea::Solace));
    }

    #[test]
    fn the_asker_speaks_first_hears_yes_and_the_word_is_carried_to_the_beloved() {
        use crate::dialogue::Conversation;
        let (mut s, player) = village();
        let (a, b) = friends(&mut s, &player);
        {
            let p = s.get_mut(&a).unwrap();
            p.traits.extraversion = 0.2;
            p.doing = Activity::Leisure;
            let bond = p.bond(&b);
            bond.romance = Romance::Interested;
            bond.attraction = 0.8;
        }
        let reach = Reach {
            people: &[a.clone(), b.clone(), player.clone()],
            market: true,
        };
        let w = wish(&s, &a, &player, &reach).expect("a wish");
        let id = raise(&mut s, &a, &player, w.plea.clone(), w.urgency);
        let mut conv = Conversation::begin(&mut s, &a, 0.0).unwrap();
        assert_eq!(conv.favour, Some(id), "an open favour is picked up");
        let brief = conv.opening(&s);
        assert!(brief.contains("speaks first") && brief.contains("asked the player for help"));
        let beloved = s.get(&b).unwrap().name.clone();
        let opened = conv.open(&mut s, None);
        assert!(opened.reply.contains(&beloved), "{}", opened.reply);
        assert_eq!(conv.lines.len(), 1);

        let out = conv.say(&mut s, "Iya, tentu aku akan bicara dengannya.", |_, _, _| None);
        assert!(out.favours.contains(&(id, Answer::Promised)), "{:?}", out.favours);
        assert!(out.reply.contains("Terima kasih"), "{}", out.reply);

        // Later the player talks with the beloved and speaks of the asker.
        let name = s.get(&a).unwrap().name.clone();
        let mut other = Conversation::begin(&mut s, &b, 0.0).unwrap();
        let out = other.say(&mut s, &format!("Halo. {name} sering membicarakanmu, dia orang yang baik."), |_, _, _| None);
        assert!(out.favours.contains(&(id, Answer::Kept)), "{:?}", out.favours);
        assert_eq!(get(&s, id).unwrap().answer, Answer::Kept);
    }

    #[test]
    fn every_plea_has_an_opening_and_a_description_in_both_languages() {
        let (mut s, player) = village();
        let (a, b) = friends(&mut s, &player);
        let pleas = [
            Plea::Matchmaking { beloved: b.clone() },
            Plea::Errand,
            Plea::Childcare { child: b.clone() },
            Plea::Mending { hazard: Hazard::Flood },
            Plea::Peacemaking { other: b.clone() },
            Plea::Solace,
        ];
        let (asker, me) = (s.get(&a).unwrap(), s.get(&player).unwrap());
        for plea in &pleas {
            for lang in [Lang::Id, Lang::En] {
                let (line, gesture) = opening_line(&s, asker, me, plea, lang);
                assert!(line.len() > 20 && !gesture.is_empty());
                assert!(plea.describe(&s, lang).len() > 5);
            }
            if let Some(who) = plea.subject() {
                assert!(opening_line(&s, asker, me, plea, Lang::Id).0.contains(&s.get(who).unwrap().name) || matches!(plea, Plea::Childcare { .. }));
            }
        }
    }
}
