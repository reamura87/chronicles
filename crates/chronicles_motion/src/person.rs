//! A person: a body with breath, habits and something it feels.
use crate::{
    act::{self, Act, Hands, Who},
    actor::{Actor, Scene, Shake, flank},
    ail::{self, Ail, Fit},
    aim::{Aim, Pace, Strands},
    bone,
    breath::{Air, Beat, Breath},
    down::{Course, Down},
    gait::Way,
    hand::{Hang, Hold},
    marks::Marks,
    math::{Spring, bell, lerp, signed, smooth, swell, turn, unit, wander},
    pose::{Digits, Joints},
    rig::Skeleton,
    together::{self, Deed, Me, Partner, Seen, With},
};
use glam::{Quat, Vec2, Vec3};

mod inflection;
pub use inflection::Reach;

/// How a feeling sits in a body that is not doing anything about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    /// Bowed and heavy, or below zero upright and open.
    pub droop: f32,
    /// Shoulders up, arms bent, hands closing.
    pub tense: f32,
    /// 1 is ordinary: how far the arms swing, how quickly things happen.
    pub vigour: f32,
    /// Toward the other person, or below zero away from them.
    pub toward: f32,
    /// Limbs kept close to the body.
    pub closed: f32,
    pub air: Air,
    pub shiver: f32,
}

impl Default for Mood {
    fn default() -> Self {
        Self {
            droop: 0.,
            tense: 0.,
            vigour: 1.,
            toward: 0.,
            closed: 0.,
            air: Air::default(),
            shiver: 0.,
        }
    }
}

impl Mood {
    pub fn lerp(&self, o: &Self, t: f32) -> Self {
        Self {
            droop: lerp(self.droop, o.droop, t),
            tense: lerp(self.tense, o.tense, t),
            vigour: lerp(self.vigour, o.vigour, t),
            toward: lerp(self.toward, o.toward, t),
            closed: lerp(self.closed, o.closed, t),
            air: Air {
                rate: lerp(self.air.rate, o.air.rate, t),
                depth: lerp(self.air.depth, o.air.depth, t),
            },
            shiver: lerp(self.shiver, o.shiver, t),
        }
    }
}

/// What a person is asked for this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    pub mood: Mood,
    /// Seek warmth with free hands. Fear can cause a tremor without this.
    pub chilled: bool,
    /// Something to do, how strongly and by which seed, and how long ago it
    /// began. `None` lets the person just stand or walk.
    pub act: Option<Doing>,
    /// Tears. They go on whatever the hands do meanwhile, and in walking.
    pub weeping: Option<Beat>,
    /// A fit of coughing, which breaks into anything.
    pub cough: Option<Fit>,
    /// What the body suffers from.
    pub ail: Ail,
    /// Their strength has left them. Nothing else counts until they are up.
    pub down: Option<Down>,
    /// Lips parted by speech, 0 to 1.
    pub speech: f32,
    /// How much weight a word is given just now, 0 to 1. The head and the
    /// hands beat with it.
    pub stress: f32,
    /// Stands for a portrait: both feet, both arms down, and breathing.
    pub still: bool,
    /// Where to look, in the world.
    pub look: Option<Vec3>,
    /// The shoulder of somebody who lies there, in the world.
    pub lies: Option<Vec3>,
    /// A world-space hand target. The normal pose interpolator owns the
    /// approach and release, even when the target changes while speaking.
    pub reach: Option<Reach>,
    /// The face's own nod, turn and tilt.
    pub nod: Vec3,
    /// The way they are to face in the end, in the world, if they are still
    /// on their way round to it.
    pub bound: Option<f32>,
    /// Optional neural/LLM motion drive. `None` keeps pure procedural control.
    pub neural: Option<crate::neural::NeuralDrive>,
    /// They sit on something that carries them.
    pub seat: Option<crate::seat::Seat>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doing {
    pub act: Act,
    /// What is theirs whatever they do, and what is drawn for this time.
    pub own: u64,
    pub seed: u64,
    pub strength: f32,
    /// Seconds since it began.
    pub age: f32,
    /// Set to a new number to do the same thing again.
    pub turn: u32,
}

impl Doing {
    /// The laughter that goes with it now, if it is a way of laughing. The
    /// face opens on the same pushes as the belly.
    pub fn laughter(&self) -> Option<Beat> {
        let laugh = self.act.laugh(self.own, self.seed, self.strength);
        laugh.map(|l| l.at(self.age))
    }
}

/// More steps than anything done in passing has.
const STEPS: u32 = 16;

/// What somebody is about: a thing of their own, or one with somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
enum About {
    Reach,
    Act(Act),
    Deed(Deed),
    Down,
    /// On a seat, and which kind of one.
    Seat(bool),
}

/// A person's own way of standing and walking.
#[derive(Clone, Copy, Debug)]
struct Habit {
    seed: u64,
    hand: usize,
    wide: f32,
    out: [f32; 2],
    fore: f32,
    stoop: f32,
    swing: f32,
    /// How much hips and shoulders sway in a walk, and how much shorter or
    /// longer than anybody else's their steps are.
    sway: f32,
    step: f32,
    carry: f32,
    /// How much there is to carry and how old they are, both 0 to 1. The body
    /// is another one from one day to the next, the bearing never.
    heavy: f32,
    old: f32,
}

fn urgent_act(act: Act) -> bool {
    matches!(
        act,
        Act::Start | Act::AlmostSlap | Act::Freeze | Act::Shrink | Act::BackAway | Act::Cower
    )
}

