//! How a person takes what was said to them. Pure: reads the society and
//! returns a judgement; `Conversation::commit` applies it.
//!
//! Coefficients here belong to soul ruleset v1 (see `rules.rs`): proposed
//! at the owner's request and recorded in `docs/PROJECT_CONTEXT.md`.
use super::analyze::{Analysis, Claim};
use super::lexicon::Topic;
use super::news::{self, Take, Tidings, What};
use super::situation::{Reason, objection};
use super::touch;
use super::{Reading, Stance};
use crate::act::Act;
use crate::bond::{Bond, Romance};
use crate::culture::TabooWhen;
use crate::deed::Deed;
use crate::era::Era;
use crate::family::attraction;
use crate::memory::Hearsay;
use crate::person::{Activity, Person};
use crate::rand::clamp01;
use crate::society::Society;
use crate::soul::{Disposition, Emotion, Need};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    /// The two have taken a step together.
    Tie(crate::tie::Tie),
    /// A wrong done with words; witnesses remember it as a deed.
    Wronged(Deed),
    /// The speaker denies the wrong this person holds against them.
    Denied,
    Apology {
        sincerity: f32,
    },
    Comforted,
    Promise(String),
    Claim(Claim),
    Admit(Claim),
    Romance(Romance),
    Complied,
    Refused,
    Persuaded,
    /// They turn to this activity now.
    Doing(Activity),
    /// The listener remembers these words.
    Memorable,
    /// Psychological or reparative shift applied to an open grievance.
    GrievanceShift {
        intensity: f32,
        certainty: f32,
        excuse: f32,
    },
    /// Poisoning the listener's bond against a named third party.
    PoisonBond {
        target: chronicles_ids::CharacterId,
        amount: f32,
    },
    /// Emotional obligation / guilt leverage applied to the bond.
    Obligation(f32),
    /// An open grievance is resolved through forgiveness or repair.
    Forgiven,
}

/// The player asked or told them to do something.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub activity: Activity,
    /// A trade named, by job key.
    pub trade: Option<String>,
    /// It was an order rather than a request or suggestion.
    pub ordered: bool,
    /// They are doing it already.
    pub already: bool,
    pub agreed: bool,
    /// What holds them back, said or not.
    pub objection: Option<Reason>,
}

/// Why something said earlier comes to mind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recall {
    /// The player asks whether they remember.
    Asked,
    /// Kind words they have said before, and say again.
    Kept,
    /// Cruel words after kind ones.
    Broken,
    /// Kind words while the cruel ones are still fresh.
    Doubted,
}

/// Something the player said on another day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recalled {
    pub why: Recall,
    /// Empty when they were never told what the player asks about.
    pub words: String,
    /// How many days ago; nothing when it was in this very conversation.
    pub days: Option<i64>,
    pub times: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Judgement {
    pub acts: Vec<Act>,
    pub register: f32,
    pub expected: f32,
    pub face_threat: f32,
    pub sincerity: f32,
    pub repeated: bool,
    pub flattery: bool,
    pub affection: f32,
    pub respect: f32,
    pub trust: f32,
    pub fear: f32,
    pub resentment: f32,
    pub attraction: f32,
    pub patience_cost: f32,
    pub stance: Stance,
    pub ends: bool,
    pub notes: Vec<String>,
    pub effects: Vec<Effect>,
    /// What the player wants them to do, and their answer.
    #[serde(default)]
    pub proposal: Option<Proposal>,
    /// The player asks what they are doing or why; they should explain.
    #[serde(default)]
    pub explains: bool,
    /// One of the two reaches out to the other, and what comes of it.
    #[serde(default)]
    pub touch: Option<touch::Answer>,
    /// What the player said earlier that this brings back.
    #[serde(default)]
    pub recalled: Option<Recalled>,
    /// What others say the player said, which they ask about now.
    #[serde(default)]
    pub asks: Option<Hearsay>,
    /// Terrible news, or what follows on it.
    #[serde(default)]
    pub news: Option<Tidings>,
    /// Outcome when the player presses on past a farewell (`pamit`).
    #[serde(default)]
    pub pressing: Option<super::PressOutcome>,
    /// Emotional breakthrough / repair affection applied beyond the small-talk
    /// daily cap for genuine varied progress or successful manipulation.
    #[serde(default)]
    pub breakthrough: f32,
    /// Extra familiarity gained during deep or meaningful turns.
    #[serde(default)]
    pub familiarity: f32,
    /// Evaluation of a psychological manipulation tactic, if used.
    #[serde(default)]
    pub manipulation: Option<super::manipulate::Manipulation>,
    /// How the player spoke to somebody who is owed a form of address.
    #[serde(default)]
    pub court: Option<crate::courtesy::Courtesy>,
}

impl Judgement {
    /// How the line felt, `[-1, 1]`: what is remembered of it.
    pub fn felt(&self) -> f32 {
        (9.0 * self.affection + 0.3 * self.trust.clamp(-1.0, 1.0) + 3.0 * self.attraction
            - 4.0 * self.resentment
            - 2.0 * self.fear)
            .tanh()
    }
}

/// Conversation facts the judge needs besides the society.
pub struct Scene<'a> {
    pub audience: f32,
    pub patience: f32,
    pub recent: &'a [std::collections::BTreeSet<String>],
    pub ingratiating_recent: usize,
    pub turn: usize,
    /// For the choices made about this line.
    pub seed: u64,
    /// What was said in this conversation so far.
    pub lines: &'a [super::Line],
    /// The terrible news of the line before.
    pub news: Option<&'a Tidings>,
    /// True once the NPC wants to leave (`pamit`).
    pub reluctant: bool,
    /// Consecutive turns the player forced the NPC to stay past farewell.
    pub pressed_turns: u8,
    /// Recent manipulation tactics attempted in this conversation.
    pub recent_tactics: &'a [super::manipulate::Tactic],
    /// Conversational momentum built by varied constructive or persuasive turns.
    pub momentum: f32,
    /// Total breakthrough affection already granted in this conversation.
    pub conv_breakthrough: f32,
    pub manners: crate::courtesy::Manners,
}

/// Whether a line lets somebody go who has just said goodbye.
fn lets_go(a: &Analysis) -> bool {
    const YES: &[&str] = &[
        "ya", "iya", "ok", "oke", "okay", "baik", "baiklah", "silakan", "silahkan", "mari",
        "pergilah", "sampai", "jumpa", "dadah", "yes", "sure", "alright", "fine", "bye", "go",
    ];
    !a.question
        && !a.negated
        && a.tokens.len() <= 5
        && a.tokens.iter().any(|t| YES.contains(&t.as_str()))
}

/// Acts that butter someone up.
pub fn flatters(act: Act) -> bool {
    matches!(act, Act::Compliment | Act::Flirt)
}

pub fn status(society: &Society, p: &Person) -> f32 {
    let office = society
        .realm
        .office_of(&p.id)
        .map_or(0.0, crate::politics::OfficeKind::power);
    p.rank.status().max(office)
}

/// Topics this person warms to when asked about them.
pub fn cares_about(society: &Society, p: &Person) -> Vec<Topic> {
    let c = p.customs();
    let mut t = Vec::new();
    if c.collectivism > 0.6 || !p.children.is_empty() || p.spouse.is_some() {
        t.push(Topic::Family);
    }
    if p.values.tradition > 0.55 || p.has(Disposition::Traditional) {
        t.push(Topic::Ancestors);
    }
    if p.has(Disposition::Diligent) || p.values.achievement > 0.6 {
        t.push(Topic::Work);
    }
    if p.has(Disposition::Pious) {
        t.push(Topic::Faith);
    }
    if p.has(Disposition::Ambitious) || society.realm.office_of(&p.id).is_some() {
        t.push(Topic::Politics);
    }
    if p.has(Disposition::Greedy)
        || society
            .households
            .get(p.household as usize)
            .is_some_and(|h| h.wallet < 20)
    {
        t.push(Topic::Money);
    }
    if p.has(Disposition::Romantic) {
        t.push(Topic::Love);
    }
    if p.traits.emotionality > 0.6 || p.affect.valence() < -0.3 {
        t.push(Topic::Feelings);
    }
    t
}

