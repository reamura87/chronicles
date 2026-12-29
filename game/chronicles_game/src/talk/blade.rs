//! A knife, and what comes of it.
//!
//! The player chooses somebody within reach and where to stab them (`Y`, then
//! a number). `chronicles_motion::together` moves both bodies, and this is
//! the director of it: when the blade goes in the mind hears of the wound,
//! whoever saw it runs, and the blood begins to flow (`blood`). A wound in
//! the chest, the belly or the back is one nobody gets over. They stay on
//! their feet for a moment with both hands on it, go down, and die there with
//! their eyes open. An arm or a leg does not kill at once, but the second
//! wound does.
//!
//! How somebody takes it is their own: anger, tears, fear, a plea, or
//! clenched teeth, after who they are and what the other one was to them.
//!
//! Only blood is shown, and nothing of what lies under the skin. Nothing here
//! enters a save but the wounds and the death the mind knows of.
use super::ailing::{Ailing, Mortal};
use super::style::unit;
use super::*;
use chronicles_mind::body::{Cause, Site};
use chronicles_mind::{person::Person, society::Witnesses};
use chronicles_motion::ail::Place;
use chronicles_motion::together::{Common, Deed, Thrust};
use std::f32::consts::TAU;

pub(super) mod panic;

/// How near somebody has to be for it, and how near they have to stay while
/// the player still chooses, in metres.
const REACHES: f32 = 2.2;
const STAYS: f32 = 3.0;
/// Metres within which somebody sees it, and seconds they run from it.
const SEES: f32 = 15.;
const RUNS: f32 = 24.;
/// Seconds the player is beside themselves after a killing.
pub(crate) const HAUNTS: f32 = 34.;

/// Where one can be stabbed, and what it is called on the screen.
pub(super) const PLACES: [(Place, &str); 7] = [
    (Place::Chest, "Dada"),
    (Place::Belly, "Perut"),
    (Place::Back, "Punggung"),
    (Place::Arm(0), "Lengan kanan"),
    (Place::Arm(1), "Lengan kiri"),
    (Place::Leg(0), "Paha kanan"),
    (Place::Leg(1), "Paha kiri"),
];

pub(super) fn site(place: Place) -> Site {
    Place::ALL
        .iter()
        .position(|p| *p == place)
        .map_or(Site::Belly, |i| Site::ALL[i])
}

/// How deep it goes, and how much of a life it costs: at 1 all of it.
fn depth(place: Place) -> (f32, f32) {
    match place {
        Place::Head | Place::Chest => (0.95, 1.),
        Place::Belly => (0.85, 1.),
        Place::Back => (0.90, 1.),
        Place::Arm(_) => (0.45, 0.55),
        Place::Leg(_) => (0.55, 0.60),
    }
}

/// A wound that bleeds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
    pub place: Place,
    /// Seconds since the blade went in, and since it came out again.
    pub age: f32,
    pub out: Option<f32>,
    /// Whether blood comes from their mouth too.
    pub inward: bool,
}

impl Cut {
    /// How fast it bleeds, 0 to 1: held back by the blade, a gush when that
    /// comes out, then by and by less.
    pub fn flow(&self, alive: bool) -> f32 {
        let Some(t) = self.out else {
            return 0.16 * (self.age / 0.3).min(1.);
        };
        let deep = if self.inward { 1. } else { 0.55 };
        let gush = 0.55 * (-t / 1.4).exp();
        // The heart pushes it out, as long as it beats.
        let beat = if alive {
            0.75 + 0.35 * (TAU * 1.7 * t).sin().max(0.)
        } else {
            0.55
        };
        let ebbs = (-t / if self.inward { 26. } else { 11. }).exp();
        (deep * (gush + 0.45 * ebbs * beat)).min(1.)
    }
}

/// How somebody takes it, one feeling after another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Temper {
    pub first: Cue,
    pub then: Cue,
    pub seed: u64,
}

