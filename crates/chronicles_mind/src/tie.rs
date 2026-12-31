//! What two people are to each other, from strangers to husband and wife, and
//! the steps from one to the next.
//!
//! The feelings of a [`Bond`] move by themselves, a little every time two
//! meet. A step is something else: one of the two asks for it with a gesture
//! ([`Touch`]) and the other takes it or does not. Nobody becomes anybody's
//! friend, sweetheart or spouse without having said yes to it, and the answer
//! comes from their own heart: how they feel, whom they are drawn to, whom
//! they belong to already and how far the two have come.
use crate::bond::{Bond, Friendship, Kin, Romance};
use crate::dialogue::touch::{Refusal, Touch, Welcome};
use crate::family::attraction;
use crate::lang::{Bi, Lang};
use crate::person::Person;
use crate::personality::Facet;
use crate::rand::roll;
use crate::society::{Society, pair_mut};
use crate::soul::{Disposition, Emotion};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// What the other is to somebody. The order is that of nearness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tie {
    Enemy,
    Cold,
    Acquaintance,
    Friend,
    Close,
    Smitten,
    Sweetheart,
    Betrothed,
    Married,
}

impl Tie {
    /// The steps of a life together, from the first to the last.
    pub const LADDER: [Tie; 7] = [
        Tie::Acquaintance,
        Tie::Friend,
        Tie::Close,
        Tie::Smitten,
        Tie::Sweetheart,
        Tie::Betrothed,
        Tie::Married,
    ];

    pub fn of(bond: Option<&Bond>) -> Tie {
        let Some(b) = bond else {
            return Tie::Acquaintance;
        };
        if b.romance == Romance::Married || b.kin == Some(Kin::Spouse) {
            Tie::Married
        } else if b.resentment >= 0.70 || b.affection <= -0.60 {
            Tie::Enemy
        } else if b.resentment >= 0.45 || b.affection <= -0.30 || b.romance == Romance::Estranged {
            Tie::Cold
        } else {
            match b.romance {
                Romance::Betrothed => Tie::Betrothed,
                Romance::Courting => Tie::Sweetheart,
                Romance::Interested => Tie::Smitten,
                _ if b.friendship == Friendship::Close || b.affection >= 0.60 => Tie::Close,
                _ if b.friendship == Friendship::Friend || b.affection >= 0.25 => Tie::Friend,
                _ => Tie::Acquaintance,
            }
        }
    }

    pub fn name(self) -> Bi {
        match self {
            Tie::Enemy => Bi::new("enemy", "musuh"),
            Tie::Cold => Bi::new("on bad terms", "renggang"),
            Tie::Acquaintance => Bi::new("acquaintance", "kenalan"),
            Tie::Friend => Bi::new("friend", "teman"),
            Tie::Close => Bi::new("close friend", "sahabat"),
            Tie::Smitten => Bi::new("smitten", "saling suka"),
            Tie::Sweetheart => Bi::new("sweetheart", "kekasih"),
            Tie::Betrothed => Bi::new("betrothed", "tunangan"),
            Tie::Married => Bi::new("married", "menikah"),
        }
    }

    /// The gesture that asks for the next step, if there is one.
    pub fn next(self) -> Option<Touch> {
        Some(match self {
            Tie::Enemy | Tie::Cold => Touch::Handshake,
            Tie::Acquaintance => Touch::HighFive,
            Tie::Friend => Touch::Pinky,
            Tie::Close => Touch::Flower,
            Tie::Smitten => Touch::Avow,
            Tie::Sweetheart => Touch::Ring,
            Tie::Betrothed => Touch::Vows,
            Tie::Married => return None,
        })
    }

    fn romantic(self) -> bool {
        self >= Tie::Smitten
    }
}

impl Touch {
    /// What two are to each other once the other has said yes to it.
    pub fn leads_to(self) -> Option<Tie> {
        Some(match self {
            Touch::HighFive => Tie::Friend,
            Touch::Pinky => Tie::Close,
            Touch::Flower => Tie::Smitten,
            Touch::Avow => Tie::Sweetheart,
            Touch::Ring => Tie::Betrothed,
            Touch::Vows => Tie::Married,
            _ => return None,
        })
    }
}

