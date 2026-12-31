//! Feet on the ground: standing, stepping and walking.
//!
//! A foot that is down stays where it came down, in the world, until it is
//! lifted; the body travels over it. The sole rolls from the heel to the flat
//! foot to the ball and the toes, and rises just as far as the leg needs to
//! keep the knee a walking person has at that moment. A foot in the air goes
//! to where the body will be when it lands. Nothing here is a recorded cycle,
//! so the same rules carry a stroll, a hurried walk, a run, a stop, a turn on
//! the spot and a small step to keep one's balance.
use crate::{
    bone, ik,
    math::{Spring, lerp, reach, smooth, turn},
    rig::{ANKLE, Skeleton, TOES},
    run,
};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Steps get longer and quicker together: step length over cadence, metre
/// minutes, for men and women.
const RATIO: [f32; 2] = [0.0060, 0.0065];
/// Below this many metres a second a body stands.
const STILL: f32 = 0.10;

/// Seconds a small step on the spot is in the air.
const SHORT: f32 = 0.40;
/// The longest step taken at ease.
const LONGEST: f32 = 0.76;
/// How far ahead of the body a foot comes down, as a share of a step.
const LEAD: f32 = 0.40;
/// How far a body can face ahead of its feet, standing and walking, radians.
const AHEAD: [f32; 2] = [1.05, 1.30];
/// How far a foot can be turned in and out from the one that stands, for
/// somebody who stands and somebody who walks.
const TWIST: [[f32; 2]; 2] = [[0.75, 1.40], [1.05, 1.75]];

/// How much quicker somebody gets off a leg that hurts, and how much longer
/// they take to put it down again.
const HURRY: f32 = 0.70;
const LINGER: f32 = 0.31;

/// Knee of a planted leg through its cycle, degrees from straight at every
/// twentieth from heel strike. After Perry's normal gait.
const KNEE: [f32; 15] = [
    5., 11., 16., 18., 17., 14., 11., 8., 7., 7.5, 11., 21., 37., 52., 60.,
];
/// The pitch of the sole in the air, degrees, toes up positive, evenly from
/// toe-off to heel strike.
const PITCH: [f32; 9] = [-64., -69., -57., -36., -12., 4., 14., 19.5, 18.];
/// The least height of the sole above the ground on the way, centimetres.
const CLEAR: [f32; 9] = [0., 2.2, 3.0, 2.2, 1.6, 1.4, 1.0, 1.1, 0.];
/// How much of the way the ankle has gone.
const WAY: [f32; 9] = [0., 0.10, 0.22, 0.36, 0.535, 0.712, 0.868, 0.962, 1.];

/// A smooth curve through evenly spaced knots, `x` from 0 to 1.
pub(crate) fn curve<const N: usize>(k: &[f32; N], x: f32) -> f32 {
    let x = x.clamp(0., 1.) * (N - 1) as f32;
    let i = (x as usize).min(N - 2);
    let f = x - i as f32;
    let at = |j: isize| k[j.clamp(0, N as isize - 1) as usize];
    let i = i as isize;
    let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    b + 0.5 * f * (c - a + f * (2. * a - 5. * b + 4. * c - d + f * (3. * (b - c) + d - a)))
}

/// One step length in metres at a speed in metres a second, for a leg of the
/// rest figure.
pub fn step_length(broad: bool, speed: f32) -> f32 {
    let free = (60. * RATIO[usize::from(broad)] * speed.max(0.)).sqrt();
    // A leg only reaches so far: past a brisk walk the steps get quicker,
    // hardly longer.
    if free < LONGEST {
        free
    } else {
        LONGEST + 0.25 * (free - LONGEST)
    }
}

/// The share of a cycle a foot is down.
pub fn duty(speed: f32) -> f32 {
    (0.672 - 0.047 * speed).clamp(0.555, 0.655)
}

/// Seconds for two steps.
pub fn cycle(broad: bool, speed: f32) -> f32 {
    let v = speed.max(0.25);
    (2. * step_length(broad, v) / v).clamp(0.52, 1.7)
}

/// How a sole is held against flat ground, about the ankle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sole {
    /// Ankle from where it is when the foot is flat: forward, up.
    pub ankle: Vec2,
    /// Toes up positive.
    pub pitch: f32,
    /// How far the toes are bent up against the foot.
    pub toes: f32,
}

/// Turns `(forward, up)` toes-down by `a`.
fn tip(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s)
}

impl Sole {
    /// Rolled back on the heel, toes up by `a`.
    pub fn on_heel(s: &Skeleton, a: f32) -> Self {
        let heel = Vec2::new(-s.heel, -ANKLE);
        Self {
            ankle: heel - tip(heel, -a),
            pitch: a,
            toes: 0.,
        }
    }

    /// The heel raised by `a`: first over the ball with the toes flat, then
    /// over the tip of the shoe.
    pub fn on_toes(s: &Skeleton, a: f32) -> Self {
        // The toes give up to about fifty degrees and then come off too.
        let most = 0.90;
        let toes = most * (1. - (-a / most * 1.15).exp()) / (1. - (-1.15_f32 * 1.55).exp());
        let toes = toes.min(a);
        let off = a - toes;
        let front = Vec2::new(s.tip - 0.012, 0.);
        let ball = Vec2::new(s.ball, TOES);
        let joint = front + tip(ball - front, off);
        let ankle = joint + tip(Vec2::new(0., ANKLE) - ball, a);
        Self {
            ankle: ankle - Vec2::new(0., ANKLE),
            pitch: -a,
            toes,
        }
    }

    /// How high the ankle is above the lowest point of a sole in the air.
    fn height(s: &Skeleton, pitch: f32, toes: f32) -> f32 {
        let ankle = Vec2::new(0., ANKLE);
        let ball = Vec2::new(s.ball, TOES);
        let at = |p: Vec2| tip(p - ankle, -pitch);
        let end = at(ball) + tip(Vec2::new(s.tip - 0.012 - s.ball, -TOES), -pitch - toes);
        let heel = at(Vec2::new(-s.heel, 0.));
        let under = at(Vec2::new(s.ball, 0.));
        -end.y.min(heel.y).min(under.y)
    }
}

