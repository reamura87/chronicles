//! The voice of somebody who is stabbed.
//!
//! It is their own voice, the one they talk with. They cry out as the blade
//! goes in, some of them only through their teeth, and that is the only cry.
//! What they have to say comes when the first pain lets them, and then they
//! are silent. A line is made while there is still
//! time for it and then held back, so that the cry comes with the blow.
use super::voice::{Channel, Cry, Frame, Playback, Speaker};
use super::*;
use std::collections::VecDeque;

/// Something that will be heard.
struct Due {
    who: usize,
    entry: Entry,
    speaker: Speaker,
    cue: Cue,
    cry: Option<Cry>,
    own: u64,
    /// Seconds until then, or for as long as the blade is not in yet.
    wait: f32,
}

#[derive(Resource)]
pub(crate) struct Cries {
    voice: Playback,
    line: usize,
    due: VecDeque<Due>,
    /// The strike whose cry is ready, and how much of it has been seen.
    strike: Option<([usize; 2], f32)>,
    /// Who has been hit and may still have something to say.
    hurt: Option<Hurt>,
}

struct Hurt {
    who: usize,
    said: bool,
    age: f32,
}

impl Default for Cries {
    fn default() -> Self {
        Self {
            voice: Playback::chosen(),
            line: 0,
            due: VecDeque::new(),
            strike: None,
            hurt: None,
        }
    }
}

impl Cries {
    /// What the mouth of `i` does now, and the feeling behind it.
    pub(super) fn frame(&self, i: usize) -> Option<(Frame, Cue)> {
        let now = self.due.front().filter(|d| d.who == i && d.wait <= 0.)?;
        Some((self.voice.current()?, now.cue))
    }

    fn hush(&mut self, bus: Option<&Channel>) {
        self.due.clear();
        if let Some(bus) = bus {
            bus.hold(false);
            self.voice.stop(bus);
        }
    }

    fn put(&mut self, due: Due) {
        self.due.push_back(due);
    }

    /// Goes on with the first of them.
    fn goes(&mut self, bus: Option<&Channel>, dt: f32) {
        for d in &mut self.due {
            d.wait -= dt;
        }
        let Some(now) = self.due.front_mut() else {
            return;
        };
        let held = now.wait > 0.;
        self.voice.cry = now.cry.map(|c| (c, now.own));
        let heard = bus.is_some_and(|bus| {
            bus.hold(held);
            let (entry, speaker) = (&mut now.entry, &now.speaker);
            self.voice.drive(bus, self.line, entry, speaker, 30., dt)
        });
        if !heard && !held {
            now.entry.advance(20., dt);
        }
        if now.entry.done() && !held && self.voice.quiet() {
            self.due.pop_front();
            self.line += 1;
            if let Some(bus) = bus {
                self.voice.stop(bus);
            }
        }
    }
}