#[derive(Clone, Debug)]
pub struct Person {
    pub body: Actor,
    habit: Habit,
    hands: Hands,
    breath: Breath,
    /// One, and nothing any more for whoever has died.
    life: f32,
    clock: f64,
    mood: Mood,
    speaking: f32,
    stress: Spring<f32>,
    inflection: inflection::Inflection,
    /// The last of the tears, and how much of them there is.
    tears: (Beat, f32),
    /// What the act shook last, and what an act that was broken off has left
    /// shaking, since when.
    shook: Shake,
    ebb: (Shake, f32),
    /// What it was about last frame: which source, which step of it.
    about: (Option<(About, u32)>, u32),
    /// What the hands did about a wound or a cough besides.
    tends: u32,
    ail: Ail,
    fall: Option<Box<Course>>,
    /// Where they have got up, seen from their root.
    risen: Option<Vec2>,
    /// How hard it hurts at this very moment, 0 to 1, for the face.
    pub pang: f32,
    /// The last thing it was asked to do and has done.
    done: Option<u32>,
    /// Arms on their way from the front of the body to the back, or the
    /// other way, that go down to the side first.
    past: [bool; 2],
    /// On which side of the body each hand was meant to be when that was
    /// decided.
    side: [i32; 2],
    /// Which of its postures it stands in, counted from the first.
    place: i64,
    /// Seconds since the arms last had something to do.
    rest: f32,
    /// How far they have run themselves out of breath, 0 to 1.
    winded: f32,
    /// How far it has gone to meet somebody else's face.
    near: Vec3,
    /// How far they lean into their steps.
    stoop: f32,
    /// How much of what a body does out of boredom shows, 0 to 1.
    bored: f32,
    started: bool,
    pub full: f32,
    /// What it does to its hair just now.
    pub hair: Strands,
    /// Lazy per-person 30 Hz neural animation stepper (only allocated when used).
    neural: Option<crate::neural::NeuralStepper>,
    /// What drove it last, for when nothing does any more and it fades.
    drive: crate::neural::NeuralDrive,
    /// How still they hold for somebody they touch, 0 to 1.
    hush: f32,
    /// Whether they walked in the last frame.
    walked: bool,
}

impl Person {
    pub fn new(mut skeleton: Skeleton, mut marks: Marks, seed: u64, way: &Way) -> Self {
        let broad = skeleton.broad;
        skeleton.flank = flank(&skeleton, &marks);
        let u = |k: u64| unit(seed, 200 + k);
        let habit = Habit {
            seed,
            hand: usize::from(u(1) < 0.12),
            wide: if broad { 0.112 } else { 0.092 } + 0.012 * signed(seed, 202),
            out: [-(0.13 + 0.09 * u(3)), 0.13 + 0.09 * u(4)],
            fore: 0.03 * signed(seed, 205),
            stoop: 0.030 * signed(seed, 206),
            swing: 1. + 0.26 * signed(seed, 207),
            sway: if broad { 0.92 } else { 1.18 } + 0.22 * signed(seed, 211),
            step: 0.05 * signed(seed, 212),
            carry: 0.02 * signed(seed, 208),
            heavy: skeleton.weight.max(0.),
            old: skeleton.old,
        };
        let hands = Hands::of(&skeleton);
        let aim = habit.stand();
        marks.embraces = act::embraces(&skeleton, &marks, aim);
        Self {
            body: Actor::new(skeleton, marks, way, &aim),
            habit,
            hands,
            breath: Breath::new(seed),
            life: 1.,
            clock: f64::from(u(9)) * 100.,
            mood: Mood::default(),
            speaking: 0.,
            stress: Spring::default(),
            inflection: inflection::Inflection::default(),
            tears: (Beat::default(), 0.),
            shook: Shake::default(),
            ebb: (Shake::default(), 9.),
            about: (None, 0),
            tends: 0,
            ail: Ail::default(),
            fall: None,
            risen: None,
            pang: 0.,
            done: None,
            past: [false; 2],
            side: [0; 2],
            place: 0,
            rest: 9.,
            winded: 0.,
            near: Vec3::ZERO,
            stoop: 0.,
            bored: 0.,
            started: false,
            full: 0.,
            hair: Strands::default(),
            neural: None,
            drive: crate::neural::NeuralDrive::default(),
            hush: 0.,
            walked: false,
        }
    }

    pub fn joints(&self) -> &Joints {
        &self.body.joints
    }

    /// Takes on another build without letting go of what it is doing.
    pub fn refit(&mut self, mut skeleton: Skeleton, mut marks: Marks) {
        skeleton.flank = flank(&skeleton, &marks);
        marks.embraces = act::embraces(&skeleton, &marks, self.habit.stand());
        self.hands = Hands::of(&skeleton);
        self.body.skeleton = skeleton;
        self.body.marks = marks;
    }

    /// Was put somewhere else, or is carried there, as in a boat.
    pub fn carry(&mut self, by: Vec3) {
        self.body.walker.carry(by);
    }

    /// Somebody who has fallen does not get to their feet where they stood.
    /// Gives, once they are up, how far from there that is in the world, and
    /// takes it that their root is there from now on.
    pub fn rose(&mut self, way: &Way) -> Option<Vec3> {
        let off = self.risen.take()?;
        let out = Quat::from_rotation_y(way.facing);
        let mut to = way.root + out * Vec3::new(off.x, 0., off.y) * way.scale;
        to.y = (way.ground)(to.x, to.z) + way.root.y - (way.ground)(way.root.x, way.root.z);
        let there = to - way.root;
        self.body
            .rooted(Vec3::new(off.x, there.y / way.scale, off.y), there);
        Some(there)
    }

    /// Was turned round about `at` with what it stands in.
    pub fn spin(&mut self, at: Vec3, by: f32) {
        self.body.spin(at, by);
    }

    /// Whether it is in the middle of something.
    pub fn busy(&self) -> bool {
        self.about.0.is_some()
    }

    /// How far they are out of breath, from running or from a load, 0 to 1.
    pub fn winded(&self) -> f32 {
        self.winded
    }

    /// The hand this person writes and strikes with: 0 the right, 1 the left.
    pub fn handed(&self) -> usize {
        self.habit.hand
    }

    /// Whether it has come to the end of the thing it was asked to do with
    /// this number.
    pub fn done(&self, turn: u32) -> bool {
        self.done == Some(turn)
    }

    /// This person as somebody who stands before them finds them.
    pub fn seen(&self, root: Vec3, facing: f32, scale: f32) -> Partner {
        Partner {
            skeleton: self.body.skeleton.clone(),
            marks: self.body.marks.clone(),
            joints: self.body.joints.clone(),
            root,
            facing,
            scale,
            gait: self.body.walker.gait(self.body.skeleton.broad),
        }
    }

    pub fn step(&mut self, way: Way, ask: &Ask) {
        self.step_with(way, ask, None);
    }