impl Temper {
    fn of(p: &Person, by: &CharacterId, seed: u64) -> Self {
        let t = &p.traits;
        let tough = p.stoic();
        let (love, sore, fear) = p.bonds.get(by).map_or((0., 0., 0.), |b| {
            (
                b.affection.max(b.attraction).clamp(0., 1.),
                b.resentment.max(-b.affection).clamp(0., 1.),
                b.fear.clamp(0., 1.),
            )
        });
        let meek = t.agreeableness;
        let mut all = [
            (
                Cue::Angry,
                0.9 * (1. - meek) + 0.5 * tough + 0.8 * sore - 0.3 * fear,
            ),
            (
                Cue::Cry,
                0.9 * t.emotionality + 0.4 * love + 0.2 * meek - 0.5 * tough,
            ),
            (
                Cue::Afraid,
                0.7 * t.emotionality + 0.6 * fear + 0.3 * (1. - t.extraversion),
            ),
            (
                Cue::Pleading,
                0.55 * meek + 0.45 * t.emotionality + 0.2 * love,
            ),
            (Cue::Sad, 1.15 * love + 0.2 * meek),
            (
                Cue::Determined,
                1.1 * tough + 0.3 * t.conscientiousness - 0.3,
            ),
        ];
        for (k, a) in all.iter_mut().enumerate() {
            a.1 += 0.30 * unit(seed, 0xb1ade, k as u64);
        }
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        Self {
            first: all[0].0,
            then: all[1].0,
            seed,
        }
    }

    /// The last thing they say.
    fn words(self) -> &'static str {
        let of = |all: [&'static str; 3]| all[(unit(self.seed, 0x3a7, 0) * 2.99) as usize];
        match self.first {
            Cue::Angry => of([
                "Bajingan... kau akan membayarnya...",
                "Terkutuk... kau...",
                "Pengecut...!",
            ]),
            Cue::Cry => of([
                "Sakit... sakit sekali...",
                "Ibu... tolong...",
                "Aku belum mau mati...",
            ]),
            Cue::Afraid => of([
                "Jangan... jangan lagi...",
                "Tolong! Siapa saja...",
                "Darahku... banyak sekali...",
            ]),
            Cue::Pleading => of([
                "Kumohon... hentikan...",
                "Ampuni aku...",
                "Panggilkan... seseorang...",
            ]),
            Cue::Sad => of([
                "Kenapa... harus kamu?",
                "Aku... percaya padamu...",
                "Apa salahku... padamu?",
            ]),
            _ => of([
                "Hh... hanya segitu?",
                "Aku... tidak takut padamu.",
                "Sudah... kuduga.",
            ]),
        }
    }
}

impl Blade {
    /// What `i` has to say to it, and the feeling it is said with.
    pub(super) fn words(&self, i: usize) -> Option<(&'static str, Cue)> {
        self.tempers
            .get(i)
            .copied()
            .flatten()
            .map(|t| (t.words(), t.first))
    }
}

/// Somebody who runs from what they have seen.
#[derive(Clone, Copy, Debug)]
struct Flight {
    who: usize,
    /// Seconds they stand there first, unable to move.
    frozen: f32,
    ran: f32,
    /// Where the danger is, if it is not the player.
    from: Option<Vec2>,
    /// They go down where they are first.
    cowers: bool,
    /// Seconds until they look for a way again.
    wait: f32,
    /// How many ways turned out to be none.
    tries: usize,
    /// Where they were last, and for how many seconds they have been there.
    at: (Vec2, f32),
    /// What they turn to first, and how long it takes them to.
    stares: Option<(Vec3, f32)>,
}

/// One time that a knife is used.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strike {
    /// Who does it, and to whom.
    pub who: [usize; 2],
    pub place: Place,
    pub age: f32,
    pub times: Thrust,
    pub with_axe: bool,
    over: bool,
}

