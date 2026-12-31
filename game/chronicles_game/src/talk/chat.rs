//! Residents who stop to talk with each other.
//!
//! Now and then one of them walks up to another, and the two talk: about the
//! weather and the work, about what worries them, and about what the player
//! said to one of them. The mind finds the words and decides how they are
//! taken (`chronicles_mind::dialogue::among`), with all that it does to both.
//! Here they get the time and the place for it.
//!
//! Each of the two is a listener like the one the player talks with, a
//! [`Session`]. So a face falls while the words are still being said, and
//! somebody laughs, weeps or is taken into the other one's arms, just as in
//! a talk with the player. The language model is not asked: it would take the
//! graphics card from the world, which goes on around them.
//!
//! Whoever stands by reads over their heads what they say (`look`), and hears
//! it if nobody else is speaking: there is one voice at a time in the world,
//! and this one is made with the least work, the fainter and duller the
//! farther off they are. Two who have something to say about somebody do not
//! say it while anybody is near enough to hear it.
//!
//! The player always comes first. Two who talk stop when the player speaks to
//! one of them, and nobody stops to talk in dangerous weather or at night.
//!
//! Nothing here enters a save: two who were talking go back to what they
//! were doing.
use super::style::unit;
use super::*;

/// Seconds of play before the first of them stop to talk.
const FIRST: f32 = 40.;
/// Seconds between one talk and the next.
const QUIET: f32 = 75.;
/// Seconds between looks for two who might talk.
const LOOK: f32 = 2.;
/// How often two who see each other stop, at each look.
const STOPS: f32 = 0.25;
/// Farthest, in metres, somebody walks over from.
const FAR: f32 = 60.;
/// Longest walk over, in seconds, before they let it be.
const WALK: f32 = 60.;
/// Metres at which the other one has seen them coming and waits.
const WAITS: f32 = 3.6;
/// Metres at which they have arrived.
const THERE: f32 = 2.0;
/// Metres within which somebody hears what they say.
const EARSHOT: f32 = 3.5;
/// Metres within which the player begins to hear a voice, and beyond which it
/// is lost again.
const HEARS: [f32; 2] = [12., 16.];
/// The share of a line after which it is clear what it is about.
const CLEAR: f32 = 0.72;
/// Seconds a line can still be read once it is said.
const READ: f32 = 2.2;

/// One on their way to another.
struct Coming {
    who: [usize; 2],
    /// How many things they have to talk about.
    matters: usize,
    walked: f32,
    target: GroundPoint,
}

enum Step {
    /// A breath before one of them goes on.
    Rests(f32),
    /// The one with this number says it, and the other one listens.
    Says(usize, among::Saying),
    /// The other one answers.
    Answers(usize, among::Saying),
    /// All is said.
    Ends(f32),
}

/// Two who have stopped to talk.
struct Two {
    who: [usize; 2],
    lines: among::Chat,
    sides: [Session; 2],
    step: Step,
    seed: u64,
    /// How many lines have been said.
    said: u64,
}

#[derive(Resource)]
pub(crate) struct Chats {
    coming: Option<Coming>,
    talk: Option<Two>,
    extra_coming: Vec<Coming>,
    extra_talks: Vec<Two>,
    /// Seconds since the last talk ended, and until the next look.
    calm: f32,
    look: f32,
    looks: u64,
}

impl Default for Chats {
    fn default() -> Self {
        Self {
            coming: None,
            talk: None,
            extra_coming: Vec::new(),
            extra_talks: Vec::new(),
            calm: QUIET - FIRST,
            look: LOOK,
            looks: 0,
        }
    }
}

/// A line over somebody's head.
pub(super) struct Caption<'a> {
    pub who: usize,
    pub entry: &'a Entry,
    /// How much of it still shows, `[0, 1]`.
    pub shows: f32,
}

