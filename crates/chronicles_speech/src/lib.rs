//! Speech for the residents, made on the player's own machine.
//!
//! This crate runs the four networks of Supertonic 3, a text-to-speech model
//! by Supertone that speaks 31 languages, Indonesian among them. The weights
//! are not part of this program: `tools/voice/setup.ps1` fetches them, and
//! they are under their own licence (OpenRAIL-M, see `tools/voice/README.md`).
//! The arithmetic is written here, for this model alone, which makes it both
//! small and quick: there is no ONNX Runtime to install, the weights are put
//! in order once instead of at every step, and the answer without text that
//! guides each step is not looked up letter by letter.
//!
//! A sentence is made in three stages. [`Engine::begin`] reads the text and
//! decides how long it takes. [`Engine::refine`] turns noise into speech in
//! a few steps; the last one also tells which letter is heard when.
//! [`Engine::speak`] makes samples, as few at a time as the caller likes.

mod acting;
mod flow;
mod layers;
mod math;
mod pool;
mod reading;
mod vocoder;
mod weights;

pub use acting::{Acting, Feeling};
use flow::{FRAME, Flow, Prompt};
use layers::{LONGEST, Room};
use pool::Pool;
use reading::{Reader, STYLE, TEMPO, Timer};
use std::io::Result;
use std::path::Path;
use vocoder::{Past, Vocoder};
use weights::{Weights, bad, read};

/// Samples in a second.
pub const RATE: u32 = 44_100;
/// Samples in a frame, about seventy milliseconds.
pub const HOP: usize = 3072;

/// How somebody sounds, as numbers that may be mixed with another's.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    style: Vec<f32>,
    tempo: Vec<f32>,
}

impl Voice {
    /// The sum of voices, each times its share.
    pub fn mix<'a>(parts: impl IntoIterator<Item = (&'a Voice, f32)>) -> Self {
        let mut mixed = Self {
            style: vec![0.0; STYLE.0 * STYLE.1],
            tempo: vec![0.0; TEMPO.0 * TEMPO.1],
        };
        for (voice, share) in parts {
            math::add(&mut mixed.style, &voice.style, share);
            math::add(&mut mixed.tempo, &voice.tempo, share);
        }
        mixed
    }

    /// Takes some rows of the table for how a voice sounds from another. The
    /// networks look at the rows one by one, so the result is a voice that
    /// neither of the two mixtures has.
    pub fn graft(&mut self, other: &Voice, rows: impl Fn(usize) -> bool) {
        let own = self.style.chunks_exact_mut(STYLE.1);
        for (row, (to, from)) in own.zip(other.style.chunks_exact(STYLE.1)).enumerate() {
            if rows(row) {
                to.copy_from_slice(from);
            }
        }
    }

    /// Takes the rhythm of another voice.
    pub fn keep_time(&mut self, other: &Voice) {
        self.tempo.copy_from_slice(&other.tempo);
    }

    /// A voice in the file format of the model.
    fn read(path: &Path) -> Result<Self> {
        let file: serde_json::Value = serde_json::from_slice(&read(path)?)?;
        let part = |name: &str, size: usize| {
            let mut numbers = Vec::with_capacity(size);
            flatten(&file[name]["data"], &mut numbers);
            if numbers.len() == size && numbers.iter().all(|x| x.is_finite()) {
                Ok(numbers)
            } else {
                Err(bad(&format!("{}: bad {name}", path.display())))
            }
        };
        Ok(Self {
            style: part("style_ttl", STYLE.0 * STYLE.1)?,
            tempo: part("style_dp", TEMPO.0 * TEMPO.1)?,
        })
    }
}

fn flatten(value: &serde_json::Value, into: &mut Vec<f32>) {
    match value {
        serde_json::Value::Array(values) => values.iter().for_each(|v| flatten(v, into)),
        value => into.push(value.as_f64().unwrap_or(f64::NAN) as f32),
    }
}

/// The voices that come with the model: five women, then five men.
pub const VOICES: [&str; 10] = ["F1", "F2", "F3", "F4", "F5", "M1", "M2", "M3", "M4", "M5"];

pub struct Engine {
    pool: Pool,
    room: Room,
    index: Vec<i64>,
    voices: Vec<Voice>,
    timer: Timer,
    reader: Reader,
    flow: Flow,
    vocoder: Vocoder,
}

/// One sentence on its way from text to sound.
pub struct Speech {
    /// The characters that the frames look at, tags around them included.
    letters: Vec<char>,
    prompt: Prompt,
    sound: Vec<f32>,
    time: f32,
    /// How much each frame looked at each letter, step after step.
    seen: Vec<f32>,
    past: Past,
    spoken: usize,
    samples: usize,
}

impl Speech {
    /// How far the sound has come, from noise at 0 to speech at 1.
    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn frames(&self) -> usize {
        self.sound.len() / FRAME
    }

    pub fn seconds(&self) -> f32 {
        self.samples as f32 / RATE as f32
    }

    pub fn finished(&self) -> bool {
        self.spoken == self.frames()
    }

    /// The text that is spoken, without its tags.
    pub fn text(&self) -> &[char] {
        &self.letters[OPEN.len()..self.letters.len() - CLOSE.len()]
    }

    /// For each frame, how much it looked at each character of
    /// [`Speech::text`]. Nothing before the second step.
    pub fn seen(&self) -> impl Iterator<Item = &[f32]> {
        self.seen
            .chunks_exact(self.letters.len())
            .map(|row| &row[OPEN.len()..row.len() - CLOSE.len()])
    }