    /// The same with somebody else, if there is somebody.
    pub fn step_with(&mut self, way: Way, ask: &Ask, with: Option<&With>) {
        let dt = way.dt;
        self.clock += f64::from(dt);
        self.mood = self.mood.lerp(&ask.mood, 1. - (-2.2 * dt).exp());
        let mood = self.mood;
        self.speaking = if ask.speech > 0.03 {
            0.35
        } else {
            (self.speaking - dt).max(0.)
        };
        let speaking = ask.speech > 0.03;
        let stress = self.stress.follow(ask.stress, 3.2, 0.8, dt);
        self.ail.follow(&ask.ail, dt);
        let ail = self.ail;
        self.habit.grow(
            &self.body.skeleton,
            if self.started {
                1. - (-0.9 * dt).exp()
            } else {
                1.
            },
        );
        let (heavy, old) = (self.habit.heavy, self.habit.old);
        let strides = self.body.walker.amount;
        let down = ask.down.filter(|d| with.is_none() && !d.over());
        let seat = ask.seat.filter(|_| with.is_none() && down.is_none());
        let awake = down.map_or(1., |d| d.awake());
        // Whoever has fainted feels nothing.
        self.pang = if ask.still || awake < 0.3 {
            0.
        } else {
            ail::pang(self.habit.seed, self.clock, ail.pain)
        };
        // It takes a while until they pant, and longer until they do not.
        let runs = self.body.walker.running();
        let bears = ask.act.is_some_and(|d| d.act.afoot());
        let (much, takes) = match () {
            () if runs > 0.5 => (1., lerp(5., 3.2, self.body.walker.sprinting())),
            () if bears => (0.35 + 0.25 * strides, 9.),
            () => (0., 13.),
        };
        self.winded += (much - self.winded) * (1. - (-dt / takes).exp());
        // Pain and weakness make the breath quick and flat. A stab stops it.
        let air = Air {
            rate: mood.air.rate
                + 24. * self.winded
                + 7. * ail.pain
                + 6. * ail.weak
                + (1.5 + 4. * strides) * heavy
                + (2. + 3. * strides) * old,
            depth: mood.air.depth * (1. - 0.25 * ail.pain + 0.20 * ail.weak + 0.9 * self.winded),
        };
        let lives = if down.is_some_and(|d| !d.breathes()) {
            0.
        } else {
            1.
        };
        self.life += (lives - self.life)
            * if self.started {
                1. - (-1.3 * dt).exp()
            } else {
                1.
            };
        let full = self
            .breath
            .step(dt * (1. - 0.92 * self.pang), &air, speaking)
            * self.life;

        let mut a = self.habit.stand();
        let mut sh = Shake {
            breath: full,
            ..Shake::default()
        };
        let walking = self.body.walker.walking();
        let marks = self.body.marks.clone();
        let doing = ask.act.filter(|d| {
            // Who runs needs both arms for it.
            (!walking || d.act.afoot() || d.act.strolls() && runs < 0.5 || d.act.fences())
                && with.is_none()
                && down.is_none()
                && seat.is_none()
        });
        // Who goes hand in hand does with the rest of the body what they
        // would do anyway.
        let along = with.is_some_and(|w| w.common.deed == Deed::HandInHand);
        // Nobody shifts to the other leg in the middle of doing something.
        let held = (doing.is_some() || with.is_some() && !along) && self.about.0.is_some();
        let mut about = (None, 0);
        // Eyes that have a turn to go ahead of do not stray meanwhile.
        let turns = ask
            .bound
            .is_some_and(|to| turn(way.facing, to).abs() > 0.15);
        // Two whose faces or hands meet hold still for each other, and nobody
        // lets the head stray over a wound or a blade.
        let hush = if with.is_some() && !along { 1. } else { 0. };
        self.hush += (hush - self.hush) * (1. - (-6. * dt).exp());
        let hush = self.hush;
        if !ask.still && down.is_none() {
            let looks = ask.look.is_none() && !turns;
            let mut drifts = sh;
            about.1 = self.idle(&marks, &mood, (walking, looks), held, &mut a, &mut drifts);
            sh.head = drifts.head.lerp(sh.head, hush);
        }
        // Whoever has nothing to do sighs, rolls a stiff shoulder or neck,
        // looks about and rocks on the soles.
        let free = !(ask.still || turns || held || walking || doing.is_some());
        let free = free && with.is_none() && down.is_none() && seat.is_none();
        let free = free && !speaking && self.rest > 1.5;
        let free = free && ail.pain.max(ail.weak) < 0.3 && ask.weeping.is_none();
        let bored = if free && !ask.chilled { 1. } else { 0. };
        self.bored += (bored - self.bored) * (1. - (-2.5 * dt).exp());
        if self.bored > 0.003 {
            let looks = ask.look.is_none();
            self.habit
                .whims(self.clock, self.bored, looks, &mood, &mut a, &mut sh);
        }
        // Let the normal pose interpolator wrap each hand around the
        // opposite arm and release both hands when a task or a step begins.
        // Keep a separate idle identity, so a weight shift cannot restart it.
        if ask.chilled
            && !ask.still
            && !walking
            && !held
            && doing.is_none()
            && with.is_none()
            && down.is_none()
            && seat.is_none()
            && ask.reach.is_none()
            && ask.cough.is_none()
            && ask.weeping.is_none()
            && self.rest > 0.0
        {
            act::arms_folded(&mut a, &marks, self.habit.hand);
            a.chest.x += 0.09 * mood.closed;
            a.neck.x += 0.07 * mood.closed;
            about.1 = u32::MAX;
        }
        let mut pace = Pace::of(if walking || self.body.walker.amount > 0.3 {
            0.55
        } else {
            1.5
        });
        let live = if ask.still || down.is_some() || walking {
            0.
        } else {
            awake
        };
        let mut lives = sh;
        self.posture(&mood, live, sh.breath, &mut a, &mut lives);
        // Of all that only the shivering is left.
        lives.waist = lives.waist.lerp(sh.waist, hush);
        lives.head.x = lerp(lives.head.x, sh.head.x, hush);
        sh = lives;
        if ask.look.is_none() {
            // Eyes that nothing holds go where the spirits are: a bowed head
            // is not kept level, and neither is a proud one.
            a.look *= 1. - 0.62 * mood.droop.max(-0.7 * mood.droop).clamp(0., 1.);
        }
        let hand = ail.uses(self.habit.hand);
        // Who holds a hurt arm goes to where that one is bound for.
        let arms = ail::Arms::seen(&self.body.skeleton, &self.body.meant);
        let mut tends = 0;
        if !ask.still && down.is_none() {
            let walk = self.body.walker.amount;
            ail.bear(
                self.habit.seed,
                self.clock,
                walk,
                self.pang,
                &mut a,
                &mut sh,
            );
            if with.is_none() || along {
                let mut tended = a;
                tended.hands = self.habit.stand().hands;
                tended.digits = [Digits::loose(); 2];
                let who = (self.habit.seed, self.habit.hand);
                let at = (&marks, &arms);
                tends = ail.tend(at, who, self.place, (false, walking), &mut tended);
                if tends > 0 {
                    a = tended;
                }
            }
        }
        for (now, sore) in self.body.walker.limp.iter_mut().zip(ail.limp()) {
            *now += (sore - *now) * (1. - (-2. * dt).exp());
        }
        // Lead with the eyes and neck. The ribs settle later and the
        // shoulders follow the actual stance, never a separate walk clock.
        let free = !ask.still
            && down.is_none()
            && with.is_none()
            && tends == 0
            && ask.cough.is_none()
            && ask.weeping.is_none()
            && doing.is_none_or(|d| d.act == Act::Tell);
        self.inflection.step(
            &mut a,
            inflection::Input {
                free,
                way: &way,
                ask,
                stress,
                hand: self.habit.hand,
                gait: &self.body.walker,
            },
        );
        // Who gives a word weight gives it with the head and the back.
        sh.head.x += 0.034 * stress;
        sh.chest.x += 0.008 * stress;
        sh.waist.x += 0.006 * stress;
        // They do not begin or stop from one moment to the next.
        let (beat, much) = &mut self.tears;
        if let Some(b) = ask.weeping {
            *beat = b;
        }
        let meant = if ask.weeping.is_some() { 1. } else { 0. };
        *much += (meant - *much) * (1. - (-4. * dt).exp());
        if *much > 0.004 {
            act::shake_sob(beat, *much, &mut sh);
        }
        let mut size = 1.;
        let calm = sh;
        if let Some(d) = doing {
            let (with_d, sh_d, m, held, over) =
                self.eval_doing(d, &a, &sh, &marks, arms, ail, hand, ask, &way, stress);
            if over {
                self.done = Some(d.turn);
                if self.about.0.is_some() {
                    pace = Pace::of(1.15).morphism(self.habit.hand, 1.15);
                }
            } else {
                sh = sh_d;
                a = with_d;
                pace = m.pace;
                size = 0.6 * (1. + a.shift.y / 0.3).max(0.);
                about = (Some((About::Act(d.act), d.turn)), m.step);
                tends = held;
            }
        }
        let fell = self.fall.take();
        if let Some(d) = &down {
            let mut fallen = self.habit.stand();
            let s = &self.body.skeleton;
            let mut fall = match fell {
                Some(f) if f.seed == d.seed => f,
                _ => Box::new(Course::new(s, &marks, d, &fallen, &way)),
            };
            let pelvis = self.joints().all[bone::PELVIS];
            let pelvis = (pelvis.at, pelvis.turn);
            let own_hand = (self.habit.seed, self.habit.hand);
            let own = (&marks, self.habit.hand);
            let m = fall.play(d, own, pelvis, self.clock, &mut fallen, &mut sh);
            if d.wound.is_some() && m.step == 1 {
                // As long as they are on their feet they hold on to it.
                let at = (&marks, &arms);
                ail.tend(at, own_hand, self.place, (false, false), &mut fallen);
            }
            a = fallen;
            pace = m.pace;
            size = 0.;
            about = (Some((About::Down, d.seed as u32)), m.step);
            self.fall = Some(fall);
        } else if let Some(fall) = fell {
            pace = Pace::of(1.4);
            self.risen = fall.risen();
        }
        if let Some(seat) = &seat {
            seat.take(&self.body.skeleton, &mut a);
            pace = Pace::of(0.32);
            size = 0.6;
            about = (Some((About::Seat(seat.reins), 0)), 0);
            tends = 0;
        }
        // Until their root is put there they stand beside it.
        if let Some(off) = self.risen {
            a.travel += off;
        }
        // How much of the posture is settled between the two.
        let mut close = 0.;
        let seen = with.map(|w| Seen::new(w.other, way.root, way.facing, way.scale));
        if let (Some(w), Some(seen)) = (with, &seen) {
            let me = Me {
                skeleton: &self.body.skeleton,
                marks: &marks,
                joints: &self.body.joints,
                root: way.root,
                facing: way.facing,
                scale: way.scale,
                gait: self.body.walker.gait(self.body.skeleton.broad),
                own: self.habit.seed,
                clock: self.clock,
            };
            let mut stood = if along { a } else { self.habit.stand() };
            let m = together::play(w, &me, seen, &mut stood, &mut sh, &mut self.near, dt);
            if m.over {
                self.done = Some(w.common.turn);
                if self.about.0.is_some() {
                    pace = Pace::of(1.2);
                }
            } else {
                a = stood;
                let deed = Some((About::Deed(w.common.deed), w.common.turn));
                if along {
                    // The held hand is not let go of for a step aside.
                    let hand = if w.part == 0 {
                        w.common.hand
                    } else {
                        1 - w.common.hand
                    };
                    if self.about.0 == deed && self.about.1 % STEPS == m.step {
                        pace = pace.keep(hand);
                    } else {
                        pace = m.pace;
                    }
                    about = (deed, about.1 % (1 << 24) * STEPS + m.step);
                } else {
                    pace = m.pace;
                    size = 0.6;
                    close = 1.;
                    about = (deed, m.step);
                }
            }
        }
        // A cough does not wait until the hands are free. It goes on whatever
        // else they begin or leave off.
        let shaken = sh;
        if let Some(fit) = &ask.cough {
            let beat = fit.beat();
            ail::shake_cough(&beat, if close > 0. { 0.45 } else { 1. }, &mut sh);
            let held = with.filter(|_| along).map(|w| {
                if w.part == 0 {
                    w.common.hand
                } else {
                    1 - w.common.hand
                }
            });
            let k = held.map_or(hand, |held| 1 - held);
            let hidden = doing.is_some_and(|d| d.act.covers_mouth()) && about.0.is_some();
            if fit.covered() && close == 0. && !hidden && !ask.still && down.is_none() {
                let strong = fit.cough.strength;
                ail::covers(&marks, k, fit.cough.seed, strong, &mut a);
                a.first = 1 - k;
                tends += 1 << (12 + k);
            }
        }
        // Nobody takes long steps with somebody in the arms.
        let load = with.is_some_and(|w| w.common.deed == Deed::Carry && w.part == 0)
            || doing.is_some_and(|d| d.act.afoot());
        // Low spirits drag the feet, high ones stride out.
        let short = if load { 0.16 } else { 0. }
            + 0.20 * ail.weak.max(old)
            + 0.07 * heavy
            + if with.is_none() { self.habit.step } else { 0. }
            + 0.13 * mood.droop.clamp(-0.4, 1.)
            + 0.04 * mood.closed;
        self.body.walker.short += (short - self.body.walker.short) * (1. - (-3. * dt).exp());
        self.body.walker.wide = 0.026 * heavy + 0.014 * old;
        self.body.walker.old = old;
        match with.filter(|_| along) {
            Some(w) => self
                .body
                .walker
                .go_along(self.body.skeleton.broad, &w.other.gait, dt),
            None => self.body.walker.go_alone(dt),
        }
        let meets = with.filter(|w| close > 0. && w.common.deed.kiss());
        if meets.is_none() {
            self.near *= (-4. * dt).exp();
        }
        let beside = |p: Vec3| seen.as_ref().map_or(f32::MIN, |s| s.depth(p));
        let near = seen.is_some() && close > 0.;
        // A laugh that is cut short still ebbs away.
        const EBB: f32 = 0.48;
        let left = |t: f32| 1. - smooth(t / EBB);
        if about.0 != self.about.0 {
            self.ebb = (self.shook.and(&self.ebb.0, left(self.ebb.1)), 0.);
        }
        self.shook = shaken.and(&calm, -1.);
        self.ebb.1 += dt;
        if self.ebb.1 < EBB {
            sh = sh.and(&self.ebb.0, left(self.ebb.1));
        }
        if !walking {
            hipshot(&mut a, size * (1. - 0.45 * old));
        }
        // What nobody asks for any more fades. It does not stop.
        let shows = self.neural.as_ref().is_some_and(|n| n.shows());
        let drive = match ask.neural.filter(|d| d.blend > 0.01) {
            Some(d) => {
                self.drive = d;
                Some(d)
            }
            None => shows.then_some(crate::neural::NeuralDrive {
                blend: 0.,
                talking: false,
                ..self.drive
            }),
        };
        if let Some(drive) = drive
            && !ask.still
            && down.is_none()
            && with.is_none()
            && !walking
            && tends == 0
            && !doing.is_some_and(|d| d.act.by_hand())
        {
            let stepper = self.neural.get_or_insert_with(|| {
                crate::neural::NeuralStepper::new(
                    crate::neural::NeuralMotion::load_default(),
                    self.habit.seed,
                )
            });
            stepper.step_and_apply(
                dt,
                &mut a,
                &mut sh,
                &mood,
                ask.speech,
                stress,
                &drive,
                &self.body.pose,
                &self.body.joints,
                &self.body.skeleton,
            );
        } else if let Some(stepper) = &mut self.neural {
            stepper.reset();
        }
        if let Some(reach) = ask.reach.filter(|_| free && doing.is_none()) {
            let (kind, timing) = reach.pose(&mut a, &way, hand);
            about = (Some((About::Reach, kind)), 0);
            pace = timing;
        }
        for (side, digits) in a.digits.iter_mut().enumerate() {
            *digits = digits.alive(self.habit.seed, side, self.clock, awake);
            digits.limit();
        }
        let past = self.past;
        let (new, tended) = (about != self.about, tends != self.tends);
        // Hands that swing an axe have a way of their own over the shoulder.
        let strikes = |about: Option<(About, u32)>| matches!(about, Some((About::Act(act), _)) if act.strikes());
        if strikes(about.0) {
            (self.side, self.past) = ([1; 2], [false; 2]);
        } else {
            self.round_the_side(&mut a, new || tended);
        }
        if past != self.past && self.past != [false; 2] {
            // Somebody else waits for the hand: it comes round quicker.
            pace = Pace::of(if with.is_some() && !along { 0.42 } else { 0.70 });
        } else if !tended && tends > 0 {
            // A hand on a wound or before the mouth stays there, whatever
            // the rest turns to.
            for k in ail::holding(tends) {
                // One that came round the side is only on its way there.
                pace = if past[k] {
                    pace.hand(k, 0., 0.85)
                } else {
                    pace.keep(k)
                };
            }
        } else if tended {
            // Only the hand that coughs or holds something hurries.
            let coughs = |code: u32| (code >> 12).checked_sub(1).map(|k| k as usize);
            let (was, now) = (coughs(self.tends), coughs(tends));
            if !new {
                pace = match (was, now) {
                    (None, Some(k)) => Pace::of(0.46).keep(1 - k),
                    (Some(k), None) => Pace::of(0.95).keep(1 - k),
                    _ => Pace::of(0.85),
                };
            }
            if let Some(k) = now.filter(|_| was.is_none()) {
                pace = pace.hand(k, 0., 0.37);
            }
        }
        // One blow after another keeps the time of the axe.
        let again = strikes(self.about.0) && strikes(about.0);
        if new && !tended && with.is_none() && down.is_none() && !again {
            let incoming_urgent = matches!(about.0, Some((About::Act(act), _)) if urgent_act(act));
            if self.about.0.is_some()
                && about.0.is_some()
                && self.about.0 != about.0
                && !incoming_urgent
            {
                pace = pace.morphism(self.habit.hand, 0.58);
            } else if self.about.0.is_some() && about.0.is_none() {
                pace = pace.morphism(self.habit.hand, 1.05);
            }
        }
        if with.is_none() && !tended {
            let hands = pace.hands;
            // What is done with little feeling is done without haste.
            let calm = doing.map_or(0., |d| {
                f32::from(u8::from(d.act.strolls())) * (0.9 - d.strength).clamp(0., 0.6)
            });
            pace = pace.slower(1. + 0.28 * old + 0.08 * heavy + 0.45 * calm);
            if strikes(about.0) {
                pace.hands = hands;
            }
        }
        // Whoever sets off or stops in the middle of something goes on with
        // it, but stands or walks another way from there on. What two do
        // together keeps its own time.
        let sets_off = walking != self.walked && with.is_none() && down.is_none();
        if !self.started {
            self.started = true;
        } else if new || tended || past != self.past {
            self.body.turn_to(&a, &pace);
        } else if sets_off {
            self.body.turn_to(&a, &Pace::of(0.75).keep(0).keep(1));
        }
        self.walked = walking;
        self.about = about;
        self.tends = tends;
        self.rest = if walking || about.0.is_some() || tends > 0 {
            0.
        } else {
            self.rest + dt
        };
        self.full = sh.breath;
        self.hair = a.hair;
        let lively = mood.vigour;
        // Nobody who is bowed or tense lets the hips go.
        let sway = self.habit.sway
            * (1. - 0.30 * mood.droop.clamp(-0.6, 1.))
            * (1. - 0.35 * mood.tense)
            * (1. - 0.4 * old);
        let ahead = ask.bound.map_or(0., |to| turn(way.facing, to)) * awake * (1. - close);
        // Two who hold each other have settled how both of them stand.
        let stoop = (1. - close)
            * (self.habit.stoop
                + 0.05 * mood.droop.max(0.)
                + 0.05 * mood.tense
                + 0.06 * ail.weak
                + 0.08 * old * strides
                - 0.02 * heavy);
        self.stoop += (stoop - self.stoop) * (1. - (-6. * dt).exp());
        self.body.step(
            &a,
            &Scene {
                way,
                look: ask.look.filter(|_| awake > 0.05),
                // A face that is kissed does not nod to what is said.
                nod: if meets.is_some() {
                    Vec3::ZERO
                } else {
                    ask.nod * awake
                },
                shake: sh,
                swing: self.habit.swing
                    * lively
                    * (1. - 0.45 * mood.tense)
                    * (1. - 0.45 * ail.weak.max(ail.pain))
                    * (1. - 0.32 * old)
                    * (1. - 0.12 * heavy),
                stoop: self.stoop,
                sway: sway.clamp(0.4, 1.6),
                ahead,
                beside: near.then_some(&beside),
            },
        );
    }

