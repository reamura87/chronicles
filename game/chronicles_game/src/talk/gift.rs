//! What is given from hand to hand: a flower with its petals and leaves, and
//! a golden ring with a stone. Both are built here, and lie where
//! `chronicles_motion::together::gift` says the hand has them.
use super::*;
use bevy::render::mesh::Indices;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::PrimitiveTopology;
use bevy::render::view::RenderLayers;
use chronicles_motion::together::Deed;
use chronicles_motion::together::Gift;
use std::f32::consts::TAU;

#[derive(Default)]
struct Shape {
    at: Vec<[f32; 3]>,
    tint: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Shape {
    /// A net of `u` by `v` points.
    fn net(&mut self, u: usize, v: usize, p: impl Fn(f32, f32) -> (Vec3, Vec3)) {
        let first = self.at.len() as u32;
        for i in 0..=u {
            for k in 0..=v {
                let (at, c) = p(i as f32 / u as f32, k as f32 / v as f32);
                self.at.push(at.into());
                self.tint.push([c.x, c.y, c.z, 1.]);
            }
        }
        let row = v as u32 + 1;
        for i in 0..u as u32 {
            for k in 0..v as u32 {
                let a = first + i * row + k;
                self.index
                    .extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.tint)
        .with_inserted_indices(Indices::U32(self.index));
        mesh.compute_smooth_normals();
        mesh
    }
}

/// Along +y, the bloom above and looking a little toward +z.
fn flower() -> Mesh {
    let mut s = Shape::default();
    let green = Vec3::new(0.10, 0.26, 0.06);
    let stem = |t: f32| Vec3::new(0.006 * (t * 5.).sin(), -0.10 + 0.25 * t, 0.030 * t * t);
    s.net(14, 6, |t, a| {
        let r = 0.0021 * (1.15 - 0.3 * t);
        let a = a * TAU;
        (stem(t) + Vec3::new(r * a.cos(), 0., -r * a.sin()), green)
    });
    for (from, way) in [(0.55, 0.6_f32), (0.70, 3.6)] {
        let out = Vec3::new(way.cos(), 0.55, way.sin()).normalize();
        let across = out.cross(Vec3::Y).normalize();
        s.net(6, 4, |t, k| {
            let wide = 0.011 * (std::f32::consts::PI * t.powf(0.8)).sin();
            let k = 2. * k - 1.;
            let bend = Vec3::Y * (-0.018 * t * t + 0.004 * k * k);
            (
                stem(from) + out * 0.048 * t + across * wide * k + bend,
                green * (1. + 0.5 * k.abs()),
            )
        });
    }
    let heart = stem(1.);
    let face = Quat::from_rotation_x(0.75);
    // Two rings of petals, the inner one smaller and more upright.
    for (n, long, lift, turn, deep) in [(7, 0.034, 0.25, 0., 1.), (6, 0.024, 0.85, 0.4, 0.8)] {
        for p in 0..n {
            let a = TAU * (p as f32 + turn) / n as f32;
            let out = Vec3::new(a.cos(), 0., a.sin());
            let across = out.cross(Vec3::Y);
            s.net(6, 4, |t, k| {
                let k = 2. * k - 1.;
                let wide = 0.42 * long * (0.25 + (std::f32::consts::PI * (0.12 + 0.80 * t)).sin());
                let up = lift * long * (t - 0.45 * t * t) + 0.10 * long * k * k;
                let at = out * long * t * (1. - 0.25 * lift) + across * wide * k + Vec3::Y * up;
                let rose = Vec3::new(0.80, 0.10, 0.20).lerp(Vec3::new(0.93, 0.48, 0.52), t);
                (heart + face * at, rose * deep)
            });
        }
    }
    s.net(5, 9, |t, a| {
        let (r, a) = (0.0072 * (1.57 * t).sin(), a * TAU);
        let at = Vec3::new(r * a.cos(), 0.004 + 0.005 * (1.57 * t).cos(), r * a.sin());
        (heart + face * at, Vec3::new(0.86, 0.58, 0.10))
    });
    s.mesh()
}

/// The inside of the ring, a little larger than life: it has to be seen.
const RING: f32 = 0.0103;

/// Its hole along z and the stone at +y.
fn band() -> Mesh {
    let mut s = Shape::default();
    s.net(28, 8, |a, b| {
        let (a, b) = (a * TAU, b * TAU);
        let r = RING + 0.0016 * b.cos();
        let at = Vec3::new(r * a.sin(), r * a.cos(), 0.0021 * b.sin());
        (at, Vec3::new(1., 0.74, 0.32))
    });
    s.mesh()
}

fn stone() -> Mesh {
    let mut s = Shape::default();
    // Cut: a flat table, a girdle and a point.
    let rings = [(0.0044, 0.0024), (0.0030, 0.0043), (-0.0030, 0.)];
    s.net(2, 8, |t, a| {
        let (y, r) = rings[(t * 2.).round() as usize];
        let a = a * TAU;
        let at = Vec3::new(r * a.cos(), RING + 0.0034 + y, -r * a.sin());
        (at, Vec3::ONE)
    });
    s.net(1, 8, |t, a| {
        let (r, a) = (0.0024 * t, a * TAU);
        let at = Vec3::new(r * a.cos(), RING + 0.0078, -r * a.sin());
        (at, Vec3::ONE)
    });
    let mut mesh = s.mesh();
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    mesh
}

#[derive(Component)]
pub(super) struct Given(Gift);

pub(super) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let layers = RenderLayers::layer(0).with(1);
    let petals = materials.add(StandardMaterial {
        perceptual_roughness: 0.62,
        reflectance: 0.3,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let gold = materials.add(StandardMaterial {
        metallic: 0.85,
        perceptual_roughness: 0.22,
        emissive: LinearRgba::rgb(0.10, 0.06, 0.012),
        ..default()
    });
    let clear = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.93, 1.),
        perceptual_roughness: 0.06,
        reflectance: 0.9,
        emissive: LinearRgba::rgb(0.16, 0.22, 0.28),
        ..default()
    });
    commands.spawn((
        Given(Gift::Flower),
        Mesh3d(meshes.add(flower())),
        MeshMaterial3d(petals),
        Visibility::Hidden,
        layers.clone(),
        Name::new("Flower"),
    ));
    commands
        .spawn((
            Given(Gift::Ring),
            Mesh3d(meshes.add(band())),
            MeshMaterial3d(gold),
            Visibility::Hidden,
            layers.clone(),
            Name::new("Ring"),
        ))
        .with_child((Mesh3d(meshes.add(stone())), MeshMaterial3d(clear), layers));
}

