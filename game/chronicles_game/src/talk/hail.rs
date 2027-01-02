//! Residents who come up to the player on their own to ask for help.
//!
//! Now and then a resident with a difficulty the player could ease walks
//! over and waits beside them. Enter hears them out; walking on lets them
//! go, and they will not try again that day. The mind decides what they
//! would ask and how much they want to (`chronicles_mind::favour`). This
//! module decides when they may walk over, and keeps it rare:
//!
//! - nobody comes in the first minute and a half of play;
//! - a few minutes pass between one visit and the next, and nobody comes
//!   right after a conversation;
//! - each person asks at most once a game day, and asks nothing new while a
//!   promise to them is still open;
//! - nobody comes in dangerous weather, or while the player is busy or has
//!   somebody by the hand.
//!
//! Others come only to talk: to say hello, to share a joke, because days
//! have passed, because something lies between the two, or with a flower in
//! mind (`chronicles_mind::tie::overture`). They come oftener, and each of
//! them once a day. Whoever has come over speaks first as soon as the player
//! stands still beside them.
//!
//! It also notices promises kept outside a conversation: food bought at the
//! stall, and a while spent at the asker's home. And whoever ran home over a
//! lie comes back this way to ask about it (`alarm`).
use super::*;
use chronicles_mind::favour::{self, Deed, Plea, Reach, Wish};
use chronicles_mind::tie::{Overture, overture};

/// Real seconds of play before anyone comes over.
const FIRST: f32 = 90.;
/// Real seconds between one visit and the next.
const QUIET: f32 = 240.;
/// Real seconds after a conversation before anyone comes over.
const AFTER_TALK: f32 = 45.;
/// Real seconds between looks for someone with something to ask.
const LOOK: f32 = 5.;
/// Farthest, in metres, a resident walks over from.
const FAR: f32 = 60.;
/// The same three for somebody who only wants to talk, and how near they are.
const FIRST_WORD: f32 = 25.;
const SOCIAL: f32 = 80.;
const AFTER_WORD: f32 = 25.;
const NEAR: f32 = 34.;
/// How much they have to want it.
const WANTS: f32 = 0.5;
/// Seconds the player stands beside them before they begin.
const STANDS: f32 = 0.8;
/// Longest walk over, in real seconds, before they give up.
const WALK: f32 = 75.;
/// Real seconds they wait beside the player.
const WAIT: f32 = 15.;
/// Where they stop, in decimetres from the player.
const BESIDE: f32 = 14.;
/// Metres from the asker's home that count as being there.
const AT_HOME: f32 = 6.;
/// Real seconds at the asker's home that mind the children or mend the roof.
const STAY: f32 = 25.;
/// Seconds a favour's note stays up, beyond the usual notice.
const NOTE: f32 = 2.5;

/// What brings a resident to the player.
#[derive(Clone)]
pub(super) enum Errand {
    /// They want to ask for something.
    Asks(Wish),
    /// They were lied to, and want to know why.
    Accuses,
    /// They want to talk with the player, and why.
    Social(Overture),
}

/// A resident on their way to the player, or waiting beside them.
pub(super) struct Caller {
    pub index: usize,
    errand: Errand,
    /// Real seconds since they set out.
    walked: f32,
    /// Real seconds spent waiting beside the player.
    waited: f32,
    arrived: bool,
    /// Where the player was, and for how long they have stood there.
    was: GroundPoint,
    stood: f32,
    /// Where they are walking to, in decimetres.
    target: GroundPoint,
}

#[derive(Resource)]
pub(super) struct Hail {
    /// Real seconds since the last visit ended.
    calm: f32,
    /// Real seconds since the last conversation ended.
    after_talk: f32,
    /// Real seconds until the next look.
    look: f32,
    pub caller: Option<Caller>,
    /// The resident who came over and is now talking with the player.
    talking: Option<usize>,
    /// The last purchase seen, so only new ones count.
    seen: Option<u64>,
    /// Real seconds spent at the home of a promised visit, by favour.
    stays: Vec<(u64, f32)>,
    /// Who has come over to talk, and on which day.
    spoke: std::collections::BTreeMap<usize, i64>,
    /// Seconds since somebody last came only to talk.
    alone: f32,
}

