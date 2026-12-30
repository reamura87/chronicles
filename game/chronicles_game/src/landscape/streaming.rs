//! Keep terrain and its matching canopy together across camera turns.
use super::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use std::sync::Arc;

type Key = (i32, i32);

// Generate the same geometry the renderer selects. Prewarm two rings before
// each switch and keep the richer result while the tile stays resident.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Detail {
    Outer,
    Canopy,
    Full,
}

impl Detail {
    pub(super) fn needed(key: Key, center: Key) -> Self {
        let rings = (key.0 - center.0).abs().max((key.1 - center.1).abs());
        if rings <= THIN + 2 {
            Self::Full
        } else if rings <= vegetation::FAR + 2 {
            Self::Canopy
        } else {
            Self::Outer
        }
    }
}

// The second mesh is always present. A missing first mesh is outside
// its prefetch radius, so neither its CPU data nor a GPU copy is needed.
pub(super) struct Levels {
    pub fine: Option<Mesh>,
    pub distant: Mesh,
    bounds: Aabb,
}

impl Levels {
    fn new(fine: Option<Mesh>, distant: Mesh) -> Self {
        use bevy::render::mesh::MeshAabb;
        // Mesh assets are moved to the GPU. A later LOD switch cannot
        // recompute its bounds from an already extracted asset.
        let mut bounds = distant.compute_aabb();
        if let Some(fine) = fine.as_ref().and_then(Mesh::compute_aabb) {
            bounds = Some(if let Some(b) = bounds {
                Aabb::from_min_max(
                    b.min().min(fine.min()).into(),
                    b.max().max(fine.max()).into(),
                )
            } else {
                fine
            });
        }
        let mut bounds = bounds.expect("populated vegetation mesh");
        bounds.half_extents += bevy::math::Vec3A::splat(0.75);
        Self {
            fine,
            distant,
            bounds,
        }
    }

    pub(super) fn upload(self, meshes: &mut Assets<Mesh>) -> ([Handle<Mesh>; 2], Aabb) {
        let mut upload = |mut m: Mesh| {
            m.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
            meshes.add(m)
        };
        let low = upload(self.distant);
        (
            [self.fine.map(upload).unwrap_or_else(|| low.clone()), low],
            self.bounds,
        )
    }
}
pub(super) struct Tile {
    pub detail: Detail,
    pub ground: Mesh,
    pub galleries: Option<Mesh>,
    pub wood: Option<Mesh>,
    /// The small plants, for near and for far.
    pub plants: Option<Levels>,
    pub stones: Vec<water_view::Stone>,
    /// Its leaves, for the middle distance and for far away.
    pub crown: Option<Levels>,
}

pub(super) fn generate(
    c: &direct::Control,
    hidden: &gathering::Sites,
    (i, j): Key,
    near: bool,
    crown: bool,
    split: bool,
    detail: Detail,
) -> Tile {
    let mut galleries = Batch::default();
    let mut wood = Batch::default();
    let mut plants = [false, true].map(|thin| Batch { thin, ..default() });
    let first = usize::from(detail != Detail::Full);
    let layers = split.then_some(&mut plants[first..]);
    let mut batch = if !near {
        build_far(c, (i, j))
    } else if !c.is_home_tile((i, j)) {
        frontier(c, (i, j), layers, Some(&mut galleries))
    } else {
        build_ground(
            i,
            j,
            &c.paving,
            hidden,
            &c.earth,
            c.zone(),
            &c.water.ecology,
            crown.then_some(&mut wood),
            layers,
        )
    };
    if near && !c.rushing() {
        vegetation::extra_wood(if crown { &mut wood } else { &mut batch }, c, (i, j));
    }
    let wood = (wood.vertex_count() > 0).then(|| wood.mesh());
    let mut stones = std::mem::take(&mut batch.stones);
    stones.append(&mut plants[first].stones);
    let plants = (plants[first].vertex_count() > 0).then(|| {
        let bake = |mut low: Batch| {
            low.project_neutral();
            low.mesh()
        };
        let [fine, thin] = plants;
        Levels::new((first == 0).then(|| bake(fine)), bake(thin))
    });
    Tile {
        detail,
        ground: batch.mesh(),
        galleries: (galleries.vertex_count() != 0).then(|| galleries.mesh()),
        wood,
        plants,
        stones,
        crown: if crown {
            vegetation::full_canopy((i, j), c, detail != Detail::Outer)
                .map(|(fine, distant)| Levels::new(fine, distant))
        } else {
            None
        },
    }
}

