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
use super::*;
use bevy::input::keyboard::{Key, KeyboardInput};
use chronicles_mind::dialogue::{Conversation, Outcome, Prepared, Spoken, Stance, brief};
use chronicles_mind::lang::Lang;
use chronicles_mind::rand::hash_str;
use chronicles_mind::wits;
use chronicles_voice::{Partial, Ticket, Voice, VoiceError};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, TryRecvError};

mod hail;
mod look;
mod mood;
mod preview;
pub(super) use look::{Cut, Scene};
pub(super) use mood::feeling;
pub(super) use preview::Preview;

/// How near, in metres, someone must stand to be spoken to.
const REACH: f32 = 2.2;
/// Seconds to wait for the first words once the local voice has the line,
/// before the mind answers alone.
const HEARING: f32 = 20.;
/// Seconds to wait for the whole answer, the model's loading included.
const PATIENCE: f32 = 75.;
/// The longest line the player may type.
const LONGEST: usize = 240;
/// Seconds a finished conversation lingers before the scene lets go.
const LINGER: f32 = 3.2;

/// A key pressed while the conversation has the keyboard.
#[derive(Clone, Debug, PartialEq)]
enum Typed {
    Text(String),
    Back { word: bool },
    Send,
    Leave,
    Debug,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    pub npc: bool,
    pub text: String,
    pub gesture: String,
    /// Letters revealed so far.
    pub shown: f32,
}

impl Entry {
    pub fn done(&self) -> bool {
        self.shown as usize >= self.text.chars().count()
    }

    /// The part already spoken.
    pub fn spoken(&self) -> String {
        self.text.chars().take(self.shown as usize).collect()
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
    Reply(Prepared),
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
    /// When the whole answer arrived.
    whole: Option<f32>,
}

pub(super) struct Session {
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
    /// Real seconds since the conversation opened.
    pub age: f32,
    /// Real seconds since the last line was fully spoken.
    pub quiet: f32,
    /// Seconds of the player's own lips moving after they speak.
    pub speaking: f32,
    /// A face chosen from the debug panel, shown in place of the mind's.
    pub preview: Option<usize>,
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
}

impl Session {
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