impl Default for Hail {
    fn default() -> Self {
        Self {
            calm: QUIET - FIRST,
            after_talk: AFTER_TALK,
            look: LOOK,
            caller: None,
            talking: None,
            seen: None,
            stays: Vec::new(),
            spoke: std::collections::BTreeMap::new(),
            alone: SOCIAL - FIRST_WORD,
        }
    }
}

impl Hail {
    /// What brought the resident who came over, if `partner` is them.
    pub fn calling(&self, partner: usize) -> Option<&Errand> {
        self.caller
            .as_ref()
            .filter(|c| c.index == partner)
            .map(|c| &c.errand)
    }

    /// Whether `partner` has come over and the player stands there to listen.
    pub fn speaks(&self, partner: usize) -> bool {
        self.caller
            .as_ref()
            .is_some_and(|c| c.index == partner && c.arrived && c.stood > STANDS)
    }

    /// Somebody who is out looking for the truth turns back to the player,
    /// who is at `here`. Returns false when that is too far, or somebody else
    /// is on the way already.
    pub fn comes_back(
        &mut self,
        folk: &mut folk::Folk,
        engine: &mut SimulationEngine,
        area: &chronicles_core::WalkArea,
        i: usize,
        here: GroundPoint,
    ) -> bool {
        let at = engine
            .world()
            .spatial_state(&direct::actor(i))
            .map(|s| s.position());
        let Some(at) = at.filter(|at| self.caller.is_none() && metres(*at, here) <= FAR) else {
            return false;
        };
        let target = beside(area, here, at);
        let comes = folk.seek(engine, area, i, target);
        if comes {
            folk.march(i);
            self.caller = Some(Caller::new(i, Errand::Accuses, target));
        }
        comes
    }

    /// Nobody comes only to talk.
    #[cfg(test)]
    pub fn quiet(&mut self) {
        self.alone = f32::NEG_INFINITY;
    }

    /// Let the next look come at once, as if the quiet minutes had passed.
    pub fn hurry(&mut self) {
        self.calm = QUIET;
        self.after_talk = AFTER_TALK;
        self.look = 0.;
    }

    /// The player stopped to hear the caller out; they go back to what they
    /// were doing when the conversation ends.
    pub fn answered(&mut self) {
        self.talking = self.caller.take().map(|c| c.index);
    }
}

impl Caller {
    fn new(index: usize, errand: Errand, target: GroundPoint) -> Self {
        Self {
            index,
            errand,
            walked: 0.,
            waited: 0.,
            arrived: false,
            was: target,
            stood: 0.,
            target,
        }
    }
}

/// A note for the player, kept up a little longer than a refusal.
pub(super) fn note(talk: &mut Talk, text: String) {
    talk.notice = Some((text, -NOTE));
}

fn name(index: usize) -> String {
    roster::name(index)
}

/// The resident a mind stands for, if it is one of them.
fn resident(folk: &folk::Folk, mind: &CharacterId) -> Option<usize> {
    (0..roster::len()).find(|&i| folk.mind(i) == mind)
}

/// Where a caller stops: beside the player, on the side they come from.
pub(super) fn beside(
    area: &chronicles_core::WalkArea,
    player: GroundPoint,
    from: GroundPoint,
) -> GroundPoint {
    let d = Vec2::new((from.x - player.x) as f32, (from.z - player.z) as f32);
    let d = if d.length() < 1. {
        Vec2::X
    } else {
        d.normalize()
    };
    [0f32, 0.8, -0.8, 1.6, -1.6]
        .into_iter()
        .map(|turn| {
            let v = Vec2::from_angle(turn).rotate(d) * BESIDE;
            GroundPoint {
                x: player.x + v.x.round() as i32,
                z: player.z + v.y.round() as i32,
            }
        })
        .find(|p| area.open(*p))
        .unwrap_or(from)
}

/// Metres between two ground points.
pub(super) fn metres(a: GroundPoint, b: GroundPoint) -> f32 {
    Vec2::new(scene_units(a.x - b.x), scene_units(a.z - b.z)).length()
}