    /// A hand does not go from the belly to the back through the body, nor
    /// straight round it: the arm drops to the side on its way. Which way it
    /// goes is settled as somebody sets out on something `new`.
    fn round_the_side(&mut self, a: &mut Aim, new: bool) {
        let joints = &self.body.joints.all;
        let chest = &joints[bone::CHEST];
        let spot = |k: usize| match &a.hands[k] {
            Hold::On(c) => Some(c.spot),
            Hold::Hang(_) => None,
        };
        // Where each hand is meant to be: 1 in front, -1 behind, 0 beside.
        // A palm held out in front faces away as the skin of a back does, so
        // the place counts as well.
        let middle = self.body.skeleton.rest[bone::CHEST].z;
        let own = [0, 1].map(|k| match spot(k) {
            Some(p) if p.bone < bone::CORE => {
                let back = p.out.z < -0.5 && p.at.z < middle && p.bone <= bone::CHEST;
                if back { -1 } else { 1 }
            }
            _ => 0,
        });
        let meant = [0, 1].map(|k| match spot(k) {
            // On the other arm it is wherever that one is.
            Some(p) if own[k] == 0 && p.bone >= bone::CORE => own[1 - k],
            _ => own[k],
        });
        // The hand that goes by its own place is seen to first.
        let first = usize::from(own[0] == 0);
        for k in [first, 1 - first] {
            let wrist = joints[bone::of(k, bone::HAND)].at - chest.at;
            let at = chest.turn.inverse() * wrist;
            // Over the shoulders there is only the head in between, and a
            // hand goes round that as it is.
            let rest = &self.body.skeleton.rest;
            let over = rest[bone::of(k, bone::ARM)].y - rest[bone::CHEST].y - 0.02;
            let beside = at.x * bone::sign(k) > 0.15 || at.y > over;
            let now = if beside {
                0
            } else if at.z > 0.02 {
                1
            } else {
                -1
            };
            let hangs = beside && self.body.pose.arm[k].elbow < 0.75;
            if new || self.side[k] != meant[k] {
                self.side[k] = meant[k];
                self.past[k] = match meant[k] {
                    // The back is only reached from there.
                    -1 => now != -1 && !hangs,
                    1 => now == -1,
                    _ => false,
                };
            } else if hangs || at.y > over && meant[k] == 1 {
                self.past[k] = false;
            }
            // One that is to hold the other waits until that one is there.
            if own[k] == 0 && meant[k] != 0 && self.past[1 - k] {
                self.past[k] = true;
            }
            if self.past[k] {
                a.hands[k] = Hold::Hang(Hang {
                    out: 0.16,
                    elbow: 0.30,
                    ..Hang::default()
                });
                a.digits[k] = Digits::loose();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_doing(
        &self,
        d: Doing,
        base_a: &Aim,
        base_sh: &Shake,
        marks: &Marks,
        arms: ail::Arms,
        ail: Ail,
        hand: usize,
        ask: &Ask,
        way: &Way,
        stress: f32,
    ) -> (Aim, Shake, act::Moment, u32, bool) {
        let back = Quat::from_rotation_y(-way.facing);
        let who = Who {
            marks,
            own: d.own,
            seed: d.seed,
            broad: self.body.skeleton.broad,
            strength: d.strength,
            hand,
            other: ask.look.map(|p| back * (p - way.root) / way.scale),
            lies: ask.lies.map(|p| back * (p - way.root) / way.scale),
            clock: self.clock,
            stress,
            hurt: ail.hurts(),
            arms,
        };
        let mut with = *base_a;
        let mut sh = *base_sh;
        with.hands = self.habit.stand().hands;
        with.digits = [Digits::loose(); 2];
        let own = (self.habit.seed, self.habit.hand);
        let mut held = ail.tend((marks, &arms), own, self.place, (true, false), &mut with);
        let slung = with;
        let mut m = act::play(d.act, d.age, &who, &self.hands, &mut with, &mut sh);
        if let Some((ail::Place::Arm(k), _)) = ail.hurts().filter(|_| held > 0) {
            (with.hands[k], with.digits[k]) = (slung.hands[k], slung.digits[k]);
            with.first = k;
            m.pace = m.pace.keep(k);
        }
        let over = m.over;
        if !over {
            for k in 0..2 {
                if with.hands[k] != slung.hands[k] {
                    held &= !(1 << k);
                }
            }
        }
        (with, sh, m, held, over)
    }

    /// What a feeling does to somebody who only stands or walks.
    fn posture(&self, m: &Mood, live: f32, breath: f32, a: &mut Aim, sh: &mut Shake) {
        // A back that is bent already does not sag any further.
        let bent = a.pelvis.x + a.waist.x + a.chest.x;
        let d = m.droop
            * if m.droop > 0. {
                1. - smooth((bent - 0.25) / 0.65)
            } else {
                1.
            };
        a.chest.x += 0.14 * d.max(0.) + 0.09 * d.min(0.);
        a.waist.x += 0.05 * d.max(0.) + 0.03 * d.min(0.);
        a.neck.x += 0.07 * d.max(0.) + 0.05 * m.tense;
        a.head.x += 0.16 * d.max(0.) + 0.08 * d.min(0.);
        a.shrug(
            -0.04 * d.max(0.) + 0.09 * m.tense + 0.05 * m.closed,
            0.10 * d.max(0.) + 0.08 * d.min(0.) + 0.12 * m.closed,
        );
        a.bend(0.05 * m.toward);
        a.toward += 0.35 * m.toward;
        for side in 0..2 {
            if let Hold::Hang(h) = &mut a.hands[side] {
                h.elbow += 0.30 * m.tense + 0.18 * m.closed;
                h.out += 0.05 * m.tense - 0.02 * m.closed;
                h.inward += 0.25 * m.closed + 0.10 * d.max(0.);
            }
            let runs = 0.42 * self.body.walker.running();
            a.digits[side] = a.digits[side].lerp(&Digits::fist(), runs.max(0.55 * m.tense));
        }
        // Subtle continuous zero-mean standing micro-life so characters breathe and
        // balance organically instead of freezing like statues between animations.
        if live > 0.01 {
            let phase = (self.habit.seed & 0xFFFF) as f64 * 0.001;
            let t = self.clock + phase;
            let sway_a = (t * 0.17 * std::f64::consts::TAU).sin() as f32;
            let sway_b = (t * 0.23 * std::f64::consts::TAU + 1.1).sin() as f32;
            let sway_c = (t * 0.31 * std::f64::consts::TAU + 2.3).sin() as f32;
            let talk_gain = if self.speaking > 0. { 1.35 } else { 1.0 };
            let k = live * talk_gain;
            a.pelvis.z += 0.004 * sway_a * k;
            a.waist.x += 0.003 * sway_b * k;
            a.chest.y += 0.004 * sway_c * k;
            a.head += Vec3::new(0.005 * sway_b, 0.006 * sway_a, 0.004 * sway_c) * k;
        }
        // Every breath lifts the shoulders and tips the head back a little,
        // and in somebody out of breath the whole back heaves with it.
        let heave = breath - 0.25;
        let hard = self.winded;
        a.shrug((0.012 + 0.075 * hard) * heave, -0.03 * hard * heave);
        sh.head.x -= (0.018 + 0.05 * hard) * heave;
        sh.waist.x -= (0.008 + 0.05 * hard) * heave;
        // Old hands and an old head are never quite still.
        let old = smooth((self.habit.old - 0.45) / 0.55);
        if old > 0. {
            let shake = |key: u64| old * wander(self.habit.seed, key, self.clock, 4.6);
            sh.head += Vec3::new(0.004, 0.006, 0.) * shake(261);
            sh.arms[0][1] += 0.014 * shake(262);
            sh.arms[1][1] += 0.014 * shake(263);
        }
        // Brief uneven bouts through the shoulder girdle. Keep hips,
        // planted feet and the target of the gaze out of the tremor.
        let s = if m.shiver > 0. {
            let burst = wander(self.habit.seed, 264, self.clock, 1.4);
            m.shiver * wander(self.habit.seed, 260, self.clock, 9.5) * (1. + burst)
        } else {
            0.
        };
        sh.head.y += 0.008 * s;
        sh.chest.x += 0.012 * s;
        sh.girdle[0][0] += 0.014 * s;
        sh.girdle[1][0] += 0.013 * s;
        sh.arms[0][1] += 0.02 * s;
        sh.arms[1][1] -= 0.02 * s;
    }

    /// Standing about: the weight goes from one leg to the other now and
    /// then, and every few times the hands find somewhere else to be.
    fn idle(
        &mut self,
        marks: &Marks,
        mood: &Mood,
        (walking, looks): (bool, bool),
        held: bool,
        a: &mut Aim,
        sh: &mut Shake,
    ) -> u32 {
        let h = &self.habit;
        let seed = h.seed;
        let t = self.clock;
        let live = |key: u64, rate: f32| wander(seed, 300 + key, t, rate);
        // Nobody stands like a post: the whole body drifts a little.
        a.lean(0.016 * live(1, 0.22));
        a.bend(0.015 * live(2, 0.17));
        // The head is held up against all of that and has a life of its own.
        let free = if looks { 1. } else { 0.3 };
        sh.head += Vec3::new(
            0.024 * live(3, 0.30),
            0.060 * live(4, 0.24) * free,
            0.026 * live(5, 0.2),
        );
        if walking {
            // Somebody on their way looks about: at a door, at whoever goes
            // by, at the sky. Whoever is low looks at the ground instead.
            if looks {
                let long = 5. + 4. * f64::from(unit(seed, 231));
                let n = (t / long).floor();
                let draw = |k: u64| unit(seed ^ 0x3a1c, (31 * k).wrapping_add(n as u64));
                let x = (t - n * long) as f32;
                let there = bell((x - 2.3) / (0.55 + 0.35 * draw(1)));
                let side = if draw(2) < 0.5 { 1. } else { -1. };
                // In a bend the eyes are needed where it leads.
                let keen = (1. - 0.6 * mood.droop.max(0.))
                    * (0.35 + 0.65 * draw(3))
                    * (1. - self.body.rounds());
                sh.head.y += side * 0.62 * keen * there;
                a.chest.y += side * 0.07 * keen * there;
                sh.head.x += (0.16 * draw(4) - 0.10) * there;
            }
            return 1;
        }
        let long = 5.8 + 3.2 * f64::from(unit(seed, 210));
        let knot = |k: i64| {
            let own = f64::from(signed(seed, 2000_u64.wrapping_add_signed(k)));
            (k as f64 + 0.32 * own) * long
        };
        let mut k = (t / long).floor() as i64;
        if knot(k) > t {
            k -= 1;
        } else if knot(k + 1) <= t {
            k += 1;
        }
        if held {
            k = self.place;
        }
        self.place = k;
        let draw = |key: u64| unit(seed ^ 0x51, (97 * key).wrapping_add_signed(k));
        let side = if (k + i64::from(draw(1) < 0.22)) % 2 == 0 {
            1.
        } else {
            -1.
        };
        let rest = draw(2) < 0.16;
        let w = if rest {
            0.08 * side
        } else {
            side * (0.50 + 0.36 * draw(3))
        };
        // Even on one leg the hips are always on their way somewhere.
        a.weight = w + 0.07 * live(6, 0.35);
        a.toward += 0.10 * live(7, 0.28);
        let free = usize::from(w < 0.);
        let sx = bone::sign(free);
        a.feet[free] += Vec2::new(sx * 0.018, 0.035 + 0.045 * draw(4));
        a.turns[free] += sx * 0.10 * draw(5);
        a.hang(free, |h| h.forward += 0.03);

        let place = (k + 1).div_euclid(3);
        let pick = unit(seed ^ 0x77, place as u64);
        // Arms hang for a moment between one place and the next: nobody
        // takes a hand from the front of the body straight to the back.
        let calm = mood.tense < 0.4
            && mood.droop < 0.5
            && self.speaking <= 0.
            && self.rest > 1.8
            && t - knot(3 * place - 1) > 1.2;
        let (hip, clasp, back, hold, fold) = if self.body.skeleton.broad {
            (0.12, 0.10, 0.16, 0.05, 0.13)
        } else {
            (0.13, 0.20, 0.10, 0.15, 0.07)
        };
        // Hands come to rest on a belly, and hold a back that is bent.
        let clasp = clasp + 0.12 * h.heavy + 0.05 * h.old;
        let back = back + 0.22 * h.old;
        let fold = fold * (1. - 0.6 * h.heavy.max(h.old).min(1.));
        if calm {
            let mut x = pick;
            let mut take = |p: f32| {
                x -= p;
                x < 0. && x >= -p
            };
            if take(hip) {
                act::hand_on_hip(a, marks, usize::from(w > 0.));
            } else if take(clasp) {
                act::clasp_hands(a, marks, h.hand);
            } else if take(back) {
                act::hands_behind(a, marks, h.hand, &self.hands);
            } else if take(hold) {
                act::hold_arm(a, marks, h.hand);
            } else if take(fold) {
                act::arms_folded(a, marks, h.hand);
            }
        }
        2 + (2 * k + i64::from(calm)).rem_euclid(1 << 24) as u32
    }
}

/// On one leg the hip of that side rises, the back curves back over it and
/// the shoulders tilt the other way.
fn hipshot(a: &mut Aim, size: f32) {
    let w = a.weight * size;
    a.pelvis.z += 0.066 * w;
    a.pelvis.y -= 0.05 * w;
    a.waist.z -= 0.058 * w;
    a.chest.z -= 0.034 * w;
    a.chest.y += 0.04 * w;
    a.head.z += 0.030 * w;
}

impl Habit {
    /// Comes `t` closer to how somebody with this body holds themself.
    fn grow(&mut self, s: &Skeleton, t: f32) {
        self.heavy += (s.weight.max(0.) - self.heavy) * t;
        self.old += (s.old - self.old) * t;
    }

    /// The small things of somebody who only stands there: one every eight
    /// seconds or so, each beginning and ending in nothing.
    fn whims(&self, clock: f64, much: f32, looks: bool, mood: &Mood, a: &mut Aim, sh: &mut Shake) {
        let long = 7. + 3.5 * f64::from(unit(self.seed, 230));
        let n = (clock / long).floor();
        let draw = |k: u64| unit(self.seed ^ 0xb0ed, (31 * k).wrapping_add(n as u64));
        let t = (clock - n * long) as f32 - 0.3 - 1.2 * draw(1);
        let side = if draw(2) < 0.5 { 1. } else { -1. };
        let k = usize::from(side < 0.);
        let much = much * (0.75 + 0.5 * draw(3));
        let calm = 1. - 0.7 * mood.tense;
        // Low spirits sigh, a tense body shrugs itself loose.
        let sighs = 0.24 + 0.30 * mood.droop.max(0.);
        let rolls = sighs + 0.18 + 0.20 * mood.tense;
        let turns = rolls + 0.14;
        let rocks = turns + 0.18;
        let pick = draw(4);
        if pick < sighs {
            // In, held for a moment, and all of it out again.
            let full = swell(t, 0., 1.15, 1.45, 1.5) * much;
            let empty = swell(t, 1.9, 1., 3.2, 1.6) * much;
            sh.breath += 0.85 * full - 0.30 * empty;
            a.shrug(0.10 * full - 0.05 * empty, 0.05 * empty - 0.04 * full);
            a.chest.x += 0.05 * empty - 0.045 * full;
            a.head.x += 0.10 * empty - 0.06 * full;
        } else if pick < rolls {
            // A shoulder goes up, back and down.
            let up = bell((t - 0.75) / 0.42) * much;
            let back = bell((t - 1.25) / 0.45) * much;
            a.girdle[k][0] += 0.26 * up;
            a.girdle[k][1] += 0.10 * up - 0.24 * back;
            a.girdle[1 - k][1] -= 0.09 * back;
            a.chest.x -= 0.04 * back;
            a.neck.z -= 0.10 * side * up;
            a.head.z -= 0.08 * side * up;
        } else if pick < turns {
            // The head sinks to one side, and round by the front to the other.
            let one = bell((t - 0.9) / 0.55) * much * calm;
            let low = bell((t - 1.75) / 0.60) * much * calm;
            let other = bell((t - 2.6) / 0.60) * much * calm;
            a.look *= 1. - 0.8 * swell(t, 0., 0.7, 3., 0.8) * much.min(1.);
            a.neck.z += 0.14 * side * (one - other);
            a.head.z += 0.15 * side * (one - other);
            a.head.x += 0.22 * low;
            a.neck.x += 0.08 * low;
        } else if pick < rocks {
            // Up on the balls of the feet a little, and back on the heels.
            let up = bell((t - 0.8) / 0.38) * much * (1. - self.old);
            a.toward += 0.45 * up - 0.25 * bell((t - 1.6) / 0.40) * much;
            a.tiptoe += 0.13 * up;
        } else if looks {
            // Something over there, and what is on the other side?
            let there = swell(t, 0., 0.65, 1.5 + draw(5), 0.8) * much;
            let after = swell(t, 2.6 + draw(5), 0.8, 4.2, 0.9) * much;
            let round = side * (0.50 * there - 0.34 * after);
            a.head.y += round;
            a.chest.y += 0.16 * round;
            a.waist.y += 0.10 * round;
            a.look *= 1. - 0.9 * (there + after).min(1.);
        }
    }

    fn stand(&self) -> Aim {
        let (heavy, old) = (self.heavy, self.old);
        let mut hands = [Hang::default(); 2];
        for (k, h) in hands.iter_mut().enumerate() {
            h.elbow += 0.05 * signed(self.seed, 220 + k as u64) + 0.16 * old + 0.06 * heavy;
            h.out += 0.055;
            h.elbow += 0.07;
            h.inward += 0.06 * signed(self.seed, 222 + k as u64);
            h.roll += 0.10 * signed(self.seed, 224 + k as u64);
        }
        let carried = Aim::carried(heavy, old);
        Aim {
            chest: carried.chest + Vec3::Z * self.carry,
            girdle: [[0.012, 0.], [0., 0.01]].map(|[up, ahead]| [up, ahead + 0.09 * old]),
            look: 0.8,
            knees: 0.05,
            hands: hands.map(Hold::Hang),
            first: self.hand,
            feet: [
                Vec2::new(-self.wide - 0.034 * heavy - 0.010 * old, -self.fore),
                Vec2::new(self.wide + 0.034 * heavy + 0.010 * old, self.fore),
            ],
            turns: [self.out[0] - 0.05 * heavy, self.out[1] + 0.05 * heavy],
            ..carried
        }
    }
}
