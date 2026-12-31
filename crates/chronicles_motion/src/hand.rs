//! What a hand does: where it rests, how it is turned and how it is closed.
use crate::{
    bone,
    ik::{self, Reach},
    marks::Spot,
    math::{frame, lerp, signed, wander},
    pose::{Digits, Joints},
    rig::Skeleton,
};
use glam::{Quat, Vec3};

/// The part of the hand that touches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Palm,
    /// The first pads of the fingers.
    Pads,
    /// The tips of the middle fingers, however they are bent.
    Tips,
    /// The base of the palm.
    Heel,
    Back,
    /// The side of the forefinger.
    Edge,
    /// The middle of the forefinger, for something that hangs over it.
    Finger,
    /// The hollow of a fist between thumb and forefinger. The palm looks
    /// into the spot's surface and the thumb's side lies on the spot.
    Fist,
    Wrist,
}

/// A hand laid on something, or held in the air as if it were.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub spot: Spot,
    /// The way the fingers point, in the rest space of the spot's bone.
    pub along: Vec3,
    pub with: Touch,
    /// Room left between hand and skin.
    pub gap: f32,
    /// The wrist lifted off the surface about the touch, in radians.
    pub lift: f32,
    /// Where the elbow is wanted, seen from the chest, and how firmly.
    pub elbow: Vec3,
    pub firm: f32,
}

/// An arm that hangs or is held up by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hang {
    /// Upper arm forward and out from hanging, and turned inward.
    pub forward: f32,
    pub out: f32,
    pub inward: f32,
    /// Elbow from straight, forearm palm back, wrist toward the palm.
    pub elbow: f32,
    pub roll: f32,
    pub wrist: [f32; 2],
    /// How much gravity keeps the arm plumb when the trunk leans.
    pub plumb: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    Hang(Hang),
    On(Contact),
}

/// Model space, for something that is not on the body.
pub const OPEN: usize = usize::MAX;

impl Default for Hang {
    fn default() -> Self {
        Self {
            forward: 0.02,
            out: 0.035,
            inward: 0.16,
            elbow: 0.33,
            roll: 0.62,
            wrist: [0.10, 0.],
            plumb: 0.85,
        }
    }
}

impl Hang {
    /// Smooth linear blend between two hanging arm poses.
    pub fn lerp(&self, to: &Self, t: f32) -> Self {
        Self {
            forward: lerp(self.forward, to.forward, t),
            out: lerp(self.out, to.out, t),
            inward: lerp(self.inward, to.inward, t),
            elbow: lerp(self.elbow, to.elbow, t),
            roll: lerp(self.roll, to.roll, t),
            wrist: [
                lerp(self.wrist[0], to.wrist[0], t),
                lerp(self.wrist[1], to.wrist[1], t),
            ],
            plumb: lerp(self.plumb, to.plumb, t),
        }
    }
}

impl Hold {
    /// Procedural morphism between two holds: continuously blends `Hang <-> Hang`
    /// and same-bone `On <-> On` contacts; switches cleanly across different bones
    /// or `Hang <-> On` so `Actor`'s `Glide<ARM>` + clearance arc handles the path.
    pub fn morph(&self, to: &Self, t: f32) -> Self {
        let t = t.clamp(0., 1.);
        match (self, to) {
            (Self::Hang(a), Self::Hang(b)) => Self::Hang(a.lerp(b, t)),
            (Self::On(a), Self::On(b)) if a.spot.bone == b.spot.bone => Self::On(Contact {
                spot: Spot {
                    bone: a.spot.bone,
                    at: a.spot.at.lerp(b.spot.at, t),
                    out: a.spot.out.lerp(b.spot.out, t).normalize_or(b.spot.out),
                },
                along: a.along.lerp(b.along, t).normalize_or(b.along),
                with: if t < 0.5 { a.with } else { b.with },
                gap: lerp(a.gap, b.gap, t),
                lift: lerp(a.lift, b.lift, t),
                elbow: a.elbow.lerp(b.elbow, t),
                firm: lerp(a.firm, b.firm, t),
            }),
            (_, b) => *b,
        }
    }
}

impl Contact {
    pub fn new(spot: Spot, along: Vec3, with: Touch) -> Self {
        let side = if spot.at.x < 0. { -1. } else { 1. };
        Self {
            spot,
            along,
            with,
            gap: 0.,
            lift: 0.,
            elbow: Vec3::new(0.6 * side, -0.8, -0.2),
            firm: 0.6,
        }
    }

