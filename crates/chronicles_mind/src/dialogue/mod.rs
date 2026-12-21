//! Typed conversation. The player writes free text; the mind reads it,
//! judges how it lands on this particular person and updates their soul.
//!
//! An optional voice (a language model) may read the line more finely and
//! write the reply. The voice only proposes: its reading is validated and
//! merged with the deterministic one, and every state change is made here.
//! Without a voice, replies come from bilingual era-aware templates.
//!
//! Protocol: [`Conversation::begin`], then per line [`Conversation::prepare`]
//! (pure; produces the brief for the voice) and [`Conversation::commit`]
//! (applies the outcome). [`Conversation::say`] does both for a blocking voice.
//!
//! A person may also speak first, to ask the player for a favour
//! ([`crate::favour`]): [`Conversation::ask_for`], then
//! [`Conversation::opening`] for the voice's brief and
//! [`Conversation::open`] for their first line.
pub mod analyze;
pub mod brief;
pub mod judge;
pub mod lexicon;
pub mod perform;
pub mod reply;
pub mod situation;

use crate::act::Act;
use crate::bond::{Romance, push};
use crate::conscience::apology;
use crate::culture::faith;
use crate::deed::Deed;
use crate::lang::{Lang, shingles};
use crate::memory::{Episode, Promise, Source};
use crate::rand::{clamp01, hash_str};
use crate::society::{Society, Witnesses};
use crate::soul::{Emotion, Need};
use analyze::{Analysis, Claim, analyze};
use chronicles_ids::CharacterId;
use judge::{Effect, Judgement, Scene, judge};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How the listener takes the line, which colours the reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Stance {
    Warm,
    Polite,
    Cold,
    Pleased,
    Engaged,
    Moved,
    Intrigued,
    Agreeable,
    Obeying,
    Flustered,
    Softening,
    Doubtful,
    Suspicious,
    Unconvinced,
    Uncomfortable,
    Confused,
    Inquiring,
    Irritated,
    Offended,
    Defiant,
    Refusing,
    Confronting,
    Angry,
    Afraid,
    Leaving,
}

impl Stance {
    pub fn is_hostile(self) -> bool {
        matches!(
            self,
            Stance::Irritated
                | Stance::Offended
                | Stance::Defiant
                | Stance::Confronting
                | Stance::Angry
        )
    }

    /// A note for the voice, in English.
    pub fn describe(self) -> &'static str {
        match self {
            Stance::Warm => "warm and at ease with the player",
            Stance::Polite => "polite, neither warm nor cold",
            Stance::Cold => "cool and guarded; answers briefly",
            Stance::Pleased => "pleased by what was said and believes it",
            Stance::Engaged => "interested; the topic matters to them",
            Stance::Moved => "touched; it meant something to them",
            Stance::Intrigued => "intrigued by the news, wants to know more",
            Stance::Agreeable => "willing to go along with the request",
            Stance::Obeying => "complies because the player has authority, whatever they feel",
            Stance::Flustered => "flustered but not displeased by the romantic interest",
            Stance::Softening => "starting to soften toward the apology, though not fully healed",
            Stance::Doubtful => "doubtful; not sure whether to believe it",
            Stance::Suspicious => "suspicious of the sweet talk; wonders what the player wants",
            Stance::Unconvinced => "unconvinced; words are not enough",
            Stance::Uncomfortable => "uncomfortable; wants to turn the advance aside without drama",
            Stance::Confused => "puzzled by words that make no sense in their world",
            Stance::Inquiring => {
                "has heard something troubling about the player and wants to ask about it before judging"
            }
            Stance::Irritated => "irritated by repetition or pestering",
            Stance::Offended => "offended by the manner of speech or the content",
            Stance::Defiant => "refuses to be ordered about by someone with no authority over them",
            Stance::Refusing => "declines the request",
            Stance::Confronting => {
                "confronts the player about the wrong they believe the player did"
            }
            Stance::Angry => "angry",
            Stance::Afraid => "afraid of the player",
            Stance::Leaving => "ending the conversation",
        }
    }
}

