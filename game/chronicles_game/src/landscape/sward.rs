//! Shared opaque blade meshes. Bevy batches equal mesh/material pairs.
//! Only the ring entering the close view needs new transforms.
use super::*;

#[derive(Component)]
pub(crate) struct GrassInstance;

#[derive(Default)]
pub(crate) struct Sward {
    meshes: Vec<Handle<Mesh>>,
    #[allow(clippy::type_complexity)] // the cell, and the grass on it with its detail
    cells: BTreeMap<(i32, i32), (Entity, Option<(Entity, usize)>)>,
    focus: Option<(IVec2, i32)>,
}

// Both LODs share the first three roots of each clump.
fn patch(variant: i32, close: bool) -> Batch {
    let seed = terrain::Region(0x5eed_7261);
    let mut m = Batch::default();
    let green = [
        Vec3::new(0.088, 0.208, 0.056),
        Vec3::new(0.16, 0.263, 0.047),
        Vec3::new(0.23, 0.272, 0.073),
    ][variant as usize];
    // Staggered clumps with separate roots, a broad shoulder and tapered tips.
    for i in 0..36 {
        let rand = |k| seed.hash(i, variant, k);
        let center = Vec3::new(
            ((i % 6) as f32 + rand(0)) / 6. - 0.5,
            -0.024,
            ((i / 6) as f32 + rand(1)) / 6. - 0.5,
        );
        let size = 0.15 + 0.22 * rand(2);
        // Extra blades follow the same patch wind and share the instanced mesh.
        let extra = u64::from(rand(7) < 0.54);
        for j in 0..if close { 8 } else { 3 + extra } {
            let k = 10 + j * 6;
            let (s, c) = (rand(3) * TAU + j as f32 * 2.39996 + rand(k) * 0.54).sin_cos();
            let d = Vec3::new(c, 0., s);
            let side = d.cross(Vec3::Y);
            let h = size * (0.59 + 0.61 * rand(k + 1));
            let root = center + d * (rand(k + 2) * 0.066);
            let bend = d * (0.22 + 0.74 * rand(k + 3)) + Vec3::X * 0.18;
            let pigment = green * (0.91 + rand(k + 4) * 0.88);
            let w = (0.006 + 0.007 * rand(k + 5)) * if close { 1. } else { 1.45 };
            let a = m.begin_patch();
            let steps = if close {
                2 + u32::from(h > 0.31)
            } else {
                1 + u32::from(h > 0.28)
            };
            let twist = rand(k + 4) - 0.5;
            for row in 0..=steps {
                let t = row as f32 / steps as f32;
                let cross = side + d * (twist * t);
                let center = root + h * (Vec3::Y * t + bend * t * t + side * twist * t * t * 0.46);
                let col = pigment.lerp(Vec3::new(0.55, 0.49, 0.19), t * t * 0.32);
                let edges: &[f32] = if row == steps { &[0.] } else { &[-1., 1.] };
                for &edge in edges {
                    let p = center + cross * (w * edge * (1. - 0.67 * t * t));
                    let n = (Vec3::Y * (0.74 + t) + d * (0.46 - 0.27 * t) + cross * edge * 0.28)
                        .normalize();
                    m.vertex(p, n, col * (0.39 + 0.96 * t));
                    m.uv.push(ground_art::blade_uv(edge, t));
                    m.colors.last_mut().unwrap()[3] = 1. - h * t * t;
                }
                let b = a + row * 2;
                if row < steps {
                    m.indices.extend([b, b + 2, b + 1]);
                }
                if row + 1 < steps {
                    m.indices.extend([b + 1, b + 2, b + 3]);
                }
            }
            m.end_patch();
        }
    }
    debug_assert_eq!(m.uv.len(), m.positions.len());
    m
}

