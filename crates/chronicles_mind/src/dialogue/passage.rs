//! What passes over somebody as a line reaches them.
//!
//! Nobody goes from one feeling straight into its answer. Words that hurt
//! find the smile of a moment ago still on the face; then they are taken in,
//! and only then does something rise: anger with one, a brave smile with
//! another, and under it, when it came from somebody dear, tears. A
//! [`Passage`] is that way from the feeling before to the one that stays. It
//! begins in silence, while the listener takes the line in, and goes on in
//! the words of the reply.
//!
//! Which way it goes follows from who they are (quick to anger, soft, proud,
//! mild, afraid), from how near the player is to them, and from how hard the
//! words fall. The same line said to the same person in the same mood passes
//! over them the same way.
//!
//! Nothing here is saved, and it changes nothing: it shows what the judgement
//! has done.
use super::judge::Judgement;
use super::news::{Take, Tidings, What};
use super::perform::{Cue, Performer, expressiveness, facet_or, gain};
use super::touch::{Answer, Refusal, Touch, Welcome};
use super::{Speaker, Stance};
use crate::act::Act;
use crate::bond::Romance;
use crate::personality::Facet;
use crate::rand::{clamp01, roll};
use crate::soul::{Disposition, Emotion};
use crate::wits;

/// The longest somebody stays without a word, in seconds.
pub const MOST_SILENCE: f32 = 2.8;

/// The draws a passage makes.
const RISES: u64 = 0x5041_5301;
const UNDER: u64 = 0x5041_5302;
const LASTS: u64 = 0x5041_5303;

/// One feeling on the way: its face, how strongly it shows, and how long it
/// lasts before the next, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feeling {
    pub cue: Cue,
    pub strength: f32,
    pub seconds: f32,
}

/// The feelings a line sets going, in their order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Passage {
    pub feelings: Vec<Feeling>,
    /// How many of them pass before a word is said.
    pub silent: usize,
    /// Every second counts: the words break out of the first fright, and no
    /// thought holds them up.
    pub hurry: bool,
}

impl Passage {
    /// Whether the line leaves the listener as they were.
    pub fn is_empty(&self) -> bool {
        self.feelings.is_empty()
    }

    /// The feelings the reply is said with.
    pub fn spoken(&self) -> &[Feeling] {
        &self.feelings[self.silent.min(self.feelings.len())..]
    }

    /// Seconds before the first word: the silent feelings, and a moment for
    /// the next to be seen.
    pub fn silence(&self) -> f32 {
        if self.is_empty() {
            return 0.0;
        }
        let still = &self.feelings[..self.silent.min(self.feelings.len())];
        let first = if self.hurry { 0.1 } else { 0.35 };
        first + still.iter().map(|f| f.seconds).sum::<f32>()
    }

    /// The feeling that stays.
    pub fn last(&self) -> Option<&Feeling> {
        self.feelings.last()
    }

    pub fn has(&self, cue: Cue) -> bool {
        self.feelings.iter().any(|f| f.cue == cue)
    }

    /// The way it goes, for the voice.
    pub fn describe(&self) -> String {
        let names: Vec<&str> = self.feelings.iter().map(|f| f.cue.key()).collect();
        names.join(", then ")
    }
}

/// How this person takes things from this other.
struct Nature {
    /// Quick to anger.
    fire: f32,
    /// Easily moved to tears.
    soft: f32,
    /// Afraid of the player.
    fear: f32,
    pride: f32,
    /// Would rather smile it away than quarrel.
    mild: f32,
    /// Shows things to people, or keeps them.
    show: f32,
    bold: f32,
    lively: f32,
    /// How dear the player is to them.
    close: f32,
    /// How low they are already.
    low: f32,
}

impl Nature {
    fn of(who: &Performer) -> Self {
        let p = who.person;
        let t = &p.traits;
        let a = &p.affect;
        let own = |facet, broad| facet_or(p, facet, broad);
        let is = |d: Disposition| if p.has(d) { 1.0 } else { 0.0 };
        let low = a.get(Emotion::Grief).max(a.get(Emotion::Sadness));
        let (fear, close) = who.bond.map_or((0.0, 0.0), |b| {
            let tie = if b.kin.is_some() { 0.35 } else { 0.0 }
                + if b.romance.is_none() { 0.0 } else { 0.3 };
            (
                b.fear,
                clamp01(b.affection.max(0.0) * 1.1 + tie + 0.3 * b.attraction),
            )
        });
        Self {
            fire: clamp01(
                0.55 * (1.0 - own(Facet::Patience, t.agreeableness))
                    + 0.30 * (1.0 - own(Facet::Gentleness, t.agreeableness))
                    + 0.25 * is(Disposition::HotTempered)
                    - 0.20 * is(Disposition::Calm)
                    + 0.40 * a.get(Emotion::Anger),
            ),
            soft: clamp01(
                0.35 * own(Facet::Sentimentality, t.emotionality)
                    + 0.25 * own(Facet::Dependence, t.emotionality)
                    + 0.30 * t.emotionality
                    + 0.35 * low
                    + 0.15 * a.stress,
            ),
            fear: clamp01(
                fear + 0.35 * (own(Facet::Fearfulness, t.emotionality) - 0.5)
                    + 0.5 * a.get(Emotion::Fear)
                    - 0.15 * is(Disposition::Brave),
            ),
            pride: clamp01(
                0.45 * (1.0 - own(Facet::Modesty, t.honesty))
                    + 0.30 * own(Facet::SocialSelfEsteem, t.extraversion)
                    + 0.30 * is(Disposition::Proud),
            ),
            mild: clamp01(
                0.5 * own(Facet::Gentleness, t.agreeableness)
                    + 0.5 * own(Facet::Flexibility, t.agreeableness),
            ),
            show: expressiveness(p),
            bold: own(Facet::SocialBoldness, t.extraversion),
            lively: own(Facet::Liveliness, t.extraversion),
            close,
            low,
        }
    }
}

