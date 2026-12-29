//! Those who keep watch over the town, and the day somebody comes against it.
//!
//! They stand at the gates and go from one to the next, half of them by day
//! and half by night; whoever is off duty lives like everybody else. When a
//! war comes to the gate people go home, everybody in arms runs there, and
//! the two sides fight by the same rules as the player does ([`super::duel`]).
//! Whoever has joined them fights along; anybody may. It ends when too few
//! of the others are left, or when nobody stands in their way.
//!
//! Who they are and what a war does to the town is
//! `chronicles_mind::army`.
use super::bandits::Band;
use super::duel::{Answer, Duel, Stage};
use super::style::unit;
use super::*;
use chronicles_core::{ResourceAction, WalkArea};
use chronicles_mind::army::{Grade, garrison};
use std::collections::BTreeSet;

/// So many people there can be on their feet, and with the dead.
const LIVING: usize = 44;
const MOST: usize = 60;
/// Most who come against the town at a time.
const HOST: usize = 9;
/// Real seconds at one post before the watch moves on.
const ROUND: f32 = 40.;
/// Metres at which they see somebody of the other side.
const SPIES: f32 = 15.;
/// Metres to a foe at which a player who serves draws.
const DRAWS: f32 = 9.;
/// Metres from one another at which they fence, and where others wait.
const FENCES: f32 = 1.65;
const RING: f32 = 3.0;
/// Seconds the player stands at a post for a watch, and how near.
const WATCH: f32 = 60.;
const POST: f32 = 12.;
/// Seconds nobody stands before them until the town is theirs.
const HOLDS: f32 = 10.;
/// Seconds after which those at the gate go and look for them.
const PATIENT: f32 = 90.;
/// Seconds after which they have had enough.
const LONG: f32 = 260.;
/// Metres at which a guard sees what somebody does, and what it costs.
const SEES: f32 = 24.;
const FINE: u64 = 25;

/// `--debug-008`: a garrison, and somebody who comes against it soon.
pub(crate) fn wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| !cfg!(test) && std::env::args().any(|a| a == "--debug-008"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// They come, and fight whoever stands in the way.
    Marches,
    /// Nobody does any more, for so many seconds.
    Holds(f32),
    /// Those who are left run.
    Runs(f32),
}

#[derive(Debug)]
struct Front {
    town: String,
    step: Step,
    age: f32,
    /// How many they were.
    came: usize,
    gate: Vec2,
    camp: GroundPoint,
    /// Enemies the player had beaten before.
    felled: u32,
}

#[derive(Resource)]
pub(crate) struct Watch {
    /// Not in tests, unless one asks for it.
    pub on: bool,
    /// The town the posts are of.
    town: Option<(u64, usize)>,
    /// Where to stand, and which way to look.
    posts: Vec<(Vec2, Vec2)>,
    /// The day somebody was last asked to join.
    day: i64,
    round: f32,
    turn: usize,
    think: f32,
    part: usize,
    beat: u32,
    /// The day of the war that was said.
    said: Option<i64>,
    front: Option<Front>,
    /// Since when there is peace, for the debug mode.
    peace: f32,
    /// Seconds the player has stood there, and the day they were last paid.
    stood: f32,
    paid: i64,
    /// Seconds without a foe near the player.
    apart: f32,
    /// The guard who comes for the player, and for how long already.
    warrant: Option<(usize, f32)>,
    seen: bool,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            on: !cfg!(test),
            town: None,
            posts: Vec::new(),
            day: i64::MIN,
            round: 0.,
            turn: 0,
            think: 0.,
            part: 0,
            beat: 0,
            said: None,
            front: None,
            peace: 0.,
            stood: 0.,
            paid: i64::MIN,
            apart: 0.,
            warrant: None,
            seen: false,
        }
    }
}

impl Watch {
    pub fn post(&self, k: usize) -> Option<GroundPoint> {
        self.posts.get(k).map(|p| ground(p.0))
    }
}

fn ground(p: Vec2) -> GroundPoint {
    GroundPoint {
        x: (p.x * 10.).round() as i32,
        z: (p.y * 10.).round() as i32,
    }
}