/// A foot in the air.
#[derive(Clone, Copy, Debug)]
struct Air {
    from: Vec3,
    /// Speed at the lift, metres a second.
    speed: Vec3,
    pitch: f32,
    rate: f32,
    toes: f32,
    turn: f32,
    t: f32,
    /// 0 for a step on the spot, 1 for a full walking stride.
    stride: f32,
    /// How high the ground was where it left, and which way it faced.
    ground: f32,
    normal: Vec3,
    /// How much quicker than usual it goes.
    haste: f32,
    /// The least of it: who sets off takes a short step first.
    brisk: f32,
    /// How far the toes are up as it comes down, radians.
    toes_up: f32,
    /// How far the body still goes before it lands, in the world.
    gone: Vec3,
    /// Seconds a step on the spot takes, as it set off.
    long: f32,
    /// Comes down where it was going, whatever else is wanted by now.
    settled: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Foot {
    /// Where the ankle stands when the foot is flat, in the world.
    pub at: Vec3,
    pub turn: f32,
    pub normal: Vec3,
    air: Option<Air>,
    /// From heel strike to the flat foot.
    settle: f32,
    strike: f32,
    /// Seconds since it came down.
    down: f32,
    /// What was shown last, for the next lift.
    last: Shown,
}

#[derive(Clone, Copy, Debug, Default)]
struct Shown {
    ankle: Vec3,
    speed: Vec3,
    pitch: f32,
    rate: f32,
    toes: f32,
}

/// Where a foot is to be this frame, before the leg has its say.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    /// Down: the ankle over the flat sole, how the ground turns the foot,
    /// how far the toes are still up from landing, and the least the knee
    /// may be bent.
    Down {
        ankle: Vec3,
        ground: Quat,
        toes_up: f32,
        knee: f32,
    },
    Up {
        ankle: Vec3,
        turn: Quat,
        /// Of the sole against the ground below, toes up positive.
        pitch: f32,
        toes: f32,
    },
}

/// What the ground and the way are like, for one frame.
pub struct Way<'a> {
    pub dt: f32,
    /// The figure's place, the way it faces and its size.
    pub root: Vec3,
    pub facing: f32,
    pub scale: f32,
    pub ground: &'a dyn Fn(f32, f32) -> f32,
}

/// Goes after a place that moves: nobody has their full pace at once or stops
/// dead, and who has to go the other way turns round first.
#[derive(Clone, Copy, Debug, Default)]
pub struct Trail {
    pub at: Vec3,
    pub speed: Vec3,
    /// Where the place was last, and how fast it has gone of late.
    goal: Vec3,
    pace: f32,
    runs: bool,
    /// They go by somebody's fingers: they gather speed and stop sooner than
    /// people do who only have to get somewhere.
    pub brisk: bool,
}

/// Radians a second somebody turns on the ball of a foot at most.
const SPIN: f32 = 6.5;

impl Trail {
    pub fn new(at: Vec3) -> Self {
        Self {
            at,
            goal: at,
            ..Self::default()
        }
    }

    /// Everything was moved, and nobody went anywhere.
    pub fn carry(&mut self, by: Vec3) {
        self.at += by;
        self.goal += by;
    }

    /// Somebody took them here, by the hand or in the arms, at `speed`. From
    /// here they go on by themselves.
    pub fn led(&mut self, at: Vec3, speed: Vec3) {
        *self = Self {
            at,
            speed,
            goal: at,
            pace: speed.length(),
            runs: false,
            brisk: self.brisk,
        };
    }

    /// How fast the place has gone of late.
    pub fn pace(&self) -> f32 {
        self.pace
    }

    /// Whether the place goes faster than anybody walks.
    pub fn runs(&self) -> bool {
        self.runs
    }

    /// The way they turn to while they go: to where they are going, not to
    /// where they are still carried. Who stands goes nowhere.
    pub fn heading(&self) -> Option<f32> {
        let way = (self.goal - self.at).with_y(0.);
        let sets_off = way.length() > if self.pace > 0.25 { 0.10 } else { 0.24 };
        let to = if sets_off { way } else { self.speed };
        (sets_off || self.speed.length() > 0.25).then(|| to.x.atan2(to.z))
    }

    /// Moves on toward `to` for somebody who faces `facing`.
    pub fn step(&mut self, to: Vec3, facing: f32, dt: f32) {
        self.step_along(to, facing, None, dt);
    }

    /// The same for somebody who does not go straight there but the way that
    /// two go who go together.
    pub fn step_along(&mut self, to: Vec3, facing: f32, way: Option<f32>, dt: f32) {
        let both = way.map(|yaw| Quat::from_rotation_y(yaw) * Vec3::Z);
        let dt = dt.max(1e-5);
        let now = (to - self.goal).with_y(0.).length() / dt;
        self.goal = to;
        let quick = if now > self.pace { 12. } else { 2.5 };
        // A place that skips a hand's breadth has not gone fast for that.
        self.pace += ((now - self.pace) * (1. - (-quick * dt).exp())).min(12. * dt);
        self.runs = self.pace > run::FROM[usize::from(self.runs)];
        let way = (to - self.at).with_y(0.);
        let far = way.length();
        let mut on = way.normalize_or_zero();
        let mut free = 1.;
        if let Some(both) = both {
            // Where that is not the way yet, they come round to it first.
            let off = smooth((far - 0.06) / 0.20);
            free = lerp(1., smooth((on.dot(both) + 0.1) / 0.9), off);
            on = on.lerp(both, off).normalize_or(on);
        }
        let ahead = if far > 0.02 {
            on.dot(Quat::from_rotation_y(facing) * Vec3::Z)
        } else {
            1.
        };
        let round = smooth((ahead + 0.25) / 1.2);
        // As fast as they can still stop from.
        let give = (1.8 + 1.7 * self.pace).min(5.6);
        let give = if self.brisk { 1.55 * give } else { give };
        let most = (1.17 * self.pace).max(0.9) * lerp(0.42, 1., round) * free;
        let want = on * (2. * give * far).sqrt().min(most);
        let pull = give * lerp(0.85, 1.35, round);
        self.speed += (want - self.speed.with_y(0.)).clamp_length_max(pull * dt);
        if far < 0.003 && self.speed.length() < 0.08 {
            (self.at, self.speed) = (to, Vec3::ZERO);
        } else {
            self.at = (self.at + self.speed * dt).with_y(to.y);
        }
    }
}

/// How somebody walks, for one who goes along with them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gait {
    pub walking: bool,
    /// The right foot's place in its cycle, and the same as hips and arms go
    /// by it.
    pub phase: f32,
    pub beat: f32,
    pub amount: f32,
    pub speed: f32,
    /// Seconds for two steps if they went by themselves.
    pub period: f32,
}

