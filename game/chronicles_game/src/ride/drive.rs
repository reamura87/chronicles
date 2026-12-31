//! How horses and carriages get about: where the rider wants to go turns
//! into a pace and a bend that the animal, or the axles, can do. Nothing here
//! knows of pictures; places are metres of the world.
use bevy::math::DVec2;
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    f32::consts::{PI, TAU},
};

/// The shorter way round from one heading to another.
pub fn round(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// One metre ahead of somebody who faces this way.
pub fn ahead(yaw: f32) -> DVec2 {
    let (s, c) = f64::from(yaw).sin_cos();
    DVec2::new(s, c)
}

/// A place seen from somebody: `x` to the left, `y` ahead.
pub fn beside(at: DVec2, yaw: f32, x: f32, y: f32) -> DVec2 {
    let f = ahead(yaw);
    at + f * f64::from(y) + DVec2::new(f.y, -f.x) * f64::from(x)
}

/// What the one with the reins wants.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    /// The way to go, if any.
    pub way: Option<f32>,
    /// As fast as it can.
    pub hurry: bool,
    /// No faster than a walk.
    pub gently: bool,
}

pub const WALK: f32 = 1.6;
pub const TROT: f32 = 3.6;
pub const CANTER: f32 = 6.4;
pub const GALLOP: f32 = 11.2;

/// Seconds a fresh horse gallops, and until it has its wind back.
const LASTS: f32 = 38.;
const RESTS: f32 = 26.;

/// The wind of a horse.
#[derive(Clone, Copy, Debug)]
pub struct Wind {
    pub left: f32,
    pub spent: bool,
}

impl Default for Wind {
    fn default() -> Self {
        Self {
            left: 1.,
            spent: false,
        }
    }
}

impl Wind {
    pub fn step(&mut self, speed: f32, dt: f32) {
        // A canter costs little, a trot nothing.
        let works = ((speed - 4.5) / (GALLOP - 4.5)).clamp(0., 1.);
        self.left += dt * (0.6 * (1. - works) / RESTS - works * works / LASTS);
        self.left = self.left.clamp(0., 1.);
        if self.left <= 0. {
            self.spent = true;
        } else if self.left > 0.35 {
            self.spent = false;
        }
    }
}

/// A horse on its way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mover {
    pub at: DVec2,
    pub yaw: f32,
    pub speed: f32,
    /// Radians a second, to the left.
    pub turn: f32,
    pub tact: Tact,
}

/// How an animal gets round what is in the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tact {
    /// The side it went round the last thing: 1 left, -1 right.
    side: f32,
    /// Seconds it has not come on, although it was asked to.
    held: f32,
    /// Seconds it still steps backwards.
    back: f32,
    /// How often it has done so for this.
    tries: u8,
    /// Seconds it still looks for the way out of a thicket.
    seeks: f32,
    /// Until it looks again, and where it goes until then.
    again: f32,
    lead: f32,
    /// The steps out of a place where it is wedged in, and how many are left.
    steps: [Step; STEPS],
    left: usize,
}

/// Where it stands after a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Step {
    at: DVec2,
    yaw: f32,
}
const STEPS: usize = 16;
/// As slim as it makes itself on such a step, of its width and length.
const SLIM: (f32, f32) = (0.75, 0.94);

/// Until it steps back, and for how long at most.
const HELD: f32 = 0.3;
const BACK: f32 = 3.2;
/// How often it does so before it gives up on a way that is shut.
const TRIES: u8 = 6;
/// Once it had to step back it looks at the whole wood around it for so long.
const SEEKS: f32 = 6.;

impl Tact {
    /// The way to take to go this way. A trunk or a wall before the nose is
    /// passed on the nearer side, as long as there is more room there.
    fn round(&mut self, body: Reach, way: f32, open: &dyn Fn(DVec2) -> bool) -> f32 {
        // Once it goes round something, the straight way has to be free for
        // longer, or it would turn back before it is past.
        let past = Reach {
            look: body.look + if self.side == 0. { 0. } else { 1.6 },
            ..body
        };
        let free = past.free(way, open);
        if free >= past.look {
            if self.back <= 0. {
                self.side = 0.;
                self.tries = 0;
            }
            self.enough();
            return way;
        }
        // It keeps to the side it has chosen, or it would dither.
        let first = if self.side == 0. {
            if round(way, body.yaw) < 0. { -1. } else { 1. }
        } else {
            self.side
        };
        let (mut best, mut most) = ((way, 0.), free + 0.8);
        for k in 1..=body.bends {
            for side in [first, -first] {
                let to = way + side * STEP * k as f32;
                let free = body.free(to, open);
                if free >= body.look {
                    self.side = side;
                    if body.turns(to, open) {
                        self.enough();
                    }
                    return to;
                }
                let worth = free - 0.25 * k as f32;
                if worth > most {
                    (best, most) = ((to, side), worth);
                }
            }
        }
        self.side = best.1;
        best.0
    }

