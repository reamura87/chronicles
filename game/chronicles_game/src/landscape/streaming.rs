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
        // A field edge can contain a single stem skipped by the sparse
        // pass. Share the surviving mesh instead of uploading a zero-vertex
        // shadow caster without UVs. Both passes use the same material.
        let fine = fine.filter(|mesh| mesh.count_vertices() != 0);
        let (fine, distant) = if distant.count_vertices() == 0 {
            (None, fine.expect("populated vegetation mesh"))
        } else {
            (fine, distant)
        };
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
    // An empty grove is also a completed result.
    pub grove: Option<vegetation::Grove>,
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
    let wood = (wood.vertex_count() > 0).then(|| {
        wood.project_neutral();
        wood.mesh()
    });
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
        grove: None,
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
        remote: default(),
        building_floors: vec![],
        aloft: None,
        occupants: default(),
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

/// Separate layers at long range. At normal range, only defer replacements
/// where an existing tile can cover the wait without leaving a hole.
pub(super) enum Layout<'a> {
    Split(
        &'a std::collections::BTreeSet<Key>,
        &'a std::collections::BTreeSet<Key>,
    ),
    Whole(&'a BTreeMap<Key, bool>),
}

#[derive(Default)]
pub(super) struct Workers {
    split: bool,
    wanted: std::collections::HashSet<(Key, bool)>,
    inputs: Option<Arc<(direct::Control, gathering::Sites)>>,
    jobs: BTreeMap<(Key, bool), Task<Tile>>,
    staged: BTreeMap<(Key, bool), Tile>,
    last_eye: Option<Vec2>,
    forecast: Option<(Key, i32)>,
    outer: BTreeMap<Key, Task<Tile>>,
}

// Predict the first edge the camera target will cross. Backing up and
// strafing also move the terrain window, independently of the yaw.
fn next_center(eye: Vec2, delta: Vec2) -> Option<Key> {
    let (x, z) = terrain::chunk(eye.x, eye.y);
    let time = |p: f32, v: f32, i: i32| {
        if v == 0. {
            f32::INFINITY
        } else {
            (((i + i32::from(v > 0.)) * SIDE) as f32 - p) / v
        }
    };
    if delta == Vec2::ZERO {
        None
    } else if time(eye.x, delta.x, x) < time(eye.y, delta.y, z) {
        Some((x + delta.x.signum() as i32, z))
    } else {
        Some((x, z + delta.y.signum() as i32))
    }
}

// The authoritative position moves in decimetres. On an oblique walk
// consecutive grid steps can alternate between the two axes. Forecast from
// the continuous heading so those steps do not cancel each other's jobs.
fn travel(heading: Option<Vec2>, delta: Vec2) -> Vec2 {
    heading.filter(|way| way.dot(delta) > 0.).unwrap_or(delta)
}

const JOBS: usize = 10;

impl Workers {
    pub(super) fn refresh_forecast(&mut self, c: &direct::Control) {
        if self.inputs.as_ref().is_some_and(|data|
            data.0.water.epoch() != c.water.epoch() || data.0.water.desert != c.water.desert
        ) {
            self.inputs = None;
            self.outer.clear();
            self.forecast = None;
        }
    }

    // Use idle worker slots on the ordinary square grid. This strip stays
    // on the CPU until requested. Misses still get immediate coverage.
    pub(super) fn prepare_vista(&self, vista: &mut vista::Vista, meshes: &mut Assets<Mesh>) {
        if let (Some((key, _)), Some(data)) = (self.forecast, &self.inputs) {
            vista.anticipate(key, data, meshes);
        }
    }

    pub(super) fn anticipate(&mut self, c: &direct::Control, eye: Vec2, radius: i32) {
        let Some(pool) = AsyncComputeTaskPool::try_get() else {
            return;
        };
        let Some(previous) = self.last_eye.replace(eye) else {
            return;
        };
        let Some(next) = next_center(eye, travel(c.heading, eye - previous)) else {
            return;
        };
        if self.forecast == Some((next, radius)) {
            return;
        }
        self.forecast = Some((next, radius));
        self.outer.clear();
        let (x, z) = terrain::chunk(eye.x, eye.y);
        let (dx, dz) = (next.0 - x, next.1 - z);
        let data = self.inputs.get_or_insert_with(|| Arc::new((snapshot(c), hidden_sites(c))));
        // Reserve one worker slot for the stitched horizon.
        for n in 0..(2 * radius + 1).min(JOBS as i32 - 1) {
            let side = if n % 2 == 0 { n / 2 } else { -(n + 1) / 2 };
            let key = (next.0 + radius * dx + side * dz, next.1 + radius * dz + side * dx);
            let data = data.clone();
            self.outer.insert(key, pool.spawn(async move {
                let mut tile = generate(&data.0, &data.1, key, false, false, false, Detail::Full);
                tile.grove = Some(vegetation::distant_leaves(key, &data.0));
                tile
            }));
        }
    }

