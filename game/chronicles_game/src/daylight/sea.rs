//! Open ocean beyond the 5x5 simulated water window. An opaque surface
//! hides the deep seabed and costs one draw, with no additional fluid cells.
use super::*;
use bevy::render::render_resource::PrimitiveTopology;
use terrain::{SIDE, WATER};

#[derive(Component)]
pub(crate) struct Offshore;

pub(crate) fn center((x, z): (i32, i32)) -> Vec3 {
    // Keep the overlap below even the trough of the near mesh.
    Vec3::new(
        (x * SIDE + SIDE / 2) as f32,
        WATER - 0.048,
        (z * SIDE + SIDE / 2) as f32,
    )
}

pub(super) fn ring() -> Mesh {
    let r = SKY_RADIUS + 2. * SIDE as f32;
    let s = SIDE as f32 * 2.5 - 0.5;
    let mut points = Vec::with_capacity(24);
    // The sky material recognises the water mesh by its colour attribute.
    // Every shared edge runs in opposite directions in the two strips.
    for (lo, hi) in [(-r, -s), (s, r)] {
        for (x, z, u, v) in [(-r, lo, r, hi), (lo, -s, hi, s)] {
            let corners = [[x, 0., z], [x, 0., v], [u, 0., v], [u, 0., z]];
            points.extend([0, 1, 2, 0, 2, 3].map(|i| corners[i]));
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; points.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.; 4]; points.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
}

#[test]
fn ocean_leaves_simulated_water_open_and_faces_up() {
    let mesh = ring();
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert_eq!(points.len(), 24);
    for tri in points.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(tri[i]));
        assert!((b - a).cross(c - a).y > 0.);
        assert!(
            [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z]
                .into_iter()
                .any(|axis| [a, b, c].iter().all(|v| v.dot(axis) > 39.))
        );
    }
    let p = center((-2, 1));
    assert_eq!(p.xz(), Vec2::new(-24., 24.));
    assert!(p.y < WATER);
}