/// One of `choices` by its weight; those at or below nothing are out.
fn draw(at: f32, choices: &[(Option<Cue>, f32)]) -> Option<Cue> {
    let all: f32 = choices.iter().map(|(_, w)| w.max(0.0)).sum();
    let mut at = at * all;
    for (cue, w) in choices {
        at -= w.max(0.0);
        if at < 0.0 {
            return *cue;
        }
    }
    None
}

/// Whether a face is a glad one.
pub fn bright(cue: Cue) -> bool {
    matches!(
        cue,
        Cue::Smile
            | Cue::Laugh
            | Cue::Smirk
            | Cue::Love
            | Cue::Shy
            | Cue::Proud
            | Cue::Grateful
            | Cue::Relieved
    )
}

/// Whether a face is one of hurt, anger or fear.
pub fn dark(cue: Cue) -> bool {
    matches!(
        cue,
        Cue::Sad
            | Cue::Cry
            | Cue::Angry
            | Cue::Annoyed
            | Cue::Afraid
            | Cue::Worried
            | Cue::Jealous
            | Cue::Disgust
            | Cue::Ashamed
            | Cue::Cold
    )
}

/// How long a feeling lasts on the way, at the least and how much more.
fn lasting(cue: Cue) -> (f32, f32) {
    match cue {
        Cue::Surprised => (0.45, 0.45),
        Cue::Angry => (1.10, 0.80),
        Cue::Cry => (2.60, 1.60),
        Cue::Sad => (1.10, 0.80),
        Cue::Afraid | Cue::Shy | Cue::Love | Cue::Grateful => (1.10, 0.70),
        Cue::Laugh => (1.30, 0.80),
        Cue::Smirk | Cue::Tired | Cue::Confused | Cue::Doubt => (0.60, 0.40),
        Cue::Smile | Cue::Annoyed | Cue::Cold | Cue::Proud | Cue::Pleading => (0.90, 0.50),
        _ => (0.75, 0.45),
    }
}

