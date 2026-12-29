//! One NPC speaks at a time. The game generates bounded 10 ms blocks. Only
//! the stereo decoder can acknowledge a pose and advance the dialogue clock.
use super::{Cue, Entry, Expression, Tongue};
use bevy::prelude::Vec2;
use chronicles_time::DeterministicRng;
use crossbeam_queue::ArrayQueue;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering::*},
};

mod articulation;
mod formant;
mod human;
pub(crate) mod lab;
mod mouth;
mod prosody;
mod room;
mod speech;
mod strain;
mod timbre;
mod spell;
mod cry;
mod stream;
pub(crate) use cry::Cry;
mod synth;
#[cfg(test)]
mod tests;
mod tract;
pub(crate) use room::Room;
pub(crate) use stream::Engine;

/// Makes the voices ready before anybody speaks, without holding anything up.
pub(crate) fn warm() {
    if Engine::chosen() == Engine::Human {
        human::warm();
    }
}

const RATE: usize = 24_000;
const BLOCK: usize = RATE / 100;
/// What the device is given. Only the voices learned from people fill it;
/// the rest is smoothed from `RATE`.
pub(crate) const OUT: usize = 2 * RATE;
const AHEAD: usize = 18;
/// The most blocks that ever lie ready.
const ROOM: usize = 32;

/// Whether conversations are spoken by a model rather than by rule.
pub(crate) fn learned() -> bool {
    Engine::chosen() == Engine::Human && human::ready() == Some(true)
}

/// Waits until the voices are ready.
#[cfg(test)]
pub(crate) fn prepare() {
    human::wait();
}

// Generated once per conversation from saved identity. Appearance edits,
// turn order, dialogue text and the running noise generator cannot reroll it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Speaker {
    pub seed: u64,
    pub base: f32,
    tract: [f32; 3],
    closure: f32,
    brightness: f32,
    air: f32,
    range: f32,
    duration: f32,
    pause: f32,
    vibrato: f32,
    /// How far the soft palate hangs open while they speak.
    nasal: f32,
    /// How readily the voice breaks up at the low end of a sentence.
    creak: f32,
    /// How uneven one beat of the voice is from the next.
    rough: f32,
    /// The clear, carrying edge that trained speakers have.
    ring: f32,
    /// Years, which only the voices learned from people know of.
    age: f32,
}

impl Speaker {
    pub fn new(world: u64, id: &str, low: bool) -> Self {
        let domain = DeterministicRng::from_key(world, b"npc.voice.v2").next_u64();
        let key = DeterministicRng::from_key(domain, id.as_bytes()).next_u64();
        // Encode the register too, so a debug seed reproduces the entire voice.
        Self::from_seed((key >> 1) | ((low as u64) << 63))
    }

    /// The voice of a seed typed in the studio.
    pub fn numbered(n: u32, low: bool) -> Self {
        let key = DeterministicRng::from_key(u64::from(n), b"npc.voice.given").next_u64();
        Self::from_seed((key >> 1) | ((low as u64) << 63))
    }

    /// The same person at another age.
    pub fn aged(self, years: f32) -> Self {
        Self { age: years, ..self }
    }

    /// The short number that stands for a voice somebody was born with.
    pub fn number(&self) -> u32 {
        ((self.seed << 1 >> 1) % u64::from(super::SEEDS)) as u32
    }

    /// The pitch they rest on.
    pub fn hertz(&self, engine: Engine) -> f32 {
        match engine {
            Engine::Human => human::Blend::of(self).hertz(),
            _ => self.base,
        }
    }

