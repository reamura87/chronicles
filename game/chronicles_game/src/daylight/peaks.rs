//! Rings outside the detailed vista. These are indexed, world-space meshes
//! from planet::site, so the compass bearing and elevation survive approach.
use super::*;
use bevy::render::{mesh::Indices, render_resource::PrimitiveTopology};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use terrain::SIDE;

#[derive(Component)]
pub(crate) struct Mountains;

pub(crate) const EDGE: i32 = 32;
pub(crate) fn anchor((i, j): (i32, i32)) -> (i32, i32) {
    // The anchor moves every 128 metres. Both meshes use exactly the same
    // 16-metre vertices around the square, also for negative coordinates.
    (i.div_euclid(8) * 8 + 4, j.div_euclid(8) * 8 + 4)
}

/// The anchor that comes next, when the eye is less than 32 metres from it.
pub(crate) fn nearing((i, j): (i32, i32)) -> Option<(i32, i32)> {
    let step = |v: i32| match v.rem_euclid(8) {
        0 | 1 => -8,
        6 | 7 => 8,
        _ => 0,
    };
    let (a, b) = anchor((i, j));
    let (u, v) = (step(i), step(j));
    let edge = |v: i32| v.rem_euclid(8).min(7 - v.rem_euclid(8));
    // At a corner whichever border is closer.
    match (u, v) {
        (0, 0) => None,
        (u, v) if v == 0 || u != 0 && edge(i) <= edge(j) => Some((a + u, b)),
        (_, v) => Some((a, b + v)),
    }
}

type MountainStamp = (u64, IVec2, (i32, i32), Option<biome::Zone>, u64);
type SkyOnly = (Without<Offshore>, Without<Mountains>);

#[derive(Default)]
pub(super) struct Cache {
    stamp: Option<MountainStamp>,
    mesh: Option<Entity>,
    /// The next one, made while the eye comes nearer to where it is needed.
    next: Option<(MountainStamp, bool, Task<Mesh>)>,
}

pub(super) fn sync(
    mut cmd: Commands,
    mut cache: Local<Cache>,
    rig: Option<Res<CameraRig>>,
    c: Option<Res<direct::Control>>,
    (view, aerial): (Res<viewpoint::View>, Option<Res<highlands::Aerial>>),
    sky: Query<(&MeshMaterial3d<Sky>, &Visibility), SkyOnly>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok((material, visible)) = sky.single() else {
        return;
    };
    let (Some(rig), Some(c)) = (rig, c) else {
        return;
    };
    if *visible != Visibility::Visible {
        if let Some(id) = cache.mesh.take() {
            cmd.entity(id).try_despawn();
        }
        cache.stamp = None;
        return;
    }
    let c = viewpoint::View::render_land(Some(&view), &c);
    let center = anchor(terrain::focus(&rig, Some(&view)));
    let stamp = (
        terrain::land().0,
        c.origin,
        center,
        c.zone(),
        c.water.epoch().wear,
    );
    let aerial = aerial.is_some();
    if cache.stamp == Some(stamp) {
        if let Some(to) = nearing(terrain::focus(&rig, Some(&view)))
            && let Some(pool) = AsyncComputeTaskPool::try_get()
        {
            let stamp = (stamp.0, stamp.1, to, stamp.3, stamp.4);
            let made = |n: &(MountainStamp, bool, _)| (n.0, n.1) == (stamp, aerial);
            if !cache.next.as_ref().is_some_and(made) {
                let c = landscape::snapshot(c);
                let task = pool.spawn(async move { build(&c, to, aerial) });
                cache.next = Some((stamp, aerial, task));
            }
        }
        return;
    }
    let mut next = cache
        .next
        .take()
        .filter(|n| (n.0, n.1) == (stamp, aerial));
    let ready = next
        .as_mut()
        .and_then(|n| block_on(poll_once(&mut n.2)));
    // The ones that stand there are good enough until the new ones are done.
    let stands = !aerial
        && cache.mesh.is_some()
        && cache.stamp.is_some_and(|s| (s.0, s.1, s.3) == (stamp.0, stamp.1, stamp.3));
    if ready.is_none()
        && stands
        && let Some(pool) = AsyncComputeTaskPool::try_get()
    {
        cache.next = next.or_else(|| {
            let c = landscape::snapshot(c);
            Some((stamp, aerial, pool.spawn(async move { build(&c, center, aerial) })))
        });
        return;
    }
    let mesh = ready.unwrap_or_else(|| build(c, center, aerial));
    cache.stamp = Some(stamp);
    if let Some(id) = cache.mesh.take() {
        cmd.entity(id).try_despawn();
    }
    cache.mesh = Some(
        cmd.spawn((
            Mountains,
            Mesh3d(meshes.add(mesh)),
            material.clone(),
            bevy::pbr::NotShadowCaster,
            Name::new("Continental ranges"),
        ))
        .id(),
    );
}