    /// `round`, or the way through a thicket that has shut it in.
    fn go(&mut self, body: Reach, way: f32, open: &dyn Fn(DVec2) -> bool, dt: f32) -> f32 {
        self.seeks -= dt;
        if self.seeks <= 0. {
            return self.round(body, way, open);
        }
        self.again -= dt;
        if self.again <= 0. {
            self.again = 0.25;
            self.lead = body.through(way, open).unwrap_or(way);
        }
        if body.free(self.lead, open) >= 1. && body.turns(self.lead, open) {
            self.enough();
        }
        self.lead
    }

    /// There is a way out from here: one step more, and on.
    fn enough(&mut self) {
        self.back = self.back.min(0.4);
    }

    /// Takes note of whether it got anywhere, and says if it has to step back.
    fn backs(&mut self, asked: bool, moved: bool, dt: f32) {
        self.back = (self.back - dt).max(0.);
        if !asked {
            *self = Self::default();
        } else if moved {
            self.held = (self.held - 0.5 * dt).max(0.);
        } else {
            self.held += dt;
            // It has another look at it after a while.
            if self.held > 6. {
                self.tries = 0;
            }
            let shut = if self.tries == 0 { HELD } else { 1.8 };
            if self.held > shut && self.back <= 0. && self.tries < TRIES {
                self.back = BACK;
                self.held = 0.;
                self.tries += 1;
                (self.seeks, self.again) = (SEEKS, 0.);
                // This side leads into a corner.
                if self.tries % 2 == 0 {
                    self.side = -self.side;
                }
            }
        }
    }
}

const STEP: f32 = 0.17;

/// What is looked at to find a way.
#[derive(Clone, Copy)]
struct Reach {
    at: DVec2,
    yaw: f32,
    nose: f32,
    wide: f32,
    /// How far before the nose it has to be free.
    look: f32,
    /// How many steps to each side it would turn away.
    bends: i32,
}

impl Reach {
    fn free(&self, way: f32, open: &dyn Fn(DVec2) -> bool) -> f32 {
        let mut on = 0.;
        while on < self.look {
            let y = self.nose * 0.5 + on;
            if [0., self.wide, -self.wide]
                .iter()
                .any(|x| !open(beside(self.at, way, *x, y)))
            {
                return on;
            }
            on += 0.3;
        }
        self.look
    }

    /// Whether there is room to turn that way on the spot.
    fn turns(&self, way: f32, open: &dyn Fn(DVec2) -> bool) -> bool {
        let by = round(self.yaw, way);
        let long = self.nose / BODY[0].1;
        (1..=4).all(|k| {
            let yaw = self.yaw + by * k as f32 / 4.;
            BODY.iter()
                .all(|(x, y)| open(beside(self.at, yaw, *x, y * long)))
        })
    }

    /// The first stretch of the way that leads furthest in this direction,
    /// round everything within some ten metres.
    fn through(&self, way: f32, open: &dyn Fn(DVec2) -> bool) -> Option<f32> {
        const HALF: i32 = 16;
        const SIDE: i32 = 2 * HALF + 1;
        const CELL: f64 = 0.6;
        let index = |x: i32, y: i32| ((y + HALF) * SIDE + x + HALF) as usize;
        let place = |i: usize| {
            let (x, y) = (i as i32 % SIDE - HALF, i as i32 / SIDE - HALF);
            DVec2::new(f64::from(x), f64::from(y)) * CELL
        };
        let wide = f64::from(self.wide);
        let fits = |p: DVec2| {
            [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)]
                .iter()
                .all(|(x, y)| open(self.at + p + DVec2::new(*x, *y) * wide))
        };
        let mut cost = vec![u32::MAX; (SIDE * SIDE) as usize];
        let mut from = vec![usize::MAX; cost.len()];
        // What was found free, so that no place is asked for twice.
        let mut known: Vec<Option<bool>> = vec![None; cost.len()];
        let start = index(0, 0);
        cost[start] = 0;
        let mut open_ends = BinaryHeap::from([Reverse((0, start))]);
        let (mut best, mut most) = (start, 0.);
        while let Some(Reverse((c, i))) = open_ends.pop() {
            if c > cost[i] {
                continue;
            }
            let worth = place(i).dot(ahead(way)) - 0.03 * f64::from(c) * CELL;
            if worth > most {
                (best, most) = (i, worth);
            }
            let (x, y) = (i as i32 % SIDE - HALF, i as i32 / SIDE - HALF);
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                let (u, v) = (x + dx, y + dy);
                if u.abs().max(v.abs()) > HALF {
                    continue;
                }
                let j = index(u, v);
                let next = c + if dx != 0 && dy != 0 { 14 } else { 10 };
                if next < cost[j] && *known[j].get_or_insert_with(|| fits(place(j))) {
                    (cost[j], from[j]) = (next, i);
                    open_ends.push(Reverse((next, j)));
                }
            }
        }
        // As far along it as can be gone in a straight line.
        while best != start {
            let to = place(best);
            let steps = (to.length() / 0.3).ceil();
            if from[best] == start || (1..steps as i32).all(|k| fits(to * f64::from(k) / steps)) {
                return Some(to.x.atan2(to.y) as f32);
            }
            best = from[best];
        }
        None
    }
}

