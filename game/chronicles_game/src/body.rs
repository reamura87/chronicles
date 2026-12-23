//! One continuous skinned surface over the skeleton of `chronicles_motion`.
//! Joint transforms already include the pivot in model space, so all inverse
//! binds are identity matrices.
use super::*;
use bevy::render::mesh::{
    VertexAttributeValues,
    skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
};
pub(super) use chronicles_motion::skin::Blend;
use chronicles_motion::{bone, skin};
use face::ramp;

#[path = "body/build.rs"]
mod build;
pub(super) use build::Build;
#[path = "body/data.rs"]
mod data;
#[path = "body/weights.rs"]
mod weights;
pub(super) const POINTS: &[[i16; 7]] = &data::POINTS;
pub(super) const QUADS: &[[u16; 4]] = &data::QUADS;

/// What their weight and their years have made of somebody.
pub(super) fn build(p: Profile) -> Build {
    Build::new(p.broad, p.weight, p.years)
}

/// Who carries each point of the head's cage and then of the body's.
pub(super) fn carriers() -> impl ExactSizeIterator<Item = Blend> {
    weights::WEIGHTS
        .chunks_exact(8)
        .map(|w| Blend::packed(w.try_into().expect("four bones and four shares")))
}

/// The joint that stands for the figure itself, after those of the skeleton:
/// what is bound to it is already where it should be.
const FIGURE: usize = bone::COUNT;

/// A joint of the skin, by its number in [`chronicles_motion::bone`].
#[derive(Component)]
pub(crate) struct Joint(pub(super) usize);

pub(super) fn bind(
    commands: &mut Commands,
    root: Entity,
    assets: &mut Assets<SkinnedMeshInverseBindposes>,
) -> SkinnedMesh {
    let joints: Vec<_> = (0..bone::COUNT)
        .map(|b| {
            commands
                .spawn((ChildOf(root), Joint(b), Transform::IDENTITY))
                .id()
        })
        .chain([root])
        .collect();
    SkinnedMesh {
        inverse_bindposes: assets.add(vec![Mat4::IDENTITY; joints.len()]),
        joints,
    }
}

pub(super) fn attach(mesh: &mut Mesh, blend: Vec<Blend>) {
    let (indices, weights): (Vec<_>, Vec<_>) =
        blend.into_iter().map(|b| (b.bones, b.shares)).unzip();
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(indices),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
}

/// The skin round the waist, for what is worn there.
pub(super) fn trunk(p: Profile) -> Vec<(Vec3, Blend)> {
    let own = carriers().skip(carriers().len() - POINTS.len());
    POINTS
        .iter()
        .zip(own)
        .filter_map(|(row, w)| {
            let (at, arm) = rest(row, p, false);
            (arm < 0.1 && (0.99..1.13).contains(&at.y)).then_some((at, w))
        })
        .collect()
}

/// Leather stays leather: all of a belt's height goes with the skin under
/// its middle.
pub(super) fn worn(trunk: &[(Vec3, Blend)], v: Vec3) -> Blend {
    skin::under(trunk.iter().copied(), Vec3::new(v.x, 1.056, v.z), 0.022)
}

/// What is written in the space of the figure, frame by frame.
pub(super) const LOOSE: Blend = Blend::one(FIGURE);

fn bell(v: f32) -> f32 {
    (-v * v).exp()
}

// Dress and belt use the same girth curves as the trunk, even during
// edits. Horizontal changes never move the hip, knee or ankle pivots.
pub(super) fn girth(p: Profile, h: f32) -> Vec2 {
    let hip = p.value(profile::HIPS) * bell((h - 0.899) / 0.118);
    let waist = p.value(profile::WAIST) * bell((h - 1.077) / 0.103);
    Vec2::new(
        1. + 0.142 * hip + 0.148 * waist,
        1. + 0.11 * hip + 0.12 * waist,
    )
}