#[derive(Default)]
struct Layer {
    vertices: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Layer {
    fn vertex(&mut self, c: &direct::Control, at: IVec2, delta: IVec2) -> u32 {
        let p = at + delta;
        let g = c.global(p.x, p.y);
        let mut site = planet::site(g.x, g.y);
        highlands::activity::apply(&mut site, g, c.water.clock);
        let y = if delta.abs().max_element() == EDGE * SIDE {
            c.vertex(p.x, p.y)
        } else if planet::home(g.x, g.y) {
            c.earth.vertex(g.x, g.y)
        } else {
            site.bed
        };
        let color = c.zone().unwrap_or_else(|| site.zone()).flora().0;
        let color = if site.summit.lift > 0. {
            let up = 1. - 0.22 * (site.summit.lift / 1200.).min(1.);
            highlands::Patch::at(g, site, up).tint(color, site.zone())
        } else {
            color
        };
        let color = site.cover(color, 1.);
        let index = self.vertices.len() as u32;
        self.vertices.push([p.x as f32, y, p.y as f32]);
        // Reserve alpha 1 for ocean vertices. Ease the mountain shader
        // out of the same fog equation used by Bevy on the shared edge.
        let blend = terrain::smooth((delta.abs().max_element() - EDGE * SIDE) as f32 / 650.);
        self.colors.push(color.extend(0.45 * blend).to_array());
        index
    }
}

/// Remove isolated spikes from undersampled rock, preserving long ridges
/// and planar slopes. The two seams use the original heights on both sides.
fn supported_height(h: f32, [west, east, north, south]: [f32; 4]) -> f32 {
    let top = west.max(east).max(north).max(south);
    let bottom = west.min(east).min(north).min(south);
    if h.min(bottom) <= highlands::FOOT {
        return h;
    }
    h.lerp(h.clamp(bottom, top), 0.5)
}

impl Layer {
    fn average<const N: usize>(&mut self, ids: [u32; N], rise: f32) -> u32 {
        let mut pos = Vec3::ZERO;
        let mut tint = Vec4::ZERO;
        for id in ids {
            pos += Vec3::from(self.vertices[id as usize]);
            tint += Vec4::from(self.colors[id as usize]);
        }
        let key = self.vertices.len() as u32;
        self.vertices
            .push((pos / N as f32 + Vec3::Y * rise).to_array());
        self.colors.push((tint / N as f32).to_array());
        key
    }

