//! 100% procedural high-detail 3D organic fauna geometry generator.
//!
//! Builds smooth Catmull-Rom lofted torsos, sculpted heads/jaws/snouts/beaks,
//! cupped 3D ears with inner pinna, realistic rimmed eyes with catchlights
//! (and horizontal slit pupils on goats), muscular bent limbs with 4-toe paws
//! or split cloven hooves, double boar tusks, spiky bristle manes, Sumatran
//! tiger cheek ruffs and flame stripes, multi-tine stag antlers, ringed goat
//! horns, and layered curved rooster/hen plumage.
//!
//! Performance design:
//! - Procedural PBR swatches; every species shares one `StandardMaterial`
//!   using linear vertex colours with baked ambient occlusion and coat mottling.
//! - Shared CPU->GPU mesh handles per `(Species, variant)`.
//! - Local-pivot articulation (`head`, `tail`, `legs`, `wings`) for zero
//!   per-frame mesh uploads or CPU skinning.
//!
//! Conventions:
//! - Ground contact at `y = 0.0`, forward facing `+Z`, right `-X` / left `+X`.

use super::Species;
use super::coat::{Batch, Surface};
mod animals;
mod large;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub(super) trait Appearance {
    fn label_id(self) -> &'static str;
    fn pet_height(self) -> f32;
    fn hear_radius(self) -> f32;
    fn variant_count(self) -> u8;
    fn speeds(self) -> (f32, f32);
}

impl Appearance for Species {
    fn label_id(self) -> &'static str {
        match self {
            Self::Chicken => "Ayam",
            Self::Dog => "Anjing",
            Self::Boar => "Babi Hutan",
            Self::Tiger => "Macan",
            Self::Deer => "Rusa",
            Self::Cat => "Kucing",
            Self::Lion => "Singa",
            Self::Bird => "Burung",
            Self::Goat => "Kambing",
            Self::Banteng => "Banteng",
            Self::Bear => "Beruang",
        }
    }

    /// World-metre height (at `scale = 1.0`) where a character's hand rests
    /// naturally when crouching/leaning to pet the animal.
    fn pet_height(self) -> f32 {
        match self {
            Self::Chicken => 0.36,
            Self::Dog => 0.62,
            Self::Boar => 0.68,
            Self::Tiger => 0.88,
            Self::Deer => 1.06,
            Self::Cat => 0.30,
            Self::Lion => 0.96,
            Self::Bird => 0.16,
            Self::Goat => 0.64,
            Self::Banteng => 1.36,
            Self::Bear => 1.06,
        }
    }

    /// Approximate maximum hearing distance in metres for procedural calls.
    fn hear_radius(self) -> f32 {
        match self {
            Self::Chicken => 20.0,
            Self::Dog => 30.0,
            Self::Boar => 26.0,
            Self::Tiger => 46.0,
            Self::Deer => 26.0,
            Self::Cat => 20.,
            Self::Lion | Self::Bear | Self::Banteng => 46.,
            Self::Bird => 30.,
            Self::Goat => 28.0,
        }
    }

    fn variant_count(self) -> u8 {
        match self {
            Self::Chicken => 3, // 0: rooster, 1: brown hen, 2: white hen
            Self::Dog => 3,     // 0: golden, 1: shepherd, 2: reddish tan
            Self::Boar => 2,    // 0: charcoal bristle, 1: muddy russet
            Self::Tiger => 2,   // 0: Sumatran amber-orange, 1: tawny deep stripe
            Self::Deer => 2,    // 0: antlered stag, 1: doe
            Self::Cat | Self::Lion | Self::Bird | Self::Banteng | Self::Bear => 2,
            Self::Goat => 3, // 0: cream, 1: slate brown, 2: piebald
        }
    }

    /// Normal walk & flee/trot speeds in m/s.
    fn speeds(self) -> (f32, f32) {
        match self {
            Self::Chicken => (0.75, 2.35),
            Self::Dog => (1.65, 4.10),
            Self::Boar | Self::Banteng => (1.25, 3.80),
            Self::Tiger | Self::Bear => (1.45, 4.80),
            Self::Deer => (1.50, 5.20),
            Self::Cat => (1.1, 4.1),
            Self::Lion => (1.45, 5.2),
            Self::Bird => (0.75, 5.2),
            Self::Goat => (1.10, 3.10),
        }
    }
}

/// Exact local socket positions linking the body, head, legs, tail, and wings.
#[derive(Clone, Debug)]
pub struct RigLayout {
    pub head_pivot: Vec3,
    pub tail_pivot: Vec3,
    pub leg_pivots: Vec<Vec3>,
    pub wing_pivots: Option<[Vec3; 2]>,
    pub leg_swing: f32,
    pub gait_freq: f32,
    pub shadow_always: bool,
}

impl RigLayout {
    /// Four independent transforms can reference two immutable limb meshes.
    pub fn leg_slots(&self) -> impl Iterator<Item = usize> + use<> {
        let count = self.leg_pivots.len();
        debug_assert!(matches!(count, 2 | 4));
        (0..count).map(move |i| i / (count / 2))
    }
}

/// Raw CPU meshes for one species + coat variant, uploaded once and shared.
pub struct RawSpeciesMeshes {
    pub body: Mesh,
    pub head: Mesh,
    pub jaw: Option<Mesh>,
    /// Left and right on bipeds, shared front and rear on quadrupeds.
    pub legs: [Mesh; 2],
    pub tail: Mesh,
    pub wings: Option<[Mesh; 2]>,
    pub rig: RigLayout,
}

/// Deterministic organic mottling noise in `[0, 1]`.
fn mottle(p: Vec3, seed: f32) -> f32 {
    let v = (p.x * 21.7 + p.y * 15.3 + p.z * 25.1 + seed).sin()
        * (p.z * 13.9 - p.y * 19.5 + seed * 0.7).cos();
    let v2 = (p.x * 43.1 - p.z * 31.3 + seed * 1.9).sin() * 0.35;
    (v * 0.5 + 0.5 + v2 * 0.2).clamp(0.0, 1.0)
}

fn srgb(hex: u32) -> Vec3 {
    let ch = |shift: u32| (((hex >> shift) & 255) as f32 / 255.0).powf(2.2);
    Vec3::new(ch(16), ch(8), ch(0))
}

#[derive(Clone, Copy)]
struct Ring {
    center: Vec3,
    rx: f32,
    ry: f32,
    /// Superellipse/squaring factor (`0` = round, `+` = slightly flat sides/back).
    pinch: f32,
    /// Slight ridge crest lift along top (`ang = PI/2`).
    ridge: f32,
    /// Slight tuck along belly (`ang = -PI/2`).
    belly_tuck: f32,
}

impl Ring {
    const fn new(center: Vec3, rx: f32, ry: f32) -> Self {
        Self {
            center,
            rx,
            ry,
            pinch: 0.0,
            ridge: 0.0,
            belly_tuck: 0.0,
        }
    }

    const fn shaped(
        center: Vec3,
        rx: f32,
        ry: f32,
        pinch: f32,
        ridge: f32,
        belly_tuck: f32,
    ) -> Self {
        Self {
            center,
            rx,
            ry,
            pinch,
            ridge,
            belly_tuck,
        }
    }
}

