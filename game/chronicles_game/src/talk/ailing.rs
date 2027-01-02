//! What a hurt or an ill body does to somebody by itself, from one moment to
//! the next.
//!
//! The mind keeps the account of wounds, illness and strength
//! (`chronicles_mind::body`), and `chronicles_motion` knows how somebody
//! coughs, falls and gets up. This is the director between the two: when the
//! next cough comes, when the legs give way, how long they lie there, who
//! comes running, and when they open their eyes again.
//!
//! Only a rescuer can move somebody who has fainted. Somebody near who
//! has a heart for them goes over and kneels down beside them, and they come
//! to sooner. The player can do the same, and when it is the player who lies
//! there, somebody does it for them. Both of them remember it.
//!
//! The dead lie where they fell until the day is over.
//!
//! A save keeps the injury, the rescue window and world positions.
//! Poses and assignments are rebuilt on load.
mod rescue;
use super::style::unit;
use super::*;
use chronicles_mind::body::{Ailment, Cause, Condition, FallState, Site};
use chronicles_mind::{Society, society::Witnesses};
use chronicles_motion::ail::{Fit, Place};
use chronicles_motion::breath::Cough;
use chronicles_motion::down::{Down, ROUND};
use rescue::{Dispatch, Transport};

/// Seconds from one cough to the next, for the worst cough and the least.
const COUGHS: [f32; 2] = [3.5, 14.];
/// A cough lighter than this one is not worth a fit.
const LEAST: f32 = 0.08;
/// Seconds after the last push until they have their breath back.
const CATCHES: f32 = 1.5;
/// Seconds somebody lies there whom nobody helps, and the player, who has to
/// watch it.
const LIES: [f32; 2] = [15., 38.];
const WAITS: [f32; 2] = [9., 12.];
/// In world seconds, the longest ordinary unattended faint, for everyone.
pub(crate) const RESCUE_WINDOW: f32 = LIES[1];
/// How much further round than they would somebody falls for want of room.
const TURNS: [f32; 7] = [0., 0.55, -0.55, 0.9, -0.9, ROUND, -ROUND];
/// Seconds on their feet before the legs of somebody too weak give way again.
const STANDS: [f32; 2] = [100., 220.];
/// Metres from which people come to help, and those who love them.
const HEARS: f32 = 26.;
const KNOWS: f32 = 60.;
/// Seconds before anybody sets out to somebody who has fallen.
const SEES: f32 = 0.9;
/// How near, in metres, a helper gets to the place beside them.
const THERE: f32 = 0.15;
/// Seconds a helper is on the way at most.
const COMES: f32 = 50.;
/// Seconds beside them until they come to, and a last one until they stir.
const TENDS: f32 = 5.6;
const WAKES: f32 = 0.9;
/// Metres within which the player notices somebody falling.
const NOTICED: f32 = 14.;
/// Ticks of the world by which nothing but a load moves it on at once.
const LEAP: u64 = 600;
/// Frames in which the world's place goes after somebody who got up.
const SETTLES: u8 = 6;

fn between([from, to]: [f32; 2], t: f32) -> f32 {
    from + (to - from) * t
}

/// A wound nobody gets over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mortal {
    pub place: Place,
    /// Who did it.
    pub by: usize,
    /// Seconds they still keep on their feet.
    pub stands: f32,
    /// Seconds they live once they lie there.
    pub lives: f32,
}

/// How it stands with one resident.
#[derive(Clone, Debug, Default)]
struct Case {
    now: Condition,
    fit: Option<Fit>,
    /// Seconds until the next cough, and how many there have been.
    calm: f32,
    fits: u64,
    /// The place in their words the last one belonged to.
    mark: u64,
    down: Option<Down>,
    /// The age of the fall at which they come to.
    until: f32,
    falls: u64,
    /// Seconds the legs hold.
    holds: f32,
    /// Whether they were alive when they were looked at last.
    lived: Option<bool>,
    settles: u8,
    searched: Option<u64>,
    // Try a different volunteer next tick if a wall blocked this one.
    blocked: Option<(usize, f32)>,
    mortal: Option<Mortal>,
}

/// What has just happened to somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum News {
    Falls,
    /// The last of the blood that one can live without.
    Ends,
    Dies,
    /// Has opened their eyes.
    Stirs,
    Stands,
}