impl Strike {
    pub fn hit(&self) -> bool {
        self.age >= self.times.hit
    }
}

/// All that goes on with knives.
#[derive(Resource, Default)]
pub(crate) struct Blade {
    /// Whom the player is about to stab, and the place they are at.
    pub menu: Option<usize>,
    pub pick: usize,
    /// Pending `'y'` key typed while the conversation input box was empty,
    /// restored as literal text if the next key continues a word like `"ya"`.
    pub(super) pending_char: Option<char>,
    /// Whether the target menu was opened inside an active conversation.
    pub(super) in_talk: bool,
    /// What has been chosen, until the two are at it.
    asked: Option<(usize, usize)>,
    /// True when the player currently holds a woodcutting axe.
    pub with_axe: bool,
    /// Standalone lethal axe cleave strike (does not spawn the small knife).
    pub(crate) axe_strike: Option<Strike>,
    pub strike: Option<Strike>,
    pub cuts: Vec<Vec<Cut>>,
    tempers: Vec<Option<Temper>>,
    said: Vec<bool>,
    flees: Vec<Flight>,
    nerves: panic::Nerves,
    /// Seconds since the player has killed somebody.
    pub haunted: Option<f32>,
    /// Seconds since a blade of the player's went in.
    pub struck: Option<f32>,
    tick: Option<u64>,
}

/// What a wound makes of somebody's face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Agony {
    pub place: Place,
    /// Seconds since the blade went in.
    pub age: f32,
    pub cue: Cue,
    /// How much of the face is plain pain.
    pub pain: f32,
}

impl Blade {
    fn ensure(&mut self, count: usize) {
        if self.cuts.len() < count {
            self.cuts.resize_with(count, Vec::new);
            self.tempers.resize(count, None);
            self.said.resize(count, false);
        }
    }

    /// A wound out of a fight. Nobody has anything to say to it.
    pub(super) fn cut(&mut self, i: usize, cut: Cut) {
        self.ensure(i + 1);
        self.cuts[i].push(cut);
    }

    /// The hand that holds the camera feels it, 0 to 1.
    pub(super) fn jars(&mut self, hard: f32) {
        let since = -hard.clamp(0.05, 1.).ln() / 5.;
        self.struck = Some(self.struck.map_or(since, |t| t.min(since)));
    }

    /// The wounds of `i`.
    pub fn cuts(&self, i: usize) -> &[Cut] {
        self.cuts.get(i).map_or(&[], Vec::as_slice)
    }

    /// How `i` bears it, for as long as it is new.
    pub(super) fn agony(&self, i: usize) -> Option<Agony> {
        let cut = self.cuts.get(i)?.last().filter(|c| c.age < 40.)?;
        let temper = *self.tempers.get(i)?;
        let temper = temper?;
        let t = cut.age;
        let cue = match t {
            t if t < 0.22 => Cue::Surprised,
            t if t < 7.5 => temper.first,
            _ => temper.then,
        };
        let pain = match t {
            t if t < 0.22 => 0.35,
            t if t < 1.3 => 0.95 - 0.45 * ((t - 0.22) / 1.08),
            // It comes in waves.
            t => 0.42 + 0.16 * (TAU * 0.23 * t).sin(),
        };
        Some(Agony {
            place: cut.place,
            age: t,
            cue,
            pain,
        })
    }

    /// Whether `i` has seen it and is afraid, and for how long.
    pub(crate) fn flees(&self, i: usize) -> Option<f32> {
        let f = self.flees.iter().find(|f| f.who == i)?;
        Some(f.ran - f.frozen)
    }

    /// The knife is out in the hand of `i`.
    pub(super) fn armed(&self, i: usize) -> Option<&Strike> {
        self.strike.as_ref().filter(|s| s.who[0] == i)
    }

    /// Whether no knife strike is currently queued.
    pub(super) fn asked_none(&self) -> bool {
        self.asked.is_none()
    }

