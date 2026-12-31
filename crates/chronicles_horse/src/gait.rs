//! How a horse goes. Walk, trot, canter and gallop are one cycle whose feet
//! fall at other moments, so each grows out of the one before. A hoof that is
//! down stays where it is in the world, and the leg over it is solved from
//! the ground up; one that is up goes to where it will next be needed.
//!
//! Beats, stride lengths and duty follow Dutto and others' review of equine
//! gaits (Animals 2019, 9, 763): a walk of four even beats at 0.7 to 1.1
//! strides a second, a diagonal trot at about 1.6, and duty factors that fall
//! from two thirds at a walk to a fifth at a gallop.
use crate::{lerp, rig::*, smooth, unit, wander};
use glam::{Mat3, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// What a horse is to do now. It is moved by whoever asks; the horse finds
/// the steps to it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    /// The middle of its feet on the ground, and which way it faces.
    pub at: Vec3,
    pub facing: f32,
    /// Forwards in metres a second; less than nothing backwards.
    pub speed: f32,
    /// Radians a second, to the left.
    pub turn: f32,
    /// How far it stands up on its hind legs, 0 to 1.
    pub rear: f32,
    /// How wide it opens its mouth to call.
    pub call: f32,
    /// How far its head is down in the grass.
    pub graze: f32,
    /// Something to look at: round to the left and up, in radians.
    pub look: Option<Vec2>,
    /// Held back by a hand on the rein, 0 to 1.
    pub held: f32,
    /// Spent, 0 to 1.
    pub blown: f32,
}

#[derive(Clone, Copy, Debug)]
struct Foot {
    /// On the ground in the world, and which way the toe points.
    at: Vec3,
    yaw: f32,
    /// How steep the ground is there, from heel to toe.
    slope: f32,
    /// Going from `at` to elsewhere: how far on the way.
    up: Option<f32>,
    /// Where in the swing of the gait it left the ground.
    from: f32,
    /// How bent the leg is for swinging, eased.
    bent: f32,
    /// Where the hoof is and how it is tipped, as drawn.
    shown: Vec3,
    tip: f32,
    load: f32,
}

/// One hoof coming down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub at: Vec3,
    /// 0 for a careful step, 1 for a gallop.
    pub hard: f32,
}

pub struct Horse {
    pub seed: u64,
    pub size: f32,
    clock: f64,
    /// 0 walk, 1 trot, 2 canter, 3 gallop, and everything between.
    gait: f32,
    wants: u8,
    phase: f32,
    /// Leads with the left at a canter.
    left: bool,
    feet: [Foot; 4],
    going: f32,
    ask: Ask,
    speed: f32,
    turn: f32,
    /// The ground under the fore and the hind feet.
    under: Vec2,
    neck: [f32; 4],
    look: Vec2,
    ears: [f32; 2],
    tail: [Vec2; 2],
    rests: [f32; 2],
    started: bool,
    pub pose: Pose,
}

struct Way {
    offs: [f32; 4],
    rate: f32,
    duty: f32,
    lift: f32,
    bounce: f32,
    pitch: f32,
    sinks: f32,
}

/// What a gait is at this speed. Left fore, right fore, left hind, right hind.
fn way(gait: u8, v: f32) -> Way {
    match gait {
        0 => Way {
            offs: [0.25, 0.75, 0., 0.5],
            rate: 0.46 + 0.31 * v,
            duty: (0.68 - 0.045 * v).max(0.56),
            lift: 0.085,
            bounce: 0.010,
            pitch: 0.012,
            sinks: 0.004,
        },
        1 => Way {
            offs: [0.5, 1.0, 0., 0.5],
            rate: 1.22 + 0.10 * v,
            duty: (0.50 - 0.028 * v).max(0.34),
            lift: 0.155,
            bounce: 0.034,
            pitch: 0.008,
            sinks: 0.018,
        },
        2 => Way {
            offs: [0.32, 0.62, 0., 0.32],
            rate: 1.42 + 0.035 * v,
            duty: (0.42 - 0.018 * v).max(0.27),
            lift: 0.190,
            bounce: 0.048,
            pitch: 0.070,
            sinks: 0.042,
        },
        _ => Way {
            offs: [0.42, 0.57, 0., 0.13],
            rate: 1.52 + 0.062 * v,
            duty: (0.36 - 0.013 * v).max(0.20),
            lift: 0.240,
            bounce: 0.042,
            pitch: 0.055,
            sinks: 0.072,
        },
    }
}

