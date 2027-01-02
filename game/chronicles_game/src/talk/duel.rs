//! A fight with swords, which is another thing than a killing.
//!
//! Whoever fights is always in one act (`chronicles_motion::sword`): on
//! guard, in a cut or a thrust, with the blade up to ward one off, or thrown
//! back. At the moment an edge arrives it is decided what it meets: nothing,
//! the other blade, or somebody. A blade that is raised in time throws the
//! other one back, and whoever is thrown back stands open.
//!
//! The rules are the same for the player and for bandits. `bandits` decides
//! whether there is a fight at all; before it comes to that they ask for
//! money. There are no last words here.
use super::bandits::Band;
use super::blade::{self, Blade, Cut};
use super::style::unit;
use super::voice::Cry;
use super::*;
use crate::soundscape::timber_audio::TimberSfx;
use chronicles_core::harvest::stall::Ware;
use chronicles_mind::body::{Cause, Site};
use chronicles_mind::hire::Calling;
use chronicles_mind::society::Witnesses;
use chronicles_motion::act::Act;
use chronicles_motion::ail::Place;
use chronicles_motion::sword;
use std::collections::BTreeMap;

pub(crate) mod board;
pub(crate) mod steel;

/// Metres at which an edge and a point still reach somebody.
const REACHES: [f32; 2] = [2.05, 2.30];
/// Seconds after it is up in which a blade throws the other one back. Later
/// it only holds a cut off, and a thrust goes past it.
const THROWS: [f32; 2] = [0.62, 0.42];
/// Metres within which one may turn on a bandit.
pub(super) const NEAR: f32 = 5.5;
/// How deep they cut into the player, into bandits, and into those
/// who fight for and against the town: an edge, a point.
const DEPTH: [[f32; 2]; 3] = [[0.14, 0.19], [0.46, 0.58], [0.24, 0.32]];
/// Of those who keep the watch so many are only knocked down for a while.
const LUCKY: f32 = 0.6;
/// How deep a blow goes into the armour of a king.
const LEADERS: f32 = 0.35;
/// Metres from which one still hears what somebody shouts in a fight.
const HEARD: f32 = 26.;
/// How far one looks for somebody of the other side, and how much nearer
/// another one has to be before one turns to them.
pub(crate) const LOOKS: f32 = 14.;
const TURNS: f32 = 1.2;
/// Of a life so much is left when a bandit goes down.
const FALLS: f32 = 30.;

/// Somebody with a sword.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fencer {
    pub act: Act,
    pub age: f32,
    /// How many acts there have been.
    pub turn: u32,
    /// How quickly everything goes for them: 1 is the player.
    pub pace: f32,
    /// Whom they have before them.
    pub foe: Option<usize>,
    /// What comes next.
    next: Option<Act>,
    /// The blade stays up.
    pub held: bool,
    /// This one has arrived, whatever it met.
    landed: bool,
    /// Seconds until they think of an attack again.
    wait: f32,
    /// The attack they have seen, and when they mean to answer it.
    sees: Option<(u32, f32)>,
    over: bool,
}

/// What an edge meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meets {
    Air,
    /// The other blade, which throws it back.
    Ward,
    /// The other blade, which only just holds it off.
    Blade,
    /// Another cut, on its way.
    Cut,
    Body,
}

fn attacks(act: Act) -> bool {
    sword::times(act).is_some()
}

impl Fencer {
    pub fn draws(pace: f32) -> Self {
        Self {
            act: Act::DrawSword,
            age: 0.,
            turn: 1,
            pace,
            foe: None,
            next: None,
            held: false,
            landed: false,
            wait: 0.9,
            sees: None,
            over: false,
        }
    }

    /// Whether the sword is in the hand and not at the hip.
    pub fn drawn(&self) -> bool {
        match self.act {
            Act::DrawSword => self.age >= sword::GRIPS,
            Act::Sheathe => self.age < sword::DRAWN - sword::GRIPS,
            _ => true,
        }
    }

    fn begin(&mut self, act: Act) {
        (self.act, self.age, self.landed) = (act, 0., false);
        self.turn = self.turn.wrapping_add(1);
    }

    /// Seconds to the end of what they do.
    fn ends(&self) -> f32 {
        if let Some([_, ends]) = sword::times(self.act) {
            return ends;
        }
        match self.act {
            Act::Parry if self.held => 2.2,
            Act::Parry => 0.34,
            Act::Deflect => 0.55,
            Act::Rebound => 0.88,
            Act::Reel => 0.80,
            Act::DrawSword | Act::Sheathe => sword::DRAWN,
            _ => f32::INFINITY,
        }
    }