impl Case {
    fn draw(&self, seed: u64, part: u64) -> f32 {
        unit(seed ^ 0xa11, part, self.falls << 20 | self.fits)
    }

    /// Coughs when the time has come, or where the words have left room for
    /// it (`said`: how hard, since when, and which place that was).
    fn coughs(&mut self, seed: u64, said: Option<(f32, f32, u64)>, speaks: bool, dt: f32) {
        if let Some(fit) = &mut self.fit {
            fit.age += dt;
            if fit.age > fit.cough.ends() + CATCHES {
                self.fit = None;
            }
        }
        if self.down.is_some() {
            self.fit = None;
            return;
        }
        if let Some((strength, age, key)) = said.filter(|s| s.2 != self.mark) {
            self.mark = key;
            // One that is over when the words go on.
            let room = 0.6 + strength;
            let far = |c: &Cough| (c.ends() - room).abs();
            let fits = (0..16).map(|n| Cough {
                seed: seed ^ key.rotate_left(17) ^ n,
                strength,
            });
            if let Some(cough) = fits.min_by(|a, b| far(a).total_cmp(&far(b))) {
                self.fit = Some(Fit { cough, age });
                self.calm = self.gap(seed) + cough.ends();
            }
        }
        if self.now.cough < LEAST {
            self.calm = self.calm.max(2.);
            return;
        }
        self.calm -= dt;
        if speaks {
            self.calm = self.calm.max(0.8);
        }
        if self.calm <= 0. && self.fit.is_none() {
            self.fits += 1;
            let hard = 0.35 + 0.65 * self.now.cough.min(1.);
            let cough = Cough {
                seed: style::mix(seed ^ self.fits),
                strength: hard * between([0.75, 1.1], self.draw(seed, 1)),
            };
            self.fit = Some(Fit { cough, age: 0. });
            self.calm = self.gap(seed) + cough.ends();
        }
    }

    fn gap(&self, seed: u64) -> f32 {
        let mild = 1. - self.now.cough.clamp(0., 1.);
        between(COUGHS, mild) * between([0.6, 1.4], self.draw(seed, 2))
    }

    fn falls(&mut self, seed: u64, gone: bool, lies: [f32; 2], room: impl Fn(&Down) -> usize) {
        self.falls += 1;
        self.blocked = None;
        self.searched = None;
        self.fit = None;
        // Not into a wall or a bed, if there is another way to fall. As it
        // comes if there is room, and else round to where some is.
        let (falls, wound) = (self.falls.rotate_left(32), self.mortal.map(|m| m.place));
        let ways = TURNS.into_iter().flat_map(|round| {
            (0..8_u64).map(move |n| Down {
                seed: style::mix(seed ^ falls ^ n),
                round,
                gone,
                wound,
                ..default()
            })
        });
        let ways = ways.map(|d| (room(&d), d));
        let best = ways.reduce(|a, b| if b.0 > a.0 { b } else { a });
        let down = best.map_or(Down::default(), |b| b.1);
        self.until = down.lands() + between(lies, self.draw(seed, 3));
        self.down = Some(down);
    }

