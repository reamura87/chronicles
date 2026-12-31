//! Voices learned from people. The networks of `chronicles_speech` read a
//! phrase at a time, on the player's own machine, while the reply is still
//! being written. A resident's voice is a mixture of the voices that come
//! with the model, drawn from their seed, and it leans towards the liveliest
//! or the gentlest of them as the mood goes.
//!
//! The model says when each letter is heard. The mouth of the other engines
//! moves on those times, and so do the captions, so all three belong to the
//! sound however slow a frame may be.
use super::{
    Cue, Frame, OUT, Speaker,
    mouth::{Mouth, STEP},
    prosody::vowel,
    speech::{Break, Manner, Sound, Speech, listed, stop},
    spell,
    strain::Strain,
    stream::{Compressor, Meter, Script, limit},
    timbre::{self, Timbre},
};
use chronicles_motion::math::unit;
use chronicles_speech::{self as model, Feeling};
use chronicles_time::DeterministicRng;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once, OnceLock, PoisonError};
use std::time::Instant;

/// Files without which the model cannot speak.
const FILES: [&str; 5] = [
    "onnx/unicode_indexer.json",
    "onnx/duration_predictor.onnx",
    "onnx/text_encoder.onnx",
    "onnx/vector_estimator.onnx",
    "onnx/vocoder.onnx",
];

/// Where `tools/voice/setup.ps1` put the model: `CHRONICLES_VOICE_HOME`, or
/// beside the program or above it, or in the workspace it was built from.
pub(super) fn folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let whole = |f: &PathBuf| FILES.iter().all(|name| f.join(name).is_file());
            if let Some(home) = std::env::var_os("CHRONICLES_VOICE_HOME") {
                return Some(PathBuf::from(home)).filter(whole);
            }
            find("tools/voice/supertonic-3", whole)
        })
        .as_deref()
}

fn find(name: &str, good: impl Fn(&PathBuf) -> bool) -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        roots.extend(exe.ancestors().skip(1).map(Path::to_path_buf));
    }
    if let Ok(dir) = std::env::current_dir() {
        roots.extend(dir.ancestors().map(Path::to_path_buf));
    }
    roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    roots.iter().map(|root| root.join(name)).find(good)
}

static MODEL: OnceLock<Option<Mutex<model::Engine>>> = OnceLock::new();

/// How feelings are acted. Without the file every voice keeps its own way.
fn acting() -> Option<&'static model::Acting> {
    static ACTING: OnceLock<Option<model::Acting>> = OnceLock::new();
    ACTING
        .get_or_init(|| {
            let path = find("tools/voice/acting.bin", |f| f.is_file())?;
            model::Acting::load(&path)
                .inspect_err(|e| eprintln!("Gaya akting suara tidak dapat dibaca: {e}"))
                .ok()
        })
        .as_ref()
}

fn load() -> Option<Mutex<model::Engine>> {
    // Leave most of the machine to the game.
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 3);
    acting();
    match model::Engine::load(folder()?, threads.clamp(2, 4)) {
        Ok(engine) => Some(Mutex::new(engine)),
        Err(e) => {
            eprintln!("Suara AI tidak dapat dimuat, memakai suara prosedural: {e}");
            None
        }
    }
}

/// Reads the model on a thread of its own, so that it is ready before anyone
/// speaks.
pub(super) fn warm() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let reading = || {
            MODEL.get_or_init(load);
        };
        let thread = std::thread::Builder::new().name("npc voice model".into());
        if folder().is_none() || thread.spawn(reading).is_err() {
            let _ = MODEL.set(None);
        }
    });
}

/// Nothing while the model is still being read, then whether it can speak.
pub(super) fn ready() -> Option<bool> {
    MODEL.get().map(Option::is_some)
}

/// Waits for the model.
pub(super) fn wait() -> bool {
    MODEL.get_or_init(load).is_some()
}

fn with<T>(work: impl FnOnce(&mut model::Engine) -> T) -> Option<T> {
    let engine = MODEL.get()?.as_ref()?;
    let mut engine = engine.lock().unwrap_or_else(PoisonError::into_inner);
    Some(work(&mut engine))
}

/// Resting pitch, brightness, warmth and liveliness of the model's voices as
/// measured on the same sentences, women first.
const HEARD: [[[f32; 4]; 5]; 2] = [
    [
        [188., 0.35, 0.60, 0.45],
        [212., 0.95, 0.30, 0.90],
        [185., 0.70, 0.40, 0.75],
        [205., 0.85, 0.25, 0.60],
        [165., 0.10, 0.95, 0.30],
    ],
    [
        [126., 0.95, 0.35, 0.95],
        [108., 0.65, 0.55, 0.55],
        [95., 0.75, 0.35, 0.40],
        [118., 0.10, 0.80, 0.50],
        [88., 0.30, 0.95, 0.35],
    ],
];

/// How somebody's voice is mixed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Blend {
    low: bool,
    /// The part each voice of their sex has in it. Sums to one, but a part
    /// may be a little less than nothing: away from that voice.
    share: [f32; 5],
    /// Another mixture, for some rows of the voice's table, and which.
    other: [f32; 5],
    rows: u64,
    /// Whose rhythm they speak in.
    beat: [f32; 5],
    /// Larger and smaller people: pitch and throat together.
    tune: f32,
    /// How fast they speak, and how much of the way they have at ease.
    haste: f32,
    ease: f32,
    /// A feeling that never quite leaves their voice: somebody cheerful, or
    /// gruff, or plaintive.
    habit: (Feeling, f32),
    old: f32,
}

impl Blend {
    pub(super) fn of(speaker: &Speaker) -> Self {
        // The voice of a boy breaks at about fourteen. Before that he speaks
        // as high as a girl.
        let man = speaker.seed >> 63 != 0;
        let low = man && speaker.age >= 14.;
        let mut rng = DeterministicRng::from_key(speaker.seed, b"npc.voice.blend");
        let mut draw = || rng.next_f64() as f32;
        // Whoever has a high voice in the other engines has one here too.
        let (middle, wide) = if man { (116_f32, 0.29) } else { (234., 0.20) };
        let place = ((speaker.base / middle).ln() / wide).clamp(-1., 1.);
        let voices = &HEARD[usize::from(low)];
        let mean = voices.iter().map(|v| v[0].ln()).sum::<f32>() / 5.;
        let mut mixture = |far: f32| {
            let mut share = voices.map(|v| {
                let own = -(-draw().clamp(1e-4, 0.9999).ln()).ln();
                (0.8 * own + 10. * place * (v[0].ln() - mean)).exp()
            });
            let sum: f32 = share.iter().sum();
            // Most people are not in the middle of all the others.
            for s in &mut share {
                *s = 0.2 + far * (*s / sum - 0.2);
            }
            share
        };
        let (share, other, beat) = (mixture(1.6), mixture(1.6), mixture(1.5));
        let rows = DeterministicRng::from_key(speaker.seed, b"npc.voice.rows").next_u64();
        let old = timbre::old(speaker);
        // Women's voices sink with the years, and men's rise a little.
        let years = if low { 0.8 } else { -1.6 } * old;
        // A child is smaller, and so is the throat.
        let young = ((18. - speaker.age) / if low { 4. } else { 13. }).clamp(0., 1.);
        let steps = 1.6 * place + 0.9 * (2. * draw() - 1.) + years + if low { 2.5 } else { 4.8 } * young;
        use Feeling::*;
        let habits = [Joy, Sorrow, Anger, Surprise, Ease];
        let habit = habits[(draw() * 5.).min(4.) as usize];
        Self {
            low,
            share,
            other,
            rows,
            beat,
            tune: (steps / 12.).exp2(),
            haste: speaker.duration.powf(-2.8).clamp(0.8, 1.24) * (1. - 0.13 * old),
            ease: 0.3 + 0.4 * draw(),
            habit: (habit, 0.30 * draw()),
            old,
        }
    }

