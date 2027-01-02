//! Talking with a resident. Enter beside someone opens the conversation and
//! the world stands still: no simulation tick, and in the window the virtual
//! clock pauses, so rain hangs in the air and leaves stop moving. The two
//! speakers keep breathing and blinking on real time.
//!
//! The village mind (chronicles_mind) reads and judges every line and keeps
//! what it changes. The local voice (chronicles_voice, `tools/llm`) only
//! words the reply, on its own thread; when it is missing, slow or broken
//! the mind's own reply stands in, so a conversation never hangs.
//!
//! Each person takes their own time. Before answering they think for as long
//! as their wits need (`chronicles_mind::wits`): ordinary people within two
//! seconds, the slow longer but never past five. Then they speak the reply
//! as the voice writes it, at their own pace, while the voice is still
//! reading the line for the mind.
//!
//! Every reply is performed (`chronicles_mind::dialogue::perform`): it is
//! said with faces that change as it goes, and it stops where the person
//! thinks, laughs or sighs before going on. Each face is the person's own
//! (`style`): drawn from the seed they have for it (`seeds`), unlike anyone
//! else's, and changed with that seed in the character studio. The same seed
//! decides what the whole body does with the feeling (`bearing`), and `stage`
//! puts it all in front of the camera.
//!
//! A line that moves them passes over them before and while they answer
//! (`chronicles_mind::dialogue::passage`): the smile of a moment ago has not
//! dropped yet when they start, anger rises, and tears come in the middle of
//! the words. What was strong stays a while afterwards and ebbs away.
//!
//! Two who talk can also touch: `together` lets them shake hands, embrace,
//! kiss, walk hand in hand or carry each other, when the mind of the one
//! who is asked lets it happen. It is asked for in words or with Tab.
//!
//! Residents talk with each other in the same way while the world goes on
//! (`chat`), and what the player said to one of them may be what they talk
//! about.
use super::*;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use chronicles_mind::dialogue::among;
use chronicles_mind::dialogue::news::{Tidings, What};
use chronicles_mind::dialogue::passage::{self, Feeling, Passage};
use chronicles_mind::dialogue::perform::{self, Cue, Mark, Performance, Performer, Piece};
use chronicles_mind::dialogue::touch::{Answer, Refusal, Touch, Welcome, Wish};
use chronicles_mind::dialogue::{Conversation, Outcome, Prepared, Speaker, Spoken, Stance, brief};
use chronicles_mind::lang::Lang;
use chronicles_mind::rand::hash_str;
use chronicles_mind::wits;
use chronicles_voice::{Partial, Ticket, Voice, VoiceError};
use figure::face::{Expression, Tongue};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(crate) mod ailing;
mod aim;
mod airs;
mod alarm;
pub(crate) mod bandits;
mod bearing;
pub(crate) mod blade;
mod booth;
pub(crate) mod brood;
mod cards;
pub(crate) mod cell;
mod cries;
mod foresee;
mod gift;
pub(crate) mod guard;
mod recruit;
mod chat;
pub(crate) mod cinematic;
pub(crate) mod duel;
mod hail;
mod healer;
pub(crate) mod hire;
pub(crate) mod look;
mod lineage;
mod mood;
mod performance;
mod preview;
mod quick;
mod regard;
mod seeds;
mod stage;
mod style;
mod tie;
mod together;
pub(crate) mod voice;
pub(super) use bearing::{Hairdo, habit};
pub(super) use booth::{Booth, Tone, Voices};
pub(super) use look::{Cut, FACES, Scene};
pub(super) use preview::Preview;
pub(super) use preview::TonguePreview;
mod reel;
pub(super) use reel::{RATE as REEL, Scenes};
mod trailer;
pub(super) use trailer::{bare, Trailer, films, place as film_place, window as film_window};
pub(super) use seeds::{Given, SEEDS, Seeds, natural};
pub(super) use style::{Persona, another, blend, replay};
pub(super) use guard::wanted as guarded;
pub(super) use tie::{unwed_all, wanted as unwed};
pub(super) use together::{Pair, Role, Together, footing};
pub(super) use voice::Engine;

/// How near, in metres, someone must stand to be spoken to.
pub(crate) const REACH: f32 = 2.2;
/// Seconds to wait for the first words once the local voice has the line,
/// before the mind answers alone.
const HEARING: f32 = 6.;
/// Seconds somebody waits for a voice that is still being loaded.
const LOADS: f32 = 1.2;
/// The longest somebody thinks once the voice has their first words. Making
/// the sound of them takes a few tenths of a second more.
const LIVE: f32 = 0.3;
/// Seconds to wait for the whole answer, the model's loading included.
const PATIENCE: f32 = 75.;
/// Seconds to wait for trailing JSON metadata after the reply text finished and speech ended.
const TRAILING_GRACE: f32 = 1.6;
/// The longest line the player may type.
const LONGEST: usize = 240;
/// Seconds a finished conversation lingers before the scene lets go.
const LINGER: f32 = 3.2;
/// Seconds in which somebody who has said goodbye may still be held back.
const STAYS: f32 = 7.;
/// Seconds what is left of a strong feeling shows once it has ebbed.
const EBBING: f32 = 12.;

/// A key pressed while the conversation has the keyboard.
#[derive(Clone, Debug, PartialEq)]
enum Typed {
    Text(String),
    Back {
        word: bool,
    },
    Send,
    Leave,
    Debug,
    /// Shows what can be done without a word, or hides it.
    Reach,
    /// Cycle which participant receives physical touch in a group talk.
    TargetCycle(isize),
    /// One of those things, by its place in the row.
    Touch(usize),
    /// Ask about work, or take what lies on the board.
    Work,
    Hire(usize),
    /// Say one of the lines that lie there to choose from.
    Quick(usize),
    /// Ask for the next step of what the two are to each other, or say yes to
    /// the one they have asked for.
    Step,
    /// In a world to try things out: they are ready for it at once.
    Ripen,
    /// Bow to somebody who rules.
    Bow,
    /// Show who they come from, or put it away.
    Tree,
    /// Direct hostile physical action (`8` slap, `9` punch).
    Hostile(HostileAction),
    /// Select a participant arc on the left side of the dialogue capsule.
    PickParticipant(usize),
    /// The left button of the mouse, wherever the pointer is.
    Click,
    /// Open or close the blade target menu mid-conversation (`Y` or button).
    BladeToggle(Option<char>),
    /// Move the blade target highlight (`Up` / `Down`).
    BladeMove(isize),
    /// Commit a blade strike on target slot `0..PLACES.len()`.
    BladePick(usize),
    /// Close the blade target menu without striking (`Esc` or `Y`).
    BladeCancel,
    /// Abort the blade menu and type the pending `'y'` + next text into chat.
    BladeAbortWithText(String),
}

/// Hostile physical actions offered inside the Enemy section of the action menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HostileAction {
    Slap,
    Punch,
    /// It is over between the two.
    Part,
}

/// What the player can do without a word, as the action menu that Tab opens has it.
const TOUCHES: [(&str, Touch); 16] = [
    ("Jabat tangan", Touch::Handshake),
    ("Salim", Touch::Salim),
    ("Peluk", Touch::Hug),
    ("Cium", Touch::KissCheek),
    ("Gandeng tangan", Touch::HandInHand),
    ("Gendong", Touch::Carry),
    ("Cium mesra", Touch::KissLips),
    ("Cium kening", Touch::KissBrow),
    ("Adu dahi", Touch::Foreheads),
    ("Dansa", Touch::Dance),
    // The steps from one thing to the next.
    ("Ajak berteman", Touch::HighFive),
    ("Janji sahabat", Touch::Pinky),
    ("Beri bunga", Touch::Flower),
    ("Nyatakan cinta", Touch::Avow),
    ("Lamar", Touch::Ring),
    ("Menikah", Touch::Vows),
];
/// So many of them have a key of their own with their number on it.
const KEYED: usize = 7;

/// When two who agree on a touch come to it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    /// As soon as it has been heard.
    Heard,
    /// So many seconds after the reply has begun, or after its last word.
    Begun(f32),
    Said(f32),
}

/// A touch that is settled and waits for its moment.
#[derive(Clone, Copy, Debug)]
struct Meant {
    answer: Answer,
    when: When,
    waited: f32,
    /// The player asked first, and waits for a yes.
    asks: bool,
    /// Executed despite refusal, triggering active struggle/resistance.
    resisted: bool,
    /// True when the initiator is strong enough to overpower & carry.
    can_overpower: bool,
}

impl Meant {
    fn new(answer: Answer, asks: bool, resisted: bool, can_overpower: bool) -> Self {
        let own = answer.by == Speaker::Npc;
        let when = if resisted {
            When::Heard
        } else {
            match answer.wish.touch {
                // The words before it are half of it.
                Touch::KissLips => When::Said(0.25),
                t if t.lasts() => When::Said(0.8),
                Touch::KissCheek | Touch::KissBrow if own => When::Said(0.15),
                Touch::Avow | Touch::Vows => When::Begun(0.5),
                Touch::Dance | Touch::Foreheads => When::Said(0.2),
                _ if own => When::Begun(0.4),
                _ => When::Heard,
            }
        };
        Self {
            answer,
            when,
            waited: 0.,
            asks,
            resisted,
            can_overpower,
        }
    }
}

/// How somebody shrinks from a touch they do not want.
fn recoil(a: &Answer) -> Option<bearing::Gesture> {
    use bearing::Gesture;
    let Welcome::Refused(why) = a.welcome else {
        return None;
    };
    if !a.wish.touch.grabs() {
        // Nobody has been taken hold of: it was only an offer.
        return None;
    }
    let near = !matches!(
        a.wish.touch,
        Touch::Handshake | Touch::Salim | Touch::HandInHand
    );
    match why {
        Refusal::Afraid => Some(Gesture::BackAway),
        Refusal::Later | Refusal::Heavy | Refusal::Enough => None,
        _ if a.forced() => Some(Gesture::AlmostSlap),
        Refusal::Sore => Some(Gesture::TurnAway),
        _ if near => Some(Gesture::WardOff),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    pub npc: bool,
    pub text: String,
    pub gesture: String,
    /// Letters revealed so far.
    pub shown: f32,
    /// The faces and pauses of a reply, each at the letter it comes before.
    marks: Vec<(usize, Mark)>,
    /// The pause being held: before which letter, and for how long so far.
    held: Option<(usize, f32)>,
    /// How much pain the voice has to get past, 1 for a fresh wound.
    pub strain: f32,
    /// Word-anchored body-language beats emitted by the conversation LLM.
    pub body: Vec<chronicles_mind::dialogue::BodyBeat>,
}

impl Entry {
    /// A line said plainly and at once, as the player's are.
    fn said(text: String) -> Self {
        Self {
            npc: false,
            shown: text.chars().count() as f32,
            text,
            gesture: String::new(),
            marks: Vec::new(),
            held: None,
            strain: 0.,
            body: Vec::new(),
        }
    }

    /// A reply as it is performed, from its first letter.
    fn performed(performance: &Performance, gesture: String) -> Self {
        let (text, marks) = plain_marked(performance);
        Self {
            npc: true,
            text,
            gesture,
            shown: 0.,
            marks,
            held: None,
            strain: 0.,
            body: Vec::new(),
        }
    }

    fn letters(&self) -> f32 {
        self.text.chars().count() as f32
    }

    /// Blend between neighbouring letter centres. Round slightly ahead
    /// of the jaw and hold contact on m, b and p. Never anticipate through
    /// a performance pause or the end of a streamed line.
    fn articulation(&self, shown: f32) -> (f32, f32) {
        let at = shown as usize;
        let second = shown.fract() >= 0.5;
        let right = at + usize::from(second);
        let mut chars = self.text.chars().skip(right.saturating_sub(1));
        let mut a = if right == 0 { None } else { chars.next() };
        let mut b = chars.next();
        if self.pause_at(right) > 0. {
            if second {
                b = None;
            } else {
                a = None;
            }
        }
        let shape = |c: Option<char>| {
            let Some(c) = c else { return Vec2::ZERO };
            let round = match c.to_ascii_lowercase() {
                'u' | 'w' => 1.,
                'o' => 0.78,
                'i' | 'y' => -0.85,
                'e' => -0.5,
                _ => 0.,
            };
            Vec2::new(mood::viseme(c), round)
        };
        let t = shown + 0.5 - right as f32;
        let t = if a.is_none() {
            (t - 0.5) * 2.
        } else if b.is_none() {
            t * 2.
        } else {
            t
        };
        let (a, b) = (shape(a), shape(b));
        let ease = |x: f32| {
            let x = x.clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let jaw = if b.x == 0. {
            ease(t / 0.68)
        } else if a.x == 0. {
            ease((t - 0.20) / 0.80)
        } else {
            ease(t)
        };
        let round = ease(t + 0.52 * t * (1. - t));
        (a.x + (b.x - a.x) * jaw, a.y + (b.y - a.y) * round)
    }

    pub fn done(&self) -> bool {
        self.shown as usize >= self.text.chars().count()
    }

    /// The part already spoken.
    pub fn spoken(&self) -> String {
        self.text.chars().take(self.shown as usize).collect()
    }

    /// The rest of the word being spoken: a word that will not fit on its
    /// row begins on the next one, instead of moving there halfway.
    pub fn coming(&self) -> String {
        let rest = self.text.chars().skip(self.shown as usize);
        rest.take_while(|c| !c.is_whitespace()).collect()
    }

    /// Seconds of silence before the letter at `at`.
    fn pause_at(&self, at: usize) -> f32 {
        self.marks
            .iter()
            .filter(|(i, _)| *i == at)
            .map(|(_, m)| m.pause)
            .sum()
    }

    /// Seconds still to be held before the letter at `at`.
    fn due(&self, at: usize) -> f32 {
        let used = self.held.filter(|h| h.0 == at).map_or(0., |h| h.1);
        self.pause_at(at) - used
    }

    /// Say `dt` seconds more of the reply at `pace` letters a second,
    /// holding still at each pause for as long as it lasts.
    fn advance(&mut self, pace: f32, mut dt: f32) {
        let pace = pace.max(1.);
        let end = self.letters();
        while dt > 0. && self.shown < end {
            if self.shown.fract() == 0. {
                let at = self.shown as usize;
                let due = self.due(at);
                if due > 1e-4 {
                    let step = due.min(dt);
                    let used = self.pause_at(at) - due;
                    self.held = Some((at, used + step));
                    dt -= step;
                    continue;
                }
            }
            let next = self
                .marks
                .iter()
                .filter(|(i, m)| m.pause > 0. && *i as f32 > self.shown)
                .map(|(i, _)| *i as f32)
                .fold(end, f32::min);
            let room = (next - self.shown) / pace;
            if room <= dt {
                self.shown = next;
                dt -= room;
            } else {
                self.shown += pace * dt;
                dt = 0.;
            }
        }
    }

    /// Hear the rest at once.
    fn finish(&mut self) {
        self.shown = self.letters();
    }

    /// The pause the words wait on now, if any: a thought before any other.
    fn holding(&self) -> Option<&Mark> {
        if self.shown.fract() != 0. || self.done() || self.due(self.shown as usize) <= 1e-4 {
            return None;
        }
        let at = self.shown as usize;
        self.marks
            .iter()
            .filter(|(i, m)| *i == at && m.pause > 0.)
            .map(|(_, m)| m)
            .max_by_key(|m| m.cue == Cue::Think)
    }

    /// The face the words are said with now, and the letter it came at:
    /// the last one reached. Thoughts, nods and shakes pass; faces stay.
    fn face(&self) -> Option<(usize, Mark)> {
        self.marks
            .iter()
            .rfind(|(i, m)| *i as f32 <= self.shown && !m.cue.passing())
            .copied()
    }

    /// The last nod or shake reached, and the letter it came at.
    fn gesture(&self) -> Option<(usize, Mark)> {
        self.marks
            .iter()
            .rfind(|(i, m)| *i as f32 <= self.shown && m.cue.gesture())
            .copied()
    }
}

/// A face the listener shows: which, how strongly, which showing of it,
/// and, for a thought, the face it is thought with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Act {
    pub cue: Cue,
    pub strength: f32,
    pub variant: u64,
    pub tint: Option<(Cue, f32)>,
}

impl Act {
    fn plain(cue: Cue, strength: f32, variant: u64) -> Self {
        Self {
            cue,
            strength,
            variant,
            tint: None,
        }
    }

    /// The same face, however strongly it shows.
    fn same(&self, other: &Act) -> bool {
        self.cue == other.cue
            && self.variant == other.variant
            && self.tint.map(|t| t.0) == other.tint.map(|t| t.0)
    }
}

/// A change in how the listener regards the player, shown for a moment.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Chip {
    pub label: &'static str,
    pub up: bool,
    pub age: f32,
}

/// What the listener is about to say.
enum Turn {
    /// An answer to the player's line.
    Reply(Box<Prepared>),
    /// Their own first line, asking for what they came over for.
    Opening { moment: String, stance: Stance },
}

impl Turn {
    /// The volatile brief for the voice.
    fn moment(&self) -> &str {
        match self {
            Turn::Reply(p) => &p.moment,
            Turn::Opening { moment, .. } => moment,
        }
    }

    /// The stance the mind expects before the voice has spoken.
    fn stance(&self) -> Stance {
        match self {
            Turn::Reply(p) => p.preview.stance,
            Turn::Opening { stance, .. } => *stance,
        }
    }
}

struct Waiting {
    turn: Turn,
    ticket: Option<Ticket>,
    /// Real seconds since the line was sent.
    since: f32,
    /// When the voice was given the line; it may still have been loading.
    asked: f32,
    /// The finished answer, held until the person has thought it over.
    /// `Some(None)` means the mind answers alone.
    answer: Option<Option<Spoken>>,
    /// When the first words of the reply arrived.
    heard: Option<f32>,
    /// When the reply text itself finished arriving (`Partial::said`).
    said: Option<f32>,
    /// Latest partial reply received while the voice is still writing trailing fields.
    last_heard: Option<Partial>,
    /// When the whole answer arrived.
    whole: Option<f32>,
}

fn partial_spoken(p: &Partial) -> Spoken {
    Spoken {
        reading: None,
        reply: p.reply.clone(),
        gesture: p.gesture.clone(),
        body: Vec::new(),
    }
}

pub(super) struct Session {
    job: Option<cinematic::Job>,
    /// Player and resident take turns on the rehearsal's narration channel.
    asker: Option<voice::Speaker>,
    narration: voice::Playback,
    speaker: voice::Speaker,
    pub partner: usize,
    pub name: String,
    /// What the listener was doing, as the scene opens.
    pub intro: String,
    conversation: Conversation,
    pub input: String,
    pub log: Vec<Entry>,
    waiting: Option<Waiting>,
    pub chips: Vec<Chip>,
    pub stance: Option<Stance>,
    /// The last turn, as the mind saw it, for the debug panel.
    pub info: Vec<String>,
    /// The volatile brief the voice was given, for the debug panel.
    pub moment: String,
    pub ended: bool,
    pub leaving: bool,
    /// Exit the conversation once an overpowered carry's protest line finishes.
    pending_carry_exit: bool,
    /// Real seconds since the conversation opened.
    pub age: f32,
    /// Real seconds since the last line was fully spoken.
    pub quiet: f32,
    /// Seconds of the player's own lips moving after they speak.
    pub speaking: f32,
    /// A face chosen from the debug panel, shown in place of the mind's,
    /// and which showing of it.
    pub preview: Option<(Cue, u64)>,
    preview_started: f32,
    pub show_moment: bool,
    /// How quick the listener's mind is, from 0 to 1.
    pub quick: f32,
    /// Seconds the listener thinks before answering the current line.
    pub pause: f32,
    /// Letters a second as the listener speaks.
    pub pace: f32,
    /// The last entry is a reply still arriving from the voice.
    live: bool,
    /// The voice has read this conversation's dossier.
    read: bool,
    foresight: foresee::Foresight,
    picks: quick::Quick,
    /// What they and the player are doing together does to their face.
    heart: Option<(Cue, f32)>,
    /// How openly the listener shows what they feel, from 0.2 to 1.
    pub show: f32,
    /// The face they wear between lines.
    rest: (Cue, f32),
    /// The face they show now, and real seconds since it began.
    pub act: Act,
    act_age: f32,
    /// The faces before it that have not quite gone yet, the oldest first,
    /// and the age of each.
    before: Vec<(Act, f32)>,
    /// What the player's last line sets going in them, and the seconds until
    /// it has reached them.
    passage: Passage,
    hear: f32,
    /// The last nod or shake: how strong, real seconds since it began, and
    /// which mark it was.
    nod: Option<(Cue, f32, f32, u64)>,
    /// The voice's reply as it last arrived, tags and all.
    raw: String,
    /// A touch both agree on that has not begun yet.
    touch: Option<Meant>,
    /// What an unwelcome one makes them do, and when it reaches them.
    recoil: Option<(bearing::Gesture, f32)>,
    /// The row of touches is open.
    pub reaching: bool,
    /// Work they have to give, until something is said to it.
    pub work: Vec<chronicles_mind::hire::Calling>,
    /// The line comes from there.
    means: Option<hire::Means>,
    map_offer: Option<planet::atlas::journal::trade::Offer>,
    barter: Option<barter::Sheet>,
    /// Rows the player has turned a long reply back, all in all.
    pub turned: f32,
    /// The player wrote that they do not want to live any more. It may be
    /// part of a story, and it may not.
    pub grave: bool,
}

impl Session {
    /// The resident `partner` listens to whoever `conversation` is with.
    fn new(
        society: &chronicles_mind::Society,
        partner: usize,
        conversation: Conversation,
    ) -> Result<Self, String> {
        let name = roster::name(partner);
        let Some(p) = society.get(&conversation.npc) else {
            return Err(format!("{name} tidak ada di desa"));
        };
        // Before a word is said they listen, as they are.
        let (npc, other) = (&conversation.npc, &conversation.player);
        let rest = resting(society, npc, other, Stance::Engaged);
        let mut intro = format!("{name} sedang {}.", p.doing.name().get(Lang::Id));
        if let Some((feeling, amount)) = p.affect.dominant()
            && amount > 0.3
        {
            intro += &format!(" Ia tampak {}.", feeling.name().get(Lang::Id));
        }
        Ok(Self {
            job: None,
            asker: None,
            narration: voice::Playback::chosen(),
            speaker: voice::Speaker::new(
                society.seed,
                &npc.0,
                p.sex == chronicles_mind::soul::Sex::Male,
            )
            .aged(p.age(society.date) as f32),
            partner,
            name,
            intro,
            input: String::new(),
            log: Vec::new(),
            waiting: None,
            chips: Vec::new(),
            stance: None,
            info: Vec::new(),
            moment: String::new(),
            ended: false,
            leaving: false,
            pending_carry_exit: false,
            age: 0.,
            quiet: 0.,
            speaking: 0.,
            preview: None,
            preview_started: 0.,
            show_moment: false,
            quick: wits::quickness(p, society.date),
            pause: 0.,
            pace: wits::pace(p, society.date),
            live: false,
            read: false,
            foresight: default(),
            heart: None,
            show: perform::expressiveness(p),
            rest,
            act: Act::plain(rest.0, rest.1, 0),
            act_age: 0.,
            before: Vec::new(),
            passage: Passage::default(),
            hear: 0.,
            nod: None,
            raw: String::new(),
            touch: None,
            recoil: None,
            reaching: false,
            work: Vec::new(),
            means: None,
            map_offer: None,
            barter: None,
            picks: default(),
            turned: 0.,
            grave: false,
            conversation,
        })
    }

    /// The step the two could take next: the one they have asked for, or the
    /// one that leads on from what they are to each other.
    pub fn step(&self, society: &chronicles_mind::Society) -> Option<Touch> {
        let now = tie::of(society, &self.conversation.npc, &self.conversation.player);
        // Once it has been taken it is not asked for any more.
        let asked = self.conversation.offer;
        asked.filter(|t| t.leads_to().is_none_or(|to| to > now)).or_else(|| now.next())
    }

    /// They say something of their own accord.
    fn says(&mut self, society: &chronicles_mind::Society, saying: &among::Saying) {
        self.say_raw(society, saying.stance, &saying.raw);
    }

    /// Perform a tagged dialogue line directly without mutating the player's
    /// own conversation history (used for live NPC-to-NPC banter in group talks).
    fn say_raw(&mut self, society: &chronicles_mind::Society, stance: Stance, raw: &str) {
        self.wear();
        self.passage = Passage::default();
        self.stance = Some(stance);
        let (npc, other) = (&self.conversation.npc, &self.conversation.player);
        self.rest = resting(society, npc, other, stance);
        let performance =
            self.conversation
                .perform(society, stance, &Passage::default(), raw, false);
        self.log.push(Entry::performed(&performance, String::new()));
        self.quiet = 0.;
    }

    /// Goes on with the words, or with the silence after them. Nothing counts
    /// as silence while they are `busy` with somebody. With a sound to speak
    /// with, the letters come as they are heard.
    fn goes(&mut self, sounds: Option<&voice::Channel>, busy: bool, dt: f32) {
        let pace = self.tempo() * self.pace;
        let line = self.log.len();
        let leaving = self.leaving;
        let live = self.live && !self.reply_complete();
        if let Some(last) = self.log.last_mut().filter(|e| !e.done() && !leaving) {
            self.narration.live = live;
            let voice = if last.npc {
                Some(&self.speaker)
            } else {
                self.asker.as_ref()
            };
            let heard = voice.zip(sounds).is_some_and(|(speaker, bus)| {
                self.narration.drive(bus, line, last, speaker, pace, dt)
            });
            if !heard {
                last.advance(pace, dt);
            }
            return;
        }
        self.narration.live = live;
        if let Some(bus) = sounds {
            self.narration.stop(bus);
        }
        self.quiet = if busy { 0. } else { self.quiet + dt };
    }