fn placement(c: &direct::Control, x: i32, z: i32) -> Option<(usize, Transform)> {
    let g = c.global(x, z);
    let (u, v) = (g.x as f32 + 0.5, g.y as f32 + 0.5);
    let region = land();
    let (zone, h, upland) = if planet::home(g.x, g.y) {
        if c.water.depth(g.x, g.y) > 0.045
            || c.paving.0.contains(&(g.x, g.y))
            || c.earth.steps(g.x, g.y) != 0
            || region.path(u, v) < 1.13
            || region.ocean(u, v) < 4.
        {
            return None;
        }
        (
            c.water.ecology.zone(c.zone(), u, v),
            [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| c.earth.vertex(g.x + i, g.y + j)),
            None,
        )
    } else {
        let sample = c.surface(g);
        if sample.channel
            || !sample.site.exposed_soil()
            || cave::at(g).is_some_and(|v| {
                v.mouth_clear(GroundPoint {
                    x: g.x * 10 + 5,
                    z: g.y * 10 + 5,
                })
            })
        {
            return None;
        }
        (
            c.zone().unwrap_or(sample.site.zone()),
            [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE].map(|o| c.surface(g + o).site.bed),
            (sample.site.bed > highlands::FOOT).then_some(sample.site),
        )
    };
    let (_, density, length, _) = zone.flora();
    match country::at(g).map(|l| l.at(l.own(g) + Vec2::new(u, v) - g.as_vec2())) {
        Some(country::Land::Road(_)) => return None,
        Some(country::Land::Field(f)) if f.crop != country::Crop::Pasture => return None,
        _ => {}
    }
    if zone.bare() || h.iter().any(|&y| y < WATER + 0.03) {
        return None;
    }
    let [a, b, d, e] = h;
    let normal = Vec3::new(a + d - b - e, 2., a + b - d - e).normalize();
    let hill = zone.hillside(normal.y);
    let fits = terrain::smooth((normal.y - 0.69) / 0.15)
        * terrain::smooth((0.19 - (a + e - b - d).abs()) / 0.08);
    let presence = region.hash(g.x, g.y, 8093);
    if fits <= 0. || presence > (density * 1.32 + hill * 0.32).min(1.) * fits {
        return None;
    }
    if let Some(site) = upland {
        let h = highlands::Patch::at(g, site, normal.y);
        if presence >= 1. - h.weight * (1. - h.grass) {
            return None;
        }
    }
    let lush = region.noise(u, v, 3.7, 8372);
    let dry = matches!(zone, Zone::Savanna | Zone::Mediterranean | Zone::Tundra);
    let variant = if dry {
        2
    } else {
        usize::from(region.noise(u, v, 4.8, 101) > 0.51)
    };
    let height = (length * (0.69 + 0.95 * lush + 0.23 * hill)).clamp(0.46, 1.55);
    let yaw = region.hash(g.x, g.y, 8124) * TAU;
    Some((
        variant,
        Transform {
            translation: Vec3::new(x as f32 + 0.5, (b + d) * 0.5, z as f32 + 0.5),
            rotation: Quat::from_rotation_arc(Vec3::Y, normal) * Quat::from_rotation_y(yaw),
            scale: Vec3::new(1., height, 1.),
        },
    ))
}