/// Puts them into the hand that has them now, the player's pair first.
pub(super) fn follow(
    together: Res<Together>,
    player: Option<Res<market::Player>>,
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut gifts: Query<(&Given, &mut Transform, &mut Visibility)>,
) {
    let me = player.map_or(0, |p| p.index);
    let gives = |p: &&Pair| p.begun() && matches!(p.common.deed, Deed::Flower | Deed::Ring);
    for (given, mut place, mut seen) in &mut gifts {
        let of = |p: &Pair| {
            p.who().into_iter().enumerate().find_map(|(part, i)| {
                let (_, pose) = poses
                    .iter()
                    .find(|(r, _)| roster::index_of(&r.0) == Some(i))?;
                pose.gift(&p.common, part).filter(|(g, _)| *g == given.0)
            })
        };
        let mut all = together.pairs.iter().filter(gives);
        let mine = together.pair(me).map(|(p, _)| p).filter(gives);
        let at = mine.and_then(of).or_else(|| all.find_map(of));
        seen.set_if_neq(if at.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some((_, at)) = at {
            place.set_if_neq(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_given_is_small_and_whole() {
        for (mesh, most) in [(flower(), 0.32), (band(), 0.03), (stone(), 0.03)] {
            let at = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3())
                .unwrap();
            assert!(at.len() > 20);
            assert!(at.iter().flatten().all(|v| v.is_finite()));
            let high = at.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            let low = at.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            assert!(high - low < most && high > low);
        }
    }
}