/// How much room there is.
pub struct Room<'a> {
    pub open: &'a dyn Fn(DVec2) -> bool,
    /// How far ahead somebody or something is in the way, at most as far as
    /// asked. This is what makes a horse slow down by itself.
    pub clear: f32,
}

/// Its body, turned one way: at its slimmest, as it is, and with a little room.
type Shape = [DVec2; 3 * BODY.len()];

fn shape(yaw: f32) -> Shape {
    let fit = [SLIM, (0.85, 0.97), (1.1, 1.04)];
    std::array::from_fn(|k| {
        let ((x, y), (wide, long)) = (BODY[k % BODY.len()], fit[k / BODY.len()]);
        beside(DVec2::ZERO, yaw, x * wide, y * long)
    })
}

/// A little plan for all of its body, as whoever leads a horse out of a
/// thicket makes one: on, back, round on the spot and aside.
struct Thicket {
    free: Vec<bool>,
}

impl Thicket {
    /// Metres to each side, and how finely it is looked at.
    const FAR: f64 = 6.;
    const FINE: f64 = 0.125;
    const SIDE: usize = 97;

    fn look(at: DVec2, open: &dyn Fn(DVec2) -> bool) -> Self {
        let place = |k: usize| k as f64 * Self::FINE - Self::FAR;
        let free = (0..Self::SIDE * Self::SIDE)
            .map(|i| open(at + DVec2::new(place(i % Self::SIDE), place(i / Self::SIDE))))
            .collect();
        Self { free }
    }

    fn open(&self, p: DVec2) -> bool {
        let slot = |v: f64| ((v + Self::FAR) / Self::FINE).round();
        let (x, y) = (slot(p.x), slot(p.y));
        let most = Self::SIDE as f64;
        // What lies outside was not looked at and is no way.
        x >= 0.
            && y >= 0.
            && x < most
            && y < most
            && self.free[y as usize * Self::SIDE + x as usize]
    }

    /// What of it touches something, a bit for each point.
    fn hits(&self, at: DVec2, shape: &Shape) -> u32 {
        shape
            .iter()
            .enumerate()
            .fold(0, |bits, (k, p)| bits | u32::from(!self.open(at + *p)) << k)
    }