#[derive(Clone, Debug)]
pub struct Walker {
    /// The right foot's place in its cycle, 0 at its heel strike.
    pub phase: f32,
    /// The same as hips and arms go by it: a foot that lands early moves the
    /// phase at once, while the body catches up.
    pub beat: f32,
    /// 0 standing, 1 walking.
    pub amount: f32,
    /// Metres a second for a figure of rest size, and the way it goes.
    pub speed: f32,
    pub gain: f32,
    pub course: Vec2,
    pub feet: [Foot; 2],
    /// A foot that came down this frame.
    pub struck: Option<usize>,
    walking: bool,
    pace: Spring<f32>,
    root: Vec3,
    /// Metres a second at this very moment, and how fast that grows.
    now: f32,
    gather: f32,
    /// How quickly steps on the spot are taken: 1 is at ease.
    pub hurry: f32,
    /// How much more often they step than they would by themselves, to keep
    /// in step with somebody, and the foot that is to set off for that.
    keep: f32,
    first: Option<usize>,
    /// How much shorter the steps are, for somebody with a load.
    pub short: f32,
    /// How much further apart the feet are set down, in metres.
    pub wide: f32,
    /// How old the legs are, 0 to 1: the soles come down flatter and stay
    /// longer on the ground.
    pub old: f32,
    /// How sore each leg is, 0 to 1: it is stood on as shortly as can be.
    pub limp: [f32; 2],
    /// Whether they are to run, and how much of a run it is by now.
    pub runs: bool,
    run: Spring<f32>,
    /// The same with the haste of somebody who has to turn round.
    quick: f32,
    /// How badly the feet of a walker are off the new way, 0 to 1. Until they
    /// have come round they take short and quick steps below the body.
    pub turns: f32,
    /// Steps back, to the side and on a slope are this much shorter.
    size: f32,
    /// How steeply the ground rises on the way they go, metres for a metre.
    pub climb: f32,
    /// How far the root went and rose in this frame.
    pub went: f32,
    pub rose: f32,
    /// The way it faced last, and how fast it is turning.
    facing: f32,
    spin: f32,
    /// Leaning onto one foot before the other is lifted.
    ready: f32,
    next: Option<usize>,
    /// Where the feet were to stand last frame, seen from the body.
    meant: ([Vec2; 2], [f32; 2]),
}

fn rotate(v: Vec2, yaw: f32) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    // Forward is +Z and the left +X: `v` is (left, forward).
    Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s)
}

/// Turns a flat foot by `yaw` and lays it on ground that faces `n`.
fn lay(n: Vec3, yaw: f32) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(yaw)
}

impl Foot {
    /// Turns the foot about its ball, but not into the other one.
    fn pivot(&mut self, s: &Skeleton, scale: f32, by: f32, other: Vec3) {
        let ball = Vec3::Z * s.ball * scale;
        let at = |yaw: f32| Quat::from_rotation_y(yaw) * ball;
        let to = self.at + at(self.turn) - at(self.turn + by);
        let far = |p: Vec3| (p - other).with_y(0.).length();
        if far(to) > 0.16 * scale || far(to) > far(self.at) {
            self.at = to;
            self.turn += by;
        }
    }
}

impl Walker {
    pub fn new(way: &Way, stance: &[Vec2; 2], turns: [f32; 2]) -> Self {
        let foot = |side: usize| {
            let mut f = Foot {
                at: Vec3::ZERO,
                turn: 0.,
                normal: Vec3::Y,
                air: None,
                settle: 1.,
                strike: 0.,
                down: 9.,
                last: Shown::default(),
            };
            f.place(way, way.goal(stance[side], turns[side]));
            f.last.ankle = f.at;
            f
        };
        Self {
            phase: 0.12,
            beat: 0.12,
            amount: 0.,
            speed: 0.,
            gain: 0.,
            course: rotate(Vec2::Y, way.facing),
            feet: [foot(0), foot(1)],
            struck: None,
            walking: false,
            pace: Spring::default(),
            root: way.root,
            now: 0.,
            gather: 0.,
            hurry: 1.,
            keep: 0.,
            first: None,
            short: 0.,
            wide: 0.,
            old: 0.,
            limp: [0.; 2],
            runs: false,
            run: Spring::default(),
            quick: 1.,
            turns: 0.,
            size: 1.,
            climb: 0.,
            went: 0.,
            rose: 0.,
            facing: way.facing,
            spin: 0.,
            ready: 0.,
            next: None,
            meant: (*stance, turns),
        }
    }

    pub fn walking(&self) -> bool {
        self.walking
    }

    /// Whether this foot is off the ground.
    pub fn lifted(&self, side: usize) -> bool {
        self.feet[side].air.is_some()
    }

    /// A foot's place in its own cycle.
    pub fn at(&self, side: usize) -> f32 {
        (self.phase + 0.5 * side as f32).fract()
    }

    /// The same for whatever goes along with that foot.
    pub fn felt(&self, side: usize) -> f32 {
        (self.beat + 0.5 * side as f32).fract()
    }