impl Chats {
    /// Whether `i` stands with somebody and does not go about their day.
    pub fn holds(&self, i: usize) -> bool {
        self.talk.as_ref().is_some_and(|t| t.who.contains(&i))
            || self.coming.as_ref().is_some_and(|c| c.who.contains(&i))
            || self.extra_talks.iter().any(|t| t.who.contains(&i))
            || self.extra_coming.iter().any(|c| c.who.contains(&i))
    }

    /// What goes on in `i`, and whom they talk with.
    pub fn side(&self, i: usize) -> Option<(&Session, usize)> {
        self.talk
            .iter()
            .chain(self.extra_talks.iter())
            .find_map(|t| {
                let k = t.who.iter().position(|w| *w == i)?;
                Some((&t.sides[k], t.who[1 - k]))
            })
    }

    /// Whom `i` is about to talk with.
    pub fn meets(&self, i: usize) -> Option<usize> {
        self.coming
            .iter()
            .chain(self.extra_coming.iter())
            .find_map(|c| {
                let k = c.who.iter().position(|w| *w == i)?;
                Some(c.who[1 - k])
            })
    }

    fn active_count(&self) -> usize {
        usize::from(self.talk.is_some())
            + usize::from(self.coming.is_some())
            + self.extra_talks.len()
            + self.extra_coming.len()
    }

    /// The first of the two goes over to the other.
    pub(super) fn send(
        &mut self,
        folk: &mut folk::Folk,
        engine: &mut SimulationEngine,
        area: &chronicles_core::WalkArea,
        who: [usize; 2],
        matters: usize,
    ) {
        let [Some(from), Some(to)] = who.map(|i| place(engine, i)) else {
            return;
        };
        let target = hail::beside(area, to, from);
        if folk.seek(engine, area, who[0], target) {
            let [a, b] = who.map(roster::name);
            info!("talk: {a} goes over to {b}");
            let coming = Coming {
                who,
                matters,
                walked: 0.,
                target,
            };
            if self.coming.is_none() && self.talk.is_none() {
                self.coming = Some(coming);
            } else {
                self.extra_coming.push(coming);
            }
        }
    }

    /// Immediately begin an in-place conversation between two NPCs standing near
    /// each other (used by `--debug-002` and multi-party tests).
    pub(super) fn start_now(
        &mut self,
        folk: &mut folk::Folk,
        engine: &mut SimulationEngine,
        who: [usize; 2],
        matters: usize,
        seed: u64,
    ) -> bool {
        let Some(two) = Two::new(folk, who, matters, 0.25, seed) else {
            return false;
        };
        for &i in &who {
            // Hold both speakers in Errand::Along so needs::plan and folk.steer
            // keep them standing still while talking (and clear any route/visit).
            folk.take(engine, i);
        }
        if self.talk.is_none() {
            self.talk = Some(two);
        } else {
            self.extra_talks.push(two);
        }
        true
    }