/// A voice's reading of the player's line, validated before use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub acts: Vec<Act>,
    /// -1 crude to 1 courtly.
    pub register: f32,
    pub sincerity: f32,
    pub hostility: f32,
    /// Strength of the reasons given, for persuasion.
    pub argument: f32,
    pub sarcasm: bool,
    pub denies: bool,
}

fn finite(x: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        default
    }
}

impl Reading {
    /// Build a reading from untrusted voice output: unknown acts are dropped,
    /// numbers clamped, and at most six acts kept.
    #[allow(clippy::too_many_arguments)]
    pub fn from_voice(
        acts: &[String],
        register: f32,
        sincerity: f32,
        hostility: f32,
        argument: f32,
        sarcasm: bool,
        denies: bool,
    ) -> Reading {
        let mut list: Vec<Act> = acts
            .iter()
            .filter_map(|k| Act::from_key(k.trim()))
            .collect();
        list.dedup();
        list.truncate(6);
        Reading {
            acts: list,
            register: finite(register, -1.0, 1.0, 0.0),
            sincerity: finite(sincerity, 0.0, 1.0, 0.5),
            hostility: finite(hostility, 0.0, 1.0, 0.0),
            argument: finite(argument, 0.0, 1.0, 0.4),
            sarcasm,
            denies,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speaker {
    Player,
    Npc,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub speaker: Speaker,
    pub text: String,
    pub gesture: String,
    pub day: i64,
}

/// What the voice returned for a line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spoken {
    pub reading: Option<Reading>,
    pub reply: String,
    pub gesture: String,
}

/// Everything the mind worked out about a line before the voice answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub analysis: Analysis,
    pub preview: Judgement,
    /// Volatile part of the brief for the voice.
    pub moment: String,
}

/// Bond changes actually applied this turn.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Changes {
    pub affection: f32,
    pub respect: f32,
    pub trust: f32,
    pub fear: f32,
    pub resentment: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub reply: String,
    pub gesture: String,
    pub stance: Stance,
    pub judgement: Judgement,
    pub changes: Changes,
    pub ended: bool,
    /// Whether the reply came from the voice rather than templates.
    pub voiced: bool,
    /// Favours this line answered or fulfilled.
    pub favours: Vec<(u64, crate::favour::Answer)>,
    /// How the reply is said: its faces and its pauses.
    pub performance: perform::Performance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub npc: CharacterId,
    pub player: CharacterId,
    pub started: i64,
    pub lang: Lang,
    /// How public the talk is, `[0, 1]`.
    pub audience: f32,
    pub patience: f32,
    pub lines: Vec<Line>,
    pub ended: bool,
    /// Stable description of the person for the voice; fixed for the conversation so it can be cached.
    pub dossier: String,
    /// The favour the listener asked of the player, still open, if any.
    #[serde(default)]
    pub favour: Option<u64>,
    turn: usize,
    recent: Vec<BTreeSet<String>>,
    ingratiating: Vec<bool>,
}

const MAX_LINE: usize = 600;

fn clip(text: &str, max: usize) -> String {
    let t = text.trim();
    match t.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &t[..i]),
        None => t.to_owned(),
    }
}