    /// Moves the feet on by a frame. `stance` says where they stand at rest,
    /// left and forward of the body, and `turns` how far they point out.
    pub fn step(
        &mut self,
        s: &Skeleton,
        way: &Way,
        stance: &[Vec2; 2],
        turns: [f32; 2],
        eager: bool,
    ) {
        let dt = way.dt.max(1e-5);
        self.struck = None;
        let moved = (way.root - self.root) / way.scale;
        self.root = way.root;
        let flat = Vec2::new(moved.x, moved.z);
        (self.went, self.rose) = (flat.length(), moved.y);
        let before = self.now;
        self.now += (flat.length() / dt - self.now) * (1. - (-40. * dt).exp());
        self.gather += ((self.now - before) / dt - self.gather) * (1. - (-20. * dt).exp());
        let was = self.pace.x;
        self.pace.follow(flat.length() / dt, 3.2, 1., dt);
        self.speed = self.pace.x.clamp(0., lerp(3.4, 6., self.running()));
        self.gain = lerp(self.gain, (self.pace.x - was) / dt, 1. - (-9. * dt).exp());
        let mut back = false;
        if flat.length() > 1e-5 {
            let to = flat.normalize();
            // Nobody walks a half circle to go back the way they came.
            back = self.course.dot(to) < -0.2;
            self.course = if back || !self.walking {
                to
            } else {
                let mix = 1. - (-14. * dt).exp();
                self.course.lerp(to, mix).normalize_or(to)
            };
        }
        let walking = if self.walking {
            self.pace.x > STILL
        } else {
            self.pace.x > 1.8 * STILL && flat.length() > 1e-5
        };
        // Feet point the way they go, as far as the body faces it. Who steps
        // aside or back keeps them under the body.
        let spin = turn(self.facing, way.facing) / dt;
        self.facing = way.facing;
        self.spin = lerp(self.spin, spin, 1. - (-14. * dt).exp());
        let yaw = self.course.x.atan2(self.course.y);
        let across = turn(way.facing, yaw);
        // Who is turning that way will face it by the time a foot is down.
        let soon = (0.26 * self.spin * across.signum()).clamp(0., across.abs());
        let across = across - soon * across.signum();
        let heading = yaw - across * smooth((across.abs() - 0.9) / 1.0);
        // Who comes round a corner puts the foot where they will be going.
        let bend = across * (1. - smooth((across.abs() - 1.1) / 0.6));
        let next = rotate(self.course, -0.85 * bend);
        let ahead = turn(self.heading(), way.facing).abs();
        self.quick = self.hurry.max(1. + 0.9 * smooth((ahead - 0.35) / 0.55));
        let off = [0, 1].map(|k| self.astray(way, k));
        let rounds = if walking && self.walking {
            smooth((ahead - 0.45) / 0.75).max(smooth(off[0].max(off[1]) / 0.12))
        } else {
            0.
        };
        let rate = if rounds > self.turns { 22. } else { 5. };
        self.turns += (rounds - self.turns) * (1. - (-rate * dt).exp());
        // Only a stride forward is a long one and comes down on the heel.
        // Who goes to the side puts one foot down wide and draws the other
        // up to it.
        let onward = smooth((across.cos() + 0.1) / 0.8);
        let aside = across.sin().abs() * (1. - onward);
        let there = |far: f32| {
            let p = way.root + self.along() * (far * way.scale);
            (way.ground)(p.x, p.z)
        };
        let climb = ((there(0.45) - there(-0.15)) / (0.60 * way.scale)).clamp(-0.6, 0.6);
        self.climb = lerp(self.climb, climb, 1. - (-7. * dt).exp());
        self.size = lerp(lerp(0.62, 0.44, aside), 1., onward)
            * (1. - 0.65 * self.climb.abs())
            * (1. - self.short)
            * (1. - 0.42 * self.turns)
            * (1. - 0.20 * (self.limp[0] + self.limp[1]).min(1.));
        let runs = self.runs && walking && onward > 0.5;
        self.run.follow(f32::from(u8::from(runs)), 1.5, 1., dt);
        let running = self.running();
        let duty = self.duty();
        if walking && (back || !self.walking) {
            // Set off with the foot that is free, that opens the way round, or
            // that is left behind.
            let round = turn(self.heading(), yaw);
            let first = match (self.lifted(0), self.lifted(1)) {
                (true, _) => 0,
                (_, true) => 1,
                _ if !back && onward < 0.9 && round.abs() > 0.6 => usize::from(round > 0.),
                _ => match self.first {
                    Some(side) => side,
                    None => usize::from(self.behind(way, 0) <= self.behind(way, 1)),
                },
            };
            // One in the air is on its way to where it is not wanted any more.
            self.feet[first].anew(way, SHORT / self.quick);
            self.phase = (duty + 0.5 * first as f32).fract();
            if self.amount < 0.05 {
                self.beat = self.phase;
            }
            self.next = None;
        }
        self.walking = walking;
        let goal = f32::from(u8::from(walking));
        self.amount += (goal - self.amount) * (1. - (-dt * if walking { 9. } else { 5. }).exp());
        let period = self.period(s.broad);
        let step = self.stride(s.broad);
        let lead = self.lead(s);
        if walking {
            let on = self.spares() * dt / period;
            self.phase = (self.phase + on).fract();
            self.beat += on;
        }
        let meant = std::mem::replace(&mut self.meant, (*stance, turns));
        for side in 0..2 {
            // Somebody changes their mind with a foot in the air: it comes
            // down where it was going if it is nearly there, or else takes a
            // new step from where it is.
            let other = stance[side].distance(meant.0[side]) > 0.03
                || (turns[side] - meant.1[side]).abs() > 0.06;
            if other && !walking {
                let long = SHORT / self.quick;
                let f = &mut self.feet[side];
                match &mut f.air {
                    Some(a) if a.t > 0.62 => a.settled = true,
                    Some(a) if !a.settled => f.anew(way, long),
                    _ => {}
                }
            }
            let u = self.at(side);
            let air = (1. - duty) * period * self.swings(side);
            let f = &self.feet[side];
            let sx = bone::sign(side);
            // Somebody on the way round does not stride out sideways first.
            let sideways = aside * (1. - 0.85 * self.turns);
            let (goal, turn_to, lasts) = if walking {
                // Where the body will be when this foot comes down.
                let left = f.air.map_or(1., |a| (1. - a.t) / a.haste) * air;
                let far = self.course * (self.speed * left) + next * lead;
                let wide = lerp(0.092, 0.050, smooth(self.speed / 0.9) * onward);
                let wide = lerp(wide, 0.030, running) + self.wide;
                let wide = lerp(wide, 0.5 * step + 0.06, sideways);
                let p = far + rotate(Vec2::new(sx * wide, 0.), heading);
                (
                    way.root + Vec3::new(p.x, 0., p.y) * way.scale,
                    self.within(side, heading + 0.10 * sx),
                    air,
                )
            } else {
                // It cannot come round all at once; the rest of the way is
                // for the next step.
                let out = turns[side];
                let facing = self.within(side, way.facing + out) - out;
                let (p, t) = Way { facing, ..*way }.goal(stance[side], out);
                let lasts = SHORT / self.quick;
                match &f.air {
                    Some(a) if a.settled => (f.at, f.turn, lasts),
                    _ => (p, t, lasts),
                }
            };
            if f.air.is_none() {
                let lift = if walking {
                    let due = u >= duty && u < duty + 0.30;
                    // The one that is further off the new way goes first.
                    let strays = off[side] > 0.02 && off[side] >= off[1 - side];
                    (due || strays) && f.down > 0.08 || self.too_far(s, way, side)
                } else {
                    self.next == Some(side) && self.ready >= 1.
                };
                // Only who runs has both feet off the ground.
                if lift && (walking && duty < 0.5 || !self.lifted(1 - side)) {
                    self.next = None;
                    let stride = if walking {
                        smooth(step / 0.55) * onward
                    } else {
                        0.25 * smooth(goal.distance(self.feet[side].at) / way.scale / 0.30)
                    };
                    // A foot that hurts is put down flat, and does not push.
                    let stride = stride * (1. - 0.40 * self.limp[side]);
                    let toes_up = stride * self.toes_up() * (1. - 0.75 * self.limp[side]);
                    let f = &mut self.feet[side];
                    f.air = Some(Air {
                        from: f.last.ankle,
                        speed: f.last.speed,
                        pitch: f.last.pitch,
                        rate: f.last.rate,
                        toes: f.last.toes,
                        turn: f.turn,
                        t: 0.,
                        stride,
                        toes_up,
                        ground: (way.ground)(f.last.ankle.x, f.last.ankle.z),
                        normal: f.normal,
                        haste: 1.,
                        brisk: if walking {
                            lerp(1.4, 1., smooth((self.amount - 0.4) / 0.6))
                        } else {
                            1.
                        },
                        gone: Vec3::ZERO,
                        long: SHORT / self.quick,
                        settled: false,
                    });
                }
            }
            // The body must not get away from the leg it stands on: then the
            // other foot comes down sooner.
            let soon = self.feet[side]
                .air
                .map_or(0., |a| (1. - a.t) * lasts / a.haste);
            let speed = self.speed.max(self.now) + 0.5 * self.gather.clamp(0., 8.) * soon;
            let free = self.lifted(1 - side);
            let room = if free {
                9.
            } else {
                let stays = self.stays(s, 1 - side) * lerp(1., 1.25, running);
                (stays - self.behind(way, 1 - side)) / speed.max(0.1)
                    + (0.5 - duty).max(0.) * period
            };
            let other = self.feet[1 - side].at;
            let along = self.along().with_y(self.climb);
            let f = &mut self.feet[side];
            f.down += dt;
            f.settle = (f.settle + dt / (0.095 * period).max(0.07)).min(1.);
            if let Some(mut a) = f.air {
                a.haste = if walking {
                    let least = a.brisk.max(1. + 0.8 * self.turns);
                    ((1. - a.t) * lasts / room.max(0.09)).clamp(least, 4.)
                } else {
                    1.
                };
                a.t += a.haste * dt / lasts;
                a.gone = along * (speed * (1. - a.t).max(0.) * lasts / a.haste * way.scale);
                if a.t >= 1. {
                    f.place(way, (goal, turn_to));
                    f.air = None;
                    f.settle = 0.;
                    f.strike = a.toes_up;
                    f.down = 0.;
                    self.struck = Some(side);
                    if walking {
                        self.phase = (0.5 * side as f32 + 1e-4).fract();
                    }
                } else {
                    f.place(way, (goal, turn_to));
                    f.air = Some(a);
                }
            } else {
                // Who comes round over a foot turns on the ball of it.
                let want = if walking {
                    heading + 0.10 * sx
                } else {
                    way.facing + turns[side]
                };
                // The way round that the body goes.
                let lag = turn(f.turn, way.facing) + turn(way.facing, want);
                let loose = if free { 6. } else { 0. };
                let by = lag.signum() * (lag.abs() - 0.30).max(0.);
                let by = (by * (1. - (-loose * dt).exp())).clamp(-SPIN * dt, SPIN * dt);
                f.pivot(s, way.scale, by, other);
                if walking {
                    let sx = bone::sign(side);
                    f.trail(way, Vec2::new(0.09 * sx, 0.), other, sideways, running);
                }
                f.rest(way, dt);
            }
        }
        let late = (self.phase - self.beat + 0.5).rem_euclid(1.) - 0.5;
        self.beat = (self.beat + late * (1. - (-9. * dt).exp())).rem_euclid(1.);
        if !walking {
            self.settle(way, stance, turns, dt, eager);
        }
    }

