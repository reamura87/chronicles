//! Non-noise geomorphological, hydrological, and oceanographic world generator.
//!
//! Combines established Earth-science and computer-graphics models:
//! - Tectonic uplift & stratified lithology (Cordonnier et al. 2016)
//! - Hydrology-first dendritic river networks (Génevaux et al. 2013, SIGGRAPH)
//! - Sine-generated meander kinematics (Langbein & Leopold 1966; Kinoshita)
//! - Downstream hydraulic geometry (Leopold & Maddock 1953, USGS Prof. Paper 252)
//! - Concave-up longitudinal equilibrium profiles (Hack 1957)
//! - O(n) implicit Stream Power Law incision (Braun & Willett 2013, FastScape)
//! - Priority-Flood pit-free depression filling (Barnes et al. 2014)
//! - Linear hillslope diffusion (Culling 1960) & alluvial floodplain/terrace aggradation
//! - Equilibrium beach profile (Bruun 1954; Dean 1991) & continental shelf bathymetry
//!
//! Zero Perlin, Simplex, or value-noise heightfields are used. The entire
//! landscape is solved deterministically once per seed on a 179×179 (2 m spacing)
//! grid and cached behind a lock-free thread-local mirror for O(1) runtime queries.
use crate::terrain::{Geo, WATER, smooth};
use bevy::prelude::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock, RwLock};

pub const EXTENT_M: i32 = 178;
pub const STEP_M: f32 = 2.0;
pub const N: usize = (EXTENT_M as usize) + 1; // 179 (covers [-178, 178] at 2 m spacing)
const COUNT: usize = N * N;

#[inline]
fn grid_idx(gx: usize, gz: usize) -> usize {
    gz * N + gx
}

#[inline]
fn grid_world(g: usize) -> f32 {
    -(EXTENT_M as f32) + g as f32 * STEP_M
}

/// Physical landform classification produced by the solver (no noise thresholds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landform {
    Ocean,
    Estuary,
    Beach,
    RiverChannel,
    OxbowLake,
    Floodplain,
    RiverTerrace,
    AlluvialPlain,
    Piedmont,
    HighlandRidge,
    MountainPeak,
}

#[derive(Clone, Copy, Debug)]
pub struct RiverNode {
    pub pos: Vec2,
    pub dist_from_mouth: f32,
    pub drainage_area: f32,
    pub width: f32,
    pub depth: f32,
    pub stage: f32,
    pub tangent: Vec2,
}

#[derive(Clone, Debug)]
pub struct RiverBranch {
    pub nodes: Vec<RiverNode>,
}

#[derive(Clone, Copy, Debug)]
pub struct RiverSample {
    pub edge_dist: f32,
    pub stage: f32,
    pub flow_dir: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct SettlementSite {
    pub center: Vec2,
    pub radius: f32,
    pub river_branch: u8,
    pub river_point: Vec2,
}

#[derive(Clone, Copy)]
struct OrderedF32(f32);

impl PartialEq for OrderedF32 {
    fn eq(&self, other: &Self) -> bool {
        self.0.total_cmp(&other.0).is_eq()
    }
}

impl Eq for OrderedF32 {}

impl PartialOrd for OrderedF32 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedF32 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// Deterministic SplitMix64 generator used strictly for macro-scale geometric
/// parameters (coast angle, meander phase, branch angles, tectonic arc azimuth).
struct MacroRng(u64);

impl MacroRng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x6E01_0670_BEEF_CAFE)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / 16_777_216.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
}

/// Precomputed non-noise geomorphological world for one seed.
pub struct GeoWorld {
    pub seed: u64,
    pub macro_geo: Geo,
    pub coast_dir: Vec2,
    pub strike_dir: Vec2,
    pub coast_base: f32,
    pub coast_harmonics: [(f32, f32, f32); 2],
    pub mouth_perp: f32,
    pub bay_width: f32,
    pub bay_depth: f32,
    pub branches: Vec<RiverBranch>,
    pub settlements: Vec<SettlementSite>,
    pub oxbow_center: Vec2,
    pub oxbow_radius: f32,
    pub oxbow_angle: f32,
    pub oxbow_aspect: f32,
    pub fall_z: f32,
    heights: Vec<f32>,
    river_edge: Vec<f32>,
    river_stage: Vec<f32>,
    flow_x: Vec<f32>,
    flow_z: Vec<f32>,
    landforms: Vec<Landform>,
}

fn cache_lock() -> &'static RwLock<Vec<Arc<GeoWorld>>> {
    static CACHE: OnceLock<RwLock<Vec<Arc<GeoWorld>>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(Vec::with_capacity(4)))
}

/// Smaller coves and projecting spurs along the strike of the continental
/// margin. Phase modulation avoids regular scallops. The estuary stays
/// fixed, as do the river network and the inland uplift constraints.
fn littoral_offset(along: f32, mouth: f32, phases: [(f32, f32, f32); 2]) -> f32 {
    let [(_, _, a), (_, _, b)] = phases;
    let d = along - mouth;
    let bend = (0.093 * d + b).sin();
    let t = d + 3.2 * bend + 1.4 * (0.213 * d + a).sin();
    let headland = (0.157 * t + a).sin();
    let pocket = (0.337 * t - b + 0.6 * headland).sin();
    let ledge = (0.711 * t + b + 0.85 * bend).sin();
    smooth(d.abs() / 13.) * (2.65 * headland + 1.07 * pocket + 0.38 * ledge)
}

impl GeoWorld {
    /// Retrieve or deterministically build the cached `GeoWorld` for `seed`.
    pub fn for_seed(seed: u64) -> Arc<Self> {
        let seed = crate::realm::plain(seed);
        thread_local! {
            static LOCAL: std::cell::RefCell<Option<Arc<GeoWorld>>> = const { std::cell::RefCell::new(None) };
        }
        if let Some(hit) = LOCAL.with(|cell| cell.borrow().as_ref().filter(|w| w.seed == seed).cloned()) {
            return hit;
        }
        if let Some(hit) = cache_lock()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .find(|w| w.seed == seed)
            .cloned()
        {
            LOCAL.with(|cell| *cell.borrow_mut() = Some(hit.clone()));
            return hit;
        }
        let built = Arc::new(Self::build(seed));
        {
            let mut guard = cache_lock()
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(existing) = guard.iter().find(|w| w.seed == seed).cloned() {
                LOCAL.with(|cell| *cell.borrow_mut() = Some(existing.clone()));
                return existing;
            }
            if guard.len() >= 4 {
                guard.remove(0);
            }
            guard.push(built.clone());
        }
        LOCAL.with(|cell| *cell.borrow_mut() = Some(built.clone()));
        built
    }