    // A sudden turn can cross an edge before the predicted horizon is
    // ready. Keep the complete previous grid (including its near detail)
    // while building the new ring. Never wait on a worker in Update.
    pub(super) fn crossing(
        &mut self,
        c: &direct::Control,
        vista: &mut vista::Vista,
        meshes: &mut Assets<Mesh>,
        key: Key,
    ) -> bool {
        if AsyncComputeTaskPool::try_get().is_none() {
            return false;
        }
        let data = self
            .inputs
            .get_or_insert_with(|| Arc::new((snapshot(c), hidden_sites(c))));
        vista.anticipate(key, data, meshes);
        vista.waiting_for(key)
    }

    pub(super) fn take_outer(&mut self, key: Key) -> Option<Tile> {
        block_on(poll_once(&mut self.outer.remove(&key)?))
    }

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
        layout: Layout<'_>,
    ) -> Vec<(Key, bool, Tile)> {
        let pool = AsyncComputeTaskPool::get();
        let mut ready = Vec::new();
        let split = matches!(layout, Layout::Split(..));
        if split != self.split {
            self.cancel_invisible();
            self.split = split;
        }
        self.forecast = None;
        self.outer.retain(|key, _| matches!(layout, Layout::Whole(resident)
            if !resident.contains_key(key) && requests.contains(&(*key, false))));
        // Bound uploads separately from generation. A single close patch can
        // exceed the whole budget: always let the first ready one through.
        const BUDGET: usize = 3 * 1024 * 1024;
        let mut bytes = 0;
        self.wanted.clear();
        requests.retain(|&(key, near)| {
            // A tile can change LOD while its seasonal replacement is in flight.
            let request = (key, near);
            let immediate = match layout {
                Layout::Whole(resident) => !resident.contains_key(&key),
                Layout::Split(stale, weathered) => {
                    let close = (key.0 - center.0).abs().max((key.1 - center.1).abs()) <= 2;
                    !near
                        || close
                            && !stale.contains(&key)
                            && !weathered.contains(&key)
                            && !self.jobs.contains_key(&request)
                            && !self.staged.contains_key(&request)
                }
            };
            if immediate {
                return true;
            }
            self.wanted.insert(request);
            if ready.len() >= 4 || bytes >= BUDGET {
                return false;
            }
            if let Some(task) = self.jobs.get_mut(&request) {
                if let Some(tile) = block_on(poll_once(task)) {
                    self.jobs.remove(&request);
                    self.staged.insert(request, tile);
                }
            } else if !self.staged.contains_key(&request)
                && self.jobs.len() + self.staged.len() + self.outer.len() < JOBS
            {
                let data = self
                    .inputs
                    .get_or_insert_with(|| Arc::new((snapshot(c), hidden.clone())))
                    .clone();
                let detail = if split {Detail::needed(key, center)} else {Detail::Full};
                self.jobs.insert(
                    request,
                    pool.spawn(
                        async move { generate(&data.0, &data.1, key, near, split, split, detail) },
                    ),
                );
            }
            if let Some(tile) = self.staged.get(&request) {
                let cost = tile.bytes();
                if ready.is_empty() || bytes + cost <= BUDGET {
                    bytes += cost;
                    ready.push((key, near, self.staged.remove(&request).unwrap()));
                } else {
                    // Preserve distance priority rather than starving large tiles.
                    bytes = BUDGET;
                }
            }
            false
        });
        self.jobs.retain(|key, _| self.wanted.contains(key));
        self.staged.retain(|key, _| self.wanted.contains(key));
        ready
    }
}

#[test]
fn outer_strip_tracks_travel_in_both_directions() {
    assert_eq!(next_center(Vec2::ZERO, Vec2::ZERO), None);
    assert_eq!(next_center(Vec2::new(15., 3.), Vec2::ONE), Some((1, 0)));
    assert_eq!(next_center(Vec2::new(-15., -2.), Vec2::NEG_X), Some((-2, -1)));
    assert_eq!(next_center(Vec2::new(-15., -2.), Vec2::Y), Some((-1, 0)));
    assert_eq!(next_center(Vec2::new(5., 0.), Vec2::NEG_Y), Some((0, -1)));
}

#[test]
fn oblique_steps_keep_one_forecast_until_the_next_turn() {
    let eye = Vec2::new(15., -4.);
    let heading = Vec2::new(0.8, 0.6);
    for step in [Vec2::X, Vec2::Y, Vec2::ONE, Vec2::X] {
        assert_eq!(next_center(eye, travel(Some(heading), step)), Some((1, -1)));
    }
    assert_eq!(travel(Some(heading), Vec2::ZERO), Vec2::ZERO);
    assert_eq!(travel(Some(heading), Vec2::NEG_X), Vec2::NEG_X);
    assert_eq!(travel(None, Vec2::Y), Vec2::Y);
}