    /// Whether what they do lets them go over into `act` already.
    fn can(&self, act: Act) -> bool {
        let wards = act == Act::Parry;
        match self.act {
            Act::Guard => true,
            Act::Parry => !wards && self.age > 0.10,
            // The best moment there is to strike back.
            Act::Deflect => self.age > 0.17,
            Act::Reel => self.age > if wards { 0.42 } else { 0.58 },
            Act::Rebound => self.age > if wards { 0.50 } else { 0.72 },
            now => match sword::times(now) {
                // One may think better of it at first, and go on from the end.
                Some([hit, _]) => wards && self.age < hit - 0.16 || self.age > hit + 0.17,
                None => false,
            },
        }
    }

    /// They mean to do it: now, or as soon as they can.
    pub fn wants(&mut self, act: Act) {
        if self.can(act) {
            self.begin(act);
            self.next = None;
        } else if self.act != act || attacks(act) {
            self.next = Some(act);
        }
    }

    /// A cut from the side the blade is on.
    pub fn cuts(&mut self) {
        let after = self.next.unwrap_or(self.act);
        self.wants(if after == Act::Slash {
            Act::Backslash
        } else {
            Act::Slash
        });
    }

    fn goes(&mut self, dt: f32) {
        self.age += dt * self.pace;
        self.wait -= dt;
        if let Some(next) = self.next.filter(|n| self.can(*n)) {
            self.next = None;
            // Nobody wards off what has long been over.
            if next != Act::Parry || self.held {
                self.begin(next);
            }
        }
        if self.age >= self.ends() {
            if self.act == Act::Sheathe {
                (self.over, self.age) = (true, sword::DRAWN);
            } else {
                self.begin(Act::Guard);
            }
        }
    }

    /// Whether an attack arrives now. Said once.
    fn arrives(&mut self) -> bool {
        let there = sword::times(self.act).is_some_and(|[hit, _]| self.age >= hit);
        there && !std::mem::replace(&mut self.landed, true)
    }

    /// Whether an attack of theirs is still on its way.
    fn comes(&self) -> bool {
        sword::times(self.act).is_some_and(|[hit, _]| self.age < hit)
    }
}

/// What the attack of one meets who has the other `gap` metres away. `aims`
/// and `sees` are how much each of the two is turned to the other: 1 is
/// straight at them, 0 is with the shoulder.
fn meets(act: Act, gap: f32, aims: f32, other: Option<&Fencer>, sees: f32) -> Meets {
    let point = usize::from(act == Act::Thrust);
    if gap > REACHES[point] || aims < 0.45 {
        return Meets::Air;
    }
    let Some(o) = other.filter(|o| o.drawn() && sees > 0.2) else {
        return Meets::Body;
    };
    match o.act {
        Act::Parry if o.age < 0.055 => Meets::Body,
        Act::Parry if o.age < THROWS[point] => Meets::Ward,
        Act::Parry if point == 0 => Meets::Blade,
        Act::Deflect if o.age < 0.30 => Meets::Blade,
        a if point == 0 && a != Act::Thrust => match sword::times(a) {
            Some([hit, _]) if (o.age - hit).abs() < 0.09 => Meets::Cut,
            _ => Meets::Body,
        },
        _ => Meets::Body,
    }
}

/// How far things have gone between the player and the bandits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Stage {
    #[default]
    Peace,
    /// One of them comes over, the hand on the hip.
    Comes {
        who: usize,
        age: f32,
    },
    /// They have asked for money and wait for an answer.
    Asks {
        who: usize,
        sum: u64,
        age: f32,
    },
    Fight {
        age: f32,
    },
}

/// What the player answers to that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Pays,
    Threatens,
    Strikes,
    /// They want to know how it came to this.
    Wonders,
}

/// Something somebody shouts or says.
pub(super) struct Line {
    pub who: usize,
    pub text: String,
    pub cue: Cue,
    pub cry: Option<Cry>,
    pub wait: f32,
}

/// Where two blades have met, for the sparks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clash {
    pub at: Vec3,
    pub age: f32,
    pub hard: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Duel {
    pub stage: Stage,
    fencers: BTreeMap<usize, Fencer>,
    pub(super) answer: Option<Answer>,
    /// What they have said to it.
    pub(super) asked: String,
    /// They have told how it came to this.
    pub(super) heard: bool,
    /// How likely a threat is to work now.
    pub(super) chance: f32,
    pub(super) lines: Vec<Line>,
    pub(crate) clash: Option<Clash>,
    /// A bandit near enough to turn on, in peace.
    pub(super) prey: Option<usize>,
    /// The player raises their voice, for so many seconds.
    pub(super) shouts: Option<f32>,
    tick: Option<u64>,
    /// Who fights for the town and who against it ([`super::guard`]).
    pub(super) fray: [std::collections::BTreeSet<usize>; 2],
    /// Who of them may strike: those who are not one too many.
    leads: std::collections::BTreeSet<usize>,
    /// The player goes about with the sword in the hand.
    pub(crate) out: bool,
    /// For the films: the player fences like the best of them.
    pub(super) alone: bool,
}

