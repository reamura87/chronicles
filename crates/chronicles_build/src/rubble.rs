//! What falls: pieces of a house on their way down, the heap they come to
//! lie in, and what they do to somebody they hit.
//!
//! A piece is a block with a weight. It falls as fast as anything falls,
//! turns, strikes with its corners, slides as far as friction lets it and
//! comes to rest. Then it is part of the heap, which can be no steeper than
//! broken stone lies, and the next piece lands on top of it.
use glam::{Quat, Vec3};
use std::collections::BTreeMap;

const FALL: f32 = 9.81;
/// The step everything is worked out in, in seconds.
pub const STEP: f32 = 1. / 60.;
/// Stone on stone.
const RUB: f32 = 0.75;
const BOUNCE: f32 = 0.14;
/// A heap is counted in squares this wide.
pub const SQUARE: f32 = 0.5;
/// As steep as rubble lies: 35 degrees.
pub const STEEP: f32 = 0.70;
/// Broken stone takes more room than a wall did.
pub const LOOSE: f32 = 1.35;
/// After this long it lies, whatever it still does.
const ENOUGH: f32 = 11.;

/// A block on its way down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chunk {
    pub at: Vec3,
    pub speed: Vec3,
    pub turn: Quat,
    pub spin: Vec3,
    pub half: Vec3,
    pub mass: f32,
    pub age: f32,
    /// Seconds before it comes loose.
    pub waits: f32,
    still: f32,
    /// It lies, on the ground or on the floor of a storey.
    pub rests: Option<Bed>,
    /// How hard it struck in the last step, in metres a second.
    pub struck: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bed {
    Ground,
    Floor,
}

/// The world round a falling piece.
pub struct World<'a> {
    /// The ground at a place, and the floor of a storey under it if one is
    /// nearer.
    pub ground: &'a dyn Fn(Vec3) -> (f32, Bed),
    /// The way out of a wall that stands between two places.
    pub wall: &'a dyn Fn(Vec3, Vec3) -> Option<Vec3>,
}

impl Chunk {
    pub fn new(at: Vec3, half: Vec3, mass: f32, speed: Vec3, spin: Vec3, waits: f32) -> Self {
        Self {
            at,
            speed,
            turn: Quat::IDENTITY,
            spin,
            half: half.max(Vec3::splat(0.03)),
            mass: mass.max(0.2),
            age: 0.,
            waits,
            still: 0.,
            rests: None,
            struck: 0.,
        }
    }

    pub fn radius(&self) -> f32 {
        self.half.length()
    }

    /// Joules of moving and turning.
    pub fn force(&self) -> f32 {
        let w = self.turn.inverse() * self.spin;
        0.5 * self.mass * self.speed.length_squared() + 0.5 * (self.inertia() * w * w).element_sum()
    }

    fn inertia(&self) -> Vec3 {
        let q = self.half * self.half;
        Vec3::new(q.y + q.z, q.x + q.z, q.x + q.y) * (self.mass / 3.)
    }