    /// The table of numbers their voice is made from, before any feeling.
    fn voice(&self, voices: &[model::Voice], share: [f32; 5]) -> model::Voice {
        let of = |share: [f32; 5]| model::Voice::mix(voices.iter().zip(share));
        let mut own = of(share);
        own.graft(&of(self.other), |row| self.rows >> (row % 64) & 1 != 0);
        own.keep_time(&of(self.beat));
        own
    }

    /// Both mixtures together.
    fn whole(&self) -> [f32; 5] {
        std::array::from_fn(|i| 0.5 * (self.share[i] + self.other[i]))
    }

    fn heard(&self, i: usize) -> f32 {
        let voices = &HEARD[usize::from(self.low)];
        self.whole().iter().zip(voices).map(|(s, v)| s * v[i]).sum()
    }

    pub(super) fn hertz(&self) -> f32 {
        let voices = &HEARD[usize::from(self.low)];
        let ln: f32 = self
            .whole()
            .iter()
            .zip(voices)
            .map(|(s, v)| s * v[0].ln())
            .sum();
        ln.exp() * self.tune
    }

    pub(super) fn traits(&self, speaker: &Speaker) -> [(&'static str, f32); 5] {
        let share = |x: f32| x.clamp(0.04, 1.);
        let pitch = (self.hertz() / 80.).ln() / (260_f32 / 80.).ln();
        [
            ("Pitch", share(pitch)),
            ("Brightness", share(self.heard(1))),
            ("Warmth", share(self.heard(2))),
            ("Liveliness", share(self.heard(3))),
            (
                "Pace",
                share((1.11 - speaker.duration) / 0.22 - 0.4 * self.old),
            ),
        ]
    }

    /// The mixture for a mood: their own voice, a part of the way towards
    /// those that carry the feeling best.
    fn mood(&self, cue: Cue, strength: f32) -> [f32; 5] {
        use Cue::*;
        // Women: calm, bright, announcing, crisp, kind.
        // Men: lively, deep, polished, soft, warm.
        let (women, men): ([f32; 5], [f32; 5]) = match cue {
            Smile | Laugh | Proud | Smirk | Grateful => {
                ([0., 1., 0., 0., 0.], [1., 0., 0., 0., 0.])
            }
            Surprised | Curious => ([0., 0.7, 0., 0.3, 0.], [0.8, 0., 0., 0.2, 0.]),
            Angry | Annoyed | Disgust | Jealous => ([0., 0., 0.3, 0.7, 0.], [0.8, 0., 0.2, 0., 0.]),
            Determined | Cold => ([0., 0., 0.6, 0.4, 0.], [0., 0.4, 0.6, 0., 0.]),
            Afraid | Worried | Pleading | Pain => ([0., 0.2, 0., 0.8, 0.], [0.3, 0., 0., 0.7, 0.]),
            Sad | Cry | Ashamed | Tired => ([0.2, 0., 0., 0., 0.8], [0., 0., 0., 0.4, 0.6]),
            Love | Shy | Relieved => ([0., 0., 0., 0., 1.], [0., 0., 0., 0.6, 0.4]),
            _ => return self.share,
        };
        let aim = if self.low { men } else { women };
        let way = 0.45 * strength.clamp(0., 1.);
        std::array::from_fn(|i| self.share[i] + (aim[i] - self.share[i]) * way)
    }
}

/// What the feelings that were learned from actors have in this one. Nobody
/// who talks is quite without a manner: `ease` is how much of it is theirs.
fn feelings(cue: Cue, strength: f32, ease: f32) -> [(Feeling, f32); 3] {
    use Cue::*;
    use Feeling::*;
    let k = strength.clamp(0., 1.);
    let of = |a, x, b, y| [(a, x * k), (b, y * k), (Ease, ease * (1. - k))];
    match cue {
        Smile | Grateful | Proud => of(Joy, 0.9, Surprise, 0.),
        Laugh => of(Joy, 0.75, Surprise, 0.),
        Smirk => of(Joy, 0.4, Ease, 0.3),
        Love => of(Joy, 0.4, Sorrow, 0.2),
        Relieved => of(Joy, 0.5, Ease, 0.4),
        Sad => of(Sorrow, 0.85, Fear, 0.),
        Ashamed => of(Sorrow, 0.7, Fear, 0.3),
        Cry => of(Sorrow, 1., Fear, 0.25),
        Tired => of(Sorrow, 0.5, Ease, 0.4),
        Angry => of(Anger, 1., Surprise, 0.),
        Annoyed | Disgust | Jealous => of(Anger, 0.55, Ease, 0.1),
        Determined => of(Anger, 0.35, Ease, 0.2),
        Cold => of(Anger, 0.15, Ease, 0.4),
        Afraid => of(Fear, 0.85, Surprise, 0.),
        Worried => of(Fear, 0.6, Sorrow, 0.2),
        Pleading => of(Fear, 0.5, Sorrow, 0.6),
        Shy => of(Fear, 0.3, Ease, 0.3),
        Surprised => of(Surprise, 1., Joy, 0.),
        Curious => of(Surprise, 0.35, Ease, 0.3),
        Pain => of(Fear, 0.65, Anger, 0.45),
        _ => of(Ease, ease, Sorrow, 0.),
    }
}

/// Whether a feeling breaks up what is said, and how much longer the silences
/// are. The model hardly pauses. Actors are silent for a twelfth of the time
/// when they are at ease, and for a fifth to a quarter in anger, fear and
/// sorrow.
fn broken(cue: Cue, strength: f32) -> Option<f32> {
    use Cue::*;
    let longer = match cue {
        Cry => 1.5,
        Sad | Ashamed | Pleading => 1.3,
        Afraid | Pain => 1.4,
        Angry => 1.6,
        _ => return None,
    };
    (strength > 0.5).then_some(longer)
}

/// How much care a phrase is given. All voices together must never take much
/// from the game, so the work goes where it is heard. In units of one network
/// pass for each frame: 4, 6, 8 and 16.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Detail {
    /// Residents who talk with each other, some way off.
    Aside,
    /// Ordinary talk with the player.
    Plain,
    /// With feeling.
    Moved,
    /// Tears, pain, terror and rage.
    Scene,
}