#[test]
fn a_sparse_field_reuses_the_only_populated_level_for_shadows() {
    let mut stem = Batch::default();
    stem.tri(Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ONE);
    stem.project_neutral();
    let levels = Levels::new(Some(stem.mesh()), Batch::default().mesh());
    let mut meshes = Assets::<Mesh>::default();
    let ([fine, thin], _) = levels.upload(&mut meshes);
    assert_eq!(fine, thin);
    let mesh = meshes.get(&thin).unwrap();
    assert_eq!(mesh.count_vertices(), 3);
    assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
}

#[test]
fn predicting_a_strip_is_bounded_and_does_not_change_the_woodland() {
    AsyncComputeTaskPool::get_or_init(default);
    let mut c = direct::Control::default();
    let mut workers = Workers::default();
    workers.anticipate(&c, Vec2::new(1., 1.), 4);
    workers.anticipate(&c, Vec2::new(2., 1.), 4);
    assert_eq!(workers.outer.len(), 9);
    assert!(workers.outer.keys().all(|&(x, _)| x == 5));
    workers.anticipate(&c, Vec2::new(1., 1.), 4);
    assert!(workers.outer.len() <= JOBS);
    assert!(workers.outer.keys().all(|&(x, _)| x == -5));
    let key = (-5, 0);
    let tile = block_on(workers.outer.remove(&key).unwrap());
    let expected = generate(&c, &c.removed, key, false, false, false, Detail::Full);
    assert_eq!(tile.ground.get_index_buffer_bytes(), expected.ground.get_index_buffer_bytes());
    assert_eq!(tile.ground.create_packed_vertex_buffer_data(),
        expected.ground.create_packed_vertex_buffer_data());
    let actual=tile.grove.unwrap().0;
    let direct=vegetation::distant_leaves(key, &c).0;
    let packed=|m:Mesh|m.create_packed_vertex_buffer_data();
    assert_eq!(actual.map(packed),direct.map(packed));
    c.water.desert = !c.water.desert;
    workers.refresh_forecast(&c);
    assert!(workers.outer.is_empty());
    assert!(workers.inputs.is_none());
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
fn crossing_defers_only_replacements_and_cancels_them_on_return() {
    AsyncComputeTaskPool::get_or_init(default);
    let c = direct::Control::default();
    let mut workers = Workers::default();
    let near = (2, 0);
    let far = (-3, 0);
    let new = (4, 0);
    let resident = BTreeMap::from([(near,false), (far,true)]);
    let mut requests = vec![(near,true),(far,false),(new,false)];
    let run = |workers:&mut Workers, req:&mut Vec<_>|
        workers.queue(&c,&c.removed,req,(0,0),Layout::Whole(&resident));
    assert!(run(&mut workers,&mut requests).is_empty());
    assert_eq!(requests,[(new,false)]);
    assert_eq!(workers.jobs.len(),2);
    // Turning back invalidates both in-flight replacements.
    assert!(run(&mut workers,&mut requests).is_empty());
    assert!(workers.jobs.is_empty() && workers.staged.is_empty());
    let mut requested=vec![(near,true),(far,false)];
    for _ in 0..4000 {
        let mut queue=requested.clone();
        let done=run(&mut workers,&mut queue);
        assert!(queue.is_empty());
        for (key, detail, tile) in done {
            assert!(requested.contains(&(key,detail)));
            requested.retain(|(k,_)| *k!=key);
            assert!(tile.crown.is_none() && tile.plants.is_none());
            let expected=generate(&c,&c.removed,key,detail,false,false,Detail::Full);
            assert_eq!(tile.ground.count_vertices(),expected.ground.count_vertices());
            assert_eq!(tile.ground.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().get_bytes(),
                expected.ground.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().get_bytes());
        }
        if requested.is_empty() { return; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("tile replacements did not settle");
}

#[test]
fn changing_detail_discards_a_staged_seasonal_tile() {
    AsyncComputeTaskPool::get_or_init(default);
    let c = direct::Control::default();
    let key = (3, 1);
    let resident = BTreeMap::from([(key, false)]);
    let mut workers = Workers::default();
    let low = generate(&c, &c.removed, key, false, false, false, Detail::Full);
    workers.staged.insert((key, false), low);
    let mut high = vec![(key, true)];
    let ready = workers.queue(&c, &c.removed, &mut high, key, Layout::Whole(&resident));
    assert!(ready.is_empty() && high.is_empty());
    assert!(workers.staged.is_empty());
    assert!(workers.jobs.contains_key(&(key, true)));

    // Even the closest tile can wait when the old surface is still there.
    let stale = default();
    let weathered = std::collections::BTreeSet::from([key]);
    let mut requests = vec![(key, true), ((4, 1), true)];
    workers.queue(
        &c,
        &c.removed,
        &mut requests,
        key,
        Layout::Split(&stale, &weathered),
    );
    assert_eq!(requests, [((4, 1), true)]);
    assert!(workers.jobs.contains_key(&(key, true)));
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