    /// By one `STEP`.
    pub fn step(&mut self, heap: &Heap, world: &World) {
        self.struck = 0.;
        if self.rests.is_some() {
            return;
        }
        if self.waits > 0. {
            self.waits -= STEP;
            return;
        }
        self.age += STEP;
        self.speed.y -= FALL * STEP;
        // Air holds back what is light for its size.
        let q = self.half;
        let face = q.x * q.y + q.y * q.z + q.x * q.z;
        let v = self.speed.length();
        self.speed *= 1. - (0.85 * face * v / self.mass * STEP).min(0.5);
        let mut next = self.at + self.speed * STEP;
        if let Some(out) = (world.wall)(self.at, next) {
            // It strikes a wall that still stands, and slides down along it.
            let into = self.speed.dot(out);
            if into < 0. {
                self.speed -= out * into * (1. + BOUNCE);
                self.speed *= 0.85;
                self.struck = -into;
            }
            next = self.at + self.speed * STEP;
        }
        self.at = next;
        self.turn = (Quat::from_scaled_axis(self.spin * STEP) * self.turn).normalize();

        let reach = self.radius();
        let (low, bed) = (world.ground)(self.at);
        let under = |p: Vec3| {
            let heap = if bed == Bed::Ground {
                heap.high(p.x, p.z)
            } else {
                0.
            };
            low + heap
        };
        // Loose stone gives way and takes the turn out of it.
        let soft = bed == Bed::Ground && heap.high(self.at.x, self.at.z) > 0.08;
        let mut touched = false;
        if self.at.y - reach < under(self.at) + 0.6 {
            // The way the heap leans here.
            let e = 0.3;
            let lean = Vec3::new(
                under(self.at - Vec3::X * e) - under(self.at + Vec3::X * e),
                2. * e,
                under(self.at - Vec3::Z * e) - under(self.at + Vec3::Z * e),
            )
            .normalize();
            let inertia = self.inertia();
            let mut deep = 0_f32;
            for k in 0..8 {
                let s = |b: i32| if k >> b & 1 == 0 { -1. } else { 1. };
                let arm = self.turn * (self.half * Vec3::new(s(0), s(1), s(2)));
                let p = self.at + arm;
                let into = under(p) - p.y;
                if into <= 0. {
                    continue;
                }
                touched = true;
                deep = deep.max(into);
                let v = self.speed + self.spin.cross(arm);
                let hits = v.dot(lean);
                if hits >= 0. {
                    continue;
                }
                self.struck = self.struck.max(-hits);
                let gives = |n: Vec3| {
                    let a = self.turn.inverse() * arm.cross(n);
                    let a = self.turn * (a / inertia);
                    1. / self.mass + a.cross(arm).dot(n)
                };
                let back = if hits < -1.2 && !soft { BOUNCE } else { 0. };
                let push = -hits * (1. + back) / gives(lean);
                let along = v - lean * hits;
                let slide = along.length();
                let mut all = lean * push;
                if slide > 1e-3 {
                    let way = along / slide;
                    all -= way * (slide / gives(way)).min(RUB * push);
                }
                self.speed += all / self.mass;
                let kick = self.turn.inverse() * arm.cross(all);
                self.spin += self.turn * (kick / inertia);
            }
            self.at.y += deep * 0.7;
        }
        if touched {
            self.spin *= if soft { 0.80 } else { 0.94 };
            if soft {
                self.speed *= 0.93;
            }
            self.spin = self.spin.clamp_length_max(14.);
        }
        let calm = touched && self.speed.length() < 0.35 && self.spin.length() < 0.9;
        self.still = if calm { self.still + STEP } else { 0. };
        if self.still > 0.25 || self.age > ENOUGH {
            self.rests = Some(bed);
            self.speed = Vec3::ZERO;
            self.spin = Vec3::ZERO;
        }
    }

    /// The floor it lay on is gone.
    pub fn wake(&mut self) {
        self.rests = None;
        self.still = 0.;
        self.age = 0.;
    }

    /// Whether it went through somebody who stands at `feet` on its way from
    /// `was`, and how far up it met them, from 0 to 1.
    pub fn meets(&self, was: Vec3, feet: Vec3, tall: f32) -> Option<f32> {
        /// Half of how wide a body is.
        const BODY: f32 = 0.20;
        if self.rests.is_some() || self.waits > 0. {
            return None;
        }
        let r = self.half.x.max(self.half.z).max(self.half.y) * 0.8 + BODY;
        let n = (self.at.distance(was) / 0.12).ceil().clamp(1., 16.) as i32;
        (1..=n).find_map(|i| {
            let p = was.lerp(self.at, i as f32 / n as f32) - feet;
            let y = p.y.clamp(0., tall);
            let off = Vec3::new(p.x, p.y - y, p.z);
            (off.length_squared() < r * r).then_some(y / tall)
        })
    }
}

/// Broken stone on the ground, by the square, in metres of the world.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heap {
    pub squares: BTreeMap<(i32, i32), f32>,
    /// Goes up whenever it does.
    pub changed: u32,
}

impl Heap {
    fn get(&self, c: (i32, i32)) -> f32 {
        self.squares.get(&c).copied().unwrap_or(0.)
    }

    pub fn high(&self, x: f32, z: f32) -> f32 {
        if self.squares.is_empty() {
            return 0.;
        }
        let (u, v) = (x / SQUARE - 0.5, z / SQUARE - 0.5);
        let (i, j) = (u.floor(), v.floor());
        let (a, b) = (u - i, v - j);
        let (i, j) = (i as i32, j as i32);
        let row = |j: i32| self.get((i, j)) * (1. - a) + self.get((i + 1, j)) * a;
        row(j) * (1. - b) + row(j + 1) * b
    }

