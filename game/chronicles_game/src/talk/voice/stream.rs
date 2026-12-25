//! Speech while it is still being written. A thread of its own turns the
//! words that have arrived into blocks of sound, so neither a slow frame nor
//! a slow language model can make the voice stutter. What has been played is
//! never made again.
use super::{
    BLOCK, Channel, Cry, Cue, Entry, Frame, Packet, ROOM, Speaker,
    formant::Formants,
    human::{self, Human, Next},
    mouth::{Mouth, Posture, STEP},
    speech::{Manner, Sound, Speech},
    tract::Tract,
};
use std::sync::{Arc, Condvar, Mutex, PoisonError, atomic::Ordering::*};
use std::time::{Duration, Instant};

/// What makes the sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Engine {
    /// Voices learned from people, if `tools/voice` holds the model.
    Human,
    /// Two-mass folds and a short tube, letter by letter.
    #[default]
    Tube,
    /// Pulses of the LF model through a row of moving resonances.
    Formant,
    /// The same pulses through the tube, with its resonances put right.
    Hybrid,
}

impl Engine {
    pub(crate) const ALL: [Self; 4] = [Self::Human, Self::Tube, Self::Formant, Self::Hybrid];

    /// Those that make up every sound from a seed.
    pub(crate) const MADE: [Self; 3] = [Self::Tube, Self::Formant, Self::Hybrid];

    /// The engine asked for in `CHRONICLES_VOICE`, or the best one there is.
    pub(crate) fn chosen() -> Self {
        static CHOICE: std::sync::OnceLock<Engine> = std::sync::OnceLock::new();
        *CHOICE.get_or_init(|| {
            match std::env::var("CHRONICLES_VOICE")
                .unwrap_or_default()
                .to_lowercase()
                .as_str()
            {
                "forman" | "formant" | "b" => Self::Formant,
                "hibrida" | "hybrid" | "c" => Self::Hybrid,
                "tabung" | "tube" | "a" => Self::Tube,
                "ai" => Self::Human,
                // Tests are the same with and without the model.
                _ if !cfg!(test) && human::folder().is_some() => Self::Human,
                _ => Self::default(),
            }
        })
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Human => "Suara AI",
            Self::Tube => "Tabung (lama)",
            Self::Formant => "Forman LF",
            Self::Hybrid => "Hibrida",
        }
    }
}

/// Brings the voice to the level the game expects.
const LEVEL: f32 = 0.19;

/// Leaves all but the highest peaks as they are.
pub(super) fn limit(x: f32) -> f32 {
    let over = x.abs() - 0.6;
    if over <= 0. {
        x
    } else {
        (0.6 + 0.35 * (over / 0.35).tanh()).copysign(x)
    }
}

/// Turns loud sounds down before their peaks would be cut, as somebody who
/// records a shout does. The ear still knows it for a shout by its pitch and
/// its colour.
#[derive(Default)]
pub(super) struct Compressor {
    peak: f32,
    cut: f32,
}
impl Compressor {
    const FROM: f32 = 0.42;
    pub(super) fn pass(&mut self, x: f32, rate: f32) -> f32 {
        // The peak outlasts a period of the lowest voice, so the gain follows
        // the syllable and never the wave itself.
        self.peak = (self.peak * (1. - 9. / rate)).max(x.abs());
        let cut = 1. - (Self::FROM / self.peak.max(Self::FROM)).powf(0.65);
        let ease = if cut > self.cut { 500. } else { 25. } / rate;
        self.cut += (cut - self.cut) * ease;
        x * (1. - self.cut)
    }
}

/// How loud the voice is, for the face, which follows what is really heard.
#[derive(Default)]
pub(super) struct Meter {
    pub energy: f32,
    pub accent: f32,
}
impl Meter {
    pub(super) fn hear(&mut self, block: &[f32]) {
        let power: f32 = block.iter().map(|x| x * x).sum();
        let level = ((power / block.len() as f32).sqrt() * 7.).clamp(0., 1.);
        let onset = (level - self.energy).max(0.);
        self.energy += (level - self.energy) * 0.38;
        self.accent = (self.accent * 0.85).max((onset * 1.8).min(1.));
    }
}

/// How far ahead words are planned, in seconds.
const LOOK: f32 = 0.30;

/// One line on its way from letters to sound.
pub(super) struct Line {
    speech: Speech,
    mouth: Mouth,
    tube: Formants,
    pipe: Option<Tract>,
    rate: f32,
    /// Steps of the mouth since the line began.
    steps: u32,
    /// Seconds without anything to say while more is on its way.
    starved: f32,
    meter: Meter,
    level: Compressor,
    pub(super) shown: f32,
    /// Kept for the laboratory: every sound as planned and the posture behind
    /// every step.
    pub(super) log: Option<Box<(Vec<Sound>, Vec<Posture>)>>,
}

