//! A single mesh for the exposed veins of the occupied cave and a local lamp.
use super::*;

pub fn tint(m: Mineral) -> Vec3 {
    use Mineral::*;
    match m {
        Iron => Vec3::new(0.73, 0.31, 0.145),
        Copper => Vec3::new(0.12, 0.73, 0.53),
        Gold => Vec3::new(1., 0.70, 0.128),
        Silver => Vec3::new(0.75, 0.83, 0.92),
        Coal => Vec3::new(0.135, 0.15, 0.19),
        Quartz => Vec3::new(0.81, 0.67, 0.95),
    }
}
mod pile;

// Six faces parallel to the growth axis, capped by a short six-sided
// termination. Per-face normals keep the reflections from turning round.
fn prism(m: &mut landscape::Batch, base: Vec3, growth: Vec3, radius: f32, rgb: Vec3, phase: f32) {
    let axis = growth.normalize_or(Vec3::Y);
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let ring = |i: usize| {
        let angle = phase + (i % 6) as f32 * std::f32::consts::TAU / 6.;
        (u * angle.cos() + v * angle.sin()) * radius
    };
    let shoulder = base + growth * 0.74;
    let tip = base + growth + u * (0.17 * radius);
    for k in 0..6 {
        let (a, b) = (ring(k), ring(k + 1));
        let (p, q, s, t) = (base + a, base + b, shoulder + a * 0.86, shoulder + b * 0.86);
        for (points, levels) in [
            ([p, q, t], [0., 0., 0.73]),
            ([p, t, s], [0., 0.73, 0.73]),
            ([s, t, tip], [0.73, 0.73, 1.]),
        ] {
            let [a, b, c] = points;
            let normal = (b - a).cross(c - a).normalize_or(axis);
            let col = rgb * (0.75 + 0.22 * (phase + 5. * k as f32).cos());
            for (point, h) in points.into_iter().zip(levels) {
                // Fractional class encodes the two edges of the facet.
                let side = if point == q || point == t {
                    0.4
                } else if point == tip {
                    0.2
                } else {
                    0.
                };
                m.mineral_vertex(point, normal, col, 1. + side, h);
            }
        }
    }
}

// Only mineable quartz grows large druses. Crystal habit and colour are
// stable for the host bed, including on re-entry after an origin change.
fn druse(
    m: &mut landscape::Batch,
    base: Vec3,
    id: NodeId,
    depth: f32,
    zone: biome::Zone,
    clearance: f32,
    damage: u8,
) {
    use biome::Zone::*;
    let roll = |s| land().hash(id.x, id.z, s);
    let cool = matches!(zone, Alpine | Taiga | Polar | Tundra);
    let iron = matches!(zone, Badlands | Desert | Savanna);
    let rich = smooth((depth - 15.) / 38.) * (if cool { 1. } else { 0.72 }) + 0.23 * roll(782);
    let stone = if iron {
        Vec3::new(0.98, 0.59, 0.205)
    } else if rich > 0.55 && roll(433) > 0.42 {
        Vec3::new(0.61, 0.31, 0.92)
    } else {
        Vec3::new(0.33, 0.78, 0.91)
    };
    let scale = (0.53 + 1.68 * rich).min((clearance - 1.17).max(0.54));
    for k in 0..(12 + (10. * rich) as u64) {
        // Lose the exposed central crystals first. Keep the orientations
        // and colours of the remaining prisms fixed through each strike.
        if (damage >= 1 && k % 3 == 0) || (damage >= 2 && k % 3 == 1) {
            continue;
        }
        let angle = k as f32 * 2.39996 + roll(500 + k) * 0.57;
        let spread = if k == 0 { 0. } else { roll(600 + k).sqrt() };
        let out = Vec3::new(angle.cos(), 0., angle.sin()) * spread;
        let growth = scale * (1. - 0.68 * spread) * (0.63 + 0.41 * roll(632 + k));
        let root = base + out * 0.48 + Vec3::Y * (0.29 - 0.17 * spread);
        let axis = Vec3::Y + out * (0.46 + 0.83 * roll(990 + k));
        let size = (0.087 + 0.115 * roll(777 + k)) * (0.71 + 0.53 * rich);
        prism(
            m,
            root,
            axis * growth,
            size,
            stone.lerp(Vec3::ONE, roll(824 + k) * 0.46),
            angle,
        );
    }
}

