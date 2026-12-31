//! Only draw scenery that can contribute to a planar reflection. Project
//! groups of actual water triangles into the mirror, including wave distortion.
use super::*;
use bevy::render::{camera::CameraProjection, primitives::Aabb};

#[derive(Resource, Default)]
pub(crate) struct Footprint(Vec<Aabb>);

impl Footprint {
    pub(crate) fn update(&mut self, mesh: &Mesh) {
        self.0.clear();
        let Some(points) = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
        else {
            return;
        };
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        let mut n = 0;
        let mut add = |i: usize| {
            let p = Vec3::from(points[i]);
            lo = lo.min(p);
            hi = hi.max(p);
            n += 1;
            if n == 192 {
                self.0.push(Aabb::from_min_max(lo, hi));
                lo = Vec3::splat(f32::INFINITY);
                hi = -lo;
                n = 0;
            }
        };
        if let Some(indices) = mesh.indices() {
            indices.iter().for_each(add);
        } else {
            (0..points.len()).for_each(&mut add);
        }
        if n != 0 {
            self.0.push(Aabb::from_min_max(lo, hi));
        }
    }
}

#[derive(Default)]
struct Mask([u32; 24]);

// A box crossing the eye plane can project to either edge. Stay conservative.
fn rect(matrix: Mat4, b: &Aabb, pad: f32) -> Option<(usize, usize, u32)> {
    let center = matrix * Vec3::from(b.center).extend(1.);
    let e = b.half_extents;
    let radius = matrix.x_axis.abs() * e.x + matrix.y_axis.abs() * e.y + matrix.z_axis.abs() * e.z;
    let lo = center - radius;
    let hi = center + radius;
    if hi.w <= 0. {
        return None;
    }
    let bounds = |a: f32, b: f32, n: f32| {
        let start = a / if a < 0. { lo.w.max(0.0001) } else { hi.w };
        let stop = b / if b > 0. { lo.w.max(0.0001) } else { hi.w };
        (
            ((start * 0.5 + 0.5 - pad) * n).clamp(0., n) as usize,
            ((stop * 0.5 + 0.5 + pad) * n).ceil().clamp(0., n) as usize,
        )
    };
    let (x, r) = bounds(lo.x, hi.x, 32.);
    let (y, t) = bounds(lo.y, hi.y, 24.);
    if x >= r || y >= t {
        return None;
    }
    Some((y, t, (u32::MAX << x) & (u32::MAX >> (32 - r))))
}

/// Small plants. Far away they are lost between the waves.
#[derive(Component)]
pub(super) struct Low;

#[allow(clippy::type_complexity)] // Bevy queries
pub(super) fn cull(
    mut mirror: Single<(&Transform, &Projection, &mut Camera), With<Mirror>>,
    main: Single<(&Transform, &Projection, &Camera), MainCamera>,
    water: Res<Footprint>,
    mut scenery: Query<
        (&Aabb, &GlobalTransform, &mut Visibility, Has<Low>),
        With<MeshMaterial3d<Scenery>>,
    >,
) {
    let (eye, lens, cam) = &mut *mirror;
    if !cam.is_active {
        return;
    }
    let vp = lens.get_clip_from_view() * eye.compute_matrix().inverse();
    let (player, projection, view) = *main;
    // A fresh perspective projection can still have a 1:1 aspect during Update.
    let mut projection = projection.clone();
    if let Projection::Perspective(p) = &mut projection {
        p.aspect_ratio = view
            .physical_viewport_size()
            .filter(|s| s.x > 0 && s.y > 0)
            .map_or(p.aspect_ratio.max(16. / 9.), |s| s.x as f32 / s.y as f32);
    }
    let screen = projection.get_clip_from_view() * player.compute_matrix().inverse();
    let mut mask = Mask::default();
    let mut visible_water = false;
    for b in &water.0 {
        // Only visible water triangles can sample the mirror. Keep a guard
        // band for projection jitter and the wave warp at the screen edge.
        if rect(screen, b, 0.025).is_none() {
            continue;
        }
        visible_water = true;
        if let Some((y, t, bits)) = rect(vp, b, 0.022) {
            for row in &mut mask.0[y..t] {
                *row |= bits;
            }
        }
    }
    if !visible_water {
        cam.is_active = false;
        return;
    }
    for (bounds, transform, mut visible, low) in &mut scenery {
        let mut b = *bounds;
        b.half_extents += bevy::math::Vec3A::splat(1.6);
        let far = low
            && Vec3::from(b.center)
                .xz()
                .distance_squared(eye.translation.xz())
                > 64. * 64.;
        let hit = !far
            && rect(vp * transform.compute_matrix(), &b, 0.002)
                .is_some_and(|(y, t, bits)| mask.0[y..t].iter().any(|v| v & bits != 0));
        visible.set_if_neq(if hit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[test]
fn a_water_patch_covers_its_own_projection() {
    let b = Aabb::from_min_max(Vec3::splat(-0.1), Vec3::splat(0.1));
    let (y, t, x) = rect(Mat4::IDENTITY, &b, 0.022).unwrap();
    assert!(y < 12 && t > 12 && x & (1 << 16) != 0);
    assert!(rect(Mat4::from_translation(Vec3::X * 3.), &b, 0.022).is_none());
}
