//! The skeleton at rest: where each joint of a figure sits, how long the
//! bones are and which way each hinge bends.
use crate::bone::{self, COUNT};
use glam::Vec3;

/// Joints of the arm and hand on the left, in 0.1 mm. From the markers of
/// the CC0 MakeHuman base, carried through `tools/convert_body.py` like the
/// skin: clavicle, shoulder, elbow, wrist, then each digit with its tip.
type Upper = ([[i16; 3]; 4], [[[i16; 3]; 4]; 5]);

#[rustfmt::skip]
const FEMALE: Upper = (
    [[229, 13832, 120], [1480, 13660, 0], [1910, 10740, -200], [2260, 8510, 370]],
    [
        [[2209, 8246, 625], [2039, 8178, 723], [1918, 8001, 852], [1825, 7807, 926]],
        [[2246, 7705, 791], [2212, 7500, 864], [2155, 7324, 907], [2067, 7125, 946]],
        [[2330, 7660, 641], [2292, 7371, 674], [2240, 7143, 706], [2170, 6929, 720]],
        [[2368, 7660, 513], [2354, 7400, 512], [2316, 7194, 516], [2261, 6977, 502]],
        [[2374, 7687, 368], [2357, 7509, 346], [2328, 7383, 332], [2292, 7224, 311]],
    ],
);

#[rustfmt::skip]
const MALE: Upper = (
    [[229, 13900, 130], [1780, 13700, 0], [2240, 10770, -200], [2420, 8540, 370]],
    [
        [[2327, 8277, 661], [2103, 8220, 774], [1933, 8056, 920], [1803, 7874, 980]],
        [[2318, 7752, 808], [2251, 7551, 874], [2162, 7375, 910], [2041, 7190, 937]],
        [[2424, 7695, 623], [2346, 7409, 632], [2261, 7192, 644], [2158, 6988, 639]],
        [[2479, 7696, 462], [2428, 7441, 431], [2367, 7236, 417], [2281, 7028, 376]],
        [[2486, 7721, 283], [2449, 7546, 240], [2404, 7422, 210], [2343, 7268, 166]],
    ],
);

/// One arm at rest.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    /// Along the upper arm, along the forearm.
    pub upper: Vec3,
    pub lower: Vec3,
    /// The elbow bends by turning the forearm about this.
    pub hinge: Vec3,
    /// How far the elbow is bent at rest.
    pub bend: f32,
    pub lengths: [f32; 2],
}

/// One hand at rest.
#[derive(Clone, Copy, Debug)]
pub struct Palm {
    /// From the wrist toward the fingers.
    pub along: Vec3,
    /// The way the palm faces.
    pub face: Vec3,
    /// From the little finger toward the thumb.
    pub thumb: Vec3,
    /// Knuckle turned about, joint by joint, to close each digit.
    pub hinge: [[Vec3; 3]; 5],
    /// How far each joint is bent at rest.
    pub bend: [[f32; 3]; 5],
    pub tips: [Vec3; 5],
}

#[derive(Clone, Debug)]
pub struct Skeleton {
    pub broad: bool,
    /// Where each joint is at rest, in model space.
    pub rest: [Vec3; COUNT],
    /// Where the same joints are in the skin and in what is worn, which are
    /// made for a grown body, and how much each bone stretches what lies on
    /// it. For grown people that is where they are, and nothing.
    pub bind: [Vec3; COUNT],
    pub grow: [Vec3; COUNT],
    pub arm: [Arm; 2],
    pub palm: [Palm; 2],
    /// Thigh and shin.
    pub leg: [f32; 2],
    /// How far in front of the ankle the ball of the foot is, the tip of the
    /// boot, and how far behind it the heel ends.
    pub ball: f32,
    pub tip: f32,
    pub heel: f32,
    /// What life has made of this body: from thin at −1 to fat at 1, and how
    /// much the years weigh, from nothing at 0 to all they can at 1.
    pub weight: f32,
    pub old: f32,
    /// How thick upper arms, forearms, thighs and calves are against those of
    /// an average figure.
    pub limbs: [f32; 4],
    /// How much further out than usual the arms hang, in radians, for the
    /// flanks that are in between.
    pub flank: f32,
    /// How large the head is against the body, next to a grown up's.
    pub head: f32,
}