impl Duel {
    pub(crate) fn fencer(&self, i: usize) -> Option<&Fencer> {
        self.fencers.get(&i)
    }

    pub(crate) fn fights(&self) -> bool {
        matches!(self.stage, Stage::Fight { .. })
    }

    /// Whether somebody has come against the town.
    pub(super) fn at_war(&self) -> bool {
        !self.fray[1].is_empty()
    }

    pub(crate) fn leads(&self, i: usize) -> bool {
        self.leads.contains(&i)
    }

    /// Whom somebody has before them, in a fight or just before one.
    pub(crate) fn against(&self, me: usize) -> Option<usize> {
        match self.stage {
            Stage::Asks { who, .. } => Some(who),
            Stage::Fight { .. } => self.fencer(me)?.foe,
            _ => None,
        }
    }

    /// Whether the mouse and the keys for it belong to the sword.
    fn has_hands(&self) -> bool {
        self.stage != Stage::Peace || self.prey.is_some() || self.out
    }

    pub(super) fn say(&mut self, who: usize, text: impl Into<String>, cue: Cue) {
        self.lines.push(Line {
            who,
            text: text.into(),
            cue,
            cry: None,
            wait: 0.,
        });
    }

    pub(super) fn cry(&mut self, who: usize, cry: Cry, cue: Cue, wait: f32) {
        self.lines.push(Line {
            who,
            text: cry.words().to_owned(),
            cue,
            cry: Some(cry),
            wait,
        });
    }

    /// It comes to blows.
    pub(super) fn breaks_out(&mut self, leader: Option<usize>) {
        if self.fights() {
            return;
        }
        self.stage = Stage::Fight { age: 0. };
        self.answer = None;
        if let Some(who) = leader {
            self.cry(who, Cry::War, Cue::Angry, 0.15);
        }
    }

    /// What somebody does with the sword now, as the body wants to know it.
    pub(super) fn doing(&self, i: usize, own: u64) -> Option<chronicles_motion::person::Doing> {
        let f = self.fencers.get(&i)?;
        Some(chronicles_motion::person::Doing {
            act: f.act,
            own,
            seed: 0x7377_6f72 ^ u64::from(f.turn),
            strength: 1.,
            age: f.age,
            turn: 0x7377_0000 ^ f.turn,
        })
    }
}

/// Whether somebody has a sword of their own, or one that was lent to them
/// for as long as they fight for others.
pub(crate) fn owns(folk: &folk::Folk, engine: &SimulationEngine, i: usize, me: usize) -> bool {
    // What was taken from others or by them, first of all.
    if let Some(sword) = folk.gear.sword(&direct::actor(i)) {
        return sword.is_some();
    }
    let mind = folk.mind(i);
    let sent = || {
        let open = folk.society.board.open.as_ref();
        i == me && open.is_some_and(|c| c.calling == Calling::Hunter)
    };
    folk.society.serves(mind).is_some()
        || sent()
        || engine.world().wares(&direct::actor(i), Ware::Sword) > 0
}