    /// Goes on by `dt`. `firm` is whether they stand on ground they may fall
    /// on, and nobody holds them, and `room` how much of it is free where
    /// they would lie.
    fn goes(
        &mut self,
        seed: u64,
        (alive, firm): (bool, bool),
        lies: [f32; 2],
        room: impl Fn(&Down) -> usize,
        dt: f32,
    ) -> Option<News> {
        if let Some(d) = &mut self.down {
            d.age += dt;
            if let Some(dead) = &mut d.dead {
                *dead += dt;
            }
            if let Some(up) = &mut d.up {
                *up += dt;
            }
            if d.over() {
                self.down = None;
                self.settles = SETTLES;
                self.holds = between(STANDS, self.draw(seed, 4));
                return Some(News::Stands);
            }
        }
        match (self.lived, alive) {
            (None, false) => {
                // They have lain there since before anybody looked.
                let seed = style::mix(seed);
                self.down = Some(Down {
                    seed,
                    age: 3600.,
                    gone: true,
                    ..default()
                });
                self.lived = Some(false);
            }
            (Some(true), false) => match &mut self.down {
                // On the way up they get to their feet first.
                Some(d) if d.up.is_some() => {}
                Some(d) => {
                    (d.gone, self.lived) = (true, Some(false));
                    d.dead = d.wound.map(|_| 0.);
                    return Some(News::Dies);
                }
                None => {
                    self.falls(seed, true, lies, room);
                    self.lived = Some(false);
                    return Some(News::Dies);
                }
            },
            (_, true) => self.lived = Some(true),
            (Some(false), false) => {}
        }
        if let Some(d) = &mut self.down {
            if let Some(m) = self.mortal {
                let out = !d.gone && d.age > d.lands() + m.lives;
                return out.then_some(News::Ends);
            }
            if !d.gone
                && d.lies()
                && !self.now.freezing
                && !self.now.fall.critical()
                && d.age > self.until
            {
                d.up = Some(0.);
                return Some(News::Stirs);
            }
            return None;
        }
        if let Some(m) = &mut self.mortal {
            m.stands -= dt;
            // In water, or in somebody's arms, a little longer.
            if m.stands <= 0. && (firm || m.stands < -6.) && alive {
                self.falls(seed, false, lies, room);
                return Some(News::Falls);
            }
            return None;
        }
        self.holds -= dt;
        if self.now.faint
            && (self.holds <= 0. || self.now.freezing || self.now.fall != FallState::Clear)
            && firm
            && alive
        {
            self.falls(seed, false, lies, room);
            return Some(News::Falls);
        }
        None
    }
}

/// Somebody who looks after one who lies there.
#[derive(Clone, Copy, Debug)]
struct Help {
    by: usize,
    of: usize,
    /// Where they go down beside them.
    goal: GroundPoint,
    /// Seconds they have been on the way.
    walked: f32,
    /// Seconds since they got there.
    beside: Option<f32>,
    /// It has done its good.
    done: bool,
    transport: Option<Transport>,
}

/// How it stands with everybody's body, for the scene and for whoever has to
/// know that somebody lies there.
#[derive(Resource, Clone, Default)]
pub(crate) struct Ailing {
    cases: Vec<Case>,
    help: Vec<Help>,
    tick: Option<u64>,
}

impl Ailing {
    fn case(&self, i: usize) -> Option<&Case> {
        self.cases.get(i)
    }

    fn ensure(&mut self, count: usize) {
        if self.cases.len() < count {
            self.cases.resize_with(count, Case::default);
        }
    }

    /// Whoever has fainted comes round in so many seconds at the latest.
    pub(super) fn rouse(&mut self, i: usize, within: f32) {
        if let Some(c) = self.cases.get_mut(i)
            && let Some(d) = c.down.filter(|_| c.mortal.is_none())
        {
            c.until = c.until.min(d.age + within);
        }
    }

    /// Whether `i` has fallen and is not on their feet yet, or is dead.
    pub fn lies(&self, i: usize) -> bool {
        self.case(i).is_some_and(|c| c.down.is_some())
    }

    pub fn down(&self, i: usize) -> Option<Down> {
        self.case(i)?.down
    }

    pub fn condition(&self, i: usize) -> &Condition {
        static HEALTHY: std::sync::OnceLock<Condition> = std::sync::OnceLock::new();
        self.case(i)
            .map_or_else(|| HEALTHY.get_or_init(Condition::default), |c| &c.now)
    }

    pub fn cough(&self, i: usize) -> Option<Fit> {
        self.case(i).and_then(|c| c.fit)
    }

    /// Whom `i` looks after, once they are there.
    pub fn tends(&self, i: usize) -> Option<usize> {
        let mut all = self.help.iter();
        all.find(|h| h.beside.is_some() && h.kneels(i))
            .map(|h| h.of)
    }

    /// Who is at the side of `i`.
    pub fn beside(&self, i: usize) -> Option<usize> {
        let mut all = self.help.iter();
        all.find(|h| h.of == i && h.beside.is_some()).map(|h| h.by)
    }

    /// To whom `i` is on the way, or whom they look after.
    pub fn comes_to(&self, i: usize) -> Option<usize> {
        self.help
            .iter()
            .find(|h| h.by == i && h.transport.is_none())
            .map(|h| h.of)
    }