/// The resident comes over to ask: open the conversation with their words.
pub(super) fn open(folk: &mut folk::Folk, s: &mut Session, errand: Errand, speech: &Speech) {
    let society = &mut folk.society;
    let npc = s.conversation.npc.clone();
    let player = s.conversation.player.clone();
    // Whoever asks for a step has gone over the words on the way. They have
    // to be plain, and nobody has to wait for them.
    let ready = matches!(errand, Errand::Social(Overture::Asks(_)));
    let (about, comes) = match errand {
        Errand::Asks(wish) => {
            let id = favour::raise(society, &npc, &player, wish.plea, wish.urgency);
            s.conversation.ask_for(id);
            let plea = favour::get(society, id).map(|f| f.plea.describe(society, Lang::En));
            (plea.unwrap_or_default(), "menghampirimu")
        }
        Errand::Accuses => ("why they were lied to".to_owned(), "kembali padamu"),
        Errand::Social(why) => {
            s.conversation.comes_for(why);
            (format!("{why:?}"), "menghampirimu")
        }
    };
    let stance = s.conversation.opens(society);
    let moment = s.conversation.opening(society);
    s.moment = moment.clone();
    s.intro = format!("{} {comes}.", s.name);
    let ticket = (!ready)
        .then(|| speech.ask(Conversation::system(), &s.conversation.dossier, &moment))
        .flatten();
    speech.wake();
    // They came over knowing what to say; a shy one still hesitates.
    s.pause = society.get(&npc).map_or(1., |p| {
        wits::pause(p, society.date, hash_str(&moment)).min(1.6)
    });
    s.read = true;
    s.passage = Passage::default();
    s.waiting = Some(Waiting {
        turn: Turn::Opening { moment, stance },
        ticket,
        since: 0.,
        asked: 0.,
        answer: None,
        heard: None,
        said: None,
        last_heard: None,
        whole: None,
    });
    info!("talk: {} comes over to ask: {about}", s.name);
}

/// What a resident's request is about, in a few words.
fn about(society: &chronicles_mind::Society, plea: &Plea) -> String {
    plea.describe(society, Lang::Id)
}

