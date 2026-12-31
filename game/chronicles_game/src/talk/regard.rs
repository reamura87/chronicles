//! People notice who passes them: a greeting, a word about a wound, a sword,
//! the rain or the work in the fields ([`chronicles_mind::regard`]). It is
//! called out in passing, with a voice if there is one, and nobody has to
//! answer. Enter goes on from there as with anybody.
use super::duel::{Duel, Stage};
use super::*;
use chronicles_mind::regard::{Manner, Sight, remark};

/// Metres at which somebody is passed, and how far away they look up.
const NEAR: f32 = 3.6;
/// Real seconds between two of them, and until the same one says more.
const QUIET: f32 = 14.;
const AGAIN: f32 = 170.;
const LOOK: f32 = 0.4;

#[derive(Resource)]
pub(crate) struct Regard {
    quiet: f32,
    look: f32,
    /// Who has said something, and how long ago.
    said: Vec<(usize, f32)>,
    /// Whoever is beside the player already is not passed by again.
    beside: Vec<usize>,
    turn: u64,
}

impl Default for Regard {
    fn default() -> Self {
        Self {
            quiet: QUIET * 0.5,
            look: 0.,
            said: Vec::new(),
            beside: Vec::new(),
            turn: 0,
        }
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    mut regard: ResMut<Regard>,
    mut duel: ResMut<Duel>,
    mut talk: ResMut<Talk>,
    folk: Res<folk::Folk>,
    session: Res<SimulationSession>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    (ailing, together, chats): (Res<ailing::Ailing>, Res<Together>, Res<chat::Chats>),
    (sky, farm): (Option<Res<weather::Weather>>, Option<Res<build::farm::Farm>>),
    editor: Option<Res<studio::Editor>>,
    time: Res<Time>,
) {
    let engine = &session.0;
    let r = &mut *regard;
    let dt = time.delta_secs().min(0.1);
    r.quiet -= dt;
    r.look -= dt;
    r.said.iter_mut().for_each(|s| s.1 += dt);
    if engine.is_paused() || r.look > 0. {
        return;
    }
    r.look = LOOK;
    r.said.retain(|s| s.1 < AGAIN);
    let me = player.index;
    let Some(here) = spot(engine, me) else { return };
    let was = std::mem::take(&mut r.beside);
    r.beside = (0..roster::len())
        .filter(|&i| i != me && identity::alive(engine, &direct::actor(i)))
        .filter(|&i| spot(engine, i).is_some_and(|p| p.distance(here) < NEAR))
        .collect();
    let busy = talk.session.is_some()
        || talk.caller.is_some()
        || duel.stage != Stage::Peace
        || editor.is_some_and(|e| e.open)
        || control.cave.is_some()
        || !identity::alive(engine, &direct::actor(me))
        || ailing.lies(me)
        || together.busy(me)
        || folk.danger();
    if busy || r.quiet > 0. {
        return;
    }
    let own = folk.mind(me);
    let hour = daylight::Day::sample(engine.tick(), engine.ticks_per_day(), 0.).hour;
    let hurt = folk.society.get(own).map_or(0., |p| p.body.need_of_care());
    let sight = if hurt > 0.35 {
        Sight::Wounded
    } else if duel.out {
        Sight::Armed
    } else if farm.is_some_and(|f| f.hoe.is_some()) {
        Sight::Tilling
    } else if sky.is_some_and(|s| s.rain() > 0.35) {
        Sight::Rain
    } else if !(5.0..20.5).contains(&hour) {
        Sight::Night
    } else {
        Sight::Plain
    };
    let new = r.beside.iter().copied().find(|&i| {
        !was.contains(&i)
            && !r.said.iter().any(|s| s.0 == i)
            && !ailing.busy(i)
            && !together.busy(i)
            && chats.side(i).is_none()
            && !folk.society.outlaw(folk.mind(i))
            && !folk.society.foe(folk.mind(i))
            && folk.society.get(folk.mind(i)).is_some_and(|p| p.doing != chronicles_mind::person::Activity::Sleep && p.bondage.is_none())
    });
    let Some(i) = new else { return };
    // Whoever has nothing to say now may have in a while.
    r.said.push((i, 0.));
    r.turn = r.turn.wrapping_add(1);
    let draw = r.turn ^ (engine.tick() / 8) << 8;
    let Some((manner, text)) = remark(&folk.society, folk.mind(i), own, sight, draw) else {
        r.quiet = 2.;
        return;
    };
    r.quiet = QUIET;
    let cue = match manner {
        Manner::Warm => Cue::Smile,
        Manner::Plain => Cue::Calm,
        Manner::Worried => Cue::Worried,
        Manner::Wary => Cue::Doubt,
        Manner::Cold => Cue::Cold,
        Manner::Playful => Cue::Laugh,
    };
    talk.notice = Some((format!("{}: \"{text}\"", roster::name(i)), -1.));
    duel.say(i, text, cue);
}