fn mixed(gait: f32, v: f32) -> Way {
    let i = (gait as u8).min(2);
    let t = gait - f32::from(i);
    let (a, b) = (way(i, v), way(i + 1, v));
    Way {
        offs: std::array::from_fn(|k| lerp(a.offs[k], b.offs[k], t)),
        rate: lerp(a.rate, b.rate, t),
        duty: lerp(a.duty, b.duty, t),
        lift: lerp(a.lift, b.lift, t),
        bounce: lerp(a.bounce, b.bounce, t),
        pitch: lerp(a.pitch, b.pitch, t),
        sinks: lerp(a.sinks, b.sinks, t),
    }
}

/// From what speed on it breaks into the next gait, and at what it falls back.
const UP: [f32; 3] = [2.2, 5.0, 8.4];
const DOWN: [f32; 3] = [1.8, 4.2, 7.4];

fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}

/// Eases `x` toward `to`.
fn ease(x: &mut f32, to: f32, rate: f32, dt: f32) {
    *x += (to - *x) * -(-rate * dt).exp_m1();
}

/// Where a hoof rests under the horse: the middle of its sole.
fn stand(k: usize) -> Vec3 {
    let j = rest(leg(k, HOOF));
    Vec3::new(j.x, 0., j.z + 0.035)
}

/// An axis system along `down`, facing `ahead` as well as it can.
fn frame(down: Vec3, ahead: Vec3) -> Mat3 {
    let y = -down.normalize_or(Vec3::NEG_Y);
    let x = y.cross(ahead).normalize_or(Vec3::X);
    Mat3::from_cols(x, y, x.cross(y))
}

impl Horse {
    pub fn new(seed: u64, size: f32) -> Self {
        let foot = Foot {
            at: Vec3::ZERO,
            yaw: 0.,
            slope: 0.,
            up: None,
            from: 0.,
            bent: 0.,
            shown: Vec3::ZERO,
            tip: 0.,
            load: 0.,
        };
        Self {
            seed,
            size,
            clock: f64::from(unit(seed, 3)) * 400.,
            gait: 0.,
            wants: 0,
            phase: unit(seed, 4),
            left: false,
            feet: [foot; 4],
            going: 0.,
            ask: Ask::default(),
            speed: 0.,
            turn: 0.,
            under: Vec2::ZERO,
            neck: [0.; 4],
            look: Vec2::ZERO,
            ears: [0.; 2],
            tail: [Vec2::ZERO; 2],
            rests: [0.; 2],
            started: false,
            pose: Pose::default(),
        }
    }

    /// Whether it was put down anywhere yet.
    pub fn stands(&self) -> bool {
        self.started
    }

    /// 0 walk, 1 trot, 2 canter, 3 gallop.
    pub fn gait(&self) -> f32 {
        self.gait
    }
    /// How far it is under way, 0 to 1.
    pub fn going(&self) -> f32 {
        self.going
    }
    pub fn phase(&self) -> f32 {
        self.phase
    }

    /// Where a point of the horse at rest is in the world.
    pub fn world(&self, p: Vec3) -> Vec3 {
        self.ask.at + Quat::from_rotation_y(self.ask.facing) * p * self.size
    }
    fn local(&self, p: Vec3) -> Vec3 {
        Quat::from_rotation_y(-self.ask.facing) * (p - self.ask.at) / self.size
    }

    /// The world itself is moved, and the horse with it.
    pub fn carry(&mut self, by: Vec3) {
        self.ask.at += by;
        for f in &mut self.feet {
            f.at += by;
            f.shown += by;
        }
        self.under += Vec2::splat(by.y);
    }

    /// Put down somewhere else.
    fn place(&mut self, ground: &dyn Fn(f32, f32) -> f32) {
        for k in 0..4 {
            let p = self.world(stand(k));
            let f = &mut self.feet[k];
            f.at = p.with_y(ground(p.x, p.z));
            (f.shown, f.yaw, f.up) = (f.at, self.ask.facing, None);
            (f.tip, f.bent, f.load) = (0., 0., 0.);
        }
        self.under = self.beneath(ground);
        self.started = true;
    }

    fn beneath(&self, ground: &dyn Fn(f32, f32) -> f32) -> Vec2 {
        let [a, b] = [0.40, -0.68].map(|z| {
            let p = self.world(Vec3::Z * z);
            ground(p.x, p.z)
        });
        Vec2::new(a, b)
    }