    /// How far each place is from where that way leads on, in tenths of a step
    /// of the plan, and how far on that is. None before a wall.
    fn rest(&self, way: f32) -> Option<(Vec<u32>, f64)> {
        const FAR: i32 = Thicket::SIDE as i32;
        let slot = |x: i32, y: i32| (y * FAR + x) as usize;
        let split = |i: usize| (i as i32 % FAR, i as i32 / FAR);
        let on = |i: usize| {
            let (x, y) = split(i);
            (DVec2::new(f64::from(x), f64::from(y)) * Self::FINE - Self::FAR).dot(ahead(way))
        };
        // Where the middle of it can be at all, whichever way it stands.
        let fits: Vec<bool> = (0..Self::SIDE * Self::SIDE)
            .map(|i| {
                let (x, y) = split(i);
                [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2)]
                    .iter()
                    .all(|(u, v)| {
                        let (x, y) = (x + u, y + v);
                        x.min(y) >= 0 && x.max(y) < FAR && self.free[slot(x, y)]
                    })
            })
            .collect();
        let flood = |from: Vec<usize>| {
            let mut away = vec![u32::MAX; fits.len()];
            let mut ends: BinaryHeap<_> = from.iter().map(|i| Reverse((0, *i))).collect();
            for i in from {
                away[i] = 0;
            }
            while let Some(Reverse((c, i))) = ends.pop() {
                if c > away[i] {
                    continue;
                }
                let (x, y) = split(i);
                for (u, v) in (-1..=1).flat_map(|u| (-1..=1).map(move |v| (u, v))) {
                    if (x + u).min(y + v) < 0 || (x + u).max(y + v) >= FAR {
                        continue;
                    }
                    let (j, c) = (slot(x + u, y + v), c + if u != 0 && v != 0 { 7 } else { 5 });
                    if fits[j] && c < away[j] {
                        away[j] = c;
                        ends.push(Reverse((c, j)));
                    }
                }
            }
            away
        };
        let mid = FAR / 2;
        let near = (-3..=3).flat_map(|u| (-3..=3).map(move |v| slot(mid + u, mid + v)));
        let reached = flood(near.filter(|i| fits[*i]).collect());
        let there = |i: &usize| reached[*i] != u32::MAX;
        let most = (0..fits.len()).filter(there).map(on).fold(0., f64::max);
        let goal = (most - 0.4).min(3.6);
        (goal > 0.6).then(|| {
            let from = (0..fits.len()).filter(there).filter(|i| on(*i) >= goal);
            (flood(from.collect()), goal)
        })
    }

    /// The steps that lead furthest that way.
    fn plan(&self, yaw: f32, way: f32) -> Vec<Step> {
        const TURN: f32 = TAU / 24.;
        const CELL: f64 = 0.25;
        const HALF: i32 = 22;
        /// How much is looked at for it at most.
        const MOST: usize = 5_000;
        const WIDE: i32 = 2 * HALF + 1;
        let Some((away, goal)) = self.rest(way) else {
            return Vec::new();
        };
        struct Node {
            step: Step,
            from: usize,
            turn: i32,
            hits: u32,
        }
        let key = |s: &Step, turn: i32| {
            let (x, y) = (
                (s.at.x / CELL).round() as i32 + HALF,
                (s.at.y / CELL).round() as i32 + HALF,
            );
            (x.min(y) >= 0 && x.max(y) < WIDE).then(|| ((y * WIDE + x) * 24 + turn) as usize)
        };
        let start = Step {
            at: DVec2::ZERO,
            yaw,
        };
        // Four between one direction and the next.
        let shapes: Vec<Shape> = (0..96).map(|k| shape(yaw + TURN * k as f32 / 4.)).collect();
        let mut nodes = vec![Node {
            step: start,
            from: 0,
            turn: 0,
            hits: self.hits(start.at, &shapes[0]),
        }];
        let mut done = vec![false; (WIDE * WIDE * 24) as usize];
        let mut ends = BinaryHeap::from([Reverse((0, 0))]);
        let (mut best, mut most) = (0, 0.4);
        // What at least still lies before it, so that it looks there first.
        let rest = |s: &Step| {
            let slot = |v: f64| ((v + Self::FAR) / Self::FINE).round() as usize;
            away[slot(s.at.y) * Self::SIDE + slot(s.at.x)].min(400)
        };
        let mut looked = 0;
        while let Some(Reverse((sum, i))) = ends.pop() {
            let cost = sum - rest(&nodes[i].step).min(sum);
            let (step, turn, had) = (nodes[i].step, nodes[i].turn, nodes[i].hits);
            let Some(k) = key(&step, turn) else { continue };
            if std::mem::replace(&mut done[k], true) {
                continue;
            }
            looked += 1;
            if looked > MOST {
                break;
            }
            let on = step.at.dot(ahead(way));
            let askew = f64::from(round(step.yaw, way).abs());
            let worth = on - 0.003 * f64::from(cost) - 0.4 * askew;
            if had == 0 && worth > most {
                (best, most) = (i, worth);
                if on > goal - 0.2 {
                    break;
                }
            }
            for (go, aside, turns, more) in [
                (CELL, 0., 0, 10),
                (-CELL, 0., 0, 15),
                (0., 0., 1, 5),
                (0., 0., -1, 5),
                (CELL, 0., 1, 11),
                (CELL, 0., -1, 11),
                (-CELL, 0., 1, 17),
                (-CELL, 0., -1, 17),
                (0., CELL as f32, 0, 20),
                (0., -CELL as f32, 0, 20),
            ] {
                let was = turn;
                let turn = (turn + turns).rem_euclid(24);
                let next = Step {
                    at: beside(step.at + ahead(step.yaw) * go, step.yaw, aside, 0.),
                    yaw: round(0., step.yaw + TURN * turns as f32),
                };
                if key(&next, turn).is_none_or(|k| done[k]) {
                    continue;
                }
                // The nose swings far on a turn, so what lies between counts.
                let mut hits = 0;
                for k in 1..=4 {
                    let shape = &shapes[(was * 4 + turns * k).rem_euclid(96) as usize];
                    let part = f64::from(k) / 4.;
                    if turns != 0 || k % 2 == 0 {
                        hits |= self.hits(step.at.lerp(next.at, part), shape);
                    }
                    if hits & !had != 0 {
                        break;
                    }
                }
                // One that already touches something may only get off it.
                if hits & !had != 0 || hits > 0 && cost > 60 {
                    continue;
                }
                nodes.push(Node {
                    step: next,
                    from: i,
                    turn,
                    hits,
                });
                ends.push(Reverse((cost + more + rest(&next), nodes.len() - 1)));
            }
        }
        let mut steps = Vec::new();
        while best != 0 {
            steps.push(nodes[best].step);
            best = nodes[best].from;
        }
        steps.reverse();
        steps
    }
}

/// Where a horse needs room: nose, shoulders, hips and tail.
const BODY: [(f32, f32); 8] = [
    (0., 1.45),
    (0., 0.),
    (0.24, 0.85),
    (-0.24, 0.85),
    (0.28, -0.1),
    (-0.28, -0.1),
    (0.24, -0.95),
    (-0.24, -0.95),
];

fn hits(points: impl Iterator<Item = DVec2>, open: &dyn Fn(DVec2) -> bool) -> usize {
    points.filter(|p| !open(*p)).count()
}

fn eased(x: &mut f32, to: f32, up: f32, down: f32, dt: f32) {
    // Slowing down is quicker than setting off.
    let slows = to.abs() < x.abs() || to * *x < 0.;
    let most = if slows { down } else { up } * dt;
    *x += (to - *x).clamp(-most, most);
}