/// Whoever does not show pain.
const TOUGH: f32 = 0.62;

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    mut cries: ResMut<Cries>,
    blade: Res<blade::Blade>,
    mut duel: ResMut<duel::Duel>,
    folk: Res<folk::Folk>,
    voices: Res<Voices>,
    talk: Res<Talk>,
    editor: Option<Res<studio::Editor>>,
    session: Res<SimulationSession>,
    sound: Option<Res<soundscape::Sound>>,
    (time, real): (Res<Time>, Option<Res<Time<Real>>>),
) {
    let bus = sound.as_deref().map(soundscape::Sound::speech);
    let c = &mut *cries;
    if talk.session.is_some() || editor.is_some_and(|e| e.open) || session.0.is_paused() {
        // The voice belongs to somebody else now.
        if !c.due.is_empty() {
            c.hush(bus);
        }
        (c.strike, c.hurt) = (None, None);
        if !duel.lines.is_empty() {
            duel.lines.clear();
        }
        return;
    }
    // A voice does not slow down with the picture.
    let own = time.delta_secs();
    let dt = real.map_or(own, |r| r.delta_secs()).min(0.1);
    let tick = session.0.tick();
    let due = |who: usize, text: &str, cue: Cue, cry: Option<Cry>, wait: f32, key: u64| {
        let speaker = Tone::of(&folk, &voices, who)?.speaker;
        let mut entry = Entry::said(text.to_owned());
        (entry.npc, entry.shown) = (true, 0.);
        entry.marks.push((
            0,
            Mark {
                cue,
                strength: 1.,
                pause: 0.,
                voiced: false,
            },
        ));
        Some(Due {
            who,
            entry,
            speaker,
            cue,
            cry,
            own: speaker.seed ^ tick.rotate_left(20) ^ key,
            wait,
        })
    };
    let howl = |who, cry: Cry, wait, key| due(who, cry.words(), Cue::Pain, Some(cry), wait, key);
    let tough = |i: usize| {
        let person = folk.society.get(folk.mind(i));
        person.map_or(0.5, |p| p.stoic()) > TOUGH
    };

    // The cry is made while the knife is still on its way.
    match (blade.strike, c.strike) {
        (Some(s), was) => {
            let fresh = was.is_none_or(|(who, age)| who != s.who || s.age < age);
            let of = s.who[1];
            if fresh && !s.hit() {
                c.hush(bus);
                let kind = if tough(of) { Cry::Grunt } else { Cry::Scream };
                if let Some(d) = howl(of, kind, f32::INFINITY, 1) {
                    c.put(d);
                }
            }
            let before = was.filter(|_| !fresh).map_or(0., |w| w.1);
            if s.hit() && before < s.times.hit {
                let ready = bus.map_or(0., Channel::ready);
                info!(
                    "cries: {} cries out, {ready:.2} s of it ready",
                    roster::name(of)
                );
                for d in &mut c.due {
                    d.wait = d.wait.min(0.);
                }
                c.hurt = Some(Hurt {
                    who: of,
                    said: false,
                    age: 0.,
                });
            }
            c.strike = Some((s.who, s.age));
        }
        (None, Some(_)) => {
            c.strike = None;
            if c.due.iter().any(|d| d.wait > 100.) {
                // Something came between, and nobody was hurt.
                c.hush(bus);
            }
        }
        _ => {}
    }

    // What is shouted in a fight. There is one voice at a time, so a cry
    // that would come too late is not made at all.
    if !duel.lines.is_empty() {
        for l in std::mem::take(&mut duel.lines) {
            let cry = l.cry;
            let spoken = c.due.iter().any(|d| d.cry.is_none());
            let full = c.due.len() >= if cry == Some(Cry::War) { 1 } else { 2 };
            if cry.is_some() && full && !(spoken && cry == Some(Cry::Scream)) {
                continue;
            }
            if cry.is_some_and(|c| c != Cry::War) && c.due.iter().any(|d| d.cry == Some(Cry::War)) {
                // Pain comes before courage.
                c.hush(bus);
            }
            let key = 0x6475 ^ l.who as u64;
            if let Some(d) = due(l.who, &l.text, l.cue, cry, l.wait, key) {
                c.put(d);
            }
        }
    }

    if let Some(mut h) = c.hurt.take() {
        let i = h.who;
        h.age += dt;
        let alive = identity::alive(&session.0, &direct::actor(i));
        if !alive {
            // Whatever they still meant to say is not said.
            c.hush(bus);
        } else {
            if !h.said
                && h.age > 1.2
                && let Some((words, cue)) = blade.words(i)
            {
                h.said = true;
                info!("cries: {} says \"{words}\"", roster::name(i));
                if let Some(mut d) = due(i, words, cue, None, 2.4 - h.age, 2) {
                    // With a throat that is tight with pain.
                    d.entry.strain = 1.;
                    c.put(d);
                }
            }
            if h.age < 12. {
                c.hurt = Some(h);
            }
        }
    }
    c.goes(bus, dt);
}
