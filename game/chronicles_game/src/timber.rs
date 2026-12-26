//! Physical multi-stage logging pipeline, click-to-chop prompt badge,
//! procedural audio hooks, and procedural 3D woodcutting axe.
//!
//! Stages:
//! 1. **Fell Standing Tree (needs Axe):** **Left Click** (3 hits) -> single
//!    `Act::ChopTree` swing per click with 3D axe, wood-chip burst, and
//!    procedural audio (`AxeSwing`, `ChopWood`, `TreeFall`). Leaves a cut stump
//!    and a gravity-falling 3D tree (trunk + crown). **No inventory added.**
//! 2. **Limb / Clear Fallen Tree:** **Left Click** (2 hits) near settled fallen
//!    tree -> `Act::LimbTree` + `LimbSnap`. Strips crown & turns trunk into 2
//!    physical 3D logs on the ground. **Still no inventory added.**
//! 3. **Drag Log:** Press `G` near a log to toggle physical dragging behind the
//!    player (`Act::DragLog`, works while walking, terrain-conforming slope &
//!    weighted `0.72×` speed). Logs cannot be stored in inventory.
//! 4. **Split Log -> Planks:** **Left Click** (2 hits) near a log ->
//!    `Act::SplitLog` + `SplitWood`. Cleaves the log into 3 physical 3D sawn
//!    planks resting on the ground.
//! 5. **Collect Planks:** **Left Click** or `E` near a plank stores it into
//!    player inventory (`timber.planks`).
use super::*;
use bevy::render::render_resource::PrimitiveTopology;
use bevy::render::view::RenderLayers;
use chronicles_core::harvest::{NodeId, Source};
use chronicles_motion::act::Act;
use soundscape::timber_audio::TimberSfx;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

/// Marker on every mesh entity spawned by `timber` so tests counting resident
/// character meshes can exclude world timber props cleanly.
#[derive(Component)]
pub struct TimberVisual;

#[derive(Component)]
pub struct AxeRoot;

#[derive(Component)]
pub struct WoodChip {
    vel: Vec3,
    age: f32,
}

#[derive(Component)]
pub struct TimberPromptUi;

#[derive(Component)]
pub struct TimberPromptText;

const CHOP_DURATION: f32 = 1.05;
const LIMB_DURATION: f32 = 0.98;
const SPLIT_DURATION: f32 = 1.08;
const WHOOSH_TIME: f32 = 0.28;
const IMPACT_TIME: f32 = 0.54;
const FALL_DURATION: f32 = 1.55;
const TREE_HITS: u8 = 3;
const LIMB_HITS: u8 = 2;
const SPLIT_HITS: u8 = 2;
const MAX_CHIPS: usize = 40;
const TREE_REACH: f32 = 2.65;
const FALLEN_REACH: f32 = 3.25;
const LOG_REACH: f32 = 2.35;
const PLANK_REACH: f32 = 2.20;
const DRAG_TRAIL: f32 = 1.15;
pub const DRAG_PACE: f64 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkKind {
    ChopTree(NodeId),
    LimbTree(u64),
    SplitLog(u64),
}

#[derive(Clone, Debug)]
pub struct ActiveSwing {
    pub kind: WorkKind,
    pub target_pos: Vec3,
    pub elapsed: f32,
    pub duration: f32,
    pub whoosh_played: bool,
    pub impact_applied: bool,
    pub turn: u32,
}

#[derive(Clone, Debug)]
pub struct FallenTree {
    pub id: u64,
    pub root: Vec3,
    pub dir: Vec2,
    pub height: f32,
    pub radius: f32,
    pub bark_color: Vec3,
    pub limb_hits: u8,
    pub fall_age: f32,
    pub fall_duration: f32,
    pub rest_angle: f32,
    pub settled: bool,
    pub stump_entity: Option<Entity>,
    pub trunk_entity: Option<Entity>,
    pub crown_entity: Option<Entity>,
}

impl FallenTree {
    pub fn axis(&self) -> Vec3 {
        Vec3::Y
            .cross(Vec3::new(self.dir.x, 0., self.dir.y))
            .normalize_or(Vec3::Z)
    }

    pub fn tilt_angle(&self) -> f32 {
        let u = (self.fall_age / self.fall_duration).clamp(0., 1.);
        // Gravity acceleration followed by a subtle damped ground bounce.
        let mut a = self.rest_angle * u.powf(2.1);
        if u > 0.90 {
            let b = (u - 0.90) / 0.10;
            a -= self.rest_angle * 0.032 * (b * std::f32::consts::PI).sin() * (1. - b);
        }
        a
    }

    /// Distance from horizontal point `p` to the fallen trunk line segment.
    pub fn segment_distance(&self, p: Vec2) -> (f32, Vec2) {
        let a = self.root.xz();
        let len = (self.height * 0.85).max(1.5);
        let d = self.dir.normalize_or(Vec2::X);
        let t = (p - a).dot(d).clamp(0.2, len);
        let closest = a + d * t;
        (p.distance(closest), closest)
    }
}

#[derive(Clone, Debug)]
pub struct TimberLog {
    pub id: u64,
    pub pos: Vec3,
    pub yaw: f32,
    pub length: f32,
    pub radius: f32,
    pub split_hits: u8,
    pub entity: Option<Entity>,
}

impl TimberLog {
    pub fn dir(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
}

#[derive(Clone, Debug)]
pub struct TimberPlank {
    pub id: u64,
    pub pos: Vec3,
    pub yaw: f32,
    pub entity: Option<Entity>,
}

#[derive(Clone, Copy, Debug)]
pub struct DragState {
    pub log_id: u64,
    pub turn: u32,
    pub age: f32,
}

enum TimberEvent {
    SpawnFallen {
        id: u64,
        prop: terrain::Prop,
        root: Vec3,
        dir: Vec2,
        zone: Option<biome::Zone>,
        desert: bool,
    },
    SpawnLogsFromTree {
        trunk_entity: Option<Entity>,
        crown_entity: Option<Entity>,
        log_ids: [u64; 2],
    },
    SpawnPlanksFromLog {
        log_entity: Option<Entity>,
        plank_ids: [u64; 3],
    },
    DespawnPlank(Option<Entity>),
    SpawnChips {
        at: Vec3,
        count: usize,
    },
    PlaySfx {
        sfx: TimberSfx,
        variant: u8,
        gain: f32,
        pitch: f32,
    },
}

#[derive(Resource)]
pub struct Timber {
    /// True in `--debug-003` so the player starts with an axe equipped without
    /// altering `chronicles_core`'s save conservation invariant.
    pub debug_axe: bool,
    /// Player toggle controlling whether an owned axe is currently equipped in hand.
    pub axe_equipped: bool,
    /// Number of finished planks stored in the player's inventory.
    pub planks: u32,
    /// Trees felled through the physical logging pipeline.
    pub felled_nodes: BTreeSet<NodeId>,
    /// Per-tree hit counter for click-to-chop (`TREE_HITS` to fell).
    pub tree_hits: BTreeMap<NodeId, u8>,
    pub fallen_trees: Vec<FallenTree>,
    pub logs: Vec<TimberLog>,
    pub planks_world: Vec<TimberPlank>,
    pub dragging: Option<DragState>,
    pub swing: Option<ActiveSwing>,
    pub next_id: u64,
    pub turn_seq: u32,
    events: Vec<TimberEvent>,
    /// Tracks whether `timber` applied `DRAG_PACE` so we restore cleanly.
    pace_applied: bool,
    /// Cached feedback line synced during `step` when impact resolves.
    pub last_notice: Option<String>,
}

impl Default for Timber {
    fn default() -> Self {
        Self {
            debug_axe: false,
            axe_equipped: true,
            planks: 0,
            felled_nodes: BTreeSet::new(),
            tree_hits: BTreeMap::new(),
            fallen_trees: Vec::new(),
            logs: Vec::new(),
            planks_world: Vec::new(),
            dragging: None,
            swing: None,
            next_id: 0,
            turn_seq: 0,
            events: Vec::new(),
            pace_applied: false,
            last_notice: None,
        }
    }
}

impl Timber {
    pub fn with_debug_axe() -> Self {
        Self {
            debug_axe: true,
            ..default()
        }
    }