    /// Lock in a knife target and close the aiming menu.
    pub(super) fn commit(&mut self, target: usize, place_idx: usize) {
        self.pick = place_idx;
        self.menu = None;
        self.pending_char = None;
        self.in_talk = false;
        self.asked = Some((target, place_idx));
    }

    fn sees(&mut self, who: usize, frozen: f32) {
        if !self.flees.iter().any(|f| f.who == who) {
            self.flees.push(Flight {
                who,
                frozen,
                ran: 0.,
                from: None,
                cowers: false,
                wait: 0.,
                tries: 0,
                at: (Vec2::ZERO, 0.),
                stares: None,
            });
        }
    }
}

/// The wound somebody was killed with, if it was a blade.
pub(super) fn scar(folk: &folk::Folk, i: usize) -> Option<Place> {
    let p = folk.society.get(folk.mind(i))?;
    let mut all = p.body.wounds.iter().rev();
    let w = all.find(|w| w.cause == Cause::Blade)?;
    Some(Place::ALL[w.site as usize])
}

/// Somebody dies by the hand of another.
pub(super) fn dies(folk: &mut folk::Folk, engine: &mut SimulationEngine, by: usize, of: usize) {
    if by == of {
        // A stone has no name.
        let _ = engine.execute(SimulationCommand::KillCharacter(direct::actor(of)));
        return;
    }
    let (a, b) = (folk.mind(by).clone(), folk.mind(of).clone());
    if folk.society.outlaw(&b) {
        // The law does not cover them, and nobody calls it murder.
        folk.society.slay(&a, &b);
    } else if folk.society.foe(&a) {
        folk.society.falls(&a, &b);
    } else {
        let murder = chronicles_mind::deed::Deed::Murder;
        folk.society
            .deed(&a, murder, Some(&b), Witnesses::Nearby, "");
    }
    let _ = engine.execute(SimulationCommand::KillCharacter(direct::actor(of)));
}

/// `Y` asks where to; a number says it. What is pressed for it means nothing
/// else to the game.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn choose(
    mut blade: ResMut<Blade>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    rows: Query<(&Interaction, &aim::Row), Changed<Interaction>>,
    talk: Res<Talk>,
    control: Option<Res<direct::Control>>,
    player: Option<Res<market::Player>>,
    editor: Option<Res<studio::Editor>>,
    (together, ailing): (Res<Together>, Res<Ailing>),
    (timber, session): (
        Option<Res<crate::timber::Timber>>,
        Option<Res<SimulationSession>>,
    ),
) {
    let (Some(control), Some(player)) = (control, player) else {
        return;
    };
    let me = player.index;
    blade.with_axe = timber
        .as_deref()
        .zip(session.as_deref())
        .is_some_and(|(t, s)| t.has_axe(&s.0, me));
    if talk.session.is_some() {
        // Inside a conversation, `talk::capture` and `talk::converse` drive the blade menu.
        return;
    }
    let able = control.aim.is_none()
        && editor.is_none_or(|e| !e.open)
        && !ailing.busy(me)
        && !together.busy(me)
        && blade.strike.is_none()
        && blade.asked.is_none();
    if !able {
        blade.menu = None;
        return;
    }
    let toggles = keys.just_pressed(KeyCode::KeyY);
    let Some(of) = blade.menu else {
        if toggles && let Some(of) = talk.near.filter(|&i| !ailing.lies(i)) {
            blade.menu = Some(of);
        }
        return;
    };
    if toggles || keys.just_pressed(KeyCode::Escape) {
        blade.menu = None;
        keys.clear_just_pressed(KeyCode::Escape);
        return;
    }
    const DIGITS: [KeyCode; 7] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
    ];
    let mut chosen = None;
    for (k, key) in DIGITS.into_iter().enumerate() {
        if keys.just_pressed(key) {
            chosen = Some(k);
        }
        keys.reset(key);
    }
    for (how, row) in &rows {
        match how {
            Interaction::Pressed => chosen = Some(row.0),
            Interaction::Hovered => blade.pick = row.0,
            Interaction::None => {}
        }
    }
    for (key, by) in [
        (KeyCode::ArrowDown, 1),
        (KeyCode::ArrowUp, PLACES.len() - 1),
    ] {
        if keys.just_pressed(key) {
            blade.pick = (blade.pick + by) % PLACES.len();
        }
        keys.reset(key);
    }
    if keys.just_pressed(KeyCode::Enter) {
        chosen = Some(blade.pick);
    }
    keys.reset(KeyCode::Enter);
    if let Some(k) = chosen {
        blade.pick = k;
        blade.menu = None;
        blade.asked = Some((of, k));
    }
}