/// Look for someone with something to ask, walk them over, let them go when
/// the player walks on, and notice promises kept away from a conversation.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn call(
    mut hail: ResMut<Hail>,
    view: Option<Res<crate::viewpoint::View>>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    (editor, together): (Res<studio::Editor>, Res<Together>),
    (watch, duel): (Option<Res<guard::Watch>>, Option<Res<duel::Duel>>),
    time: Res<Time>,
    real: Option<Res<Time<Real>>>,
    clock: Option<Res<Time<Virtual>>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let dt = real.map_or(time.delta_secs(), |r| r.delta_secs()).min(0.1);
    let hail = &mut *hail;
    let folk = &mut *folk;
    let engine = &mut session.0;
    if talk.session.is_some() {
        hail.after_talk = 0.;
        return;
    }
    // The one who came over goes back to what they were doing.
    if let Some(i) = hail.talking.take() {
        folk.release(engine, &control.area, i);
        hail.calm = 0.;
        hail.alone = 0.;
    }
    if engine.is_paused() || clock.is_some_and(|c| c.is_paused()) {
        return;
    }
    hail.after_talk += dt;
    let me = player.index;
    let Some(here) = engine
        .world()
        .spatial_state(&direct::actor(me))
        .map(|s| s.position())
    else {
        return;
    };
    deeds(hail, &mut talk, folk, engine, me, here, dt);

    // The detached eye leaves the player standing still. Do not mistake
    // that for an invitation to talk, or time out somebody already waiting.
    if view
        .as_deref()
        .is_some_and(crate::viewpoint::View::surveying)
    {
        return;
    }

    // Nobody comes for a chat while blades are out or a war calls.
    let stirs = watch.is_some_and(|w| w.stirs()) || duel.is_some_and(|d| d.fights());
    if stirs && hail.caller.is_none() {
        hail.calm = 0.;
        hail.alone = 0.;
        return;
    }

    if let Some(mut c) = hail.caller.take() {
        let i = c.index;
        let at = engine
            .world()
            .spatial_state(&direct::actor(i))
            .map(|s| s.position());
        let gone = stirs
            || i == me
            || !folk.seeking(i)
            || at.is_none()
            || !identity::alive(engine, &direct::actor(i));
        let d = at.map_or(f32::MAX, |at| metres(at, here));
        if gone {
            // The weather or the player's own hand took them: no harm done.
            if folk.seeking(i) {
                folk.release(engine, &control.area, i);
            }
            talk.caller = None;
            hail.calm = 0.;
            return;
        }
        let at = at.expect("checked");
        if !c.arrived {
            c.walked += dt;
            if d <= REACH {
                c.arrived = true;
            } else if metres(c.target, here) > 1.5 {
                c.target = beside(&control.area, here, at);
                folk.seek(engine, &control.area, i, c.target);
            }
        } else {
            c.waited += dt;
        }
        c.stood = if c.was == here { c.stood + dt } else { 0. };
        c.was = here;
        let walked_on = c.arrived && d > REACH * 3.;
        if c.walked > WALK || c.waited > WAIT || walked_on {
            if let Errand::Asks(wish) = c.errand {
                let (asker, player) = (folk.mind(i).clone(), folk.mind(me).clone());
                favour::put_off(&mut folk.society, &asker, &player, wish.plea, wish.urgency);
            }
            folk.release(engine, &control.area, i);
            info!(
                "talk: {} did not get to ask ({})",
                name(i),
                if walked_on {
                    "the player walked on"
                } else {
                    "no answer"
                }
            );
            talk.caller = None;
            hail.calm = 0.;
            hail.alone = 0.;
            return;
        }
        hail.caller = Some(c);
        talk.caller = Some(i);
        return;
    }
    talk.caller = None;
    hail.calm += dt;
    hail.alone += dt;
    hail.look -= dt;
    let trial = tie::wanted();
    let called = trial && keys.just_pressed(KeyCode::F3);
    let asks = hail.calm >= QUIET && hail.after_talk >= AFTER_TALK && !called;
    let social = if trial { SOCIAL / 4. } else { SOCIAL };
    let talks = called || hail.alone >= social && hail.after_talk >= AFTER_WORD.min(social);
    if hail.look > 0. && !called || !asks && !talks {
        return;
    }
    hail.look = LOOK;
    if editor.open
        || control.aim.is_some()
        || control.pending.is_some()
        || folk.danger()
        || together.busy(me)
        || !identity::alive(engine, &direct::actor(me))
    {
        return;
    }
    let wish = asks
        .then(|| choose(folk, engine, &talk.weary, me, here))
        .flatten();
    let Some(chosen) = wish else {
        if talks && let Some((i, why)) = sociable(hail, folk, engine, &talk.weary, me, here, called)
        {
            let at = engine
                .world()
                .spatial_state(&direct::actor(i))
                .map(|s| s.position());
            let target = at.map(|at| beside(&control.area, here, at));
            if let Some(target) = target
                && folk.seek(engine, &control.area, i, target)
            {
                info!("talk: {} comes over to talk ({why:?})", name(i));
                hail.spoke.insert(i, folk.society.day);
                hail.caller = Some(Caller::new(i, Errand::Social(why), target));
                talk.caller = Some(i);
            }
        }
        return;
    };
    let (i, wish) = chosen;
    let Some(at) = engine
        .world()
        .spatial_state(&direct::actor(i))
        .map(|s| s.position())
    else {
        return;
    };
    let target = beside(&control.area, here, at);
    if folk.seek(engine, &control.area, i, target) {
        info!(
            "talk: {} sets out to ask the player ({}, urgency {:.2}, score {:.2})",
            name(i),
            wish.plea.describe(&folk.society, Lang::En),
            wish.urgency,
            wish.score
        );
        hail.caller = Some(Caller::new(i, Errand::Asks(wish), target));
        talk.caller = Some(i);
    }
}

/// The resident who most wants to talk with the player now, and why. Whoever
/// is `called` comes in any case, the nearest who has not been there first.
fn sociable(
    hail: &Hail,
    folk: &folk::Folk,
    engine: &SimulationEngine,
    weary: &[(CharacterId, i64)],
    me: usize,
    here: GroundPoint,
    called: bool,
) -> Option<(usize, Overture)> {
    let society = &folk.society;
    let player = folk.mind(me);
    let far = if called { 3. * FAR } else { NEAR };
    (0..roster::len())
        .filter(|&i| i != me && identity::alive(engine, &direct::actor(i)) && folk.free(i))
        .filter(|&i| !folk.bound(i) && !folk.alert)
        .filter(|&i| called || hail.spoke.get(&i) != Some(&society.day))
        .filter(|&i| {
            let tired = |(id, day): &(CharacterId, i64)| id == folk.mind(i) && *day == society.day;
            !weary.iter().any(tired)
        })
        .filter_map(|i| {
            let at = engine.world().spatial_state(&direct::actor(i))?.position();
            let d = metres(at, here);
            let (why, wants) = overture(society, folk.mind(i), player).filter(|_| d <= far)?;
            let score = if called {
                let again = hail.spoke.contains_key(&i);
                -d - f32::from(again) * 1000.
            } else {
                wants - 0.25 * d / NEAR
            };
            (called || wants >= WANTS).then_some((i, why, score))
        })
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(i, why, _)| (i, why))
}