impl Line {
    pub(super) fn new(
        speaker: &Speaker,
        engine: Engine,
        rate: f32,
        (at, held): (usize, f32),
        pace: f32,
    ) -> Self {
        let mouth = Mouth::new(*speaker);
        Self {
            speech: Speech::new(*speaker, at, held, pace),
            tube: Formants::new(speaker.seed, mouth.size(), 1., rate),
            mouth,
            pipe: (engine == Engine::Hybrid).then(|| Tract::new(speaker.tract, speaker.nasal)),
            rate,
            steps: 0,
            starved: 0.,
            meter: Meter::default(),
            level: Compressor::default(),
            shown: at as f32,
            log: None,
        }
    }

    pub(super) fn feed(&mut self, script: &Script) {
        self.speech.live = script.live;
        if script.manner.is_some() {
            self.speech.manner = script.manner;
        }
        self.speech.feed(&script.text, script.marks.iter().copied());
    }

    fn now(&self) -> f32 {
        self.steps as f32 * STEP
    }

    /// The next ten milliseconds, or nothing once all has been said.
    pub(super) fn render(&mut self, out: &mut [f32]) -> Option<Frame> {
        let t = self.now();
        let mut stuck = false;
        while self.speech.planned < t + LOOK {
            let before = self.speech.sounds.len();
            let more = self.speech.plan(self.starved > 0.12);
            if let Some(log) = &mut self.log {
                log.0.extend(self.speech.sounds.iter().skip(before));
            }
            if !more {
                stuck = true;
                break;
            }
            self.starved = 0.;
        }
        let left = self.speech.planned - t;
        if left < STEP * 0.5 && self.speech.complete() {
            return None;
        }
        if stuck && !self.speech.complete() && left < 0.10 {
            // The next word is late. Let the voice come to rest on this one
            // rather than break it off, as somebody does who searches.
            self.starved += 0.01;
            self.speech.wait(0.01);
        }
        let n = Formants::step(self.rate);
        let mut last = Default::default();
        for part in out.chunks_mut(n) {
            let t = self.now();
            let p = self.mouth.step(&mut self.speech, t);
            match &mut self.pipe {
                Some(pipe) => self.tube.render_tube(&p, pipe, part),
                None => self.tube.render(&p, part),
            }
            if let Some(log) = &mut self.log {
                log.1.push(p);
            }
            last = p;
            self.steps += 1;
        }
        for x in out.iter_mut() {
            *x = limit(self.level.pass(LEVEL * *x, self.rate));
        }
        self.meter.hear(out);
        let mut frame = self.mouth.frame(&last, self.meter.energy);
        frame.attack = self.meter.accent;
        let (shown, held) = self.mouth.place(&self.speech, self.now());
        self.shown = self.shown.max(shown);
        frame.shown = self.shown;
        frame.held = held;
        Some(frame)
    }
}

/// What there is to say so far.
#[derive(Clone, Default)]
pub(super) struct Script {
    pub text: String,
    pub marks: Vec<(usize, Cue, f32, f32)>,
    pub live: bool,
    pub manner: Option<Manner>,
    /// How much pain the voice has to get past.
    pub strain: f32,
    /// It is not meant for the player.
    pub aside: bool,
}

impl Script {
    pub(super) fn of(entry: &Entry, live: bool) -> Self {
        Self {
            text: entry.text.clone(),
            marks: entry
                .marks
                .iter()
                .map(|(i, m)| (*i, m.cue, m.strength, m.pause))
                .collect(),
            live,
            manner: None,
            strain: entry.strain,
            aside: false,
        }
    }
}

/// Who is to say a new line, and from where.
#[derive(Clone, Copy)]
pub(super) struct Start {
    pub speaker: Speaker,
    pub engine: Engine,
    pub cry: Option<(Cry, u64)>,
    /// The letter, and the seconds already waited before it.
    pub at: (usize, f32),
    pub pace: f32,
}

/// A line in the hands of whichever engine speaks it.
enum Mouthpiece {
    Made(Box<Line>),
    Human(Box<Human>),
    /// All of it is there already.
    Cry(std::vec::IntoIter<([[f32; 2]; BLOCK], Frame)>),
}