impl Detail {
    fn of(cue: Cue, strength: f32, hurt: f32, aside: bool) -> Self {
        use Cue::*;
        match cue {
            _ if aside => Self::Aside,
            _ if hurt > 0. => Self::Scene,
            Cry | Pain if strength > 0.2 => Self::Scene,
            Afraid | Angry | Laugh | Pleading if strength > 0.75 => Self::Scene,
            Calm | Think | Cold | Doubt | Confused | Tired => Self::Plain,
            _ if strength > 0.3 => Self::Moved,
            _ => Self::Plain,
        }
    }

    /// When steps end, and how many of them are guided, which takes twice the
    /// work. As a recogniser hears them, 93, 99 and 99.6 letters in a hundred
    /// come through, and 99.8 with eight steps.
    fn steps(self, time: impl Fn(&[f32], usize) -> bool) -> (&'static [f32], usize) {
        const THREE: &[f32] = &[0.42, 0.75, 1.];
        const FOUR: &[f32] = &[0.354, 0.624, 0.829, 1.];
        const EIGHT: &[f32] = &[0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.];
        match self {
            Self::Aside => (THREE, 1),
            Self::Plain => (FOUR, 2),
            // The finer way, if it is sure to be done before the voice runs
            // out.
            Self::Scene if time(EIGHT, 8) => (EIGHT, 8),
            Self::Moved | Self::Scene => (FOUR, 4),
        }
    }
}

/// A sound of the phrase: where its letters stand in what the model reads.
#[derive(Clone, Copy, Debug)]
struct Letter {
    c: char,
    first: usize,
    last: usize,
    from: f32,
    to: f32,
    stressed: bool,
    /// The first sound of its word, and signs stand before it.
    parted: bool,
}

/// What is read in one go.
struct Phrase {
    text: String,
    length: usize,
    letters: Vec<Letter>,
    after: Break,
    /// Where the letters end and where the next word begins.
    to: usize,
    next: usize,
    cue: (Cue, f32, usize),
    manner: Manner,
}

/// A phrase on its way.
struct Making {
    phrase: Phrase,
    speech: model::Speech,
    times: &'static [f32],
    /// How many of the steps are guided, and how many are done.
    guided: usize,
    done: usize,
    /// Samples as the model made them, and how far they have been taken.
    raw: Vec<f32>,
    read: f64,
    /// Seconds in `raw`: the first and the last letter.
    ends: (f32, f32),
    /// The sounds, with the middle of each in seconds of `raw`.
    middles: Vec<f32>,
    /// When the phrase began, once its first sound has been found.
    begun: Option<f32>,
    /// Where it ends in `raw`, once all has been made.
    end: Option<usize>,
    tune: f32,
    gain: f32,
}

/// What has become of a line.
pub(super) enum Next {
    Block(Frame),
    /// Nothing is ready yet.
    Wait,
    Done,
}

pub(super) struct Human {
    blend: Blend,
    speech: Speech,
    mouth: Mouth,
    pace: f32,
    seed: u64,
    making: Option<Making>,
    /// Ready to be heard.
    sound: VecDeque<f32>,
    /// Blocks handed over.
    blocks: u32,
    /// Seconds in which words waited for the rest of their phrase.
    waited: f32,
    pub(super) spoken: bool,
    laughed: Option<usize>,
    /// Seconds that one pass takes for each frame on this machine.
    step: f32,
    /// They talk with somebody else than the player.
    aside: bool,
    level: Compressor,
    meter: Meter,
    ear: Ear,
    shown: f32,
    strain: Strain,
    timbre: Timbre,
    /// The pain that whoever wrote the line knows of.
    hurt: f32,
}

/// Turns a voice in pain down once it is made. It sounds as pressed as before
/// and is no louder than ordinary speech: 4.5 dB in the greatest pain.
fn softly(hurt: f32) -> f32 {
    10_f32.powf(-0.05 * 4.5 * hurt)
}

/// Loudness of the other engines.
const LEVEL: f32 = 1.75;
/// What counts as sound in what the model makes. Its silence is nearly zero.
const HUSH: f32 = 0.005;
const RATE: f32 = model::RATE as f32;

impl Human {
    pub(super) fn new(speaker: &Speaker, (at, held): (usize, f32), pace: f32) -> Self {
        let blend = Blend::of(speaker);
        Self {
            blend,
            speech: Speech::new(*speaker, at, held, pace),
            mouth: Mouth::new(*speaker),
            // The game counts letters by the clock; a person hardly hurries
            // twice as much for twice the number.
            pace: (pace / 38.).powf(0.45).clamp(0.85, 1.15) * blend.haste,
            seed: speaker.seed,
            making: None,
            sound: VecDeque::with_capacity(OUT * 2),
            blocks: 0,
            waited: 0.,
            spoken: false,
            laughed: None,
            step: 0.0008,
            aside: false,
            level: Compressor::default(),
            meter: Meter::default(),
            ear: Ear::new(blend.hertz()),
            shown: at as f32,
            strain: Strain::new(speaker.seed, blend.hertz()),
            timbre: Timbre::of(speaker),
            hurt: 0.,
        }
    }

    pub(super) fn feed(&mut self, script: &Script) {
        self.speech.live = script.live;
        self.hurt = script.strain;
        self.aside = script.aside;
        if script.manner.is_some() {
            self.speech.manner = script.manner;
        }
        self.speech.feed(&script.text, script.marks.iter().copied());
    }

    /// Seconds of sound that nobody has taken yet.
    fn left(&self) -> f32 {
        self.sound.len() as f32 / OUT as f32
    }

    /// One piece of work, a few hundredths of a second at most. `ahead` is
    /// how much is laid out already. False if there is nothing to do.
    pub(super) fn toil(&mut self, ahead: f32) -> bool {
        let Some(mut making) = self.making.take() else {
            let ahead = ahead + self.left();
            // The voice is about to fall silent, or has not begun.
            let hurry = ahead < 0.45 && (self.spoken || self.waited > 0.25);
            let Some(phrase) = self.gather(hurry) else {
                return false;
            };
            self.waited = 0.;
            if phrase.text.is_empty() {
                self.close(&phrase);
                return true;
            }
            self.making = self.begin(phrase, ahead);
            return true;
        };
        let time = making.speech.time();
        if time < 1. {
            let until = making.times.iter().copied().find(|t| *t > time + 1e-4);
            let start = Instant::now();
            let guide = making.done < making.guided;
            making.done += 1;
            with(|m| m.refine(&mut making.speech, until.unwrap_or(1.), guide));
            let work = making.speech.frames().max(1) * if guide { 2 } else { 1 };
            let took = start.elapsed().as_secs_f32() / work as f32;
            self.step += 0.3 * (took - self.step);
            if making.speech.time() >= 1. {
                making.settle();
            }
            self.making = Some(making);
            return true;
        }
        let hop = model::HOP as f32 / RATE;
        // The first piece reaches past the first letter.
        let frames = if making.raw.is_empty() {
            ((making.ends.0 + 0.16) / hop).ceil() as usize
        } else {
            3
        };
        with(|m| m.speak(&mut making.speech, frames, &mut making.raw));
        self.lay(&mut making);
        if making.end.is_some() {
            self.close(&making.phrase);
        } else {
            self.making = Some(making);
        }
        true
    }