fn catmull_rom(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

fn catmull_rom_vec3(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    Vec3::new(
        catmull_rom(p0.x, p1.x, p2.x, p3.x, t),
        catmull_rom(p0.y, p1.y, p2.y, p3.y, t),
        catmull_rom(p0.z, p1.z, p2.z, p3.z, t),
    )
}

fn smooth_rings(rings: &[Ring], seg_subdiv: usize) -> Vec<Ring> {
    let n = rings.len();
    if n < 2 || seg_subdiv <= 1 {
        return rings.to_vec();
    }
    let mut out = Vec::with_capacity((n - 1) * seg_subdiv + 1);
    for i in 0..n - 1 {
        let r0 = &rings[i.saturating_sub(1)];
        let r1 = &rings[i];
        let r2 = &rings[i + 1];
        let r3 = &rings[(i + 2).min(n - 1)];
        let steps = if i == n - 2 {
            seg_subdiv + 1
        } else {
            seg_subdiv
        };
        for s in 0..steps {
            let t = s as f32 / seg_subdiv as f32;
            out.push(Ring {
                center: catmull_rom_vec3(r0.center, r1.center, r2.center, r3.center, t),
                rx: catmull_rom(r0.rx, r1.rx, r2.rx, r3.rx, t).max(0.0025),
                ry: catmull_rom(r0.ry, r1.ry, r2.ry, r3.ry, t).max(0.0025),
                pinch: catmull_rom(r0.pinch, r1.pinch, r2.pinch, r3.pinch, t),
                ridge: catmull_rom(r0.ridge, r1.ridge, r2.ridge, r3.ridge, t),
                belly_tuck: catmull_rom(
                    r0.belly_tuck,
                    r1.belly_tuck,
                    r2.belly_tuck,
                    r3.belly_tuck,
                    t,
                ),
            });
        }
    }
    out
}

fn ring_point(r: &Ring, ang: f32) -> (Vec3, Vec3) {
    let (sn, cs) = ang.sin_cos();
    let sq = 1.0 + r.pinch * (2.0 * cs * cs * sn * sn - 0.16);
    let mut x = cs * r.rx * sq;
    let mut y = sn * r.ry * sq;
    if sn > 0.0 {
        y += r.ridge * sn * sn * sn;
    } else {
        y += r.belly_tuck * (-sn) * (-sn);
    }
    // Subtle organic asymmetry along flanks for rounded natural muscle profile.
    x *= 1.0 + 0.03 * (ang * 2.0).cos() * r.pinch.abs();
    let pos = Vec3::new(r.center.x + x, r.center.y + y, r.center.z);
    let local_n = Vec3::new(cs / r.rx.max(0.003), sn / r.ry.max(0.003), 0.0).normalize_or(Vec3::Y);
    (pos, local_n)
}

fn loft_smooth(
    b: &mut Batch,
    rings: &[Ring],
    sides: usize,
    subdiv: usize,
    cap_back: bool,
    cap_front: bool,
    mut color_fn: impl FnMut(Vec3, Vec3, f32) -> Vec3,
) {
    let dense = smooth_rings(rings, subdiv);
    if dense.len() < 2 {
        return;
    }
    let last_i = dense.len() - 1;
    let mut pts = Vec::with_capacity(dense.len() * sides);
    let mut nrms = Vec::with_capacity(dense.len() * sides);
    for (ri, r) in dense.iter().enumerate() {
        let prev = &dense[ri.saturating_sub(1)];
        let next = &dense[(ri + 1).min(last_i)];
        let tangent = (next.center - prev.center).normalize_or(Vec3::Z);

        for si in 0..sides {
            let ang = TAU * si as f32 / sides as f32;
            let (mut p, radial) = ring_point(r, ang);
            // A steep neck needs depth along Z. Tilt its cross section
            // into the tangent rather than leaving every ring vertical.
            let tilt = smoothstep(0.35, 0.94, tangent.y) * 0.68;
            p.z -= (p.y - r.center.y) * tilt;
            let radial = Vec3::new(radial.x, radial.y * (1. - tilt * 0.77), -radial.y * tilt)
                .normalize_or(radial);
            if matches!(b.surface, Surface::Face | Surface::Tabby) {
                // A sloping forehead blends into the bridge of the nose.
                let front = smoothstep(0.04, 0.94, ri as f32 / last_i as f32);
                p.z += r.rx * 0.14 * front * ang.sin().max(0.) * (1. - ang.cos().abs());
            }
            pts.push(p);
            nrms.push(radial);
        }
    }

    // Derive the normal from the sculpted surface, including asymmetric
    // shoulder, waist and jaw sections, rather than a circular cylinder.
    for ri in 0..=last_i {
        for si in 0..sides {
            let i = ri * sides + si;
            let across =
                pts[ri * sides + (si + 1) % sides] - pts[ri * sides + (si + sides - 1) % sides];
            let along =
                pts[(ri + 1).min(last_i) * sides + si] - pts[ri.saturating_sub(1) * sides + si];
            let n = across.cross(along).normalize_or(nrms[i]);
            if n.dot(nrms[i]) > 0. {
                nrms[i] = n;
            }
        }
    }
    for ri in 0..last_i {
        let u0 = ri as f32 / last_i as f32;
        let u1 = (ri + 1) as f32 / last_i as f32;
        for si in 0..sides {
            let sn = (si + 1) % sides;
            let i00 = ri * sides + si;
            let i01 = ri * sides + sn;
            let i10 = (ri + 1) * sides + si;
            let i11 = (ri + 1) * sides + sn;

            let p00 = pts[i00];
            let p01 = pts[i01];
            let p10 = pts[i10];
            let p11 = pts[i11];
            let n00 = nrms[i00];
            let n01 = nrms[i01];
            let n10 = nrms[i10];
            let n11 = nrms[i11];

            let c00 = color_fn(p00, n00, u0);
            let c01 = color_fn(p01, n01, u0);
            let c10 = color_fn(p10, n10, u1);
            let c11 = color_fn(p11, n11, u1);

            push_tri_ccw(b, p00, p10, p11, n00, n10, n11, c00, c10, c11);
            push_tri_ccw(b, p00, p11, p01, n00, n11, n01, c00, c11, c01);
        }
    }

    if cap_back {
        let r0 = &dense[0];
        let back_p = r0.center - Vec3::Z * (r0.rx.min(r0.ry) * 0.42);
        let back_n = Vec3::NEG_Z;
        let back_c = color_fn(back_p, back_n, 0.0);
        for si in 0..sides {
            let sn = (si + 1) % sides;
            let i0 = si;
            let i1 = sn;
            push_tri_ccw(
                b,
                back_p,
                pts[i1],
                pts[i0],
                back_n,
                nrms[i1],
                nrms[i0],
                back_c,
                color_fn(pts[i1], nrms[i1], 0.0),
                color_fn(pts[i0], nrms[i0], 0.0),
            );
        }
    }
    if cap_front {
        let rn = &dense[last_i];
        let front_p = rn.center + Vec3::Z * (rn.rx.min(rn.ry) * 0.42);
        let front_n = Vec3::Z;
        let front_c = color_fn(front_p, front_n, 1.0);
        let base = last_i * sides;
        for si in 0..sides {
            let sn = (si + 1) % sides;
            let i0 = base + si;
            let i1 = base + sn;
            push_tri_ccw(
                b,
                front_p,
                pts[i0],
                pts[i1],
                front_n,
                nrms[i0],
                nrms[i1],
                front_c,
                color_fn(pts[i0], nrms[i0], 1.0),
                color_fn(pts[i1], nrms[i1], 1.0),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_tri_ccw(
    b: &mut Batch,
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    n0: Vec3,
    n1: Vec3,
    n2: Vec3,
    c0: Vec3,
    c1: Vec3,
    c2: Vec3,
) {
    let face_n = (p1 - p0).cross(p2 - p0);
    let avg_n = n0 + n1 + n2;
    let (p1, p2, n1, n2, c1, c2) = if face_n.dot(avg_n) < 0.0 {
        (p2, p1, n2, n1, c2, c1)
    } else {
        (p1, p2, n1, n2, c1, c2)
    };
    b.vertex(p0, n0, c0);
    b.vertex(p1, n1, c1);
    b.vertex(p2, n2, c2);
}

/// Smooth loft along an arbitrary 3D curved spine (legs, tails, horns, antlers).
fn tube_along(
    b: &mut Batch,
    pts: &[Vec3],
    radii: &[(f32, f32)],
    sides: usize,
    cap_start: bool,
    cap_end: bool,
    mut color_fn: impl FnMut(Vec3, Vec3, f32) -> Vec3,
) {
    let n = pts.len();
    if n < 2 || pts.len() != radii.len() {
        return;
    }
    let mut ring_p = Vec::with_capacity(n * sides);
    let mut ring_n = Vec::with_capacity(n * sides);
    let mut prev_up = Vec3::Y;

    for i in 0..n {
        let tangent = if i == 0 {
            (pts[1] - pts[0]).normalize_or(Vec3::Z)
        } else if i == n - 1 {
            (pts[n - 1] - pts[n - 2]).normalize_or(Vec3::Z)
        } else {
            (pts[i + 1] - pts[i - 1]).normalize_or(Vec3::Z)
        };
        if prev_up.dot(tangent).abs() > 0.92 {
            prev_up = if tangent.x.abs() < 0.8 {
                Vec3::X
            } else {
                Vec3::Z
            };
        }
        let right = prev_up.cross(tangent).normalize_or(Vec3::X);
        let up = tangent.cross(right).normalize_or(Vec3::Y);
        prev_up = up;

        let (rx, ry) = radii[i];
        for s in 0..sides {
            let ang = TAU * s as f32 / sides as f32;
            let (sn, cs) = ang.sin_cos();
            let offset = right * (cs * rx) + up * (sn * ry);
            let p = pts[i] + offset;
            let nrm = (right * (cs / rx.max(0.002)) + up * (sn / ry.max(0.002)))
                .normalize_or(offset.normalize_or(Vec3::Y));
            ring_p.push(p);
            ring_n.push(nrm);
        }
    }

    for i in 0..n - 1 {
        let u0 = i as f32 / (n - 1) as f32;
        let u1 = (i + 1) as f32 / (n - 1) as f32;
        for s in 0..sides {
            let sn = (s + 1) % sides;
            let i00 = i * sides + s;
            let i01 = i * sides + sn;
            let i10 = (i + 1) * sides + s;
            let i11 = (i + 1) * sides + sn;
            let c00 = color_fn(ring_p[i00], ring_n[i00], u0);
            let c01 = color_fn(ring_p[i01], ring_n[i01], u0);
            let c10 = color_fn(ring_p[i10], ring_n[i10], u1);
            let c11 = color_fn(ring_p[i11], ring_n[i11], u1);
            push_tri_ccw(
                b,
                ring_p[i00],
                ring_p[i10],
                ring_p[i11],
                ring_n[i00],
                ring_n[i10],
                ring_n[i11],
                c00,
                c10,
                c11,
            );
            push_tri_ccw(
                b,
                ring_p[i00],
                ring_p[i11],
                ring_p[i01],
                ring_n[i00],
                ring_n[i11],
                ring_n[i01],
                c00,
                c11,
                c01,
            );
        }
    }

    if cap_start {
        let t0 = (pts[0] - pts[1]).normalize_or(Vec3::NEG_Z);
        let tip = pts[0] + t0 * (radii[0].0.min(radii[0].1) * 0.4);
        let ct = color_fn(tip, t0, 0.0);
        for s in 0..sides {
            let sn = (s + 1) % sides;
            push_tri_ccw(
                b,
                tip,
                ring_p[sn],
                ring_p[s],
                t0,
                ring_n[sn],
                ring_n[s],
                ct,
                color_fn(ring_p[sn], ring_n[sn], 0.0),
                color_fn(ring_p[s], ring_n[s], 0.0),
            );
        }
    }
    if cap_end {
        let tn = (pts[n - 1] - pts[n - 2]).normalize_or(Vec3::Z);
        let tip = pts[n - 1] + tn * (radii[n - 1].0.min(radii[n - 1].1) * 0.55);
        let ct = color_fn(tip, tn, 1.0);
        let base = (n - 1) * sides;
        for s in 0..sides {
            let sn = (s + 1) % sides;
            push_tri_ccw(
                b,
                tip,
                ring_p[base + s],
                ring_p[base + sn],
                tn,
                ring_n[base + s],
                ring_n[base + sn],
                ct,
                color_fn(ring_p[base + s], ring_n[base + s], 1.0),
                color_fn(ring_p[base + sn], ring_n[base + sn], 1.0),
            );
        }
    }
}

fn add_ellipsoid(
    b: &mut Batch,
    center: Vec3,
    radius: Vec3,
    rot: Quat,
    lats: usize,
    lons: usize,
    mut color_fn: impl FnMut(Vec3, Vec3) -> Vec3,
) {
    let mut ring_p = Vec::with_capacity((lats + 1) * lons);
    let mut ring_n = Vec::with_capacity((lats + 1) * lons);
    for la in 0..=lats {
        let phi = -PI * 0.5 + PI * (la as f32 / lats as f32);
        let (sp, cp) = phi.sin_cos();
        for lo in 0..lons {
            let theta = TAU * (lo as f32 / lons as f32);
            let (st, ct) = theta.sin_cos();
            let local_p = Vec3::new(cp * ct * radius.x, sp * radius.y, cp * st * radius.z);
            let local_n = Vec3::new(
                cp * ct / radius.x.max(0.002),
                sp / radius.y.max(0.002),
                cp * st / radius.z.max(0.002),
            )
            .normalize_or(Vec3::Y);
            ring_p.push(center + rot * local_p);
            ring_n.push((rot * local_n).normalize_or(Vec3::Y));
        }
    }
    for la in 0..lats {
        for lo in 0..lons {
            let ln = (lo + 1) % lons;
            let i00 = la * lons + lo;
            let i01 = la * lons + ln;
            let i10 = (la + 1) * lons + lo;
            let i11 = (la + 1) * lons + ln;
            let c00 = color_fn(ring_p[i00], ring_n[i00]);
            let c01 = color_fn(ring_p[i01], ring_n[i01]);
            let c10 = color_fn(ring_p[i10], ring_n[i10]);
            let c11 = color_fn(ring_p[i11], ring_n[i11]);
            if la > 0 {
                push_tri_ccw(
                    b,
                    ring_p[i00],
                    ring_p[i11],
                    ring_p[i01],
                    ring_n[i00],
                    ring_n[i11],
                    ring_n[i01],
                    c00,
                    c11,
                    c01,
                );
            }
            if la < lats - 1 {
                push_tri_ccw(
                    b,
                    ring_p[i00],
                    ring_p[i10],
                    ring_p[i11],
                    ring_n[i00],
                    ring_n[i10],
                    ring_n[i11],
                    c00,
                    c10,
                    c11,
                );
            }
        }
    }
}

/// Realistic eye with dark eyelid rim, pigmented iris, dark pupil (or
/// horizontal slit for goats), and crisp upper-forward catchlight speck.
#[allow(clippy::too_many_arguments)]
fn add_realistic_eye(
    b: &mut Batch,
    center: Vec3,
    radius: f32,
    side_sign: f32,
    iris_col: Vec3,
    rim_col: Vec3,
    slit_pupil: bool,
) {
    eye(
        b,
        center,
        radius,
        Vec3::new(side_sign, 0., 0.38).normalize(),
        iris_col,
        rim_col,
        if slit_pupil {
            Pupil::Horizontal
        } else {
            Pupil::Round
        },
    );
}

#[derive(Clone, Copy)]
enum Pupil {
    Round,
    Horizontal,
    Vertical,
}

fn eye(
    b: &mut Batch,
    center: Vec3,
    radius: f32,
    eye_out: Vec3,
    iris_col: Vec3,
    rim_col: Vec3,
    pupil: Pupil,
) {
    let start = b.start();
    let rot = Quat::from_rotation_arc(Vec3::Z, eye_out);
    let center = b.on_face(center, eye_out, 2. * radius);
    let points: [Vec3; 16] = std::array::from_fn(|j| {
        let (y, x) = (TAU * j as f32 / 16.).sin_cos();
        let h = y * 0.65 * (1. - 0.32 * x * x);
        let at = center + rot * Vec3::new(x, h + x * eye_out.x.signum() * 0.14, 0.) * radius;
        b.on_face(at, eye_out, 1.5 * radius)
    });
    let surface = b.surface;
    let side = eye_out.x.signum();
    let lid = match pupil {
        Pupil::Vertical => 0.64,
        Pupil::Horizontal => 0.49,
        Pupil::Round => 0.55,
    };
    let ink = Vec3::splat(0.002);
    // The cornea is a low convex cap clipped by two lid arcs. A second
    // boundary shares the outline but blends into the orbit.
    let sample = |i: usize, j: usize| {
        let (y, x) = (TAU * j as f32 / 16.).sin_cos();
        let h = y * lid * (1. - 0.53 * x * x) * if y > 0. { 1.08 } else { 0.89 };
        let size = match i {
            0 => 0.,
            1 => 0.61,
            2 => 0.69,
            3 => 0.94,
            4 => 1.,
            5 => 1.10,
            _ => 1.54,
        };
        let (u, v) = match (i, pupil) {
            (1 | 2, Pupil::Vertical) => (x * size * 0.41, y * size * 1.04),
            (1 | 2, Pupil::Horizontal) => (x * size * 1.21, y * size * 0.28),
            (1 | 2, Pupil::Round) => (x * size * 0.86, y * size * lid * 0.86),
            _ => (x * size, h * size),
        };
        let z = match i {
            0 => 0.27,
            1 | 2 => 0.22,
            3 => 0.09,
            4 => 0.085,
            5 => 0.108 + 0.071 * y,
            _ => -0.094,
        };
        let depth = z + (points[j] - center).dot(eye_out) * size / radius;
        let p = center + rot * Vec3::new(u, v + side * u * 0.14, depth) * radius;
        let n = rot * Vec3::new(u * 0.69, v * 0.83, 1.).normalize();
        let color = match i {
            0 | 1 => ink,
            2 | 3 => {
                iris_col
                    * (0.61 - 0.46 * y + 0.075 * (x * 27.).sin())
                    * if i == 2 { 1. } else { 0.47 }
            }
            4 => rim_col * 0.22,
            5 => rim_col * (0.81 - y * 0.42),
            _ => rim_col * 2.1,
        };
        (p, n, color)
    };
    for i in 1..7 {
        b.surface = if i < 5 { Surface::Eye } else { Surface::Skin };
        for j in 0..16 {
            let next = (j + 1) % 16;
            let (a, na, ca) = sample(i - 1, j);
            let (b0, nb, cb) = sample(i, j);
            let (c, nc, cc) = sample(i, next);
            let (d, nd, cd) = sample(i - 1, next);
            push_tri_ccw(b, a, b0, c, na, nb, nc, ca, cb, cc);
            if i > 1 {
                push_tri_ccw(b, a, c, d, na, nc, nd, ca, cc, cd);
            }
        }
    }
    b.surface = Surface::Eye;
    add_ellipsoid(
        b,
        center + rot * Vec3::new(-0.19, 0.16, 0.286) * radius,
        Vec3::splat(radius * 0.074),
        rot,
        3,
        4,
        |_, _| Vec3::splat(0.74),
    );
    b.weight(start, |p| {
        let offset = p - center;
        let along = offset.dot(rot * Vec3::X);
        // Upper lid covers more of the cornea. Compress the glint, iris
        // and lid towards a slanted seam, leaving the socket fixed.
        3.5 + offset.y - side * 0.14 * along + 0.12 * radius
    });
    b.surface = surface;
}

/// Sculpted 3D cupped ear with outer furred shell & recessed paler inner pinna.
#[allow(clippy::too_many_arguments)]
fn sculpt_ear(
    b: &mut Batch,
    base: Vec3,
    dir: Vec3,
    length: f32,
    width: f32,
    cup_forward: f32,
    outer_col: Vec3,
    inner_col: Vec3,
    tip_spot: Option<Vec3>,
) {
    let start = b.start();
    let d = dir.normalize_or(Vec3::Y);
    let side = d.cross(Vec3::Z).normalize_or(Vec3::X);
    let fwd = side.cross(d).normalize_or(Vec3::Z);
    let polar = |i: usize, j: usize| {
        let t = i as f32 / 5.;
        let (sn, cs) = (TAU * j as f32 / 10.).sin_cos();
        let sz = [0.49, 0.76, 0.83, 0.66, 0.41, 0.065][i];
        let hollow = (1. - cs * cs) * (PI * t).sin();
        let center = base + d * (length * t) + fwd * (cup_forward * t * t);
        let p = center
            + side * (cs * width * sz)
            + fwd * (0.19 * width * sn * sz - 0.37 * width * hollow);
        let n = (fwd * sn + side * cs * (0.36 - 0.82 * sn) + d * (t * t * 0.48)).normalize_or(d);
        let c = if sn > 0.2 && i > 0 && i < 5 {
            inner_col * (0.88 - 0.54 * hollow)
        } else if let Some(spot) = tip_spot {
            if sn < -0.63 && (2..4).contains(&i) {
                spot
            } else {
                outer_col
            }
        } else {
            outer_col * (0.82 + 0.15 * t)
        };
        (p, n, c)
    };
    for i in 1..=5 {
        for j in 0..10 {
            let k = (j + 1) % 10;
            let (a, na, ca) = polar(i - 1, j);
            let (b0, nb, cb) = polar(i - 1, k);
            let (c, nc, cc) = polar(i, k);
            let (q, nq, cq) = polar(i, j);
            push_tri_ccw(b, a, b0, c, na, nb, nc, ca, cb, cc);
            push_tri_ccw(b, a, c, q, na, nc, nq, ca, cc, cq);
        }
    }
    b.weight(start, |p| {
        1. + ((p - base).dot(d) / length).clamp(0., 1.).powi(2) * length
    });
}

/// Curved, arched 3D feather blade for rooster tails, wings, and hackles.
#[allow(clippy::too_many_arguments)]
fn add_feather(
    b: &mut Batch,
    base: Vec3,
    dir: Vec3,
    arch: Vec3,
    length: f32,
    width: f32,
    col_base: Vec3,
    col_tip: Vec3,
) {
    let d = dir.normalize_or(Vec3::NEG_Z);
    let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
    vane(
        b,
        base,
        d * length,
        arch,
        side * width,
        [col_base, col_tip],
        true,
    );
}

/// The vane can face outwards on a folded wing or lie across an open fan.
fn vane(
    b: &mut Batch,
    base: Vec3,
    span: Vec3,
    arch: Vec3,
    lateral: Vec3,
    pigment: [Vec3; 2],
    both: bool,
) {
    let w = lateral.length();
    let normal = lateral.cross(span).normalize_or(Vec3::Y);
    let grain = mottle(base + span, w * 31.) - 0.5;
    b.strip(
        if both { 6 } else { 5 },
        3,
        both,
        |t, e| {
            let bend = (span + arch * (2. * t)).normalize_or(Vec3::Z);
            let across = bend.cross(normal).normalize_or(Vec3::X);
            let up = across.cross(bend);
            let width = w * (0.15 + 0.90 * (PI * t).sin().max(0.).sqrt()) * (1. + 0.13 * e);
            let p = base
                + span * t
                + arch * t * t
                + across * (e * width)
                + up * width * (0.092 - 0.19 * e.abs() + t * e * grain * 0.51)
                - bend * (t * t * w * e.abs() * 0.36);
            let n = (up + across * (e * 0.19 - t * grain * 0.51)).normalize();
            let col = pigment[0].lerp(pigment[1], t) * (0.76 + 0.36 * t - 0.12 * e.abs());
            (p, n, col)
        },
        true,
    );
}

/// Fine, tapered hairs on the edge of a plume or ridge. Shared roots
/// keep the tuft attached and leave room for three different tips.
fn bristles(b: &mut Batch, p: Vec3, span: Vec3, normal: Vec3, width: f32, color: Vec3, seed: f32) {
    let n = normal.normalize();
    let side = span.cross(n).normalize_or(Vec3::X);
    let edge = |i: usize| p + side * ((i as f32 - 1.5) * width);
    for i in 0..3 {
        let j = (seed + 0.618034 * i as f32).fract();
        let tip =
            p + span * (0.67 + 0.38 * j) + side * (i as f32 - 1. + j) * width + n * (j * width);
        b.fibre(edge(i), n, color, 0.);
        b.fibre(edge(i + 1), n, color, 0.);
        b.fibre(tip, n, color * (0.83 + 0.44 * j), span.length());
    }
}

/// Curved guard hairs are baked into the parent, sharing its material and transform.
fn lock(b: &mut Batch, root: Vec3, flow: Vec3, normal: Vec3, width: f32, color: Vec3, seed: f32) {
    let n = normal.normalize_or(Vec3::Y);
    let across = flow.cross(n).normalize_or(Vec3::Z);
    let curl = across * (seed - 0.5) * width * 1.23 + n * flow.length() * 0.058;
    b.strip(
        if seed > 0.78 { 4 } else { 3 },
        2,
        false,
        |t, e| {
            let bow = 4. * t * (1. - t);
            let shape = 0.52 + 0.48 * bow - 0.32 * t;
            let p = root + flow * t + curl * bow + across * (width * e * shape)
                - n * (width * 0.55 * (1. - t).powi(2));
            let normal = (n + across * e * 0.26 + Vec3::Y * (0.075 * t)).normalize();
            (p, normal, color * (0.68 + 0.41 * t + 0.094 * e))
        },
        false,
    );
}

/// Anatomical quadruped leg in local pivot space (`pivot` = shoulder/hip socket,
/// resting straight down so feet land exactly on `ground_drop`).
#[allow(clippy::too_many_arguments)]
fn make_anatomical_leg(
    ground_drop: f32,
    upper_r: f32,
    mid_r: f32,
    lower_r: f32,
    knee_z: f32,
    ankle_z: f32,
    foot_style: FootStyle,
    upper_col: Vec3,
    lower_col: Vec3,
    pad_col: Vec3,
    is_front: bool,
) -> Mesh {
    let mut b = Batch::new(if foot_style == FootStyle::Striped {
        Surface::TigerLeg
    } else {
        Surface::Shank
    });
    let h = ground_drop;
    let k = if is_front {
        -knee_z.abs() * 0.84
    } else {
        knee_z * 0.78
    };
    let a = if is_front {
        ankle_z * 0.50
    } else {
        ankle_z * 0.88
    };
    let r = lower_r;
    // Cross sections follow scapula or hip, elbow or stifle, carpus or
    // hock, and the load-bearing pastern down to the foot. Keep the
    // mediolateral axis fixed through the bend at the hock.
    let u = upper_r;
    let l = mid_r;
    let back = if is_front { 0. } else { 1. };
    let profile = [
        (0.255, -k * 0.42, u * 0.16, u * 0.55),
        (0.142, -k * 0.58, u * 0.65, u * 1.13),
        (0.021, -k * 0.27, u * 0.99, u * (1.5 + 0.10 * back)),
        (-0.13, k * 0.28, u * 0.97, u * 1.37),
        (-0.25, k * 0.78, u * 0.79, u * 1.12),
        (-0.34, k * 0.91, l * 1.18, l * 1.40),
        (-0.43, k * 0.77 + a * 0.14, l * 0.95, l * 1.07),
        (
            -0.54,
            k * 0.35 + a * 0.58,
            l * 0.79,
            l * (0.88 + 0.14 * back),
        ),
        (-0.66, a * 0.96, r * 1.06, r * (1.12 + 0.17 * back)),
        (-0.745, a * 0.925, r * 0.92, r * 1.02),
        (-0.84, a * 0.69, r * 0.81, r * 0.91),
        (-1. + 1.05 * r / h, a * 0.51, r * 0.94, r * 1.03),
        (-1. + 0.52 * r / h, a * 0.49 + r * 0.19, r * 0.85, r * 0.90),
    ];
    let section = |i: usize, j: usize| {
        let (y, z, xr, zr) = profile[i];
        let (sn, cs) = (TAU * j as f32 / 10.).sin_cos();
        Vec3::new(xr * cs, y * h, z + zr * sn)
    };
    let vertex = |i: usize, j: usize| {
        let p = section(i, j);
        let v = section((i + 1).min(profile.len() - 1), j) - section(i.saturating_sub(1), j);
        let w = section(i, (j + 1) % 10) - section(i, (j + 9) % 10);
        let normal = w.cross(v).normalize_or(Vec3::X);
        // Blend the upper limb into the flank instead of a hard cap.
        let lateral = Vec3::new(p.x / u, 0.19 + p.y / h, (p.z / u) * 0.38).normalize_or(normal);
        let n = normal
            .lerp(lateral, 0.70 * smoothstep(-0.15, 0.22, p.y / h))
            .normalize_or(normal);
        let c = upper_col.lerp(lower_col, smoothstep(0.33, 0.85, -p.y / h));
        let side = if n.z < 0. { 0.87 } else { 1. };
        let col = c * (0.87 + 0.14 * mottle(p * 4., 3.) + 0.065 * n.y) * side;
        (p, n, col)
    };
    let rings: [[_; 10]; 13] = std::array::from_fn(|i| std::array::from_fn(|j| vertex(i, j)));
    for i in 1..profile.len() {
        for j in 0..10 {
            let next = (j + 1) % 10;
            let (a, na, ca) = rings[i - 1][j];
            let (b0, nb, cb) = rings[i - 1][next];
            let (c, nc, cc) = rings[i][next];
            let (d, nd, cd) = rings[i][j];
            push_tri_ccw(&mut b, a, b0, c, na, nb, nc, ca, cb, cc);
            push_tri_ccw(&mut b, a, c, d, na, nc, nd, ca, cc, cd);
        }
    }
    let foot_center = Vec3::new(0., -h, a * 0.50 + r * 0.68);
    match foot_style {
        FootStyle::Paw | FootStyle::Striped => {
            b.surface = Surface::Shank;
            // The toes are embedded in the pad. The two middle digits
            // project slightly ahead of their neighbours.
            add_ellipsoid(
                &mut b,
                foot_center + Vec3::new(0., r * 0.65, -r * 0.09),
                Vec3::new(r * 1.18, r * 0.67, r * 1.46),
                Quat::from_rotation_x(0.12),
                5,
                9,
                |_, n| {
                    if n.y < -0.75 {
                        pad_col
                    } else {
                        lower_col * (0.85 + 0.12 * n.y)
                    }
                },
            );
            for (x, z) in [(-0.86, 0.74), (-0.29, 1.05), (0.29, 1.05), (0.86, 0.74)] {
                add_ellipsoid(
                    &mut b,
                    foot_center + Vec3::new(x, 0.43, z) * r,
                    Vec3::new(0.405, 0.43, 0.72) * r,
                    Quat::from_rotation_y(x * 0.18),
                    3,
                    6,
                    |_, n| lower_col * (0.61 + 0.34 * n.y.max(0.) - 0.16 * n.x.abs()),
                );
            }
        }
        FootStyle::Plantigrade => {
            large::bear_foot(&mut b, foot_center, r, lower_col, pad_col, is_front);
        }
        FootStyle::ClovenHoof => {
            b.surface = Surface::Skin;
            // Split two-toed ungulate hoof with dewclaw nubs above.
            for side in [-1.0_f32, 1.0_f32] {
                add_ellipsoid(
                    &mut b,
                    foot_center + Vec3::new(side * lower_r * 0.57, lower_r * 0.74, lower_r * 0.38),
                    Vec3::new(lower_r * 0.65, lower_r * 0.80, lower_r * 1.46),
                    Quat::from_rotation_y(side * 0.08),
                    4,
                    7,
                    |p, n| {
                        let shine = 0.78 + 0.25 * n.z.max(0.0) + 0.10 * n.y.max(0.0);
                        if p.y < -h + lower_r * 1.42 {
                            pad_col * shine
                        } else {
                            lower_col * 0.82
                        }
                    },
                );
            }
            // Tiny rear dewclaws on fetlock.
            for side in [-1.0_f32, 1.0_f32] {
                add_ellipsoid(
                    &mut b,
                    Vec3::new(
                        side * lower_r * 0.40,
                        -h + lower_r * 1.95,
                        a * 0.61 - lower_r * 0.61,
                    ),
                    Vec3::new(lower_r * 0.22, lower_r * 0.24, lower_r * 0.34),
                    Quat::IDENTITY,
                    3,
                    5,
                    |_, _| pad_col * 0.78,
                );
            }
        }
    }
    b.limb(h, u8::from(!is_front))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FootStyle {
    Paw,
    Striped,
    Plantigrade,
    ClovenHoof,
}

fn mandible(head: &mut Batch, hinge: f32, lip: f32, depth: f32, angle: f32) {
    head.weight(0, |p| {
        let lever = (p.z - hinge).max(0.) * smoothstep(lip, lip - depth, p.y);
        if lever > 0. { 4. + angle * lever } else { 0. }
    });
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn build_chicken(variant: u8) -> RawSpeciesMeshes {
    let is_rooster = variant == 0;
    let (body_col, breast_col, wing_col, tail_col, neck_col, comb_col, leg_col) = match variant {
        0 => (
            srgb(0x9E421B),
            srgb(0x1C2026),
            srgb(0xB85620),
            srgb(0x122D28), // glossy emerald-black sickle tail
            srgb(0xDF7A20), // golden-orange hackles
            srgb(0xC91C22),
            srgb(0xD39D3E),
        ),
        1 => (
            srgb(0x8E5D38),
            srgb(0xB88B5D),
            srgb(0x754929),
            srgb(0x4E3220),
            srgb(0xAA7848),
            srgb(0xBA2D2E),
            srgb(0xCCA04C),
        ),
        _ => (
            srgb(0xEFEAE0),
            srgb(0xF6F2EA),
            srgb(0xE0D8CA),
            srgb(0xD4CBB8),
            srgb(0xF2EDE4),
            srgb(0xC43330),
            srgb(0xD4A84E),
        ),
    };
    let beak_col = srgb(0xDCAA3E);
    let earl_col = if is_rooster {
        srgb(0xEAE2CF)
    } else {
        srgb(0xD9B7A2)
    };

    // Smooth plump avian torso with prominent keeled breast and raised rump.
    let mut body = Batch::new(Surface::Feather);
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.34, -0.23), 0.045, 0.055, 0.1, 0.015, 0.0),
        Ring::shaped(
            Vec3::new(0.0, 0.327, -0.15),
            0.129,
            0.123,
            0.1,
            0.015,
            0.008,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.285, -0.02),
            0.158,
            0.150,
            0.05,
            0.01,
            0.012,
        ),
        Ring::shaped(Vec3::new(0.0, 0.295, 0.10), 0.142, 0.148, 0.05, 0.0, 0.018),
        Ring::shaped(Vec3::new(0.0, 0.365, 0.19), 0.092, 0.102, 0.0, 0.0, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.437, 0.22), 0.065, 0.069, 0.0, 0.0, 0.0),
    ];
    loft_smooth(&mut body, &rings, 12, 2, true, true, |p, n, u| {
        let base = if u > 0.65 && n.y < 0.25 {
            breast_col
        } else if u > 0.72 {
            neck_col
        } else {
            body_col
        };
        let feather_wave = 0.88 + 0.12 * ((p.z * 52.0 + p.x * 16.0).sin() * 0.5 + 0.5);
        let shade = (0.76 + 0.24 * n.y.max(-0.4) * 0.5 + 0.10 * mottle(p, 1.4)) * feather_wave;
        base * shade.clamp(0.6, 1.15)
    });

    // Rooster cascading hackle cape collar around base of neck.
    if is_rooster {
        for i in 0..17 {
            let a = TAU * i as f32 / 17.;
            let (x, z) = a.sin_cos();
            let base = Vec3::new(0.051 * x, 0.464, 0.213 + 0.047 * z);
            let reach = 0.123 + 0.046 * mottle(base, 5. * a);
            vane(
                &mut body,
                base,
                Vec3::new(0.057 * x, -reach, -0.067 + z * 0.037),
                Vec3::new(0.016 * x, 0., -0.026),
                Vec3::new(z, 0., -x) * 0.021,
                [neck_col, srgb(0xA14C1A)],
                true,
            );
        }
    }

    // Feathered leg drumstick cuffs wrapping upper thighs cleanly.
    for side in [-1.0_f32, 1.0_f32] {
        add_ellipsoid(
            &mut body,
            Vec3::new(side * 0.078, 0.22, -0.01),
            Vec3::new(0.048, 0.068, 0.056),
            Quat::from_rotation_x(0.18),
            5,
            8,
            |p, n| {
                body_col.lerp(breast_col, 0.35)
                    * (0.78 + 0.22 * n.y.max(0.0) + 0.08 * mottle(p, 0.3))
            },
        );
    }

    // Head + arched neck in local pivot at base of neck.
    let head_pivot = Vec3::new(0.0, 0.435, 0.198);
    let mut head = Batch::new(Surface::Feather);
    let nrings = [
        Ring::new(Vec3::new(0.0, -0.01, -0.01), 0.056, 0.058),
        Ring::new(Vec3::new(0.0, 0.055, 0.025), 0.048, 0.050),
        Ring::new(Vec3::new(0.0, 0.115, 0.048), 0.048, 0.052),
        Ring::new(Vec3::new(0.0, 0.155, 0.055), 0.044, 0.046),
    ];
    loft_smooth(&mut head, &nrings, 10, 2, true, true, |p, n, u| {
        let base = if is_rooster && u < 0.72 {
            neck_col
        } else {
            body_col.lerp(neck_col, 0.65)
        };
        base * (0.80 + 0.20 * n.y.max(-0.3) + 0.08 * mottle(p * 3.0, 2.2))
    });
    // Rounded crown cranium.
    add_ellipsoid(
        &mut head,
        Vec3::new(0.0, 0.160, 0.058),
        Vec3::new(0.044, 0.044, 0.054),
        Quat::IDENTITY,
        6,
        10,
        |p, n| {
            let cheek = Vec3::new(p.x.abs(), p.y, p.z).distance(Vec3::new(0.039, 0.163, 0.082));
            neck_col.lerp(comb_col, smoothstep(0.043, 0.014, cheek) * 0.81)
                * (0.82 + 0.20 * n.y.max(0.0))
        },
    );
    head.surface = Surface::Skin;
    // Curved two-part beak (upper ridge + slightly tucked lower mandible).
    tube_along(
        &mut head,
        &[
            Vec3::new(0.0, 0.152, 0.098),
            Vec3::new(0.0, 0.146, 0.132),
            Vec3::new(0.0, 0.136, 0.162),
        ],
        &[(0.020, 0.017), (0.013, 0.011), (0.004, 0.004)],
        7,
        false,
        true,
        |_, n, u| beak_col * (0.84 + 0.18 * n.y.max(0.0) - 0.10 * u),
    );
    let lower = head.start();
    tube_along(
        &mut head,
        &[Vec3::new(0.0, 0.138, 0.098), Vec3::new(0.0, 0.134, 0.138)],
        &[(0.014, 0.009), (0.005, 0.004)],
        5,
        false,
        true,
        |_, _, _| beak_col * 0.72,
    );

    head.weight(lower, |p| 4. + (p.z - 0.097).max(0.) * 0.55);

    // A connected, serrated comb, with a single lower edge.
    let teeth = if is_rooster { 6 } else { 4 };
    let crest = if is_rooster { 0.058 } else { 0.026 };
    let comb: Vec<_> = (0..=teeth * 2)
        .map(|i| {
            let t = i as f32 / (teeth * 2) as f32;
            let edge = (PI * t).sin().max(0.);
            let h = crest * (0.43 + 0.56 * edge) * if i % 2 == 1 { 1. } else { 0.61 };
            Ring::new(
                Vec3::new(0., 0.186 + h * 0.45, -0.017 + 0.119 * t),
                0.006 + 0.003 * edge,
                h * 0.64,
            )
        })
        .collect();
    loft_smooth(&mut head, &comb, 8, 1, true, true, |p, n, _| {
        comb_col * (0.51 + 0.21 * n.y + 0.19 * mottle(p * 7., 2.))
    });
    // Twin wattles beneath the beak.
    let wattle_h = if is_rooster { 0.036 } else { 0.017 };
    for side in [-1.0_f32, 1.0_f32] {
        add_ellipsoid(
            &mut head,
            Vec3::new(side * 0.013, 0.118 - wattle_h * 0.35, 0.104),
            Vec3::new(0.010, wattle_h, 0.015),
            Quat::IDENTITY,
            4,
            6,
            |_, n| comb_col * (0.72 + 0.25 * n.z.max(0.0)),
        );
        // Pale oval earlobes.
        add_ellipsoid(
            &mut head,
            Vec3::new(side * 0.042, 0.145, 0.052),
            Vec3::new(0.008, 0.015, 0.012),
            Quat::IDENTITY,
            4,
            6,
            |_, _| earl_col,
        );
        // Eyes with amber-orange iris.
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.039, 0.165, 0.082),
            0.013,
            side,
            srgb(0xC9761A),
            srgb(0x3B1D14),
            false,
        );
    }

    // Scaled legs with 3 forward toes, 1 rear hallux, and rooster heel spurs.
    let make_leg = |side: f32| -> Mesh {
        let mut lb = Batch::new(Surface::Skin);
        let h = 0.21;
        let pts = [
            Vec3::new(0.0, 0.02, 0.0),
            Vec3::new(0.0, -h * 0.48, -0.022),
            Vec3::new(0.0, -h + 0.012, 0.0),
        ];
        let rads = [(0.021, 0.022), (0.014, 0.015), (0.013, 0.014)];
        tube_along(&mut lb, &pts, &rads, 7, true, true, |p, n, _| {
            let scale_band = 0.88 + 0.12 * (p.y * 140.0).sin().abs();
            leg_col * (0.78 + 0.22 * n.z.max(0.0)) * scale_band
        });
        if is_rooster {
            tube_along(
                &mut lb,
                &[
                    Vec3::new(0.0, -h * 0.72, -0.008),
                    Vec3::new(-side * 0.012, -h * 0.68, -0.044),
                ],
                &[(0.007, 0.007), (0.002, 0.002)],
                5,
                false,
                true,
                |_, _, u| srgb(0xDFD0A8) * (0.85 + 0.15 * u),
            );
        }
        // 3 forward toes + claws.
        for ang in [-0.46_f32, 0.0, 0.46] {
            let dir = Vec3::new(ang.sin(), 0.0, ang.cos());
            tube_along(
                &mut lb,
                &[
                    Vec3::new(0.0, -h + 0.009, 0.005),
                    Vec3::new(dir.x * 0.068, -h + 0.008, dir.z * 0.072),
                    Vec3::new(dir.x * 0.088, -h + 0.003, dir.z * 0.092),
                ],
                &[(0.009, 0.008), (0.006, 0.006), (0.0025, 0.0025)],
                5,
                false,
                true,
                |_, _, u| {
                    if u > 0.85 {
                        srgb(0x4A3A28)
                    } else {
                        leg_col * 0.92
                    }
                },
            );
        }
        // Rear hallux toe.
        tube_along(
            &mut lb,
            &[
                Vec3::new(0.0, -h + 0.013, -0.008),
                Vec3::new(0.0, -h + 0.006, -0.048),
            ],
            &[(0.007, 0.006), (0.0025, 0.0025)],
            5,
            false,
            true,
            |_, _, _| leg_col * 0.85,
        );
        lb.limb(h, 2)
    };

    // Tail: rooster gets 9 arched sickle feathers; hens get layered fan feathers.
    let mut tail = Batch::new(Surface::Feather);
    if is_rooster {
        for i in 0..13 {
            let t = i as f32 / 6. - 1.;
            let len = 0.403 - 0.112 * t.abs();
            let a = t.abs();
            let span = Vec3::new(t * 0.17, 1.04 - a * 0.29, -0.39) * len;
            let curve = Vec3::new(t * 0.018, -0.186 - 0.176 * a, -0.19 + 0.086 * a);
            let lateral = Vec3::new(-0.67 * t, -1., -0.58) * (0.012 + 0.016 * a);
            let shade = tail_col.lerp(srgb(0x276451), 0.21 + 0.32 * mottle(span, 2. * t));
            vane(
                &mut tail,
                Vec3::new(t * 0.039, -a * 0.018, 0.026),
                span,
                curve,
                lateral,
                [tail_col, shade],
                true,
            );
        }
    } else {
        for i in 0..7 {
            let spread = (i as f32 - 3.0) / 3.0;
            let dir = Vec3::new(spread * 0.34, 0.56 - spread.abs() * 0.12, -0.82);
            let arch = Vec3::new(0.0, -0.035, -0.025);
            add_feather(
                &mut tail,
                Vec3::ZERO,
                dir,
                arch,
                0.17,
                0.026,
                tail_col,
                wing_col,
            );
        }
    }

    // Layered folded wings with primary flight feathers.
    let make_wing = |side: f32| -> Mesh {
        let mut wb = Batch::new(Surface::Feather);
        add_ellipsoid(
            &mut wb,
            Vec3::new(side * 0.011, -0.018, -0.069),
            Vec3::new(0.032, 0.083, 0.132),
            Quat::from_rotation_x(-0.20),
            6,
            10,
            |_, n| wing_col * (0.75 + 0.19 * n.y),
        );
        for layer in 0..3 {
            let k = layer as f32;
            for i in 0..9 {
                let t = i as f32 / 8.;
                let arc = (PI * t).sin();
                let x = side * (0.008 + 0.015 * arc + 0.004 * k);
                let root = Vec3::new(
                    x,
                    -0.078 + 0.097 * t + 0.010 * k,
                    -0.079 + 0.052 * k + 0.024 * t,
                );
                let span = Vec3::new(
                    side * 0.066,
                    -0.054 + 0.021 * t,
                    -0.176 + 0.054 * t + 0.034 * k + 0.009 * arc,
                );
                let bend = Vec3::new(-side * 0.070, -0.004, 0.012 * t);
                let shade = wing_col.lerp(
                    tail_col,
                    if is_rooster {
                        0.95 - k * 0.435
                    } else {
                        0.44 - k * 0.14
                    },
                );
                let tip = shade.lerp(wing_col, 0.14 + 0.19 * mottle(root * 3., 4.));
                vane(
                    &mut wb,
                    root,
                    span,
                    bend,
                    -Vec3::Y * side * 0.018,
                    [shade, tip],
                    false,
                );
            }
        }
        wb.mesh()
    };

    RawSpeciesMeshes {
        body: body.torso(0.017, 32),
        head: head.mesh(),
        jaw: None,
        legs: [make_leg(-1.0), make_leg(1.0)],
        tail: tail.mesh(),
        wings: Some([make_wing(-1.0), make_wing(1.0)]),
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.355, -0.22),
            leg_pivots: vec![
                Vec3::new(-0.078, 0.21, -0.01),
                Vec3::new(0.078, 0.21, -0.01),
            ],
            wing_pivots: Some([Vec3::new(-0.125, 0.34, 0.06), Vec3::new(0.125, 0.34, 0.06)]),
            leg_swing: 0.65,
            gait_freq: 7.5,
            shadow_always: false,
        },
    }
}