fn proportions(mut v: Vec3, arm: f32, p: Profile) -> Vec3 {
    let (x, h, z) = (v.x.abs(), v.y, v.z);
    let side = v.x.signum();
    let muscle = p.value(profile::MUSCLE);
    let shoulder = p.value(profile::SHOULDERS);
    let legs = p.value(profile::LEGS);
    let trunk = 1. - arm;
    let upper = bell((h - 1.31) / 0.135);
    let girth = girth(p, h);
    v.x *= 1. + trunk * (girth.x - 1.);
    v.z *= 1. + trunk * (girth.y - 1.);
    let thigh = bell((h - 0.699) / 0.142);
    let calf = bell((h - 0.332) / 0.094);
    let leg =
        trunk * ((0.119 * legs + 0.078 * muscle) * thigh + (0.138 * legs + 0.122 * muscle) * calf);
    v.x += (v.x - side * 0.092) * leg * ramp((x - 0.009) / 0.049);
    v.z += (z - 0.016) * leg;
    let widen = shoulder * 0.022 + muscle * 0.009;
    v.x += side
        * (trunk * widen * ramp((x - 0.058) / 0.106) * upper
            + arm
                * (widen * ramp((h - 0.925) / 0.417)
                    + p.value(profile::HIPS) * 0.014 * bell((h - 0.830) / 0.169)));
    let bicep = bell((h - 1.206) / 0.106);
    let forearm = bell((h - 1.007) / 0.070);
    let size = arm
        * (p.value(profile::ARMS) * 0.17 * (bicep + 0.82 * forearm)
            + muscle * (0.21 * bicep + 0.13 * forearm + 0.13 * bell((h - 1.367) / 0.065)));
    let size = if arm > 0. {
        size + arm * build(p).arm(h, -z - 0.014)
    } else {
        size
    };
    let axis = if p.broad { 0.238 } else { 0.211 };
    v.x += side * (x - axis + 0.040 * ramp((h - 1.1) / 0.28)) * size;
    v.z += (z + 0.014) * size;
    let front = trunk * ramp((z - 0.018) / 0.061);
    let pec = bell((x - 0.078) / 0.069) * bell((h - 1.261) / 0.073);
    // Chest build follows the ribs around the torso. The independent bust
    // control falls off before the shoulders, sleeves, sternum and waist.
    let build = p.value(profile::CHEST);
    let ribs = trunk * build * bell((h - 1.264) / 0.116);
    v.x += x * side * 0.079 * ribs;
    v.z += z * 0.070 * ribs + front * (0.012 * build + muscle * 0.014) * pec;
    let volume = p.value(profile::BREAST);
    if volume != 0. && (1.06..1.47).contains(&h) && front > 0. {
        let taper = ramp((h - 1.06) / 0.095) * ramp((1.47 - h) / 0.088);
        let local = volume * front * taper * bell((x - 0.077) / 0.072) * bell((h - 1.249) / 0.079);
        v.z += local * if p.broad { 0.026 } else { 0.040 };
        v.x += side * local * 0.009 * ramp(x / 0.096);
        v.y -= local * 0.006;
    }
    v.z += trunk
        * muscle
        * (0.009 * upper * z.signum() * ramp(z.abs() / 0.074)
            + 0.005
                * front
                * bell((x - 0.037) / 0.031)
                * bell((h - 1.132) / 0.096)
                * (h * 119.).cos());
    v
}

/// A joint goes where the sliders take the skin around it. Heights stay, and
/// nobody's bones grow with their weight.
pub(super) fn joint(mut v: Vec3, arm: f32, p: Profile) -> Vec3 {
    v.x += v.x.signum() * broader(v, p);
    proportions(v, arm, p.lived(profile::PLAIN))
}

/// Each resident's own shoulder contour.
fn broader(v: Vec3, p: Profile) -> f32 {
    variation(p, 11) * 0.008 * bell((v.y - 1.353) / 0.119) * ramp((v.x.abs() - 0.05) / 0.105)
}

fn variation(p: Profile, shift: u32) -> f32 {
    ((p.seed >> shift) & 255) as f32 / 127.5 - 1.
}