/// One facet of somebody's character, or how lively they are in general.
fn facet(p: &Person, facet: Facet) -> f32 {
    if p.psyche.formed {
        p.psyche.facet(facet)
    } else {
        p.traits.extraversion
    }
}

/// Whether somebody has given their word, or their heart, to anybody but
/// `other`.
fn bound(p: &Person, other: &CharacterId) -> bool {
    p.spouse.as_ref().is_some_and(|s| s != other)
        || p.bonds.iter().any(|(id, b)| {
            id != other && matches!(b.romance, Romance::Courting | Romance::Betrothed)
        })
}

/// How somebody takes it when another asks for the next step.
pub(crate) fn takes(
    society: &Society,
    npc: &Person,
    other: &Person,
    b: &Bond,
    touch: Touch,
    near: f32,
) -> Option<Welcome> {
    use Welcome::{Gladly, Refused, Shy, Willing};
    let tie = touch.leads_to()?;
    let now = Tie::of(Some(b));
    let rules = &society.rules;
    if tie.romantic() {
        if b.kin.is_some_and(|k| k != Kin::Spouse) {
            return Some(Refused(Refusal::Kin));
        }
        if !rules.pairs(npc.sex, other.sex) {
            return Some(Refused(Refusal::Unwilling));
        }
        if bound(npc, &other.id) || bound(other, &npc.id) {
            return Some(Refused(Refusal::Taken));
        }
        let pull = attraction(society.seed, npc, other, society.date).max(b.attraction);
        let hurt = b.romance == Romance::Spurned && b.affection < 0.35;
        if now < Tie::Smitten && (pull < rules.courtship_attraction || hurt) {
            return Some(Refused(Refusal::Unwilling));
        }
    }
    // What is so already is only said again.
    let ready = now >= tie
        || match touch {
            Touch::HighFive => near > 0.03,
            Touch::Pinky => now >= Tie::Friend && near > 0.26,
            Touch::Flower => near > 0.14,
            Touch::Avow => now >= Tie::Smitten && near > 0.30,
            Touch::Ring => now >= Tie::Sweetheart && b.affection >= rules.proposal_affection,
            _ => now >= Tie::Betrothed,
        };
    if !ready {
        return Some(Refused(Refusal::Soon));
    }
    let bold = facet(npc, Facet::SocialBoldness);
    Some(
        if tie.romantic() && tie < Tie::Betrothed && (npc.has(Disposition::Shy) || bold < 0.5) {
            Shy
        } else if tie.romantic() || near > 0.3 {
            Gladly
        } else {
            Willing
        },
    )
}

/// The two are this to each other from now on.
pub fn bind(society: &mut Society, a: &CharacterId, b: &CharacterId, tie: Tie) {
    let (Some(i), Some(k)) = (society.idx(a), society.idx(b)) else {
        return;
    };
    let sexes = [i, k].map(|x| society.people[x].sex);
    if i == k || tie.romantic() && !society.rules.pairs(sexes[0], sexes[1]) {
        return;
    }
    if tie == Tie::Married {
        marry(society, i, k);
        return;
    }
    let (x, y) = pair_mut(&mut society.people, i, k);
    for (p, other) in [(x, b), (y, a)] {
        let bond = p.bond(other);
        match tie {
            Tie::Friend => bond.friendship = bond.friendship.max(Friendship::Friend),
            Tie::Close | Tie::Smitten => bond.friendship = Friendship::Close,
            _ => {}
        }
        let romance = match tie {
            Tie::Smitten => Romance::Interested,
            Tie::Sweetheart => Romance::Courting,
            Tie::Betrothed => Romance::Betrothed,
            _ => continue,
        };
        // Nobody falls back a step by being asked for an earlier one.
        if !matches!(bond.romance, Romance::Married | Romance::Betrothed)
            && !(bond.romance == Romance::Courting && romance == Romance::Interested)
        {
            bond.romance = romance;
        }
        p.affect.feel(Emotion::Love, 0.25);
        p.affect.feel(Emotion::Joy, 0.25);
    }
}