    /// Analytic coastline signed distance (> 0 on land, <= 0 in ocean).
    #[inline]
    pub fn coast(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        let proj = p.dot(self.coast_dir);
        let perp = p.dot(self.strike_dir);
        let [(a1, k1, p1), (a2, k2, p2)] = self.coast_harmonics;
        let harmonic = a1 * (perp * k1 + p1).sin() + a2 * (perp * k2 + p2).sin();
        let d_bay = (perp - self.mouth_perp) / self.bay_width;
        let embayment = self.bay_depth * (-d_bay * d_bay).exp();
        let d = self.coast_base + harmonic - embayment - proj;
        if d.abs() > 24. { return d; }
        d + littoral_offset(perp, self.mouth_perp, self.coast_harmonics) * smooth((24. - d.abs()) / 12.)
    }

    /// Analytic signed distance to the crescent-shaped oxbow lake (< 0 underwater).
    #[inline]
    pub fn lake_distance(&self, x: f32, z: f32) -> f32 {
        let d = Vec2::new(x, z) - self.oxbow_center;
        let (s, c) = self.oxbow_angle.sin_cos();
        let u = d.x * c + d.y * s;
        let v = (-d.x * s + d.y * c) * self.oxbow_aspect;
        // Subtle deterministic bend via pure analytic arc curve (no noise).
        let bend = 0.08 * (u * 0.45).sin() * self.oxbow_radius;
        u.hypot(v - bend) - self.oxbow_radius
    }

    #[inline]
    fn bilinear(&self, field: &[f32], x: f32, z: f32) -> f32 {
        let fx = ((x + EXTENT_M as f32) / STEP_M).clamp(0.0, (N - 1) as f32);
        let fz = ((z + EXTENT_M as f32) / STEP_M).clamp(0.0, (N - 1) as f32);
        let ix = (fx.floor() as usize).min(N - 2);
        let iz = (fz.floor() as usize).min(N - 2);
        let tx = (fx - ix as f32).clamp(0.0, 1.0);
        let tz = (fz - iz as f32).clamp(0.0, 1.0);
        let a = field[grid_idx(ix, iz)];
        let b = field[grid_idx(ix + 1, iz)];
        let c = field[grid_idx(ix, iz + 1)];
        let d = field[grid_idx(ix + 1, iz + 1)];
        let top = a + (b - a) * tx;
        let bot = c + (d - c) * tx;
        top + (bot - top) * tz
    }

    #[inline]
    fn nearest_idx(&self, x: f32, z: f32) -> usize {
        let ix = (((x + EXTENT_M as f32) / STEP_M).round() as isize).clamp(0, (N - 1) as isize) as usize;
        let iz = (((z + EXTENT_M as f32) / STEP_M).round() as isize).clamp(0, (N - 1) as isize) as usize;
        grid_idx(ix, iz)
    }

