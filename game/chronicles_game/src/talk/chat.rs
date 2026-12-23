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
//! Whoever stands by reads over their heads what they say (`look`). Two who
//! have something to say about somebody do not say it while anybody is near
//! enough to hear it.
//!
//! The player always comes first. Two who talk stop when the player speaks to
//! one of them, and nobody stops to talk in dangerous weather or at night.
//!
//! Nothing here enters a save: two who were talking go back to what they
//! were doing.
use super::style::unit;
use super::*;

const COUNT: usize = RESIDENTS.len();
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
    }

    /// What goes on in `i`, and whom they talk with.
    pub fn side(&self, i: usize) -> Option<(&Session, usize)> {
        let t = self.talk.as_ref()?;
        let k = t.who.iter().position(|w| *w == i)?;
        Some((&t.sides[k], t.who[1 - k]))
    }

    /// Whom `i` is about to talk with.
    pub fn meets(&self, i: usize) -> Option<usize> {
        let c = self.coming.as_ref()?;
        let k = c.who.iter().position(|w| *w == i)?;
        Some(c.who[1 - k])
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
            let [a, b] = who.map(|i| RESIDENTS[i].name);
            info!("talk: {a} goes over to {b}");
            self.coming = Some(Coming {
                who,
                matters,
                walked: 0.,
                target,
            });
        }
    }

    /// What they say, the newest line first.
    pub(super) fn captions(&self) -> Vec<Caption<'_>> {
        let Some(t) = &self.talk else {
            return Vec::new();
        };
        let mut out: Vec<(f32, Caption)> = Vec::new();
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
        let names = |who: [usize; 2]| who.map(|i| RESIDENTS[i].name).join(" + ");
        if let Some(t) = &self.talk {
            let step = match &t.step {
                Step::Rests(_) => "rest".to_owned(),
                Step::Says(k, s) => format!("{}: {:?}", RESIDENTS[t.who[*k]].name, s.stance),
                Step::Answers(k, _) => format!("{} answers", RESIDENTS[t.who[1 - *k]].name),
                Step::Ends(_) => "end".to_owned(),
            };
            return Some(format!("chat: {}  {step}", names(t.who)));
        }
        self.coming
            .as_ref()
            .map(|c| format!("chat: {}  on the way {:.0} s", names(c.who), c.walked))
    }
}