/// Fit a rest pose to this resident. Shapes and pigment are evaluated
/// before animation so that texture landmarks stay attached to the skin.
pub(super) fn rest(row: &[i16; 7], p: Profile, study: bool) -> (Vec3, f32) {
    let k = if p.broad { 3 } else { 0 };
    let mut v = Vec3::new(row[k] as f32, row[k + 1] as f32, row[k + 2] as f32) * 0.0001;
    let arm = row[6] as f32 * 0.001;
    let (x, h) = (v.x.abs(), v.y);
    // Keep joint heights fixed while varying shoulder and calf contours
    // by resident. The same draw is used for the dressed and bare shapes.
    let shoulder = broader(v, p);
    let calf = variation(p, 39) * 0.072 * bell((h - 0.322) / 0.11);
    v.x += v.x.signum() * shoulder + (v.x - v.x.signum() * 0.092) * calf;
    v.z *= 1. + calf;
    v.y -= 0.014 * ramp((h - 1.434) / 0.072);
    let trunk = (1. - arm) * ramp((h - 0.79) / 0.16) * ramp((1.46 - h) / 0.12);
    v.z -= trunk * (0.026 * bell((h - 1.112) / 0.19) + 0.010);
    let front = ramp((v.z - 0.012) / 0.061) * (1. - arm);
    let chest = front * bell((h - 1.271) / 0.062);
    // Narrow the lower rib cage and keep a gradual waist to hip curve.
    v.x *= 1. - trunk * bell((h - 1.087) / 0.088) * if p.broad { 0.010 } else { 0.084 };
    if !p.broad {
        let support = front * bell((h - 1.265) / 0.095);
        let curve = 0.097 + 0.046 * bell((h - 1.27) / 0.073) - 0.062 * (x / 0.152).powi(3);
        v.z += (curve - v.z) * support * if study { 0.52 } else { 0.99 };
        v.z += chest
            * if study {
                0.016 * bell((x - 0.078) / 0.047) - 0.012 * bell(x / 0.043)
            } else {
                0.005 * bell((x - 0.073) / 0.052)
            };
    }
    if study {
        let (cx, cy) = areola(p);
        let relief = |a: f32, b: f32, w: f32, d: f32| bell((x - a) / w) * bell((h - b) / d);
        v.z += front
            * (0.003 * relief(cx, cy, 0.008, 0.008) - 0.006 * relief(0., 1.055, 0.011, 0.014));
        // Low-relief, stylised anatomy. All relief is part of this same cage.
        v.z += front
            * if p.broad {
                0.022 * relief(0., 0.873, 0.028, 0.047) + 0.008 * relief(0.016, 0.844, 0.016, 0.025)
            } else {
                0.004 * relief(0.011, 0.854, 0.008, 0.034) - 0.003 * relief(0., 0.85, 0.005, 0.031)
            };
    } else {
        let sleeve = arm * ramp((h - 0.849) / 0.042);
        let garment = (1. - arm) * ramp((1.469 - h) / 0.05);
        let drape = 0.005 + 0.003 * bell((h - 1.075) / 0.03);
        v.x += v.x.signum() * garment * drape * ramp(x / 0.088) * ramp((h - 0.85) / 0.2);
        v.z += garment
            * (0.008 * v.z.signum() * ramp(v.z.abs() / 0.055)
                + front * 0.003 * bell(x / 0.047) * bell((h - 1.256) / 0.07));
        let elbow = bell((h - 1.07) / 0.064);
        let folds =
            0.12 + 0.10 * elbow * (h * 173. + v.z * 21.).cos() + 0.09 * bell((h - 0.935) / 0.085);
        v.z += sleeve * folds * (v.z + 0.013 - 0.047 * ramp((1.024 - h) / 0.18));
        // Leave room for the sole and the rounded toe box.
        let fit = ramp((0.192 - h) / 0.129);
        v.x -= (v.x - v.x.signum() * 0.092) * fit * 0.30;
        v.y += (0.029 - h * 0.42) * fit;
        v.z *= 1. - fit * 0.20;
    }
    v = proportions(v, arm, p);
    if !study && arm < 1. {
        // Ease the fabric over the rib cage. Broaden the support towards
        // the collarbone, and let tension span the centre at larger sizes.
        let cloth = 1. - arm;
        let tension = ramp((v.z - 0.018) / 0.067) * cloth;
        let size = p.value(profile::CHEST);
        let support = bell((h - 1.268) / 0.081) * bell(x / 0.070);
        v.z += tension * support * (0.004 + 0.005 * size + 0.014 * p.value(profile::BREAST));
        let side = bell((x - 0.096) / 0.074);
        let slope = bell((h - 1.325) / 0.070) - 0.58 * bell((h - 1.191) / 0.043);
        v.z += tension * side * slope * (0.005 + 0.004 * size);
        // Relax the waistband into the hips and the top of the thighs,
        // with no offset at the belt or the leg pivots.
        let hip = cloth * bell((h - 0.933) / 0.088) * ramp((1.036 - h) / 0.045);
        let ease = 0.0055 + 0.0025 * p.value(profile::HIPS);
        v.x += v.x.signum() * ease * hip * ramp(x / 0.139);
        v.z += ease * hip * ramp(-v.z / 0.085) * -1.25;
    }
    (build(p).figure(v, arm), arm)
}