    fn begin(&mut self, phrase: Phrase, ahead: f32) -> Option<Making> {
        let m = phrase.manner;
        let pain = if phrase.cue.0 == Cue::Pain {
            0.5 * phrase.cue.1
        } else {
            0.
        };
        let hurt = self.hurt.max(pain);
        self.strain.set(hurt.max(self.timbre.rasp));
        let (cue, strength, _) = phrase.cue;
        let low = self.blend.low;
        let first = if low { 5 } else { 0 };
        // Where feelings were learned from actors, they bring their own pitch
        // and pace. Else those of a mood only lean the same way.
        let acts = acting();
        let (shares, pitch, tempo) = match acts {
            Some(_) => (self.blend.share, 0., 0.2),
            None => (self.blend.mood(cue, strength), 0.3, 0.7),
        };
        let tune = self.blend.tune * (pitch * m.pitch.clamp(-4., 4.) / 12.).exp2();
        // The actors take their time on a stage. In a street it is too long,
        // and drawn out that far the model says a syllable twice.
        let haste = match (acts, cue) {
            (Some(_), Cue::Afraid | Cue::Laugh | Cue::Worried) => 1. + 0.18 * strength,
            (Some(_), Cue::Sad | Cue::Ashamed | Cue::Pleading | Cue::Cry) => 1. + 0.15 * strength,
            _ => 1.,
        };
        let pace = 1.05 * haste * self.pace / m.tempo.powf(tempo) / tune / (1. + 0.10 * hurt);
        let key = DeterministicRng::from_key(self.seed, phrase.text.as_bytes()).next_u64();
        let speech = with(|engine| {
            let own = self.blend.voice(&engine.voices()[first..first + 5], shares);
            let felt = feelings(cue, strength, self.blend.ease);
            // What they are always like is heard when nothing stirs them.
            let (habit, much) = self.blend.habit;
            let felt = felt
                .into_iter()
                .chain([(habit, much * (1. - strength.min(1.)))]);
            let felt = felt.filter_map(|(f, share)| Some((acts?.of(f, low), share)));
            let voice = model::Voice::mix(std::iter::once((&own, 1.)).chain(felt));
            engine.begin(&phrase.text, &voice, pace, key)
        })?;
        let each = self.step * speech.frames() as f32;
        let detail = Detail::of(cue, strength, hurt, self.aside);
        let (times, guided) =
            detail.steps(|times, guided| (times.len() + guided) as f32 * each + 0.15 < ahead);
        Some(Making {
            phrase,
            speech,
            times,
            guided,
            done: 0,
            raw: Vec::new(),
            read: 0.,
            ends: (0., 0.),
            middles: Vec::new(),
            begun: None,
            end: None,
            tune,
            // It costs them all they have to be heard.
            gain: LEVEL * 10_f32.powf(0.05 * (0.55 * m.effort + 3.5 * hurt)),
        })
    }

    /// They are so badly hurt that words fail them.
    fn fails(&self) -> bool {
        self.hurt > 0.8
    }

    /// Takes in words until something can be said that stands by itself.
    fn gather(&mut self, hurry: bool) -> Option<Phrase> {
        let start = self.speech.at;
        let first = self.speech.token(start).map_or(start, |t| t.from);
        let mut p = Phrase {
            text: String::new(),
            length: 0,
            letters: Vec::new(),
            after: Break::None,
            to: 0,
            next: 0,
            cue: self.speech.cue(first),
            manner: self.speech.mood(first),
        };
        // Laughter comes before the words, once for every mark.
        if p.cue.0 == Cue::Laugh && p.cue.1 > 0.45 && self.laughed != Some(p.cue.2) {
            p.text.push_str("<laugh><laugh> ");
            p.length = p.text.len();
        }
        let mut at = start;
        let mut before = String::new();
        // Where the phrase could end if need be.
        let mut rest = None;
        // "Rp5.000" is said the other way round.
        let mut coin = false;
        loop {
            let Some(token) = self.speech.token(at) else {
                if self.speech.live {
                    // The rest is still being written. If it takes long, stop
                    // where people would draw breath.
                    let (length, letters, to, next) = rest.filter(|_| hurry)?;
                    p.text.truncate(p.text.len() - (p.length - length));
                    p.letters.truncate(letters);
                    (p.length, p.to, p.next, p.after) = (length, to, next, Break::Comma);
                }
                break;
            };
            let next = self
                .speech
                .token(token.next)
                .map(|t| t.word.to_lowercase())
                .unwrap_or_default();
            let parted = p.after != Break::None;
            let figure = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
            if token.word.eq_ignore_ascii_case("rp") && figure(&next) {
                coin = true;
                at = token.next.max(at + 1);
                continue;
            }
            if self.fails() {
                let draw = |k: u64| unit(self.seed ^ 0x57a, 4 * token.from as u64 + k);
                let times = match draw(0) {
                    x if x < 0.08 => 2,
                    x if x < 0.35 || p.letters.is_empty() && x < 0.6 => 1,
                    _ => 0,
                };
                p.stammer(&token.word, token.from, times);
            }
            p.add(&token.word, token.from, &before, &next, parted);
            if std::mem::take(&mut coin) && figure(&token.word) {
                let from = p.letters.len();
                p.add("rupiah", token.to, "", "", false);
                for l in &mut p.letters[from..] {
                    (l.from, l.to) = (token.to as f32, token.to as f32);
                }
            }
            before = token.word.to_lowercase();
            (p.after, p.to, p.next) = (token.after, token.to, token.next);
            at = token.next.max(at + 1);
            let more = at < self.speech.chars.len() || self.speech.live;
            if !more {
                break;
            }
            let marked = self.speech.pause_between(token.from + 1, token.next + 1) > 0.;
            let turns = self.speech.cue(token.next) != p.cue;
            let whole = !matches!(token.after, Break::None | Break::Comma);
            // A first phrase is short, to be heard soon. Later ones are long,
            // because the model then knows better how to say them.
            // In pain there is breath for a few words only.
            // Strong feelings stop at every sign.
            let torn = acting().is_some() && broken(p.cue.0, p.cue.1).is_some();
            let short = self.hurt > 0.3 || p.cue.0 == Cue::Pain || torn;
            let enough = if self.spoken && !hurry && !short {
                70
            } else {
                4
            };
            if marked
                || whole && (turns || p.length >= enough)
                || token.after == Break::Comma
                    && (p.length >= 110 || (torn || !self.spoken) && p.length >= 14)
                || token.after == Break::None
                    && (p.length >= 150 || p.length >= 75 && !self.spoken)
                    && listed(super::speech::OPEN, &next)
                || p.length >= 220
            {
                break;
            }
            if p.length >= 16 && (token.after != Break::None || listed(super::speech::OPEN, &next))
            {
                rest = Some((p.length, p.letters.len(), p.to, p.next));
            }
            p.sign(false);
        }
        if p.letters.is_empty() {
            // Nothing but signs.
            let n = self.speech.chars.len();
            if self.speech.live || self.speech.at >= n {
                return None;
            }
            (p.to, p.next) = (self.speech.at, n);
            p.text.clear();
            p.after = Break::Full;
            return Some(p);
        }
        p.sign(true);
        Some(p)
    }