    /// What comes next meets the face that is worn now.
    fn wear(&mut self) {
        if !self.act.cue.passing() {
            self.conversation.worn = (self.act.cue, self.act.strength);
        }
    }

    /// Seconds spent thinking, while the reply has not begun.
    pub fn thinking(&self) -> Option<f32> {
        self.waiting
            .as_ref()
            .filter(|_| !self.live)
            .map(|w| w.since)
    }

    /// The voice is at work on a line: thinking or still writing.
    pub fn working(&self) -> bool {
        self.waiting.is_some()
    }

    /// The listener's stance: the mind's expectation while a reply is still
    /// arriving, then its judgement.
    pub fn mood(&self) -> Option<Stance> {
        match &self.waiting {
            Some(w) if self.live => Some(w.turn.stance()),
            _ => self.stance,
        }
    }

    /// When the first words and the whole answer of the line in hand arrived.
    pub fn timing(&self) -> Option<(Option<f32>, Option<f32>)> {
        self.waiting.as_ref().map(|w| (w.heard, w.whole))
    }

    pub fn patience(&self) -> f32 {
        self.conversation.patience
    }

    /// The reply being spoken, if any letters are still to come.
    fn speaking_line(&self) -> Option<&Entry> {
        self.log.last().filter(|e| e.npc && !e.done())
    }

    /// Whether the streamed reply text itself has already closed (`Partial::said`).
    fn reply_complete(&self) -> bool {
        self.waiting.as_ref().is_some_and(|w| w.said.is_some())
    }

    /// Streamed speech caught up to every word received so far while more words are still arriving.
    fn mid_stream_pause(&self) -> bool {
        self.live
            && !self.reply_complete()
            && self.log.last().is_some_and(|e| e.npc && e.done())
    }

    /// Thinking: before the reply, or stopped in the middle of it.
    pub fn pondering(&self) -> bool {
        self.thinking().is_some()
            || self.mid_stream_pause()
            || self
                .speaking_line()
                .and_then(Entry::holding)
                .is_some_and(|m| m.cue == Cue::Think)
    }

    /// Whether they have said goodbye and nobody holds them back: they go.
    fn departs(&self) -> bool {
        let stays = match self.conversation.pressed_turns {
            0 => STAYS,
            _ => STAYS * 0.5,
        };
        self.conversation.reluctant
            && !self.ended
            && !self.leaving
            && !self.reaching
            && self.waiting.is_none()
            && self.input.trim().is_empty()
            && self.work.is_empty()
            && self.log.last().is_some_and(|e| e.npc && e.done())
            && self.quiet > stays
    }

    /// Seconds a face lingers once a reply is said, before the listener
    /// settles back; the open hold theirs longer.
    fn linger(&self) -> f32 {
        1. + 1.6 * self.show
    }

    /// The face of a feeling that passes over them. It is the same showing in
    /// the silence and in the words, and one they wear already just goes on.
    fn felt(&self, f: &Feeling) -> Act {
        if self.act.cue == f.cue {
            return Act {
                strength: f.strength,
                ..self.act
            };
        }
        Act::plain(f.cue, f.strength, self.passing(f.cue))
    }

    /// Which showing of `cue` the player's last line brings out.
    fn passing(&self, cue: Cue) -> u64 {
        let lines = self.log.iter().filter(|e| !e.npc).count() as u64;
        1 + (lines << 20 | 0x3fff << 6 | cue as u64)
    }

    /// What passes over them before the first word, `t` seconds after the
    /// line was said.
    fn moved(&self, t: f32) -> Option<Act> {
        let feelings = &self.passage.feelings;
        let last = self.passage.silent.min(feelings.len().checked_sub(1)?);
        // The words have not reached them yet.
        let mut until = self.hear;
        if t < until {
            return Some(self.act);
        }
        for f in &feelings[..last] {
            until += f.seconds;
            if t < until {
                return Some(self.felt(f));
            }
        }
        // What the reply begins with holds until the words come, if it is
        // strong. A lighter feeling goes on into a thought.
        let f = &feelings[last];
        if t < until + f.seconds || f.strength > 0.45 && passage::dark(f.cue) {
            return Some(self.felt(f));
        }
        Some(Act {
            cue: Cue::Think,
            strength: 0.55 + 0.45 * (1. - self.quick),
            variant: self.passing(Cue::Think),
            tint: Some((f.cue, f.strength)),
        })
    }

    /// The face the listener should show now.
    fn want(&self) -> Act {
        if let Some((cue, k)) = self.heart {
            // The same showing for as long as it lasts.
            return Act::plain(cue, k, self.log.len() as u64);
        }
        let showing = |at: usize, cue: Cue| {
            if self.passage.has(cue) {
                return self.passing(cue);
            }
            1 + ((self.log.len() as u64) << 20 | (at as u64) << 6 | cue as u64)
        };
        if let Some(t) = self.thinking() {
            if let Some(act) = self.moved(t) {
                return act;
            }
            // A moment taking the line in, then the thought, worn with that face.
            let (cue, k) = self
                .waiting
                .as_ref()
                .map_or(self.rest, |w| Cue::of_stance(w.turn.stance()));
            let k = (k * (0.6 + 0.5 * self.show)).min(1.);
            let react = (0.2 + 0.35 * self.show).min(0.45 * self.pause);
            return if t < react {
                Act::plain(cue, k, showing(0, cue))
            } else {
                Act {
                    cue: Cue::Think,
                    strength: 0.55 + 0.45 * (1. - self.quick),
                    variant: showing(0, Cue::Think),
                    tint: Some((cue, k)),
                }
            };
        }
        if let Some(e) = self.log.last().filter(|e| e.npc) {
            let face = e.face();
            if let Some(thought) = e.holding().filter(|m| m.cue == Cue::Think) {
                return Act {
                    cue: Cue::Think,
                    strength: thought.strength,
                    variant: showing(e.shown as usize, Cue::Think),
                    tint: Some(face.map_or(self.rest, |(_, m)| (m.cue, m.strength))),
                };
            }
            if self.mid_stream_pause() {
                return Act {
                    cue: Cue::Think,
                    strength: 0.55 + 0.45 * (1. - self.quick),
                    variant: showing(e.shown as usize, Cue::Think),
                    tint: Some(face.map_or(self.rest, |(_, m)| (m.cue, m.strength))),
                };
            }
            if let Some((at, m)) = face {
                let act = Act::plain(m.cue, m.strength, showing(at, m.cue));
                let ebb = passage::ebb(m.cue, m.strength);
                let stays = ebb.map_or(self.linger(), |(stays, ..)| stays);
                if !e.done() || self.live || self.quiet < stays {
                    return act;
                }
                if let Some((_, into, k)) = ebb
                    && self.quiet < stays + EBBING
                {
                    // The same tears run dry, or something quieter follows.
                    let variant = if into == m.cue {
                        act.variant
                    } else {
                        showing(at, into)
                    };
                    return Act::plain(into, k, variant);
                }
            }
        }
        Act::plain(self.rest.0, self.rest.1, 0)
    }

    /// Move the face on: change it when the moment calls for another, and
    /// start a nod or a shake when the words reach one.
    fn direct(&mut self, dt: f32) {
        let want = self.want();
        if !want.same(&self.act) {
            self.before.push((self.act, self.act_age));
            if self.before.len() > 3 {
                self.before.remove(0);
            }
            self.act_age = 0.;
        }
        self.act = want;
        self.act_age += dt;
        for (_, age) in &mut self.before {
            *age += dt;
        }
        if self.act_age > style::LONGEST_PASSING {
            self.before.clear();
        }
        let reached = self.log.last().filter(|e| e.npc).and_then(Entry::gesture);
        if let Some((at, m)) = reached {
            let key = (self.log.len() as u64) << 32 | at as u64;
            if self.nod.is_none_or(|n| n.3 != key) {
                self.nod = Some((m.cue, m.strength, 0., key));
            }
        }
        if let Some(nod) = &mut self.nod {
            nod.2 += dt;
        }
    }

    /// The face the listener wears now: the mind's, or the one chosen from
    /// the debug panel.
    fn worn(&self) -> Act {
        self.preview
            .map_or(self.act, |(cue, variant)| Act::plain(cue, 1., variant))
    }

    /// Whether what they show is what the player's words have done to them.
    fn stirred(&self) -> bool {
        self.preview.is_none() && self.passage.has(self.act.cue)
    }

    /// The listener's face now, as this person shows it, `silent` while no
    /// sound comes over their lips. It laughs and weeps with the body.
    fn expression(
        &self,
        who: style::Persona,
        body: &bearing::Gestures,
        silent: bool,
    ) -> Expression {
        let wear = |a: &Act, age: f32| {
            let shown = |cue, k| {
                let time = (Some(age), body.breath(who, cue));
                style::face(who, cue, k, a.variant, time, silent)
            };
            let e = shown(a.cue, a.strength);
            match a.tint {
                Some((cue, k)) => e.lerp(shown(cue, k), 0.4),
                None => e,
            }
        };
        if self.preview.is_some() {
            return wear(&self.worn(), self.age - self.preview_started);
        }
        // Each face takes over from the one before, and that one may still be
        // on its way when the next comes.
        let now = [(self.act, self.act_age)];
        let mut from: Option<(Act, Expression)> = None;
        let mut e = Expression::default();
        for (act, age) in self.before.iter().chain(&now) {
            e = wear(act, *age);
            if let Some((past, face)) = from {
                e = style::passing(who, past.cue, act.cue).at(face, e, *age);
            }
            from = Some((*act, e));
        }
        if let Some((cue, k, age, _)) = self.nod {
            e.head += style::gesture(who, cue, k, age);
        }
        e
    }

    /// How far the lids are down in a blink that goes with a change of face.
    fn blink(&self, who: style::Persona) -> f32 {
        let past = self.before.last().filter(|_| self.preview.is_none());
        past.and_then(|(past, _)| style::passing(who, past.cue, self.act.cue).blink)
            .map_or(0., |at| figure::closure(self.act_age - at))
    }

    /// How the feeling they speak with hurries or drags their words.
    fn tempo(&self) -> f32 {
        let (by, k) = match self.act.cue {
            Cue::Cry => (0.66, self.act.strength),
            Cue::Sad | Cue::Tired => (0.84, self.act.strength),
            Cue::Angry | Cue::Afraid => (1.14, self.act.strength),
            _ => (1., 0.),
        };
        let hurry = if self.passage.hurry { 1.2 } else { 1. };
        hurry * (1. + (by - 1.) * k.min(1.))
    }

    /// The same character position drives the player's face, jaw and hands.
    fn typed_line(&self) -> Option<(&Entry, f32)> {
        let line = self.log.iter().rev().find(|e| !e.npc)?;
        if self.asker.is_some() {
            return Some((line, line.shown));
        }
        let at = line.shown - (self.speaking - 0.25) * 26.;
        Some((line, at.clamp(0., line.shown)))
    }

    /// Aperture and rounding of the letter currently being spoken; none
    /// while the words wait on a pause.
    fn lips(&self) -> Option<(f32, f32)> {
        let entry = self.speaking_line().filter(|e| e.holding().is_none())?;
        Some(entry.articulation(entry.shown))
    }

    /// Synchronized neural body intent + 150-300 ms speech stress lookahead
    /// driven by the conversation LLM's `body` script (with contextual fallback
    /// from `act_cue`/`mood` when offline or listening).
    pub(super) fn speech_sync(
        &self,
        mood: &chronicles_motion::person::Mood,
        act_cue: Cue,
        act_strength: f32,
        active_act: Option<chronicles_motion::act::Act>,
        who_seed: u64,
    ) -> chronicles_motion::neural::NeuralDrive {
        use chronicles_motion::neural::{BodyIntent, NeuralDrive};
        let talking_entry = self.speaking_line().filter(|e| e.holding().is_none());
        let talking = talking_entry.is_some();

        // Compute current word position and upcoming stress lookahead (~150-300 ms ahead).
        let (word_pos, lookahead, beats) = if let Some(entry) = talking_entry {
            let at = entry.shown as usize;
            let mut chars = entry.text.chars();
            let word_pos = {
                let mut words = 0.0_f32;
                let mut in_word = false;
                for ch in chars.by_ref().take(at) {
                    if ch.is_alphanumeric() {
                        in_word = true;
                    } else if in_word {
                        words += 1.0;
                        in_word = false;
                    }
                }
                if in_word {
                    words + 0.5
                } else {
                    words
                }
            };
            let mut look = 0.0_f32;
            let mut run_len = 0_usize;
            for ch in chars.skip(1).take(6) {
                if ch.is_alphanumeric() {
                    run_len += 1;
                } else {
                    if matches!(ch, '!' | '?') {
                        look = look.max(0.95);
                    } else if matches!(ch, ',' | ';' | ':') {
                        look = look.max(0.55);
                    } else if ch == '.' {
                        look = look.max(0.45);
                    }
                    run_len = 0;
                }
            }
            if run_len >= 4 {
                look = look.max(0.75);
            } else if run_len >= 2 {
                look = look.max(0.35);
            }
            (word_pos, look, entry.body.as_slice())
        } else {
            let last_body = self
                .log
                .last()
                .filter(|e| e.npc)
                .map_or(&[][..], |e| e.body.as_slice());
            (0.0, 0.0, last_body)
        };

        let base_intent = match active_act {
            Some(act) => BodyIntent::from_act(act, mood, act_strength.max(0.35)),
            None => BodyIntent::from_keywords(cue_keyword(act_cue)),
        };

        let intent = if !beats.is_empty() {
            // Anticipate the upcoming beat slightly (+0.35 word) like real human speakers.
            let target_w = word_pos + 0.35;
            let beat_to_intent = |b: &chronicles_mind::dialogue::BodyBeat| {
                let kw = BodyIntent::from_keywords(&b.tone);
                BodyIntent {
                    valence: base_intent.valence * 0.55 + kw.valence * 0.45,
                    arousal: (b.energy * 0.72 + kw.arousal * 0.28).clamp(0.0, 1.0),
                    dominance: (kw.dominance * 0.65 + b.height * 0.35).clamp(-1.0, 1.0),
                    openness: (b.open * 0.72 + kw.openness * 0.28).clamp(-1.0, 1.0),
                    toward: (b.lean * 0.72 + kw.toward * 0.28).clamp(-1.0, 1.0),
                    reach: (b.reach * 0.75 + kw.reach * 0.25).clamp(0.0, 1.0),
                    height: (b.height * 0.72 + kw.height * 0.28).clamp(-1.0, 1.0),
                    tempo: (0.65 + 0.9 * b.energy).clamp(0.45, 1.65),
                    symmetry: (b.asym * 0.72 + kw.symmetry * 0.28).clamp(-1.0, 1.0),
                    tension: (b.tension * 0.75 + kw.tension * 0.25).clamp(0.0, 1.0),
                }
                .clamped()
            };
            let mut prev = &beats[0];
            let mut next = &beats[0];
            for b in beats {
                if f32::from(b.w) <= target_w {
                    prev = b;
                    next = b;
                } else {
                    next = b;
                    break;
                }
            }
            let raw = if prev.w == next.w {
                beat_to_intent(prev)
            } else {
                let span = (f32::from(next.w) - f32::from(prev.w)).max(1.0);
                let t = ((target_w - f32::from(prev.w)) / span).clamp(0.0, 1.0);
                beat_to_intent(prev).lerp(beat_to_intent(next), t)
            };
            base_intent.lerp(raw, 0.80)
        } else {
            base_intent
        };

        let turn_seed = who_seed ^ ((self.log.len() as u64).wrapping_mul(0x9E37_79B9));
        NeuralDrive {
            intent,
            lookahead,
            expressiveness: self.show.clamp(0.35, 1.0),
            blend: 1.0,
            talking,
            seed: turn_seed,
        }
    }
}

fn cue_keyword(cue: Cue) -> &'static str {
    match cue {
        Cue::Smile | Cue::Laugh => "warm smile laugh",
        Cue::Angry => "angry tense sharp",
        Cue::Afraid | Cue::Surprised => "recoil shock afraid",
        Cue::Sad | Cue::Cry => "sad heavy slump",
        Cue::Worried => "wary tense",
        Cue::Think => "think ponder",
        Cue::Shy => "shy guarded",
        Cue::Disgust => "dismiss recoil",
        Cue::Proud => "proud tall",
        _ => "calm",
    }
}

/// The local voice, started on first need on a thread of its own.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum VoiceState {
    /// Not started; it starts once the world is up.
    Idle,
    Starting,
    Ready(String),
    Off(String),
}

struct Wire {
    voice: Option<Voice>,
    starting: Option<Receiver<Result<Voice, VoiceError>>>,
    state: VoiceState,
}

/// Holds the voice. `Voice` is not `Sync`, so it lives behind a lock.
#[derive(Resource)]
pub(super) struct Speech(Mutex<Wire>);

impl Default for Speech {
    fn default() -> Self {
        // Tests never start a language model.
        let state = if cfg!(test) {
            VoiceState::Off("tests use the mind's own replies".into())
        } else {
            VoiceState::Idle
        };
        Speech(Mutex::new(Wire {
            voice: None,
            starting: None,
            state,
        }))
    }
}

impl Speech {
    fn with<T>(&self, f: impl FnOnce(&mut Wire) -> T) -> T {
        let mut wire = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut wire)
    }

    pub fn state(&self) -> VoiceState {
        self.with(|w| w.state.clone())
    }

    /// Begin loading the model, so it is warm by the first line.
    pub fn wake(&self) {
        self.with(|w| {
            if w.state != VoiceState::Idle {
                return;
            }
            let (tx, rx) = mpsc::channel();
            let spawned = std::thread::Builder::new()
                .name("chronicles-voice-start".into())
                .spawn(move || {
                    let _ = tx.send(Voice::from_env());
                });
            w.state = match spawned {
                Ok(_) => {
                    w.starting = Some(rx);
                    VoiceState::Starting
                }
                Err(e) => VoiceState::Off(e.to_string()),
            };
        });
    }

    fn poll(&self) {
        self.with(|w| {
            // Found or launched: ready once the model is loaded and warm.
            if w.state == VoiceState::Starting
                && let Some(voice) = w.voice.as_mut()
            {
                match voice.up() {
                    Some(Ok(())) => w.state = VoiceState::Ready(voice.endpoint.to_string()),
                    Some(Err(e)) => {
                        w.voice = None;
                        w.state = VoiceState::Off(e.to_string());
                    }
                    None => {}
                }
                return;
            }
            let Some(rx) = &w.starting else { return };
            match rx.try_recv() {
                Ok(Ok(voice)) => {
                    w.voice = Some(voice);
                    w.starting = None;
                }
                Ok(Err(e)) => {
                    w.starting = None;
                    w.state = VoiceState::Off(e.to_string());
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    w.starting = None;
                    w.state = VoiceState::Off("the voice failed to start".into());
                }
            }
        });
    }

    fn ask(&self, system: &str, dossier: &str, moment: &str) -> Option<Ticket> {
        self.with(|w| w.voice.as_mut().map(|v| v.ask(system, dossier, moment)))
    }

    fn take(&self, ticket: Ticket) -> Option<Result<Spoken, VoiceError>> {
        self.with(|w| w.voice.as_mut().and_then(|v| v.try_take(ticket)))
    }

    fn heard(&self, ticket: Ticket) -> Option<Partial> {
        self.with(|w| w.voice.as_mut().and_then(|v| v.heard(ticket).cloned()))
    }

    fn cancel(&self, ticket: Ticket) {
        self.with(|w| {
            if let Some(v) = w.voice.as_mut() {
                v.cancel(ticket);
            }
        });
    }

    /// Have the voice read someone's dossier before the player speaks.
    fn prime(&self, dossier: &str) -> bool {
        self.with(|w| {
            w.voice
                .as_mut()
                .map(|v| v.prime(Conversation::system(), dossier))
                .is_some()
        })
    }

    /// Have the voice read all that is known before the player's next line,
    /// while they listen and type.
    fn read_ahead(&self, society: &chronicles_mind::Society, c: &Conversation) -> bool {
        self.with(|w| {
            let v = w.voice.as_mut()?;
            v.prime_ahead(Conversation::system(), &c.dossier, &c.ahead(society));
            Some(())
        })
        .is_some()
    }

    /// Have it write what the player might say next.
    fn suggest(&self, society: &chronicles_mind::Society, c: &Conversation) -> Option<Ticket> {
        self.with(|w| {
            if !matches!(w.state, VoiceState::Ready(_)) {
                return None;
            }
            let v = w.voice.as_mut()?;
            Some(v.suggest(Conversation::system(), &c.dossier, &c.options(society)))
        })
    }

    fn suggested(&self, ticket: Ticket) -> Option<Vec<String>> {
        self.with(|w| w.voice.as_mut().and_then(|v| v.suggested(ticket)))
    }

    /// Stop using the voice for this session; the mind answers alone.
    fn silence(&self, reason: String) {
        self.with(|w| {
            w.voice = None;
            w.starting = None;
            w.state = VoiceState::Off(reason);
        });
    }

    /// Debug: turn the voice off, or back on to start again.
    fn toggle(&self) {
        if matches!(self.state(), VoiceState::Off(_)) {
            self.with(|w| w.state = VoiceState::Idle);
            self.wake();
        } else {
            self.silence("turned off from the debug panel".into());
        }
    }
}