fn areola(p: Profile) -> (f32, f32) {
    if p.broad {
        (0.102, 1.245)
    } else {
        (0.101, 1.272)
    }
}

/// Body and head share a single atlas. Every triangle samples just one
/// strip, including at cuffs, collar, boot tops and the neck.
pub(super) fn surface(v: Vec3, arm: f32, p: Profile, study: bool) -> Surface {
    let h = v.y;
    if study {
        if arm < 0.05 && v.z > 0.047 {
            if (1.19..1.34).contains(&h) && v.x.abs() > 0.029 {
                return Surface::Chest;
            }
            if (0.790..0.959).contains(&h) && v.x.abs() < 0.092 {
                return if p.broad {
                    Surface::PelvisM
                } else {
                    Surface::PelvisF
                };
            }
        }
        return Surface::Skin;
    }
    if arm > 0.5 && h < 0.904 || h > 1.425 && (p.broad || v.x.abs() < 0.082) {
        return Surface::Skin;
    }
    if arm < 0.5 && h < 0.175 {
        return Surface::Leather;
    }
    if arm < 0.5 && h < 1.053 {
        return Surface::Wool;
    }
    if arm < 0.54 && !p.broad && h > 1.04 {
        return Surface::Pinafore;
    }
    if p.broad {
        Surface::Brocade
    } else {
        Surface::Linen
    }
}