fn build_dog(variant: u8) -> RawSpeciesMeshes {
    let (coat, belly, ear_col, nose_col, leg_col) = match variant {
        0 => (
            srgb(0xB38048),
            srgb(0xE8CCA0),
            srgb(0x8D5A2A),
            srgb(0x1D1917),
            srgb(0xC28A48),
        ),
        1 => (
            srgb(0x36312E),
            srgb(0xB47F4C),
            srgb(0x211D1B),
            srgb(0x12100F),
            srgb(0xA67342),
        ),
        _ => (
            srgb(0xB65C32),
            srgb(0xDFC49C),
            srgb(0x743318),
            srgb(0x1A1514),
            srgb(0xAA522C),
        ),
    };

    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.455, -0.37), 0.078, 0.088, 0.08, 0.018, 0.0),
        Ring::shaped(
            Vec3::new(0.0, 0.457, -0.26),
            0.132,
            0.145,
            0.10,
            0.016,
            0.025,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.469, -0.05),
            0.127,
            0.141,
            0.08,
            0.012,
            0.045,
        ), // athletic waist tuck
        Ring::shaped(
            Vec3::new(0.0, 0.449, 0.145),
            0.152,
            0.18,
            0.12,
            0.020,
            0.022,
        ), // deep chest
        Ring::shaped(
            Vec3::new(0.0, 0.490, 0.34),
            0.136,
            0.158,
            0.10,
            0.026,
            0.012,
        ), // broad shoulders
        Ring::shaped(Vec3::new(0.0, 0.550, 0.43), 0.095, 0.106, 0.05, 0.014, 0.0),
    ];
    loft_smooth(&mut body, &rings, 18, 2, true, true, |p, n, u| {
        let throat = smoothstep(0.59, 0.92, u) * smoothstep(0.25, -0.08, n.y);
        let bib = smoothstep(-0.12, -0.59, n.y).max(throat);
        let saddle = if variant == 1 {
            smoothstep(0.14, 0.5, n.y) * smoothstep(0.1, 0.24, u) * smoothstep(0.79, 0.6, u)
        } else {
            0.
        };
        let base = (coat * (1. - 0.41 * saddle)).lerp(belly, bib);
        let fur = 0.80 + 0.20 * n.y.max(-0.4) * 0.5 + 0.10 * mottle(p, 2.7);
        base * fur.clamp(0.58, 1.12)
    });

    // Neck + sculpted canine head with defined stop, muzzle, lower jaw & cupped ears.
    let head_pivot = Vec3::new(0.0, 0.573, 0.368);
    let mut head = Batch::new(Surface::Face);
    let nrings = [
        Ring::new(Vec3::new(0., -0.018, -0.063), 0.128, 0.126),
        Ring::new(Vec3::new(0., 0.034, 0.012), 0.111, 0.129),
        Ring::new(Vec3::new(0., 0.102, 0.076), 0.094, 0.112),
        Ring::new(Vec3::new(0., 0.152, 0.138), 0.109, 0.119),
        Ring::new(Vec3::new(0., 0.156, 0.193), 0.101, 0.100),
        Ring::new(Vec3::new(0., 0.142, 0.232), 0.081, 0.072),
        Ring::new(Vec3::new(0., 0.132, 0.258), 0.064, 0.045),
        Ring::new(Vec3::new(0., 0.127, 0.308), 0.055, 0.039),
        Ring::new(Vec3::new(0., 0.124, 0.347), 0.043, 0.031),
    ];
    loft_smooth(&mut head, &nrings, 16, 2, true, true, |p, n, _| {
        let mut col = coat.lerp(belly, smoothstep(0.32, 0.72, -n.y));
        if p.z > 0.235 {
            let dark = if variant == 1 { nose_col } else { ear_col };
            col = col.lerp(dark, 0.54 * smoothstep(0.215, 0.34, p.z));
            if p.y < 0.106 {
                col = col.lerp(nose_col, 0.7);
            }
        }
        let orbit = Vec3::new(p.x.abs(), p.y, p.z).distance(Vec3::new(0.061, 0.168, 0.245));
        col.lerp(nose_col, smoothstep(0.052, 0.017, orbit) * 0.90)
            * (0.7 + 0.17 * n.y + 0.12 * mottle(p * 2., 1.3))
    });
    let jaw = animals::jaw(belly);
    animals::nose(&mut head, Vec3::new(0., 0.133, 0.354), 0.036, nose_col);
    for side in [-1., 1.] {
        if variant == 0 {
            let start = head.start();
            let ear = [
                Vec3::new(side * 0.066, 0.219, 0.145),
                Vec3::new(side * 0.098, 0.201, 0.125),
                Vec3::new(side * 0.111, 0.144, 0.106),
                Vec3::new(side * 0.113, 0.093, 0.084),
                Vec3::new(side * 0.107, 0.066, 0.097),
            ];
            tube_along(
                &mut head,
                &ear,
                &[
                    (0.047, 0.024),
                    (0.060, 0.024),
                    (0.061, 0.020),
                    (0.046, 0.017),
                    (0.019, 0.014),
                ],
                10,
                true,
                true,
                |p, n, t| {
                    ear_col.lerp(coat, (1. - t) * 0.42) * (0.69 + 0.19 * mottle(p, 3.) + 0.09 * n.y)
                },
            );
            head.weight(start, |p| 1. + (0.219 - p.y).max(0.));
            for i in 0..10 {
                let t = i as f32 / 9.;
                lock(
                    &mut head,
                    Vec3::new(side * 0.115, 0.159 - 0.025 * t, 0.061 + 0.098 * t),
                    Vec3::new(side * 0.008, -0.087 - 0.036 * (t * PI).sin(), -0.041),
                    Vec3::X * side,
                    0.013,
                    ear_col,
                    t,
                );
            }
        } else {
            sculpt_ear(
                &mut head,
                Vec3::new(side * 0.066, 0.202, 0.13),
                Vec3::new(side * 0.36, 0.95, 0.08),
                0.117,
                0.059,
                0.021,
                ear_col,
                srgb(0x956653),
                None,
            );
        }
        let center = Vec3::new(side * 0.061, 0.166, 0.243);
        eye(
            &mut head,
            center,
            0.017,
            Vec3::new(side * 0.54, 0.08, 0.84).normalize(),
            srgb(0x633619),
            srgb(0x180e0c),
            Pupil::Round,
        );
    }

    // Feathered curved dog tail.
    let mut tail = Batch::default();
    let t_pts: [Vec3; 14] = std::array::from_fn(|i| {
        let t = i as f32 / 13.;
        Vec3::new(
            t * t * 0.032,
            0.106 * t * t - 0.10 * (PI * t).sin(),
            -0.443 * t,
        )
    });
    let t_rad: [_; 14] = std::array::from_fn(|i| {
        let t = i as f32 / 13.;
        let r = 0.032 + 0.006 * (t * PI).sin() - 0.026 * t.powi(3);
        (r, r * 1.31)
    });
    tube_along(&mut tail, &t_pts, &t_rad, 8, true, true, |_, n, u| {
        coat.lerp(belly, u * 0.28) * (0.78 + 0.22 * n.y.max(-0.2))
    });

    // The plume follows the local tangent of the tail. As it turns
    // upwards the fringes stay swept towards its tip.
    for (i, &p) in t_pts.iter().take(12).enumerate() {
        let along = (t_pts[i + 1] - p).normalize();
        let down = along.cross(Vec3::X);
        for side in [-1., 1.] {
            let n = (down + Vec3::X * side * 0.48).normalize();
            let seed = mottle(p, i as f32 * 4.3 + side);
            let r = t_rad[i].0;
            bristles(
                &mut tail,
                p + n * r * 0.83,
                (along * (2.2 + seed) + down * 0.77) * r,
                n,
                r * 0.26,
                coat.lerp(belly, 0.25 + 0.13 * seed),
                seed,
            );
        }
    }

    let fore = || {
        make_anatomical_leg(
            0.43,
            0.066,
            0.04,
            0.031,
            0.039,
            0.006,
            FootStyle::Paw,
            coat,
            leg_col,
            nose_col,
            true,
        )
    };
    let hind = || {
        make_anatomical_leg(
            0.43,
            0.078,
            0.046,
            0.031,
            0.071,
            -0.069,
            FootStyle::Paw,
            coat,
            leg_col,
            nose_col,
            false,
        )
    };
    RawSpeciesMeshes {
        body: body.torso(0.024, 48),
        head: head.mesh(),
        jaw: Some(jaw),
        legs: [fore(), hind()],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.49, -0.39),
            leg_pivots: vec![
                Vec3::new(-0.073, 0.43, 0.246),
                Vec3::new(0.073, 0.43, 0.246),
                Vec3::new(-0.075, 0.43, -0.244),
                Vec3::new(0.075, 0.43, -0.244),
            ],
            wing_pivots: None,
            leg_swing: 0.48,
            gait_freq: 5.2,
            shadow_always: true,
        },
    }
}