    /// Whether `i` is on the way to somebody who has fallen, or with them.
    pub fn helps(&self, i: usize) -> bool {
        self.help
            .iter()
            .any(|h| h.by == i || h.transport.is_some_and(|t| t.healer == i))
    }

    /// Whether nothing else may have `i` just now.
    pub fn busy(&self, i: usize) -> bool {
        self.lies(i) || self.helps(i) || self.dying(i)
    }

    /// Somebody has got a wound they will not get over.
    pub(super) fn dooms(&mut self, i: usize, mortal: Mortal) {
        self.ensure(i + 1);
        self.help.retain(|h| h.by != i);
        self.cases[i].mortal.get_or_insert(mortal);
    }

    /// Whether `i` has such a wound.
    pub fn dying(&self, i: usize) -> bool {
        self.case(i).is_some_and(|c| c.mortal.is_some())
    }

    /// Whether the player could look after `i`, who lies in reach.
    pub fn needs(&self, i: usize) -> bool {
        let lies = |d: Down| !d.gone && d.up.is_none();
        self.case(i).is_some_and(|c| c.down.is_some_and(lies))
            && self.beside(i).is_none()
            && !self.dying(i)
    }

    /// Somebody kneels down beside `of`.
    pub fn kneel(&mut self, by: usize, of: usize) {
        self.help.retain(|h| h.by != by && h.of != of);
        self.help.push(Help {
            by,
            of,
            goal: GroundPoint { x: 0, z: 0 },
            walked: 0.,
            beside: Some(0.),
            done: false,
            transport: None,
        });
    }

    /// How dark it is before the eyes of `i`, 0 to 1. Whoever has somebody
    /// kneeling at their side makes out a shape through it.
    pub fn dark(&self, i: usize) -> f32 {
        let Some(d) = self.case(i).and_then(|c| c.down) else {
            return 0.;
        };
        if d.gone {
            return 0.25 * (1. - d.awake());
        }
        let blink = if d.up.is_some() { 0.6 * d.lids() } else { 0. };
        let beside = self.help.iter().find(|h| h.of == i).and_then(|h| h.beside);
        let deep = 0.97 - 0.13 * beside.map_or(0., |t| (t / 3.).clamp(0., 1.));
        (deep * (1. - d.awake())).max(blink)
    }

    /// For the debug panel.
    pub fn describe(&self) -> Vec<String> {
        let all = self
            .cases
            .iter()
            .enumerate()
            .filter(|(_, c)| c.now.suffers() || c.down.is_some());
        all.map(|(i, c)| {
            let n = &c.now;
            let place = n.site.map_or("-", |s| s.name().get(Lang::En));
            let down = c.down.map_or(String::new(), |d| {
                format!("  lies {:.1}/{:.1} s up {:?} gone {}", d.age, c.until, d.up, d.gone)
            });
            let by = self.help.iter().find(|h| h.of == i).map_or(String::new(), |h| {
                format!("  helped by {} {:?}", roster::name(h.by), h.beside)
            });
            format!(
                "{}  pain {:.2} {place}  cough {:.2}  fever {:.2}  weak {:.2}  shock {:.2}  pale {:.2}  worn {:.2}{down}{by}",
                roster::name(i), n.pain, n.cough, n.fever, n.weak, n.shock, n.pale, n.worn
            )
        })
        .collect()
    }
}

/// How much `by` has a heart for `of`: 0 is a stranger they would still help,
/// `None` somebody they would let lie.
fn heart(folk: &folk::Folk, by: usize, of: usize) -> Option<f32> {
    let society = &folk.society;
    let (a, b) = (society.get(folk.mind(by))?, society.get(folk.mind(of))?);
    let same = a.household == b.household;
    let Some(bond) = a.bonds.get(&b.id) else {
        return (a.traits.agreeableness > 0.25).then_some(if same { 0.5 } else { 0. });
    };
    let against = bond.resentment.max(0.8 * bond.fear) - 0.6 * a.traits.agreeableness;
    if against > 0.25 && !same {
        return None;
    }
    let near = bond.closeness().max(bond.affection).max(bond.attraction);
    Some((near + if same { 0.4 } else { 0. }).clamp(0., 1.))
}