pub(super) fn pigment(
    v: Vec3,
    arm: f32,
    p: Profile,
    c: &Palette,
    s: Surface,
    study: bool,
) -> (Vec3, [f32; 2]) {
    let (x, h, z) = (v.x.abs(), v.y, v.z);
    let mut u = 0.5 + v.x * 1.52;
    let mut t = 0.5 - 0.5 * (h * 10. + z * 3.).cos();
    let tint = match s {
        Surface::Skin | Surface::Chest | Surface::PelvisM | Surface::PelvisF => {
            match s {
                Surface::Chest => {
                    let (cx, cy) = areola(p);
                    u = 0.5 + (x - cx) / if p.broad { 0.092 } else { 0.128 };
                    t = 0.5 + (h - cy) / if p.broad { 0.092 } else { 0.128 };
                }
                Surface::PelvisM | Surface::PelvisF => {
                    u = 0.5 + v.x / 0.163;
                    t = 0.5 + (h - 0.878) / 0.173;
                }
                _ => {}
            }
            let flush = (bell((h - 1.079) / 0.043) + bell((h - 0.739) / 0.038)) * arm
                + (bell((h - 0.480) / 0.041) + bell((h - 0.108) / 0.035)) * (1. - arm);
            let front = ramp((z - 0.025) / 0.042) * (1. - arm);
            let navel = bell(x / 0.009) * bell((h - 1.055) / 0.012);
            let collar = bell((h - 1.38 - x * 0.24) / 0.009) * bell((x - 0.079) / 0.063);
            let crease = bell((h - 1.207) / 0.021) * bell((x - 0.086) / 0.045);
            let occlusion = front * (0.33 * navel + 0.081 * collar + 0.106 * crease)
                + 0.084 * bell(x / 0.019) * ramp(-z / 0.072) * bell((h - 1.1) / 0.317);
            let skin =
                c.skin * (Vec3::ONE - Vec3::new(0.017, 0.112, 0.089) * flush) * (1. - occlusion);
            if !study && h > 1.4 {
                let rise = h - 0.023 * ramp((x - 0.04) / 0.08);
                let binding = if p.broad {
                    c.coat.lerp(c.trim, 0.42 * bell((rise - 1.444) / 0.005))
                } else {
                    c.shirt * (0.855 + 0.11 * bell((rise - 1.441) / 0.004))
                };
                binding.lerp(skin, ramp((rise - 1.445) / 0.012))
            } else if !study && h < 0.94 && arm > 0.5 {
                let cloth = if p.broad { c.coat } else { c.shirt };
                let trim = if p.broad { c.trim } else { c.leather };
                let cuff = cloth.lerp(trim, 0.60 * bell((h - 0.888) / 0.010));
                skin.lerp(cuff, ramp((h - 0.860) / 0.013))
            } else {
                skin
            }
        }
        Surface::Pinafore => {
            u = 0.5 + v.x / 0.41;
            t = (h - 1.032) / 0.434;
            Vec3::ONE
        }
        Surface::Leather => {
            if h < 0.023 {
                tone(0x201c22)
            } else {
                c.leather * (0.87 + 0.26 * bell((h - 0.157) / 0.01))
            }
        }
        Surface::Wool => {
            if p.broad {
                tone(0x33313e)
            } else {
                tone(0x312b33)
            }
        }
        _ => {
            let sleeve = ramp((arm - 0.35) / 0.28);
            let cuffs = bell((h - 0.891) / 0.014) * sleeve;
            if p.broad {
                let placket = bell(x / 0.012) * ramp(z / 0.066);
                c.coat.lerp(c.trim, (0.6 * cuffs + 0.65 * placket).min(1.))
            } else {
                c.shirt.lerp(c.leather, cuffs * 0.65)
            }
        }
    };
    (
        tint,
        s.variant(p.skin_type())
            .uv(u.clamp(0., 1.), t.clamp(0., 1.)),
    )
}

/// Cross sections run from the welt through the instep to the ankle.
/// The last is broader over the ball of the foot than at the heel.
pub(super) fn boots(m: &mut Paint, p: Profile, c: &Palette) {
    let start = m.xyz.len();
    for side in [-1., 1.] {
        let width = if p.broad { 1.07 } else { 0.99 };
        let length = if p.broad { 1.07 } else { 0.968 };
        let last = |u: f32, h: f32, w: f32, back: f32, tip: f32| {
            let a = TAU * u;
            let z = a.cos();
            let x = a.sin();
            let rise = 0.009 * ramp((z - 0.66) / 0.34) * ramp((0.066 - h) / 0.052);
            let taper = 1. + 0.10 * z;
            Vec3::new(
                0.092 * side + width * w * taper * x.signum() * x.abs().powf(0.82),
                h + rise,
                (0.5 * (tip + back) + 0.5 * (tip - back) * z.signum() * z.abs().powf(0.83))
                    * length,
            )
        };
        face::patch(m, Surface::Leather, 36, 6, |u, v| {
            let t = ramp(v * 4.);
            let r = t * (1. + 0.023 * (v * PI).sin());
            (
                last(
                    u,
                    0.023 * ramp((v - 0.25) / 0.75),
                    0.055 * r,
                    -0.073 * r,
                    0.202 * r,
                ),
                tone(0x211c20) * (0.68 + 0.45 * v),
            )
        });
        let sections = [
            (0.021, 0.054, -0.071, 0.200),
            (0.032, 0.054, -0.071, 0.200),
            (0.050, 0.053, -0.070, 0.194),
            (0.062, 0.051, -0.069, 0.177),
            (0.071, 0.050, -0.069, 0.130),
            (0.084, 0.049, -0.067, 0.092),
            (0.108, 0.046, -0.063, 0.062),
            (0.134, 0.044, -0.058, 0.046),
            (0.165, 0.045, -0.061, 0.046),
            (0.196, 0.047, -0.062, 0.047),
            (0.205, 0.049, -0.064, 0.048),
            (0.211, 0.048, -0.063, 0.047),
            (0.209, 0.038, -0.049, 0.036),
            (0.196, 0.028, -0.036, 0.026),
        ];
        face::patch(m, Surface::Leather, 36, 39, |u, v| {
            let s = v * (sections.len() - 1) as f32;
            let i = (s as usize).min(sections.len() - 2);
            let (h, w, b, f) = sections[i];
            let (hh, ww, bb, ff) = sections[i + 1];
            let pt = last(u, h, w, b, f).lerp(last(u, hh, ww, bb, ff), s - i as f32);
            let edge = bell((s - 0.94) / 0.28) + bell((s - 10.2) / 0.48);
            (
                pt,
                c.leather * (0.85 + 0.17 * (u * TAU).cos() + 0.45 * edge),
            )
        });
        for (y, r) in [(0.131, 0.046), (0.181, 0.048)] {
            face::patch(m, Surface::Leather, 32, 4, |u, v| {
                (
                    last(
                        u,
                        y + (v - 0.5) * 0.018,
                        r + 0.002 * (PI * v).sin(),
                        -0.065,
                        0.051,
                    ),
                    c.leather * (1.18 + 0.19 * (v * PI).sin()),
                )
            });
            face::patch(m, Surface::Brass, 16, 4, |u, v| {
                let a = TAU * u;
                (
                    Vec3::new(
                        side * (0.092 + 0.021 + v * 0.006 * a.sin()),
                        y + v * 0.006 * a.cos(),
                        0.049 * length + 0.002 * (1. - v),
                    ),
                    c.trim * 0.88,
                )
            });
        }
    }
    let ball = if p.broad { 0.132 } else { 0.119 };
    m.blend.extend(
        m.xyz[start..]
            .iter()
            .map(|&p| skin::boot(Vec3::from(p), ball)),
    );
}

