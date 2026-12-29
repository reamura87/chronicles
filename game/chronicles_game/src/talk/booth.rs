//! The voice every resident speaks with, and a booth to try it in.
//!
//! Like an expression, a voice has a seed of up to six digits. Everyone is
//! born with one. The character studio can give them another, which they then
//! speak with in conversations and keep in the save.
use super::voice::{Channel, Engine, Frame, Playback, Speaker};
use super::*;
use chronicles_ids::CharacterId;
use std::collections::BTreeMap;

/// The voices given in the studio in place of those people were born with.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Voices(BTreeMap<CharacterId, u32>);

impl<'de> serde::Deserialize<'de> for Voices {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let given = BTreeMap::<CharacterId, u32>::deserialize(d)?;
        if given.values().any(|n| *n >= SEEDS) {
            return Err(serde::de::Error::custom("invalid voice seed"));
        }
        Ok(Self(given))
    }
}

impl Voices {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn who(&self) -> impl Iterator<Item = &CharacterId> {
        self.0.keys()
    }

    pub fn given(&self, id: &CharacterId) -> Option<u32> {
        self.0.get(id).copied()
    }

    pub fn put(&mut self, id: &CharacterId, seed: Option<u32>) {
        match seed {
            Some(n) => self.0.insert(id.clone(), n % SEEDS),
            None => self.0.remove(id),
        };
    }
}

/// Somebody's voice, as the studio shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tone {
    pub(super) speaker: Speaker,
    pub seed: u32,
    /// The seed they were born with.
    pub born: u32,
}

impl Tone {
    pub fn of(folk: &folk::Folk, voices: &Voices, index: usize) -> Option<Self> {
        let mind = folk.mind(index);
        let p = folk.society.get(mind)?;
        let low = p.sex == chronicles_mind::soul::Sex::Male;
        let years = p.age(folk.society.date) as f32;
        let own = Speaker::new(folk.society.seed, &mind.0, low);
        let born = own.number();
        // The number they were born with stands for that very voice.
        let given = voices.given(&direct::actor(index)).filter(|n| *n != born);
        Some(Self {
            speaker: given.map_or(own, |n| Speaker::numbered(n, low)).aged(years),
            seed: given.unwrap_or(born),
            born,
        })
    }

    pub fn hertz(&self, engine: Engine) -> f32 {
        self.speaker.hertz(engine)
    }

    #[cfg(test)]
    pub(crate) fn is_low(&self) -> bool {
        (self.speaker.seed >> 63) != 0
    }

    /// What tells this voice from others, each from 0 to 1.
    pub fn traits(&self, engine: Engine) -> [(&'static str, f32); 5] {
        self.speaker.traits(engine)
    }
}

/// Somebody who says what is typed in the studio.
#[derive(Resource)]
pub(crate) struct Booth {
    pub engine: Engine,
    voice: Playback,
    line: usize,
    now: Option<(Entry, Speaker, Cue)>,
    mouth: Frame,
}

impl Default for Booth {
    fn default() -> Self {
        Self {
            engine: Engine::chosen(),
            voice: Playback::default(),
            line: 0,
            now: None,
            mouth: Frame::default(),
        }
    }
}

impl Booth {
    /// Says it at once, in place of whatever is being said.
    pub fn say(&mut self, text: &str, cue: Option<Cue>, tone: &Tone) {
        let mut entry = Entry::said(text.trim().to_owned());
        (entry.npc, entry.shown) = (true, 0.);
        let cue = cue.unwrap_or(Cue::Calm);
        if cue != Cue::Calm {
            entry.marks.push((
                0,
                Mark {
                    cue,
                    strength: 1.,
                    pause: 0.,
                    voiced: false,
                },
            ));
        }
        self.line += 1;
        self.mouth = Frame::default();
        self.now = (!entry.text.is_empty()).then_some((entry, tone.speaker, cue));
    }

    pub fn hush(&mut self, bus: Option<&Channel>) {
        self.now = None;
        if let Some(bus) = bus {
            self.voice.stop(bus);
        }
    }

    pub fn goes(&mut self, bus: Option<&Channel>, dt: f32) {
        let Some((entry, speaker, _)) = &mut self.now else {
            return;
        };
        if entry.done() {
            return self.hush(bus);
        }
        self.voice.engine = self.engine;
        let heard =
            bus.is_some_and(|bus| self.voice.drive(bus, self.line, entry, speaker, 34., dt));
        if heard {
            self.mouth = self.voice.current().unwrap_or_default();
        } else {
            // A missing device or stalled worker leaves the text clock
            // running. Use the same consonant contacts as in conversation.
            entry.advance(34., dt);
            self.mouth = Frame::default();
            if entry.holding().is_none() {
                (self.mouth.open, self.mouth.round) = entry.articulation(entry.shown);
            }
        }
    }

