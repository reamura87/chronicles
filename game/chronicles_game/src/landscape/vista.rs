//! The terrain beyond the simulation grid uses one draw, with a cache of
//! world-space heights shared across cell crossings. No physics or props.
use super::*;

// Both streamers must agree on diagonal tiles at maximum distance.
pub(super) fn inside(i: i32, j: i32, radius: i32) -> bool {
    let (a, b) = (i.abs(), j.abs());
    if a.max(b) > radius {
        return false;
    }
    // The eye may be anywhere in the focus tile. Measure the closest
    // points of both tiles, including diagonals where a centre test fails.
    radius <= 6 || (a - 1).max(0).pow(2) + (b - 1).max(0).pow(2) < radius * radius
}

type Key = (i32, i32);
const NEIGHBORS: [Key; 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];

// Each side uses the actual pitch of the surface that meets it. Two
// placeholders share a single chord, even across a page boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cell {
    at: Key,
    step: [i32; 4],
}

// Height on the triangles actually sent to the GPU, including stitched
// fans. The old opposite diagonal left trees suspended over steep ravines.
fn stand_surface(batch: &Batch, start: usize, at: Vec2) -> Option<(f32, f32)> {
    batch.indices[start..].chunks_exact(3).find_map(|tri| {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(batch.positions[tri[k] as usize]));
        let (u, v, w) = (b - a, c - a, at - a.xz());
        let det = u.xz().perp_dot(v.xz());
        if det.abs() < f32::EPSILON {
            return None;
        }
        let l = w.perp_dot(v.xz()) / det;
        let r = u.xz().perp_dot(w) / det;
        if l.min(r) < -0.00001 || l + r > 1.00001 {
            return None;
        }
        Some((a.y + l * u.y + r * v.y, u.cross(v).normalize().y))
    })
}

/// How far apart the points are where people plough or walk.
const FINE: i32 = 2;

fn border((i, j): Key, inner: i32, detail: i32) -> [i32; 4] {
    NEIGHBORS.map(|(di, dj)| {
        let (x, z) = (i + di, j + dj);
        if !inside(x, z, inner) {
            SIDE
        } else if x.abs().max(z.abs()) <= detail {
            1
        } else {
            4
        }
    })
}

#[derive(Default)]
pub(super) struct Pages(BTreeMap<Key, Vista>);

impl Pages {
    pub(super) fn iter(&self) -> impl Iterator<Item = &Vista> {
        self.0.values()
    }