pub(super) fn reachable(
    control: &direct::Control,
    engine: &SimulationEngine,
    by: usize,
    of: usize,
) -> bool {
    let Some(area) = control.shared_floor(by, of) else {
        return false;
    };
    place(engine, by)
        .zip(place(engine, of))
        .is_some_and(|(a, b)| rescue::in_reach(area, a, b))
}

pub(super) fn alive(engine: &SimulationEngine, i: usize) -> bool {
    roster::with_active(|r| {
        r.entries
            .get(i)
            .is_some_and(|e| identity::alive(engine, &e.id))
    })
}

fn place(engine: &SimulationEngine, i: usize) -> Option<GroundPoint> {
    roster::with_active(|r| {
        Some(
            engine
                .world()
                .spatial_state(&r.entries.get(i)?.id)?
                .position(),
        )
    })
}

/// Sees to everybody who suffers, before the world goes on.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn tend(
    mut ailing: ResMut<Ailing>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    mut control: ResMut<direct::Control>,
    (player, editor): (Res<market::Player>, Res<studio::Editor>),
    (mut together, chats): (ResMut<Together>, Res<chat::Chats>),
    cast: Res<figure::Cast>,
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut scratch: Local<(Stands, Vec<Quat>)>,
) {
    let engine = &mut session.0;
    let (ailing, folk) = (&mut *ailing, &mut *folk);
    let tick = engine.tick();
    if ailing.tick.is_some_and(|t| tick < t || tick > t + LEAP) {
        *ailing = Ailing::default();
    }
    ailing.tick = Some(tick);
    let me = player.index;
    let count = roster::len();
    ailing.ensure(count);
    let (stands, turned) = &mut *scratch;
    stands.clear();
    stands.resize(count, None);
    turned.resize(count, Quat::IDENTITY);
    for (resident, pose) in &poses {
        if let Some(i) = roster::index_of(&resident.0)
            && i < count
        {
            stands[i] = Some((pose.passed().min(0.1), stage::Stand::of(pose)));
            turned[i] = pose.turned();
        }
    }
    let far = |a: usize, b: usize| {
        let both = stands[a].zip(stands[b]);
        both.map_or(f32::INFINITY, |((_, a), (_, b))| {
            (a.at - b.at).with_y(0.).length()
        })
    };

    for i in 0..count {
        let Some((dt, at)) = stands[i].map(|(dt, s)| (dt, s.at)) else {
            continue;
        };
        let (seed, alive) = roster::with_active(|r| {
            let id = &r.entries[i].id;
            (
                cast.profiles.get(id).map_or(i as u64, |p| p.seed),
                identity::alive(engine, id),
            )
        });
        let case = &mut ailing.cases[i];
        case.now = folk.condition(i);
        let words = talk.session.as_ref().filter(|s| s.partner == i);
        let words = words.or_else(|| chats.side(i).map(|(s, _)| s));
        let said = words.and_then(|s| s.nod).filter(|n| n.0 == Cue::Cough);
        let speaks = words.is_some_and(|s| s.speaking_line().is_some());
        case.coughs(seed, said.map(|(_, k, age, key)| (k, age, key)), speaks, dt);

        let held = matches!(
            together.role(i),
            Some(together::Role::Bears | together::Role::Borne)
        );
        let firm = !editor.open
            && !held
            && !control.afloat(at.x, at.z)
            && !control.walker(i).is_some_and(|a| a.falling());
        let lies = if i == me { WAITS } else { LIES };
        let room = |d: &Down| {
            let way = turned[i] * d.along().extend(0.).xzy();
            let open = |far: &&f32| together::footing(Some(&control), at + way * **far);
            [-0.85, -0.45, 0.4, 0.8].iter().filter(open).count()
        };
        let dt = if engine.is_paused() { 0. } else { dt };
        let news = case.goes(seed, (alive, firm), lies, room, dt);
        if news == Some(News::Stirs) && case.now.fall != FallState::Clear {
            let who = folk.mind(i).clone();
            folk.society.wake_from_fall(&who);
            folk.mirror(engine, i);
        }
        if let Some(d) = &mut case.down
            && d.gone
            && d.wound.is_none()
            && d.age >= 3600.
        {
            // They were killed before this was loaded.
            d.wound = blade::scar(folk, i);
        }
        if news == Some(News::Ends)
            && let Some(m) = case.mortal
        {
            blade::dies(folk, engine, m.by, i);
        }
        if matches!(news, Some(News::Falls | News::Dies)) {
            let name = roster::name(i);
            let bled = case.mortal.is_some();
            info!("body: {name} {}", if alive { "falls" } else { "dies" });
            // Nobody goes on talking to somebody who lies there.
            if let Some(s) = talk.session.as_mut().filter(|s| i == me || s.partner == i) {
                s.leaving = true;
            }
            // Whoever falls in a fight falls without a word about it.
            let fought = folk.bound(i) && case.now.fall == FallState::Clear;
            if i != me && !fought && far(i, me) < NOTICED {
                let what = if alive && bled {
                    "roboh bersimbah darah"
                } else if alive && case.now.fall.critical() {
                    "kritis setelah terjatuh"
                } else if alive && case.now.fracture > 0. {
                    "pingsan karena patah tulang kaki"
                } else if alive && case.now.freezing {
                    "pingsan karena hipotermia"
                } else if alive {
                    "jatuh pingsan"
                } else {
                    "mengembuskan napas terakhir"
                };
                talk.notice = Some((format!("{name} {what}"), -1.));
            }
        }
        let case = &mut ailing.cases[i];
        let taken = case.down.is_some() || case.mortal.is_some();
        if taken && alive && i != me && !folk.along(i) {
            folk.take(engine, i);
        }
        if case.down.is_none() && case.settles > 0 {
            // They got up a step away from where they stood.
            case.settles -= 1;
            if case.settles < SETTLES - 1 {
                together::follow(engine, &control, i, at);
            }
        }
        match (news, ailing.beside(i)) {
            (Some(News::Stirs), Some(by)) if i == me && by != me => {
                let who = roster::name(by);
                talk.notice = Some((format!("Kamu siuman. {who} ada di sampingmu"), -2.5));
            }
            (Some(News::Stirs), Some(by)) if by == me => {
                talk.notice = Some((format!("{} siuman", roster::name(i)), 0.));
            }
            _ => {}
        }
    }

    let slow = f64::from(ailing.cases[me].now.slow());
    control.lies = ailing.lies(me) || ailing.condition(me).fall != FallState::Clear;
    control.wind.fracture = ailing.condition(me).fracture > 0.;
    let load = roster::with_active(|r| {
        f64::from(
            folk.gear
                .rack(&r.entries[me].id)
                .map_or(1., gear::Rack::pace),
        )
    });
    control.pace *= if control.lies {
        0.
    } else {
        (1. - 0.55 * slow) * load
    };
    if editor.open || engine.is_paused() {
        return;
    }
    helpers(
        ailing,
        &mut talk,
        folk,
        engine,
        &control,
        (&mut together, &chats),
        me,
        stands,
    );
}