#[derive(Clone, Debug)]
enum GroupStep {
    ChimeIn {
        partner: usize,
        player_line: String,
        first_speaker: String,
        first_reply: String,
        open_to_all: bool,
    },
    WitnessTouch {
        witness: usize,
        target: usize,
        touch: Touch,
        welcomed: bool,
        reaction: chronicles_mind::dialogue::group::TouchWitnessReaction,
    },
    Depart {
        partner: usize,
        reason: chronicles_mind::dialogue::group::DepartureReason,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum GroupFloor {
    NpcBanter,
    #[default]
    AwaitingPlayer,
}

struct GroupBanter {
    pair: [usize; 2],
    lines: among::Chat,
    convs: [Conversation; 2],
    exchanges: u32,
    seed: u64,
    cooldown: f32,
    pending_reply: Option<(usize, among::Saying)>,
}

#[derive(Resource, Default)]
pub(super) struct Talk {
    cinematic: bool,
    trio: Option<cinematic::Trio>,
    /// How far the picture has become that of a film, with the words below
    /// it, 0 to 1.
    film: f32,
    pub session: Option<Session>,
    /// Additional NPCs participating in a multi-party group conversation.
    pub(super) companions: Vec<Session>,
    /// Which participant receives `Tab` physical interactions in a group talk.
    pub(super) touch_target: usize,
    /// Who currently holds the conversational floor in a multi-party talk.
    pub(super) floor: GroupFloor,
    /// Listener NPC index while an NPC is speaking to another NPC in banter.
    pub(super) banter_target: Option<usize>,
    /// Live NPC-to-NPC banter state that pauses whenever it is the player's turn.
    banter: Option<GroupBanter>,
    /// Last few `(speaker, text)` lines from ongoing NPC-to-NPC banter.
    recent_banter: Vec<(String, String)>,
    /// Seconds the player has stayed silent after a non-question line in group mode.
    player_silent_secs: f32,
    /// True when an NPC asked the player a question or invited the player's turn.
    pub(super) question_pending: bool,
    /// Queued multi-party follow-up turns (chime-ins, witness reactions, departures).
    queue: std::collections::VecDeque<GroupStep>,
    /// Pending chime-in candidate awaiting the primary speaker's reply.
    pending_chime_in: Option<(usize, String, bool)>,
    /// Pending departure awaiting the departing NPC's parting line to commit.
    pending_departure: Option<(usize, chronicles_mind::dialogue::group::DepartureReason)>,
    /// Pending affectionate touch awaiting `commit()` to trigger bystander reactions.
    pending_touch_witness: Option<(usize, Touch)>,
    /// The resident in reach of the player, offered by the prompt.
    pub near: Option<usize>,
    pub debug: bool,
    /// 0 in the open world, easing to 1 as the scene settles on the speakers.
    pub depth: f32,
    /// A note when a conversation could not begin, and its age.
    pub notice: Option<(String, f32)>,
    /// Minds who have had enough of the player today.
    weary: Vec<(CharacterId, i64)>,
    typed: Vec<Typed>,
    /// Whether this conversation paused the window's virtual clock.
    held_clock: bool,
    /// The resident whose dossier the voice has already read.
    primed: Option<usize>,
    /// Dwell timer before priming the nearby NPC, avoiding passerby thrashing.
    near_dwell: (Option<usize>, f32),
    /// A resident coming over, or waiting beside the player, to ask something.
    pub caller: Option<usize>,
    /// The family of whoever one talks with is shown (`lineage`).
    pub tree: bool,
    /// Seconds since the player has begun to bow.
    pub bow: Option<f32>,
    /// Active slap/punch strike cue `(attacker, victim, age, is_punch)`.
    pub strike_cue: Option<(usize, usize, f32, bool)>,
}

impl Talk {
    /// The world is held still for a conversation.
    pub fn still(&self) -> bool {
        self.session.is_some()
    }

    /// Whether a voice reply is still actively being generated or streamed.
    pub fn working(&self) -> bool {
        self.session.as_ref().is_some_and(Session::working) || !self.queue.is_empty()
    }

    /// Active participant resident indices (`session.partner` first, then `companions`).
    pub fn participants(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(1 + self.companions.len());
        if let Some(s) = &self.session {
            out.push(s.partner);
        }
        for c in &self.companions {
            out.push(c.partner);
        }
        out
    }

    /// Borrow whichever live session belongs to resident `i`.
    pub(super) fn session_of(&self, i: usize) -> Option<&Session> {
        if let Some(s) = self.session.as_ref().filter(|s| s.partner == i) {
            return Some(s);
        }
        self.companions.iter().find(|c| c.partner == i)
    }

    /// Bring participant `partner` into the active focused `self.session`,
    /// preserving typed input and touch menu state across speaker turns.
    pub(super) fn focus(&mut self, partner: usize) -> bool {
        if self.session.as_ref().is_some_and(|s| s.partner == partner) {
            return true;
        }
        let Some(pos) = self.companions.iter().position(|c| c.partner == partner) else {
            return false;
        };
        let mut next = self.companions.remove(pos);
        if let Some(mut prev) = self.session.take() {
            prev.map_offer = None;
            prev.barter = None;
            next.input = std::mem::take(&mut prev.input);
            next.reaching = prev.reaching;
            next.age = prev.age;
            next.grave |= prev.grave;
            self.companions.push(prev);
        }
        self.session = Some(next);
        true
    }

    /// Remove `partner` from the group conversation (swapping in a remaining
    /// companion if `partner` was currently focused).
    pub(super) fn remove_companion(&mut self, partner: usize) {
        if let Some(pos) = self.companions.iter().position(|c| c.partner == partner) {
            self.companions.remove(pos);
        } else if self.session.as_ref().is_some_and(|s| s.partner == partner) {
            if let Some(mut next) = self.companions.pop() {
                if let Some(prev) = self.session.take() {
                    next.input = prev.input;
                    next.reaching = prev.reaching;
                    next.age = prev.age;
                }
                self.session = Some(next);
            } else {
                self.session = None;
            }
        }
        self.queue.retain(|step| match step {
            GroupStep::ChimeIn { partner: p, .. } | GroupStep::Depart { partner: p, .. } => {
                *p != partner
            }
            GroupStep::WitnessTouch {
                witness, target, ..
            } => *witness != partner && *target != partner,
        });
        if self.touch_target == partner {
            self.touch_target = self.session.as_ref().map_or(0, |s| s.partner);
        }
        if self.companions.is_empty() {
            self.banter = None;
            self.recent_banter.clear();
            self.banter_target = None;
            self.floor = GroupFloor::AwaitingPlayer;
            self.question_pending = false;
            self.player_silent_secs = 0.;
        }
    }

    fn push_recent_banter(&mut self, speaker: &str, text: &str) {
        let cleaned = plain(text);
        if cleaned.trim().is_empty() {
            return;
        }
        self.recent_banter.push((speaker.to_owned(), cleaned));
        if self.recent_banter.len() > 4 {
            let drop_n = self.recent_banter.len() - 4;
            self.recent_banter.drain(0..drop_n);
        }
    }

    /// Cycle which participant receives physical touch in a group conversation.
    pub(super) fn cycle_touch_target(&mut self, delta: isize) {
        let all = self.participants();
        if all.is_empty() {
            return;
        }
        let cur = all
            .iter()
            .position(|&p| p == self.touch_target)
            .unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(all.len() as isize) as usize;
        self.touch_target = all[next];
    }

    /// Start ongoing NPC-to-NPC banter inside a newly joined group conversation.
    fn start_group_banter(&mut self, folk: &mut folk::Folk, pair: [usize; 2], seed: u64) {
        let minds = pair.map(|i| folk.mind(i).clone());
        let Ok(c0) = Conversation::between(&mut folk.society, &minds[0], &minds[1], 0.35) else {
            return;
        };
        let Ok(c1) = Conversation::between(&mut folk.society, &minds[1], &minds[0], 0.35) else {
            return;
        };
        self.banter = Some(GroupBanter {
            pair,
            lines: among::Chat::new(&minds[0], &minds[1], 8, seed),
            convs: [c0, c1],
            exchanges: 0,
            seed,
            cooldown: 0.35,
            pending_reply: None,
        });
        self.floor = GroupFloor::NpcBanter;
        self.banter_target = None;
        self.question_pending = false;
        self.player_silent_secs = 0.;
    }

    /// Pause NPC-to-NPC banter so the group listens and waits for the player.
    fn yield_floor_to_player(&mut self, bus: Option<&voice::Channel>, hush_banter: bool) {
        let was_bantering = self.banter_target.is_some();
        self.floor = GroupFloor::AwaitingPlayer;
        self.banter_target = None;
        self.player_silent_secs = 0.;
        if let Some(b) = &mut self.banter {
            b.pending_reply = None;
            b.exchanges = 0;
        }
        if hush_banter
            && was_bantering
            && let Some(s) = self.session.as_mut()
        {
            if let Some(last) = s.log.last_mut().filter(|e| !e.done()) {
                last.finish();
            }
            if let Some(bus) = bus {
                s.narration.stop(bus);
            }
        }
    }

    fn clear_group(&mut self) {
        if let Some(trio) = &mut self.trio {
            *trio = default();
        }
        self.companions.clear();
        self.queue.clear();
        self.pending_chime_in = None;
        self.pending_departure = None;
        self.pending_touch_witness = None;
        self.banter = None;
        self.recent_banter.clear();
        self.banter_target = None;
        self.floor = GroupFloor::AwaitingPlayer;
        self.question_pending = false;
        self.player_silent_secs = 0.;
    }
}

/// Immediately start the live Luna & Selena midday conversation for `--debug-002`.
pub(super) fn init_debug_002_chat(
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
) -> chat::Chats {
    let mut chats = chat::Chats::default();
    chats.start_now(folk, engine, [2, 1], 8, profile::SEED ^ 0xD002);
    chats
}

/// Reset all transient resident-index social/conversation state when swapping
/// worlds (World Creation) or loading a save so stale indices can never panic.
pub(super) fn reset_transient(world: &mut World) {
    if world.contains_resource::<Talk>() {
        let was = world.resource::<Talk>();
        let fresh = Talk {
            cinematic: was.cinematic,
            trio: was.trio.as_ref().map(|_| default()),
            ..default()
        };
        world.insert_resource(fresh);
    }
    if world.contains_resource::<chat::Chats>() {
        world.insert_resource(chat::Chats::default());
    }
    if world.contains_resource::<Together>() {
        world.insert_resource(Together::default());
    }
    if world.contains_resource::<ailing::Ailing>() {
        world.insert_resource(ailing::Ailing::default());
    }
    if world.contains_resource::<alarm::Alarm>() {
        world.insert_resource(alarm::Alarm::default());
    }
    if world.contains_resource::<blade::Blade>() {
        world.insert_resource(blade::Blade::default());
    }
    if world.contains_resource::<cries::Cries>() {
        world.insert_resource(cries::Cries::default());
    }
    if world.contains_resource::<hail::Hail>() {
        world.insert_resource(hail::Hail::default());
    }
}

#[cfg(test)]
pub(super) fn test_seed_and_reset_stale_chat(world: &mut World, a: usize, b: usize) -> (Option<usize>, Option<usize>) {
    world.insert_resource(Talk::default());
    world.insert_resource(Together::default());
    world.insert_resource(ailing::Ailing::default());
    world.insert_resource(alarm::Alarm::default());
    world.insert_resource(blade::Blade::default());
    world.insert_resource(cries::Cries::default());
    world.insert_resource(hail::Hail::default());

    let mut chats = chat::Chats::default();
    let mut engine = world.remove_resource::<SimulationSession>().unwrap().0;
    let ctrl = world.remove_resource::<direct::Control>().unwrap();
    let mut folk = world.remove_resource::<folk::Folk>().unwrap();
    chats.send(&mut folk, &mut engine, &ctrl.area, [a, b], 0);
    let before = chats.meets(a);
    world.insert_resource(folk);
    world.insert_resource(ctrl);
    world.insert_resource(SimulationSession(engine));
    world.insert_resource(chats);

    reset_transient(world);
    let after = world.resource::<chat::Chats>().meets(a);
    (before, after)
}

/// The logic of talking. Presentation lives in [`Scene`].
pub(super) struct Conversations;

impl Plugin for Conversations {
    fn build(&self, app: &mut App) {
        voice::warm();
        app.add_event::<KeyboardInput>()
            .init_resource::<Talk>()
            .init_resource::<Speech>()
            .init_resource::<Seeds>()
            .init_resource::<Voices>()
            .init_resource::<Booth>()
            .init_resource::<hail::Hail>()
            .init_resource::<chat::Chats>()
            .init_resource::<Together>()
            .init_resource::<ailing::Ailing>()
            .init_resource::<alarm::Alarm>()
            .init_resource::<blade::Blade>()
            .init_resource::<bandits::Band>()
            .init_resource::<duel::Duel>()
            .init_resource::<guard::Watch>()
            .init_resource::<cards::Cards>()
            .init_resource::<guard::campaign::Host>()
            .init_resource::<cell::Cell>()
            .init_resource::<brood::Brood>()
            .init_resource::<regard::Regard>()
            .init_resource::<blade::panic::Eyes>()
            .add_systems(Update, blade::panic::watch.before(blade::tend))
            .init_resource::<cries::Cries>()
            .add_systems(
                PreUpdate,
                (capture, cards::read, duel::read, blade::choose)
                    .chain()
                    .after(bevy::input::InputSystem)
                    .before(bevy::ui::UiSystem::Focus),
            )
            .add_systems(
                Update,
                (
                    (
                        approach,
                        converse,
                        alarm::run,
                        hail::call,
                        chat::tend,
                        together::tend,
                        blade::tend,
                        bandits::tend,
                        (guard::campaign::tend, guard::tend).chain(),
                        (cell::tend, brood::tend, regard::tend).chain(),
                        duel::tend,
                        ailing::tend,
                        cries::tend,
                    )
                        .chain()
                        .after(identity::request)
                        .before(advance_simulation)
                        .run_if(resource_exists::<folk::Folk>)
                        .run_if(resource_exists::<direct::Control>)
                        .run_if(creation::closed),
                    stage::play
                        .after(advance_simulation)
                        .before(figure::animate),
                    brood::carries
                        .after(figure::populate)
                        .run_if(resource_exists::<figure::Cast>)
                        .run_if(resource_exists::<Assets<Mesh>>)
                        .run_if(resource_exists::<Assets<StandardMaterial>>),
                ),
            );
    }
}

/// While a conversation is open the keyboard belongs to it: typed keys are
/// gathered here and every key and button is released before the game reads
/// them, so typing never walks, saves or switches anything.
fn capture(
    mut talk: ResMut<Talk>,
    blade: Res<blade::Blade>,
    mut events: EventReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
    wheel: Option<Res<AccumulatedMouseScroll>>,
) {
    if talk.session.is_none() {
        events.clear();
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let mut turned = wheel.map_or(0., |w| match w.unit {
        MouseScrollUnit::Line => w.delta.y,
        MouseScrollUnit::Pixel => w.delta.y / 40.,
    });
    let mut open = talk.session.as_ref().is_some_and(|s| s.reaching);
    let mut blade_open = blade.menu.is_some();
    let input_empty = talk.session.as_ref().is_some_and(|s| s.input.is_empty());
    let cards = talk.session.as_ref().map_or(0, |s| s.work.len());
    let choices = talk.session.as_ref().map_or(0, |s| s.choices().len());
    let mut queued_text = false;
    for e in events.read() {
        if !e.state.is_pressed() {
            continue;
        }
        if blade_open {
            match &e.logical_key {
                Key::Escape => {
                    blade_open = false;
                    talk.typed.push(Typed::BladeCancel);
                }
                Key::Enter => {
                    blade_open = false;
                    talk.typed.push(Typed::BladePick(blade.pick));
                }
                Key::ArrowUp => {
                    talk.typed.push(Typed::BladeMove(-1));
                }
                Key::ArrowDown => {
                    talk.typed.push(Typed::BladeMove(1));
                }
                Key::Backspace => {
                    blade_open = false;
                    talk.typed.push(Typed::BladeCancel);
                }
                Key::Space => {
                    blade_open = false;
                    queued_text = true;
                    talk.typed.push(Typed::BladeAbortWithText(" ".into()));
                }
                _ => match &e.text {
                    Some(text) if !ctrl => {
                        if let Some(digit) = text
                            .parse::<usize>()
                            .ok()
                            .filter(|n| (1..=blade::PLACES.len()).contains(n))
                        {
                            blade_open = false;
                            talk.typed.push(Typed::BladePick(digit - 1));
                        } else if text.eq_ignore_ascii_case("y") {
                            blade_open = false;
                            talk.typed.push(Typed::BladeCancel);
                        } else {
                            blade_open = false;
                            queued_text = true;
                            talk.typed.push(Typed::BladeAbortWithText(text.to_string()));
                        }
                    }
                    _ => {}
                },
            }
            continue;
        }
        if let Key::Character(c) = &e.logical_key
            && c.eq_ignore_ascii_case("y")
            && ctrl
        {
            blade_open = true;
            talk.typed.push(Typed::BladeToggle(None));
            continue;
        }
        let typed = match &e.logical_key {
            Key::Enter => Typed::Send,
            Key::Escape if open => Typed::Reach,
            Key::Escape => Typed::Leave,
            Key::Backspace => Typed::Back { word: ctrl },
            Key::F1 => Typed::Debug,
            Key::F2 => Typed::Work,
            Key::F3 => Typed::Ripen,
            Key::F4 => Typed::Bow,
            Key::F6 => Typed::Tree,
            Key::Tab => Typed::Reach,
            Key::ArrowUp | Key::PageUp => {
                turned += 1.;
                continue;
            }
            Key::ArrowDown | Key::PageDown => {
                turned -= 1.;
                continue;
            }
            Key::ArrowLeft if open => Typed::TargetCycle(-1),
            Key::ArrowRight if open => Typed::TargetCycle(1),
            Key::Space => {
                queued_text = true;
                Typed::Text(" ".into())
            }
            _ => match &e.text {
                Some(text) if !ctrl => {
                    let digit = text.parse::<usize>().ok();
                    let card = digit.filter(|n| (1..=cards).contains(n));
                    let choice = digit.filter(|n| (1..=choices).contains(n));
                    match digit.filter(|_| open) {
                        None if !open && input_empty && !queued_text && card.is_some() => {
                            Typed::Hire(card.unwrap_or(1) - 1)
                        }
                        None if !open && input_empty && !queued_text && choice.is_some() => {
                            Typed::Quick(choice.unwrap_or(1) - 1)
                        }
                        Some(n) if (1..=KEYED).contains(&n) => Typed::Touch(n - 1),
                        Some(0) => Typed::Step,
                        Some(8) => Typed::Hostile(HostileAction::Slap),
                        Some(9) => Typed::Hostile(HostileAction::Punch),
                        _ => {
                            queued_text = true;
                            Typed::Text(text.to_string())
                        }
                    }
                }
                _ => continue,
            },
        };
        open = typed == Typed::Reach && !open;
        talk.typed.push(typed);
    }
    keys.reset_all();
    if let Some(s) = &mut talk.session {
        s.turned += turned;
    }
    if let Some(mut mouse) = mouse {
        if mouse.just_pressed(MouseButton::Left) {
            talk.typed.push(Typed::Click);
        }
        mouse.reset_all();
    }
}

/// Add typed text to the line, kept to the font, with single spaces.
pub(super) fn type_into(input: &mut String, text: &str, longest: usize) {
    for c in text.chars() {
        let piece = if c.is_whitespace() {
            " ".to_owned()
        } else {
            plain(&c.to_string())
        };
        for c in piece.chars() {
            let doubled = c == ' ' && (input.is_empty() || input.ends_with(' '));
            if !doubled && input.chars().count() < longest {
                input.push(c);
            }
        }
    }
}

fn spot(engine: &SimulationEngine, index: usize) -> Option<Vec2> {
    let p = engine
        .world()
        .spatial_state(&direct::actor(index))?
        .position();
    Some(Vec2::new(scene_units(p.x), scene_units(p.z)))
}

/// Offer the nearest living resident in reach, and open a conversation when
/// the player presses Enter.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn approach(
    keys: Res<ButtonInput<KeyCode>>,
    view: Option<Res<crate::viewpoint::View>>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    editor: Res<studio::Editor>,
    speech: Res<Speech>,
    mut clock: Option<ResMut<Time<Virtual>>>,
    mut hail: ResMut<hail::Hail>,
    (mut together, mut ailing): (ResMut<Together>, ResMut<ailing::Ailing>),
    (voices, booth, time, real): (
        Res<Voices>,
        Res<Booth>,
        Res<Time>,
        Option<Res<Time<Real>>>,
    ),
    (day, sun_preview): (
        Option<Res<daylight::Day>>,
        Option<Res<daylight::SunPreview>>,
    ),
    (mut chats, sound): (ResMut<chat::Chats>, Option<Res<soundscape::Sound>>),
) {
    let dt = real.map_or(time.delta_secs(), |r| r.delta_secs()).min(0.1);
    if let Some(day) = day.as_deref() {
        let minutes = sun_preview
            .as_deref()
            .and_then(daylight::SunPreview::hour)
            .map_or_else(
                || (day.hour.rem_euclid(24.) * 60.) as u16 % 1440,
                |h| u16::from(h % 24) * 60,
            );
        folk.society.set_clock_minutes(minutes);
    }
    // The model loads as soon as the world is up, so it is ready by the
    // first conversation instead of keeping the first listener waiting.
    if terrain::solo() { return; }
    speech.wake();
    if talk.session.is_some() {
        return;
    }
    let engine = &session.0;
    let me = player.index;
    talk.near = None;
    if editor.open
        || view
            .as_deref()
            .is_some_and(crate::viewpoint::View::surveying)
        || control.aim.is_some()
        || control.rides.is_some()
        || control.pending.is_some()
        || together.carries(me)
        || together.stabs(me)
        || ailing.lies(me)
        || !identity::alive(engine, &direct::actor(me))
    {
        return;
    }
    let Some(here) = spot(engine, me) else { return };
    // Someone who came over to ask comes first, then living NPCs before corpses, then nearest.
    let caller = talk.caller;
    talk.near = (0..roster::len())
        .filter(|&i| i != me)
        .filter(|&i| {
            let id = direct::actor(i);
            if folk.company.level(&id).is_some() {
                return false;
            }
            if folk.society.outlaw(folk.mind(i)) {
                // They come over by themselves, and not for a chat.
                false
            } else if identity::alive(engine, &id) {
                (!ailing.lies(i) || ailing.needs(i) && ailing::reachable(&control, engine, me, i))
                    && !ailing.dying(i)
                    && !ailing.helps(i)
                    && ailing.tends(me).is_none()
            } else {
                let buried = folk
                    .society
                    .get(folk.mind(i))
                    .and_then(|p| p.death)
                    .is_some_and(|day| day < folk.society.date);
                !buried
                    && ailing.lies(i)
                    && !together.busy(i)
                    && together.thrown_state(i).is_none()
            }
        })
        .filter_map(|i| spot(engine, i).map(|p| (i, p.distance(here))))
        .filter(|(_, d)| *d <= REACH)
        .min_by(|a, b| {
            let alive_a = identity::alive(engine, &direct::actor(a.0));
            let alive_b = identity::alive(engine, &direct::actor(b.0));
            (Some(a.0) != caller)
                .cmp(&(Some(b.0) != caller))
                .then(alive_b.cmp(&alive_a))
                .then(a.1.total_cmp(&b.1))
        })
        .map(|(i, _)| i);
    let Some(partner) = talk.near else {
        talk.near_dwell = (None, 0.);
        // Eagerly prime the closest resident within 18m while the player approaches
        // so the first conversation reply does not stall waiting for KV-cache prefill.
        if talk.primed.is_none()
            && matches!(speech.state(), VoiceState::Ready(_))
            && let Some((closest, _)) = (0..roster::len())
                .filter(|&i| {
                    i != me && identity::alive(engine, &direct::actor(i)) && !ailing.lies(i)
                })
                .filter_map(|i| spot(engine, i).map(|p| (i, p.distance(here))))
                .filter(|(_, d)| *d <= 18.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
            && let (Some(npc), Some(player)) = (
                folk.society.get(folk.mind(closest)),
                folk.society.get(folk.mind(me)),
            )
            && speech.prime(&brief::dossier(&folk.society, npc, player))
        {
            talk.primed = Some(closest);
        }
        return;
    };
    if talk.near_dwell.0 == Some(partner) {
        talk.near_dwell.1 += dt;
    } else {
        talk.near_dwell = (Some(partner), 0.);
    }
    if !identity::alive(engine, &direct::actor(partner)) {
        if keys.just_pressed(KeyCode::Enter) {
            together.carry_corpse(me, partner);
            talk.near = None;
            talk.near_dwell = (None, 0.);
        }
        return;
    }
    if ailing.lies(partner) {
        if keys.just_pressed(KeyCode::Enter) {
            ailing.kneel(me, partner);
            talk.near = None;
            talk.near_dwell = (None, 0.);
        }
        return;
    }
    // Someone is in reach: once the player lingers briefly, the voice reads who
    // they are so the first answer comes quickly without thrashing on passersby.
    if talk.near_dwell.1 >= 0.25
        && talk.primed != Some(partner)
        && matches!(speech.state(), VoiceState::Ready(_))
        && let (Some(npc), Some(player)) = (
            folk.society.get(folk.mind(partner)),
            folk.society.get(folk.mind(me)),
        )
        && speech.prime(&brief::dossier(&folk.society, npc, player))
    {
        talk.primed = Some(partner);
    }
    // Whoever came over begins by themselves once the player stands and
    // listens; nobody has to press anything.
    let speaks = hail.speaks(partner) && keys.get_pressed().next().is_none();
    if !keys.just_pressed(KeyCode::Enter) && !speaks {
        return;
    }
    let crowd = (0..roster::len())
        .filter(|&i| i != me && i != partner)
        .filter_map(|i| spot(engine, i))
        .any(|p| p.distance(here) <= REACH * 2.);
    // Someone who came over to ask speaks first.
    let calling = hail.calling(partner).cloned();
    let joined_other = chats.join(
        partner,
        engine,
        sound.as_deref().map(soundscape::Sound::speech),
    );
    match begin(
        &mut folk,
        me,
        partner,
        if crowd || joined_other.is_some() {
            0.35
        } else {
            0.
        },
        &talk.weary,
    ) {
        Ok(mut session) => {
            if talk.primed == Some(partner) {
                session.read = true;
            }
            if let Some(tone) = Tone::of(&folk, &voices, partner) {
                session.speaker = tone.speaker;
            }
            session.narration.engine = booth.engine;
            if let Some(errand) = calling {
                hail::open(&mut folk, &mut session, errand, &speech);
                hail.answered();
                talk.caller = None;
            }
            talk.clear_group();
            talk.touch_target = partner;
            if let Some((other, banter_lines)) = joined_other
                && let Ok(mut other_session) = begin(&mut folk, me, other, 0.35, &talk.weary)
            {
                if let Some(tone) = Tone::of(&folk, &voices, other) {
                    other_session.speaker = tone.speaker;
                }
                other_session.narration.engine = booth.engine;
                info!(
                    "talk: {} joins ongoing chat between {} and {}",
                    roster::name(me),
                    roster::name(partner),
                    roster::name(other)
                );
                talk.companions.push(other_session);
                talk.recent_banter = banter_lines;
                let banter_seed =
                    profile::SEED ^ ((folk.society.day as u64) << 16) ^ 0xB47E;
                talk.start_group_banter(&mut folk, [partner, other], banter_seed);
            }
            talk.session = Some(session);
            talk.notice = None;
            talk.typed.clear();
            if let Some(clock) = clock.as_deref_mut()
                && !clock.is_paused()
            {
                clock.pause();
                talk.held_clock = true;
            }
        }
        Err(note) => {
            if speaks {
                hail.answered();
                talk.caller = None;
            }
            talk.notice = Some((note, 0.));
        }
    }
}

fn begin(
    folk: &mut folk::Folk,
    me: usize,
    partner: usize,
    audience: f32,
    weary: &[(CharacterId, i64)],
) -> Result<Session, String> {
    let name = roster::name(partner);
    let npc = folk.mind(partner).clone();
    let player = folk.mind(me).clone();
    let society = &mut folk.society;
    if weary
        .iter()
        .any(|(id, day)| *id == npc && *day == society.day)
    {
        return Err(format!("{name} tidak mau bicara lagi hari ini"));
    }
    // The player speaks as the resident they play.
    society.player = Some(player.clone());
    let Some(place) = society.get(&npc).map(|p| p.place) else {
        return Err(format!("{name} tidak ada di desa"));
    };
    society.set_place(&player, place);
    let conversation = Conversation::begin(society, &npc, audience).map_err(|e| match e {
        "they are dead" => format!("{name} sudah tiada"),
        other => other.to_owned(),
    })?;
    Session::new(society, partner, conversation)
}

/// The face someone wears between lines in a stance, held lightly.
fn resting(
    society: &chronicles_mind::Society,
    npc: &CharacterId,
    player: &CharacterId,
    stance: Stance,
) -> (Cue, f32) {
    let Some(p) = society.get(npc) else {
        return (Cue::Calm, 0.4);
    };
    let who = Performer {
        person: p,
        bond: p.bonds.get(player),
        today: society.date,
        stance,
        passage: &Passage::default(),
    };
    let (cue, k) = perform::bearing(&who);
    (
        cue,
        (k * (0.35 + 0.35 * perform::expressiveness(p))).clamp(0.15, 0.7),
    )
}

/// Text kept to the default font, built a character at a time: ASCII,
/// typographic marks made readable, single spaces, nothing at either end.
#[derive(Default)]
struct Plain {
    out: String,
    letters: usize,
    /// A space is owed before the next letter.
    space: bool,
}

impl Plain {
    fn put(&mut self, c: char) {
        if c == ' ' {
            self.space |= self.letters > 0;
            return;
        }
        if std::mem::take(&mut self.space) {
            self.out.push(' ');
            self.letters += 1;
        }
        self.out.push(c);
        self.letters += 1;
    }

    fn push(&mut self, c: char) {
        match c {
            '\u{2026}' => "...".chars().for_each(|c| self.put(c)),
            '\u{2014}' | '\u{2013}' | '\u{2212}' => self.put('-'),
            '\u{201C}' | '\u{201D}' | '\u{00AB}' | '\u{00BB}' => self.put('"'),
            '\u{2018}' | '\u{2019}' | '\u{00B4}' | '`' => self.put('\''),
            '\n' | '\r' | '\t' => self.put(' '),
            'à' | 'á' | 'â' | 'ä' => self.put('a'),
            'è' | 'é' | 'ê' | 'ë' => self.put('e'),
            'ì' | 'í' | 'î' | 'ï' => self.put('i'),
            'ò' | 'ó' | 'ô' | 'ö' => self.put('o'),
            'ù' | 'ú' | 'û' | 'ü' => self.put('u'),
            c if c.is_ascii_graphic() || c == ' ' => self.put(c),
            _ => {}
        }
    }

    /// Where the next letter will stand.
    fn here(&self) -> usize {
        self.letters + usize::from(self.space)
    }
}

/// The default font draws ASCII only: keep typographic marks readable.
pub(super) fn plain(text: &str) -> String {
    let mut p = Plain::default();
    text.chars().for_each(|c| p.push(c));
    p.out
}

/// A performed reply in the default font, with each face and pause at the
/// letter it comes before.
fn plain_marked(performance: &Performance) -> (String, Vec<(usize, Mark)>) {
    let mut p = Plain::default();
    let mut marks = Vec::new();
    for piece in &performance.pieces {
        match piece {
            Piece::Words(words) => words.chars().for_each(|c| p.push(c)),
            Piece::Mark(m) => marks.push((p.here(), *m)),
        }
    }
    let end = p.letters;
    for (at, _) in &mut marks {
        *at = (*at).min(end);
    }
    (p.out, marks)
}

fn chips(outcome: &Outcome) -> Vec<Chip> {
    use chronicles_mind::bond::Romance;
    use chronicles_mind::dialogue::judge::Effect;
    use chronicles_mind::dialogue::{ManipulationOutcome, PressOutcome, Tactic};
    let c = outcome.changes;
    let mut out: Vec<Chip> = [
        ("akrab", c.affection),
        ("hormat", c.respect),
        ("percaya", c.trust),
        ("takut", c.fear),
        ("kesal", c.resentment),
    ]
    .into_iter()
    .filter(|(_, v)| v.abs() >= 0.004)
    .map(|(label, v)| Chip {
        label,
        up: v > 0.,
        age: 0.,
    })
    .collect();
    if let Some(m) = &outcome.judgement.manipulation {
        let (label, up) = match m.outcome {
            ManipulationOutcome::Worked => match m.tactic {
                Tactic::Gaslight => ("terpedaya", true),
                Tactic::GuiltTrip => ("merasa bersalah", true),
                Tactic::BlameShift => ("teralihkan", true),
                Tactic::LoveBomb => ("terpesona", true),
                Tactic::Intimidate => ("tunduk", true),
                Tactic::SowDoubt => ("terhasut", true),
            },
            ManipulationOutcome::Shaken => ("bimbang", true),
            ManipulationOutcome::Backfired => ("sadar dimanipulasi", false),
        };
        out.push(Chip {
            label,
            up,
            age: 0.,
        });
    }
    if outcome.judgement.effects.contains(&Effect::Forgiven) {
        out.push(Chip {
            label: "memaafkan",
            up: true,
            age: 0.,
        });
    }
    for eff in &outcome.judgement.effects {
        if let Effect::Romance(r) = eff {
            let label = match r {
                Romance::Interested => Some("tertarik"),
                Romance::Courting => Some("berpacaran"),
                Romance::Betrothed => Some("bertunangan"),
                _ => None,
            };
            if let Some(label) = label {
                out.push(Chip {
                    label,
                    up: true,
                    age: 0.,
                });
            }
        }
    }
    match outcome.pressing {
        Some(PressOutcome::Forced) => out.push(Chip {
            label: "memaksa",
            up: false,
            age: 0.,
        }),
        Some(PressOutcome::Persuaded) if outcome.judgement.manipulation.is_none() => {
            out.push(Chip {
                label: "luluh",
                up: true,
                age: 0.,
            })
        }
        _ => {}
    }
    out
}

fn describe(
    outcome: &Outcome,
    session: &Session,
    heard: Option<f32>,
    whole: Option<f32>,
) -> Vec<String> {
    let j = &outcome.judgement;
    let c = outcome.changes;
    let acts: Vec<&str> = j.acts.iter().map(|a| a.key()).collect();
    let mut lines = vec![
        format!(
            "stance {:?} ({})   acts {}",
            outcome.stance,
            mood::label(outcome.stance),
            acts.join(", ")
        ),
        format!(
            "register {:+.2} (expected {:.2})   face threat {:.2}   sincerity {:.2}",
            j.register, j.expected, j.face_threat, j.sincerity
        ),
        format!(
            "affection {:+.3}  respect {:+.3}  trust {:+.3}  fear {:+.3}  resentment {:+.3}{}",
            c.affection,
            c.respect,
            c.trust,
            c.fear,
            c.resentment,
            if j.breakthrough > 0.001 {
                format!("  (breakthrough +{:.3})", j.breakthrough)
            } else {
                String::new()
            }
        ),
        format!(
            "patience {:.1}   reply {}{}",
            session.patience(),
            if outcome.voiced {
                "voiced by the local model"
            } else {
                "from the mind's templates"
            },
            if outcome.ended { "   ENDS" } else { "" }
        ),
        format!(
            "timing   thought {:.1} s   first words {}   whole answer {}   text pace {:.0} letters/s",
            session.pause,
            heard.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s")),
            whole.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s")),
            session.pace
        ),
    ];
    if let Some(t) = &outcome.touch {
        lines.push(format!(
            "touch    {:?} given by {:?}, wished by {:?}: {:?}   warmth {:.2}  comfort {:.2}{}",
            t.wish.touch,
            t.wish.giver,
            t.by,
            t.welcome,
            t.warmth,
            t.comfort,
            if t.pressed > 0 { "   after a no" } else { "" }
        ));
    }
    if let Some(r) = &j.recalled {
        lines.push(format!(
            "recalls  {:?}: \"{}\"   {} x{}",
            r.why,
            plain(&r.words),
            r.days
                .map_or_else(|| "just now".to_owned(), |d| format!("{d} days ago")),
            r.times
        ));
    }
    if !session.passage.is_empty() {
        lines.push(format!(
            "feels    {}   {:.1} s before a word",
            session.passage.describe(),
            session.hear + session.passage.silence()
        ));
    }
    if let Some(m) = &j.manipulation {
        lines.push(format!(
            "manip    {} -> {} (margin {:+.2})",
            m.tactic.key(),
            m.outcome.key(),
            m.margin
        ));
    }
    lines.push(format!("face     {}", plain(&outcome.performance.script())));
    if !j.notes.is_empty() {
        lines.push(format!("notes: {}", j.notes.join("; ")));
    }
    lines
}

fn commit(
    folk: &mut folk::Folk,
    s: &mut Session,
    waiting: Waiting,
    spoken: Option<Spoken>,
    weary: &mut Vec<(CharacterId, i64)>,
    together: &mut Together,
) -> chronicles_mind::dialogue::Outcome {
    let Waiting {
        turn, heard, whole, ..
    } = waiting;
    let outcome = match turn {
        Turn::Reply(prepared) => s.conversation.commit(&mut folk.society, *prepared, spoken),
        Turn::Opening { .. } => s.conversation.open(&mut folk.society, spoken),
    };
    info!(
        "talk: {} thought {:.2} s; first words {}; whole answer {}; {}",
        s.name,
        s.pause,
        heard.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s")),
        whole.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s")),
        if outcome.voiced {
            "voiced"
        } else {
            "from the mind"
        }
    );
    info!(
        "talk: {} says {}",
        s.name,
        plain(&outcome.performance.script())
    );
    s.info = describe(&outcome, s, heard, whole);
    if let Some(f) = s
        .conversation
        .favour
        .and_then(|id| chronicles_mind::favour::get(&folk.society, id))
    {
        s.info.push(format!(
            "request: {} ({:?}, urgency {:.2})",
            f.plea.describe(&folk.society, Lang::Id),
            f.answer,
            f.urgency
        ));
    }
    let runs = outcome.judgement.news.as_ref();
    let runs = runs.is_some_and(Tidings::leaves);
    if outcome.stance.is_hostile() || runs {
        // Nobody holds on to somebody who has just hurt them, or stays when
        // somebody of theirs is in need.
        s.touch = None;
        together.part(s.partner);
    }
    s.stance = Some(outcome.stance);
    s.rest = resting(
        &folk.society,
        &s.conversation.npc,
        &s.conversation.player,
        outcome.stance,
    );
    s.chips = chips(&outcome);
    for (id, answer) in &outcome.favours {
        use chronicles_mind::favour::Answer;
        let label = match answer {
            Answer::Promised => "janji",
            Answer::Refused => "ditolak",
            Answer::Kept if s.conversation.favour == Some(*id) => "terbantu",
            Answer::Kept => "janji ditepati",
            _ => continue,
        };
        info!("talk: favour {id} {answer:?}");
        s.chips.push(Chip {
            label,
            up: *answer != Answer::Refused,
            age: 0.,
        });
    }
    let mut said = Entry::performed(&outcome.performance, plain(&outcome.gesture));
    said.body = outcome.body.clone();
    let live = std::mem::take(&mut s.live);
    s.raw.clear();
    match s.log.last_mut().filter(|e| live && e.npc) {
        // The reply was already being spoken as it arrived: finish it in place.
        Some(entry) => {
            let same = entry
                .text
                .chars()
                .zip(said.text.chars())
                .take_while(|(a, b)| a == b)
                .count();
            entry.shown = entry.shown.min(same as f32);
            entry.text = said.text;
            entry.marks = said.marks;
            entry.gesture = said.gesture;
            entry.body = said.body;
        }
        None => {
            s.log.push(said);
            s.quiet = 0.;
        }
    }
    // Non-ending pamit: only force-close on emergency runs (e.g. saving a child).
    // Otherwise keep the conversation open so the player can press on or press Esc.
    // Unless they are left alone, [`Session::departs`] then lets them go.
    let _ = weary;
    if outcome.ended && (runs || s.conversation.pressed_turns >= 2) {
        s.ended = true;
    }
    outcome
}

/// Speak what has arrived of a reply the voice is still writing, with the
/// faces and pauses planned for it so far.
fn speak_live(
    s: &mut Session,
    society: &chronicles_mind::Society,
    stance: Stance,
    heard: &Partial,
) {
    if s.live && heard.reply == s.raw {
        if let Some(entry) = s.log.last_mut() {
            entry.gesture = plain(&heard.gesture);
        }
        return;
    }
    s.raw.clone_from(&heard.reply);
    let performance = s
        .conversation
        .perform(society, stance, &s.passage, &heard.reply, true);
    let gesture = if heard.gesture.trim().is_empty() {
        performance.asides.join("; ")
    } else {
        heard.gesture.clone()
    };
    let said = Entry::performed(&performance, plain(&gesture));
    if s.live
        && let Some(entry) = s.log.last_mut()
    {
        // Replies only grow as they arrive; keep what was said.
        if said.text.len() >= entry.text.len()
            && said.text.starts_with(&entry.spoken())
            && (said.text != entry.text || said.marks != entry.marks)
        {
            entry.text = said.text;
            entry.marks = said.marks;
        }
        entry.gesture = said.gesture;
    } else if !said.text.is_empty() {
        s.log.push(said);
        s.live = true;
        s.quiet = 0.;
    }
}

mod maps;
mod barter;

/// Debug commands, typed with a leading slash while the debug panel is open.
fn command(s: &mut Session, folk: &mut folk::Folk, speech: &Speech, line: &str) {
    let mut words = line.trim_start_matches('/').split_whitespace();
    match words.next().unwrap_or("") {
        // What the listener would ask of the player, asked now.
        "minta" | "ask" => {
            use chronicles_mind::favour;
            let people: Vec<CharacterId> =
                (0..roster::len()).map(|i| folk.mind(i).clone()).collect();
            let reach = favour::Reach {
                people: &people,
                market: true,
            };
            let society = &folk.society;
            let wishes = match (
                society.get(&s.conversation.npc),
                society.get(&s.conversation.player),
            ) {
                (Some(npc), Some(player)) => favour::wishes(society, npc, player, &reach),
                _ => Vec::new(),
            };
            let willing = society
                .get(&s.conversation.npc)
                .map_or(0., |p| favour::willingness(p, &s.conversation.player));
            s.info = vec![format!("willingness to ask {willing:.2}")];
            s.info.extend(wishes.iter().map(|(plea, urgency)| {
                format!(
                    "  {} - urgency {urgency:.2}",
                    plea.describe(society, Lang::Id)
                )
            }));
            let best = wishes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
            match best {
                Some((plea, urgency)) if s.waiting.is_none() => hail::open(
                    folk,
                    s,
                    hail::Errand::Asks(favour::Wish {
                        plea,
                        urgency,
                        score: urgency * willing,
                    }),
                    speech,
                ),
                Some(_) => {}
                None => s.info.push(format!("{} has nothing to ask now", s.name)),
            }
        }
        // A face shown in place of the mind's: by name, in either language,
        // or the next one; a number picks another showing of it.
        "e" | "ekspresi" | "face" => {
            let mut rest: Vec<&str> = words.collect();
            let showing = rest.last().and_then(|w| w.parse::<u64>().ok());
            if showing.is_some() {
                rest.pop();
            }
            let wanted = rest.join(" ");
            s.preview_started = s.age;
            s.preview = if wanted == "off" || wanted == "mati" {
                None
            } else if wanted.is_empty() {
                match (s.preview, showing) {
                    (Some((cue, _)), Some(v)) => Some((cue, v)),
                    (current, _) => {
                        let next = current.map_or(0, |(cue, _)| {
                            look::FACES
                                .iter()
                                .position(|c| *c == cue)
                                .map_or(0, |i| i + 1)
                        });
                        Some((look::FACES[next % look::FACES.len()], showing.unwrap_or(0)))
                    }
                }
            } else {
                look::face_named(&wanted)
                    .map(|cue| (cue, showing.unwrap_or(0)))
                    .or(s.preview)
            };
        }
        "suara" | "voice" => speech.toggle(),
        "prompt" | "brief" => s.show_moment = !s.show_moment,
        word => {
            // What happens to a body: theirs, or with "aku" the player's own.
            let mut words: Vec<&str> = std::iter::once(word).chain(words).collect();
            let own = matches!(word, "aku" | "me");
            if own {
                words.remove(0);
            }
            let who = if own {
                &s.conversation.player
            } else {
                &s.conversation.npc
            }
            .clone();
            s.info = match ailing::order(&mut folk.society, &who, &words) {
                Some(done) => vec![done],
                None => vec![
                    "commands: /e [name] [n] or off preview a face   /suara toggle the local voice   /prompt show the voice brief   /minta what they would ask, asked now".into(),
                    "  /luka [where] [0-100]   /sakit [what] [0-100]   /pingsan   /takut [0-100]   /berat -100..100   /usia 18..100   /sembuh   (/aku ... for yourself)".into(),
                ],
            };
        }
    }
}

/// Somebody has said something or reached out, and the listener begins to
/// think about it. `long` is how many seconds the words took. Without
/// `speech` the mind answers alone.
fn put(
    s: &mut Session,
    society: &chronicles_mind::Society,
    speech: Option<&Speech>,
    prepared: Prepared,
    said: Entry,
    long: f32,
) {
    s.moment = prepared.moment.clone();
    s.passage = prepared.passage.clone();
    s.speaking = long;
    s.hear = if long > 0. {
        (0.5 * long).min(0.9)
    } else {
        0.3
    };
    // Accepted touches execute warmly; direct physical actions (!asks) execute
    // even when refused so the player sees active resistance/struggle.
    // Polite verbal permission questions (asks == true) still recoil on refusal.
    let answer = prepared.preview.touch;
    let asks = said.text.contains('?') || said.text.to_lowercase().contains("boleh");
    let (touch_plan, shrinks) = match answer {
        Some(a) if a.accepted() => (Some(Meant::new(a, asks, false, false)), None),
        Some(a)
            if !asks
                && a.wish.touch.grabs()
                && a.wish.giver == Speaker::Player
                && !matches!(
                    a.welcome,
                    Welcome::Refused(Refusal::Later | Refusal::Enough)
                ) =>
        {
            let can_overpower = society
                .get(&s.conversation.player)
                .zip(society.get(&s.conversation.npc))
                .is_some_and(|(p, n)| a.can_overpower(society, p, n));
            (Some(Meant::new(a, false, true, can_overpower)), None)
        }
        other => (None, other.as_ref().and_then(recoil)),
    };
    s.touch = touch_plan;
    s.recoil = shrinks.map(|act| (act, s.age + s.hear + 0.15));
    let key = hash_str(&said.text) ^ (s.log.len() as u64 + 1);
    s.log.push(said);
    s.chips.clear();
    // What was thought about while they typed is known already.
    let ahead = speech.and_then(|_| s.foresight.met(&prepared.moment));
    let ticket = speech.filter(|_| ahead.is_none()).and_then(|speech| {
        let dossier = &s.conversation.dossier;
        let ticket = speech.ask(Conversation::system(), dossier, &prepared.moment);
        speech.wake();
        ticket
    });
    let ticket = ahead.or(ticket);
    s.pause = society
        .get(&s.conversation.npc)
        .map_or(1.2, |p| wits::pause(p, society.date, key));
    if s.passage.hurry {
        s.pause = 0.2;
    }
    if !s.passage.is_empty() {
        s.pause = s.pause.max(s.hear + s.passage.silence());
    }
    s.waiting = Some(Waiting {
        turn: Turn::Reply(Box::new(prepared)),
        ticket,
        since: 0.,
        asked: 0.,
        answer: None,
        heard: None,
        said: None,
        last_heard: None,
        whole: None,
    });
}

/// Brings on what the two have agreed to do, when it is time. `me` is the one
/// they talk with: the player, or another resident.
fn reach(s: &mut Session, me: usize, player: bool, together: &mut Together, dt: f32) {
    let Some(mut m) = s.touch.take() else { return };
    let reply = s
        .log
        .last()
        .filter(|e| e.npc && (s.live || s.waiting.is_none()));
    let after = match m.when {
        When::Heard => Some(0.),
        When::Begun(t) => reply.map(|_| t),
        When::Said(t) => reply.filter(|e| s.waiting.is_none() && e.done()).map(|_| t),
    };
    m.waited = if after.is_some() { m.waited + dt } else { 0. };
    // Nobody goes before it has happened.
    s.quiet = 0.;
    if after.is_none_or(|t| m.waited < t) {
        s.touch = Some(m);
        return;
    }
    // Who is asked has to hear it first, and takes a moment.
    let react = 0.22 + 0.35 * (1. - s.quick);
    let heard = s.hear + react;
    let wait = match m.when {
        When::Heard if m.asks => [heard + 0.1, heard],
        When::Heard => [0.1, heard],
        _ if m.answer.by == Speaker::Npc => [0.3, 0.],
        _ => [0., 0.12],
    };
    together.begin(
        me,
        s.partner,
        player,
        &m.answer,
        wait,
        m.resisted,
        m.can_overpower,
    );
    if m.resisted {
        if m.answer.wish.touch == Touch::Carry && m.can_overpower {
            // Wait until the angry protest line finishes before exiting into open-world carry.
            s.pending_carry_exit = true;
        }
    } else {
        // Two who go somewhere together do not stand and talk.
        s.leaving |= m.answer.wish.touch.lasts();
    }
}

/// Type, send, wait for the voice, reveal the reply, and let the scene go.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn converse(
    mut talk: ResMut<Talk>,
    (mut journal, residents, village): (
        Option<ResMut<planet::atlas::journal::Journal>>,
        Option<Res<roster::Roster>>,
        Option<Res<build::Village>>,
    ),
    mut blade: ResMut<blade::Blade>,
    sound: Option<Res<soundscape::Sound>>,
    mut folk: ResMut<folk::Folk>,
    speech: Res<Speech>,
    (time, real, mut clock): (
        Res<Time>,
        Option<Res<Time<Real>>>,
        Option<ResMut<Time<Virtual>>>,
    ),
    (day, sun_preview): (
        Option<Res<daylight::Day>>,
        Option<Res<daylight::SunPreview>>,
    ),
    mut together: ResMut<Together>,
    ailing: Res<ailing::Ailing>,
    player: Res<market::Player>,
    mut slot: Option<ResMut<save::Slot>>,
    (buttons, hostile_btns, part_btns, target_btn, kill_btn, aim_rows, ask, cards, steps, presses, map_buttons, quick_rows): (
        Query<(&Interaction, &look::Reach)>,
        Query<(&Interaction, &look::HostileButton)>,
        Query<(&Interaction, &look::ParticipantPick)>,
        Query<&Interaction, With<look::TargetSwitch>>,
        Query<&Interaction, With<look::KillButton>>,
        Query<(&Interaction, &aim::Row)>,
        Query<&Interaction, With<hire::Ask>>,
        Query<(&Interaction, &hire::Card)>,
        Query<&Interaction, With<tie::Step>>,
        Query<(&Interaction, &lineage::Press)>,
        Query<(&Interaction, &maps::Action, &Visibility)>,
        Query<(&Interaction, &quick::Row)>,
    ),
    (mut sim_session, control, mut timber): (
        Option<ResMut<SimulationSession>>,
        Option<Res<direct::Control>>,
        Option<ResMut<timber::Timber>>,
    ),
) {
    let dt = real.map_or(time.delta_secs(), |r| r.delta_secs()).min(0.1);
    talk.bow = talk.bow.map(|t| t + dt).filter(|t| *t < lineage::BOWS);
    if let Some((_, _, age, _)) = &mut talk.strike_cue {
        *age += dt;
        if *age > 0.90 {
            talk.strike_cue = None;
        }
    }
    if let Some(day) = day.as_deref() {
        let minutes = sun_preview
            .as_deref()
            .and_then(daylight::SunPreview::hour)
            .map_or_else(
                || (day.hour.rem_euclid(24.) * 60.) as u16 % 1440,
                |h| u16::from(h % 24) * 60,
            );
        folk.society.set_clock_minutes(minutes);
    }
    speech.poll();
    if let Some((_, age)) = &mut talk.notice {
        *age += dt;
        if *age > 2.5 {
            talk.notice = None;
        }
    }
    let target = if talk.session.as_ref().is_some_and(|s| !s.leaving) {
        1.
    } else {
        0.
    };
    let rate = if talk.cinematic {
        1.55
    } else if target > talk.depth {
        2.6
    } else {
        3.4
    };
    let staged = talk.cinematic
        && talk.session.as_ref().is_some_and(|s| !s.leaving && !s.reaching)
        && look::staged(&together, player.index).is_some();
    let film = f32::from(blade.menu.is_none() && (staged || cinematic::subtitled(&talk)));
    talk.film += (film - talk.film).clamp(-5. * dt, 4. * dt);
    talk.depth += (target - talk.depth).clamp(-rate * dt, rate * dt);
    let talk = &mut *talk;
    let Some(s) = talk.session.as_mut() else {
        return;
    };
    s.age += dt;
    // While the player types the first line, the voice reads who the
    // listener is, so that line is answered from its cache.
    if !s.read
        && s.waiting.is_none()
        && s.log.is_empty()
        && s.input.is_empty()
        && matches!(speech.state(), VoiceState::Ready(_))
    {
        s.read = speech.read_ahead(&folk.society, &s.conversation);
    }
    s.speaking = (s.speaking - dt).max(0.);
    for c in &mut s.chips {
        c.age += dt;
    }
    s.chips.retain(|c| c.age < 4.5);
    if talk.companions.is_empty() {
        s.foresee(&folk.society, &speech, dt);
    }
    let floor = talk.queue.is_empty()
        && (talk.companions.is_empty() || talk.floor == GroupFloor::AwaitingPlayer);
    let who = [player.index, s.partner];
    let engine = sim_session.as_deref().map(|s| &s.0);
    s.offer(
        &folk.society,
        &speech,
        floor,
        || healer::fee(&folk, engine?, who),
        dt,
    );
    let mut struck_in_talk = false;
    let mut queued_actions = std::mem::take(&mut talk.typed);
    for mut typed in queued_actions.drain(..) {
        if talk.trio.is_some() && talk.banter_target.is_some() && matches!(typed, Typed::Text(_)) {
            talk.yield_floor_to_player(sound.as_deref().map(soundscape::Sound::speech), true);
        }
        let Some(s) = talk.session.as_mut() else {
            break;
        };
        if s.job.is_some() {
            if matches!(typed, Typed::Leave | Typed::Send) {
                s.leaving = true;
            }
            continue;
        }
        if typed == Typed::Click {
            if blade.menu.is_some()
                && let Some((_, row)) = aim_rows.iter().find(|(i, _)| **i != Interaction::None)
            {
                typed = Typed::BladePick(row.0);
            } else if let Some((_, action, _)) = map_buttons.iter().find(|(i, _, v)| {
                **i != Interaction::None && **v != Visibility::Hidden
            }) {
                if !talk.queue.is_empty() || !maps::ready(s) || !action.applies(s) {
                    continue;
                }
                if action.on_counter() {
                    if let Some(sim) = sim_session.as_deref_mut() {
                        barter::click(s,*action,player.index,&mut folk,&mut sim.0);
                    }
                    continue;
                }
                let Some(line) = action.phrase(folk.society.lang) else {
                    s.map_offer = None;
                    continue;
                };
                s.input.push_str(line);
                typed = Typed::Send;
            } else if ask.iter().any(|i| *i != Interaction::None) {
                typed = Typed::Work;
            } else if let Some((_, card)) = cards.iter().find(|(i, _)| **i != Interaction::None) {
                typed = Typed::Hire(card.0);
            } else if let Some((_, row)) = quick_rows
                .iter()
                .find(|(i, row)| **i != Interaction::None && row.0 < s.choices().len())
            {
                typed = Typed::Quick(row.0);
            } else if kill_btn.iter().any(|i| *i != Interaction::None) {
                typed = Typed::BladeToggle(None);
            } else if let Some((_, press)) = presses.iter().find(|(i, _)| **i != Interaction::None) {
                typed = match press {
                    lineage::Press::Tree => Typed::Tree,
                    lineage::Press::Bow => Typed::Bow,
                };
            } else if steps.iter().any(|i| *i != Interaction::None) {
                typed = Typed::Step;
            } else if s.reaching
                && let Some((_, hbtn)) = hostile_btns.iter().find(|(i, _)| **i != Interaction::None)
            {
                typed = Typed::Hostile(hbtn.0);
            } else if let Some((_, pbtn)) = part_btns.iter().find(|(i, _)| **i != Interaction::None) {
                typed = Typed::PickParticipant(pbtn.0);
            } else if s.reaching
                && !talk.companions.is_empty()
                && target_btn.iter().any(|i| *i != Interaction::None)
            {
                typed = Typed::TargetCycle(1);
            } else {
                let over = buttons.iter().find(|(i, _)| **i != Interaction::None);
                typed = match over {
                    Some((_, look::Reach(None))) => Typed::Reach,
                    Some((_, look::Reach(Some(n)))) if s.reaching => Typed::Touch(*n),
                    _ => continue,
                };
            }
        }
        let still = s.waiting.is_none() && !s.ended && talk.queue.is_empty();
        if typed == Typed::Step {
            let Some(n) = s
                .step(&folk.society)
                .and_then(|step| TOUCHES.iter().position(|(_, t)| *t == step))
            else {
                continue;
            };
            typed = Typed::Touch(n);
        }
        if let Typed::Quick(k) = typed {
            let Some(choice) = s.choices().get(k).filter(|_| still) else {
                continue;
            };
            s.input = choice.said.clone();
            typed = Typed::Send;
        }
        let means = match typed {
            Typed::Work => Some(hire::Means::Work),
            Typed::Hire(k) => s.work.get(k).copied().map(hire::Means::Take),
            _ => None,
        };
        if let Some(means) = means.filter(|_| still) {
            s.reaching = false;
            s.input = hire::phrase(&folk, s.partner, means);
            s.means = Some(means);
            // It is said at once, whatever they were still saying.
            if let Some(last) = s.log.last_mut().filter(|e| !e.done()) {
                last.finish();
            }
            typed = Typed::Send;
        }
        match typed {
            Typed::Click | Typed::Work | Typed::Hire(_) | Typed::Quick(_) | Typed::Step => {}
            Typed::Ripen => {
                if tie::wanted()
                    && let Some(step) = s.step(&folk.society)
                {
                    let (npc, me) = (s.conversation.npc.clone(), folk.mind(player.index).clone());
                    chronicles_mind::tie::ripen(&mut folk.society, &npc, &me, step);
                    s.chips.push(Chip {
                        label: "siap melangkah",
                        up: true,
                        age: 0.,
                    });
                }
            }
            Typed::Hostile(HostileAction::Part) => {
                s.reaching = false;
                let npc = s.conversation.npc.clone();
                let me = folk.mind(player.index).clone();
                let together = tie::of(&folk.society, &npc, &me) >= chronicles_mind::tie::Tie::Smitten;
                if still && together {
                    chronicles_mind::tie::part(&mut folk.society, &npc, &me);
                    s.log.push(Entry::said("(Kamu mengakhiri hubungan kalian)".into()));
                    s.chips.push(Chip {
                        label: "berpisah",
                        up: false,
                        age: 0.,
                    });
                    let raw = folk.society.lang.pick(
                        "[surprised] What... [sad] so this is the end of us? [cry] I hope you know what you are doing.",
                        "[surprised] Apa... [sad] jadi ini akhir dari kita? [cry] Semoga kau tahu apa yang kau lakukan.",
                    );
                    s.say_raw(&folk.society, Stance::Hurt, raw);
                    if let Some(slot) = slot.as_deref_mut()
                        && slot.autosave
                    {
                        slot.dirty = true;
                    }
                }
            }
            Typed::TargetCycle(delta) => {
                if !talk.companions.is_empty() {
                    talk.cycle_touch_target(delta);
                }
            }
            Typed::PickParticipant(slot) => {
                if let Some(who) = talk.participants().get(slot).copied() {
                    talk.touch_target = who;
                    if !talk.companions.is_empty() {
                        talk.focus(who);
                    }
                }
            }
            Typed::Hostile(action) => {
                s.reaching = false;
                if !talk.companions.is_empty() {
                    let bus = sound.as_deref().map(soundscape::Sound::speech);
                    talk.yield_floor_to_player(bus, true);
                    talk.question_pending = false;
                }
                let target = if !talk.companions.is_empty()
                    && talk.participants().contains(&talk.touch_target)
                {
                    talk.touch_target
                } else {
                    talk.session.as_ref().map_or(0, |ss| ss.partner)
                };
                if !talk.companions.is_empty() {
                    talk.focus(target);
                    talk.pending_chime_in = None;
                    talk.pending_departure = None;
                    talk.pending_touch_witness = None;
                }
                let attacker_id = folk.mind(player.index).clone();
                let victim_id = folk.mind(target).clone();
                let (site, depth, aff_d, res_d, fear_d, chip_label, cue_text) = match action {
                    HostileAction::Slap => (
                        chronicles_mind::body::Site::Head,
                        0.16,
                        -0.25,
                        0.35,
                        0.12,
                        "tampar",
                        "(menamparmu dengan keras)",
                    ),
                    HostileAction::Punch => (
                        chronicles_mind::body::Site::Chest,
                        0.34,
                        -0.40,
                        0.50,
                        0.28,
                        "pukul",
                        "(memukulmu dengan keras)",
                    ),
                    HostileAction::Part => continue,
                };
                folk.society.hurt(
                    &victim_id,
                    site,
                    depth,
                    chronicles_mind::body::Cause::Blow,
                    Some(&attacker_id),
                    chronicles_mind::society::Witnesses::Nearby,
                );
                if let Some(victim) = folk.society.get_mut(&victim_id) {
                    let bond = victim.bonds.entry(attacker_id.clone()).or_default();
                    chronicles_mind::bond::push(&mut bond.affection, aff_d, -1.0, 1.0);
                    chronicles_mind::bond::push(&mut bond.resentment, res_d, 0.0, 1.0);
                    chronicles_mind::bond::push(&mut bond.fear, fear_d, 0.0, 1.0);
                }
                talk.strike_cue = Some((
                    player.index,
                    target,
                    0.0,
                    action == HostileAction::Punch,
                ));
                let s = talk.session.as_mut().unwrap();
                if let Some(last) = s.log.last_mut().filter(|e| !e.done()) {
                    last.finish();
                }
                s.chips.push(Chip {
                    label: chip_label,
                    up: false,
                    age: 0.0,
                });
                s.wear();
                let prepared = s.conversation.prepare(&folk.society, cue_text);
                put(
                    s,
                    &folk.society,
                    Some(&speech),
                    prepared,
                    Entry::said(cue_text.to_owned()),
                    0.35,
                );
            }
            Typed::BladeToggle(pending) => {
                if blade.menu.is_some() {
                    blade.menu = None;
                    blade.pending_char = None;
                    blade.in_talk = false;
                } else if !s.leaving
                    && !ailing.lies(s.partner)
                    && blade.strike.is_none()
                    && blade.asked_none()
                {
                    s.reaching = false;
                    blade.menu = Some(s.partner);
                    blade.pending_char = pending;
                    blade.in_talk = true;
                }
            }
            Typed::BladeMove(delta) => {
                let len = blade::PLACES.len() as isize;
                blade.pick = (blade.pick as isize + delta).rem_euclid(len) as usize;
            }
            Typed::BladeCancel => {
                blade.menu = None;
                blade.pending_char = None;
                blade.in_talk = false;
            }
            Typed::BladeAbortWithText(text) => {
                let prefix = blade.pending_char.take();
                blade.menu = None;
                blade.in_talk = false;
                if (s.waiting.is_none() || s.live) && !s.ended {
                    if let Some(ch) = prefix {
                        type_into(&mut s.input, &ch.to_string(), LONGEST);
                    }
                    type_into(&mut s.input, &text, LONGEST);
                    if !talk.companions.is_empty() && talk.floor == GroupFloor::NpcBanter {
                        talk.floor = GroupFloor::AwaitingPlayer;
                        talk.banter_target = None;
                        talk.player_silent_secs = 0.;
                        if let Some(b) = &mut talk.banter {
                            b.pending_reply = None;
                            b.exchanges = 0;
                        }
                    }
                }
            }
            Typed::BladePick(k) => {
                blade.commit(s.partner, k);
                if let Some(w) = s.waiting.take()
                    && let Some(t) = w.ticket
                {
                    speech.cancel(t);
                }
                if let Some(bus) = sound.as_deref().map(soundscape::Sound::speech) {
                    s.narration.stop(bus);
                }
                struck_in_talk = true;
                break;
            }
            Typed::Reach => {
                s.reaching = !s.reaching && still;
                if s.reaching && !talk.companions.is_empty() && talk.floor == GroupFloor::NpcBanter {
                    talk.floor = GroupFloor::AwaitingPlayer;
                    talk.banter_target = None;
                    talk.player_silent_secs = 0.;
                    if let Some(b) = &mut talk.banter {
                        b.pending_reply = None;
                        b.exchanges = 0;
                    }
                }
            }
            Typed::Touch(n) => {
                s.reaching = false;
                if !talk.companions.is_empty() {
                    let bus = sound.as_deref().map(soundscape::Sound::speech);
                    talk.yield_floor_to_player(bus, true);
                    talk.question_pending = false;
                }
                let s = talk.session.as_mut().unwrap();
                if let Some(last) = s.log.last_mut().filter(|e| !e.done()) {
                    last.finish();
                }
                let Some((_, touch)) = TOUCHES.get(n).filter(|_| still) else {
                    continue;
                };
                if !talk.companions.is_empty() {
                    let target = if talk.participants().contains(&talk.touch_target) {
                        talk.touch_target
                    } else {
                        talk.session.as_ref().map_or(0, |ss| ss.partner)
                    };
                    talk.focus(target);
                    talk.pending_touch_witness = Some((target, *touch));
                    talk.pending_chime_in = None;
                    talk.pending_departure = None;
                }
                let s = talk.session.as_mut().unwrap();
                let wish = Wish {
                    touch: *touch,
                    giver: if s.conversation.offer == Some(*touch) {
                        Speaker::Npc
                    } else {
                        Speaker::Player
                    },
                    open: *touch == Touch::KissCheek,
                };
                s.wear();
                let prepared = s.conversation.prepare_touch(&folk.society, wish);
                let said = Entry::said(format!("({})", plain(wish.begins(Lang::Id))));
                put(s, &folk.society, Some(&speech), prepared, said, 0.);
            }
            Typed::Debug => talk.debug = !talk.debug,
            Typed::Tree => talk.tree = !talk.tree,
            Typed::Bow => {
                if still && s.conversation.grace(&folk.society).is_some() {
                    s.reaching = false;
                    s.wear();
                    talk.bow = Some(0.);
                    let prepared = s.conversation.prepare_bow(&folk.society);
                    let said = Entry::said("(Kamu membungkuk hormat)".into());
                    put(s, &folk.society, None, prepared, said, 0.);
                    if let Some(w) = &mut s.waiting {
                        // They let it take its time.
                        w.answer = Some(None);
                        s.pause = 2.3;
                    }
                }
            }
            Typed::Leave => {
                if !s.leaving && !s.ended && !s.log.is_empty() {
                    let (npc, me) = (s.conversation.npc.clone(), s.conversation.player.clone());
                    let lang = folk.society.lang;
                    if let Some(text) = folk.society.snubbed(&npc, &me, lang) {
                        talk.notice = Some((format!("{}: \"{text}\"", s.name), -1.));
                    }
                }
                s.leaving = true;
            }
            Typed::Back { word } => {
                if word {
                    let keep = s.input.trim_end().rfind(' ').map_or(0, |i| i + 1);
                    s.input.truncate(keep);
                } else {
                    s.input.pop();
                }
            }
            // The next line can be typed while the reply is being spoken.
            Typed::Text(text) if (s.waiting.is_none() || s.live) && !s.ended => {
                s.reaching = false;
                type_into(&mut s.input, &text, LONGEST);
                if !talk.companions.is_empty() && talk.floor == GroupFloor::NpcBanter {
                    talk.floor = GroupFloor::AwaitingPlayer;
                    talk.banter_target = None;
                    talk.player_silent_secs = 0.;
                    if let Some(b) = &mut talk.banter {
                        b.pending_reply = None;
                        b.exchanges = 0;
                    }
                }
            }
            Typed::Text(_) => {}
            Typed::Send => {
                if !s.input.trim().is_empty() && talk.banter_target.is_some() {
                    if let Some(last) = s.log.last_mut().filter(|e| !e.done()) {
                        last.finish();
                    }
                    if let Some(bus) = sound.as_deref().map(soundscape::Sound::speech) {
                        s.narration.stop(bus);
                    }
                    talk.banter_target = None;
                    talk.floor = GroupFloor::AwaitingPlayer;
                    talk.player_silent_secs = 0.;
                    talk.question_pending = false;
                    if let Some(b) = &mut talk.banter {
                        b.pending_reply = None;
                        b.exchanges = 0;
                    }
                }
                if let Some(last) = s.log.last_mut().filter(|e| !e.done()) {
                    // Enter while they speak: hear the rest at once.
                    last.finish();
                } else if s.ended {
                    s.leaving = true;
                } else if (s.waiting.is_none() || s.reply_complete())
                    && !s.input.trim().is_empty()
                {
                    if s.reply_complete()
                        && let Some(mut waiting) = s.waiting.take()
                    {
                        if let Some(ticket) = waiting.ticket {
                            speech.cancel(ticket);
                        }
                        waiting.whole = Some(waiting.since);
                        let spoken = waiting.last_heard.as_ref().map(partial_spoken);
                        commit(
                            &mut folk,
                            s,
                            waiting,
                            spoken,
                            &mut talk.weary,
                            &mut together,
                        );
                        if let Some(slot) = slot.as_deref_mut()
                            && slot.autosave
                        {
                            slot.dirty = true;
                        }
                    }
                    if s.waiting.is_none() && !s.ended && !s.input.trim().is_empty() {
                        talk.question_pending = false;
                        talk.player_silent_secs = 0.;
                        if !talk.companions.is_empty() {
                            talk.floor = GroupFloor::AwaitingPlayer;
                            talk.banter_target = None;
                        }
                        let line = std::mem::take(&mut s.input).trim().to_owned();
                        let prior = s.map_offer.take();
                        if talk.debug && line.starts_with('/') {
                            command(s, &mut folk, &speech, &line);
                            continue;
                        }
                        let means = s.means.take();
                        if talk.cinematic && talk.trio.is_none() && cinematic::asks_for_work(&line, means) {
                            if talk.companions.is_empty()
                                && !together.busy(player.index)
                                && !together.busy(s.partner)
                                && !ailing.lies(player.index)
                                && !ailing.lies(s.partner)
                                && let (Some(sim), Some(c)) = (sim_session.as_deref(), control.as_deref())
                                && let Some(job) = cinematic::Job::new(&sim.0, c, player.index, s.partner)
                            {
                                job.begin(s, line, &folk, player.index);
                            } else {
                                talk.notice = Some(("Coba bicara berdua di tempat lapang.".into(), 0.));
                            }
                            continue;
                        }
                        let who = [player.index, s.partner];
                        let answer = means.is_none().then(|| {
                            sim_session.as_deref_mut().and_then(|sim| {
                                barter::answer(s,&line,player.index,&mut folk,&mut sim.0)
                            }).or_else(|| maps::answer(
                                &line, who, &folk, prior, &mut s.map_offer,
                                journal.as_deref_mut(), residents.as_deref(), sim_session.as_deref_mut(),
                                control.as_deref(), village.as_deref(),
                            ))
                                .or_else(|| recruit::answer(
                                    &line, who, &mut folk, &mut sim_session.as_deref_mut()?.0,
                                    control.as_deref()?, ailing.busy(who[1]) || together.busy(who[1]),
                                ))
                                .or_else(|| guard::answer(&mut folk, who, &line))
                                .or_else(|| healer::answer(&mut folk, sim_session.as_deref_mut()?, who, &line))
                        }).flatten();
                        let said = answer.map(|spoken| (Vec::new(), spoken)).or_else(|| {
                            let sim = sim_session.as_deref_mut()?;
                            let planks = timber.as_deref_mut().map(|t| &mut t.planks);
                            let (reply, spoken) =
                                hire::answer(&mut folk, &mut sim.0, who, planks, &line, means)?;
                            let offers = match reply {
                                chronicles_mind::hire::Reply::Offers(list) => list,
                                _ => Vec::new(),
                            };
                            Some((offers, spoken))
                        });
                        if let Some((offers, spoken)) = said {
                            s.wear();
                            s.work = offers;
                            let prepared = s.conversation.prepare(&folk.society, &line);
                            let long = 0.25 + line.chars().count() as f32 / 26.;
                            put(s, &folk.society, None, prepared, Entry::said(line), long);
                            if talk.cinematic {
                                s.voice_question(&folk, player.index);
                            }
                            if let Some(w) = &mut s.waiting {
                                w.answer = Some(Some(spoken));
                                w.whole = Some(0.);
                            }
                            if let Some(slot) = slot.as_deref_mut()
                                && slot.autosave
                            {
                                slot.dirty = true;
                            }
                            continue;
                        }
                        s.work.clear();
                        if !talk.companions.is_empty() {
                            use chronicles_mind::dialogue::{analyze::analyze, group};
                            let participants = talk.participants();
                            let participant_ids: Vec<CharacterId> =
                                participants.iter().map(|&i| folk.mind(i).clone()).collect();
                            let probe = analyze(&line, folk.society.era, folk.society.lang, "", &[]);
                            let addressed =
                                group::route_turn(&folk.society, &participant_ids, 0, &line, &probe);
                            let target_partner = participants[addressed.primary];
                            talk.focus(target_partner);
                            let other_names: Vec<String> = participants
                                .iter()
                                .filter(|&&i| i != target_partner)
                                .map(|&i| roster::name(i).to_owned())
                                .collect();
                            let player_name = roster::name(player.index).to_owned();
                            let lang = folk.society.lang;
                            let s = talk.session.as_mut().unwrap();
                            s.wear();
                            let mut prepared = s.conversation.prepare(&folk.society, &line);
                            let departure = group::detect_departure(
                                &line,
                                &prepared.analysis,
                                !addressed.open_to_all,
                                prepared.preview.stance,
                                prepared.preview.ends,
                            );
                            let banter_ctx = group::recent_banter_note(&talk.recent_banter);
                            let with_banter = |note: String| {
                                if banter_ctx.is_empty() {
                                    note
                                } else {
                                    format!("{banter_ctx}\n\n{note}")
                                }
                            };
                            if let Some(reason) = departure {
                                let fb = group::departure_fallback(&player_name, reason, lang);
                                prepared = prepared
                                    .with_group(&with_banter(group::departure_note(reason)), Some(fb));
                                talk.pending_departure = Some((target_partner, reason));
                                talk.pending_chime_in = None;
                            } else if !addressed.open_to_all {
                                prepared = prepared.with_group(
                                    &with_banter(group::group_direct_note(&s.name, &other_names)),
                                    None,
                                );
                                talk.pending_chime_in = None;
                                talk.pending_departure = None;
                            } else {
                                prepared = prepared.with_group(
                                    &with_banter(group::group_open_note(&s.name, &other_names)),
                                    None,
                                );
                                talk.pending_chime_in = addressed
                                    .second
                                    .map(|idx| (participants[idx], line.clone(), true));
                                talk.pending_departure = None;
                            }
                            let news = prepared.analysis.news.as_ref();
                            s.grave |= news.is_some_and(|n| n.what == What::Despair);
                            let long = 0.25 + line.chars().count() as f32 / 26.;
                            put(
                                s,
                                &folk.society,
                                Some(&speech),
                                prepared,
                                Entry::said(line),
                                long,
                            );
                            if talk.cinematic {
                                s.voice_question(&folk, player.index);
                            }
                        } else {
                            s.wear();
                            let prepared = s.conversation.prepare(&folk.society, &line);
                            let news = prepared.analysis.news.as_ref();
                            s.grave |= news.is_some_and(|n| n.what == What::Despair);
                            let long = 0.25 + line.chars().count() as f32 / 26.;
                            put(
                                s,
                                &folk.society,
                                Some(&speech),
                                prepared,
                                Entry::said(line),
                                long,
                            );
                            if talk.cinematic {
                                s.voice_question(&folk, player.index);
                            }
                        }
                    }
                }
            }
        }
    }
    if struck_in_talk {
        talk.session = None;
        talk.clear_group();
        talk.depth = 0.;
        if std::mem::take(&mut talk.held_clock)
            && let Some(clock) = clock.as_deref_mut()
        {
            clock.unpause();
        }
        return;
    }
    let Some(s) = talk.session.as_mut() else {
        return;
    };
    if s.leaving {
        blade.menu = None;
        blade.pending_char = None;
        blade.in_talk = false;
    }
    // The person thinks it over for as long as their wits need, then speaks
    // the reply as the voice writes it. The voice answers, fails, or takes
    // too long; the mind always has a reply.
    if let Some(mut waiting) = s.waiting.take() {
        waiting.since += dt;
        if waiting.ticket.is_none()
            && waiting.answer.is_none()
            && matches!(speech.state(), VoiceState::Ready(_))
        {
            waiting.ticket = speech.ask(
                Conversation::system(),
                &s.conversation.dossier,
                waiting.turn.moment(),
            );
            waiting.asked = waiting.since;
        }
        if waiting.answer.is_none() {
            // A model that is still being loaded keeps nobody waiting.
            let loads = matches!(speech.state(), VoiceState::Starting) && waiting.since > LOADS;
            let silent = waiting.ticket.is_some()
                && waiting.heard.is_none()
                && waiting.since - waiting.asked > HEARING;
            waiting.answer = match waiting.ticket {
                _ if s.leaving || silent || loads || waiting.since > PATIENCE => Some(None),
                _ if matches!(speech.state(), VoiceState::Off(_)) => Some(None),
                Some(ticket) => match speech.take(ticket) {
                    Some(Ok(spoken)) => Some(Some(spoken)),
                    Some(Err(e)) => {
                        if !e.is_transient() {
                            speech.silence(e.to_string());
                        }
                        Some(None)
                    }
                    None => None,
                },
                None => None,
            };
            match (&waiting.answer, waiting.ticket) {
                (Some(Some(_)), _) => waiting.whole = Some(waiting.since),
                // The mind answers alone: the voice can stop.
                (Some(None), Some(ticket)) => speech.cancel(ticket),
                _ => {}
            }
        }
        let heard = waiting
            .ticket
            .filter(|_| waiting.answer.is_none())
            .and_then(|t| speech.heard(t))
            .filter(|h| !h.reply.is_empty());
        if let Some(ref h) = heard {
            if waiting.heard.is_none() {
                waiting.heard = Some(waiting.since);
            }
            if h.said && waiting.said.is_none() {
                waiting.said = Some(waiting.since);
            }
            waiting.last_heard = Some(h.clone());
        }
        if waiting.answer.is_none()
            && let Some(said_at) = waiting.said
            && s.log.last().is_some_and(|e| e.npc && e.done())
            && waiting.since - said_at >= TRAILING_GRACE
        {
            if let Some(ticket) = waiting.ticket {
                speech.cancel(ticket);
            }
            waiting.answer = Some(waiting.last_heard.as_ref().map(partial_spoken));
            waiting.whole = Some(waiting.since);
        }
        // Whoever is being kissed answers afterwards. Streamed AI words appear
        // promptly instead of stalling behind the full slow-wit pause.
        let ready_live = waiting.last_heard.is_some() && waiting.since >= s.pause.min(LIVE);
        if (waiting.since >= s.pause || ready_live)
            && s.asker.is_none()
            && !together.hush(s.partner)
            || s.leaving
        {
            match (waiting.answer.take(), heard) {
                (Some(spoken), _) => {
                    let outcome = commit(
                        &mut folk,
                        s,
                        waiting,
                        spoken,
                        &mut talk.weary,
                        &mut together,
                    );
                    talk.question_pending = outcome.reply.contains('?');
                    if let Some(slot) = slot.as_deref_mut()
                        && slot.autosave
                    {
                        slot.dirty = true;
                    }
                    // Queue multi-party follow-ups after the active speaker commits.
                    if let Some((depart_partner, reason)) = talk.pending_departure.take()
                        && depart_partner == s.partner
                    {
                        talk.queue.push_back(GroupStep::Depart {
                            partner: depart_partner,
                            reason,
                        });
                    }
                    if let Some((target, touch)) = talk.pending_touch_witness.take() {
                        use chronicles_mind::dialogue::group;
                        let welcomed = outcome.touch.is_some_and(|t| {
                            !matches!(
                                t.welcome,
                                chronicles_mind::dialogue::touch::Welcome::Refused(_)
                            )
                        });
                        let player_id = folk.mind(player.index).clone();
                        let target_id = folk.mind(target).clone();
                        let witness_ids: Vec<usize> = talk
                            .companions
                            .iter()
                            .map(|c| c.partner)
                            .filter(|&w| w != target)
                            .collect();
                        for witness in witness_ids {
                            let witness_id = folk.mind(witness).clone();
                            if let Some(reaction) = group::witness_touch(
                                &mut folk.society,
                                &player_id,
                                &target_id,
                                &witness_id,
                                touch,
                                welcomed,
                            ) {
                                talk.queue.push_back(GroupStep::WitnessTouch {
                                    witness,
                                    target,
                                    touch,
                                    welcomed,
                                    reaction,
                                });
                            }
                        }
                    } else if let Some((second_partner, player_line, open_to_all)) =
                        talk.pending_chime_in.take()
                        && talk.companions.iter().any(|c| c.partner == second_partner)
                    {
                        let first_speaker = s.name.clone();
                        let first_reply = outcome.reply.clone();
                        talk.queue.push_back(GroupStep::ChimeIn {
                            partner: second_partner,
                            player_line,
                            first_speaker,
                            first_reply,
                            open_to_all,
                        });
                    }
                }
                (None, Some(heard)) => {
                    speak_live(s, &folk.society, waiting.turn.stance(), &heard);
                    s.waiting = Some(waiting);
                }
                (None, None) => s.waiting = Some(waiting),
            }
        } else {
            s.waiting = Some(waiting);
        }
    }
    let sounds = sound.as_deref().map(soundscape::Sound::speech);
    let active_partner = {
        let s = talk.session.as_mut().unwrap();
        s.goes(sounds, together.busy(s.partner), dt);
        if let Some(mut job) = s.job.take() {
            job.advance(s, dt);
            s.job = Some(job);
        } else if s.asker.is_some() {
            if s.leaving || s.log.last().is_none_or(Entry::done) {
                if let Some(bus) = sounds {
                    s.narration.stop(bus);
                }
                s.asker = None;
                s.speaking = 0.;
            } else {
                s.speaking = s.speaking.max(0.25);
            }
        }
        reach(s, player.index, true, &mut together, dt);
        s.heart = together.share(s.partner).and_then(|share| stage::moved(&share));
        s.direct(dt);
        s.partner
    };
    for c in &mut talk.companions {
        c.age += dt;
        c.direct(dt);
    }
    // Drain queued multi-party turns (chime-ins, witness reactions, departures)
    // once the current speaker finishes speaking and any touch animation settles.
    let step_ready = talk.session.as_ref().is_some_and(|s| {
        s.waiting.is_none()
            && !s.leaving
            && s.log.last().is_none_or(|e| e.done())
            && !together.busy(active_partner)
            && match talk.queue.front() {
                Some(GroupStep::WitnessTouch { .. }) => s.quiet >= 0.45,
                _ => s.quiet >= 0.25,
            }
    });
    if step_ready && let Some(step) = talk.queue.pop_front() {
        use chronicles_mind::dialogue::{analyze::analyze, group};
        match step {
            GroupStep::ChimeIn {
                partner,
                player_line,
                first_speaker,
                first_reply,
                open_to_all,
            } => {
                let probe = analyze(&player_line, folk.society.era, folk.society.lang, "", &[]);
                let other_id = folk.mind(partner).clone();
                if group::should_chime_in(
                    &folk.society,
                    &other_id,
                    &player_line,
                    &first_reply,
                    &probe,
                    open_to_all,
                ) && talk.focus(partner)
                {
                    let player_name = roster::name(player.index).to_owned();
                    let lang = folk.society.lang;
                    let player_person = folk.society.get(folk.mind(player.index)).cloned();
                    let npc_person = folk.society.get(&other_id).cloned();
                    let fb = player_person
                        .zip(npc_person)
                        .map(|(pp, np)| {
                            group::group_chime_in_fallback(
                                &folk.society,
                                &np,
                                &pp,
                                &player_line,
                                &probe,
                                lang,
                            )
                        });
                    let banter_ctx = group::recent_banter_note(&talk.recent_banter);
                    let s = talk.session.as_mut().unwrap();
                    let base_note = group::group_chime_in_note(
                        &s.name,
                        &player_name,
                        &player_line,
                        &first_speaker,
                        &first_reply,
                    );
                    let note = if banter_ctx.is_empty() {
                        base_note
                    } else {
                        format!("{banter_ctx}\n\n{base_note}")
                    };
                    let prepared = s
                        .conversation
                        .prepare(&folk.society, &player_line)
                        .with_group(&note, fb);
                    put(
                        s,
                        &folk.society,
                        Some(&speech),
                        prepared,
                        Entry::said(String::new()),
                        if talk.trio.is_some() { 0. } else { 0.2 },
                    );
                }
            }
            GroupStep::WitnessTouch {
                witness,
                target,
                touch,
                welcomed,
                reaction,
            } => {
                if talk.focus(witness) {
                    let player_name = roster::name(player.index).to_owned();
                    let target_name = roster::name(target).to_owned();
                    let lang = folk.society.lang;
                    let fb = group::witness_touch_fallback(&folk.society, reaction, &player_name, lang);
                    let note = group::witness_touch_note(
                        &folk.society,
                        reaction,
                        &player_name,
                        &target_name,
                        touch,
                        welcomed,
                    );
                    let s = talk.session.as_mut().unwrap();
                    let prepared = s
                        .conversation
                        .prepare(&folk.society, "")
                        .with_group(&note, Some(fb));
                    put(
                        s,
                        &folk.society,
                        Some(&speech),
                        prepared,
                        Entry::said(String::new()),
                        0.25,
                    );
                }
            }
            GroupStep::Depart { partner, reason } => {
                let departed = roster::name(partner);
                talk.remove_companion(partner);
                if let (Some(sim), Some(ctrl)) = (sim_session.as_deref_mut(), control.as_deref()) {
                    folk.release(&mut sim.0, &ctrl.area, partner);
                    let _ = folk.seek(&mut sim.0, &ctrl.area, partner, folk::Folk::home(partner));
                }
                let why = match reason {
                    chronicles_mind::dialogue::group::DepartureReason::RemindedOfErrand => {
                        "pergi mengurus keperluannya"
                    }
                    _ => "meninggalkan percakapan",
                };
                talk.notice = Some((format!("{departed} {why}"), 0.));
            }
        }
    }
    if !talk.companions.is_empty() && blade.menu.is_none() {
        step_group_banter(talk, &mut folk, player.index, &together, dt);
    }
    if talk.session.as_ref().is_some_and(|s| {
        s.pending_carry_exit
            && !s.leaving
            && s.waiting.is_none()
            && s.log.last().is_none_or(|e| e.done())
            && s.quiet >= 0.4
    }) && let Some(s) = talk.session.as_mut()
    {
        s.pending_carry_exit = false;
        s.leaving = true;
    }
    let s = talk.session.as_ref().unwrap();
    let goes = talk.trio.is_none() && !together.busy(s.partner) && s.departs();
    let should_end = goes || s.ended && s.quiet > LINGER + 1.8 * f32::from(s.act.cue == Cue::Cry);
    let mut leaving = s.leaving;
    if should_end {
        if !talk.companions.is_empty() {
            let exiting = s.partner;
            talk.remove_companion(exiting);
            if let (Some(sim), Some(ctrl)) = (sim_session.as_deref_mut(), control.as_deref()) {
                folk.release(&mut sim.0, &ctrl.area, exiting);
                let _ = folk.seek(&mut sim.0, &ctrl.area, exiting, folk::Folk::home(exiting));
            }
            leaving = false;
        } else {
            leaving = true;
            talk.session.as_mut().unwrap().leaving = true;
        }
    }
    if leaving && talk.depth <= 0. {
        let exiting_ids: Vec<usize> = talk
            .session
            .iter()
            .chain(talk.companions.iter())
            .map(|s| s.partner)
            .collect();
        if let (Some(sim), Some(ctrl)) = (sim_session.as_deref_mut(), control.as_deref()) {
            for idx in exiting_ids {
                if folk.along(idx) && !together.busy(idx) && !folk.bound(idx) {
                    folk.release(&mut sim.0, &ctrl.area, idx);
                }
            }
        }
        talk.session = None;
        talk.clear_group();
        if std::mem::take(&mut talk.held_clock)
            && let Some(clock) = clock.as_deref_mut()
        {
            clock.unpause();
        }
    }
    if talk.trio.is_some() {
        cinematic::sync(talk, player.index, dt);
    }
}

/// Drive ongoing NPC-to-NPC banter inside a multi-party conversation until
/// it naturally invites the player's turn or the player begins typing.
fn step_group_banter(
    talk: &mut Talk,
    folk: &mut folk::Folk,
    player_index: usize,
    together: &Together,
    dt: f32,
) {
    let Some(active) = talk.session.as_ref() else {
        return;
    };
    if active.waiting.is_some()
        || active.leaving
        || active.ended
        || active.reaching
        || !talk.queue.is_empty()
        || together.busy(active.partner)
    {
        return;
    }
    if !active.input.is_empty() {
        talk.floor = GroupFloor::AwaitingPlayer;
        talk.banter_target = None;
        talk.player_silent_secs = 0.;
        return;
    }
    let line_done = active.log.last().is_none_or(|e| e.done());
    if !line_done {
        return;
    }
    let quiet = active.quiet;
    if talk.floor == GroupFloor::AwaitingPlayer {
        if talk.question_pending || talk.banter.is_none() {
            return;
        }
        talk.player_silent_secs += dt;
        if talk.player_silent_secs >= 10.0 {
            talk.floor = GroupFloor::NpcBanter;
            talk.player_silent_secs = 0.;
            if let Some(b) = &mut talk.banter {
                b.cooldown = 0.6;
                b.exchanges = 0;
            }
        }
        return;
    }
    let Some(mut banter) = talk.banter.take() else {
        return;
    };
    if let Some((reply_slot, saying)) = banter.pending_reply.take() {
        if quiet >= 0.45 {
            let speaker_idx = banter.pair[reply_slot];
            let listener_idx = banter.pair[1 - reply_slot];
            if talk.focus(speaker_idx) {
                talk.banter_target = Some(listener_idx);
                let conv = &banter.convs[reply_slot];
                let prepared = conv.hear(&folk.society, &saying);
                let spoken = conv.answers(&folk.society, &saying, &prepared);
                let stance = prepared.preview.stance;
                let default_line = if folk.society.lang == Lang::Id {
                    "[calm] Ya, aku mengerti."
                } else {
                    "[calm] Yes, I understand."
                };
                let reply_raw = spoken
                    .as_ref()
                    .map(|sp| sp.reply.as_str())
                    .filter(|t| !t.trim().is_empty())
                    .or_else(|| {
                        prepared
                            .group_fallback
                            .as_ref()
                            .map(|(_, t)| t.as_str())
                    })
                    .unwrap_or(default_line);
                let mut spoken_for_log = None;
                if let Some(s) = talk.session.as_mut() {
                    s.say_raw(&folk.society, stance, reply_raw);
                    spoken_for_log = Some((s.name.clone(), reply_raw.to_owned()));
                }
                if let Some((who, raw)) = spoken_for_log {
                    talk.push_recent_banter(&who, &raw);
                }
                let teller_id = folk.mind(listener_idx).clone();
                let listener_id = folk.mind(speaker_idx).clone();
                among::settles(&mut folk.society, &teller_id, &listener_id, &saying.matter);
                banter.lines.answered(&saying.matter, stance, false);
                banter.exchanges += 1;
                banter.cooldown = 0.9;
            }
        } else {
            banter.pending_reply = Some((reply_slot, saying));
        }
    } else {
        banter.cooldown -= dt;
        if banter.cooldown <= 0. && quiet >= 0.55 {
            if banter.exchanges >= 2 {
                let speaker_idx = banter.pair[0];
                if talk.focus(speaker_idx) {
                    talk.banter_target = None;
                    let player_name = roster::name(player_index);
                    let invite = if folk.society.lang == Lang::Id {
                        format!("[curious 0.5] Bagaimana menurutmu, {player_name}?")
                    } else {
                        format!("[curious 0.5] What do you think, {player_name}?")
                    };
                    if let Some(s) = talk.session.as_mut() {
                        s.say_raw(&folk.society, Stance::Engaged, &invite);
                    }
                    talk.floor = GroupFloor::AwaitingPlayer;
                    talk.question_pending = true;
                    talk.player_silent_secs = 0.;
                    banter.exchanges = 0;
                }
            } else {
                let next = banter.lines.goes_on(&folk.society, false).or_else(|| {
                    banter.seed = banter.seed.wrapping_add(1);
                    let minds = banter.pair.map(|i| folk.mind(i).clone());
                    banter.lines = among::Chat::new(&minds[0], &minds[1], 8, banter.seed);
                    banter.lines.goes_on(&folk.society, false)
                });
                if let Some((k, saying)) = next {
                    let speaker_idx = banter.pair[k];
                    let listener_idx = banter.pair[1 - k];
                    if talk.focus(speaker_idx) {
                        talk.banter_target = Some(listener_idx);
                        let mut spoken_for_log = None;
                        if let Some(s) = talk.session.as_mut() {
                            s.says(&folk.society, &saying);
                            spoken_for_log = Some((s.name.clone(), saying.text().to_owned()));
                        }
                        if let Some((who, txt)) = spoken_for_log {
                            talk.push_recent_banter(&who, &txt);
                        }
                        banter.pending_reply = Some((1 - k, saying));
                    }
                }
            }
        }
    }
    talk.banter = Some(banter);
}

/// A resident as they wear their expressions: as quick as their mind is, and
/// with the seeds they were born with or given in the studio.
pub(super) fn persona(
    index: usize,
    cast: &figure::Cast,
    folk: Option<&folk::Folk>,
    seeds: &Seeds,
) -> Persona {
    let id = direct::actor(index);
    let seed = cast
        .profiles
        .get(&id)
        .map_or_else(|| hash_str(&id.0), |p| p.seed);
    Persona {
        seed,
        quick: folk.map_or(0.5, |f| {
            f.society
                .get(f.mind(index))
                .map_or(0.5, |p| wits::quickness(p, f.society.date))
        }),
        seeds: seeds.set(&id, seed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{direct_app, frame};
    use bevy::input::ButtonState;
    use chronicles_motion::together::Deed;

    pub(super) fn press(app: &mut App, key: Key, text: Option<&str>) {
        let window = Entity::PLACEHOLDER;
        app.world_mut().send_event(KeyboardInput {
            key_code: KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified),
            logical_key: key,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat: false,
            window,
        });
    }

    pub(super) fn type_line(app: &mut App, line: &str) {
        for c in line.chars() {
            if c == ' ' {
                press(app, Key::Space, Some(" "));
            } else {
                press(
                    app,
                    Key::Character(c.to_string().into()),
                    Some(&c.to_string()),
                );
            }
        }
        frame(app, 16);
        press(app, Key::Enter, None);
        frame(app, 16);
    }

    pub(super) fn village() -> App {
        let mut app = direct_app();
        let folk = folk::Folk::new(&app.world().resource::<SimulationSession>().0);
        app.insert_resource(folk);
        app
    }

    /// Bring Selena beside Arthur, the player.
    fn neighbours(app: &mut App) {
        let mut session = app.world_mut().resource_mut::<SimulationSession>();
        let control = direct::Control::default();
        session
            .0
            .execute(SimulationCommand::SetWalkingRoute {
                character: direct::actor(1),
                route: None,
            })
            .unwrap();
        session
            .0
            .relocate_debug(
                &direct::actor(1),
                GroundPoint { x: 10, z: 0 },
                &control.area,
            )
            .unwrap();
    }

    /// Nobody has to type: three lines lie there after everything they say,
    /// and a digit says one. Whoever writes a number writes it.
    #[test]
    fn a_whole_talk_can_be_had_by_choosing() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        let choices = |app: &mut App| -> Vec<quick::Choice> {
            for _ in 0..600 {
                let s = app.world().resource::<Talk>().session.as_ref().unwrap();
                if !s.choices().is_empty() {
                    return s.choices().to_vec();
                }
                frame(app, 50);
            }
            panic!("nothing to choose");
        };
        for k in 1..=2_usize {
            let lines = choices(&mut app);
            assert_eq!(lines.len(), 3);
            press(&mut app, Key::Character(k.to_string().into()), Some(&k.to_string()));
            frame(&mut app, 16);
            let s = app.world().resource::<Talk>().session.as_ref().unwrap();
            let mine = s.log.iter().rev().find(|e| !e.npc).unwrap();
            assert_eq!(mine.text, lines[k - 1].said);
            assert!(s.choices().is_empty() && s.input.is_empty());
        }
        choices(&mut app);
        press(&mut app, Key::Character("a".into()), Some("a"));
        press(&mut app, Key::Character("2".into()), Some("2"));
        frame(&mut app, 16);
        let s = app.world().resource::<Talk>().session.as_ref().unwrap();
        assert_eq!(s.input, "a2");
        assert!(s.choices().is_empty());
    }

    #[test]
    fn asking_for_the_map_records_the_speakers_places_without_a_voice_server() {
        use crate::planet::atlas::journal::Journal;
        let mut app = village();
        app.init_resource::<Journal>();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        assert!(app.world().resource::<Journal>().is_empty());
        type_line(&mut app, "Tunjukkan peta");
        let maps = app.world().resource::<Journal>();
        assert!(!maps.is_empty());
        assert!(maps.valid(app.world().resource::<roster::Roster>()));
    }

    #[test]
    fn cartography_requires_an_explicit_purchase_and_saves_the_receipt() {
        use crate::planet::atlas::journal::Journal;
        let mut app = village();
        app.init_resource::<Journal>();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        let coins = |app: &App| {
            let sim = &app.world().resource::<SimulationSession>().0;
            [0, 1].map(|i| sim.world().resources.balance(&direct::actor(i)).unwrap())
        };
        let before = coins(&app);
        type_line(&mut app, "Beli peta");
        assert!(app.world().resource::<Talk>().session.as_ref().unwrap().map_offer.is_some());
        assert_eq!(coins(&app), before);
        assert!(app.world().resource::<Journal>().is_empty());
        for _ in 0..400 {
            frame(&mut app, 50);
            let s = app.world().resource::<Talk>().session.as_ref().unwrap();
            if s.waiting.is_none() && s.log.last().is_some_and(Entry::done) {
                break;
            }
        }
        type_line(&mut app, "Setuju beli peta");
        let after = coins(&app);
        assert_eq!(after, [before[0] - 3, before[1] + 3]);
        let maps = app.world().resource::<Journal>();
        assert!(!maps.is_empty());
        assert!(maps.valid(app.world().resource::<roster::Roster>()));
        let receipt = serde_json::to_string(&maps).unwrap();
        let data = save::encode(app.world()).unwrap();
        app.insert_resource(Journal::default());
        save::restore(app.world_mut(), &data).unwrap();
        assert_eq!(coins(&app), after);
        assert_eq!(serde_json::to_string(app.world().resource::<Journal>()).unwrap(), receipt);
    }

    #[test]
    fn cartography_buttons_show_the_price_before_buying_and_cancel_for_free() {
        use crate::planet::atlas::journal::Journal;
        use maps::Action;

        let mut app = village();
        app.init_resource::<Journal>()
            .add_systems(Startup, maps::spawn)
            .add_systems(Update, maps::show.after(converse));
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);

        let click = |app: &mut App, want: Action| {
            let world = app.world_mut();
            let mut q = world.query::<(&Action, &Visibility, &mut Interaction)>();
            let mut found = false;
            for (action, visible, mut interaction) in q.iter_mut(world) {
                *interaction = if *action == want && *visible != Visibility::Hidden {
                    found = true;
                    Interaction::Pressed
                } else {
                    Interaction::None
                };
            }
            assert!(found, "expected a visible {want:?} button");
            world.resource_mut::<Talk>().typed.push(Typed::Click);
            frame(app, 16);
        };
        let coins = |app: &App| app.world().resource::<SimulationSession>().0.world()
            .resources.balance(&direct::actor(0)).unwrap();
        let before = coins(&app);
        for next in [Action::Cancel, Action::Confirm] {
            click(&mut app, Action::Quote);
            assert!(app.world().resource::<Journal>().is_empty());
            for _ in 0..400 {
                frame(&mut app, 50);
                let s = app.world().resource::<Talk>().session.as_ref().unwrap();
                if maps::ready(s) { break; }
            }
            let world = app.world_mut();
            assert!(world.query_filtered::<&Text, With<maps::Label>>().iter(world)
                .any(|t| t.0.contains("3 koin") || t.0.contains("3 coins")));
            assert_eq!(coins(&app), before);
            click(&mut app, next);
            if next == Action::Cancel {
                assert_eq!(coins(&app), before);
                assert!(app.world().resource::<Journal>().is_empty());
            }
        }
        assert_eq!(coins(&app), before - 3);
        assert!(!app.world().resource::<Journal>().is_empty());
    }

    fn mark(cue: Cue, strength: f32, pause: f32) -> Piece {
        Piece::Mark(Mark {
            cue,
            strength,
            pause,
            voiced: true,
        })
    }

    /// Smiling, a second's thought, then worry, and a nod at the end.
    fn performance() -> Performance {
        Performance {
            pieces: vec![
                mark(Cue::Smile, 0.8, 0.),
                Piece::Words("Pagi, Kisanak.".into()),
                mark(Cue::Think, 0.7, 1.),
                Piece::Words(" Kabarku\u{2026}".into()),
                mark(Cue::Worried, 0.7, 0.2),
                Piece::Words("  ladangku   tergenang. ".into()),
                mark(Cue::Nod, 0.5, 0.),
            ],
            asides: Vec::new(),
        }
    }

    /// Whoever writes that they do not want to live any more is told where
    /// help is, whatever the listener says to it.
    #[test]
    fn despair_brings_up_where_help_is_and_nothing_else_does() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        let grave = |app: &App| {
            app.world()
                .resource::<Talk>()
                .session
                .as_ref()
                .map(|s| s.grave)
        };
        type_line(&mut app, "Aku sedih sekali hari ini");
        assert_eq!(grave(&app), Some(false));
        for _ in 0..900 {
            frame(&mut app, 33);
        }
        type_line(&mut app, "Rasanya aku ingin mati saja");
        assert_eq!(grave(&app), Some(true));
        assert!(look::HELP.is_ascii(), "the font has nothing else");
    }