#[test]
fn bust_adjustment_is_local_and_independent_of_chest_build() {
    let profiles = profile::generate(preview_engine(true).world(), profile::SEED);
    for i in 0..2 {
        let p = profiles[&direct::actor(i)];
        let measure = |slider, point, arm| {
            let mut edited = p;
            edited.sliders[profile::BREAST] = slider;
            proportions(point, arm, edited)
        };
        let front = Vec3::new(0.076, 1.255, 0.116);
        let depth = [0, 25, 50, 75, 100].map(|s| measure(s, front, 0.).z);
        assert!(depth.windows(2).all(|w| w[0] < w[1]));
        for (point, arm) in [
            (front, 1.),
            (Vec3::new(0.06, 1.255, -0.09), 0.),
            (Vec3::new(0.06, 1.03, 0.09), 0.),
        ] {
            assert_eq!(measure(0, point, arm), measure(100, point, arm));
        }
    }
}

#[test]
fn weights_and_anatomy_strips_match_the_display_mode() {
    let profiles = profile::generate(preview_engine(true).world(), profile::SEED);
    for i in 0..2 {
        let p = profiles[&direct::actor(i)];
        for study in [true, false] {
            let m = Part::Face.geometry_mode(p, study);
            assert_eq!(m.xyz.len(), m.blend.len());
            assert!(m.indices.iter().all(|&i| (i as usize) < m.xyz.len()));
            let mut used = [false; bone::COUNT];
            for b in &m.blend {
                assert!((b.shares.iter().sum::<f32>() - 1.).abs() < 0.00001);
                for (id, w) in b.bones.into_iter().zip(b.shares) {
                    assert!((0. ..=1.).contains(&w));
                    used[id as usize] |= w > 0.;
                }
            }
            assert!(used.iter().all(|&v| v));
            for (strip, expected) in [
                (Surface::Chest, study),
                (Surface::PelvisM, study && p.broad),
                (Surface::PelvisF, study && !p.broad),
            ] {
                let lo = strip.uv(0., 0.)[1];
                let hi = strip.uv(0., 1.)[1];
                assert_eq!(m.uv.iter().any(|uv| (lo..=hi).contains(&uv[1])), expected);
            }
        }
    }
}