    // Cubic interpolation halfway between samples, limited at sharp
    // turns so an undersampled ravine cannot generate a new summit.
    fn curve(&mut self, ids: [u32; 4], pitch: i32) -> Option<u32> {
        if ids.contains(&u32::MAX) {
            return None;
        }
        let [prev, a, b, next] = ids.map(|i| self.vertices[i as usize][1]);
        if a.min(b).min(prev).min(next) <= highlands::FOOT {
            return None;
        }
        // Monotone Hermite slopes. A crest has a horizontal tangent on
        // both adjoining segments, even if one flank is much steeper.
        let tangent = |l: f32, r: f32| {
            if l * r <= 0. {
                0.
            } else {
                2. * l * r / (l + r)
            }
        };
        let rise = (tangent(a - prev, b - a) - tangent(b - a, next - b)) / 8.;
        // The ring is at least sixteen pitches from the eye. Leave
        // subpixel bends, planar slopes and shorelines as two triangles.
        (rise.abs() > pitch as f32 * (EDGE / 2) as f32 / 1080.)
            .then(|| self.average([ids[1], ids[2]], rise))
    }
}

// A coarse quad touching the previous level gets an extra vertex exactly
// on that edge. No skirts, gaps or vertical walls between resolutions.
fn layer(c: &direct::Control, at: IVec2, pitch: i32) -> Layer {
    let inner = if pitch == SIDE { 0 } else { EDGE / 2 };
    const N: usize = (2 * EDGE + 1) as usize;
    let mut grid = [u32::MAX; N * N];
    let index = |x: i32, z: i32| ((z + EDGE) as usize) * N + (x + EDGE) as usize;
    let mut out = Layer::default();
    for z in -EDGE..=EDGE {
        for x in -EDGE..=EDGE {
            if x.abs().max(z.abs()) < inner {
                continue;
            }
            grid[index(x, z)] = out.vertex(c, at, IVec2::new(x, z) * pitch);
        }
    }
    {
        // The innermost layer exists only for aerial shots. Its summit
        // also needs filtering, including the centre sample.
        // Filter in place with a rolling window of three scanlines.
        // No extra landscape samples are needed.
        let row = |mesh: &Layer, z| -> [f32; N] {
            std::array::from_fn(|k| {
                let id = grid[index(k as i32 - EDGE, z)];
                if id == u32::MAX {
                    0.
                } else {
                    mesh.vertices[id as usize][1]
                }
            })
        };
        let mut north = row(&out, -EDGE);
        let mut here = row(&out, -EDGE + 1);
        for z in -EDGE + 1..EDGE {
            let south = row(&out, z + 1);
            for x in -EDGE + 1..EDGE {
                if inner == 0 || x.abs().max(z.abs()) > inner {
                    let k = (x + EDGE) as usize;
                    out.vertices[grid[index(x, z)] as usize][1] = {
                        let around = [here[k - 1], here[k + 1], north[k], south[k]];
                        let peak = supported_height(here[k], around);
                        // A narrow crest can hit a different grid column on
                        // each row. Attenuate that stair-step while preserving planes.
                        if peak > highlands::FOOT && around.iter().all(|h| *h > highlands::FOOT) {
                            let x = (here[k - 1] + here[k + 1]) * 0.5 - peak;
                            let z = (north[k] + south[k]) * 0.5 - peak;
                            peak + (x + z) * 0.25
                        } else {
                            peak
                        }
                    };
                }
            }
            north = here;
            here = south;
        }
    }
    // Compute each curved edge once for both faces, only when a ring
    // is rebuilt. Use the same empty index as the grid to keep this scratch
    // buffer at two u32s per original vertex.
    let mut split = vec![[u32::MAX; 2]; out.vertices.len()];
    for z in -EDGE + 1..EDGE {
        for x in -EDGE + 1..EDGE {
            if x.abs().max(z.abs()) < inner {
                continue;
            }
            for (k, (dx, dz)) in [(1, 0), (0, 1)].into_iter().enumerate() {
                if x + 2 * dx > EDGE || z + 2 * dz > EDGE {
                    continue;
                }
                let ids = [-1, 0, 1, 2].map(|j| grid[index(x + j * dx, z + j * dz)]);
                if inner > 0
                    && (x.abs().max(z.abs()) == inner
                        || (x + dx).abs().max((z + dz).abs()) == inner)
                {
                    continue;
                }
                split[ids[1] as usize][k] = out.curve(ids, pitch).unwrap_or(u32::MAX);
            }
        }
    }
    for z in -EDGE..EDGE {
        for x in -EDGE..EDGE {
            if (-inner..inner).contains(&x) && (-inner..inner).contains(&z) {
                continue;
            }
            let corners = [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)];
            let v = corners.map(|(i, j)| grid[index(i, j)]);
            let adjacent = |a: i32| (-inner..inner).contains(&a);
            let cut = if x == inner && adjacent(z) {
                Some(0)
            } else if z == -inner - 1 && adjacent(x) {
                Some(1)
            } else if x == -inner - 1 && adjacent(z) {
                Some(2)
            } else if z == inner && adjacent(x) {
                Some(3)
            } else {
                None
            };
            let [a, b, _, e] = v.map(|id| id as usize);
            let mut mids = [split[a][1], split[b][0], split[e][1], split[a][0]]
                .map(|id| (id != u32::MAX).then_some(id));
            if let Some(k) = cut {
                let (x0, z0) = corners[k];
                let (x1, z1) = corners[(k + 1) % 4];
                let mid = out.vertex(c, at, IVec2::new(x0 + x1, z0 + z1) * (pitch / 2));
                mids[k] = Some(mid);
            }
            if mids.iter().any(Option::is_some) {
                // The centre follows the average bend of the opposite
                // pairs of edges. Their endpoints never move.
                let mut rise = 0.;
                for (k, mid) in mids.iter().enumerate() {
                    if let Some(id) = mid {
                        let ends = out.vertices[v[k] as usize][1]
                            + out.vertices[v[(k + 1) % 4] as usize][1];
                        rise += (out.vertices[*id as usize][1] - ends * 0.5) * 0.5;
                    }
                }
                let center = out.average(v, rise);
                for (k, from) in v.into_iter().enumerate() {
                    let to = v[(k + 1) % 4];
                    if let Some(mid) = mids[k] {
                        out.indices.extend([center, from, mid, center, mid, to]);
                    } else {
                        out.indices.extend([center, from, to]);
                    }
                }
            } else {
                let [a, b, d, e] = v;
                let dy = |i: u32, j: u32| {
                    (out.vertices[i as usize][1] - out.vertices[j as usize][1]).abs()
                };
                if dy(a, d) < dy(b, e) {
                    out.indices.extend([a, b, d, a, d, e]);
                } else {
                    out.indices.extend([a, b, e, b, d, e]);
                }
            }
        }
    }
    out
}