    #[test]
    fn neighbouring_vowels_blend_but_stops_and_pauses_close_the_mouth() {
        let line = Entry::said("aaéiumbpa".into());
        assert_eq!(line.articulation(1.).0, mood::viseme('a'));
        assert!(line.articulation(3.5).1 < -0.8);
        assert!(line.articulation(4.5).1 > 0.9);
        for centre in [5.5, 6.5, 7.5] {
            assert_eq!(line.articulation(centre).0, 0.);
        }
        for i in 1..18 {
            let t = i as f32 * 0.5;
            let (a, b) = line.articulation(t - 0.001);
            let (c, d) = line.articulation(t + 0.001);
            assert!((a - c).abs() < 0.01 && (b - d).abs() < 0.01);
        }
        let mut split = Entry::said("iu".into());
        split.marks.push((
            1,
            Mark {
                cue: Cue::Think,
                strength: 1.,
                pause: 0.6,
                voiced: false,
            },
        ));
        assert_eq!(split.articulation(1.), (0., 0.));
        assert!(split.articulation(0.9).1 <= 0.);
        assert!(split.articulation(1.1).1 >= 0.);
    }

    #[test]
    fn a_reply_waits_at_its_pauses_and_changes_face_where_it_is_written() {
        let reply = performance();
        let mut e = Entry::performed(&reply, String::new());
        assert_eq!(e.text, "Pagi, Kisanak. Kabarku... ladangku tergenang.");
        assert_eq!(e.text, plain(&reply.text()));
        let at: Vec<usize> = e.marks.iter().map(|(i, _)| *i).collect();
        assert_eq!(at, [0, 14, 25, 45]);
        let mut t = 0_f32;
        let mut seen = Vec::new();
        while !e.done() && t < 10. {
            e.advance(20., 0.05);
            t += 0.05;
            seen.push((
                e.shown,
                e.face().map(|f| f.1.cue),
                e.holding().map(|m| m.cue),
            ));
        }
        // 45 letters at 20 a second, and 1.2 s of pauses.
        assert!((t - (45. / 20. + 1.2)).abs() < 0.06, "{t}");
        // A second's thought after the first sentence, with nothing said.
        let thought: Vec<_> = seen.iter().filter(|r| r.2 == Some(Cue::Think)).collect();
        assert!(
            (thought.len() as f32 * 0.05 - 1.).abs() < 0.08,
            "{}",
            thought.len()
        );
        assert!(thought.iter().all(|r| r.0 == 14.));
        // A smile through the first words; worry from the third sentence on.
        assert!(
            seen.iter()
                .filter(|r| r.0 < 25.)
                .all(|r| r.1 == Some(Cue::Smile))
        );
        assert!(
            seen.iter()
                .filter(|r| r.0 >= 25.)
                .all(|r| r.1 == Some(Cue::Worried))
        );
        assert_eq!(e.gesture().map(|g| g.1.cue), Some(Cue::Nod));
        assert!(e.holding().is_none());
        // Enter hears the rest at once, pauses and all.
        let mut skipped = Entry::performed(&reply, String::new());
        skipped.finish();
        assert!(skipped.done() && skipped.holding().is_none());
    }

