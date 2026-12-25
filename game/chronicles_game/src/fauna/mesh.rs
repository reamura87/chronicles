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
//! - Zero external assets or textures; every species shares one `StandardMaterial`
//!   using linear vertex colours with baked ambient occlusion and coat mottling.
//! - Shared CPU->GPU mesh handles per `(Species, variant)`.
//! - Local-pivot articulation (`head`, `tail`, `legs`, `wings`) for zero
//!   per-frame mesh uploads or CPU skinning.
//!
//! Conventions:
//! - Ground contact at `y = 0.0`, forward facing `+Z`, right `-X` / left `+X`.

use crate::landscape::Batch;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// All supported procedural fauna species.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Species {
    Chicken = 1,
    Dog = 2,
    Boar = 3,
    Tiger = 4,
    Deer = 5,
    Goat = 6,
}

impl Species {
    #[cfg(test)]
    pub const ALL: [Species; 6] = [
        Species::Chicken,
        Species::Dog,
        Species::Boar,
        Species::Tiger,
        Species::Deer,
        Species::Goat,
    ];

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Chicken => "Ayam",
            Self::Dog => "Anjing",
            Self::Boar => "Babi Hutan",
            Self::Tiger => "Macan",
            Self::Deer => "Rusa",
            Self::Goat => "Kambing",
        }
    }

    /// World-metre height (at `scale = 1.0`) where a character's hand rests
    /// naturally when crouching/leaning to pet the animal.
    pub fn pet_height(self) -> f32 {
        match self {
            Self::Chicken => 0.36,
            Self::Dog => 0.62,
            Self::Boar => 0.68,
            Self::Tiger => 0.88,
            Self::Deer => 1.06,
            Self::Goat => 0.64,
        }
    }

    /// Approximate maximum hearing distance in metres for procedural calls.
    pub fn hear_radius(self) -> f32 {
        match self {
            Self::Chicken => 20.0,
            Self::Dog => 30.0,
            Self::Boar => 26.0,
            Self::Tiger => 46.0,
            Self::Deer => 26.0,
            Self::Goat => 28.0,
        }
    }

    pub fn variant_count(self) -> u8 {
        match self {
            Self::Chicken => 3, // 0: rooster, 1: brown hen, 2: white hen
            Self::Dog => 3,     // 0: golden, 1: shepherd, 2: reddish tan
            Self::Boar => 2,    // 0: charcoal bristle, 1: muddy russet
            Self::Tiger => 2,   // 0: Sumatran amber-orange, 1: tawny deep stripe
            Self::Deer => 2,    // 0: antlered stag, 1: doe
            Self::Goat => 3,    // 0: cream, 1: slate brown, 2: piebald
        }
    }

    /// Normal walk & flee/trot speeds in m/s.
    pub fn speeds(self) -> (f32, f32) {
        match self {
            Self::Chicken => (0.75, 2.35),
            Self::Dog => (1.65, 4.10),
            Self::Boar => (1.25, 3.80),
            Self::Tiger => (1.45, 4.80),
            Self::Deer => (1.50, 5.20),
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

/// Raw CPU meshes for one species + coat variant, uploaded once and shared.
pub struct RawSpeciesMeshes {
    pub body: Mesh,
    pub head: Mesh,
    pub legs: Vec<Mesh>,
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

    const fn shaped(center: Vec3, rx: f32, ry: f32, pinch: f32, ridge: f32, belly_tuck: f32) -> Self {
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
        let steps = if i == n - 2 { seg_subdiv + 1 } else { seg_subdiv };
        for s in 0..steps {
            let t = s as f32 / seg_subdiv as f32;
            out.push(Ring {
                center: catmull_rom_vec3(r0.center, r1.center, r2.center, r3.center, t),
                rx: catmull_rom(r0.rx, r1.rx, r2.rx, r3.rx, t).max(0.0025),
                ry: catmull_rom(r0.ry, r1.ry, r2.ry, r3.ry, t).max(0.0025),
                pinch: catmull_rom(r0.pinch, r1.pinch, r2.pinch, r3.pinch, t),
                ridge: catmull_rom(r0.ridge, r1.ridge, r2.ridge, r3.ridge, t),
                belly_tuck: catmull_rom(r0.belly_tuck, r1.belly_tuck, r2.belly_tuck, r3.belly_tuck, t),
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
        let d_rad = (next.ry - prev.ry) / (next.center - prev.center).length().max(0.01);
        for si in 0..sides {
            let ang = TAU * si as f32 / sides as f32;
            let (p, radial) = ring_point(r, ang);
            let n = (radial - tangent * (d_rad * 0.65)).normalize_or(radial);
            pts.push(p);
            nrms.push(n);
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
            prev_up = if tangent.x.abs() < 0.8 { Vec3::X } else { Vec3::Z };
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
                b, ring_p[i00], ring_p[i10], ring_p[i11], ring_n[i00], ring_n[i10], ring_n[i11],
                c00, c10, c11,
            );
            push_tri_ccw(
                b, ring_p[i00], ring_p[i11], ring_p[i01], ring_n[i00], ring_n[i11], ring_n[i01],
                c00, c11, c01,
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
                    b, ring_p[i00], ring_p[i11], ring_p[i01], ring_n[i00], ring_n[i11], ring_n[i01],
                    c00, c11, c01,
                );
            }
            if la < lats - 1 {
                push_tri_ccw(
                    b, ring_p[i00], ring_p[i10], ring_p[i11], ring_n[i00], ring_n[i10], ring_n[i11],
                    c00, c10, c11,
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
    let rot = Quat::from_rotation_y(side_sign * 0.25);
    // Subtle dark eyelid rim behind/around the eyeball.
    add_ellipsoid(
        b,
        center + Vec3::new(-side_sign * radius * 0.14, 0.0, -radius * 0.06),
        Vec3::new(radius * 1.18, radius * 1.12, radius * 1.24),
        rot,
        5,
        8,
        |_, _| rim_col,
    );
    // Glossy eyeball with iris/pupil & bright catchlight.
    let eye_out = Vec3::new(side_sign, 0.0, 0.28).normalize();
    let glint_dir = (eye_out + Vec3::new(0.0, 0.45, 0.35)).normalize();
    add_ellipsoid(
        b,
        center,
        Vec3::splat(radius),
        rot,
        6,
        10,
        |_, n| {
            let align = n.dot(eye_out);
            if n.dot(glint_dir) > 0.94 {
                Vec3::splat(0.95)
            } else if slit_pupil {
                let local = rot.inverse() * n;
                if align > 0.52 && local.y.abs() < 0.22 && local.z > -0.25 {
                    Vec3::splat(0.012)
                } else if align > 0.20 {
                    iris_col
                } else {
                    rim_col
                }
            } else if align > 0.72 {
                Vec3::splat(0.015)
            } else if align > 0.36 {
                iris_col
            } else {
                rim_col
            }
        },
    );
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
    let d = dir.normalize_or(Vec3::Y);
    let side = Vec3::Z.cross(d).normalize_or(Vec3::X);
    let fwd = d.cross(side).normalize_or(Vec3::Z);
    let pts = [
        base,
        base + d * (length * 0.34) + fwd * (cup_forward * 0.30),
        base + d * (length * 0.72) + fwd * (cup_forward * 0.55),
        base + d * length + fwd * (cup_forward * 0.28),
    ];
    let rads = [
        (width * 0.56, width * 0.34),
        (width * 0.72, width * 0.30),
        (width * 0.48, width * 0.22),
        (width * 0.14, width * 0.10),
    ];
    tube_along(b, &pts, &rads, 7, false, true, |p, n, u| {
        let faces_fwd = n.dot(fwd) > 0.28;
        if faces_fwd && u > 0.08 && u < 0.88 {
            inner_col * (0.76 + 0.24 * (1.0 - u))
        } else if let Some(spot) = tip_spot {
            if u > 0.36 && u < 0.76 && n.dot(-fwd) > 0.18 && p.y > base.y + length * 0.32 {
                spot
            } else if u > 0.74 {
                Vec3::splat(0.025)
            } else {
                outer_col * (0.85 + 0.15 * u)
            }
        } else {
            outer_col * (0.82 + 0.18 * (1.0 - u * 0.35))
        }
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
    let steps = 4;
    let pts: Vec<Vec3> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            base + d * (length * t) + arch * (t * t)
        })
        .collect();
    let rads: Vec<(f32, f32)> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let w = width * (0.45 + 0.85 * (t * PI).sin());
            let h = width * 0.18 * (1.0 - t * 0.5);
            (w.max(0.004), h.max(0.003))
        })
        .collect();
    let _ = side;
    tube_along(b, &pts, &rads, 5, false, true, |_, n, u| {
        let shine = 0.85 + 0.25 * n.y.max(0.0);
        col_base.lerp(col_tip, u) * shine
    });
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
    let mut b = Batch::default();
    let h = ground_drop;
    let knee_y = -h * (if is_front { 0.42 } else { 0.36 });
    let hock_y = -h * (if is_front { 0.72 } else { 0.64 });
    let foot_y = -h + lower_r * (if foot_style == FootStyle::Paw { 0.52 } else { 0.68 });
    let pts = vec![
        Vec3::new(0.0, upper_r * 0.35, -knee_z * 0.12),
        Vec3::new(0.0, -h * 0.14, knee_z * 0.28),
        Vec3::new(0.0, knee_y, knee_z),
        Vec3::new(0.0, hock_y, ankle_z),
        Vec3::new(0.0, foot_y, ankle_z * 0.25 + lower_r * 0.18),
    ];
    let rads = vec![
        (upper_r * 0.96, upper_r * 1.18),
        (upper_r * 0.86, upper_r * 1.02),
        (mid_r * 0.92, mid_r * 0.98),
        (lower_r * 0.95, lower_r * 0.98),
        (lower_r * 1.08, lower_r * 1.02),
    ];
    tube_along(&mut b, &pts, &rads, 8, true, false, |p, n, u| {
        let coat = upper_col.lerp(lower_col, smoothstep(0.28, 0.82, u));
        let ao = 0.76 + 0.24 * n.y.max(-0.5) * 0.5 + 0.08 * mottle(p * 3.0, 2.1);
        coat * ao.clamp(0.62, 1.10)
    });

    // Sculpted upper shoulder/thigh muscle bulge wrapping smoothly into body.
    add_ellipsoid(
        &mut b,
        Vec3::new(0.0, -h * 0.08, -knee_z * 0.15),
        Vec3::new(upper_r * 1.02, h * 0.18, upper_r * 1.28),
        Quat::IDENTITY,
        5,
        8,
        |p, n| upper_col * (0.78 + 0.22 * n.y.max(-0.3) + 0.06 * mottle(p * 2.5, 1.1)),
    );

    let foot_center = Vec3::new(0.0, -h, lower_r * 0.55);
    match foot_style {
        FootStyle::Paw => {
            // Cushioned palm/heel pad resting flat on ground.
            add_ellipsoid(
                &mut b,
                foot_center + Vec3::new(0.0, lower_r * 0.42, 0.0),
                Vec3::new(lower_r * 1.28, lower_r * 0.46, lower_r * 1.38),
                Quat::IDENTITY,
                5,
                8,
                |p, _| {
                    if p.y < -h + lower_r * 0.26 {
                        pad_col * 0.72
                    } else {
                        lower_col * 0.92
                    }
                },
            );
            // 4 articulated toes radiating forward.
            for (tx, tz, tr) in [
                (-0.88_f32, 0.92_f32, 0.40_f32),
                (-0.30, 1.32, 0.44),
                (0.30, 1.32, 0.44),
                (0.88, 0.92, 0.40),
            ] {
                add_ellipsoid(
                    &mut b,
                    foot_center + Vec3::new(tx * lower_r, lower_r * 0.30, tz * lower_r),
                    Vec3::new(lower_r * tr, lower_r * 0.32, lower_r * (tr * 1.26)),
                    Quat::IDENTITY,
                    4,
                    6,
                    |_, n| {
                        if n.z > 0.75 && n.y < 0.0 {
                            pad_col * 0.55
                        } else {
                            lower_col * 0.88
                        }
                    },
                );
            }
        }
        FootStyle::ClovenHoof => {
            // Split two-toed ungulate hoof with dewclaw nubs above.
            for side in [-1.0_f32, 1.0_f32] {
                add_ellipsoid(
                    &mut b,
                    foot_center + Vec3::new(side * lower_r * 0.46, lower_r * 0.46, lower_r * 0.16),
                    Vec3::new(lower_r * 0.46, lower_r * 0.50, lower_r * 1.04),
                    Quat::from_rotation_y(side * 0.08),
                    4,
                    7,
                    |p, n| {
                        let shine = 0.78 + 0.25 * n.z.max(0.0) + 0.10 * n.y.max(0.0);
                        if p.y < -h + lower_r * 0.72 {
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
                    Vec3::new(side * lower_r * 0.52, -h + lower_r * 1.95, -lower_r * 0.88),
                    Vec3::new(lower_r * 0.22, lower_r * 0.24, lower_r * 0.34),
                    Quat::IDENTITY,
                    3,
                    5,
                    |_, _| pad_col * 0.78,
                );
            }
        }
    }
    b.mesh()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FootStyle {
    Paw,
    ClovenHoof,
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
    let earl_col = if is_rooster { srgb(0xEAE2CF) } else { srgb(0xD9B7A2) };

    // Smooth plump avian torso with prominent keeled breast and raised rump.
    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.34, -0.23), 0.045, 0.055, 0.1, 0.015, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.32, -0.15), 0.125, 0.122, 0.1, 0.015, 0.008),
        Ring::shaped(Vec3::new(0.0, 0.285, -0.02), 0.158, 0.150, 0.05, 0.01, 0.012),
        Ring::shaped(Vec3::new(0.0, 0.295, 0.10), 0.142, 0.148, 0.05, 0.0, 0.018),
        Ring::shaped(Vec3::new(0.0, 0.365, 0.19), 0.092, 0.102, 0.0, 0.0, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.435, 0.22), 0.060, 0.064, 0.0, 0.0, 0.0),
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
        for i in 0..8 {
            let ang = -PI * 0.75 + PI * 1.5 * (i as f32 / 7.0);
            let dir = Vec3::new(ang.sin() * 0.55, -0.58, ang.cos() * 0.45 - 0.18);
            add_feather(
                &mut body,
                Vec3::new(ang.sin() * 0.055, 0.425, 0.185 + ang.cos() * 0.04),
                dir,
                Vec3::new(0.0, -0.02, -0.02),
                0.105,
                0.022,
                neck_col,
                srgb(0xB84612),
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
            |p, n| body_col.lerp(breast_col, 0.35) * (0.78 + 0.22 * n.y.max(0.0) + 0.08 * mottle(p, 0.3)),
        );
    }

    // Head + arched neck in local pivot at base of neck.
    let head_pivot = Vec3::new(0.0, 0.42, 0.19);
    let mut head = Batch::default();
    let nrings = [
        Ring::new(Vec3::new(0.0, -0.01, -0.01), 0.056, 0.058),
        Ring::new(Vec3::new(0.0, 0.055, 0.025), 0.048, 0.050),
        Ring::new(Vec3::new(0.0, 0.115, 0.048), 0.048, 0.052),
        Ring::new(Vec3::new(0.0, 0.155, 0.055), 0.044, 0.046),
    ];
    loft_smooth(&mut head, &nrings, 10, 2, true, true, |p, n, u| {
        let base = if is_rooster && u < 0.72 { neck_col } else { body_col.lerp(neck_col, 0.65) };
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
        |_, n| neck_col * (0.82 + 0.20 * n.y.max(0.0)),
    );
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
    tube_along(
        &mut head,
        &[Vec3::new(0.0, 0.138, 0.098), Vec3::new(0.0, 0.134, 0.138)],
        &[(0.014, 0.009), (0.005, 0.004)],
        5,
        false,
        true,
        |_, _, _| beak_col * 0.72,
    );

    // 5-lobe serrated rooster comb (3-lobe smaller hen comb).
    let lobes = if is_rooster { 5 } else { 3 };
    let comb_h = if is_rooster { 0.058 } else { 0.024 };
    for i in 0..lobes {
        let t = i as f32 / (lobes - 1).max(1) as f32;
        let z = 0.096 - t * 0.088;
        let h_l = comb_h * (0.68 + 0.36 * (t * PI).sin());
        add_ellipsoid(
            &mut head,
            Vec3::new(0.0, 0.194 + h_l * 0.45, z),
            Vec3::new(0.010, h_l * 0.62, 0.018),
            Quat::from_rotation_x(-0.22),
            5,
            7,
            |_, n| comb_col * (0.76 + 0.28 * n.y.max(0.0)),
        );
    }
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
            0.011,
            side,
            srgb(0xC9761A),
            srgb(0x3B1D14),
            false,
        );
    }

    // Scaled legs with 3 forward toes, 1 rear hallux, and rooster heel spurs.
    let make_leg = |side: f32| -> Mesh {
        let mut lb = Batch::default();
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
                &[Vec3::new(0.0, -h * 0.72, -0.008), Vec3::new(-side * 0.012, -h * 0.68, -0.044)],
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
                |_, _, u| if u > 0.85 { srgb(0x4A3A28) } else { leg_col * 0.92 },
            );
        }
        // Rear hallux toe.
        tube_along(
            &mut lb,
            &[Vec3::new(0.0, -h + 0.013, -0.008), Vec3::new(0.0, -h + 0.006, -0.048)],
            &[(0.007, 0.006), (0.0025, 0.0025)],
            5,
            false,
            true,
            |_, _, _| leg_col * 0.85,
        );
        lb.mesh()
    };

    // Tail: rooster gets 9 arched sickle feathers; hens get layered fan feathers.
    let mut tail = Batch::default();
    if is_rooster {
        for i in 0..9 {
            let spread = (i as f32 - 4.0) / 4.0;
            let len = 0.34 - spread.abs() * 0.09;
            let dir = Vec3::new(spread * 0.30, 0.72 - spread.abs() * 0.14, -0.82);
            let arch = Vec3::new(spread * 0.06, -0.22 - spread.abs() * 0.03, -0.14);
            let base_c = if i % 2 == 0 { tail_col } else { srgb(0x143D32) };
            let tip_c = if i % 3 == 0 { srgb(0x28564B) } else { srgb(0x0B1A18) };
            add_feather(&mut tail, Vec3::ZERO, dir, arch, len, 0.024, base_c, tip_c);
        }
    } else {
        for i in 0..7 {
            let spread = (i as f32 - 3.0) / 3.0;
            let dir = Vec3::new(spread * 0.34, 0.56 - spread.abs() * 0.12, -0.82);
            let arch = Vec3::new(0.0, -0.035, -0.025);
            add_feather(&mut tail, Vec3::ZERO, dir, arch, 0.17, 0.026, tail_col, wing_col);
        }
    }

    // Layered folded wings with primary flight feathers.
    let make_wing = |side: f32| -> Mesh {
        let mut wb = Batch::default();
        add_ellipsoid(
            &mut wb,
            Vec3::new(side * 0.028, -0.015, -0.065),
            Vec3::new(0.036, 0.088, 0.148),
            Quat::from_rotation_x(-0.20),
            6,
            9,
            |p, n| wing_col * (0.76 + 0.24 * n.y.max(-0.2) + 0.10 * mottle(p * 2.5, 3.0)),
        );
        for f in 0..5 {
            let t = f as f32 / 4.0;
            add_feather(
                &mut wb,
                Vec3::new(side * (0.040 - t * 0.008), -0.022 - t * 0.022, -0.095 - t * 0.028),
                Vec3::new(side * 0.08, -0.18, -0.96),
                Vec3::new(0.0, -0.018, -0.015),
                0.15 - t * 0.02,
                0.018,
                wing_col,
                tail_col.lerp(wing_col, 0.4),
            );
        }
        wb.mesh()
    };

    RawSpeciesMeshes {
        body: body.mesh(),
        head: head.mesh(),
        legs: vec![make_leg(-1.0), make_leg(1.0)],
        tail: tail.mesh(),
        wings: Some([make_wing(-1.0), make_wing(1.0)]),
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.355, -0.22),
            leg_pivots: vec![Vec3::new(-0.078, 0.21, -0.01), Vec3::new(0.078, 0.21, -0.01)],
            wing_pivots: Some([Vec3::new(-0.125, 0.34, 0.06), Vec3::new(0.125, 0.34, 0.06)]),
            leg_swing: 0.65,
            gait_freq: 7.5,
            shadow_always: false,
        },
    }
}