    pub(super) fn invalidate(&mut self) {
        for page in self.0.values_mut() {
            page.invalidate();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn sync(
        &mut self,
        cmd: &mut Commands,
        meshes: &mut Assets<Mesh>,
        mat: Handle<breeze::Foliage>,
        c: &direct::Control,
        center: Key,
        inner: i32,
        detail: i32,
        distance: Option<f32>,
        holes: &[Key],
        live: &BTreeMap<Key, bool>,
    ) {
        // Keep most GPU buffers and their woodland children intact when
        // workers finish a handful of tiles. Page keys stay fixed in world space.
        const PAGE: i32 = 6;
        let mut dirty = BTreeMap::<Key, Vec<Cell>>::new();
        for &(u, v) in holes {
            let step = NEIGHBORS.map(|(di, dj)| {
                let (a, b) = (u + di, v + dj);
                if !inside(a - center.0, b - center.1, inner) {
                    if (u - center.0).abs().max((v - center.1).abs()) <= detail {
                        1
                    } else {
                        4
                    }
                } else {
                    match live.get(&(a, b)) {
                        Some(true) => 1,
                        Some(false) => 4,
                        None => SIDE,
                    }
                }
            });
            let page = (u.div_euclid(PAGE), v.div_euclid(PAGE));
            dirty
                .entry(page)
                .or_default()
                .push(Cell { at: (u, v), step });
        }
        self.0.retain(|key, page| {
            if dirty.contains_key(key) {
                return true;
            }
            if let Some(id) = page.mesh.take() {
                cmd.entity(id).try_despawn();
            }
            false
        });
        for (at, cells) in dirty {
            self.0.entry(at).or_default().sync(
                cmd,
                meshes,
                mat.clone(),
                c,
                center,
                inner,
                detail,
                distance,
                Some(cells),
            );
        }
    }
}

#[derive(Default)]
pub(super) struct Vista {
    pub(super) mesh: Option<Entity>,
    last: Option<(Key, i32, i32, i32, bool)>,
    waiting: Vec<Cell>,
    world: Option<(u64, IVec2, Option<Zone>, u64)>,
    points: BTreeMap<(i32, i32), (Vec3, Vec3, Zone)>,
    pub(super) stands: Vec<(Vec3, Zone, f32)>,
    habitats: std::collections::HashMap<(i32, i32), Zone>,
    /// The ring begun for where the eye is about to go, and how far it has come.
    ahead: Option<(Key, i32)>,
}

/// The land, its colour and its habitat at one corner of a tile.
fn land_at(c: &direct::Control, u: i32, v: i32) -> (Vec3, Vec3, Zone) {
    let g = c.global(u, v);
    let (h, zone, surface) = if planet::home(g.x, g.y) {
        (
            c.earth.vertex(g.x, g.y),
            c.water.ecology.zone(c.zone(), g.x as f32, g.y as f32),
            None,
        )
    } else {
        let site = c.surface(g).site;
        let zone = c.zone().unwrap_or_else(|| site.zone());
        (site.bed, zone, Some(site))
    };
    let tint = if h < WATER {
        Vec3::new(0.081, 0.19, 0.18)
    } else {
        let (own, at) = (zone.flora().0, g);
        let base = country::at(at).map_or(own, |l| l.tint(l.own(at), own, own, FINE));
        surface.map_or(base * 0.69, |s| {
            // Retain patches of heath, scree and woodland between the
            // last individual trees and the distant mountain rings.
            let pigment = if h > highlands::FOOT {
                let up = 1. - 0.22 * (s.summit.lift / 1200.).min(1.);
                let habitat = highlands::Patch::at(g, s, up);
                let shade = planet::field(g.x, g.y, 684_103, 9553);
                let canopy = 1. - habitat.forest * (0.35 + 0.38 * shade);
                habitat.tint(base, zone) * canopy * (0.81 + 0.35 * shade)
            } else {
                base
            };
            s.cover(pigment * 0.69, 1.)
        })
    };
    (Vec3::new(u as f32, h, v as f32), tint, zone)
}

impl Vista {
    pub(super) fn invalidate(&mut self) {
        self.points.clear();
        self.habitats.clear();
        self.last = None;
        self.ahead = None;
    }

    /// Looks at a few corners a frame of the land that the next ring will
    /// need, so that crossing into it does not cost all of them at once.
    fn prepare(&mut self, c: &direct::Control, key: Key) {
        const EACH: i32 = 5;
        let Some(next) = daylight::peaks::nearing(key) else {
            return;
        };
        let extent = daylight::peaks::EDGE;
        let across = 2 * extent + 1;
        let mut at = match self.ahead {
            Some((to, at)) if to == next => at,
            _ => 0,
        };
        let mut left = EACH;
        // Those that are known already cost next to nothing.
        let end = (at + 400).min(across * across);
        while at < end && left > 0 {
            let u = (next.0 - extent + at % across) * SIDE;
            let v = (next.1 - extent + at / across) * SIDE;
            self.points.entry((u, v)).or_insert_with(|| {
                left -= 1;
                land_at(c, u, v)
            });
            at += 1;
        }
        self.ahead = Some((next, at));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn sync(
        &mut self,
        cmd: &mut Commands,
        meshes: &mut Assets<Mesh>,
        mat: Handle<breeze::Foliage>,
        c: &direct::Control,
        key: (i32, i32),
        inner: i32,
        detail: i32,
        distance: Option<f32>,
        loading: Option<Vec<Cell>>,
    ) {
        let world = (land().0, c.origin, c.zone(), c.water.epoch().wear);
        if self.world != Some(world) {
            self.invalidate();
            self.world = Some(world);
        }
        let outer = distance.map_or(0, |d| {
            let extra = 0.65 * smooth((d - 128.) / 192.);
            (d * (1. + extra) / SIDE as f32).ceil() as i32
        });
        let enabled = loading
            .as_ref()
            .map_or(outer > 0, |v| !v.is_empty() && outer > 0);
        let transient = loading.is_some();
        // At full range even the outermost page is inside the woodland
        // fade. Its vertices depend only on the absolute cells and seams.
        let maximum = distance.is_some_and(|d| d >= settings::Settings::MAX_RENDER_DISTANCE);
        let anchor = if transient && maximum { (0, 0) } else { key };
        let next = enabled.then_some((anchor, inner, outer, detail, maximum));
        let waiting = loading.unwrap_or_default();
        if next == self.last && self.waiting == waiting && (next.is_some() || self.mesh.is_none()) {
            if !transient && next.is_some() {
                self.prepare(c, key);
            }
            return;
        }
        if let Some(old) = self.mesh.take() {
            cmd.entity(old).try_despawn();
        }
        self.last = next;
        self.waiting = waiting;
        self.stands.clear();
        if next.is_none() {
            return;
        }
        let (x, z) = key;
        let (cx, cz) = daylight::peaks::anchor(key);
        let extent = daylight::peaks::EDGE;
        self.points.retain(|&(u, v), _| {
            (u - cx * SIDE).abs().max((v - cz * SIDE).abs()) <= (extent + 9) * SIDE
        });
        // The proxy is regenerated while streaming. Cache the biome at each
        // actual root, not the corner of a 16 m cell across a habitat edge.
        self.habitats.retain(|&(u, v), _| {
            (u - x * SIDE).abs().max((v - z * SIDE).abs()) <= (outer + 2) * SIDE
        });
        let mut sample = |u: i32, v: i32| {
            *self
                .points
                .entry((u, v))
                .or_insert_with(|| land_at(c, u, v))
        };
        let mut batch = Batch::default();
        // Neighbouring triangles share both the height and shading normal.
        // All coordinates are integral metres, including the fan centres.
        let mut ids = std::collections::HashMap::<(i32, i32), u32>::new();
        // The mountain mesh begins on this same world-aligned grid.
        let ring = (cz - extent..cz + extent)
            .flat_map(|j| (cx - extent..cx + extent).map(move |i| (i - x, j - z)))
            .filter(|&(i, j)| !inside(i, j, inner))
            .map(|(i, j)| Cell {
                at: (x + i, z + j),
                step: border((i, j), inner, detail),
            });
        let cells =
            self.waiting
                .iter()
                .copied()
                .chain(ring.take(if transient { 0 } else { usize::MAX }));
        for Cell { at, step } in cells {
            let (i, j) = (at.0 - x, at.1 - z);
            let (u, v) = ((x + i) * SIDE, (z + j) * SIDE);
            let corners = [(u, v), (u, v + SIDE), (u + SIDE, v + SIDE), (u + SIDE, v)];
            let pts = corners.map(|(a, b)| sample(a, b));
            let first_index = batch.indices.len();
            let mut emit = |tri: [(Vec3, Vec3, Zone); 3]| {
                let n = (tri[1].0 - tri[0].0)
                    .cross(tri[2].0 - tri[0].0)
                    .normalize_or(Vec3::Y);
                for (p, col, _) in tri {
                    let id = *ids.entry((p.x as i32, p.z as i32)).or_insert_with(|| {
                        let id = batch.vertex_count() as u32;
                        batch.vertex(p, Vec3::ZERO, col);
                        id
                    });
                    let v = &mut batch.normals[id as usize];
                    *v = (Vec3::from(*v) + n).to_array();
                    batch.indices.push(id);
                }
            };
            // Stitch every adjacent side, including stairs along a circular
            // boundary. A split side must never introduce a T-junction on
            // the other side of this tile.
            let mut step = step;
            // Here it meets the ground near the eye, which has points of its own.
            let nearer = step.map(|s| s == 4);
            // Never subdivide the outer rim bordering the mountain mesh.
            // A shared edge depends only on its endpoints, even on pages
            // built independently or during a focus change.
            for k in 0..4 {
                let (a, b) = corners[k];
                let (d, e) = corners[(k + 1) % 4];
                let rim = (a == d && (a - cx * SIDE).abs() == extent * SIDE)
                    || (b == e && (b - cz * SIDE).abs() == extent * SIDE);
                if step[k] == SIDE && !rim {
                    let (lo, hi) = (pts[k].0.y, pts[(k + 1) % 4].0.y);
                    if shore_edge(lo, hi) {
                        step[k] = 4;
                    } else if lo.min(hi) > highlands::FOOT && !transient {
                        // Mirror the live four-metre pitch for the closest
                        // highland ring. Adjacent cells share this midpoint.
                        let mx = (a + d) / 2 - x * SIDE;
                        let mz = (b + e) / 2 - z * SIDE;
                        if mx * mx + mz * mz <= (SIDE * 10).pow(2) {
                            step[k] = 4;
                        }
                    }
                }
            }
            let worked = |i: i32, j: i32| {
                let g = c.global((x + i) * SIDE, (z + j) * SIDE);
                country::at(g).is_some_and(|l| l.worked(g))
            };
            let inland = |i: i32, j: i32| {
                let (a, b) = (i + x - cx, j + z - cz);
                a.min(b) > -extent && a.max(b) < extent - 1
            };
            // Fields and roads need their own points, and whoever lies next
            // to them has to share those along the edge.
            let own = inland(i, j) && worked(i, j);
            for (k, (di, dj)) in NEIGHBORS.into_iter().enumerate() {
                let theirs = || inland(i + di, j + dj) && worked(i + di, j + dj);
                if step[k] > 1 && !nearer[k] && (own || theirs()) {
                    step[k] = FINE;
                }
            }
            if own {
                const N: i32 = SIDE / FINE;
                // The four metres along the side that a point there lies on.
                let span = |k: usize, (a, b): (i32, i32)| {
                    let along = |v: i32| v.div_euclid(4) * 4;
                    if k % 2 == 0 {
                        ((a, along(b)), (a, along(b) + 4))
                    } else {
                        ((along(a), b), (along(a) + 4, b))
                    }
                };
                for part in 0..N * N {
                    let (a, b) = (part % N, part / N);
                    let (u, v) = (u + a * FINE, v + b * FINE);
                    let corners = [(u, v), (u, v + FINE), (u + FINE, v + FINE), (u + FINE, v)];
                    let mut pts = corners.map(|(a, b)| sample(a, b));
                    let outside = [a == 0, b == N - 1, a == N - 1, b == 0];
                    let mut split = [false; 4];
                    for k in (0..4).filter(|&k| outside[k]) {
                        let low = (
                            corners[k].0.min(corners[(k + 1) % 4].0),
                            corners[k].1.min(corners[(k + 1) % 4].1),
                        );
                        let (from, to) = span(k, low);
                        let (p, q) = (sample(from.0, from.1), sample(to.0, to.1));
                        split[k] = step[k] == 1
                            || if nearer[k] {
                                shore_edge(p.0.y, q.0.y)
                            } else {
                                shore_edge(pts[k].0.y, pts[(k + 1) % 4].0.y)
                            };
                        if nearer[k] && !split[k] {
                            // Between two of its points the other side is straight.
                            for l in [k, (k + 1) % 4] {
                                if corners[l] != from && corners[l] != to {
                                    pts[l].0.y = (p.0.y + q.0.y) / 2.;
                                }
                            }
                        }
                    }
                    if split == [false; 4] {
                        emit([pts[0], pts[1], pts[2]]);
                        emit([pts[0], pts[2], pts[3]]);
                        continue;
                    }
                    let middle = sample(u + FINE / 2, v + FINE / 2);
                    for k in 0..4 {
                        let (from, to) = (corners[k], corners[(k + 1) % 4]);
                        let mut prev = pts[k];
                        for l in if split[k] { 1..=FINE } else { FINE..=FINE } {
                            let p = if l == FINE {
                                pts[(k + 1) % 4]
                            } else {
                                sample(
                                    from.0 + (to.0 - from.0) * l / FINE,
                                    from.1 + (to.1 - from.1) * l / FINE,
                                )
                            };
                            emit([middle, prev, p]);
                            prev = p;
                        }
                    }
                }
            }
            let refine = maximum && !transient && i * i + j * j <= outer * outer;
            if own {
            } else if step == [4; 4] && pts.iter().all(|p| p.0.y > highlands::FOOT) {
                // A fan radiating from one centre can turn a traversing
                // ridge into a comb. Keep regular quads and follow the
                // shorter height diagonal, with no extra boundary samples.
                for dz in (0..SIDE).step_by(4) {
                    for dx in (0..SIDE).step_by(4) {
                        let (a, b) = (u + dx, v + dz);
                        let p = sample(a, b);
                        let q = sample(a, b + 4);
                        let r = sample(a + 4, b + 4);
                        let s = sample(a + 4, b);
                        if (p.0.y - r.0.y).abs() < (q.0.y - s.0.y).abs() {
                            emit([p, q, r]);
                            emit([p, r, s]);
                        } else {
                            emit([p, q, s]);
                            emit([s, q, r]);
                        }
                    }
                }
            } else if step == [SIDE; 4] && !refine {
                emit([pts[0], pts[1], pts[2]]);
                emit([pts[0], pts[2], pts[3]]);
            } else {
                let middle = sample(u + SIDE / 2, v + SIDE / 2);
                for (k, pitch) in step.into_iter().enumerate() {
                    let (a, b) = corners[k];
                    let (d, e) = corners[(k + 1) % 4];
                    let mut prev = pts[k];
                    let at = |l| (a + (d - a) * l / SIDE, b + (e - b) * l / SIDE);
                    for l in (pitch..=SIDE).step_by(pitch as usize) {
                        let (sx, sz) = at(l);
                        let p = sample(sx, sz);
                        if matches!(pitch, FINE | 4) && shore_edge(prev.0.y, p.0.y) {
                            for m in l - pitch + 1..l {
                                let (sx, sz) = at(m);
                                let sub = sample(sx, sz);
                                emit([middle, prev, sub]);
                                prev = sub;
                            }
                        }
                        emit([middle, prev, p]);
                        prev = p;
                    }
                }
            }

            // Bound the number of trials per tile. Only fertile slopes can
            // use the extra candidates and each root tests its own biome.
            let distance = ((i * i + j * j) as f32).sqrt();
            let fade = 1. - smooth((distance / outer as f32 - 0.72) / 0.28);
            if fade <= 0. || pts.iter().all(|pt| pt.0.y <= WATER) {
                continue;
            }
            let g = c.global(u, v);
            let region = land();
            for n in 0..16u64 {
                let presence = region.hash(g.x, g.y, 8590 + n);
                if presence >= fade {
                    continue;
                }
                let a = region.hash(g.x, g.y, 8500 + n * 3);
                let b = region.hash(g.x, g.y, 8501 + n * 3);
                let at = Vec2::new(u as f32 + a * SIDE as f32, v as f32 + b * SIDE as f32);
                let Some((y, up)) = stand_surface(&batch, first_index, at) else {
                    continue;
                };
                if y <= WATER + 0.39 || up < 0.56 || (n >= 9 && up > 0.995) {
                    continue;
                }
                let cell = (at.x.floor() as i32, at.y.floor() as i32);
                let p = c.global(cell.0, cell.1);
                if y > highlands::FOOT {
                    let mut site = planet::site(p.x, p.y);
                    highlands::activity::apply(&mut site, p, c.water.clock);
                    let h = highlands::Patch::at(p, site, up);
                    if presence >= h.tree_cover() {
                        continue;
                    }
                }
                let cover = region.noise(p.x as f32, p.y as f32, 31., 912);
                if n < 9 && n as f32 > cover * 9. {
                    continue;
                }
                let habitat = *self.habitats.entry(cell).or_insert_with(|| {
                    if planet::home(p.x, p.y) {
                        c.water
                            .ecology
                            .zone(c.zone(), p.x as f32 + 0.5, p.y as f32 + 0.5)
                    } else {
                        c.zone().unwrap_or_else(|| planet::site(p.x, p.y).zone())
                    }
                });
                if habitat.bare() || matches!(habitat, Zone::Tundra | Zone::Grassland) {
                    continue;
                }
                let hill = habitat.hillside(up);
                let density = if matches!(habitat, Zone::Plains | Zone::Savanna) {
                    0.28
                } else {
                    0.83
                };
                let abundance = smooth((cover + density - 0.86 + 0.24 * hill) * 3.5);
                let chance = if n < 9 { abundance } else { abundance * hill };
                let stays = || {
                    let luck = region.hash(g.x, g.y, 8503 + n * 3);
                    country::at(p).is_none_or(|l| l.keeps(l.own(p), luck))
                };
                if presence < fade * chance && stays() {
                    let h = region.hash(g.x, g.y, 8502 + n * 3);
                    self.stands.push((Vec3::new(at.x, y, at.y), habitat, h));
                }
            }
        }
        batch.end_patch();
        for n in &mut batch.normals {
            *n = Vec3::from(*n).normalize_or(Vec3::Y).to_array();
        }
        // Four texels to the right of neutral is still in the white
        // gutter. Identify the stitched terrain to the ground shader.
        batch.uv.resize(
            batch.positions.len(),
            [0.75 + 4. / 1024., ground_art::NEUTRAL[1]],
        );
        let mut mesh = batch.mesh();
        mesh.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
        self.mesh = Some(
            cmd.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat),
                bevy::pbr::NotShadowCaster,
                Name::new("Distant terrain"),
            ))
            .id(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_roots_follow_both_faces_of_a_stitched_bank() {
        let mut m = Batch::default();
        for p in [
            Vec3::ZERO,
            Vec3::new(0., 2., 4.),
            Vec3::new(4., 3., 4.),
            Vec3::new(4., 1., 0.),
            Vec3::new(2., 5., 2.),
        ] {
            m.vertex(p, Vec3::Y, Vec3::ONE);
        }
        m.indices.extend([4, 0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0]);
        for (x, z, h) in [
            (1., 1., 2.5),
            (1., 3., 3.5),
            (3., 3., 4.),
            (3., 1., 3.),
            (2., 2., 5.),
        ] {
            let (y, up) = stand_surface(&m, 0, Vec2::new(x, z)).unwrap();
            assert!((y - h).abs() < 1e-5 && up > 0.);
        }
        assert!(stand_surface(&m, 0, Vec2::new(4.1, 2.)).is_none());
    }

    #[test]
    fn every_diagonal_edge_meets_the_real_heights() {
        let c = direct::Control::default();
        let mut world = World::new();
        let mut meshes = Assets::default();
        let mut vista = Vista::default();
        let center = (-5, 3);
        vista.sync(
            &mut world.commands(),
            &mut meshes,
            default(),
            &c,
            center,
            20,
            20,
            Some(320.),
            None,
        );
        world.flush();
        let mesh = meshes
            .get(&world.get::<Mesh3d>(vista.mesh.unwrap()).unwrap().0)
            .unwrap();
        let vertices = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let sampled: std::collections::HashSet<_> =
            vertices.iter().map(|p| p.map(f32::to_bits)).collect();
        let mut double = 0;
        for i in -21..=21 {
            for j in -21..=21 {
                if inside(i, j, 20) {
                    continue;
                }
                let (x, z) = ((i + center.0) * SIDE, (j + center.1) * SIDE);
                let mut edges = 0;
                for (dx, dz) in NEIGHBORS {
                    if !inside(i + dx, j + dz, 20) {
                        continue;
                    }
                    edges += 1;
                    for k in 0..=SIDE {
                        let u = x + dx.max(0) * SIDE + dz.abs() * k;
                        let v = z + dz.max(0) * SIDE + dx.abs() * k;
                        let point = [u as f32, c.vertex(u, v), v as f32];
                        assert!(
                            sampled.contains(&point.map(f32::to_bits)),
                            "unmatched edge {i},{j} at {point:?}"
                        );
                    }
                }
                if edges == 2 {
                    double += 1;
                }
            }
        }
        assert!(double >= 4);
    }

    #[test]
    fn maximum_range_is_covered_during_turns_and_tile_crossings() {
        let mut app = App::new();
        app.init_resource::<Chunks>()
            .init_resource::<direct::Control>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(settings::Settings {
                world_detail: 100,
                render_distance: 320.,
                ..default()
            })
            .insert_resource(CameraRig {
                target: Vec3::ZERO,
                distance: 19.,
            })
            .add_systems(Update, stream);
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Transform::IDENTITY,
                Projection::Perspective(PerspectiveProjection::default()),
            ))
            .id();
        for (x, z, dir) in [(0, 0, Vec3::NEG_Z), (0, 0, Vec3::Z), (-1, 1, Vec3::X)] {
            let target = Vec3::new((x * SIDE) as f32, 0., (z * SIDE) as f32);
            app.world_mut().resource_mut::<CameraRig>().target = target;
            *app.world_mut().get_mut::<Transform>(camera).unwrap() =
                Transform::from_translation(target + Vec3::Y * 2.).looking_to(dir, Vec3::Y);
            app.update();
            let w = app.world();
            let chunks = w.resource::<Chunks>();
            let mut covered: std::collections::HashSet<_> = chunks.live.keys().copied().collect();
            assert!(chunks.vista.mesh.is_some());
            for page in chunks.loading.iter() {
                assert!(w.get::<Mesh3d>(page.mesh.unwrap()).is_some());
                for cell in &page.waiting {
                    assert!(covered.insert(cell.at), "overlap at {:?}", cell.at);
                    for (k, (dx, dz)) in NEIGHBORS.into_iter().enumerate() {
                        let neighbor = (cell.at.0 + dx, cell.at.1 + dz);
                        if chunks.live.contains_key(&neighbor)
                            || !inside(neighbor.0 - x, neighbor.1 - z, 20)
                        {
                            assert_eq!(cell.step[k], 1);
                        }
                    }
                }
            }
            for i in -20..=20 {
                for j in -20..=20 {
                    assert_eq!(
                        covered.contains(&(x + i, z + j)),
                        inside(i, j, 20),
                        "at {i},{j}"
                    );
                }
            }
        }
    }

    #[test]
    fn full_distance_keeps_a_horizon_and_retires_placeholders() {
        let mut world = World::new();
        let mut meshes = Assets::default();
        let mut vista = Vista::default();
        let c = direct::Control::default();
        let mut update = |holes: Option<Vec<Key>>| {
            vista.sync(
                &mut world.commands(),
                &mut meshes,
                default(),
                &c,
                (0, 0),
                20,
                20,
                Some(320.),
                holes.map(|v| {
                    v.into_iter()
                        .map(|at| Cell {
                            at,
                            step: [SIDE; 4],
                        })
                        .collect()
                }),
            );
            world.flush();
            vista.mesh.map(|id| {
                let mesh = meshes.get(&world.get::<Mesh3d>(id).unwrap().0).unwrap();
                let points = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                let extent = points.iter().map(|p| p[0].abs()).fold(0., f32::max);
                (id, extent)
            })
        };
        assert!(inside(20, 0, 20));
        assert!(inside(16, 14, 20));
        assert!(inside(-15, -15, 20));
        assert!(!inside(18, 18, 20));
        let (horizon, reach) = update(None).unwrap();
        assert!(reach > 320. && reach < daylight::SKY_RADIUS);
        let preview = update(Some(vec![(6, 3), (12, 1)])).unwrap();
        assert_eq!(preview.1, 13. * SIDE as f32);
        assert_eq!(update(Some(vec![(6, 3), (12, 1)])), Some(preview));
        assert_eq!(update(Some(vec![(6, 3)])).unwrap().1, 7. * SIDE as f32);
        assert!(update(Some(vec![])).is_none());
        assert!(world.get::<Mesh3d>(horizon).is_none());
        assert!(world.get::<Mesh3d>(preview.0).is_none());
    }

    #[test]
    fn vista_tracks_range_and_reuses_stationary_mesh() {
        let mut world = World::new();
        let mut meshes = Assets::default();
        let mut vista = Vista::default();
        let control = direct::Control::default();
        let mut update = |range| {
            vista.sync(
                &mut world.commands(),
                &mut meshes,
                default(),
                &control,
                (0, 0),
                3,
                2,
                range,
                None,
            );
            world.flush();
            vista.mesh.map(|entity| {
                let mesh = meshes.get(&world.get::<Mesh3d>(entity).unwrap().0).unwrap();
                let points = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                assert!(points.iter().all(|p| p.iter().all(|v| v.is_finite())));
                for i in 0..=4 {
                    assert!(
                        points
                            .iter()
                            .any(|p| p[0] == -48. && p[2] == (i * 4) as f32)
                    );
                }
                (entity, points.len())
            })
        };
        let small = update(Some(64.)).unwrap();
        assert_eq!(update(Some(64.)), Some(small));
        let large = update(Some(320.)).unwrap();
        assert!(large.1 > small.1);
        assert!(update(None).is_none());
        assert!(world.get::<Mesh3d>(small.0).is_none());
        assert!(world.get::<Mesh3d>(large.0).is_none());
    }
}