fn build_boar(variant: u8) -> RawSpeciesMeshes {
    let (coat, mane_col, under_col, snout_col, hoof_col) = match variant {
        0 => (
            srgb(0x3D322C),
            srgb(0x1E1714),
            srgb(0x2B221D),
            srgb(0x6E4C46),
            srgb(0x191514),
        ),
        _ => (
            srgb(0x5B3B28),
            srgb(0x271912),
            srgb(0x3C261A),
            srgb(0x795148),
            srgb(0x1B1614),
        ),
    };
    let tusk_col = srgb(0xEFE4C8);

    // Barrel-chested muscular wild boar torso with sloped high withers.
    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.48, -0.46), 0.125, 0.145, 0.14, 0.025, 0.0),
        Ring::shaped(
            Vec3::new(0.0, 0.50, -0.28),
            0.195,
            0.220,
            0.18,
            0.032,
            0.015,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.515, -0.04),
            0.222,
            0.242,
            0.20,
            0.040,
            0.015,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.556, 0.22),
            0.242,
            0.278,
            0.20,
            0.056,
            0.010,
        ),
        Ring::shaped(Vec3::new(0.0, 0.550, 0.44), 0.198, 0.236, 0.16, 0.044, 0.0),
    ];
    loft_smooth(&mut body, &rings, 18, 2, true, true, |p, n, _| {
        let col = if n.y > 0.62 {
            mane_col
        } else if n.y < -0.35 {
            under_col
        } else {
            coat
        };
        let bristle = 0.86 + 0.14 * ((p.z * 38.0 + p.y * 22.0).sin() * 0.5 + 0.5);
        let mud = if p.y < 0.36 { 0.84 } else { 1.0 };
        col * (0.76 + 0.24 * n.y.max(-0.4) * 0.5 + 0.12 * mottle(p, 5.1)) * bristle * mud
    });
    // Short bristles following the crest, swept toward the rump.
    for i in 0..84 {
        let t = i as f32 / 83.;
        let z = -0.25 + t * 0.63;
        let x = 0.064 * (i as f32 * 2.4).cos();
        let p = Vec3::new(
            x,
            0.734 + 0.101 * t + 0.053 * (t * PI).sin() - x.abs() * 0.22,
            z,
        );
        let j = mottle(p, 12. * t);
        bristles(
            &mut body,
            p,
            Vec3::new(x * 0.21, 0.023 + 0.026 * j, -0.089),
            Vec3::new(x * 14., 0.68, 0.3),
            0.004,
            mane_col.lerp(coat, j * 0.45),
            j,
        );
    }

    // Wedge-shaped boar skull with broad jaw, flat snout disc, nostrils & double tusks.
    let head_pivot = Vec3::new(0.0, 0.512, 0.414);
    let mut head = Batch::new(Surface::Face);
    let hrings = [
        Ring::shaped(Vec3::new(0.0, 0.01, -0.02), 0.175, 0.195, 0.16, 0.030, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.00, 0.14), 0.148, 0.160, 0.18, 0.025, 0.0),
        Ring::shaped(Vec3::new(0.0, -0.058, 0.28), 0.101, 0.107, 0.14, 0.015, 0.0),
        Ring::shaped(Vec3::new(0.0, -0.095, 0.41), 0.064, 0.062, 0.10, 0.0, 0.0),
    ];
    loft_smooth(&mut head, &hrings, 12, 2, true, true, |p, n, u| {
        let orbit = (Vec3::new(p.x.abs(), p.y, p.z) - Vec3::new(0.122, 0.046, 0.184)).length();
        let base = coat
            .lerp(snout_col, smoothstep(0.76, 0.94, u))
            .lerp(hoof_col, smoothstep(0.081, 0.020, orbit) * 0.79);
        base * (0.78 + 0.22 * n.y.max(-0.4) + 0.10 * mottle(p, 7.3))
    });
    mandible(&mut head, 0.16, -0.13, 0.032, 0.08);
    // Flattened cartilaginous rooting snout disc with dual dark nostrils.
    add_ellipsoid(
        &mut head,
        Vec3::new(0.0, -0.095, 0.432),
        Vec3::new(0.062, 0.054, 0.024),
        Quat::IDENTITY,
        6,
        10,
        |p, n| {
            let hole =
                ((p.x.abs() - 0.022).abs() < 0.013) && (p.y + 0.092).abs() < 0.016 && n.z > 0.55;
            if hole {
                Vec3::splat(0.012)
            } else {
                snout_col * (0.82 + 0.22 * n.z.max(0.0))
            }
        },
    );
    // Double curved tusks (prominent lower canines + smaller upper whetters).
    for side in [-1.0_f32, 1.0_f32] {
        tube_along(
            &mut head,
            &[
                Vec3::new(side * 0.062, -0.105, 0.305),
                Vec3::new(side * 0.125, -0.082, 0.345),
                Vec3::new(side * 0.135, 0.008, 0.365),
                Vec3::new(side * 0.118, 0.055, 0.352),
            ],
            &[
                (0.018, 0.018),
                (0.015, 0.015),
                (0.009, 0.009),
                (0.003, 0.003),
            ],
            7,
            false,
            true,
            |_, n, u| tusk_col * (0.78 + 0.24 * u + 0.10 * n.y.max(0.0)),
        );
        tube_along(
            &mut head,
            &[
                Vec3::new(side * 0.068, -0.072, 0.295),
                Vec3::new(side * 0.108, -0.052, 0.320),
            ],
            &[(0.012, 0.012), (0.004, 0.004)],
            5,
            false,
            true,
            |_, _, _| tusk_col * 0.88,
        );
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.122, 0.112, 0.082),
            Vec3::new(side * 0.56, 0.80, 0.14),
            0.164,
            0.076,
            0.022,
            mane_col,
            srgb(0x6D4A42),
            None,
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.122, 0.046, 0.184),
            0.016,
            side,
            srgb(0x4A2616),
            srgb(0x161210),
            false,
        );
    }

    // Tufted boar tail.
    let mut tail = Batch::default();
    tube_along(
        &mut tail,
        &[
            Vec3::ZERO,
            Vec3::new(0.0, -0.09, -0.08),
            Vec3::new(0.0, -0.22, -0.10),
            Vec3::new(0.0, -0.28, -0.08),
        ],
        &[
            (0.022, 0.022),
            (0.016, 0.016),
            (0.014, 0.014),
            (0.032, 0.030),
        ],
        7,
        true,
        true,
        |_, _, u| if u > 0.72 { mane_col } else { coat * 0.9 },
    );

    let front = make_anatomical_leg(
        0.41,
        0.078,
        0.052,
        0.036,
        0.030,
        0.008,
        FootStyle::ClovenHoof,
        coat,
        under_col,
        hoof_col,
        true,
    );
    let back = make_anatomical_leg(
        0.41,
        0.090,
        0.056,
        0.036,
        0.052,
        -0.058,
        FootStyle::ClovenHoof,
        coat,
        under_col,
        hoof_col,
        false,
    );

    RawSpeciesMeshes {
        body: body.torso(0.021, 40),
        head: head.mesh(),
        jaw: None,
        legs: [front, back],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.56, -0.45),
            leg_pivots: vec![
                Vec3::new(-0.150, 0.41, 0.25),
                Vec3::new(0.150, 0.41, 0.25),
                Vec3::new(-0.145, 0.41, -0.26),
                Vec3::new(0.145, 0.41, -0.26),
            ],
            wing_pivots: None,
            leg_swing: 0.44,
            gait_freq: 5.0,
            shadow_always: true,
        },
    }
}