    /// A little later. Gives the hooves that came down.
    pub fn step(
        &mut self,
        dt: f32,
        ask: Ask,
        ground: &dyn Fn(f32, f32) -> f32,
    ) -> [Option<Beat>; 4] {
        let leapt = ask.at.distance(self.ask.at) > 2.5 + ask.speed.abs() * dt * 3.;
        self.ask = ask;
        if !self.started || leapt {
            self.place(ground);
        }
        let mut beats = [None; 4];
        if dt <= 0. {
            return beats;
        }
        let dt = dt.min(0.1);
        self.clock += f64::from(dt);
        ease(&mut self.speed, ask.speed, 12., dt);
        ease(&mut self.turn, ask.turn, 9., dt);
        let v = ask.speed.abs() / self.size;

        // Which gait.
        while self.wants < 3 && v > UP[usize::from(self.wants)] {
            self.wants += 1;
        }
        while self.wants > 0 && v < DOWN[usize::from(self.wants) - 1] {
            self.wants -= 1;
        }
        if self.gait <= 1. && self.wants >= 2 && ask.turn.abs() > 0.12 {
            // Into a bend it leads with the inner leg.
            let left = ask.turn > 0.;
            if left != self.left {
                (self.left, self.phase) = (left, (self.phase + 0.5).fract());
            }
        }
        let to = f32::from(self.wants);
        self.gait += (to - self.gait).clamp(-2.4 * dt, 2.2 * dt);
        let pace = v.max(0.75 * ask.turn.abs()).max(0.05);
        let w = mixed(self.gait, pace);
        let moves = v > 0.06 || ask.turn.abs() > 0.10;
        ease(&mut self.going, f32::from(moves), 5., dt);
        if moves {
            self.phase = (self.phase + w.rate * dt).fract();
        }

        let under = self.beneath(ground);
        ease(&mut self.under.x, under.x, 11., dt);
        ease(&mut self.under.y, under.y, 11., dt);

        self.feet(dt, &w, moves, ground, &mut beats);
        self.body(dt, &w);
        beats
    }

    /// The offset of a leg in the cycle, whichever side leads.
    fn off(&self, w: &Way, k: usize) -> f32 {
        w.offs[if self.left { k ^ 1 } else { k }]
    }

    fn feet(
        &mut self,
        dt: f32,
        w: &Way,
        moves: bool,
        ground: &dyn Fn(f32, f32) -> f32,
        beats: &mut [Option<Beat>; 4],
    ) {
        let fast = smooth(self.gait / 3.);
        let stance = w.duty / w.rate;
        let ahead = |s: &Self, k: usize, t: f32| {
            let mut p = stand(k);
            // At speed the feet fall nearer to one line, and further under.
            p.x *= lerp(0.88, 0.45, fast);
            p.z += if k < 2 {
                lerp(-0.045, -0.07, fast)
            } else {
                lerp(0.02, 0.10, fast)
            };
            let half = Quat::from_rotation_y(s.ask.facing + 0.5 * s.ask.turn * t);
            let turned = Quat::from_rotation_y(s.ask.facing + s.ask.turn * t);
            let mid = s.ask.at + half * Vec3::Z * s.ask.speed * t;
            (mid + turned * p * s.size, s.ask.facing + s.ask.turn * t)
        };
        let busy = self.feet.iter().any(|f| f.up.is_some());
        let mut free = !moves && !busy;
        for k in [2, 0, 3, 1] {
            let p = (self.phase - self.off(w, k)).rem_euclid(1.);
            let swing = ((p - w.duty) / (1. - w.duty)).clamp(0., 1.);
            let down = p < w.duty;
            let mut f = self.feet[k];
            let was = f.up;
            match f.up {
                None if moves && !down => {
                    f.up = Some(0.);
                    f.from = swing.min(0.8);
                }
                None if free => {
                    let home = self.world(stand(k));
                    let off = Vec2::new(home.x - f.at.x, home.z - f.at.z).length();
                    let yaw = (self.ask.facing - f.yaw + PI).rem_euclid(TAU) - PI;
                    if off > 0.075 * self.size || yaw.abs() > 0.22 {
                        (f.up, f.from) = (Some(0.), -1.);
                        free = false;
                    }
                }
                Some(s) => {
                    // By the beat if there is one, else in its own time.
                    let s = if moves && !down {
                        if f.from < 0. {
                            f.from = swing.min(0.8);
                        }
                        s.max((swing - f.from) / (1. - f.from))
                    } else if moves {
                        1.
                    } else {
                        s + dt / 0.40
                    };
                    f.up = (s < 1.).then_some(s);
                }
                None => {}
            }
            let (to, yaw) = if moves {
                let s = f.up.unwrap_or(1.);
                let left = (1. - s) * (1. - w.duty) / w.rate;
                ahead(self, k, left + 0.5 * stance)
            } else {
                (self.world(stand(k)), self.ask.facing)
            };
            if let Some(s) = f.up {
                let to = to.with_y(ground(to.x, to.z));
                let e = smooth(s) * 0.7 + 0.3 * s * s * (3. - 2. * s) * (1. + 0.25 * (1. - s) * s);
                let e = e.min(1.);
                let high = if moves { w.lift } else { 0.055 } * if k < 2 { 1. } else { 0.86 };
                // Up quickly, and down at last without a slap.
                let arc = 6.75 * s * (1. - s) * (1. - s) * 0.72 + 1.12 * s * (1. - s);
                let mut at = f.at.lerp(to, e);
                at.y = at.y.max(ground(at.x, at.z)) + high * arc * self.size;
                f.shown = at;
                let much = if moves {
                    lerp(0.75, 1.55, smooth(self.gait / 2.))
                } else {
                    0.5
                };
                let curl = |s: f32| {
                    if s < 0.32 {
                        lerp(0.42, 1., smooth(s / 0.32))
                    } else {
                        lerp(1., -0.09, smooth((s - 0.32) / 0.56))
                            + 0.09 * smooth((s - 0.88) / 0.12)
                    }
                };
                let tip = much * curl(s);
                ease(&mut f.tip, tip, 45., dt);
                ease(
                    &mut f.bent,
                    smooth(s * 3.5) * smooth((1. - s) * 2.6),
                    30.,
                    dt,
                );
                ease(&mut f.load, 0., 26., dt);
            } else {
                if was.is_some() {
                    f.at = to.with_y(ground(to.x, to.z));
                    f.yaw = yaw;
                    let toe = Quat::from_rotation_y(yaw) * Vec3::Z * 0.09 * self.size;
                    let rise = ground(f.at.x + toe.x, f.at.z + toe.z)
                        - ground(f.at.x - toe.x, f.at.z - toe.z);
                    f.slope = (rise / (0.18 * self.size)).atan().clamp(-0.5, 0.5);
                    beats[k] = Some(Beat {
                        at: f.at,
                        hard: if moves { 0.18 + 0.82 * fast } else { 0.05 },
                    });
                }
                f.shown = f.at;
                let s = if moves { (p / w.duty).min(1.) } else { 0.4 };
                // The heel leaves the ground first, and the toe last.
                let roll = lerp(0.32, 0.65, fast) * smooth((s - 0.70) / 0.30);
                let cocked = if k >= 2 { 0.62 * self.rests[k - 2] } else { 0. };
                ease(&mut f.tip, if moves { roll } else { cocked }, 40., dt);
                ease(&mut f.bent, 0., 30., dt);
                let bears = if moves {
                    (PI * s).sin() * lerp(0.10, 0.50, fast)
                } else {
                    0.
                };
                ease(&mut f.load, bears, 34., dt);
            }
            self.feet[k] = f;
        }
    }