/// What passes over somebody who is touched, or asked for it.
/// `dear` is whether the two love each other.
fn held(n: &Nature, a: &Answer, dear: bool, seed: u64) -> Vec<(Cue, f32)> {
    use Touch::{
        Avow, Carry, Dance, Flower, Foreheads, HandInHand, Handshake, HighFive, Hug, KissBrow,
        KissCheek, KissLips, Pinky, Ring, Salim, Vows,
    };
    let shy = a.welcome == Welcome::Shy;
    // Of their own accord nothing takes them by surprise.
    let own = a.by == Speaker::Npc;
    let mut way = Vec::with_capacity(4);
    if let Welcome::Refused(why) = a.welcome {
        match why {
            _ if a.forced() => {
                way.push((Cue::Surprised, 0.40));
                way.push(if n.fear > n.fire {
                    (Cue::Afraid, 0.80)
                } else {
                    (Cue::Angry, 0.80)
                });
            }
            Refusal::Sore | Refusal::Afraid => {}
            Refusal::Soon => {
                way.push((Cue::Surprised, 0.45));
                way.push((Cue::Shy, 0.60));
                way.push((Cue::Smile, 0.40));
            }
            Refusal::Later => way.push((Cue::Smile, 0.35)),
            Refusal::Heavy | Refusal::Enough => {
                way.push((Cue::Surprised, 0.35));
                way.push(if n.lively > 0.3 {
                    (Cue::Laugh, 0.65)
                } else {
                    (Cue::Smile, 0.6)
                });
                way.push((Cue::Smile, 0.5));
            }
            Refusal::Watched | Refusal::Unwed => {
                way.push((Cue::Surprised, 0.45));
                way.push((Cue::Shy, 0.75));
                way.push((Cue::Smile, 0.35));
            }
            Refusal::Young | Refusal::Kin | Refusal::Taken => {
                way.push((Cue::Surprised, 0.60));
                way.push((
                    if n.fire > 0.5 {
                        Cue::Disgust
                    } else {
                        Cue::Worried
                    },
                    0.60,
                ));
                way.push((Cue::Cold, 0.45));
            }
            Refusal::Distant | Refusal::Unwilling => {
                way.push((Cue::Surprised, 0.45));
                way.push((Cue::Worried, 0.50));
                way.push(if n.mild > 0.45 {
                    (Cue::Smile, 0.28)
                } else {
                    (Cue::Cold, 0.40)
                });
            }
        }
        return way;
    }
    if !own && !matches!(a.wish.touch, Handshake | Salim) {
        way.push((Cue::Surprised, if shy { 0.50 } else { 0.28 }));
    }
    match a.wish.touch {
        Handshake => way.push((Cue::Smile, 0.55)),
        Salim => way.push((if own { Cue::Calm } else { Cue::Smile }, 0.55)),
        Hug if a.comfort > 0.35 => {
            let tears = n.soft + 0.6 * a.comfort > 0.62;
            way.push(if tears {
                (Cue::Cry, 0.50 + 0.45 * a.comfort)
            } else {
                (Cue::Sad, 0.60)
            });
            way.push((Cue::Relieved, 0.55));
        }
        Hug | KissCheek | KissBrow | KissLips if shy => {
            way.push((Cue::Shy, 0.80));
            way.push(if dear {
                (Cue::Love, 0.40 + 0.4 * n.close)
            } else {
                (Cue::Smile, 0.50)
            });
        }
        KissLips => {
            way.push((Cue::Love, 0.85));
            way.push((Cue::Smile, 0.60));
        }
        Hug | KissCheek | KissBrow => {
            let first = draw(
                roll(seed, &[RISES]),
                &[
                    (Some(Cue::Love), if dear { 1.1 } else { 0.0 }),
                    (Some(Cue::Grateful), 0.3 + 0.4 * n.close),
                    (Some(Cue::Laugh), 0.5 * n.lively),
                ],
            );
            way.push((first.unwrap_or(Cue::Smile), 0.70));
            way.push((Cue::Smile, 0.60));
        }
        HandInHand => {
            if shy {
                way.push((Cue::Shy, 0.70));
            }
            way.push((Cue::Smile, 0.65));
        }
        HighFive => {
            way.push((if n.lively > 0.3 { Cue::Laugh } else { Cue::Smile }, 0.70));
            way.push((Cue::Smile, 0.60));
        }
        Pinky => {
            way.push((Cue::Proud, 0.45));
            way.push((Cue::Smile, 0.70));
        }
        Flower | Foreheads => {
            way.push((if shy { Cue::Shy } else { Cue::Smile }, 0.75));
            way.push((Cue::Love, 0.65));
        }
        Avow => {
            way.push((if shy { Cue::Shy } else { Cue::Relieved }, 0.75));
            way.push((Cue::Love, 0.85));
            way.push((Cue::Smile, 0.60));
        }
        // It comes over them all at once.
        Ring | Vows => {
            if n.soft > 0.30 {
                way.push((Cue::Cry, 0.45));
            }
            way.push((Cue::Love, 0.90));
            way.push((Cue::Smile, 0.70));
        }
        Dance => {
            way.push((if shy { Cue::Shy } else { Cue::Laugh }, 0.60));
            way.push((Cue::Smile, 0.70));
        }
        Carry => {
            way.push(match (shy, n.lively > 0.35) {
                (true, _) => (Cue::Shy, 0.80),
                (_, true) => (Cue::Laugh, 0.70),
                _ => (Cue::Relieved, 0.50),
            });
            way.push((Cue::Smile, 0.60));
        }
    }
    way
}

