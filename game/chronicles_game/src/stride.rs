//! How figures get about: each by themselves after the place the world has
//! for them, or two as one.
//!
//! Everybody's way is settled before any body moves. Two who go hand in hand,
//! or one of whom is carried, are led in one go here, and their bodies move
//! together afterwards: hands that hold each other must not be a frame apart.
//! Who does what with whom is `talk::together`'s to say.
use super::*;
use chronicles_motion::math::turn;
use chronicles_motion::pass::{self, LIES, ROOM, dodge, press, rejoin, stroll};
use chronicles_motion::swivel::Manner;
use talk::{Pair, Role};

/// The longest step two who hold each other take at once.
const STEP: f32 = 1. / 60.;

/// What a frame brings to somebody.
#[derive(Clone, Copy, Default)]
pub(super) struct Stride {
    /// Seconds that pass for this body.
    pub passed: f32,
    /// Where the world has them, and how far that has moved.
    pub position: Vec3,
    pub moved: Vec3,
    /// They were put somewhere else.
    pub jumped: bool,
    pub place: Place,
    pub travel: Travel,
    pub level: f32,
    /// They stand on something level, such as a deck or the studio's floor.
    pub flat: bool,
    pub afloat: bool,
    pub ask: chronicles_motion::person::Ask,
    /// The face as far as it has eased, and what the eyes are meant to do.
    pub eased: face::Expression,
    pub gaze: Vec2,
}

/// A step on round others, or back to their own way.
fn sidle(aside: &mut Vec3, pace: &mut Vec3, past: Option<Vec3>, dt: f32) {
    match past {
        Some(by) => dodge(aside, pace, by, dt),
        None => rejoin(aside, pace, dt),
    }
}

/// Where everybody is drawn as the frame begins, for those who have to get
/// past them.
pub(super) struct Crowd<'a> {
    pub at: Vec<Option<Vec3>>,
    /// Who lies on the ground, from the feet to the head.
    pub lies: Vec<Option<[Vec3; 2]>>,
    /// Where there is room to stand.
    pub open: &'a dyn Fn(Vec3) -> bool,
}

impl Crowd<'_> {
    /// How far from `home` somebody at `at` has to be who goes on with
    /// `speed`, so as not to walk through anybody but those of their own.
    /// Nothing if nobody is in their way.
    fn past(&self, at: Vec3, home: Vec3, speed: Vec3, own: &[usize], room: f32) -> Option<Vec3> {
        let count = self.at.len();
        let all = || (0..count).filter(|i| !own.contains(i));
        let wide = LIES + room - ROOM;
        // As far to that side as there is room where they are now.
        let fits = |by: Vec3| {
            let mut less = [1., 0.7, 0.4].into_iter().map(|k| by * k);
            less.find(|by| (self.open)(home + *by)).unwrap_or_default()
        };
        let over = |them| pass::skirt(home, speed, them, wide, self.open).map(fits);
        let lying = all().filter_map(|i| self.lies[i]).find_map(over);
        lying.or_else(|| {
            let others = all().filter_map(|i| self.at[i].filter(|_| self.lies[i].is_none()));
            pass::round(at, home, speed, others, room).filter(|by| (self.open)(home + *by))
        })
    }
}

impl Pose {
    /// Whether they go faster than anybody walks.
    pub(crate) fn hurries(&self) -> bool {
        self.trail.runs()
    }