    /// Take over an ongoing 2-NPC chat containing `partner` without sending
    /// either resident away, returning `(other_participant, recent_lines)` so
    /// the player can join as a 3-person group conversation with banter memory.
    pub(super) fn join(
        &mut self,
        partner: usize,
        engine: &SimulationEngine,
        bus: Option<&voice::Channel>,
    ) -> Option<(usize, Vec<(String, String)>)> {
        let extract = |two: &Two| -> Vec<(String, String)> {
            let mut lines = Vec::new();
            for s in &two.sides {
                for e in s
                    .log
                    .iter()
                    .rev()
                    .filter(|e| e.npc && !e.text.trim().is_empty())
                    .take(2)
                {
                    lines.push((s.name.clone(), e.text.trim().to_owned()));
                }
            }
            if lines.len() > 4 {
                lines.drain(0..(lines.len() - 4));
            }
            lines
        };
        if let Some(t) = self.talk.as_ref()
            && let Some(k) = t.who.iter().position(|&w| w == partner)
        {
            let other = t.who[1 - k];
            let mut recent = Vec::new();
            if let Some(mut removed) = self.talk.take() {
                recent = extract(&removed);
                removed.hush(bus);
            }
            self.calm = 0.;
            return Some((other, recent));
        }
        if let Some(idx) = self.extra_talks.iter().position(|t| t.who.contains(&partner)) {
            let mut removed = self.extra_talks.remove(idx);
            let k = removed.who.iter().position(|&w| w == partner)?;
            let other = removed.who[1 - k];
            let recent = extract(&removed);
            removed.hush(bus);
            self.calm = 0.;
            return Some((other, recent));
        }
        let near_pair = |who: [usize; 2]| {
            let (Some(a), Some(b)) = (place(engine, who[0]), place(engine, who[1])) else {
                return false;
            };
            hail::metres(a, b) <= REACH * 1.6
        };
        if let Some(c) = self.coming.as_ref()
            && let Some(k) = c.who.iter().position(|&w| w == partner)
            && near_pair(c.who)
        {
            let other = c.who[1 - k];
            self.coming = None;
            self.calm = 0.;
            return Some((other, Vec::new()));
        }
        if let Some(idx) = self
            .extra_coming
            .iter()
            .position(|c| c.who.contains(&partner) && near_pair(c.who))
        {
            let removed = self.extra_coming.remove(idx);
            let k = removed.who.iter().position(|&w| w == partner)?;
            self.calm = 0.;
            return Some((removed.who[1 - k], Vec::new()));
        }
        None
    }

    /// What they say, the newest line first.
    pub(super) fn captions(&self) -> Vec<Caption<'_>> {
        let mut out: Vec<(f32, Caption)> = Vec::new();
        for t in self.talk.iter().chain(self.extra_talks.iter()) {
            for (who, s) in t.who.into_iter().zip(&t.sides) {
                let Some(entry) = s.log.iter().rfind(|e| e.npc) else {
                    continue;
                };
                let past = if entry.done() { s.quiet } else { 0. };
                let shows = ((READ + 0.5 - past) / 0.5).clamp(0., 1.);
                if shows > 0. {
                    out.push((past, Caption { who, entry, shows }));
                }
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, c)| c).collect()
    }

    /// Lets the next look come at once, as if the quiet minutes had passed.
    #[cfg(test)]
    pub fn hurry(&mut self) {
        (self.calm, self.look) = (QUIET, 0.);
    }

    /// For the debug panel.
    pub fn describe(&self) -> Option<String> {
        let names = |who: [usize; 2]| who.map(roster::name).join(" + ");
        if let Some(t) = &self.talk {
            let step = match &t.step {
                Step::Rests(_) => "rest".to_owned(),
                Step::Says(k, s) => format!("{}: {:?}", roster::name(t.who[*k]), s.stance),
                Step::Answers(k, _) => format!("{} answers", roster::name(t.who[1 - *k])),
                Step::Ends(_) => "end".to_owned(),
            };
            return Some(format!("chat: {}  {step}", names(t.who)));
        }
        self.coming
            .as_ref()
            .map(|c| format!("chat: {}  on the way {:.0} s", names(c.who), c.walked))
    }
}

/// The way to the player's ears, if there is one, and how many metres it is.
type Ears<'a> = Option<(&'a voice::Channel, f32)>;

/// Goes on with a line, aloud if the player is near enough.
fn talks(s: &mut Session, ears: Ears, busy: bool, dt: f32) {
    let speaks = s.narration.current().is_some();
    let sounds = ears.filter(|(bus, far)| {
        if speaks {
            *far < HEARS[1]
        } else {
            *far < HEARS[0] && bus.free()
        }
    });
    match (sounds, ears) {
        (Some((_, far)), _) => s.narration.aside = Some(far),
        (None, Some((bus, _))) if speaks => s.narration.stop(bus),
        _ => {}
    }
    s.goes(sounds.map(|(bus, _)| bus), busy, dt);
}

impl Two {
    /// Whatever is being said breaks off.
    fn hush(&mut self, bus: Option<&voice::Channel>) {
        if let Some(bus) = bus {
            for s in &mut self.sides {
                s.narration.stop(bus);
            }
        }
    }