// Build an immutable view of the inputs used by ground, wood and foliage.
// Do not rebuild navigation, simulate a player, or copy the resident catalog.
pub(crate) fn snapshot(c: &direct::Control) -> direct::Control {
    direct::Control {
        origin: c.origin,
        fast: c.fast,
        direction: c.direction,
        preview_zone: c.preview_zone,
        water: c.water.clone(),
        earth: c.earth.clone(),
        paving: c.paving.clone(),
        removed: c.removed.clone(),
        lanes: c.lanes.clone(),
        area: chronicles_core::WalkArea {
            bounds: c.area.bounds,
            obstacles: vec![],
        },
        arrival: None,
        window: default(),
        tracks: default(),
        roofs: default(),
        nearby_age: 0,
        nearby: None,
        history: default(),
        pending: None,
        motion: default(),
        aim: None,
        sites: default(),
        action: default(),
        fraction: 0.,
        heading: None,
        off: Vec2::ZERO,
        trail: None,
        pace: 1.,
        drags: false,
        laden: false,
        wind: default(),
        lies: false,
        building_obstacles: vec![],
        building_floors: vec![],
        aloft: None,
        rides: None,
        parked: vec![],
        cave: None,
    }
}

impl Tile {
    /// Vertex bytes dominate the upload; include the exact index buffers too.
    fn bytes(&self) -> usize {
        let size = |m: &Mesh| {
            m.attributes()
                .map(|(_, a)| a.get_bytes().len())
                .sum::<usize>()
                + m.indices().map_or(0, |i| {
                    i.len()
                        * match i {
                            bevy::render::mesh::Indices::U16(_) => 2,
                            bevy::render::mesh::Indices::U32(_) => 4,
                        }
                })
        };
        let pair = |p: &Levels| size(&p.distant) + p.fine.as_ref().map_or(0, size);
        size(&self.ground)
            + self.galleries.as_ref().map_or(0, size)
            + self.wood.as_ref().map_or(0, size)
            + self.crown.as_ref().map_or(0, pair)
            + self.plants.as_ref().map_or(0, pair)
    }
}

#[derive(Default)]
pub(super) struct Workers {
    inputs: Option<Arc<(direct::Control, gathering::Sites)>>,
    jobs: BTreeMap<Key, Task<Tile>>,
    staged: BTreeMap<Key, Tile>,
}

impl Workers {
    // Keep the immutable input snapshot between turns. Changes in terrain,
    // vegetation, seed or origin reset the entire worker state in stream().
    pub(super) fn cancel_invisible(&mut self) {
        self.jobs.clear();
        self.staged.clear();
    }

    pub fn queue(
        &mut self,
        c: &direct::Control,
        hidden: &gathering::Sites,
        requests: &mut Vec<(Key, bool)>,
        center: Key,
        stale: &std::collections::BTreeSet<Key>,
    ) -> Vec<(Key, Tile)> {
        let pool = AsyncComputeTaskPool::get();
        let mut ready = Vec::new();
        let mut urgent = Vec::new();
        // Bound uploads separately from generation. A single close patch can
        // exceed the whole budget: always let the first ready one through.
        const BUDGET: usize = 3 * 1024 * 1024;
        let mut bytes = 0;
        let mut wanted = std::collections::HashSet::with_capacity(requests.len());
        for &(key, near) in requests.iter() {
            // What is only to be redrawn in a lighter way can wait for a worker.
            let close = (key.0 - center.0).abs().max((key.1 - center.1).abs()) <= 2;
            if !near
                || close
                    && !stale.contains(&key)
                    && !self.jobs.contains_key(&key)
                    && !self.staged.contains_key(&key)
            {
                urgent.push((key, near));
                continue;
            }
            wanted.insert(key);
            if ready.len() >= 4 || bytes >= BUDGET {
                continue;
            }
            if let Some(task) = self.jobs.get_mut(&key) {
                if let Some(tile) = block_on(poll_once(task)) {
                    self.jobs.remove(&key);
                    self.staged.insert(key, tile);
                }
            } else if !self.staged.contains_key(&key) && self.jobs.len() + self.staged.len() < 10 {
                let data = self
                    .inputs
                    .get_or_insert_with(|| Arc::new((snapshot(c), hidden.clone())))
                    .clone();
                let detail = Detail::needed(key, center);
                self.jobs.insert(
                    key,
                    pool.spawn(
                        async move { generate(&data.0, &data.1, key, true, true, true, detail) },
                    ),
                );
            }
            if let Some(tile) = self.staged.get(&key) {
                let cost = tile.bytes();
                if ready.is_empty() || bytes + cost <= BUDGET {
                    bytes += cost;
                    ready.push((key, self.staged.remove(&key).unwrap()));
                } else {
                    // Preserve distance priority rather than starving large tiles.
                    bytes = BUDGET;
                }
            }
        }
        self.jobs.retain(|key, _| wanted.contains(key));
        self.staged.retain(|key, _| wanted.contains(key));
        *requests = urgent;
        ready
    }
}