    pub fn gait(&self, broad: bool) -> Gait {
        Gait {
            walking: self.walking,
            phase: self.phase,
            beat: self.beat,
            amount: self.amount,
            speed: self.speed,
            period: self.lasts(broad).max(0.52),
        }
    }

    /// How much of a run it is: 0 walking, 1 running.
    pub fn running(&self) -> f32 {
        self.run.x.clamp(0., 1.)
    }

    /// How much of a sprint it is.
    pub fn sprinting(&self) -> f32 {
        self.running() * run::fast(self.speed)
    }

    /// Seconds for two steps, and how long one is, going by itself at the
    /// present speed.
    fn lasts(&self, broad: bool) -> f32 {
        let runs = run::cycle(broad, self.speed);
        self.size * lerp(cycle(broad, self.speed), runs, self.running())
    }

    fn stride(&self, broad: bool) -> f32 {
        let runs = 0.5 * self.speed * run::cycle(broad, self.speed);
        self.size * lerp(step_length(broad, self.speed), runs, self.running())
    }

    /// Falls into step with somebody at one's side: the outer legs of the two
    /// go forward together, and with them the arms between the two. Both give
    /// way a little, the one with the shorter legs by longer steps.
    pub fn go_along(&mut self, broad: bool, with: &Gait, dt: f32) {
        let own = self.gait(broad);
        let mirrored = with.phase + 0.5;
        self.first = with.walking.then(|| {
            let at = |side: usize| (mirrored + 0.5 * side as f32).fract();
            usize::from(at(1) > at(0))
        });
        let goal = if own.walking && with.walking {
            let both = 0.5 * (own.period + with.period);
            let late = (mirrored - own.phase + 0.5).rem_euclid(1.) - 0.5;
            let keep = own.period / both * (1. + (1.2 * late).clamp(-0.17, 0.17));
            (keep - 1.).clamp(-0.24, 0.24)
        } else {
            0.
        };
        self.keep += (goal - self.keep) * (1. - (-5. * dt).exp());
    }

    /// Goes by itself again.
    pub fn go_alone(&mut self, dt: f32) {
        self.first = None;
        self.keep *= (-3. * dt).exp();
    }

    /// Seconds for two steps at the present speed.
    fn period(&self, broad: bool) -> f32 {
        (self.lasts(broad) / (1. + self.keep)).max(0.52)
    }

    /// How fast the legs go through their cycle now against their usual: who
    /// limps hurries off the leg that hurts and stays on the other.
    fn spares(&self) -> f32 {
        let mut rate = 1.;
        for (k, sore) in self.limp.iter().enumerate() {
            if *sore > 0. {
                let u = self.at(k);
                let stands = smooth((u - 0.05) / 0.09) * (1. - smooth((u - 0.46) / 0.08));
                let hangs = smooth((u - 0.58) / 0.09) * (1. - smooth((u - 0.93) / 0.07));
                rate += sore * (HURRY * stands - LINGER * hangs);
            }
        }
        rate
    }

    /// How long a foot is in the air for that, against its usual.
    fn swings(&self, side: usize) -> f32 {
        1. / ((1. + HURRY * self.limp[1 - side]) * (1. - LINGER * self.limp[side]))
    }

    /// How a limp throws the trunk: toward the right, up and forward, in
    /// radians and metres.
    pub fn lurch(&self) -> Vec3 {
        let mut all = Vec3::ZERO;
        for (k, sore) in self.limp.iter().enumerate() {
            if *sore > 0. {
                let u = self.felt(k);
                // Over the bad leg while it stands, down onto the good one.
                let over = 0.5 + 0.5 * (TAU * (u - 0.28)).cos();
                all.x -= bone::sign(k) * sore * (0.085 * over - 0.020);
                all.y -= 0.013 * sore * (TAU * (u - 0.64)).cos();
                all.z += 0.035 * sore * (0.5 + 0.5 * (TAU * (u - 0.60)).cos());
            }
        }
        all
    }

    /// How far ahead of the body a foot comes down: further up a slope, where
    /// the leg left behind would have to reach down for it, and close below
    /// the body on the way down.
    fn lead(&self, s: &Skeleton) -> f32 {
        let steep = (0.35 * self.climb).clamp(-0.14, 0.18);
        let step = self.stride(s.broad);
        let runs = run::lead(self.speed) + 0.4 * steep * step;
        lerp((LEAD + steep) * step, runs, self.running())
    }

    /// How far the toes of a long stride are up as it lands: level ground is
    /// met with the heel, a steep rise with the whole foot.
    fn toes_up(&self) -> f32 {
        lerp(PITCH[8], run::ENDS[1], self.running()).to_radians()
            * (1. - 2.6 * self.climb.max(0.)).max(0.12)
            * (1. - 0.45 * self.old)
    }

    /// The share of a cycle a foot of theirs is down.
    fn duty(&self) -> f32 {
        let walks = duty(self.speed) + 0.028 * self.old;
        lerp(walks.min(0.69), run::duty(self.speed), self.running())
    }