const RIM: usize = (8 * EDGE) as usize;

/// Walk clockwise around a ring in units of the finer grid's spacing.
/// Corners have just one index, including at negative world coordinates.
fn rim_slot(x: i32, z: i32) -> usize {
    let slot = if z == -EDGE {
        EDGE + x
    } else if x == EDGE {
        3 * EDGE + z
    } else if z == EDGE {
        5 * EDGE - x
    } else {
        7 * EDGE - z
    };
    slot as usize
}

/// Weld adjoining meshes before computing normals. Coincident vertices
/// with independent normals used to leave a hard line across the snow.
fn join(parts: Vec<Layer>, at: IVec2, pitches: &[i32]) -> Layer {
    let count = parts.iter().map(|p| p.vertices.len()).sum::<usize>();
    let count = count - RIM * parts.len().saturating_sub(1);
    let mut all = Layer {
        vertices: Vec::with_capacity(count),
        colors: Vec::with_capacity(count),
        indices: Vec::with_capacity(parts.iter().map(|p| p.indices.len()).sum()),
    };
    let mut previous = [u32::MAX; RIM];
    let mut remap = Vec::new();
    for (level, (p, &pitch)) in parts.into_iter().zip(pitches).enumerate() {
        let mut outer = [u32::MAX; RIM];
        remap.clear();
        remap.reserve(p.vertices.len());
        let radius = EDGE * pitch;
        for (pos, color) in p.vertices.into_iter().zip(p.colors) {
            let x = pos[0] as i32 - at.x;
            let z = pos[2] as i32 - at.y;
            let r = x.abs().max(z.abs());
            if level > 0 && r == radius / 2 {
                let slot = rim_slot(2 * x / pitch, 2 * z / pitch);
                remap.push(previous[slot]);
                continue;
            }
            let id = all.vertices.len() as u32;
            if r == radius {
                outer[rim_slot(x / pitch, z / pitch)] = id;
            }
            remap.push(id);
            all.vertices.push(pos);
            all.colors.push(color);
        }
        all.indices
            .extend(p.indices.into_iter().map(|i| remap[i as usize]));
        if level + 1 < pitches.len() {
            // The shared row was excluded from both per-ring filters. Ease
            // bends along each side once, leaving corners, planes and coasts
            // intact. The boundary with the walkable mesh never enters here.
            let heights = outer.map(|id| all.vertices[id as usize][1]);
            for i in 1..RIM {
                if i % (2 * EDGE as usize) == 0 {
                    continue;
                }
                let [a, h, b] = [heights[i - 1], heights[i], heights[(i + 1) % RIM]];
                if a.min(h).min(b) > highlands::FOOT {
                    all.vertices[outer[i] as usize][1] = h + ((a - h) + (b - h)) * 0.25;
                }
            }
        }
        previous = outer;
    }
    debug_assert_eq!(all.vertices.len(), count);
    all
}