/// Inside of every gate, on one side of the road after the other, and round
/// the square in the middle.
fn posts(gates: &[[f32; 2]]) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::new();
    for (k, g) in gates.iter().enumerate() {
        let gate = Vec2::from(*g);
        let way = gate.normalize_or(Vec2::X);
        let side = if k % 2 == 0 { 2.6 } else { -2.6 };
        out.push((gate - way * 3.2 + way.perp() * side, way));
    }
    for k in 0..3 {
        let way = Vec2::from_angle(0.6 + k as f32 * std::f32::consts::TAU / 3.);
        out.push((way * 8., way));
    }
    out
}

/// Who is on their feet.
fn up(engine: &SimulationEngine, ailing: &ailing::Ailing, i: usize) -> bool {
    identity::alive(engine, &direct::actor(i)) && !ailing.lies(i)
}

/// Sends somebody to `to`, or as near to it as there is a way.
fn sends(
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    area: &WalkArea,
    i: usize,
    to: Vec2,
    (runs, far): (bool, bool),
) -> bool {
    let near = [0., 1.2, 2.4].into_iter().flat_map(|r| {
        (0..if r == 0. { 1 } else { 6 })
            .map(move |k| to + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_3) * r)
    });
    let Some(p) = near.map(ground).find(|p| area.open(*p)) else {
        return false;
    };
    let goes = folk.bolt_by(engine, area, i, p, far);
    if goes && !runs {
        folk.march(i);
    }
    goes
}