fn build_dog(variant: u8) -> RawSpeciesMeshes {
    let (coat, belly, ear_col, nose_col, leg_col) = match variant {
        0 => (srgb(0xC9904E), srgb(0xE8CCA0), srgb(0x8D5A2A), srgb(0x1D1917), srgb(0xC28A48)),
        1 => (srgb(0x36312E), srgb(0xB47F4C), srgb(0x211D1B), srgb(0x12100F), srgb(0xA67342)),
        _ => (srgb(0xB65C32), srgb(0xDFC49C), srgb(0x743318), srgb(0x1A1514), srgb(0xAA522C)),
    };

    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.455, -0.40), 0.078, 0.088, 0.08, 0.018, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.465, -0.26), 0.132, 0.145, 0.10, 0.016, 0.025),
        Ring::shaped(Vec3::new(0.0, 0.445, -0.05), 0.122, 0.128, 0.08, 0.012, 0.045), // athletic waist tuck
        Ring::shaped(Vec3::new(0.0, 0.455, 0.16), 0.148, 0.168, 0.12, 0.020, 0.022),  // deep chest
        Ring::shaped(Vec3::new(0.0, 0.490, 0.34), 0.136, 0.158, 0.10, 0.026, 0.012),  // broad shoulders
        Ring::shaped(Vec3::new(0.0, 0.545, 0.43), 0.095, 0.106, 0.05, 0.014, 0.0),
    ];
    loft_smooth(&mut body, &rings, 14, 2, true, true, |p, n, u| {
        let base = if n.y < -0.28 || (u > 0.72 && n.y < 0.08) {
            belly
        } else if variant == 1 && n.y > 0.25 && u > 0.18 && u < 0.76 {
            coat * 0.65 // classic shepherd saddle
        } else {
            coat
        };
        let fur = 0.80 + 0.20 * n.y.max(-0.4) * 0.5 + 0.10 * mottle(p, 2.7);
        base * fur.clamp(0.58, 1.12)
    });

    // Neck + sculpted canine head with defined stop, muzzle, lower jaw & cupped ears.
    let head_pivot = Vec3::new(0.0, 0.54, 0.37);
    let mut head = Batch::default();
    let nrings = [
        Ring::new(Vec3::new(0.0, -0.01, -0.02), 0.094, 0.104),
        Ring::new(Vec3::new(0.0, 0.08, 0.07), 0.082, 0.090),
        Ring::new(Vec3::new(0.0, 0.14, 0.14), 0.090, 0.092),
        Ring::new(Vec3::new(0.0, 0.135, 0.22), 0.074, 0.070), // cheek stop
        Ring::new(Vec3::new(0.0, 0.116, 0.30), 0.044, 0.046),
        Ring::new(Vec3::new(0.0, 0.112, 0.37), 0.030, 0.032),
    ];
    loft_smooth(&mut head, &nrings, 12, 2, true, true, |p, n, u| {
        let col = if u > 0.62 && variant == 1 {
            srgb(0x1E1A18) // dark shepherd mask
        } else if n.y < -0.35 {
            belly
        } else {
            coat
        };
        col * (0.78 + 0.22 * n.y.max(-0.3) + 0.08 * mottle(p * 2.0, 1.3))
    });
    // Distinct slightly parted lower jaw + dark lip line.
    tube_along(
        &mut head,
        &[Vec3::new(0.0, 0.095, 0.20), Vec3::new(0.0, 0.084, 0.345)],
        &[(0.036, 0.020), (0.022, 0.014)],
        7,
        false,
        true,
        |_, n, u| {
            if n.y > 0.55 && u > 0.3 {
                srgb(0x8D4A4E)
            } else {
                belly * 0.92
            }
        },
    );
    // Textured nose leather pad with sculpted nostril dimples.
    add_ellipsoid(
        &mut head,
        Vec3::new(0.0, 0.122, 0.382),
        Vec3::new(0.026, 0.020, 0.018),
        Quat::IDENTITY,
        5,
        8,
        |p, n| {
            let nostril = ((p.x.abs() - 0.010).abs() < 0.006) && p.y < 0.124 && n.z > 0.55;
            if nostril {
                Vec3::splat(0.006)
            } else {
                nose_col * (0.78 + 0.30 * n.y.max(0.0))
            }
        },
    );
    // Cupped alert canine ears.
    for side in [-1.0_f32, 1.0_f32] {
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.068, 0.185, 0.132),
            Vec3::new(side * 0.28, 0.96, 0.12),
            0.135,
            0.056,
            0.026,
            ear_col,
            srgb(0xC8957E),
            None,
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.058, 0.160, 0.212),
            0.016,
            side,
            srgb(0x6D411F),
            srgb(0x161210),
            false,
        );
    }

    // Feathered curved dog tail.
    let mut tail = Batch::default();
    let t_pts = [
        Vec3::ZERO,
        Vec3::new(0.0, 0.08, -0.10),
        Vec3::new(0.0, 0.20, -0.18),
        Vec3::new(0.0, 0.30, -0.19),
    ];
    let t_rad = [(0.036, 0.036), (0.034, 0.036), (0.024, 0.028), (0.011, 0.012)];
    tube_along(&mut tail, &t_pts, &t_rad, 8, true, true, |_, n, u| {
        coat.lerp(belly, u * 0.28) * (0.78 + 0.22 * n.y.max(-0.2))
    });

    let front_l = make_anatomical_leg(
        0.43, 0.058, 0.042, 0.032, 0.032, 0.008, FootStyle::Paw, coat, leg_col, nose_col, true,
    );
    let front_r = make_anatomical_leg(
        0.43, 0.058, 0.042, 0.032, 0.032, 0.008, FootStyle::Paw, coat, leg_col, nose_col, true,
    );
    let back_l = make_anatomical_leg(
        0.43, 0.072, 0.046, 0.032, 0.068, -0.072, FootStyle::Paw, coat, leg_col, nose_col, false,
    );
    let back_r = make_anatomical_leg(
        0.43, 0.072, 0.046, 0.032, 0.068, -0.072, FootStyle::Paw, coat, leg_col, nose_col, false,
    );

    RawSpeciesMeshes {
        body: body.mesh(),
        head: head.mesh(),
        legs: vec![front_l, front_r, back_l, back_r],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.49, -0.39),
            leg_pivots: vec![
                Vec3::new(-0.105, 0.43, 0.26),
                Vec3::new(0.105, 0.43, 0.26),
                Vec3::new(-0.100, 0.43, -0.25),
                Vec3::new(0.100, 0.43, -0.25),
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
        0 => (srgb(0x3D322C), srgb(0x1E1714), srgb(0x2B221D), srgb(0x6E4C46), srgb(0x191514)),
        _ => (srgb(0x5B3B28), srgb(0x271912), srgb(0x3C261A), srgb(0x795148), srgb(0x1B1614)),
    };
    let tusk_col = srgb(0xEFE4C8);

    // Barrel-chested muscular wild boar torso with sloped high withers.
    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.48, -0.46), 0.125, 0.145, 0.14, 0.025, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.50, -0.28), 0.195, 0.220, 0.18, 0.032, 0.015),
        Ring::shaped(Vec3::new(0.0, 0.515, -0.04), 0.222, 0.242, 0.20, 0.040, 0.015),
        Ring::shaped(Vec3::new(0.0, 0.545, 0.22), 0.242, 0.278, 0.20, 0.056, 0.010),
        Ring::shaped(Vec3::new(0.0, 0.550, 0.44), 0.198, 0.236, 0.16, 0.044, 0.0),
    ];
    loft_smooth(&mut body, &rings, 14, 2, true, true, |p, n, _| {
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
    // Spiky 9-tuft dorsal bristle mane running along shoulders and spine.
    for i in 0..9 {
        let t = i as f32 / 8.0;
        let z = -0.32 + t * 0.72;
        let h = 0.068 + 0.048 * (t * PI).sin();
        let y_base = 0.70 + 0.12 * t;
        tube_along(
            &mut body,
            &[Vec3::new(0.0, y_base, z), Vec3::new(0.0, y_base + h, z - 0.05)],
            &[(0.032, 0.044), (0.008, 0.016)],
            6,
            false,
            true,
            |_, _, u| mane_col * (0.78 + 0.26 * u),
        );
    }

    // Wedge-shaped boar skull with broad jaw, flat snout disc, nostrils & double tusks.
    let head_pivot = Vec3::new(0.0, 0.54, 0.41);
    let mut head = Batch::default();
    let hrings = [
        Ring::shaped(Vec3::new(0.0, 0.01, -0.02), 0.175, 0.195, 0.16, 0.030, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.00, 0.14), 0.148, 0.160, 0.18, 0.025, 0.0),
        Ring::shaped(Vec3::new(0.0, -0.055, 0.28), 0.095, 0.102, 0.14, 0.015, 0.0),
        Ring::shaped(Vec3::new(0.0, -0.095, 0.41), 0.064, 0.062, 0.10, 0.0, 0.0),
    ];
    loft_smooth(&mut head, &hrings, 12, 2, true, true, |p, n, u| {
        let base = if u > 0.85 { snout_col } else { coat };
        base * (0.78 + 0.22 * n.y.max(-0.4) + 0.10 * mottle(p, 7.3))
    });
    // Flattened cartilaginous rooting snout disc with dual dark nostrils.
    add_ellipsoid(
        &mut head,
        Vec3::new(0.0, -0.095, 0.432),
        Vec3::new(0.062, 0.054, 0.024),
        Quat::IDENTITY,
        6,
        10,
        |p, n| {
            let hole = ((p.x.abs() - 0.022).abs() < 0.013) && (p.y + 0.092).abs() < 0.016 && n.z > 0.55;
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
            &[(0.018, 0.018), (0.015, 0.015), (0.009, 0.009), (0.003, 0.003)],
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
            Vec3::new(side * 0.135, 0.115, 0.085),
            Vec3::new(side * 0.56, 0.80, 0.14),
            0.130,
            0.058,
            0.022,
            mane_col,
            srgb(0x6D4A42),
            None,
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.118, 0.048, 0.185),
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
        &[(0.022, 0.022), (0.016, 0.016), (0.014, 0.014), (0.032, 0.030)],
        7,
        true,
        true,
        |_, _, u| if u > 0.72 { mane_col } else { coat * 0.9 },
    );

    let front_l = make_anatomical_leg(
        0.41, 0.078, 0.052, 0.036, 0.030, 0.008, FootStyle::ClovenHoof, coat, under_col, hoof_col, true,
    );
    let front_r = make_anatomical_leg(
        0.41, 0.078, 0.052, 0.036, 0.030, 0.008, FootStyle::ClovenHoof, coat, under_col, hoof_col, true,
    );
    let back_l = make_anatomical_leg(
        0.41, 0.090, 0.056, 0.036, 0.052, -0.058, FootStyle::ClovenHoof, coat, under_col, hoof_col, false,
    );
    let back_r = make_anatomical_leg(
        0.41, 0.090, 0.056, 0.036, 0.052, -0.058, FootStyle::ClovenHoof, coat, under_col, hoof_col, false,
    );

    RawSpeciesMeshes {
        body: body.mesh(),
        head: head.mesh(),
        legs: vec![front_l, front_r, back_l, back_r],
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

fn tiger_stripe(p: Vec3, n: Vec3) -> bool {
    if n.y < -0.42 {
        return false;
    }
    let warp = (p.y * 10.5).sin() * 0.042 + (p.x * 7.2).cos() * 0.025;
    let band = ((p.z + warp) * 14.2).sin();
    // Sumatran-style paired double flame stripes.
    let sub = ((p.z + warp + 0.05) * 28.4).sin();
    band > 0.62 || (band > 0.28 && sub > 0.80)
}

fn build_tiger(variant: u8) -> RawSpeciesMeshes {
    let (coat, belly, stripe_col, nose_col) = match variant {
        0 => (srgb(0xD66E1E), srgb(0xF0E6D2), srgb(0x14100D), srgb(0xC2625B)),
        _ => (srgb(0xBA5B1A), srgb(0xE8DEC8), srgb(0x120E0B), srgb(0xB45852)),
    };

    // Powerful sinuous big-cat torso with broad muscular shoulders and tucked flanks.
    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.675, -0.78), 0.115, 0.130, 0.08, 0.015, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.695, -0.52), 0.190, 0.205, 0.12, 0.022, 0.025),
        Ring::shaped(Vec3::new(0.0, 0.665, -0.18), 0.182, 0.190, 0.10, 0.018, 0.055),
        Ring::shaped(Vec3::new(0.0, 0.680, 0.22), 0.222, 0.242, 0.14, 0.028, 0.024),
        Ring::shaped(Vec3::new(0.0, 0.720, 0.56), 0.220, 0.248, 0.12, 0.036, 0.010),
        Ring::shaped(Vec3::new(0.0, 0.760, 0.74), 0.165, 0.185, 0.08, 0.020, 0.0),
    ];
    loft_smooth(&mut body, &rings, 16, 2, true, true, |p, n, _| {
        let col = if n.y < -0.30 {
            belly
        } else if tiger_stripe(p, n) {
            stripe_col
        } else {
            coat
        };
        col * (0.78 + 0.22 * n.y.max(-0.3) * 0.5 + 0.08 * mottle(p, 3.3))
    });

    // Broad Sumatran tiger head with flaring cheek ruffs, pale chin & white ear-back spots.
    let head_pivot = Vec3::new(0.0, 0.76, 0.69);
    let mut head = Batch::default();
    let hrings = [
        Ring::new(Vec3::new(0.0, 0.01, -0.02), 0.165, 0.172),
        Ring::shaped(Vec3::new(0.0, 0.04, 0.14), 0.185, 0.162, 0.12, 0.015, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.02, 0.27), 0.155, 0.135, 0.10, 0.0, 0.0),
        Ring::shaped(Vec3::new(0.0, -0.015, 0.38), 0.088, 0.082, 0.08, 0.0, 0.0),
        Ring::new(Vec3::new(0.0, -0.025, 0.44), 0.056, 0.054),
    ];
    loft_smooth(&mut head, &hrings, 14, 2, true, true, |p, n, u| {
        let col = if (n.y < -0.25 && u > 0.42) || (u > 0.78 && p.x.abs() > 0.022 && p.y < 0.02) {
            belly
        } else if tiger_stripe(p * 1.4, n) {
            stripe_col
        } else {
            coat
        };
        col * (0.80 + 0.20 * n.y.max(-0.3))
    });
    // Distinct broad lower jaw + pale chin.
    tube_along(
        &mut head,
        &[Vec3::new(0.0, -0.068, 0.24), Vec3::new(0.0, -0.072, 0.41)],
        &[(0.064, 0.028), (0.042, 0.022)],
        7,
        false,
        true,
        |_, n, _| if n.y < 0.0 { belly } else { srgb(0x9E4A4E) },
    );
    // Broad pink-terracotta feline nose leather with dark border.
    add_ellipsoid(
        &mut head,
        Vec3::new(0.0, -0.012, 0.452),
        Vec3::new(0.036, 0.024, 0.020),
        Quat::IDENTITY,
        5,
        8,
        |p, n| {
            let rim = n.y > 0.45 || p.x.abs() > 0.030;
            if rim { stripe_col } else { nose_col }
        },
    );
    // Sculpted flaring cheek ruffs + rounded cupped ears with iconic white back spots.
    for side in [-1.0_f32, 1.0_f32] {
        add_ellipsoid(
            &mut head,
            Vec3::new(side * 0.165, -0.012, 0.165),
            Vec3::new(0.068, 0.088, 0.095),
            Quat::from_rotation_y(side * 0.35),
            6,
            9,
            |p, _| {
                if ((p.y * 28.0).sin()) > 0.65 {
                    stripe_col
                } else {
                    belly.lerp(coat, 0.25)
                }
            },
        );
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.125, 0.160, 0.135),
            Vec3::new(side * 0.42, 0.88, 0.08),
            0.105,
            0.068,
            0.022,
            stripe_col,
            belly,
            Some(Vec3::splat(0.92)),
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.095, 0.058, 0.295),
            0.021,
            side,
            srgb(0xE0A526),
            srgb(0x161210),
            false,
        );
    }

    // Long thick ringed tail.
    let mut tail = Batch::default();
    let t_pts = [
        Vec3::ZERO,
        Vec3::new(0.0, -0.10, -0.22),
        Vec3::new(0.0, -0.24, -0.44),
        Vec3::new(0.0, -0.28, -0.66),
        Vec3::new(0.0, -0.22, -0.82),
    ];
    let t_rad = [
        (0.054, 0.054),
        (0.048, 0.048),
        (0.042, 0.042),
        (0.036, 0.036),
        (0.030, 0.030),
    ];
    tube_along(&mut tail, &t_pts, &t_rad, 9, true, true, |_, n, u| {
        let ringed = ((u * 26.0).sin()) > 0.22 || u > 0.84;
        if ringed {
            stripe_col
        } else if n.y < -0.3 {
            belly
        } else {
            coat
        }
    });

    let front_l = make_anatomical_leg(
        0.64, 0.105, 0.072, 0.058, 0.042, 0.015, FootStyle::Paw, coat, coat, stripe_col, true,
    );
    let front_r = make_anatomical_leg(
        0.64, 0.105, 0.072, 0.058, 0.042, 0.015, FootStyle::Paw, coat, coat, stripe_col, true,
    );
    let back_l = make_anatomical_leg(
        0.64, 0.125, 0.076, 0.056, 0.088, -0.095, FootStyle::Paw, coat, coat, stripe_col, false,
    );
    let back_r = make_anatomical_leg(
        0.64, 0.125, 0.076, 0.056, 0.088, -0.095, FootStyle::Paw, coat, coat, stripe_col, false,
    );

    RawSpeciesMeshes {
        body: body.mesh(),
        head: head.mesh(),
        legs: vec![front_l, front_r, back_l, back_r],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.72, -0.76),
            leg_pivots: vec![
                Vec3::new(-0.175, 0.64, 0.44),
                Vec3::new(0.175, 0.64, 0.44),
                Vec3::new(-0.165, 0.64, -0.48),
                Vec3::new(0.165, 0.64, -0.48),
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
    let coat = if has_antlers { srgb(0x9A6638) } else { srgb(0xB4804E) };
    let belly = srgb(0xEAE0CA);
    let nose_col = srgb(0x1C1714);
    let antler_col = srgb(0xCBBAA0);

    // Graceful slender deer torso with pale rump patch.
    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.85, -0.49), 0.105, 0.120, 0.08, 0.015, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.865, -0.32), 0.168, 0.185, 0.10, 0.020, 0.022),
        Ring::shaped(Vec3::new(0.0, 0.845, -0.05), 0.156, 0.170, 0.08, 0.012, 0.048),
        Ring::shaped(Vec3::new(0.0, 0.875, 0.25), 0.180, 0.212, 0.10, 0.028, 0.018),
        Ring::shaped(Vec3::new(0.0, 0.915, 0.44), 0.132, 0.160, 0.08, 0.022, 0.0),
    ];
    loft_smooth(&mut body, &rings, 14, 2, true, true, |p, n, u| {
        let col = if n.y < -0.32 || (u < 0.16 && n.z < -0.4) {
            belly
        } else {
            coat
        };
        col * (0.78 + 0.22 * n.y.max(-0.4) * 0.5 + 0.08 * mottle(p, 4.2))
    });

    // Long slender arched neck + narrow sculpted head + cupped ears + multi-tine antlers.
    let head_pivot = Vec3::new(0.0, 0.92, 0.39);
    let mut head = Batch::default();
    let nrings = [
        Ring::new(Vec3::new(0.0, -0.01, -0.01), 0.108, 0.126),
        Ring::new(Vec3::new(0.0, 0.16, 0.08), 0.084, 0.098),
        Ring::new(Vec3::new(0.0, 0.33, 0.15), 0.072, 0.084),
        Ring::new(Vec3::new(0.0, 0.40, 0.20), 0.084, 0.088),
        Ring::new(Vec3::new(0.0, 0.37, 0.32), 0.056, 0.062),
        Ring::new(Vec3::new(0.0, 0.34, 0.44), 0.036, 0.038),
    ];
    loft_smooth(&mut head, &nrings, 12, 2, true, true, |p, n, u| {
        let col = if n.y < -0.32 && u < 0.65 {
            belly
        } else if u > 0.88 {
            nose_col
        } else {
            coat
        };
        col * (0.80 + 0.20 * n.y.max(-0.3) + 0.06 * mottle(p, 2.0))
    });
    // Distinct moist nose pad with nostrils.
    add_ellipsoid(
        &mut head,
        Vec3::new(0.0, 0.344, 0.456),
        Vec3::new(0.030, 0.024, 0.018),
        Quat::IDENTITY,
        5,
        8,
        |p, n| {
            let hole = ((p.x.abs() - 0.012).abs() < 0.007) && n.z > 0.5;
            if hole { Vec3::splat(0.006) } else { nose_col }
        },
    );
    for side in [-1.0_f32, 1.0_f32] {
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.075, 0.435, 0.165),
            Vec3::new(side * 0.64, 0.72, -0.10),
            0.185,
            0.058,
            0.032,
            coat,
            belly,
            None,
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.068, 0.408, 0.245),
            0.020,
            side,
            srgb(0x3D2315),
            srgb(0x14100E),
            false,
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
                &[Vec3::new(side * 0.095, 0.54, 0.182), Vec3::new(side * 0.145, 0.62, 0.310)],
                &[(0.013, 0.013), (0.004, 0.004)],
                6,
                false,
                true,
                |_, _, u| antler_col * (0.82 + 0.18 * u),
            );
            // Mid tine
            tube_along(
                &mut head,
                &[Vec3::new(side * 0.205, 0.68, 0.145), Vec3::new(side * 0.235, 0.80, 0.275)],
                &[(0.011, 0.011), (0.004, 0.004)],
                6,
                false,
                true,
                |_, _, u| antler_col * (0.85 + 0.15 * u),
            );
            // Upper royal tine
            tube_along(
                &mut head,
                &[Vec3::new(side * 0.285, 0.80, 0.150), Vec3::new(side * 0.385, 0.89, 0.105)],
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
        &[Vec3::ZERO, Vec3::new(0.0, -0.06, -0.09), Vec3::new(0.0, -0.15, -0.11)],
        &[(0.044, 0.042), (0.036, 0.030), (0.014, 0.014)],
        7,
        true,
        true,
        |_, n, _| if n.z > 0.2 || n.y < 0.0 { belly } else { coat },
    );

    let front_l = make_anatomical_leg(
        0.82, 0.068, 0.038, 0.028, 0.032, 0.010, FootStyle::ClovenHoof, coat, coat, nose_col, true,
    );
    let front_r = make_anatomical_leg(
        0.82, 0.068, 0.038, 0.028, 0.032, 0.010, FootStyle::ClovenHoof, coat, coat, nose_col, true,
    );
    let back_l = make_anatomical_leg(
        0.82, 0.088, 0.042, 0.028, 0.072, -0.086, FootStyle::ClovenHoof, coat, coat, nose_col, false,
    );
    let back_r = make_anatomical_leg(
        0.82, 0.088, 0.042, 0.028, 0.072, -0.086, FootStyle::ClovenHoof, coat, coat, nose_col, false,
    );

    RawSpeciesMeshes {
        body: body.mesh(),
        head: head.mesh(),
        legs: vec![front_l, front_r, back_l, back_r],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.88, -0.48),
            leg_pivots: vec![
                Vec3::new(-0.130, 0.82, 0.30),
                Vec3::new(0.130, 0.82, 0.30),
                Vec3::new(-0.125, 0.82, -0.32),
                Vec3::new(0.125, 0.82, -0.32),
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
        0 => (srgb(0xEDE6D8), srgb(0xD5C7AE), srgb(0x706452), srgb(0x282320)),
        1 => (srgb(0x6D5B4E), srgb(0x43352B), srgb(0x5A4F42), srgb(0x211C19)),
        _ => (srgb(0xE8E2D6), srgb(0x36312D), srgb(0x675D4E), srgb(0x241F1C)),
    };

    let mut body = Batch::default();
    let rings = [
        Ring::shaped(Vec3::new(0.0, 0.50, -0.38), 0.105, 0.120, 0.10, 0.018, 0.0),
        Ring::shaped(Vec3::new(0.0, 0.515, -0.22), 0.158, 0.172, 0.12, 0.022, 0.014),
        Ring::shaped(Vec3::new(0.0, 0.495, -0.02), 0.165, 0.180, 0.12, 0.018, 0.020),
        Ring::shaped(Vec3::new(0.0, 0.515, 0.18), 0.158, 0.178, 0.10, 0.024, 0.016),
        Ring::shaped(Vec3::new(0.0, 0.555, 0.33), 0.120, 0.136, 0.08, 0.016, 0.0),
    ];
    loft_smooth(&mut body, &rings, 14, 2, true, true, |p, n, u| {
        let base = if variant == 2 && ((u > 0.38 && u < 0.72) || p.x > 0.08 && u < 0.25) {
            patch
        } else {
            coat
        };
        let wool = 0.88 + 0.12 * ((p.z * 32.0 + p.y * 24.0).sin() * 0.5 + 0.5);
        base * (0.78 + 0.22 * n.y.max(-0.4) * 0.5 + 0.10 * mottle(p, 6.2)) * wool
    });

    let head_pivot = Vec3::new(0.0, 0.55, 0.29);
    let mut head = Batch::default();
    let nrings = [
        Ring::new(Vec3::new(0.0, -0.01, -0.01), 0.095, 0.108),
        Ring::new(Vec3::new(0.0, 0.12, 0.06), 0.076, 0.086),
        Ring::new(Vec3::new(0.0, 0.20, 0.11), 0.082, 0.086),
        Ring::new(Vec3::new(0.0, 0.175, 0.22), 0.056, 0.060),
        Ring::new(Vec3::new(0.0, 0.155, 0.31), 0.036, 0.038),
    ];
    loft_smooth(&mut head, &nrings, 12, 2, true, true, |p, n, u| {
        let base = if u > 0.86 { hoof_col } else { coat };
        base * (0.80 + 0.20 * n.y.max(-0.3) + 0.08 * mottle(p, 8.1))
    });
    // Distinct goatee chin beard.
    tube_along(
        &mut head,
        &[
            Vec3::new(0.0, 0.130, 0.280),
            Vec3::new(0.0, 0.048, 0.268),
            Vec3::new(0.0, 0.002, 0.242),
        ],
        &[(0.022, 0.022), (0.016, 0.018), (0.006, 0.006)],
        6,
        false,
        true,
        |_, _, u| patch.lerp(coat, 0.25) * (0.82 + 0.18 * u),
    );
    // Slightly drooping cupped ears, amber horizontal-slit eyes, and ringed scimitar horns.
    for side in [-1.0_f32, 1.0_f32] {
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.072, 0.222, 0.092),
            Vec3::new(side * 0.88, -0.32, 0.12),
            0.135,
            0.048,
            0.020,
            coat,
            srgb(0xC9A292),
            None,
        );
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.064, 0.206, 0.155),
            0.018,
            side,
            srgb(0xD8A838),
            srgb(0x211C18),
            true,
        );
        let h_pts = [
            Vec3::new(side * 0.036, 0.255, 0.092),
            Vec3::new(side * 0.062, 0.365, 0.020),
            Vec3::new(side * 0.105, 0.435, -0.105),
            Vec3::new(side * 0.145, 0.410, -0.225),
        ];
        let h_rad = [
            (0.021, 0.026),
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
        &[Vec3::ZERO, Vec3::new(0.0, 0.08, -0.06), Vec3::new(0.0, 0.15, -0.05)],
        &[(0.032, 0.028), (0.026, 0.022), (0.012, 0.010)],
        6,
        true,
        true,
        |_, _, _| coat,
    );

    let front_l = make_anatomical_leg(
        0.46, 0.058, 0.036, 0.028, 0.028, 0.008, FootStyle::ClovenHoof, coat, patch, hoof_col, true,
    );
    let front_r = make_anatomical_leg(
        0.46, 0.058, 0.036, 0.028, 0.028, 0.008, FootStyle::ClovenHoof, coat, patch, hoof_col, true,
    );
    let back_l = make_anatomical_leg(
        0.46, 0.070, 0.038, 0.028, 0.056, -0.062, FootStyle::ClovenHoof, coat, patch, hoof_col, false,
    );
    let back_r = make_anatomical_leg(
        0.46, 0.070, 0.038, 0.028, 0.056, -0.062, FootStyle::ClovenHoof, coat, patch, hoof_col, false,
    );

    RawSpeciesMeshes {
        body: body.mesh(),
        head: head.mesh(),
        legs: vec![front_l, front_r, back_l, back_r],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot,
            tail_pivot: Vec3::new(0.0, 0.54, -0.37),
            leg_pivots: vec![
                Vec3::new(-0.115, 0.46, 0.22),
                Vec3::new(0.115, 0.46, 0.22),
                Vec3::new(-0.112, 0.46, -0.22),
                Vec3::new(0.112, 0.46, -0.22),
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
        Species::Tiger => build_tiger(v),
        Species::Deer => build_deer(v),
        Species::Goat => build_goat(v),
    }
}