    pub fn speaking(&self) -> bool {
        self.now.is_some()
    }

    /// No device plays what is said.
    pub fn mute(&self) -> bool {
        self.now.is_some() && self.voice.fallback()
    }

    /// What the mouth does now, and the feeling it is said with.
    pub(super) fn frame(&self) -> Option<(Frame, Cue)> {
        self.now.as_ref().map(|(_, _, cue)| (self.mouth, *cue))
    }
}

#[cfg(test)]
mod tests {
    use super::super::voice::Reader;
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn a_silent_studio_preview_still_articulates_and_releases_the_jaw() {
        let mut booth = Booth::default();
        let tone = Tone {
            speaker: Speaker::numbered(72, false),
            seed: 72,
            born: 72,
        };
        booth.say("Mama", Some(Cue::Smile), &tone);
        let mut jaw = [0.; 4];
        for (i, aperture) in jaw.iter_mut().enumerate() {
            booth.goes(None, if i == 0 { 0.5 / 34. } else { 1. / 34. });
            let (frame, cue) = booth.frame().unwrap();
            assert_eq!(cue, Cue::Smile);
            *aperture = frame.open;
        }
        assert_eq!([jaw[0], jaw[2]], [0., 0.]);
        assert!(jaw[1] > 0.3 && jaw[3] > 0.3);
        booth.hush(None);
        assert!(booth.frame().is_none());
    }

    #[test]
    fn every_engine_says_what_is_typed_and_moves_the_mouth_with_it() {
        let speaker = Speaker::numbered(482_913, false);
        let (seed, born) = (482_913, 1);
        let tone = Tone {
            speaker,
            seed,
            born,
        };
        // Loading the model takes longer than this test would wait.
        super::super::voice::prepare();
        for engine in Engine::ALL {
            let (bus, mut reader) = (Channel::default(), Reader::default());
            let volume = AtomicU32::new(1_f32.to_bits());
            let mut booth = Booth {
                engine,
                ..default()
            };
            booth.say("Halo, apa kabar?", Some(Cue::Smile), &tone);
            let (mut loud, mut wide, mut heard) = (0_f32, 0_f32, 0);
            for _ in 0..1500 {
                booth.goes(Some(&bus), 0.01);
                if !booth.speaking() {
                    break;
                }
                let (frame, cue) = booth.frame().expect("a mouth to show");
                assert_eq!(cue, Cue::Smile);
                wide = wide.max(frame.open);
                // The device waits for the thread that speaks.
                let wait = if engine == Engine::Human { 8 } else { 1 };
                std::thread::sleep(std::time::Duration::from_millis(wait));
                for _ in 0..240 {
                    loud = loud.max(reader.sample(&bus, &volume).abs());
                }
                heard += 1;
            }
            assert!(!booth.speaking() && !booth.mute(), "{}", engine.name());
            assert!((80..500).contains(&heard), "{} {heard}", engine.name());
            assert!(loud > 0.1 && wide > 0.3, "{} {loud} {wide}", engine.name());
            // Something else is said at once in its place, and can be hushed.
            booth.say("Selamat malam semuanya.", None, &tone);
            booth.goes(Some(&bus), 0.01);
            assert!(booth.speaking());
            booth.hush(Some(&bus));
            assert!(!booth.speaking() && booth.frame().is_none());
        }
    }

    #[test]
    fn a_number_is_one_voice_and_keeps_to_their_sex() {
        for n in [0, 7, 482_913, SEEDS - 1] {
            let (woman, man) = (Speaker::numbered(n, false), Speaker::numbered(n, true));
            assert_eq!(woman, Speaker::numbered(n, false));
            assert!(woman.base > man.base, "{n}");
            assert_ne!(woman, Speaker::numbered((n + 1) % SEEDS, false));
            for (name, share) in Engine::ALL
                .into_iter()
                .flat_map(|e| woman.traits(e).into_iter().chain(man.traits(e)))
            {
                assert!((0.0..=1.).contains(&share), "{name} {share}");
            }
        }
        let mut voices = Voices::default();
        let id = direct::actor(0);
        voices.put(&id, Some(12));
        let text = serde_json::to_string(&voices).unwrap();
        assert_eq!(serde_json::from_str::<Voices>(&text).unwrap(), voices);
        voices.put(&id, None);
        assert!(voices.is_empty());
    }
}