/// `1` draws the sword and puts it away again. The mouse cuts and thrusts, `F` wards off, and a number answers whoever
/// asks for money. While there is a fight they mean nothing else.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn read(
    mut duel: ResMut<Duel>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
    cards: Query<(&Interaction, &board::Card)>,
    buttons: Query<&Interaction>,
    talk: Res<Talk>,
    editor: Option<Res<studio::Editor>>,
    (control, player): (Option<Res<direct::Control>>, Option<Res<market::Player>>),
    cinema: Option<Res<cinema::Cinema>>,
    session: Option<Res<SimulationSession>>,
    (folk, shop, bag, blade): (
        Option<Res<folk::Folk>>,
        Option<Res<build::bazaar::Bazaar>>,
        Option<Res<inventory::Inventory>>,
        Res<Blade>,
    ),
) {
    let (Some(control), Some(player), Some(session)) = (control, player, session) else {
        return;
    };
    let duel = &mut *duel;
    let owns = folk.is_some_and(|f| owns(&f, &session.0, player.index, player.index));
    if !owns || control.rides.is_some() || control.lies {
        // In the saddle both hands are on the reins.
        duel.out = false;
    }
    if shop.is_some_and(|s| s.shop.is_some())
        || bag.is_some_and(|b| b.busy())
        || blade.menu.is_some()
    {
        return;
    }
    let asked = matches!(duel.stage, Stage::Asks { .. });
    if owns
        && !asked
        && control.rides.is_none()
        && talk.session.is_none()
        && keys.just_pressed(KeyCode::Digit1)
    {
        keys.clear_just_pressed(KeyCode::Digit1);
        duel.out = !duel.out;
    }
    if !duel.has_hands()
        || talk.session.is_some()
        || editor.is_some_and(|e| e.open)
        || session.0.is_paused()
        || control.lies
        || control.aim.is_some()
    {
        return;
    }
    let mut answer = None;
    if let Stage::Asks { .. } = duel.stage {
        for (key, a) in [
            (KeyCode::Digit1, Answer::Pays),
            (KeyCode::Digit2, Answer::Threatens),
            (KeyCode::Digit3, Answer::Strikes),
            (KeyCode::Digit4, Answer::Wonders),
        ] {
            if keys.just_pressed(key) {
                answer = Some(a);
            }
            keys.reset(key);
        }
        for (how, card) in &cards {
            if *how == Interaction::Pressed {
                answer = Some(card.0);
            }
        }
    }
    let over = buttons.iter().any(|b| *b != Interaction::None);
    // The first click after `Esc` only takes the mouse back.
    let loose = cinema.is_some_and(|c| c.loose() && !films());
    let (mut cuts, mut thrusts) = (false, false);
    if let Some(mut mouse) = mouse.filter(|_| !over && !loose) {
        cuts = mouse.just_pressed(MouseButton::Left);
        thrusts = mouse.just_pressed(MouseButton::Right);
        if cuts {
            mouse.clear_just_pressed(MouseButton::Left);
        }
        if thrusts {
            mouse.clear_just_pressed(MouseButton::Right);
        }
    }
    let wards = keys.just_pressed(KeyCode::KeyF);
    let held = keys.pressed(KeyCode::KeyF);
    keys.clear_just_pressed(KeyCode::KeyF);
    if !duel.fights() {
        if (cuts || thrusts) && (duel.stage != Stage::Peace || duel.prey.is_some()) {
            answer = Some(Answer::Strikes);
        }
        if answer.is_some() {
            duel.answer = answer;
        }
        if answer != Some(Answer::Strikes) && !duel.out {
            return;
        }
    }
    let me = player.index;
    let f = duel.fencers.entry(me).or_insert_with(|| Fencer::draws(1.));
    f.held = held;
    if cuts {
        f.cuts();
    }
    if thrusts {
        f.wants(Act::Thrust);
    }
    if wards {
        f.wants(Act::Parry);
    }
}

/// Where somebody is and which way they face, as they are drawn.
#[derive(Clone, Copy)]
struct Stands {
    at: Vec3,
    faces: Vec3,
    chest: Vec3,
    tip: Vec3,
}

impl Stands {
    fn of(pose: &figure::Pose) -> Self {
        Self {
            at: pose.at(),
            faces: pose.turned() * Vec3::Z,
            chest: pose.joint(chronicles_motion::bone::CHEST),
            tip: pose.sword().transform_point(Vec3::Y * 0.55),
        }
    }
}