/// Everybody of the garrison who is not there yet comes to live in the town.
fn joins(
    roster: &mut roster::Roster,
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    (control, village): (&direct::Control, &build::Village),
    minds: Vec<CharacterId>,
    at: Vec2,
    settles: bool,
) {
    let here: BTreeSet<_> = folk.minds_slice().iter().cloned().collect();
    for (k, mind) in minds.into_iter().filter(|m| !here.contains(m)).enumerate() {
        let living = (0..roster.entries.len())
            .filter(|&i| identity::alive(engine, &direct::actor(i)))
            .count();
        if living >= LIVING || roster.entries.len() >= MOST {
            return;
        }
        let ring = Vec2::from_angle(k as f32 * 2.4) * (1.5 + 0.35 * k as f32);
        let at = ground(at + ring);
        match roster::join(roster, engine, folk, control, mind, at, at) {
            Ok(name) => {
                info!("guard: {name} is there");
                if settles {
                    roster::settle(roster, control, village);
                }
            }
            Err(e) => return warn!("guard: {e}"),
        }
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    mut watch: ResMut<Watch>,
    (mut duel, mut band): (ResMut<Duel>, ResMut<Band>),
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    roster: Option<ResMut<roster::Roster>>,
    (control, village): (Res<direct::Control>, Res<build::Village>),
    player: Res<market::Player>,
    together: Res<Together>,
    mut ailing: ResMut<ailing::Ailing>,
    blade: Res<blade::Blade>,
    sound: Option<Res<soundscape::Sound>>,
    time: Res<Time>,
) {
    let engine = &mut session.0;
    let watch = &mut *watch;
    let Some(mut roster) = roster.filter(|r| r.procedural && watch.on) else {
        return;
    };
    let Some(town) = village.town.clone().filter(|_| !engine.is_paused()) else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    let me = player.index;
    let area = &control.area;
    let key = (town.seed ^ town.era as u64, town.gates.len());
    if watch.town != Some(key) {
        // Another world.
        *watch = Watch {
            on: true,
            town: Some(key),
            posts: posts(&town.gates),
            ..default()
        };
        folk.duty.clear();
        folk.alert = false;
        duel.fray = default();
    }
    let today = folk.society.day;
    let Some(here) = spot(engine, me) else { return };
    let home = here.length() < 130.;

    // Whoever is missing is found within a day.
    if watch.day != today && watch.front.is_none() && home {
        watch.day = today;
        let present = folk.minds_slice().to_vec();
        folk.society.muster(garrison(town.standing), &present);
        let men: Vec<_> = folk.society.army.men.keys().cloned().collect();
        let alive = |m: &CharacterId| folk.society.get(m).is_some_and(|p| p.alive());
        let men = men.into_iter().filter(alive).collect();
        let at = watch.posts.last().map_or(Vec2::ZERO, |p| p.0);
        let both = (&*control, &*village);
        joins(&mut roster, &mut folk, engine, both, men, at, true);
        if wanted() && folk.society.serves(folk.mind(me)).is_none() {
            let who = folk.mind(me).clone();
            if let Some(leads) = folk.society.commander().cloned() {
                folk.society.enlist(&leads, &who);
            }
        }
    }
    let count = roster.entries.len().min(folk.minds_slice().len());
    let men: Vec<usize> = (0..count)
        .filter(|&i| i != me && folk.society.serves(folk.mind(i)).is_some())
        .filter(|&i| up(engine, &ailing, i))
        .collect();
    let foes: Vec<usize> = (0..count)
        .filter(|&i| i != me && folk.society.foe(folk.mind(i)))
        .filter(|&i| up(engine, &ailing, i))
        .collect();

    word(
        watch,
        &mut folk,
        &mut talk,
        sound.as_deref(),
        engine.tick(),
        dt,
    );
    begins(
        watch,
        (&mut folk, engine, &mut roster),
        &mut talk,
        (&control, &village),
        home,
        here,
    );
    let war = watch.front.is_some();
    if folk.alert != war {
        folk.alert = war;
    }

    // Who is on duty, and who has gone home.
    let night = life::night(engine);
    let turns = {
        watch.round += dt;
        let over = watch.round > ROUND;
        if over {
            (watch.round, watch.turn) = (0., watch.turn + 1);
        }
        over
    };
    for &i in &men {
        let serves = folk.society.serves(folk.mind(i));
        let on =
            war || serves.is_some_and(|s| s.night == night || s.grade == Grade::Captain && !night);
        if on && !folk.duty.contains(&i) {
            if folk.free(i) && !together.busy(i) {
                folk.take(engine, i);
                folk.duty.insert(i);
            } else if war && !together.busy(i) && !ailing.busy(i) {
                // Whatever they were at, it can wait.
                folk.take(engine, i);
                folk.duty.insert(i);
            }
        } else if !on && folk.duty.remove(&i) {
            folk.release(engine, area, i);
        }
    }
    folk.duty.retain(|i| men.contains(i));
    for &i in &foes {
        if folk.free(i) {
            folk.take(engine, i);
        }
    }

    fight(
        watch,
        (&mut duel, &mut band),
        (&folk, engine),
        &ailing,
        (&men, &foes),
        Me {
            i: me,
            at: here,
            fair: identity::alive(engine, &direct::actor(me))
                && control.rides.is_none()
                && !ailing.lies(me)
                && !ailing.busy(me)
                && !together.busy(me)
                && talk.session.is_none(),
        },
        dt,
    );
    if watch.front.is_some() {
        ends(
            watch,
            (&mut folk, engine),
            &mut talk,
            (&mut duel, &mut ailing),
            (&men, &foes),
            (me, here),
            dt,
        );
    } else {
        stands_watch(watch, (&mut folk, engine), &mut talk, (me, here), dt);
        law(
            watch,
            (&mut folk, engine),
            (&mut talk, &mut duel),
            &blade,
            (area, &men),
            (me, here),
            dt,
        );
    }

    // Where everybody goes, a few of them at a time.
    watch.think -= dt;
    if watch.think > 0. {
        return;
    }
    watch.think = 0.1;
    watch.part = (watch.part + 1) % 3;
    watch.beat = watch.beat.wrapping_add(1);
    let look = |i: usize| i % 3 == watch.part;
    let rests = |engine: &SimulationEngine, i: usize| {
        let state = engine.world().spatial_state(&direct::actor(i));
        state.is_some_and(|s| s.destination().is_none())
    };
    let Some(front) = &watch.front else {
        let warrant = watch.warrant.map(|w| w.0);
        for (k, &i) in men.iter().enumerate().filter(|(_, i)| look(**i)) {
            let busy = talk.session.as_ref().is_some_and(|s| s.partner == i)
                || together.busy(i)
                || ailing.busy(i)
                || duel.fencer(i).is_some()
                || warrant == Some(i)
                || !folk.duty.contains(&i);
            if busy || !turns && !rests(engine, i) {
                continue;
            }
            let (at, _) = watch.posts[(k + watch.turn) % watch.posts.len()];
            let far = spot(engine, i).map_or(0., |p| p.distance(at));
            if far > 3. {
                sends(&mut folk, engine, area, i, at, (false, far > 30.));
                // They stroll, unless they are late.
                if far < 45. {
                    folk.stroll(i);
                }
            }
        }
        return;
    };
    let flees = matches!(front.step, Step::Runs(_));
    let camp = Vec2::new(scene_units(front.camp.x), scene_units(front.camp.z));
    let all: Vec<_> = men
        .iter()
        .map(|i| (*i, true))
        .chain(foes.iter().map(|i| (*i, false)))
        .filter(|(i, _)| look(*i))
        .collect();
    let mut long = false;
    for (i, ours) in all {
        if together.busy(i) || ailing.busy(i) {
            continue;
        }
        let Some(at) = spot(engine, i) else { continue };
        let still = rests(engine, i);
        if !ours && flees {
            if still && at.distance(camp) > 4. {
                sends(&mut folk, engine, area, i, camp, (true, !long));
                long = true;
            }
            continue;
        }
        let foe = duel.fencer(i).and_then(|f| f.foe);
        let Some(them) = foe.and_then(|o| spot(engine, o)) else {
            // To the gate, and those from outside on to the square.
            let goal = if ours || at.distance(front.gate) > 7. && at.length() > front.gate.length()
            {
                front.gate - front.gate.normalize_or(Vec2::X) * if ours { 4. } else { 0. }
            } else {
                Vec2::ZERO
            };
            let ring = Vec2::from_angle(i as f32 * 2.4) * (1.2 + 0.4 * (i % 5) as f32);
            if still && at.distance(goal + ring) > 2.5 && !long {
                let runs = ours && at.distance(goal) > 12.;
                sends(&mut folk, engine, area, i, goal + ring, (runs, true));
                long = true;
            }
            continue;
        };
        let gap = at.distance(them);
        let leads = duel.leads(i);
        let stop = if leads { FENCES } else { RING };
        if (stop - 0.28..stop + if leads { 0.27 } else { 0.9 }).contains(&gap) {
            continue;
        }
        let way = (at - them).normalize_or(Vec2::X);
        // Whoever is on a long way is not turned round at every step.
        if !still && gap > 6. && (watch.beat / 3 + i as u32) % 5 != 0 {
            continue;
        }
        // There may be water between the two, and the only place to stand is
        // behind them.
        let mut goals = [0., 0.5, -0.5, 1.1, -1.1, 1.8, -1.8, 2.5, -2.5, 3.1]
            .into_iter()
            .map(|a| ground(them + Vec2::from_angle(a).rotate(way) * stop))
            .filter(|p| area.open(*p));
        let first = goals.next();
        let goes = first.is_some_and(|p| folk.bolt(engine, area, i, p))
            || goals.take(3).any(|p| folk.bolt(engine, area, i, p));
        if goes && gap < 6. {
            folk.march(i);
        } else if let Some(p) = first.filter(|_| !goes && gap > 2.5 && !long && still) {
            // Those at the gate wait there, and the others find a way round;
            // if both went they would miss each other.
            if !ours || front.age > PATIENT {
                long = true;
                folk.bolt_by(engine, area, i, p, true);
            }
        }
    }
}

/// People hear of it: a horn, and who comes and when.
fn word(
    watch: &mut Watch,
    folk: &mut folk::Folk,
    talk: &mut Talk,
    sound: Option<&soundscape::Sound>,
    tick: u64,
    dt: f32,
) {
    if wanted() && folk.society.army.war.is_none() {
        watch.peace += dt;
        let first = folk.society.army.won + folk.society.army.lost == 0;
        if watch.peace > if first { 14. } else { 60. } {
            watch.peace = 0.;
            folk.society.declare(0);
        }
    }
    let Some(war) = &folk.society.army.war else {
        watch.said = None;
        return;
    };
    if watch.said == Some(war.said) || talk.session.is_some() {
        return;
    }
    watch.said = Some(war.said);
    let lang = folk.society.lang;
    let cause = war.cause.name().get(lang);
    let days = (war.comes - folk.society.day).max(0);
    let when = match (days, lang) {
        (0, Lang::En) => "They are at the gate".to_owned(),
        (0, Lang::Id) => "Mereka di gerbang".to_owned(),
        (n, Lang::En) => format!("They come in {n} days"),
        (n, Lang::Id) => format!("Mereka datang {n} hari lagi"),
    };
    let text = match lang {
        Lang::En => format!("War with {}: {cause}. {when}!", war.town),
        Lang::Id => format!("Perang dengan {}: {cause}. {when}!", war.town),
    };
    info!("guard: {text}");
    talk.notice = Some((text, -6.));
    if let Some(sound) = sound {
        let own = (tick % 4) as u8;
        sound.trigger_timber(
            soundscape::timber_audio::TimberSfx::WarHorn,
            own,
            0.8,
            0.,
            1.,
        );
    }
}

/// They come, if it is the day.
fn begins(
    watch: &mut Watch,
    (folk, engine, roster): (&mut folk::Folk, &mut SimulationEngine, &mut roster::Roster),
    talk: &mut Talk,
    both: (&direct::Control, &build::Village),
    home: bool,
    here: Vec2,
) {
    if watch.front.is_some() || !folk.society.besieged() || talk.session.is_some() {
        return;
    }
    let (control, village) = both;
    let seed = roster.world_seed ^ folk.society.day as u64;
    let lang = folk.society.lang;
    let gates = village.town.iter().flat_map(|t| &t.gates);
    let gates: Vec<Vec2> = gates.map(|g| Vec2::from(*g)).collect();
    let camp = home
        .then(|| super::bandits::camp(control, village, seed, ground(here)))
        .flatten();
    let Some(camp) = camp else {
        // Nobody of ours was there to see it.
        let won = unit(seed, 0x3A7, 1) < 0.65;
        let Some(war) = folk.society.settle_war(won) else {
            return;
        };
        let text = match (won, lang) {
            (true, Lang::En) => format!("{} came, and was turned back without you", war.town),
            (true, Lang::Id) => format!("Pasukan {} datang, dan dipukul mundur tanpamu", war.town),
            (false, Lang::En) => format!("{} came and took half the treasury", war.town),
            (false, Lang::Id) => format!("Pasukan {} datang dan merampas separuh kas", war.town),
        };
        talk.notice = Some((text, -4.));
        return;
    };
    let from = Vec2::new(scene_units(camp.x), scene_units(camp.z));
    let near = |a: &&Vec2, b: &&Vec2| a.distance(from).total_cmp(&b.distance(from));
    let gate = gates.iter().min_by(near).copied().unwrap_or(from * 0.6);
    let standing = village.town.as_ref().map(|t| t.standing);
    let strong = garrison(standing.unwrap_or(chronicles_mind::standing::Standing::Village));
    folk.society.invade((strong + 1).min(HOST));
    // Those who have been here before come back from where they went.
    for i in 0..roster.entries.len() {
        if folk.society.foe(folk.mind(i)) && identity::alive(engine, &direct::actor(i)) {
            let k = i as f32;
            let at = ground(from + Vec2::from_angle(k * 2.4) * (1.5 + (k % 4.) * 0.5));
            let _ = engine.relocate_debug(&direct::actor(i), at, &control.area);
            let who = folk.mind(i).clone();
            if let Some(p) = folk.society.get_mut(&who) {
                p.body.vigour = 1.;
            }
        }
    }
    let minds: Vec<_> = folk.society.army.foes.keys().cloned().collect();
    joins(roster, folk, engine, both, minds, from, false);
    let came = (0..roster.entries.len())
        .filter(|&i| folk.society.foe(folk.mind(i)))
        .filter(|&i| identity::alive(engine, &direct::actor(i)))
        .count();
    if came == 0 {
        folk.society.settle_war(true);
        return;
    }
    let town = folk.society.army.war.as_ref();
    let town = town.map_or(String::new(), |w| w.town.clone());
    info!("guard: {came} of {town} come from {from} to the gate at {gate}");
    watch.front = Some(Front {
        town,
        step: Step::Marches,
        age: 0.,
        came,
        gate,
        camp,
        felled: 0,
    });
}

struct Me {
    i: usize,
    at: Vec2,
    fair: bool,
}

/// Who draws a sword, and whether the player is in it.
fn fight(
    watch: &mut Watch,
    (duel, band): (&mut Duel, &mut Band),
    (folk, engine): (&folk::Folk, &SimulationEngine),
    ailing: &ailing::Ailing,
    (men, foes): (&[usize], &[usize]),
    me: Me,
    dt: f32,
) {
    let place = |i: usize| spot(engine, i).unwrap_or(Vec2::INFINITY);
    let Some(front) = &watch.front else {
        // Those on duty come to help against a bandit.
        let mut help = BTreeSet::new();
        if duel.fights() {
            let near = |&i: &usize| {
                folk.duty.contains(&i)
                    && band
                        .roused
                        .iter()
                        .any(|&b| place(b).distance(place(i)) < SPIES)
            };
            help.extend(men.iter().copied().filter(near));
        }
        if duel.fray[0] != help || !duel.fray[1].is_empty() {
            duel.fray = [help, BTreeSet::new()];
        }
        return;
    };
    let fled = matches!(front.step, Step::Runs(_));
    let sees = |i: usize, all: &[usize]| {
        let at = place(i);
        all.iter().any(|&o| place(o).distance(at) < SPIES)
    };
    let up = |i: &usize| !ailing.busy(*i);
    let ours: BTreeSet<_> = men.iter().copied().filter(up).collect();
    let theirs: BTreeSet<_> = foes.iter().copied().filter(up).collect();
    // Before they see each other everybody can run with both hands.
    let mut all: Vec<usize> = foes.to_vec();
    duel.fray[0] = ours
        .into_iter()
        .filter(|&i| !fled && sees(i, &all))
        .collect();
    all = men.to_vec();
    if me.fair {
        all.push(me.i);
    }
    duel.fray[1] = theirs
        .into_iter()
        .filter(|&i| !fled && sees(i, &all))
        .collect();

    let mut near: Vec<(f32, usize)> = foes
        .iter()
        .map(|&i| (place(i).distance(me.at), i))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let first = near.first().copied().filter(|_| me.fair && !fled);
    let serves = folk.society.serves(folk.mind(me.i)).is_some();
    duel.prey = first
        .filter(|n| !duel.fights() && n.0 < super::duel::NEAR)
        .map(|n| n.1);
    let strikes = duel.answer.take() == Some(Answer::Strikes);
    if let Stage::Fight { .. } = duel.stage {
        let close = first.is_some_and(|n| n.0 < SPIES);
        watch.apart = if close { 0. } else { watch.apart + dt };
        if watch.apart > 4. || ailing.lies(me.i) || fled {
            duel.stage = Stage::Peace;
        }
    } else {
        duel.stage = Stage::Peace;
        if first.is_some_and(|n| n.0 < DRAWS && serves || strikes && n.0 < SPIES) {
            watch.apart = 0.;
            duel.breaks_out(None);
        }
    }
    band.roused.clear();
}

/// Whether it is over, and what comes of it.
fn ends(
    watch: &mut Watch,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    talk: &mut Talk,
    (duel, ailing): (&mut Duel, &mut ailing::Ailing),
    (men, foes): (&[usize], &[usize]),
    (me, here): (usize, Vec2),
    dt: f32,
) {
    let Some(front) = &mut watch.front else {
        return;
    };
    front.age += dt;
    let lang = folk.society.lang;
    let mine = folk.mind(me).clone();
    let felled = |f: &folk::Folk| f.society.serves(&mine).map_or(0, |s| s.felled);
    if front.age <= dt {
        front.felled = felled(folk);
    }
    let stands = !men.is_empty() || duel.fights();
    // Whoever has just come is not counted yet.
    let few = front.age > 1.
        && (foes.len() * 3 <= front.came || front.age > LONG && foes.len() < men.len() + 1);
    match front.step {
        Step::Marches | Step::Holds(_) if few => {
            front.step = Step::Runs(0.);
            let leads = men.first().copied();
            if let Some(i) = leads {
                let text = lang.pick(
                    "They are running! The gate held!",
                    "Mereka lari! Gerbang kita bertahan!",
                );
                duel.say(i, text, Cue::Smile);
            }
            let beaten = felled(folk).saturating_sub(front.felled);
            let town = front.town.clone();
            folk.society.settle_war(true);
            let mut text = match lang {
                Lang::En => format!("The town held against {town}"),
                Lang::Id => format!("Kota bertahan dari serangan {town}"),
            };
            let pay = (i64::from(beaten) * 6).min(folk.society.realm.treasury.max(0));
            if pay > 0 {
                let character = direct::actor(me);
                let amount = pay as u64;
                if needs::tries(engine, ResourceAction::Earn { character, amount }) {
                    folk.society.realm.treasury -= pay;
                    text = format!("{text}  +{pay} koin");
                }
            }
            info!("guard: {text}");
            talk.notice = Some((text, -5.));
        }
        Step::Marches if !stands => front.step = Step::Holds(0.),
        Step::Holds(_) if stands => front.step = Step::Marches,
        Step::Holds(t) if t > HOLDS => {
            front.step = Step::Runs(0.);
            let town = front.town.clone();
            folk.society.settle_war(false);
            let text = match lang {
                Lang::En => format!("{town} broke through and took half the treasury"),
                Lang::Id => format!("Pasukan {town} menerobos dan merampas separuh kas kota"),
            };
            info!("guard: {text}");
            talk.notice = Some((text, -5.));
        }
        Step::Holds(t) => front.step = Step::Holds(t + dt),
        Step::Runs(t) => {
            front.step = Step::Runs(t + dt);
            let camp = Vec2::new(scene_units(front.camp.x), scene_units(front.camp.z));
            let gone = |i: usize| {
                let at = spot(engine, i).unwrap_or(camp);
                at.distance(here) > 40. && (at.distance(camp) < 8. || t > 30.)
            };
            if t > 60. || foes.iter().all(|&i| gone(i)) {
                // Home, wherever that is.
                for (k, &i) in foes.iter().enumerate() {
                    let at = GroundPoint {
                        x: 9_000 + 20 * k as i32,
                        z: 9_000,
                    };
                    let who = direct::actor(i);
                    let _ = engine.relocate_debug(&who, at, &planet::bounds());
                }
                watch.front = None;
            }
            // Whoever of the town lies there comes round now.
            let faint = folk.society.rules.body.faint;
            if t <= dt {
                for i in 0..roster::len() {
                    let who = folk.mind(i).clone();
                    let ours = i == me || folk.society.serves(&who).is_some();
                    let lies = ailing.lies(i) && identity::alive(engine, &direct::actor(i));
                    if ours && lies && !ailing.dying(i) {
                        if let Some(p) = folk.society.get_mut(&who) {
                            p.body.vigour = p.body.vigour.max(faint + 0.12);
                        }
                        ailing.rouse(i, 2. + (i % 5) as f32);
                    }
                }
            }
        }
        Step::Marches => {}
    }
}

/// The player keeps watch at one of the posts, and is paid for it once a day.
fn stands_watch(
    watch: &mut Watch,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    talk: &mut Talk,
    (me, here): (usize, Vec2),
    dt: f32,
) {
    let who = folk.mind(me).clone();
    let today = folk.society.day;
    if watch.paid == today || folk.society.serves(&who).is_none() {
        return;
    }
    if watch.posts.iter().all(|p| p.0.distance(here) > POST) {
        return;
    }
    watch.stood += dt;
    if watch.stood < WATCH {
        return;
    }
    (watch.stood, watch.paid) = (0., today);
    let Some((pay, rises)) = folk.society.stood_watch(&who) else {
        return;
    };
    let (character, amount) = (direct::actor(me), pay.max(0) as u64);
    if amount > 0 {
        needs::tries(engine, ResourceAction::Earn { character, amount });
    }
    let lang = folk.society.lang;
    let mut text = lang
        .pick("Your watch is over", "Giliran jagamu selesai")
        .to_owned();
    text = format!("{text}  +{pay} koin");
    if let Some(grade) = rises {
        let name = grade.name(folk.society.era).get(lang);
        text = match lang {
            Lang::En => format!("{text}. You are a {name} now"),
            Lang::Id => format!("{text}. Kini kau {name}"),
        };
    }
    talk.notice = Some((text, -3.));
}

/// What they answer when the player wants to join them, or to leave.
pub(super) fn answer(folk: &mut folk::Folk, [me, npc]: [usize; 2], line: &str) -> Option<Spoken> {
    use chronicles_mind::army::{Joined, Wish, wish};
    let (who, them) = (folk.mind(me).clone(), folk.mind(npc).clone());
    let lang = folk.society.lang;
    let (reply, gesture) = match wish(line)? {
        Wish::Join => {
            let joined = folk.society.enlist(&them, &who);
            let gesture = match joined {
                Joined::Yes(_) | Joined::Already(_) => lang.pick("nods", "mengangguk"),
                _ => lang.pick("shakes their head", "menggeleng"),
            };
            (folk.society.joined_line(joined, lang), gesture)
        }
        Wish::Leave if folk.society.discharge(&who) => (
            lang.pick(
                "Then hand in your blade. The gate stays open to you.",
                "Kalau begitu serahkan pedangmu. Gerbang tetap terbuka untukmu.",
            )
            .to_owned(),
            lang.pick("nods slowly", "mengangguk pelan"),
        ),
        Wish::Leave => return None,
    };
    Some(Spoken {
        reading: None,
        reply,
        gesture: gesture.to_owned(),
        body: Vec::new(),
    })
}

/// Whoever hurts somebody before the eyes of a guard pays for it. It is the
/// law and not revenge: nobody draws a blade.
fn law(
    watch: &mut Watch,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    (talk, duel): (&mut Talk, &mut Duel),
    blade: &blade::Blade,
    (area, men): (&WalkArea, &[usize]),
    (me, here): (usize, Vec2),
    dt: f32,
) {
    let hit = blade
        .strike
        .filter(|s| s.who[0] == me && s.age > s.times.hit);
    let crime = hit.is_some_and(|s| !folk.society.outlaw(folk.mind(s.who[1])));
    let fresh = crime && !std::mem::replace(&mut watch.seen, crime);
    watch.seen = crime;
    if fresh && watch.warrant.is_none() {
        let far = |i: usize| spot(engine, i).map_or(f32::INFINITY, |p| p.distance(here));
        let victim = hit.map(|s| s.who[1]);
        let near = men.iter().copied().filter(|&i| Some(i) != victim);
        let near = near.min_by(|a, b| far(*a).total_cmp(&far(*b)));
        watch.warrant = near.filter(|&i| far(i) < SEES).map(|i| (i, 0.));
        if let Some((i, _)) = watch.warrant {
            let text = folk
                .society
                .lang
                .pick("Stop! Stay where you are!", "Berhenti! Diam di tempat!");
            duel.say(i, text, Cue::Angry);
            folk.take(engine, i);
            folk.duty.insert(i);
        }
    }
    let Some((i, age)) = watch.warrant else {
        return;
    };
    // The blow and what comes of it are over first.
    let waits = blade.strike.is_some() || talk.session.is_some();
    let age = if waits { age } else { age + dt };
    watch.warrant = Some((i, age));
    if !men.contains(&i) || age > 45. {
        watch.warrant = None;
        return;
    }
    let far = spot(engine, i).map_or(f32::INFINITY, |p| p.distance(here));
    if far > 2.4 {
        if (age / 0.6) as u32 != ((age - dt) / 0.6) as u32 {
            let way = spot(engine, i).map_or(Vec2::X, |p| (p - here).normalize_or(Vec2::X));
            sends(folk, engine, area, i, here + way * 1.7, (far > 6., false));
        }
        return;
    }
    if waits {
        return;
    }
    watch.warrant = None;
    let mine = direct::actor(me);
    let purse = engine.world().resources.balance(&mine).unwrap_or(0);
    let sum = purse.min(FINE.max(purse / 4));
    let pays = ResourceAction::Pay {
        from: mine,
        to: direct::actor(i),
        amount: sum,
    };
    let paid = sum > 0 && needs::tries(engine, pays);
    let who = folk.mind(me).clone();
    let out = folk.society.discharge(&who);
    let lang = folk.society.lang;
    let mut text = match (paid, lang) {
        (true, Lang::En) => {
            format!("Nobody draws a blade on people here. That is {sum} coins, by law.")
        }
        (true, Lang::Id) => {
            format!(
                "Tak seorang pun boleh melukai warga di sini. Dendanya {sum} koin, itu hukumnya."
            )
        }
        (false, Lang::En) => "Not a coin on you? Then everybody will hear what you did.".to_owned(),
        (false, Lang::Id) => {
            "Sekoin pun kau tak punya? Maka semua orang akan mendengar perbuatanmu.".to_owned()
        }
    };
    if out {
        text = format!(
            "{text} {}",
            lang.pick(
                "And you are no longer one of us.",
                "Dan kau bukan lagi bagian dari kami."
            )
        );
    }
    talk.notice = Some((format!("{}: \"{text}\"", roster::name(i)), -4.));
    duel.say(i, text, Cue::Determined);
}

#[cfg(test)]
mod tests;