/// What passes over somebody who is told terrible news.
fn told(n: &Nature, t: &Tidings, seed: u64) -> Vec<(Cue, f32)> {
    let k = t.near;
    let what = t.news.what;
    // Near enough for tears.
    let tears = n.soft + 0.5 * k;
    let mut way = Vec::with_capacity(4);
    match t.take {
        // They stay with it, and are not struck anew by every line.
        Take::Caring if t.again > 0 => {
            way.push((Cue::Sad, 0.35 + 0.25 * k));
            if n.close > 0.4 && roll(seed, &[RISES]) < 0.5 {
                // A small smile, to hold on to.
                way.push((Cue::Smile, 0.35));
            }
        }
        Take::Caring if what.within() => {
            way.push((Cue::Worried, 0.45 + 0.3 * k));
            if n.close > 0.4 {
                way.push((Cue::Smile, 0.35));
            }
        }
        Take::Alarmed if t.again > 0 => way.push((Cue::Determined, 0.65)),
        Take::Fooled if t.again > 1 => {
            way.push((
                if n.fire > n.soft {
                    Cue::Angry
                } else {
                    Cue::Sad
                },
                0.6,
            ));
        }
        Take::Persuaded => {
            way.push((Cue::Doubt, 0.7));
            way.push((Cue::Afraid, 0.55 + 0.3 * k));
            way.push((Cue::Determined, 0.7));
        }
        Take::Struck => {
            way.push((Cue::Surprised, 0.60 + 0.40 * k));
            match what {
                _ if t.news.own_doing => {
                    way.push((Cue::Afraid, 0.60 + 0.4 * n.fear));
                    way.push((Cue::Angry, 0.95));
                    if tears > 0.7 {
                        way.push((Cue::Cry, 0.90));
                    }
                }
                What::Died => {
                    // At first it cannot be true.
                    if roll(seed, &[RISES]) < 0.6 {
                        way.push((Cue::Confused, 0.55));
                    } else {
                        way.push((Cue::Afraid, 0.75));
                    }
                    way.push(if tears > 0.6 {
                        (Cue::Cry, 0.70 + 0.30 * k)
                    } else {
                        (Cue::Sad, 0.95)
                    });
                }
                What::Ill => way.push((Cue::Worried, 0.65 + 0.3 * k)),
                _ => {
                    way.push((Cue::Afraid, 0.65 + 0.35 * k));
                    let then = draw(
                        roll(seed, &[UNDER]),
                        &[
                            (Some(Cue::Cry), 1.2 * n.soft * k),
                            (Some(Cue::Pleading), 0.45),
                            (Some(Cue::Determined), 0.25 + 0.6 * n.bold),
                        ],
                    );
                    way.extend(then.map(|c| (c, 0.80)));
                }
            }
        }
        Take::Going => {
            way.push((Cue::Afraid, 0.80));
            way.push((Cue::Determined, 0.70));
        }
        Take::Mourning => {
            way.push((Cue::Sad, 0.45 + 0.4 * k));
            if t.days.is_some_and(|d| d < 200) && tears > 0.75 {
                way.push((Cue::Cry, 0.60));
            }
        }
        Take::Aware => {
            way.push((Cue::Worried, 0.65));
            way.push((Cue::Grateful, 0.45));
        }
        Take::Unbelieved => {
            way.push((Cue::Surprised, 0.55));
            way.push((Cue::Doubt, 0.75));
            if n.fire > 0.4 {
                way.push((Cue::Angry, 0.60));
            }
        }
        Take::Nobody => way.push((Cue::Confused, 0.65)),
        Take::Caring => {
            let grave = matches!(what, What::Despair | What::Died);
            if t.news.old {
                way.push((Cue::Sad, 0.55));
            } else {
                way.push((Cue::Surprised, if grave { 0.60 } else { 0.35 }));
                way.push(match what {
                    What::Died => (Cue::Sad, 0.80),
                    What::Danger | What::Ruin | What::Lost => (Cue::Worried, 0.80),
                    _ => (Cue::Worried, 0.70),
                });
                if grave && n.soft * n.close > 0.35 {
                    way.push((Cue::Cry, 0.50));
                } else if matches!(what, What::Danger | What::Lost) {
                    way.push((Cue::Determined, 0.60));
                }
            }
        }
        Take::Alarmed => {
            way.push((Cue::Surprised, 0.65));
            way.push((Cue::Worried, 0.70));
            if matches!(what, What::Danger | What::Ruin | What::Lost) {
                way.push((Cue::Determined, 0.60));
            }
        }
        Take::Unmoved => way.push((Cue::Cold, 0.55)),
        Take::Fooled => {
            way.push((Cue::Surprised, 0.60));
            // One breath of relief.
            way.push((Cue::Relieved, 0.45));
            way.push((Cue::Angry, 0.60 + 0.4 * n.fire));
            if tears > 0.8 && k > 0.35 {
                way.push((Cue::Cry, 0.65));
            }
        }
    }
    way
}