    /// Held in the air in front of the chest: `at` in the rest space of the
    /// chest, the palm facing `palm`.
    pub fn free(at: Vec3, along: Vec3, palm: Vec3) -> Self {
        Self::new(
            Spot {
                bone: bone::CHEST,
                at,
                out: -palm.normalize(),
            },
            along,
            Touch::Palm,
        )
    }

    pub fn elbow(mut self, x: f32, y: f32, z: f32, firm: f32) -> Self {
        self.elbow = Vec3::new(x, y, z);
        self.firm = firm;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn lift(mut self, lift: f32) -> Self {
        self.lift = lift;
        self
    }

    /// Where wrist and hand must be for the touch to meet the spot now.
    pub fn reach(
        &self,
        s: &Skeleton,
        side: usize,
        joints: &Joints,
        chest: Quat,
        digits: &Digits,
    ) -> Reach {
        let p = &s.palm[side];
        let (at, out, turn) = if self.spot.bone == OPEN {
            (self.spot.at, self.spot.out, Quat::IDENTITY)
        } else {
            let (at, out) = self.spot.now(s, joints);
            (at, out, joints.all[self.spot.bone].turn)
        };
        let along = turn * self.along;
        let flat = (along - out * along.dot(out))
            .try_normalize()
            .unwrap_or_else(|| out.any_orthonormal_vector());
        let (sin, cos) = self.lift.sin_cos();
        // The palm looks into what it lies on; the back of a hand looks away.
        let face = if self.with == Touch::Back { out } else { -out };
        let (d, f) = (flat * cos + face * sin, face * cos - flat * sin);
        let hand = frame(d, f) * frame(p.along, p.face).inverse();
        let touch = match self.with {
            Touch::Palm => p.along * 0.072 + p.face * 0.021,
            Touch::Pads => p.along * 0.112 + p.face * 0.015,
            Touch::Heel => p.along * 0.024 + p.face * 0.024,
            Touch::Back => p.along * 0.062 - p.face * 0.016,
            Touch::Edge => p.along * 0.088 + p.thumb * 0.040,
            Touch::Wrist => p.face * 0.022,
            Touch::Fist => p.along * 0.062 + p.thumb * 0.046 + p.face * 0.016,
            Touch::Tips => tip(s, side, digits, 2) + p.face * 0.006,
            Touch::Finger => {
                let [_, middle, last, _] = points(s, side, digits, 1);
                middle.lerp(last, 0.6)
            }
        };
        Reach {
            wrist: at + out * self.gap - hand * touch,
            hand,
            elbow: chest * self.elbow,
            firm: self.firm,
        }
    }
}

/// Where the tip of a finger is from the wrist, with the hand unturned.
pub fn tip(s: &Skeleton, side: usize, digits: &Digits, finger: usize) -> Vec3 {
    points(s, side, digits, finger)[3]
}

/// Where the three joints of a finger and its tip are from the wrist, with
/// the hand unturned.
fn points(s: &Skeleton, side: usize, digits: &Digits, finger: usize) -> [Vec3; 4] {
    let (mut at, mut turn, mut from) = (Vec3::ZERO, Quat::IDENTITY, s.at(side, bone::HAND));
    let mut all = [Vec3::ZERO; 4];
    for (k, point) in all.iter_mut().take(3).enumerate() {
        let (b, t) = digits.joint(s, side, finger, k);
        at += turn * (b - from);
        from = b;
        turn *= t;
        *point = at;
    }
    all[3] = at + turn * (s.palm[side].tips[finger] - from);
    all
}

impl Digits {
    /// Where a finger joint is at rest and how it is turned on the last.
    pub fn joint(&self, s: &Skeleton, side: usize, finger: usize, k: usize) -> (Vec3, Quat) {
        let p = &s.palm[side];
        let sx = bone::sign(side);
        let bend =
            Quat::from_axis_angle(p.hinge[finger][k], self.bend[finger][k] - p.bend[finger][k]);
        let at = s.rest[bone::finger(side, finger, k)];
        if k > 0 {
            return (at, bend);
        }
        let first = if finger == 0 {
            // The saddle joint: over the palm about the length of the hand,
            // away from it about the way the palm faces.
            Quat::from_axis_angle(p.along, self.thumb[0] * sx)
                * Quat::from_axis_angle(p.face, self.thumb[1] * sx)
        } else {
            Quat::from_axis_angle(p.face, self.spread[finger] * sx)
        };
        (at, first * bend)
    }