    fn along(&self) -> Vec3 {
        Vec3::new(self.course.x, 0., self.course.y)
    }

    /// The heading halfway between the feet. One in the air counts as it will
    /// come down.
    fn heading(&self) -> f32 {
        let [a, b] = [0, 1].map(|k| self.feet[k].turn);
        a + 0.5 * turn(a, b)
    }

    /// The heading nearest to `to` that this foot can have beside the other.
    fn within(&self, side: usize, to: f32) -> f32 {
        let other = self.feet[1 - side].turn;
        let out = bone::sign(side);
        let [inward, outward] = TWIST[usize::from(self.walking)];
        // The way round that the body goes, even when it is the longer one.
        let by = turn(other, self.facing) + turn(self.facing, to);
        other + out * (out * by).clamp(-inward, outward)
    }

    /// The heading nearest to `to` that a body over these feet can have. Who
    /// turns round does it step by step.
    pub fn allow(&self, to: f32) -> f32 {
        let middle = self.heading();
        let most = lerp(AHEAD[0], AHEAD[1], self.amount);
        middle + turn(middle, to).clamp(-most, most)
    }

    /// Turns the feet along with a figure that is turned round about `at`, as
    /// in a boat.
    pub fn spin(&mut self, at: Vec3, by: f32) {
        let q = Quat::from_rotation_y(by);
        let about = |p: Vec3| at + q * (p - at);
        self.root = about(self.root);
        self.course = rotate(self.course, by);
        self.facing += by;
        for f in &mut self.feet {
            f.at = about(f.at);
            f.turn += by;
            f.normal = q * f.normal;
            f.last.ankle = about(f.last.ankle);
            f.last.speed = q * f.last.speed;
            if let Some(a) = &mut f.air {
                a.from = about(a.from);
                a.normal = q * a.normal;
                a.speed = q * a.speed;
                a.turn += by;
            }
        }
    }

    /// How far a planted foot is out to the side of a body that has turned
    /// away over it, or on the wrong side of it. Nobody would stand like that.
    fn astray(&self, way: &Way, side: usize) -> f32 {
        if self.feet[side].air.is_some() {
            return 0.;
        }
        let d = (self.feet[side].at - way.root) / way.scale;
        let d = rotate(Vec2::new(d.x, d.z), -way.facing);
        let onward = rotate(self.course, -way.facing).y;
        let out = bone::sign(side) * d.x;
        (out - 0.24).max(-0.13 - out).max(0.) * smooth((onward - 0.2) / 0.5)
    }

    /// A planted foot the body has left behind, or run past to the side.
    fn too_far(&self, s: &Skeleton, way: &Way, side: usize) -> bool {
        let d = (self.feet[side].at - way.root) / way.scale;
        self.behind(way, side) > 1.25 * self.stays(s, side) || d.with_y(0.).length() > 0.95
    }

    /// How far behind the body a foot can be when the other one comes down.
    /// One that points along the way rolls over its toes and reaches further.
    fn stays(&self, s: &Skeleton, side: usize) -> f32 {
        let f = rotate(Vec2::Y, self.feet[side].turn);
        let along = smooth((f.dot(self.course) + 0.1) / 0.9);
        let steep = 1. - 0.5 * self.climb.max(0.);
        lerp(0.38, 0.585, along) * steep * (s.leg[0] + s.leg[1])
    }

    /// How far a foot is behind its hip on the way the body goes, or off to
    /// the side of it.
    fn behind(&self, way: &Way, side: usize) -> f32 {
        let hip = rotate(Vec2::new(bone::sign(side) * 0.09, 0.), way.facing);
        let d = (way.root - self.feet[side].at) / way.scale + Vec3::new(hip.x, 0., hip.y);
        let along = d.dot(self.along());
        let off = (d.dot(self.along().cross(Vec3::Y)).abs() - 0.06).max(0.);
        if along > 0. {
            along.hypot(off)
        } else {
            along + off
        }
    }

    /// Small steps on the spot, one foot at a time, when the feet are not
    /// where one would stand.
    fn settle(&mut self, way: &Way, stance: &[Vec2; 2], turns: [f32; 2], dt: f32, eager: bool) {
        if self.lifted(0) || self.lifted(1) {
            self.ready = 0.;
            return;
        }
        if self.next.is_some() {
            // Weight onto the other foot first.
            self.ready += dt / 0.20 * self.quick;
            return;
        }
        let off = |side: usize| {
            let (p, t) = way.goal(stance[side], turns[side]);
            let f = &self.feet[side];
            let d = (p - f.at).with_y(0.).length() / way.scale;
            d / 0.12 + turn(f.turn, t).abs() / 0.42
        };
        // Who turns opens the foot on that side first, and the other follows.
        let round = turn(self.heading(), way.facing);
        let (a, b) = (off(0), off(1) + 1.6 * round.clamp(-0.5, 0.5));
        let recent = self.feet[0].down.min(self.feet[1].down) < 0.5 || self.quick > 1.2;
        // Finish coming to a stop properly; otherwise only move when it
        // would feel wrong to stay.
        let most = if recent || eager { 0.45 } else { 1. };
        if a.max(b) > most {
            self.next = Some(usize::from(b > a));
            self.ready = if recent { 0.4 } else { 0. };
        }
    }

    /// The foot about to be lifted for a small step, and how far the body
    /// has moved off it.
    pub fn leaving(&self) -> Option<(usize, f32)> {
        for side in 0..2 {
            if let Some(a) = &self.feet[side].air
                && !self.walking
            {
                return Some((side, 1. - 0.6 * reach((a.t - 0.55) / 0.45)));
            }
        }
        self.next.map(|side| (side, reach(self.ready)))
    }

    /// A small step on its way: which foot, how far along it is, and how long
    /// the step is for a figure of the rest size.
    pub fn going(&self, way: &Way) -> Option<(usize, f32, f32)> {
        if self.walking {
            return None;
        }
        (0..2).find_map(|side| {
            let f = &self.feet[side];
            let a = f.air.as_ref()?;
            let far = (f.at - a.from).with_y(0.).length() / way.scale;
            Some((side, a.t, far))
        })
    }

    /// Where a foot in the air comes down, in the world: its ankle once it is
    /// flat, the ground under it and how far the toes are up as it lands.
    pub fn landing(&self, side: usize) -> Option<(Vec3, Quat, f32)> {
        let f = &self.feet[side];
        let a = f.air.as_ref()?;
        Some((f.at, lay(f.normal, f.turn), a.toes_up))
    }

    /// The same for a stride: where the ankle will be, in the world, if the
    /// body stays where it is now, and how far along the foot is.
    pub fn arriving(&self, side: usize) -> Option<(Vec3, Quat, f32, f32)> {
        let a = self.feet[side].air.as_ref().filter(|_| self.walking)?;
        let (at, ground, up) = self.landing(side)?;
        Some((at - a.gone, ground, up, a.t))
    }