/// Goes on with the fight, once `bandits` has settled whether there is one.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn tend(
    mut duel: ResMut<Duel>,
    band: Res<Band>,
    mut blade: ResMut<Blade>,
    mut folk: ResMut<folk::Folk>,
    mut ailing: ResMut<ailing::Ailing>,
    mut control: ResMut<direct::Control>,
    session: Res<SimulationSession>,
    (player, cast): (Res<market::Player>, Res<figure::Cast>),
    sound: Option<Res<soundscape::Sound>>,
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    time: Res<Time>,
) {
    let engine = &session.0;
    let duel = &mut *duel;
    let tick = engine.tick();
    if duel.tick.is_some_and(|t| tick < t || tick > t + 600) {
        // Another world has been loaded.
        *duel = Duel {
            alone: duel.alone,
            ..default()
        };
    }
    duel.tick = Some(tick);
    if engine.is_paused() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    if let Some(c) = &mut duel.clash {
        c.age += dt;
    }
    duel.clash = duel.clash.filter(|c| c.age < 0.7);
    duel.shouts = duel.shouts.map(|t| t + dt).filter(|t| *t < 1.8);
    if duel.fencers.is_empty() && !duel.fights() && duel.fray.iter().all(|s| s.is_empty()) && !duel.out {
        return;
    }
    let me = player.index;
    // The town watch owns duel.fray. Add the player's volunteers only to
    // this exchange, so they never become guards or pursue a civilian.
    let mut fray = duel.fray.clone();
    if !folk.company.is_empty() && (duel.fights() || duel.at_war()) {
        super::recruit::defend(&mut fray, &folk, engine, me, &ailing, &band, duel.fights());
    }
    let frays = fray.iter().any(|s| !s.is_empty());
    let mut stands: BTreeMap<usize, Stands> = BTreeMap::new();
    for (resident, pose) in &poses {
        if let Some(i) = roster::index_of(&resident.0)
            && (i == me
                || band.roused.contains(&i)
                || duel.fencers.contains_key(&i)
                || fray.iter().any(|s| s.contains(&i)))
        {
            stands.insert(i, Stands::of(pose));
        }
    }
    // Whoever goes about with a blade in the hand may hit anybody.
    if let Some(at) = stands.get(&me).map(|s| s.at).filter(|_| duel.out) {
        for (resident, pose) in &poses {
            let near = pose.at().distance_squared(at) < 9.;
            if let Some(i) = roster::index_of(&resident.0).filter(|_| near) {
                stands.entry(i).or_insert_with(|| Stands::of(pose));
            }
        }
    }
    let ear = stands.get(&me).map_or(Vec3::ZERO, |s| s.at);
    let play = |what: TimberSfx, at: Vec3, loud: f32, key: u64| {
        let Some(sound) = sound.as_deref() else {
            return;
        };
        let gain = loud / (1. + (at.distance(ear) / 7.).powi(2));
        let pitch = 0.92 + 0.16 * unit(tick, key, what as u64);
        let own = (unit(tick, key, 77) * 7.99) as u8;
        sound.trigger_timber(what, own, gain, 0., pitch);
    };

    let up = |ailing: &ailing::Ailing, i: usize| {
        identity::alive(engine, &direct::actor(i)) && !ailing.lies(i)
    };
    let mut armed: Vec<usize> = Vec::new();
    if duel.fights() {
        armed.extend(band.roused.iter().copied().filter(|&i| up(&ailing, i)));
        armed.extend(Some(me).filter(|&i| up(&ailing, i)));
    }
    if duel.out && !armed.contains(&me) && up(&ailing, me) {
        armed.push(me);
    }
    armed.extend(fray.iter().flatten().copied().filter(|&i| up(&ailing, i)));
    // Swords come out, and go back when it is over.
    for &i in &armed {
        let tough = folk.society.get(folk.mind(i)).map_or(0.5, |p| p.stoic());
        let pace = if i == me { 1. } else { 0.80 + 0.10 * tough };
        let arm = folk.gear.sword(&direct::actor(i)).flatten();
        let pace = pace * arm.unwrap_or_default().quick();
        let f = duel.fencers.entry(i).or_insert_with(|| Fencer::draws(pace));
        if f.act == Act::Sheathe {
            f.begin(Act::DrawSword);
        }
    }
    duel.fencers.retain(|i, f| up(&ailing, *i) && !f.over);
    for (&i, f) in &mut duel.fencers {
        let before = f.turn;
        let fresh = f.age == 0. && f.turn == 1;
        f.goes(dt);
        if !armed.contains(&i) {
            if folk.follower(i).is_some() {
                f.foe = None;
            }
            if f.act == Act::Guard {
                f.begin(Act::Sheathe);
            }
        }
        let at = stands.get(&i).map_or(ear, |s| s.chest);
        if fresh || f.turn != before && f.act == Act::DrawSword {
            play(TimberSfx::SwordDraw, at, 0.42, i as u64);
        }
    }

    // Whom everybody has before them.
    let foes: Vec<usize> = armed
        .iter()
        .copied()
        .filter(|&i| i != me && !fray[0].contains(&i))
        .collect();
    let gap = |i: usize, o: usize| {
        let both = stands.get(&i).zip(stands.get(&o));
        both.map_or(f32::INFINITY, |(a, b)| a.at.xz().distance(b.at.xz()))
    };
    let far = |i: usize| gap(i, me);
    let first = foes
        .iter()
        .copied()
        .min_by(|a, b| far(*a).total_cmp(&far(*b)));
    if let Some(f) = duel.fencers.get_mut(&me) {
        // One does not turn from one to the other at every step.
        let kept = f.foe.filter(|i| foes.contains(i));
        f.foe = match (kept, first) {
            (Some(k), Some(n)) if far(n) + 0.7 < far(k) && !attacks(f.act) => Some(n),
            (Some(k), _) => Some(k),
            (None, n) => n,
        };
    }
    if duel.alone {
        let theirs = band.leader.map(|l| l.0);
        let other = theirs.and_then(|i| duel.fencers.get(&i)).copied();
        if let (Some(i), Some(f)) = (theirs, duel.fencers.get_mut(&me)) {
            f.foe = Some(i);
            fences(f, other.as_ref(), (me, far(i), true, 1.4), tick);
        }
    }
    let mine = duel.fencers.get(&me).copied();
    for &i in foes.iter().filter(|i| !fray[1].contains(i)) {
        let bold = folk.society.get(folk.mind(i)).map_or(0.5, |p| p.stoic());
        let gap = far(i);
        let leads = band.leader.is_some_and(|l| l.0 == i);
        let Some(f) = duel.fencers.get_mut(&i) else {
            continue;
        };
        f.foe = Some(me);
        let swings = f.turn;
        fences(f, mine.as_ref(), (i, gap, leads, bold), tick);
        if f.turn != swings && attacks(f.act) && unit(tick, i as u64, 41) < 0.4 {
            duel.cry(i, Cry::War, Cue::Angry, 0.);
        }
    }

    if frays {
        // The town on one side, and whoever is against it on the other.
        let mine = duel.fights().then_some(me);
        let ours: Vec<usize> = armed
            .iter()
            .copied()
            .filter(|&i| fray[0].contains(&i) || Some(i) == mine)
            .collect();
        for &i in armed.iter().filter(|&&i| i != me) {
            let others = match (fray[0].contains(&i), fray[1].contains(&i)) {
                (true, _) => &foes,
                (_, true) => &ours,
                _ => continue,
            };
            let kept = duel.fencers.get(&i).and_then(|f| f.foe);
            let near = |o: &usize| gap(i, *o) - if kept == Some(*o) { TURNS } else { 0. };
            let next = others
                .iter()
                .copied()
                .filter(|&o| gap(i, o) < LOOKS)
                .min_by(|a, b| near(a).total_cmp(&near(b)));
            if let Some(f) = duel.fencers.get_mut(&i) {
                f.foe = next;
            }
        }
        // Two at most fall upon one, and one upon the player: whoever is
        // nearest.
        let mut on: BTreeMap<usize, Vec<(f32, usize)>> = BTreeMap::new();
        for (&i, f) in duel.fencers.iter().filter(|f| *f.0 != me) {
            if let Some(o) = f.foe.filter(|_| fray.iter().any(|s| s.contains(&i))) {
                on.entry(o).or_default().push((gap(i, o), i));
            }
        }
        duel.leads.clear();
        for (o, mut all) in on {
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let most = if o == me { 1 } else { 2 };
            duel.leads.extend(all.iter().take(most).map(|a| a.1));
        }
        for &i in fray.iter().flatten() {
            let Some(o) = duel.fencers.get(&i).and_then(|f| f.foe) else {
                continue;
            };
            let other = duel.fencers.get(&o).copied();
            let bold = folk.society.get(folk.mind(i)).map_or(0.5, |p| p.stoic());
            let leads = duel.leads.contains(&i);
            let Some(f) = duel.fencers.get_mut(&i) else {
                continue;
            };
            let swings = f.turn;
            fences(f, other.as_ref(), (i, gap(i, o), leads, bold), tick);
            let shouts = f.turn != swings && attacks(f.act) && far(i) < HEARD;
            if shouts && unit(tick, i as u64, 41) < 0.12 {
                duel.cry(i, Cry::War, Cue::Angry, 0.);
            }
        }
    }

    // What arrives now, and what it meets.
    let mut swings = Vec::new();
    let mut hits = Vec::new();
    for (&i, f) in &mut duel.fencers {
        let goes = sword::times(f.act).map(|[hit, _]| hit - 0.17);
        let was = f.age - dt * f.pace;
        if goes.is_some_and(|g| was < g && f.age >= g) {
            swings.push(i);
        }
        if f.arrives() {
            hits.push((i, f.foe, f.act));
        }
    }
    for i in swings {
        let at = stands.get(&i).map_or(ear, |s| s.tip);
        play(TimberSfx::SwordSwing, at, 0.55, i as u64);
    }
    for (by, of, act) in hits {
        // Without a foe the blade meets whoever stands before it.
        let bystander = || {
            let a = stands.get(&me)?;
            stands
                .iter()
                .filter(|(i, b)| {
                    let to = (b.at - a.at).with_y(0.);
                    **i != me && folk.follower(**i).is_none() && to.length() < 1.9 && a.faces.dot(to.normalize_or_zero()) > 0.6
                })
                .min_by(|x, y| x.1.at.distance(a.at).total_cmp(&y.1.at.distance(a.at)))
                .map(|(i, _)| *i)
        };
        let of = of.or(first.filter(|_| by == me));
        let of = of.or_else(|| if by == me && duel.out { bystander() } else { None });
        let Some(of) = of.filter(|&of| up(&ailing, of)) else {
            continue;
        };
        let (Some(a), Some(b)) = (stands.get(&by).copied(), stands.get(&of).copied()) else {
            continue;
        };
        let to = (b.at - a.at).with_y(0.);
        let way = to.normalize_or(Vec3::Z);
        let arm = folk.gear.sword(&direct::actor(by)).flatten();
        let arm = arm.unwrap_or_default();
        let what = meets(
            act,
            to.length() - arm.reach(),
            a.faces.dot(way),
            duel.fencers.get(&of),
            b.faces.dot(-way),
        );
        let key = (by * 64 + of) as u64;
        info!("duel: {} {act:?} meets {what:?}", roster::name(by));
        let between = a.chest.lerp(b.chest, 0.52) + Vec3::Y * 0.06;
        match what {
            Meets::Air => continue,
            Meets::Ward | Meets::Blade | Meets::Cut => {
                let hard = if what == Meets::Blade { 0.6 } else { 1. };
                play(TimberSfx::SwordClash, between, 0.45 + 0.35 * hard, key);
                duel.clash = Some(Clash {
                    at: between,
                    age: 0.,
                    hard,
                });
                if [by, of].contains(&me) {
                    // A jolt one feels in the hand, and less than a wound.
                    blade.jars(0.35 * hard);
                }
                let throws = |f: &mut Fencer, act: Act| {
                    f.begin(act);
                    f.next = None;
                };
                if let Some(f) = duel.fencers.get_mut(&of) {
                    let back = what == Meets::Cut;
                    throws(f, if back { Act::Rebound } else { Act::Deflect });
                    if what == Meets::Ward {
                        // It is their turn now.
                        f.wait = f.wait.min(0.12);
                    }
                }
                if what != Meets::Blade
                    && let Some(f) = duel.fencers.get_mut(&by)
                {
                    throws(f, Act::Rebound);
                    f.wait = f.wait.max(0.9);
                }
            }
            Meets::Body => {
                play(TimberSfx::SwordFlesh, b.chest, 0.85, key);
                if let Some(f) = duel.fencers.get_mut(&of) {
                    f.begin(Act::Reel);
                    f.next = None;
                }
                let place = place(act, unit(tick, key, 3));
                // The ranks of both sides are armoured alike, which [`DEPTH`]
                // knows of. What the player wears is only what they took.
                let ids = [by, of].map(direct::actor);
                let looks = cast.profiles.get(&ids[1]).copied();
                let looks = looks.filter(|_| by == me);
                let mut deep = folk.gear.blow([&ids[0], &ids[1]], looks, (act, place));
                // Whoever leads a side wears the best there is.
                let leads = {
                    let who = folk.mind(of);
                    let c = folk.society.foreign.campaign.as_ref();
                    c.is_some_and(|c| c.king.as_ref() == Some(who))
                        || c.is_some() && folk.society.warlord().as_ref() == Some(who)
                };
                if leads {
                    deep *= LEADERS;
                }
                folk.gear.wears_out([&ids[0], &ids[1]], 1.);
                let lawful = fray[1].contains(&by) && of == me;
                let left = wound(
                    &mut folk,
                    &mut blade,
                    [by, of],
                    (act, place, deep),
                    (me, lawful),
                );
                if by == me {
                    let who = folk.mind(me).clone();
                    let calm = !fray.iter().any(|s| s.contains(&of));
                    folk.wrongs(&who, of, false);
                    if calm && !folk.society.outlaw(folk.mind(of)) {
                        // They run, and so does whoever saw it.
                        blade.sees(of, 0.);
                        for i in (0..roster::len()).filter(|&i| i != me && i != of) {
                            let far = spot(engine, i).zip(spot(engine, of));
                            let far = far.map_or(99., |(a, b)| a.distance(b));
                            if far < 14. && up(&ailing, i) && folk.society.serves(folk.mind(i)).is_none()
                            {
                                blade.sees(i, 0.3 + unit(i as u64, 0x5ee, tick));
                            }
                        }
                    }
                }
                blade.jars(if of == me { 0.9 } else { 0.55 });
                info!(
                    "duel: {} hits {} ({act:?}, {place:?}) from {:.2} m, {left:.0} left",
                    roster::name(by),
                    roster::name(of),
                    to.length()
                );
                let tough = folk.society.get(folk.mind(of)).map_or(0.5, |p| p.stoic());
                let mut dies = of != me && left < FALLS;
                // Whoever leads a side is worth more alive.
                let spared = fray[0].contains(&of) && unit(tick, key, 9) < LUCKY;
                if dies && (leads || spared) {
                    // They are knocked down, and get up when it is over.
                    dies = false;
                    let faint = folk.society.rules.body.faint;
                    let who = folk.mind(of).clone();
                    if let Some(p) = folk.society.get_mut(&who) {
                        p.body.vigour = p.body.vigour.min(faint - 0.04).max(0.06);
                    }
                }
                let cry = if tough > 0.62 && !dies {
                    Cry::Grunt
                } else {
                    Cry::Scream
                };
                if far(of) < HEARD {
                    duel.cry(of, cry, Cue::Pain, 0.);
                }
                if dies {
                    ailing.dooms(
                        of,
                        ailing::Mortal {
                            place,
                            by,
                            stands: 0.35,
                            lives: 1.1 + unit(tick, key, 5),
                        },
                    );
                }
            }
        }
    }
    if let Stage::Fight { age } = &mut duel.stage {
        *age += dt;
        // With a blade before them nobody walks as if they were alone.
        control.pace *= match duel.fencers.get(&me).map(|f| f.act) {
            Some(Act::Reel | Act::Rebound) => 0.25,
            Some(Act::Parry | Act::Deflect) => 0.45,
            Some(a) if attacks(a) => 0.55,
            _ => 0.80,
        };
    }
}