impl Two {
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
            Step::Says(k, saying) => self.tells(k, saying, folk, together, dt),
            Step::Answers(k, saying) => {
                let rest = 0.25 + 0.6 * self.draw(1);
                let teller = self.who[k];
                let [a, b] = self.sides.each_mut();
                let (a, b) = if k == 0 { (a, b) } else { (b, a) };
                a.goes(None, false, dt);
                b.goes(None, busy, dt);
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
                    s.goes(None, false, dt);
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
        a.goes(None, false, dt);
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
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    mut chats: ResMut<Chats>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    mut together: ResMut<Together>,
    talk: Res<Talk>,
    control: Res<direct::Control>,
    (player, editor, ailing, alarm): (
        Res<market::Player>,
        Res<studio::Editor>,
        Res<ailing::Ailing>,
        Res<alarm::Alarm>,
    ),
    (day, speed): (Option<Res<daylight::Day>>, Option<Res<SimulationSpeed>>),
    time: Res<Time>,
) {
    let engine = &mut session.0;
    let (chats, folk) = (&mut *chats, &mut *folk);
    let me = player.index;
    let area = &control.area;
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
    let gone = |engine: &SimulationEngine, i: usize| {
        i == me
            || partner == Some(i)
            || ailing.busy(i)
            || !identity::alive(engine, &direct::actor(i))
    };
    let who = chats.talk.as_ref().map(|t| t.who);
    if let Some(who) = who.or(chats.coming.as_ref().map(|c| c.who))
        && (who.iter().any(|&i| gone(engine, i)) || folk.danger())
    {
        info!(
            "talk: {} part",
            who.map(|i| RESIDENTS[i].name).join(" and ")
        );
        (chats.talk, chats.coming, chats.calm) = (None, None, 0.);
        leave(folk, engine, &together, who);
    }
    // The world stands still for the player's own talk, and so do they.
    if talk.session.is_some() || editor.open || engine.is_paused() {
        return;
    }
    let hurry = speed.map_or(1., |s| f32::from(s.0.max(1)));
    let dt = time.delta_secs().min(0.1) * hurry;
    if dt <= 0. {
        return;
    }
    // Somebody who was saved on their way to another one has forgotten why.
    for i in 0..COUNT {
        let ours = chats.holds(i) || ailing.helps(i) || alarm.runs(i) || together.leads(i);
        if folk.seeking(i) && talk.caller != Some(i) && !ours {
            folk.release(engine, area, i);
        }
    }

    if let Some(t) = &mut chats.talk {
        let near = |i: usize| {
            let (a, b) = (place(engine, i), place(engine, t.who[0]));
            a.zip(b).is_some_and(|(a, b)| hail::metres(a, b) < EARSHOT)
        };
        let alone = !(0..COUNT).any(|i| !t.who.contains(&i) && near(i));
        if !t.goes(folk, &mut together, alone, dt) {
            let (who, seed) = (t.who, t.seed);
            let warm = t
                .sides
                .iter()
                .all(|s| !s.ended && s.stance.is_none_or(|x| !x.is_hostile()));
            chats.talk = None;
            chats.calm = 0.;
            // Who came over holds out the hand.
            let minds = who.map(|i| folk.mind(i).clone());
            if warm
                && !who.iter().any(|&i| together.busy(i))
                && let Some((warmth, seconds)) =
                    among::strolls(&mut folk.society, &minds[0], &minds[1], seed)
            {
                together.stroll(who, warmth, seconds);
            }
            leave(folk, engine, &together, who);
        }
        return;
    }

    if let Some(mut c) = chats.coming.take() {
        let [a, b] = c.who;
        let (Some(from), Some(to)) = (place(engine, a), place(engine, b)) else {
            return leave(folk, engine, &together, c.who);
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
            match &chats.talk {
                Some(_) => info!(
                    "talk: {} stops to talk with {}",
                    RESIDENTS[a].name, RESIDENTS[b].name
                ),
                None => leave(folk, engine, &together, c.who),
            }
            return;
        }
        if c.walked > WALK {
            chats.calm = 0.5 * QUIET;
            return leave(folk, engine, &together, c.who);
        }
        if hail::metres(c.target, to) > 1.8 {
            c.target = hail::beside(area, to, from);
            folk.seek(engine, area, a, c.target);
        }
        chats.coming = Some(c);
        return;
    }

    chats.calm += dt;
    chats.look -= dt;
    if chats.look > 0. || chats.calm < QUIET {
        return;
    }
    chats.look = LOOK;
    chats.looks += 1;
    // The world's own clock counts, also while the sun is held in place.
    if day.is_some_and(|d| d.light < 0.15) || folk.danger() {
        return;
    }
    let well = |i: usize| identity::alive(engine, &direct::actor(i)) && !ailing.busy(i);
    let free = |i: usize| i != me && folk.free(i) && !together.busy(i) && well(i);
    let draw = |part: u64| {
        unit(
            folk.society.seed ^ chats.looks,
            folk.society.day as u64,
            part,
        )
    };
    let found = (0..COUNT)
        .flat_map(|a| (a + 1..COUNT).map(move |b| [a, b]))
        .filter(|who| who.iter().all(|&i| free(i)))
        .filter_map(|who| {
            let [a, b] = who.map(|i| place(engine, i));
            let (a, b) = (a?, b?);
            let near = hail::metres(a, b) <= FAR;
            let [x, y] = who.map(|i| folk.mind(i));
            let (chance, matters) = among::inclined(&folk.society, x, y).filter(|_| near)?;
            let part = (who[0] * COUNT + who[1]) as u64;
            let outgoing = |i: usize| {
                folk.society
                    .get(folk.mind(i))
                    .map_or(0.5, |p| p.traits.extraversion)
            };
            let first = 0.5 + 0.8 * (outgoing(who[0]) - outgoing(who[1]));
            let who = if draw(part * 2) < first {
                who
            } else {
                [who[1], who[0]]
            };
            (draw(part * 2 + 1) < STOPS * chance).then_some((who, matters))
        })
        .next();
    let Some((who, matters)) = found else { return };
    chats.send(folk, engine, area, who, matters);
}

#[cfg(test)]
mod tests;