/// Two who have known each other marry: what they feel for each other stays,
/// and their families become each other's.
fn marry(society: &mut Society, i: usize, k: usize) {
    if [i, k]
        .into_iter()
        .zip([k, i])
        .any(|(x, y)| bound(&society.people[x], &society.people[y].id))
    {
        return;
    }
    let ids = [i, k].map(|x| society.people[x].id.clone());
    let (x, y) = pair_mut(&mut society.people, i, k);
    for (p, other) in [(x, &ids[1]), (y, &ids[0])] {
        p.spouse = Some(other.clone());
        let bond = p.bond(other);
        bond.kin = Some(Kin::Spouse);
        bond.romance = Romance::Married;
        bond.friendship = Friendship::Close;
        p.affect.feel(Emotion::Love, 0.5);
        p.affect.feel(Emotion::Joy, 0.5);
        p.affect.feel(Emotion::Pride, 0.2);
    }
    society.join_families(i, k);
}

/// Two who were together go separate ways.
pub fn part(society: &mut Society, a: &CharacterId, b: &CharacterId) {
    let (Some(i), Some(k)) = (society.idx(a), society.idx(b)) else {
        return;
    };
    if i == k {
        return;
    }
    let (x, y) = pair_mut(&mut society.people, i, k);
    for (p, other) in [(x, b), (y, a)] {
        if p.spouse.as_ref() == Some(other) {
            p.spouse = None;
        }
        let bond = p.bond(other);
        if bond.kin == Some(Kin::Spouse) {
            bond.kin = None;
        }
        if !bond.romance.is_none() {
            bond.romance = Romance::Estranged;
        }
        p.affect.feel(Emotion::Sadness, 0.5);
    }
}

impl Person {
    /// `other` is no more to them than the closest of friends.
    pub(crate) fn friends_only(&mut self, other: &CharacterId) {
        if self.spouse.as_ref() == Some(other) {
            self.spouse = None;
        }
        let b = self.bond(other);
        let couple = b.romance.couple() || b.kin == Some(Kin::Spouse);
        if b.kin == Some(Kin::Spouse) {
            b.kin = None;
        }
        b.romance = Romance::None;
        b.attraction = 0.0;
        if couple {
            b.friendship = Friendship::Close;
        }
    }
}

/// `who` never married. Whoever they were married to keeps an old friend.
pub fn unwed(society: &mut Society, who: &CharacterId) {
    let Some(other) = society.get(who).and_then(|p| p.spouse.clone()) else {
        return;
    };
    for (a, b) in [(who, &other), (&other, who)] {
        if let Some(p) = society.get_mut(a) {
            p.spouse = None;
            p.friends_only(b);
        }
    }
}

/// Everybody is unmarried and promised to nobody. What a couple felt for each
/// other is left as the affection of old friends.
pub fn unattach(society: &mut Society) {
    for p in &mut society.people {
        p.spouse = None;
        p.bonds
            .retain(|_, b| !matches!(b.kin, Some(Kin::ParentInLaw | Kin::ChildInLaw)));
        for b in p.bonds.values_mut() {
            b.romance = Romance::None;
            if b.kin == Some(Kin::Spouse) {
                b.kin = None;
                b.attraction = 0.0;
                b.friendship = Friendship::Friend;
            }
        }
    }
}

/// For a world made to try things out: everything but the yes to `touch` is
/// there already. The affection, trust and nearness it takes are filled up;
/// nobody is bound to anybody by it.
pub fn ripen(society: &mut Society, npc: &CharacterId, player: &CharacterId, touch: Touch) {
    let need = society.rules.proposal_affection;
    let pull = society.rules.courtship_attraction;
    let sex = society.get(player).map(|p| p.sex);
    let pairs = society
        .get(npc)
        .zip(sex)
        .is_some_and(|(p, sex)| society.rules.pairs(p.sex, sex));
    let Some(p) = society.get_mut(npc) else {
        return;
    };
    let b = p.bond(player);
    let warm = match touch.leads_to() {
        Some(Tie::Friend) | None => 0.20,
        Some(Tie::Close) => 0.40,
        Some(Tie::Smitten) => 0.45,
        Some(Tie::Sweetheart) => 0.55,
        _ => need + 0.06,
    };
    b.affection = b.affection.max(warm);
    b.familiarity = b.familiarity.max(warm.min(0.6));
    b.resentment = 0.0;
    b.fear = 0.0;
    if pairs && touch.leads_to().is_some_and(Tie::romantic) {
        b.attraction = b.attraction.max(pull + 0.2);
    }
    p.grievances.retain(|g| g.against != *player);
}

