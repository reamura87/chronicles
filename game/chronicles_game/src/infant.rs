//! A child of up to three, asleep in a sling on somebody's back.
//!
//! It is made like everybody else, with the same skin, face and clothes in the
//! proportions of its age, and put once and for all into the posture small
//! children have when they are carried: legs drawn up on either side, arms
//! before the breast and the cheek against the back. Nothing about it moves
//! by itself, so it costs no more than any other thing one carries.
use super::*;
use chronicles_motion::{bone, pose, rig::Skeleton};

/// What is to be drawn of it, each piece where it lies on the grown body that
/// carries it.
pub(crate) struct Infant(Vec<(Part, Mesh, Transform)>);

/// How a small child is held.
fn curled(s: &Skeleton, side: f32) -> pose::Joints {
    let mut p = pose::Pose::rest(s);
    // A round back, and the head turned to one side and laid down.
    p.core[bone::LOIN] = Quat::from_rotation_x(0.10);
    p.core[bone::RIBS] = Quat::from_rotation_x(0.10);
    p.core[bone::CHEST] = Quat::from_rotation_x(0.06);
    p.core[bone::NECK] = Quat::from_rotation_y(side * 0.36);
    p.core[bone::NAPE] = Quat::from_rotation_y(side * 0.42);
    p.core[bone::HEAD] = Quat::from_rotation_y(side * 0.42) * Quat::from_rotation_x(0.08);
    for k in 0..2 {
        let out = bone::sign(k);
        let hip = s.at(k, bone::THIGH);
        let knee = Vec3::new(out * 0.72, -0.16, 0.68).normalize();
        let down = Vec3::new(out * -0.10, -0.97, 0.06).normalize();
        p.leg[k] = pose::Leg {
            ankle: hip + knee * s.leg[0] + down * s.leg[1],
            foot: Quat::from_rotation_y(out * 0.55) * Quat::from_rotation_x(0.42),
            knee,
            toes: 0.,
        };
        p.arm[k].upper = Quat::from_rotation_z(out * 0.12) * Quat::from_rotation_x(-0.85);
        p.arm[k].elbow = 1.95;
        for finger in &mut p.digits[k].bend {
            for joint in finger {
                *joint += 0.45;
            }
        }
    }
    let mut all = p.joints(s);
    // Asleep, the head sinks between the shoulders.
    all.all[bone::NAPE].at.y -= 0.014;
    all.all[bone::HEAD].at.y -= 0.034;
    all
}

impl Infant {
    /// The child of somebody who looks like `p`, on their back.
    pub fn new(p: Profile, years: u8, seed: u64) -> Self {
        let child = p.infant(years, seed);
        let side = if seed & 2 == 0 { 1. } else { -1. };
        let s = body_motion::skeleton(child);
        let joints = curled(&s, side);
        let trunk = body::trunk(p, 0.98..1.46);
        let back = trunk.iter().filter(|v| v.0.y < 1.30).map(|v| v.0.z).fold(0., f32::min);

        let c = Palette::new(child);
        let mut skin = Paint::default();
        face::Face::new(child).asleep(&mut skin, &c);
        face::shape(&mut skin, child);
        let mut worn = clothe(&mut skin, child);

        // Against the figure that carries it, which is drawn by its own scale.
        let size = child.scale() / p.scale();
        let lies = |m: &Paint, i: usize| {
            let (at, b) = (Vec3::from(m.xyz[i]), &m.blend[i]);
            (0..4)
                .filter(|&k| b.shares[k] > 0.)
                .map(|k| joints.carry(&s, usize::from(b.bones[k]).min(bone::COUNT - 1), at) * b.shares[k])
                .sum::<Vec3>()
        };
        // Its breast touches the back.
        let front = (0..worn.xyz.len())
            .filter(|&i| matches!(worn.blend[i].main(), bone::RIBS | bone::CHEST))
            .map(|i| lies(&worn, i).z)
            .fold(0., f32::max);
        let mid = joints.all[bone::RIBS].at.y;
        let place = Transform::from_xyz(0., 1.165 - mid * size, back - 0.014 - (front - 0.02) * size)
            .with_scale(Vec3::splat(size));

        for m in [&mut skin, &mut worn] {
            let at: Vec<_> = (0..m.xyz.len()).map(|i| lies(m, i)).collect();
            for (i, at) in at.into_iter().enumerate() {
                let b = &m.blend[i];
                let normal = Vec3::from(m.normals[i]);
                let turned: Vec3 = (0..4)
                    .filter(|&k| b.shares[k] > 0.)
                    .map(|k| {
                        let j = &joints.all[usize::from(b.bones[k]).min(bone::COUNT - 1)];
                        j.turn * (normal / j.scale) * b.shares[k]
                    })
                    .sum();
                m.xyz[i] = place.transform_point(at).to_array();
                m.normals[i] = turned.normalize_or(Vec3::Z).to_array();
            }
        }
        let mut cloth = Paint::default();
        let held: Vec<_> = (0..worn.xyz.len())
            .filter_map(|i| {
                let at = Vec3::from(worn.xyz[i]);
                let b = worn.blend[i].main();
                let near = |k: usize| {
                    let hip = place.transform_point(joints.all[bone::of(k, bone::THIGH)].at);
                    at.distance(hip) < 0.62 * s.leg[0] * size
                };
                let legs = [0, 1].iter().any(|&k| {
                    [bone::HIP, bone::THIGH, bone::THIGH_LOW].iter().any(|&part| b == bone::of(k, part)) && near(k)
                });
                let arms = [0, 1].iter().any(|&k| (bone::of(k, bone::CLAVICLE)..=bone::of(k, bone::HAND)).contains(&b));
                (b <= bone::CHEST || legs || arms).then_some(at)
            })
            .chain(skin.xyz.iter().zip(&skin.blend).filter(|(_, b)| b.main() <= bone::CHEST).map(|(v, _)| Vec3::from(*v)))
            .collect();
        let shoulder = place.transform_point(joints.all[bone::NECK].at).y - 0.012 * size;
        sling(&mut cloth, &trunk, &held, shoulder, seed);

        let (translation, rotation, scale) = joints.skin(&s, bone::HEAD);
        let head = place * Transform { translation, rotation, scale };
        let mut all = Vec::new();
        for (part, mut m) in [(Part::Face, skin), (Part::Wear, worn), (Part::Wear, cloth)] {
            m.blend.clear();
            all.push((part, m.finish(), Transform::IDENTITY));
        }
        let mut eyes = Paint::default();
        face::Face::new(child).eyes(&mut eyes, &c, 1.);
        face::shape(&mut eyes, child);
        all.push((Part::Eyes, eyes.finish(), head));
        for part in [Part::Hair, Part::Locks] {
            let mesh = Piece::new(part, child, part.geometry(child)).mesh();
            all.push((part, mesh, head));
        }
        Self(all)
    }