fn era_formality(era: Era) -> f32 {
    match era {
        Era::Paleolithic => -0.15,
        Era::Neolithic => -0.08,
        Era::Classical | Era::Medieval | Era::Renaissance => 0.06,
        Era::Industrial => 0.0,
        Era::Modern => -0.1,
        _ => 0.03,
    }
}

/// Register this listener expects from this speaker, on a 0 (crude) to 1 (courtly) scale.
pub fn expected_register(
    society: &Society,
    npc: &Person,
    player: &Person,
    bond: &Bond,
    audience: f32,
) -> f32 {
    let c = npc.customs();
    let gap = status(society, npc) - status(society, player);
    let intimacy = bond.familiarity * bond.affection.max(0.0);
    let age_gap = npc.age(society.date) as f32 - player.age(society.date) as f32;
    let elder = if age_gap >= 20.0 { 0.08 } else { 0.0 };
    // Among friends rank is not forgotten, but it is not waited for.
    let friends = clamp01(1.6 * intimacy);
    clamp01(
        c.base_register * 0.7
            + 0.45 * gap.max(0.0) * (1.0 - 0.7 * friends)
            + 0.15 * gap.min(0.0)
            + 0.2 * (0.5 - intimacy)
            + 0.1 * (audience - 0.5)
            + era_formality(society.era)
            + elder,
    )
}