    #[inline]
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let base = self.bilinear(&self.heights, x, z);
        if x.abs() > EXTENT_M as f32 || z.abs() > EXTENT_M as f32 {
            let coast_d = self.coast(x, z);
            if coast_d <= 0.0 {
                return bathymetry(-coast_d, 0.0);
            }
        }
        base
    }

    #[inline]
    pub fn river_sample(&self, x: f32, z: f32) -> RiverSample {
        let edge_dist = self.bilinear(&self.river_edge, x, z);
        let stage = self.bilinear(&self.river_stage, x, z);
        let flow = Vec2::new(self.bilinear(&self.flow_x, x, z), self.bilinear(&self.flow_z, x, z))
            .normalize_or_zero();
        RiverSample {
            edge_dist,
            stage,
            flow_dir: flow,
        }
    }

    /// Water surface elevation at `(x, z)` if submerged by ocean, estuary, oxbow lake, or any river branch.
    #[inline]
    pub fn water_surface(&self, x: f32, z: f32) -> Option<f32> {
        let coast_d = self.coast(x, z);
        if coast_d <= 0.2 {
            return Some(WATER);
        }
        if self.lake_distance(x, z) <= 0.35 {
            return Some(WATER);
        }
        let rs = self.river_sample(x, z);
        if rs.edge_dist < 0.72 {
            return Some(rs.stage.max(WATER));
        }
        None
    }

    #[inline]
    pub fn landform(&self, x: f32, z: f32) -> Landform {
        self.landforms[self.nearest_idx(x, z)]
    }

    /// Compatibility query for callers expecting `x` of the main river trunk at world `z`.
    pub fn river_x_at_z(&self, z: f32) -> f32 {
        let Some(main) = self.branches.first() else {
            return self.macro_geo.river_base_x;
        };
        let mut best_x = main.nodes[0].pos.x;
        let mut best_dz = f32::INFINITY;
        for w in main.nodes.windows(2) {
            let (a, b) = (w[0].pos, w[1].pos);
            let dz = b.y - a.y;
            if (a.y <= z && z <= b.y) || (b.y <= z && z <= a.y) {
                let t = if dz.abs() > 1e-4 {
                    ((z - a.y) / dz).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                return a.x + (b.x - a.x) * t;
            }
            let d = (a.y - z).abs();
            if d < best_dz {
                best_dz = d;
                best_x = a.x;
            }
        }
        best_x
    }

    /// Main trunk half-width near world `z`.
    pub fn main_width_at_z(&self, z: f32) -> f32 {
        let Some(main) = self.branches.first() else {
            return 2.0;
        };
        main.nodes
            .iter()
            .min_by(|a, b| (a.pos.y - z).abs().total_cmp(&(b.pos.y - z).abs()))
            .map_or(2.0, |n| n.width)
    }

    /// Main trunk water surface elevation near world `z`.
    pub fn main_stage_at_z(&self, z: f32) -> f32 {
        let Some(main) = self.branches.first() else {
            return WATER;
        };
        main.nodes
            .iter()
            .min_by(|a, b| (a.pos.y - z).abs().total_cmp(&(b.pos.y - z).abs()))
            .map_or(WATER, |n| n.stage)
    }

    pub fn settlements(&self) -> &[SettlementSite] {
        &self.settlements
    }

    /// Build the complete geomorphological world from `seed` (pure non-noise physics).
    fn build(seed: u64) -> Self {
        let mut rng = MacroRng::new(seed);

        // --- Stage A: Analytic coastline, estuary bay, and tectonic uplift geometry ---
        let coast_angle = rng.range(0.0, TAU);
        let coast_dir = Vec2::new(coast_angle.cos(), coast_angle.sin());
        let inland_dir = -coast_dir;
        let strike_dir = Vec2::new(-coast_dir.y, coast_dir.x);
        let coast_base = rng.range(84.0, 102.0);
        let coast_harmonics = [
            (rng.range(4.5, 9.5), rng.range(0.022, 0.036), rng.range(0.0, TAU)),
            (rng.range(2.0, 4.8), rng.range(0.055, 0.088), rng.range(0.0, TAU)),
        ];

        // River mouth sits near the coast center, offset slightly along strike.
        let mouth_perp = rng.range(-26.0, 26.0);
        let bay_width = rng.range(18.0, 28.0);
        let bay_depth = rng.range(6.0, 11.5);

        let coast_fn = |p: Vec2| -> f32 {
            let proj = p.dot(coast_dir);
            let perp = p.dot(strike_dir);
            let [(a1, k1, p1), (a2, k2, p2)] = coast_harmonics;
            let harmonic = a1 * (perp * k1 + p1).sin() + a2 * (perp * k2 + p2).sin();
            let d_bay = (perp - mouth_perp) / bay_width;
            let embayment = bay_depth * (-d_bay * d_bay).exp();
            let d = coast_base + harmonic - embayment - proj;
            if d.abs() > 24. { return d; }
            d + littoral_offset(perp, mouth_perp, coast_harmonics) * smooth((24. - d.abs()) / 12.)
        };

        // Main trunk passes 13-19 m to one side of (0,0) so the starting village sits
        // on a flat, dry alluvial terrace right beside the river.
        let river_side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
        let trunk_offset_at_origin = river_side * rng.range(13.5, 19.5);
        let spawn_river_pt = strike_dir * trunk_offset_at_origin;

        // Estuary mouth slightly offshore so channel cuts seamlessly into the sea.
        let mouth_edge_dist = coast_base
            + coast_harmonics[0].0 * (mouth_perp * coast_harmonics[0].1 + coast_harmonics[0].2).sin()
            + coast_harmonics[1].0 * (mouth_perp * coast_harmonics[1].1 + coast_harmonics[1].2).sin()
            - bay_depth;
        let mouth = coast_dir * (mouth_edge_dist + 12.0) + strike_dir * mouth_perp;

        // Distant tectonic mountain arc framing the inland headwaters (keeps basin flat!).
        let mtn1_inland = rng.range(78.0, 108.0);
        let mtn1_lat = rng.range(-36.0, 36.0);
        let mtn1_center = inland_dir * mtn1_inland + strike_dir * mtn1_lat;
        let mtn1_radius = rng.range(42.0, 58.0);
        let mtn1_height = rng.range(14.5, 22.0);
        let mtn1_ridge_dir = (strike_dir * rng.range(0.75, 1.0)
            + inland_dir * rng.range(-0.35, 0.35))
            .normalize_or(strike_dir);

        // Secondary piedmont cuesta ridge on the flank opposite the river offset when possible.
        let mtn2_side = -river_side;
        let mtn2_inland = rng.range(48.0, 82.0);
        let mtn2_lat = mtn2_side * rng.range(52.0, 78.0);
        let mtn2_center = inland_dir * mtn2_inland + strike_dir * mtn2_lat;
        let mtn2_radius = rng.range(34.0, 48.0);
        let mtn2_height = rng.range(6.0, 10.5);

        let headwater_pos = mtn1_center + inland_dir * rng.range(18.0, 34.0) + strike_dir * rng.range(-18.0, 18.0);

        // --- Stage B: Hydrology-first dendritic river network (Génevaux et al. 2013) ---
        // Main trunk follows a gentle cubic curve through mouth -> spawn_river_pt -> headwaters,
        // modulated by sine-generated Kinoshita/Langbein-Leopold meanders.
        let meander_amp = rng.range(3.5, 7.5);
        let meander_freq = rng.range(0.036, 0.056);
        let meander_phase = rng.range(0.0, TAU);
        let main_pts = build_main_trunk(
            mouth,
            spawn_river_pt,
            headwater_pos,
            meander_amp,
            meander_freq,
            meander_phase,
        );

        let mut branches: Vec<RiverBranch> = Vec::with_capacity(4);
        let main_len = main_pts.len();
        branches.push(RiverBranch {
            nodes: make_nodes(&main_pts, 0.0),
        });

        // Add 3 dendritic tributaries joining the main trunk at 48°-66° angles.
        let trib_specs: [(f32, f32, f32); 3] = [
            (rng.range(0.22, 0.30), -river_side, rng.range(54.0, 72.0)),
            (rng.range(0.46, 0.56), river_side, rng.range(58.0, 82.0)),
            (rng.range(0.68, 0.78), -river_side, rng.range(48.0, 68.0)),
        ];
        let mut trib_join_indices: Vec<(usize, f32)> = Vec::with_capacity(3);
        for (idx_t, (frac, side, length)) in trib_specs.into_iter().enumerate() {
            let join_i = ((frac * (main_len - 1) as f32).round() as usize).clamp(4, main_len - 5);
            let join_node = branches[0].nodes[join_i];
            let upstream_tan = join_node.tangent; // downstream direction
            let into_upstream = -upstream_tan;
            let perp = Vec2::new(-into_upstream.y, into_upstream.x) * side;
            let join_angle = rng.range(0.84, 1.15); // ~48°-66° realistic confluence angle
            let dir = (into_upstream * join_angle.cos() + perp * join_angle.sin()).normalize_or(perp);
            let amp = rng.range(2.0, 4.5);
            let freq = rng.range(0.055, 0.088);
            let phase = rng.range(0.0, TAU) + idx_t as f32 * 1.4;
            let t_pts = build_tributary(join_node.pos, dir, length, amp, freq, phase);
            let area_boost = (length * 0.45).max(12.0);
            trib_join_indices.push((join_i, area_boost));
            branches.push(RiverBranch {
                nodes: make_nodes(&t_pts, 0.0),
            });
        }

        // Accumulate drainage area A & apply Leopold-Maddock (1953) hydraulic geometry
        // plus Hack's (1957) concave-up longitudinal profile.
        let main_count = branches[0].nodes.len();
        let main_total_len = branches[0].nodes.last().map_or(180.0, |n| n.dist_from_mouth).max(1.0);
        for b_idx in (0..branches.len()).rev() {
            let is_main = b_idx == 0;
            let join_base_dist = if is_main {
                0.0
            } else {
                let (ji, _) = trib_join_indices[b_idx - 1];
                branches[0].nodes[ji].dist_from_mouth
            };
            let b_len = branches[b_idx].nodes.last().map_or(60.0, |n| n.dist_from_mouth).max(1.0);
            let count = branches[b_idx].nodes.len();

            for i in (0..count).rev() {
                let dist_up = branches[b_idx].nodes[i].dist_from_mouth;
                let mut area = if is_main {
                    let head_frac = (1.0 - dist_up / main_total_len).clamp(0.0, 1.0);
                    18.0 + 165.0 * head_frac.powf(1.35)
                } else {
                    let head_frac = (1.0 - dist_up / b_len).clamp(0.0, 1.0);
                    7.0 + 36.0 * head_frac.powf(1.3)
                };
                if is_main {
                    for &(ji, boost) in &trib_join_indices {
                        if i <= ji {
                            area += boost;
                        }
                    }
                }
                let q = area.powf(0.82);
                let pos = branches[b_idx].nodes[i].pos;
                let coast_d = coast_fn(pos);
                let estuary_flare = if is_main {
                    3.8 * smooth((28.0 - coast_d) / 28.0)
                } else {
                    0.0
                };
                // Leopold & Maddock (1953): w ∝ Q^0.46, d ∝ Q^0.35.
                let width = (0.72 * q.powf(0.46)).clamp(0.95, 3.6) + estuary_flare;
                let depth = (0.42 * q.powf(0.35)).clamp(0.55, 1.35);

                // Hack (1957) concave-up longitudinal water surface profile:
                // flat tranquil lowland gradient rising gently into headwater valleys.
                let total_d = join_base_dist + dist_up;
                let lowland_rise = (total_d * 0.0028).min(0.28);
                let upland_t = smooth((total_d - 95.0) / 115.0);
                let upland_rise = if is_main {
                    upland_t * upland_t * 2.2
                } else {
                    let branch_upland = smooth((dist_up - 18.0) / 56.0);
                    branch_upland * branch_upland * 1.45
                };
                let sea_lock = smooth(coast_d / 20.0);
                let stage = WATER + (lowland_rise + upland_rise) * sea_lock;

                let node = &mut branches[b_idx].nodes[i];
                node.drainage_area = area;
                node.width = width;
                node.depth = depth;
                node.stage = stage;
            }
            // Ensure monotonic non-decreasing stage going upstream (mouth -> headwater).
            for i in 1..count {
                let prev = branches[b_idx].nodes[i - 1].stage;
                if branches[b_idx].nodes[i].stage < prev {
                    branches[b_idx].nodes[i].stage = prev;
                }
            }
            // Smoothly tie tributary mouths directly to the main trunk stage.
            if !is_main {
                let (ji, _) = trib_join_indices[b_idx - 1];
                let trunk_stage = branches[0].nodes[ji].stage;
                let shift = trunk_stage - branches[b_idx].nodes[0].stage;
                for n in &mut branches[b_idx].nodes {
                    n.stage = (n.stage + shift).max(WATER);
                }
            }
            let _ = main_count;
        }

        // Oxbow lake beside a lowland meander on the opposite side from (0, 0).
        let oxbow_i = ((0.33 * (main_len - 1) as f32).round() as usize).clamp(3, main_len - 4);
        let ox_node = branches[0].nodes[oxbow_i];
        let ox_perp = Vec2::new(-ox_node.tangent.y, ox_node.tangent.x) * (-river_side);
        let mut oxbow_center = ox_node.pos + ox_perp * rng.range(11.0, 16.0);
        if oxbow_center.length() < 24.0 {
            oxbow_center = oxbow_center.normalize_or(ox_perp) * 26.0;
        }
        let oxbow_radius = rng.range(4.2, 6.2);
        let oxbow_aspect = rng.range(0.68, 0.90);
        let oxbow_angle = ox_node.tangent.y.atan2(ox_node.tangent.x) + rng.range(-0.35, 0.35);

        // --- Anchor settlements directly along flat river terraces ---
        let mut settlements: Vec<SettlementSite> = Vec::with_capacity(4);
        // Hub 0: primary starting village terrace right near (0, 0).
        let hub0_river = closest_on_branch(&branches[0], Vec2::ZERO).0;
        settlements.push(SettlementSite {
            center: Vec2::ZERO,
            radius: 17.5,
            river_branch: 0,
            river_point: hub0_river,
        });
        // Hubs 1..=3: outer settlements anchored next to each tributary.
        for (b_idx, br) in branches.iter().enumerate().skip(1) {
            let mid = br.nodes[br.nodes.len() / 2];
            let perp = Vec2::new(-mid.tangent.y, mid.tangent.x);
            let mut chosen = None;
            for sign in [1.0_f32, -1.0_f32] {
                let candidate = mid.pos + perp * sign * 13.5;
                if candidate.x.abs() > 92.0 || candidate.y.abs() > 92.0 {
                    continue;
                }
                if coast_fn(candidate) < 16.0 {
                    continue;
                }
                if settlements.iter().any(|s| s.center.distance(candidate) < 34.0) {
                    continue;
                }
                chosen = Some(candidate);
                break;
            }
            if let Some(center) = chosen {
                settlements.push(SettlementSite {
                    center,
                    radius: 13.5,
                    river_branch: b_idx as u8,
                    river_point: mid.pos,
                });
            }
        }

        // --- Stage C: Rasterize river distance/hydraulic fields onto 179×179 grid ---
        let mut river_edge = vec![999.0_f32; COUNT];
        let mut river_depth = vec![0.6_f32; COUNT];
        let mut river_stage = vec![WATER; COUNT];
        let mut flow_x = vec![0.0_f32; COUNT];
        let mut flow_z = vec![0.0_f32; COUNT];
        let mut branch_id = vec![0_u8; COUNT];

        for (b_idx, br) in branches.iter().enumerate() {
            for w in br.nodes.windows(2) {
                let (a, b) = (w[0], w[1]);
                let pad = a.width.max(b.width) + 26.0;
                let min_x = (((a.pos.x.min(b.pos.x) - pad) + EXTENT_M as f32) / STEP_M)
                    .floor()
                    .clamp(0.0, (N - 1) as f32) as usize;
                let max_x = (((a.pos.x.max(b.pos.x) + pad) + EXTENT_M as f32) / STEP_M)
                    .ceil()
                    .clamp(0.0, (N - 1) as f32) as usize;
                let min_z = (((a.pos.y.min(b.pos.y) - pad) + EXTENT_M as f32) / STEP_M)
                    .floor()
                    .clamp(0.0, (N - 1) as f32) as usize;
                let max_z = (((a.pos.y.max(b.pos.y) + pad) + EXTENT_M as f32) / STEP_M)
                    .ceil()
                    .clamp(0.0, (N - 1) as f32) as usize;

                let ab = b.pos - a.pos;
                let ab_len2 = ab.length_squared().max(1e-6);
                for gz in min_z..=max_z {
                    let wz = grid_world(gz);
                    for gx in min_x..=max_x {
                        let wx = grid_world(gx);
                        let p = Vec2::new(wx, wz);
                        let t = ((p - a.pos).dot(ab) / ab_len2).clamp(0.0, 1.0);
                        let closest = a.pos + ab * t;
                        let dist = p.distance(closest);
                        let rw = a.width + (b.width - a.width) * t;
                        let edge = dist - rw;
                        let idx = grid_idx(gx, gz);
                        if edge < river_edge[idx] {
                            let rd = a.depth + (b.depth - a.depth) * t;
                            let rs = a.stage + (b.stage - a.stage) * t;
                            let tan = a.tangent.lerp(b.tangent, t).normalize_or_zero();
                            river_edge[idx] = edge;
                            river_depth[idx] = rd;
                            river_stage[idx] = rs;
                            flow_x[idx] = tan.x;
                            flow_z[idx] = tan.y;
                            branch_id[idx] = b_idx as u8;
                        }
                    }
                }
            }
        }

        // --- Stage D: Tectonic uplift & stratified lithology (Cordonnier et al. 2016) ---
        let mut heights = vec![0.0_f32; COUNT];
        let mut uplift = vec![0.0_f32; COUNT];
        let mut erodibility = vec![0.042_f32; COUNT];
        let mut coast_grid = vec![0.0_f32; COUNT];
        let perp1 = Vec2::new(-mtn1_ridge_dir.y, mtn1_ridge_dir.x);

        for gz in 0..N {
            let wz = grid_world(gz);
            for gx in 0..N {
                let wx = grid_world(gx);
                let p = Vec2::new(wx, wz);
                let idx = grid_idx(gx, gz);
                let coast_d = coast_fn(p);
                coast_grid[idx] = coast_d;

                // Broad, gently sloping sedimentary coastal/alluvial plain (NOT hilly!).
                let inland_dist = coast_d.max(0.0);
                let plain = WATER + 0.72 + 0.0052 * inland_dist.min(115.0);

                // Asymmetric thrust-belt mountain arc (dip slope toward valley, steeper scarp behind).
                let d1v = p - mtn1_center;
                let along1 = d1v.dot(mtn1_ridge_dir) * 0.64;
                let across_raw = d1v.dot(perp1);
                let across1 = if across_raw * inland_dir.dot(perp1) < 0.0 {
                    across_raw * 1.15
                } else {
                    across_raw * 1.48
                };
                let d1 = along1.hypot(across1) / mtn1_radius;
                let w1 = smooth(1.0 - d1);
                let mtn1 = w1 * w1 * mtn1_height;

                // Gentle piedmont cuesta ridge on lateral flank.
                let d2 = p.distance(mtn2_center) / mtn2_radius;
                let w2 = smooth(1.0 - d2);
                let mtn2 = w2 * w2 * mtn2_height;

                // Stratified dipping rock layers (pure deterministic harmonic lithology).
                let strata_coord = p.dot(inland_dir) * 0.09 + p.dot(strike_dir) * 0.025;
                let strata = 0.5 + 0.5 * strata_coord.sin();
                let upland_mask = smooth((w1 + w2 - 0.10) / 0.45);
                erodibility[idx] = 0.042 * (1.0 - upland_mask)
                    + (0.009 + 0.014 * strata) * upland_mask;

                // Slight structural benching in uplands (resistant caprock beds).
                let cuesta = upland_mask * (strata - 0.5) * 0.95;
                let raw_u = mtn1 + mtn2 + cuesta;
                uplift[idx] = raw_u * 0.018;

                // Keep initial land anchored to base level at coast and river channels.
                let h = if coast_d <= 0.0 {
                    WATER - 0.2
                } else if river_edge[idx] <= 0.6 {
                    river_stage[idx] - river_depth[idx]
                } else {
                    plain + raw_u * 0.72
                };
                heights[idx] = h;
            }
        }

        // --- Stage E: O(n) FastScape Implicit Stream Power Erosion (Braun & Willett 2013) ---
        // + Priority-Flood pit filling (Barnes et al. 2014) + Culling (1960) diffusion.
        let mut filled = vec![0.0_f32; COUNT];
        let mut visited = vec![false; COUNT];
        let mut receiver = vec![0_usize; COUNT];
        let mut area = vec![1.0_f32; COUNT];
        let mut stack = Vec::with_capacity(COUNT);
        let mut children_head = vec![usize::MAX; COUNT];
        let mut children_next = vec![usize::MAX; COUNT];
        let mut heap: BinaryHeap<Reverse<(OrderedF32, usize)>> = BinaryHeap::new();
        let mut diff_buf = vec![0.0_f32; COUNT];

        for _iter in 0..8 {
            // 1. Priority-Flood depression fill seeded at ocean, border, and river channels.
            filled.copy_from_slice(&heights);
            visited.fill(false);
            heap.clear();
            for gz in 0..N {
                for gx in 0..N {
                    let idx = grid_idx(gx, gz);
                    let border = gx == 0 || gz == 0 || gx == N - 1 || gz == N - 1;
                    let outlet = border || coast_grid[idx] <= 0.0 || river_edge[idx] <= 0.6;
                    if outlet {
                        visited[idx] = true;
                        receiver[idx] = idx;
                        heap.push(Reverse((OrderedF32(filled[idx]), idx)));
                    }
                }
            }
            const D8: [(isize, isize, f32); 8] = [
                (-1, 0, STEP_M),
                (1, 0, STEP_M),
                (0, -1, STEP_M),
                (0, 1, STEP_M),
                (-1, -1, STEP_M * std::f32::consts::SQRT_2),
                (1, -1, STEP_M * std::f32::consts::SQRT_2),
                (-1, 1, STEP_M * std::f32::consts::SQRT_2),
                (1, 1, STEP_M * std::f32::consts::SQRT_2),
            ];
            while let Some(Reverse((OrderedF32(elev), cur))) = heap.pop() {
                let cx = (cur % N) as isize;
                let cz = (cur / N) as isize;
                for (dx, dz, _) in D8 {
                    let nx = cx + dx;
                    let nz = cz + dz;
                    if nx < 0 || nz < 0 || nx >= N as isize || nz >= N as isize {
                        continue;
                    }
                    let nidx = grid_idx(nx as usize, nz as usize);
                    if !visited[nidx] {
                        visited[nidx] = true;
                        let h = filled[nidx].max(elev + 1.5e-4);
                        filled[nidx] = h;
                        receiver[nidx] = cur;
                        heap.push(Reverse((OrderedF32(h), nidx)));
                    }
                }
            }
            heights.copy_from_slice(&filled);

            // 2. Build drainage tree & topological stack (outlet -> headwaters).
            children_head.fill(usize::MAX);
            children_next.fill(usize::MAX);
            stack.clear();
            for i in 0..COUNT {
                let r = receiver[i];
                if r == i {
                    stack.push(i);
                } else {
                    children_next[i] = children_head[r];
                    children_head[r] = i;
                }
            }
            let mut head = 0;
            while head < stack.len() {
                let cur = stack[head];
                head += 1;
                let mut ch = children_head[cur];
                while ch != usize::MAX {
                    stack.push(ch);
                    ch = children_next[ch];
                }
            }

            // 3. Accumulate drainage area downstream (headwaters -> outlets).
            area.fill(STEP_M * STEP_M);
            for &i in stack.iter().rev() {
                let r = receiver[i];
                if r != i {
                    area[r] += area[i];
                }
            }

            // 4. Implicit Braun & Willett (2013) Stream Power solve (outlets -> headwaters).
            let dt = 2.6_f32;
            for &i in &stack {
                let r = receiver[i];
                if r == i || coast_grid[i] <= 0.0 || river_edge[i] <= 0.6 {
                    continue;
                }
                let ix = (i % N) as isize;
                let iz = (i / N) as isize;
                let rx = (r % N) as isize;
                let rz = (r / N) as isize;
                let dist = (((ix - rx) as f32).hypot((iz - rz) as f32) * STEP_M).max(STEP_M);
                let alpha = dt * erodibility[i] * area[i].powf(0.45) / dist;
                heights[i] = (heights[i] + uplift[i] * dt + alpha * heights[r]) / (1.0 + alpha);
            }

            // 5. Culling (1960) linear hillslope diffusion (smooth convex crests, soft plains).
            diff_buf.copy_from_slice(&heights);
            for gz in 1..N - 1 {
                for gx in 1..N - 1 {
                    let idx = grid_idx(gx, gz);
                    if coast_grid[idx] <= 0.0 || river_edge[idx] <= 0.6 {
                        continue;
                    }
                    let avg = 0.25
                        * (heights[idx - 1]
                            + heights[idx + 1]
                            + heights[idx - N]
                            + heights[idx + N]);
                    let k_diff = if heights[idx] > 2.4 { 0.14 } else { 0.08 };
                    diff_buf[idx] = heights[idx] + k_diff * (avg - heights[idx]);
                }
            }
            heights.copy_from_slice(&diff_buf);
        }

        // --- Stage F: Alluvial floodplain aggradation, river terraces, channels, oxbow & ocean ---
        let mut landforms = vec![Landform::AlluvialPlain; COUNT];
        let mut final_h = heights;
        let mut final_fall_z = -95.0_f32;
        if let Some(main) = branches.first()
            && let Some(head_n) = main.nodes.last()
        {
            final_fall_z = head_n.pos.y.clamp(-115.0, 115.0);
        }

        for gz in 0..N {
            let wz = grid_world(gz);
            for gx in 0..N {
                let wx = grid_world(gx);
                let p = Vec2::new(wx, wz);
                let idx = grid_idx(gx, gz);
                let coast_d = coast_grid[idx];
                let edge_d = river_edge[idx];
                let stage_y = river_stage[idx];
                let depth_r = river_depth[idx];
                let ox_vec = p - oxbow_center;
                let (os, oc) = oxbow_angle.sin_cos();
                let ou = ox_vec.x * oc + ox_vec.y * os;
                let ov = (-ox_vec.x * os + ox_vec.y * oc) * oxbow_aspect;
                let obend = 0.08 * (ou * 0.45).sin() * oxbow_radius;
                let ox_d = ou.hypot(ov - obend) - oxbow_radius;

                // 1. Alluvial floodplain flattening beside every river branch (0..15 m from bank).
                let mut h = final_h[idx];
                let mut lf = if h > 9.0 {
                    Landform::MountainPeak
                } else if h > 4.2 {
                    Landform::HighlandRidge
                } else if h > 2.2 {
                    Landform::Piedmont
                } else {
                    Landform::AlluvialPlain
                };

                if edge_d > 0.0 && edge_d < 16.0 && coast_d > 2.0 {
                    // Subtle natural levee near the bank crest, transitioning to flat floodplain.
                    let levee = 0.14 * (-((edge_d - 2.2) / 2.8).powi(2)).exp();
                    let fp_y = stage_y + 0.56 + levee + 0.012 * edge_d;
                    let blend = 1.0 - smooth((edge_d - 3.5) / 12.5);
                    h += (fp_y - h) * blend * 0.92;
                    if edge_d < 9.5 {
                        lf = Landform::Floodplain;
                    }
                }

                // 2. Dry elevated flat river terraces for every settlement hub.
                for site in &settlements {
                    let sd = p.distance(site.center);
                    if sd < site.radius + 9.0 && edge_d > 1.8 {
                        let ref_stage = branches[site.river_branch as usize]
                            .nodes
                            .iter()
                            .min_by(|a, b| a.pos.distance_squared(site.river_point).total_cmp(&b.pos.distance_squared(site.river_point)))
                            .map_or(WATER, |n| n.stage);
                        let terrace_y = ref_stage + 0.94;
                        let blend = 1.0 - smooth((sd - site.radius * 0.65) / (site.radius * 0.35 + 9.0));
                        h += (terrace_y - h) * blend;
                        if sd <= site.radius {
                            lf = Landform::RiverTerrace;
                        }
                    }
                }

                // 3. Parabolic river channel carving (seamless bed & submerged banks).
                if edge_d < 4.0 {
                    let u = (edge_d + 1.0).max(0.0) / 5.0;
                    let channel_y = stage_y - depth_r + (depth_r + 0.56) * smooth(u);
                    if edge_d <= 0.6 {
                        h = channel_y.min(stage_y - 0.18 * (1.0 - (edge_d / 0.8).clamp(0.0, 1.0)));
                        lf = if coast_d < 22.0 && branch_id[idx] == 0 {
                            Landform::Estuary
                        } else {
                            Landform::RiverChannel
                        };
                    } else {
                        let bank_t = smooth((edge_d - 0.6) / 3.4);
                        h = channel_y + (h - channel_y) * bank_t;
                    }
                }

                // 4. Oxbow lake depression carving.
                if ox_d < 5.0 && coast_d > 4.0 {
                    let ox_y = WATER - 0.78 + 0.95 * smooth((ox_d + 1.8) / 2.8);
                    let t = smooth((ox_d - 0.2) / 4.8);
                    h = ox_y + (h - ox_y) * t;
                    if ox_d <= 0.2 {
                        lf = Landform::OxbowLake;
                    }
                }

                // 5. Oceanographic bathymetry (Dean 1991 equilibrium beach + continental shelf & slope).
                if coast_d <= 0.0 {
                    let perp = p.dot(strike_dir);
                    let mouth_align = (-((perp - mouth_perp) / 14.0).powi(2)).exp();
                    h = bathymetry(-coast_d, mouth_align);
                    lf = if -coast_d < 10.0 && mouth_align > 0.35 {
                        Landform::Estuary
                    } else {
                        Landform::Ocean
                    };
                } else if coast_d < 12.0 {
                    // Onshore sandy foreshore grading gently from WATER up to flat coastal plain.
                    let along = p.dot(strike_dir);
                    let exposure = (along * 0.126 + coast_harmonics[0].2).sin();
                    let berm = smooth((coast_d - 0.7) / 3.6) * smooth((10. - coast_d) / 5.);
                    let beach_y = WATER + (0.105 + 0.028 * exposure) * coast_d.powf(0.84)
                        + berm * (0.107 + 0.073 * (along * 0.27 + 0.63 * coast_d).sin());
                    let blend = smooth(coast_d / (10.5 - 1.5 * exposure));
                    let blended = beach_y + (h - beach_y) * blend;
                    if edge_d > 0.6 {
                        h = blended;
                        if coast_d < 5.5 && lf != Landform::RiverChannel && lf != Landform::Estuary {
                            lf = Landform::Beach;
                        }
                    } else {
                        // Estuary mouth stays cleanly carved through the beach.
                        h = h.min(WATER - 0.22);
                    }
                }

                final_h[idx] = h;
                landforms[idx] = lf;
            }
        }

        let macro_geo = Geo {
            river_base_x: spawn_river_pt.x,
            coast_dir,
            coast_dist: coast_base,
            mtn1_center,
            temp_bias: (rng.f32() - 0.45) * 14.0,
            moisture_bias: (rng.f32() - 0.48) * 0.42,
        };
        Self {
            seed,
            macro_geo,
            coast_dir,
            strike_dir,
            coast_base,
            coast_harmonics,
            mouth_perp,
            bay_width,
            bay_depth,
            branches,
            settlements,
            oxbow_center,
            oxbow_radius,
            oxbow_angle,
            oxbow_aspect,
            fall_z: final_fall_z,
            heights: final_h,
            river_edge,
            river_stage,
            flow_x,
            flow_z,
            landforms,
        }
    }
}

