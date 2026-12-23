//! The bones of a figure. Seven run up the middle, then thirty for each side.
//!
//! Model space is in metres with the feet at zero, front toward `+Z` and the
//! figure's own left toward `+X`. At rest no bone is turned, so a joint's
//! rotation is simply how far the bone has turned from the rest pose.
//!
//! A few are not bones but helpers that keep the skin full where it bends:
//! half joints turn half as far as the joint they sit on, and the lower half
//! of a long bone takes the twist its upper half does not.

pub type Bone = usize;

/// Joints in the skin.
pub const COUNT: usize = 67;

pub const PELVIS: Bone = 0;
pub const LOIN: Bone = 1;
pub const RIBS: Bone = 2;
pub const CHEST: Bone = 3;
pub const NECK: Bone = 4;
pub const NAPE: Bone = 5;
pub const HEAD: Bone = 6;
/// Bones up the middle.
pub const CORE: usize = 7;

pub const CLAVICLE: usize = 0;
/// Half joint of the shoulder.
pub const DELTOID: usize = 1;
pub const ARM: usize = 2;
pub const ARM_LOW: usize = 3;
/// Half joint of the elbow.
pub const ELBOW: usize = 4;
pub const FOREARM: usize = 5;
pub const FOREARM_LOW: usize = 6;
pub const HAND: usize = 7;
/// Thumb, index, middle, ring and little finger, three joints each.
pub const FINGERS: usize = 8;
/// Half joint of the hip.
pub const HIP: usize = 23;
pub const THIGH: usize = 24;
pub const THIGH_LOW: usize = 25;
/// Half joint of the knee.
pub const KNEE: usize = 26;
pub const SHIN: usize = 27;
pub const FOOT: usize = 28;
pub const TOE: usize = 29;
/// Bones on each side.
pub const SIDE: usize = 30;

/// The figure's right is side 0, its left side 1.
pub const fn of(side: usize, part: usize) -> Bone {
    CORE + side * SIDE + part
}

/// Joint `k` (0 to 2, from the knuckle out) of finger `f` (0 is the thumb).
pub const fn finger(side: usize, f: usize, k: usize) -> Bone {
    of(side, FINGERS + 3 * f + k)
}

/// `-1` for the right, `+1` for the left: the sign of `x`.
pub const fn sign(side: usize) -> f32 {
    if side == 0 { -1. } else { 1. }
}