/// Where a cut and a thrust land. Never on an arm: the hand that holds the
/// sword would go to the wound.
fn place(act: Act, draw: f32) -> Place {
    let all = match act {
        Act::Thrust => [Place::Belly, Place::Chest, Place::Belly],
        Act::Slash => [Place::Chest, Place::Belly, Place::Leg(1)],
        _ => [Place::Belly, Place::Chest, Place::Leg(0)],
    };
    all[((draw * 3.) as usize).min(2)]
}

/// Somebody is hit. Returns how much of their life is left, up to 100.
fn wound(
    folk: &mut folk::Folk,
    blade: &mut Blade,
    [by, of]: [usize; 2],
    (act, place, much): (Act, Place, f32),
    // The player, and whether the law stands behind the blow.
    (me, lawful): (usize, bool),
) -> f32 {
    let who = folk.mind(of).clone();
    let point = usize::from(act == Act::Thrust);
    let deep = match (of == me, by == me) {
        (true, _) => DEPTH[0][point],
        (_, true) => DEPTH[1][point],
        _ => DEPTH[2][point],
    } * much;
    let deep = deep.min(0.95);
    let site = blade::site(place);
    // Nobody of the town is hurt by it, so nobody holds it against them.
    let war = folk.society.outlaw(&who) || folk.society.foe(folk.mind(by));
    let doer = (!war && !lawful).then(|| folk.mind(by).clone());
    let near = Witnesses::Nearby;
    folk.society
        .hurt(&who, site, deep, Cause::Blade, doer.as_ref(), near);
    debug_assert!(!matches!(site, Site::LeftArm | Site::RightArm));
    blade.cut(
        of,
        Cut {
            place,
            age: 0.,
            out: Some(0.),
            inward: false,
        },
    );
    folk.society
        .get(&who)
        .map_or(0., |p| 100. * p.body.vigour.clamp(0., 1.))
}

