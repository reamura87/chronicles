//! Last pose layer for an unsupported body. The normal gait solver keeps
//! its own state. The display pose alone changes, so repeated views of a
//! paused frame cannot accumulate rotations or shorten limbs.
use crate::{
    bone,
    math::smooth,
    pose::{Joints, Pose},
    rig::Skeleton,
};
use glam::{Quat, Vec3};

/// Progress up to ground contact and from contact back to standing.
pub fn brace(s: &Skeleton, source: &Pose, air: f32, recovery: f32) -> Joints {
    let mut pose = source.clone();
    let reach = smooth(air * 2.) * (1. - smooth(recovery));
    let tuck = (air * std::f32::consts::PI).sin().max(0.) * reach;
    let compress = (recovery * std::f32::consts::PI).sin().max(0.);
    let leg = s.rest[bone::PELVIS].y;
    pose.root += Vec3::new(0., -0.24, -0.10) * leg * compress;
    // Fold over the knees while keeping the chin away from the chest.
    pose.core[bone::LOIN] *= Quat::from_rotation_x(0.14 * reach + 0.36 * compress);
    pose.core[bone::CHEST] *= Quat::from_rotation_x(0.20 * compress);
    pose.core[bone::NECK] *= Quat::from_rotation_x(0.18 * reach - 0.24 * compress);
    for side in 0..2 {
        let sign = bone::sign(side);
        let arm = &mut pose.arm[side];
        let sweep = Quat::from_rotation_z(sign * (1.15 - 0.5 * air + 0.12 * sign * tuck))
            * Quat::from_rotation_x(-0.6 - 0.5 * air);
        arm.upper = arm.upper.slerp(sweep, reach);
        arm.elbow += (0.48 + 0.24 * tuck - arm.elbow) * reach;
        pose.girdle[side][0] += 0.14 * reach;
        let foot = &mut pose.leg[side];
        let offset = Vec3::new(0.045 * sign, 0.19 + sign * 0.06, 0.14 * sign) * leg * tuck;
        foot.ankle = foot.ankle.lerp(s.at(side, bone::FOOT), reach) + offset;
        foot.foot = foot.foot.slerp(Quat::from_rotation_x(0.36 * tuck), reach);
        foot.toes *= 1. - reach;
    }
    pose.joints(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legs_tuck_then_absorb_contact_without_drifting() {
        for broad in [false, true] {
            let s = Skeleton::plain(broad);
            let p = Pose::rest(&s);
            let rest = p.joints(&s);
            let air = brace(&s, &p, 0.5, 0.);
            let hit = brace(&s, &p, 1., 0.5);
            assert_eq!(brace(&s, &p, 1., 1.).all, rest.all);
            assert!(hit.all[bone::PELVIS].at.y < rest.all[bone::PELVIS].at.y);
            for side in 0..2 {
                let foot = bone::of(side, bone::FOOT);
                let wrist = bone::of(side, bone::HAND);
                assert!(air.all[foot].at.y > rest.all[foot].at.y);
                assert!(air.all[wrist].at.y > rest.all[wrist].at.y);
                assert!((hit.all[foot].at.y - rest.all[foot].at.y).abs() < 0.01);
            }
            for j in air.all.iter().chain(&hit.all) {
                assert!(j.at.is_finite() && j.turn.is_normalized());
            }
        }
    }
}