    #[test]
    fn plain_text_is_the_same_letter_by_letter() {
        fn reference(text: &str) -> String {
            let mut out = String::new();
            for c in text.chars() {
                match c {
                    '\u{2026}' => out.push_str("..."),
                    '\u{2014}' | '\u{2013}' | '\u{2212}' => out.push('-'),
                    '\u{201C}' | '\u{201D}' | '\u{00AB}' | '\u{00BB}' => out.push('"'),
                    '\u{2018}' | '\u{2019}' | '\u{00B4}' | '`' => out.push('\''),
                    '\n' | '\r' | '\t' => out.push(' '),
                    'à' | 'á' | 'â' | 'ä' => out.push('a'),
                    'è' | 'é' | 'ê' | 'ë' => out.push('e'),
                    'ì' | 'í' | 'î' | 'ï' => out.push('i'),
                    'ò' | 'ó' | 'ô' | 'ö' => out.push('o'),
                    'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
                    c if c.is_ascii_graphic() || c == ' ' => out.push(c),
                    _ => {}
                }
            }
            out.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        for text in [
            "",
            "   ",
            "  Ya\u{2026}  \u{201C}baik\u{201D} \u{2014}\tcaf\u{e9}\n\n lagi  ",
            "\u{1F600} \u{1F600}x",
            "a\u{00A0}b \u{3000} c",
            "\u{2026}\u{2026} . ",
        ] {
            assert_eq!(plain(text), reference(text), "{text:?}");
            let words = Performance {
                pieces: vec![Piece::Words(text.into())],
                asides: Vec::new(),
            };
            assert_eq!(plain_marked(&words).0, reference(text));
        }
    }

    #[test]
    fn plain_text_keeps_to_the_font() {
        assert_eq!(
            plain("Ya\u{2026} \u{201C}baik\u{201D} \u{2014} caf\u{e9}\n  lagi"),
            "Ya... \"baik\" - cafe lagi"
        );
        assert!(plain("emoji \u{1F600} ok").is_ascii());
    }

    #[test]
    fn typed_spaces_survive_one_key_at_a_time() {
        let mut line = String::new();
        for key in [
            "S", "e", "l", "a", "m", "a", "t", " ", " ", "p", "a", "g", "i", "\u{2026}",
        ] {
            type_into(&mut line, key, LONGEST);
        }
        assert_eq!(line, "Selamat pagi...");
        let mut long = String::new();
        type_into(&mut long, &"a".repeat(LONGEST + 9), LONGEST);
        assert_eq!(long.len(), LONGEST);
    }

    #[test]
    fn arrows_and_the_wheel_turn_a_reply_back_and_type_nothing() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        press(&mut app, Key::Character("a".into()), Some("a"));
        for key in [Key::ArrowUp, Key::PageUp, Key::ArrowDown] {
            press(&mut app, key, None);
        }
        app.insert_resource(AccumulatedMouseScroll {
            unit: MouseScrollUnit::Pixel,
            delta: Vec2::Y * 80.,
        });
        frame(&mut app, 16);
        let s = app.world().resource::<Talk>().session.as_ref().unwrap();
        assert_eq!((s.input.as_str(), s.turned), ("a", 3.));
        let mut reply = Entry::said("Aku melihatnya kemarin.".into());
        reply.shown = 6.;
        assert_eq!(reply.spoken() + "|" + &reply.coming(), "Aku me|lihatnya");
    }