/// Why somebody walks up to the player and speaks first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Overture {
    /// Somebody new, and they would like to know who that is.
    Meet,
    Greet,
    /// It has been days.
    Missed,
    Joke,
    Compliment,
    /// The player looks hurt or ill.
    Worry,
    /// Something lies between them, and they want it said.
    Quarrel,
    /// They are sorry it is so.
    Peace,
    /// A child who wants to know something.
    Curious,
    /// They ask for the next step themselves.
    Asks(Touch),
}

impl Overture {
    pub fn stance(self) -> crate::dialogue::Stance {
        use crate::dialogue::Stance;
        match self {
            Overture::Meet => Stance::Polite,
            Overture::Greet | Overture::Missed | Overture::Compliment => Stance::Warm,
            Overture::Joke | Overture::Curious => Stance::Pleased,
            Overture::Worry => Stance::Engaged,
            Overture::Quarrel => Stance::Cold,
            Overture::Peace => Stance::Softening,
            Overture::Asks(t) if t.leads_to().is_some_and(Tie::romantic) => Stance::Flustered,
            Overture::Asks(_) => Stance::Warm,
        }
    }

    /// For the voice: what has brought them.
    pub fn describe(self) -> String {
        let why = match self {
            Overture::Meet => {
                "they have not really met the player yet and want to know who they are"
            }
            Overture::Curious => {
                "they are a child, full of questions, and want to know what the player is doing"
            }
            Overture::Greet => "they saw the player and simply feel like a chat",
            Overture::Missed => "they have not seen the player for days, missed them, and say so",
            Overture::Joke => {
                "something funny has just come to their mind and they want to share it"
            }
            Overture::Compliment => "they like something about the player today and say what",
            Overture::Worry => {
                "the player looks hurt or unwell and they want to know what happened"
            }
            Overture::Quarrel => {
                "they are still angry about what the player did, and want it out in the open"
            }
            Overture::Peace => "there was bad blood between them and they want to make up",
            Overture::Asks(Touch::HighFive) => {
                "they like the player and ask whether the two are friends now"
            }
            Overture::Asks(Touch::Pinky) => {
                "they trust the player and ask for a promise to be the closest of friends"
            }
            Overture::Asks(Touch::Flower) => {
                "they have fallen for the player, bring a flower and admit it, nervously"
            }
            Overture::Asks(Touch::Avow) => {
                "they love the player and ask, with a beating heart, whether the two are together now"
            }
            Overture::Asks(Touch::Ring) => {
                "they want to spend their life with the player and ask them to marry them"
            }
            Overture::Asks(Touch::Vows) => {
                "the two are betrothed and they ask the player to marry them today"
            }
            Overture::Asks(_) => "they would like to be nearer to the player",
        };
        why.to_owned()
    }