    /// Puts what is new in `raw` where it can be heard, and the mouth's
    /// sounds with it.
    fn lay(&mut self, m: &mut Making) {
        let loud = |part: &[f32]| {
            part.iter().map(|x| x * x).sum::<f32>() > HUSH * HUSH * part.len() as f32
        };
        const PIECE: usize = 220;
        if m.speech.finished() && m.end.is_none() {
            let least = ((m.ends.1 + 0.05) * RATE) as usize;
            let last = m.raw.chunks(PIECE).rposition(loud).unwrap_or(0) + 1;
            let end = (last * PIECE + (0.045 * RATE) as usize).max(least);
            m.end = Some(end.min(m.raw.len()));
        }
        if m.begun.is_none() {
            // Nobody waits for the silence that the model begins with.
            let from = ((m.ends.0 - 0.28).max(0.) * RATE) as usize / PIECE;
            let onset = m.raw.chunks(PIECE).skip(from).position(loud);
            let onset = (onset.unwrap_or(0) + from) as f32 * PIECE as f32 / RATE;
            let start = (onset - 0.015).min(m.ends.0 - 0.02).max(0.);
            m.read = f64::from(start) * f64::from(RATE);
            m.begun = Some(start);
            // Silences that the script asks for before the first word.
            let first = m
                .phrase
                .letters
                .first()
                .map_or(m.phrase.to, |l| l.from as usize);
            let planned = self.speech.planned;
            self.speech.holds(self.speech.at, first + 1);
            if !self.spoken && self.strain.much() > 0.3 {
                // They have to get hold of some air first.
                let at = first as f32;
                self.speech.silence(0.36, at, at, 0.9, None);
            }
            self.hush(self.speech.planned - planned, true);
            self.sounds(m, start);
            self.spoken = true;
            if m.phrase.text.starts_with('<') {
                self.laughed = Some(m.phrase.cue.2);
            }
        }
        // The end is only known when all has been made. Until then keep back
        // what may be silence.
        let end = m
            .end
            .unwrap_or(((m.ends.1 * RATE) as usize).min(m.raw.len()));
        let step = f64::from(RATE) / OUT as f64 * f64::from(m.tune);
        let start = f64::from(m.begun.unwrap_or(0.)) * f64::from(RATE);
        // So do the years.
        let shake = m.phrase.manner.tremor.max(0.3 * self.blend.old);
        let shape = kernel();
        while (m.read as usize) + TAPS / 2 < end || m.end.is_some() && (m.read as usize) < end {
            let at = m.read;
            let gone = ((at - start) / f64::from(RATE)) as f32;
            let mut x = shape.at(&m.raw, at) * (gone / 0.008).min(1.);
            if m.end.is_some() {
                x *= ((end as f64 - at) as f32 / (0.03 * RATE)).min(1.);
            }
            // Fear and tears shake a voice five times a second.
            let sway = if shake > 0. {
                (std::f32::consts::TAU * 5.3 * gone).sin()
            } else {
                0.
            };
            x = self.timbre.pass(x);
            x *= m.gain * (1. - 0.10 * shake * (1. + sway));
            x = self.strain.pass(x);
            let push = 1. + 0.45 * self.strain.much();
            let x = limit(push * self.level.pass(x, OUT as f32));
            self.sound.push_back(softly(self.strain.much()) * x);
            m.read += step * f64::from(1. + 0.010 * shake * sway);
        }
        if m.end.is_some() {
            // The sounds and the samples end together.
            let begun = self.blocks as f32 * 0.01;
            let rest = begun + self.left() - self.speech.planned;
            if rest > 0. {
                self.speech.wait(rest);
            }
        }
    }

    /// Plans the mouth's movements for a phrase that starts now.
    fn sounds(&mut self, m: &Making, start: f32) {
        let zero = self.speech.planned;
        let time = |t: f32| zero + ((t - start) / m.tune).max(0.);
        let letters = &m.phrase.letters;
        let wide = |c: char| {
            if vowel(c) {
                1.25
            } else if c == 'ʔ' {
                0.6
            } else {
                0.9
            }
        };
        for (i, l) in letters.iter().enumerate() {
            let at = m.middles[i];
            // Between two sounds the border lies nearer to the shorter.
            let border = |a: usize, b: usize| {
                let (x, y) = (wide(letters[a].c), wide(letters[b].c));
                m.middles[a] + (m.middles[b] - m.middles[a]) * x / (x + y)
            };
            let apart = |a: usize, b: usize| {
                let gap = m.middles[b] - m.middles[a];
                gap > 0.30 || letters[b].parted && gap > 0.20
            };
            let from = if i == 0 {
                at - 0.045
            } else if apart(i - 1, i) {
                at - 0.055
            } else {
                border(i - 1, i)
            };
            let next = (i + 1 < letters.len()).then_some(i + 1);
            let to = match next {
                Some(n) if !apart(i, n) => border(i, n),
                _ => at + if vowel(l.c) { 0.085 } else { 0.055 },
            };
            let (from, to) = (time(from), time(to));
            let planned = self.speech.planned;
            if from > planned + 1e-4 {
                let last = self.speech.sounds.back().map_or(l.from, |s| s.to);
                let last = if i == 0 { l.from } else { last };
                self.speech.silence(from - planned, last, l.from, 0., None);
            }
            let start = self.speech.planned;
            let end = to.max(start + 0.012);
            self.speech.planned = end;
            self.speech.sounds.push_back(Sound {
                c: l.c,
                start,
                end,
                release: if stop(l.c) {
                    end - 0.2 * (end - start)
                } else {
                    end
                },
                from: l.from,
                to: l.to,
                weight: if l.stressed { 1.1 } else { 0.7 },
                level: 0.,
                close: 0.,
                manner: m.phrase.manner,
                hold: None,
                inhale: 0.,
                last: next.is_none(),
                first: i == 0,
            });
        }
    }

    /// Silence. Whoever is in pain fights for air in it, before more words or
    /// after the last.
    fn hush(&mut self, seconds: f32, more: bool) {
        let n = (seconds * OUT as f32).round().max(0.) as usize;
        let from = self.sound.len();
        let hurt = self.strain.much();
        if hurt > 0.2 && seconds > 0.22 {
            let still = (0.05 * OUT as f32) as usize;
            self.sound.extend(std::iter::repeat_n(0., still));
            let loud = 0.42 * hurt.sqrt() * softly(hurt);
            let air = if self.strain.wet() > 0.5 {
                self.strain.choke((seconds - 0.09).min(0.95), loud, more)
            } else {
                self.strain.gasp((seconds - 0.09).min(0.62), loud, more)
            };
            self.sound.extend(air);
        }
        self.sound.resize(from + n, 0.);
    }