/// The way from the face they wear, `worn`, to the one the line leaves them
/// with. Empty when it does not move them.
pub fn passage(who: &Performer, worn: (Cue, f32), j: &Judgement, seed: u64) -> Passage {
    let n = Nature::of(who);
    let has = |a: Act| j.acts.contains(&a);
    // How hard the words fall, and how much good they do. What a friend says
    // goes deeper than what a stranger does. A want of manners is no blow.
    let slip = j.face_threat;
    let blow = -6.0 * (j.affection + 0.5 * slip) + 5.0 * (j.resentment - 0.2 * slip) + 0.35 * slip;
    let wound = clamp01(blow * (0.8 + 0.5 * n.close));
    let good = clamp01(12.0 * j.affection + 6.0 * j.attraction + 0.4 * j.trust);
    let quick = wits::quickness(who.person, who.today);
    let glad = bright(worn.0) || (worn.0 == Cue::Curious && n.close > 0.2);
    // Somebody already angry or cold is not surprised by more of it.
    let braced = matches!(
        worn.0,
        Cue::Angry | Cue::Annoyed | Cue::Cold | Cue::Disgust | Cue::Cry
    ) || who.bond.is_some_and(|b| b.resentment > 0.45);

    // Two who love each other do not only thank.
    let dear = who.bond.is_some_and(|b| {
        matches!(
            b.romance,
            Romance::Courting | Romance::Betrothed | Romance::Married
        ) && b.affection > 0.2
    });
    // What the player begins comes over them. What they do themselves comes
    // out of what they feel, so the feeling goes first.
    let (asked, own) = match &j.touch {
        Some(t) if t.by == Speaker::Player => (Some(t), None),
        t => (None, t.as_ref()),
    };
    let mut way = match &j.news {
        Some(t) => told(&n, t, seed),
        None => asked.map_or_else(|| Vec::with_capacity(5), |t| held(&n, t, dear, seed)),
    };
    let hurt = matches!(
        who.stance,
        Stance::Offended | Stance::Angry | Stance::Hurt | Stance::Defiant | Stance::Confronting
    );
    match who.stance {
        _ if !way.is_empty() => {}
        // A word that is only out of place is taken with one look.
        _ if hurt && wound > 0.20 => {
            if !braced && (glad || wound > 0.22) {
                let k = 0.32 + 0.40 * wound + 0.22 * n.close + if glad { 0.10 } else { 0.0 };
                way.push((Cue::Surprised, k));
            }
            let toward = |s: Stance, by: f32| if who.stance == s { by } else { 0.0 };
            // Whoever is afraid swallows it.
            let anger = (0.10
                + 1.0 * n.fire
                + 0.35 * wound
                + toward(Stance::Angry, 0.60)
                + toward(Stance::Offended, 0.20)
                - toward(Stance::Hurt, 0.35))
                * (1.0 - 0.80 * n.fear);
            let first = draw(
                roll(seed, &[RISES]),
                &[
                    (Some(Cue::Angry), anger),
                    (
                        Some(Cue::Sad),
                        0.05 + 0.9 * n.soft * (0.25 + 0.75 * n.close) + toward(Stance::Hurt, 0.7),
                    ),
                    (Some(Cue::Afraid), 1.3 * (n.fear - 0.18).max(0.0)),
                    (
                        Some(Cue::Cold),
                        0.10 + 0.5 * n.pride * (1.0 - n.show) + toward(Stance::Defiant, 0.15),
                    ),
                    (Some(Cue::Determined), toward(Stance::Defiant, 0.9)),
                    // Tries to laugh it off.
                    (
                        Some(Cue::Smile),
                        0.45 * n.mild * (1.0 - wound) * (1.0 - n.fire),
                    ),
                ],
            )
            .unwrap_or(Cue::Annoyed);
            // A small slight makes cross, not furious.
            let first = if first == Cue::Angry && wound < 0.55 - 0.25 * n.fire {
                Cue::Annoyed
            } else {
                first
            };
            way.push((
                first,
                match first {
                    Cue::Smile => 0.34,
                    Cue::Angry => 0.45 + 0.35 * wound + 0.20 * n.fire,
                    _ => 0.50 + 0.45 * wound,
                },
            ));
            // What lies under it, when it goes deep enough.
            if wound > 0.30 {
                // Before a stranger the tears are kept for later.
                let tears = n.soft * (0.08 + 0.92 * n.close) * (0.5 + 0.7 * wound);
                let under = match first {
                    Cue::Angry | Cue::Annoyed => draw(
                        roll(seed, &[UNDER]),
                        &[
                            (Some(Cue::Cry), 2.4 * tears),
                            (Some(Cue::Cold), 0.45 * n.pride),
                            (None, 0.30 + 0.5 * n.fire),
                        ],
                    ),
                    Cue::Sad => draw(
                        roll(seed, &[UNDER]),
                        &[
                            (Some(Cue::Cry), 0.15 + 2.2 * tears),
                            (Some(Cue::Cold), 0.35 * n.pride),
                            (None, 0.30),
                        ],
                    ),
                    Cue::Afraid => draw(
                        roll(seed, &[UNDER]),
                        &[
                            (Some(Cue::Cry), 0.9 * n.soft),
                            (Some(Cue::Pleading), 0.35),
                            // Cornered.
                            (Some(Cue::Angry), 0.45 * n.fire),
                            (None, 0.30),
                        ],
                    ),
                    Cue::Cold | Cue::Determined => draw(
                        roll(seed, &[UNDER]),
                        &[
                            (Some(Cue::Sad), 1.1 * tears),
                            (Some(Cue::Angry), 0.6 * n.fire),
                            (None, 0.45),
                        ],
                    ),
                    // The smile does not hold.
                    _ => draw(
                        roll(seed, &[UNDER]),
                        &[
                            (Some(Cue::Sad), 0.3 + n.soft),
                            (Some(Cue::Annoyed), 0.2 + n.fire),
                        ],
                    ),
                };
                if let Some(cue) = under {
                    let k = if cue == Cue::Cry { 0.70 } else { 0.55 };
                    way.push((cue, k + 0.30 * wound));
                }
            }
        }
        Stance::Afraid => {
            if worn.0 != Cue::Afraid {
                way.push((Cue::Surprised, 0.75));
            }
            way.push((Cue::Afraid, 0.65 + 0.35 * n.fear.max(wound)));
            let under = draw(
                roll(seed, &[UNDER]),
                &[
                    (Some(Cue::Cry), 0.8 * n.soft),
                    (Some(Cue::Pleading), 0.45),
                    (Some(Cue::Angry), 0.6 * n.fire * n.bold),
                    (None, 0.40),
                ],
            );
            way.extend(under.map(|c| (c, 0.70)));
        }
        Stance::Irritated => {
            way.push((Cue::Tired, 0.40));
            way.push((Cue::Annoyed, 0.60 + 0.3 * n.fire));
        }
        Stance::Unconvinced => {
            let first = if n.pride > 0.5 {
                Cue::Smirk
            } else {
                Cue::Doubt
            };
            way.push((first, 0.45));
            way.push(if n.close * n.soft > 0.25 {
                (Cue::Sad, 0.6)
            } else {
                (Cue::Cold, 0.6)
            });
        }
        Stance::Moved => {
            way.push((Cue::Surprised, 0.30 + 0.2 * good));
            let low = n.low > 0.30 && n.soft > 0.35;
            if low {
                // Held in for a long time, and now somebody is kind.
                way.push((Cue::Cry, 0.55 + 0.4 * n.low));
            } else if n.low > 0.15 {
                way.push((Cue::Sad, 0.45));
            }
            let first = draw(
                roll(seed, &[RISES]),
                &[
                    (Some(Cue::Grateful), 0.55),
                    (Some(Cue::Love), if dear { 1.1 } else { 0.0 }),
                    (
                        Some(Cue::Shy),
                        if dear { 0.4 * (1.0 - n.bold) } else { 0.1 },
                    ),
                    // Tears of joy.
                    (
                        Some(Cue::Cry),
                        if low {
                            0.0
                        } else {
                            0.9 * n.soft * n.close * good
                        },
                    ),
                ],
            )
            .unwrap_or(Cue::Grateful);
            way.push((first, if first == Cue::Cry { 0.45 } else { 0.72 }));
            if first == Cue::Cry {
                way.push((if dear { Cue::Love } else { Cue::Grateful }, 0.65));
            } else if n.lively > 0.35 || dear {
                way.push((Cue::Smile, 0.55));
            }
        }
        Stance::Softening => {
            way.push((if n.pride > 0.5 { Cue::Cold } else { Cue::Doubt }, 0.50));
            if n.close > 0.30 {
                way.push((Cue::Sad, 0.55));
            }
            let sore = who.bond.map_or(0.0, |b| b.resentment);
            if n.soft * n.close > 0.35 && sore > 0.25 {
                way.push((Cue::Cry, 0.60));
            }
            way.push((Cue::Relieved, 0.60));
        }
        Stance::Flustered => {
            way.push((Cue::Surprised, 0.55));
            way.push((Cue::Shy, 0.65 + 0.3 * (1.0 - n.bold)));
            let after = draw(
                roll(seed, &[UNDER]),
                &[
                    (Some(Cue::Love), 0.2 + 0.9 * n.close),
                    (Some(Cue::Smile), 0.5),
                    (Some(Cue::Laugh), 0.4 * n.lively),
                ],
            );
            way.extend(after.map(|c| (c, 0.55)));
        }
        Stance::Uncomfortable => {
            way.push((Cue::Surprised, 0.40));
            way.push((Cue::Worried, 0.55));
            way.push(if n.mild > 0.5 {
                (Cue::Smile, 0.28)
            } else {
                (Cue::Cold, 0.45)
            });
        }
        // The joke arrives, and then the laugh.
        Stance::Pleased | Stance::Warm | Stance::Polite if has(Act::Joke) && good > 0.02 => {
            way.push((Cue::Confused, 0.32));
            way.push(if n.lively > 0.35 {
                (Cue::Laugh, 0.45 + 0.5 * n.lively)
            } else {
                (Cue::Smile, 0.65)
            });
            if n.lively > 0.35 {
                way.push((Cue::Smile, 0.55));
            }
        }
        Stance::Pleased => {
            if !glad || good > 0.30 {
                way.push((Cue::Surprised, 0.28 + 0.4 * good));
            }
            let first = draw(
                roll(seed, &[RISES]),
                &[
                    (
                        Some(Cue::Shy),
                        0.15 + 0.7 * (1.0 - n.bold) + if has(Act::Flirt) { 0.5 } else { 0.0 },
                    ),
                    (Some(Cue::Laugh), 0.5 * n.lively * n.bold),
                    (Some(Cue::Proud), 0.6 * n.pride),
                    (Some(Cue::Grateful), 0.2 + 0.5 * n.soft),
                    (Some(Cue::Smile), 0.35),
                ],
            );
            let first = first.unwrap_or(Cue::Smile);
            way.push((first, 0.70));
            if first != Cue::Smile {
                way.push((Cue::Smile, 0.55));
            }
        }
        Stance::Intrigued => {
            way.push((Cue::Surprised, 0.45));
            way.push((Cue::Curious, 0.80));
        }
        Stance::Suspicious => {
            way.push((Cue::Curious, 0.35));
            way.push((Cue::Doubt, 0.80));
            if n.pride > 0.55 {
                way.push((Cue::Smirk, 0.40));
            }
        }
        Stance::Confused => {
            way.push((Cue::Doubt, 0.40));
            way.push((Cue::Confused, 0.75));
            if n.lively > 0.6 && n.close > 0.2 {
                way.push((Cue::Smile, 0.40));
            }
        }
        _ => {}
    }
    if let Some(t) = own
        && way.is_empty()
    {
        way = held(&n, t, dear, seed);
    }
    if way.is_empty() {
        return Passage::default();
    }
    // The glad face of a moment ago: the words have not reached them yet.
    let reaches = (glad && !bright(way[0].0) && way[0].0 != Cue::Curious).then_some(Feeling {
        cue: worn.0,
        strength: worn.1,
        seconds: 0.22 + 0.30 * (1.0 - quick),
    });
    if way[0].0 == worn.0 && way.len() > 1 {
        way.remove(0);
    }
    way.dedup_by_key(|w| w.0);
    let show = n.show;
    let mut feelings: Vec<Feeling> = reaches.into_iter().collect();
    let hurry = j.news.as_ref().is_some_and(Tidings::hurries);
    let struck = feelings.len();
    for (i, (cue, base)) in way.into_iter().enumerate() {
        let (least, more) = lasting(cue);
        let own = roll(seed, &[LASTS, i as u64]);
        feelings.push(Feeling {
            cue,
            strength: gain(who.person, show, cue, base.min(1.0)),
            seconds: (least + more * own) * if hurry { 0.6 } else { 1.18 - 0.32 * quick },
        });
    }
    // The last feeling is for the words, and after a long way the one before
    // it too: the voice breaks in the middle of the anger.
    let count = feelings.len();
    let silent = match count {
        // One look, and the words are out.
        _ if hurry => {
            let look = matches!(feelings[struck].cue, Cue::Surprised | Cue::Doubt);
            (struck + usize::from(look)).min(count - 1)
        }
        0 | 1 => 0,
        2 | 3 => count - 1 - usize::from(dark(feelings[count - 1].cue) && count == 3),
        _ => count - 2,
    };
    let still: f32 = feelings[..silent].iter().map(|f| f.seconds).sum();
    if still > MOST_SILENCE {
        for f in &mut feelings[..silent] {
            f.seconds *= MOST_SILENCE / still;
        }
    }
    Passage {
        feelings,
        silent,
        hurry,
    }
}