impl Mouthpiece {
    fn new(s: &Start) -> Self {
        if let Some((kind, own)) = s.cry {
            return Self::Cry(super::cry::cry(kind, &s.speaker, s.engine, own).into_iter());
        }
        if s.engine == Engine::Human {
            human::warm();
            // Unless it is known that the model cannot be read.
            if human::ready() != Some(false) {
                return Self::Human(Box::new(Human::new(&s.speaker, s.at, s.pace)));
            }
        }
        let engine = match s.engine {
            Engine::Human => Engine::Formant,
            engine => engine,
        };
        let line = Line::new(&s.speaker, engine, super::RATE as f32, s.at, s.pace);
        Self::Made(Box::new(line))
    }

    fn feed(&mut self, script: &Script) {
        match self {
            Self::Made(line) => line.feed(script),
            Self::Human(line) => line.feed(script),
            Self::Cry(_) => {}
        }
    }
}

struct Order {
    epoch: u32,
    /// A new line, if this is not the rest of the present one.
    line: Option<Start>,
    script: Script,
}

#[derive(Default)]
struct Desk {
    order: Mutex<(Option<Order>, bool)>,
    bell: Condvar,
}

/// The thread that speaks. It ends when this is dropped.
pub(super) struct Worker(Arc<Desk>);

impl Worker {
    pub(super) fn new(bus: Channel) -> Self {
        let desk = Arc::new(Desk::default());
        let own = desk.clone();
        // Without a thread the line falls back to silent text.
        let _ = std::thread::Builder::new()
            .name("npc voice".into())
            .spawn(move || work(&own, &bus));
        Self(desk)
    }

    pub(super) fn say(&self, epoch: u32, line: Option<Start>, script: Script) {
        let mut desk = self.0.order.lock().unwrap_or_else(PoisonError::into_inner);
        // Two orders before the thread woke up: the newer words, on the line
        // that was to begin.
        let line = line.or_else(|| {
            desk.0
                .take()
                .filter(|o| o.epoch == epoch)
                .and_then(|o| o.line)
        });
        desk.0 = Some(Order {
            epoch,
            line,
            script,
        });
        self.0.bell.notify_one();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.0
            .order
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1 = true;
        self.0.bell.notify_one();
    }
}

/// Blocks kept ready by the voices that are made a phrase at a time: longer
/// than any single piece of their work.
const DEEP: usize = 28;

