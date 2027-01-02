//! Keep only shadow casters that can project onto a visible receiver.
//! A shadow map covers a square around a frustum slice. Its corners and the
//! space beyond the eye can contain whole forest stands that never contribute.
use super::*;
use bevy::{
    math::Vec3A,
    pbr::{CascadeShadowConfig, CascadesVisibleEntities, SimulationLightSystems},
    render::{
        camera::CameraProjection,
        primitives::{Aabb, CascadesFrusta},
        view::RenderLayers,
    },
};

pub(crate) fn install(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            skip_unlit_views
                .after(SimulationLightSystems::UpdateLightFrusta)
                .before(SimulationLightSystems::CheckLightVisibility),
            prune.after(SimulationLightSystems::CheckLightVisibility),
        ),
    );
}

// The water camera has its own render layer and uses an unlit silhouette.
// Do not collect scene-wide shadow lists for lights the view cannot receive.
fn skip_unlit_views(
    mirrors: Query<&RenderLayers, With<water_view::mirror::Mirror>>,
    mut lights: Query<(&RenderLayers, &mut CascadesFrusta), With<daylight::KeyLight>>,
) {
    for (layers, mut frusta) in &mut lights {
        frusta
            .frusta
            .retain(|&id, _| mirrors.get(id).map_or(true, |mask| layers.intersects(mask)));
    }
}

#[derive(Clone, Copy)]
struct Plane {
    n: Vec3A,
    abs: Vec3A,
    d: f32,
}

#[derive(Default)]
struct Receivers(Vec<Plane>);

impl Receivers {
    // The set of possible casters is the slice swept infinitely toward the
    // light. Every supporting plane facing away from the sun bounds that set.
    // Silhouette edges give the remaining planes, parallel to the sun rays.
    fn build(&mut self, corners: [Vec3A; 8], to_sun: Vec3A, padding: f32) {
        self.0.clear();
        let mut add = |axis: Vec3A| {
            let Some(n) = axis.try_normalize() else {
                return;
            };
            if self.0.iter().any(|p| p.n.dot(n) > 0.999999) {
                return;
            }
            let d = corners
                .iter()
                .map(|p| p.dot(n))
                .fold(f32::NEG_INFINITY, f32::max);
            self.0.push(Plane {
                n,
                abs: n.abs(),
                d: d + padding,
            });
        };
        for (a, b, c) in [
            (0, 1, 2),
            (4, 5, 6),
            (0, 1, 4),
            (1, 2, 5),
            (2, 3, 6),
            (3, 0, 7),
        ] {
            let n = (corners[b] - corners[a]).cross(corners[c] - corners[a]);
            add(if n.dot(to_sun) > 0. { -n } else { n });
        }
        for i in 0..4 {
            let j = (i + 1) % 4;
            // Corresponding near and far edges have parallel directions.
            for edge in [corners[j] - corners[i], corners[i + 4] - corners[i]] {
                let n = edge.cross(to_sun);
                add(n);
                add(-n);
            }
        }
    }

    fn intersects(&self, center: Vec3A, radius: Vec3A) -> bool {
        self.0
            .iter()
            .all(|p| p.n.dot(center) - p.abs.dot(radius) <= p.d)
    }
}

// Buildings and resident parts have conservative bounds too. Never apply
// these bounds to particle shaders, falling trees or unbounded effects.
type BoundedCasters = (
    Or<(
        With<MeshMaterial3d<breeze::Foliage>>,
        With<MeshMaterial3d<build::Masonry>>,
        With<figure::Part>,
    )>,
    Without<timber::TimberVisual>,
    Without<bevy::render::view::NoFrustumCulling>,
);

fn prune(
    camera: Query<(Entity, &GlobalTransform, &Projection), With<settings::PlayerCamera>>,
    mut lights: Query<
        (
            &GlobalTransform,
            &CascadeShadowConfig,
            &mut CascadesVisibleEntities,
        ),
        With<daylight::KeyLight>,
    >,
    casters: Query<(&GlobalTransform, &Aabb), BoundedCasters>,
    mut volume: Local<Receivers>,
) {
    let Ok((view, eye, projection)) = camera.single() else {
        return;
    };
    let start = match projection {
        Projection::Perspective(p) => p.near.min(0.001),
        Projection::Orthographic(o) => o.near.min(0.),
        _ => return,
    };
    for (light, config, mut visible) in &mut lights {
        let Some(cascades) = visible.entities.get_mut(&view) else {
            continue;
        };
        let to_sun = Vec3A::from(*light.back());
        for (index, (entities, &far)) in cascades.iter_mut().zip(&config.bounds).enumerate() {
            let near = if index == 0 {
                start
            } else {
                config.bounds[index - 1] * (1. - config.overlap_proportion)
            };
            let corners = projection
                .get_frustum_corners(-near, -far)
                .map(|point| eye.affine().transform_point3a(point));
            // Allow for wind, temporal jitter, normal bias and PCF taps. Use the
            // full frustum, including both sides of the cascade blend region.
            volume.build(corners, to_sun, 1.45 + far * 0.018);
            entities.entities.retain(|&id| {
                let Ok((transform, bounds)) = casters.get(id) else {
                    return true;
                };
                let t = transform.affine();
                let center = t.transform_point3a(bounds.center);
                let radius = t.matrix3.abs() * bounds.half_extents;
                volume.intersects(center, radius)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_every_receiver_and_offscreen_tree_on_its_sun_ray() {
        let mut r = Receivers::default();
        let p = PerspectiveProjection {
            aspect_ratio: 16. / 9.,
            ..default()
        };
        let corners = p.get_frustum_corners(-11.2, -42.);
        for x in -8..=8 {
            for z in -8..=8 {
                let sun = Vec3A::new(x as f32, 2., z as f32).normalize();
                r.build(corners, sun, 1.);
                for point in corners {
                    for distance in [0., 8., 120., 550.] {
                        assert!(r.intersects(point + sun * distance, Vec3A::splat(0.1)));
                    }
                }
                assert!(!r.intersects(Vec3A::new(0., -230., 0.), Vec3A::ONE));
            }
        }
    }

    #[test]
    fn rejects_empty_corners_but_keeps_partial_overlaps() {
        let mut r = Receivers::default();
        let p = PerspectiveProjection {
            aspect_ratio: 1.,
            fov: std::f32::consts::FRAC_PI_2,
            ..default()
        };
        r.build(p.get_frustum_corners(-1., -14.), Vec3A::Y, 0.5);
        assert!(!r.intersects(Vec3A::new(10., 7., -2.), Vec3A::ONE));
        assert!(r.intersects(Vec3A::new(10., 40., -2.), Vec3A::splat(5.)));
        assert!(r.intersects(Vec3A::new(0., 60., -7.), Vec3A::ONE));
    }

    #[test]
    fn orthographic_cascades_keep_casters_behind_the_camera_and_in_the_overlap() {
        let mut r = Receivers::default();
        let mut camera = OrthographicProjection::default_3d();
        camera.area = Rect::new(-7., -4., 7., 4.);
        let sun = Vec3A::new(1., 1., 1.).normalize();
        let points = camera.get_frustum_corners(2., -14.);
        r.build(points, sun, 1.);
        for corner in points {
            assert!(r.intersects(corner + 50. * sun, Vec3A::ONE));
        }
        assert!(r.intersects(Vec3A::new(-8., 0., -13.), Vec3A::ONE));
        assert!(!r.intersects(Vec3A::new(-28., 0., -13.), Vec3A::ONE));
    }
}