    /// Goes on by itself: after the place in the world, a step or two toward
    /// somebody and back again, and round to what it goes to or faces.
    pub(super) fn goes(
        &mut self,
        running: bool,
        dt: f32,
        wall: f32,
        afloat: &dyn Fn(Vec3) -> bool,
        (who, crowd): (Option<usize>, &Crowd),
    ) {
        let Stride {
            passed,
            position,
            jumped,
            ..
        } = self.stride;
        let direction = self.direction;
        if passed > 0. {
            self.trail.step(position, self.facing, passed);
            self.body.runs(self.trail.runs());
        }
        let bound = self.trail.heading().filter(|_| !jumped && running);
        // Whoever comes to somebody who needs them turns to them as they slow
        // down, and takes the last steps as fast.
        let aids = direction.aids.is_some();
        let slows = direction.toward.is_some() && self.trail.speed.length() < 1.7;
        let faces = direction.fights && direction.toward.is_some();
        let bound = bound.filter(|_| !(aids && slows || faces && self.trail.speed.length() < 2.6));

        // Who has somebody at the back turns round before they go there.
        let back = direction.toward.map_or(0., |to| {
            let to = to - self.at();
            turn(self.facing, to.x.atan2(to.z)).abs()
        });
        let goal = if back > 1.1 {
            self.aside
        } else {
            direction.aside
        };
        // Whoever goes somewhere walks round those who are in the way. Who
        // stands at their own place is walked round. Skip O(N) checks for far LOD.
        let own = direction.aside == Vec3::ZERO && !direction.awake && !direction.fights;
        let moves = self.trail.speed.length() > 0.15 || self.aside != Vec3::ZERO;
        let near = self.lod <= 1;
        let dodge_move = if near && own && moves {
            who.map(|i| {
                let own_ids = [i, direction.aids.unwrap_or(i)];
                crowd.past(self.at(), self.home(), self.trail.speed, &own_ids, ROOM)
            })
        } else {
            None
        };
        let separate_idle = if near
            && own
            && !moves
            && direction.toward.is_none()
            && direction.aids.is_none()
            && !direction.yields
        {
            // Stationary personal-space separation so idle NPCs never visually clip together.
            who.and_then(|i| {
                let my_pos = self.at();
                let mut push = Vec3::ZERO;
                let mut closest = 0.65_f32 * 0.65_f32;
                for (j, other) in crowd.at.iter().enumerate() {
                    if j == i || crowd.lies.get(j).is_some_and(Option::is_some) {
                        continue;
                    }
                    let Some(op) = *other else { continue };
                    let delta = (my_pos - op).with_y(0.);
                    let d2 = delta.length_squared();
                    if d2 < closest {
                        closest = d2;
                        let dir = if d2 > 0.0001 {
                            delta / d2.sqrt()
                        } else {
                            let angle = (i as f32) * 2.399_963_2;
                            Vec3::new(angle.cos(), 0., angle.sin())
                        };
                        push = dir * (0.65 - d2.sqrt()).min(0.40);
                    }
                }
                (push.length_squared() > 0.0004 && (crowd.open)(self.stride.position + push))
                    .then_some(push)
            })
        } else {
            None
        };
        if jumped {
            (self.aside, self.pace) = default();
        } else if let Some(past) = dodge_move {
            sidle(&mut self.aside, &mut self.pace, past, passed.min(0.1));
        } else if let Some(push) = separate_idle {
            sidle(&mut self.aside, &mut self.pace, Some(push), passed.min(0.1));
        } else if aids || direction.yields {
            press(&mut self.aside, &mut self.pace, goal, passed.min(0.1));
        } else {
            stroll(&mut self.aside, &mut self.pace, goal, passed.min(0.1));
        }
        let stand = self.at();
        // Nobody is turned: they come round, each as nimbly as they are.
        let stiff = if self.trail.brisk { 0. } else { self.stiff() };
        let afoot = if self.trail.brisk {
            Manner::LED
        } else {
            Manner::AFOOT.slower(stiff)
        };
        let still = Manner::STANDING.slower(stiff);
        if jumped {
            self.swivel = default();
        }
        let from = self.facing;
        self.bound = None;
        let mut took = passed;
        if let Some(yaw) = bound {
            // Round somebody they look where they go.
            let way = self.trail.speed + self.pace;
            let yaw = if own && way.length() > 0.4 {
                way.x.atan2(way.z)
            } else {
                yaw
            };
            took = dt;
            self.bound = Some(yaw);
            self.facing = self.swivel.step(from, yaw, afoot, dt);
        } else if let Some(target) = direction.toward {
            let to = target - stand;
            if to.xz().length_squared() > 0.0004 {
                let yaw = to.x.atan2(to.z);
                took = wall;
                self.bound = Some(yaw);
                // Hands that are to get hold of something need all of the
                // body before it. For anything else a look will do.
                // A hand raised to the speaker's own face doesn't need the
                // last few degrees of a full-body turn on a settled mark.
                let hands = !direction.planted && direction.act.is_some_and(|d| d.act.by_hand());
                self.facing = if aids || hands || faces || direction.lies.is_some() {
                    self.swivel.step(from, yaw, still, wall)
                } else {
                    self.swivel.stands(from, yaw, still, wall)
                };
            }
        } else if self.pace.length() > 0.35 && (direction.aside - self.aside).length() > 0.45 {
            // Nobody walks far with their back first.
            let yaw = self.pace.x.atan2(self.pace.z);
            self.bound = Some(yaw);
            self.facing = self.swivel.step(from, yaw, afoot, passed);
        } else {
            self.facing = self.swivel.idles(from, still, passed);
        }
        if !afloat(stand) {
            let held = self.body.allow(self.facing);
            self.swivel.held(from, held, took);
            self.facing = held;
        }
    }
}