    #[allow(clippy::too_many_lines)] // One body, from the loins to the lips.
    fn body(&mut self, dt: f32, w: &Way) {
        let ask = self.ask;
        let going = self.going;
        let (g, phase) = (self.gait, self.phase);
        let turns = |n: f32, from: f32| (TAU * n * (phase - from)).cos();
        // How much of each gait there is.
        let part = |i: f32| (1. - (g - i).abs()).max(0.) * going;
        let (walk, trot, canter, gallop) = (part(0.), part(1.), part(2.), part(3.));
        let fast = smooth(g / 3.) * going;
        let calm = 1. - going;
        let slow = |key: u64, rate: f64| wander(self.seed, key, self.clock * rate);

        // Resting one hind leg and then the other.
        let shift = slow(11, 0.075);
        for (k, r) in self.rests.iter_mut().enumerate() {
            let on = if k == 0 { shift > 0.30 } else { shift < -0.30 };
            ease(r, f32::from(on && going < 0.05 && ask.rear < 0.01), 2.2, dt);
        }
        let cocked = self.rests[0] - self.rests[1];

        let y = -w.bounce
            * (walk * turns(2., 0.12)
                + trot * turns(2., 0.5 * w.duty)
                + canter * turns(1., 0.46)
                + gallop * turns(1., 0.40));
        // Nose up is less than nothing.
        let pitch = -w.pitch * (walk * turns(2., 0.30) + (canter + gallop) * turns(1., 0.16));
        let tuck = 0.17 * gallop * turns(1., 0.93) + 0.09 * canter * turns(1., 0.95);
        let sway = (walk * 0.022 + trot * 0.010) * (TAU * phase).sin();
        let lean = (self.speed * self.turn / 9.8).atan().clamp(-0.30, 0.30) * 0.62;

        let high = self.under - Vec2::splat(ask.at.y);
        let slope = ((high.x - high.y) / (1.08 * self.size))
            .atan()
            .clamp(-0.6, 0.6);
        let breath = (TAU as f64 * self.clock * f64::from(0.22 + 0.9 * ask.blown)).sin() as f32;

        let rear = smooth(ask.rear);
        let mut p = Pose::default();
        let up = 0.5 * (high.x + high.y) / self.size + y
            - w.sinks * going
            - 0.006 * cocked.abs()
            - 0.02 * rear;
        let hips = rest(leg(2, UPPER)) * Vec3::new(0., 1., 1.);
        let loin = rest(LOIN);
        let level =
            Quat::from_rotation_z(-lean + 0.014 * cocked + 0.6 * sway) * rx(pitch - 0.88 * slope);
        let mut at = Vec3::new(0.030 * cocked, loin.y + up, loin.z);
        at += Quat::from_rotation_z(-lean) * Vec3::Y * 1.2 - Vec3::Y * 1.2;
        at.z += 0.16 * slope;
        // Up on the hind legs it turns about the hips.
        let stands = rx(-0.86 * rear);
        let pivot = at + level * (hips - loin);
        at = pivot + stands * (at - pivot) + Vec3::new(0., 0.02, 0.10) * rear;
        p.0[LOIN] = Moved::about(loin, at, stands * level);
        let bend = (self.turn * 0.10).clamp(-0.12, 0.12);
        p.hang(
            PELVIS,
            Quat::from_rotation_y(-bend + sway) * rx(tuck + 0.10 * rear),
        );
        p.hang(
            CHEST,
            Quat::from_rotation_y(bend - 0.7 * sway) * rx(-0.45 * tuck + 0.10 * smooth(ask.graze)),
        );
        p.hang(BARREL, Quat::IDENTITY);
        let puff = breath * (0.008 + 0.014 * ask.blown);
        p.0[BARREL].size = Vec3::new(1. + puff, 1. + 0.3 * puff, 1.);
        let mid = rest(BARREL);
        let b = p.0[BARREL];
        p.0[BARREL].shift += b.turn * (mid - mid * b.size);

        // The neck balances: out and down at speed, nodding with the stride.
        let nod = walk * 0.045 * turns(2., 0.34)
            + canter * 0.075 * turns(1., 0.70)
            + gallop * 0.085 * turns(1., 0.62)
            + trot * 0.012 * turns(2., 0.2);
        let low = 0.10 * walk + 0.02 * trot + 0.12 * canter + 0.34 * gallop + 0.20 * ask.blown
            - 0.16 * ask.held
            + calm * (0.10 + 0.13 * slow(12, 0.11))
            - 0.22 * rear;
        let graze = smooth(ask.graze);
        let crop = graze * (0.05 * slow(13, 0.7) + 0.02 * (self.clock * 5.).sin() as f32);
        let level = pitch - 0.88 * slope - 0.86 * rear;
        let goal = [
            low * 0.55 + nod - 0.6 * level * (1. - graze) + graze * 0.92 + crop,
            low * 0.30 + 0.4 * nod - 0.2 * level * (1. - graze) + graze * 0.80 + crop,
            low * 0.15 + 0.20 * ask.held * (1. - graze) + graze * 0.66,
            -0.9 * (low + nod * 0.7) + 0.16 * ask.held
                - 0.10 * gallop
                - graze * 1.72
                - 0.30 * ask.call,
        ];
        for (n, to) in self.neck.iter_mut().zip(goal) {
            ease(n, to, if graze > 0.01 { 3.2 } else { 9. }, dt);
        }
        let glance = Vec2::new(0.42 * slow(14, 0.21), 0.10 * slow(15, 0.17))
            * calm
            * (1. - graze)
            * (1. - ask.held);
        let to = ask.look.map_or(glance, |l| {
            l.clamp(Vec2::new(-1.2, -0.4), Vec2::new(1.2, 0.5))
        });
        let to = to + Vec2::new((self.turn * 0.34).clamp(-0.5, 0.5), 0.);
        ease(&mut self.look.x, to.x, 3.4, dt);
        ease(&mut self.look.y, to.y, 3.4, dt);
        for (i, share) in [0.30, 0.28, 0.20].into_iter().enumerate() {
            let turn =
                Quat::from_rotation_y(self.look.x * share) * rx(self.neck[i] - self.look.y * 0.2);
            p.hang(NECK[i], turn);
        }
        p.hang(
            HEAD,
            Quat::from_rotation_y(0.22 * self.look.x)
                * Quat::from_rotation_z(0.10 * self.look.x)
                * rx(self.neck[3] - 0.4 * self.look.y),
        );
        let chews = graze * (0.5 + 0.5 * (self.clock * 8.5).sin() as f32) * 0.07;
        let lips = calm * 0.02 * slow(16, 0.6).max(0.);
        p.hang(JAW, rx(0.24 * ask.call.clamp(0., 1.) + chews + lips));

        // Ears: forward when it listens, back when it runs or is angry.
        for (k, ear) in self.ears.iter_mut().enumerate() {
            let alone = slow(20 + k as u64, 0.42);
            let flick = smooth((slow(24 + k as u64, 1.7).abs() - 0.72) * 6.);
            let to = 0.10 + 0.55 * alone * calm + 0.5 * flick
                - 0.55 * gallop
                - 0.25 * canter
                - 0.35 * ask.blown
                + 0.3 * rear;
            ease(ear, to.clamp(-0.9, 0.6), 11., dt);
            let x = if k == 0 { 1. } else { -1. };
            p.hang(
                EARS[k],
                Quat::from_rotation_y(x * (0.25 - 0.9 * *ear)) * rx(0.32 * *ear),
            );
        }
        // The mane lifts from the neck and falls back on it.
        for (i, b) in MANE.into_iter().enumerate() {
            let beat = 1. - turns(if g < 1.5 { 2. } else { 1. }, 0.55 + 0.05 * i as f32);
            let blows = 0.5 + 0.5 * wander(self.seed, 30 + i as u64, self.clock * 3.1);
            let out = going * (0.05 * walk + 0.10 * trot + 0.17 * canter + 0.24 * gallop) * beat
                + 0.10 * fast * blows
                + 0.015 * blows;
            p.hang(
                b,
                Quat::from_rotation_z(-out) * rx(0.42 * fast * (0.8 + 0.3 * blows)),
            );
        }
        // The tail streams behind, or swishes at flies.
        let swish = {
            let a = slow(40, 0.33);
            smooth((a.abs() - 0.35) * 4.) * (self.clock * 4.6).sin() as f32 * calm
        };
        let lifts = 0.05 + 0.10 * walk + 0.36 * trot + 0.56 * canter + 0.78 * gallop + 0.35 * rear;
        let side = 0.55 * swish + 0.10 * going * (TAU * phase).sin()
            - 0.35 * self.turn.clamp(-1., 1.) * going;
        let was = self.tail[0];
        ease(&mut self.tail[0].x, side, 7., dt);
        ease(
            &mut self.tail[0].y,
            lifts + 0.10 * going * turns(if g < 1.5 { 2. } else { 1. }, 0.1),
            5.,
            dt,
        );
        ease(&mut self.tail[1].x, was.x, 5., dt);
        ease(&mut self.tail[1].y, was.y, 4., dt);
        // It hangs plumb however steep the croup is.
        let croup = level + tuck;
        for (i, b) in TAIL.into_iter().enumerate() {
            let near = self.tail[usize::from(i > 1)];
            let (l, s) = (
                [0.62, 0.34, 0.14, 0.02, -0.10][i],
                [0.35, 0.30, 0.28, 0.24, 0.20][i],
            );
            let plumb = if i == 1 { -0.75 * croup } else { 0. };
            p.hang(
                b,
                Quat::from_rotation_z(near.x * s) * rx(near.y * l + plumb),
            );
        }

        for k in 0..4 {
            self.leg(&mut p, k, rear);
        }
        self.pose = p;
    }

