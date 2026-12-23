//! One NPC speaks at a time. The game generates bounded 10 ms blocks. Only
//! the stereo decoder can acknowledge a pose and advance the dialogue clock.
use super::{Cue, Entry, Expression, Tongue};
use chronicles_time::DeterministicRng;
use crossbeam_queue::ArrayQueue;
use std::sync::atomic::{AtomicU32, Ordering::*};

mod articulation;
mod prosody;
mod synth;
#[cfg(test)]
mod tests;
mod tract;
const RATE: usize = 24_000;
const BLOCK: usize = RATE / 100;
const AHEAD: usize = 18;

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
}

impl Speaker {
    pub fn new(world: u64, id: &str, low: bool) -> Self {
        let domain = DeterministicRng::from_key(world, b"npc.voice.v1").next_u64();
        let key = DeterministicRng::from_key(domain, id.as_bytes()).next_u64();
        // Encode the register too, so a debug seed reproduces the entire voice.
        Self::from_seed((key >> 1) | ((low as u64) << 63))
    }

    fn from_seed(seed: u64) -> Self {
        let low = seed >> 63 != 0;
        let mut rng = DeterministicRng::new(seed);
        // Append new draws at the end to keep existing voices stable.
        let mut draw = || rng.next_f64() as f32 * 2. - 1.;
        let base = if low {
            119. + 24. * draw()
        } else {
            182. + 29. * draw()
        };
        let length = if low { 0.96 } else { 1.09 } + 0.066 * draw();
        Self {
            seed,
            base,
            tract: [
                length + 0.042 * draw(),
                length + 0.029 * draw(),
                length + 0.047 * draw(),
            ],
            closure: 1. + 0.18 * draw(),
            brightness: 0.62 + 0.15 * draw(),
            air: 1. + 0.37 * draw(),
            range: 1. + 0.25 * draw(),
            duration: 1. + 0.095 * draw(),
            pause: 1. + 0.19 * draw(),
            vibrato: 1. + 0.27 * draw(),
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
            "audio    24 kHz   energy {:.2}   pitch {:+.2}   accent {:.2}",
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
                face.brow -= 0.15 * beat;
                face.squint += 0.10 * beat;
                face.sneer += 0.045 * beat;
            }
            Smile | Laugh | Smirk | Love | Grateful | Relieved | Proud => {
                face.smile += 0.09 * beat + 0.045 * lift;
                face.squint += 0.085 * beat;
                face.brow += 0.09 * lift;
            }
            Sad | Cry | Worried | Pleading | Afraid | Ashamed | Shy | Tired => {
                face.inner += 0.12 * beat + 0.07 * lift;
                face.brow += 0.045 * lift;
                face.lids -= 0.06 * beat;
            }
            _ => {
                face.brow += 0.14 * lift + 0.055 * beat;
                face.inner += 0.08 * beat;
            }
        }
    }
}

struct Packet {
    epoch: u32,
    pcm: [f32; BLOCK],
    frame: Frame,
}

pub(crate) struct Channel {
    pending: ArrayQueue<Packet>,
    played: ArrayQueue<(u32, Frame)>,
    epoch: AtomicU32,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            pending: ArrayQueue::new(AHEAD),
            played: ArrayQueue::new(AHEAD),
            epoch: AtomicU32::new(0),
        }
    }
}

impl Channel {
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
}

impl Reader {
    pub(crate) fn sample(&mut self, channel: &Channel, volume: &AtomicU32) -> f32 {
        if self.offset == 0 {
            self.current = channel.pending.pop();
            self.gain = f32::from_bits(volume.load(Relaxed));
        }
        let mut sample = self.last * 0.94;
        if let Some(packet) = &self.current
            && packet.epoch == channel.epoch.load(Acquire)
        {
            sample = packet.pcm[self.offset] * self.gain;
            if self.offset + 1 == BLOCK {
                channel.played.force_push((packet.epoch, packet.frame));
            }
        }
        self.offset = (self.offset + 1) % BLOCK;
        self.last = if sample.abs() < 1e-7 { 0. } else { sample };
        self.last
    }
}

#[derive(Default)]
pub(super) struct Playback {
    line: Option<usize>,
    stalled: f32,
    disabled: bool,
    front: Option<Frame>,
    score: Option<Score>,
}

impl Playback {
    pub(super) fn current(&self) -> Option<Frame> {
        self.front
    }

    pub(super) fn fallback(&self) -> bool {
        self.disabled
    }

    pub(super) fn stop(&mut self, bus: &Channel) {
        if self.line.is_some() {
            bus.clear();
            *self = Self::default();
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
        }
        if self.disabled {
            return false;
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
}

// Offline portrait capture runs on a fixed clock. Render the same blocks
// as the live queue, including the final release, even without a device.
pub(super) fn preview(entry: &Entry, speaker: &Speaker) -> (Vec<Frame>, Vec<u8>) {
    let mut score = Score::new(entry, speaker, 34.);
    let mut poses = Vec::new();
    let mut audio = Vec::new();
    while let Some(packet) = score.render(entry, 0) {
        poses.push(packet.frame);
        for x in packet.pcm {
            audio.extend_from_slice(&((x * 32767.) as i16).to_le_bytes());
        }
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
            steps += 1.6 * delivery.tempo;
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
        let steps = steps.round().max(1.) as usize;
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
            c,
        } = self.current?;
        if self.held + 1e-4 < pause {
            self.held += 0.01;
            self.phrase = 0;
            let (pcm, mut frame) = self.synth.pause(self.held / pause, held_inhale, true);
            frame.shown = at as f32;
            frame.held = Some((at, self.held));
            return Some(Packet { epoch, pcm, frame });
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
            self.at += span;
            self.current = None;
            self.held = 0.;
            self.elapsed = 0;
        }
        Some(Packet { epoch, pcm, frame })
    }
}