fn work(desk: &Desk, bus: &Channel) {
    let mut line: Option<(u32, Start, Mouthpiece)> = None;
    let mut script = Script::default();
    // There was something to do the last time round.
    let mut busy = false;
    // When the line was begun, when it was first heard and how often the
    // device had found nothing by then.
    let mut begun = Instant::now();
    let mut heard: Option<(f32, u32)> = None;
    loop {
        let order = {
            let mut guard = desk.order.lock().unwrap_or_else(PoisonError::into_inner);
            if line.is_none() {
                while guard.0.is_none() && !guard.1 {
                    guard = desk
                        .bell
                        .wait(guard)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            } else if guard.0.is_none() && !guard.1 && !busy {
                guard = desk
                    .bell
                    .wait_timeout(guard, Duration::from_millis(5))
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
            if guard.1 {
                bus.busy.store(false, Release);
                return;
            }
            guard.0.take()
        };
        if let Some(order) = order {
            if let Some(new) = order.line {
                line = Some((order.epoch, new, Mouthpiece::new(&new)));
                (begun, heard) = (Instant::now(), None);
            }
            if let Some((_, _, l)) = line.as_mut().filter(|l| l.0 == order.epoch) {
                l.feed(&order.script);
                script = order.script;
            }
        }
        busy = false;
        let Some((epoch, start, l)) = &mut line else {
            continue;
        };
        if *epoch != bus.epoch.load(Acquire) {
            // Interrupted. Nothing of it is needed any more.
            bus.busy.store(false, Release);
            line = None;
            continue;
        }
        let l = match l {
            Mouthpiece::Made(l) => l,
            Mouthpiece::Cry(rest) => {
                while bus.pending.len() < DEEP && *epoch == bus.epoch.load(Acquire) {
                    let Some((pcm, frame)) = rest.next() else {
                        line = None;
                        break;
                    };
                    let _ = bus.pending.push(Packet::fine(*epoch, &pcm, frame));
                }
                continue;
            }
            Mouthpiece::Human(l) => {
                bus.busy.store(true, Release);
                let mut done = false;
                let mut pcm = [[0.; 2]; BLOCK];
                while !done && bus.pending.len() < DEEP && *epoch == bus.epoch.load(Acquire) {
                    let frame = match l.render(&mut pcm) {
                        Next::Block(frame) => frame,
                        // Rest is laid out sparingly, so that the voice can
                        // set in as soon as it is ready.
                        Next::Wait if bus.pending.len() < 2 => l.rest(&mut pcm),
                        Next::Wait => break,
                        Next::Done => {
                            done = true;
                            break;
                        }
                    };
                    let _ = bus.pending.push(Packet::fine(*epoch, &pcm, frame));
                }
                let dry = bus.dry.load(Relaxed);
                if l.spoken && heard.is_none() {
                    heard = Some((begun.elapsed().as_secs_f32(), dry));
                }
                if done {
                    bus.busy.store(false, Release);
                    if let Some((after, before)) = heard {
                        let gaps = dry - before;
                        bevy::log::info!(
                            "voice: ready after {after:.2} s, {gaps} breaks in the sound"
                        );
                    }
                    line = None;
                    continue;
                }
                match human::ready() {
                    Some(true) => busy = l.toil(bus.pending.len() as f32 * 0.01),
                    // Still being read.
                    None => {}
                    Some(false) => {
                        let mut other = Mouthpiece::new(start);
                        other.feed(&script);
                        line = Some((*epoch, *start, other));
                    }
                }
                continue;
            }
        };
        // Start lean, and lay in more each time the ear ran ahead.
        let depth = (12 + 4 * bus.dry.load(Relaxed) as usize).min(ROOM);
        while bus.pending.len() < depth {
            let mut pcm = [0.; BLOCK];
            let Some(frame) = l.render(&mut pcm) else {
                bus.busy.store(false, Release);
                line = None;
                break;
            };
            let _ = bus.pending.push(Packet {
                epoch: *epoch,
                pcm,
                between: None,
                frame,
            });
            bus.busy.store(true, Release);
            if *epoch != bus.epoch.load(Acquire) {
                break;
            }
        }
    }
}

/// The whole of a line at once, on a fixed clock.
pub(super) fn whole(line: &mut Line) -> (Vec<Frame>, Vec<f32>) {
    let block = (line.rate / 100.) as usize;
    let (mut frames, mut sound) = (Vec::new(), Vec::new());
    loop {
        let at = sound.len();
        sound.resize(at + block, 0.);
        match line.render(&mut sound[at..]) {
            Some(frame) => frames.push(frame),
            None => {
                sound.truncate(at);
                return (frames, sound);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Playback, Reader};
    use super::*;
    use std::sync::atomic::AtomicU32;

    fn entry(text: &str) -> Entry {
        let mut e = Entry::said(text.into());
        e.npc = true;
        e.shown = 0.;
        e
    }

    fn script(text: &str, live: bool) -> Script {
        Script {
            text: text.into(),
            live,
            ..Default::default()
        }
    }

    fn line(engine: Engine) -> Line {
        Line::new(
            &Speaker::new(3, "sari", false),
            engine,
            super::super::RATE as f32,
            (0, 0.),
            34.,
        )
    }

    #[test]
    fn a_line_is_finite_repeatable_and_ends_on_its_last_letter() {
        for engine in [Engine::Formant, Engine::Hybrid] {
            for text in [
                "Selamat pagi, bagaimana kabarmu hari ini?",
                "Hah?! 17.500 rupiah... KTP-ku!",
                "Hmm",
                "...",
                "a",
                "",
                "\"Ya,\" katanya (pelan) — lalu pergi.",
            ] {
                let say = || {
                    let mut l = line(engine);
                    l.feed(&script(text, false));
                    whole(&mut l)
                };
                let (frames, sound) = say();
                assert!(
                    sound.iter().all(|x| x.is_finite() && x.abs() < 1.),
                    "{text}"
                );
                assert_eq!(sound, say().1);
                if let Some(last) = frames.last() {
                    assert_eq!(last.shown, text.chars().count() as f32, "{text}");
                }
                assert!(frames.windows(2).all(|w| w[1].shown >= w[0].shown));
            }
        }
    }

    #[test]
    fn words_that_arrive_one_by_one_sound_as_if_known_from_the_start() {
        let text = "Besok pagi kita akan berangkat menuju kota. Jangan lupa membawa bekal.";
        let mut at_once = line(Engine::Formant);
        at_once.feed(&script(text, true));
        let mut slowly = line(Engine::Formant);
        let n = text.chars().count();
        let (mut a, mut b) = ([0.; BLOCK], [0.; BLOCK]);
        let mut same = 0;
        for i in 0..150 {
            // A language model writes far faster than anyone speaks.
            let known: String = text.chars().take((24 + 2 * i).min(n)).collect();
            slowly.feed(&script(&known, true));
            at_once.render(&mut a);
            slowly.render(&mut b);
            same += usize::from(a == b);
        }
        assert_eq!(same, 150);
    }

    #[test]
    fn a_late_word_is_waited_for_and_never_cut_in_two() {
        let mut l = line(Engine::Formant);
        l.feed(&script("Aku mau per", true));
        let mut pcm = [0.; BLOCK];
        for _ in 0..200 {
            assert!(l.render(&mut pcm).is_some());
            assert!(l.shown <= 8., "{}", l.shown);
        }
        assert!(pcm.iter().all(|x| x.abs() < 0.01));
        l.feed(&script("Aku mau pergi.", false));
        let (frames, _) = whole(&mut l);
        assert_eq!(frames.last().unwrap().shown, 14.);
        assert!(frames.len() > 20 && frames.len() < 110);
    }

    #[test]
    fn lips_close_on_b_and_open_on_a_and_the_tip_rises_for_t() {
        let mut l = line(Engine::Formant);
        l.feed(&script("Aba ata.", false));
        let (frames, _) = whole(&mut l);
        let near = |i: f32| {
            frames
                .iter()
                .filter(|f| f.shown > i && f.shown <= i + 1.)
                .copied()
                .collect::<Vec<_>>()
        };
        assert!(near(1.).iter().any(|f| f.open == 0.));
        assert!(near(2.).iter().any(|f| f.open > 0.35));
        assert!(near(5.).iter().any(|f| f.tongue.tip > 0.9));
    }

    #[test]
    fn a_question_ends_high_a_statement_low_and_the_rest_is_nearly_level() {
        let tones = |text: &str| {
            let mut s = Speech::new(Speaker::new(3, "sari", false), 0, 0., 34.);
            s.feed(text, std::iter::empty());
            while s.plan(false) {}
            s.tones.iter().map(|t| t.end).collect::<Vec<_>>()
        };
        let ask = tones("Kamu mau pergi ke kota?");
        let tell = tones("Kamu mau pergi ke kota.");
        let call = tones("Kamu mau pergi ke kota!");
        assert!(ask.last() > ask.first() && *ask.last().unwrap() > 4.);
        assert!(*tell.last().unwrap() < -2.5);
        let top = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max);
        assert!(top(&call) > top(&tell) + 1.);
        // No humming up and down on every word before the point.
        let body = &tell[..tell.len() - 2];
        let low = body.iter().copied().fold(f32::MAX, f32::min);
        assert!(top(body) - low < 2.2, "{body:?}");
    }

    #[test]
    fn a_silence_the_script_asks_for_is_held_at_its_letter() {
        let mut l = line(Engine::Formant);
        l.feed(&Script {
            text: "Aku tahu.".into(),
            marks: vec![(4, Cue::Think, 0.6, 0.35)],
            ..Default::default()
        });
        let (frames, _) = whole(&mut l);
        let held: Vec<_> = frames.iter().filter_map(|f| f.held).collect();
        assert!((33..=37).contains(&held.len()), "{}", held.len());
        assert!(held.iter().all(|h| h.0 == 4));
    }

    #[test]
    fn the_thread_speaks_is_interrupted_and_outlives_a_slow_frame() {
        let bus = Channel::default();
        let volume = AtomicU32::new(1_f32.to_bits());
        let mut reader = Reader::default();
        let speaker = Speaker::new(3, "sari", false);
        let mut voice = Playback {
            engine: Engine::Formant,
            ..Default::default()
        };
        let mut e = entry("Selamat pagi, apa kabar?");
        assert!(voice.drive(&bus, 1, &mut e, &speaker, 34., 0.001));
        let wait = |ready: &dyn Fn() -> bool| {
            for _ in 0..2000 {
                if ready() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("the voice did not answer");
        };
        wait(&|| bus.pending.len() >= 12);
        // Nobody drives the voice for a while; the ear goes on.
        let mut heard = 0_f32;
        for _ in 0..60 {
            wait(&|| !bus.pending.is_empty());
            for _ in 0..BLOCK {
                heard = heard.max(reader.sample(&bus, &volume).abs());
            }
        }
        assert!(heard > 0.05);
        assert!(voice.drive(&bus, 1, &mut e, &speaker, 34., 0.6));
        assert!(e.shown > 3.);
        voice.stop(&bus);
        std::thread::sleep(Duration::from_millis(30));
        for _ in 0..4 * BLOCK {
            heard = reader.sample(&bus, &volume).abs();
        }
        assert!(heard < 1e-3);
    }
}
