use super::*;
use landscape::Batch;
use std::f32::consts::TAU;

// Tapered cross-sections with per-facet grain and ambient darkening.
fn spindle(b: &mut Batch, a: Vec3, z: Vec3, width: f32, flat: f32, col: Vec3, rough: f32) {
    let axis = z - a;
    let dir = axis.normalize();
    let u = dir.any_orthonormal_vector();
    let v = dir.cross(u);
    let point = |i: usize, j: usize| {
        let t = i as f32 / 6.;
        let angle = (j % 10) as f32 * TAU / 10.;
        let r = (t * TAU * 0.5).sin().max(0.) * (1. + rough * (angle * 3. + t * 5.).sin());
        let radial = u * angle.cos() + v * angle.sin() * flat;
        let p = a + axis * t + radial * r * width;
        let n = (u * angle.cos()
            + v * angle.sin() / flat
            + dir * ((t - 0.5) * 4. * width / axis.length()))
        .normalize();
        (
            p,
            n,
            col * (0.70 + 0.26 * t + 0.12 * angle.cos() + 0.08 * (5. * angle + t * 4.).sin()),
        )
    };
    for i in 0..6 {
        for j in 0..10 {
            let (a, b1, c, d) = (
                point(i, j),
                point(i, j + 1),
                point(i + 1, j + 1),
                point(i + 1, j),
            );
            for (p, n, k) in [a, b1, c, a, c, d] {
                b.vertex(p, n, k);
            }
        }
    }
}

// Uneven, tapering bark with pale exposed end grain.
fn stick(b: &mut Batch, start: Vec3, end: Vec3, radius: f32, bark: Vec3) {
    let axis = (end - start).normalize();
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let mut prev = [Vec3::ZERO; 10];
    for i in 0..=5 {
        let t = i as f32 / 5.;
        let center = start.lerp(end, t) + v * (0.012 * (t * TAU).sin());
        let ring: [Vec3; 10] = std::array::from_fn(|j| {
            let angle = j as f32 * TAU / 10.;
            center
                + (u * angle.cos() + v * angle.sin())
                    * radius
                    * (1. - t * 0.38 + 0.12 * (angle * 4. + t).sin())
        });
        for j in 0..10 {
            let k = (j + 1) % 10;
            if i > 0 {
                let col = bark * (0.76 + 0.23 * (j as f32 * 4.1 + t).sin());
                for p in [prev[j], prev[k], ring[k], prev[j], ring[k], ring[j]] {
                    let normal = (ring[j] + ring[k] - center * 2.).normalize();
                    b.vertex(p, normal, col);
                }
            }
            if i == 0 || i == 5 {
                let (a, z, n) = if i == 0 { (k, j, -axis) } else { (j, k, axis) };
                for p in [center, ring[a], ring[z]] {
                    b.vertex(p, n, Vec3::new(0.72, 0.47, 0.22));
                }
            }
        }
        prev = ring;
    }
}

/// The same things where they lie in the ordinary world.
pub(crate) fn loose(kind: chronicles_core::harvest::load::Loose) -> Mesh {
    use chronicles_core::harvest::load::Loose;
    object(match kind {
        Loose::Branch => Branch,
        Loose::Stone => Stone,
        Loose::Fruit => Fruit,
        Loose::Fibre | Loose::Clay => Fibre,
    })
}