    pub fn axe_count(&self, engine: &SimulationEngine, player_index: usize) -> u32 {
        engine
            .world()
            .harvest
            .goods(&direct::actor(player_index))
            .axes
            + u32::from(self.debug_axe)
    }

    pub fn has_axe(&self, engine: &SimulationEngine, player_index: usize) -> bool {
        self.axe_equipped && self.axe_count(engine, player_index) > 0
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// Active procedural body animation for the player (`talk::stage::play`).
    pub fn active_act(&self) -> Option<(Act, u32, f32, Option<Vec3>)> {
        if let Some(w) = &self.swing {
            let act = match w.kind {
                WorkKind::ChopTree(_) => Act::ChopTree,
                WorkKind::LimbTree(_) => Act::LimbTree,
                WorkKind::SplitLog(_) => Act::SplitLog,
            };
            return Some((act, w.turn, w.elapsed, Some(w.target_pos)));
        }
        if let Some(d) = self.dragging {
            return Some((Act::DragLog, d.turn, d.age, None));
        }
        None
    }

    fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn alloc_turn(&mut self) -> u32 {
        self.turn_seq = self.turn_seq.wrapping_add(1).max(1);
        self.turn_seq
    }

    fn nearest_plank(&self, pos: Vec2, max_dist: f32) -> Option<(usize, f32)> {
        self.planks_world
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.pos.xz().distance(pos)))
            .filter(|&(_, d)| d <= max_dist)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn nearest_log(&self, pos: Vec2, max_dist: f32) -> Option<(usize, f32)> {
        self.logs
            .iter()
            .enumerate()
            .map(|(i, l)| (i, l.pos.xz().distance(pos)))
            .filter(|&(_, d)| d <= max_dist)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn nearest_fallen(
        &self,
        pos: Vec2,
        max_dist: f32,
        only_settled: bool,
    ) -> Option<(usize, f32, Vec2)> {
        self.fallen_trees
            .iter()
            .enumerate()
            .filter(|(_, t)| !only_settled || t.settled)
            .map(|(i, t)| {
                let (d, closest) = t.segment_distance(pos);
                (i, d, closest)
            })
            .filter(|&(_, d, _)| d <= max_dist)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn nearest_standing_tree(
        control: &direct::Control,
        pos: GroundPoint,
        max_dist: f32,
    ) -> Option<(NodeId, f32)> {
        let p2 = Vec2::new(scene_units(pos.x), scene_units(pos.z));
        control
            .sites
            .iter()
            .copied()
            .filter(|n| {
                n.source == Source::Tree
                    && !control.removed.contains(n)
                    && !control.water.ecology.sprouted(*n)
            })
            .map(|n| {
                let np = Vec2::new(scene_units(n.x), scene_units(n.z));
                (n, p2.distance(np))
            })
            .filter(|&(_, d)| d <= max_dist)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Processes input for physical logging:
    /// - `G`: toggle log dragging.
    /// - Left Click (`click_just_pressed`): pick up plank or swing axe once.
    /// - `E` (`e_just_pressed`): pick up plank (boulders still fall through to
    ///   `gathering::interact`).
    #[allow(clippy::too_many_arguments)]
    pub fn handle_input(
        &mut self,
        control: &mut direct::Control,
        player: &mut market::Player,
        engine: &mut SimulationEngine,
        click_just_pressed: bool,
        e_just_pressed: bool,
        g_just_pressed: bool,
        moving: bool,
    ) -> bool {
        if let Some(msg) = self.last_notice.take() {
            player.feedback = msg;
        }
        let actor_id = direct::actor(player.index);
        let Some(state) = engine.world().spatial_state(&actor_id) else {
            self.swing = None;
            return false;
        };
        let gp = state.position();
        let p2 = Vec2::new(scene_units(gp.x), scene_units(gp.z));

        // 1. Toggle log dragging with `G`.
        if g_just_pressed {
            if self.dragging.is_some() {
                self.dragging = None;
                player.feedback = "Log dilepaskan.".into();
                return true;
            }
            if let Some((idx, _)) = self.nearest_log(p2, LOG_REACH) {
                let log_id = self.logs[idx].id;
                let turn = self.alloc_turn();
                self.dragging = Some(DragState {
                    log_id,
                    turn,
                    age: 0.,
                });
                self.swing = None;
                player.feedback = "Menarik log kayu... (G lepas log)".into();
                return true;
            }
        }

        // Cannot chop/pickup while hauling a heavy log.
        if self.dragging.is_some() {
            self.swing = None;
            return false;
        }

        // 2. Cancel swing early if player walks away while recovering.
        if moving && self.swing.as_ref().is_some_and(|w| w.impact_applied) {
            self.swing = None;
        }

        // 3. Pick up a plank on Left Click or `E`.
        if (click_just_pressed || e_just_pressed)
            && let Some((idx, _)) = self.nearest_plank(p2, PLANK_REACH)
        {
            let plank = self.planks_world.remove(idx);
            self.events.push(TimberEvent::DespawnPlank(plank.entity));
            self.planks += 1;
            self.swing = None;
            player.feedback = format!(
                "+1 Papan kayu disimpan ke inventori (Total: {})",
                self.planks
            );
            return true;
        }

        // 4. Start one crisp axe swing per Left Click!
        if !click_just_pressed {
            return false;
        }
        // Allow re-swinging smoothly once the previous swing reaches 72% completion.
        if let Some(w) = &self.swing
            && w.elapsed < w.duration * 0.72
        {
            return true;
        }

        let has_axe = self.has_axe(engine, player.index);

        // Priority A: Split a physical log into 3 planks.
        if let Some((idx, _)) = self.nearest_log(p2, LOG_REACH) {
            if !has_axe {
                player.feedback =
                    "Butuh kapak untuk membelah log! (Craft 5->6 atau --debug-003)".into();
                return true;
            }
            let log_id = self.logs[idx].id;
            let log_pos = self.logs[idx].pos;
            self.start_swing(WorkKind::SplitLog(log_id), log_pos, SPLIT_DURATION);
            return true;
        }

        // Priority B: Limb / clear a settled fallen tree into 2 logs.
        if let Some((idx, _, closest)) = self.nearest_fallen(p2, FALLEN_REACH, true) {
            if !has_axe {
                player.feedback = "Butuh kapak untuk membersihkan pohon tumbang!".into();
                return true;
            }
            let tree_id = self.fallen_trees[idx].id;
            let target = Vec3::new(
                closest.x,
                control.earth.height(closest.x, closest.y),
                closest.y,
            );
            self.start_swing(WorkKind::LimbTree(tree_id), target, LIMB_DURATION);
            return true;
        }

        // Priority C: Chop a standing tree (never crediting inventory yet!).
        if let Some((node, _)) = Self::nearest_standing_tree(control, gp, TREE_REACH) {
            if !has_axe {
                player.feedback =
                    "Butuh kapak untuk menebang pohon! (Craft 5->6 atau --debug-003)".into();
                return true;
            }
            let tx = scene_units(node.x);
            let tz = scene_units(node.z);
            let target = Vec3::new(tx, control.earth.height(tx, tz), tz);
            self.start_swing(WorkKind::ChopTree(node), target, CHOP_DURATION);
            return true;
        }

        false
    }

    fn start_swing(&mut self, kind: WorkKind, target_pos: Vec3, duration: f32) {
        let turn = self.alloc_turn();
        self.swing = Some(ActiveSwing {
            kind,
            target_pos,
            elapsed: 0.,
            duration,
            whoosh_played: false,
            impact_applied: false,
            turn,
        });
    }

    /// Advances the active swing timer (`whoosh` + `impact`), returning any
    /// newly spawned feedback string.
    pub fn advance_swing(&mut self, dt: f32, control: &mut direct::Control) -> Option<String> {
        let mut msg = None;
        let mut finished = false;
        let mut play_whoosh = None;
        let mut hit_info = None;

        if let Some(w) = self.swing.as_mut() {
            w.elapsed += dt.max(0.);
            if !w.whoosh_played && w.elapsed >= WHOOSH_TIME {
                w.whoosh_played = true;
                play_whoosh = Some(w.turn);
            }
            if !w.impact_applied && w.elapsed >= IMPACT_TIME {
                w.impact_applied = true;
                hit_info = Some((w.kind, w.target_pos, w.turn));
            }
            if w.elapsed >= w.duration {
                finished = true;
            }
        }
        if let Some(turn) = play_whoosh {
            self.events.push(TimberEvent::PlaySfx {
                sfx: TimberSfx::AxeSwing,
                variant: (turn & 3) as u8,
                gain: 0.72,
                pitch: 0.94 + ((turn % 5) as f32 * 0.03),
            });
        }
        if let Some((kind, target_pos, turn)) = hit_info {
            msg = self.apply_impact(kind, target_pos, turn, control);
        }
        if finished {
            self.swing = None;
        }
        msg
    }

    fn apply_impact(
        &mut self,
        kind: WorkKind,
        target_pos: Vec3,
        turn: u32,
        control: &mut direct::Control,
    ) -> Option<String> {
        let variant = (turn & 3) as u8;
        match kind {
            WorkKind::ChopTree(node) => {
                self.events.push(TimberEvent::SpawnChips {
                    at: target_pos + Vec3::Y * 0.92,
                    count: 9,
                });
                self.events.push(TimberEvent::PlaySfx {
                    sfx: TimberSfx::ChopWood,
                    variant,
                    gain: 0.90,
                    pitch: 0.92 + ((turn % 5) as f32 * 0.04),
                });
                let hits = {
                    let entry = self.tree_hits.entry(node).or_insert(0);
                    *entry += 1;
                    *entry
                };
                if hits < TREE_HITS {
                    return Some(format!(
                        "Menebang pohon ({hits}/{TREE_HITS}) — Klik Kiri lagi!"
                    ));
                }
                self.tree_hits.remove(&node);
                let prop = find_prop_for_node(node).unwrap_or(terrain::Prop {
                    x: node.x,
                    z: node.z,
                    size: 1.0,
                    rock: false,
                    tint: 0.5,
                });
                let tx = scene_units(node.x);
                let tz = scene_units(node.z);
                let root = Vec3::new(tx, control.earth.height(tx, tz), tz);
                let dir = Vec2::new(
                    terrain::land().hash(node.x, node.z, 991) - 0.5,
                    terrain::land().hash(node.x, node.z, 992) - 0.5,
                )
                .normalize_or(Vec2::X);
                // Remove standing tree visually & from walk area without adding wood!
                control.removed.insert(node);
                self.felled_nodes.insert(node);
                control.area = direct::area_with_buildings(
                    &control.removed,
                    &control.earth,
                    &control.water,
                    &control.building_obstacles,
                );
                let id = self.alloc_id();
                let zone = control.water.ecology.zone(control.zone(), tx, tz);
                let rest_angle = vegetation::fall_rest_angle(
                    root,
                    dir,
                    4.2 * prop.size,
                    0.18 * prop.size,
                    &control.earth,
                );
                self.fallen_trees.push(FallenTree {
                    id,
                    root,
                    dir,
                    height: 4.2 * prop.size,
                    radius: 0.18 * prop.size,
                    bark_color: Vec3::new(0.26, 0.14, 0.07),
                    limb_hits: 0,
                    fall_age: 0.,
                    fall_duration: FALL_DURATION,
                    rest_angle,
                    settled: false,
                    stump_entity: None,
                    trunk_entity: None,
                    crown_entity: None,
                });
                self.events.push(TimberEvent::SpawnFallen {
                    id,
                    prop,
                    root,
                    dir,
                    zone: Some(zone),
                    desert: control.water.desert,
                });
                self.events.push(TimberEvent::SpawnChips {
                    at: root + Vec3::Y * 0.55,
                    count: 14,
                });
                self.events.push(TimberEvent::PlaySfx {
                    sfx: TimberSfx::TreeFall,
                    variant,
                    gain: 0.95,
                    pitch: 0.96,
                });
                Some("Pohon tumbang! Klik Kiri pada batang untuk bersihkan ranting -> Log.".into())
            }
            WorkKind::LimbTree(tree_id) => {
                self.events.push(TimberEvent::SpawnChips {
                    at: target_pos + Vec3::Y * 0.28,
                    count: 8,
                });
                self.events.push(TimberEvent::PlaySfx {
                    sfx: TimberSfx::LimbSnap,
                    variant,
                    gain: 0.85,
                    pitch: 0.95 + ((turn % 5) as f32 * 0.03),
                });
                let idx = self.fallen_trees.iter().position(|t| t.id == tree_id)?;
                self.fallen_trees[idx].limb_hits += 1;
                let hits = self.fallen_trees[idx].limb_hits;
                if hits < LIMB_HITS {
                    return Some(format!(
                        "Membersihkan ranting ({hits}/{LIMB_HITS}) — Klik Kiri lagi!"
                    ));
                }
                let tree = self.fallen_trees.remove(idx);
                let dir = tree.dir.normalize_or(Vec2::X);
                let yaw = dir.x.atan2(dir.y);
                let log_len = (tree.height * 0.36).clamp(1.45, 2.15);
                let log_r = tree.radius.clamp(0.13, 0.24);
                let id0 = self.alloc_id();
                let id1 = self.alloc_id();
                let offsets = [0.95_f32, 0.95 + log_len + 0.28];
                for (lid, off) in [id0, id1].into_iter().zip(offsets) {
                    let xz = tree.root.xz() + dir * off;
                    let y = control.earth.height(xz.x, xz.y) + log_r * 0.92;
                    self.logs.push(TimberLog {
                        id: lid,
                        pos: Vec3::new(xz.x, y, xz.y),
                        yaw,
                        length: log_len,
                        radius: log_r,
                        split_hits: 0,
                        entity: None,
                    });
                }
                self.events.push(TimberEvent::SpawnLogsFromTree {
                    trunk_entity: tree.trunk_entity,
                    crown_entity: tree.crown_entity,
                    log_ids: [id0, id1],
                });
                Some("Ranting dibersihkan -> 2 Log! (G tarik | Klik Kiri belah jadi papan)".into())
            }
            WorkKind::SplitLog(log_id) => {
                self.events.push(TimberEvent::SpawnChips {
                    at: target_pos + Vec3::Y * 0.24,
                    count: 10,
                });
                self.events.push(TimberEvent::PlaySfx {
                    sfx: TimberSfx::SplitWood,
                    variant,
                    gain: 0.92,
                    pitch: 0.94 + ((turn % 5) as f32 * 0.03),
                });
                let idx = self.logs.iter().position(|l| l.id == log_id)?;
                self.logs[idx].split_hits += 1;
                let hits = self.logs[idx].split_hits;
                if hits < SPLIT_HITS {
                    return Some(format!(
                        "Membelah log ({hits}/{SPLIT_HITS}) — Klik Kiri lagi!"
                    ));
                }
                let log = self.logs.remove(idx);
                let perp = Vec2::new(log.yaw.cos(), -log.yaw.sin());
                let p0 = self.alloc_id();
                let p1 = self.alloc_id();
                let p2 = self.alloc_id();
                for (k, pid) in [p0, p1, p2].into_iter().enumerate() {
                    let lat = (k as f32 - 1.0) * 0.34;
                    let xz = log.pos.xz() + perp * lat;
                    let y = control.earth.height(xz.x, xz.y) + 0.032;
                    self.planks_world.push(TimberPlank {
                        id: pid,
                        pos: Vec3::new(xz.x, y, xz.y),
                        yaw: log.yaw + (k as f32 - 1.0) * 0.14,
                        entity: None,
                    });
                }
                self.events.push(TimberEvent::SpawnPlanksFromLog {
                    log_entity: log.entity,
                    plank_ids: [p0, p1, p2],
                });
                Some("Log dibelah menjadi 3 papan! (Klik Kiri / E untuk simpan)".into())
            }
        }
    }

    pub fn prompt_text(
        &self,
        engine: &SimulationEngine,
        control: &direct::Control,
        player_index: usize,
        at: GroundPoint,
        near_npc: Option<usize>,
        talk_open: bool,
    ) -> Option<String> {
        if talk_open {
            return None;
        }
        let has_axe = self.has_axe(engine, player_index);
        let p2 = Vec2::new(scene_units(at.x), scene_units(at.z));
        if self.dragging.is_some() {
            return Some("[G] Lepas Log".into());
        }
        if self.nearest_plank(p2, PLANK_REACH).is_some() {
            return Some("[Klik Kiri / E] Simpan Papan ke Inventori".into());
        }
        if let Some((idx, _)) = self.nearest_log(p2, LOG_REACH) {
            let h = self.logs[idx].split_hits;
            return Some(if has_axe {
                format!("[Klik Kiri] Belah Log -> Papan ({h}/{SPLIT_HITS})   |   [G] Tarik Log")
            } else {
                "[G] Tarik Log   |   Butuh Kapak untuk Belah".into()
            });
        }
        if let Some((idx, _, _)) = self.nearest_fallen(p2, FALLEN_REACH, false) {
            let ft = &self.fallen_trees[idx];
            if !ft.settled {
                return Some("Pohon sedang tumbang...".into());
            }
            return Some(if has_axe {
                format!(
                    "[Klik Kiri] Bersihkan Ranting -> Log ({}/{LIMB_HITS})",
                    ft.limb_hits
                )
            } else {
                "Butuh Kapak untuk Bersihkan Ranting".into()
            });
        }
        if let Some((node, _)) = Self::nearest_standing_tree(control, at, TREE_REACH) {
            let h = self.tree_hits.get(&node).copied().unwrap_or(0);
            return Some(if has_axe {
                format!("[Klik Kiri] Tebang Pohon ({h}/{TREE_HITS})")
            } else {
                "Butuh Kapak untuk Menebang Pohon".into()
            });
        }
        if has_axe && let Some(npc) = near_npc {
            return Some(format!("[Y] Tebas {} dengan Kapak", roster::name(npc)));
        }
        None
    }

    pub fn hud_line(
        &self,
        engine: &SimulationEngine,
        control: &direct::Control,
        player_index: usize,
        at: GroundPoint,
    ) -> String {
        let has_axe = self.has_axe(engine, player_index);
        let axe_txt = if has_axe { "Siap" } else { "Tidak ada" };
        if let Some(prompt) = self.prompt_text(engine, control, player_index, at, None, false) {
            format!(
                "\nKapak: {axe_txt}   |   Papan (Plank): {}   |   {prompt}",
                self.planks
            )
        } else {
            format!("\nKapak: {axe_txt}   |   Papan (Plank): {}", self.planks)
        }
    }
}

/// Spawns one compact bottom-center click indicator (`tanda klik`) pill.
pub fn spawn_prompt(mut commands: Commands) {
    commands
        .spawn((
            TimberPromptUi,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(82.0),
                left: Val::Percent(50.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                margin: UiRect::left(Val::Px(-185.0)),
                min_width: Val::Px(370.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderRadius::all(Val::Px(10.0)),
            BorderColor(Color::srgba(0.95, 0.72, 0.34, 0.72)),
            BackgroundColor(Color::srgba(0.08, 0.10, 0.12, 0.84)),
            Visibility::Hidden,
            GlobalZIndex(22),
            Name::new("TimberClickPrompt"),
        ))
        .with_children(|p| {
            p.spawn((
                TimberPromptText,
                Text::new(""),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.98, 0.92, 0.78)),
            ));
        });
}

fn find_prop_for_node(node: NodeId) -> Option<terrain::Prop> {
    let span = 10 * terrain::SIDE;
    let cx = node.x.div_euclid(span);
    let cz = node.z.div_euclid(span);
    terrain::land()
        .props(cx, cz)
        .into_iter()
        .find(|p| !p.rock && p.x == node.x && p.z == node.z)
}

/// Shared cached procedural meshes & materials for zero-allocation runtime spawning.
#[derive(Default)]
pub struct TimberArt {
    ready: bool,
    axe_handle: Handle<Mesh>,
    axe_head: Handle<Mesh>,
    axe_edge: Handle<Mesh>,
    log_mesh: Handle<Mesh>,
    plank_mesh: Handle<Mesh>,
    chip_mesh: Handle<Mesh>,
    wood_mat: Handle<StandardMaterial>,
    iron_mat: Handle<StandardMaterial>,
    steel_mat: Handle<StandardMaterial>,
    plank_mat: Handle<StandardMaterial>,
    log_mat: Handle<StandardMaterial>,
    bark_mat: Handle<StandardMaterial>,
    leaf_mat: Handle<breeze::Foliage>,
    axe_entity: Option<Entity>,
}

fn ensure_art(
    art: &mut TimberArt,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    foliage: &mut Assets<breeze::Foliage>,
    images: &mut Assets<Image>,
) {
    if art.ready {
        return;
    }
    art.axe_handle = meshes.add(build_axe_handle());
    art.axe_head = meshes.add(build_axe_head());
    art.axe_edge = meshes.add(build_axe_edge());
    art.log_mesh = meshes.add(build_log_mesh());
    art.plank_mesh = meshes.add(build_plank_mesh());
    art.chip_mesh = meshes.add(Cuboid::new(0.055, 0.016, 0.028));
    art.wood_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.46, 0.30, 0.16),
        perceptual_roughness: 0.68,
        ..default()
    });
    art.iron_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.25, 0.27),
        metallic: 0.85,
        perceptual_roughness: 0.44,
        ..default()
    });
    art.steel_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.78, 0.82),
        metallic: 0.96,
        perceptual_roughness: 0.22,
        ..default()
    });
    art.plank_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.74,
        ..default()
    });
    art.log_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.88,
        ..default()
    });
    art.bark_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.92,
        ..default()
    });
    art.leaf_mat = foliage.add(breeze::Foliage {
        base: vegetation::leaf_material(images),
        extension: default(),
    });
    art.ready = true;
}