/// What a bandit does next: wards off what they see coming, if they are
/// quick enough, and strikes when it is their turn.
fn fences(
    f: &mut Fencer,
    mine: Option<&Fencer>,
    (i, gap, leads, bold): (usize, f32, bool, f32),
    tick: u64,
) {
    let turn = u64::from(f.turn);
    let roll = |k: u64| unit(tick ^ (i as u64) << 40, turn, k);
    let threat = mine.filter(|m| m.comes() && m.foe == Some(i) && gap < REACHES[1]);
    let bold_wait = (1.3 - 0.6 * bold).max(0.2);
    if let Some(m) = threat {
        if f.sees.is_none_or(|s| s.0 != m.turn) {
            let hit = sword::times(m.act).map_or(0., |t| t[0]);
            let quick = roll(1) < 0.24 + 0.36 * bold;
            // So early that the blade is up in time.
            let when = hit - 0.13 - 0.10 * roll(2);
            f.sees = Some((m.turn, if quick { when } else { f32::INFINITY }));
        }
        if f.sees.is_some_and(|s| m.age >= s.1) && f.can(Act::Parry) {
            f.held = true;
            f.begin(Act::Parry);
            f.sees = Some((m.turn, f32::INFINITY));
        }
    } else if f.act == Act::Parry && f.age > 0.3 {
        f.held = false;
    }
    let ready = f.act == Act::Guard || f.act == Act::Deflect && f.age > 0.2;
    if ready && leads && threat.is_none() && f.wait <= 0. && gap < REACHES[0] - 0.05 {
        // Somebody who stands open is not given time.
        let open = mine.is_some_and(|m| matches!(m.act, Act::Rebound | Act::Reel));
        let act = match roll(3) {
            r if r < 0.40 => Act::Slash,
            r if r < 0.68 => Act::Backslash,
            _ => Act::Thrust,
        };
        f.begin(act);
        f.wait = if open {
            0.9
        } else {
            1.5 + 1.7 * roll(4) * bold_wait
        };
        if roll(5) < 0.20 + 0.25 * bold {
            f.next = Some(if act == Act::Slash {
                Act::Backslash
            } else {
                Act::Slash
            });
        }
    }
}

#[cfg(test)]
mod tests;