    /// What they say without a voice. `{a}` is how they address the player.
    pub fn line(self, lang: Lang, pick: u64) -> &'static str {
        let lines: &[(&str, &str)] = match self {
            Overture::Meet => &[
                (
                    "Hello! [smile] I don't think we have met. What brings you here?",
                    "Halo! [smile] Kita belum pernah kenalan, ya. Sedang apa kau di sini?",
                ),
                (
                    "You there, [curious] are you new? I would remember that face.",
                    "Hei, [curious] kau orang baru, ya? Wajahmu pasti kuingat.",
                ),
            ],
            Overture::Greet => &[
                (
                    "{a}! [smile] There you are. How is your day going?",
                    "{a}! [smile] Kebetulan sekali. Bagaimana harimu?",
                ),
                (
                    "Hey, {a}. [smile] Do you have a moment? I feel like talking.",
                    "Hei, {a}. [smile] Ada waktu? Aku sedang ingin mengobrol.",
                ),
                (
                    "{a}, wait! [curious] Where are you off to?",
                    "{a}, tunggu! [curious] Kau mau ke mana?",
                ),
            ],
            Overture::Curious => &[
                (
                    "Hello! [curious] What are you doing? Can I watch?",
                    "Halo! [curious] Kau sedang apa? Aku boleh lihat?",
                ),
                (
                    "Hey! [smile] Do you know any stories? Mine are all finished.",
                    "Hei! [smile] Kau punya cerita? Ceritaku sudah habis semua.",
                ),
                (
                    "Look what I found! [laugh] It is a beetle. He is called Chief.",
                    "Lihat yang kutemukan! [laugh] Kumbang. Namanya Pak Kepala.",
                ),
            ],
            Overture::Missed => &[
                (
                    "{a}! [surprised] Where have you been? [smile] I was looking for you.",
                    "{a}! [surprised] Ke mana saja kau? [smile] Aku mencarimu.",
                ),
                (
                    "At last. [relieved] It has been quiet here without you, {a}.",
                    "Akhirnya. [relieved] Di sini sepi tanpamu, {a}.",
                ),
            ],
            Overture::Joke => &[
                (
                    "{a}, listen. [laugh] I greeted a scarecrow this morning, and waited for an answer!",
                    "{a}, dengar. [laugh] Tadi pagi aku menyapa orang-orangan sawah, dan kutunggu jawabannya!",
                ),
                (
                    "Don't laugh, {a}. [shy] I looked for my hat all day. [laugh] I was wearing it.",
                    "Jangan tertawa, {a}. [shy] Seharian kucari topiku. [laugh] Ternyata kupakai.",
                ),
            ],
            Overture::Compliment => &[
                (
                    "You look well today, {a}. [smile] Something is different, isn't it?",
                    "Kau tampak segar hari ini, {a}. [smile] Ada yang berbeda, ya?",
                ),
                (
                    "I like how you treat people, {a}. [smile] I just wanted to say that.",
                    "Aku suka caramu memperlakukan orang, {a}. [smile] Cuma mau bilang itu.",
                ),
            ],
            Overture::Worry => &[(
                "{a}, [worried] you are hurt! What happened? Let me see.",
                "{a}, [worried] kau terluka! Apa yang terjadi? Coba kulihat.",
            )],
            Overture::Quarrel => &[
                (
                    "{a}. [cold] We need to talk about what you did.",
                    "{a}. [cold] Kita perlu bicara soal perbuatanmu.",
                ),
                (
                    "Don't walk past me as if nothing happened, {a}. [angry] Why did you do that?",
                    "Jangan lewat seolah tak terjadi apa-apa, {a}. [angry] Kenapa kau lakukan itu?",
                ),
            ],
            Overture::Peace => &[(
                "{a}... [sad] I am tired of us being like this. [calm] Can we start again?",
                "{a}... [sad] Aku lelah kita begini terus. [calm] Bisa kita mulai lagi dari awal?",
            )],
            Overture::Asks(Touch::HighFive) => &[(
                "I like talking to you, {a}. [smile] So, are we friends now?",
                "Aku senang mengobrol denganmu, {a}. [smile] Jadi, kita berteman, kan?",
            )],
            Overture::Asks(Touch::Pinky) => &[(
                "{a}, I trust you more than anyone. [smile] Promise we stay best friends?",
                "{a}, kaulah yang paling kupercaya. [smile] Janji kita bersahabat terus?",
            )],
            Overture::Asks(Touch::Flower) => &[(
                "{a}... [shy] I picked this for you. [love] I think I like you. Will you take it?",
                "{a}... [shy] ini kupetik untukmu. [love] Kurasa aku menyukaimu. Kau mau menerimanya?",
            )],
            Overture::Asks(Touch::Avow) => &[(
                "My heart is racing, {a}. [shy] I love you. [love] Will you be mine?",
                "Jantungku berdebar, {a}. [shy] Aku mencintaimu. [love] Maukah kau jadi kekasihku?",
            )],
            Overture::Asks(Touch::Ring) => &[(
                "{a}, [love] I want to grow old with you. Will you marry me?",
                "{a}, [love] aku ingin menua bersamamu. Maukah kau menikah denganku?",
            )],
            Overture::Asks(Touch::Vows) => &[(
                "{a}, [love] why wait any longer? Let us marry today. Are you ready?",
                "{a}, [love] untuk apa menunggu lagi? Kita menikah hari ini. Kau siap?",
            )],
            Overture::Asks(_) => &[("Hello, {a}.", "Halo, {a}.")],
        };
        let (en, id) = lines[pick as usize % lines.len()];
        lang.pick(en, id)
    }
}