    /// Lays it into what stands for the sling.
    pub fn lay(
        self,
        sling: &mut EntityCommands,
        cast: &Cast,
        meshes: &mut Assets<Mesh>,
        portraits: &mut Assets<portrait::Portrait>,
    ) {
        sling.with_children(|to| {
            for (part, mesh, at) in self.0 {
                let shape = Mesh3d(meshes.add(mesh));
                let mut piece = to.spawn((at, RenderLayers::layer(0).with(1), shape));
                match part {
                    Part::Eyes => piece.insert(MeshMaterial3d(cast.eyes.clone())),
                    Part::Hair | Part::Locks => piece.insert(MeshMaterial3d(cast.strands.clone())),
                    Part::Face => match &cast.skin {
                        Some(skin) => piece.insert(MeshMaterial3d(portraits.add(skin.clone()))),
                        None => &mut piece,
                    },
                    _ => piece.insert(MeshMaterial3d(cast.cloth.clone())),
                };
            }
        });
    }

    #[cfg(test)]
    pub fn meshes(&self) -> impl Iterator<Item = (&Mesh, &Transform)> {
        self.0.iter().map(|(_, m, t)| (m, t))
    }
}

/// The skin of the trunk one carries something on: how far it goes to the
/// front, to the back and to the side near a place.
struct Bearer<'a>(&'a [(Vec3, body::Blend)]);

impl Bearer<'_> {
    fn deep(&self, x: f32, y: f32, way: f32) -> f32 {
        let near = |v: &&(Vec3, body::Blend)| Vec2::new(v.0.x - x, v.0.y - y).length() < 0.045;
        self.0.iter().filter(near).map(|v| v.0.z * way).fold(0.02, f32::max) * way
    }

    fn wide(&self, y: f32) -> f32 {
        let near = |v: &&(Vec3, body::Blend)| (v.0.y - y).abs() < 0.025;
        self.0.iter().filter(near).map(|v| v.0.x.abs()).fold(0.10, f32::max)
    }
}