#[test]
fn prefetch_retains_identical_visible_meshes() {
    let c = direct::Control::default();
    let center = (0, 0);
    assert_eq!(Detail::needed((-THIN - 2, THIN + 2), center), Detail::Full);
    assert_eq!(
        Detail::needed((vegetation::FAR + 2, 0), center),
        Detail::Canopy
    );
    assert_eq!(
        Detail::needed((0, -vegetation::FAR - 3), center),
        Detail::Outer
    );
    let compare = |a: &Mesh, b: &Mesh| {
        for field in [
            Mesh::ATTRIBUTE_POSITION,
            Mesh::ATTRIBUTE_NORMAL,
            Mesh::ATTRIBUTE_COLOR,
            Mesh::ATTRIBUTE_UV_0,
            Mesh::ATTRIBUTE_TANGENT,
        ] {
            assert_eq!(
                a.attribute(field).unwrap().get_bytes(),
                b.attribute(field).unwrap().get_bytes()
            );
        }
        let indices = |m: &Mesh| m.indices().map(|x| x.iter().collect::<Vec<_>>());
        assert_eq!(indices(a), indices(b));
    };
    for key in [(-1, 0), (0, 1), (12, -3)] {
        let tile = |detail| generate(&c, &c.removed, key, true, true, true, detail);
        let full = tile(Detail::Full);
        for detail in [Detail::Canopy, Detail::Outer] {
            let lean = tile(detail);
            compare(&full.ground, &lean.ground);
            for (x, y, rich) in [
                (&full.crown, &lean.crown, detail == Detail::Canopy),
                (&full.plants, &lean.plants, false),
            ] {
                assert_eq!(x.is_some(), y.is_some());
                if let (Some(a), Some(b)) = (x, y) {
                    assert_eq!(b.fine.is_some(), rich);
                    compare(&a.distant, &b.distant);
                    if let Some(m) = b.fine.as_ref() {
                        compare(a.fine.as_ref().unwrap(), m);
                    }
                }
            }
        }
    }
}

#[test]
fn background_tile_matches_foreground() {
    let c = direct::Control::default();
    let copy = snapshot(&c);
    let key = (3, 1);
    let a = generate(&c, &c.removed, key, true, false, false, Detail::Full);
    let b = generate(&copy, &copy.removed, key, true, true, true, Detail::Full);
    let count = |m: &Mesh| m.indices().map_or(m.count_vertices(), |i| i.len());
    assert_eq!(
        count(&a.ground),
        count(&b.ground)
            + b.wood.as_ref().map_or(0, count)
            + b.plants
                .as_ref()
                .map_or(0, |p| count(p.fine.as_ref().unwrap()))
    );
    assert_eq!(
        b.crown
            .map(|m| (m.fine.as_ref().map(count), count(&m.distant))),
        vegetation::full_canopy(key, &c, true)
            .map(|(fine, far)| (fine.as_ref().map(count), count(&far)))
    );
}

#[test]
fn far_plants_are_all_there_in_fewer_points() {
    let c = direct::Control::default();
    let mut sums = [0; 7];
    for key in (-3..=3).flat_map(|i| (-3..=3).map(move |j| (i, j))) {
        let t = generate(&c, &c.removed, key, true, true, true, Detail::Full);
        let count = |m: &Mesh| m.count_vertices();
        sums[0] += count(&t.ground);
        sums[1] += t.wood.as_ref().map_or(0, count);
        if let Some(levels) = &t.plants {
            sums[2] += count(levels.fine.as_ref().unwrap());
            sums[3] += count(&levels.distant);
        }
        if let Some(levels) = &t.crown {
            sums[4] += count(levels.fine.as_ref().unwrap());
            sums[5] += count(&levels.distant);
        }
        sums[6] += 1;
    }
    println!(
        "ground {} wood {} plants {} thin {} lean {} far {} of {}",
        sums[0], sums[1], sums[2], sums[3], sums[4], sums[5], sums[6]
    );
    assert!(sums[3] * 4 < sums[2] && sums[5] * 4 < sums[4] * 3);
}
