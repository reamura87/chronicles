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
pub(crate) struct Joint(pub(crate) usize);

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

/// The skin of the trunk between two heights, for what is worn there.
pub(crate) fn trunk(p: Profile, high: std::ops::Range<f32>) -> Vec<(Vec3, Blend)> {
    let own = carriers().skip(carriers().len() - POINTS.len());
    POINTS
        .iter()
        .zip(own)
        .filter_map(|(row, w)| {
            let (at, arm) = rest(row, p, false);
            (arm < 0.1 && high.contains(&at.y)).then_some((at, w))
        })
        .collect()
}

/// Leather stays leather: all of a belt's height goes with the skin under
/// its middle, at `y`.
pub(super) fn worn(trunk: &[(Vec3, Blend)], v: Vec3, y: f32) -> Blend {
    skin::under(trunk.iter().copied(), Vec3::new(v.x, y, v.z), 0.022)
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
    let bicep = bell((h - 1.206) / 0.090);
    let forearm = bell((h - 1.007) / 0.070);
    let size = arm
        * (p.value(profile::ARMS) * 0.17 * (bicep + 0.82 * forearm)
            + muscle
                * (0.24 * bicep + 0.14 * forearm + 0.17 * bell((h - 1.345) / 0.055))
                * if p.broad { 1. } else { 0.55 });
    let size = if arm > 0. {
        size + arm * build(p).arm(h, -z - 0.014)
    } else {
        size
    };
    let axis = if p.broad { 0.238 } else { 0.211 };
    v.x += side * (x - axis + 0.040 * ramp((h - 1.1) / 0.28)) * size;
    v.z += (z + 0.014) * size;
    let front = trunk * ramp((z - 0.018) / 0.061);
    // Muscle on a man's chest is wide and high, and never two round mounds.
    let pec = if p.broad {
        0.8 * bell((x - 0.070) / 0.092) * bell((h - 1.293) / 0.070)
    } else {
        bell((x - 0.078) / 0.069) * bell((h - 1.261) / 0.073)
    };
    // Chest build follows the ribs around the torso. The independent bust
    // control falls off before the shoulders, sleeves, sternum and waist.
    let build = p.value(profile::CHEST);
    let ribs = trunk * build * bell((h - 1.264) / 0.116);
    v.x += x * side * 0.079 * ribs;
    v.z += z * 0.070 * ribs + front * (0.012 * build + muscle * 0.014) * pec;
    let volume = p.value(profile::BREAST);
    if volume != 0. && (1.06..1.47).contains(&h) && front > 0. {
        let taper = ramp((h - 1.06) / 0.095) * ramp((1.47 - h) / 0.088);
        if p.broad {
            // The same setting makes a man's chest deeper as a whole.
            let local = volume * front * taper * bell((x - 0.060) / 0.100);
            v.z += local * bell((h - 1.285) / 0.085) * 0.010;
        } else {
            let local =
                volume * front * taper * bell((x - 0.077) / 0.072) * bell((h - 1.249) / 0.079);
            v.z += local * 0.040;
            v.x += side * local * 0.009 * ramp(x / 0.096);
            v.y -= local * 0.006;
        }
    }
    v.z += trunk * muscle * (0.009 * upper * z.signum() * ramp(z.abs() / 0.074));
    v
}

/// A joint goes where the sliders take the skin around it. Heights stay, and
/// nobody's bones grow with their weight.
pub(super) fn joint(mut v: Vec3, arm: f32, p: Profile) -> Vec3 {
    v.x += v.x.signum() * broader(v, p);
    proportions(v, arm, p.lived(profile::PLAIN))
}

/// The soft, straight body of a child, `t` from 0 to 1 how much of one it
/// still is: no waist and no chest, a round belly in front, and limbs that
/// are as thick at knee, ankle and wrist as they are between.
fn childs(mut v: Vec3, arm: f32, t: f32) -> Vec3 {
    let (h, trunk) = (v.y, 1. - arm);
    let side = v.x.signum();
    let front = trunk * ramp((v.z - 0.008) / 0.060);
    v.z += t * front * (0.024 * bell((h - 1.060) / 0.100) - 0.010 * bell((h - 1.290) / 0.070));
    v.x *= 1. + 0.050 * t * trunk * bell((h - 1.085) / 0.090);
    // Small of the back and seat are flatter.
    let back = trunk * ramp((-v.z - 0.030) / 0.060);
    v.z += t * back * 0.012 * bell((h - 0.920) / 0.085);
    let leg = trunk * ramp((0.80 - h) / 0.06);
    let round = 0.10 * bell((h - 0.470) / 0.075) + 0.16 * bell((h - 0.165) / 0.080)
        - 0.05 * bell((h - 0.332) / 0.070);
    v.x += (v.x - side * 0.092) * leg * round * t;
    v.z += v.z * leg * round * t;
    v
}

