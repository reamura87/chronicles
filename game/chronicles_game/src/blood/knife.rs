//! The knife itself: a blade with a spine and an edge, a guard and a grip of
//! dark wood, all laid out along y with the edge toward x.
use super::*;

/// Rings of points, one above the other, closed at both ends.
fn loft(rings: &[(f32, Vec<Vec2>)], tint: Vec3) -> Mesh {
    use bevy::render::{mesh::Indices, render_resource::PrimitiveTopology};
    let n = rings[0].1.len() as u32;
    let mut at = Vec::new();
    for (y, ring) in rings {
        at.extend(ring.iter().map(|p| [p.x, *y, p.y]));
    }
    let mut index = Vec::new();
    for r in 0..rings.len() as u32 - 1 {
        for k in 0..n {
            let (a, b) = (r * n + k, r * n + (k + 1) % n);
            index.extend([a, a + n, b, b, a + n, b + n]);
        }
    }
    let top = (rings.len() as u32 - 1) * n;
    for k in 1..n - 1 {
        index.extend([0, k, k + 1, top, top + k + 1, top + k]);
    }
    let tints = vec![[tint.x, tint.y, tint.z, 1.]; at.len()];
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, tints)
        .with_inserted_indices(Indices::U32(index));
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    mesh
}

const GUARD: f32 = 0.055;

/// The blade, `more` metres thicker all round, from so far above the guard.
fn steel(from: f32, more: f32, tint: Vec3) -> Mesh {
    let rings: Vec<_> = (0..=10)
        .map(|i| {
            let t = from + (1. - from) * i as f32 / 10.;
            // The edge curves up to the tip, the back is nearly straight.
            let edge = 0.0135 * (1. - t.powi(5)).max(0.02);
            let back = -0.0110 + 0.0085 * t.powi(3);
            let thick = 0.0015 * (1. - 0.6 * t) + more;
            let y = GUARD + BLADE * t + if i == 10 { more } else { 0. };
            let ring = vec![
                Vec2::new(back - more, thick),
                Vec2::new(back - more, -thick),
                Vec2::new(back.lerp(edge, 0.45), -thick),
                Vec2::new(edge + more, -0.0001 - more),
                Vec2::new(edge + more, 0.0001 + more),
                Vec2::new(back.lerp(edge, 0.45), thick),
            ];
            (y, ring)
        })
        .collect();
    loft(&rings, tint)
}

fn round(y: f32, x: f32, z: f32) -> (f32, Vec<Vec2>) {
    let ring = (0..10).map(|k| {
        let a = TAU * k as f32 / 10.;
        Vec2::new(x * a.cos(), -z * a.sin())
    });
    (y, ring.collect())
}

fn grip() -> Mesh {
    loft(
        &[
            round(-0.062, 0.0105, 0.0085),
            round(-0.056, 0.0150, 0.0110),
            round(-0.030, 0.0125, 0.0095),
            round(0.005, 0.0145, 0.0105),
            round(0.040, 0.0125, 0.0095),
            round(0.048, 0.0130, 0.0095),
        ],
        Vec3::new(0.052, 0.024, 0.013),
    )
}

fn guard() -> Mesh {
    loft(
        &[
            round(0.0475, 0.0250, 0.0090),
            round(0.0520, 0.0270, 0.0100),
            round(0.0560, 0.0240, 0.0085),
        ],
        Vec3::new(0.30, 0.24, 0.13),
    )
}

/// The parts of it, and the blood that is on it afterwards.
pub(super) struct Forged {
    pub steel: [Handle<Mesh>; 2],
    pub grip: Handle<Mesh>,
    pub blood: Handle<Mesh>,
    pub metal: Handle<StandardMaterial>,
    pub wood: Handle<StandardMaterial>,
}

impl Forged {
    pub fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        Self {
            steel: [
                meshes.add(steel(0., 0., Vec3::new(0.56, 0.58, 0.60))),
                meshes.add(guard()),
            ],
            grip: meshes.add(grip()),
            blood: meshes.add(steel(0.27, 0.00045, Vec3::new(0.105, 0.004, 0.004))),
            metal: materials.add(StandardMaterial {
                metallic: 0.95,
                perceptual_roughness: 0.22,
                ..default()
            }),
            wood: materials.add(StandardMaterial {
                perceptual_roughness: 0.62,
                reflectance: 0.35,
                ..default()
            }),
        }
    }
}