    fn new(
        folk: &mut folk::Folk,
        who: [usize; 2],
        matters: usize,
        audience: f32,
        seed: u64,
    ) -> Option<Self> {
        let minds = who.map(|i| folk.mind(i).clone());
        let mut side = |k: usize| {
            let (own, other) = (&minds[k], &minds[1 - k]);
            let c = Conversation::between(&mut folk.society, own, other, audience).ok()?;
            Session::new(&folk.society, who[k], c).ok()
        };
        let sides = [side(0)?, side(1)?];
        Some(Self {
            who,
            lines: among::Chat::new(&minds[0], &minds[1], matters, seed),
            sides,
            step: Step::Rests(0.35),
            seed,
            said: 0,
        })
    }

    fn draw(&self, part: u64) -> f32 {
        unit(self.seed, self.said, part)
    }

    /// Goes on by `dt` seconds. Whether they still have something to say.
    fn goes(
        &mut self,
        folk: &mut folk::Folk,
        together: &mut Together,
        alone: bool,
        ears: Ears,
        dt: f32,
    ) -> bool {
        for s in &mut self.sides {
            s.age += dt;
        }
        let busy = self.who.iter().any(|&i| together.busy(i));
        let step = std::mem::replace(&mut self.step, Step::Ends(0.));
        let over = matches!(step, Step::Ends(t) if t <= 0. && !busy);
        self.step = match step {
            Step::Rests(t) if t > 0. || busy => Step::Rests(t - dt),
            Step::Rests(_) => match self.lines.goes_on(&folk.society, alone) {
                Some((k, saying)) => {
                    info!("talk: {} says {}", self.sides[k].name, plain(saying.text()));
                    self.said += 1;
                    self.sides[k].says(&folk.society, &saying);
                    Step::Says(k, saying)
                }
                None => Step::Ends(0.9),
            },
            Step::Says(k, saying) => self.tells(k, saying, folk, together, ears, dt),
            Step::Answers(k, saying) => {
                let rest = 0.25 + 0.6 * self.draw(1);
                let teller = self.who[k];
                let [a, b] = self.sides.each_mut();
                let (a, b) = if k == 0 { (a, b) } else { (b, a) };
                talks(a, ears, false, dt);
                talks(b, ears, busy, dt);
                reach(b, teller, false, together, dt);
                if b.leaving {
                    // Two who go somewhere together do not stand and talk.
                    Step::Ends(0.2)
                } else if b.quiet > 0. && b.touch.is_none() && !busy {
                    Step::Rests(rest)
                } else {
                    Step::Answers(k, saying)
                }
            }
            Step::Ends(t) => {
                for s in &mut self.sides {
                    talks(s, ears, false, dt);
                }
                Step::Ends(t - dt)
            }
        };
        for s in &mut self.sides {
            s.direct(dt);
        }
        !over
    }