fn build_big_cat(variant: u8, lion: bool) -> RawSpeciesMeshes {
    let (coat, belly, stripe_col, nose_col) = if lion {
        (
            srgb(0xA97D4A),
            srgb(0xDAC294),
            srgb(0x38231A),
            srgb(0x412b24),
        )
    } else {
        match variant {
            0 => (
                srgb(0xBB6327),
                srgb(0xF0E6D2),
                srgb(0x14100D),
                srgb(0x8A4640),
            ),
            _ => (
                srgb(0xBA5B1A),
                srgb(0xE8DEC8),
                srgb(0x120E0B),
                srgb(0xB45852),
            ),
        }
    };

    // Powerful sinuous big-cat torso with broad muscular shoulders and tucked flanks.
    let mut body = Batch::new(if lion { Surface::Fur } else { Surface::Tiger });
    let rings = [
        Ring::new(Vec3::new(0., 0.671, -0.766), 0.109, 0.148),
        Ring::shaped(
            Vec3::new(0., 0.687, -0.613),
            0.205,
            0.235,
            0.12,
            0.013,
            0.008,
        ),
        Ring::shaped(
            Vec3::new(0., 0.673, -0.41),
            0.201,
            0.222,
            0.11,
            0.017,
            0.022,
        ),
        Ring::shaped(
            Vec3::new(0., 0.681, -0.188),
            0.184,
            0.233,
            0.08,
            0.012,
            0.045,
        ),
        Ring::shaped(Vec3::new(0., 0.659, 0.06), 0.215, 0.254, 0.1, 0.015, 0.026),
        Ring::shaped(
            Vec3::new(0., 0.661, 0.32),
            0.239,
            0.289,
            0.085,
            0.026,
            0.008,
        ),
        Ring::shaped(
            Vec3::new(0., 0.696, 0.497),
            0.222,
            0.249,
            0.125,
            0.043,
            0.006,
        ),
        Ring::new(Vec3::new(0., 0.756, 0.66), 0.192, 0.213),
        Ring::new(Vec3::new(0., 0.807, 0.758), 0.161, 0.18),
    ];
    loft_smooth(&mut body, &rings, 18, 2, true, true, |p, n, _| {
        let col = coat.lerp(belly, smoothstep(0.37, 0.76, -n.y));
        col * (0.66 + 0.11 * n.y + 0.18 * mottle(p, 3.3))
    });
    let head_pivot = Vec3::new(0., if lion { 0.846 } else { 0.811 }, 0.661);
    let mut head = Batch::new(if lion { Surface::Face } else { Surface::Tabby });
    let ink = srgb(0x201914);
    animals::skull(&mut head, lion, coat, belly, nose_col);
    head.surface = Surface::Fur;
    if lion && variant == 0 {
        animals::mane(&mut head, &mut body, head_pivot);
    }
    let chin = srgb(0xe3d4ba);
    for side in [-1., 1.] {
        animals::round_ear(
            &mut head,
            side,
            Vec3::new(0.165 * side, 0.16, 0.142),
            coat,
            stripe_col,
            if lion { stripe_col } else { chin },
        );
        let orbit = Vec3::new(side * 0.085, 0.054, 0.317);
        let out = Vec3::new(side * 0.31, 0.04, 0.95).normalize();
        eye(
            &mut head,
            orbit,
            0.023,
            out,
            srgb(0xb88230),
            ink,
            Pupil::Round,
        );
        let p = head.on_face(Vec3::new(side * 0.067, -0.084, 0.395), Vec3::Z, 0.05);
        animals::whiskers(
            &mut head,
            side,
            Vec3::new(0.067, -0.084, p.z - 0.004),
            0.116,
        );
    }
    animals::cat_nose(&mut head, nose_col);

    // Long thick ringed tail.
    let mut tail = Batch::default();
    let t_pts: [Vec3; 21] = std::array::from_fn(|i| {
        let t = i as f32 / 20.;
        Vec3::new(t * t * 0.14, -0.37 * (t * 2.45).sin(), -0.82 * t)
    });
    let t_rad: [_; 21] = std::array::from_fn(|i| {
        let r = 0.048 - i as f32 * 0.001;
        (r, r)
    });
    tube_along(&mut tail, &t_pts, &t_rad, 9, true, true, |_, n, u| {
        let ringed = ((u * 26.0).sin()) > 0.22 || u > 0.84;
        if ringed && !lion {
            stripe_col
        } else if n.y < -0.3 {
            belly
        } else {
            coat
        }
    });

    if lion {
        tube_along(
            &mut tail,
            &[
                t_pts[20],
                Vec3::new(0.158, -0.19, -0.875),
                Vec3::new(0.19, -0.12, -0.96),
            ],
            &[(0.034, 0.034), (0.048, 0.046), (0.003, 0.003)],
            9,
            false,
            true,
            |_, _, u| stripe_col * (0.7 + u * 0.4),
        );
    }
    let front = make_anatomical_leg(
        0.64,
        0.114,
        0.075,
        0.059,
        0.042,
        0.015,
        if lion {
            FootStyle::Paw
        } else {
            FootStyle::Striped
        },
        coat,
        if lion { coat } else { coat.lerp(belly, 0.34) },
        stripe_col,
        true,
    );
    let back = make_anatomical_leg(
        0.64,
        0.132,
        0.080,
        0.058,
        0.088,
        -0.095,
        if lion {
            FootStyle::Paw
        } else {
            FootStyle::Striped
        },
        coat,
        if lion { coat } else { coat.lerp(belly, 0.34) },
        stripe_col,
        false,
    );

    RawSpeciesMeshes {
        body: body.torso(0.017, if lion && variant == 0 { 0 } else { 32 }),
        head: head.mesh(),
        jaw: None,
        legs: [front, back],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.72, -0.76),
            leg_pivots: vec![
                Vec3::new(-0.122, 0.64, 0.42),
                Vec3::new(0.122, 0.64, 0.42),
                Vec3::new(-0.111, 0.64, -0.50),
                Vec3::new(0.111, 0.64, -0.50),
            ],
            wing_pivots: None,
            leg_swing: 0.42,
            gait_freq: 4.1,
            shadow_always: true,
        },
    }
}

