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
pub mod among;
pub mod analyze;
pub mod brief;
pub mod group;
pub mod judge;
pub mod lexicon;
pub mod manipulate;
pub mod news;
pub mod options;
pub mod passage;
pub mod perform;
pub mod reply;
pub mod situation;
pub mod touch;

pub use manipulate::{Manipulation, ManipulationOutcome, Tactic};

use crate::act::Act;
use crate::bond::{Romance, push};
use crate::conscience::apology;
use crate::culture::faith;
use crate::deed::Deed;
use crate::lang::{Lang, shingles};
use crate::memory::{Episode, Hearsay, Promise, Said, Source};
use crate::person::Person;
use crate::rand::{clamp01, hash_str};
use crate::society::{Society, Witnesses};
use crate::soul::{Emotion, Need};
use analyze::{Analysis, Claim, analyze};
use chronicles_ids::CharacterId;
use judge::{Effect, Judgement, Scene, judge};
use passage::Passage;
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
    Hurt,
    Shaken,
    Grieving,
    Caring,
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
            Stance::Hurt => "wounded by what the player said; it went deep and it shows",
            Stance::Shaken => "shaken to the core by the news; can hardly take it in",
            Stance::Grieving => "grieving; an old wound has been touched",
            Stance::Caring => "worried and full of sympathy; wants to help",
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

/// A word-anchored spontaneous body-language beat emitted by the conversation
/// LLM in the same call as `reply`. Drives the pure-Rust neural motion model
/// with synchronized anticipation ahead of the spoken word.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyBeat {
    /// 0-based word index in the spoken `reply` (ignoring `[cue]` tags).
    #[serde(default)]
    pub w: u16,
    /// Brief free-form physical tone note (e.g. "wide sweeping", "wary lean back").
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub energy: f32,
    #[serde(default)]
    pub open: f32,
    #[serde(default)]
    pub reach: f32,
    #[serde(default)]
    pub lean: f32,
    #[serde(default)]
    pub tension: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub asym: f32,
}

impl BodyBeat {
    /// Sanitize untrusted LLM values into safe anatomical bounds.
    pub fn clamped(mut self) -> Self {
        let c = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
        self.w = self.w.min(64);
        self.tone = self.tone.trim().chars().take(36).collect();
        self.energy = c(self.energy, 0.0, 1.0);
        self.open = c(self.open, -1.0, 1.0);
        self.reach = c(self.reach, 0.0, 1.0);
        self.lean = c(self.lean, -1.0, 1.0);
        self.tension = c(self.tension, 0.0, 1.0);
        self.height = c(self.height, -1.0, 1.0);
        self.asym = c(self.asym, -1.0, 1.0);
        self
    }
}

/// What the voice returned for a line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spoken {
    pub reading: Option<Reading>,
    pub reply: String,
    pub gesture: String,
    pub body: Vec<BodyBeat>,
}

/// Everything the mind worked out about a line before the voice answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub analysis: Analysis,
    pub preview: Judgement,
    /// The feelings that pass over them as they take it in and answer.
    pub passage: Passage,
    /// Volatile part of the brief for the voice.
    pub moment: String,
    /// Optional multi-party fallback `(stance, raw_reply)` when no LLM voices it.
    pub group_fallback: Option<(Stance, String)>,
}