    /// The silence after a phrase, and what the script holds there.
    fn close(&mut self, p: &Phrase) {
        let planned = self.speech.planned;
        let more = p.next < self.speech.chars.len() || self.speech.live;
        let marked = self.speech.pause_between(p.to, p.next + 1);
        let rest = match p.after {
            Break::None => 0.03,
            Break::Comma => 0.11,
            Break::Full | Break::Shout | Break::Question => 0.30,
            Break::Trail => 0.48,
        } * p.manner.pause
            * self.speech.speaker.pause.powf(1.8)
            * acting()
                .and_then(|_| broken(p.cue.0, p.cue.1))
                .unwrap_or(1.);
        let hurt = self.strain.much();
        let rest = match more {
            true if hurt > 0.2 => (1.15 * rest).max(0.46 + 0.30 * self.strain.wet()),
            true => rest,
            false => 0.12 + 0.50 * hurt + 0.35 * self.strain.wet(),
        };
        let to = if p.after == Break::None { p.to } else { p.next };
        self.speech
            .silence((rest - marked).max(0.03), p.to as f32, to as f32, 0., None);
        self.speech.at = p.to.max(self.speech.at + 1);
        self.speech.holds(p.to, p.next + 1);
        self.speech.at = p.next.max(self.speech.at);
        self.hush(self.speech.planned - planned, more);
    }

    /// The next ten milliseconds, as pairs of samples.
    pub(super) fn render(&mut self, out: &mut [[f32; 2]]) -> Next {
        let done = self.making.is_none() && self.speech.complete();
        if self.sound.len() < out.len() * 2 && !done {
            return Next::Wait;
        }
        if self.sound.is_empty() {
            return Next::Done;
        }
        let mut frame = self.block(out);
        if done && self.sound.is_empty() {
            // However the hundredths were rounded, all has been said.
            frame.shown = self.speech.chars.len() as f32;
        }
        Next::Block(frame)
    }

    /// Ten milliseconds of rest while nothing is ready.
    pub(super) fn rest(&mut self, out: &mut [[f32; 2]]) -> Frame {
        if self.speech.at < self.speech.chars.len() {
            self.waited += 0.01;
        }
        self.block(out)
    }

    fn block(&mut self, out: &mut [[f32; 2]]) -> Frame {
        let missing = (out.len() * 2).saturating_sub(self.sound.len());
        if missing > 0 {
            self.speech.wait(missing as f32 / OUT as f32);
            self.sound.extend(std::iter::repeat_n(0., missing));
        }
        for pair in out.iter_mut() {
            *pair = std::array::from_fn(|_| self.sound.pop_front().unwrap_or(0.));
        }
        let mut pose = Default::default();
        let start = self.blocks as f32 * 0.01;
        for i in 0..10 {
            pose = self.mouth.step(&mut self.speech, start + i as f32 * STEP);
        }
        self.blocks += 1;
        self.meter.hear(out.as_flattened());
        let mut frame = self.mouth.frame(&pose, self.meter.energy);
        frame.attack = self.meter.accent;
        frame.pitch = self.ear.pitch(out, self.meter.energy);
        let (shown, held) = self.mouth.place(&self.speech, self.blocks as f32 * 0.01);
        self.shown = self.shown.max(shown);
        frame.shown = self.shown;
        frame.held = held;
        frame
    }

    /// Does all the work that a block needs, however long it takes.
    pub(super) fn insist(&mut self, out: &mut [[f32; 2]]) -> Option<Frame> {
        loop {
            match self.render(out) {
                Next::Block(frame) => return Some(frame),
                Next::Done => return None,
                Next::Wait if self.toil(9.) => {}
                // More would have to be written first.
                Next::Wait => return None,
            }
        }
    }
}

impl Phrase {
    /// Adds a word as it is said.
    fn add(&mut self, word: &str, from: usize, before: &str, next: &str, parted: bool) {
        let words = spell::word(word, from, before, next);
        let one = words.len() == 1;
        for (n, w) in words.iter().enumerate() {
            if !self.text.is_empty() && !self.text.ends_with(' ') {
                self.text.push(' ');
                self.length += 1;
            }
            let start = self.length;
            let said = w.text.chars().count();
            // Names keep their capital. Whole words in capitals are said as
            // any other; the model would stumble over them.
            let capital = one && word.starts_with(char::is_uppercase);
            for (i, c) in w.text.chars().enumerate() {
                // Letters the model cannot place would shift all the others.
                let c = if c.is_ascii_alphabetic() { c } else { '-' };
                self.text.push(if i == 0 && capital {
                    c.to_ascii_uppercase()
                } else {
                    c
                });
            }
            self.length += said;
            for (k, p) in w.phones.iter().enumerate() {
                self.letters.push(Letter {
                    c: p.c,
                    first: start + p.first,
                    last: start + p.last,
                    from: p.from,
                    to: p.to,
                    stressed: p.syllable == w.stress,
                    parted: parted && k == 0 && n == 0,
                });
            }
        }
    }

    /// Words that do not come out at once: their beginning is said first,
    /// once or twice.
    fn stammer(&mut self, word: &str, from: usize, times: usize) {
        let lower = word.to_lowercase();
        let Some(end) = lower.find(|c| "aiueo".contains(c)) else {
            return;
        };
        if lower.chars().count() < end + 3 || !lower.chars().all(|c| c.is_ascii_alphabetic()) {
            return;
        }
        for _ in 0..times {
            let first = self.letters.len();
            self.add(&word[..=end], from, "", "", false);
            // The caption waits at the word meanwhile.
            for l in &mut self.letters[first..] {
                (l.from, l.to, l.stressed) = (from as f32, from as f32, false);
            }
            self.text.push_str("...");
            self.length += 3;
        }
    }

    /// Writes the sign that follows the last word. At the end of a phrase
    /// there is always one, and a mood may change it.
    fn sign(&mut self, last: bool) {
        use Cue::*;
        let (cue, strength) = (self.cue.0, self.cue.1);
        let sign = match self.after {
            Break::None if last => ",",
            Break::None => return,
            Break::Comma => ",",
            Break::Question => "?",
            Break::Shout => "!",
            Break::Trail => "...",
            Break::Full => match cue {
                Angry | Surprised | Laugh | Smile | Proud if strength > 0.5 => "!",
                Sad | Cry | Tired | Ashamed | Shy if strength > 0.5 => "...",
                _ => ".",
            },
        };
        self.text.push_str(sign);
        self.length += sign.len();
    }
}

