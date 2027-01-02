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

/// How much of every tree is made.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Detail {
    /// A crown of a few sides.
    #[default]
    Plain,
    /// Boughs with leaves, as they are seen from far away.
    Some,
    All,
}

/// Up to here every leaf counts; a little further they stay as they were.
const FULL: f32 = 230.;

impl Detail {
    fn at(rich: bool, far: f32, was: Self) -> Self {
        let full = FULL + if was == Self::All { WIDE as f32 } else { 0. };
        match (rich, far < full) {
            (false, _) => Self::Plain,
            (true, false) => Self::Some,
            (true, true) => Self::All,
        }
    }
}

struct Patch {
    entity: Entity,
    detail: Detail,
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
    /// Every tree has boughs with leaves.
    rich: bool,
}

fn crown(m: &mut Batch, p: Vec3, zone: Zone, [luck, snow]: [f32; 2], detail: Detail) {
    let needles = matches!(zone, Zone::Taiga | Zone::Alpine | Zone::Polar);
    let leaf = match zone {
        Zone::Cherry => Vec3::new(0.52, 0.17, 0.26),
        Zone::Taiga | Zone::Alpine | Zone::Polar => Vec3::new(0.026, 0.092, 0.062),
        Zone::Savanna | Zone::Mediterranean => Vec3::new(0.115, 0.165, 0.045),
        Zone::Tropical | Zone::Rainforest => Vec3::new(0.030, 0.125, 0.038),
        _ => Vec3::new(0.050, 0.135, 0.040),
    } * (0.82 + 0.36 * luck);
    let leaf = leaf.lerp(SNOW, 0.05 * snow);
    if detail != Detail::Plain {
        return grown(m, p, leaf, needles, luck, detail == Detail::All);
    }
    // Height above the ground, width, and light, from below to the top.
    let (tall, rings): (f32, &[(f32, f32, f32)]) = if needles {
        (7.5 + 6. * luck, &[(0.14, 0.16, 0.50), (0.50, 0.10, 0.85)])
    } else {
        (
            6. + 4.5 * luck,
            &[(0.32, 0.20, 0.42), (0.52, 0.38, 0.72), (0.80, 0.27, 1.02)],
        )
    };
    let sides = 6;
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
        for k in 0..sides {
            let odd = rough(j * sides + k);
            let (r, y) = (r * (1. + 0.24 * odd), y + 0.055 * rough(j * sides + k + 40));
            let a = turn + k as f32 * std::f32::consts::TAU / sides as f32;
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
    let n = sides as u32;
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

/// A tree for those who want to see every one of them: a trunk with boughs,
/// and clumps of leaves on each, so that the sky is seen between them.
fn grown(m: &mut Batch, p: Vec3, leaf: Vec3, needles: bool, luck: f32, all: bool) {
    let own = |k: usize| ((luck * 977. + k as f32 * 78.233).sin() * 43_758.547).rem_euclid(1.);
    let bark = Vec3::new(0.085, 0.060, 0.042);
    let tall = if needles { 7.5 } else { 6. } + if needles { 6. } else { 4.5 } * luck;
    m.begin_patch();
    // Three corners, lit as the round of the crown is.
    let blade = |m: &mut Batch, at: [Vec3; 3], out: Vec3, color: [Vec3; 3]| {
        let n = m.vertex_count() as u32;
        let face = (at[1] - at[0]).cross(at[2] - at[0]);
        for k in 0..3 {
            m.vertex(p + at[k] * tall, out, color[k]);
        }
        // Whoever stands outside sees it.
        let turned = face.dot(out) < 0.;
        m.indices.extend(if turned {
            [n, n + 2, n + 1]
        } else {
            [n, n + 1, n + 2]
        });
    };
    let bough = |m: &mut Batch, a: Vec3, b: Vec3, wide: f32| {
        for k in 0..3 {
            let [d, e] = [k, k + 1].map(|k| {
                let t = luck * 17. + k as f32 * std::f32::consts::TAU / 3.;
                Vec3::new(t.cos(), 0., t.sin())
            });
            let out = (d + e).normalize();
            blade(
                m,
                [a + d * wide, a + e * wide, b],
                out,
                [bark, bark, bark * 1.2],
            );
        }
    };
    bough(m, Vec3::Y * -0.05, Vec3::Y * 0.93, 0.026);
    let round = |k: f32| {
        Vec3::new(
            (k * 2.39996 + luck * 37.).cos(),
            0.,
            (k * 2.39996 + luck * 37.).sin(),
        )
    };
    if needles {
        // Boughs that hang, shorter and shorter, all the way up.
        let (many, broad) = if all { (34, 0.62) } else { (15, 1.) };
        for k in 0..many {
            let f = (k as f32 + 0.5) / many as f32;
            let d = round(k as f32);
            let side = d.cross(Vec3::Y);
            let long = (0.205 * (1. - f) + 0.022) * (0.80 + 0.45 * own(k));
            let y = 0.13 + 0.83 * f;
            let root = Vec3::Y * (y + 0.055);
            let tip = d * long + Vec3::Y * (y - 0.06 * (1. - f));
            let mid = d * long * 0.55 + Vec3::Y * y;
            let light = 0.42 + 0.66 * f + 0.16 * own(k + 90);
            let out = (d + Vec3::Y * 0.55).normalize();
            let wide = side * long * broad;
            let ink = [leaf * light * 0.66, leaf * light, leaf * light * 1.16];
            blade(m, [root, mid - wide, tip], out, ink);
            blade(m, [root, mid + wide, tip], out, ink);
        }
        let d = round(0.) * 0.03;
        let ink = [leaf, leaf, leaf * 1.2];
        for turn in [Vec3::X, Vec3::Z] {
            let w = turn * 0.028 + d * 0.2;
            let y = Vec3::Y;
            blade(
                m,
                [y * 0.88 - w, y * 0.88 + w, y * 1.02],
                turn.cross(y),
                ink,
            );
            blade(
                m,
                [y * 0.88 - w, y * 0.88 + w, y * 1.02],
                -turn.cross(y),
                ink,
            );
        }
    } else {
        // Every bough carries a cloud of leaves of its own.
        let (clouds, leaves, broad) = if all { (8, 22, 0.80) } else { (5, 8, 1.5) };
        for j in 0..clouds {
            let f = (j as f32 + 0.5) / clouds as f32;
            let far = 0.27 * (1. - (1.6 * f - 0.62).powi(2)).max(0.).sqrt();
            let d = round(j as f32);
            let y = 0.42 + 0.42 * f + 0.05 * (own(j) - 0.5);
            let c = d * far * (0.75 + 0.45 * own(j + 20)) + Vec3::Y * y;
            let r = 0.128 + 0.055 * own(j + 40);
            bough(m, Vec3::Y * (y - 0.19), c, 0.011);
            let shade = 0.36 + 0.62 * f + 0.14 * own(j + 60);
            for k in 0..leaves {
                // All round the cloud, and flatter below.
                let h = 1. - 2. * (k as f32 + 0.5) / leaves as f32;
                let around = round(k as f32 + j as f32 * 3.7);
                let n = around * (1. - h * h).sqrt() + Vec3::Y * h;
                let i = j * leaves + k;
                let at = c + n * Vec3::new(1.15, 0.80, 1.15) * r * (0.72 + 0.34 * own(i + 100));
                let side = n.cross(Vec3::Y).normalize_or(Vec3::X);
                let up = side.cross(n);
                let (sn, cs) = (own(i + 300) * std::f32::consts::TAU).sin_cos();
                let (a, b) = (side * cs + up * sn, up * cs - side * sn);
                // Each leans its own way: the edge of the crown is ragged.
                let lean = n * (own(i + 500) - 0.35) * 0.75;
                let wide = broad * r * (0.80 + 0.45 * own(i + 700));
                let light = shade * (0.74 + 0.40 * h + 0.18 * own(i + 900));
                let out = (n + Vec3::Y * 0.35 + d * 0.3).normalize_or(Vec3::Y);
                let ink = leaf * light;
                blade(
                    m,
                    [
                        at + (a + lean) * wide,
                        at + (b * 0.80 - a * 0.55) * wide,
                        at - (b * 0.80 + a * 0.55) * wide,
                    ],
                    out,
                    [ink * 1.22, ink, ink * 0.86],
                );
            }
        }
    }
    m.end_patch();
}

/// All trees of one square, measured from its corner.
fn grow(corner: IVec2, forced: Option<Zone>, tick: u64, detail: Detail) -> Option<Mesh> {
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
                [tall, site.snow()],
                detail,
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
    let control = viewpoint::View::render_land(Some(&view), &control);
    // Older worlds are seen through the mist they always had.
    let now = country::now().filter(|_| !view.portrait() && control.cave.is_none());
    let same = match (&woods.of, &now) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    let most = settings.as_deref().map(|s| s.lod_quality);
    let rich = most == Some(settings::LodQuality::Max);
    if !same || woods.zone != control.zone() || woods.rich != rich {
        for p in std::mem::take(&mut woods.patches).into_values() {
            commands.entity(p.entity).despawn();
        }
        woods.of = now;
        woods.zone = control.zone();
        woods.rich = rich;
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
        // Whoever comes nearer sees more, in the place of what is there.
        for (k, patch) in &mut woods.patches {
            let detail = Detail::at(rich, distance(*k), patch.detail);
            if detail != patch.detail {
                patch.detail = detail;
                let corner = IVec2::new(k.0, k.1) * WIDE;
                let zone = control.zone();
                let job = async move { grow(corner, zone, tick, detail) };
                patch.job = Some(AsyncComputeTaskPool::get().spawn(job));
            }
        }
    }
    // At a run through the sky nobody looks at single squares.
    let count = if control.fast > 0 { 1 } else { PACE };
    for _ in 0..count {
        let Some(k) = woods.wanted.pop() else { break };
        let zone = woods.zone;
        let corner = IVec2::new(k.0, k.1) * WIDE;
        let detail = Detail::at(rich, distance(k), Detail::Plain);
        let job =
            AsyncComputeTaskPool::get().spawn(async move { grow(corner, zone, tick, detail) });
        let entity = commands
            .spawn((
                Transform::default(),
                Visibility::Hidden,
                Name::new("Far woods"),
            ))
            .id();
        let job = Some(job);
        woods.patches.insert(
            k,
            Patch {
                entity,
                detail,
                job,
            },
        );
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
        let counts = |x: i32, z: i32, detail: Detail| {
            grow(IVec2::new(x, z) * WIDE, None, 0, detail).map_or(0, |m| {
                assert!(m.indices().unwrap().len() % 3 == 0);
                m.count_vertices()
            })
        };
        let count = |x: i32, z: i32| counts(x, z, Detail::Plain);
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
        // The same trees, with more of each, and less of that far away.
        let all = |detail: Detail| -> usize {
            let squares = (20..60).map(|k| inland(k * 100));
            squares.map(|(x, z)| counts(x, z, detail)).sum()
        };
        let (some, full) = (all(Detail::Some), all(Detail::All));
        println!("W some {some}, all {full}");
        assert!(wild < some && 2 * some < full, "{wild} {some} {full}");
        assert!(full < 40 * 80_000, "{full}");
        terrain::elsewhere(None);
    }
}