fn build(c: &direct::Control, center: (i32, i32), aerial: bool) -> Mesh {
    let at = IVec2::new(center.0, center.1) * SIDE;
    let pitches = [SIDE, 32, 64, 128, 256, 512];
    let pitches = &pitches[usize::from(!aerial)..];
    let parts = landscape::parallel(pitches, |&pitch| layer(c, at, pitch));
    let mut all = join(parts, at, pitches);
    if aerial {
        // No adjoining near mesh, so apply the distant haze continuously.
        for rgba in &mut all.colors {
            rgba[3] = 0.45;
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, all.vertices)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, all.colors)
    .with_inserted_indices(Indices::U32(all.indices));
    mesh.compute_smooth_normals();
    mesh
}

#[test]
fn projected_crest_curves_without_adding_planar_or_coastal_geometry() {
    let mut layer = Layer {
        vertices: vec![
            [0., 300., 0.],
            [32., 400., 0.],
            [64., 460., 0.],
            [96., 415., 0.],
        ],
        colors: vec![[1.; 4]; 4],
        ..default()
    };
    let id = layer.curve([0, 1, 2, 3], 32).unwrap();
    let [x, y, _] = layer.vertices[id as usize];
    assert_eq!(x, 48.);
    assert!(y > 430. && y < 460.);
    layer.vertices[0][1] = 340.;
    layer.vertices[3][1] = 520.;
    assert!(layer.curve([0, 1, 2, 3], 32).is_none());
    layer.vertices[3][1] = 0.;
    assert!(layer.curve([0, 1, 2, 3], 32).is_none());
}