impl Making {
    /// Works out when each sound is heard, once the words have taken shape.
    fn settle(&mut self) {
        let heard = self.speech.heard();
        let whole = self.speech.seconds();
        let count = self.phrase.length.max(1);
        let known = heard.len() == self.phrase.length;
        let mut middles: Vec<(f32, f32)> = self
            .phrase
            .letters
            .iter()
            .map(|l| {
                let part = heard
                    .get(l.first..l.last.max(l.first))
                    .filter(|_| known)
                    .unwrap_or_default();
                let sure: f32 = part.iter().map(|h| h.1).sum();
                if sure > 1e-3 {
                    (part.iter().map(|h| h.0 * h.1).sum::<f32>() / sure, sure)
                } else {
                    (f32::NAN, 0.)
                }
            })
            .collect();
        // Sounds without a letter of their own lie between their neighbours.
        for i in 0..middles.len() {
            if middles[i].0.is_nan() {
                let before = (i > 0).then(|| middles[i - 1].0);
                let after = middles[i + 1..].iter().find(|m| !m.0.is_nan()).map(|m| m.0);
                let even = whole * (self.phrase.letters[i].first as f32 + 0.5) / count as f32;
                let at = match (before, after) {
                    (Some(a), Some(b)) => (a + b) / 2.,
                    (Some(a), None) => a + 0.05,
                    (None, Some(b)) => b - 0.05,
                    _ => even,
                };
                middles[i] = (at, 0.1);
            }
        }
        // Letters follow each other. Where they seem not to, they share the
        // time that they have together.
        let mut runs: Vec<(f32, f32, usize)> = Vec::with_capacity(middles.len());
        for (at, sure) in middles {
            let mut run = (at, sure, 1);
            while let Some(last) = runs.last().copied().filter(|r| r.0 > run.0 - 0.012) {
                let sum = last.1 + run.1;
                run = ((last.0 * last.1 + run.0 * run.1) / sum, sum, last.2 + run.2);
                runs.pop();
            }
            runs.push(run);
        }
        self.middles.clear();
        for (i, &(at, _, n)) in runs.iter().enumerate() {
            let room = |j: Option<&(f32, f32, usize)>| j.map_or(0.05, |r| (r.0 - at).abs());
            let near = room(i.checked_sub(1).and_then(|j| runs.get(j))).min(room(runs.get(i + 1)));
            let step = (near / n as f32).min(0.06);
            let first = at - step * (n as f32 - 1.) / 2.;
            self.middles.extend((0..n).map(|k| first + step * k as f32));
        }
        let first = self.middles.first().copied().unwrap_or(0.);
        let last = self.middles.last().copied().unwrap_or(0.);
        // Laughter comes before the first letter.
        let first = if self.phrase.text.starts_with('<') {
            0.3
        } else {
            first
        };
        self.ends = (first.clamp(0., whole), last.clamp(0., whole));
    }
}

const TAPS: usize = 24;
const PHASES: usize = 128;

/// A smooth line through samples (a sinc under a Blackman window).
struct Kernel(Vec<[f32; TAPS]>);

fn kernel() -> &'static Kernel {
    static KERNEL: OnceLock<Kernel> = OnceLock::new();
    KERNEL.get_or_init(|| {
        let half = (TAPS / 2) as f32;
        let row = |phase: usize| {
            let shift = phase as f32 / PHASES as f32;
            let mut row: [f32; TAPS] = std::array::from_fn(|i| {
                let x = i as f32 - half + 1. - shift;
                let angle = std::f32::consts::PI * x;
                let sinc = if x.abs() < 1e-5 {
                    1.
                } else {
                    angle.sin() / angle
                };
                let w = angle / half;
                sinc * (0.42 + 0.5 * w.cos() + 0.08 * (2. * w).cos())
            });
            let sum: f32 = row.iter().sum();
            row.iter_mut().for_each(|x| *x /= sum);
            row
        };
        Kernel((0..=PHASES).map(row).collect())
    })
}

impl Kernel {
    fn at(&self, sound: &[f32], at: f64) -> f32 {
        let whole = at as usize;
        let phase = (at - whole as f64) as f32 * PHASES as f32;
        let (row, part) = (phase as usize, phase.fract());
        let (a, b) = (&self.0[row], &self.0[(row + 1).min(PHASES)]);
        let begin = whole as isize + 1 - (TAPS / 2) as isize;
        let mut sum = 0.;
        for i in 0..TAPS {
            let x = usize::try_from(begin + i as isize)
                .ok()
                .and_then(|i| sound.get(i))
                .copied()
                .unwrap_or(0.);
            sum += x * (a[i] + (b[i] - a[i]) * part);
        }
        sum
    }
}

/// Follows the melody of what is heard, for the brows.
struct Ear {
    /// The last samples, eight thousand a second.
    past: [f32; Self::SPAN],
    rest: f32,
    now: f32,
}

impl Ear {
    const LOOK: usize = 240;
    const LAGS: std::ops::Range<usize> = 18..114;
    const SPAN: usize = Self::LOOK + Self::LAGS.end;

    fn new(hertz: f32) -> Self {
        Self {
            past: [0.; Self::SPAN],
            rest: hertz.log2(),
            now: 0.,
        }
    }