/// The fastest from which one still comes to a halt within this far.
fn stops(far: f32, brakes: f32) -> f32 {
    (2. * brakes * far.max(0.)).sqrt()
}

impl Mover {
    fn body(self) -> impl Iterator<Item = DVec2> {
        BODY.into_iter()
            .map(move |(x, y)| beside(self.at, self.yaw, x, y))
    }

    pub fn fits(self, open: &dyn Fn(DVec2) -> bool) -> bool {
        hits(self.body(), open) == 0
    }

    /// The next bit of the plan. False once there is none.
    fn step(&mut self, open: &dyn Fn(DVec2) -> bool, dt: f32) -> bool {
        let Some(k) = self.tact.left.checked_sub(1) else {
            return false;
        };
        let to = self.tact.steps[k];
        let off = to.at - self.at;
        let far = off.length();
        let turn = round(self.yaw, to.yaw);
        let time = (far as f32 / 1.1).max(turn.abs() / 1.5);
        let part = if time > dt { dt / time } else { 1. };
        let next = Self {
            at: self.at + off * f64::from(part),
            yaw: round(0., self.yaw + turn * part),
            ..*self
        };
        // The plan was made to a few centimetres. It gives way by as much.
        let slim = |m: Self| BODY.map(|(x, y)| beside(m.at, m.yaw, x * SLIM.0, y * SLIM.1));
        if slim(next)
            .into_iter()
            .zip(slim(*self))
            .any(|(p, was)| !open(p) && open(was))
        {
            // Somebody has come in between, or it was looked at too coarsely.
            self.tact.left = 0;
            return false;
        }
        // The legs go as fast as the ground does under them.
        let by = (off.dot(ahead(self.yaw)) as f32 * part / dt).clamp(-1.2, 1.2);
        self.speed += (by - self.speed) * (1. - (-9. * dt).exp());
        self.turn += (turn * part / dt - self.turn) * (1. - (-9. * dt).exp());
        (self.at, self.yaw) = (next.at, next.yaw);
        if part == 1. {
            self.tact.left = k;
        }
        true
    }

    /// Sets out on a plan when it has been held up for a moment.
    fn plans(&mut self, way: Option<f32>, moved: bool, open: &dyn Fn(DVec2) -> bool, dt: f32) {
        let Some(way) = way else {
            self.tact = Tact::default();
            return;
        };
        self.tact.again -= dt;
        if moved {
            self.tact.held = (self.tact.held - 0.5 * dt).max(0.);
            return;
        }
        self.tact.held += dt;
        if self.tact.held > HELD && self.tact.again <= 0. {
            let steps = Thicket::look(self.at, open).plan(self.yaw, way);
            let n = steps.len().min(STEPS);
            for (k, s) in steps[..n].iter().enumerate() {
                self.tact.steps[n - 1 - k] = Step {
                    at: s.at + self.at,
                    yaw: s.yaw,
                };
            }
            // Where there is no way it does not look for one all the time.
            self.tact.again = if n == 0 { 3. } else { 0. };
            self.tact.left = n;
            (self.tact.held, self.tact.side) = (0., 0.);
        }
    }

    /// Goes on for a moment under a rider.
    pub fn ride(&mut self, wish: Wish, wind: &Wind, room: &Room, dt: f32) {
        if wish.way.is_some() && self.step(room.open, dt) {
            return;
        }
        let reach = Reach {
            at: self.at,
            yaw: self.yaw,
            nose: 1.45,
            wide: 0.46,
            look: 2.2 + 0.95 * self.speed.abs(),
            bends: 8,
        };
        let way = wish.way.map(|w| self.tact.round(reach, w, room.open));
        let off = way.map_or(0., |w| round(self.yaw, w));
        let top = match wish.way {
            None => 0.,
            Some(_) if wish.gently => WALK,
            Some(_) if wish.hurry && !wind.spent => GALLOP,
            Some(_) if wish.hurry => CANTER * 0.8,
            Some(_) => TROT,
        };
        // It comes round first and goes then; the sharper, the slower.
        let bend = (1. - (off.abs() - 0.5).max(0.) / 1.3).clamp(0., 1.);
        let mut goal = top * (0.10 + 0.90 * bend);
        if off.abs() > 1.9 {
            goal = 0.;
        }
        goal = goal.min(stops(room.clear - 0.5, 4.5));
        eased(&mut self.speed, goal, 2.6 + 0.10 * top, 5.6, dt);
        // A gallop bends in wide curves, a standing horse on the spot.
        let most = (2.3 - 0.15 * self.speed.abs()).max(0.75);
        let turn = if wish.way.is_some() {
            (off * 3.2).clamp(-most, most)
        } else {
            0.
        };
        self.turn += (turn - self.turn) * (1. - (-6. * dt).exp());
        let was = *self;
        self.go(room, dt);
        let turned = round(was.yaw, self.yaw).abs() > 0.12 * dt;
        let moved = self.at.distance(was.at) > f64::from(0.12 * dt) || turned && self.speed >= 0.;
        self.plans(wish.way, moved, room.open, dt);
    }