    /// Cubic metres in it.
    pub fn volume(&self) -> f32 {
        self.squares.values().sum::<f32>() * SQUARE * SQUARE
    }

    /// So much comes to lie about a place. It slides until nothing is
    /// steeper than it can lie.
    pub fn pour(&mut self, x: f32, z: f32, wide: f32, volume: f32) {
        let n = (wide / SQUARE).ceil().clamp(1., 6.) as i32;
        let c = ((x / SQUARE).floor() as i32, (z / SQUARE).floor() as i32);
        let near: Vec<(i32, i32)> = (-n..=n)
            .flat_map(|i| (-n..=n).map(move |j| (c.0 + i, c.1 + j)))
            .filter(|p| {
                let (px, pz) = ((p.0 as f32 + 0.5) * SQUARE, (p.1 as f32 + 0.5) * SQUARE);
                (px - x).hypot(pz - z) <= wide.max(SQUARE * 0.75)
            })
            .collect();
        let each = volume / (near.len().max(1) as f32 * SQUARE * SQUARE);
        for p in &near {
            *self.squares.entry(*p).or_insert(0.) += each;
        }
        let mut next = near;
        for _ in 0..4000 {
            let Some(p) = next.pop() else { break };
            let here = self.get(p);
            let low = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .map(|(i, j)| (p.0 + i, p.1 + j))
                .into_iter()
                .min_by(|a, b| self.get(*a).total_cmp(&self.get(*b)))
                .unwrap_or(p);
            let over = here - self.get(low) - STEEP * SQUARE;
            if over > 0.004 {
                self.squares.insert(p, here - over * 0.5);
                *self.squares.entry(low).or_insert(0.) += over * 0.5;
                next.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(i, j)| (p.0 + i, p.1 + j)));
                next.push(p);
                next.push(low);
            }
        }
        self.changed += 1;
    }
}

/// What it does to somebody who is hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Harm {
    /// They stagger.
    Knock,
    /// It bleeds.
    Hurt,
    Kill,
}

/// Kilograms of somebody.
const SOMEBODY: f32 = 65.;

/// `mass` kilograms with that `speed`, met at `up` of their height: 1 is the
/// top of the head. Only what the body has to take up counts, so a boulder
/// does no more by its weight than one as heavy as themselves, unless it
/// comes down on them.
pub fn harm(mass: f32, speed: Vec3, up: f32) -> Option<Harm> {
    let takes = mass * SOMEBODY / (mass + SOMEBODY);
    let force = 0.5 * takes * speed.length_squared();
    if mass > 110. && speed.y < -1.2 && up > 0.5 {
        return Some(Harm::Kill);
    }
    let [knock, hurt, kill] = if up > 0.86 {
        [5., 28., 120.]
    } else if up > 0.45 {
        [14., 110., 900.]
    } else {
        [14., 95., 3_500.]
    };
    if force >= kill {
        Some(Harm::Kill)
    } else if force >= hurt {
        Some(Harm::Hurt)
    } else {
        (force >= knock).then_some(Harm::Knock)
    }
}

