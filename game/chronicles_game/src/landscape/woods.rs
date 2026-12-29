//! Forests beyond the trees one can tell apart: a few triangles for every
//! crown, on the very spots where the nearer ones are put. The squares they
//! are kept in stay as they are while one walks past them.
use super::*;
use crate::country::{self, Country};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use std::sync::Arc;

/// Four tiles.
const WIDE: i32 = 64;
const REACH: f32 = 680.;
/// No more squares than this are begun in one frame.
const PACE: usize = 6;

struct Patch {
    entity: Entity,
    job: Option<Task<Option<Mesh>>>,
}

#[derive(Default)]
pub(crate) struct Woods {
    of: Option<Arc<Country>>,
    zone: Option<Zone>,
    patches: BTreeMap<(i32, i32), Patch>,
    /// Everything there is to be sought in, the nearest first.
    wanted: Vec<(i32, i32)>,
    middle: Option<IVec2>,
    tick: u64,
}

fn crown(m: &mut Batch, p: Vec3, zone: Zone, luck: f32, snow: f32) {
    let needles = matches!(zone, Zone::Taiga | Zone::Alpine | Zone::Polar);
    let leaf = match zone {
        Zone::Cherry => Vec3::new(0.52, 0.17, 0.26),
        Zone::Taiga | Zone::Alpine | Zone::Polar => Vec3::new(0.026, 0.092, 0.062),
        Zone::Savanna | Zone::Mediterranean => Vec3::new(0.115, 0.165, 0.045),
        Zone::Tropical | Zone::Rainforest => Vec3::new(0.030, 0.125, 0.038),
        _ => Vec3::new(0.050, 0.135, 0.040),
    } * (0.82 + 0.36 * luck);
    let leaf = leaf.lerp(SNOW, 0.05 * snow);
    // Height above the ground, width, and light, from below to the top.
    let (tall, rings): (f32, &[(f32, f32, f32)]) = if needles {
        (7.5 + 6. * luck, &[(0.14, 0.16, 0.50), (0.50, 0.10, 0.85)])
    } else {
        (
            6. + 4.5 * luck,
            &[(0.32, 0.20, 0.42), (0.52, 0.38, 0.72), (0.80, 0.27, 1.02)],
        )
    };
    const SIDES: usize = 6;
    let turn = luck * 17.;
    // No crown is round.
    let rough = |k: usize| (luck * 977. + k as f32 * 2.399).sin();
    let bark = Vec3::new(0.085, 0.060, 0.042);
    let trunk = m.begin_patch();
    for y in [-0.05, rings[0].0 + 0.1] {
        for k in 0..3 {
            let a = turn + k as f32 * std::f32::consts::TAU / 3.;
            let d = Vec3::new(a.cos(), 0., a.sin());
            m.vertex(p + (d * 0.022 + Vec3::Y * y) * tall, d, bark);
        }
    }
    for k in 0..3 {
        let next = (k + 1) % 3;
        m.indices.extend([trunk + k, trunk + 3 + k, trunk + next]);
        m.indices
            .extend([trunk + next, trunk + 3 + k, trunk + 3 + next]);
    }
    m.end_patch();
    let first = m.begin_patch();
    for (j, &(y, r, light)) in rings.iter().enumerate() {
        for k in 0..SIDES {
            let odd = rough(j * SIDES + k);
            let (r, y) = (r * (1. + 0.24 * odd), y + 0.055 * rough(j * SIDES + k + 40));
            let a = turn + k as f32 * std::f32::consts::TAU / SIDES as f32;
            let d = Vec3::new(a.cos(), 0., a.sin());
            let up = if needles { 0.35 } else { (y - 0.4) * 1.4 };
            m.vertex(
                p + (d * r + Vec3::Y * y) * tall,
                (d + Vec3::Y * up).normalize(),
                leaf * light * (1. + 0.12 * odd),
            );
        }
    }
    m.vertex(p + Vec3::Y * tall, Vec3::Y, leaf * 1.12);
    let n = SIDES as u32;
    for k in 0..n {
        let next = (k + 1) % n;
        for r in 0..rings.len() as u32 {
            let low = first + r * n;
            let high = low + n;
            if r + 1 == rings.len() as u32 {
                m.indices.extend([low + k, high, low + next]);
            } else {
                m.indices.extend([low + k, high + k, low + next]);
                m.indices.extend([low + next, high + k, high + next]);
            }
        }
    }
    m.end_patch();
}