    /// How high the ground under a walking body is above its root, going by
    /// the places where the feet stand and will stand: a straight line over
    /// steps and bumps. For a figure of the rest size.
    pub fn level(&self, way: &Way) -> f32 {
        let [a, b] = [0, 1].map(|k| {
            let f = &self.feet[k];
            let p = (f.at - way.root) / way.scale;
            (p.dot(self.along()), p.y - ANKLE / f.normal.y)
        });
        let (back, front) = if a.0 < b.0 { (a, b) } else { (b, a) };
        let t = -back.0 / (front.0 - back.0).max(0.25);
        lerp(back.1, front.1, t.clamp(-0.6, 1.6))
    }

    /// How each foot is held now, in the world.
    pub fn soles(&self, s: &Skeleton, way: &Way) -> [Step; 2] {
        [0, 1].map(|side| {
            let f = &self.feet[side];
            match &f.air {
                None => {
                    let up = f.strike * (1. - smooth(f.settle));
                    let u = self.at(side);
                    let knee = if u < 0.72 { curve(&KNEE, u / 0.70) } else { 5. };
                    // The norm is for a full stride; who strolls hardly
                    // bends a leg that is down.
                    let full = smooth((self.speed - 0.25) / 0.85);
                    let knee = lerp(7., knee, self.amount * lerp(0.15, 1., full));
                    let knee = lerp(knee, run::knee(u / self.duty()), self.running());
                    let knee = lerp(knee, knee.max(13.), self.limp[side]);
                    Step::Down {
                        ankle: f.at,
                        ground: lay(f.normal, f.turn),
                        toes_up: up,
                        knee: knee.to_radians(),
                    }
                }
                Some(a) => self.flight(s, way, side, a),
            }
        })
    }

    fn flight(&self, s: &Skeleton, way: &Way, side: usize, a: &Air) -> Step {
        let f = &self.feet[side];
        let lasts = if self.walking {
            (1. - self.duty()) * self.period(s.broad) * self.swings(side)
        } else {
            a.long
        };
        let t = a.t;
        // It lands on the heel, toes up, so the ankle is behind where it
        // stands once the foot is flat.
        let heel = Sole::on_heel(s, a.toes_up);
        let front = Quat::from_rotation_y(f.turn) * Vec3::Z;
        let to = f.at + front * (heel.ankle.x * way.scale);
        // A stride swings through; a small step sets off and stops. Either
        // way it keeps the speed it left with for a moment.
        let far = (to - a.from).with_y(0.);
        let running = self.running();
        let (goes, sets_off, folds, high) = run::swing(self.speed, t);
        let go = lerp(curve(&WAY, t), goes, running);
        let go = lerp(smooth(t), go, a.stride);
        let first = lerp(8. * (WAY[1] - 0.012), sets_off, running) * a.stride;
        let lasts = lasts / a.haste;
        let kick = (a.speed.with_y(0.) * lasts).clamp_length_max(1.7 * way.scale);
        let flat = a.from.with_y(0.) + far * go + (kick - far * first) * (t * (1. - t).powi(3));
        // Round the leg that stands, not through it.
        let other = self.feet[1 - side].last.ankle.with_y(0.);
        let off = flat - other;
        let off = if off.length() > 1e-3 {
            off
        } else {
            front.any_orthonormal_vector() * 1e-3
        };
        let least = lerp(0.15, 0.07, a.stride) * way.scale;
        let r = off.length();
        let near = (1. - (r / (2. * least)).powi(2)).max(0.).powi(2) * (4. * t * (1. - t));
        let flat = other + off / r * (r * r + least * least * near).sqrt();
        let part = a.stride;
        let full = lerp(curve(&PITCH, t).to_radians(), folds, running);
        let ends = [0, 1].map(|i| lerp(PITCH[8 * i], run::ENDS[i], running).to_radians());
        // A step on the spot only peels the heel.
        let small = -0.42 * (t * PI).sin() * (1. - t);
        let shape = lerp(small, full, part);
        let first = lerp(0., ends[0], part);
        let fade = (1. - t).powi(3) * (1. + 3. * t);
        let mut pitch = shape + (a.pitch - first) * fade;
        pitch += (a.toes_up - part * ends[1]) * smooth((t - 0.45) / 0.55);
        pitch += (a.rate * lasts).clamp(-1.2, 1.2) * t * (1. - t).powi(4);
        let toes = a.toes * (1. - smooth(t / 0.32));
        let clear = lerp(curve(&CLEAR, t) * 0.01, high, running);
        let clear = lerp(0.042 * (t * PI).sin().powf(1.2), clear, part);
        // Along the line between the two places, and over what rises above it.
        let gone = (flat - a.from).with_y(0.).dot(far) / far.length_squared().max(1e-6);
        let gone = if far.length() > 0.04 {
            gone.clamp(0., 1.)
        } else {
            smooth(t)
        };
        let normal = a.normal.lerp(f.normal, smooth(gone)).normalize();
        let end =
            f.at + lay(f.normal, f.turn) * (Vec3::new(0., heel.ankle.y, heel.ankle.x) * way.scale);
        let low = end.y - Sole::height(s, heel.pitch, 0.) * way.scale / f.normal.y;
        let line = lerp(a.ground, low, gone);
        let under = (way.ground)(flat.x, flat.z);
        let floor = line.max(lerp(line, under, (t * PI).sin()));
        let mut y = clear + Sole::height(s, pitch, toes);
        let began = Sole::height(s, a.pitch, a.toes);
        y += ((a.from.y - a.ground) / way.scale * a.normal.y - began) * fade;
        let yaw = a.turn + (f.turn - a.turn) * smooth(t);
        Step::Up {
            ankle: flat.with_y(floor + y * way.scale / normal.y),
            turn: lay(normal, yaw) * Quat::from_rotation_x(-pitch),
            pitch,
            toes,
        }
    }

    /// Remembers how a foot was shown, so that it can leave from there.
    pub fn shown(&mut self, side: usize, ankle: Vec3, pitch: f32, toes: f32, dt: f32) {
        let l = &mut self.feet[side].last;
        let dt = dt.max(1e-4);
        *l = Shown {
            ankle,
            speed: ((ankle - l.ankle) / dt).clamp_length_max(6.),
            pitch,
            rate: ((pitch - l.pitch) / dt).clamp(-12., 12.),
            toes,
        };
    }

    /// Takes along whatever is kept in the world, as a boat does with those
    /// who stand in it.
    pub fn carry(&mut self, by: Vec3) {
        self.root += by;
        for f in &mut self.feet {
            f.at += by;
            f.last.ankle += by;
            if let Some(a) = &mut f.air {
                a.from += by;
                a.ground += by.y;
            }
        }
    }

    /// The figure's root was moved under a body that stays where it is.
    pub fn rooted(&mut self, by: Vec3) {
        self.root += by;
    }

    /// Moves everything after the figure was put somewhere else.
    pub fn jump(&mut self, way: &Way, stance: &[Vec2; 2], turns: [f32; 2]) {
        *self = Self::new(way, stance, turns);
    }

