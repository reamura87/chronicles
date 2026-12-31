//! The head of a child. It is no small copy of a grown one: the skull has
//! nearly its full size by the age of six and bulges over a face that has
//! hardly begun to grow. So the eyes lie below the middle and look large, the
//! nose is short and flat, the cheeks are full and the chin is small and
//! stands back. Jaw and nose grow last.
//!
//! This moves whatever belongs to the head, skin, lids, eyes, teeth and hair,
//! as one, after everything else has given it its shape.
use super::{Vec3, ramp};

fn bell(v: f32) -> f32 {
    (-v * v).exp()
}

/// Where a point of a grown head is on a child's. `t` is how much of a child
/// it is, from 0 to 1.
pub(super) fn shape(v: Vec3, t: f32) -> Vec3 {
    // The nape goes on into the neck and stays. In millimetres from between
    // the eyes.
    let own = ramp((v.y - 1.544) / 0.034).max(ramp((v.z - 0.052) / 0.022)) * t;
    if own <= 0. {
        return v;
    }
    let p = Vec3::new(v.x, v.y - 1.616, v.z - 0.071) * 1000.;
    let (x, y, z) = (p.x.abs(), p.y, p.z);
    let side = p.x.signum();
    let mut by = Vec3::ZERO;
    let front = ramp((z + 35.) / 35.);
    if y > 0. {
        // The skull: higher, wider, and round in front and behind.
        by.y += 0.105 * y * ramp(y / 60.);
        by.x += p.x * 0.050 * ramp((y - 4.) / 50.);
        by.z += 5.5 * bell((y - 46.) / 25.) * front * bell(x / 60.);
    } else {
        // Between eyes and chin there is less, and under it the throat goes
        // on as it was.
        let deep = -y;
        let less = if deep < 112. {
            deep
        } else {
            112. * (1. - ramp((deep - 112.) / 58.))
        };
        by.y += 0.130 * less;
        by.x -= p.x * 0.075 * ramp((deep - 58.) / 40.) * ramp((150. - deep) / 40.);
    }
    if z < -70. {
        by.z += (z + 70.) * 0.06 * ramp((y + 40.) / 60.);
    }
    if front > 0. && y < 60. {
        // Eyes look larger than they are for the face round them.
        let (ex, ey) = (x - 31., y);
        let near = 0.20 * bell((ex * ex + ey * ey).sqrt() / 27.) * front;
        by.x += side * ex * near;
        by.y += ey * near;
        // A short nose without much of a bridge, and a little turned up.
        let nose = bell(x / 16.) * bell((y + 34.) / 17.) * front;
        // What stands out of the face there is pressed in, ridge and sides
        // alike, so that no edge is left.
        let ridge = ramp((y + 58.) / 14.) * ramp((16. - y) / 18.) * ramp((24. - x) / 12.);
        by.z -= 0.36 * (z - 11.).max(0.) * ridge * front;
        by.x -= p.x * 0.12 * nose;
        by.y += 1.2 * nose;
        // Full cheeks, low on the face.
        let cheek = bell((x - 46.) / 22.) * bell((y + 50.) / 22.) * front;
        by.z += 3.4 * cheek;
        by.x += side * 3.2 * cheek;
        by.z -= 4.5 * ramp((-y - 74.) / 24.) * front * ramp((160. - x) / 60.);
    }
    v + by * own * 0.001
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_face_of_a_child_is_small_under_a_large_skull() {
        let at = |x: f32, y: f32, z: f32| shape(Vec3::new(x, y, z), 1.);
        let (crown, chin) = (at(0., 1.735, 0.), at(0., 1.508, 0.090));
        let eye = at(0.031, 1.616, 0.080);
        assert!((eye.y - 1.616).abs() < 1e-4);
        let low = (eye.y - chin.y) / (crown.y - chin.y);
        assert!((0.38..0.455).contains(&low), "{low}");
        // The nape goes on into the neck as before.
        let nape = Vec3::new(0.03, 1.53, -0.03);
        assert_eq!(shape(nape, 1.), nape);
    }

    #[test]
    fn nothing_folds_over_itself() {
        // Close to each other before, and in the same order after.
        for i in -20..=20 {
            for j in 0..60 {
                let v = Vec3::new(i as f32 * 0.004, 1.42 + j as f32 * 0.006, 0.09);
                for way in [Vec3::X, Vec3::Y, Vec3::Z] {
                    let step = shape(v + way * 0.001, 1.) - shape(v, 1.);
                    assert!(step.dot(way) > 0.0004, "{v} {way} {step}");
                }
            }
        }
    }
}