/// All trees of one square, measured from its corner.
fn grow(corner: IVec2, forced: Option<Zone>, tick: u64) -> Option<Mesh> {
    let region = land();
    let mut m = Batch::default();
    let bed = |x: i32, z: i32| planet::site(planet::wrap(x), z);
    for t in 0..(WIDE / SIDE) * (WIDE / SIDE) {
        let g = corner + IVec2::new(t % (WIDE / SIDE), t / (WIDE / SIDE)) * SIDE;
        for n in 0..16_u64 {
            // The same throws as in the vista.
            let presence = region.hash(g.x, g.y, 8590 + n);
            let a = region.hash(g.x, g.y, 8500 + n * 3) * SIDE as f32;
            let b = region.hash(g.x, g.y, 8501 + n * 3) * SIDE as f32;
            let p = g + IVec2::new(a as i32, b as i32);
            let cover = region.noise(p.x as f32, p.y as f32, 31., 912);
            if n < 9 && n as f32 > cover * 9. || planet::home(p.x, p.y) {
                continue;
            }
            let mut site = bed(p.x, p.y);
            highlands::activity::apply(&mut site, p, tick);
            if site.summit.growth() < 0.4 {
                continue;
            }
            if site.ocean || site.water > 0. || site.bed <= WATER + 0.39 {
                continue;
            }
            let zone = forced.unwrap_or_else(|| site.zone());
            if zone.bare() || matches!(zone, Zone::Tundra | Zone::Grassland) {
                continue;
            }
            let slope = Vec3::new(
                site.bed - bed(p.x + 4, p.y).bed,
                4.,
                site.bed - bed(p.x, p.y + 4).bed,
            );
            let up = slope.normalize().y;
            if up < 0.56 || (n >= 9 && up > 0.995) {
                continue;
            }
            let hill = zone.hillside(up);
            let density = if matches!(zone, Zone::Plains | Zone::Savanna) {
                0.28
            } else {
                0.83
            };
            let abundance = smooth((cover + density - 0.86 + 0.24 * hill) * 3.5);
            let chance = if n < 9 { abundance } else { abundance * hill };
            if presence >= chance {
                continue;
            }
            if site.bed > highlands::FOOT
                && presence >= highlands::Patch::at(p, site, up).tree_cover()
            {
                continue;
            }
            let luck = region.hash(g.x, g.y, 8503 + n * 3);
            if !country::at(p).is_none_or(|l| l.keeps(l.own(p), luck)) {
                continue;
            }
            let at = (g - corner).as_vec2() + Vec2::new(a, b);
            let tall = region.hash(g.x, g.y, 8502 + n * 3);
            crown(
                &mut m,
                Vec3::new(at.x, site.bed, at.y),
                zone,
                tall,
                site.snow(),
            );
        }
    }
    if m.vertex_count() == 0 {
        return None;
    }
    m.project_neutral();
    let mut mesh = m.mesh();
    mesh.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
    Some(mesh)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    mut commands: Commands,
    mut woods: Local<Woods>,
    chunks: Res<Chunks>,
    control: Option<Res<direct::Control>>,
    rig: Option<Res<CameraRig>>,
    view: Res<viewpoint::View>,
    settings: Option<Res<settings::Settings>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut places: Query<(&mut Transform, &mut Visibility)>,
) {
    let (Some(control), Some(rig), Some(material)) = (control, rig, &chunks.material) else {
        return;
    };
    // Older worlds are seen through the mist they always had.
    let now = country::now().filter(|_| !view.portrait() && control.cave.is_none());
    let same = match (&woods.of, &now) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    if !same || woods.zone != control.zone() {
        for p in std::mem::take(&mut woods.patches).into_values() {
            commands.entity(p.entity).despawn();
        }
        woods.of = now;
        woods.zone = control.zone();
        woods.middle = None;
    }
    if woods.of.is_none() {
        return;
    }
    let (i, j) = terrain::focus(&rig, Some(&view));
    let here = control.global(i * SIDE + SIDE / 2, j * SIDE + SIDE / 2);
    let distance = |k: (i32, i32)| {
        let c = IVec2::new(k.0 * WIDE + WIDE / 2, k.1 * WIDE + WIDE / 2);
        IVec2::new(planet::wrap(c.x - here.x), c.y - here.y)
            .as_vec2()
            .length()
    };
    // The nearer trees end where the vista lets them fade.
    let near = settings.map_or(120., |s| s.render_distance);
    let near = 0.86 * near * (1. + 0.65 * smooth((near - 128.) / 192.));
    let square = IVec2::new(here.x.div_euclid(WIDE), here.y.div_euclid(WIDE));
    let tick = control.water.epoch().tick;
    if tick != woods.tick {
        let prev = woods.tick;
        let count = woods.patches.len();
        woods.patches.retain(|&(i, j), patch| {
            let p = IVec2::new(i, j) * WIDE + IVec2::splat(WIDE / 2);
            if !highlands::activity::changed(p, WIDE, prev, tick) {
                return true;
            }
            commands.entity(patch.entity).despawn();
            false
        });
        if count != woods.patches.len() {
            woods.middle = None;
        }
        woods.tick = tick;
    }
    if woods.middle != Some(square) {
        woods.middle = Some(square);
        let gone: Vec<_> = woods
            .patches
            .keys()
            .filter(|k| distance(**k) > REACH + 2. * WIDE as f32)
            .copied()
            .collect();
        for k in gone {
            if let Some(p) = woods.patches.remove(&k) {
                commands.entity(p.entity).despawn();
            }
        }
        let n = (REACH / WIDE as f32).ceil() as i32;
        let mut wanted: Vec<_> = (-n..=n)
            .flat_map(|a| (-n..=n).map(move |b| (a, b)))
            .map(|(a, b)| {
                let x = planet::wrap((square.x + a) * WIDE).div_euclid(WIDE);
                (x, square.y + b)
            })
            .filter(|k| distance(*k) < REACH && !woods.patches.contains_key(k))
            .collect();
        // Taken from the end.
        wanted.sort_by(|a, b| distance(*b).total_cmp(&distance(*a)));
        woods.wanted = wanted;
    }
    // At a run through the sky nobody looks at single squares.
    let count = if control.fast > 0 { 1 } else { PACE };
    for _ in 0..count {
        let Some(k) = woods.wanted.pop() else { break };
        let zone = woods.zone;
        let corner = IVec2::new(k.0, k.1) * WIDE;
        let job = AsyncComputeTaskPool::get().spawn(async move { grow(corner, zone, tick) });
        let entity = commands
            .spawn((
                Transform::default(),
                Visibility::Hidden,
                Name::new("Far woods"),
            ))
            .id();
        let job = Some(job);
        woods.patches.insert(k, Patch { entity, job });
    }
    for (k, patch) in &mut woods.patches {
        if let Some(mesh) = patch.job.as_mut().and_then(|t| block_on(poll_once(t))) {
            patch.job = None;
            if let Some(mesh) = mesh {
                commands.entity(patch.entity).insert((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material.clone()),
                    bevy::pbr::NotShadowCaster,
                ));
            }
        }
        if let Ok((mut t, mut v)) = places.get_mut(patch.entity) {
            let p = control.local(GroundPoint {
                x: k.0 * WIDE * 10,
                z: k.1 * WIDE * 10,
            });
            if t.translation.x != p.x || t.translation.z != p.y {
                t.translation = Vec3::new(p.x, 0., p.y);
            }
            v.set_if_neq(if distance(*k) > near {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realm::{Belt, begin};
    use chronicles_mind::{culture::CultureKey, era::Era, standing::Standing};

    #[test]
    fn forests_go_on_to_the_horizon_but_not_over_the_fields() {
        let seed = begin(5000, Some(Standing::Town), Some(Belt::Temperate));
        terrain::elsewhere(Some(seed));
        country::enter(Era::Medieval, CultureKey::RiverCurrent);
        let count = |x: i32, z: i32| {
            grow(IVec2::new(x, z) * WIDE, None, 0).map_or(0, |m| {
                assert!(m.indices().unwrap().len() % 3 == 0);
                m.count_vertices()
            })
        };
        let t = std::time::Instant::now();
        // Far from every town there are woods somewhere.
        let g = planet::continents::Globe::new(land());
        let inland = |r: i32| {
            let p = Vec2::from(g.coast) * -(r as f32) / WIDE as f32;
            (p.x as i32, p.y as i32)
        };
        let wild: usize = (20..60)
            .map(|k| inland(k * 100))
            .map(|(x, z)| count(x, z))
            .sum();
        println!("W {wild} in 40 squares, {:?}", t.elapsed());
        assert!(wild > 2000, "{wild}");
        assert!(wild < 40 * 5000, "{wild}");
        terrain::elsewhere(None);
    }
}