pub fn judge(
    society: &Society,
    npc: &Person,
    player: &Person,
    a: &Analysis,
    reading: Option<&Reading>,
    scene: &Scene,
) -> Judgement {
    let rules = &society.rules;
    let day = society.day;
    let c = npc.customs();
    let mut bond = npc.bonds.get(&player.id).cloned().unwrap_or_default();
    let mut notes = Vec::new();
    let mut effects = Vec::new();

    // Merge the deterministic reading with the voice's, if any.
    let mut acts: Vec<Act> = a
        .acts
        .iter()
        .filter(|(_, conf)| *conf >= 0.35)
        .map(|(act, _)| *act)
        .collect();
    let mut register = a.register;
    let mut hostility = a.rudeness;
    let mut argument = 0.4;
    let mut voice_sincerity = None;
    if let Some(r) = reading {
        for act in &r.acts {
            if !acts.contains(act) {
                acts.push(*act);
            }
        }
        if r.sarcasm {
            acts.retain(|x| *x != Act::Compliment && *x != Act::Thank);
            if !acts.contains(&Act::Mock) {
                acts.push(Act::Mock);
            }
            notes.push("the listener hears sarcasm".into());
        }
        register = a.register * 0.4 + r.register * 0.6;
        hostility = hostility.max(r.hostility);
        argument = r.argument;
        voice_sincerity = Some(r.sincerity);
    }
    // Whoever wants to hold somebody asks for nothing else with it.
    let mut touch = a
        .touch
        .map(|wish| touch::answer(society, npc, player, wish, scene.audience));
    // A step is answered as such, not once more as a declaration.
    if a.touch.is_some_and(|w| w.touch.leads_to().is_some()) {
        acts.retain(|x| *x != Act::Confess);
    }
    if touch.is_some() {
        acts.retain(|x| {
            !matches!(
                x,
                Act::Flirt
                    | Act::Request
                    | Act::Command
                    | Act::Entreat
                    | Act::Invite
                    | Act::Ask
                    | Act::Persuade
                    | Act::Tell
                    | Act::SmallTalk
            )
        });
        if acts.is_empty() {
            acts.push(Act::Offer);
        }
    }
    if acts.is_empty() {
        acts.push(Act::SmallTalk);
    }

    // Register against expectation.
    let expected = expected_register(society, npc, player, &bond, scene.audience);
    let actual = (register + 1.0) / 2.0;
    let delta = actual - expected;
    let gap = status(society, npc) - status(society, player);
    let proud = if npc.has(Disposition::Proud) {
        1.3
    } else if npc.has(Disposition::Humble) {
        0.6
    } else {
        1.0
    };
    let mut face_threat = (-(delta + 0.1)).max(0.0)
        * (0.5 + 0.5 * gap.max(0.0))
        * (0.6 + 0.4 * scene.audience)
        * c.deference
        * (0.8 + c.honor * 0.4)
        * proud;
    // A friendly word in plain language is a slip at most, and no insult.
    // Between equals it is hardly even that.
    let friendly = register > -0.25
        && hostility < 0.2
        && a.wound == 0.0
        && acts.iter().all(|x| {
            matches!(
                x,
                Act::Greet
                    | Act::Farewell
                    | Act::SmallTalk
                    | Act::Compliment
                    | Act::Thank
                    | Act::Joke
                    | Act::Confide
                    | Act::Ask
                    | Act::Tell
                    | Act::Warn
                    | Act::Offer
                    | Act::Invite
                    | Act::Promise
                    | Act::Apologize
                    | Act::Forgive
                    | Act::Comfort
                    | Act::Accept
            )
        });
    if friendly {
        face_threat *= if gap < 0.3 { 0.4 } else { 0.6 };
        // From somebody dear it is none at all, and nobody weighs the form
        // of words that are kind.
        face_threat *= 1.0 - clamp01(1.5 * touch::nearness(&bond));
        let kind = |x: &Act| {
            matches!(
                x,
                Act::Compliment | Act::Thank | Act::Apologize | Act::Comfort | Act::Forgive
            )
        };
        if a.tender > 0.0 || acts.iter().any(kind) {
            face_threat *= 0.3;
        }
    }
    // What is owed to those who rule. Whoever bows or uses the right form has
    // been formal enough, whatever else they say.
    let court = society.weigh_manners(
        npc,
        player,
        &a.text,
        a.bows,
        &acts,
        scene.manners,
        scene.turn,
    );
    let courteous = court
        .as_ref()
        .is_some_and(|c| c.slip.is_none() && (c.titled || c.bows));
    if courteous {
        face_threat = 0.0;
    }
    let elder = npc.age(society.date) as i32 - player.age(society.date) as i32 >= 20;
    for taboo in c.taboos {
        let hit = match taboo.when {
            TabooWhen::RudeToElder => elder && delta < -0.2 && !courteous,
            TabooWhen::JokingWithMourner => {
                npc.affect.get(Emotion::Grief) > 0.3
                    && (acts.contains(&Act::Joke) || acts.contains(&Act::Tease))
            }
            TabooWhen::ShamingInPublic => {
                scene.audience > 0.5 && (acts.contains(&Act::Insult) || acts.contains(&Act::Mock))
            }
            TabooWhen::CommandingInPublic => scene.audience > 0.5 && acts.contains(&Act::Command),
            TabooWhen::MockPraise => {
                acts.contains(&Act::Mock) && reading.is_some_and(|r| r.sarcasm)
            }
        };
        if hit {
            face_threat += taboo.severity * 0.25;
            notes.push(format!("taboo broken: {}", taboo.note.en));
        }
    }
    // "Get inside, now!" shouted in a storm is concern, not rudeness.
    let alarm = matches!(a.target(), Some(Activity::Shelter | Activity::Flee))
        && super::situation::danger(society).is_some()
        && !acts
            .iter()
            .any(|x| matches!(x, Act::Insult | Act::Mock | Act::Threaten));
    if alarm {
        face_threat = 0.0;
        notes.push("an urgent warning in dangerous weather, taken as concern".into());
    }
    if face_threat > 0.03 && court.as_ref().is_none_or(|c| c.slip.is_none()) {
        notes.push(format!(
            "speech too familiar for this listener (expected {:.2}, heard {:.2})",
            expected, actual
        ));
    }
    if delta > 0.35 && gap < -0.2 {
        notes.push("a superior speaking humbly".into());
    }

    // Repetition and flattery.
    let shingles = crate::lang::shingles(&a.tokens);
    // An honest "I don't know" may be said as often as one is asked.
    let repeated = a.tokens.len() > 1
        && !a.shrugs
        && scene
            .recent
            .iter()
            .any(|r| crate::lang::similarity(r, &shingles) >= 0.75);
    if repeated {
        notes.push("said that already".into());
    }
    // Flattery is praise or flirting with nothing else to it, again and again.
    let flattering = acts.iter().any(|x| flatters(*x));
    let substantive = acts.iter().any(|x| {
        matches!(
            x,
            Act::Ask
                | Act::Tell
                | Act::Request
                | Act::Offer
                | Act::Confide
                | Act::Bargain
                | Act::Gossip
                | Act::Persuade
        )
    });
    let flattery = flattering && !substantive && scene.ingratiating_recent >= 2;
    if flattery {
        notes.push("too much sweet talk".into());
    }

    // How sincere it sounds.
    let ledger = npc.memory.player.balance();
    let recent_harm = npc
        .memory
        .episodes
        .iter()
        .any(|e| e.actor == player.id && e.deed.is_harm() && day - e.day < 30);
    let specific = a.uses_name
        || a.topics
            .iter()
            .any(|t| cares_about(society, npc).contains(t));
    let mut sincerity = bond.sincerity * (0.5 + 0.5 * bond.trust())
        + if specific { 0.15 } else { 0.0 }
        - if flattery { 0.25 } else { 0.0 }
        - if recent_harm { 0.3 } else { 0.0 }
        + (ledger.clamp(-1.0, 1.0) * 0.1)
        // Everything they ever said speaks for them, or against them. A
        // wrong still fresh has been counted already.
        + match npc.memory.tone(&player.id, day, &rules.words) {
            t if t < 0.0 && recent_harm => 0.0,
            t => t * rules.words.tone_trust,
        };
    if let Some(v) = voice_sincerity {
        sincerity = sincerity * 0.4 + v * 0.6;
    }
    let sincerity = clamp01(sincerity);

    let mood = 0.75 + npc.affect.valence() * 0.25;
    let mut aff = -face_threat * 0.5;
    let mut breakthrough = 0.0f32;
    let mut familiarity_gain = 0.0f32;
    let mut respect = -face_threat * 0.6;
    let mut trust = 0.0;
    let mut fear = 0.0;
    let mut resentment = face_threat * 0.2;
    let mut attract = 0.0;
    let mut manipulation: Option<super::manipulate::Manipulation> = None;
    let mut manip_cancels_reluctant = false;
    let mut manip_aff_used = false;
    let mut patience_cost = 1.0;
    if a.tokens.len() > 60 {
        patience_cost += 0.5;
    }
    let cares = cares_about(society, npc);
    let engaging = a.topics.iter().any(|t| cares.contains(t));
    let humour = (npc.traits.extraversion + npc.traits.openness) / 2.0;
    let distressed = npc.affect.get(Emotion::Grief) > 0.25
        || npc.affect.get(Emotion::Sadness) > 0.3
        || npc.affect.get(Emotion::Fear) > 0.4
        || npc.affect.stress > 0.5;
    let authority = status(society, player) - status(society, npc) > 0.25
        || society
            .realm
            .office_of(&player.id)
            .is_some_and(|o| o.power() >= 0.6);
    let credibility = clamp01(
        status(society, player)
            + npc.memory.player.count(Deed::Assault) as f32 * 0.2
            + npc.memory.player.count(Deed::Murder) as f32 * 0.5,
    );
    let regard = bond.regard();
    let open_grievance = npc
        .grievances
        .iter()
        .find(|g| g.against == player.id && g.open())
        .cloned();

    let mut stance = None::<Stance>;
    // Kind words lose their effect when repeated, then start to grate.
    let irritation = std::cell::Cell::new(0.0f32);
    let gain = |base: f32, act: Act, bond: &mut Bond| -> f32 {
        if repeated {
            return 0.0;
        }
        let m = bond.habituate(act, day, rules);
        if m < 0.0 {
            irritation.set(irritation.get() + 1.0);
            return m * 0.02;
        }
        base * m * mood
    };

    for &act in &acts {
        match act {
            Act::Greet => {
                aff += if scene.turn == 0 {
                    gain(0.01, act, &mut bond)
                } else {
                    0.0
                }
            }
            Act::SmallTalk => {
                aff += gain(0.008, act, &mut bond);
                if npc.doing.open_to_talk() < 0.5 {
                    patience_cost += 0.5;
                }
            }
            Act::Compliment => {
                let g = gain(0.03, act, &mut bond)
                    * sincerity
                    * (1.0 + (1.0 - npc.needs.get(Need::Esteem)) * 0.5);
                aff += g;
                if sincerity > 0.55 && g > 0.0 {
                    stance.get_or_insert(Stance::Pleased);
                    patience_cost -= 0.4;
                }
            }
            Act::Thank => {
                let earned = bond.obligation < -0.05
                    || npc.memory.episodes.iter().any(|e| {
                        e.actor == npc.id
                            && e.target.as_ref() == Some(&player.id)
                            && e.deed.spec().benefit > 0.0
                    });
                aff += gain(if earned { 0.03 } else { 0.012 }, act, &mut bond) * sincerity;
            }
            Act::Joke => {
                if npc.affect.get(Emotion::Grief) > 0.3 {
                    aff -= 0.06;
                    stance = Some(Stance::Offended);
                } else {
                    let g = gain(0.025, act, &mut bond) * (humour - 0.3);
                    aff += g;
                    if g > 0.0 {
                        patience_cost -= 0.4;
                    }
                }
            }
            Act::Tease => {
                if bond.familiarity > 0.5 && regard > 0.2 {
                    aff += gain(0.015, act, &mut bond);
                } else {
                    aff -= 0.02;
                    respect -= 0.01;
                }
            }
            Act::Confide => {
                if !repeated && (bond.trust() > 0.25 || open_grievance.is_some()) {
                    aff += gain(0.025, act, &mut bond);
                    trust += 0.45;
                    if !flattery {
                        familiarity_gain += 0.04;
                        breakthrough += 0.045 * sincerity.max(0.5);
                        if open_grievance.is_some() {
                            resentment -= 0.09;
                            effects.push(Effect::GrievanceShift {
                                intensity: -0.15,
                                certainty: 0.0,
                                excuse: 0.10,
                            });
                            stance.get_or_insert(Stance::Softening);
                        }
                    }
                    stance.get_or_insert(Stance::Engaged);
                } else {
                    stance.get_or_insert(Stance::Cold);
                }
            }
            Act::Ask => {
                if engaging {
                    aff += gain(0.02, act, &mut bond);
                    patience_cost -= 0.5;
                    stance.get_or_insert(Stance::Engaged);
                }
            }
            Act::Comfort => {
                if distressed || open_grievance.is_some() || bond.resentment > 0.15 {
                    aff += gain(0.05, act, &mut bond) * sincerity.max(0.4);
                    trust += 0.6;
                    if !repeated && !flattery {
                        breakthrough += 0.06 * sincerity.max(0.5);
                        resentment -= 0.09;
                        familiarity_gain += 0.03;
                        if open_grievance.is_some() {
                            effects.push(Effect::GrievanceShift {
                                intensity: -0.14,
                                certainty: 0.0,
                                excuse: 0.08,
                            });
                        }
                    }
                    effects.push(Effect::Comforted);
                    stance = Some(Stance::Moved);
                    patience_cost -= 0.6;
                } else {
                    aff += gain(0.004, act, &mut bond);
                }
            }
            Act::Invite | Act::Offer => aff += gain(0.015, act, &mut bond),
            Act::Boast => {
                aff -= 0.01;
                patience_cost += 0.3;
            }
            Act::Complain => {
                if regard > 0.3 {
                    aff += gain(0.005, act, &mut bond);
                } else {
                    patience_cost += 0.4;
                }
            }
            Act::Warn => trust += 0.2,
            Act::Promise => {
                effects.push(Effect::Promise(a.text.clone()));
                effects.push(Effect::Memorable);
            }
            Act::Insult => {
                let sev = 0.5 + hostility.max(a.rudeness);
                let public = 1.0 + scene.audience * 0.5;
                aff -= 0.08 * sev * public;
                respect -= 0.05 * sev;
                resentment += 0.08 * sev * public;
                effects.push(Effect::Wronged(Deed::Insult));
                effects.push(Effect::Memorable);
                stance = Some(if npc.has(Disposition::HotTempered) {
                    Stance::Angry
                } else {
                    Stance::Offended
                });
                patience_cost += 1.5;
            }
            Act::Mock => {
                aff -= 0.04;
                resentment += 0.04;
                stance.get_or_insert(Stance::Offended);
                patience_cost += 1.0;
            }
            Act::Threaten => {
                fear += 0.15 * (0.4 + credibility);
                aff -= 0.1;
                resentment += 0.12;
                trust -= 1.0;
                effects.push(Effect::Wronged(Deed::Threat));
                effects.push(Effect::Memorable);
                let afraid = npc.traits.emotionality * 0.5 + credibility * 0.5 > 0.55;
                stance = Some(if afraid {
                    Stance::Afraid
                } else {
                    Stance::Angry
                });
                patience_cost += 2.0;
            }
            Act::Challenge => {
                resentment += 0.06;
                effects.push(Effect::Wronged(Deed::Threat));
                stance.get_or_insert(if c.honor > 0.6 && npc.traits.emotionality < 0.5 {
                    Stance::Angry
                } else {
                    Stance::Afraid
                });
            }
            Act::Command => {
                if authority {
                    fear += 0.02;
                    effects.push(Effect::Complied);
                    stance.get_or_insert(Stance::Obeying);
                    if scene.audience > 0.5
                        && c.taboos
                            .iter()
                            .any(|t| t.when == TabooWhen::CommandingInPublic)
                    {
                        resentment += 0.02;
                    }
                } else {
                    respect -= 0.04;
                    aff -= 0.03;
                    effects.push(Effect::Refused);
                    stance = Some(Stance::Defiant);
                }
            }
            Act::Request | Act::Entreat => {
                let pity = if act == Act::Entreat {
                    npc.values.benevolence * 0.2
                } else {
                    0.0
                };
                // Courtesy and custom make people more willing; a crude demand makes them less.
                let courtesy = delta.clamp(-0.4, 0.4) * 0.5 + c.hospitality * 0.15;
                let willing = regard
                    + bond.obligation * 0.5
                    + npc.values.benevolence * 0.3
                    + if authority {
                        bond.fear * 0.3 + 0.15
                    } else {
                        0.0
                    }
                    + pity
                    + courtesy
                    - 0.25;
                if willing > 0.0 {
                    effects.push(Effect::Complied);
                    stance.get_or_insert(Stance::Agreeable);
                } else {
                    effects.push(Effect::Refused);
                    stance.get_or_insert(Stance::Refusing);
                }
            }
            Act::Persuade => {
                let moved = npc.traits.openness * 0.3 + bond.trust() * 0.35 + argument * 0.45
                    - npc.values.tradition * 0.15;
                if moved > 0.45 {
                    effects.push(Effect::Persuaded);
                    if !repeated {
                        resentment -= 0.04;
                        trust += 0.25;
                        breakthrough += 0.03;
                    }
                    stance.get_or_insert(Stance::Agreeable);
                } else {
                    stance.get_or_insert(Stance::Doubtful);
                }
            }
            Act::Bargain => {
                if npc
                    .job
                    .as_deref()
                    .and_then(crate::work::job)
                    .is_some_and(|j| j.trade == crate::work::Trade::Commerce)
                {
                    aff += gain(0.01, act, &mut bond);
                } else {
                    patience_cost += 0.3;
                }
            }
            Act::Apologize => {
                let substantive_repair = acts
                    .iter()
                    .any(|x| matches!(x, Act::Promise | Act::Offer | Act::Confide | Act::Comfort))
                    || a.tender > 0.25;
                let sincere_repair = substantive_repair && sincerity > 0.30;
                let fresh_grave_harm = npc.memory.episodes.iter().any(|e| {
                    e.actor == player.id
                        && day - e.day <= 3
                        && e.deed.spec().harm >= 0.6
                        && e.source.firsthand()
                });
                if let Some(g) = &open_grievance {
                    effects.push(Effect::Apology { sincerity });
                    let mut worth = sincerity.max(0.35)
                        * 0.72f32.powi(g.apologies.min(5) as i32)
                        * if fresh_grave_harm { 0.55 } else { 1.0 };
                    if sincere_repair && !repeated {
                        worth += 0.22;
                        effects.push(Effect::GrievanceShift {
                            intensity: -0.22,
                            certainty: 0.0,
                            excuse: 0.12,
                        });
                    }
                    if !repeated {
                        resentment -= (0.14 + bond.resentment * 0.30) * worth;
                        breakthrough += 0.06 * worth;
                        trust += 0.40 * worth;
                    }
                    let forgiveness = crate::culture::faith(npc.faith).tenets.forgiveness * 0.5
                        + npc.traits.agreeableness * 0.5;
                    let est_relief = (sincerity * 0.7f32.powi(g.apologies as i32) * 0.35)
                        * (0.6 + forgiveness * 0.8)
                        + if sincere_repair && !repeated {
                            0.14
                        } else {
                            0.0
                        };
                    let will_resolve = g.intensity - est_relief <= 0.12;
                    if will_resolve && !fresh_grave_harm {
                        effects.push(Effect::Forgiven);
                        stance = Some(Stance::Moved);
                        notes.push(
                            "their hurt finally gives way — they decide to forgive the player"
                                .into(),
                        );
                    } else if (worth > 0.26 && sincerity > 0.30)
                        || sincere_repair
                        || (sincerity > 0.45 && g.apologies < 3)
                    {
                        stance = Some(Stance::Softening);
                        notes.push(
                            "the apology noticeably softens their hurt; they are closer to forgiving than before"
                                .into(),
                        );
                    } else {
                        stance = Some(Stance::Unconvinced);
                    }
                    effects.push(Effect::Memorable);
                } else if bond.resentment > 0.03 {
                    // No grudge to weigh, but some hurt to soothe; sorry wears thin when repeated.
                    let worth = sincerity * 0.7f32.powi(bond.repeats(Act::Apologize) as i32);
                    bond.habituate(act, day, rules);
                    resentment -= bond.resentment * worth * 0.5;
                    aff += 0.02 * worth;
                    if !repeated && substantive_repair {
                        breakthrough += 0.03 * worth;
                        resentment -= 0.04 * worth;
                    }
                    stance = Some(if worth > 0.3 {
                        Stance::Softening
                    } else {
                        Stance::Unconvinced
                    });
                } else {
                    aff += gain(0.004, act, &mut bond);
                }
            }
            Act::Forgive => aff += gain(0.01, act, &mut bond),
            Act::Flirt | Act::Confess => {
                let today = society.date;
                let adult = rules.adult_age;
                if npc.age(today) < adult || player.age(today) < adult {
                    aff -= 0.06;
                    resentment += 0.03;
                    notes.push("romance with a minor is not possible".into());
                    stance = Some(Stance::Uncomfortable);
                    continue;
                }
                let pull = if rules.pairs(npc.sex, player.sex) {
                    attraction(society.seed, npc, player, today).max(bond.attraction)
                } else {
                    0.0
                };
                let taken = npc.spouse.as_ref().is_some_and(|s| s != &player.id);
                let kin = npc
                    .kin_of(&player.id)
                    .is_some_and(|k| !matches!(k, crate::bond::Kin::Spouse));
                let spurned_recovered =
                    bond.romance == Romance::Spurned && bond.affection >= 0.35 && bond.resentment < 0.25;
                let welcome = !taken
                    && !kin
                    && pull >= 0.35
                    && bond.familiarity > 0.15
                    && regard > 0.0
                    && (bond.romance != Romance::Spurned || spurned_recovered);
                if welcome {
                    let g = gain(0.03, act, &mut bond) * sincerity.max(0.4);
                    aff += g;
                    attract += if !repeated && !flattery { 0.08 } else { 0.03 };
                    if !repeated && !flattery {
                        breakthrough += 0.055 * sincerity.max(0.5);
                        familiarity_gain += 0.035;
                    }
                    let proj_aff = bond.affection + aff + breakthrough;
                    let proj_attr = bond.attraction + attract;
                    if act == Act::Confess {
                        let ready = proj_aff >= rules.proposal_affection * 0.62
                            && pull >= rules.courtship_attraction;
                        let betrothal = a.marriage
                            && bond.romance == Romance::Courting
                            && proj_aff >= rules.proposal_affection
                            && npc.spouse.is_none();
                        let next = if betrothal {
                            Romance::Betrothed
                        } else if ready {
                            Romance::Courting
                        } else {
                            Romance::Interested
                        };
                        if next != bond.romance {
                            notes.push(format!("romance progresses to {next:?}"));
                        }
                        effects.push(Effect::Romance(next));
                        stance = Some(if betrothal {
                            Stance::Moved
                        } else if ready {
                            Stance::Flustered
                        } else {
                            Stance::Uncomfortable
                        });
                    } else {
                        if bond.romance == Romance::None || spurned_recovered {
                            effects.push(Effect::Romance(Romance::Interested));
                            notes.push("romance progresses to Interested".into());
                        } else if bond.romance == Romance::Interested
                            && proj_attr >= 0.45
                            && proj_aff >= 0.38
                        {
                            effects.push(Effect::Romance(Romance::Courting));
                            notes.push("romance progresses to Courting".into());
                        }
                        stance = Some(Stance::Flustered);
                    }
                } else {
                    let pushes = bond.repeats(Act::Flirt) + bond.repeats(Act::Confess);
                    bond.habituate(act, day, rules);
                    if pushes >= 2 || bond.romance == Romance::Spurned {
                        aff -= 0.05;
                        resentment += 0.05;
                        effects.push(Effect::Wronged(Deed::Insult));
                        notes.push("keeps pressing after being turned down".into());
                    } else {
                        aff -= 0.015;
                    }
                    if act == Act::Confess {
                        effects.push(Effect::Romance(Romance::Spurned));
                    }
                    if taken {
                        notes.push("is married to someone else".into());
                    }
                    stance = Some(Stance::Uncomfortable);
                }
                effects.push(Effect::Memorable);
            }
            Act::Gossip | Act::Claim | Act::Tell => {
                for claim in &a.claims {
                    if !claim.by_speaker {
                        effects.push(Effect::Claim(claim.clone()));
                        stance.get_or_insert(if bond.trust() > 0.5 {
                            Stance::Intrigued
                        } else {
                            Stance::Doubtful
                        });
                    }
                }
            }
            Act::Admit => {
                for claim in &a.claims {
                    if claim.by_speaker {
                        effects.push(Effect::Admit(claim.clone()));
                        effects.push(Effect::Memorable);
                        respect += 0.02;
                    }
                }
            }
            Act::Deceive => trust -= 0.5,
            Act::Accept | Act::Refuse | Act::Deflect | Act::Farewell => {}
        }
    }

    // Words that wound, or warm, go as deep as the speaker is dear.
    let near = clamp01(
        bond.affection.max(0.0)
            + if bond.kin.is_some() { 0.3 } else { 0.0 }
            + if bond.romance.is_none() { 0.0 } else { 0.3 },
    );
    // Words of another day, or from before this conversation.
    let just_now = |s: &crate::memory::Said| {
        s.day == day
            && scene.lines.iter().any(|l| {
                l.speaker == super::Speaker::Player && crate::memory::same_words(&l.text, &s.words)
            })
    };
    let told = |s: &&crate::memory::Said| !s.words.is_empty();
    let said = npc.memory.said_by(&player.id);
    let recall = |why: Recall, s: &crate::memory::Said| Recalled {
        why,
        words: s.quote(),
        days: (!just_now(s)).then_some(day - s.day),
        times: s.times,
    };
    let mut recalled = None;
    let kind_now = a.tender > 0.0
        || acts
            .iter()
            .any(|x| matches!(x, Act::Compliment | Act::Flirt | Act::Confess));
    // What was said in anger is not gone because of one kind word.
    let fresh = said
        .iter()
        .filter(told)
        .filter(|s| s.felt < -0.30 && s.live > 0.10)
        .max_by(|x, y| x.live.total_cmp(&y.live));
    let doubt = match fresh {
        Some(s) if kind_now => {
            if s.live > 0.30 {
                recalled = Some(recall(Recall::Doubted, s));
            }
            rules.words.doubted * s.live
        }
        _ => 0.0,
    };
    if a.tender > 0.0 && !alarm && !flattery && open_grievance.is_none() {
        let deep = a.tender * (0.2 + 0.8 * near) * sincerity.max(0.5) * (1.0 - doubt);
        let g = gain(0.05 * deep, Act::Comfort, &mut bond);
        aff += g;
        if g > 0.0 {
            trust += 0.4 * deep;
            if !repeated {
                breakthrough += 0.045 * deep;
                familiarity_gain += 0.025;
            }
            effects.push(Effect::Memorable);
            patience_cost -= 0.5;
            if stance.is_none_or(|s| matches!(s, Stance::Pleased | Stance::Engaged)) {
                stance = Some(if recalled.is_some() {
                    Stance::Softening
                } else if deep > 0.3 {
                    notes.push("it goes to the heart, coming from the player".into());
                    Stance::Moved
                } else {
                    Stance::Pleased
                });
            }
        }
    } else if a.tender > 0.0
        && !alarm
        && !flattery
        && !repeated
        && let Some(g) = &open_grievance
    {
        let fresh_grave_harm = npc.memory.episodes.iter().any(|e| {
            e.actor == player.id
                && day - e.day <= 3
                && e.deed.spec().harm >= 0.6
                && e.source.firsthand()
        });
        if g.intensity < 0.70 && !fresh_grave_harm {
            let ease = a.tender * 0.65;
            resentment -= 0.06 * ease;
            breakthrough += 0.04 * ease;
            effects.push(Effect::GrievanceShift {
                intensity: -0.09 * ease,
                certainty: 0.0,
                excuse: 0.05 * ease,
            });
            stance.get_or_insert(Stance::Softening);
            notes.push("tender words ease some of the hurt".into());
        }
    }
    if a.wound > 0.0 && !alarm {
        // It cuts deepest where kind words stood before.
        let kind = said
            .iter()
            .filter(told)
            .filter(|s| s.felt > 0.16)
            .max_by(|x, y| x.felt.total_cmp(&y.felt));
        if let Some(s) = kind.filter(|_| near > 0.15) {
            recalled = Some(recall(Recall::Broken, s));
        }
        let broken = 1.0 + rules.words.broken * kind.map_or(0.0, |s| s.felt);
        let deep = a.wound * (0.35 + 0.65 * near) * (1.0 + 0.3 * scene.audience) * broken;
        aff -= 0.08 * deep;
        resentment += 0.05 * deep;
        trust -= 0.3 * deep;
        effects.push(Effect::Memorable);
        patience_cost += 0.8 * a.wound;
        if near > 0.25 {
            notes.push("it hurts, coming from the player".into());
        }
        let struck = acts
            .iter()
            .any(|x| matches!(x, Act::Insult | Act::Mock | Act::Threaten | Act::Challenge));
        if !struck {
            stance = Some(if near > 0.2 || npc.traits.emotionality > 0.55 {
                Stance::Hurt
            } else {
                Stance::Offended
            });
        }
    }

    if a.remembers {
        // What they were asked about, or, when no more was said than "do
        // you remember what I said", what went deepest.
        let about: Vec<String> = a
            .tokens
            .iter()
            .filter(|t| !crate::lang::is_function_word(t))
            .filter(|t| {
                let asks = super::analyze::ASKS_MEMORY;
                !asks.contains(&t.as_str()) && !asks.contains(&crate::lang::stem_id(t))
            })
            .cloned()
            .collect();
        let found = if about.is_empty() {
            npc.memory.deepest(&player.id, day, 6)
        } else {
            npc.memory.recall(&player.id, &about, day, 6)
        };
        // Nobody is told of their own questions.
        let best = found.into_iter().find(|s| !s.words.ends_with('?'));
        recalled = Some(match best {
            Some(s) => {
                aff += gain(0.012, Act::Ask, &mut bond);
                recall(Recall::Asked, s)
            }
            None => Recalled {
                why: Recall::Asked,
                words: String::new(),
                days: None,
                times: 0,
            },
        });
        stance.get_or_insert(if regard > 0.3 {
            Stance::Warm
        } else {
            Stance::Engaged
        });
    } else if recalled.is_none() && kind_now && aff > 0.0 {
        // The same kind words, on another day.
        let again = said
            .iter()
            .filter(|s| told(s) && !just_now(s) && s.felt > 0.05)
            .find(|s| {
                let old = crate::lang::shingles(&crate::lang::tokenize(&s.words));
                crate::lang::similarity(&old, &shingles) > 0.6
            });
        recalled = again.map(|s| recall(Recall::Kept, s));
    }

    if let Some(t) = &touch {
        let [da, dt, dr, df] = touch::weigh(npc, player, t);
        aff += if da > 0.0 { da * mood } else { da };
        trust += dt;
        resentment += dr;
        fear += df;
        stance = Some(touch::stance(npc, t));
        if t.accepted() {
            patience_cost -= 0.6;
            if t.comfort > 0.25 {
                effects.push(Effect::Comforted);
            }
            effects.push(Effect::Memorable);
            if let Some(tie) = t.wish.touch.leads_to()
                && crate::tie::Tie::of(Some(&bond)) < tie
            {
                effects.push(Effect::Tie(tie));
                notes.push(format!("from today the two are: {}", tie.name().en));
            }
            // Whoever kisses back has made up their mind.
            if t.wish.touch == touch::Touch::KissLips && bond.romance == Romance::Interested {
                effects.push(Effect::Romance(Romance::Courting));
            }
        } else if t.forced() {
            notes.push("was told no, and does not let them be".into());
            effects.push(Effect::Wronged(if t.pressed > 1 {
                Deed::Humiliation
            } else {
                Deed::Insult
            }));
            effects.push(Effect::Memorable);
        } else if da < -0.02 {
            effects.push(Effect::Memorable);
        }
    }

    // Asked or told to do something: weigh it against what they are doing.
    let directive = acts.iter().any(|x| {
        matches!(
            x,
            Act::Command | Act::Request | Act::Entreat | Act::Invite | Act::Persuade
        )
    });
    let mut proposal = None;
    if let Some(activity) = a.target().filter(|_| directive) {
        let ordered = acts.contains(&Act::Command);
        let trade = a.trade.clone();
        let own = trade
            .as_deref()
            .is_none_or(|t| npc.job.as_deref() == Some(t));
        let already = own && npc.doing == activity;
        let held = if already {
            None
        } else {
            objection(society, npc, activity, trade.as_deref())
        };
        let weight = held.as_ref().map_or(0.0, Reason::weight);
        // Told to get to safety in a storm, the frightened need no persuading.
        let safety = if matches!(activity, Activity::Shelter | Activity::Flee) {
            let danger = society.nature.severity(&society.rules.nature).acute();
            danger * (0.5 + npc.psyche.facet(crate::personality::Facet::Fearfulness))
        } else {
            0.0
        };
        let agreed = !already
            && weight < 1.0
            && if ordered {
                // An order from someone with standing is obeyed unless grief or danger forbids it.
                (authority && weight < 0.7) || safety > 0.3
            } else {
                let courtesy = delta.clamp(-0.4, 0.4) * 0.5;
                let persuaded = effects.contains(&Effect::Persuaded);
                regard
                    + npc.traits.agreeableness * 0.3
                    + bond.obligation * 0.5
                    + courtesy
                    + if authority { 0.2 } else { 0.0 }
                    + if persuaded { 0.15 } else { 0.0 }
                    + safety
                    - weight
                    > 0.05
            };
        effects.retain(|e| !matches!(e, Effect::Complied | Effect::Refused));
        if agreed {
            effects.push(Effect::Complied);
            effects.push(Effect::Doing(activity));
            stance = Some(if ordered && authority {
                Stance::Obeying
            } else {
                Stance::Agreeable
            });
            patience_cost -= 0.3;
        } else if !already {
            effects.push(Effect::Refused);
            if ordered && !authority {
                stance = Some(Stance::Defiant);
            } else if stance.is_none_or(|s| !s.is_hostile()) {
                stance = Some(Stance::Refusing);
            }
            if let Some(reason) = &held {
                notes.push(format!("held back: {reason:?}"));
            }
        }
        proposal = Some(Proposal {
            activity,
            trade,
            ordered,
            already,
            agreed,
            objection: held,
        });
    }
    let mut explains = proposal.is_none()
        && acts.contains(&Act::Ask)
        && (a.why || a.asks_doing || a.target().is_some());
    if explains {
        // Being asked about one's own life is engaging, not a nuisance.
        patience_cost -= 0.3;
    }

    // Psychological manipulation & social influence evaluation.
    if let Some(tactic) = a.tactic
        && touch.is_none()
        && scene.news.is_none()
    {
        let fresh_firsthand_grave_harm = npc.memory.episodes.iter().any(|e| {
            e.actor == player.id
                && day - e.day <= 3
                && e.deed.spec().harm >= 0.6
                && e.source.firsthand()
        });
        let eval = super::manipulate::evaluate(super::manipulate::EvalInput {
            society,
            npc,
            bond: &bond,
            tactic,
            mentions: &a.mentions,
            sincerity,
            argument,
            credibility,
            recent_tactics: scene.recent_tactics,
            open_grievance: open_grievance.as_ref(),
            fresh_firsthand_grave_harm,
            conv_momentum: scene.momentum,
        });
        aff += eval.affection;
        breakthrough += eval.breakthrough;
        respect += eval.respect;
        trust += eval.trust;
        fear += eval.fear;
        resentment += eval.resentment;
        if rules.pairs(npc.sex, player.sex) {
            attract += eval.attraction;
        }
        familiarity_gain += eval.familiarity;
        if eval.obligation.abs() > 0.001 {
            effects.push(Effect::Obligation(eval.obligation));
        }
        if eval.grievance_intensity_delta.abs() > 0.001
            || eval.grievance_certainty_delta.abs() > 0.001
            || eval.grievance_excuse_delta.abs() > 0.001
        {
            effects.push(Effect::GrievanceShift {
                intensity: eval.grievance_intensity_delta,
                certainty: eval.grievance_certainty_delta,
                excuse: eval.grievance_excuse_delta,
            });
        }
        if let Some((tgt, amt)) = eval.third_party_poison {
            effects.push(Effect::PoisonBond {
                target: tgt,
                amount: amt,
            });
        }
        if tactic == super::manipulate::Tactic::LoveBomb
            && eval.manipulation.outcome == super::manipulate::ManipulationOutcome::Worked
        {
            let today = society.date;
            let adult = rules.adult_age;
            let taken = npc.spouse.as_ref().is_some_and(|s| s != &player.id);
            let kin = npc
                .kin_of(&player.id)
                .is_some_and(|k| !matches!(k, crate::bond::Kin::Spouse));
            let pairs = rules.pairs(npc.sex, player.sex);
            if npc.age(today) >= adult && player.age(today) >= adult && pairs && !taken && !kin {
                let proj_aff = bond.affection + aff + breakthrough;
                let proj_attr = bond.attraction + attract;
                if bond.romance == Romance::None || bond.romance == Romance::Spurned {
                    effects.push(Effect::Romance(Romance::Interested));
                } else if bond.romance == Romance::Interested
                    && proj_attr >= 0.42
                    && proj_aff >= 0.35
                {
                    effects.push(Effect::Romance(Romance::Courting));
                }
            }
        }
        if tactic == super::manipulate::Tactic::Intimidate
            && eval.manipulation.outcome == super::manipulate::ManipulationOutcome::Worked
            && directive
        {
            effects.retain(|e| !matches!(e, Effect::Refused));
            if !effects.contains(&Effect::Complied) {
                effects.push(Effect::Complied);
            }
        }
        manip_cancels_reluctant = eval.cancels_reluctant;
        manip_aff_used = true;
        stance = Some(eval.stance);
        notes.push(eval.brief_note);
        effects.push(Effect::Memorable);
        manipulation = Some(eval.manipulation);
    }

    patience_cost += irritation.get();
    if irritation.get() > 0.0 {
        notes.push("tired of hearing the same kind of thing".into());
        stance = Some(stance.map_or(Stance::Irritated, |s| {
            if s.is_hostile() { s } else { Stance::Irritated }
        }));
    }
    let denies = a.denies || reading.is_some_and(|r| r.denies);
    if denies && open_grievance.is_some() && manipulation.is_none() {
        effects.push(Effect::Denied);
        let saw_it = npc
            .memory
            .episodes
            .iter()
            .any(|e| e.actor == player.id && e.source.firsthand() && e.deed.is_harm());
        stance = Some(if saw_it {
            Stance::Angry
        } else if bond.trust() > 0.55 {
            Stance::Doubtful
        } else {
            Stance::Unconvinced
        });
        if saw_it {
            notes.push("denies to their face what they saw with their own eyes".into());
        }
    }
    if !a.anachronisms.is_empty() {
        patience_cost += 1.5;
        trust -= 0.2;
        stance.get_or_insert(Stance::Confused);
    }
    if repeated {
        patience_cost += 1.5;
        aff -= 0.01;
        stance = Some(stance.map_or(Stance::Irritated, |s| {
            if s.is_hostile() { s } else { Stance::Irritated }
        }));
    } else if flattery {
        stance.get_or_insert(Stance::Suspicious);
    }
    if face_threat > 0.12 && stance.is_none_or(|s| !s.is_hostile()) {
        stance = Some(Stance::Offended);
    }
    if open_grievance
        .as_ref()
        .is_some_and(|g| g.response == Some(crate::conscience::Response::Confront))
        && scene.turn == 0
        && stance.is_none()
    {
        stance = Some(Stance::Confronting);
    } else if open_grievance.as_ref().is_some_and(|g| {
        g.stage <= crate::conscience::Stage::Brooding && g.certainty < rules.certainty_to_act
    }) && scene.turn <= 1
        && stance.is_none()
    {
        stance = Some(Stance::Inquiring);
    }
    let regard_after = regard + aff;
    let mut stance = stance.unwrap_or(if regard_after > 0.35 {
        Stance::Warm
    } else if regard_after > -0.1 {
        Stance::Polite
    } else {
        Stance::Cold
    });
    if acts.contains(&Act::Farewell) {
        stance = Stance::Leaving;
    }
    // Somebody who has nothing to say to it is not pressed, and after a few
    // such answers they are left in peace.
    let mut enough = false;
    if a.shrugs {
        patience_cost += 0.4;
        let before = scene
            .lines
            .iter()
            .filter(|l| l.speaker == super::Speaker::Player)
            .filter(|l| super::analyze::shrugs(&l.text))
            .count();
        enough = before >= 2;
        notes.push("the player has nothing to say to that, or does not care to".into());
    }
    // They have said goodbye, and the player lets them go.
    let released = scene.reluctant && lets_go(a);
    if released {
        stance = Stance::Leaving;
    }
    let mut patience_cost = patience_cost.max(0.2);
    let mut ends = enough || stance == Stance::Leaving || scene.patience - patience_cost <= 0.0;
    if ends && stance != Stance::Leaving {
        notes.push("has had enough of this conversation".into());
        stance = Stance::Leaving;
    }
    // Terrible news leaves no room for anything else.
    let news = news::takes(society, npc, player, a, scene.news);
    let mut pressing = None;
    if scene.reluctant && !released && !acts.contains(&Act::Farewell) && news.is_none() {
        let outcome = if manip_cancels_reluctant {
            super::PressOutcome::Persuaded
        } else if manipulation.as_ref().is_some_and(|m| {
            m.outcome == super::manipulate::ManipulationOutcome::Shaken
        }) {
            super::PressOutcome::Attempted
        } else {
            evaluate_press_past_farewell(
                society,
                npc,
                player,
                a,
                &acts,
                hostility,
                reading.is_some_and(|r| r.sarcasm),
                reading.is_some_and(|r| r.denies),
                sincerity,
                argument,
                regard,
                &bond,
            )
        };
        pressing = Some(outcome);
        match outcome {
            super::PressOutcome::Forced => {
                let step = f32::from(scene.pressed_turns.min(4)) + 1.0;
                aff -= 0.06 + 0.025 * step;
                resentment += 0.05 + 0.025 * step;
                trust -= 0.03;
                stance = if scene.pressed_turns >= 2 {
                    Stance::Angry
                } else if !stance.is_hostile() {
                    Stance::Irritated
                } else {
                    stance
                };
                ends = true;
                notes.push(
                    "the player is forcing them to stay past farewell with ordinary or careless words"
                        .into(),
                );
            }
            super::PressOutcome::Attempted => {
                ends = true;
                notes.push(
                    "they still want to leave, though the player's sincere appeal makes them hesitate"
                        .into(),
                );
            }
            super::PressOutcome::Persuaded => {
                if !manip_aff_used {
                    aff += 0.06;
                    trust += 0.04;
                    if resentment > -0.15 {
                        resentment = (resentment - 0.05).max(-0.15);
                    }
                }
                patience_cost = 0.0;
                ends = false;
                if manipulation.is_none() {
                    stance = if regard_after > 0.15 {
                        Stance::Moved
                    } else {
                        Stance::Engaged
                    };
                }
                notes.push(
                    "the player's words genuinely convinced them to stay and keep talking".into(),
                );
            }
        }
    }
    if let Some(t) = &news {
        stance = news::stance(npc, t);
        ends = t.leaves();
        [aff, trust, resentment, fear] = news::weigh(&rules.news, t);
        // Nobody runs out of patience with somebody in need.
        (respect, attract, face_threat, patience_cost) = (0.0, 0.0, 0.0, 0.0);
        (recalled, proposal, explains) = (None, None, false);
        effects.retain(|e| matches!(e, Effect::Claim(_)));
        if t.again == 0 {
            effects.push(Effect::Memorable);
        }
        if t.take == Take::Fooled && t.again == 1 {
            effects.push(Effect::Wronged(Deed::Lie));
        }
        notes.clear();
        if touch.is_none()
            && t.take == Take::Caring
            && matches!(t.news.what, What::Died | What::Despair)
        {
            touch = touch::consoles(society, npc, player, scene);
        }
    } else if touch.is_none() && !flattery && !repeated {
        touch = touch::moved_to(society, npc, player, &acts, stance, scene);
        if let Some(t) = &touch {
            aff += 0.5 * touch::weigh(npc, player, t)[0];
        }
    }
    // What they have been told the player said is on their mind as soon as
    // there is nothing else to answer.
    let free = touch.is_none()
        && news.is_none()
        && recalled.is_none()
        && proposal.is_none()
        && !explains
        && !ends
        && matches!(
            stance,
            Stance::Warm | Stance::Polite | Stance::Cold | Stance::Engaged | Stance::Pleased
        );
    // Sweet words from somebody who gives them to others as well bring it up
    // at once.
    let bitter = touch.is_none()
        && news.is_none()
        && recalled.is_none()
        && proposal.is_none()
        && !ends
        && !stance.is_hostile();
    // A lie about the ones they love cannot wait either.
    let lie = |h: &Hearsay| h.from == npc.id;
    let asks = super::among::wonders(society, npc, &player.id)
        .filter(|h| scene.turn <= 2 && (free || (h.sweet || lie(h)) && bitter))
        .cloned();
    if let Some(h) = &asks {
        stance = super::among::attitude(npc, h);
    }
    let headroom = (0.38 - scene.conv_breakthrough).max(0.0);
    let breakthrough = if repeated || flattery || news.is_some() {
        0.0
    } else {
        breakthrough.clamp(0.0, headroom)
    };
    let familiarity_gain = if repeated || news.is_some() {
        0.0
    } else {
        familiarity_gain.clamp(0.0, 0.08)
    };
    let court = if touch.is_some() || news.is_some() || alarm || asks.is_some() || matches!(stance, Stance::Confronting | Stance::Inquiring)
    {
        None
    } else {
        court
    };
    if let Some(c) = &court {
        let form = society.form_of(npc).en;
        if let Some(slip) = c.slip {
            let much = f32::from(c.count);
            respect -= 0.02 * much;
            aff -= 0.008 * much;
            patience_cost += 0.5 * much;
            if !stance.is_hostile() {
                stance = Stance::Cold;
            }
            // Nobody does what they are told in that tone.
            proposal = None;
            effects.retain(|e| !matches!(e, Effect::Complied | Effect::Doing(_)));
            if c.ends() {
                (stance, ends) = (Stance::Offended, true);
                notes.push(format!(
                    "bad court manners again ({slip:?}): they end the talk"
                ));
            } else {
                notes.push(format!(
                    "bad court manners ({slip:?}): they first demand to be called \"{form}\""
                ));
            }
        } else {
            if c.titled && scene.manners.titled == 0 {
                respect += 0.015;
            }
            if c.bows && !scene.manners.bowed {
                respect += 0.03;
                aff += 0.01;
                notes.push("the player bowed properly".into());
            }
            if c.humble && !repeated {
                respect += 0.005;
            }
        }
    }
    Judgement {
        acts,
        register,
        expected,
        face_threat,
        sincerity,
        repeated,
        flattery,
        affection: aff,
        respect,
        trust,
        fear,
        resentment,
        attraction: attract,
        patience_cost,
        stance,
        ends,
        notes,
        effects,
        proposal,
        explains,
        touch,
        recalled,
        asks,
        news,
        pressing,
        breakthrough,
        familiarity: familiarity_gain,
        manipulation,
        court,
    }
}