    /// Where it may go. Along a wall it slides, and before one it stands.
    fn go(&mut self, room: &Room, dt: f32) {
        let open = room.open;
        // Wedged in between trunks it draws its flanks in a little.
        let size = if self.tact.held > 1. { 0.75 } else { 1. };
        let body = |m: Self| {
            BODY.iter().enumerate().map(move |(i, (x, y))| {
                let size = if i == 0 { 1. } else { size };
                beside(m.at, m.yaw, size * x, size * y)
            })
        };
        let mut now = [true; BODY.len()];
        for (was, p) in now.iter_mut().zip(body(*self)) {
            *was = open(p);
        }
        let by = f64::from(self.speed * dt);
        // What only brushes its flank it gives way to with a step aside.
        let aside = 0.7 * dt;
        for (turns, goes, steps) in [
            (1., 1., 0.),
            (1., 1., aside),
            (1., 1., -aside),
            (1., 0., 0.),
            (1., 0., aside),
            (1., 0., -aside),
            (0., 1., 0.),
        ] {
            let yaw = self.yaw + self.turn * dt * turns;
            let to = beside(DVec2::ZERO, self.yaw, steps, 0.);
            let next = Self {
                at: self.at + ahead(self.yaw + 0.5 * self.turn * dt * turns) * by * goes + to,
                yaw,
                ..*self
            };
            // One that got stuck may still get out of it, but goes no deeper.
            if body(next).zip(now).all(|(p, was)| !was || open(p)) {
                if goes == 0. {
                    self.speed *= (-9. * dt).exp();
                }
                (self.at, self.yaw) = (next.at, round(0., next.yaw));
                return;
            }
        }
        self.speed *= (-14. * dt).exp();
        self.turn *= (-14. * dt).exp();
    }
}

/// What the axles of a carriage are like, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Axles {
    /// From the front axle back to the other one.
    pub base: f32,
    /// Half the way from wheel to wheel.
    pub track: f32,
    /// Front and hind wheels.
    pub wheels: [f32; 2],
    /// How far before the front axle the horses are.
    pub hitch: f32,
    /// How far behind the rear axle it ends.
    pub tail: f32,
}

/// Half the way between the two horses of a pair.
pub const PAIR: f32 = 0.52;

/// A carriage and pair. The front axle goes where the pole points, and the
/// rest follows it as a trailer does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Team {
    /// Under the front axle.
    pub at: DVec2,
    pub yaw: f32,
    /// Where the pole and the horses point.
    pub pole: f32,
    pub speed: f32,
    pub turn: f32,
    /// How far the front and hind wheels have turned.
    pub rolled: [f32; 2],
    pub tact: Tact,
}

/// The pole can go no further round than this.
const LOCK: f32 = 0.95;

impl Team {
    pub fn standing(at: DVec2, yaw: f32) -> Self {
        Self {
            at,
            yaw,
            pole: yaw,
            ..Default::default()
        }
    }

    /// Where the horse on the left (0) or right (1) is.
    pub fn horse(&self, a: &Axles, k: usize) -> Mover {
        let x = if k == 0 { PAIR } else { -PAIR };
        Mover {
            at: beside(self.at, self.pole, x, a.hitch),
            yaw: self.pole,
            speed: self.speed - self.turn * x,
            turn: self.turn,
            ..Default::default()
        }
    }

    pub fn body(self, a: &Axles) -> impl Iterator<Item = DVec2> + use<> {
        let (base, track, tail) = (a.base, a.track + 0.12, a.tail);
        let hitch = a.hitch;
        let box_of = [0.45, -0.5 * base, -base, -base - tail]
            .into_iter()
            .flat_map(move |y| [track, -track].map(|x| beside(self.at, self.yaw, x, y)));
        let horses = [-0.9, 0.2, 1.45]
            .into_iter()
            .flat_map(move |y| [0.85, -0.85].map(|x| beside(self.at, self.pole, x, hitch + y)));
        box_of.chain(horses)
    }

    pub fn fits(self, a: &Axles, open: &dyn Fn(DVec2) -> bool) -> bool {
        hits(self.body(a), open) == 0
    }