/// The sole is this far under the ankle.
pub const ANKLE: f32 = 0.085;
/// The toes bend this high above the sole.
pub const TOES: f32 = 0.026;

impl Skeleton {
    /// `shape` carries a rest point to where this person's build puts it. The
    /// flag tells points of the arms from those of the trunk.
    pub fn new(broad: bool, shape: impl Fn(Vec3, bool) -> Vec3) -> Self {
        let (arms, digits) = if broad { MALE } else { FEMALE };
        let mut rest = [Vec3::ZERO; COUNT];
        for (b, y, z) in [
            (bone::PELVIS, 0.910, 0.),
            (bone::LOIN, 1.010, -0.034),
            (bone::RIBS, 1.120, -0.048),
            (bone::CHEST, 1.245, -0.046),
            (bone::NECK, 1.438, -0.030),
            (bone::NAPE, 1.490, -0.014),
            (bone::HEAD, 1.562, -0.004),
        ] {
            rest[b] = shape(Vec3::new(0., y, z), false);
        }
        let length = if broad { 1.07 } else { 0.968 };
        let ball = if broad { 0.132 } else { 0.119 };
        let mut arm = [None; 2];
        let mut palm = [None; 2];
        for side in 0..2 {
            let s = bone::sign(side);
            let place = |p: [i16; 3]| {
                Vec3::new(f32::from(p[0]) * s, f32::from(p[1]), f32::from(p[2])) * 1e-4
            };
            let at = |p: [i16; 3]| shape(place(p), true);
            let part = |k| bone::of(side, k);
            rest[part(bone::CLAVICLE)] = shape(place(arms[0]), false);
            let [shoulder, elbow, wrist] = [1, 2, 3].map(|k| at(arms[k]));
            for (k, p) in [
                (bone::DELTOID, shoulder),
                (bone::ARM, shoulder),
                (bone::ARM_LOW, shoulder),
                (bone::ELBOW, elbow),
                (bone::FOREARM, elbow),
                (bone::FOREARM_LOW, elbow),
                (bone::HAND, wrist),
            ] {
                rest[part(k)] = p;
            }
            let (u, f) = (elbow - shoulder, wrist - elbow);
            arm[side] = Some(Arm {
                upper: u.normalize(),
                lower: f.normalize(),
                hinge: u.cross(f).normalize(),
                bend: u.angle_between(f),
                lengths: [u.length(), f.length()],
            });
            let joints = digits.map(|d| d.map(at));
            let knuckles = (joints[1][0] + joints[2][0] + joints[3][0] + joints[4][0]) * 0.25;
            let along = (knuckles - wrist).normalize();
            let across = joints[1][0] - joints[4][0];
            let face = (along.cross(across) * s).normalize();
            let thumb = (face.cross(along) * s).normalize();
            let thumb = if thumb.dot(across) < 0. {
                -thumb
            } else {
                thumb
            };
            let mut hinge = [[Vec3::X; 3]; 5];
            let mut bend = [[0.; 3]; 5];
            let mut tips = [Vec3::ZERO; 5];
            for (d, j) in joints.iter().enumerate() {
                for k in 0..3 {
                    rest[bone::finger(side, d, k)] = j[k];
                }
                tips[d] = j[3];
                let step: [Vec3; 3] = std::array::from_fn(|k| (j[k + 1] - j[k]).normalize());
                // The plane the digit already curls in, checked for the
                // fingers against the plane the palm asks for.
                let curl = step[0].cross(step[2]).normalize();
                let axis = if d == 0 {
                    curl
                } else {
                    let square = step[0].cross(face).normalize();
                    (curl * 0.35 + square * 0.65).normalize()
                };
                let base = if d == 0 {
                    step[0]
                } else {
                    (j[0] - wrist).normalize()
                };
                let mut last = base;
                for k in 0..3 {
                    hinge[d][k] = axis;
                    let (a, b) = (
                        last - axis * last.dot(axis),
                        step[k] - axis * step[k].dot(axis),
                    );
                    bend[d][k] = a.cross(b).dot(axis).atan2(a.dot(b));
                    last = step[k];
                }
            }
            palm[side] = Some(Palm {
                along,
                face,
                thumb,
                hinge,
                bend,
                tips,
            });
            let x = 0.092 * s;
            for (k, p) in [
                (bone::HIP, Vec3::new(x, 0.910, 0.)),
                (bone::THIGH, Vec3::new(x, 0.910, 0.)),
                (bone::THIGH_LOW, Vec3::new(x, 0.910, 0.)),
                (bone::KNEE, Vec3::new(x, 0.480, 0.)),
                (bone::SHIN, Vec3::new(x, 0.480, 0.)),
                (bone::FOOT, Vec3::new(x, ANKLE, 0.)),
                (bone::TOE, Vec3::new(x, TOES, ball)),
            ] {
                rest[part(k)] = p;
            }
        }
        let [Some(r), Some(l)] = arm else {
            unreachable!("both arms are built")
        };
        let [Some(rp), Some(lp)] = palm else {
            unreachable!("both hands are built")
        };
        Self {
            broad,
            rest,
            bind: rest,
            grow: [Vec3::ONE; COUNT],
            arm: [r, l],
            palm: [rp, lp],
            leg: [0.910 - 0.480, 0.480 - ANKLE],
            ball,
            tip: 0.202 * length,
            heel: 0.073 * length,
            weight: 0.,
            old: 0.,
            limbs: [1.; 4],
            flank: 0.,
            head: 1.,
        }
    }