    #[test]
    fn cinematic_work_is_a_rehearsal_and_hands_control_back() {
        use cinematic::Beat;
        let mut app = village();
        let control = direct::Control::default();
        let partner = cinematic::stage(
            &mut app.world_mut().resource_mut::<SimulationSession>().0,
            &control,
            0,
        );
        assert!(!app.world().resource::<Talk>().cinematic);
        app.world_mut().resource_mut::<Talk>().cinematic = true;
        // Leave enough time for the regular village to send Selena to the well.
        for _ in 0..60 {
            frame(&mut app, 50);
        }
        assert_eq!(app.world().resource::<Talk>().near, Some(partner));
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Ada pekerjaan untukku?");
        let mut phases = Vec::new();
        for _ in 0..340 {
            let talk = app.world().resource::<Talk>();
            let Some(s) = &talk.session else { break };
            let job = s.job.expect("preview handles a work request");
            assert!(s.waiting.is_none() && s.work.is_empty());
            if phases.last() != Some(&job.beat) {
                phases.push(job.beat);
            }
            if job.beat == Beat::Listen {
                assert_eq!(s.log.len(), 3);
                assert!(s.log[2].text.contains("Petinya") && s.log[2].done());
            }
            frame(&mut app, 50);
        }
        assert_eq!(
            phases,
            [Beat::Ask, Beat::Smile, Beat::Offer, Beat::Load, Beat::Listen]
        );
        let talk = app.world().resource::<Talk>();
        assert!(talk.session.is_none() && !talk.held_clock && talk.depth == 0.);
        let society = &app.world().resource::<folk::Folk>().society;
        assert!(society.board.open.is_none());
        assert!(!cinematic::subtitled(talk));
    }