/// What would bring `npc` to the player of their own accord now, and how much
/// they want to, from 0 to 1. Only grown people look for a grown player, and
/// the shy do it less often.
pub fn overture(
    society: &Society,
    npc: &CharacterId,
    player: &CharacterId,
) -> Option<(Overture, f32)> {
    let (p, other) = (society.get(npc)?, society.get(player)?);
    let grown = society.rules.adult_age.max(18);
    if p.alive() && other.alive() && (4..grown).contains(&p.age(society.date)) {
        // A child comes with a question, and to nobody it is afraid of.
        let b = p.bonds.get(player);
        let bold = 0.30 + 0.4 * p.traits.extraversion + 0.3 * p.traits.openness;
        return (!b.is_some_and(|b| b.fear > 0.3 || b.affection < -0.2) && p.bondage.is_none())
            .then_some((Overture::Curious, bold));
    }
    if !p.alive()
        || !other.alive()
        || p.age(society.date) < grown
        || other.age(society.date) < grown
    {
        return None;
    }
    let none = Bond::default();
    let b = p.bonds.get(player).unwrap_or(&none);
    if b.fear > 0.4 {
        return None;
    }
    let draw = |key: u64| {
        roll(
            society.seed,
            &[
                0x0E27_0001,
                key,
                society.day as u64,
                crate::rand::hash_str(&npc.0),
            ],
        )
    };
    let open = 0.5 * facet(p, Facet::SocialBoldness) + 0.5 * facet(p, Facet::Sociability);
    let shy = if p.has(Disposition::Shy) { 0.15 } else { 0.0 };
    let tie = Tie::of(Some(b));
    let near = crate::dialogue::touch::nearness(b);
    let away = society.day - b.last_day;
    let known = b.contact_days > 0;
    if tie <= Tie::Cold {
        let peace = p.traits.agreeableness > 0.5 && b.affection > -0.4;
        return Some(if peace {
            (Overture::Peace, 0.35 + 0.3 * draw(1))
        } else {
            (Overture::Quarrel, 0.25 + 0.3 * draw(1) + 0.2 * b.resentment)
        });
    }
    if other.body.need_of_care() > 0.35 && near > 0.1 {
        return Some((Overture::Worry, 0.9));
    }
    // The next step, when it would be a yes from themselves.
    if let Some(step) = tie.next()
        && matches!(takes(society, p, other, b, step, near), Some(w) if !matches!(w, Welcome::Refused(_)))
        && draw(2) < 0.25 + 0.5 * open - shy
    {
        return Some((Overture::Asks(step), 0.55 + 0.3 * near + 0.1 * draw(3)));
    }
    let (what, base) = if !known {
        (Overture::Meet, 0.30)
    } else if away >= 3 && near > 0.25 {
        (Overture::Missed, 0.60)
    } else {
        let what = match draw(4) {
            x if x < 0.30 && b.affection > 0.1 => Overture::Compliment,
            x if x < 0.55 && facet(p, Facet::Liveliness) > 0.5 => Overture::Joke,
            _ => Overture::Greet,
        };
        (what, 0.25)
    };
    Some((
        what,
        (base + 0.35 * open + 0.3 * near + 0.1 * draw(5) - shy).clamp(0.0, 1.0),
    ))
}

#[cfg(test)]
mod tests;