    /// Solves one leg from the hoof to the body.
    fn leg(&self, p: &mut Pose, k: usize, rear: f32) {
        let f = &self.feet[k];
        let fore = k < 2;
        let [blade, upper, lower, cannon, pastern, hoof] = std::array::from_fn(|i| leg(k, i));
        let trunk = p.0[if fore { CHEST } else { PELVIS }];
        let yaw = Quat::from_rotation_y((f.yaw - self.ask.facing + PI).rem_euclid(TAU) - PI);
        let yaw = if f.up.is_some() {
            yaw.slerp(Quat::IDENTITY, smooth(f.up.unwrap_or(0.) * 1.5))
        } else {
            yaw
        };
        let mut sole = self.local(f.shown);
        let (mut tip, mut bent, load) = (f.tip - f.slope, f.bent, f.load);
        let mut aim = yaw;
        if fore && rear > 0. {
            // In the air it strikes out with one and then the other.
            let paw = (self.clock * 5.2).sin() as f32 * side(k);
            let there = trunk.point(stand(k) + Vec3::new(0., 0.40 + 0.09 * paw, 0.16 + 0.10 * paw));
            let much = smooth(rear * 2.2);
            sole = sole.lerp(there, much);
            tip = lerp(tip, 1.25, much);
            bent = lerp(bent, 1., much);
            aim = aim.slerp(trunk.turn, much * 0.4);
        }
        // The hoof rolls over its toe.
        let toe = Vec3::new(0., 0., 0.062);
        let turned = aim * rx(tip);
        let base = stand(k);
        let mut joint =
            sole + aim * rx(-f.slope) * toe - turned * toe + turned * (rest(hoof) - base);
        let bend = tip * 0.80 - load * (1. - bent);
        let holds = aim * rx(bend);
        let mut fetlock = joint + holds * (rest(pastern) - rest(hoof));

        // The blade glides on the ribs, forward with the leg.
        if fore {
            let far = trunk.turn.inverse() * (fetlock - trunk.point(rest(pastern)));
            let a = (-0.42 * far.z - 0.10 * far.y).clamp(-0.30, 0.26);
            p.0[blade] = Moved::about(rest(blade), trunk.point(rest(blade)), trunk.turn * rx(a));
        } else {
            p.0[blade] = trunk;
        }
        let top = p.0[blade].point(rest(upper));
        let bones = [
            rest(lower) - rest(upper),
            rest(cannon) - rest(lower),
            rest(pastern) - rest(cannon),
        ];
        // How far the two joints between are bent by `u`.
        let folds = |u: f32| -> [f32; 2] {
            if fore {
                let elbow = -u * lerp(1., 0.62, bent);
                [elbow, elbow + u.max(0.) * lerp(0.03, 1.55, bent)]
            } else {
                // Stifle and hock are tied together and bend as one.
                [u, u - 0.96 * u]
            }
        };
        let chain = |u: f32| {
            let [a, b] = folds(u);
            bones[0] + rx(a) * bones[1] + rx(b) * bones[2]
        };
        let (mut low, mut high) = if fore { (-0.92, 2.1) } else { (-0.62, 1.75) };
        let want = fetlock.distance(top);
        let longest = chain(low).length();
        if want > longest {
            // It is left behind: the hoof comes off the ground.
            let back = top + (fetlock - top) * (longest / want);
            joint += back - fetlock;
            fetlock = back;
        }
        let want = want.min(longest);
        for _ in 0..18 {
            let mid = 0.5 * (low + high);
            if chain(mid).length() > want {
                low = mid;
            } else {
                high = mid;
            }
        }
        let u = 0.5 * (low + high);
        let made = chain(u);
        let ahead = trunk.turn * Vec3::Z;
        let a = Quat::from_mat3(&(frame(fetlock - top, ahead) * frame(made, Vec3::Z).transpose()))
            .normalize();
        let [e, c] = folds(u);
        p.0[upper] = Moved::about(rest(upper), top, a);
        if !fore {
            p.0[blade] = Moved::about(rest(blade), top, trunk.turn.slerp(a, 0.82));
        }
        let at = p.0[upper].point(rest(lower));
        p.0[lower] = Moved::about(rest(lower), at, a * rx(e));
        let at = p.0[lower].point(rest(cannon));
        p.0[cannon] = Moved::about(rest(cannon), at, a * rx(c));
        p.0[pastern] = Moved::about(rest(pastern), fetlock, holds);
        p.0[hoof] = Moved::about(rest(hoof), joint, turned);
    }