    #[test]
    fn cinematic_question_voices_the_player_without_moving_the_residents_lips() {
        let mut app = village();
        neighbours(&mut app);
        app.world_mut().resource_mut::<Talk>().cinematic = true;
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Ada pekerjaan untukku?");
        let mut talk = app.world_mut().resource_mut::<Talk>();
        let s = talk.session.as_mut().unwrap();
        let mut job = s.job.unwrap();
        assert_ne!(s.asker.unwrap().seed, s.speaker.seed);
        let bus = voice::Channel::default();
        let mut reader = voice::Reader::default();
        let volume = std::sync::atomic::AtomicU32::new(1_f32.to_bits());
        s.narration.engine = voice::Engine::Tube;
        let mut audible = false;
        for _ in 0..500 {
            s.goes(Some(&bus), false, 0.01);
            assert!(s.resident_frame().is_none());
            assert_eq!(s.typed_line().unwrap().1, s.log[0].shown);
            for _ in 0..240 {
                audible |= reader.sample(&bus, &volume).abs() > 1e-5;
            }
            job.advance(s, 0.01);
            s.job = Some(job);
            if job.beat != cinematic::Beat::Ask {
                break;
            }
        }
        assert!(audible && s.log[0].done() && bus.free());
        assert_eq!(job.beat, cinematic::Beat::Smile);
    }

    #[test]
    fn cinematic_escape_releases_the_camera_and_stops_the_lines() {
        let mut app = village();
        app.init_resource::<Time<Virtual>>();
        neighbours(&mut app);
        app.world_mut().resource_mut::<Talk>().cinematic = true;
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        press(&mut app, Key::F2, None);
        for _ in 0..55 {
            frame(&mut app, 50);
        }
        assert!(session(&app).job.is_some());
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        press(&mut app, Key::Escape, None);
        for _ in 0..16 {
            frame(&mut app, 50);
        }
        assert!(!app.world().resource::<Talk>().still());
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    }