    /// The same bones under a head of another size, as children have it.
    pub fn headed(mut self, head: f32) -> Self {
        self.head = head;
        self
    }

    /// The same body on legs of another length, `legs` against those of a
    /// grown up. The trunk makes up for it, so that the neck stays where it
    /// is: small children are mostly trunk, and grow into their legs.
    pub fn legged(mut self, legs: f32) -> Self {
        let (hip, neck) = (self.bind[bone::PELVIS].y, self.bind[bone::NECK].y);
        let low = |y: f32| ANKLE + (y - ANKLE) * legs;
        let trunk = (neck - low(hip)) / (neck - hip);
        let high = |y: f32| neck - (neck - y) * trunk;
        for b in bone::PELVIS..=bone::CHEST {
            self.rest[b].y = high(self.bind[b].y);
            self.grow[b].y = trunk;
        }
        for side in 0..2 {
            let of = |k| bone::of(side, k);
            let collar = of(bone::CLAVICLE);
            self.rest[collar].y = high(self.bind[collar].y);
            self.grow[collar].y = trunk;
            // Arms are as long as they were and come down with the shoulder.
            let sinks = self.rest[collar].y - self.bind[collar].y;
            for k in [
                bone::DELTOID,
                bone::ARM,
                bone::ARM_LOW,
                bone::ELBOW,
                bone::FOREARM,
                bone::FOREARM_LOW,
                bone::HAND,
            ] {
                self.rest[of(k)].y = self.bind[of(k)].y + sinks;
            }
            for d in 0..5 {
                for k in 0..3 {
                    let b = bone::finger(side, d, k);
                    self.rest[b].y = self.bind[b].y + sinks;
                }
                self.palm[side].tips[d].y += sinks;
            }
            for k in [
                bone::HIP,
                bone::THIGH,
                bone::THIGH_LOW,
                bone::KNEE,
                bone::SHIN,
            ] {
                self.rest[of(k)].y = low(self.bind[of(k)].y);
                self.grow[of(k)].y = legs;
            }
        }
        self.leg = self.leg.map(|l| l * legs);
        self
    }