/// The way a stone has to leave to come down at `to`, thrown from `from` with
/// that `speed`: the high way if there are two. Nothing if it is too far.
pub fn throw(from: Vec3, to: Vec3, speed: f32, high: bool) -> Option<Vec3> {
    let d = to - from;
    let far = d.x.hypot(d.z);
    let v2 = speed * speed;
    let root = v2 * v2 - FALL * (FALL * far * far + 2. * d.y * v2);
    if root < 0. || far < 0.1 {
        return None;
    }
    let root = if high { root.sqrt() } else { -root.sqrt() };
    let up = ((v2 + root) / (FALL * far)).atan();
    let way = Vec3::new(d.x, 0., d.z) / far;
    Some((way * up.cos() + Vec3::Y * up.sin()) * speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> impl Fn(Vec3) -> (f32, Bed) {
        |_| (0., Bed::Ground)
    }

    fn fall(c: &mut Chunk, heap: &Heap) -> Vec<f32> {
        let ground = flat();
        let world = World {
            ground: &ground,
            wall: &|_, _| None,
        };
        let mut force = Vec::new();
        for _ in 0..900 {
            c.step(heap, &world);
            force.push(c.force() + c.mass * FALL * c.at.y);
            if c.rests.is_some() {
                break;
            }
        }
        force
    }

    #[test]
    fn a_piece_falls_as_fast_as_anything_and_comes_to_rest() {
        let half = Vec3::new(0.3, 0.2, 0.15);
        let mut c = Chunk::new(Vec3::Y * 8., half, 120., Vec3::X * 2., Vec3::Z * 1.5, 0.);
        let force = fall(&mut c, &Heap::default());
        // The square root of twice the height over g, and a while to roll.
        let t = c.age;
        assert!((1.2..6.).contains(&t), "{t}");
        assert_eq!(c.rests, Some(Bed::Ground));
        assert!(c.at.y > 0.08 && c.at.y < 0.42, "{}", c.at.y);
        assert!(c.at.x > 1.5 && c.at.x < 9., "{}", c.at.x);
        // Nothing gains force by itself.
        let first = force[0];
        assert!(force.iter().all(|f| *f < first * 1.03), "{first}");
    }

    #[test]
    fn a_heap_is_no_steeper_than_rubble_lies_and_loses_nothing() {
        let mut heap = Heap::default();
        for k in 0..60 {
            let a = k as f32 * 2.4;
            heap.pour(3. + 0.3 * a.cos(), -2. + 0.3 * a.sin(), 0.5, 0.2);
        }
        assert!((heap.volume() - 12.).abs() < 0.05, "{}", heap.volume());
        let mut worst = 0_f32;
        for (&(i, j), h) in &heap.squares {
            for (a, b) in [(1, 0), (0, 1)] {
                worst = worst.max((h - heap.get((i + a, j + b))).abs() / SQUARE);
            }
        }
        println!("steepest {worst}, high {}", heap.high(3., -2.));
        assert!(worst < STEEP * 1.12, "{worst}");
        assert!(heap.high(3., -2.) > 1.);
        // The next one lies on top.
        let mut c = Chunk::new(
            Vec3::new(3., 6., -2.),
            Vec3::splat(0.2),
            60.,
            Vec3::ZERO,
            Vec3::ZERO,
            0.,
        );
        fall(&mut c, &heap);
        assert!(c.at.y > 0.5, "{}", c.at.y);
    }

    #[test]
    fn what_is_big_kills_and_what_is_small_only_hurts() {
        let down = |v: f32| Vec3::NEG_Y * v;
        assert_eq!(harm(0.1, down(6.), 0.5), None);
        assert_eq!(harm(1.5, down(5.), 0.6), Some(Harm::Knock));
        assert_eq!(harm(6., down(8.), 0.3), Some(Harm::Hurt));
        assert_eq!(harm(12., down(9.), 1.), Some(Harm::Kill));
        assert_eq!(harm(400., down(3.), 1.), Some(Harm::Kill));
        // A boulder that hardly rolls does nothing much.
        assert!(harm(400., Vec3::X * 0.5, 0.2) < Some(Harm::Hurt));
        let mut last = None;
        for m in 1..200 {
            let now = harm(m as f32, down(7.), 0.7);
            assert!(now >= last);
            last = now;
        }
    }

    #[test]
    fn only_those_it_touches_are_hit() {
        let mut c = Chunk::new(
            Vec3::new(0., 1., 0.),
            Vec3::splat(0.2),
            50.,
            Vec3::NEG_Y * 6.,
            Vec3::ZERO,
            0.,
        );
        let was = Vec3::new(0., 1.9, 0.);
        assert!(c.meets(was, Vec3::ZERO, 1.7).is_some_and(|u| u > 0.9));
        assert!(c.meets(was, Vec3::X * 0.3, 1.7).is_some());
        assert_eq!(c.meets(was, Vec3::X * 0.5, 1.7), None);
        c.rests = Some(Bed::Ground);
        assert_eq!(c.meets(was, Vec3::ZERO, 1.7), None);
    }

    #[test]
    fn a_stone_comes_down_where_it_was_aimed() {
        let (from, to) = (Vec3::new(-60., 8., 4.), Vec3::new(20., 3., -9.));
        for high in [true, false] {
            let mut v = throw(from, to, 40., high).unwrap();
            let mut p = from;
            let mut near = f32::MAX;
            while p.y > -5. {
                v.y -= FALL * 0.0005;
                p += v * 0.0005;
                near = near.min(p.distance(to));
            }
            assert!(near < 0.2, "{near}");
        }
        assert!(throw(from, to * 9., 40., true).is_none());
    }
}