    #[test]
    fn talking_holds_the_world_and_the_mind_answers_without_a_voice() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        assert_eq!(app.world().resource::<Talk>().near, Some(1));
        let tick = app.world().resource::<SimulationSession>().0.tick();
        let before = app
            .world()
            .resource::<folk::Folk>()
            .society
            .get(&direct_mind(&app, 1))
            .unwrap()
            .bonds
            .get(&direct_mind(&app, 0))
            .cloned();
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        assert!(app.world().resource::<Talk>().still());
        // Typing never walks: D is a letter here, not a step east.
        type_line(&mut app, "Selamat pagi Selena, apa kabar?");
        for _ in 0..200 {
            frame(&mut app, 50);
        }
        let world = app.world();
        assert_eq!(
            world.resource::<SimulationSession>().0.tick(),
            tick,
            "the world stood still"
        );
        let talk = world.resource::<Talk>();
        let s = talk.session.as_ref().unwrap();
        assert_eq!(s.log.len(), 2);
        assert!(!s.log[0].npc && s.log[1].npc);
        assert!(s.log[1].done() && !s.log[1].text.is_empty());
        assert!(s.stance.is_some());
        assert_eq!(crate::tests::where_is(&app, 0), GroundPoint { x: 0, z: 0 });
        let after = app
            .world()
            .resource::<folk::Folk>()
            .society
            .get(&direct_mind(&app, 1))
            .unwrap()
            .bonds
            .get(&direct_mind(&app, 0))
            .cloned();
        assert_ne!(before, after, "the mind remembers the talk");
        // Esc lets the scene go and the world moves again.
        press(&mut app, Key::Escape, None);
        for _ in 0..30 {
            frame(&mut app, 50);
        }
        assert!(!app.world().resource::<Talk>().still());
        frame(&mut app, 1000);
        assert!(app.world().resource::<SimulationSession>().0.tick() > tick);
    }

    #[test]
    fn the_partner_faces_the_player_and_moves_its_lips_while_speaking() {
        let mut app = village();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Halo");
        let mut spoke = false;
        // Long enough for the slowest pause, a pause before the first word
        // and the first letters.
        for _ in 0..600 {
            frame(&mut app, 16);
            let world = app.world_mut();
            let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
            for (r, pose) in q.iter(world) {
                if r.0 == direct::actor(1) {
                    assert!(pose.direction.awake);
                    assert!(pose.direction.toward.is_some());
                    spoke |= pose.direction.speech > 0.3;
                }
            }
        }
        assert!(spoke);
    }

    fn session(app: &App) -> &Session {
        app.world().resource::<Talk>().session.as_ref().unwrap()
    }

    #[test]
    fn player_articulates_a_question_then_listens_with_a_closed_jaw() {
        let mut app = village();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        let player = direct::actor(app.world().resource::<market::Player>().index);
        let shown = |app: &mut App| {
            let world = app.world_mut();
            let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
            q.iter(world)
                .find(|(r, _)| r.0 == player)
                .map(|(_, p)| p.direction)
                .unwrap()
        };
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            let s = talk.session.as_mut().unwrap();
            s.log.push(Entry::said("Memang?".into()));
            s.speaking = 0.25 + 7. / 26.;
        }
        let mut accented = false;
        for _ in 0..32 {
            frame(&mut app, 16);
            let d = shown(&mut app);
            if d.articulating {
                accented |= d.stress > 0.35 && d.mood.arch.max_element() > 0.2;
                assert_eq!(d.mood.open, 0.);
            }
        }
        assert!(accented);
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            let s = talk.session.as_mut().unwrap();
            s.preview = Some((Cue::Smile, 0));
            s.preview_started = s.age;
        }
        frame(&mut app, 16);
        let first = shown(&mut app);
        for _ in 0..34 {
            frame(&mut app, 16);
        }
        let answer = shown(&mut app);
        assert!(answer.mood.smile > first.mood.smile);
        assert!(answer.look.is_some() && !answer.articulating);
        assert_eq!(answer.speech, 0.);
    }

    #[test]
    fn the_listener_changes_face_mid_reply_and_stops_to_think_with_closed_lips() {
        let mut app = village();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            let s = talk.session.as_mut().unwrap();
            s.log.push(Entry::performed(&performance(), String::new()));
            s.quiet = 0.;
        }
        let mut seen: Vec<(Cue, f32, Expression, f32)> = Vec::new();
        for _ in 0..400 {
            frame(&mut app, 20);
            let (cue, shown) = {
                let s = session(&app);
                (s.act.cue, s.log.last().unwrap().shown)
            };
            let world = app.world_mut();
            let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
            let d = q
                .iter(world)
                .find(|(r, _)| r.0 == direct::actor(1))
                .map(|(_, p)| p.direction)
                .unwrap();
            seen.push((cue, shown, d.mood, d.speech));
        }
        // A smile, a thought, worry, and then back to how they listen.
        let mut order: Vec<Cue> = seen.iter().map(|r| r.0).collect();
        order.dedup();
        let first = |cue| order.iter().position(|c| *c == cue).unwrap();
        assert!(first(Cue::Smile) < first(Cue::Think), "{order:?}");
        assert!(first(Cue::Think) < first(Cue::Worried), "{order:?}");
        assert_ne!(
            order.last(),
            Some(&Cue::Worried),
            "the face settles: {order:?}"
        );
        // The thought holds the words for about a second, lips still...
        let thinking: Vec<_> = seen.iter().filter(|r| r.0 == Cue::Think).collect();
        let held = thinking.len() as f32 * 0.02;
        assert!((0.8..1.3).contains(&held), "{held}");
        assert!(thinking.iter().all(|r| r.1 == 14. && r.3 == 0.));
        // ...while the eyes go where this person's thoughts go.
        assert!(thinking.windows(2).any(|w| w[0].2.gaze != w[1].2.gaze));
        // They smile as they begin and are worried as they end.
        let smiling = seen
            .iter()
            .find(|r| r.0 == Cue::Smile && r.1 >= 12.)
            .unwrap();
        assert!(smiling.2.smile > 0.15, "{:?}", smiling.2);
        let worried = seen
            .iter()
            .find(|r| r.0 == Cue::Worried && r.1 > 30.)
            .unwrap();
        assert!(worried.2.inner > 0.15, "{:?}", worried.2);
    }

    #[test]
    fn a_seed_given_in_the_studio_is_the_face_they_show_in_life() {
        use chronicles_mind::soul::Emotion;
        let mut app = village();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        neighbours(&mut app);
        let mood = |app: &mut App| {
            let world = app.world_mut();
            let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
            q.iter(world)
                .find(|(r, _)| r.0 == direct::actor(1))
                .map(|(_, p)| p.direction.mood)
                .unwrap()
        };
        let give = |app: &mut App, cue, seed| {
            let id = direct::actor(1);
            let person = app.world().resource::<figure::Cast>().profiles[&id].seed;
            app.world_mut()
                .resource_mut::<Seeds>()
                .give(&id, person, cue, seed);
            frame(app, 0);
        };
        // Going about the village, glad of something.
        frame(&mut app, 16);
        let mind = direct_mind(&app, 1);
        app.world_mut()
            .resource_mut::<folk::Folk>()
            .society
            .get_mut(&mind)
            .unwrap()
            .affect
            .feel(Emotion::Joy, 0.9);
        frame(&mut app, 0);
        let glad = mood(&mut app);
        assert!(glad.smile > 0., "{glad:?}");
        give(&mut app, Cue::Angry, 77);
        assert_eq!(mood(&mut app), glad, "only the anger was changed");
        give(&mut app, Cue::Smile, 482_913);
        assert_ne!(mood(&mut app), glad);
        // And talking: the smile the reply opens with is the one given.
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            let s = talk.session.as_mut().unwrap();
            s.log.push(Entry::performed(&performance(), String::new()));
            s.quiet = 0.;
        }
        // Before the quickest tongue is through with the first sentence.
        for _ in 0..12 {
            frame(&mut app, 20);
        }
        assert_eq!(session(&app).act.cue, Cue::Smile);
        let smiling = mood(&mut app);
        give(&mut app, Cue::Angry, 78);
        assert_eq!(mood(&mut app), smiling);
        give(&mut app, Cue::Smile, 11);
        let other = mood(&mut app);
        assert_ne!(other, smiling);
        give(&mut app, Cue::Smile, 482_913);
        assert_eq!(mood(&mut app), smiling, "and it stays theirs");
    }

    #[test]
    fn the_listener_thinks_for_their_own_pause_then_speaks_at_their_own_pace() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Apa kabar?");
        let (pause, pace) = (session(&app).pause, session(&app).pace);
        assert!((wits::LEAST_PAUSE..=wits::SLOW_PAUSE).contains(&pause), "{pause}");
        assert!((26.0..=50.0).contains(&pace), "{pace}");
        // The line went out on the last frame of typing; 16 ms are thought.
        let mut waited = 0.016;
        while session(&app).log.len() < 2 {
            assert!(session(&app).thinking().is_some());
            frame(&mut app, 20);
            waited += 0.02;
            assert!(waited < pause + 0.05, "still thinking after {waited} s");
        }
        assert!(
            waited >= pause - 0.001,
            "answered after {waited} s of {pause}"
        );
        let shown = session(&app).log[1].shown;
        // Pauses aside (they have their own test), the words come at the
        // listener's own pace.
        app.world_mut()
            .resource_mut::<Talk>()
            .session
            .as_mut()
            .unwrap()
            .log[1]
            .marks
            .retain(|(_, m)| m.pause == 0.);
        frame(&mut app, 100);
        let reply = &session(&app).log[1];
        let expected = (shown + pace * 0.1).min(reply.text.chars().count() as f32);
        assert!(
            (reply.shown - expected).abs() < 0.01,
            "{} letters, not {expected}",
            reply.shown
        );
    }

    /// Shapes the mind of resident `i` for a test: how quick to anger they
    /// are, how soft, and how dear the player is to them.
    fn shape(app: &mut App, i: usize, [fire, soft, love]: [f32; 3]) {
        let (them, me) = (direct_mind(app, i), direct_mind(app, 0));
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let p = folk.society.get_mut(&them).unwrap();
        p.traits.agreeableness = 1. - fire;
        p.traits.emotionality = soft;
        p.traits.extraversion = 0.6;
        p.psyche.formed = false;
        p.dispositions.clear();
        p.affect = Default::default();
        let b = p.bond(&me);
        b.affection = love;
        b.familiarity = 0.8;
    }

    #[test]
    fn a_sentence_that_hurts_goes_from_a_smile_through_shock_and_anger_to_tears() {
        let mut app = village();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        neighbours(&mut app);
        shape(&mut app, 1, [0.8, 0.9, 0.8]);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        app.world_mut()
            .resource_mut::<Talk>()
            .session
            .as_mut()
            .unwrap()
            .rest = (Cue::Smile, 0.6);
        for _ in 0..60 {
            frame(&mut app, 16);
        }
        assert_eq!(session(&app).act.cue, Cue::Smile);
        type_line(&mut app, "Aku benci kamu, dasar bodoh!");
        let mut order: Vec<Cue> = Vec::new();
        let (mut silent, mut tears) = (Vec::new(), 0_f32);
        let mut faces: Vec<Expression> = Vec::new();
        for _ in 0..1700 {
            frame(&mut app, 20);
            let s = session(&app);
            if order.last() != Some(&s.act.cue) {
                order.push(s.act.cue);
            }
            if s.thinking().is_some() && silent.last() != Some(&s.act.cue) {
                silent.push(s.act.cue);
            }
            let world = app.world_mut();
            let mut q = world.query::<(&ResidentVisual, &figure::Pose)>();
            let d = q
                .iter(world)
                .find(|(r, _)| r.0 == direct::actor(1))
                .map(|(_, p)| p.direction)
                .unwrap();
            tears = tears.max(d.tears);
            faces.push(d.mood);
        }
        // The smile has not dropped yet, then they start, and what rises
        // comes before the first word.
        assert_eq!(order[..2], [Cue::Smile, Cue::Surprised], "{order:?}");
        let at = |cue| order.iter().position(|c| *c == cue);
        assert!(
            at(Cue::Angry) < at(Cue::Cry) && at(Cue::Angry).is_some(),
            "{order:?}"
        );
        assert!(
            silent.contains(&Cue::Angry) && !silent.contains(&Cue::Cry),
            "{silent:?}"
        );
        // The tears run, and long after the words something of them is left.
        assert!(tears > 0.6, "{tears}");
        assert!(at(Cue::Cry) < at(Cue::Sad), "{order:?}");
        // The face never jumps from one frame to the next.
        let jump = faces
            .windows(2)
            .map(|w| {
                (w[0].brow - w[1].brow)
                    .abs()
                    .max((w[0].smile - w[1].smile).abs())
            })
            .fold(0., f32::max);
        assert!(jump < 0.35, "{jump}");
    }

    #[test]
    fn plain_talk_leaves_them_as_they_are() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Apa kabar?");
        assert!(session(&app).passage.is_empty());
        assert!(session(&app).pause <= wits::SLOW_PAUSE);
    }

    #[test]
    fn a_reply_spoken_as_it_arrives_is_finished_in_place() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Halo");
        app.world_mut()
            .resource_scope(|world, mut talk: Mut<Talk>| {
                let society = &world.resource::<folk::Folk>().society;
                let s = talk.session.as_mut().unwrap();
                let heard = |reply: &str| Partial {
                    gesture: "mengangguk".into(),
                    reply: reply.into(),
                    said: false,
                };
                speak_live(s, society, Stance::Polite, &heard("[smile] Baik, kis"));
                s.log.last_mut().unwrap().shown = 4.;
                speak_live(s, society, Stance::Polite, &heard("[smile] Baik, kisanak."));
                // What was already said is never taken back.
                speak_live(
                    s,
                    society,
                    Stance::Polite,
                    &heard("Bukan begitu maksud hamba."),
                );
                assert_eq!(s.log.len(), 2);
                assert_eq!(s.log[1].text, "Baik, kisanak.");
                assert_eq!(s.log[1].gesture, "mengangguk");
                assert_eq!(
                    s.log[1].face().map(|(at, m)| (at, m.cue)),
                    Some((0, Cue::Smile))
                );
                assert!(s.thinking().is_none() && s.working());
                assert!(
                    s.mood().is_some(),
                    "the mind's expectation shows while it speaks"
                );
            });
        // The mind's answer then takes the same place in the log.
        for _ in 0..300 {
            frame(&mut app, 20);
        }
        let s = session(&app);
        assert_eq!(s.log.len(), 2);
        assert!(s.log[1].npc && !s.live && !s.working());
        assert!(s.stance.is_some());
    }

    /// Luna, Arthur's wife, worn out at work with their children at home.
    fn tired_wife(app: &mut App) -> CharacterId {
        use chronicles_mind::person::Activity;
        use chronicles_mind::soul::Need;
        let luma = direct_mind(app, 2);
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let p = folk.society.get_mut(&luma).unwrap();
        p.doing = Activity::Work;
        p.needs.set(Need::Rest, 0.15);
        p.affect.stress = 0.5;
        luma
    }

    fn favour(app: &App, id: u64) -> chronicles_mind::favour::Favour {
        let folk = app.world().resource::<folk::Folk>();
        chronicles_mind::favour::get(&folk.society, id)
            .unwrap()
            .clone()
    }

    #[test]
    fn a_tired_wife_comes_over_speaks_first_and_thanks_the_player_for_minding_the_child() {
        use chronicles_mind::favour::{Answer, Plea};
        let mut app = village();
        let luma = tired_wife(&mut app);
        let aru = direct_mind(&app, 0);
        app.world_mut().resource_mut::<hail::Hail>().hurry();
        frame(&mut app, 16);
        assert_eq!(
            app.world().resource::<Talk>().caller,
            Some(2),
            "she sets out"
        );
        let mut near = false;
        for _ in 0..600 {
            frame(&mut app, 100);
            if app.world().resource::<Talk>().near == Some(2) {
                near = true;
                break;
            }
        }
        assert!(near, "she comes up beside the player");
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        for _ in 0..200 {
            if !session(&app).log.is_empty() {
                break;
            }
            frame(&mut app, 20);
        }
        let s = session(&app);
        assert_eq!(s.partner, 2);
        assert!(s.log.len() == 1 && s.log[0].npc, "she speaks first");
        let id = s.conversation.favour.expect("she asks for something");
        let child = match favour(&app, id).plea {
            Plea::Childcare { child } => child,
            other => panic!("{other:?}"),
        };
        let name = app
            .world()
            .resource::<folk::Folk>()
            .society
            .get(&child)
            .unwrap()
            .name
            .clone();
        assert!(s.log[0].text.contains(&name), "{}", s.log[0].text);
        // The player says yes.
        for _ in 0..200 {
            frame(&mut app, 20);
        }
        type_line(&mut app, &format!("Iya, aku akan menjaga {name}"));
        for _ in 0..300 {
            frame(&mut app, 20);
        }
        assert_eq!(favour(&app, id).answer, Answer::Promised);
        assert_eq!(session(&app).log.len(), 3);
        press(&mut app, Key::Escape, None);
        for _ in 0..40 {
            frame(&mut app, 50);
        }
        assert!(!app.world().resource::<Talk>().still());
        assert!(
            !app.world().resource::<folk::Folk>().seeking(2),
            "she goes back to her day"
        );
        // A while at home with the children keeps the promise.
        let before = app
            .world()
            .resource::<folk::Folk>()
            .society
            .get(&luma)
            .unwrap()
            .bonds[&aru]
            .affection;
        {
            let mut session = app.world_mut().resource_mut::<SimulationSession>();
            let area = direct::Control::default().area;
            session
                .0
                .relocate_debug(&direct::actor(0), folk::Folk::home(2), &area)
                .unwrap();
        }
        for _ in 0..300 {
            frame(&mut app, 100);
        }
        assert_eq!(favour(&app, id).answer, Answer::Kept);
        let after = app
            .world()
            .resource::<folk::Folk>()
            .society
            .get(&luma)
            .unwrap()
            .bonds[&aru]
            .affection;
        assert!(after > before, "{before} -> {after}");
    }

    #[test]
    fn nobody_comes_over_too_soon_and_one_who_is_not_heard_does_not_ask_again_that_day() {
        let mut app = village();
        tired_wife(&mut app);
        app.world_mut().resource_mut::<hail::Hail>().quiet();
        for _ in 0..600 {
            frame(&mut app, 100);
            assert_eq!(
                app.world().resource::<Talk>().caller,
                None,
                "not in the first minute"
            );
        }
        // A test day is a minute long: she is worn out again today.
        tired_wife(&mut app);
        app.world_mut().resource_mut::<hail::Hail>().hurry();
        frame(&mut app, 16);
        assert_eq!(app.world().resource::<Talk>().caller, Some(2));
        // The player never stops to listen.
        let mut held = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        held.press(KeyCode::ShiftLeft);
        for _ in 0..1200 {
            frame(&mut app, 100);
            if app.world().resource::<Talk>().caller.is_none() {
                break;
            }
        }
        assert_eq!(app.world().resource::<Talk>().caller, None, "she gives up");
        assert!(!app.world().resource::<folk::Folk>().seeking(2));
        app.world_mut().resource_mut::<hail::Hail>().hurry();
        frame(&mut app, 16);
        assert_eq!(
            app.world().resource::<Talk>().caller,
            None,
            "not twice in a day"
        );
    }

    /// From an acquaintance to a spouse with one key, one yes after another;
    /// what the two do for it is seen, and so is what it does to them.
    #[test]
    fn two_go_from_acquaintances_to_husband_and_wife_step_by_step() {
        use chronicles_mind::tie::Tie;
        let mut app = village();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        neighbours(&mut app);
        app.world_mut().resource_scope(|_, mut folk: Mut<folk::Folk>| tie::unwed_all(&mut folk));
        let (npc, me) = (direct_mind(&app, 1), direct_mind(&app, 0));
        {
            let society = &mut app.world_mut().resource_mut::<folk::Folk>().society;
            for (a, b) in [(&npc, &me), (&me, &npc)] {
                society.get_mut(a).unwrap().bonds.remove(b);
            }
        }
        let tie = |app: &App| tie::of(&app.world().resource::<folk::Folk>().society, &npc, &me);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        assert_eq!(tie(&app), Tie::Acquaintance);
        let mut deeds = Vec::new();
        for want in Tie::LADDER.into_iter().skip(1) {
            let step = session(&app)
                .step(&app.world().resource::<folk::Folk>().society)
                .unwrap();
            assert_eq!(step.leads_to(), Some(want));
            chronicles_mind::tie::ripen(
                &mut app.world_mut().resource_mut::<folk::Folk>().society,
                &npc,
                &me,
                step,
            );
            if want == Tie::Friend {
                // This time it is the other who asks. It is not asked for twice.
                app.world_mut().resource_mut::<Talk>().session.as_mut().unwrap()
                    .conversation.comes_for(chronicles_mind::tie::Overture::Asks(step));
            }
            press(&mut app, Key::Tab, None);
            frame(&mut app, 16);
            press(&mut app, Key::Character("0".into()), Some("0"));
            let mut faces = std::collections::BTreeSet::new();
            let before = deeds.len();
            let mut trace = Vec::new();
            let mut rest = 0;
            for tick in 0..900 {
                frame(&mut app, 33);
                let s = session(&app);
                let pair = app.world().resource::<Together>().pair(1);
                let now = (
                    pair.map(|(p, _)| (p.common.deed, p.begun(), p.common.leave.is_some())),
                    s.waiting.is_some(),
                    s.touch.is_some(),
                    s.heart.map(|h| h.0),
                    s.log.len(),
                );
                if trace.last().is_none_or(|(_, t)| *t != now) {
                    trace.push((tick, now));
                }
                if let Some((pair, _)) = pair {
                    assert!(!pair.common.resisted);
                    if deeds.last() != Some(&pair.common.deed) {
                        deeds.push(pair.common.deed);
                    }
                    faces.extend(s.heart.map(|h| format!("{:?}", h.0)));
                    rest = 0;
                } else if deeds.len() > before && s.log[s.log.len() - 1].done() {
                    // One thing may lead into the next.
                    rest += 1;
                    if rest > 30 {
                        break;
                    }
                }
            }
            assert_eq!(tie(&app), want, "{:?}", session(&app).log.last());
            assert!(want == Tie::Friend || faces.len() > 1, "{want:?}: {faces:?} {trace:?}");
        }
        assert_eq!(
            deeds,
            [
                Deed::HighFive,
                Deed::Pinky,
                Deed::Flower,
                Deed::Avow,
                Deed::Hug,
                Deed::Ring,
                Deed::Hug,
                Deed::Vows,
                Deed::Foreheads,
            ]
        );
        assert!(session(&app).step(&app.world().resource::<folk::Folk>().society).is_none());
        // And it can end.
        app.world_mut().resource_mut::<Talk>().typed.push(Typed::Hostile(HostileAction::Part));
        frame(&mut app, 16);
        assert!(tie(&app) < Tie::Smitten);
    }

    #[test]
    fn automatic_greetings_wait_for_the_survey_camera_to_return() {
        use crate::tests::keys;
        use KeyCode::*;
        let mut app = village();
        app.add_plugins(crate::viewpoint::flight::DebugFlight);
        keys(&mut app, &[ControlLeft, F10], 16);
        for _ in 0..350 {
            frame(&mut app, 100);
        }
        let talk = app.world().resource::<Talk>();
        assert!(talk.session.is_none() && talk.caller.is_none());
        assert!(app.world().resource::<crate::viewpoint::View>().surveying());
        keys(&mut app, &[Escape], 16);
        for _ in 0..1600 {
            frame(&mut app, 100);
            if app.world().resource::<Talk>().session.is_some() {
                return;
            }
        }
        panic!("greetings should resume after leaving flight");
    }

    /// Nobody touches Enter: she walks up and begins to talk.
    #[test]
    fn a_resident_comes_to_talk_and_begins_by_herself() {
        let mut app = village();
        let mut talked = false;
        for _ in 0..1600 {
            frame(&mut app, 100);
            if app.world().resource::<Talk>().session.is_some() {
                talked = true;
                break;
            }
        }
        assert!(talked, "somebody comes within three minutes");
        for _ in 0..200 {
            frame(&mut app, 20);
        }
        let s = session(&app);
        assert!(s.log.len() == 1 && s.log[0].npc && s.log[0].text.len() > 8, "{:?}", s.log);
    }

    /// The film goes with an ordinary talk as well, and what the player says
    /// is heard before the answer.
    #[test]
    fn an_ordinary_talk_is_shown_like_a_film() {
        let mut app = village();
        neighbours(&mut app);
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            talk.cinematic = true;
            talk.trio = Some(default());
        }
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Ada pekerjaan untukku?");
        assert!(session(&app).job.is_none(), "a real question about real work");
        assert!(session(&app).asker.is_some());
        let mut film = 0_f32;
        for _ in 0..600 {
            frame(&mut app, 33);
            film = film.max(app.world().resource::<Talk>().film);
            let s = session(&app);
            assert!(s.asker.is_none() || s.log.len() == 1, "nobody talks over the other");
            if !s.working() && s.log.len() == 2 && s.log[1].done() {
                break;
            }
        }
        assert_eq!(session(&app).log.len(), 2);
        assert_eq!(film, 1.);
        for _ in 0..40 {
            frame(&mut app, 33);
        }
        assert_eq!(app.world().resource::<Talk>().film, 0., "the panel is back");
    }

    fn direct_mind(app: &App, i: usize) -> CharacterId {
        app.world().resource::<folk::Folk>().mind(i).clone()
    }

    #[test]
    fn speech_sync_interpolates_llm_body_beats_and_anticipates_stress() {
        let mut app = village();
        let npc = direct_mind(&app, 1);
        let player = direct_mind(&app, 0);
        let society = &mut app.world_mut().resource_mut::<folk::Folk>().society;
        society.player = Some(player.clone());
        let place = society.get(&npc).unwrap().place;
        society.set_place(&player, place);
        let conv = Conversation::begin(society, &npc, 0.0).unwrap();
        let mut s = Session::new(society, 1, conv).unwrap();
        let mut e = Entry {
            npc: true,
            text: "Halo kawan, lihatlah badai besar datang!".into(),
            gesture: String::new(),
            shown: 1.0,
            marks: Vec::new(),
            held: None,
            strain: 0.0,
            body: vec![
                chronicles_mind::dialogue::BodyBeat {
                    w: 0,
                    tone: "warm open".into(),
                    energy: 0.35,
                    open: 0.8,
                    reach: 0.3,
                    lean: 0.1,
                    tension: 0.1,
                    height: 0.2,
                    asym: 0.2,
                },
                chronicles_mind::dialogue::BodyBeat {
                    w: 4,
                    tone: "wary tense point".into(),
                    energy: 0.9,
                    open: -0.5,
                    reach: 0.9,
                    lean: -0.3,
                    tension: 0.85,
                    height: 0.1,
                    asym: -0.8,
                },
            ],
        };
        s.log.push(e.clone());
        let mood = chronicles_motion::person::Mood::default();
        let early = s.speech_sync(&mood, Cue::Smile, 0.7, None, 42);
        assert!(early.talking);
        assert!(early.lookahead > 0.0, "lookahead should anticipate upcoming word");
        assert!(early.intent.openness > 0.2);

        // Advance shown playhead past word 4 -> intent shifts toward tense pointing beat.
        e.shown = 32.0;
        *s.log.last_mut().unwrap() = e;
        let late = s.speech_sync(&mood, Cue::Worried, 0.8, None, 42);
        assert!(late.talking);
        assert!(
            late.intent.tension > early.intent.tension + 0.25,
            "tension should rise at beat w=4: early={} late={}",
            early.intent.tension,
            late.intent.tension
        );
        assert!(late.intent.reach > early.intent.reach + 0.2);
        let _ = player;
    }

    #[test]
    fn reply_complete_releases_live_tts_and_mid_stream_stall_shows_think() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Aku mencintaimu");
        app.world_mut()
            .resource_scope(|world, mut talk: Mut<Talk>| {
                let society = &world.resource::<folk::Folk>().society;
                let s = talk.session.as_mut().unwrap();
                let partial = Partial {
                    gesture: "tersenyum".into(),
                    reply: "[smile] Aku juga.".into(),
                    said: false,
                };
                speak_live(s, society, Stance::Warm, &partial);
                s.log.last_mut().unwrap().finish();
                assert!(s.live && !s.reply_complete());
                assert!(s.mid_stream_pause());
                assert!(s.pondering());
                assert_eq!(s.want().cue, Cue::Think);

                s.goes(None, false, 0.016);
                assert!(s.narration.live);

                if let Some(w) = &mut s.waiting {
                    w.said = Some(1.0);
                    w.last_heard = Some(Partial {
                        said: true,
                        ..partial
                    });
                }
        assert!(s.reply_complete());
        assert!(!s.mid_stream_pause());
        s.goes(None, false, 0.016);
        assert!(!s.narration.live);
        });
    }

    #[test]
    fn joining_two_npc_chat_creates_three_person_conversation_and_supports_departure() {
        let mut app = village();
        {
            let mut engine = app.world_mut().remove_resource::<SimulationSession>().unwrap().0;
            let control = app.world_mut().remove_resource::<direct::Control>().unwrap();
            let mut folk = folk::Folk::new_debug_002(&engine);
            let _ = engine.relocate_debug(&direct::actor(0), GroundPoint { x: 0, z: 0 }, &control.area);
            let _ = engine.relocate_debug(&direct::actor(1), GroundPoint { x: -6, z: -12 }, &control.area);
            let _ = engine.relocate_debug(&direct::actor(2), GroundPoint { x: 6, z: -12 }, &control.area);
            let chats = init_debug_002_chat(&mut folk, &mut engine);
            app.world_mut().insert_resource(chats);
            app.world_mut().insert_resource(folk);
            app.world_mut().insert_resource(control);
            app.world_mut().insert_resource(SimulationSession(engine));
        }

        // Player enters to join Luna & Selena's ongoing conversation -> 3-person talk.
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        {
            let talk = app.world().resource::<Talk>();
            let all = talk.participants();
            assert_eq!(all.len(), 2, "expected both Luna and Selena in group talk: {all:?}");
            assert!(all.contains(&1) && all.contains(&2));
        }

        // Reminding Selena about errands routes solely to Selena and leaves only Luna with Arthur.
        type_line(&mut app, "sena bukankah hari ini kamu ada urusan?");
        for _ in 0..320 {
            frame(&mut app, 20);
        }
        let talk = app.world().resource::<Talk>();
        assert!(talk.session.is_some(), "talk should continue with Luna");
        assert!(
            talk.companions.is_empty(),
            "Selena should have departed the group conversation"
        );
        assert_eq!(
            talk.session.as_ref().unwrap().partner,
            2,
            "Luna should remain as the active conversation partner"
        );
    }

    fn debug_002_group() -> App {
        let mut app = village();
        {
            let mut engine = app.world_mut().remove_resource::<SimulationSession>().unwrap().0;
            let control = app.world_mut().remove_resource::<direct::Control>().unwrap();
            let mut folk = folk::Folk::new_debug_002(&engine);
            let _ = engine.relocate_debug(&direct::actor(0), GroundPoint { x: 0, z: 0 }, &control.area);
            let _ = engine.relocate_debug(&direct::actor(1), GroundPoint { x: -8, z: -14 }, &control.area);
            let _ = engine.relocate_debug(&direct::actor(2), GroundPoint { x: 8, z: -14 }, &control.area);
            let chats = init_debug_002_chat(&mut folk, &mut engine);
            app.world_mut().insert_resource(chats);
            app.world_mut().insert_resource(folk);
            app.world_mut().insert_resource(control);
            app.world_mut().insert_resource(SimulationSession(engine));
        }
        app
    }

    #[test]
    fn cinematic_group_tracks_banter_both_named_questions_and_exit() {
        let mut app = debug_002_group();
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            talk.cinematic = true;
            talk.trio = Some(default());
        }
        let turn = |app: &App| app.world().resource::<Talk>().trio.as_ref().unwrap().turn;
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        for _ in 0..200 {
            frame(&mut app, 50);
            if turn(&app).is_some() {
                break;
            }
        }
        let banter = turn(&app).expect("Selena and Luna continue their chat");
        assert_eq!(banter.other, 0);
        assert_ne!(banter.speaker, banter.addressed);
        for (target, text) in [(1, "Selena, apa kabarmu?"), (2, "Luna, bagaimana harimu?")] {
            type_line(&mut app, text);
            let asked = turn(&app).unwrap();
            assert_eq!((asked.speaker, asked.addressed, asked.other), (0, target, 3 - target));
            assert!(cinematic::subtitled(app.world().resource::<Talk>()));
            assert!(session(&app).asker.is_some());
            assert!(session(&app).resident_frame().is_none());
            assert!(session(&app).job.is_none());
            let mut heard = false;
            for _ in 0..400 {
                frame(&mut app, 50);
                let next = turn(&app).unwrap();
                let s = session(&app);
                if next.speaker == target {
                    assert_eq!(next.addressed, 0);
                    assert!(s.asker.is_none());
                    heard = true;
                }
                if heard && !s.working() && s.speaking_line().is_none() {
                    break;
                }
            }
            assert!(heard);
            for _ in 0..28 {
                frame(&mut app, 50);
            }
            assert!(!cinematic::subtitled(app.world().resource::<Talk>()));
        }
        press(&mut app, Key::Escape, None);
        for _ in 0..20 {
            frame(&mut app, 50);
        }
        assert!(turn(&app).is_none());
        assert!(!app.world().resource::<Talk>().still());
    }

    #[test]
    fn group_banter_continues_then_hands_floor_to_player_and_yields_on_typing() {
        let mut app = debug_002_group();
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        assert_eq!(app.world().resource::<Talk>().floor, GroupFloor::NpcBanter);
        assert!(app.world().resource::<Talk>().trio.is_none());

        let mut seen_speakers = std::collections::BTreeSet::new();
        let mut saw_banter_target = false;
        let mut handed_to_player = false;
        for _ in 0..1200 {
            frame(&mut app, 50);
            let talk = app.world().resource::<Talk>();
            if let Some(bt) = talk.banter_target {
                saw_banter_target = true;
                if let Some(s) = &talk.session {
                    seen_speakers.insert(s.partner);
                }
                assert!(bt == 1 || bt == 2);
            }
            if talk.floor == GroupFloor::AwaitingPlayer && talk.question_pending {
                handed_to_player = true;
                break;
            }
        }
        assert!(saw_banter_target, "NPCs should continue talking to each other after join");
        assert!(
            seen_speakers.len() >= 2,
            "expected alternating speakers during banter, got {seen_speakers:?}"
        );
        assert!(
            handed_to_player,
            "expected banter to invite the player's turn after exchanges"
        );
        assert!(app.world().resource::<Talk>().banter_target.is_none());

        // Starting to type during active banter immediately yields the floor to the player.
        {
            let mut folk = app.world_mut().remove_resource::<folk::Folk>().unwrap();
            let mut talk = app.world_mut().resource_mut::<Talk>();
            talk.start_group_banter(&mut folk, [2, 1], profile::SEED ^ 0xBEEF);
            app.world_mut().insert_resource(folk);
        }
        assert_eq!(app.world().resource::<Talk>().floor, GroupFloor::NpcBanter);
        press(&mut app, Key::Character("h".into()), Some("h"));
        frame(&mut app, 16);
        let talk = app.world().resource::<Talk>();
        assert_eq!(talk.floor, GroupFloor::AwaitingPlayer);
        assert!(talk.banter_target.is_none());
    }

    #[test]
    fn farewell_keeps_conversation_open_for_pressing_or_persuasion() {
        let mut app = village();
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        assert!(app.world().resource::<Talk>().session.is_some());

        type_line(&mut app, "selamat tinggal");
        for _ in 0..240 {
            frame(&mut app, 20);
        }
        let talk = app.world().resource::<Talk>();
        let s = talk.session.as_ref().expect("conversation must stay open after farewell");
        assert!(s.conversation.reluctant, "NPC should want to leave (pamit)");
        assert!(!s.ended, "session must remain open for pressing or persuasion");
    }

    #[test]
    fn whoever_said_goodbye_goes_by_themselves() {
        let mut app = village();
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "selamat tinggal");
        let mut waited = 0;
        while app.world().resource::<Talk>().session.is_some() {
            waited += 1;
            assert!(waited < 900, "they still stand there");
            frame(&mut app, 50);
        }
        assert!(waited > 100, "gone after {waited} frames");

        // Somebody who still writes is waited for.
        for _ in 0..40 {
            frame(&mut app, 50);
        }
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "sampai jumpa");
        for _ in 0..60 {
            frame(&mut app, 50);
        }
        press(&mut app, Key::Character("t".into()), Some("t"));
        for _ in 0..600 {
            frame(&mut app, 50);
        }
        assert!(app.world().resource::<Talk>().session.is_some());
    }

    #[test]
    fn refused_touch_starts_resisted_together_animation_without_hushing_protest() {
        let mut app = village();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        {
            let mut engine = app.world_mut().remove_resource::<SimulationSession>().unwrap().0;
            let control = app.world_mut().remove_resource::<direct::Control>().unwrap();
            let mut folk = folk::Folk::new_debug_002(&engine);
            let _ = engine.relocate_debug(&direct::actor(0), GroundPoint { x: 0, z: 0 }, &control.area);
            let _ = engine.relocate_debug(&direct::actor(1), GroundPoint { x: -8, z: -14 }, &control.area);
            let _ = engine.relocate_debug(&direct::actor(2), GroundPoint { x: 8, z: -14 }, &control.area);
            let chats = init_debug_002_chat(&mut folk, &mut engine);
            app.world_mut().insert_resource(chats);
            app.world_mut().insert_resource(folk);
            app.world_mut().insert_resource(control);
            app.world_mut().insert_resource(SimulationSession(engine));
        }

        // Open direct conversation with Selena (resident 1) by starting a session via touch menu.
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            talk.focus(1);
            talk.touch_target = 1;
        }
        // Trigger Tab -> 3 (Hug) on Selena (friendly but not romantic -> refused hug).
        let mut saw_resisted = false;
        press(&mut app, Key::Tab, None);
        frame(&mut app, 16);
        press(&mut app, Key::Character("3".into()), Some("3"));
        for _ in 0..80 {
            frame(&mut app, 25);
            let together = app.world().resource::<Together>();
            if let Some((pair, _)) = together.pair(1) {
                assert!(pair.common.resisted, "refused hug must run with resisted=true");
                assert!(!together.hush(1), "resisted touch must never hush protest dialogue");
                saw_resisted = true;
                break;
            }
        }
        assert!(saw_resisted, "expected refused hug on Selena to launch resisted together pair");

        // Trigger resisted Carry (Tab -> 6) on Selena (healthy male Arthur overpowers female Selena).
        let mut saw_carry = false;
        for _ in 0..240 {
            frame(&mut app, 25);
            if app.world().resource::<Together>().pair(1).is_none()
                && app
                    .world()
                    .resource::<Talk>()
                    .session
                    .as_ref()
                    .is_some_and(|s| s.waiting.is_none() && s.touch.is_none())
            {
                break;
            }
        }
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            talk.focus(1);
            talk.touch_target = 1;
            talk.queue.clear();
        }
        press(&mut app, Key::Tab, None);
        frame(&mut app, 16);
        press(&mut app, Key::Character("6".into()), Some("6"));
        for _ in 0..80 {
            frame(&mut app, 25);
            let together = app.world().resource::<Together>();
            if let Some((pair, _)) = together.pair(1)
                && pair.common.deed == chronicles_motion::together::Deed::Carry
            {
                assert!(pair.common.resisted, "refused carry must run with resisted=true");
                assert!(!together.hush(1), "resisted carry must never hush protest dialogue");
                saw_carry = true;
                break;
            }
        }
        assert!(saw_carry, "expected refused carry on Selena to launch overpowered struggling carry");
    }

    #[test]
    fn manipulation_and_milestone_chips_are_emitted_in_indonesian() {
        use chronicles_mind::bond::Romance;
        use chronicles_mind::dialogue::judge::Effect;
        use chronicles_mind::dialogue::{Manipulation, ManipulationOutcome, Tactic};
        let mut s = chronicles_mind::Society::generate(
            11,
            chronicles_mind::era::Era::Medieval,
            chronicles_mind::culture::CultureKey::RiverCurrent,
            20,
            chronicles_mind::lang::Lang::Id,
        );
        let player = s.add_player(
            "Arthur",
            chronicles_mind::soul::Sex::Male,
            28,
            chronicles_mind::soul::Rank::Commoner,
            Some("farmer"),
        );
        let npc = s
            .living()
            .find(|p| p.id != player)
            .unwrap()
            .id
            .clone();
        let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
        let mut out = conv.say(&mut s, "Kamu salah lihat kok.", |_, _, _| None);
        out.judgement.manipulation = Some(Manipulation {
            tactic: Tactic::Gaslight,
            outcome: ManipulationOutcome::Worked,
            target: None,
            margin: 0.25,
        });
        out.judgement.effects.push(Effect::Forgiven);
        out.judgement
            .effects
            .push(Effect::Romance(Romance::Courting));
        let labels: Vec<&str> = chips(&out).into_iter().map(|c| c.label).collect();
        assert!(labels.contains(&"terpedaya"), "got {labels:?}");
        assert!(labels.contains(&"memaafkan"), "got {labels:?}");
        assert!(labels.contains(&"berpacaran"), "got {labels:?}");

        out.judgement.manipulation = Some(Manipulation {
            tactic: Tactic::GuiltTrip,
            outcome: ManipulationOutcome::Backfired,
            target: None,
            margin: -0.3,
        });
        let backfire_labels: Vec<&str> = chips(&out).into_iter().map(|c| c.label).collect();
        assert!(
            backfire_labels.contains(&"sadar dimanipulasi"),
            "got {backfire_labels:?}"
        );
    }

    #[test]
    fn remove_companion_drops_witness_touch_for_removed_target() {
        let mut talk = Talk::default();
        talk.queue.push_back(GroupStep::WitnessTouch {
            witness: 1,
            target: 2,
            touch: Touch::Hug,
            welcomed: true,
            reaction: chronicles_mind::dialogue::group::TouchWitnessReaction::Teasing,
        });
        talk.queue.push_back(GroupStep::WitnessTouch {
            witness: 1,
            target: 3,
            touch: Touch::Hug,
            welcomed: true,
            reaction: chronicles_mind::dialogue::group::TouchWitnessReaction::Teasing,
        });
        talk.remove_companion(2);
        assert_eq!(talk.queue.len(), 1);
        match &talk.queue[0] {
            GroupStep::WitnessTouch { witness, target, .. } => {
                assert_eq!((*witness, *target), (1, 3));
            }
            other => panic!("unexpected remaining step: {other:?}"),
        }
    }
}
