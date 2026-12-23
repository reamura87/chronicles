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
    [[229, 13972, 120], [1610, 13800, 0], [2100, 10870, -200], [2460, 8640, 370]],
    [
        [[2399, 8379, 646], [2210, 8309, 754], [2075, 8131, 893], [1969, 7935, 970]],
        [[2436, 7839, 816], [2395, 7633, 892], [2331, 7455, 935], [2230, 7254, 975]],
        [[2528, 7791, 649], [2483, 7499, 679], [2423, 7268, 709], [2343, 7051, 720]],
        [[2570, 7789, 507], [2552, 7525, 500], [2508, 7317, 500], [2445, 7096, 479]],
        [[2578, 7812, 348], [2557, 7631, 319], [2524, 7502, 301], [2482, 7340, 275]],
    ],
);

#[rustfmt::skip]
const MALE: Upper = (
    [[229, 14000, 130], [1900, 13800, 0], [2390, 10870, -200], [2570, 8640, 370]],
    [
        [[2468, 8381, 678], [2226, 8324, 798], [2044, 8162, 952], [1903, 7979, 1013]],
        [[2456, 7856, 826], [2383, 7655, 893], [2286, 7478, 929], [2156, 7292, 956]],
        [[2570, 7796, 627], [2484, 7508, 632], [2392, 7290, 641], [2280, 7083, 632]],
        [[2629, 7794, 454], [2574, 7537, 417], [2506, 7330, 398], [2413, 7120, 352]],
        [[2637, 7816, 263], [2597, 7639, 214], [2547, 7513, 180], [2482, 7357, 131]],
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