fn build_deer(variant: u8) -> RawSpeciesMeshes {
    let has_antlers = variant == 0;
    let coat = if has_antlers {
        srgb(0x9A6638)
    } else {
        srgb(0xB4804E)
    };
    let belly = srgb(0xEAE0CA);
    let nose_col = srgb(0x1C1714);
    let antler_col = srgb(0xA3957F);

    // Graceful slender deer torso with pale rump patch.
    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.85, -0.49), 0.086, 0.119, 0.08, 0.015, 0.0),
        Ring::shaped(
            Vec3::new(0.0, 0.861, -0.338),
            0.175,
            0.201,
            0.10,
            0.020,
            0.022,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.845, -0.05),
            0.166,
            0.197,
            0.08,
            0.012,
            0.048,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.86, 0.248),
            0.185,
            0.232,
            0.10,
            0.028,
            0.018,
        ),
        Ring::shaped(Vec3::new(0.0, 0.892, 0.443), 0.139, 0.196, 0.08, 0.022, 0.0),
    ];
    loft_smooth(&mut body, &rings, 18, 2, true, true, |p, n, u| {
        let rump = smoothstep(0.22, 0.07, u) * smoothstep(-0.29, -0.68, n.z);
        let col = coat.lerp(belly, smoothstep(-0.22, -0.65, n.y).max(rump));
        col * (0.78 + 0.22 * n.y.max(-0.4) * 0.5 + 0.08 * mottle(p, 4.2))
    });

    // Long slender arched neck + narrow sculpted head + cupped ears + multi-tine antlers.
    let head_pivot = Vec3::new(0.0, 0.948, 0.383);
    let mut head = Batch::new(Surface::Face);
    let nrings = [
        Ring::new(Vec3::new(0., -0.019, -0.078), 0.153, 0.189),
        Ring::new(Vec3::new(0., 0.053, 0.006), 0.128, 0.164),
        Ring::new(Vec3::new(0., 0.182, 0.066), 0.093, 0.132),
        Ring::new(Vec3::new(0., 0.294, 0.117), 0.079, 0.097),
        Ring::new(Vec3::new(0., 0.359, 0.153), 0.083, 0.095),
        Ring::new(Vec3::new(0., 0.387, 0.204), 0.088, 0.096),
        Ring::new(Vec3::new(0., 0.378, 0.255), 0.079, 0.084),
        Ring::new(Vec3::new(0., 0.357, 0.302), 0.058, 0.065),
        Ring::new(Vec3::new(0., 0.323, 0.379), 0.049, 0.056),
        Ring::new(Vec3::new(0., 0.304, 0.431), 0.042, 0.036),
    ];
    loft_smooth(&mut head, &nrings, 16, 2, true, true, |p, n, _| {
        let orbit = (Vec3::new(p.x.abs(), p.y, p.z) - Vec3::new(0.077, 0.396, 0.247)).length();
        let mask = smoothstep(0.068, 0.036, orbit);
        let jaw = smoothstep(0.48, 0.88, -n.y) * smoothstep(0.03, 0.23, p.z);
        let col = coat
            .lerp(belly, 0.38 * mask + 0.91 * jaw)
            .lerp(nose_col, smoothstep(0.037, 0.016, orbit));
        col * (0.75 + 0.15 * n.y + 0.15 * mottle(p * 2., 1.7))
    });
    mandible(&mut head, 0.24, 0.30, 0.035, 0.075);
    animals::nose(&mut head, Vec3::new(0., 0.312, 0.439), 0.041, nose_col);
    for side in [-1., 1.] {
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.062, 0.419, 0.159),
            Vec3::new(side * 0.88, 0.47, -0.37),
            0.174,
            0.062,
            0.016,
            coat,
            belly,
            None,
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.079, 0.396, 0.248),
            0.019,
            side,
            srgb(0x402c23),
            srgb(0x191111),
            false,
        );
        let line = [
            Vec3::new(0., 0.285, 0.454),
            Vec3::new(0.033 * side, 0.284, 0.428),
            Vec3::new(0.042 * side, 0.298, 0.377),
        ];
        tube_along(
            &mut head,
            &line,
            &[(0.003, 0.003), (0.0025, 0.0025), (0.001, 0.001)],
            4,
            false,
            false,
            |_, _, _| nose_col,
        );
        if has_antlers {
            let beam = [
                Vec3::new(side * 0.052, 0.465, 0.195),
                Vec3::new(side * 0.140, 0.60, 0.165),
                Vec3::new(side * 0.255, 0.74, 0.125),
                Vec3::new(side * 0.320, 0.87, 0.175),
                Vec3::new(side * 0.295, 0.96, 0.220),
            ];
            let brads = [
                (0.022, 0.022),
                (0.018, 0.018),
                (0.014, 0.014),
                (0.009, 0.009),
                (0.004, 0.004),
            ];
            tube_along(&mut head, &beam, &brads, 7, false, true, |_, _, u| {
                antler_col * (0.78 + 0.24 * u)
            });
            // Brow tine
            tube_along(
                &mut head,
                &[
                    Vec3::new(side * 0.095, 0.54, 0.182),
                    Vec3::new(side * 0.145, 0.62, 0.310),
                ],
                &[(0.013, 0.013), (0.004, 0.004)],
                6,
                false,
                true,
                |_, _, u| antler_col * (0.82 + 0.18 * u),
            );
            // Mid tine
            tube_along(
                &mut head,
                &[
                    Vec3::new(side * 0.205, 0.68, 0.145),
                    Vec3::new(side * 0.235, 0.80, 0.275),
                ],
                &[(0.011, 0.011), (0.004, 0.004)],
                6,
                false,
                true,
                |_, _, u| antler_col * (0.85 + 0.15 * u),
            );
            // Upper royal tine
            tube_along(
                &mut head,
                &[
                    Vec3::new(side * 0.285, 0.80, 0.150),
                    Vec3::new(side * 0.385, 0.89, 0.105),
                ],
                &[(0.010, 0.010), (0.004, 0.004)],
                5,
                false,
                true,
                |_, _, u| antler_col * (0.85 + 0.15 * u),
            );
        }
    }

    let mut tail = Batch::default();
    tube_along(
        &mut tail,
        &[
            Vec3::ZERO,
            Vec3::new(0.0, -0.06, -0.09),
            Vec3::new(0.0, -0.15, -0.11),
        ],
        &[(0.044, 0.042), (0.036, 0.030), (0.014, 0.014)],
        7,
        true,
        true,
        |_, n, _| if n.z > 0.2 || n.y < 0.0 { belly } else { coat },
    );

    let front = make_anatomical_leg(
        0.82,
        0.068,
        0.038,
        0.028,
        0.032,
        0.010,
        FootStyle::ClovenHoof,
        coat,
        coat,
        nose_col,
        true,
    );
    let back = make_anatomical_leg(
        0.82,
        0.088,
        0.042,
        0.028,
        0.072,
        -0.086,
        FootStyle::ClovenHoof,
        coat,
        coat,
        nose_col,
        false,
    );

    RawSpeciesMeshes {
        body: body.torso(0.016, 30),
        head: head.mesh(),
        jaw: None,
        legs: [front, back],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.88, -0.48),
            leg_pivots: vec![
                Vec3::new(-0.092, 0.82, 0.284),
                Vec3::new(0.092, 0.82, 0.284),
                Vec3::new(-0.091, 0.82, -0.316),
                Vec3::new(0.091, 0.82, -0.316),
            ],
            wing_pivots: None,
            leg_swing: 0.48,
            gait_freq: 4.5,
            shadow_always: true,
        },
    }
}