/// Sees to it, a frame at a time, before the world goes on.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn tend(
    mut blade: ResMut<Blade>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    mut together: ResMut<Together>,
    mut ailing: ResMut<Ailing>,
    chats: Res<chat::Chats>,
    cast: Res<figure::Cast>,
    (timber, sound, mut war, mut din, eyes, village): (
        Option<Res<crate::timber::Timber>>,
        Option<Res<soundscape::Sound>>,
        Option<ResMut<build::war::War>>,
        Option<ResMut<build::war::Din>>,
        Option<Res<panic::Eyes>>,
        Option<Res<build::Village>>,
    ),
    time: Res<Time>,
) {
    let engine = &mut session.0;
    let blade = &mut *blade;
    let tick = engine.tick();
    if blade.tick.is_some_and(|t| tick < t || tick > t + 600) {
        // Another world has been loaded.
        *blade = Blade::default();
    }
    blade.tick = Some(tick);
    let dt = if engine.is_paused() {
        0.
    } else {
        time.delta_secs().min(0.1)
    };
    let me = player.index;
    let at = |engine: &SimulationEngine, i: usize| spot(engine, i);
    let far = |engine: &SimulationEngine, a: usize, b: usize| {
        let both = at(engine, a).zip(at(engine, b));
        both.map_or(f32::INFINITY, |(a, b)| a.distance(b))
    };
    let alive = |engine: &SimulationEngine, i: usize| identity::alive(engine, &direct::actor(i));
    blade.with_axe = timber.as_deref().is_some_and(|t| t.has_axe(engine, me));

    if let Some(of) = blade.menu
        && (far(engine, me, of) > STAYS || !alive(engine, of) || ailing.lies(of))
    {
        blade.menu = None;
    }
    if let Some((of, k)) = blade.asked.take()
        && far(engine, me, of) < REACHES.max(STAYS)
        && alive(engine, of)
        && !ailing.busy(of)
    {
        together.part(of);
        if !folk.along(of) {
            folk.take(engine, of);
        }
        if blade.with_axe {
            blade.axe_strike = Some(Strike {
                who: [me, of],
                place: PLACES[k].0,
                age: 0.,
                times: Thrust {
                    drawn: 0.0,
                    cocked: 0.14,
                    goes: 0.22,
                    hit: 0.44,
                    pulls: 0.64,
                    free: 0.76,
                    ends: 0.98,
                },
                with_axe: true,
                over: false,
            });
            if let Some(snd) = sound.as_deref() {
                snd.trigger_timber(
                    soundscape::timber_audio::TimberSfx::AxeSwing,
                    0,
                    0.85,
                    0.0,
                    0.95,
                );
            }
        } else {
            together.stab(me, of, PLACES[k].0, true);
        }
    }

    // Where the two are with it.
    let stabs = |p: &&Pair| p.common.deed == Deed::Stab && p.begun();
    let now = together.pairs.iter().find(stabs).map(|p| {
        let c: &Common = &p.common;
        (
            p.who(),
            c.place.unwrap_or(Place::Belly),
            c.age,
            Thrust::of(c),
        )
    });
    let before = blade.strike;
    if let Some(mut ax) = blade.axe_strike {
        ax.age += dt;
        if ax.age >= ax.times.ends {
            blade.axe_strike = None;
            blade.strike = None;
        } else {
            blade.axe_strike = Some(ax);
            blade.strike = Some(ax);
        }
    } else {
        blade.strike = match (now, before) {
            (Some((who, place, age, times)), _) => Some(Strike {
                who,
                place,
                age,
                times,
                with_axe: false,
                over: false,
            }),
            // Whatever stops them, a blade that is in comes out again.
            (None, Some(s)) if s.hit() && !s.over && !s.with_axe => Some(Strike {
                age: s.age + dt,
                over: s.age > s.times.ends,
                ..s
            }),
            _ => None,
        };
    }
    if let Some(s) = blade.strike {
        let [by, of] = s.who;
        let was = before.map_or(0., |b| b.age);
        if s.hit() && was < s.times.hit {
            if s.with_axe
                && let Some(snd) = sound.as_deref()
            {
                snd.trigger_timber(
                    soundscape::timber_audio::TimberSfx::AxeCleaveNpc,
                    0,
                    0.96,
                    0.0,
                    0.96,
                );
            }
            wounds(blade, (folk.as_mut(), engine), &mut ailing, &cast, s, me);
            // Who falls upon a bandit frightens nobody.
            let just = folk.society.outlaw(folk.mind(of));
            for i in (0..roster::len()).filter(|&i| i != by && i != of && !just) {
                if i == me || !alive(engine, i) || ailing.busy(i) || far(engine, i, of) > SEES {
                    continue;
                }
                let own = folk.society.get(folk.mind(i)).map_or(0.5, |p| p.stoic());
                // The timid stand there for longer.
                blade.sees(i, 0.35 + 1.6 * (1. - own) * unit(i as u64, 0x5ee, tick));
            }
        }
        if s.age >= s.times.pulls && was < s.times.pulls {
            for c in blade.cuts[of].iter_mut().filter(|c| c.out.is_none()) {
                c.out = Some(0.);
            }
        }
        if s.age >= s.times.ends - 0.6 && !ailing.dying(of) && of != me && alive(engine, of) {
            // Whoever can still run does.
            blade.sees(of, 0.);
        }
    }

    let shaken = war.as_deref().is_some_and(|w| w.shakes())
        || !blade.flees.is_empty()
        || blade.nerves.watches();
    if let Some(war) = war.as_deref_mut().filter(|_| shaken && dt > 0.) {
        let both = (&mut *folk, &mut *engine);
        let heard = din.as_deref_mut();
        let sound = sound.as_deref();
        let sees = panic::Senses {
            eyes: eyes.as_deref(),
            village: village.as_deref(),
            control: &control,
        };
        panic::shake(
            blade,
            both,
            &mut ailing,
            &cast,
            war,
            sees,
            heard,
            sound,
            me,
            dt,
        );
    } else if let Some(d) = din.as_deref_mut().filter(|d| d.crowd != 0.) {
        d.crowd = 0.;
    }

    let count = roster::len();
    blade.ensure(count);
    for i in 0..count {
        let named_name = roster::name(i);
        let lives = alive(engine, i);
        for c in &mut blade.cuts[i] {
            c.age += dt;
            if let Some(t) = &mut c.out {
                *t += dt;
            }
        }
        // What they have to say, once the first pain lets them.
        let speaks = blade.cuts[i].last().is_some_and(|c| c.age > 2.4);
        if speaks && lives && !std::mem::replace(&mut blade.said[i], true) {
            if let Some(t) = blade.tempers[i].filter(|_| i != me) {
                let line = format!("{}: \"{}\"", named_name, t.words());
                talk.notice = Some((line, -2.));
            }
        }
        let killed = !lives && blade.said[i] && blade.tempers[i].is_some();
        if killed {
            blade.tempers[i] = None;
            let mine = blade.strike.is_none_or(|s| s.who[0] == me);
            let just = folk.society.outlaw(folk.mind(i));
            if i != me && mine && !just && !blade.nerves.stones.contains(&i) {
                blade.haunted = Some(0.);
            }
        }
        if lives {
            // A limb stops bleeding by itself.
            blade.cuts[i].retain(|c| c.inward || c.age < 90.);
        }
    }
    blade.haunted = blade.haunted.map(|t| t + dt).filter(|t| *t < HAUNTS);
    blade.struck = blade.struck.map(|t| t + dt).filter(|t| *t < 4.);

    // Those who run.
    let danger = at(engine, me);
    let mut flees = std::mem::take(&mut blade.flees);
    let mut ways = panic::WAYS;
    flees.retain_mut(|f| {
        let i = f.who;
        let stands = folk.bound(i);
        if !alive(engine, i) || ailing.busy(i) || i == me || stands {
            return false;
        }
        let was = f.ran;
        f.ran += dt;
        if f.from.is_some() && was == 0. {
            // Whatever they did, they stop and look.
            together.part(i);
            if !folk.along(i) {
                folk.take(engine, i);
            }
        }
        if f.ran < f.frozen {
            return true;
        }
        if f.cowers {
            f.cowers = f.ran < f.frozen + panic::COWERS;
            if f.cowers {
                return true;
            }
            f.ran = f.frozen;
        }
        if was <= f.frozen || f.ran == f.frozen {
            together.part(i);
            if folk.along(i) && !chats.holds(i) {
                folk.release(engine, &control.area, i);
            }
        }
        // Whoever does not get on is walled in on that side.
        if let (Some(here), Some(from)) = (at(engine, i), f.from) {
            let rests = here == f.at.0 && here.distance(from) < panic::SAFE;
            f.at = (here, if rests { f.at.1 + dt } else { 0. });
        }
        let stuck = f.at.1 > 0.9;
        if stuck {
            f.at.1 = 0.;
            f.wait = 0.;
            f.tries += 1;
            debug!("war: {} does not get on ({})", roster::name(i), f.tries);
            if f.tries >= 18 {
                folk.release(engine, &control.area, i);
                return false;
            }
            if f.tries % 6 == 0 {
                // No way at all: they hide where they are.
                (f.frozen, f.cowers) = (f.ran, true);
                return true;
            }
        }
        f.wait -= dt;
        // There already, or stopped by something new.
        let still = f.from.is_some()
            && f.wait <= 0.
            && engine
                .world()
                .spatial_state(&direct::actor(i))
                .is_some_and(|s| s.destination().is_none());
        if (!folk.seeking(i) || still || stuck) && f.wait <= 0. && ways > 0 {
            let Some(here) = at(engine, i) else {
                return false;
            };
            let goal = match f.from {
                Some(from) => panic::away(&control.area, i, here, from, tick / 16, f.tries),
                None => {
                    let from = danger.unwrap_or_default();
                    Some(refuge(&control.area, i, here, from))
                }
            };
            f.wait = 0.8;
            if let Some(goal) = goal {
                ways -= 1;
                if !folk.bolt(engine, &control.area, i, goal) {
                    if f.from.is_some() {
                        f.tries += 1;
                        f.wait = 0.1;
                    } else if folk.seek(engine, &control.area, i, goal) {
                        folk.hasten(i);
                    }
                }
            }
        }
        if f.ran > f.frozen + RUNS {
            folk.release(engine, &control.area, i);
            return false;
        }
        true
    });
    blade.flees = flees;
}