/// Takes two who hold each other on by a frame, and tells them how far they
/// have come.
pub(super) fn both(pair: &mut Pair, [a, b]: [&mut Pose; 2], crowd: &Crowd) {
    if pair.role(0) != Role::Free {
        // However they came to each other, from here on they walk.
        a.body.runs(false);
        b.body.runs(false);
    }
    let seconds = a.stride.passed;
    if seconds > 0. {
        match pair.role(0) {
            Role::Leads => lead(pair, a, b, seconds, crowd),
            Role::Bears => bear(pair, a, b, seconds, crowd),
            _ => {}
        }
    } else if a.stride.jumped && pair.role(0) != Role::Free {
        // The whole world was moved while it stands still.
        let by = a.stride.moved;
        if let Some(escort) = &mut pair.escort {
            escort.carry(by);
        }
        b.trail.led(
            b.trail.at + by - b.stride.moved * f32::from(b.stride.jumped),
            Vec3::ZERO,
        );
    }
    pair.goes([a.at(), b.at()], [a.facing, b.facing], seconds);
}

/// Where the pair is to go in this frame, and from where: by the place the
/// world has for the one the steps belong to.
fn way(pair: &Pair, a: &Pose, b: &Pose) -> (Vec3, Vec3, Vec3) {
    let s = if pair.by == 0 { &a.stride } else { &b.stride };
    let jump = if s.jumped { s.moved } else { Vec3::ZERO };
    (s.position - s.moved + jump, s.position, jump)
}

/// Hand in hand.
fn lead(pair: &mut Pair, a: &mut Pose, b: &mut Pose, seconds: f32, crowd: &Crowd) {
    let (from, to, jump) = way(pair, a, b);
    let apart = pair.plan.apart;
    // They get past others as one who is as broad as both.
    let middle = 0.5 * (b.at() - a.at()).clamp_length_max(apart);
    let past = crowd.past(
        a.at() + middle,
        a.trail.at + middle,
        a.trail.speed,
        &pair.who(),
        ROOM + 0.4 * apart,
    );
    let view = pair.view;
    let Some(escort) = &mut pair.escort else {
        return;
    };
    escort.carry(jump);
    let steps = (seconds / STEP).ceil().max(1.);
    let dt = seconds / steps;
    for i in 1..=steps as usize {
        let to = from.lerp(to, i as f32 / steps);
        // Nobody hurries hand in hand: also the outer one in a bend goes no
        // more than twice as fast as they walk.
        let top = (2. * a.trail.pace()).clamp(1.2, 2.2);
        let quick = ((top - a.trail.speed.length()) / apart.max(0.3)).clamp(0.8, 2.5);
        // Where they stand and look at something, they come round to it
        // without haste.
        let round = |to: f32| escort.heading + turn(escort.heading, to).clamp(-0.15, 0.15);
        let heading = a.trail.heading().or(view.map(round));
        escort.steer(heading, quick, dt);
        a.trail.step_along(to, a.facing, Some(escort.heading), dt);
        sidle(&mut a.aside, &mut a.pace, past, dt);
        let want = a
            .trail
            .heading()
            .or(view)
            .map_or(a.facing, |_| escort.heading);
        escort.step(a.at(), apart, top, dt, crowd.open);
        let goals = [escort.leads(a.facing, want), escort.facing(b.facing)];
        for (pose, want) in [&mut *a, &mut *b].into_iter().zip(goals) {
            pose.facing = pose.body.allow(turned(pose.facing, want, 7., 6., dt));
        }
    }
    (pair.common.hand, pair.common.changed) = (escort.hand, escort.changed);
    b.trail.led(escort.at, escort.speed);
    (b.aside, b.pace) = default();
}

/// One in the arms of the other.
fn bear(pair: &mut Pair, a: &mut Pose, b: &mut Pose, seconds: f32, crowd: &Crowd) {
    let (from, to, jump) = way(pair, a, b);
    // The legs of the one who is carried need room as well.
    let speed = a.trail.speed;
    let past = crowd.past(a.at(), a.trail.at, speed, &pair.who(), ROOM + 0.3);
    if pair.by == 1 && !a.stride.jumped {
        a.trail.carry(jump);
    }
    if pair.drift == Vec3::ZERO && pair.by == 1 {
        // They were picked up a step away from the one who carries.
        pair.drift = a.trail.at - from;
    }
    let steps = (seconds / STEP).ceil().max(1.);
    let dt = seconds / steps;
    for i in 1..=steps as usize {
        let to = from.lerp(to, i as f32 / steps);
        a.trail.step(to + pair.drift, a.facing, dt);
        // That step is made up for on the way.
        pair.drift *= (-0.9 * a.trail.speed.length() * dt).exp();
        sidle(&mut a.aside, &mut a.pace, past, dt);
        if let Some(yaw) = a.trail.heading() {
            let to = a.swivel.step(a.facing, yaw, Manner::AFOOT.slower(0.5), dt);
            let held = a.body.allow(to);
            a.swivel.held(a.facing, held, dt);
            a.facing = held;
        }
    }
    let (root, facing) = pair.plan.carried(a.at(), a.facing);
    b.trail.led(root, a.trail.speed);
    (b.aside, b.pace) = default();
    b.facing = facing;
}