    /// The sole of a hoof in the world, as it is drawn.
    pub fn sole(&self, k: usize) -> Vec3 {
        self.world(self.pose.0[leg(k, HOOF)].point(stand(k)))
    }
    /// Whether a hoof is on the ground.
    pub fn down(&self, k: usize) -> bool {
        self.feet[k].up.is_none()
    }
    /// How the back moves under a saddle.
    pub fn back(&self) -> Moved {
        self.pose.0[CHEST]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: f32, _: f32) -> f32 {
        0.
    }

    /// Rides along at the speeds given, each for so many seconds.
    fn ride(
        plan: &[(f32, f32, f32)],
        ground: &dyn Fn(f32, f32) -> f32,
        mut see: impl FnMut(&Horse, &[Option<Beat>; 4], f32),
    ) {
        let mut h = Horse::new(5, 1.);
        let mut ask = Ask::default();
        let dt = 1. / 60.;
        for &(speed, turn, long) in plan {
            for _ in 0..(long / dt) as usize {
                ask.speed += (speed - ask.speed).clamp(-5. * dt, 4. * dt);
                ask.turn += (turn - ask.turn).clamp(-3. * dt, 3. * dt);
                ask.facing += ask.turn * dt;
                ask.at += Quat::from_rotation_y(ask.facing) * Vec3::Z * ask.speed * dt;
                ask.at.y = ground(ask.at.x, ask.at.z);
                let b = h.step(dt, ask, ground);
                see(&h, &b, dt);
            }
        }
    }