    fn of(thumb: [f32; 3], fingers: [[f32; 3]; 4], spread: [f32; 4], root: [f32; 2]) -> Self {
        Self {
            bend: [thumb, fingers[0], fingers[1], fingers[2], fingers[3]],
            spread: [0., spread[0], spread[1], spread[2], spread[3]],
            thumb: root,
        }
    }

    /// Hanging at ease, each finger a little more curled than the last.
    pub fn loose() -> Self {
        Self::of(
            [0.24, 0.26, 0.34],
            [
                [0.42, 0.60, 0.30],
                [0.52, 0.70, 0.36],
                [0.58, 0.76, 0.40],
                [0.60, 0.74, 0.40],
            ],
            [0.0, 0., 0.02, 0.02],
            [0.26, -0.02],
        )
    }

    /// Open and flat, as on a cheek.
    pub fn flat() -> Self {
        Self::of(
            [0.12, 0.10, 0.10],
            [
                [0.06, 0.14, 0.08],
                [0.08, 0.16, 0.09],
                [0.10, 0.17, 0.10],
                [0.14, 0.18, 0.12],
            ],
            [0.02, 0., -0.02, -0.05],
            [0.10, 0.05],
        )
    }

    /// Pressed on something level that carries it: the thumb lies beside it.
    pub fn press() -> Self {
        Self::of(
            [-0.10, -0.12, -0.16],
            [
                [-0.02, 0.05, 0.02],
                [-0.02, 0.05, 0.02],
                [0.00, 0.06, 0.03],
                [0.02, 0.07, 0.03],
            ],
            [0.10, 0.02, -0.07, -0.18],
            [-0.34, 0.36],
        )
    }

    /// Closed round something the size of a face.
    pub fn cup() -> Self {
        Self::of(
            [0.20, 0.22, 0.20],
            [
                [0.24, 0.30, 0.16],
                [0.28, 0.34, 0.18],
                [0.32, 0.36, 0.20],
                [0.38, 0.38, 0.22],
            ],
            [0.01, 0., -0.01, -0.03],
            [0.22, 0.05],
        )
    }

    /// Closed round an arm.
    pub fn wrap() -> Self {
        Self::of(
            [0.24, 0.30, 0.30],
            [
                [0.56, 0.62, 0.32],
                [0.62, 0.66, 0.34],
                [0.66, 0.68, 0.36],
                [0.70, 0.66, 0.36],
            ],
            [0.02, 0., -0.01, -0.03],
            [0.44, 0.10],
        )
    }

    pub fn fist() -> Self {
        Self::of(
            [0.42, 0.62, 0.70],
            [
                [1.30, 1.66, 0.95],
                [1.38, 1.70, 1.00],
                [1.42, 1.70, 1.00],
                [1.46, 1.62, 0.95],
            ],
            [0., 0., 0., 0.],
            [0.62, -0.10],
        )
    }

    /// Fingers stiff and apart.
    pub fn splay() -> Self {
        Self::of(
            [0.06, 0.02, 0.],
            [
                [0.02, 0.10, 0.06],
                [0.02, 0.08, 0.05],
                [0.05, 0.10, 0.06],
                [0.10, 0.12, 0.08],
            ],
            [0.20, 0.03, -0.13, -0.32],
            [0.0, 0.32],
        )
    }

    pub fn point() -> Self {
        let mut d = Self::fist();
        d.bend[1] = [0.12, 0.10, 0.05];
        d.bend[0] = [0.40, 0.55, 0.50];
        d
    }

    /// The little finger out of a loose fist, and hooked by `hooked`.
    pub fn pinky(hooked: f32) -> Self {
        let mut d = Self::fist();
        let bend = |straight: f32, bent: f32| straight + (bent - straight) * hooked;
        d.bend[4] = [bend(0.10, 0.34), bend(0.16, 1.02), bend(0.10, 0.55)];
        d.bend[0] = [0.40, 0.50, 0.45];
        d
    }

    /// Finger and thumb nearly together, the others following.
    pub fn pinch() -> Self {
        Self::of(
            [0.34, 0.36, 0.30],
            [
                [0.72, 0.80, 0.42],
                [0.66, 0.72, 0.36],
                [0.52, 0.62, 0.32],
                [0.42, 0.56, 0.30],
            ],
            [0.02, 0., -0.05, -0.12],
            [0.56, 0.02],
        )
    }

    /// Held out for another hand, the thumb off it.
    pub fn give() -> Self {
        let mut d = Self::flat().lerp(&Self::offer(), 0.35);
        d.thumb = [0.02, 0.42];
        d
    }