    /// One of them speaks and the other one hears it. What it is about is
    /// clear before the last word, and shows in the face from then on.
    fn tells(
        &mut self,
        k: usize,
        saying: among::Saying,
        folk: &mut folk::Folk,
        together: &mut Together,
        ears: Ears,
        dt: f32,
    ) -> Step {
        let nods = self.draw(2);
        let key = u64::MAX - self.said;
        let [a, b] = self.sides.each_mut();
        let (a, b) = if k == 0 { (a, b) } else { (b, a) };
        let told = |a: &Session| {
            a.log.last().map_or((1., 0.), |e| {
                let all = e.letters().max(1.);
                (e.shown / all, (all - e.shown) / a.pace.max(1.))
            })
        };
        let (before, _) = told(a);
        talks(a, ears, false, dt);
        b.quiet += dt;
        let (now, rest) = told(a);
        // Whoever listens shows it now and then.
        let long = a.log.last().is_some_and(|e| e.letters() > 40.);
        if long && before < 0.42 && now >= 0.42 && nods < 0.55 && !b.act.cue.gesture() {
            b.nod = Some((Cue::Nod, 0.3 + 0.4 * nods, 0., key));
        }
        let Some(mut waiting) = b.waiting.take() else {
            if now > CLEAR {
                let society = &folk.society;
                b.wear();
                let prepared = b.conversation.hear(society, &saying);
                let spoken = b.conversation.answers(society, &saying, &prepared);
                put(
                    b,
                    society,
                    None,
                    prepared,
                    Entry::said(plain(saying.text())),
                    0.,
                );
                b.pause = (0.55 * b.pause)
                    .max(rest + 0.2)
                    .max(if b.passage.is_empty() {
                        0.
                    } else {
                        b.hear + b.passage.silence()
                    });
                if let Some(w) = &mut b.waiting {
                    w.answer = Some(spoken);
                }
            }
            return Step::Says(k, saying);
        };
        waiting.since += dt;
        // A touch may come before the words.
        reach(b, a.partner, false, together, dt);
        if a.quiet <= 0. || waiting.since < b.pause || together.hush(b.partner) {
            b.waiting = Some(waiting);
            return Step::Says(k, saying);
        }
        let spoken = waiting.answer.take().flatten();
        commit(folk, b, waiting, spoken, &mut Vec::new(), together);
        let (teller, listener) = (&a.conversation.npc, &b.conversation.npc);
        among::settles(&mut folk.society, teller, listener, &saying.matter);
        let stance = b.stance.unwrap_or(Stance::Engaged);
        self.lines.answered(&saying.matter, stance, b.ended);
        // The one who said it takes in how it was taken.
        if let Some(p) = folk.society.get(teller) {
            a.rest = among::takes(p, stance, &saying.matter);
        }
        if let Some(answer) = b.log.last() {
            a.log.push(Entry::said(answer.text.clone()));
        }
        Step::Answers(k, saying)
    }
}

fn place(engine: &SimulationEngine, i: usize) -> Option<GroundPoint> {
    let state = engine.world().spatial_state(&direct::actor(i))?;
    Some(state.position())
}