/// Dean (1991) equilibrium nearshore beach profile transitioning into a gentle
/// continental shelf, shelf break, and steeper continental slope.
#[inline]
fn bathymetry(offshore: f32, mouth_align: f32) -> f32 {
    let x = offshore.max(0.0);
    // Nearshore Dean profile: h = -A * x^(2/3).
    let dean = WATER - 0.24 * x.min(18.0).powf(2.0 / 3.0);
    // Gentle continental shelf from 18 m to 42 m offshore.
    let shelf = -0.042 * (x - 18.0).clamp(0.0, 24.0);
    // Continental slope beyond the shelf break (~42 m offshore).
    let slope = -8.5 * smooth((x - 42.0) / 38.0);
    // Submarine canyon / estuary extension directly off the main river mouth.
    let canyon = -0.85 * mouth_align * smooth(x / 8.0) * (1.0 - smooth((x - 38.0) / 28.0));
    dean + shelf + slope + canyon
}

fn build_main_trunk(
    mouth: Vec2,
    mid: Vec2,
    head: Vec2,
    amp: f32,
    freq: f32,
    phase: f32,
) -> Vec<Vec2> {
    let steps = 80;
    let mut pts = Vec::with_capacity(steps + 1);
    // Quadratic Bézier through mouth -> control -> head passing exactly through `mid` at t = 0.42.
    let tm = 0.42_f32;
    let ctrl = (mid - mouth * (1.0 - tm) * (1.0 - tm) - head * tm * tm) / (2.0 * (1.0 - tm) * tm);
    let mut arc = 0.0_f32;
    let mut prev_base = mouth;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let omt = 1.0 - t;
        let base = mouth * omt * omt + ctrl * (2.0 * omt * t) + head * t * t;
        let tan = ((ctrl - mouth) * (2.0 * omt) + (head - ctrl) * (2.0 * t)).normalize_or(Vec2::Y);
        let perp = Vec2::new(-tan.y, tan.x);
        if i > 0 {
            arc += base.distance(prev_base);
        }
        prev_base = base;
        // Fade meanders smoothly to zero right at the spawn waypoint (`mid`) and mouth
        // so village terrace distance remains tightly controlled.
        let env = smooth(t / 0.14) * (1.0 - 0.55 * smooth((t - 0.72) / 0.28));
        let spawn_pin = 1.0 - (-((t - tm) / 0.09).powi(2)).exp();
        // Sine-generated Kinoshita/Langbein-Leopold meander curvature (pure harmonics).
        let lateral = amp * env * spawn_pin * ((arc * freq + phase).sin() + 0.22 * (arc * freq * 2.0 + phase * 1.7).sin());
        pts.push(base + perp * lateral);
    }
    pts
}