    /// How high something of the trunk or the legs is that lies at `y` on a
    /// grown body.
    pub fn level(&self, y: f32) -> f32 {
        let hip = self.bind[bone::PELVIS].y;
        if y > hip {
            let neck = self.bind[bone::NECK].y;
            neck - (neck - y).max(0.) * self.grow[bone::PELVIS].y + (y - neck).max(0.)
        } else {
            ANKLE + (y - ANKLE) * self.grow[bone::of(0, bone::THIGH)].y
        }
    }

    /// The same bones in a body that has grown fat, thin or old.
    pub fn lived(mut self, weight: f32, old: f32, limbs: [f32; 4]) -> Self {
        (self.weight, self.old, self.limbs) = (weight, old, limbs);
        self
    }

    /// An average figure of either build.
    pub fn plain(broad: bool) -> Self {
        Self::new(broad, |p, _| p)
    }

    pub fn at(&self, side: usize, part: usize) -> Vec3 {
        self.rest[bone::of(side, part)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_stands_on_shorter_legs_and_nothing_comes_apart() {
        use crate::pose::Pose;
        let s = Skeleton::plain(true).legged(0.86).headed(1.4);
        let j = Pose::rest(&s).joints(&s);
        for b in 0..COUNT {
            // Joints are where they are said to be, with the skin on them.
            let off = j.all[b].at - s.rest[b];
            // A knee never is quite straight, which is two millimetres.
            assert!(off.length() < 0.0025, "{b} {off}");
            assert!(j.carry(&s, b, s.bind[b]).distance(s.rest[b]) < 0.0025);
        }
        // Where two bones share the skin they agree about it.
        for (a, b) in [
            (bone::PELVIS, bone::LOIN),
            (bone::LOIN, bone::RIBS),
            (bone::RIBS, bone::CHEST),
            (bone::CHEST, bone::NECK),
            (bone::of(0, bone::THIGH), bone::of(0, bone::SHIN)),
            (bone::of(1, bone::SHIN), bone::of(1, bone::FOOT)),
        ] {
            let p = s.bind[b];
            assert!(j.carry(&s, a, p).distance(j.carry(&s, b, p)) < 1e-4, "{a} {b}");
        }
        assert!((s.level(0.48) - s.at(0, bone::KNEE).y).abs() < 1e-4);
        assert!((s.level(1.12) - s.rest[bone::RIBS].y).abs() < 1e-4);
        // Hips are where the legs reach.
        assert!((s.leg[0] + s.leg[1] + ANKLE - s.rest[bone::PELVIS].y).abs() < 1e-4);
    }

    #[test]
    fn both_sides_mirror_and_hinges_close_the_hand() {
        for broad in [true, false] {
            let s = Skeleton::plain(broad);
            for k in 0..bone::SIDE {
                let (r, l) = (s.at(0, k), s.at(1, k));
                assert!((r * Vec3::new(-1., 1., 1.)).distance(l) < 1e-6);
            }
            for side in 0..2 {
                let (arm, palm) = (&s.arm[side], &s.palm[side]);
                // Elbows bend forward, palms face the thighs.
                assert!(arm.hinge.x < -0.8 && (0.2..0.5).contains(&arm.bend));
                assert!(palm.face.x * bone::sign(side) < -0.6, "{}", palm.face);
                assert!(palm.thumb.z > 0.6 && palm.along.y < -0.9);
                for d in 0..5 {
                    for k in 0..3 {
                        // Closing a joint takes the fingertip toward the palm.
                        let joint = s.rest[bone::finger(side, d, k)];
                        let tip = palm.tips[d] - joint;
                        let closing = palm.hinge[d][k].cross(tip);
                        if d > 0 {
                            assert!(closing.dot(palm.face) > 0., "{side} {d} {k}");
                        }
                        assert!(
                            (-0.2..0.75).contains(&palm.bend[d][k]),
                            "{d} {k} {}",
                            palm.bend[d][k]
                        );
                    }
                }
            }
        }
    }
}