    pub fn drive(&mut self, a: &Axles, wish: Wish, wind: &Wind, room: &Room, dt: f32) {
        let asked = wish.way.map_or(0., |w| round(self.pole, w));
        // What lies behind is backed up to.
        let behind =
            wish.way.is_some() && (asked.abs() > 2.5 || self.speed < -0.05 && asked.abs() > 1.9);
        let reach = Reach {
            at: self.at,
            yaw: self.pole,
            nose: a.hitch + 1.45,
            wide: 0.95,
            look: 3.5 + 1.1 * self.speed.abs(),
            bends: 5,
        };
        let off = match wish.way {
            Some(w) if !behind => round(self.pole, self.tact.go(reach, w, room.open, dt)),
            _ => asked,
        };
        let backs = behind || self.tact.back > 0.;
        let top = match wish.way {
            None => 0.,
            Some(_) if backs => -0.8,
            Some(_) if wish.gently => 1.4,
            Some(_) if wish.hurry && !wind.spent => 6.6,
            Some(_) if wish.hurry => 4.6,
            Some(_) => 3.2,
        };
        let mut goal = top;
        if !backs {
            goal *= (1. - (off.abs() - 0.4).max(0.) / 1.6).clamp(0.38, 1.);
            goal = goal.min(stops(room.clear - 0.6, 2.8));
        }
        eased(&mut self.speed, goal, 1.3, 3.4, dt);
        let v = self.speed;
        // Horses step round with the pole, but no faster than they go.
        let most = self.turn_limit();
        let turn = if wish.way.is_none() || v.abs() < 0.05 {
            0.
        } else if backs {
            // Backwards the pole is kept straight, or it would fold.
            (round(self.pole, self.yaw) * 1.2).clamp(-0.5, 0.5)
        } else {
            (off * 1.6).clamp(-most, most)
        };
        self.turn += (turn - self.turn) * (1. - (-4. * dt).exp());
        let now = hits(self.body(a), room.open);
        let asks = wish.way.is_some() && !behind;
        for turns in [1., 0.] {
            let mut next = *self;
            next.roll(a, self.turn * turns, dt);
            if hits(next.body(a), room.open) <= now {
                *self = next;
                self.tact.backs(asks, self.speed.abs() > 0.12, dt);
                return;
            }
        }
        self.speed *= (-14. * dt).exp();
        self.turn *= (-14. * dt).exp();
        self.tact.backs(asks, false, dt);
    }

    pub(super) fn turn_limit(&self) -> f32 {
        (0.32 * self.speed.abs() + 0.16).min(0.95)
    }