impl Prepared {
    /// Attach multi-party context to the volatile prompt (`moment`) and an
    /// optional offline fallback `(stance, raw_reply)` when no LLM voices it.
    pub fn with_group(mut self, note: &str, fallback: Option<(Stance, String)>) -> Self {
        if !note.is_empty() {
            self.moment.push_str("\n\n[Group conversation]\n");
            self.moment.push_str(note);
            self.moment.push('\n');
        }
        if let Some((st, _)) = &fallback {
            self.preview.stance = *st;
        }
        self.group_fallback = fallback;
        self
    }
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

/// What happened when the player kept talking after the NPC wanted to leave (pamit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PressOutcome {
    /// Ordinary/careless/hostile words forced the unwilling NPC to stay -> lowers affection/bond.
    Forced,
    /// Sincere appeal made them hesitate, though they still want to leave.
    Attempted,
    /// Persuasive words genuinely convinced them to stay and keep talking -> raises affection/bond.
    Persuaded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub reply: String,
    pub gesture: String,
    pub stance: Stance,
    pub judgement: Judgement,
    pub changes: Changes,
    pub ended: bool,
    /// Outcome when the player presses on past a farewell (`pamit`).
    pub pressing: Option<PressOutcome>,
    /// Whether the reply came from the voice rather than templates.
    pub voiced: bool,
    /// Favours this line answered or fulfilled.
    pub favours: Vec<(u64, crate::favour::Answer)>,
    /// How the reply is said: its faces and its pauses.
    pub performance: perform::Performance,
    /// One of the two reaches out to the other, and what comes of it.
    pub touch: Option<touch::Answer>,
    /// Word-anchored body-language beats emitted by the LLM on the same turn.
    pub body: Vec<BodyBeat>,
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
    /// The face they wear between lines, and how strongly.
    #[serde(default = "plain_face")]
    pub worn: (perform::Cue, f32),
    /// Terrible news the player has just told them.
    #[serde(default)]
    pub news: Option<news::Tidings>,
    /// True once the NPC wants to leave (`pamit`), cleared if persuaded to stay.
    #[serde(default)]
    pub reluctant: bool,
    /// Consecutive turns the player forced the NPC to stay past farewell.
    #[serde(default)]
    pub pressed_turns: u8,
    /// Recent manipulation tactics attempted in this conversation.
    #[serde(default)]
    pub recent_tactics: Vec<manipulate::Tactic>,
    /// Conversational momentum built through varied constructive/persuasive turns.
    #[serde(default)]
    pub momentum: f32,
    /// Total breakthrough affection granted so far in this conversation.
    #[serde(default)]
    pub conv_breakthrough: f32,
    /// What made them come up to the player and speak first.
    #[serde(default)]
    pub overture: Option<crate::tie::Overture>,
    /// A step they have asked the player for, until it is answered.
    #[serde(default)]
    pub offer: Option<touch::Touch>,
    /// How the player has carried themselves before somebody above them.
    #[serde(default)]
    pub manners: crate::courtesy::Manners,
    turn: usize,
    recent: Vec<BTreeSet<String>>,
    ingratiating: Vec<bool>,
}

const MAX_LINE: usize = 600;

fn plain_face() -> (perform::Cue, f32) {
    (perform::Cue::Calm, 0.4)
}

fn clip(text: &str, max: usize) -> String {
    let t = text.trim();
    match t.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &t[..i]),
        None => t.to_owned(),
    }
}