/// Where somebody at `here` runs to from somebody at `from`: home if that is
/// away from them, and else wherever there is room.
fn refuge(area: &chronicles_core::WalkArea, i: usize, here: Vec2, from: Vec2) -> GroundPoint {
    let ground = |p: Vec2| GroundPoint {
        x: (p.x * 10.).round() as i32,
        z: (p.y * 10.).round() as i32,
    };
    let home = folk::Folk::home(i);
    let to = Vec2::new(scene_units(home.x), scene_units(home.z));
    if to.distance(from) > 9. && (to - here).dot(here - from) > -0.2 {
        return home;
    }
    let away = (here - from).normalize_or(Vec2::X);
    [0., 0.5, -0.5, 1., -1., 1.5, -1.5]
        .into_iter()
        .flat_map(|turn| {
            [14., 11., 8.].map(|far| ground(here + Vec2::from_angle(turn).rotate(away) * far))
        })
        .find(|p| area.open(*p))
        .unwrap_or(home)
}

/// The blade is in.
fn wounds(
    blade: &mut Blade,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    ailing: &mut Ailing,
    cast: &figure::Cast,
    s: Strike,
    me: usize,
) {
    let [by, of] = s.who;
    let names = [by, of].map(roster::name);
    if s.with_axe {
        info!(
            "talk: {} cleaves {} with axe ({:?})",
            names[0], names[1], s.place
        );
    } else {
        info!("talk: {} stabs {} ({:?})", names[0], names[1], s.place);
    }
    let (a, b) = (folk.mind(by).clone(), folk.mind(of).clone());
    let seed = cast
        .profiles
        .get(&direct::actor(of))
        .map_or(of as u64, |p| p.seed);
    let own = seed ^ engine.tick();
    if let Some(p) = folk.society.get(&b) {
        blade.tempers[of] = Some(Temper::of(p, &a, own));
        blade.said[of] = false;
    }
    let (deep, costs) = depth(s.place);
    let lost: f32 = blade.cuts[of].iter().map(|c| depth(c.place).1).sum();
    let inward = matches!(
        s.place,
        Place::Chest | Place::Belly | Place::Back | Place::Head
    );
    folk.society.hurt(
        &b,
        site(s.place),
        deep,
        Cause::Blade,
        // It is no assault on somebody outside of the law.
        (!folk.society.outlaw(&b)).then_some(&a),
        Witnesses::Nearby,
    );
    blade.cuts[of].push(Cut {
        place: s.place,
        age: 0.,
        out: None,
        inward,
    });
    if by == me {
        blade.struck = Some(0.);
    }
    // Bandits are after coins, not after lives.
    let spares = of == me && folk.society.outlaw(&a);
    if lost + costs >= 1. && !spares {
        let draw = |k| unit(own, 0xdead, k);
        let quick = if s.place == Place::Chest { 0.75 } else { 1. };
        // The blade has to come out before they can go anywhere.
        let held = s.times.free - s.times.hit;
        ailing.dooms(
            of,
            Mortal {
                place: s.place,
                by,
                stands: held + quick * (1.9 + 2.2 * draw(0)),
                lives: quick * (6.0 + 3.5 * draw(1)),
            },
        );
    }
}

/// How the one with the knife looks: out for it, and afterwards aghast or
/// cold, after who they are.
pub(super) fn killer(
    p: Option<&Person>,
    strike: Option<&Strike>,
    haunted: Option<f32>,
) -> Option<(Cue, f32)> {
    let cold = p.is_some_and(|p| {
        p.traits.emotionality < 0.42 && p.traits.honesty < 0.5 || p.stoic() > 0.72
    });
    match (strike, haunted) {
        (Some(s), _) if s.age < s.times.free => {
            let cue = if cold { Cue::Determined } else { Cue::Angry };
            Some((cue, 0.95))
        }
        (_, Some(t)) if t < 24. => {
            let left = 1. - 0.6 * (t / 24.);
            Some(if cold {
                (Cue::Smirk, 0.35 * left)
            } else if t < 5. {
                (Cue::Surprised, 0.75)
            } else {
                (Cue::Afraid, 0.9 * left)
            })
        }
        (Some(_), None) => Some((Cue::Worried, if cold { 0.2 } else { 0.8 })),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