fn build_tributary(
    join: Vec2,
    dir: Vec2,
    length: f32,
    amp: f32,
    freq: f32,
    phase: f32,
) -> Vec<Vec2> {
    let steps = 36;
    let perp = Vec2::new(-dir.y, dir.x);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let s = t * length;
        // Gentle sweep away from the confluence + sine-generated meanders.
        let sweep = 0.12 * length * t * t * phase.sin().signum();
        let meander = amp * smooth(t / 0.18) * (s * freq + phase).sin();
        pts.push(join + dir * s + perp * (sweep + meander));
    }
    pts
}

fn make_nodes(pts: &[Vec2], start_dist: f32) -> Vec<RiverNode> {
    let mut nodes = Vec::with_capacity(pts.len());
    let mut dist = start_dist;
    for i in 0..pts.len() {
        if i > 0 {
            dist += pts[i].distance(pts[i - 1]);
        }
        // Downstream tangent points toward index 0 (river mouth).
        let tangent = if i == 0 {
            (pts[0] - pts[1]).normalize_or(Vec2::Y)
        } else if i + 1 == pts.len() {
            (pts[i - 1] - pts[i]).normalize_or(Vec2::Y)
        } else {
            (pts[i - 1] - pts[i + 1]).normalize_or(Vec2::Y)
        };
        nodes.push(RiverNode {
            pos: pts[i],
            dist_from_mouth: dist,
            drainage_area: 1.0,
            width: 1.5,
            depth: 0.7,
            stage: WATER,
            tangent,
        });
    }
    nodes
}