    const PLAN: &[(f32, f32, f32)] = &[
        (0., 0., 2.),
        (1.6, 0., 4.),
        (3.4, 0.3, 4.),
        (6., 0., 4.),
        (11., -0.2, 4.),
        (3.2, 0., 3.),
        (0., 0., 4.),
        (0., 0.8, 3.),
        (-0.9, 0., 3.),
        (0., 0., 2.),
    ];

    #[test]
    fn a_hoof_on_the_ground_does_not_slide() {
        // On steep hills a gallop overreaches now and then.
        for (name, ground, few, most) in [
            ("flat", &flat as &dyn Fn(f32, f32) -> f32, 50, 0.09),
            (
                "hills",
                &|x: f32, z: f32| 0.35 * (x * 0.4).sin() + 0.5 * (z * 0.23).cos(),
                28,
                0.13,
            ),
        ] {
            let mut last = [None; 4];
            let (mut worst, mut slid) = (0_f32, 0);
            let mut n = 0;
            ride(PLAN, ground, |h, _, _| {
                for (k, last) in last.iter_mut().enumerate() {
                    let toe = h.world(h.pose.0[leg(k, HOOF)].point(stand(k) + Vec3::Z * 0.062));
                    let now = h.down(k).then_some(toe);
                    if let (Some(a), Some(b)) = (*last, now) {
                        n += 1;
                        let d: f32 = Vec3::distance(a, b);
                        worst = worst.max(d);
                        slid += usize::from(d > 0.006);
                    }
                    *last = now;
                }
            });
            assert!(slid * few < n, "{name}: {slid} of {n} slid, worst {worst}");
            assert!(worst < most, "{name}: {worst}");
        }
    }