/// Each resident's own shoulder contour.
fn broader(v: Vec3, p: Profile) -> f32 {
    variation(p, 11) * 0.008 * bell((v.y - 1.353) / 0.119) * ramp((v.x.abs() - 0.05) / 0.105)
}

fn variation(p: Profile, shift: u32) -> f32 {
    ((p.seed >> shift) & 255) as f32 / 127.5 - 1.
}

/// Fit a rest pose to this resident: the bare skin, on which clothes lie as
/// cloth of their own. Shapes and pigment are evaluated before animation so
/// that texture landmarks stay attached to the skin.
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
    // From the neck the shoulders slope, held up by the muscle beside it, and
    // a woman's hips are the widest part of her.
    let slope = (1. - 0.6 * arm) * ramp((h - 1.352) / 0.05);
    if !p.broad {
        v.y += slope * (0.005 * bell((x - 0.082) / 0.036) - 0.004 * ramp((x - 0.12) / 0.05));
        v.x *= 1. + 0.045 * (1. - arm) * bell((h - 0.90) / 0.11);
    }
    v.y -= 0.014 * ramp((h - 1.434) / 0.072);
    let trunk = (1. - arm) * ramp((h - 0.79) / 0.16) * ramp((1.46 - h) / 0.12);
    // A man's waist goes in less: his belly and ribs stand nearly as far out as
    // his chest, or cloth over it falls as from a bust.
    let hollow = if p.broad { 0.011 } else { 0.026 };
    if p.broad {
        // The calf of a man who walks, not of one who is stuffed.
        v.x -= (v.x - v.x.signum() * 0.092) * 0.11 * (1. - arm) * bell((h - 0.33) / 0.12);
    }
    v.z -= trunk * (hollow * bell((h - 1.112) / 0.19) + 0.010);
    let front = ramp((v.z - 0.012) / 0.061) * (1. - arm);
    let chest = front * bell((h - 1.271) / 0.062);
    if p.broad {
        // The chest is a broad plate, fullest under the collar bones, and
        // flat from one side to the other.
        v.z += front
            * (0.009 * bell((h - 1.327) / 0.042) * ramp((0.165 - x) / 0.05)
                - 0.005 * bell((h - 1.232) / 0.036) * bell((x - 0.078) / 0.050));
    }
    // Narrow the lower rib cage and keep a gradual waist to hip curve.
    v.x *= 1. - trunk * bell((h - 1.087) / 0.088) * if p.broad { 0.010 } else { 0.084 };
    if !p.broad && study {
        let support = front * bell((h - 1.265) / 0.095);
        let curve = 0.097 + 0.046 * bell((h - 1.27) / 0.073) - 0.062 * (x / 0.152).powi(3);
        v.z += (curve - v.z) * support * 0.52;
        v.z += chest * (0.016 * bell((x - 0.078) / 0.047) - 0.012 * bell(x / 0.043));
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
    }
    v = proportions(v, arm, p);
    if p.young() {
        v = childs(v, arm, p.childhood());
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

/// Body and head share a single atlas. Every triangle samples just one strip.
pub(super) fn surface(v: Vec3, arm: f32, p: Profile, study: bool) -> Surface {
    let h = v.y;
    if study && arm < 0.05 && v.z > 0.047 {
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
    Surface::Skin
}

/// Bones and cords under the skin, on the finished surface: how far out it
/// goes at `v`, which faces `n`, and how much light its hollows lose.
///
/// The collar bones run from beside the notch of the throat out to the
/// shoulder. They are thick and clear where they begin and sink into the
/// shoulder on their way out, with a hollow over them. Fat covers them, hunger
/// and age bring them out. Below them lie the muscles, see [`muscles`].
///
/// The mesh is too coarse for all of it. What is narrower than its cells the
/// shader adds, as far as [`bony`] lets it.
pub(super) fn relief(v: Vec3, n: Vec3, arm: f32, p: Profile, b: &Build) -> (f32, f32) {
    let (x, h) = (v.x.abs(), v.y);
    let lean = (1. + 0.55 * b.thin + 0.30 * b.old - 0.85 * b.fat).max(0.);
    if arm > 0.98 {
        // The point of the elbow and the bones of the wrist.
        let elbow = bell((h - 1.076) / 0.016) * ramp((-n.z - 0.2) / 0.5);
        return (0.0035 * elbow * lean, 0.);
    }
    let bare = 1. - ramp((arm - 0.55) / 0.35);
    let (mut out, mut dark) = (0., 0.);
    if h > 1.16 {
        // Skin still lies over the bones of the thinnest.
        let lean = lean.min(1.15);
        let front = ramp((n.z + 0.30) / 0.55) * bare * ramp((1.468 - h) / 0.03);
        let wide = if p.broad { 1.17 } else { 1. };
        let t = ((x / wide - 0.016) / 0.128).clamp(0., 1.2);
        let line = 1.378 + 0.019 * t + 0.0030 * (TAU * t).sin();
        let on = ramp((x / wide - 0.006) / 0.020) * ramp((0.150 - x / wide) / 0.070);
        let up = h - line;
        // Round below, where the muscle of the chest begins, and steeper above.
        let ridge = bell(up / if up > 0. { 0.0085 } else { 0.0150 }) * on * (1. - 0.40 * t);
        let head = bell((x - 0.020) / 0.013) * bell((h - 1.379) / 0.011);
        let above = bell((up - 0.024) / 0.014) * bell((x / wide - 0.064) / 0.040);
        let notch = bell(x / 0.013) * bell((h - 1.389) / 0.014);
        out += front * lean * (0.0044 * ridge + 0.0018 * head - 0.0058 * above - 0.0048 * notch);
        dark += front * lean * (0.13 * above + 0.12 * notch);
        // The cords that turn the head, from the notch to behind the ears.
        let cord = x - 0.013 - (h - 1.385) * 0.40;
        out += front
            * lean
            * 0.0016
            * bell(cord / 0.010)
            * ramp((h - 1.385) / 0.02)
            * ramp((1.462 - h) / 0.02);
        // Breast bone and the edges of the ribs of a lean chest.
        out -= front * 0.0018 * bell(x / 0.013) * bell((h - 1.31) / 0.05);
        out += muscles(v, n, bare, p);
        let back = ramp((-n.z - 0.10) / 0.5) * bare;
        let blade = bell((x - 0.066 - (1.36 - h) * 0.10) / 0.011) * bell((h - 1.290) / 0.050);
        let spine = bell(x / 0.011) * bell((h - 1.24) / 0.16);
        out += back * (0.0045 * blade * lean - 0.0040 * spine);
        dark += back * 0.08 * spine;
    } else if h < 0.62 {
        // Knee cap, the groove beside it and the shin.
        let side = x - 0.092;
        let front = ramp((n.z - 0.05) / 0.5);
        let cap = bell(side / 0.026) * bell((h - 0.492) / 0.026);
        let under = bell(side / 0.020) * bell((h - 0.447) / 0.012);
        out += front * lean * (0.0040 * cap - 0.0022 * under);
        dark += front * 0.06 * bell(side.abs() / 0.034 - 1.) * bell((h - 0.487) / 0.028);
        let ankle = bell((h - 0.092) / 0.012) * bell((v.z + 0.004) / 0.013);
        out += 0.0042 * ankle * ramp((n.x.abs() - 0.5) / 0.4) * lean;
    } else {
        // Along the spine down to the small of the back.
        let spine = bell(x / 0.012) * bell((h - 1.10) / 0.10) * ramp((-n.z - 0.2) / 0.5);
        out -= 0.0035 * spine;
        dark += 0.06 * spine;
        out += muscles(v, n, bare, p);
    }
    (out, dark)
}

/// How clearly somebody's muscles are seen, 0 to 1. Everybody has them; what
/// the slider adds is muscle, and what weight adds covers it.
pub(super) fn definition(p: Profile) -> f32 {
    let b = build(p);
    let muscle = p.value(profile::MUSCLE);
    let plain = if p.broad { 0.36 } else { 0.27 };
    let own = if muscle > 0. {
        plain + (1. - plain) * muscle
    } else {
        plain * (1. + muscle)
    };
    // Under her skin lies more that hides them.
    let own = own * if p.broad { 1. } else { 0.82 };
    (own * (1. - 1.5 * b.fat).max(0.) * (1. - 0.45 * b.old) + 0.12 * b.thin).clamp(0., 1.)
}

/// The wide forms of the muscles of the trunk: how far they stand out at `v`.
/// The furrows between them, narrower than the mesh, are drawn by the shader
/// at the same places.
fn muscles(v: Vec3, n: Vec3, bare: f32, p: Profile) -> f32 {
    let much = definition(p);
    if much == 0. || !(0.88..1.36).contains(&v.y) {
        return 0.;
    }
    let (wide, h) = (if p.broad { 1.13 } else { 1. }, v.y);
    let x = v.x.abs() / wide;
    let front = ramp((n.z + 0.10) / 0.55) * bare;
    let back = ramp((-n.z - 0.10) / 0.5) * bare;
    // The straight muscle of the belly, from the ribs to the pelvis.
    let edge = 0.036 + 0.022 * ramp((h - 0.91) / 0.22) - 0.006 * ramp((h - 1.16) / 0.05);
    let tall = ramp((h - 0.90) / 0.08) * ramp((1.222 - h) / 0.035);
    let rows = [1.064, 1.111, 1.158]
        .map(|at| bell((h - at) / 0.011))
        .iter()
        .sum::<f32>();
    let plate = ramp((edge - x) / 0.020) * tall * (1. - 0.55 * rows);
    let middle = bell(x / 0.010) * tall * ramp((h - 0.985) / 0.05);
    let beside = bell((x - edge - 0.010) / 0.013) * tall;
    // The one that wraps round the side, over the crest of the hip.
    let side = bell((h - 1.075) / 0.055) * ramp((x - edge - 0.016) / 0.03);
    let mut out = front * (0.0036 * plate - 0.0034 * middle - 0.0042 * beside)
        + 0.0030 * side * bare * ramp((n.z + 0.7) / 0.5);
    if p.broad {
        // The chest ends in a fold below and at the breast bone.
        // Its lower edge runs nearly level out to the arm.
        let fold = 1.214 + 1.5 * (x - 0.040).powi(2);
        let chest = ramp((h - fold) / 0.052) * ramp((1.362 - h) / 0.05) * ramp((0.140 - x) / 0.03);
        let under =
            bell((h - fold + 0.010) / 0.012) * ramp((x - 0.008) / 0.02) * ramp((0.128 - x) / 0.03);
        let bone = bell(x / 0.013) * bell((h - 1.285) / 0.055);
        out += front * (0.0046 * chest - 0.0022 * under - 0.0030 * bone);
    }
    // Beside the spine two cords, and the wide muscle that makes the back a V.
    let cords = bell((x - 0.032) / 0.020) * bell((h - 1.07) / 0.09);
    let wing = bell((x - 0.100) / 0.030) * bell((h - 1.215) / 0.065);
    out += back * (0.0040 * cords + 0.0045 * wing);
    much * out
}

/// How much the shader may draw at a point of the front of the trunk: nothing
/// behind and on the arms, 1 ahead. At the shoulders it is how far the bones
/// stand out there, and 1 on somebody who is neither fat nor thin.
pub(super) fn bony(v: Vec3, n: Vec3, arm: f32, b: &Build) -> f32 {
    if v.y < 0.88 {
        return 0.;
    }
    let lean = (1. + 0.55 * b.thin + 0.30 * b.old - 0.85 * b.fat).clamp(0., 1.2);
    let lean = 1. + (lean - 1.) * ramp((v.y - 1.30) / 0.05);
    ramp((n.z + 0.30) / 0.55) * (1. - ramp((arm - 0.55) / 0.35)) * lean
}

pub(super) fn pigment(v: Vec3, arm: f32, p: Profile, c: &Palette, s: Surface) -> (Vec3, [f32; 2]) {
    let (x, h, z) = (v.x.abs(), v.y, v.z);
    let (mut u, mut t) = (0.5 + v.x * 1.52, 0.5 - 0.5 * (h * 10. + z * 3.).cos());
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
    // Blood shows at elbows, knuckles, fingertips, knees and ankles, and a
    // little on the shoulders and over the breast bone.
    let hand = ramp((0.825 - h) / 0.03);
    let flush = (0.8 * bell((h - 1.068) / 0.036)
        + hand * (0.55 + 0.55 * bell((h - 0.768) / 0.013) + 0.4 * ramp((0.735 - h) / 0.03)))
        * arm
        + (bell((h - 0.480) / 0.041) + bell((h - 0.108) / 0.035)) * (1. - arm)
        + 0.45 * bell((h - 1.375) / 0.035) * bell((arm - 0.5) / 0.35)
        + 0.25 * bell(x / 0.06) * bell((h - 1.36) / 0.06) * ramp(z / 0.05);
    let front = ramp((z - 0.025) / 0.042) * (1. - arm);
    let navel = bell(x / 0.009) * bell((h - 1.055) / 0.012);
    let crease = bell((h - 1.207) / 0.021) * bell((x - 0.086) / 0.045);
    let occlusion = front * (0.33 * navel + 0.106 * crease)
        + 0.084 * bell(x / 0.019) * ramp(-z / 0.072) * bell((h - 1.1) / 0.317)
        // Where the arm lies on the flank.
        + 0.16 * bell((arm - 0.5) / 0.42) * ramp((1.315 - h) / 0.05);
    let skin = c.skin * (Vec3::ONE - Vec3::new(0.017, 0.112, 0.089) * flush) * (1. - occlusion);
    (
        skin,
        s.variant(p.skin_type())
            .uv(u.clamp(0., 1.), t.clamp(0., 1.)),
    )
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
