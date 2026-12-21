//! How a person takes what was said to them. Pure: reads the society and
//! returns a judgement; `Conversation::commit` applies it.
//!
//! Coefficients here belong to soul ruleset v1 (see `rules.rs`): proposed
//! at the owner's request and recorded in `docs/PROJECT_CONTEXT.md`.
use super::analyze::{Analysis, Claim};
use super::lexicon::Topic;
use super::situation::{Reason, objection};
use super::{Reading, Stance};
use crate::act::Act;
use crate::bond::{Bond, Romance};
use crate::culture::{TabooWhen, culture};
use crate::deed::Deed;
use crate::era::Era;
use crate::family::attraction;
use crate::person::{Activity, Person};
use crate::rand::clamp01;
use crate::society::Society;
use crate::soul::{Disposition, Emotion, Need};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Effect {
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
}

/// Conversation facts the judge needs besides the society.
pub struct Scene<'a> {
    pub audience: f32,
    pub patience: f32,
    pub recent: &'a [std::collections::BTreeSet<String>],
    pub ingratiating_recent: usize,
    pub turn: usize,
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
    let c = culture(p.culture);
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
    let c = culture(npc.culture);
    let gap = status(society, npc) - status(society, player);
    let intimacy = bond.familiarity * bond.affection.max(0.0);
    let age_gap = npc.age(society.date) as f32 - player.age(society.date) as f32;
    let elder = if age_gap >= 20.0 { 0.08 } else { 0.0 };
    clamp01(
        c.base_register * 0.7
            + 0.45 * gap.max(0.0)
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
    let c = culture(npc.culture);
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
    let elder = npc.age(society.date) as i32 - player.age(society.date) as i32 >= 20;
    for taboo in c.taboos {
        let hit = match taboo.when {
            TabooWhen::RudeToElder => elder && delta < -0.2,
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
    if face_threat > 0.03 {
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
    let repeated = a.tokens.len() > 1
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
        + (ledger.clamp(-1.0, 1.0) * 0.1);
    if let Some(v) = voice_sincerity {
        sincerity = sincerity * 0.4 + v * 0.6;
    }
    let sincerity = clamp01(sincerity);

    let mood = 0.75 + npc.affect.valence() * 0.25;
    let mut aff = -face_threat * 0.5;
    let mut respect = -face_threat * 0.6;
    let mut trust = 0.0;
    let mut fear = 0.0;
    let mut resentment = face_threat * 0.2;
    let mut attract = 0.0;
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
                if bond.trust() > 0.45 {
                    aff += gain(0.025, act, &mut bond);
                    trust += 0.4;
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
                if distressed {
                    aff += gain(0.05, act, &mut bond) * sincerity.max(0.4);
                    trust += 0.6;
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
                if let Some(g) = &open_grievance {
                    effects.push(Effect::Apology { sincerity });
                    let convinced = sincerity > 0.45 && g.apologies < 3;
                    stance = Some(if convinced {
                        Stance::Softening
                    } else {
                        Stance::Unconvinced
                    });
                    effects.push(Effect::Memorable);
                } else if bond.resentment > 0.03 {
                    // No grudge to weigh, but some hurt to soothe; sorry wears thin when repeated.
                    let worth = sincerity * 0.7f32.powi(bond.repeats(Act::Apologize) as i32);
                    bond.habituate(act, day, rules);
                    resentment -= bond.resentment * worth * 0.5;
                    aff += 0.02 * worth;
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
                let pull = attraction(society.seed, npc, player, today);
                let taken = npc.spouse.as_ref().is_some_and(|s| s != &player.id);
                let kin = npc
                    .kin_of(&player.id)
                    .is_some_and(|k| !matches!(k, crate::bond::Kin::Spouse));
                let welcome = !taken
                    && !kin
                    && pull >= 0.35
                    && bond.familiarity > 0.15
                    && regard > 0.0
                    && bond.romance != Romance::Spurned;
                if welcome {
                    let g = gain(0.03, act, &mut bond) * sincerity.max(0.4);
                    aff += g;
                    attract += 0.03;
                    if act == Act::Confess {
                        let ready = bond.affection >= rules.proposal_affection * 0.7
                            && pull >= rules.courtship_attraction;
                        let betrothal = a.marriage
                            && bond.romance == Romance::Courting
                            && bond.affection >= rules.proposal_affection
                            && npc.spouse.is_none();
                        let next = if betrothal {
                            Romance::Betrothed
                        } else if ready {
                            Romance::Courting
                        } else {
                            Romance::Interested
                        };
                        effects.push(Effect::Romance(next));
                        stance = Some(if betrothal {
                            Stance::Moved
                        } else if ready {
                            Stance::Flustered
                        } else {
                            Stance::Uncomfortable
                        });
                    } else {
                        if bond.romance == Romance::None {
                            effects.push(Effect::Romance(Romance::Interested));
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
    let explains = proposal.is_none()
        && acts.contains(&Act::Ask)
        && (a.why || a.asks_doing || a.target().is_some());
    if explains {
        // Being asked about one's own life is engaging, not a nuisance.
        patience_cost -= 0.3;
    }

    patience_cost += irritation.get();
    if irritation.get() > 0.0 {
        notes.push("tired of hearing the same kind of thing".into());
        stance = Some(stance.map_or(Stance::Irritated, |s| {
            if s.is_hostile() { s } else { Stance::Irritated }
        }));
    }
    let denies = a.denies || reading.is_some_and(|r| r.denies);
    if denies && open_grievance.is_some() {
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
    let patience_cost = patience_cost.max(0.2);
    let ends = stance == Stance::Leaving || scene.patience - patience_cost <= 0.0;
    if ends && stance != Stance::Leaving {
        notes.push("has had enough of this conversation".into());
        stance = Stance::Leaving;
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
    }
}