/// The resident who most wants to ask the player something now, if any.
fn choose(
    folk: &folk::Folk,
    engine: &SimulationEngine,
    weary: &[(CharacterId, i64)],
    me: usize,
    here: GroundPoint,
) -> Option<(usize, Wish)> {
    let society = &folk.society;
    let alive = |i: usize| identity::alive(engine, &direct::actor(i));
    let people: Vec<CharacterId> = (0..roster::len())
        .filter(|&i| alive(i))
        .map(|i| folk.mind(i).clone())
        .collect();
    let vendor = market::vendor(engine);
    let player = folk.mind(me);
    (0..roster::len())
        .filter(|&i| i != me && alive(i) && folk.free(i))
        .filter(|&i| {
            !weary
                .iter()
                .any(|(id, day)| id == folk.mind(i) && *day == society.day)
        })
        .filter(|&i| {
            engine
                .world()
                .spatial_state(&direct::actor(i))
                .is_some_and(|s| metres(s.position(), here) <= FAR)
        })
        .filter_map(|i| {
            // Nobody asks their own customer to buy from them.
            let reach = Reach {
                people: &people,
                market: vendor.is_some_and(|v| v != i && v != me),
            };
            favour::wish(society, folk.mind(i), player, &reach).map(|w| (i, w))
        })
        .max_by(|a, b| a.1.score.total_cmp(&b.1.score))
}

/// Promises kept away from a conversation: food bought, and time spent at
/// the asker's home.
fn deeds(
    hail: &mut Hail,
    talk: &mut Talk,
    folk: &mut folk::Folk,
    engine: &SimulationEngine,
    me: usize,
    here: GroundPoint,
    dt: f32,
) {
    let purchases = engine.world().resources.purchases();
    let newest = purchases.iter().map(|p| p.sequence).max();
    let seen = *hail.seen.get_or_insert(newest.unwrap_or(0));
    hail.seen = newest.or(Some(seen)).map(|n| n.max(seen));
    let buyer = roster::id(me);
    let bought = purchases
        .iter()
        .filter(|p| p.sequence > seen && p.buyer == buyer)
        .count();
    let player = folk.mind(me).clone();
    let open: Vec<favour::Favour> = favour::promised(&folk.society, &player).cloned().collect();
    hail.stays
        .retain(|(id, _)| open.iter().any(|f| f.id == *id));
    for f in open {
        let Some(asker) = resident(folk, &f.asker) else {
            continue;
        };
        match f.plea.deed() {
            Deed::Buy if bought > 0 => {
                if favour::keep(&mut folk.society, f.id, bought as f32) {
                    info!(
                        "talk: the player kept a promise to {}: bought food",
                        name(asker)
                    );
                    note(talk, format!("{} lega: makanan sudah dibeli.", name(asker)));
                }
            }
            Deed::Visit => {
                if metres(folk::Folk::home(asker), here) > AT_HOME {
                    continue;
                }
                let k = match hail.stays.iter().position(|(id, _)| *id == f.id) {
                    Some(k) => k,
                    None => {
                        hail.stays.push((f.id, 0.));
                        let doing = match &f.plea {
                            Plea::Childcare { child } => format!(
                                "Menjaga {} di rumah...",
                                folk.society
                                    .get(child)
                                    .map_or("anak-anak", |c| c.name.as_str())
                            ),
                            _ => "Membantu memperbaiki rumah...".to_owned(),
                        };
                        note(talk, doing);
                        hail.stays.len() - 1
                    }
                };
                hail.stays[k].1 += dt;
                if hail.stays[k].1 >= STAY && favour::keep(&mut folk.society, f.id, 1.) {
                    info!(
                        "talk: the player kept a promise to {}: {}",
                        name(asker),
                        about(&folk.society, &f.plea)
                    );
                    note(
                        talk,
                        format!("{} berterima kasih atas bantuanmu.", name(asker)),
                    );
                }
            }
            _ => {}
        }
    }
}