    /// What tells it from others, each from 0 to 1.
    pub fn traits(&self, engine: Engine) -> [(&'static str, f32); 5] {
        if engine == Engine::Human {
            return human::Blend::of(self).traits(self);
        }
        let low = self.seed >> 63 != 0;
        let share = |x: f32, a: f32, b: f32| ((x - a) / (b - a)).clamp(0.04, 1.);
        let size = self.tract.iter().sum::<f32>() / 3.;
        [
            ("Pitch", share(self.base.ln(), 80_f32.ln(), 300_f32.ln())),
            // A short throat rings high, so the other way round.
            ("Throat length", share(size, 1.28, 0.85)),
            ("Breath", share(self.air, 0.5, 1.5)),
            ("Roughness", share(self.rough, 0.3, 1.7)),
            (
                "Pace",
                share(self.duration, 1.11, if low { 0.89 } else { 0.9 }),
            ),
        ]
    }

    fn from_seed(seed: u64) -> Self {
        let low = seed >> 63 != 0;
        let mut rng = DeterministicRng::new(seed);
        // Append new draws at the end to keep existing voices stable.
        let mut draw = || rng.next_f64() as f32 * 2. - 1.;
        // Most people are near the middle of their register. The highest
        // man stays well under the lowest woman, in pitch and in the size
        // of the throat and mouth, so that one hears who is speaking.
        let pitch = 0.5 * (draw() + draw());
        let base = if low { 116. } else { 234. } * (pitch * if low { 0.29 } else { 0.20 }).exp();
        // Small people tend to have high voices, but not always.
        let size = 0.4 * pitch + 0.6 * draw();
        let length = if low { 0.955 } else { 1.155 } + 0.065 * size;
        Self {
            seed,
            base,
            tract: [
                length + 0.060 * draw(),
                length + 0.045 * draw(),
                length + 0.060 * draw(),
            ],
            closure: if low { 0.95 } else { 1.07 } + 0.15 * draw(),
            brightness: 0.76 + 0.13 * draw(),
            air: if low { 0.9 } else { 1.1 } + 0.34 * draw(),
            range: 1. + 0.22 * draw(),
            duration: 1. + 0.095 * draw(),
            pause: 1. + 0.19 * draw(),
            vibrato: 1. + 0.27 * draw(),
            nasal: 0.17 * (1. + draw()),
            creak: if low { 0.5 } else { 0.25 } * (1. + draw()),
            rough: 1. + 0.6 * draw(),
            ring: 1. + 0.4 * draw(),
            age: 30.,
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Frame {
    shown: f32,
    held: Option<(usize, f32)>,
    pub open: f32,
    pub round: f32,
    pub tongue: Tongue,
    energy: f32,
    pitch: f32,
    attack: f32,
}

impl Frame {
    pub(super) fn silent(self) -> bool {
        self.held.is_some() || (self.energy < 0.012 && self.open < 0.01)
    }

    pub(super) fn debug(self) -> String {
        format!(
            "audio    48 kHz   energy {:.2}   pitch {:+.2}   accent {:.2}",
            self.energy, self.pitch, self.attack
        )
    }

    // The expression seed remains in charge. The same accent lifts a
    // curious brow, tenses an angry eye or deepens an existing smile.
    pub(super) fn accent(self, face: &mut Expression, cue: Cue, show: f32) {
        use Cue::*;
        let strength = 0.4 + 0.6 * show;
        let lift = self.pitch * self.energy * strength;
        let beat = self.attack * strength;
        face.head.x += 0.065 * lift - 0.092 * beat;
        face.lids += 0.075 * lift;
        match cue {
            Angry | Annoyed | Disgust | Determined | Jealous => {
                face.flare += 0.19 * beat;
                face.knit += 0.14 * beat;
                face.brow -= 0.15 * beat;
                face.squint += 0.10 * beat;
                face.sneer += 0.045 * beat;
            }
            Smile | Laugh | Smirk | Love | Grateful | Relieved | Proud => {
                face.dimple += 0.17 * beat;
                face.smile += 0.09 * beat + 0.045 * lift;
                face.squint += 0.085 * beat;
                face.brow += 0.09 * lift;
            }
            Sad | Cry | Worried | Pleading | Afraid | Ashamed | Shy | Tired => {
                face.chin += 0.21 * beat;
                face.inner += 0.12 * beat + 0.07 * lift;
                face.brow += 0.045 * lift;
                face.lids -= 0.06 * beat;
            }
            _ => {
                face.arch += Vec2::splat(0.14 * lift);
                face.brow += 0.14 * lift + 0.055 * beat;
                face.inner += 0.08 * beat;
            }
        }
    }
}

struct Packet {
    epoch: u32,
    pcm: [f32; BLOCK],
    /// Halfway before each of those samples, where the engine knows better
    /// than a straight line.
    between: Option<[f32; BLOCK]>,
    frame: Frame,
}

impl Packet {
    fn fine(epoch: u32, pairs: &[[f32; 2]; BLOCK], frame: Frame) -> Self {
        Self {
            epoch,
            pcm: pairs.map(|p| p[1]),
            between: Some(pairs.map(|p| p[0])),
            frame,
        }
    }
}

/// Between whoever makes the sound and whoever plays it. Clones share it.
#[derive(Clone, Default)]
pub(crate) struct Channel(Arc<Queue>);

impl std::ops::Deref for Channel {
    type Target = Queue;
    fn deref(&self) -> &Queue {
        &self.0
    }
}

pub(crate) struct Queue {
    pending: ArrayQueue<Packet>,
    played: ArrayQueue<(u32, Frame)>,
    epoch: AtomicU32,
    /// A thread has more to say, and how often the ear had to wait for it.
    busy: AtomicBool,
    dry: AtomicU32,
    /// What is ready waits for its moment.
    held: AtomicBool,
    /// Whose voice it is now, 0 for nobody's, and how many metres off.
    owner: AtomicU32,
    far: AtomicU32,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            pending: ArrayQueue::new(ROOM),
            played: ArrayQueue::new(ROOM),
            epoch: AtomicU32::new(0),
            busy: AtomicBool::new(false),
            dry: AtomicU32::new(0),
            held: AtomicBool::new(false),
            owner: AtomicU32::new(0),
            far: AtomicU32::new(0),
        }
    }
}

impl Channel {
    /// Seconds of sound that lie ready.
    pub(super) fn ready(&self) -> f32 {
        self.pending.len() as f32 * 0.01
    }

    /// Keeps back what has been made, or lets it be heard.
    pub(super) fn hold(&self, held: bool) {
        self.held.store(held, Release);
    }

    /// Nobody speaks, or is about to.
    pub(super) fn free(&self) -> bool {
        !self.held.load(Acquire)
            && (self.owner.load(Acquire) == 0
                || self.pending.is_empty() && !self.busy.load(Acquire))
    }

    fn clear(&self) {
        self.epoch.fetch_add(1, AcqRel);
        while self.pending.pop().is_some() {}
        while self.played.pop().is_some() {}
    }
}

// No locks, allocation, analysis or world access on the audio callback.
#[derive(Default)]
pub(crate) struct Reader {
    current: Option<Packet>,
    offset: usize,
    gain: f32,
    last: f32,
    /// How dull a voice is that comes from far off.
    clear: f32,
    dull: f32,
}

impl Reader {
    #[cfg(test)]
    pub(crate) fn sample(&mut self, channel: &Channel, volume: &AtomicU32) -> f32 {
        self.pair(channel, volume)[1]
    }

    /// The next two samples at the rate of `OUT`.
    pub(crate) fn pair(&mut self, channel: &Channel, volume: &AtomicU32) -> [f32; 2] {
        if self.offset == 0 {
            let epoch = channel.epoch.load(Acquire);
            self.current = None;
            if !channel.held.load(Acquire) {
                self.current = channel.pending.pop();
            }
            while self.current.as_ref().is_some_and(|p| p.epoch != epoch) {
                self.current = channel.pending.pop();
            }
            // Nobody hears a silence last a moment longer.
            let heard = self.last.abs() > 1e-4;
            if self.current.is_none() && heard && channel.busy.load(Relaxed) {
                channel.dry.fetch_add(1, Relaxed);
            }
            let far = f32::from_bits(channel.far.load(Relaxed)).max(0.);
            let near = 1. / (1. + (far / 4.).powf(1.5));
            self.gain = f32::from_bits(volume.load(Relaxed)) * near;
            // The air and the open swallow what is high.
            self.clear = if far > 0. { 0.25 + 0.75 / (1. + far / 5.) } else { 1. };
        }
        let mut sample = self.last * 0.94;
        let mut between = None;
        if let Some(packet) = &self.current
            && packet.epoch == channel.epoch.load(Acquire)
        {
            sample = packet.pcm[self.offset] * self.gain;
            between = packet.between.as_ref().map(|b| b[self.offset] * self.gain);
            if self.offset + 1 == BLOCK {
                channel.played.force_push((packet.epoch, packet.frame));
            }
        }
        self.offset = (self.offset + 1) % BLOCK;
        // One number that is none would stay in every echo after it, and
        // nothing would be heard any more.
        let sound = |x: f32| if x.is_finite() && x.abs() >= 1e-7 { x } else { 0. };
        let sample = sound(sample);
        let between = sound(between.unwrap_or(0.5 * (self.last + sample)));
        self.last = sample;
        if self.clear >= 1. {
            self.dull = sample;
            return [between, sample];
        }
        [between, sample].map(|x| {
            self.dull = sound(self.dull + self.clear * (x - self.dull));
            self.dull
        })
    }
}

#[derive(Default)]
pub(super) struct Playback {
    line: Option<usize>,
    stalled: f32,
    disabled: bool,
    front: Option<Frame>,
    score: Option<Score>,
    pub(super) engine: Engine,
    /// More of the line is still being written.
    pub(super) live: bool,
    /// It is no speech at all, but this, drawn from a seed.
    pub(super) cry: Option<(Cry, u64)>,
    worker: Option<stream::Worker>,
    /// What the thread was last told: letters, and whether more would come.
    told: Option<(usize, bool)>,
    said: String,
    /// Which of all the playbacks this is, once it has spoken.
    own: u32,
    /// Metres from whoever listens, for a talk that is not theirs.
    pub(super) aside: Option<f32>,
}

impl Playback {
    /// Speaks with the engine the player has asked for.
    pub(super) fn chosen() -> Self {
        Self {
            engine: Engine::chosen(),
            ..Self::default()
        }
    }

    pub(super) fn current(&self) -> Option<Frame> {
        self.front
    }

    /// All that was made has been heard.
    pub(super) fn quiet(&self) -> bool {
        self.disabled || self.stalled > 0.06
    }

    pub(super) fn fallback(&self) -> bool {
        self.disabled
    }

    pub(super) fn stop(&mut self, bus: &Channel) {
        if self.line.is_some() {
            // Unless somebody else has taken the word.
            if bus.owner.load(Acquire) == self.own {
                bus.clear();
                bus.owner.store(0, Release);
            }
            *self = Self {
                own: self.own,
                aside: self.aside,
                engine: self.engine,
                live: self.live,
                cry: self.cry,
                worker: self.worker.take(),
                ..Self::default()
            };
        }
    }

    pub(super) fn drive(
        &mut self,
        bus: &Channel,
        line: usize,
        entry: &mut Entry,
        speaker: &Speaker,
        pace: f32,
        dt: f32,
    ) -> bool {
        if self.line != Some(line) {
            self.stop(bus);
            self.line = Some(line);
            self.take(bus);
        }
        if bus.owner.load(Acquire) != self.own {
            // One voice at a time. This one falls silent, and its words go on
            // by the clock.
            self.disabled = true;
            self.front = None;
            self.score = None;
        }
        if self.disabled {
            return false;
        }
        bus.far
            .store(self.aside.unwrap_or(0.).to_bits(), Relaxed);
        if self.engine != Engine::Tube || self.cry.is_some() {
            return self.dictate(bus, entry, speaker, pace, dt);
        }
        // A streaming answer normally appends letters. Preserve everything
        // already queued unless the model corrected the prefix in flight.
        if let Some(score) = &mut self.score
            && score.text != entry.text
        {
            if entry.text.starts_with(&score.text) {
                score.chars.extend(
                    entry.text[score.text.len()..]
                        .chars()
                        .map(|c| c.to_ascii_lowercase()),
                );
                score.text.clone_from(&entry.text);
            } else {
                bus.clear();
                self.score = None;
                self.front = None;
            }
        }
        let epoch = bus.epoch.load(Acquire);
        self.stalled += dt;
        while let Some((id, sample)) = bus.played.pop() {
            if id != epoch {
                continue;
            }
            self.stalled = 0.;
            entry.shown = sample.shown;
            entry.held = sample.held;
            self.front = Some(sample);
        }
        if self.stalled > 0.40 {
            // A missing or disconnected device must not strand the session.
            bus.clear();
            self.disabled = true;
            self.front = None;
            self.score = None;
            return false;
        }
        let score = self
            .score
            .get_or_insert_with(|| Score::new(entry, speaker, pace));
        // Limit work even if the decoder drains the queue concurrently.
        for _ in bus.pending.len()..AHEAD {
            let Some(packet) = score.render(entry, epoch) else {
                break;
            };
            // Single producer. The reader can only free additional slots.
            let result = bus.pending.push(packet);
            debug_assert!(result.is_ok());
        }
        if self.front.is_none() || self.stalled > 0.12 {
            self.front = Some(Frame::default());
        }
        true
    }
}

impl Playback {
    /// Whoever begins to speak has the word from then on.
    fn take(&mut self, bus: &Channel) {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        if self.own == 0 {
            self.own = NEXT.fetch_add(1, Relaxed);
        }
        if bus.owner.swap(self.own, AcqRel) != 0 {
            bus.clear();
        }
    }

    /// Hands the words to the thread that speaks and follows what is heard.
    fn dictate(
        &mut self,
        bus: &Channel,
        entry: &mut Entry,
        speaker: &Speaker,
        pace: f32,
        dt: f32,
    ) -> bool {
        // The words so far were corrected, so the line starts again from
        // the letter it has reached.
        if !entry.text.starts_with(&self.said) {
            bus.clear();
            self.said.clear();
            self.told = None;
        }
        let epoch = bus.epoch.load(Acquire);
        self.stalled += dt;
        while let Some((id, frame)) = bus.played.pop() {
            if id == epoch {
                self.stalled = 0.;
                entry.shown = frame.shown.min(entry.letters());
                entry.held = frame.held;
                self.front = Some(frame);
            }
        }
        if bus.held.load(Acquire) {
            self.stalled = 0.;
        }
        if self.stalled > 0.40 && self.told.is_some() && !entry.done() {
            bus.clear();
            self.disabled = true;
            self.front = None;
            return false;
        }
        let news = (entry.text.len(), self.live);
        if self.told != Some(news) {
            let line = self.told.is_none().then(|| {
                let at = entry.shown as usize;
                let held = entry.held.filter(|h| h.0 == at).map_or(0., |h| h.1);
                stream::Start {
                    speaker: *speaker,
                    engine: self.engine,
                    cry: self.cry,
                    at: (at, held),
                    pace,
                }
            });
            self.worker
                .get_or_insert_with(|| stream::Worker::new(bus.clone()))
                .say(
                    epoch,
                    line,
                    stream::Script {
                        aside: self.aside.is_some(),
                        ..stream::Script::of(entry, self.live)
                    },
                );
            self.told = Some(news);
            self.stalled = 0.;
            // Only the words are kept, to notice a correction.
            self.said.clone_from(&entry.text);
        }
        if self.front.is_none() || self.stalled > 0.12 {
            self.front = Some(Frame::default());
        }
        true
    }
}

// Plan once per phone. A streaming extension can change the following
// letter or turn a word-final vowel into a shorter medial vowel. Never
// shorten a sound already in flight or rewind its caption position.
#[derive(Clone, Copy)]
struct Segment {
    c: char,
    gesture: Option<articulation::Gesture>,
    span: usize,
    steps: usize,
    pause: f32,
    delivery: prosody::Delivery,
    contour: prosody::Contour,
    inhale: f32,
    held_inhale: f32,
    /// What rounding to whole blocks took from the sound or gave it.
    owed: f32,
}

struct Score {
    // Voiced blocks since the last phrase break, independent of frame rate.
    phrase: usize,
    current: Option<Segment>,
    linked: bool,
    text: String,
    chars: Vec<char>,
    synth: synth::Synth,
    at: usize,
    elapsed: usize,
    held: f32,
    speed: f32,
    owed: f32,
}

// Offline portrait capture runs on a fixed clock. Render the same blocks
// as the live queue, including the final release, even without a device.
pub(super) fn preview(entry: &Entry, speaker: &Speaker) -> (Vec<Frame>, Vec<u8>) {
    let (frames, sound) = match Engine::chosen() {
        Engine::Tube => spoken(entry, speaker),
        Engine::Human if human::wait() => {
            let (frames, sound) = human(entry, speaker);
            let mean = |[a, b]: [f32; 2]| 0.5 * (a + b);
            (frames, sound.into_iter().map(mean).collect())
        }
        engine => {
            let mut line = stream::Line::new(speaker, engine, RATE as f32, (0, 0.), 34.);
            line.feed(&stream::Script::of(entry, false));
            stream::whole(&mut line)
        }
    };
    let bytes = |x: &f32| ((x * 32767.) as i16).to_le_bytes();
    (frames, sound.iter().flat_map(bytes).collect())
}

/// The whole of a line by the voices learned from people.
fn human(entry: &Entry, speaker: &Speaker) -> (Vec<Frame>, Vec<[f32; 2]>) {
    let mut line = human::Human::new(speaker, (0, 0.), 34.);
    line.feed(&stream::Script::of(entry, false));
    let (mut frames, mut sound) = (Vec::new(), Vec::new());
    let mut block = [[0.; 2]; BLOCK];
    while let Some(frame) = line.insist(&mut block) {
        frames.push(frame);
        sound.extend(block);
    }
    (frames, sound)
}

fn spoken(entry: &Entry, speaker: &Speaker) -> (Vec<Frame>, Vec<f32>) {
    let mut score = Score::new(entry, speaker, 34.);
    let (mut poses, mut audio) = (Vec::new(), Vec::new());
    while let Some(packet) = score.render(entry, 0) {
        poses.push(packet.frame);
        audio.extend_from_slice(&packet.pcm);
    }
    (poses, audio)
}

impl Score {
    fn new(entry: &Entry, speaker: &Speaker, pace: f32) -> Self {
        let at = entry.shown as usize;
        Self {
            current: None,
            linked: false,
            phrase: 0,
            text: entry.text.clone(),
            chars: entry.text.chars().map(|c| c.to_ascii_lowercase()).collect(),
            synth: synth::Synth::new(*speaker),
            at,
            elapsed: 0,
            held: entry.held.filter(|v| v.0 == at).map_or(0., |v| v.1),
            owed: 0.,
            speed: (34. / pace.max(1.)).clamp(0.80, 1.28) * speaker.duration,
        }
    }

    // Use the same phone for anticipation and playback. In particular the
    // vowel in "banyak" must anticipate ny, not a plain alveolar n.
    fn phone_at(&self, entry: &Entry, at: usize) -> (char, usize) {
        let c = prosody::sound(&self.chars, at);
        let pair = match (c, self.chars.get(at + 1)) {
            ('n', Some('g')) => 'ŋ',
            ('n', Some('y')) => 'ɲ',
            ('s', Some('y')) => 'ʃ',
            ('k', Some('h')) => 'x',
            _ => return (c, 1),
        };
        if entry.pause_at(at + 1) > 0. {
            (c, 1)
        } else {
            (pair, 2)
        }
    }

    fn plan(&self, entry: &Entry) -> Option<Segment> {
        let at = self.at;
        self.chars.get(at)?;
        let (mut c, mut span) = self.phone_at(entry, at);
        let pause = entry.pause_at(at);
        let next = |n| self.chars.get(at + n).copied().unwrap_or(' ');
        let punct = |ch| matches!(ch, '.' | '!' | '?' | ':' | ';' | ',');
        let boundary = punct(c);
        if boundary {
            while span < 4
                && matches!(next(span), '.' | '?' | '!')
                && entry.pause_at(at + span) == 0.
            {
                if next(span) == '?' {
                    c = '?';
                }
                span += 1;
            }
        }
        let after = if entry.pause_at(at + span) > 0. {
            ' '
        } else {
            self.phone_at(entry, at + span).0
        };
        let emotion = entry
            .marks
            .iter()
            .rfind(|(i, m)| *i <= at && !m.cue.passing())
            .map_or((Cue::Calm, 0.), |(_, m)| (m.cue, m.strength));
        let mut delivery = prosody::Delivery::new(emotion);
        delivery.air *= self.synth.speaker.air;
        delivery.range *= self.synth.speaker.range;
        delivery.pause *= self.synth.speaker.pause;
        let contour = prosody::contour(&self.chars, at, c);
        let mut steps = articulation::duration(c, after) * self.speed * delivery.tempo;
        let mut inhale = 0.;
        let more = self.chars[at + span..]
            .iter()
            .take(8)
            .any(|ch| ch.is_alphabetic());
        let budget = (420. / delivery.air.sqrt()).round() as usize;
        if boundary {
            // A performance mark can land on either side of the space
            // after punctuation. Account for it only once.
            let mut written_pause = entry.pause_at(at + span);
            if self.chars.get(at + span) == Some(&' ') {
                written_pause += entry.pause_at(at + span + 1);
            }
            let punctuation = if span >= 3 {
                36.
            } else {
                articulation::duration(c, after)
            };
            steps = (punctuation * delivery.pause - written_pause * 100.).max(3.);
            if more
                && written_pause == 0.
                && self.phrase > 25
                && (self.phrase > 120 || !matches!(c, ',' | ';' | ':'))
            {
                // Short clauses need less recovery. Leave part of the
                // pause quiet even after a long, breathy sentence.
                let demand = (self.phrase as f32 / budget as f32).min(1.);
                inhale = delivery.air * (0.42 + 0.66 * demand.sqrt());
                steps += demand * 6. * delivery.pause;
            }
        } else if c == ' ' {
            // In unpunctuated speech breathe only between words. A marked
            // pause already owns its timing and is never extended here.
            if more && self.phrase >= budget && pause == 0. && entry.pause_at(at + 1) == 0. {
                steps = 19. * delivery.pause;
                inhale = delivery.air;
            } else {
                steps =
                    if self.linked || pause > 0. || at > 0 && !self.chars[at - 1].is_alphabetic() {
                        1.
                    } else {
                        2.
                    };
            }
        } else if prosody::vowel(c) && c != 'ə' {
            steps += if contour.accent >= 0.8 {
                1.
            } else if contour.accent < 0.2 {
                -1.
            } else {
                0.
            };
        }
        // Let the last syllable settle before punctuation, including a
        // final nasal. Do not change explicit pauses or queued segments.
        if prosody::vowel(c)
            && (punct(after)
                || (matches!(after, 'n' | 'm' | 'ŋ' | 'r' | 't' | 'ʔ')
                    && punct(next(span + if after == 'ŋ' { 2 } else { 1 }))))
        {
            // Feeling lingers on the last vowel.
            steps += (1.8 + delivery.linger) * delivery.tempo;
        }
        let held_inhale = if pause >= 0.22
            && self.chars[..at]
                .iter()
                .rev()
                .take(2)
                .find(|&&ch| ch != ' ')
                .is_some_and(|&ch| punct(ch))
        {
            delivery.air
        } else {
            0.
        };
        // Only carry a voiced ending through a plain space with a known
        // destination. A stream ending, mark or breath still releases fully.
        let link = articulation::can_link(c)
            && self.chars.get(at + span) == Some(&' ')
            && self.phrase + (steps.ceil() as usize) < budget
            && next(span + 1).is_alphabetic()
            && entry.pause_at(at + span) == 0.
            && entry.pause_at(at + span + 1) == 0.;
        if link && prosody::vowel(c) {
            steps *= 0.79;
        }
        if c.is_alphabetic() {
            steps *= contour.stretch;
            // Two consonants together share their time.
            let before = at.checked_sub(1).map_or(' ', |i| self.chars[i]);
            let lone = |ch: char| !ch.is_alphabetic() || prosody::vowel(ch);
            if !prosody::vowel(c) && c != 'ʔ' && !(lone(before) && lone(after)) {
                steps *= 0.88;
            }
            // Nobody is as even as a clock. The unevenness is the speaker's own.
            if prosody::vowel(c) {
                let key = (self.synth.speaker.seed as u32 ^ at as u32).wrapping_mul(0x9e37_79b1);
                steps *= 1. + 0.07 * ((key >> 16) as f32 / 32_767.5 - 1.);
            }
        }
        // Hand on what rounding cut off, so that the rhythm keeps its finer steps.
        let exact = steps + self.owed;
        let steps = exact.round().max(1.) as usize;
        let owed = (exact - steps as f32).clamp(-0.5, 0.5);
        let bridge =
            c == ' ' && self.linked && pause == 0. && inhale == 0. && after.is_alphabetic();
        let gesture = (c.is_alphabetic() || bridge).then(|| {
            let target = if link {
                self.phone_at(entry, at + span + 1).0
            } else {
                after
            };
            articulation::Gesture::new(c, target, steps, link)
        });
        Some(Segment {
            c,
            gesture,
            span,
            steps,
            pause,
            delivery,
            contour,
            inhale,
            held_inhale,
            owed,
        })
    }

    fn render(&mut self, entry: &Entry, epoch: u32) -> Option<Packet> {
        let at = self.at;
        if self.current.is_none() {
            self.current = self.plan(entry);
        }
        let Segment {
            gesture,
            span,
            steps,
            pause,
            delivery,
            contour,
            inhale,
            held_inhale,
            owed,
            c,
        } = self.current?;
        if self.held + 1e-4 < pause {
            self.held += 0.01;
            self.phrase = 0;
            let (pcm, mut frame) = self.synth.pause(self.held / pause, held_inhale, true);
            frame.shown = at as f32;
            frame.held = Some((at, self.held));
            return Some(Packet { epoch, pcm, between: None, frame });
        }
        let phase = (self.elapsed as f32 + 0.5) / steps as f32;
        let (mut pcm, mut frame) = if let Some(g) = gesture {
            self.phrase += usize::from(c.is_alphabetic());
            self.synth.block(g, self.elapsed, delivery, contour)
        } else {
            if steps >= 10 {
                self.phrase = 0;
            }
            self.synth.pause(phase, inhale, c != ' ' || steps >= 10)
        };
        self.elapsed += 1;
        frame.shown = at as f32 + span as f32 * self.elapsed as f32 / steps as f32;
        if self.elapsed >= steps {
            self.linked = gesture.is_some_and(|g| g.link);
            // Release into silence over 4 ms, even on a short consonant.
            if gesture.is_some_and(|g| g.release_to_silence()) {
                const RAMP: usize = RATE / 250;
                for (n, x) in pcm.iter_mut().rev().take(RAMP).enumerate() {
                    *x *= n as f32 / RAMP as f32;
                }
            }
            self.owed = owed;
            self.at += span;
            self.current = None;
            self.held = 0.;
            self.elapsed = 0;
        }
        Some(Packet { epoch, pcm, between: None, frame })
    }
}