type Stands = Vec<Option<(f32, stage::Stand)>>;

/// Where somebody who comes from `from` goes down beside the one who lies
/// there: on the side they come from, if there is room.
fn beside(c: &direct::Control, them: &stage::Stand, from: GroundPoint) -> Option<GroundPoint> {
    let from = c.local(from).extend(0.).xzy();
    let sides = [from, them.across(from)].map(|p| c.point(them.beside(p, stage::KNEELS)));
    sides.into_iter().find(|p| c.area.open(*p))
}

/// Who comes to somebody who has fallen, and what they do for them.
#[allow(clippy::too_many_arguments)] // The parts of the world it moves
fn helpers(
    ailing: &mut Ailing,
    talk: &mut Talk,
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    control: &direct::Control,
    (together, chats): (&mut Together, &chat::Chats),
    me: usize,
    stands: &Stands,
) {
    let area = &control.area;
    let walks = control.direction.x != 0 || control.direction.z != 0;
    let mut help = std::mem::take(&mut ailing.help);
    help.retain_mut(|h| {
        let Some((dt, _)) = stands.get(h.by).copied().flatten() else {
            h.cancel(folk, engine, control, together);
            return false;
        };
        let Some(d) = ailing.down(h.of).filter(|d| !d.gone) else {
            h.cancel(folk, engine, control, together);
            return false;
        };
        if ailing.lies(h.by) || !alive(engine, h.by) || !alive(engine, h.of) {
            h.cancel(folk, engine, control, together);
            return false;
        }
        let case = &mut ailing.cases[h.of];
        let injury = case.now.fall != FallState::Clear;
        if injury && (h.transport.is_some() || (!h.done && h.beside.is_some())) {
            case.until = case.until.max(d.age + WAKES);
        }
        if h.transport.is_some() {
            let mut dispatch = Dispatch {
                folk,
                engine,
                control,
                together,
                chats,
                talk,
                me,
            };
            if !dispatch.travel(h, dt) {
                h.cancel(folk, engine, control, together);
                case.until = d.age + WAKES;
                h.transport = None;
            }
            return true;
        }
        let Some(at) = place(engine, h.by) else {
            return false;
        };
        let Some(beside) = &mut h.beside else {
            h.walked += dt;
            if h.by == me || !folk.seeking(h.by) || h.walked > COMES || d.up.is_some_and(|t| t > 4.)
            {
                h.cancel(folk, engine, control, together);
                return false;
            }
            if hail::metres(at, h.goal) < THERE {
                folk.take(engine, h.by);
                h.beside = Some(0.);
            }
            return true;
        };
        *beside += dt;
        if h.by == me && walks && *beside > 0.4 {
            return false;
        }
        if h.by != me && !folk.along(h.by) {
            folk.take(engine, h.by);
        }
        if !h.done && *beside > TENDS {
            if injury && !reachable(control, engine, h.by, h.of) {
                return false;
            }
            h.done = true;
            let (by, of) = (folk.mind(h.by).clone(), folk.mind(h.of).clone());
            if folk.society.tend(&by, &of) {
                folk.mirror(engine, h.of);
                if injury && case.now.fracture > 0. && h.by != me {
                    let mut dispatch = Dispatch {
                        folk,
                        engine,
                        control,
                        together,
                        chats,
                        talk,
                        me,
                    };
                    if dispatch.start(h, at) {
                        return true;
                    }
                }
            }
            case.until = case.until.min(d.age + WAKES);
        }
        // They see them on their feet.
        true
    });
    ailing.help = help;

    for (of, them) in stands.iter().enumerate() {
        let lies = |d: Down| !d.gone && d.up.is_none() && d.age > d.lands() + SEES;
        let Some(down) = ailing.cases[of].down.filter(|d| lies(*d)) else {
            continue;
        };
        if ailing.dying(of) || ailing.help.iter().any(|h| h.of == of) {
            continue;
        }
        // Scan for volunteers at most once per world tick per patient.
        let upstairs = control.upstairs(of);
        if ailing.cases[of].searched.replace(engine.tick()) == Some(engine.tick()) {
            continue;
        }
        let Some(to) = place(engine, of) else {
            continue;
        };
        let injury = ailing.condition(of).fall != FallState::Clear;
        let blocked = ailing.cases[of]
            .blocked
            .filter(|(_, until)| *until > down.age);
        let available = |i| folk.free(i) || injury && rescue::companion(folk, i);
        let same_floor = |i| {
            if upstairs {
                reachable(control, engine, i, of)
            } else {
                !control.upstairs(i)
            }
        };
        let able = |i: &usize| {
            let i = *i;
            let own = talk.session.as_ref().is_some_and(|s| s.partner == i);
            i != of
                && i != me
                && !own
                && blocked.is_none_or(|(failed, _)| i != failed)
                && same_floor(i)
                && stands[i].is_some()
                && !folk.minor(i)
                && !ailing.condition(i).faint
                && (!injury || ailing.condition(i).fracture == 0.)
                && !ailing.busy(i)
                && !together.busy(i)
                && !chats.holds(i)
                && available(i)
                && alive(engine, i)
        };
        let comes = (0..roster::len()).filter(able).filter_map(|i| {
            let far = hail::metres(place(engine, i)?, to);
            if far >= KNOWS {
                return None;
            }
            let near = if injury && rescue::companion(folk, i) {
                1.
            } else {
                heart(folk, i, of)?
            };
            (far < between([HEARS, KNOWS], near)).then_some((i, near - 0.02 * far))
        });
        let Some((by, _)) = comes.max_by(|a, b| a.1.total_cmp(&b.1)) else {
            continue;
        };
        let Some(from) = place(engine, by) else {
            continue;
        };
        let Some((_, them)) = them else {
            continue;
        };
        // Upstairs aid is given in place, using the actual floor's
        // obstacles. Ground routes cannot be used to climb between rooms.
        let goal = if upstairs {
            from
        } else {
            beside(control, them, from)
                .filter(|p| rescue::in_reach(area, *p, to))
                .unwrap_or_else(|| hail::beside(area, to, from))
        };
        let here = hail::metres(from, goal) < THERE;
        let sent = if !upstairs && !rescue::in_reach(area, goal, to) {
            false
        } else if here {
            folk.take(engine, by);
            true
        } else if injury {
            // A fall can be fatal. Only commit a helper if the ground
            // route is open. Keep the route and the old patrol together.
            folk.bolt(engine, area, by, goal)
        } else {
            let over = [them.at, them.eyes].map(|p| control.point(p));
            folk.seek_past(engine, area, by, goal, over)
        };
        if sent {
            if !injury {
                folk.hasten(by);
            }
            let name = roster::name;
            info!("body: {} goes to help {}", name(by), name(of));
            if of == me && !here && talk.notice.is_none() {
                talk.notice = Some((format!("{} berlari ke arahmu", name(by)), -1.));
            }
            ailing.help.push(Help {
                by,
                of,
                goal,
                walked: 0.,
                beside: here.then_some(0.),
                done: false,
                transport: None,
            });
        } else {
            ailing.cases[of].blocked = Some((by, down.age + TENDS));
        }
    }
}