fn build_goat(variant: u8) -> RawSpeciesMeshes {
    let (coat, patch, horn_col, hoof_col) = match variant {
        0 => (
            srgb(0xCFC6B3),
            srgb(0xD5C7AE),
            srgb(0x706452),
            srgb(0x282320),
        ),
        1 => (
            srgb(0x6D5B4E),
            srgb(0x43352B),
            srgb(0x5A4F42),
            srgb(0x211C19),
        ),
        _ => (
            srgb(0xE8E2D6),
            srgb(0x36312D),
            srgb(0x675D4E),
            srgb(0x241F1C),
        ),
    };

    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.50, -0.38), 0.105, 0.120, 0.10, 0.018, 0.0),
        Ring::shaped(
            Vec3::new(0.0, 0.515, -0.22),
            0.158,
            0.172,
            0.12,
            0.022,
            0.014,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.495, -0.02),
            0.165,
            0.180,
            0.12,
            0.018,
            0.020,
        ),
        Ring::shaped(
            Vec3::new(0.0, 0.518, 0.204),
            0.158,
            0.178,
            0.10,
            0.024,
            0.016,
        ),
        Ring::shaped(Vec3::new(0.0, 0.555, 0.33), 0.120, 0.136, 0.08, 0.016, 0.0),
    ];
    loft_smooth(&mut body, &rings, 18, 2, true, true, |p, n, u| {
        let base = if variant == 2 && ((u > 0.38 && u < 0.72) || p.x > 0.08 && u < 0.25) {
            patch
        } else {
            coat
        };
        let wool = 0.88 + 0.12 * ((p.z * 32.0 + p.y * 24.0).sin() * 0.5 + 0.5);
        base * (0.78 + 0.22 * n.y.max(-0.4) * 0.5 + 0.10 * mottle(p, 6.2)) * wool
    });

    let head_pivot = Vec3::new(0.0, 0.576, 0.308);
    let mut head = Batch::new(Surface::Face);
    let nrings = [
        Ring::new(Vec3::new(0., -0.014, -0.063), 0.133, 0.158),
        Ring::new(Vec3::new(0., 0.061, 0.012), 0.098, 0.134),
        Ring::new(Vec3::new(0., 0.138, 0.061), 0.084, 0.105),
        Ring::new(Vec3::new(0., 0.19, 0.102), 0.081, 0.09),
        Ring::new(Vec3::new(0., 0.183, 0.168), 0.072, 0.081),
        Ring::new(Vec3::new(0., 0.15, 0.233), 0.059, 0.061),
        Ring::new(Vec3::new(0., 0.119, 0.294), 0.041, 0.04),
    ];
    loft_smooth(&mut head, &nrings, 16, 2, true, true, |p, n, _| {
        let shade = smoothstep(0.03, 0.115, p.z) * (0.58 + 0.35 * n.x.abs());
        let orbit = (Vec3::new(p.x.abs(), p.y, p.z) - Vec3::new(0.07, 0.192, 0.174)).length();
        coat.lerp(patch, shade)
            .lerp(hoof_col, smoothstep(0.065, 0.018, orbit) * 0.61)
            * (0.73 + 0.15 * n.y + 0.12 * mottle(p, 2.))
    });
    mandible(&mut head, 0.12, 0.12, 0.033, 0.19);
    animals::nose(&mut head, Vec3::new(0., 0.13, 0.303), 0.037, hoof_col);
    for i in 0..16 {
        let t = i as f32 / 15.;
        let a = TAU * t;
        let root = Vec3::new(0.024 * a.sin(), 0.091, 0.257 + 0.022 * a.cos());
        let j = mottle(root, 21. * a);
        lock(
            &mut head,
            root,
            Vec3::new(0.014 * a.sin(), -0.092 - 0.048 * j, -0.026 - 0.032 * j),
            Vec3::new(a.sin(), 0., a.cos()),
            0.013,
            patch.lerp(coat, 0.36 * j),
            j,
        );
    }
    for side in [-1., 1.] {
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.058, 0.211, 0.091),
            Vec3::new(side * 0.87, -0.4, -0.27),
            0.14,
            0.052,
            0.025,
            coat,
            srgb(0xAD8871),
            None,
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.071, 0.199, 0.162),
            0.0155,
            side,
            srgb(0xB38943),
            srgb(0x211C18),
            true,
        );
        let h_pts = [
            Vec3::new(side * 0.036, 0.246, 0.092),
            Vec3::new(side * 0.054, 0.331, 0.050),
            Vec3::new(side * 0.070, 0.381, -0.013),
            Vec3::new(side * 0.105, 0.435, -0.105),
            Vec3::new(side * 0.145, 0.410, -0.225),
        ];
        let h_rad = [
            (0.021, 0.026),
            (0.019, 0.022),
            (0.017, 0.020),
            (0.012, 0.014),
            (0.005, 0.006),
        ];
        tube_along(&mut head, &h_pts, &h_rad, 7, false, true, |_, _, u| {
            let ridge = 0.82 + 0.18 * (u * 38.0).sin().abs();
            horn_col * ridge
        });
    }

    let mut tail = Batch::default();
    tube_along(
        &mut tail,
        &[
            Vec3::ZERO,
            Vec3::new(0.0, 0.08, -0.06),
            Vec3::new(0.0, 0.15, -0.05),
        ],
        &[(0.032, 0.028), (0.026, 0.022), (0.012, 0.010)],
        6,
        true,
        true,
        |_, _, _| coat,
    );

    let front = make_anatomical_leg(
        0.46,
        0.058,
        0.036,
        0.028,
        0.028,
        0.008,
        FootStyle::ClovenHoof,
        coat,
        patch,
        hoof_col,
        true,
    );
    let back = make_anatomical_leg(
        0.46,
        0.070,
        0.038,
        0.028,
        0.056,
        -0.062,
        FootStyle::ClovenHoof,
        coat,
        patch,
        hoof_col,
        false,
    );

    RawSpeciesMeshes {
        body: body.torso(0.026, 52),
        head: head.mesh(),
        jaw: None,
        legs: [front, back],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.54, -0.37),
            leg_pivots: vec![
                Vec3::new(-0.096, 0.46, 0.217),
                Vec3::new(0.096, 0.46, 0.217),
                Vec3::new(-0.096, 0.46, -0.231),
                Vec3::new(0.096, 0.46, -0.231),
            ],
            wing_pivots: None,
            leg_swing: 0.44,
            gait_freq: 4.8,
            shadow_always: true,
        },
    }
}

/// Build the procedural 3D meshes and joint layout for `(species, variant)`.
pub fn build_species(species: Species, variant: u8) -> RawSpeciesMeshes {
    let v = variant % species.variant_count();
    match species {
        Species::Chicken => build_chicken(v),
        Species::Dog => build_dog(v),
        Species::Boar => build_boar(v),
        Species::Tiger | Species::Lion => build_big_cat(v, species == Species::Lion),
        Species::Cat => animals::cat(v),
        Species::Bird => animals::bird(v),
        Species::Deer => build_deer(v),
        Species::Goat => build_goat(v),
        Species::Banteng => large::banteng(v),
        Species::Bear => large::bear(v),
    }
}