impl Sward {
    pub(super) fn sync(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        chunks: &Chunks,
        control: &direct::Control,
        eye: Vec3,
        changed: bool,
    ) {
        let center = eye.xz().floor().as_ivec2();
        let radius = if chunks.fast {
            0
        } else {
            match chunks.wood_radius {
                1 => 7,
                2 => 12,
                _ => 17,
            }
        };
        if !changed && self.focus == Some((center, radius)) {
            return;
        }
        self.focus = Some((center, radius));
        let inside =
            |x, z| radius > 0 && (IVec2::new(x, z) - center).length_squared() <= radius * radius;
        let close_radius = match radius {
            7 => 4,
            12 => 5,
            _ => 7,
        };
        let close =
            |x, z| (IVec2::new(x, z) - center).length_squared() <= close_radius * close_radius;
        self.cells.retain(|&(x, z), (parent, id)| {
            if chunks.live.get(&terrain::chunk(x as f32, z as f32)) != Some(&*parent) {
                return false;
            }
            if inside(x, z) {
                if let Some((entity, index)) = id {
                    let next = *index % 3 + 3 * usize::from(close(x, z));
                    if next != *index {
                        commands
                            .entity(*entity)
                            .insert(Mesh3d(self.meshes[next].clone()));
                        *index = next;
                    }
                }
                return true;
            }
            if let Some((entity, _)) = id {
                commands.entity(*entity).despawn();
            }
            false
        });
        if radius == 0 {
            return;
        }
        if self.meshes.is_empty() {
            self.meshes = (0..6)
                .map(|v| {
                    let mut mesh = patch(v % 3, v >= 3).mesh();
                    mesh.generate_tangents()
                        .expect("grass strips have nondegenerate UVs");
                    meshes.add(mesh)
                })
                .collect();
        }
        let Some(mat) = chunks.material.as_ref() else {
            return;
        };
        for z in center.y - radius..=center.y + radius {
            for x in center.x - radius..=center.x + radius {
                if !inside(x, z) || self.cells.contains_key(&(x, z)) {
                    continue;
                }
                let key = terrain::chunk(x as f32, z as f32);
                let Some(&parent) = chunks.live.get(&key) else {
                    continue;
                };
                if chunks.is_far(key) != Some(false) {
                    continue;
                }
                let id = placement(control, x, z).map(|(v, t)| {
                    let index = v + 3 * usize::from(close(x, z));
                    let entity = commands
                        .spawn((
                            GrassInstance,
                            Mesh3d(self.meshes[index].clone()),
                            MeshMaterial3d(mat.clone()),
                            t,
                            ChildOf(parent),
                            bevy::pbr::NotShadowCaster,
                        ))
                        .id();
                    (entity, index)
                });
                self.cells.insert((x, z), (parent, id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grass_is_shared_and_retires_on_paving() {
        let mut app = App::new();
        app.init_resource::<Chunks>()
            .init_resource::<direct::Control>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(CameraRig {
                target: Vec3::ZERO,
                distance: 19.,
            })
            .add_systems(Update, stream);
        app.update();
        let world = app.world_mut();
        let mut grass =
            world.query_filtered::<(Entity, &Mesh3d, &Transform), With<GrassInstance>>();
        let mut handles = std::collections::HashSet::new();
        let mut cells = Vec::new();
        for (id, mesh, t) in grass.iter(world) {
            handles.insert(mesh.0.id());
            cells.push((
                id,
                t.translation.x.floor() as i32,
                t.translation.z.floor() as i32,
            ));
        }
        assert!(cells.len() > 3 && handles.len() <= 6);
        let (id, x, z) = cells[0];
        app.update();
        assert!(app.world().get_entity(id).is_ok());
        app.world_mut()
            .resource_mut::<direct::Control>()
            .paving
            .0
            .insert((x, z));
        app.update();
        assert!(app.world().get_entity(id).is_err());
        assert!(
            grass
                .iter(app.world())
                .all(|(_, _, t)| t.translation.xz().floor() != Vec2::new(x as f32, z as f32))
        );
    }

    #[test]
    fn dense_patches_have_fixed_cost_and_pinned_roots() {
        for v in 0..6 {
            let m = patch(v % 3, v >= 3);
            // Two pinned vertices per blade. The three seeded middle-distance
            // meshes add 23, 19 and 15 blades to the original 108 respectively.
            let roots = 2 * [131, 127, 123, 288, 288, 288][v as usize];
            let min = if v >= 3 { 5 } else { 3 };
            assert!((roots * min / 2..=roots * (min + 2) / 2).contains(&m.vertex_count()));
            assert_eq!(m.indices.len(), (m.vertex_count() - roots) * 3);
            assert_eq!(m.uv.len(), m.vertex_count());
            assert!(m.uv.iter().all(|uv| uv[0] < ground_art::NEUTRAL[0]));
            assert_eq!(m.colors.iter().filter(|c| c[3] == 1.).count(), roots);
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertex_count()));
        }
    }
}