/// Debug words about somebody's body, in either language. None when they are
/// about something else.
pub(super) fn order(society: &mut Society, who: &CharacterId, words: &[&str]) -> Option<String> {
    let (first, rest) = words.split_first()?;
    let number = rest.iter().find_map(|w| w.parse::<f32>().ok());
    let share = (number.unwrap_or(60.) / 100.).clamp(0., 1.);
    // Whatever of a name is told decides, or the first of them.
    let told = |name: &dyn Fn(usize) -> String, n: usize| {
        let named = |i: &usize| {
            let name = name(*i);
            rest.iter()
                .filter(|w| w.parse::<f32>().is_err())
                .all(|w| name.contains(*w))
        };
        (0..n).find(named)
    };
    let done = match *first {
        "luka" | "hurt" => {
            let site = told(&|i| both(Site::ALL[i].name()), Site::ALL.len())?;
            society.hurt(
                who,
                Site::ALL[site],
                share,
                Cause::Blow,
                None,
                Witnesses::Nobody,
            );
            format!(
                "hurt: {}, {share:.2} deep",
                Site::ALL[site].name().get(Lang::En)
            )
        }
        "sakit" | "ill" => {
            let kind = told(&|i| both(Ailment::ALL[i].name()), Ailment::ALL.len())?;
            let kind = Ailment::ALL[kind];
            society.sicken(who, kind, share);
            // As far as it is going to go, now and not in some days.
            if let Some(ill) = society.get_mut(who).and_then(|p| p.body.illness.as_mut()) {
                ill.level = ill.peak;
            }
            format!("ill with {}, {share:.2}", kind.name().get(Lang::En))
        }
        "pingsan" | "faint" => {
            society.get_mut(who)?.body.vigour = 0.18;
            "too weak to stand".to_owned()
        }
        "takut" | "shock" => {
            society.get_mut(who)?.body.shock = share;
            format!("shocked, {share:.2}")
        }
        "berat" | "weight" => {
            let to = (number? / 100.).clamp(-1., 1.);
            let body = &mut society.get_mut(who)?.body;
            (body.weight, body.build) = (to, to);
            format!("weight {to:+.2}")
        }
        "usia" | "age" => {
            let years = number?.clamp(18., 100.) as i64;
            let today = society.date;
            society.get_mut(who)?.birth = GameDate {
                year: today.year - years,
                ..today
            };
            format!("{years} years old")
        }
        "sembuh" | "heal" => {
            society.heal(who);
            "well again".to_owned()
        }
        _ => return None,
    };
    let name = society.name_of(who);
    Some(format!("{name}: {done}"))
}

fn both(name: chronicles_mind::lang::Bi) -> String {
    format!("{} {}", name.get(Lang::En), name.get(Lang::Id)).to_lowercase()
}

#[cfg(test)]
mod tests;