/// Brings two residents together now and then, and sees them through what
/// they have to say to each other.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn tend(
    mut chats: ResMut<Chats>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    mut together: ResMut<Together>,
    talk: Res<Talk>,
    control: Res<direct::Control>,
    (player, editor, ailing, alarm, blade): (
        Res<market::Player>,
        Res<studio::Editor>,
        Res<ailing::Ailing>,
        Res<alarm::Alarm>,
        Option<Res<blade::Blade>>,
    ),
    (day, speed): (Option<Res<daylight::Day>>, Option<Res<SimulationSpeed>>),
    (sound, voices, settings): (
        Option<Res<soundscape::Sound>>,
        Res<Voices>,
        Option<Res<settings::Settings>>,
    ),
    time: Res<Time>,
) {
    let engine = &mut session.0;
    let bus = sound.as_deref().map(soundscape::Sound::speech);
    let (chats, folk) = (&mut *chats, &mut *folk);
    let me = player.index;
    let area = &control.area;
    let procedural = roster::is_procedural();
    let chat_disabled = procedural && settings.as_deref().is_some_and(|s| !s.npc_chat_active);
    let partner = talk.session.as_ref().map(|s| s.partner);
    // Whoever is with somebody goes back to their own day.
    let leave = |folk: &mut folk::Folk,
                 engine: &mut SimulationEngine,
                 together: &Together,
                 who: [usize; 2]| {
        for i in who {
            if !together.busy(i) && !ailing.busy(i) && partner != Some(i) {
                folk.release(engine, area, i);
            }
        }
    };
    let limit = roster::len().min(folk.minds_slice().len());
    let flees = |i: usize| blade.as_deref().is_some_and(|b| b.flees(i).is_some());
    let gone = |engine: &SimulationEngine, i: usize| {
        i >= limit
            || i == me
            || partner == Some(i)
            || ailing.busy(i)
            || flees(i)
            || !identity::alive(engine, &direct::actor(i))
    };
    let stop_all_invalid = chat_disabled || folk.danger() || folk.alert;
    let who = chats.talk.as_ref().map(|t| t.who);
    if let Some(who) = who.or(chats.coming.as_ref().map(|c| c.who))
        && (who.iter().any(|&i| gone(engine, i)) || stop_all_invalid)
    {
        info!(
            "talk: {} part",
            who.map(roster::name).join(" and ")
        );
        if let Some(t) = &mut chats.talk {
            t.hush(bus);
        }
        (chats.talk, chats.coming, chats.calm) = (None, None, 0.);
        leave(folk, engine, &together, who);
    }
    chats.extra_talks.retain_mut(|t| {
        if t.who.iter().any(|&i| gone(engine, i)) || stop_all_invalid {
            t.hush(bus);
            leave(folk, engine, &together, t.who);
            false
        } else {
            true
        }
    });
    chats.extra_coming.retain(|c| {
        if c.who.iter().any(|&i| gone(engine, i)) || stop_all_invalid {
            leave(folk, engine, &together, c.who);
            false
        } else {
            true
        }
    });
    // The world stands still for the player's own talk, and so do they.
    if talk.session.is_some() || editor.open || engine.is_paused() {
        if let Some(t) = &mut chats.talk {
            t.hush(bus);
        }
        for t in &mut chats.extra_talks {
            t.hush(bus);
        }
        return;
    }
    let hurry = speed.map_or(1., |s| f32::from(s.0.max(1)));
    let dt = time.delta_secs().min(0.1) * hurry;
    if dt <= 0. {
        return;
    }
    // Somebody who was saved on their way to another one has forgotten why.
    let count = roster::len().min(folk.minds_slice().len());
    for i in 0..count {
        let ours = chats.holds(i) || ailing.helps(i) || alarm.runs(i) || together.leads(i) || flees(i);
        // Bandits go after somebody on their own account.
        if folk.seeking(i) && talk.caller != Some(i) && !ours && !folk.bound(i) {
            folk.release(engine, area, i);
        }
    }

    // In procedural mode, route voice audio only to the single active talk closest to player.
    let closest_talk = if hurry == 1. {
        let me_pos = place(engine, me);
        chats
            .talk
            .iter()
            .chain(chats.extra_talks.iter())
            .filter_map(|t| {
                let d = hail::metres(me_pos?, place(engine, t.who[0])?);
                Some((d, t.who))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(d, who)| (who, d))
    } else {
        None
    };

    if let Some(t) = &mut chats.talk {
        let near = |i: usize| {
            let (a, b) = (place(engine, i), place(engine, t.who[0]));
            a.zip(b).is_some_and(|(a, b)| hail::metres(a, b) < EARSHOT)
        };
        let alone = !(0..count).any(|i| !t.who.contains(&i) && near(i));
        let ears = closest_talk
            .filter(|(w, _)| *w == t.who)
            .and_then(|(_, d)| bus.map(|b| (b, d)));
        if !t.goes(folk, &mut together, alone, ears, dt) {
            t.hush(bus);
            let (who, seed) = (t.who, t.seed);
            let warm = t
                .sides
                .iter()
                .all(|s| !s.ended && s.stance.is_none_or(|x| !x.is_hostile()));
            chats.talk = None;
            chats.calm = 0.;
            let minds = who.map(|i| folk.mind(i).clone());
            if warm
                && !crate::terrain::is_debug_002()
                && !who.iter().any(|&i| together.busy(i))
                && let Some((warmth, seconds)) =
                    among::strolls(&mut folk.society, &minds[0], &minds[1], seed)
            {
                together.stroll(who, warmth, seconds);
            }
            leave(folk, engine, &together, who);
        }
        if !procedural {
            return;
        }
    }

    // Tick any concurrent procedural conversations.
    let mut extras = std::mem::take(&mut chats.extra_talks);
    extras.retain_mut(|t| {
        let near = |i: usize| {
            let (a, b) = (place(engine, i), place(engine, t.who[0]));
            a.zip(b).is_some_and(|(a, b)| hail::metres(a, b) < EARSHOT)
        };
        let alone = !(0..count).any(|i| !t.who.contains(&i) && near(i));
        let ears = closest_talk
            .filter(|(w, _)| *w == t.who)
            .and_then(|(_, d)| bus.map(|b| (b, d)));
        if !t.goes(folk, &mut together, alone, ears, dt) {
            t.hush(bus);
            let (who, seed) = (t.who, t.seed);
            let warm = t
                .sides
                .iter()
                .all(|s| !s.ended && s.stance.is_none_or(|x| !x.is_hostile()));
            let minds = who.map(|i| folk.mind(i).clone());
            if warm
                && !crate::terrain::is_debug_002()
                && !who.iter().any(|&i| together.busy(i))
                && let Some((warmth, seconds)) =
                    among::strolls(&mut folk.society, &minds[0], &minds[1], seed)
            {
                together.stroll(who, warmth, seconds);
            }
            leave(folk, engine, &together, who);
            false
        } else {
            true
        }
    });
    chats.extra_talks = extras;

    if let Some(mut c) = chats.coming.take() {
        let [a, b] = c.who;
        let (Some(from), Some(to)) = (place(engine, a), place(engine, b)) else {
            leave(folk, engine, &together, c.who);
            if !procedural {
                return;
            }
            return;
        };
        c.walked += dt;
        let far = hail::metres(from, to);
        if far < WAITS && !folk.along(b) {
            folk.take(engine, b);
        }
        if far < THERE && (from == c.target || c.walked > 0.7 * WALK || far < 1.5) {
            folk.take(engine, a);
            let seed = hash_str(&format!("{} {} {}", folk.society.day, chats.looks, a));
            chats.talk = Two::new(folk, c.who, c.matters, 0.1, seed);
            for (s, &i) in chats
                .talk
                .iter_mut()
                .flat_map(|t| t.sides.iter_mut().zip(&t.who))
            {
                if let Some(tone) = Tone::of(folk, &voices, i) {
                    s.speaker = tone.speaker;
                }
            }
            match &chats.talk {
                Some(_) => info!(
                    "talk: {} stops to talk with {}",
                    roster::name(a), roster::name(b)
                ),
                None => leave(folk, engine, &together, c.who),
            }
            if !procedural {
                return;
            }
        } else if c.walked > WALK {
            chats.calm = if procedural { 0.5 * 10. } else { 0.5 * QUIET };
            leave(folk, engine, &together, c.who);
            if !procedural {
                return;
            }
        } else {
            if hail::metres(c.target, to) > 1.8 {
                c.target = hail::beside(area, to, from);
                folk.seek(engine, area, a, c.target);
            }
            chats.coming = Some(c);
            if !procedural {
                return;
            }
        }
    }

    // Advance concurrent procedural approaches.
    let mut extra_coming = std::mem::take(&mut chats.extra_coming);
    let mut started = Vec::new();
    extra_coming.retain_mut(|c| {
        let [a, b] = c.who;
        let (Some(from), Some(to)) = (place(engine, a), place(engine, b)) else {
            leave(folk, engine, &together, c.who);
            return false;
        };
        c.walked += dt;
        let far = hail::metres(from, to);
        if far < WAITS && !folk.along(b) {
            folk.take(engine, b);
        }
        if far < THERE && (from == c.target || c.walked > 0.7 * WALK || far < 1.5) {
            folk.take(engine, a);
            let seed = hash_str(&format!("{} {} {}", folk.society.day, chats.looks, a));
            if let Some(mut two) = Two::new(folk, c.who, c.matters, 0.1, seed) {
                for (s, &i) in two.sides.iter_mut().zip(&two.who) {
                    if let Some(tone) = Tone::of(folk, &voices, i) {
                        s.speaker = tone.speaker;
                    }
                }
                info!(
                    "talk: {} stops to talk with {}",
                    roster::name(a), roster::name(b)
                );
                started.push(two);
            } else {
                leave(folk, engine, &together, c.who);
            }
            return false;
        }
        if c.walked > WALK {
            leave(folk, engine, &together, c.who);
            return false;
        }
        if hail::metres(c.target, to) > 1.8 {
            c.target = hail::beside(area, to, from);
            folk.seek(engine, area, a, c.target);
        }
        true
    });
    chats.extra_coming = extra_coming;
    chats.extra_talks.extend(started);

    if chat_disabled || (procedural && talk.near.is_some()) {
        return;
    }

    let (quiet_gap, stops_prob, far_limit, max_active) = if procedural {
        (7.0_f32, 0.78_f32, 38.0_f32, 4_usize)
    } else {
        (QUIET, STOPS, FAR, 1_usize)
    };
    if procedural && chats.calm < 0.0 && chats.active_count() == 0 {
        // Trigger first lively procedural interaction within ~6 seconds instead of 40 s.
        chats.calm = quiet_gap - 6.0;
    }
    chats.calm += dt;
    chats.look -= dt;
    if chats.active_count() >= max_active || chats.look > 0. || chats.calm < quiet_gap {
        return;
    }
    chats.look = LOOK;
    chats.looks += 1;
    // The world's own clock counts, also while the sun is held in place.
    if day.is_some_and(|d| d.light < 0.15) || folk.danger() || folk.alert {
        return;
    }
    let well = |i: usize| identity::alive(engine, &direct::actor(i)) && !ailing.busy(i);
    let laden = |i: usize| folk.works(i) == folk::Works::Laden;
    let free = |i: usize| i != me && !laden(i) && folk.free(i) && !chats.holds(i) && !together.busy(i) && well(i);
    let draw = |part: u64| {
        unit(
            folk.society.seed ^ chats.looks,
            folk.society.day as u64,
            part,
        )
    };
    // Fast spatial pre-filter keeps NPC-to-NPC pairing lean for large crowds.
    let positions: Vec<Option<GroundPoint>> = (0..count).map(|i| place(engine, i)).collect();
    let free_flags: Vec<bool> = (0..count).map(free).collect();
    let me_pos = positions.get(me).copied().flatten();
    let mut candidates: Vec<(f32, [usize; 2], usize)> = Vec::new();
    for a in 0..count {
        if !free_flags[a] {
            continue;
        }
        let Some(pa) = positions[a] else { continue };
        for b in (a + 1)..count {
            if !free_flags[b] {
                continue;
            }
            let Some(pb) = positions[b] else { continue };
            if hail::metres(pa, pb) > far_limit {
                continue;
            }
            let Some((chance, matters)) = among::inclined(&folk.society, folk.mind(a), folk.mind(b)) else {
                continue;
            };
            let part = (a * count + b) as u64;
            if draw(part * 2 + 1) >= stops_prob * chance {
                continue;
            }
            let outgoing = |i: usize| {
                folk.society
                    .get(folk.mind(i))
                    .map_or(0.5, |p| p.traits.extraversion)
            };
            let first = 0.5 + 0.8 * (outgoing(a) - outgoing(b));
            let pair = if draw(part * 2) < first {
                [a, b]
            } else {
                [b, a]
            };
            let mid_dist = me_pos.map_or(0.0, |mp| {
                let mid = GroundPoint {
                    x: (pa.x + pb.x) / 2,
                    z: (pa.z + pb.z) / 2,
                };
                hail::metres(mp, mid)
            });
            candidates.push((mid_dist, pair, matters));
            if !procedural {
                break;
            }
        }
        if !procedural && !candidates.is_empty() {
            break;
        }
    }
    if procedural {
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let Some((_, who, matters)) = candidates.into_iter().next() else {
        return;
    };
    chats.calm = 0.;
    chats.send(folk, engine, area, who, matters);
}

#[cfg(test)]
mod tests;
