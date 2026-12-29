//! How a cut tree comes down. It leans while the last fibres creak, turns
//! about them faster and faster, tears loose, and its foot drops in front of
//! the stump. Boughs trail behind and swing on when the trunk has stopped.
use super::*;

/// Seconds in which it hangs on the hinge before it goes.
const CREAK: f32 = 0.75;
/// The hinge tears at this lean.
const TEAR: f32 = 0.98;
const G: f32 = 9.81;

/// What is only needed while the game runs.
#[derive(Clone, Debug, Default)]
pub struct Body {
    pub boughs: Vec<Entity>,
    /// Wood of the trunk, wood of the boughs, and leaves.
    pub skins: Vec<Handle<breeze::Foliage>>,
    pub leaf: Option<Handle<Mesh>>,
    pub hinge: Vec3,
    pub land: Vec3,
    pub ground: Vec4,
    age: f32,
    angle: f32,
    speed: f32,
    drop: f32,
    drop_speed: f32,
    lag: f32,
    lag_speed: f32,
    torn: bool,
    landed: Option<f32>,
}

/// What can be heard and seen of it in this moment.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Moment {
    pub tore: bool,
    pub landed: bool,
}

impl Body {
    /// Take up a fall at `share` of its way.
    pub fn resume(&mut self, share: f32, rest: f32) {
        self.angle = rest * share;
        self.age = if share > 0. { CREAK } else { 0. };
        self.torn = self.angle >= TEAR;
        self.drop = if share >= 1. { 1. } else { 0. };
        self.landed = (share >= 1.).then_some(9.);
    }

    pub fn step(&mut self, dt: f32, height: f32, rest: f32) -> Moment {
        let mut moment = Moment::default();
        // Fixed steps, so that every frame rate sees the same fall.
        let steps = (dt * 120.).ceil().max(1.);
        for _ in 0..steps as usize {
            self.advance(dt / steps, height, rest, &mut moment);
        }
        moment
    }

    fn advance(&mut self, dt: f32, height: f32, rest: f32, moment: &mut Moment) {
        self.age += dt;
        let before = self.speed;
        if let Some(t) = &mut self.landed {
            *t += dt;
        }
        // A long slender body turning about its foot.
        let pull = 1.9 * G / height.max(1.5) * self.angle.max(0.02).sin();
        if self.age < CREAK {
            // It gives in small jerks.
            let u = self.age / CREAK;
            self.speed = 0.10 * u * (1. + 0.9 * (self.age * 23.).sin());
        } else {
            self.speed += (pull - 0.10 * self.speed * self.speed) * dt;
            // The crown meets the ground first and takes some of the blow.
            let left = (rest - self.angle) / 0.24;
            if left < 1. {
                self.speed -= self.speed * 3.4 * (1. - left.max(0.)) * dt;
            }
        }
        self.angle += self.speed * dt;
        if self.angle >= rest {
            self.angle = rest;
            if self.landed.is_none() {
                self.landed = Some(0.);
                moment.landed = true;
            }
            self.speed = if self.speed > 0.16 {
                -0.17 * self.speed
            } else {
                0.
            };
        }
        if !self.torn && self.angle >= TEAR.min(rest * 0.8) {
            self.torn = true;
            moment.tore = true;
        }
        if self.torn && self.drop < 1. {
            self.drop_speed += G * dt;
            let way = (self.hinge.y - self.land.y).max(0.12);
            self.drop = (self.drop + self.drop_speed * dt / way).min(1.);
        }
        // The crown is dragged along by the trunk.
        let push = -(self.speed - before) / dt.max(1e-4);
        let air = -0.55 * self.speed;
        self.lag_speed += (46. * (0.05 * air - self.lag) - 3.6 * self.lag_speed
            + 0.030 * push.clamp(-60., 60.))
            * dt;
        self.lag = (self.lag + self.lag_speed * dt).clamp(-0.11, 0.11);
    }

    pub fn share(&self, rest: f32) -> f32 {
        (self.angle / rest).clamp(0., 1.)
    }

    /// It lies there, though its boughs may still swing.
    pub fn lies(&self) -> bool {
        self.landed.is_some_and(|t| t > 0.7) && self.drop >= 1.
    }

    pub fn quiet(&self) -> bool {
        self.landed.is_some_and(|t| t > 1.5) && self.drop >= 1.
    }

    /// Where the hinge of the trunk is, and how far it leans.
    pub fn place(&self) -> (Vec3, f32) {
        let mut p = self.hinge.lerp(self.land, self.drop);
        let slide = terrain::smooth(self.drop);
        p.x = self.hinge.x + (self.land.x - self.hinge.x) * slide;
        p.z = self.hinge.z + (self.land.z - self.hinge.z) * slide;
        (p, self.angle)
    }

    /// The bend of the crown in the world, and how calm it is in the wind.
    pub fn sag(&self, dir: Vec2, height: f32) -> Vec4 {
        let way = Vec3::new(
            dir.x * self.angle.cos(),
            -self.angle.sin(),
            dir.y * self.angle.cos(),
        );
        (way * self.lag * height).extend(0.92 * terrain::smooth(self.angle * 1.4))
    }
}

/// The plane on which the crown comes to lie.
pub fn ground(at: Vec3, dir: Vec2, height: f32, floor: impl Fn(Vec2) -> f32) -> Vec4 {
    let middle = at.xz() + dir * height * 0.62;
    let (a, s) = (dir * height * 0.3, dir.perp() * height * 0.16);
    let rise = Vec2::new(
        (floor(middle + a) - floor(middle - a)) / (0.6 * height),
        (floor(middle + s) - floor(middle - s)) / (0.32 * height),
    );
    let slope = dir * rise.x + dir.perp() * rise.y;
    let n = Vec3::new(-slope.x, 1., -slope.y).normalize();
    let p = Vec3::new(middle.x, floor(middle), middle.y);
    n.extend(n.dot(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_hesitates_then_speeds_up_tears_and_comes_to_rest() {
        for height in [2.5, 7., 13.] {
            let mut b = Body {
                hinge: Vec3::Y * 0.6,
                land: Vec3::new(0.6, 0.2, 0.),
                ..default()
            };
            let (mut t, mut last, mut tore, mut landed) = (0., 0., None, None);
            let mut fastest = (0., 0.);
            while !b.quiet() {
                let m = b.step(1. / 60., height, 1.55);
                t += 1. / 60.;
                if m.tore {
                    tore = Some(t);
                }
                if m.landed {
                    assert!(landed.is_none());
                    landed = Some(t);
                }
                if b.angle - last > fastest.0 {
                    fastest = (b.angle - last, t);
                }
                last = b.angle;
                assert!(b.angle <= 1.55 && b.lag.abs() < 0.12);
                assert!(t < 9., "never lies still");
            }
            let (tore, landed) = (tore.unwrap(), landed.unwrap());
            assert!(
                tore < landed && (1.4..5.).contains(&landed),
                "{height}: {landed}"
            );
            assert!(fastest.1 > 0.6 * landed, "it goes fastest near the end");
            assert_eq!(b.place().0, b.land);
            assert!((b.share(1.55) - 1.).abs() < 0.01);
        }
    }

    #[test]
    fn a_saved_fall_is_taken_up_where_it_was() {
        let mut b = Body::default();
        b.resume(0.5, 1.5);
        assert!((b.share(1.5) - 0.5).abs() < 1e-5 && !b.quiet());
        b.resume(1., 1.5);
        assert!(b.quiet() && b.place().1 == 1.5);
    }
}