#[derive(Default)]
pub struct DisplayState {
    mesh: Option<Entity>,
    lamp: Option<Entity>,
    reflected: Option<Entity>,
    stamp: Option<(Cave, IVec2, u64)>,
    beds: Vec<pile::Bed>,
    damage: [u8; deposits::MAX],
}
pub fn display(
    mut commands: Commands,
    c: Res<direct::Control>,
    session: Res<SimulationSession>,
    (player, timber): (Res<market::Player>, Option<Res<timber::Timber>>),
    mut cache: Local<DisplayState>,
    mut meshes: ResMut<Assets<Mesh>>,
    (chunks, day): (Res<landscape::Chunks>, Option<Res<daylight::Day>>),
) {
    let Some(v) = c.cave else {
        for e in [cache.mesh.take(), cache.lamp.take(), cache.reflected.take()]
            .into_iter()
            .flatten()
        {
            commands.entity(e).try_despawn();
        }
        cache.stamp = None;
        return;
    };
    let Some(stone) = &chunks.stone else {
        return;
    };
    let world = session.0.world();
    let Some(actor) = world.spatial_state(&direct::actor(player.index)) else {
        return;
    };
    let at = c.local(actor.position());
    let (floor, roof) = c.cavern(v, at.x, at.y);
    let uv = v.position(actor.position());
    let deep = smooth((v.depth(uv) - 9.) / 53.);
    let sky = v.daylight(uv);
    let sun = day.as_deref().map_or(1., |d| d.light);
    // Ease the lamp back over the miner near the walls. Otherwise it can
    // end up inside a pillar or light a nearby wet surface at point range.
    let space = smooth((v.width(uv) - 2.05) / 2.6);
    let offset = at + (v.right().as_vec2() * 0.82 - v.axis.as_vec2() * 0.56) * space;
    let light = Transform::from_xyz(offset.x, (floor + 2.68).min(roof - 0.43), offset.y);
    if let Some(e) = cache.lamp {
        commands.entity(e).insert(light);
    } else {
        cache.lamp = Some(
            commands
                .spawn((
                    PointLight {
                        color: Color::srgb(1., 0.81, 0.58),
                        intensity: 155000.,
                        range: 16.,
                        radius: 1.08,
                        shadows_enabled: false,
                        ..default()
                    },
                    light,
                ))
                .id(),
        );
    }
    // One soft fill follows the miner through the bends. Keep both lights
    // on the occupied floor, even directly under another room.
    let hall = at + v.axis.as_vec2() * if v.level == 1 { -6.4 } else { 6.4 };
    let hall = hall.lerp(c.local(v.point(14., 0.)), sky);
    let (low, high) = c.cavern(v, hall.x, hall.y);
    let clearance = (high - low).clamp(0., 8.);
    let bounce = Transform::from_xyz(
        hall.x,
        (low + clearance * 0.56).clamp(floor + 1.37, roof.max(floor + 2.) - 0.61),
        hall.y,
    );
    let fill = PointLight {
        color: Color::srgb(0.56 + sky * 0.22, 0.79 + sky * 0.12, 0.97),
        intensity: (312000. - 142000. * deep + 65000. * sky * sun)
            * (0.29 + 0.71 * smooth((clearance - 2.1) / 4.6))
            * (1. - 0.84 * sky * (1. - sun)),
        range: 27. - 6. * deep,
        radius: 2.9,
        shadows_enabled: false,
        ..default()
    };
    if let Some(e) = cache.reflected {
        commands.entity(e).insert((bounce, fill));
    } else {
        cache.reflected = Some(commands.spawn((bounce, fill)).id());
    }
    let stamp = (v, c.origin, land().0);
    let changed = cache.stamp != Some(stamp);
    let mut damage = [0; deposits::MAX];
    for (i, (id, _)) in v.seams().enumerate() {
        damage[i] = if world.harvest.exhausted(id) {
            3
        } else {
            timber.as_deref().map_or(0, |t| t.mining_progress(id))
        };
    }
    if !changed && cache.damage == damage {
        return;
    }
    if changed {
        cache.beds.clear();
        cache
            .beds
            .extend(v.seams().map(|(id, _)| pile::Bed::new(&c, v, id)));
        cache.stamp = Some(stamp);
    }
    cache.damage = damage;
    if let Some(e) = cache.mesh.take() {
        commands.entity(e).try_despawn();
    }
    let mut m = landscape::Batch::default();
    let zone = planet::site(v.mouth.x, v.mouth.y).zone();
    for ((bed, (id, ore)), hits) in cache.beds.iter().zip(v.seams()).zip(damage) {
        bed.draw(
            &mut m,
            id,
            ore,
            hits,
            v.depth(v.position(id.position())),
            zone,
        );
    }
    if m.vertex_count() > 0 {
        cache.mesh = Some(
            commands
                .spawn((
                    Mesh3d(meshes.add(m.mesh())),
                    MeshMaterial3d(stone.clone()),
                    Name::new("Mineable veins"),
                ))
                .id(),
        );
    }
}