/// What a strong feeling ebbs into once the words are over, and how many
/// seconds it stays first.
pub fn ebb(cue: Cue, strength: f32) -> Option<(f32, Cue, f32)> {
    let k = strength.min(1.0);
    Some(match cue {
        Cue::Cry => (6.0 + 9.0 * k, Cue::Sad, 0.40 + 0.35 * k),
        Cue::Angry => (3.5 + 5.0 * k, Cue::Annoyed, 0.35 + 0.35 * k),
        Cue::Afraid => (4.0 + 5.0 * k, Cue::Worried, 0.35 + 0.35 * k),
        Cue::Sad if k > 0.45 => (6.0 + 5.0 * k, Cue::Sad, 0.6 * k),
        Cue::Laugh => (1.6 + 1.2 * k, Cue::Smile, 0.30 + 0.3 * k),
        Cue::Shy | Cue::Love => (3.0 + 2.5 * k, Cue::Smile, 0.25 + 0.25 * k),
        Cue::Surprised => (1.2, Cue::Curious, 0.30),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Society;
    use crate::culture::CultureKey;
    use crate::dialogue::Conversation;
    use crate::era::Era;
    use crate::lang::Lang;
    use crate::person::Person;

    /// Two adults of a village, and the first line between them.
    struct Pair {
        society: Society,
        npc: chronicles_ids::CharacterId,
    }

    impl Pair {
        fn new(shape: impl Fn(&mut Person)) -> Self {
            let mut society =
                Society::generate(11, Era::Medieval, CultureKey::RiverCurrent, 60, Lang::Id);
            let adults: Vec<usize> = (0..society.people.len())
                .filter(|&i| society.people[i].age(society.date) >= 20)
                .collect();
            let (me, them) = (adults[0], adults[1]);
            society.player = Some(society.people[me].id.clone());
            let npc = society.people[them].id.clone();
            let p = &mut society.people[them];
            p.psyche.formed = false;
            p.affect = Default::default();
            p.grievances.clear();
            p.dispositions.clear();
            shape(p);
            Self { society, npc }
        }

        fn hear(&self, worn: Cue, line: &str, turn: usize) -> (Stance, Passage) {
            let mut society = self.society.clone();
            let mut c = Conversation::begin(&mut society, &self.npc, 0.0).unwrap();
            c.worn = (worn, 0.7);
            c.turn = turn;
            let prepared = c.prepare(&society, line);
            (prepared.preview.stance, prepared.passage)
        }
    }

    fn dear(p: &mut Person, player: &chronicles_ids::CharacterId, affection: f32) {
        let b = p.bond(player);
        b.affection = affection;
        b.familiarity = 0.8;
    }

    fn cues(p: &Passage) -> Vec<Cue> {
        p.feelings.iter().map(|f| f.cue).collect()
    }

    fn pair(fire: f32, soft: f32, affection: f32) -> Pair {
        let mut pair = Pair::new(|p| {
            p.traits.agreeableness = 1.0 - fire;
            p.traits.emotionality = soft;
            p.traits.extraversion = 0.6;
        });
        let player = pair.society.player.clone().unwrap();
        let i = pair.society.idx(&pair.npc).unwrap();
        dear(&mut pair.society.people[i], &player, affection);
        pair
    }

    #[test]
    fn words_that_hurt_a_friend_go_from_a_smile_to_shock_to_anger_to_tears() {
        let pair = pair(0.75, 0.85, 0.8);
        let mut whole = 0;
        for turn in 0..60 {
            let (_, p) = pair.hear(Cue::Smile, "Aku benci kamu, dasar bodoh!", turn);
            let way = cues(&p);
            // The smile is still there when the words arrive.
            assert_eq!(way[..2], [Cue::Smile, Cue::Surprised], "{way:?}");
            assert!(way.len() >= 3, "{way:?}");
            assert!(!way[2..].contains(&Cue::Laugh), "{way:?}");
            if way[2..] == [Cue::Angry, Cue::Cry] {
                whole += 1;
                // It is said in anger, and the voice breaks.
                assert_eq!(p.silent, 2);
            }
        }
        assert!(whole >= 15, "{whole} of 60");
    }

    #[test]
    fn who_they_are_decides_what_rises() {
        let count = |pair: &Pair, line: &str, cue: Cue| {
            (0..60)
                .filter(|&t| pair.hear(Cue::Smile, line, t).1.has(cue))
                .count()
        };
        let line = "Dasar bodoh, aku benci kamu!";
        let hot = pair(0.95, 0.2, 0.5);
        let soft = pair(0.1, 0.95, 0.8);
        let (fury, tears) = ([&hot, &soft], [&soft, &hot]);
        let [fury, tears] = [(fury, Cue::Angry), (tears, Cue::Cry)]
            .map(|(two, cue)| two.map(|p| count(p, line, cue)));
        assert!(fury[0] > 2 * fury[1], "{fury:?}");
        assert!(tears[0] > 25 && tears[0] > 2 * tears[1], "{tears:?}");
        // Whoever is afraid of the player swallows the anger.
        let mut afraid = pair(0.6, 0.6, 0.0);
        let player = afraid.society.player.clone().unwrap();
        let i = afraid.society.idx(&afraid.npc).unwrap();
        afraid.society.people[i].bond(&player).fear = 0.9;
        let first = |cue: Cue| {
            (0..60)
                .filter(|&t| cues(&afraid.hear(Cue::Smile, line, t).1).get(2) == Some(&cue))
                .count()
        };
        let (fear, anger) = (first(Cue::Afraid), first(Cue::Angry));
        assert!(fear > 25 && fear > 3 * anger, "{fear} {anger}");
    }

    #[test]
    fn plain_talk_passes_over_nobody_and_every_way_is_well_formed() {
        let pair = pair(0.4, 0.6, 0.4);
        for line in ["Selamat pagi.", "Kamu lagi apa?", "Hari ini panas ya."] {
            let (stance, p) = pair.hear(Cue::Smile, line, 1);
            assert!(p.is_empty(), "{line}: {stance:?} {:?}", cues(&p));
            assert_eq!(p.silence(), 0.0);
        }
        let lines = [
            "Dasar bodoh!",
            "Aku benci kamu.",
            "Kubunuh kau kalau bicara!",
            "Maafkan aku, sungguh.",
            "Kamu cantik sekali, aku suka matamu.",
            "Aku turut berduka. Yang tabah ya.",
            "Kenapa kamu diam saja?",
            "Tenunanmu indah sekali.",
        ];
        for worn in [Cue::Calm, Cue::Smile, Cue::Angry, Cue::Sad, Cue::Laugh] {
            for line in lines {
                for turn in 0..8 {
                    let (_, p) = pair.hear(worn, line, turn);
                    assert_eq!(p, pair.hear(worn, line, turn).1);
                    assert!(p.silent < p.feelings.len().max(1));
                    assert!(p.silence() <= MOST_SILENCE + 0.36, "{}", p.silence());
                    assert!(p.feelings.len() <= 5);
                    for f in &p.feelings {
                        assert!(f.strength > 0.0 && f.strength <= 1.0);
                        assert!((0.1..=5.0).contains(&f.seconds));
                        assert!(!f.cue.passing());
                    }
                    for two in p.feelings.windows(2) {
                        assert_ne!(two[0].cue, two[1].cue);
                    }
                }
            }
        }
    }

    #[test]
    fn words_from_the_heart_move_those_who_hold_the_speaker_dear() {
        let line = "Aku bersyukur bertemu denganmu. Terima kasih untuk semuanya.";
        let bound = |affection: f32, romance: Romance| {
            let mut pair = pair(0.2, 0.8, affection);
            let player = pair.society.player.clone().unwrap();
            let i = pair.society.idx(&pair.npc).unwrap();
            let b = pair.society.people[i].bond(&player);
            (b.romance, b.kin) = (romance, None);
            pair
        };
        let friend = bound(0.8, Romance::None);
        let wife = bound(0.8, Romance::Married);
        let count = |pair: &Pair, cue: Cue| {
            let ways = (0..60).map(|t| pair.hear(Cue::Calm, line, t));
            ways.filter(|(stance, p)| {
                assert_eq!(*stance, Stance::Moved);
                assert!(!p.has(Cue::Angry) && !p.is_empty(), "{:?}", cues(p));
                p.has(cue)
            })
            .count()
        };
        assert_eq!(count(&friend, Cue::Love), 0);
        assert!(count(&friend, Cue::Grateful) > 30);
        assert!(count(&wife, Cue::Love) > 20);
        // Some have to cry for joy.
        assert!((3..40).contains(&count(&friend, Cue::Cry)));
        // To a stranger it is a kindness and no more.
        let stranger = bound(0.0, Romance::None);
        assert_ne!(stranger.hear(Cue::Calm, line, 1).0, Stance::Moved);
    }

    #[test]
    fn a_strong_feeling_stays_a_while_and_ebbs() {
        let (stays, into, k) = ebb(Cue::Cry, 0.9).unwrap();
        assert!(stays > 10.0 && into == Cue::Sad && k < 0.9);
        assert!(ebb(Cue::Laugh, 0.9).unwrap().0 < 4.0);
        assert!(ebb(Cue::Calm, 0.5).is_none());
    }
}