fn closest_on_branch(br: &RiverBranch, p: Vec2) -> (Vec2, f32) {
    let mut best = br.nodes[0].pos;
    let mut best_d2 = f32::INFINITY;
    for n in &br.nodes {
        let d2 = n.pos.distance_squared(p);
        if d2 < best_d2 {
            best_d2 = d2;
            best = n.pos;
        }
    }
    (best, best_d2.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_noise_lem_builds_flat_habitable_plains_and_varies_by_seed() {
        let a = GeoWorld::for_seed(0x1234_5678_ABCD);
        let b = GeoWorld::for_seed(0xFEDC_BA98_4321);
        assert_ne!(a.coast_dir, b.coast_dir);
        assert_ne!(a.mouth_perp, b.mouth_perp);
        assert!(a.height(0.0, 0.0) > WATER + 0.35);
        assert!(b.height(0.0, 0.0) > WATER + 0.35);

        // Majority of the central valley (|x|,|z| <= 40) must be flat/lowland, not hilly.
        let mut flat = 0usize;
        let mut total = 0usize;
        for z in (-40..=40).step_by(4) {
            for x in (-40..=40).step_by(4) {
                let h = a.height(x as f32, z as f32);
                if h > WATER {
                    total += 1;
                    let hx = a.height((x + 2) as f32, z as f32) - h;
                    let hz = a.height(x as f32, (z + 2) as f32) - h;
                    let slope = (hx * hx + hz * hz).sqrt() / 2.0;
                    if slope < 0.09 {
                        flat += 1;
                    }
                }
            }
        }
        assert!(
            flat as f32 / total.max(1) as f32 >= 0.65,
            "expected >= 65% gentle/flat terrain in valley, got {flat}/{total}"
        );
    }

    #[test]
    fn every_settlement_has_nearby_river_and_flat_dry_terrace() {
        for seed in [0x1111_2222_3333_u64, 0x9999_8888_7777_u64, 0x4242_CAFE_0001_u64] {
            let w = GeoWorld::for_seed(seed);
            assert!(w.settlements.len() >= 2, "expected multiple river settlements for seed {seed:#x}");
            for s in &w.settlements {
                assert!(
                    s.center.distance(s.river_point) <= 22.0,
                    "settlement too far from river ({:.1} m) for seed {seed:#x}",
                    s.center.distance(s.river_point)
                );
                let h = w.height(s.center.x, s.center.y);
                assert!(h > WATER + 0.35, "settlement underwater ({h:.2})");
                let edge_h = w.height(s.center.x + 5.0, s.center.y);
                assert!(
                    (edge_h - h).abs() < 0.45,
                    "settlement terrace too steep: {h:.2} vs {edge_h:.2}"
                );
            }
        }
    }

    #[test]
    fn dendritic_network_widens_downstream_per_leopold_maddock() {
        let w = GeoWorld::for_seed(0xABCD_1234_EF56);
        assert!(w.branches.len() >= 4, "expected main trunk + 3 tributaries");
        let main = &w.branches[0];
        let mouth = main.nodes.first().unwrap();
        let head = main.nodes.last().unwrap();
        assert!(
            mouth.width > head.width + 1.5,
            "river must widen downstream into estuary: mouth {:.2} vs head {:.2}",
            mouth.width,
            head.width
        );
        assert!(
            head.stage >= mouth.stage,
            "water surface must never rise toward mouth: head {:.2} vs mouth {:.2}",
            head.stage,
            mouth.stage
        );
    }

    #[test]
    fn fine_littoral_relief_keeps_estuary_and_is_continuous() {
        let phases = [(1., 0.09, 0.65), (1., 0.24, 2.71)];
        let offset = |v| littoral_offset(v, 4., phases);
        assert_eq!(offset(4.), 0.);
        let mut curvature = 0.;
        for i in -96..96 {
            let x = i as f32;
            assert!(offset(x).abs() <= 4.11);
            assert!((offset(x + 0.001) - offset(x)).abs() < 0.003);
            curvature += (offset(x - 1.) - 2. * offset(x) + offset(x + 1.)).abs();
        }
        assert!(curvature > 5.);
    }

    #[test]
    fn oceanography_follows_dean_beach_and_continental_shelf() {
        let shallow = bathymetry(4.0, 0.0);
        let shelf_edge = bathymetry(40.0, 0.0);
        let deep_slope = bathymetry(85.0, 0.0);
        assert!(shallow < WATER);
        assert!(shelf_edge < shallow);
        assert!(deep_slope < shelf_edge - 3.0);
        // Submarine estuary channel must be deeper than adjacent open shelf.
        assert!(bathymetry(18.0, 1.0) < bathymetry(18.0, 0.0));
    }
}