fn object(k: Kind) -> Mesh {
    let mut b = Batch::default();
    let bark = Vec3::new(0.44, 0.22, 0.074);
    let leaf = Vec3::new(0.19, 0.39, 0.05);
    match k {
        Branch => {
            for (a, z) in [
                ((-0.51, 0.06, 0.), (0.26, 0.094, 0.06)),
                ((0.09, 0.08, 0.04), (0.48, 0.12, -0.15)),
                ((0.11, 0.08, 0.04), (0.42, 0.11, 0.16)),
            ] {
                stick(
                    &mut b,
                    a.into(),
                    z.into(),
                    if a.0 < 0. { 0.043 } else { 0.03 },
                    bark,
                );
            }
        }
        Stone => {
            spindle(
                &mut b,
                Vec3::new(-0.02, -0.035, 0.),
                Vec3::new(0.03, 0.28, 0.),
                0.223,
                0.74,
                Vec3::new(0.44, 0.47, 0.50),
                0.15,
            );
        }
        Fibre | Fruit => {
            let fruit = k == Fruit;
            // A curved, folded rosette. Keep the ripe heads and dry fibre
            // tips distinct in the grass without using a solid yellow fan.
            for i in 0..if fruit { 17 } else { 32 } {
                let a = 2.39996 * i as f32;
                let radial = Vec3::new(a.cos(), 0., a.sin());
                let side = radial.cross(Vec3::Y);
                let habit = 0.5 + 0.5 * (a * 4.).cos();
                let reach = 0.13 + 0.29 * habit;
                let height = (0.74 - 0.28 * habit) * if fruit { 0.77 } else { 1.18 };
                let width = if fruit { 0.064 } else { 0.018 } * (1. + 0.19 * a.sin());
                let color = if fruit {
                    leaf
                } else {
                    Vec3::new(0.41, 0.35, 0.09)
                };
                let center = |t: f32| {
                    radial * reach * t * t
                        + Vec3::Y * height * t * (1. - 0.48 * habit * t * t)
                        + side * (0.046 * a.sin() * t)
                };
                let point = |t: f32, edge: f32| {
                    let across = side + radial * t * a.cos() * 0.54;
                    let span = width * (1. - t) * (0.25 + 3.2 * t);
                    let normal =
                        (Vec3::Y * (0.24 + 1.4 * t) - radial + across * (0.53 * edge)).normalize();
                    let p = center(t) + (across * edge - normal * (0.28 * edge.abs())) * span;
                    let pigment = color.lerp(
                        Vec3::new(0.61, 0.46, 0.16),
                        t * t * if fruit { 0.11 } else { 0.83 },
                    );
                    (
                        p,
                        normal,
                        pigment * (0.31 + 0.69 * t + 0.16 * (1. - edge.abs())),
                    )
                };
                for j in 0..6 {
                    let (t, u) = (j as f32 / 6., (j + 1) as f32 / 6.);
                    for edge in [-1., 1.] {
                        let (a, b1, c, d) =
                            (point(t, 0.), point(t, edge), point(u, edge), point(u, 0.));
                        for (p, n, k) in [a, b1, d, d, b1, c] {
                            b.vertex(p, n, k);
                        }
                    }
                }
                if fruit && i % 3 == 0 {
                    let p = center(0.85) + Vec3::Y * 0.035;
                    for j in 0..3 {
                        let q = p
                            + side * (j as f32 - 1.) * 0.047
                            + radial * (0.033 * (a + j as f32).cos());
                        let r = 0.034 + 0.007 * (a + j as f32).sin();
                        spindle(
                            &mut b,
                            q - Vec3::Y * r,
                            q + Vec3::Y * r,
                            r,
                            0.96,
                            Vec3::new(0.56, 0.038, 0.015) * (0.84 + 0.26 * q.x),
                            0.024,
                        );
                    }
                }
            }
        }
    }
    // Keep the roots pinned. Wood and stone retain rigid weights.
    if matches!(k, Fibre | Fruit) {
        b.wind(0, Vec3::ZERO, if k == Fibre { 0.78 } else { 0.52 });
    }
    b.project_uv(|_| ground_art::NEUTRAL);
    b.mesh()
}

pub(crate) fn axe(binding: bool) -> Mesh {
    let mut b = Batch::default();
    if binding {
        for i in 0..7 {
            let y = 0.479 + i as f32 * 0.016;
            let z = 0.01 + (i as f32 * 1.4).sin() * 0.012;
            for side in [-1., 1.] {
                spindle(
                    &mut b,
                    Vec3::new(0., y - 0.015, -0.053),
                    Vec3::new(side * 0.05, y, z),
                    0.012,
                    1.,
                    Vec3::new(0.47, 0.28, 0.09),
                    0.,
                );
                spindle(
                    &mut b,
                    Vec3::new(side * 0.05, y, z),
                    Vec3::new(0., y + 0.013, 0.082),
                    0.012,
                    1.,
                    Vec3::new(0.57, 0.34, 0.11),
                    0.,
                );
            }
        }
    } else {
        // Flaked wedge with an irregular ridge, a blunt poll and thin cutting lip.
        let mut prev = None;
        for (z, w, h) in [
            (-0.078, 0.014, 0.025),
            (-0.032, 0.035, 0.05),
            (0.045, 0.038, 0.059),
            (0.118, 0.019, 0.074),
            (0.155, 0.001, 0.069),
        ] {
            let ring: [Vec3; 10] = std::array::from_fn(|i| {
                let a = i as f32 * TAU / 10.;
                Vec3::new(w * a.cos(), 0.535 + h * a.sin(), z + 0.005 * (a * 3.).sin())
            });
            if let Some(last) = prev {
                let last: [Vec3; 10] = last;
                for j in 0..10 {
                    let k = (j + 1) % 10;
                    for [a, b1, c] in [[last[j], last[k], ring[k]], [last[j], ring[k], ring[j]]] {
                        let n = (b1 - a).cross(c - a).normalize();
                        for p in [a, b1, c] {
                            b.vertex(
                                p,
                                n,
                                Vec3::new(0.18, 0.208, 0.23) * (0.95 + z * 2. + n.y * 0.22),
                            );
                        }
                    }
                }
            }
            if prev.is_none() || z == 0.155 {
                for j in 0..10 {
                    let k = (j + 1) % 10;
                    let (a, b1, n) = if z < 0. {
                        (k, j, -Vec3::Z)
                    } else {
                        (j, k, Vec3::Z)
                    };
                    for p in [Vec3::new(0., 0.535, z), ring[a], ring[b1]] {
                        b.vertex(p, n, Vec3::new(0.17, 0.19, 0.21));
                    }
                }
            }
            prev = Some(ring);
        }
    }
    b.mesh()
}

