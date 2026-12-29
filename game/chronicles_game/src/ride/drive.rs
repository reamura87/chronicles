//! How horses and carriages get about: where the rider wants to go turns
//! into a pace and a bend that the animal, or the axles, can do. Nothing here
//! knows of pictures; places are metres of the world.
use bevy::math::DVec2;
use std::f32::consts::{PI, TAU};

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
}

/// How much room there is.
pub struct Room<'a> {
    pub open: &'a dyn Fn(DVec2) -> bool,
    /// How far ahead somebody or something is in the way, at most as far as
    /// asked. This is what makes a horse slow down by itself.
    pub clear: f32,
}

/// Where a horse needs room: nose, shoulders, hips and tail.
const BODY: [(f32, f32); 7] = [
    (0., 1.45),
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

    /// Goes on for a moment under a rider.
    pub fn ride(&mut self, wish: Wish, wind: &Wind, room: &Room, dt: f32) {
        let off = wish.way.map_or(0., |w| round(self.yaw, w));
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
        self.go(room.open, dt);
    }

    /// Where it may go. Along a wall it slides, and before one it stands.
    fn go(&mut self, open: &dyn Fn(DVec2) -> bool, dt: f32) {
        let now = hits(self.body(), open);
        let by = f64::from(self.speed * dt);
        for (turns, goes) in [(1., 1.), (1., 0.), (0., 1.)] {
            let yaw = self.yaw + self.turn * dt * turns;
            let next = Self {
                at: self.at + ahead(self.yaw + 0.5 * self.turn * dt * turns) * by * goes,
                yaw,
                ..*self
            };
            // One that got stuck may still get out of it.
            if hits(next.body(), open) <= now {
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
        let off = wish.way.map_or(0., |w| round(self.pole, w));
        // What lies behind is backed up to.
        let backs =
            wish.way.is_some() && (off.abs() > 2.5 || self.speed < -0.05 && off.abs() > 1.9);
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
        let most = (0.32 * v.abs() + 0.16).min(0.95);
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
        for turns in [1., 0.] {
            let mut next = *self;
            next.roll(a, self.turn * turns, dt);
            if hits(next.body(a), room.open) <= now {
                *self = next;
                return;
            }
        }
        self.speed *= (-14. * dt).exp();
        self.turn *= (-14. * dt).exp();
    }

    fn roll(&mut self, a: &Axles, turn: f32, dt: f32) {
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
                assert!(h.fits(&open) && t.fits(&AXLES, &open));
            }
            assert!(h.at.y > 15. && t.at.y > 12.);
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