    /// How far the voice is above its resting pitch, from -1 to 1.
    fn pitch(&mut self, block: &[[f32; 2]], energy: f32) -> f32 {
        let new = block.len() / 3;
        self.past.copy_within(new.., 0);
        let to = &mut self.past[Self::SPAN - new..];
        for (to, part) in to.iter_mut().zip(block.chunks_exact(3)) {
            *to = part.iter().flatten().sum::<f32>() / 6.;
        }
        if energy > 0.03 {
            let now = &self.past[Self::LAGS.end..];
            let power: f32 = now.iter().map(|x| x * x).sum();
            let mut like = [0.; Self::LAGS.end];
            let mut most = 0_f32;
            for lag in Self::LAGS {
                let then = &self.past[Self::LAGS.end - lag..][..Self::LOOK];
                let (mut both, mut own) = (0., 1e-9);
                for (a, b) in now.iter().zip(then) {
                    both += a * b;
                    own += b * b;
                }
                like[lag] = both / (power * own).sqrt().max(1e-9);
                most = most.max(like[lag]);
            }
            // The shortest period that fits nearly as well as the best.
            let peak = (Self::LAGS.start + 1..Self::LAGS.end - 1).find(|&i| {
                like[i] > 0.9 * most && like[i] >= like[i - 1] && like[i] >= like[i + 1]
            });
            if let Some(lag) = peak.filter(|_| most > 0.6) {
                let high = (8000. / lag as f32).log2();
                self.rest += 0.004 * (high - self.rest);
                self.now += 0.35 * ((high - self.rest) * 1.9 - self.now);
            }
        } else {
            self.now *= 0.9;
        }
        self.now.clamp(-1., 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, live: bool) -> Human {
        let mut line = Human::new(&Speaker::numbered(7, false), (0, 0.), 38.);
        line.feed(&Script {
            text: text.into(),
            live,
            ..Default::default()
        });
        line
    }

    #[test]
    fn every_seed_is_a_mixture_of_its_own_and_women_lie_higher() {
        let mut pitches = [Vec::new(), Vec::new()];
        for n in 0..200 {
            for low in [false, true] {
                let speaker = Speaker::numbered(n, low);
                let blend = Blend::of(&speaker);
                assert_eq!(blend, Blend::of(&speaker));
                assert_ne!(blend, Blend::of(&Speaker::numbered(n + 1, low)));
                assert!((blend.share.iter().sum::<f32>() - 1.).abs() < 1e-3);
                for share in [blend.share, blend.other, blend.beat] {
                    assert!((share.iter().sum::<f32>() - 1.).abs() < 1e-3);
                    assert!(share.iter().all(|s| (-0.2..1.5).contains(s)));
                }
                // Both mixtures are heard, whoever it is.
                let rows = (blend.rows & ((1 << 50) - 1)).count_ones();
                assert!((8..=42).contains(&rows), "{rows}");
                // The years take a voice further along the same way.
                let aged = Blend::of(&speaker.aged(78.));
                assert_eq!(aged.share, blend.share);
                assert_eq!(aged.hertz() > blend.hertz(), low);
                assert!(aged.haste < blend.haste);
                for cue in Cue::ALL {
                    let mood = blend.mood(cue, 1.);
                    assert!((mood.iter().sum::<f32>() - 1.).abs() < 1e-3, "{cue:?}");
                }
                pitches[usize::from(low)].push(blend.hertz());
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let [women, men] = &pitches;
        assert!(mean(women) > 1.6 * mean(men));
        for v in [women, men] {
            let (least, most) = v
                .iter()
                .fold((f32::MAX, 0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
            assert!(
                most / least > 1.3 && least > 70. && most < 280.,
                "{least} {most}"
            );
        }
    }

    #[test]
    fn work_goes_where_it_is_heard() {
        let passes = |detail: Detail, time: bool| {
            let (times, guided) = detail.steps(|_, _| time);
            assert_eq!(times.last(), Some(&1.));
            assert!(guided >= 1 && guided <= times.len());
            times.len() + guided
        };
        let all = [Detail::Aside, Detail::Plain, Detail::Moved, Detail::Scene];
        assert_eq!(all.map(|d| passes(d, true)), [4, 6, 8, 16]);
        assert_eq!(all.map(|d| passes(d, false)), [4, 6, 8, 8]);
        for cue in Cue::ALL {
            // What two others say to each other never costs more.
            assert_eq!(Detail::of(cue, 1., 0., true), Detail::Aside);
            assert_eq!(Detail::of(cue, 0., 0., false), Detail::Plain);
            assert_eq!(Detail::of(cue, 0.1, 1., false), Detail::Scene);
        }
        assert_eq!(Detail::of(Cue::Cry, 0.6, 0., false), Detail::Scene);
        assert_eq!(Detail::of(Cue::Smile, 1., 0., false), Detail::Moved);
    }

    #[test]
    fn feelings_are_never_acted_beyond_what_stays_clear() {
        for cue in Cue::ALL {
            for k in [0., 0.5, 1.] {
                let all: f32 = feelings(cue, k, 0.7).iter().map(|f| f.1).sum();
                assert!((0.2..=1.41).contains(&all), "{cue:?} {k}: {all}");
            }
        }
    }

    #[test]
    fn words_are_taken_up_in_phrases_that_stand_by_themselves() {
        let next =
            |text: &str, live, hurry| line(text, live).gather(hurry).map(|p| (p.text, p.next));
        let said = |text: &str| next(text, false, false).unwrap().0;
        // What is not finished is waited for, unless there is a place to rest.
        assert_eq!(next("Aku ti", true, false), None);
        assert_eq!(next("Aku tidak tahu harus", true, true), None);
        let (text, to) = next("Aku tidak tahu harus apa karena ka", true, true).unwrap();
        assert_eq!((text.as_str(), to), ("Aku tidak tau harus apa,", 25));
        // The first one is short, to be heard at once.
        assert_eq!(next("Halo! Aku", true, false).unwrap(), ("Halo!".into(), 6));
        assert_eq!(said("Ya. Tentu."), "Ya. Tentu.");
        // Figures, short forms and capitals become words.
        assert_eq!(
            said("Harganya Rp45.000"),
            "Harganya empat puluh lima ribu rupiah."
        );
        assert_eq!(said("AWAS! Pak Budi yg bilang"), "Awas!");
        assert_eq!(said("(Hmm) — ya?"), "Hemm, ya?");
        // Every sound knows its letters in the text, and they are in order.
        let p = line("Beli 25 kg gula, Bu Siti?", false)
            .gather(false)
            .unwrap();
        assert_eq!(p.length, p.text.chars().count());
        assert!(
            p.letters
                .windows(2)
                .all(|w| w[0].first <= w[1].first && w[0].from <= w[1].from)
        );
        assert!(p.letters.iter().all(|l| l.last <= p.length && l.to <= 25.));
    }

    #[test]
    fn samples_between_samples_lie_on_the_wave() {
        let wave = |t: f64| (t * 0.9).sin() as f32;
        let sound: Vec<f32> = (0..400).map(|i| wave(f64::from(i))).collect();
        for i in 0..500 {
            let at = 100. + f64::from(i) * 0.37;
            let error = (kernel().at(&sound, at) - wave(at)).abs();
            assert!(error < 2e-3, "{at} {error}");
        }
    }

    #[test]
    fn the_ear_follows_a_rising_voice() {
        let mut ear = Ear::new(200.);
        let mut phase = 0_f32;
        let mut hear = |hertz: f32| {
            let mut block = [[0.; 2]; 240];
            for x in block.as_flattened_mut() {
                phase = (phase + hertz / OUT as f32).fract();
                *x = 0.4 * (1. - 2. * phase);
            }
            ear.pitch(&block, 0.8)
        };
        let level = (0..20).map(|_| hear(200.)).last().unwrap();
        let high = (0..20).map(|_| hear(270.)).last().unwrap();
        let low = (0..30).map(|_| hear(150.)).last().unwrap();
        assert!(
            level.abs() < 0.1 && high > 0.5 && low < -0.5,
            "{level} {high} {low}"
        );
    }

    /// Only where `tools/voice` has been set up.
    #[test]
    fn what_is_heard_moves_the_captions_and_the_lips() {
        if folder().is_none() || !wait() {
            return;
        }
        for text in ["Mama membawa papan, bukan?", "...", "Ya", "Hmm... entah!"] {
            let mut line = line(text, false);
            let mut block = [[0.; 2]; 240];
            let (mut shown, mut loud, mut frames) = (0., 0_f32, Vec::new());
            while let Some(frame) = line.insist(&mut block) {
                assert!(frame.shown >= shown, "{text}");
                shown = frame.shown;
                for x in block.as_flattened() {
                    assert!(x.is_finite() && x.abs() < 0.98);
                    loud = loud.max(x.abs());
                }
                frames.push(frame);
            }
            assert_eq!(shown as usize, text.chars().count(), "{text}");
            if text.contains("Mama") {
                assert!(loud > 0.1 && (120..400).contains(&frames.len()));
                // The lips meet for every m, b and p, and part for the a.
                let open = |i: f32| {
                    let near = |f: &&Frame| (f.shown - i).abs() < 0.5;
                    frames
                        .iter()
                        .filter(near)
                        .map(|f| f.open)
                        .fold((1_f32, 0_f32), |(a, b), x| (a.min(x), b.max(x)))
                };
                for i in [2.5, 5.5, 7.5, 13.5, 15.5] {
                    assert!(open(i).0 < 0.2, "{i} {:?}", open(i));
                }
                for i in [1.5, 3.5, 9.5, 14.5] {
                    assert!(open(i).1 > 0.25, "{i} {:?}", open(i));
                }
            }
        }
    }
}
