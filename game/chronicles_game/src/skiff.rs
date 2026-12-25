//! A single reusable wooden skiff for ocean crossings. The simulation still
//! owns the traveller's global position, including while saving at sea.
use super::*;

#[derive(Component)]
pub struct Skiff;

fn hull() -> Mesh {
    let mut m = landscape::Batch::default();
    let mut panel = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Vec3| {
        for [u, v, w] in [[a, b, c], [c, d, a]] {
            let n = (v - u).cross(w - u).normalize_or_zero();
            for p in [u, v, w] {
                m.vertex(p, n, color);
            }
        }
    };
    let oak = Vec3::new(0.34, 0.155, 0.057);
    let gunwale = Vec3::new(0.60, 0.36, 0.14);
    // Taper both ends and curve the upper strakes up towards the bow.
    for i in 0..24 {
        let a = i as f32 / 12. - 1.;
        let b = a + 1. / 12.;
        let point = |t: f32, h: f32, s: f32| {
            Vec3::new(
                s * (0.025 + 0.72 * (1. - t * t)) * (0.53 + 0.47 * h),
                -0.33 + 0.66 * h + t * t * (0.11 + 0.055 * t),
                t * 2.12,
            )
        };
        for s in [-1., 1.] {
            for k in 0..6 {
                let y = k as f32 / 6.;
                let top = y + 0.16;
                let color = match k {
                    5 => gunwale,
                    4 => Vec3::new(0.035, 0.145, 0.15),
                    _ => oak * (0.68 + y * 0.37 + 0.08 * ((k * 3 + i) as f32).sin()),
                };
                panel(
                    point(a, y, s),
                    point(b, y, s),
                    point(b, top, s),
                    point(a, top, s),
                    color,
                );
                panel(
                    point(a, top, s),
                    point(b, top, s),
                    point(b, top + 0.007, s),
                    point(a, top + 0.007, s),
                    oak * 0.36,
                );
            }
            panel(
                point(a, 1., s),
                point(b, 1., s),
                point(b, 1., s * 0.88),
                point(a, 1., s * 0.88),
                gunwale,
            );
        }
        let deck = |t: f32, s: f32| point(t, 0.61, s).with_y(0.);
        for k in 0..8 {
            let u = k as f32 * 0.25 - 1.;
            panel(
                deck(a, u),
                deck(b, u),
                deck(b, u + 0.242),
                deck(a, u + 0.242),
                oak * (0.83 + 0.11 * (k as f32).cos()),
            );
        }
    }
    for z in [-1.1, 0.86] {
        let seat = |x: f32, d: f32| Vec3::new(x, 0.216, z + d);
        panel(
            seat(-0.51, 0.13),
            seat(-0.51, -0.13),
            seat(0.51, -0.13),
            seat(0.51, 0.13),
            gunwale,
        );
    }
    m.mesh()
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Skiff,
        Mesh3d(meshes.add(hull())),
        MeshMaterial3d(mats.add(StandardMaterial {
            cull_mode: None,
            double_sided: true,
            perceptual_roughness: 0.79,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
    ));
}

pub fn follow(
    player: Res<market::Player>,
    control: Res<direct::Control>,
    view: Res<viewpoint::View>,
    roots: Query<(&ResidentVisual, &Transform), Without<Skiff>>,
    mut skiff: Single<(&mut Transform, &mut Visibility), With<Skiff>>,
) {
    let id = direct::actor(player.index);
    let (hull, visible) = &mut *skiff;
    **visible = Visibility::Hidden;
    if view.portrait() || view.landmark().is_some() {
        return;
    }
    let Some((_, actor)) = roots.iter().find(|(r, _)| r.0 == id) else {
        return;
    };
    let p = actor.translation;
    if !control.afloat(p.x, p.z) {
        return;
    }
    hull.translation = p;
    if control.direction.x != 0 || control.direction.z != 0 {
        let way = control.heading.unwrap_or(Vec2::new(
            control.direction.x as f32,
            control.direction.z as f32,
        ));
        hull.rotation = Quat::from_rotation_y(way.x.atan2(way.y));
    }
    **visible = Visibility::Visible;
}

#[cfg(test)]
#[test]
fn skiff_has_finite_vertices() {
    let mesh = hull();
    assert!(mesh.count_vertices() > 1000);
    assert_eq!(mesh.count_vertices() % 3, 0);
    let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!()
    };
    assert!(p.iter().flatten().all(|v| v.is_finite()));
}