/// Whether a line says yes to what was asked.
fn agrees(a: &Analysis) -> bool {
    if a.negated {
        return false;
    }
    const YES: &[&str] = &[
        "ya", "iya", "mau", "boleh", "tentu", "setuju", "siap", "janji", "yes", "sure", "gladly",
        "ayo", "baik", "baiklah", "ok", "oke", "okay", "terima", "kuterima", "pasti",
    ];
    a.has(crate::act::Act::Accept)
        || crate::lang::tokenize(&a.text)
            .iter()
            .any(|t| YES.contains(&t.as_str()))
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
        if society.idx(&player).is_none() {
            return Err("the player is not in the society");
        }
        Self::with(society, npc, player, audience)
    }

    /// The same with anybody in the player's place.
    fn with(
        society: &mut Society,
        npc: &CharacterId,
        player: CharacterId,
        audience: f32,
    ) -> Result<Conversation, &'static str> {
        let i = society.idx(npc).ok_or("no such person")?;
        let pi = society.idx(&player).ok_or("no such person")?;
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
        p.memory.adopt_sayings(&player);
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
        let p = &society.people[i];
        let worn = perform::bearing(&perform::Performer {
            person: p,
            bond: p.bonds.get(&player),
            today: society.date,
            stance: Stance::Engaged,
            passage: &Passage::default(),
        });
        Ok(Conversation {
            manners: Default::default(),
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
            worn,
            news: None,
            reluctant: false,
            pressed_turns: 0,
            recent_tactics: Vec::new(),
            momentum: 0.0,
            conv_breakthrough: 0.0,
            overture: None,
            offer: None,
            turn: 0,
            recent: Vec::new(),
            ingratiating: Vec::new(),
        })
    }

    /// The frozen instructions for the voice.
    pub fn system() -> &'static str {
        brief::system()
    }

    fn scene(&self, society: &Society) -> Scene<'_> {
        Scene {
            seed: self.line_seed(society),
            lines: &self.lines,
            news: self.news.as_ref(),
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
            reluctant: self.reluctant,
            pressed_turns: self.pressed_turns,
            recent_tactics: &self.recent_tactics,
            momentum: self.momentum,
            conv_breakthrough: self.conv_breakthrough,
            manners: self.manners,
        }
    }

    /// The part of the next brief that is known before the player's line. A
    /// voice reads it ahead, so that an answer begins sooner.
    pub fn ahead(&self, society: &Society) -> String {
        match (society.get(&self.npc), society.get(&self.player)) {
            (Some(npc), Some(player)) => brief::ahead(society, self, npc, player),
            _ => String::new(),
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
        let mut analysis = analyze(&text, society.era, self.lang, &npc.name, &names);
        // A yes to what they have asked for: they do it, and it counts.
        if let Some(touch) = self.offer
            && analysis.touch.is_none()
            && agrees(&analysis)
        {
            // They came with it: the flower and the ring are theirs to give.
            analysis.touch = Some(touch::Wish {
                touch,
                giver: Speaker::Npc,
                open: false,
            });
        }
        self.weigh_up(society, npc, player, analysis)
    }

    /// The player reaches out without a word.
    pub fn prepare_touch(&self, society: &Society, wish: touch::Wish) -> Prepared {
        let npc = society.get(&self.npc).expect("conversation partner exists");
        let player = society.get(&self.player).expect("player exists");
        let analysis = Analysis {
            touch: Some(wish),
            gesture: wish.begins(self.lang).to_owned(),
            ..analyze("", society.era, self.lang, &npc.name, &[])
        };
        self.weigh_up(society, npc, player, analysis)
    }

    /// The player bows without a word.
    pub fn prepare_bow(&self, society: &Society) -> Prepared {
        let npc = society.get(&self.npc).expect("conversation partner exists");
        let player = society.get(&self.player).expect("player exists");
        let analysis = Analysis {
            bows: true,
            acts: vec![(crate::act::Act::Greet, 1.0)],
            gesture: self.lang.pick("bows deeply", "membungkuk hormat").to_owned(),
            ..analyze("", society.era, self.lang, &npc.name, &[])
        };
        self.weigh_up(society, npc, player, analysis)
    }

    /// How many slips they still bear, from 0 to 1. `None` if nothing is owed.
    pub fn grace(&self, society: &Society) -> Option<f32> {
        let (npc, player) = (society.get(&self.npc)?, society.get(&self.player)?);
        let bears = society.courtly(npc, player)?;
        Some(crate::courtesy::Courtesy::left(self.manners.slips, bears))
    }

    fn weigh_up(
        &self,
        society: &Society,
        npc: &Person,
        player: &Person,
        analysis: Analysis,
    ) -> Prepared {
        let preview = judge(society, npc, player, &analysis, None, &self.scene(society));
        let who = perform::Performer {
            person: npc,
            bond: npc.bonds.get(&self.player),
            today: society.date,
            stance: preview.stance,
            passage: &Passage::default(),
        };
        let passage = passage::passage(&who, self.worn, &preview, self.line_seed(society));
        let moment = brief::moment(society, self, npc, player, &analysis, &preview, &passage);
        Prepared {
            analysis,
            preview,
            passage,
            moment,
            group_fallback: None,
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
            analysis,
            preview,
            passage,
            group_fallback,
            ..
        } = prepared;
        let reading = spoken.as_ref().and_then(|s| s.reading.clone());
        let judgement = match &reading {
            Some(r) => {
                let npc = society.get(&self.npc).expect("conversation partner exists");
                let player = society.get(&self.player).expect("player exists");
                let mut again = judge(
                    society,
                    npc,
                    player,
                    &analysis,
                    Some(r),
                    &self.scene(society),
                );
                // What the voice was told they do as they speak, they do.
                if !again.stance.is_hostile() {
                    again.touch = preview.touch;
                }
                again
            }
            None => preview,
        };
        let changes = self.apply(society, &analysis, &judgement);
        let favours = self.settle(society, &analysis, &judgement);
        let day = society.day;
        let mut stance = judgement.stance;
        if let Some((fb_stance, _)) = &group_fallback
            && *fb_stance == Stance::Hurt
            && !matches!(
                stance,
                Stance::Hurt | Stance::Angry | Stance::Offended | Stance::Confronting
            )
        {
            stance = Stance::Hurt;
        }
        // The voice's words and the faces it wrote in them, unless it said nothing.
        let said = spoken
            .as_ref()
            .map(|s| {
                let mut raw = clip(&s.reply, MAX_LINE);
                if self.hushed(stance, &passage) {
                    raw = reply::unasking(&raw, false);
                }
                // The voice does not always say that they are going.
                if judgement.ends
                    && let (Some(npc), Some(player)) =
                        (society.get(&self.npc), society.get(&self.player))
                    && !raw.trim().is_empty()
                {
                    let addr = reply::address(society, npc, player, analysis.lang);
                    let seed = self.line_seed(society);
                    if let Some(bye) = reply::goodbye(&raw, &addr, analysis.lang, seed) {
                        raw = format!("{} {bye}", raw.trim_end());
                    }
                }
                (
                    self.perform(society, stance, &passage, &raw, false),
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
                    None => match group_fallback {
                        Some((_, fb_raw)) => (fb_raw, String::new()),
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
                    },
                };
                (
                    self.perform(society, stance, &passage, &text, false),
                    gesture,
                )
            }
        };
        let reply = performance.text();
        if gesture.is_empty() && !performance.asides.is_empty() {
            gesture = clip(&performance.asides.join("; "), 160);
        }
        // Develop persistent topic threads and rotate recent conversation themes
        // using BOTH the player's line and the NPC's reply so neutral/creative
        // talks become durable memory for future conversations.
        // Hostile insults stay in `memory.said` / `hearsay` rather than topics.
        if let Some(i) = society.idx(&self.npc) {
            let is_player = society.player.as_ref() == Some(&self.player);
            let partner_name = player_name(society, &self.player);
            let topical = society.without_names(&analysis.tokens);
            let p = &mut society.people[i];
            // Small talk among the villagers is not worth telling others.
            if is_player
                && !analysis.shrugs
                && !judgement.stance.is_hostile()
                && judgement.felt() > -0.35
                && let Some((label, depth)) = p.memory.develop_topic(
                    &self.player,
                    day,
                    &analysis.text,
                    &topical,
                    &reply,
                    is_player,
                )
            {
                p.memory.note_theme(&format!("topic:{label}"));
                if is_player && (depth == 1 || depth == 2) {
                    p.think(
                        day,
                        format!("{partner_name} and I talked about {label}."),
                        format!("Aku dan {partner_name} berbincang soal {label}."),
                    );
                }
            }
            if crate::memory::mentions_children(&analysis.text)
                || crate::memory::mentions_children(&reply)
            {
                p.memory.note_theme("children");
            }
            if analysis.topics.contains(&lexicon::Topic::Family) {
                p.memory.note_theme("family");
            }
            if analysis.topics.contains(&lexicon::Topic::Work) {
                p.memory.note_theme("work");
            }
            if analysis.topics.contains(&lexicon::Topic::Weather) {
                p.memory.note_theme("weather");
            }
        }
        self.lang = analysis.lang;
        self.lines.push(Line {
            speaker: Speaker::Player,
            text: analysis.text.clone(),
            gesture: analysis.gesture.clone(),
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
        if let Some(c) = &judgement.court {
            self.manners = c.after(self.manners, self.turn);
        }
        self.turn += 1;
        self.conv_breakthrough += judgement.breakthrough;
        if let Some(m) = &judgement.manipulation {
            self.recent_tactics.push(m.tactic);
            if self.recent_tactics.len() > 6 {
                self.recent_tactics.remove(0);
            }
            match m.outcome {
                manipulate::ManipulationOutcome::Worked => {
                    self.momentum = (self.momentum + 0.35).min(1.5);
                }
                manipulate::ManipulationOutcome::Shaken => {
                    self.momentum = (self.momentum + 0.12).min(1.5);
                }
                manipulate::ManipulationOutcome::Backfired => {
                    self.momentum = (self.momentum - 0.50).max(0.0);
                }
            }
        } else if judgement.repeated || judgement.stance.is_hostile() {
            self.momentum = (self.momentum - 0.30).max(0.0);
        } else if judgement.breakthrough > 0.01 || judgement.affection > 0.01 {
            self.momentum = (self.momentum + 0.28).min(1.5);
        } else {
            self.momentum = (self.momentum - 0.05).max(0.0);
        }
        // The feeling that stays is the one the next line finds.
        self.worn = passage
            .last()
            .map(|f| (f.cue, f.strength))
            .or_else(|| performance.last_face())
            .unwrap_or(self.worn);
        self.ended = judgement.ends;
        match judgement.pressing {
            Some(PressOutcome::Persuaded) => {
                self.reluctant = false;
                self.pressed_turns = 0;
                self.patience = self.patience.max(3.0);
            }
            Some(PressOutcome::Forced) => {
                self.reluctant = true;
                self.pressed_turns = self.pressed_turns.saturating_add(1);
            }
            Some(PressOutcome::Attempted) => {
                self.reluctant = true;
                self.patience = self.patience.max(1.0);
            }
            None => {
                self.pressed_turns = 0;
                if judgement.ends && !judgement.news.as_ref().is_some_and(|n| n.leaves()) {
                    self.reluctant = true;
                }
            }
        }
        // Held without a word they are still where the news left them.
        if judgement.news.is_some() || !analysis.text.is_empty() {
            self.news = judgement.news.clone();
        }
        let body: Vec<BodyBeat> = spoken
            .as_ref()
            .filter(|_| voiced)
            .map(|s| s.body.iter().take(3).cloned().map(BodyBeat::clamped).collect())
            .unwrap_or_default();
        Outcome {
            reply,
            gesture,
            stance: judgement.stance,
            touch: judgement.touch,
            ended: judgement.ends,
            pressing: judgement.pressing,
            judgement,
            changes,
            voiced,
            favours,
            performance,
            body,
        }
    }

    /// The seed for the choices made about this line: the same while it is
    /// being said and when it is committed.
    fn line_seed(&self, society: &Society) -> u64 {
        society.seed ^ hash_str(&self.npc.0) ^ (self.turn as u64).wrapping_mul(0x9E37_79B9)
    }

    /// How the listener says `raw`, a reply that may still be arriving from
    /// the voice (`open`): its words, the faces in them and where they stop.
    /// `passage` are the feelings it is said with.
    /// What has arrived is planned the same way when the rest comes.
    pub fn perform(
        &self,
        society: &Society,
        stance: Stance,
        passage: &Passage,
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
            passage,
        };
        let raw = &self.freshly(raw, open);
        // What is still being said is the voice's; the whole of it went
        // through the same in [`Conversation::commit`].
        let raw = &if open && self.hushed(stance, passage) {
            reply::unasking(raw, true)
        } else {
            raw.clone()
        };
        perform::plan(&who, raw, self.line_seed(society) ^ 0x5CE4_E5EE, open)
    }

    /// Whether they ask nothing now: they did so just before, the other one
    /// has nothing to say to it, or they are going. A talk is no interview,
    /// and a small voice does not keep to that by itself. In a quarrel, or
    /// where somebody needs help, people do ask again.
    fn hushed(&self, stance: Stance, passage: &Passage) -> bool {
        let presses = stance.is_hostile()
            || matches!(
                stance,
                Stance::Suspicious | Stance::Shaken | Stance::Caring | Stance::Afraid
            );
        if passage.hurry || presses {
            return false;
        }
        let last = |who: fn(&Speaker) -> bool| self.lines.iter().rev().find(|l| who(&l.speaker));
        stance == Stance::Leaving
            || last(|s| *s == Speaker::Npc).is_some_and(|l| reply::asks(&l.text))
            || last(|s| *s != Speaker::Npc).is_some_and(|l| analyze::shrugs(&l.text))
    }

    /// A small voice begins every reply with the same little word. Nobody
    /// talks like that, so it is left out.
    fn freshly(&self, raw: &str, open: bool) -> String {
        const LITTLE: &[&str] = &["maka", "jadi", "nah", "lalu", "so", "then", "well"];
        // Behind the faces it begins with.
        let mut at = 0;
        loop {
            let rest = &raw[at..];
            let skipped = rest.len() - rest.trim_start().len();
            at += skipped;
            match (raw[at..].starts_with('['), raw[at..].find(']')) {
                (true, Some(end)) => at += end + 1,
                (true, None) => return raw.to_owned(),
                _ => break,
            }
        }
        let rest = &raw[at..];
        let len = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());
        let word = rest[..len].to_lowercase();
        if open && len == rest.len() && !word.is_empty() {
            // It may still become one of them.
            let may = LITTLE.iter().any(|w| w.starts_with(&word));
            return raw[..if may { at } else { raw.len() }].to_owned();
        }
        let last = self.lines.iter().rev().find(|l| l.speaker == Speaker::Npc);
        let again = last.is_some_and(|l| {
            crate::lang::tokenize(&l.text).first().is_some_and(|w| *w == word)
        });
        if !LITTLE.contains(&word.as_str()) || !(again || word == "maka") {
            return raw.to_owned();
        }
        let after = rest[len..].trim_start_matches([',', ' ']);
        let mut left = after.chars();
        match left.next() {
            Some(c) if c.is_alphabetic() => {
                format!("{}{}{}", &raw[..at], c.to_uppercase(), left.as_str())
            }
            Some(_) => format!("{}{after}", &raw[..at]),
            None => raw[..at].to_owned(),
        }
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

    /// They have come over for this.
    pub fn comes_for(&mut self, overture: crate::tie::Overture) {
        self.overture = Some(overture);
        self.offer = match overture {
            crate::tie::Overture::Asks(touch) => Some(touch),
            _ => None,
        };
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

    /// What the player is said to have said, or lied about, that they have
    /// come to ask them about, when it is not a favour that brings them.
    fn accuses<'a>(&self, society: &'a Society) -> Option<&'a Hearsay> {
        let npc = society.get(&self.npc).filter(|_| self.favour.is_none())?;
        among::wonders(society, npc, &self.player)
    }

    /// The attitude they speak first with.
    pub fn opens(&self, society: &Society) -> Stance {
        let Some(npc) = society.get(&self.npc) else {
            return Stance::Polite;
        };
        if let Some(o) = self.overture {
            return o.stance();
        }
        if let Some(h) = self.accuses(society) {
            return among::attitude(npc, h);
        }
        let kin = npc
            .bonds
            .get(&self.player)
            .is_some_and(|b| b.kin.is_some() || b.romance == Romance::Married);
        self.favour
            .and_then(|id| crate::favour::get(society, id))
            .map_or(Stance::Polite, |f| f.plea.stance(kin))
    }

    /// The listener speaks first, to ask for the favour or about what they
    /// have heard: the voice's words, or the mind's own when the voice is
    /// silent.
    pub fn open(&mut self, society: &mut Society, spoken: Option<Spoken>) -> Outcome {
        let plea = self
            .favour
            .and_then(|id| crate::favour::get(society, id))
            .map(|f| f.plea.clone());
        let overture = self.overture;
        let asks = self
            .accuses(society)
            .filter(|_| overture.is_none())
            .cloned();
        let npc = society.get(&self.npc).expect("conversation partner exists");
        let player = society.get(&self.player).expect("player exists");
        let stance = self.opens(society);
        let said = spoken
            .as_ref()
            .map(|s| {
                let raw = clip(&s.reply, MAX_LINE);
                (
                    self.perform(society, stance, &Passage::default(), &raw, false),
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
                    None if overture.is_some() => {
                        let addr = reply::address(society, npc, player, self.lang);
                        let seed = self.line_seed(society);
                        let line = overture.map_or("", |o| o.line(self.lang, seed));
                        (line.replace("{a}", &addr), String::new())
                    }
                    None => {
                        let addr = reply::address(society, npc, player, self.lang);
                        let seed = self.line_seed(society);
                        let text = asks.as_ref().map_or_else(
                            || addr.clone(),
                            |h| {
                                let from = society.name_of(&h.from);
                                among::asks(h, npc, &from, &addr, self.lang, seed)
                            },
                        );
                        (text, String::new())
                    }
                };
                (
                    self.perform(society, stance, &Passage::default(), &text, false),
                    gesture,
                )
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
        if let (Some(h), Some(npc)) = (&asks, society.get_mut(&self.npc)) {
            npc.memory.asked(h);
        }
        let body: Vec<BodyBeat> = spoken
            .as_ref()
            .filter(|_| voiced)
            .map(|s| s.body.iter().take(3).cloned().map(BodyBeat::clamped).collect())
            .unwrap_or_default();
        Outcome {
            reply,
            gesture,
            stance,
            judgement: Judgement {
                court: None,
                acts: match &asks {
                    Some(_) => vec![Act::Ask],
                    None => vec![Act::Greet, Act::Request],
                },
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
                touch: None,
                recalled: None,
                asks,
                news: None,
                pressing: None,
                breakthrough: 0.0,
                familiarity: 0.0,
                manipulation: None,
            },
            changes: Changes::default(),
            ended: false,
            pressing: None,
            voiced,
            favours: Vec::new(),
            performance,
            touch: None,
            body,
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
            if j.breakthrough > 0.0 {
                let damp = 1.0 - b.affection.max(0.0) * 0.45;
                b.affection = (b.affection + j.breakthrough * damp).clamp(-1.0, 1.0);
            }
            if j.familiarity > 0.0 {
                push(&mut b.familiarity, j.familiarity, 0.0, 1.0);
            }
            push(&mut b.respect, j.respect, -1.0, 1.0);
            if j.trust > 0.0 {
                b.reliable(j.trust * 0.5);
            } else if j.trust < 0.0 {
                b.betrayed(-j.trust * 0.3, &rules);
            }
            push(&mut b.fear, j.fear, 0.0, 1.0);
            if j.resentment < 0.0 {
                let ease = 0.55 + 0.45 * b.resentment;
                b.resentment = (b.resentment + j.resentment * ease).clamp(0.0, 1.0);
            } else {
                push(&mut b.resentment, j.resentment, 0.0, 1.0);
            }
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
                Stance::Hurt => {
                    p.affect.feel(Emotion::Sadness, 0.12 + 0.25 * a.wound);
                    p.affect.feel(Emotion::Anger, 0.05);
                }
                Stance::Afraid => p.affect.feel(Emotion::Fear, 0.25),
                Stance::Moved => p.affect.feel(Emotion::Gratitude, 0.2),
                Stance::Pleased | Stance::Warm | Stance::Engaged => {
                    p.affect.feel(Emotion::Joy, 0.04)
                }
                Stance::Flustered => p.affect.feel(Emotion::Love, 0.05),
                _ => {}
            }
            if let Some(m) = &j.manipulation {
                match (m.tactic, m.outcome) {
                    (
                        manipulate::Tactic::GuiltTrip,
                        manipulate::ManipulationOutcome::Worked,
                    )
                    | (
                        manipulate::Tactic::BlameShift,
                        manipulate::ManipulationOutcome::Worked,
                    ) => {
                        p.affect.feel(Emotion::Shame, 0.22);
                        p.affect.calm(Emotion::Anger, 0.65);
                    }
                    (manipulate::Tactic::Gaslight, manipulate::ManipulationOutcome::Worked) => {
                        p.affect.calm(Emotion::Anger, 0.60);
                        p.affect.feel(Emotion::Fear, 0.08);
                    }
                    (manipulate::Tactic::LoveBomb, manipulate::ManipulationOutcome::Worked) => {
                        p.affect.feel(Emotion::Love, 0.22);
                        p.affect.feel(Emotion::Joy, 0.14);
                        p.affect.calm(Emotion::Anger, 0.70);
                    }
                    (
                        manipulate::Tactic::Intimidate,
                        manipulate::ManipulationOutcome::Worked,
                    ) => {
                        p.affect.feel(Emotion::Fear, 0.28);
                    }
                    (_, manipulate::ManipulationOutcome::Backfired) => {
                        p.bond(&player).sincerity *= 0.80;
                        p.affect.feel(Emotion::Anger, 0.22);
                    }
                    _ => {}
                }
            }
            if !j.stance.is_hostile() {
                p.needs.add(Need::Belonging, 0.03);
            }
            if j.acts.contains(&Act::Compliment) && j.sincerity > 0.5 {
                p.needs.add(Need::Esteem, 0.04);
            }
        }
        if let Some(t) = &j.touch {
            touch::felt(&mut society.people[i], t);
        }
        if let Some(h) = &j.asks {
            society.people[i].memory.asked(h);
        }
        let words = if a.text.is_empty() {
            &a.gesture
        } else {
            &a.text
        };
        if let Some(t) = &j.news {
            news::felt(society, i, &player, &clip(words, 160), t);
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
                        &clip(words, 120),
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
                Effect::Tie(tie) => crate::tie::bind(society, &self.npc, &player, *tie),
                Effect::Romance(r) => {
                    society.people[i].bond(&player).romance = *r;
                    if matches!(r, Romance::Courting | Romance::Betrothed) {
                        if let Some(pi) = society.idx(&player) {
                            society.people[pi].bond(&self.npc).romance = *r;
                        }
                    }
                }
                // Everything is remembered below; this goes deeper.
                Effect::Memorable => {}
                Effect::Doing(activity) => {
                    let p = &mut society.people[i];
                    p.doing = *activity;
                    if let Some(place) = situation::place_for(p, *activity) {
                        p.place = place;
                    }
                }
                Effect::Obligation(delta) => {
                    let p = &mut society.people[i];
                    push(&mut p.bond(&player).obligation, *delta, -1.0, 1.0);
                }
                Effect::GrievanceShift {
                    intensity,
                    certainty,
                    excuse,
                } => {
                    let name = player_name(society, &player);
                    let p = &mut society.people[i];
                    if let Some(g) = p
                        .grievances
                        .iter_mut()
                        .find(|g| g.against == player && g.open())
                        && crate::conscience::manipulate_grievance(g, *intensity, *certainty, *excuse)
                    {
                        p.think(
                            day,
                            format!("Maybe I should let go of my anger toward {name}."),
                            format!("Mungkin aku harus melepaskan amarahku pada {name}."),
                        );
                    }
                }
                Effect::PoisonBond { target, amount } => {
                    let target_name = player_name(society, target);
                    let p = &mut society.people[i];
                    let tb = p.bond(target);
                    push(&mut tb.affection, -amount, -1.0, 1.0);
                    push(&mut tb.resentment, amount * 0.8, 0.0, 1.0);
                    tb.betrayed(amount * 4.0, &rules);
                    p.think(
                        day,
                        format!("I am starting to doubt {target_name}."),
                        format!("Aku mulai meragukan {target_name}."),
                    );
                }
                Effect::Forgiven => {
                    let p = &mut society.people[i];
                    p.affect.calm(Emotion::Anger, 0.65);
                    p.affect.calm(Emotion::Sadness, 0.65);
                    if let Some(said) = p.memory.said.get_mut(&player) {
                        for s in said.iter_mut().filter(|s| s.felt < 0.0) {
                            s.live *= 0.35;
                        }
                    }
                }
                Effect::Complied | Effect::Refused | Effect::Persuaded => {}
            }
        }
        self.remember(society, i, a, j);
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

    /// Every line stays with the one it was said to.
    fn remember(&self, society: &mut Society, i: usize, a: &Analysis, j: &Judgement) {
        let day = society.day;
        let rules = society.rules.words.clone();
        let felt = j.felt();
        let mut live = if felt.abs() >= rules.echo_from {
            felt.abs()
        } else {
            0.0
        };
        if j.effects.contains(&Effect::Memorable) {
            live = live.max(0.2);
        }
        let own = society.player.as_ref() == Some(&self.player);
        let budget = society.rules.among.keep_lines;
        let p = &mut society.people[i];
        let touch = j.touch.map(|t| t.wish.touch);
        let denied = j.touch.is_some_and(|t| !t.accepted());
        // Somebody who is believed again takes the edge off what they said.
        if matches!(j.stance, Stance::Softening | Stance::Moved)
            && let Some(said) = p.memory.said.get_mut(&self.player)
        {
            for s in said.iter_mut().filter(|s| s.felt < 0.0) {
                s.live *= 0.6;
            }
        }
        let today = p
            .memory
            .said_by(&self.player)
            .iter()
            .rev()
            .take_while(|s| s.day == day)
            .count();
        let times = p.memory.hear(
            &self.player,
            Said {
                day,
                first: None,
                times: 1,
                words: a.text.clone(),
                act: j.acts.first().copied().unwrap_or(Act::SmallTalk),
                stance: j.stance,
                felt,
                live,
                touch,
                denied,
                told: Vec::new(),
            },
        );
        // Only the player is remembered word for word for good.
        if !own {
            p.memory.keep_lines(&self.player, budget);
        }
        if times == 1 && today < 12 {
            let b = p.bond(&self.player);
            push(&mut b.familiarity, rules.familiar, 0.0, 1.0);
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