    /// Closed round the edge of another hand.
    pub fn shake() -> Self {
        Self::of(
            [0.22, 0.34, 0.30],
            [
                [0.40, 0.52, 0.26],
                [0.50, 0.62, 0.30],
                [0.58, 0.68, 0.34],
                [0.62, 0.66, 0.34],
            ],
            [0.03, 0., -0.02, -0.05],
            [0.38, 0.20],
        )
    }

    /// The forefinger out and a little hooked, for something to go round it,
    /// the thumb near its side and the others out of the way.
    pub fn hook() -> Self {
        Self::of(
            [0.26, 0.34, 0.26],
            [
                [0.34, 0.38, 0.22],
                [0.80, 1.00, 0.52],
                [0.98, 1.16, 0.60],
                [1.02, 1.10, 0.58],
            ],
            [0.04, 0., 0., -0.02],
            [0.40, 0.06],
        )
    }

    /// Open toward somebody, the fingers falling away from the first.
    pub fn offer() -> Self {
        Self::of(
            [0.14, 0.12, 0.10],
            [
                [0.10, 0.22, 0.12],
                [0.18, 0.28, 0.16],
                [0.28, 0.36, 0.20],
                [0.36, 0.42, 0.24],
            ],
            [0.08, 0.01, -0.06, -0.15],
            [0.04, 0.20],
        )
    }

    /// This hand's own way of doing it, and the small stir of a living hand.
    pub fn alive(mut self, seed: u64, side: usize, clock: f64, stir: f32) -> Self {
        for (d, bends) in self.bend.iter_mut().enumerate() {
            let key = (side * 8 + d) as u64;
            // Joints of a finger move together, the last with the middle one.
            let own = 0.05 * signed(seed, 900 + key);
            let move_ = 0.055 * stir * wander(seed, 910 + key, clock, 0.33);
            let whole = 0.05 * stir * wander(seed, 930 + side as u64, clock, 0.21);
            for (k, b) in bends.iter_mut().enumerate() {
                *b += (own + move_ + whole) * [0.8, 1., 0.6][k];
            }
        }
        self
    }

    /// Keeps the fingers inside the range a hand has. The last joint of a
    /// finger cannot bend without the one before it.
    pub fn limit(&mut self) {
        for (d, b) in self.bend.iter_mut().enumerate() {
            if d == 0 {
                b[0] = b[0].clamp(-0.25, 0.9);
                b[1] = b[1].clamp(-0.15, 1.0);
                b[2] = b[2].clamp(-0.25, 1.35);
            } else {
                b[0] = b[0].clamp(-0.45, 1.55);
                b[1] = b[1].clamp(0., 1.85);
                b[2] = b[2].clamp(0., 0.75 * b[1] + 0.25).min(1.2);
            }
        }
        for (k, x) in self.spread.iter_mut().enumerate() {
            // A closed finger cannot be spread.
            let shut = 1. - (self.bend[k][0] / 1.3).clamp(0., 1.);
            *x = x.clamp(-0.42, 0.36) * lerp(0.15, 1., shut);
        }
        self.thumb[0] = self.thumb[0].clamp(-0.35, 0.95);
        self.thumb[1] = self.thumb[1].clamp(-0.35, 0.65);
    }
}

impl Hang {
    /// The upper arm's turn from hanging, seen from the chest, for a chest
    /// turned `chest` in model space whose heading is `yaw`.
    pub fn upper(&self, s: &Skeleton, side: usize, chest: Quat, yaw: f32) -> Quat {
        let sx = bone::sign(side);
        // The figure was modelled with its arms held off the hips. At ease
        // they come in as far as the shoulders are wider than the hips.
        let out = self.out + s.flank - if s.broad { 0.105 } else { 0.045 };
        let own = Quat::from_rotation_z(sx * out)
            * Quat::from_rotation_x(-self.forward)
            * Quat::from_axis_angle(s.arm[side].upper, sx * self.inward);
        // Plumb: as if the chest stood upright, looking the way it does.
        let stand = Quat::from_rotation_y(yaw);
        let carried = chest.inverse() * stand;
        let hung = Quat::IDENTITY.slerp(carried, self.plumb);
        (hung * own).normalize()
    }

    pub fn arm(&self, s: &Skeleton, side: usize, chest: Quat, yaw: f32) -> crate::pose::Arm {
        let mut arm = crate::pose::Arm {
            upper: self.upper(s, side, chest, yaw),
            elbow: self.elbow,
            roll: self.roll,
            wrist: ik::wrist(s, side, self.wrist),
        };
        arm.limit(s, side);
        arm
    }
}