/// The cloth: a pouch round `held` that is open at `shoulder`, and one broad
/// band over a shoulder, across the breast and back under the other arm.
fn sling(m: &mut Paint, trunk: &[(Vec3, body::Blend)], held: &[Vec3], shoulder: f32, seed: u64) {
    const LEVELS: usize = 12;
    let code = cloth::Fabric::Wool.code(cloth::Fabric::Cotton, 0.012);
    let dye = tone([0x8a6a45, 0x4d6070, 0x9c7a3c, 0x7c3b30, 0x5d6b45][(seed / 4 % 5) as usize]);
    let low = held.iter().map(|v| v.y).fold(f32::MAX, f32::min) - 0.010;
    let back = held.iter().map(|v| v.z).fold(0., f32::min);
    let near = held.iter().map(|v| v.z).fold(f32::MIN, f32::max);
    let mid = 0.5 * (back + near);
    // Drawn taut round everything in it, level by level.
    let around: Vec<_> = held
        .iter()
        .map(|v| (*v - Vec3::Z * mid, body::LOOSE))
        .collect();
    let step = (shoulder - low) / (LEVELS - 1) as f32;
    let mut rings: Vec<_> = (0..LEVELS)
        .map(|k| {
            let y = low + step * k as f32;
            wear::hull(&around, y - 0.045..y + 0.045)
        })
        .collect();
    for _ in 0..2 {
        // Cloth does not follow every hollow between two levels.
        for k in 1..LEVELS - 1 {
            rings[k] = std::array::from_fn(|i| {
                rings[k][i].max(0.5 * (rings[k - 1][i] + rings[k + 1][i]))
            });
        }
    }
    let own = |k: u32| ((seed >> (8 * k)) & 255) as f32 / 255. * TAU;
    wear::sheet(m, [72, 30], code, |u, v| {
        let a = TAU * u;
        let y = low + (shoulder - low) * v;
        let t = ((y - low) / step).clamp(0., LEVELS as f32 - 1.001);
        let k = t as usize;
        let r = blend(wear::round(&rings[k], a), wear::round(&rings[k + 1], a), t.fract());
        // Round below, where all the weight is, and rolled over at the rim.
        let under = ((0.075 - (y - low)) / 0.075).max(0.);
        let rim = bell((v - 0.985) / 0.018);
        // Folds run up from the seat to where the band takes hold.
        let pulled = a + 1.1 * (v - 0.4) * (a + 0.6).sin();
        let fold = 0.55 * (pulled * 13. + own(0)).sin()
            + 0.45 * (pulled * 21. + 5. * v + own(1)).sin()
            + 0.50 * (y * 95. + 2.4 * a.sin() + own(2)).sin() * (1. - v);
        let deep = 0.0042 * (0.35 + 0.65 * v) * (1. - rim);
        let r = (r + 0.010 + deep * fold + 0.0055 * rim) * (1. - under * under).max(0.).sqrt();
        let at = Vec3::new(r * a.sin(), y, mid + r * a.cos());
        (at, dye * (0.90 + 0.13 * fold * (1. - rim)), 1.)
    });
    // The band. It starts and ends in the pouch.
    let on = Bearer(trunk);
    let over = if seed & 1 == 0 { 1. } else { -1. };
    let mut way = Vec::new();
    for (x, y) in [(0.045, 1.245), (0.080, 1.335), (0.098, 1.400)] {
        way.push(Vec3::new(over * x, y, on.deep(over * x, y, -1.) - 0.030));
    }
    let top = trunk
        .iter()
        .filter(|v| (v.0.x * over - 0.108).abs() < 0.03)
        .map(|v| v.0.y)
        .fold(1.38, f32::max);
    way.push(Vec3::new(over * 0.108, top + 0.022, -0.030));
    for (x, y) in [(0.100, 1.385), (0.070, 1.300), (0.020, 1.225), (-0.045, 1.165), (-0.100, 1.120)] {
        way.push(Vec3::new(over * x, y, on.deep(over * x, y, 1.) + 0.026));
    }
    way.push(Vec3::new(-over * (on.wide(1.085) + 0.026), 1.085, -0.005));
    for (x, y) in [(-0.100, 1.075), (-0.040, 1.085)] {
        way.push(Vec3::new(over * x, y, on.deep(over * x, y, -1.) - 0.030));
    }
    let last = way.len() - 1;
    let path = |s: f32| {
        let t = s.clamp(0., 1.) * last as f32;
        let k = (t as usize).min(last - 1);
        let at = |i: isize| way[(k as isize + i).clamp(0, last as isize) as usize];
        let (a, b, c, d, t) = (at(-1), at(0), at(1), at(2), t - k as f32);
        0.5 * (2. * b + (c - a) * t + (2. * a - 5. * b + 4. * c - d) * t * t + (3. * b - a - 3. * c + d) * t * t * t)
    };
    wear::sheet(m, [90, 8], code, |u, v| {
        let at = path(u);
        let along = (path(u + 0.01) - path(u - 0.01)).normalize_or(Vec3::Y);
        // Away from the middle of the body, and up where it goes over the
        // shoulder.
        let spine = Vec3::new(0., at.y.min(1.36), -0.02);
        let out = (at - spine).reject_from(along).normalize_or(Vec3::Z);
        let across = along.cross(out);
        let w = 1. - 2. * v;
        let half = 0.044 + 0.010 * (u * 9. + own(3)).sin();
        let fold = (w * 7.5 + 2. * (u * 7.).sin() + own(1)).sin();
        let lies = 0.0030 * fold - 0.012 * w * w * w * w;
        (at + across * (w * half) + out * lies, dye * (0.90 + 0.12 * fold), 1.)
    });
}

fn bell(v: f32) -> f32 {
    (-v * v).exp()
}

fn blend(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
