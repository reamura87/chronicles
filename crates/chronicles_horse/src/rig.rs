//! The joints of a horse, where they are while it stands square, and what a
//! pose of all of them looks like.
//!
//! The angles at rest are near those measured on fifty standing horses:
//! elbow 123, carpus 172, fore fetlock 148, stifle 129, hock 160 and hind
//! fetlock 156 degrees (Animals 2025, 15, PMC11768722).
use glam::{Quat, Vec3};

pub const PELVIS: usize = 0;
pub const LOIN: usize = 1;
pub const CHEST: usize = 2;
/// The ribs, which widen with every breath.
pub const BARREL: usize = 3;
pub const NECK: [usize; 3] = [4, 5, 6];
pub const HEAD: usize = 7;
pub const JAW: usize = 8;
/// Left and right.
pub const EARS: [usize; 2] = [9, 10];
/// The free ends of the mane beside each part of the neck.
pub const MANE: [usize; 3] = [11, 12, 13];
pub const TAIL: [usize; 5] = [14, 15, 16, 17, 18];
const LEGS: usize = 19;
/// The parts of a leg from the trunk down. The shoulder blade and upper arm
/// in front are the thigh and nothing behind.
pub const BLADE: usize = 0;
pub const UPPER: usize = 1;
pub const LOWER: usize = 2;
pub const CANNON: usize = 3;
pub const PASTERN: usize = 4;
pub const HOOF: usize = 5;
pub const COUNT: usize = LEGS + 4 * 6;

/// Legs go left fore, right fore, left hind, right hind.
pub const FORE: [usize; 2] = [0, 1];
pub const HIND: [usize; 2] = [2, 3];

/// Bone `part` of leg `leg`.
pub const fn leg(leg: usize, part: usize) -> usize {
    LEGS + leg * 6 + part
}

/// +1 on the left, -1 on the right.
pub fn side(leg: usize) -> f32 {
    if leg % 2 == 0 { 1. } else { -1. }
}

/// Joints of a left foreleg: top of the blade, shoulder, elbow, knee,
/// fetlock, coffin joint.
pub const FORELEG: [Vec3; 6] = [
    Vec3::new(0.085, 1.44, 0.245),
    Vec3::new(0.160, 1.075, 0.540),
    Vec3::new(0.160, 0.925, 0.350),
    Vec3::new(0.143, 0.490, 0.385),
    Vec3::new(0.138, 0.165, 0.375),
    Vec3::new(0.138, 0.075, 0.440),
];
/// Joints of a left hind leg: hip, hip, stifle, hock, fetlock, coffin joint.
pub const HINDLEG: [Vec3; 6] = [
    Vec3::new(0.135, 1.205, -0.650),
    Vec3::new(0.135, 1.205, -0.650),
    Vec3::new(0.185, 0.930, -0.485),
    Vec3::new(0.150, 0.615, -0.785),
    Vec3::new(0.142, 0.185, -0.775),
    Vec3::new(0.142, 0.077, -0.715),
];

/// Height of the withers over the ground.
pub const WITHERS: f32 = 1.565;
/// Where a rider's seat rests, on top of the saddle.
pub const SEAT: Vec3 = Vec3::new(0., 1.545, 0.015);
/// The corner of the mouth on the left, where the bit is.
pub const BIT: Vec3 = Vec3::new(0.054, 1.492, 1.258);

/// Where every joint is at rest.
pub fn rest(b: usize) -> Vec3 {
    if b >= LEGS {
        let (k, part) = ((b - LEGS) / 6, (b - LEGS) % 6);
        let at = if k < 2 { FORELEG[part] } else { HINDLEG[part] };
        return at * Vec3::new(side(k), 1., 1.);
    }
    let v = |y, z| Vec3::new(0., y, z);
    match b {
        PELVIS => v(1.33, -0.52),
        LOIN => v(1.36, -0.26),
        CHEST => v(1.36, 0.02),
        BARREL => v(1.20, -0.02),
        4 => v(1.335, 0.46),
        5 => v(1.545, 0.665),
        6 => v(1.735, 0.845),
        HEAD => v(1.905, 0.965),
        JAW => v(1.790, 1.005),
        9 => Vec3::new(0.043, 1.955, 0.945),
        10 => Vec3::new(-0.043, 1.955, 0.945),
        11 => v(1.62, 0.42),
        12 => v(1.76, 0.59),
        13 => v(1.90, 0.76),
        14 => v(1.440, -0.885),
        15 => v(1.345, -0.985),
        16 => v(1.160, -1.030),
        17 => v(0.960, -1.040),
        _ => v(0.760, -1.035),
    }
}

/// Which bone carries this one.
pub fn parent(b: usize) -> Option<usize> {
    Some(match b {
        LOIN => return None,
        PELVIS | CHEST => LOIN,
        BARREL | 4 => CHEST,
        5 | 6 => b - 1,
        HEAD => NECK[2],
        JAW | 9 | 10 => HEAD,
        11..=13 => b - 7,
        14 => PELVIS,
        15..=18 => b - 1,
        _ => match ((b - LEGS) / 6, (b - LEGS) % 6) {
            (0 | 1, 0) => CHEST,
            (_, 0) => PELVIS,
            _ => b - 1,
        },
    })
}

/// How something is moved from where it rests: turned first, then shifted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub turn: Quat,
    pub shift: Vec3,
    /// Only the ribs change their size.
    pub size: Vec3,
}

impl Default for Moved {
    fn default() -> Self {
        Self {
            turn: Quat::IDENTITY,
            shift: Vec3::ZERO,
            size: Vec3::ONE,
        }
    }
}

impl Moved {
    /// Turned about a joint that rests at `pivot` and is now at `at`.
    pub fn about(pivot: Vec3, at: Vec3, turn: Quat) -> Self {
        Self {
            turn,
            shift: at - turn * pivot,
            size: Vec3::ONE,
        }
    }
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.turn * (p * self.size) + self.shift
    }
}

/// Every bone, from the horse at rest to where it is now.
#[derive(Clone, Copy, Debug)]
pub struct Pose(pub [Moved; COUNT]);

impl Default for Pose {
    fn default() -> Self {
        Self([Moved::default(); COUNT])
    }
}

impl Pose {
    /// Turns bone `b` by `turn`, seen from the bone that carries it.
    pub fn hang(&mut self, b: usize, turn: Quat) {
        let up = parent(b).map_or(Moved::default(), |p| self.0[p]);
        // The ribs' breath stays with the ribs.
        let up = Moved {
            size: Vec3::ONE,
            ..up
        };
        self.0[b] = Moved::about(rest(b), up.point(rest(b)), up.turn * turn);
    }
    pub fn joint(&self, b: usize) -> Vec3 {
        self.0[b].point(rest(b))
    }
}