/// A thing on the ground and the place and kind it is shown for.
type Placed = (Entity, Option<(i32, i32, Kind)>);

#[derive(Default)]
pub(crate) struct Art {
    entities: Vec<Placed>,
    models: [Handle<Mesh>; 4],
    mat: Handle<breeze::Foliage>,
    clock: u64,
    ring: Option<Entity>,
    origin: IVec2,
    elapsed: f32,
}
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(crate) fn draw(
    mut commands: Commands,
    mut art: Local<Art>,
    control: Res<direct::Control>,
    t: Res<timber::Timber>,
    sim: Res<SimulationSession>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut foliage: ResMut<Assets<breeze::Foliage>>,
    mut items: Query<(&mut Visibility, &mut Transform, &mut Mesh3d)>,
    time: Res<Time>,
) {
    let Some(n) = &t.night else { return };
    let Some(state) = sim.0.world().spatial_state(&direct::actor(0)) else {
        return;
    };
    let p = state.position();
    if art.ring.is_none() {
        let models = [Branch, Stone, Fibre, Fruit].map(|kind| meshes.add(object(kind)));
        let mat = foliage.add(breeze::Foliage {
            base: StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.83,
                cull_mode: None,
                reflectance: 0.22,
                ..default()
            },
            extension: default(),
        });
        art.models = models;
        art.mat = mat;
        art.ring = Some(
            commands
                .spawn((
                    Mesh3d(meshes.add(Torus::new(0.327, 0.34))),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: Color::srgb(0.96, 0.79, 0.45),
                        unlit: true,
                        ..default()
                    })),
                    Visibility::Hidden,
                ))
                .id(),
        );
        return;
    }
    if !sim.0.is_paused() {
        art.elapsed += time.delta_secs().min(0.1);
    }
    let focus = n
        .nearest(p, false)
        .filter(|(_, f)| forage::distance(f.point, p) <= 400);
    while art.entities.len() < n.finds.len() {
        let entity = commands
            .spawn((
                Mesh3d(art.models[0].clone()),
                MeshMaterial3d(art.mat.clone()),
                Visibility::Hidden,
            ))
            .id();
        art.entities.push((entity, None));
    }
    for &(e, _) in &art.entities[n.finds.len()..] {
        if let Ok((mut vis, _, _)) = items.get_mut(e) {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
    for (i, f) in n.finds.iter().enumerate() {
        let Some(&(e, previous)) = art.entities.get(i) else {
            continue;
        };
        let Ok((mut vis, mut tr, mut model)) = items.get_mut(e) else {
            continue;
        };
        if f.taken || forage::distance(f.point, p) > 420 * 420 {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let at = control.local(f.point);
        let key = Some((f.point.x, f.point.z, f.kind));
        if key != previous {
            model.0 = art.models[f.kind as usize].clone();
            art.entities[i].1 = key;
        }
        if key != previous
            || *vis != Visibility::Visible
            || art.origin != control.origin
            || art.clock != control.water.clock / 8
        {
            *vis = Visibility::Visible;
            tr.translation = Vec3::new(at.x, control.ground_y(at.x, at.y) + 0.024, at.y);
            tr.rotation =
                Quat::from_rotation_y(terrain::land().hash(f.point.x, f.point.z, 93) * TAU);
        }
        let t = match &n.motion {
            Some(Motion {
                work: Work::Reach(j),
                age,
                duration,
                ..
            }) if *j == i => terrain::smooth((*age / *duration - 0.52) * 2.1),
            _ => 0.,
        };
        if t > 0. || tr.scale.x != 1. {
            tr.translation.y = control.ground_y(at.x, at.y) + 0.024 + t * 0.47;
            tr.scale = Vec3::splat((1. - t).max(0.001));
        }
    }
    art.clock = control.water.clock / 8;
    art.origin = control.origin;
    if let Ok((mut vis, mut tr, _)) = items.get_mut(art.ring.unwrap()) {
        if let Some((_, f)) = focus {
            let at = control.local(f.point);
            *vis = Visibility::Visible;
            tr.translation = Vec3::new(at.x, control.ground_y(at.x, at.y) + 0.115, at.y);
            tr.scale = Vec3::splat(1.17 + 0.045 * (art.elapsed * 2.5).sin());
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
}