    /// How the pelvis rides over the legs of a walk.
    pub fn ride(&self, s: &Skeleton) -> Ride {
        let v = self.speed;
        let step = self.stride(s.broad);
        let long = (step / 0.68).min(1.35);
        let lead = self.lead(s);
        let hip = s.leg[0] + s.leg[1] + ANKLE;
        // Lowest just after a heel strike, with the front leg almost
        // straight; highest over the foot. Down a slope the foot in front
        // comes down lower.
        let front = ik::span(s.leg, 9_f32.to_radians());
        let heel = Sole::on_heel(s, self.toes_up() * smooth(step / 0.55));
        let low = (front * front - (lead + heel.ankle.x).powi(2))
            .max(0.01)
            .sqrt()
            + ANKLE
            + heel.ankle.y
            - 0.010 * long
            + self.climb.min(0.) * lead;
        let over = ik::span(s.leg, 10_f32.to_radians());
        // The hip over the standing leg is the higher one of the two.
        let tilt = lerp(0.080, 0.062, f32::from(u8::from(s.broad))) * long;
        let high = over + ANKLE - 0.003 - 0.9 * tilt * s.at(1, bone::THIGH).x;
        // Up a slope it is the leg behind that has to reach, from the hip
        // down to the toes it pushes off with.
        let pushes = self.duty() - 0.5;
        let share = 0.5 + 0.5 * (4. * PI * (pushes - 0.275)).cos();
        let behind = step - lead + v * self.period(s.broad) * pushes;
        let toe = tip(Sole::on_toes(s, 1.2).ankle, -self.climb.atan());
        let leg = ik::span(s.leg, 7_f32.to_radians());
        let far = (leg * leg - (behind - toe.x).powi(2)).max(0.01).sqrt() + toe.y + ANKLE
            - self.climb * behind;
        let steep = smooth(self.climb.abs() / 0.10);
        let low = lerp(low, low.min((far - share * high) / (1. - share)), steep);
        let high = lerp(high, high.min(low + 0.042), steep);
        let low = low.min(high - 0.004);
        let a = TAU * self.beat;
        let up = lerp(low, high, 0.5 + 0.5 * (2. * a - 4. * PI * 0.275).cos()) - hip;
        let walks = Ride {
            up,
            side: -0.024 * long.min(1.) * (a - TAU * 0.05).sin(),
            fore: 0.011 * long * (2. * a - 4. * PI * 0.07).sin(),
            yaw: 0.085 * long * a.cos(),
            list: -tilt * (a + 0.62).sin(),
            tilt: 0.022 * long * (2. * a - 4. * PI * 0.02).cos(),
        };
        let running = self.running();
        if running == 0. {
            return walks;
        }
        let mut runs = run::ride(s, v, self.period(s.broad), self.beat);
        runs.up += 0.6 * self.climb.min(0.) * lead;
        walks.lerp(&runs, running)
    }
}

/// The pelvis on its way: metres, and radians of turn to the left, left side
/// up and forward tilt.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    pub up: f32,
    pub side: f32,
    pub fore: f32,
    pub yaw: f32,
    pub list: f32,
    pub tilt: f32,
}

impl Ride {
    fn lerp(&self, o: &Self, t: f32) -> Self {
        Self {
            up: lerp(self.up, o.up, t),
            side: lerp(self.side, o.side, t),
            fore: lerp(self.fore, o.fore, t),
            yaw: lerp(self.yaw, o.yaw, t),
            list: lerp(self.list, o.list, t),
            tilt: lerp(self.tilt, o.tilt, t),
        }
    }
}

impl Foot {
    fn place(&mut self, way: &Way, (at, yaw): (Vec3, f32)) {
        let (h, n) = ik::contact(way.ground, Vec2::new(at.x, at.z), yaw, way.scale);
        self.normal = n;
        self.turn = yaw;
        // The ankle over a sole that lies on the slope.
        self.at = Vec3::new(at.x, h + ANKLE * way.scale / n.y, at.z);
    }

    /// Comes along on its toes with a body that has gone further than a leg
    /// can follow, most of all to the side.
    fn trail(&mut self, way: &Way, hip: Vec2, other: Vec3, aside: f32, running: f32) {
        let seen = |p: Vec3| {
            let d = (p - way.root) / way.scale;
            rotate(Vec2::new(d.x, d.z), -way.facing)
        };
        let (mut p, other) = (seen(self.at), seen(other));
        // So far apart, and so far out.
        let wide = lerp(0.26, 0.46, aside);
        p.x = p.x.clamp(-wide, wide);
        let apart = lerp(0.34, 0.62, aside);
        p.x =
            p.x.clamp(other.x - apart, other.x + apart)
                .clamp(-wide, wide);
        // A leg reaches back over the toes, but not over the edge of a shoe.
        let off = p - hip;
        let toes = rotate(Vec2::Y, self.turn - way.facing);
        let over = smooth((-off.normalize_or_zero().dot(toes) - 0.35) / 0.5);
        let most = lerp(lerp(0.40, 0.60, over), 0.80, running);
        // Before the body it only has to be waited for.
        let most = if off.y > 0. { most.max(0.52) } else { most };
        p = hip + off.clamp_length_max(most);
        let p = rotate(p, way.facing) * way.scale;
        let by = way.root + Vec3::new(p.x, 0., p.y) - self.at;
        self.at += by.with_y(0.).clamp_length_max(2.6 * way.scale * way.dt);
    }

    /// If it is in the air, lets go of where it was going and sets off anew
    /// from where it is, for as long as `long` on the spot.
    fn anew(&mut self, way: &Way, long: f32) {
        let l = self.last;
        if let Some(a) = &mut self.air {
            *a = Air {
                from: l.ankle,
                speed: l.speed,
                pitch: l.pitch,
                rate: l.rate,
                toes: l.toes,
                turn: a.turn + (self.turn - a.turn) * smooth(a.t),
                t: 0.,
                ground: (way.ground)(l.ankle.x, l.ankle.z),
                normal: a.normal.lerp(self.normal, smooth(a.t)),
                long,
                settled: false,
                ..*a
            };
        }
    }

    /// Ground may give or rise under a foot that stands: somebody digs, or
    /// lays a path.
    fn rest(&mut self, way: &Way, dt: f32) {
        let (at, normal) = (self.at, self.normal);
        self.place(way, (at, self.turn));
        let t = 1. - (-9. * dt).exp();
        self.at.y = lerp(at.y, self.at.y, t);
        self.normal = normal.lerp(self.normal, t).normalize();
    }
}

impl Way<'_> {
    /// A point left and forward of the body, and the way a foot turns there.
    fn goal(&self, at: Vec2, out: f32) -> (Vec3, f32) {
        let p = rotate(at, self.facing) * self.scale;
        (self.root + Vec3::new(p.x, 0., p.y), self.facing + out)
    }
}