    /// Aperture and rounding of the letter currently being spoken.
    fn lips(&self) -> Option<(f32, f32)> {
        let entry = self.speaking_line()?;
        let at = entry.shown as usize;
        let c = entry.text.chars().nth(at).unwrap_or(' ');
        // Each letter opens then closes, so a run of vowels still moves.
        let phase = entry.shown.fract();
        let round = match c.to_ascii_lowercase() {
            'u' | 'w' => 1.,
            'o' => 0.78,
            'i' | 'y' => -0.85,
            'e' => -0.5,
            _ => 0.,
        };
        let pulse = 0.55 + 0.45 * (phase * std::f32::consts::PI).sin();
        Some((mood::viseme(c) * pulse, round))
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

#[derive(Resource, Default)]
pub(super) struct Talk {
    pub session: Option<Session>,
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
    /// A resident coming over, or waiting beside the player, to ask something.
    pub caller: Option<usize>,
}

impl Talk {
    /// The world is held still for a conversation.
    pub fn still(&self) -> bool {
        self.session.is_some()
    }
}

/// The logic of talking. Presentation lives in [`Scene`].
pub(super) struct Conversations;

impl Plugin for Conversations {
    fn build(&self, app: &mut App) {
        app.add_event::<KeyboardInput>()
            .init_resource::<Talk>()
            .init_resource::<Speech>()
            .init_resource::<hail::Hail>()
            .add_systems(PreUpdate, capture.after(bevy::input::InputSystem))
            .add_systems(
                Update,
                (
                    (approach, converse, hail::call)
                        .chain()
                        .after(identity::request)
                        .before(advance_simulation)
                        .run_if(resource_exists::<folk::Folk>)
                        .run_if(resource_exists::<direct::Control>),
                    faces
                        .after(advance_simulation)
                        .before(figure::animate)
                        .run_if(resource_exists::<folk::Folk>),
                ),
            );
    }
}

/// While a conversation is open the keyboard belongs to it: typed keys are
/// gathered here and every key and button is released before the game reads
/// them, so typing never walks, saves or switches anything.
fn capture(
    mut talk: ResMut<Talk>,
    mut events: EventReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
) {
    if talk.session.is_none() {
        events.clear();
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    for e in events.read() {
        if !e.state.is_pressed() {
            continue;
        }
        let typed = match &e.logical_key {
            Key::Enter => Typed::Send,
            Key::Escape => Typed::Leave,
            Key::Backspace => Typed::Back { word: ctrl },
            Key::F1 => Typed::Debug,
            Key::Space => Typed::Text(" ".into()),
            _ => match &e.text {
                Some(text) if !ctrl => Typed::Text(text.to_string()),
                _ => continue,
            },
        };
        talk.typed.push(typed);
    }
    keys.reset_all();
    if let Some(mut mouse) = mouse {
        mouse.reset_all();
    }
}

/// Add typed text to the line, kept to the font, with single spaces.
fn type_into(input: &mut String, text: &str) {
    for c in text.chars() {
        let piece = if c.is_whitespace() {
            " ".to_owned()
        } else {
            plain(&c.to_string())
        };
        for c in piece.chars() {
            let doubled = c == ' ' && (input.is_empty() || input.ends_with(' '));
            if !doubled && input.chars().count() < LONGEST {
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
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn approach(
    keys: Res<ButtonInput<KeyCode>>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    editor: Res<studio::Editor>,
    speech: Res<Speech>,
    mut clock: Option<ResMut<Time<Virtual>>>,
    mut hail: ResMut<hail::Hail>,
) {
    // The model loads as soon as the world is up, so it is ready by the
    // first conversation instead of keeping the first listener waiting.
    speech.wake();
    if talk.session.is_some() {
        return;
    }
    let engine = &session.0;
    let me = player.index;
    talk.near = None;
    if editor.open
        || control.aim.is_some()
        || control.pending.is_some()
        || !identity::alive(engine, &direct::actor(me))
    {
        return;
    }
    let Some(here) = spot(engine, me) else { return };
    // Someone who came over to ask comes first, then the nearest.
    let caller = talk.caller;
    talk.near = (0..RESIDENTS.len())
        .filter(|&i| i != me && identity::alive(engine, &direct::actor(i)))
        .filter_map(|i| spot(engine, i).map(|p| (i, p.distance(here))))
        .filter(|(_, d)| *d <= REACH)
        .min_by(|a, b| {
            (Some(a.0) != caller)
                .cmp(&(Some(b.0) != caller))
                .then(a.1.total_cmp(&b.1))
        })
        .map(|(i, _)| i);
    let Some(partner) = talk.near else { return };
    // Someone is in reach: while the player decides, the voice reads who
    // they are, so the first answer comes quickly.
    if talk.primed != Some(partner)
        && matches!(speech.state(), VoiceState::Ready(_))
        && let (Some(npc), Some(player)) = (
            folk.society.get(folk.mind(partner)),
            folk.society.get(folk.mind(me)),
        )
        && speech.prime(&brief::dossier(&folk.society, npc, player))
    {
        talk.primed = Some(partner);
    }
    if !keys.just_pressed(KeyCode::Enter) {
        return;
    }
    let crowd = (0..RESIDENTS.len())
        .filter(|&i| i != me && i != partner)
        .filter_map(|i| spot(engine, i))
        .any(|p| p.distance(here) <= REACH * 2.);
    // Someone who came over to ask speaks first.
    let calling = hail.calling(partner).cloned();
    match begin(
        &mut folk,
        me,
        partner,
        if crowd { 0.35 } else { 0. },
        &talk.weary,
    ) {
        Ok(mut session) => {
            if let Some(wish) = calling {
                hail::open(&mut folk, &mut session, wish, &speech);
                hail.answered();
                talk.caller = None;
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
        Err(note) => talk.notice = Some((note, 0.)),
    }
}

fn begin(
    folk: &mut folk::Folk,
    me: usize,
    partner: usize,
    audience: f32,
    weary: &[(CharacterId, i64)],
) -> Result<Session, String> {
    let name = RESIDENTS[partner].name.to_owned();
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
    let p = society.get(&npc).expect("the partner's mind exists");
    let quick = wits::quickness(p, society.date);
    let pace = wits::pace(p, society.date);
    let mut intro = format!("{name} sedang {}.", p.doing.name().get(Lang::Id));
    if let Some((feeling, amount)) = p.affect.dominant()
        && amount > 0.3
    {
        intro += &format!(" Ia tampak {}.", feeling.name().get(Lang::Id));
    }
    Ok(Session {
        partner,
        name,
        intro,
        conversation,
        input: String::new(),
        log: Vec::new(),
        waiting: None,
        chips: Vec::new(),
        stance: None,
        info: Vec::new(),
        moment: String::new(),
        ended: false,
        leaving: false,
        age: 0.,
        quiet: 0.,
        speaking: 0.,
        preview: None,
        show_moment: false,
        quick,
        pause: 0.,
        pace,
        live: false,
        read: false,
    })
}

/// The default font draws ASCII only: keep typographic marks readable.
pub(super) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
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

fn chips(outcome: &Outcome) -> Vec<Chip> {
    let c = outcome.changes;
    [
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
    .collect()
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
            "affection {:+.3}  respect {:+.3}  trust {:+.3}  fear {:+.3}  resentment {:+.3}",
            c.affection, c.respect, c.trust, c.fear, c.resentment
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
            "timing   thought {:.1} s   first words {}   whole answer {}   spoken at {:.0} letters/s",
            session.pause,
            heard.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s")),
            whole.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s")),
            session.pace
        ),
    ];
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
) {
    let Waiting {
        turn, heard, whole, ..
    } = waiting;
    let outcome = match turn {
        Turn::Reply(prepared) => s.conversation.commit(&mut folk.society, prepared, spoken),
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
    s.stance = Some(outcome.stance);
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
    let text = plain(&outcome.reply);
    let gesture = plain(&outcome.gesture);
    let live = std::mem::take(&mut s.live);
    match s.log.last_mut().filter(|e| live && e.npc) {
        // The reply was already being spoken as it arrived: finish it in place.
        Some(entry) => {
            let same = entry
                .text
                .chars()
                .zip(text.chars())
                .take_while(|(a, b)| a == b)
                .count();
            entry.shown = entry.shown.min(same as f32);
            entry.text = text;
            entry.gesture = gesture;
        }
        None => {
            s.log.push(Entry {
                npc: true,
                text,
                gesture,
                shown: 0.,
            });
            s.quiet = 0.;
        }
    }
    if outcome.ended {
        s.ended = true;
        weary.push((s.conversation.npc.clone(), folk.society.day));
    }
}

/// Speak what has arrived of a reply the voice is still writing.
fn speak_live(s: &mut Session, heard: &Partial) {
    let text = plain(&heard.reply);
    let gesture = plain(&heard.gesture);
    if s.live
        && let Some(entry) = s.log.last_mut()
    {
        // Replies only grow as they arrive; keep what was said.
        if text.len() > entry.text.len() && text.starts_with(&entry.spoken()) {
            entry.text = text;
        }
        entry.gesture = gesture;
    } else if !text.is_empty() {
        s.log.push(Entry {
            npc: true,
            text,
            gesture,
            shown: 0.,
        });
        s.live = true;
        s.quiet = 0.;
    }
}

/// Debug commands, typed with a leading slash while the debug panel is open.
fn command(s: &mut Session, folk: &mut folk::Folk, speech: &Speech, line: &str) {
    let mut words = line.trim_start_matches('/').split_whitespace();
    match words.next().unwrap_or("") {
        // What the listener would ask of the player, asked now.
        "minta" | "ask" => {
            use chronicles_mind::favour;
            let people: Vec<CharacterId> = (0..RESIDENTS.len()).map(|i| folk.mind(i).clone()).collect();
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
            s.info.extend(
                wishes
                    .iter()
                    .map(|(plea, urgency)| format!("  {} - urgency {urgency:.2}", plea.describe(society, Lang::Id))),
            );
            let best = wishes
                .into_iter()
                .max_by(|a, b| a.1.total_cmp(&b.1));
            match best {
                Some((plea, urgency)) if s.waiting.is_none() => hail::open(
                    folk,
                    s,
                    favour::Wish {
                        plea,
                        urgency,
                        score: urgency * willing,
                    },
                    speech,
                ),
                Some(_) => {}
                None => s.info.push(format!("{} has nothing to ask now", s.name)),
            }
        }
        "e" | "ekspresi" | "face" => {
            let rest: Vec<&str> = words.collect();
            let wanted = rest.join(" ");
            s.preview = if wanted == "off" || wanted == "mati" {
                None
            } else if wanted.is_empty() {
                Some(s.preview.map_or(0, |i| (i + 1) % look::FACES))
            } else {
                look::face_named(&wanted).or(s.preview)
            };
        }
        "suara" | "voice" => speech.toggle(),
        "prompt" | "brief" => s.show_moment = !s.show_moment,
        _ => {
            s.info = vec![
                "commands: /e [name|off] preview a face   /suara toggle the local voice   /prompt show the voice brief   /minta what they would ask, asked now"
                    .into(),
            ]
        }
    }
}

/// Type, send, wait for the voice, reveal the reply, and let the scene go.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn converse(
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    speech: Res<Speech>,
    time: Res<Time>,
    real: Option<Res<Time<Real>>>,
    mut clock: Option<ResMut<Time<Virtual>>>,
) {
    let dt = real.map_or(time.delta_secs(), |r| r.delta_secs()).min(0.1);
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
    let rate = if target > talk.depth { 2.6 } else { 3.4 };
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
        && matches!(speech.state(), VoiceState::Ready(_))
    {
        s.read = speech.prime(&s.conversation.dossier);
    }
    s.speaking = (s.speaking - dt).max(0.);
    for c in &mut s.chips {
        c.age += dt;
    }
    s.chips.retain(|c| c.age < 4.5);
    for typed in std::mem::take(&mut talk.typed) {
        match typed {
            Typed::Debug => talk.debug = !talk.debug,
            Typed::Leave => s.leaving = true,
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
                type_into(&mut s.input, &text)
            }
            Typed::Text(_) => {}
            Typed::Send => {
                if let Some(last) = s.log.last_mut().filter(|e| !e.done()) {
                    // Enter while they speak: hear the rest at once.
                    last.shown = last.text.chars().count() as f32;
                } else if s.ended {
                    s.leaving = true;
                } else if s.waiting.is_none() && !s.input.trim().is_empty() {
                    let line = std::mem::take(&mut s.input).trim().to_owned();
                    if talk.debug && line.starts_with('/') {
                        command(s, &mut folk, &speech, &line);
                        continue;
                    }
                    let prepared = s.conversation.prepare(&folk.society, &line);
                    s.moment = prepared.moment.clone();
                    s.speaking = 0.25 + line.len() as f32 / 26.;
                    s.log.push(Entry {
                        npc: false,
                        shown: line.chars().count() as f32,
                        text: line,
                        gesture: String::new(),
                    });
                    s.chips.clear();
                    let ticket = speech.ask(
                        Conversation::system(),
                        &s.conversation.dossier,
                        &prepared.moment,
                    );
                    speech.wake();
                    let key = hash_str(&s.log.last().map_or_else(String::new, |e| e.text.clone()))
                        ^ s.log.len() as u64;
                    s.pause = folk
                        .society
                        .get(&s.conversation.npc)
                        .map_or(1.2, |p| wits::pause(p, folk.society.date, key));
                    s.waiting = Some(Waiting {
                        turn: Turn::Reply(prepared),
                        ticket,
                        since: 0.,
                        asked: 0.,
                        answer: None,
                        heard: None,
                        whole: None,
                    });
                }
            }
        }
    }
    // The person thinks it over for as long as their wits need, then speaks
    // the reply as the voice writes it. The voice answers, fails, or takes
    // too long; the mind always has a reply.
    if let Some(mut waiting) = s.waiting.take() {
        waiting.since += dt;
        if waiting.ticket.is_none() && matches!(speech.state(), VoiceState::Ready(_)) {
            waiting.ticket = speech.ask(
                Conversation::system(),
                &s.conversation.dossier,
                waiting.turn.moment(),
            );
            waiting.asked = waiting.since;
        }
        if waiting.answer.is_none() {
            let silent = waiting.ticket.is_some()
                && waiting.heard.is_none()
                && waiting.since - waiting.asked > HEARING;
            waiting.answer = match waiting.ticket {
                _ if s.leaving || silent || waiting.since > PATIENCE => Some(None),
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
        if heard.is_some() && waiting.heard.is_none() {
            waiting.heard = Some(waiting.since);
        }
        if waiting.since >= s.pause || s.leaving {
            match (waiting.answer.take(), heard) {
                (Some(spoken), _) => {
                    commit(&mut folk, s, waiting, spoken, &mut talk.weary);
                }
                (None, Some(heard)) => {
                    speak_live(s, &heard);
                    s.waiting = Some(waiting);
                }
                (None, None) => s.waiting = Some(waiting),
            }
        } else {
            s.waiting = Some(waiting);
        }
    }
    if let Some(last) = s.log.last_mut()
        && !last.done()
    {
        last.shown = (last.shown + s.pace * dt).min(last.text.chars().count() as f32);
    } else {
        s.quiet += dt;
    }
    if s.ended && s.quiet > LINGER {
        s.leaving = true;
    }
    if s.leaving && talk.depth <= 0. {
        talk.session = None;
        if std::mem::take(&mut talk.held_clock)
            && let Some(clock) = clock.as_deref_mut()
        {
            clock.unpause();
        }
    }
}

/// Faces: the two speakers turn to each other and keep moving on real time;
/// the listener wears the mind's stance and moves its lips with the letters
/// it speaks. Everyone else shows, faintly, what they feel.
fn faces(
    talk: Res<Talk>,
    folk: Res<folk::Folk>,
    player: Res<market::Player>,
    mut roots: Query<(&ResidentVisual, &Transform, &mut figure::Pose)>,
) {
    let spots: Vec<(CharacterId, Vec3)> = roots
        .iter()
        .map(|(r, t, _)| (r.0.clone(), t.translation))
        .collect();
    let at = |i: usize| {
        spots
            .iter()
            .find(|(id, _)| *id == direct::actor(i))
            .map(|(_, p)| *p)
    };
    let s = talk.session.as_ref();
    for (resident, _, mut pose) in &mut roots {
        let Some(i) = (0..RESIDENTS.len()).find(|&i| resident.0 == direct::actor(i)) else {
            continue;
        };
        let felt = folk
            .society
            .get(folk.mind(i))
            .and_then(|p| p.affect.dominant());
        let feeling = felt.map_or_else(default, |(e, amount)| {
            mood::faint(mood::feeling(e), amount * 0.7)
        });
        let mut d = figure::Direction {
            mood: feeling,
            ..default()
        };
        if let Some(s) = s {
            let other = if i == s.partner {
                Some(player.index)
            } else if i == player.index {
                Some(s.partner)
            } else {
                None
            };
            if let Some(other) = other {
                d.awake = true;
                d.toward = at(other);
                if i == s.partner {
                    d.mood = match (s.preview, s.thinking(), s.mood()) {
                        (Some(k), _, _) => look::face(k),
                        (None, Some(t), _) => mood::pondering(s.quick, t).lerp(feeling, 0.25),
                        (None, None, Some(stance)) => mood::stance(stance).lerp(feeling, 0.3),
                        // Listening: brows lifted a little, attentive.
                        (None, None, None) => feeling.lerp(mood::stance(Stance::Engaged), 0.5),
                    };
                    if let Some((open, round)) = s.lips() {
                        // A bilabial can close even a surprised mouth.
                        d.mood.open = 0.;
                        d.speech = open;
                        d.mood.round = round;
                    }
                } else if s.speaking > 0. {
                    d.speech = 0.3 + 0.3 * (s.age * 19.).sin().abs();
                }
            }
        }
        if pose.direction != d {
            pose.direction = d;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{direct_app, frame};
    use bevy::input::ButtonState;

    fn press(app: &mut App, key: Key, text: Option<&str>) {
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

    fn type_line(app: &mut App, line: &str) {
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

    fn village() -> App {
        let mut app = direct_app();
        let folk = folk::Folk::new(&app.world().resource::<SimulationSession>().0);
        app.insert_resource(folk);
        app
    }

    /// Bring Sena beside Aru, the player.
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
            type_into(&mut line, key);
        }
        assert_eq!(line, "Selamat pagi...");
        let mut long = String::new();
        type_into(&mut long, &"a".repeat(LONGEST + 9));
        assert_eq!(long.len(), LONGEST);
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
        type_line(&mut app, "Selamat pagi Sena, apa kabar?");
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
        // Long enough for the slowest pause and the first letters.
        for _ in 0..360 {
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
    fn the_listener_thinks_for_their_own_pause_then_speaks_at_their_own_pace() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Apa kabar?");
        let (pause, pace) = (session(&app).pause, session(&app).pace);
        assert!((0.5..=wits::SLOW_PAUSE).contains(&pause), "{pause}");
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
        frame(&mut app, 100);
        let reply = &session(&app).log[1];
        let expected = (shown + pace * 0.1).min(reply.text.chars().count() as f32);
        assert!(
            (reply.shown - expected).abs() < 0.01,
            "{} letters, not {expected}",
            reply.shown
        );
    }

    #[test]
    fn a_reply_spoken_as_it_arrives_is_finished_in_place() {
        let mut app = village();
        neighbours(&mut app);
        frame(&mut app, 16);
        crate::tests::keys(&mut app, &[KeyCode::Enter], 16);
        type_line(&mut app, "Halo");
        {
            let mut talk = app.world_mut().resource_mut::<Talk>();
            let s = talk.session.as_mut().unwrap();
            let heard = |reply: &str| Partial {
                gesture: "mengangguk".into(),
                reply: reply.into(),
                said: false,
            };
            speak_live(s, &heard("Baik, kis"));
            s.log.last_mut().unwrap().shown = 4.;
            speak_live(s, &heard("Baik, kisanak."));
            // What was already said is never taken back.
            speak_live(s, &heard("Bukan begitu maksud hamba."));
            assert_eq!(s.log.len(), 2);
            assert_eq!(s.log[1].text, "Baik, kisanak.");
            assert_eq!(s.log[1].gesture, "mengangguk");
            assert!(s.thinking().is_none() && s.working());
            assert!(
                s.mood().is_some(),
                "the mind's expectation shows while it speaks"
            );
        }
        // The mind's answer then takes the same place in the log.
        for _ in 0..300 {
            frame(&mut app, 20);
        }
        let s = session(&app);
        assert_eq!(s.log.len(), 2);
        assert!(s.log[1].npc && !s.live && !s.working());
        assert!(s.stance.is_some());
    }

    /// Luma, Aru's wife, worn out at work with their children at home.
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
        chronicles_mind::favour::get(&folk.society, id).unwrap().clone()
    }

    #[test]
    fn a_tired_wife_comes_over_speaks_first_and_thanks_the_player_for_minding_the_child() {
        use chronicles_mind::favour::{Answer, Plea};
        let mut app = village();
        let luma = tired_wife(&mut app);
        let aru = direct_mind(&app, 0);
        app.world_mut().resource_mut::<hail::Hail>().hurry();
        frame(&mut app, 16);
        assert_eq!(app.world().resource::<Talk>().caller, Some(2), "she sets out");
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
        let name = app.world().resource::<folk::Folk>().society.get(&child).unwrap().name.clone();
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
        let before = app.world().resource::<folk::Folk>().society.get(&luma).unwrap().bonds[&aru].affection;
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
        let after = app.world().resource::<folk::Folk>().society.get(&luma).unwrap().bonds[&aru].affection;
        assert!(after > before, "{before} -> {after}");
    }

    #[test]
    fn nobody_comes_over_too_soon_and_one_who_is_not_heard_does_not_ask_again_that_day() {
        let mut app = village();
        tired_wife(&mut app);
        for _ in 0..600 {
            frame(&mut app, 100);
            assert_eq!(app.world().resource::<Talk>().caller, None, "not in the first minute");
        }
        // A test day is a minute long: she is worn out again today.
        tired_wife(&mut app);
        app.world_mut().resource_mut::<hail::Hail>().hurry();
        frame(&mut app, 16);
        assert_eq!(app.world().resource::<Talk>().caller, Some(2));
        // The player never stops to listen.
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

    fn direct_mind(app: &App, i: usize) -> CharacterId {
        app.world().resource::<folk::Folk>().mind(i).clone()
    }
}