#[test]
fn adaptive_highland_edges_are_shared_and_only_the_two_rims_are_open() {
    terrain::elsewhere(Some(4217));
    let c = direct::Control {
        origin: IVec2::new(7_131_206, -3_863_245),
        ..default()
    };
    let pitch = 64;
    let at = IVec2::new(-64, 64);
    let fine = layer(&c, at, pitch / 2);
    let coarse = layer(&c, at, pitch);
    let raw = fine.vertices.len() + coarse.vertices.len();
    let mountain = join(vec![fine, coarse], at, &[pitch / 2, pitch]);
    assert_eq!(mountain.vertices.len() + RIM, raw);
    terrain::elsewhere(None);
    let cells = (6 * EDGE * EDGE) as usize;
    let triangles = mountain.indices.len() / 3;
    // Four triangles for a centre fan plus at most four extra half-edges.
    assert!((2 * cells..=8 * cells).contains(&triangles));
    let mut edges = std::collections::BTreeMap::new();
    for tri in mountain.indices.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_insert(0u8) += 1;
        }
    }
    let mut open = 0;
    for ((a, b), count) in edges {
        if count == 2 {
            continue;
        }
        assert_eq!(count, 1);
        let [p, q] = [a, b].map(|v| Vec3::from(mountain.vertices[v as usize]).xz());
        let r = ((p + q) * 0.5 - at.as_vec2()).abs().max_element();
        assert!(r == (EDGE * pitch) as f32 || r == (EDGE * pitch / 4) as f32);
        open += 1;
    }
    assert_eq!(open, 16 * EDGE);
    // A plain mesh with only the necessary seam splits has fewer faces.
    assert!(triangles > 2 * cells + 3 * (8 * EDGE) as usize);
}

#[test]
fn distant_filter_keeps_divides_shores_and_slopes() {
    assert_eq!(supported_height(530., [480., 480., 530., 531.]), 530.);
    assert_eq!(supported_height(530., [480., 580., 530., 530.]), 530.);
    assert_eq!(supported_height(530., [0., 180., 180., 180.]), 530.);
    assert_eq!(supported_height(530., [420., 430., 410., 390.]), 480.);
    assert_eq!(supported_height(430., [530., 560., 580., 540.]), 480.);
}

#[test]
fn mountain_vertices_match_walkable_ground_and_adjoining_rings() {
    let c = direct::Control::default();
    let at = IVec2::new(-64, 64);
    let middle = layer(&c, at, SIDE);
    let cells = (2 * EDGE).pow(2) as usize;
    assert!((cells * 6..=cells * 24).contains(&middle.indices.len()));
    assert!(
        middle
            .vertices
            .iter()
            .any(|p| p[0] == at.x as f32 && p[2] == at.y as f32)
    );
    let mut prior = std::collections::BTreeMap::new();
    for pitch in [32, 64, 128, 256, 512] {
        let layer = layer(&c, at, pitch);
        let mut next = std::collections::BTreeMap::new();
        for [x, y, z] in &layer.vertices {
            let key = (*x as i32, *z as i32);
            let r = (IVec2::new(key.0, key.1) - at).abs().max_element();
            if r == pitch * EDGE / 2 {
                if pitch == 32 {
                    assert_eq!(*y, c.vertex(key.0, key.1));
                } else {
                    assert_eq!(prior.remove(&key), Some(*y));
                }
            }
            if r == pitch * EDGE {
                next.insert(key, *y);
            }
        }
        assert!(prior.is_empty());
        for tri in layer.indices.chunks_exact(3) {
            let [a, b, d] = [0, 1, 2].map(|i| Vec3::from(layer.vertices[tri[i] as usize]));
            assert!((b - a).cross(d - a).y > 0.);
        }
        prior = next;
    }
}

#[test]
fn the_next_range_is_known_before_the_eye_gets_there() {
    for at in [(0, 0), (-9, 4), (5, -1), (62, 63), (-64, 13)] {
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let to = (at.0 + di * 8, at.1 + dj * 8);
            // One tile before the anchor moves it is the one to be made.
            let mut key = at;
            while anchor((key.0 + di, key.1 + dj)) == anchor(at) {
                key = (key.0 + di, key.1 + dj);
            }
            // Away from the corners there is only one border near.
            let key = if di == 0 {
                (anchor(at).0, key.1)
            } else {
                (key.0, anchor(at).1)
            };
            assert_eq!(nearing(key), Some(anchor(to)), "{at:?} {di} {dj}");
        }
        assert_eq!(nearing(anchor(at)), None);
    }
}