/// Weigh whether words spoken after the NPC wanted to leave (`pamit`) force
/// them unwillingly (`Forced`), make them hesitate (`Attempted`), or genuinely
/// persuade them to stay (`Persuaded`).
#[allow(clippy::too_many_arguments)]
fn evaluate_press_past_farewell(
    society: &Society,
    npc: &Person,
    player: &Person,
    a: &Analysis,
    acts: &[Act],
    hostility: f32,
    sarcasm: bool,
    denies: bool,
    sincerity: f32,
    argument: f32,
    regard: f32,
    bond: &crate::bond::Bond,
) -> super::PressOutcome {
    use super::PressOutcome;
    const STAY_PHRASES: &[&str] = &[
        "tunggu",
        "jangan pergi",
        "sebentar",
        "dengarkan",
        "dengar dulu",
        "penting",
        "tolong",
        "maaf",
        "ampun",
        "menyesal",
        "aku butuh",
        "ada yang harus",
        "jelaskan",
        "jujur",
        "kumohon",
        "bicara dulu",
        "wait",
        "don't go",
        "stay",
        "listen",
        "please",
        "important",
        "sorry",
        "forgive",
        "explain",
        "honest",
    ];
    let lower = a.text.to_lowercase();
    let phrase_hits = STAY_PHRASES.iter().filter(|p| lower.contains(**p)).count();
    let bare_smalltalk = !acts.is_empty()
        && acts
            .iter()
            .all(|x| matches!(x, Act::Greet | Act::SmallTalk));
    if hostility >= 0.30
        || sarcasm
        || denies
        || acts
            .iter()
            .any(|x| matches!(x, Act::Insult | Act::Threaten | Act::Mock | Act::Command))
        || (bare_smalltalk && phrase_hits == 0 && argument < 0.25)
    {
        return PressOutcome::Forced;
    }

    let mut score = if phrase_hits >= 2 {
        0.55
    } else if phrase_hits == 1 {
        0.35
    } else {
        0.0
    };
    let act_bonus = acts
        .iter()
        .map(|act| match act {
            Act::Apologize | Act::Confide => 0.45,
            Act::Comfort | Act::Confess => 0.40,
            Act::Promise => 0.38,
            Act::Offer => 0.35,
            Act::Persuade | Act::Entreat => 0.35,
            Act::Thank => 0.25,
            Act::Request if hostility < 0.2 => 0.22,
            Act::Compliment => 0.20,
            Act::Ask if !bare_smalltalk => 0.15,
            _ => 0.0,
        })
        .fold(0.0_f32, f32::max);
    score += act_bonus;
    score += 0.35 * sincerity
        + 0.30 * argument
        + 0.20 * npc.traits.agreeableness
        + 0.20 * regard.clamp(-0.5, 0.5)
        - 0.35 * bond.resentment;

    let fresh_severe_harm = npc.memory.episodes.iter().any(|e| {
        e.actor == player.id
            && society.day - e.day <= 3
            && e.deed.spec().harm >= 0.6
            && e.certainty >= 0.7
    });
    if fresh_severe_harm && !acts.contains(&Act::Apologize) {
        score -= 0.35;
    }

    if score >= 0.72 {
        PressOutcome::Persuaded
    } else if score >= 0.42 {
        PressOutcome::Attempted
    } else {
        PressOutcome::Forced
    }
}