    /// When the middle of each character of [`Speech::text`] is heard, in
    /// seconds, and how sure that is. In order, but for characters that make
    /// no sound of their own.
    pub fn heard(&self) -> Vec<(f32, f32)> {
        let mut sums = vec![(0.0, 0.0); self.text().len()];
        for (frame, row) in self.seen().enumerate() {
            for (sum, &share) in sums.iter_mut().zip(row) {
                sum.0 += (frame as f32 + 0.5) * share;
                sum.1 += share;
            }
        }
        let second = HOP as f32 / RATE as f32;
        sums.iter()
            .map(|&(at, sure)| (at / (sure + 1e-9) * second + LATE, sure))
            .collect()
    }
}

/// The frames look at a letter a little before it is heard, in seconds.
const LATE: f32 = 0.040;
/// Before this moment the sound is still noise, and looks nowhere.
const FORMED: f32 = 0.3;

const OPEN: &str = "<id>";
const CLOSE: &str = "</id>";

impl Engine {
    /// Reads the model in `folder` and works on `threads` threads.
    pub fn load(folder: &Path, threads: usize) -> Result<Self> {
        let mut pool = Pool::new(threads.clamp(1, 16));
        let index: Vec<i64> =
            serde_json::from_slice(&read(&folder.join("onnx/unicode_indexer.json"))?)?;
        let voices = VOICES
            .iter()
            .map(|name| Voice::read(&folder.join(format!("voice_styles/{name}.json"))))
            .collect::<Result<_>>()?;
        let open = |name: &str| read(&folder.join(format!("onnx/{name}.onnx")));
        let timer = Timer::new(&Weights::read(&open("duration_predictor")?)?)?;
        let reader = Reader::new(&Weights::read(&open("text_encoder")?)?, &mut pool)?;
        let vocoder = Vocoder::new(&Weights::read(&open("vocoder")?)?)?;
        let flow = Flow::new(&Weights::read(&open("vector_estimator")?)?, &mut pool)?;
        Ok(Self {
            pool,
            room: Room::default(),
            index,
            voices,
            timer,
            reader,
            flow,
            vocoder,
        })
    }

    /// The voices of [`VOICES`], in the same order.
    pub fn voices(&self) -> &[Voice] {
        &self.voices
    }

    fn id(&self, letter: char) -> Option<u16> {
        let id = *self.index.get(letter as usize)?;
        u16::try_from(id).ok()
    }

    /// Reads `text`, leaving out characters the model does not know.
    /// `pace` is 1 for the voice's own speed and more to speak faster;
    /// the same `seed` gives the same take.
    pub fn begin(&mut self, text: &str, voice: &Voice, pace: f32, seed: u64) -> Speech {
        let known = |c: &char| self.id(*c).is_some();
        let mut letters: Vec<char> = OPEN.chars().collect();
        let most = LONGEST - OPEN.len() - CLOSE.len();
        letters.extend(text.chars().filter(known).take(most));
        letters.extend(CLOSE.chars());
        let ids: Vec<u16> = letters.iter().filter_map(|&c| self.id(c)).collect();
        let (pool, room) = (&mut self.pool, &mut self.room);
        let seconds = self.timer.seconds(pool, &ids, &voice.tempo, room);
        let seconds = (seconds / pace.clamp(0.5, 2.0)).clamp(0.1, 60.0);
        let read = self.reader.read(pool, &ids, &voice.style, room);
        let prompt = self.flow.prepare(pool, &read, &voice.style);
        let samples = (seconds * RATE as f32) as usize;
        Speech {
            letters,
            prompt,
            sound: noise(seed, samples.div_ceil(HOP) * FRAME),
            time: 0.0,
            seen: Vec::new(),
            past: Past::default(),
            spoken: 0,
            samples,
        }
    }

    /// Takes one step towards speech, up to the moment `until`. With `guide`
    /// it keeps to the words and to the voice more strictly, for twice the
    /// work.
    pub fn refine(&mut self, speech: &mut Speech, until: f32, guide: bool) {
        let until = until.min(1.0);
        if until <= speech.time {
            return;
        }
        let seen = (speech.time > FORMED).then_some(&mut speech.seen);
        let way = self.flow.step(
            &mut self.pool,
            &speech.sound,
            speech.time,
            guide,
            &speech.prompt,
            &mut self.room,
            seen,
        );
        math::add(&mut speech.sound, &way, until - speech.time);
        speech.time = until;
    }

    /// Adds the samples of up to `frames` more frames to `out`.
    pub fn speak(&mut self, speech: &mut Speech, frames: usize, out: &mut Vec<f32>) {
        let end = speech.frames().min(speech.spoken.saturating_add(frames));
        let start = out.len();
        self.vocoder.speak(
            &mut self.pool,
            &speech.sound[speech.spoken * FRAME..end * FRAME],
            &mut speech.past,
            &mut self.room,
            out,
        );
        let left = speech.samples.saturating_sub(speech.spoken * HOP);
        out.truncate(start + left);
        speech.spoken = end;
    }
}

/// Numbers from the normal distribution, the same for the same seed.
fn noise(seed: u64, count: usize) -> Vec<f32> {
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    };
    (0..count)
        .map(|_| {
            let size = (-2.0 * (1.0 - next()).ln()).sqrt();
            (size * (std::f64::consts::TAU * next()).cos()) as f32
        })
        .collect()
}