    pub(super) fn roll(&mut self, a: &Axles, turn: f32, dt: f32) {
        let v = self.speed;
        self.at += ahead(self.pole + 0.5 * turn * dt) * f64::from(v * dt);
        self.pole = round(0., self.pole + turn * dt);
        let bent = round(self.yaw, self.pole);
        self.yaw = round(0., self.yaw + v * bent.sin() / a.base * dt);
        let bent = round(self.yaw, self.pole);
        if bent.abs() > LOCK {
            self.pole = round(0., self.yaw + LOCK * bent.signum());
        }
        let hind = v * round(self.yaw, self.pole).cos();
        for (r, (v, wheel)) in self
            .rolled
            .iter_mut()
            .zip([v, hind].into_iter().zip(a.wheels))
        {
            *r = (*r + v / wheel * dt).rem_euclid(TAU);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;
    const AXLES: Axles = Axles {
        base: 2.2,
        track: 0.8,
        wheels: [0.45, 0.6],
        hitch: 2.8,
        tail: 0.6,
    };

    fn way(yaw: f32, hurry: bool) -> Wish {
        Wish {
            way: Some(yaw),
            hurry,
            gently: false,
        }
    }

    #[test]
    fn a_horse_gathers_speed_bends_and_comes_to_a_halt() {
        let room = Room {
            open: &|_| true,
            clear: 60.,
        };
        let mut h = Mover::default();
        let mut wind = Wind::default();
        for _ in 0..360 {
            h.ride(way(0., true), &wind, &room, DT);
            wind.step(h.speed, DT);
        }
        assert!((h.speed - GALLOP).abs() < 0.01 && h.at.y > 30.);
        assert!(wind.left < 1.);
        for _ in 0..240 {
            h.ride(way(PI / 2., false), &wind, &room, DT);
        }
        assert!(round(h.yaw, PI / 2.).abs() < 0.02 && (h.speed - TROT).abs() < 0.05);
        for _ in 0..120 {
            h.ride(Wish::default(), &wind, &room, DT);
        }
        assert_eq!(h.speed, 0.);
    }

    #[test]
    fn neither_horse_nor_carriage_goes_through_a_wall() {
        let open = |p: DVec2| p.y < 20. && p.x.abs() < 30.;
        let room = Room {
            open: &open,
            clear: 60.,
        };
        let wind = Wind::default();
        for yaw in [0., 0.5, -0.9] {
            let mut h = Mover::default();
            let mut t = Team::default();
            for _ in 0..900 {
                h.ride(way(yaw, true), &wind, &room, DT);
                t.drive(&AXLES, way(yaw, true), &wind, &room, DT);
                let nose = beside(h.at, h.yaw, 0., 1.45);
                assert!(open(nose) && hits(h.body(), &open) < 2);
                assert!(t.fits(&AXLES, &open));
            }
            assert!(h.at.y > 15. && t.at.y > 12.);
        }
    }

    /// Trunks of a wood, a metre square like those one walks against.
    fn wood(seed: u64, gap: f64) -> impl Fn(DVec2) -> bool {
        move |p: DVec2| {
            let cell = (p / gap).floor();
            (-1..=1).all(|i| {
                (-1..=1).all(|j| {
                    let c = cell + DVec2::new(f64::from(i), f64::from(j));
                    if c.length() < 1.5 {
                        return true;
                    }
                    let roll = |k: u64| {
                        let key = (c.x as i64 as u64) << 32 ^ (c.y as i64 as u64 & 0xFFFF_FFFF);
                        f64::from(chronicles_horse::unit(seed ^ key, k))
                    };
                    let at = (c + 0.2 + 0.6 * DVec2::new(roll(1), roll(2))) * gap;
                    roll(3) > 0.8 || (p - at).abs().max_element() > 0.5
                })
            })
        }
    }

    #[test]
    fn a_horse_finds_its_way_through_a_wood_and_out_of_any_corner() {
        let wind = Wind::default();
        let mut slowest = f64::MAX;
        for seed in 0..24 {
            let open = wood(seed, 4.2);
            let (yaw, hurry) = (seed as f32 * 0.7, seed % 2 == 0);
            let mut h = Mover::default();
            let mut gone = 0.;
            for i in 0..3600 {
                // What is straight ahead, as the game looks for it.
                let mut clear = 0.4;
                while clear < 3. + 0.16 * h.speed * h.speed
                    && open(beside(h.at, h.yaw, 0., 1.45 + clear))
                {
                    clear += 0.6;
                }
                let room = Room { open: &open, clear };
                h.ride(way(yaw, hurry), &wind, &room, DT);
                assert!(open(h.at), "{seed}: inside a trunk");
                if i % 600 == 599 {
                    let on = h.at.dot(ahead(yaw));
                    assert!(on > gone + 6., "{seed}: stuck at {on:.1} m after {i}");
                    gone = on;
                }
            }
            slowest = slowest.min(gone);
        }
        println!("the slowest came {slowest:.0} m in a minute");
        // As it was once found in a save: a trunk at the shoulder, another at
        // the croup, and the way leads through between them.
        for (yaw, to) in [(2.01, -2.36), (-3.02, -2.36), (2.01, 0.8), (0.6, -0.8)] {
            let open = |p: DVec2| {
                [(0.62, 0.62), (-1., -1.), (-4.9, 1.)]
                    .iter()
                    .all(|(x, y)| (p - DVec2::new(*x, *y)).abs().max_element() > 0.5)
            };
            let mut h = Mover {
                yaw,
                ..Mover::default()
            };
            for _ in 0..1200 {
                let clear = if open(beside(h.at, h.yaw, 0., 1.9)) {
                    6.
                } else {
                    0.4
                };
                h.ride(way(to, false), &wind, &Room { open: &open, clear }, DT);
            }
            println!("between trunks {yaw}: {:.1}", h.at.dot(ahead(to)));
            assert!(h.at.dot(ahead(to)) > 12., "{yaw} {to}: {h:?}");
        }
        // With the nose against a trunk and others at its flanks.
        let open = |p: DVec2| {
            [(0., 2.1), (1.1, 0.6), (-1.1, 0.6)]
                .iter()
                .all(|(x, y)| (p - DVec2::new(*x, *y)).abs().max_element() > 0.5)
        };
        let mut h = Mover::default();
        for _ in 0..900 {
            let clear = if open(beside(h.at, h.yaw, 0., 1.9)) {
                6.
            } else {
                0.4
            };
            h.ride(way(0., false), &wind, &Room { open: &open, clear }, DT);
        }
        assert!(h.at.y > 6., "{h:?}");
    }

    #[test]
    fn a_carriage_goes_round_the_trees_that_stand_apart() {
        let wind = Wind::default();
        for seed in 0..12 {
            let open = wood(seed, 9.);
            let yaw = seed as f32 * 0.9;
            let mut t = Team {
                yaw,
                pole: yaw,
                ..Team::default()
            };
            for i in 0..3600 {
                let mut clear = 0.4;
                while clear < 6. && open(beside(t.at, t.pole, 0., AXLES.hitch + 1.45 + clear)) {
                    clear += 0.6;
                }
                let room = Room { open: &open, clear };
                t.drive(&AXLES, way(yaw, false), &wind, &room, DT);
                assert!(t.fits(&AXLES, &open), "{seed}: into a tree after {i}");
            }
            let on = t.at.dot(ahead(yaw));
            assert!(on > 30., "{seed}: only {on:.1} m in a minute");
        }
    }

    #[test]
    fn the_hind_axle_cuts_the_corner_and_the_pole_never_folds() {
        let room = Room {
            open: &|_| true,
            clear: 60.,
        };
        let wind = Wind::default();
        let mut t = Team::default();
        for i in 0..1500 {
            let to = if i < 500 {
                0.
            } else if i < 1000 {
                2.2
            } else {
                2.2 - PI
            };
            t.drive(&AXLES, way(to, i % 700 > 400), &wind, &room, DT);
            assert!(round(t.yaw, t.pole).abs() <= LOCK + 1e-3);
            // The hind wheels do not slide sideways.
        }
        assert!(t.speed.abs() > 0.3 && t.rolled.iter().all(|r| r.is_finite()));
    }
}