/// Ergonomically curved hickory axe handle (`0.72 m` along local +Y).
fn build_axe_handle() -> Mesh {
    let segs_y = 10usize;
    let segs_r = 10usize;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    for iy in 0..=segs_y {
        let t = iy as f32 / segs_y as f32;
        let y = -0.16 + t * 0.76;
        let cz = -0.022 * (t * std::f32::consts::PI).sin() + 0.015 * t;
        let flare = if t < 0.14 {
            1.24 - t * 1.7
        } else if t > 0.88 {
            1.12
        } else {
            1.0
        };
        let rx = 0.015 * flare;
        let rz = 0.022 * flare;
        for ir in 0..segs_r {
            let a = TAU * ir as f32 / segs_r as f32;
            let (s, c) = a.sin_cos();
            let p = Vec3::new(c * rx, y, cz + s * rz);
            let n = Vec3::new(c / rx, 0., s / rz).normalize();
            positions.push(p.to_array());
            normals.push(n.to_array());
        }
    }
    for iy in 0..segs_y {
        for ir in 0..segs_r {
            let a = (iy * segs_r + ir) as u32;
            let b = (iy * segs_r + (ir + 1) % segs_r) as u32;
            let c = ((iy + 1) * segs_r + ir) as u32;
            let d = ((iy + 1) * segs_r + (ir + 1) % segs_r) as u32;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(bevy::render::mesh::Indices::U32(indices))
}

/// Forged bearded axe head socket + tapered wedge cheeks extending along +Z.
fn build_axe_head() -> Mesh {
    let mut b = landscape::Batch::default();
    let add_box = |batch: &mut landscape::Batch, c: Vec3, half: Vec3, col: Vec3| {
        let m = Cuboid::new(half.x * 2., half.y * 2., half.z * 2.)
            .mesh()
            .build();
        let pos = m
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let nor = m
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .as_float3()
            .unwrap();
        if let Some(bevy::render::mesh::Indices::U32(idx)) = m.indices() {
            for &i in idx {
                batch.vertex(
                    Vec3::from(pos[i as usize]) + c,
                    Vec3::from(nor[i as usize]),
                    col,
                );
            }
        }
    };
    let iron = Vec3::new(0.95, 0.95, 0.98);
    add_box(
        &mut b,
        Vec3::new(0., 0.54, 0.005),
        Vec3::new(0.025, 0.044, 0.056),
        iron,
    );
    add_box(
        &mut b,
        Vec3::new(0., 0.525, 0.092),
        Vec3::new(0.015, 0.062, 0.045),
        iron,
    );
    b.mesh()
}

/// Gleaming sharpened steel bevel edge at the front (+Z) of the axe head.
fn build_axe_edge() -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut push_tri = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize_or(Vec3::X);
        positions.extend_from_slice(&[a.to_array(), b.to_array(), c.to_array()]);
        normals.extend_from_slice(&[n.to_array(), n.to_array(), n.to_array()]);
    };
    let back_top = [
        Vec3::new(-0.011, 0.590, 0.132),
        Vec3::new(0.011, 0.590, 0.132),
    ];
    let back_bot = [
        Vec3::new(-0.011, 0.452, 0.132),
        Vec3::new(0.011, 0.452, 0.132),
    ];
    let edge_top = Vec3::new(0., 0.602, 0.168);
    let edge_mid = Vec3::new(0., 0.520, 0.178);
    let edge_bot = Vec3::new(0., 0.440, 0.162);
    push_tri(back_top[1], edge_top, edge_mid);
    push_tri(back_top[1], edge_mid, back_bot[1]);
    push_tri(back_bot[1], edge_mid, edge_bot);
    push_tri(back_top[0], edge_mid, edge_top);
    push_tri(back_top[0], back_bot[0], edge_mid);
    push_tri(back_bot[0], edge_bot, edge_mid);
    push_tri(back_top[0], back_top[1], edge_top);
    push_tri(back_bot[1], back_bot[0], edge_bot);
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

/// Unit cylindrical bark log oriented along local Z (`length = 1.0`, `radius = 1.0`).
fn build_log_mesh() -> Mesh {
    let mut b = landscape::Batch::default();
    let segs = 14usize;
    let half = 0.5_f32;
    let bark_dark = Vec3::new(0.24, 0.14, 0.08);
    let bark_light = Vec3::new(0.36, 0.22, 0.12);
    let heart = Vec3::new(0.78, 0.63, 0.40);
    let ring = Vec3::new(0.62, 0.47, 0.27);
    for i in 0..segs {
        let a0 = TAU * i as f32 / segs as f32;
        let a1 = TAU * (i + 1) as f32 / segs as f32;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let r0 = 0.94 + 0.09 * ((i as f32 * 2.3).sin().abs());
        let r1 = 0.94 + 0.09 * (((i + 1) as f32 * 2.3).sin().abs());
        let p00 = Vec3::new(c0 * r0, s0 * r0, -half);
        let p10 = Vec3::new(c1 * r1, s1 * r1, -half);
        let p01 = Vec3::new(c0 * r0, s0 * r0, half);
        let p11 = Vec3::new(c1 * r1, s1 * r1, half);
        let n0 = Vec3::new(c0, s0, 0.).normalize();
        let n1 = Vec3::new(c1, s1, 0.).normalize();
        let bc = bark_dark.lerp(bark_light, (i % 3) as f32 * 0.5);
        b.vertex(p00, n0, bc);
        b.vertex(p01, n0, bc * 0.96);
        b.vertex(p10, n1, bc);
        b.vertex(p10, n1, bc);
        b.vertex(p01, n0, bc * 0.96);
        b.vertex(p11, n1, bc * 0.96);
        let cf = Vec3::new(0., 0., half);
        let mf0 = Vec3::new(c0 * r0 * 0.55, s0 * r0 * 0.55, half);
        let mf1 = Vec3::new(c1 * r1 * 0.55, s1 * r1 * 0.55, half);
        b.vertex(cf, Vec3::Z, heart);
        b.vertex(mf0, Vec3::Z, ring);
        b.vertex(mf1, Vec3::Z, ring);
        b.vertex(mf0, Vec3::Z, ring);
        b.vertex(p01, Vec3::Z, ring * 0.85);
        b.vertex(p11, Vec3::Z, ring * 0.85);
        b.vertex(mf0, Vec3::Z, ring);
        b.vertex(p11, Vec3::Z, ring * 0.85);
        b.vertex(mf1, Vec3::Z, ring);
        let cb = Vec3::new(0., 0., -half);
        let mb0 = Vec3::new(c0 * r0 * 0.55, s0 * r0 * 0.55, -half);
        let mb1 = Vec3::new(c1 * r1 * 0.55, s1 * r1 * 0.55, -half);
        b.vertex(cb, Vec3::NEG_Z, heart);
        b.vertex(mb1, Vec3::NEG_Z, ring);
        b.vertex(mb0, Vec3::NEG_Z, ring);
        b.vertex(mb0, Vec3::NEG_Z, ring);
        b.vertex(p10, Vec3::NEG_Z, ring * 0.85);
        b.vertex(p00, Vec3::NEG_Z, ring * 0.85);
        b.vertex(mb0, Vec3::NEG_Z, ring);
        b.vertex(mb1, Vec3::NEG_Z, ring);
        b.vertex(p10, Vec3::NEG_Z, ring * 0.85);
    }
    b.mesh()
}

/// Clean sawn lumber plank (`1.45 m × 0.055 m × 0.24 m`, length along local Z).
fn build_plank_mesh() -> Mesh {
    let mut b = landscape::Batch::default();
    let m = Cuboid::new(0.24, 0.055, 1.45).mesh().build();
    let pos = m
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let nor = m
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .unwrap()
        .as_float3()
        .unwrap();
    if let Some(bevy::render::mesh::Indices::U32(idx)) = m.indices() {
        for &i in idx {
            let p = Vec3::from(pos[i as usize]);
            let n = Vec3::from(nor[i as usize]);
            let grain = if n.y.abs() > 0.5 {
                Vec3::new(0.79, 0.62, 0.39)
            } else {
                Vec3::new(0.64, 0.48, 0.28)
            };
            b.vertex(p, n, grain);
        }
    }
    b.mesh()
}

/// Main Bevy Update system for swing progression, falling trees, log dragging,
/// wood chips, procedural SFX, right-hand 3D axe sync, and click prompt badge.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn step(
    time: Res<Time>,
    mut timber: ResMut<Timber>,
    mut art: Local<TimberArt>,
    mut control: ResMut<direct::Control>,
    mut player: ResMut<market::Player>,
    (session, talk, blade, sound): (
        Option<Res<SimulationSession>>,
        Option<Res<talk::Talk>>,
        Option<Res<talk::blade::Blade>>,
        Option<Res<soundscape::Sound>>,
    ),
    (mut commands, mut meshes, mut materials, mut foliage, mut images): (
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<breeze::Foliage>>,
        ResMut<Assets<Image>>,
    ),
    roots: Query<(&ResidentVisual, &figure::Pose)>,
    mut transforms: Query<&mut Transform, Without<WoodChip>>,
    mut vis: Query<&mut Visibility, Without<TimberPromptUi>>,
    mut chips: Query<(Entity, &mut WoodChip, &mut Transform), Without<AxeRoot>>,
    mut prompt_ui: Query<&mut Visibility, With<TimberPromptUi>>,
    mut prompt_text: Query<&mut Text, With<TimberPromptText>>,
) {
    ensure_art(&mut art, &mut meshes, &mut materials, &mut foliage, &mut images);
    let dt = time.delta_secs().min(0.1);

    // 0. Advance active click-swing timer & resolve whoosh / impact.
    if let Some(msg) = timber.advance_swing(dt, &mut control) {
        player.feedback = msg;
    }

    // 1. Drain queued spawn/despawn/audio events.
    let events = std::mem::take(&mut timber.events);
    let mut chip_count = chips.iter().count();
    for ev in events {
        match ev {
            TimberEvent::SpawnFallen {
                id,
                prop,
                root,
                dir,
                zone,
                desert,
            } => {
                let parts = vegetation::felled_tree_parts(prop, zone, desert);
                let rest_angle = vegetation::fall_rest_angle(
                    root,
                    dir,
                    parts.height,
                    parts.radius,
                    &control.earth,
                );
                let stump_e = commands
                    .spawn((
                        TimberVisual,
                        Mesh3d(meshes.add(parts.stump)),
                        MeshMaterial3d(art.bark_mat.clone()),
                        Transform::from_translation(root),
                        Name::new("TreeStump"),
                    ))
                    .id();
                let trunk_e = commands
                    .spawn((
                        TimberVisual,
                        Mesh3d(meshes.add(parts.trunk)),
                        MeshMaterial3d(art.bark_mat.clone()),
                        Transform::from_translation(root),
                        Name::new("FallenTreeTrunk"),
                    ))
                    .id();
                let crown_e = parts.crown.map(|cm| {
                    commands
                        .spawn((
                            TimberVisual,
                            ChildOf(trunk_e),
                            Mesh3d(meshes.add(cm)),
                            MeshMaterial3d(art.leaf_mat.clone()),
                            Transform::default(),
                            Name::new("FallenTreeCrown"),
                        ))
                        .id()
                });
                if let Some(ft) = timber.fallen_trees.iter_mut().find(|t| t.id == id) {
                    ft.height = parts.height;
                    ft.radius = parts.radius;
                    ft.bark_color = parts.bark_color;
                    ft.rest_angle = rest_angle;
                    ft.stump_entity = Some(stump_e);
                    ft.trunk_entity = Some(trunk_e);
                    ft.crown_entity = crown_e;
                }
            }
            TimberEvent::SpawnLogsFromTree {
                trunk_entity,
                crown_entity,
                log_ids,
            } => {
                if let Some(c) = crown_entity {
                    commands.entity(c).despawn();
                }
                if let Some(t) = trunk_entity {
                    commands.entity(t).despawn();
                }
                for lid in log_ids {
                    if let Some(log) = timber.logs.iter_mut().find(|l| l.id == lid) {
                        let e = commands
                            .spawn((
                                TimberVisual,
                                Mesh3d(art.log_mesh.clone()),
                                MeshMaterial3d(art.log_mat.clone()),
                                Transform::from_translation(log.pos)
                                    .with_rotation(Quat::from_rotation_y(log.yaw))
                                    .with_scale(Vec3::new(log.radius, log.radius, log.length)),
                                Name::new("TimberLog"),
                            ))
                            .id();
                        log.entity = Some(e);
                    }
                }
            }
            TimberEvent::SpawnPlanksFromLog {
                log_entity,
                plank_ids,
            } => {
                if let Some(e) = log_entity {
                    commands.entity(e).despawn();
                }
                for pid in plank_ids {
                    if let Some(pl) = timber.planks_world.iter_mut().find(|p| p.id == pid) {
                        let e = commands
                            .spawn((
                                TimberVisual,
                                Mesh3d(art.plank_mesh.clone()),
                                MeshMaterial3d(art.plank_mat.clone()),
                                Transform::from_translation(pl.pos)
                                    .with_rotation(Quat::from_rotation_y(pl.yaw)),
                                Name::new("TimberPlank"),
                            ))
                            .id();
                        pl.entity = Some(e);
                    }
                }
            }
            TimberEvent::DespawnPlank(Some(e)) => {
                commands.entity(e).despawn();
            }
            TimberEvent::DespawnPlank(None) => {}
            TimberEvent::SpawnChips { at, count } => {
                for i in 0..count {
                    if chip_count >= MAX_CHIPS {
                        break;
                    }
                    chip_count += 1;
                    let a = (i as f32 / count as f32) * TAU + dt * 31.0;
                    let spd = 1.6 + (i % 3) as f32 * 0.7;
                    let vel = Vec3::new(a.cos() * spd, 2.2 + (i % 2) as f32 * 1.1, a.sin() * spd);
                    commands.spawn((
                        TimberVisual,
                        WoodChip { vel, age: 0. },
                        Mesh3d(art.chip_mesh.clone()),
                        MeshMaterial3d(art.wood_mat.clone()),
                        Transform::from_translation(at),
                        bevy::pbr::NotShadowCaster,
                    ));
                }
            }
            TimberEvent::PlaySfx {
                sfx,
                variant,
                gain,
                pitch,
            } => {
                if let Some(snd) = sound.as_deref() {
                    snd.trigger_timber(sfx, variant, gain, 0.0, pitch);
                }
            }
        }
    }

    // 2. Animate falling trees with gravity acceleration & ground bounce.
    for ft in &mut timber.fallen_trees {
        if ft.settled {
            continue;
        }
        ft.fall_age += dt;
        let angle = ft.tilt_angle();
        if let Some(e) = ft.trunk_entity
            && let Ok(mut tr) = transforms.get_mut(e)
        {
            tr.translation = ft.root;
            tr.rotation = Quat::from_axis_angle(ft.axis(), angle);
        }
        if ft.fall_age >= ft.fall_duration {
            ft.settled = true;
            ft.fall_age = ft.fall_duration;
        }
    }

    // 3. Update ballistic wood chips.
    for (e, mut chip, mut tr) in &mut chips {
        chip.age += dt;
        if chip.age >= 0.65 {
            commands.entity(e).despawn();
            continue;
        }
        chip.vel.y -= 9.81 * dt;
        tr.translation += chip.vel * dt;
        tr.rotation *= Quat::from_rotation_x(7.5 * dt) * Quat::from_rotation_z(5.2 * dt);
    }

    // 4. Update dragged log trailer kinematics & pace penalty.
    let player_id = direct::actor(player.index);
    let player_pose = roots
        .iter()
        .find(|(r, _)| r.0 == player_id)
        .map(|(_, p)| p);
    let player_gp = session
        .as_deref()
        .and_then(|s| s.0.world().spatial_state(&player_id))
        .map(|st| st.position());
    let player_pos = player_pose.map(figure::Pose::at).or_else(|| {
        player_gp.map(|p| {
            let x = scene_units(p.x);
            let z = scene_units(p.z);
            Vec3::new(x, control.earth.height(x, z), z)
        })
    });
    if let Some(mut drag) = timber.dragging {
        drag.age += dt;
        timber.dragging = Some(drag);
        if !timber.pace_applied {
            control.pace = DRAG_PACE;
            timber.pace_applied = true;
        }
        if let Some(p_at) = player_pos
            && let Some(log) = timber.logs.iter_mut().find(|l| l.id == drag.log_id)
        {
            update_dragged_log(log, p_at.xz(), &control.earth);
            if let Some(e) = log.entity
                && let Ok(mut tr) = transforms.get_mut(e)
            {
                let d = log.dir();
                let front = log.pos.xz() + d * (log.length * 0.5);
                let back = log.pos.xz() - d * (log.length * 0.5);
                let hf = control.earth.height(front.x, front.y);
                let hb = control.earth.height(back.x, back.y);
                let pitch = (hb - hf).atan2(log.length.max(0.1));
                tr.translation = log.pos;
                tr.rotation = Quat::from_rotation_y(log.yaw) * Quat::from_rotation_x(pitch);
            }
        }
    } else if timber.pace_applied {
        control.pace = 1.0;
        timber.pace_applied = false;
    }

    // 5. Sync held 3D Axe entity to player's right hand palm.
    let axe_cleaving = blade
        .as_deref()
        .and_then(|b| b.strike)
        .is_some_and(|s| s.with_axe && s.who[0] == player.index);
    let show_axe = session
        .as_deref()
        .is_some_and(|s| timber.has_axe(&s.0, player.index) && identity::alive(&s.0, &player_id))
        && !timber.is_dragging()
        && (axe_cleaving || talk.as_deref().is_none_or(|t| t.session.is_none()));
    let axe_e = if let Some(e) = art.axe_entity {
        e
    } else {
        let layers = RenderLayers::layer(0).with(1);
        let e = commands
            .spawn((
                TimberVisual,
                AxeRoot,
                Transform::default(),
                Visibility::Hidden,
                Name::new("WoodcuttingAxe"),
            ))
            .with_children(|all| {
                all.spawn((
                    TimberVisual,
                    Mesh3d(art.axe_handle.clone()),
                    MeshMaterial3d(art.wood_mat.clone()),
                    layers.clone(),
                ));
                all.spawn((
                    TimberVisual,
                    Mesh3d(art.axe_head.clone()),
                    MeshMaterial3d(art.iron_mat.clone()),
                    layers.clone(),
                ));
                all.spawn((
                    TimberVisual,
                    Mesh3d(art.axe_edge.clone()),
                    MeshMaterial3d(art.steel_mat.clone()),
                    layers,
                ));
            })
            .id();
        art.axe_entity = Some(e);
        e
    };
    if let Ok(mut v) = vis.get_mut(axe_e) {
        *v = if show_axe {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if show_axe
        && let Some(pose) = player_pose
        && let Ok(mut tr) = transforms.get_mut(axe_e)
    {
        *tr = pose.axe();
    }

    // 6. Update floating click indicator badge (`tanda klik`), zero thrash.
    let prompt = match (session.as_deref(), player_gp) {
        (Some(s), Some(gp)) => timber.prompt_text(
            &s.0,
            &control,
            player.index,
            gp,
            talk.as_deref().and_then(|t| t.near),
            talk.as_deref().is_some_and(|t| t.session.is_some()),
        ),
        _ => None,
    };
    for mut v in &mut prompt_ui {
        v.set_if_neq(if prompt.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    if let Some(line) = prompt {
        for mut txt in &mut prompt_text {
            if txt.0 != line {
                txt.0 = line.clone();
            }
        }
    }
}

/// Pulls a heavy log smoothly along the ground behind `player_xz` using
/// realistic trailer kinematics.
pub fn update_dragged_log(log: &mut TimberLog, player_xz: Vec2, earth: &terrain::Earth) {
    let to_player = player_xz - log.pos.xz();
    let dist = to_player.length();
    let desired = DRAG_TRAIL + log.length * 0.42;
    if dist > desired + 0.01 {
        let dir = to_player / dist;
        log.yaw = dir.x.atan2(dir.y);
        let new_xz = player_xz - dir * desired;
        let y = earth.height(new_xz.x, new_xz.y) + log.radius * 0.92;
        log.pos = Vec3::new(new_xz.x, y, new_xz.y);
    } else if dist > 0.05 {
        let dir = to_player / dist;
        let target_yaw = dir.x.atan2(dir.y);
        let diff = (target_yaw - log.yaw + std::f32::consts::PI).rem_euclid(TAU)
            - std::f32::consts::PI;
        log.yaw += diff * 0.14;
        log.pos.y = earth.height(log.pos.x, log.pos.z) + log.radius * 0.92;
    }
}

/// Finds a reachable standing tree in `control.sites` and a clear walkable spot
/// beside it so `--debug-003` spawns the player ready to chop immediately.
pub fn debug_003_spawn(control: &direct::Control) -> Option<(NodeId, GroundPoint)> {
    let mut trees: Vec<NodeId> = control
        .sites
        .iter()
        .copied()
        .filter(|n| {
            n.source == Source::Tree
                && !control.removed.contains(n)
                && n.x.abs() < 420
                && n.z.abs() < 420
        })
        .collect();
    trees.sort_by_key(|n| n.x * n.x + n.z * n.z);
    for node in trees {
        for (ox, oz) in [
            (0, 14),
            (14, 0),
            (-14, 0),
            (0, -14),
            (11, 11),
            (-11, 11),
            (11, -11),
            (-11, -11),
            (0, 11),
            (11, 0),
            (-11, 0),
            (0, -11),
        ] {
            let p = GroundPoint {
                x: node.x + ox,
                z: node.z + oz,
            };
            if control.area.open(p) && node.in_reach(p) {
                return Some((node, p));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_near_tree() -> (SimulationEngine, market::Player, direct::Control, NodeId) {
        let mut engine = preview_engine(false);
        let player = direct::initialize(&mut engine);
        let control = direct::Control::default();
        let (node, spot) = debug_003_spawn(&control).expect("reachable tree for logging test");
        engine
            .relocate_debug(&direct::actor(player.index), spot, &control.area)
            .unwrap();
        (engine, player, control, node)
    }

    #[test]
    fn axe_meshes_are_finite_and_valid() {
        for mesh in [
            build_axe_handle(),
            build_axe_head(),
            build_axe_edge(),
            build_log_mesh(),
            build_plank_mesh(),
        ] {
            let pos = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(!pos.is_empty());
            assert!(pos.iter().flatten().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn chopping_requires_axe_and_does_not_add_inventory_on_fall() {
        let (mut engine, mut player, mut control, node) = setup_near_tree();
        let mut timber = Timber::default();
        let before_wood = engine
            .world()
            .harvest
            .carried(&direct::actor(player.index))
            .wood;

        // Without axe: blocked with message.
        assert!(timber.handle_input(&mut control, &mut player, &mut engine, true, false, false, false));
        assert!(!control.removed.contains(&node));
        assert!(player.feedback.contains("kapak"));

        // With axe: 3 clicks fell the tree into FallenTree without adding wood/planks.
        timber.debug_axe = true;
        for hit in 1..=TREE_HITS {
            assert!(timber.handle_input(&mut control, &mut player, &mut engine, true, false, false, false));
            assert!(timber.advance_swing(0.6, &mut control).is_some());
            let _ = timber.advance_swing(0.6, &mut control);
            if hit < TREE_HITS {
                assert!(!control.removed.contains(&node));
            }
        }
        assert!(control.removed.contains(&node));
        assert!(timber.felled_nodes.contains(&node));
        assert_eq!(timber.fallen_trees.len(), 1);
        assert_eq!(timber.logs.len(), 0);
        assert_eq!(timber.planks, 0);
        assert_eq!(
            engine
                .world()
                .harvest
                .carried(&direct::actor(player.index))
                .wood,
            before_wood
        );
        assert!(engine.world().harvest_valid());
    }

    #[test]
    fn full_click_pipeline_fell_limb_drag_split_pickup() {
        let (mut engine, mut player, mut control, node) = setup_near_tree();
        let mut timber = Timber::with_debug_axe();

        // 1. Fell standing tree with 3 clicks.
        for _ in 0..TREE_HITS {
            assert!(timber.handle_input(&mut control, &mut player, &mut engine, true, false, false, false));
            let _ = timber.advance_swing(0.6, &mut control);
            let _ = timber.advance_swing(0.6, &mut control);
        }
        assert_eq!(timber.fallen_trees.len(), 1);
        assert!(control.removed.contains(&node));
        timber.fallen_trees[0].settled = true;
        timber.fallen_trees[0].fall_age = timber.fallen_trees[0].fall_duration;

        // 2. Limb fallen tree with 2 clicks -> 2 physical logs, still 0 planks.
        for _ in 0..LIMB_HITS {
            assert!(timber.handle_input(&mut control, &mut player, &mut engine, true, false, false, false));
            let _ = timber.advance_swing(0.6, &mut control);
            let _ = timber.advance_swing(0.6, &mut control);
        }
        assert_eq!(timber.fallen_trees.len(), 0);
        assert_eq!(timber.logs.len(), 2);
        assert_eq!(timber.planks, 0);

        // 3A. Drag log with `G` and verify trailer kinematics.
        let log_xz = timber.logs[0].pos.xz();
        let start_log_pos = timber.logs[0].pos;
        let near_gp = GroundPoint {
            x: (log_xz.x * 10.).round() as i32,
            z: (log_xz.y * 10.).round() as i32,
        };
        let _ = engine.relocate_debug(&direct::actor(player.index), near_gp, &planet::bounds());
        assert!(timber.handle_input(&mut control, &mut player, &mut engine, false, false, true, false));
        assert!(timber.is_dragging());
        update_dragged_log(&mut timber.logs[0], log_xz + Vec2::new(5.0, 2.0), &control.earth);
        assert!(timber.logs[0].pos.xz().distance(start_log_pos.xz()) > 2.0);
        assert_eq!(timber.planks, 0);
        assert!(timber.handle_input(&mut control, &mut player, &mut engine, false, false, true, false));
        assert!(!timber.is_dragging());

        // 3B. Split dragged log with 2 clicks -> 3 physical planks.
        let cur_xz = timber.logs[0].pos.xz();
        let back_gp = GroundPoint {
            x: (cur_xz.x * 10.).round() as i32,
            z: (cur_xz.y * 10.).round() as i32,
        };
        let _ = engine.relocate_debug(&direct::actor(player.index), back_gp, &planet::bounds());
        for _ in 0..SPLIT_HITS {
            assert!(timber.handle_input(&mut control, &mut player, &mut engine, true, false, false, false));
            let _ = timber.advance_swing(0.6, &mut control);
            let _ = timber.advance_swing(0.6, &mut control);
        }
        assert_eq!(timber.logs.len(), 1);
        assert_eq!(timber.planks_world.len(), 3);
        assert_eq!(timber.planks, 0);

        // 4. Pick up planks into inventory (mix Left Click and `E`).
        for expected in 1..=3 {
            let p_xz = timber.planks_world[0].pos.xz();
            let pgp = GroundPoint {
                x: (p_xz.x * 10.).round() as i32,
                z: (p_xz.y * 10.).round() as i32,
            };
            let _ = engine.relocate_debug(&direct::actor(player.index), pgp, &planet::bounds());
            let click = expected % 2 == 1;
            assert!(timber.handle_input(&mut control, &mut player, &mut engine, click, !click, false, false));
            assert_eq!(timber.planks, expected);
        }
        assert!(timber.planks_world.is_empty());
        assert!(engine.world().harvest_valid());
    }
}