impl Conversation {
    /// Start talking with someone. `audience` is how many others are
    /// listening, from 0 (alone) to 1 (a crowd).
    pub fn begin(
        society: &mut Society,
        npc: &CharacterId,
        audience: f32,
    ) -> Result<Conversation, &'static str> {
        let player = society.player.clone().ok_or("there is no player")?;
        let i = society.idx(npc).ok_or("no such person")?;
        let pi = society
            .idx(&player)
            .ok_or("the player is not in the society")?;
        if i == pi {
            return Err("cannot talk to yourself");
        }
        if !society.people[i].alive() {
            return Err("they are dead");
        }
        let day = society.day;
        let rules = society.rules.clone();
        let p = &mut society.people[i];
        let open = p.doing.open_to_talk();
        let bond = p.bond(&player);
        bond.contact(day, &rules);
        let regard = bond.regard();
        let patience = (rules.patience * (0.6 + p.traits.extraversion * 0.6) * (0.5 + open * 0.5)
            + regard * 3.0)
            .max(2.0);
        society.people[pi].bond(npc).contact(day, &rules);
        let dossier = brief::dossier(society, &society.people[i], &society.people[pi]);
        // Something they asked before and the player has not settled.
        let favour = society
            .favours
            .iter()
            .rev()
            .find(|f| f.asker == *npc && f.player == player && f.open())
            .map(|f| f.id);
        Ok(Conversation {
            npc: npc.clone(),
            player,
            started: day,
            lang: society.lang,
            audience: clamp01(audience),
            patience,
            lines: Vec::new(),
            ended: false,
            dossier,
            favour,
            turn: 0,
            recent: Vec::new(),
            ingratiating: Vec::new(),
        })
    }

    /// The frozen instructions for the voice.
    pub fn system() -> &'static str {
        brief::system()
    }

    fn scene(&self) -> Scene<'_> {
        Scene {
            audience: self.audience,
            patience: self.patience,
            recent: &self.recent,
            ingratiating_recent: self
                .ingratiating
                .iter()
                .rev()
                .take(3)
                .filter(|x| **x)
                .count(),
            turn: self.turn,
        }
    }

    /// Read and pre-judge a line without changing anything.
    pub fn prepare(&self, society: &Society, text: &str) -> Prepared {
        let text = clip(text, MAX_LINE);
        let npc = society.get(&self.npc).expect("conversation partner exists");
        let player = society.get(&self.player).expect("player exists");
        let names: Vec<(String, CharacterId)> = society
            .people
            .iter()
            .filter(|p| p.id != self.npc && p.id != self.player)
            .map(|p| (p.name.to_lowercase(), p.id.clone()))
            .collect();
        let analysis = analyze(&text, society.era, self.lang, &npc.name, &names);
        let preview = judge(society, npc, player, &analysis, None, &self.scene());
        let moment = brief::moment(society, self, npc, player, &analysis, &preview);
        Prepared {
            analysis,
            preview,
            moment,
        }
    }

    /// Apply a prepared line, with what the voice said if it answered.
    pub fn commit(
        &mut self,
        society: &mut Society,
        prepared: Prepared,
        spoken: Option<Spoken>,
    ) -> Outcome {
        let Prepared {
            analysis, preview, ..
        } = prepared;
        let reading = spoken.as_ref().and_then(|s| s.reading.clone());
        let judgement = match &reading {
            Some(r) => {
                let npc = society.get(&self.npc).expect("conversation partner exists");
                let player = society.get(&self.player).expect("player exists");
                judge(society, npc, player, &analysis, Some(r), &self.scene())
            }
            None => preview,
        };
        let changes = self.apply(society, &analysis, &judgement);
        let favours = self.settle(society, &analysis, &judgement);
        let day = society.day;
        let stance = judgement.stance;
        // The voice's words and the faces it wrote in them, unless it said nothing.
        let said = spoken
            .as_ref()
            .map(|s| {
                let raw = clip(&s.reply, MAX_LINE);
                (
                    self.perform(society, stance, &raw, false),
                    clip(&s.gesture, 160),
                )
            })
            .filter(|(p, _)| !p.text().trim().is_empty());
        let voiced = said.is_some();
        let answered = favours
            .iter()
            .find(|(id, _)| Some(*id) == self.favour)
            .map(|(_, a)| *a);
        let thanks = answered.and_then(|a| {
            let npc = society.get(&self.npc)?;
            let player = society.get(&self.player)?;
            crate::favour::answer_line(society, npc, player, a, analysis.lang)
        });
        let (performance, mut gesture) = match said {
            Some(said) => said,
            None => {
                let (text, gesture) = match thanks {
                    Some(thanks) => thanks,
                    None => {
                        let npc = society.get(&self.npc).expect("conversation partner exists");
                        let player = society.get(&self.player).expect("player exists");
                        let last = self
                            .lines
                            .iter()
                            .rev()
                            .find(|l| l.speaker == Speaker::Npc)
                            .map(|l| l.text.as_str());
                        reply::fallback(
                            society,
                            npc,
                            player,
                            &analysis,
                            &judgement,
                            analysis.lang,
                            self.line_seed(society),
                            last,
                        )
                    }
                };
                (self.perform(society, stance, &text, false), gesture)
            }
        };
        let reply = performance.text();
        if gesture.is_empty() && !performance.asides.is_empty() {
            gesture = clip(&performance.asides.join("; "), 160);
        }
        self.lang = analysis.lang;
        self.lines.push(Line {
            speaker: Speaker::Player,
            text: analysis.text.clone(),
            gesture: String::new(),
            day,
        });
        self.lines.push(Line {
            speaker: Speaker::Npc,
            text: reply.clone(),
            gesture: gesture.clone(),
            day,
        });
        self.recent.push(shingles(&analysis.tokens));
        if self.recent.len() > 8 {
            self.recent.remove(0);
        }
        self.ingratiating
            .push(judgement.acts.iter().any(|a| judge::flatters(*a)));
        if self.ingratiating.len() > 6 {
            self.ingratiating.remove(0);
        }
        self.patience -= judgement.patience_cost;
        self.turn += 1;
        self.ended = judgement.ends;
        Outcome {
            reply,
            gesture,
            stance: judgement.stance,
            ended: judgement.ends,
            judgement,
            changes,
            voiced,
            favours,
            performance,
        }
    }

    /// The seed for the choices made about this line: the same while it is
    /// being said and when it is committed.
    fn line_seed(&self, society: &Society) -> u64 {
        society.seed ^ hash_str(&self.npc.0) ^ (self.turn as u64).wrapping_mul(0x9E37_79B9)
    }

    /// How the listener says `raw`, a reply that may still be arriving from
    /// the voice (`open`): its words, the faces in them and where they stop.
    /// What has arrived is planned the same way when the rest comes.
    pub fn perform(
        &self,
        society: &Society,
        stance: Stance,
        raw: &str,
        open: bool,
    ) -> perform::Performance {
        let Some(npc) = society.get(&self.npc) else {
            return perform::Performance {
                pieces: vec![perform::Piece::Words(raw.to_owned())],
                asides: Vec::new(),
            };
        };
        let who = perform::Performer {
            person: npc,
            bond: npc.bonds.get(&self.player),
            today: society.date,
            stance,
        };
        perform::plan(&who, raw, self.line_seed(society) ^ 0x5CE4_E5EE, open)
    }

    /// The player's line may answer what the listener asked, and may keep a
    /// promise made to someone else, by speaking of them to this listener.
    fn settle(
        &self,
        society: &mut Society,
        a: &Analysis,
        j: &Judgement,
    ) -> Vec<(u64, crate::favour::Answer)> {
        use crate::favour::{self, Answer, Plea};
        let mut out = Vec::new();
        if let Some(id) = self.favour {
            if let Some(answer) = favour::answer(society, id, &j.acts) {
                out.push((id, answer));
            } else if self.turn >= 1
                // Staying a while to listen is the comfort asked for.
                && favour::get(society, id)
                    .is_some_and(|f| f.plea == Plea::Solace && f.answer == Answer::Pending)
                && j.stance != Stance::Angry
                && j.resentment <= 0.0
                && favour::keep(society, id, 1.0)
            {
                out.push((id, Answer::Kept));
            }
        }
        for id in favour::spoken_for(society, &self.player, &self.npc, &a.mentions) {
            out.push((id, Answer::Kept));
        }
        out
    }

    /// Set the favour this listener is about to ask for, recorded with
    /// [`crate::favour::raise`].
    pub fn ask_for(&mut self, favour: u64) {
        self.favour = Some(favour);
    }

    /// The volatile brief for the listener's own first line.
    pub fn opening(&self, society: &Society) -> String {
        let npc = society.get(&self.npc).expect("conversation partner exists");
        let player = society.get(&self.player).expect("player exists");
        brief::opening(society, self, npc, player)
    }

    /// The listener speaks first, to ask for the favour: the voice's words,
    /// or the mind's own when the voice is silent.
    pub fn open(&mut self, society: &mut Society, spoken: Option<Spoken>) -> Outcome {
        let plea = self
            .favour
            .and_then(|id| crate::favour::get(society, id))
            .map(|f| f.plea.clone());
        let npc = society.get(&self.npc).expect("conversation partner exists");
        let player = society.get(&self.player).expect("player exists");
        let kin = npc
            .bonds
            .get(&self.player)
            .is_some_and(|b| b.kin.is_some() || b.romance == Romance::Married);
        let stance = plea.as_ref().map_or(Stance::Polite, |p| p.stance(kin));
        let said = spoken
            .as_ref()
            .map(|s| {
                let raw = clip(&s.reply, MAX_LINE);
                (
                    self.perform(society, stance, &raw, false),
                    clip(&s.gesture, 160),
                )
            })
            .filter(|(p, _)| !p.text().trim().is_empty());
        let voiced = said.is_some();
        let (performance, mut gesture) = match said {
            Some(said) => said,
            None => {
                let (text, gesture) = match &plea {
                    Some(plea) => {
                        crate::favour::opening_line(society, npc, player, plea, self.lang)
                    }
                    None => (
                        reply::address(society, npc, player, self.lang),
                        String::new(),
                    ),
                };
                (self.perform(society, stance, &text, false), gesture)
            }
        };
        let reply = performance.text();
        if gesture.is_empty() && !performance.asides.is_empty() {
            gesture = clip(&performance.asides.join("; "), 160);
        }
        self.lines.push(Line {
            speaker: Speaker::Npc,
            text: reply.clone(),
            gesture: gesture.clone(),
            day: society.day,
        });
        Outcome {
            reply,
            gesture,
            stance,
            judgement: Judgement {
                acts: vec![Act::Greet, Act::Request],
                register: 0.0,
                expected: 0.0,
                face_threat: 0.0,
                sincerity: 1.0,
                repeated: false,
                flattery: false,
                affection: 0.0,
                respect: 0.0,
                trust: 0.0,
                fear: 0.0,
                resentment: 0.0,
                attraction: 0.0,
                patience_cost: 0.0,
                stance,
                ends: false,
                notes: Vec::new(),
                effects: Vec::new(),
                proposal: None,
                explains: false,
            },
            changes: Changes::default(),
            ended: false,
            voiced,
            favours: Vec::new(),
            performance,
        }
    }

    /// Prepare, ask a blocking voice, and commit. The voice receives the
    /// frozen system text, the dossier and the moment.
    pub fn say(
        &mut self,
        society: &mut Society,
        text: &str,
        voice: impl FnOnce(&str, &str, &str) -> Option<Spoken>,
    ) -> Outcome {
        let prepared = self.prepare(society, text);
        let spoken = voice(Self::system(), &self.dossier, &prepared.moment);
        self.commit(society, prepared, spoken)
    }

    fn apply(&self, society: &mut Society, a: &Analysis, j: &Judgement) -> Changes {
        let day = society.day;
        let rules = society.rules.clone();
        let Some(i) = society.idx(&self.npc) else {
            return Changes::default();
        };
        let player = self.player.clone();
        let before = society.people[i]
            .bonds
            .get(&player)
            .cloned()
            .unwrap_or_default();
        {
            let p = &mut society.people[i];
            let b = p.bond(&player);
            b.contact(day, &rules);
            b.talk_affection(j.affection, day, &rules);
            push(&mut b.respect, j.respect, -1.0, 1.0);
            if j.trust > 0.0 {
                b.reliable(j.trust * 0.5);
            } else if j.trust < 0.0 {
                b.betrayed(-j.trust * 0.3, &rules);
            }
            push(&mut b.fear, j.fear, 0.0, 1.0);
            push(&mut b.resentment, j.resentment, 0.0, 1.0);
            push(&mut b.attraction, j.attraction, 0.0, 1.0);
            if j.acts.iter().any(|x| x.ingratiating()) {
                b.sincerity = b.sincerity * 0.85 + j.sincerity * 0.15;
            }
            if j.flattery {
                b.sincerity *= 0.92;
            }
            match j.stance {
                Stance::Angry => p.affect.feel(Emotion::Anger, 0.2),
                Stance::Offended | Stance::Defiant => p.affect.feel(Emotion::Anger, 0.08),
                Stance::Afraid => p.affect.feel(Emotion::Fear, 0.25),
                Stance::Moved => p.affect.feel(Emotion::Gratitude, 0.2),
                Stance::Pleased | Stance::Warm | Stance::Engaged => {
                    p.affect.feel(Emotion::Joy, 0.04)
                }
                Stance::Flustered => p.affect.feel(Emotion::Love, 0.05),
                _ => {}
            }
            if !j.stance.is_hostile() {
                p.needs.add(Need::Belonging, 0.03);
            }
            if j.acts.contains(&Act::Compliment) && j.sincerity > 0.5 {
                p.needs.add(Need::Esteem, 0.04);
            }
        }
        for effect in &j.effects {
            match effect {
                Effect::Wronged(deed) => {
                    let witnesses = if self.audience > 0.3 {
                        Witnesses::Nearby
                    } else {
                        Witnesses::Nobody
                    };
                    society.deed(
                        &player,
                        *deed,
                        Some(&self.npc),
                        witnesses,
                        &clip(&a.text, 120),
                    );
                }
                Effect::Apology { sincerity } => {
                    let p = &mut society.people[i];
                    let forgiveness =
                        faith(p.faith).tenets.forgiveness * 0.5 + p.traits.agreeableness * 0.5;
                    let name = player_name(society, &player);
                    let p = &mut society.people[i];
                    if let Some(g) = p
                        .grievances
                        .iter_mut()
                        .find(|g| g.against == player && g.open())
                    {
                        let relief = apology(g, *sincerity, 0.0, forgiveness);
                        let (en, id) = if relief > 0.15 {
                            (
                                format!("{name} said sorry, and I think they meant it."),
                                format!("{name} minta maaf, dan kurasa dia tulus."),
                            )
                        } else {
                            (
                                format!("{name} says sorry. Words cost nothing."),
                                format!("{name} minta maaf. Kata-kata itu murah."),
                            )
                        };
                        p.think(day, en, id);
                    }
                }
                Effect::Denied => self.denied(society, i),
                Effect::Comforted => {
                    let p = &mut society.people[i];
                    p.affect.calm(Emotion::Grief, 0.85);
                    p.affect.calm(Emotion::Sadness, 0.75);
                    p.affect.calm(Emotion::Fear, 0.85);
                    p.affect.stress *= 0.85;
                }
                Effect::Promise(words) => {
                    let p = &mut society.people[i];
                    p.memory.promises.push(Promise {
                        by: player.clone(),
                        day,
                        words: clip(words, 200),
                        due: day + 30,
                        settled: None,
                    });
                    if p.memory.promises.len() > 16 {
                        p.memory.promises.remove(0);
                    }
                }
                Effect::Claim(claim) => self.claim(society, i, claim),
                Effect::Admit(claim) => self.admit(society, claim),
                Effect::Romance(r) => {
                    society.people[i].bond(&player).romance = *r;
                    if matches!(r, Romance::Courting | Romance::Betrothed) {
                        if let Some(pi) = society.idx(&player) {
                            society.people[pi].bond(&self.npc).romance = *r;
                        }
                    }
                }
                Effect::Memorable => {
                    let p = &mut society.people[i];
                    p.memory.sayings.push((day, clip(&a.text, 200)));
                    if p.memory.sayings.len() > 24 {
                        p.memory.sayings.remove(0);
                    }
                }
                Effect::Doing(activity) => {
                    let p = &mut society.people[i];
                    p.doing = *activity;
                    if let Some(place) = situation::place_for(p, *activity) {
                        p.place = place;
                    }
                }
                Effect::Complied | Effect::Refused | Effect::Persuaded => {}
            }
        }
        let after = society.people[i]
            .bonds
            .get(&player)
            .cloned()
            .unwrap_or_default();
        Changes {
            affection: after.affection - before.affection,
            respect: after.respect - before.respect,
            trust: after.trust() - before.trust(),
            fear: after.fear - before.fear,
            resentment: after.resentment - before.resentment,
        }
    }

    /// The player denies what this person holds against them.
    fn denied(&self, society: &mut Society, i: usize) {
        let day = society.day;
        let rules = society.rules.clone();
        let name = player_name(society, &self.player);
        let p = &mut society.people[i];
        let trust = p.bonds.get(&self.player).map_or(0.4, |b| b.trust());
        let player = self.player.clone();
        let saw_it = p
            .memory
            .episodes
            .iter()
            .any(|e| e.actor == player && e.source.firsthand() && e.deed.is_harm());
        let Some(g) = p
            .grievances
            .iter_mut()
            .find(|g| g.against == player && g.open())
        else {
            return;
        };
        if saw_it {
            p.bond(&player).betrayed(0.5, &rules);
            p.think(
                day,
                format!("{name} denies it to my face. I know what I saw."),
                format!("{name} menyangkal di depan mukaku. Aku tahu apa yang kulihat."),
            );
        } else {
            g.certainty = clamp01(g.certainty * (1.0 - trust * 0.35));
            g.intent = clamp01(g.intent * (1.0 - trust * 0.2));
            p.think(
                day,
                format!("{name} swears it was not them. Could the talk be wrong?"),
                format!("{name} bersumpah bukan dia. Mungkinkah kabar itu salah?"),
            );
        }
    }

    /// The player tells this person that someone did something.
    fn claim(&self, society: &mut Society, i: usize, claim: &Claim) {
        if claim.about == self.npc {
            // An accusation to their face.
            let guilty = society.people.iter().any(|p| {
                p.memory
                    .episodes
                    .iter()
                    .any(|e| e.actor == claim.about && e.deed == claim.deed && e.source.firsthand())
            });
            let p = &mut society.people[i];
            p.affect.feel(
                if guilty {
                    Emotion::Shame
                } else {
                    Emotion::Anger
                },
                0.2,
            );
            if !guilty {
                society.deed(
                    &self.player,
                    Deed::Slander,
                    Some(&self.npc),
                    Witnesses::Nobody,
                    "",
                );
            }
            return;
        }
        let known = society
            .people
            .iter()
            .flat_map(|p| p.memory.episodes.iter())
            .find(|e| {
                e.actor == claim.about
                    && e.deed == claim.deed
                    && claim
                        .victim
                        .as_ref()
                        .is_none_or(|v| e.target.as_ref() == Some(v))
            })
            .map(|e| (e.story, e.target.clone()));
        match known {
            Some((story, target)) => {
                let p = &society.people[i];
                let trust = p.bonds.get(&self.player).map_or(0.4, |b| b.trust());
                let doubt = p
                    .bonds
                    .get(&claim.about)
                    .map_or(0.0, |b| b.affection.max(0.0) * 0.6);
                let ep = Episode {
                    story,
                    day: society.day,
                    deed: claim.deed,
                    actor: claim.about.clone(),
                    target,
                    source: Source::Told(self.player.clone()),
                    certainty: clamp01(
                        trust * society.rules.hearsay_discount * (1.0 - doubt) + 0.1,
                    ),
                    salience: 0.6,
                    feeling: 0.0,
                    permanent: false,
                    note: String::new(),
                };
                society.inform(&self.npc, ep);
            }
            None => {
                society.plant_rumour(
                    &self.player,
                    &claim.about,
                    claim.deed,
                    claim.victim.as_ref(),
                    &self.npc,
                );
            }
        }
    }

    /// The player owns up to a deed.
    fn admit(&self, society: &mut Society, claim: &Claim) {
        let known = society
            .people
            .iter()
            .flat_map(|p| p.memory.episodes.iter())
            .find(|e| {
                e.actor == self.player
                    && e.deed == claim.deed
                    && claim
                        .victim
                        .as_ref()
                        .is_none_or(|v| e.target.as_ref() == Some(v))
            })
            .map(|e| (e.story, e.target.clone()));
        let (story, target) = match known {
            Some(k) => k,
            None => (society.story(), claim.victim.clone()),
        };
        let ep = Episode {
            story,
            day: society.day,
            deed: claim.deed,
            actor: self.player.clone(),
            target,
            source: Source::Told(self.player.clone()),
            certainty: 0.95,
            salience: 0.8,
            feeling: 0.0,
            permanent: claim.deed.is_grave(),
            note: "confessed".into(),
        };
        society.inform(&self.npc, ep);
    }
}

fn player_name(society: &Society, player: &CharacterId) -> String {
    society
        .get(player)
        .map_or_else(|| player.0.clone(), |p| p.name.clone())
}