    #[test]
    fn joints_bend_the_way_a_horse_s_do_and_never_jerk() {
        let mut last: Option<Pose> = None;
        ride(PLAN, &flat, |h, _, dt| {
            let j = |k, part| h.pose.joint(leg(k, part));
            for k in 0..4 {
                let (a, b, c) = (j(k, LOWER), j(k, CANNON), j(k, PASTERN));
                let bend = (b - a).normalize().cross((c - b).normalize()).x;
                // Knees fold back and hocks forward.
                if k < 2 {
                    assert!(bend > -0.25, "a knee bends {bend}");
                } else {
                    assert!(bend < 0.12, "a hock bends {bend}");
                }
                assert!(
                    h.sole(k).y > -0.03,
                    "a hoof is {} under the ground",
                    -h.sole(k).y
                );
            }
            if let Some(last) = &last {
                for b in 0..COUNT {
                    let d = h.pose.joint(b).distance(last.joint(b));
                    assert!(d / dt < 16., "bone {b} goes at {}", d / dt);
                }
            }
            last = Some(h.pose);
        });
    }

    #[test]
    fn every_gait_has_its_own_beat() {
        let order = |speed: f32| {
            let mut out = Vec::new();
            let mut t = 0.;
            ride(&[(speed, 0., 8.)], &flat, |_, b, dt| {
                t += dt;
                for (k, b) in b.iter().enumerate() {
                    if b.is_some() && t > 5. {
                        out.push((k, t));
                    }
                }
            });
            out
        };
        // A walk: every foot by itself, the hind before the fore on its side.
        let walk = order(1.6);
        for w in walk.windows(5) {
            assert_eq!(w[0].0, w[4].0);
            if w[0].0 >= 2 {
                assert_eq!(w[1].0, w[0].0 - 2);
            }
        }
        // A trot: two by two across.
        let trot = order(3.4);
        let pairs = trot.windows(2).filter(|w| w[1].1 - w[0].1 < 0.03).count();
        assert!(pairs * 2 + 2 >= trot.len(), "{trot:?}");
        // A gallop: more than one stride and a half a second, five metres each.
        let gallop = order(11.);
        let strides = gallop.iter().filter(|g| g.0 == 2).count() as f32 / 3.;
        assert!((1.8..2.6).contains(&strides), "{strides}");
    }

    #[test]
    fn it_can_stand_on_its_hind_legs() {
        let mut h = Horse::new(1, 1.);
        let mut ask = Ask::default();
        for i in 0..240 {
            ask.rear = smooth(i as f32 / 60.) * smooth((240. - i as f32) / 60.);
            h.step(1. / 60., ask, &flat);
            if i == 120 {
                assert!(h.pose.joint(HEAD).y > 2.3, "{}", h.pose.joint(HEAD));
                assert!(h.sole(0).y > 0.5 && h.sole(2).y.abs() < 0.03);
            }
        }
        assert!(h.sole(0).y.abs() < 0.03, "{}", h.sole(0));
    }
}
