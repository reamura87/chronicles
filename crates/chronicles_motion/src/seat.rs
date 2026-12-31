//! Somebody who sits on what carries them: astride a horse, on the box of a
//! carriage or on a bench inside. The feet and hands are told where to be,
//! and the legs are solved from there, whatever size the rider has.
use crate::{
    aim::{Aim, Bent, Laid},
    bone,
    hand::{Contact, Hold, OPEN, Touch},
    marks::Spot,
    pose::Digits,
    rig::Skeleton,
};
use glam::{EulerRot, Mat3, Quat, Vec3};

/// Everything is seen from the root of the figure, which faces along +Z, and
/// in its own size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// The middle of the pelvis and how it is turned.
    pub at: Vec3,
    pub turn: Quat,
    /// Where the ball of each foot rests, by the side of the bones.
    pub feet: [Vec3; 2],
    /// How far the knees point outwards: more round a horse than on a bench.
    pub open: f32,
    /// Where each fist is that holds something. Hands without anything lie
    /// on the thighs.
    pub fists: [Option<Vec3>; 2],
    /// They have the reins, or hold on to a saddle.
    pub reins: bool,
    /// How far the trunk leans forward over the hips.
    pub lean: f32,
    /// How much of the trunk and of the legs the seat has, 0 to 1. The rest
    /// of them still stands.
    pub much: [f32; 2],
}

/// From the ball of a foot to its ankle.
const ANKLE: Vec3 = Vec3::new(0., 0.080, -0.105);

impl Seat {
    /// The leg that brings the ball of a foot to its place, and where the
    /// knee is then.
    pub fn leg(&self, s: &Skeleton, k: usize) -> (Bent, Vec3) {
        let sx = bone::sign(k);
        let hip = self.at + self.turn * (s.at(k, bone::THIGH) - s.rest[bone::PELVIS]);
        let to = self.turn.inverse() * (self.feet[k] + ANKLE - hip);
        let [thigh, shin] = s.leg;
        let long = to
            .length()
            .clamp((thigh - shin).abs() + 0.05, (thigh + shin) * 0.996);
        let to = to.normalize_or(Vec3::NEG_Y);
        let angle = |a: f32, b: f32, c: f32| {
            ((a * a + b * b - c * c) / (2. * a * b))
                .clamp(-1., 1.)
                .acos()
        };
        let (rise, bend) = (angle(thigh, long, shin), angle(thigh, shin, long));
        let ahead = Vec3::new(self.open * sx, 0.15, 1.);
        let ahead = (ahead - to * ahead.dot(to)).normalize_or(Vec3::Z);
        let (sin, cos) = rise.sin_cos();
        let down = to * cos + ahead * sin;
        let front = ahead * cos - to * sin;
        let q = Quat::from_mat3(&Mat3::from_cols((-down).cross(front), -down, front)).normalize();
        let (z, x, y) = q.to_euler(EulerRot::ZXY);
        let knee = std::f32::consts::PI - bend;
        // The sole is level, the heel a little lower than the toes.
        let shin_turn = self.turn * q * Quat::from_rotation_x(knee);
        let foot = ((shin_turn * Vec3::Z).y).atan2((shin_turn * Vec3::Y).y) - 0.09;
        let bent = Bent {
            thigh: Vec3::new(-x, z * sx, y * sx),
            knee,
            foot: foot.clamp(-0.55, 0.9),
        };
        (bent, hip + self.turn * down * thigh)
    }

    pub(crate) fn take(&self, s: &Skeleton, a: &mut Aim) {
        let legs = [0, 1].map(|k| self.leg(s, k));
        a.laid = Some(Laid {
            at: self.at,
            turn: self.turn,
            legs: legs.map(|l| l.0),
            much: self.much,
        });
        a.travel = Default::default();
        a.shift = Vec3::ZERO;
        a.pelvis = Vec3::ZERO;
        a.waist.x += 0.55 * self.lean;
        a.chest.x += 0.45 * self.lean;
        for (k, leg) in legs.iter().enumerate() {
            let sx = bone::sign(k);
            let hold = |at, out, along: Vec3, with| {
                Contact::new(
                    Spot {
                        bone: OPEN,
                        at,
                        out,
                    },
                    along.normalize(),
                    with,
                )
            };
            a.hands[k] = Hold::On(match self.fists[k] {
                Some(at) => {
                    a.digits[k] = Digits::fist();
                    let out = Vec3::new(0.93 * sx, 0.24, 0.10).normalize();
                    hold(at, out, Vec3::new(-0.34 * sx, -0.16, 1.), Touch::Fist).elbow(
                        0.46 * sx,
                        -0.92,
                        -0.30,
                        0.7,
                    )
                }
                None => {
                    a.digits[k] = Digits::loose();
                    let hip = self.at + self.turn * (s.at(k, bone::THIGH) - s.rest[bone::PELVIS]);
                    let at = hip.lerp(leg.1, 0.66) + Vec3::new(-0.012 * sx, 0.078, 0.);
                    hold(at, Vec3::Y, Vec3::new(-0.42 * sx, -0.05, 1.), Touch::Palm).elbow(
                        0.60 * sx,
                        -0.80,
                        -0.25,
                        0.7,
                    )
                }
            });
        }
        a.first = 0;
    }
}
