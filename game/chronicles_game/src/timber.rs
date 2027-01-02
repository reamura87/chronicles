//! Physical multi-stage logging pipeline, click-to-chop,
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
use hud::{Aim, Face, Press};
use inventory::ItemKind;
use skin::Sign;

use super::*;
mod grain;
pub(crate) mod quarry;
mod storage;
mod topple;
pub(crate) use storage::{Kept,Snapshot,check_save,clear,replace};
use storage::{Storage,Stump};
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

#[derive(Component, Default)]
pub struct WoodChip {
    vel: Vec3,
    age: f32,
    /// A leaf sails down, a chip is thrown.
    sails: bool,
    rests: bool,
}

const CHOP_DURATION: f32 = 1.05;
const LIMB_DURATION: f32 = 0.98;
const SPLIT_DURATION: f32 = 1.08;
const WHOOSH_TIME: f32 = 0.28;
const IMPACT_TIME: f32 = 0.54;
const FALL_DURATION: f32 = 1.55;
const TREE_HITS: u8 = 3;

/// Use the same time per swing and number of impacts for hired hands.
pub(crate) fn work_seconds(source: Source) -> (f32, u8) {
    match source {
        Source::Tree => (CHOP_DURATION, TREE_HITS),
        Source::Boulder => (quarry::MINE_DURATION, quarry::ROCK_HITS),
    }
}
const LIMB_HITS: u8 = 2;
const SPLIT_HITS: u8 = 2;
const MAX_CHIPS: usize = 110;
/// Seconds until a chip or a leaf on the ground is gone.
const LITTER: f32 = 7.;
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
    /// A pick into a boulder.
    Mine(NodeId),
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

#[derive(Clone, Debug,serde::Serialize,serde::Deserialize)]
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
    #[serde(skip)]
    pub stump_entity: Option<Entity>,
    #[serde(skip)]
    pub trunk_entity: Option<Entity>,
    #[serde(skip)]
    pub body: topple::Body,
    /// Tint of its wood.
    #[serde(default)]
    pub wood: Vec3,
}

impl FallenTree {
    pub fn axis(&self) -> Vec3 {
        Vec3::Y
            .cross(Vec3::new(self.dir.x, 0., self.dir.y))
            .normalize_or(Vec3::Z)
    }

    /// Distance from horizontal point `p` to the fallen trunk line segment.
    pub fn segment_distance(&self, p: Vec2) -> (f32, Vec2) {
        let a = self.root.xz();
        let len = (self.height * 0.85).max(1.5);
        let d = self.dir.normalize_or(Vec2::X);
        let t = (p - a).dot(d).clamp(0.0, len);
        let closest = a + d * t;
        (p.distance(closest), closest)
    }
}

#[derive(Clone, Debug,serde::Serialize,serde::Deserialize)]
pub struct TimberLog {
    pub id: u64,
    pub pos: Vec3,
    pub yaw: f32,
    pub length: f32,
    pub radius: f32,
    pub split_hits: u8,
    #[serde(skip)]
    pub entity: Option<Entity>,
    #[serde(default)]
    pub bark: Vec3,
    #[serde(default)]
    pub wood: Vec3,
}

impl TimberLog {
    pub fn dir(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
}

#[derive(Clone, Debug,serde::Serialize,serde::Deserialize)]
pub struct TimberPlank {
    pub id: u64,
    pub pos: Vec3,
    pub yaw: f32,
    #[serde(skip)]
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
        zone: biome::Zone,
    },
    /// The boughs of this tree that were cut off.
    Clear(u64),
    SpawnLogsFromTree {
        trunk_entity: Option<Entity>,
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
        /// Where they fly. All round if zero.
        toward: Vec2,
    },
    PlaySfx {
        sfx: TimberSfx,
        variant: u8,
        gain: f32,
        pitch: f32,
    },
}

/// A cut on the side from which the tree was first hit.
#[derive(Clone, Debug)]
struct Wound {
    side: Vec2,
    depth: u8,
    root: Vec3,
    entity: Option<Entity>,
}

#[derive(Resource)]
pub struct Timber {
    storage:Storage,
    stumps:Vec<Stump>,
    quarry:quarry::Quarry,
    pub(crate) night: Option<first_night::Camp>,
    /// True in `--debug-003` so the player starts with an axe equipped without
    /// altering `chronicles_core`'s save conservation invariant.
    pub debug_axe: bool,
    /// Borrowed by the deposit preview. Never enter it into the crafting ledger.
    pub(crate) preview_pick: bool,
    /// Player toggle controlling whether an owned axe is currently equipped in hand.
    pub axe_equipped: bool,
    /// Something else is in the hand that would hold the axe.
    pub laid_by: bool,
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
    /// Where the player stood at the last blow.
    stand: Option<Vec2>,
    /// The open cuts in trees that still stand.
    wounds: BTreeMap<NodeId, Wound>,
    pub next_id: u64,
    pub turn_seq: u32,
    events: Vec<TimberEvent>,
    /// Cached feedback line synced during `step` when impact resolves.
    pub last_notice: Option<String>,
}

impl Default for Timber {
    fn default() -> Self {
        Self {
            storage:Storage::default(),
            stumps:Vec::new(),
            quarry:quarry::Quarry::default(),
            night: None,
            debug_axe: false,
            preview_pick: false,
            axe_equipped: true,
            laid_by: false,
            planks: 0,
            felled_nodes: BTreeSet::new(),
            tree_hits: BTreeMap::new(),
            fallen_trees: Vec::new(),
            logs: Vec::new(),
            planks_world: Vec::new(),
            dragging: None,
            swing: None,
            stand: None,
            wounds: BTreeMap::new(),
            next_id: 0,
            turn_seq: 0,
            events: Vec::new(),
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

    /// Keep unfinished player cuts and swings out of follower assignments.
    pub(crate) fn reserves(&self, node: NodeId) -> bool {
        self.swing.as_ref().is_some_and(|s| matches!(s.kind,
            WorkKind::Mine(at) | WorkKind::ChopTree(at) if at == node))
            || self.tree_hits.contains_key(&node) || self.mining_progress(node) != 0
    }

    pub fn axe_count(&self, engine: &SimulationEngine, player_index: usize) -> u32 {
        engine
            .world()
            .harvest
            .goods(&direct::actor(player_index))
            .axes
            + u32::from(self.debug_axe)
            + u32::from(self.night.as_ref().is_some_and(|n| n.kit.axe))
    }

    pub fn has_axe(&self, engine: &SimulationEngine, player_index: usize) -> bool {
        self.axe_equipped && self.axe_count(engine, player_index) > 0
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// Active procedural body animation for the player (`talk::stage::play`).
    pub fn active_act(&self) -> Option<(Act, u32, f32, Option<Vec3>)> {
        if let Some(act) = self.night.as_ref().and_then(|n| n.pose()) { return Some(act); }
        if let Some(w) = &self.swing {
            let act = match w.kind {
                WorkKind::ChopTree(_) => Act::ChopTree,
                WorkKind::LimbTree(_) => Act::LimbTree,
                WorkKind::SplitLog(_) => Act::SplitLog,
                WorkKind::Mine(_) => Act::Mine,
            };
            return Some((act, w.turn, w.elapsed, Some(w.target_pos)));
        }
        if let Some(d) = self.dragging {
            return Some((Act::DragLog, d.turn, d.age, None));
        }
        self.gathers()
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
        let p2 = control.local(pos);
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
                let np = control.local(n.position());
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
        self.settle(control, player, engine);
        let actor_id = direct::actor(player.index);
        let Some(state) = engine.world().spatial_state(&actor_id) else {
            self.swing = None;
            return false;
        };
        let gp = state.position();
        let p2 = control.local(gp);
        self.stand = Some(p2);
        if let Some(v) = control.cave {
            self.dragging=None;
            if moving {self.swing=None;}
            if click_just_pressed && !moving && self.swing.as_ref().is_none_or(|w| w.elapsed>=w.duration*0.72) {
                if let Some((node,m))=v.nearest(engine,gp) {
                    if self.pick_count(engine,player.index)==0 {
                        player.feedback="Perlu beliung. Buka inventori [J].".into();
                    } else {
                        let p=control.local(node.position());
                        let target=Vec3::new(p.x,control.cavern(v,p.x,p.y).0+0.61,p.y);
                        self.start_swing(WorkKind::Mine(node),target,quarry::MINE_DURATION);
                        self.quarry.hold_pick();
                        player.feedback=cave::name(m).into();
                    }
                } else {player.feedback="Dekati urat mineral di dinding gua.".into();}
            }
            return true;
        }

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
            let tree = &self.fallen_trees[idx];
            let tree_id = tree.id;
            // At the trunk, not at the stump before it.
            let along = (closest - tree.root.xz()).dot(tree.dir).max(tree.radius * 1.7 + 0.7);
            let closest = tree.root.xz() + tree.dir * along;
            let target = Vec3::new(
                closest.x,
                control.floor(closest.x, closest.y,false),
                closest.y,
            );
            self.start_swing(WorkKind::LimbTree(tree_id), target, LIMB_DURATION);
            return true;
        }

        // Whichever is nearer: a boulder for the pick, or a tree.
        if self.mine(control, player, engine, gp) {
            return true;
        }

        // Priority C: Chop a standing tree (never crediting inventory yet!).
        if let Some((node, _)) = Self::nearest_standing_tree(control, gp, TREE_REACH) {
            if !has_axe {
                player.feedback =
                    "Butuh kapak untuk menebang pohon! (Craft 5->6 atau --debug-003)".into();
                return true;
            }
            let [tx,tz] = control.local(node.position()).to_array();
            let target = Vec3::new(tx, control.floor(tx, tz,false), tz);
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
            WorkKind::Mine(node) => self.strike(node, target_pos, turn),
            WorkKind::ChopTree(node) => {
                if control.removed.contains(&node) {
                    self.tree_hits.remove(&node);
                    return None;
                }
                let side = self.side(node, target_pos);
                self.events.push(TimberEvent::SpawnChips {
                    at: target_pos + Vec3::new(side.x, 0., side.y) * 0.3 + Vec3::Y * 0.8,
                    count: 13,
                    toward: side,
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
                let prop = storage::prop(control,node).unwrap_or(terrain::Prop {
                    x: node.x,
                    z: node.z,
                    size: 1.0,
                    rock: false,
                    tint: 0.5,
                });
                let [tx,tz] = control.local(node.position()).to_array();
                let root = Vec3::new(tx, control.floor(tx, tz,false), tz);
                // It goes away from the axe.
                let dir = -side;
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
                let zone = storage::zone(control,node);
                let rest_angle = vegetation::fall_rest_angle(
                    root,
                    dir,
                    4.2 * prop.size,
                    0.18 * prop.size,
                    control,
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
                    body: default(),
                    wood: Vec3::ONE,
                });
                self.events.push(TimberEvent::SpawnFallen { id, prop, root, dir, zone });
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
                    toward: Vec2::ZERO,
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
                self.events.push(TimberEvent::Clear(tree_id));
                if hits < LIMB_HITS {
                    return Some(format!(
                        "Membersihkan ranting ({hits}/{LIMB_HITS}) — Klik Kiri lagi!"
                    ));
                }
                let tree = self.fallen_trees.remove(idx);
                self.stumps.push(Stump{id:tree.id,pos:tree.root,radius:tree.radius,bark:tree.bark_color,dir:tree.dir,entity:tree.stump_entity});
                let dir = tree.dir.normalize_or(Vec2::X);
                let yaw = dir.x.atan2(dir.y);
                let log_len = (tree.height * 0.36).clamp(1.45, 2.15);
                let log_r = tree.radius.clamp(0.13, 0.24);
                let id0 = self.alloc_id();
                let id1 = self.alloc_id();
                let start = tree.radius * 2. + 0.35 + log_len * 0.5;
                let offsets = [start, start + log_len + 0.16];
                for (lid, off) in [id0, id1].into_iter().zip(offsets) {
                    let xz = tree.root.xz() + dir * off;
                    let y = control.floor(xz.x, xz.y,false) + log_r * 0.92;
                    self.logs.push(TimberLog {
                        id: lid,
                        pos: Vec3::new(xz.x, y, xz.y),
                        yaw,
                        length: log_len,
                        radius: log_r,
                        split_hits: 0,
                        entity: None,
                        bark: tree.bark_color,
                        wood: tree.wood,
                    });
                }
                self.events.push(TimberEvent::SpawnLogsFromTree {
                    trunk_entity: tree.trunk_entity,
                    log_ids: [id0, id1],
                });
                Some("Ranting dibersihkan -> 2 Log! (G tarik | Klik Kiri belah jadi papan)".into())
            }
            WorkKind::SplitLog(log_id) => {
                self.events.push(TimberEvent::SpawnChips {
                    at: target_pos + Vec3::Y * 0.24,
                    count: 10,
                    toward: Vec2::ZERO,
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
                    // Shown again with its cleft.
                    self.events.push(TimberEvent::SpawnLogsFromTree {
                        trunk_entity: self.logs[idx].entity.take(),
                        log_ids: [log_id, 0],
                    });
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
                    let y = control.floor(xz.x, xz.y,false) + 0.032;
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

    /// From which side this tree is being cut. The first blow decides.
    fn side(&mut self, node: NodeId, root: Vec3) -> Vec2 {
        if let Some(w) = self.wounds.get(&node) {
            return w.side;
        }
        let hash = |k| terrain::land().hash(node.x, node.z, k) - 0.5;
        let by_chance = Vec2::new(hash(991), hash(992)).normalize_or(Vec2::X);
        let side = self
            .stand
            .map(|p| p - root.xz())
            .filter(|d| (0.05..4.).contains(&d.length()))
            .map_or(by_chance, Vec2::normalize);
        let new = Wound { side, depth: 0, root, entity: None };
        self.wounds.insert(node, new);
        side
    }

    /// Show the cuts in trees nearby, and forget those that are down.
    fn mark_cuts(
        &mut self,
        control: &direct::Control,
        here: Vec2,
        art: &TimberArt,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands,
    ) {
        for (&node, &hits) in &self.tree_hits {
            let at = control.local(node.position());
            let root = Vec3::new(at.x, control.floor(at.x, at.y, false), at.y);
            let near = at.distance_squared(here) < 45_f32.powi(2);
            let wound = self.wounds.entry(node).or_insert_with(|| {
                let a = terrain::land().hash(node.x, node.z, 991) * TAU;
                Wound { side: Vec2::from_angle(a), depth: 0, root, entity: None }
            });
            let same = wound.depth == hits && wound.root.distance_squared(root) < 1e-4;
            if wound.entity.is_some() && (!near || !same)
                && let Some(e) = wound.entity.take()
            {
                commands.entity(e).try_despawn();
            }
            if near && wound.entity.is_none() && let Some(prop) = storage::prop(control, node) {
                (wound.depth, wound.root) = (hits, root);
                let zone = storage::zone(control, node);
                let depth = f32::from(hits) / f32::from(TREE_HITS);
                let mesh = vegetation::felled::wound(prop, root, wound.side, zone, depth);
                wound.entity = Some(commands.spawn((TimberVisual, Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(art.cut_mat.clone()), Transform::from_translation(root), Name::new("AxeCut"))).id());
            }
        }
        let hits = &self.tree_hits;
        self.wounds.retain(|node, wound| {
            let keep = hits.contains_key(node);
            if !keep && let Some(e) = wound.entity {
                commands.entity(e).try_despawn();
            }
            keep
        });
    }

    /// The player is at something that a wheel is shown for.
    pub fn at_work(&self) -> bool {
        self.swing.is_some()
            || self.quarry.pickup.is_some()
            || self.night.as_ref().is_some_and(|n| n.moves())
    }

    /// What could be done here, or is being done.
    pub fn aim(
        &self,
        engine: &SimulationEngine,
        control: &direct::Control,
        player: usize,
        at: GroundPoint,
    ) -> Option<Aim> {
        let above = |p: Vec2, up: f32| Vec3::new(p.x, control.floor(p.x, p.y, false) + up, p.y);
        let p = control.local(at);
        let aim = |at: Vec3, item: ItemKind| Aim {
            at,
            face: Face::Item(item),
            done: 0.,
            press: Press::Click,
            lacks: false,
            drags: false,
        };
        if let Some(v)=control.cave {
            let (id,kind)=v.nearest(engine,at)?;
            let q=control.local(id.position());
            let top=Vec3::new(q.x,control.cavern(v,q.x,q.y).0+1.23,q.y);
            let hits=self.mining_progress(id);
            return Some(Aim{
                done:f32::from(hits)/f32::from(quarry::ROCK_HITS),
                lacks:self.pick_count(engine,player)==0,
                ..aim(top,ItemKind::Ore(kind))
            });
        }
        if let Some(n) = &self.night
            && let Some(aim) = n.aim(control, at, self.swing.is_none())
        {
            return Some(aim);
        }
        // Without any tool on the first night, there is nothing to miss yet.
        let bare = self
            .night
            .as_ref()
            .is_some_and(|n| !n.kit.axe && !n.kit.pick);
        let has_axe = self.has_axe(engine, player);
        if self.dragging.is_some() {
            return Some(Aim {
                face: Face::Sign(Sign::Hand),
                press: Press::Key("G"),
                ..aim(above(p, 2.3), ItemKind::Wood)
            });
        }
        if let Some((k, _)) = self.nearest_plank(p, PLANK_REACH) {
            return Some(aim(self.planks_world[k].pos + Vec3::Y * 0.8, ItemKind::Plank));
        }
        if let Some((k, _)) = self.nearest_log(p, LOG_REACH) {
            let log = &self.logs[k];
            return Some(Aim {
                done: f32::from(log.split_hits) / f32::from(SPLIT_HITS),
                lacks: !has_axe,
                drags: true,
                ..aim(log.pos + Vec3::Y * 1., ItemKind::Axe)
            });
        }
        if let Some((k, _, on)) = self.nearest_fallen(p, FALLEN_REACH, false) {
            let tree = &self.fallen_trees[k];
            return tree.settled.then(|| Aim {
                done: f32::from(tree.limb_hits) / f32::from(LIMB_HITS),
                lacks: !has_axe,
                ..aim(above(on, 2.5), ItemKind::Axe)
            });
        }
        let by_hand = |node: NodeId, at: Vec3, item: ItemKind| {
            let action = &control.action;
            Aim {
                done: if action.target() == Some(node) {
                    action.share()
                } else {
                    0.
                },
                press: Press::Key("E"),
                ..aim(at, item)
            }
        };
        if let Some((node, size)) = self.rock_at(control, at) {
            let top = above(control.local(node.position()), 0.95 * size + 0.75);
            let hits = self.mining_progress(node);
            let hand = self.night.is_none();
            return if hand && control.action.target() == Some(node) {
                Some(by_hand(node, top, ItemKind::Stone))
            } else if self.pick_count(engine, player) > 0 {
                Some(Aim {
                    done: f32::from(hits) / f32::from(quarry::ROCK_HITS),
                    ..aim(top, ItemKind::Pick)
                })
            } else if hand {
                Some(by_hand(node, top, ItemKind::Stone))
            } else {
                (!bare).then(|| Aim {
                    lacks: true,
                    ..aim(top, ItemKind::Pick)
                })
            };
        }
        let (node, _) = Self::nearest_standing_tree(control, at, TREE_REACH)?;
        let top = above(control.local(node.position()), 2.1);
        let hits = self.tree_hits.get(&node).copied().unwrap_or(0);
        if has_axe {
            Some(Aim {
                done: f32::from(hits) / f32::from(TREE_HITS),
                ..aim(top, ItemKind::Axe)
            })
        } else {
            (!bare && !control.water.ecology.sprouted(node)).then(|| Aim {
                lacks: true,
                ..aim(top, ItemKind::Axe)
            })
        }
    }

    pub fn hud_line(&self, engine: &SimulationEngine, player: usize) -> String {
        let axe = if self.has_axe(engine, player) {
            "Siap"
        } else {
            "Tidak ada"
        };
        format!("\nKapak: {axe}   |   Papan (Plank): {}", self.planks)
    }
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
    plank_mesh: Handle<Mesh>,
    chip_mesh: Handle<Mesh>,
    wood_mat: Handle<StandardMaterial>,
    iron_mat: Handle<StandardMaterial>,
    steel_mat: Handle<StandardMaterial>,
    chip_mat: Handle<StandardMaterial>,
    /// The inside of wood, and the bark and leaves of the trees that stand.
    cut_mat: Handle<breeze::Foliage>,
    bark_mat: Handle<breeze::Foliage>,
    leaf_mat: Handle<breeze::Foliage>,
    axe_entity: Option<Entity>,
}

fn ensure_art(
    art: &mut TimberArt,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    foliage: &mut Assets<breeze::Foliage>,
    images: &mut Assets<Image>,
    chunks: Option<&landscape::Chunks>,
) {
    // The very materials of the living trees, as soon as they are there.
    if let Some(c) = chunks {
        for (own, theirs) in [(&mut art.bark_mat, &c.material), (&mut art.leaf_mat, &c.leaves)] {
            if let Some(m) = theirs && own != m {
                *own = m.clone();
            }
        }
    }
    if art.ready {
        return;
    }
    art.axe_handle = meshes.add(build_axe_handle());
    art.axe_head = meshes.add(if terrain::solo(){first_night::axe(false)}else{build_axe_head()});
    art.axe_edge = meshes.add(if terrain::solo(){first_night::axe(true)}else{build_axe_edge()});
    art.plank_mesh = meshes.add(grain::plank());
    art.chip_mesh = meshes.add(build_chip());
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
    if terrain::solo(){
        art.iron_mat = materials.add(StandardMaterial{perceptual_roughness:0.86,reflectance:0.25,..default()});
        art.steel_mat = art.iron_mat.clone();
    }
    art.chip_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.63, 0.42),
        perceptual_roughness: 0.9,
        cull_mode: None,
        ..default()
    });
    art.cut_mat = foliage.add(breeze::Foliage { base: grain::material(images), extension: default() });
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

/// A sliver as the axe throws it: thick where it was cut, torn at the end.
fn build_chip() -> Mesh {
    let mut b = landscape::Batch::default();
    let top = [Vec3::new(-0.045, 0.004, -0.017), Vec3::new(-0.030, 0.011, 0.018), Vec3::new(0.052, 0.002, 0.007), Vec3::new(0.030, 0.007, -0.014)];
    let low = top.map(|p| p * Vec3::new(0.86, 0., 0.8) - Vec3::Y * 0.006);
    let mut tri = |p: [Vec3; 3], tint: f32| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        for p in p {
            b.vertex(p, n, Vec3::splat(tint));
        }
    };
    tri([top[0], top[1], top[2]], 1.);
    tri([top[0], top[2], top[3]], 0.93);
    tri([low[0], low[2], low[1]], 0.75);
    tri([low[0], low[3], low[2]], 0.75);
    for k in 0..4 {
        let m = (k + 1) % 4;
        tri([top[k], low[k], top[m]], 0.82);
        tri([top[m], low[k], low[m]], 0.82);
    }
    b.mesh()
}

/// Main Bevy Update system for swing progression, falling trees, log dragging,
/// wood chips, procedural SFX, and right-hand 3D axe sync.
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
    (mut commands, mut meshes, mut materials, mut foliage, mut images, chunks): (
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<breeze::Foliage>>,
        ResMut<Assets<Image>>,
        Option<Res<landscape::Chunks>>,
    ),
    roots: Query<(&ResidentVisual, &figure::Pose)>,
    mut transforms: Query<&mut Transform, Without<WoodChip>>,
    mut vis: Query<&mut Visibility>,
    mut chips: Query<(Entity, &mut WoodChip, &mut Transform), Without<AxeRoot>>,
) {
    ensure_art(&mut art, &mut meshes, &mut materials, &mut foliage, &mut images, chunks.as_deref());
    let dt = time.delta_secs().min(0.1);

    if let Some(s)=session.as_ref().and_then(|s|s.0.world().spatial_state(&direct::actor(player.index))){
        timber.stream_wood(&control,s.position(),&mut commands);
    }
    // 0. Advance active click-swing timer & resolve whoosh / impact.
    if let Some(msg) = timber.advance_swing(dt, &mut control) {
        player.feedback = msg;
    }

    let here = session.as_ref().and_then(|s| s.0.world().spatial_state(&direct::actor(player.index)))
        .map_or(Vec2::ZERO, |s| control.local(s.position()));
    timber.mark_cuts(&control, here, &art, &mut meshes, &mut commands);
    for stump in &mut timber.stumps {
        if stump.entity.is_none() {
            let at = control.point(stump.pos);
            let node = NodeId { seed: terrain::land().0, source: Source::Tree, x: at.x, z: at.z };
            let prop = storage::prop(&control, node).unwrap_or(terrain::Prop {
                x: node.x, z: node.z, size: 1., rock: false, tint: 0.5,
            });
            let zone = storage::zone(&control, node);
            let tree = vegetation::felled::fell(prop, stump.pos, stump.dir.normalize_or(Vec2::X), zone, &control, 1);
            stump.entity = Some(spawn_stump(&mut commands, &mut meshes, &art, stump.pos, tree.stump, tree.stump_cut));
        }
    }
    // 1. Drain queued spawn/despawn/audio events.
    let events = std::mem::take(&mut timber.events);
    let mut chip_count = chips.iter().count();
    for ev in events {
        match ev {
            TimberEvent::SpawnFallen { id, prop, root, dir, zone } => {
                let Some(ft) = timber.fallen_trees.iter_mut().find(|t| t.id == id) else {
                    continue;
                };
                let tree = vegetation::felled::fell(prop, root, dir, zone, &control, usize::from(LIMB_HITS));
                ft.stump_entity = Some(spawn_stump(&mut commands, &mut meshes, &art, root, tree.stump, tree.stump_cut));
                (ft.height, ft.radius, ft.bark_color, ft.wood) = (tree.height, tree.radius, tree.bark, tree.wood);
                // The foot comes to lie just in front of the stump.
                let foot = root.xz() + dir * (tree.radius * 1.7 + 0.26);
                let soil = Vec3::new(foot.x, control.floor(foot.x, foot.y, false), foot.y);
                let long = tree.height - tree.hinge.y;
                ft.rest_angle = vegetation::fall_rest_angle(soil, dir, long, tree.radius, &control);
                let body = &mut ft.body;
                *body = default();
                body.hinge = root + tree.hinge;
                body.land = soil + Vec3::Y * tree.radius * 0.62;
                body.ground = topple::ground(soil, dir, long, |p| control.floor(p.x, p.y, false));
                let share = if ft.settled { 1. } else { ft.fall_age / ft.fall_duration };
                body.resume(share, ft.rest_angle);
                body.leaf = tree.leaf.map(|m| meshes.add(m));
                // Its own copies, because only this tree bends.
                body.skins = [(&art.bark_mat, false), (&art.bark_mat, true), (&art.leaf_mat, true)]
                    .map(|(m, lies)| {
                        let mut skin = foliage.get(m).cloned().unwrap_or_default();
                        if lies {
                            skin.extension.ground = body.ground;
                        }
                        skin.extension.sag = body.sag(dir, ft.height);
                        foliage.add(skin)
                    })
                    .into();
                let (at, lean) = body.place();
                let turn = Quat::from_axis_angle(Vec3::Y.cross(Vec3::new(dir.x, 0., dir.y)).normalize_or(Vec3::Z), lean);
                let part = |name: &'static str| (TimberVisual, Transform::default(), Name::new(name));
                let trunk = commands
                    .spawn((TimberVisual, Mesh3d(meshes.add(tree.trunk)), MeshMaterial3d(body.skins[0].clone()),
                        Transform::from_translation(at).with_rotation(turn), Name::new("FallenTreeTrunk")))
                    .with_child((part("Cut end"), Mesh3d(meshes.add(tree.trunk_cut)), MeshMaterial3d(art.cut_mat.clone())))
                    .id();
                for bough in tree.boughs.into_iter().skip(usize::from(ft.limb_hits)) {
                    let mut e = commands.spawn((part("Bough"), ChildOf(trunk), Mesh3d(meshes.add(bough.wood)),
                        MeshMaterial3d(body.skins[1].clone())));
                    if let Some(leaves) = bough.leaves {
                        e.with_child((part("Bough leaves"), Mesh3d(meshes.add(leaves)), MeshMaterial3d(body.skins[2].clone())));
                    }
                    body.boughs.push(e.id());
                }
                ft.trunk_entity = Some(trunk);
            }
            TimberEvent::Clear(id) => {
                if let Some(ft) = timber.fallen_trees.iter_mut().find(|t| t.id == id)
                    && !ft.body.boughs.is_empty()
                {
                    commands.entity(ft.body.boughs.remove(0)).try_despawn();
                    shed(&mut commands, ft, 16, &mut chip_count);
                }
            }
            TimberEvent::SpawnLogsFromTree { trunk_entity, log_ids } => {
                if let Some(t) = trunk_entity {
                    commands.entity(t).try_despawn();
                }
                for lid in log_ids {
                    if let Some(log) = timber.logs.iter_mut().find(|l| l.id == lid) {
                        // Older saves do not know what it was.
                        let bark = if log.bark == Vec3::ZERO { Vec3::new(0.2, 0.12, 0.07) } else { log.bark };
                        let wood = if log.wood == Vec3::ZERO { Vec3::ONE } else { log.wood };
                        let grey = bark.lerp(Vec3::splat(bark.dot(Vec3::new(0.3, 0.59, 0.11))), 0.34);
                        let [skin, ends] = grain::log(log.radius, log.length, grey * 1.05, wood, log.id, log.split_hits > 0);
                        let e = commands
                            .spawn((TimberVisual, Mesh3d(meshes.add(skin)), MeshMaterial3d(art.bark_mat.clone()),
                                Transform::from_translation(log.pos).with_rotation(Quat::from_rotation_y(log.yaw)),
                                Name::new("TimberLog")))
                            .with_child((TimberVisual, Mesh3d(meshes.add(ends)), MeshMaterial3d(art.cut_mat.clone()),
                                Transform::default(), Name::new("Cut end")))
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
                                MeshMaterial3d(art.cut_mat.clone()),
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
            TimberEvent::SpawnChips { at, count, toward } => {
                for i in 0..count {
                    if chip_count >= MAX_CHIPS {
                        break;
                    }
                    chip_count += 1;
                    let rand = |k: i32| terrain::land().hash(i as i32 * 7 + k, (at.x * 31.) as i32, 9600);
                    let round = i as f32 / count as f32 * TAU;
                    let a = if toward == Vec2::ZERO { round } else { toward.to_angle() + 2.1 * (rand(0) - 0.5) };
                    let speed = 0.7 + 2.0 * rand(1);
                    commands.spawn((
                        TimberVisual,
                        WoodChip { vel: Vec3::new(a.cos() * speed, 1.1 + 2.3 * rand(2), a.sin() * speed), ..default() },
                        Mesh3d(art.chip_mesh.clone()),
                        MeshMaterial3d(art.chip_mat.clone()),
                        Transform::from_translation(at)
                            .with_rotation(Quat::from_euler(EulerRot::YXZ, 6. * rand(3), 6. * rand(4), 0.))
                            .with_scale(Vec3::splat(0.5 + 1.1 * rand(5))),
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

    // 2. Trees on their way down.
    for ft in &mut timber.fallen_trees {
        if ft.body.quiet() || ft.trunk_entity.is_none() {
            continue;
        }
        let moment = ft.body.step(dt, ft.height, ft.rest_angle);
        ft.fall_age = ft.body.share(ft.rest_angle) * ft.fall_duration;
        let (at, lean) = ft.body.place();
        if let Some(e) = ft.trunk_entity
            && let Ok(mut tr) = transforms.get_mut(e)
        {
            tr.translation = at;
            tr.rotation = Quat::from_axis_angle(ft.axis(), lean);
        }
        for (k, skin) in ft.body.skins.iter().enumerate() {
            if let Some(m) = foliage.get_mut(skin) {
                m.extension.sag = ft.body.sag(ft.dir, ft.height);
                // Leaves on the ground still stir a little.
                m.extension.sag.w *= if k == 2 { 0.9 } else { 1. };
            }
        }
        let big = (ft.height / 9.).clamp(0.45, 1.);
        let play = |sfx, gain, pitch| {
            if let Some(snd) = sound.as_deref() {
                snd.trigger_timber(sfx, 1, gain, 0.0, pitch);
            }
        };
        if moment.tore {
            play(TimberSfx::LimbSnap, 0.9, 0.84);
        }
        if moment.landed {
            play(TimberSfx::TreeThud, 0.6 + 0.38 * big, 1.12 - 0.26 * big);
            shed(&mut commands, ft, 34, &mut chip_count);
        }
        if ft.body.lies() {
            ft.settled = true;
            ft.fall_age = ft.fall_duration;
        }
    }

    // 3. Chips fly and stay a while where they land; leaves sail down.
    for (e, mut chip, mut tr) in &mut chips {
        chip.age += dt;
        if chip.age >= LITTER {
            commands.entity(e).despawn();
            continue;
        }
        if chip.age > LITTER - 0.5 {
            tr.scale *= 0.001_f32.powf(dt * 0.6);
        }
        if chip.rests {
            continue;
        }
        if chip.sails {
            let flutter = (chip.age * 5.3 + tr.translation.x * 7.).sin();
            let air = breeze::velocity(tr.translation.xz(), time.elapsed_secs()) * 0.35;
            let want = Vec3::new(air.x + 0.5 * flutter, -0.85 + 0.35 * flutter, air.y - 0.4 * flutter);
            let vel = chip.vel.lerp(want, 1. - (-dt * 3.2).exp());
            chip.vel = vel;
            tr.rotation *= Quat::from_rotation_y(1.7 * dt) * Quat::from_rotation_x(2.6 * flutter * dt);
        } else {
            chip.vel.y -= 9.81 * dt;
            tr.rotation *= Quat::from_rotation_x(7.5 * dt) * Quat::from_rotation_z(5.2 * dt);
        }
        tr.translation += chip.vel * dt;
        if chip.vel.y < 0. {
            let soil = control.floor(tr.translation.x, tr.translation.z, false) + 0.012;
            if tr.translation.y < soil {
                tr.translation.y = soil;
                if chip.vel.y < -1.6 && !chip.sails {
                    chip.vel *= Vec3::new(0.45, -0.28, 0.45);
                } else {
                    chip.rests = true;
                    let (yaw, ..) = tr.rotation.to_euler(EulerRot::YXZ);
                    tr.rotation = Quat::from_rotation_y(yaw);
                }
            }
        }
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
            let [x,z]=control.local(p).to_array();
            Vec3::new(x, control.floor(x, z,false), z)
        })
    });
    let drags = timber.dragging.is_some();
    if control.drags != drags {
        control.drags = drags;
    }
    if let Some(mut drag) = timber.dragging {
        drag.age += dt;
        timber.dragging = Some(drag);
        if let Some(p_at) = player_pos
            && let Some(log) = timber.logs.iter_mut().find(|l| l.id == drag.log_id)
        {
            drag_log(log, p_at.xz(), |x,z|control.floor(x,z,false));
            if let Some(e) = log.entity
                && let Ok(mut tr) = transforms.get_mut(e)
            {
                let d = log.dir();
                let front = log.pos.xz() + d * (log.length * 0.5);
                let back = log.pos.xz() - d * (log.length * 0.5);
                let hf = control.floor(front.x, front.y,false);
                let hb = control.floor(back.x, back.y,false);
                let pitch = (hb - hf).atan2(log.length.max(0.1));
                tr.translation = log.pos;
                tr.rotation = Quat::from_rotation_y(log.yaw) * Quat::from_rotation_x(pitch);
            }
        }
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
        && !timber.picks()
        && !timber.laid_by
        && !matches!(timber.active_act(), Some((Act::Gather, ..)))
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

}

fn spawn_stump(commands: &mut Commands, meshes: &mut Assets<Mesh>, art: &TimberArt, at: Vec3, bark: Mesh, cut: Mesh) -> Entity {
    commands
        .spawn((TimberVisual, Mesh3d(meshes.add(bark)), MeshMaterial3d(art.bark_mat.clone()),
            Transform::from_translation(at), Name::new("TreeStump")))
        .with_child((TimberVisual, Mesh3d(meshes.add(cut)), MeshMaterial3d(art.cut_mat.clone()),
            Transform::default(), Name::new("Stump wood")))
        .id()
}

/// Leaves that come off the crown of a tree on the ground.
fn shed(commands: &mut Commands, ft: &FallenTree, count: usize, so_far: &mut usize) {
    let (Some(leaf), Some(skin)) = (&ft.body.leaf, ft.body.skins.last()) else {
        return;
    };
    let count = count.min(MAX_CHIPS.saturating_sub(*so_far));
    *so_far += count;
    for i in 0..count {
        let rand = |k: i32| terrain::land().hash(i as i32 * 11 + k, (ft.root.x * 17.) as i32, 9700);
        let along = ft.height * (0.35 + 0.6 * rand(0));
        let across = ft.height * 0.34 * (rand(1) - 0.5);
        let p = ft.body.land.xz() + ft.dir * along + ft.dir.perp() * across;
        let at = Vec3::new(p.x, ft.body.land.y + 0.5 + 1.9 * rand(2), p.y);
        let away = ft.dir.perp() * (rand(3) - 0.5) * 3.;
        commands.spawn((
            TimberVisual,
            WoodChip {
                vel: Vec3::new(away.x, 1.2 + 1.6 * rand(4), away.y),
                age: 1.5 * rand(5),
                sails: true,
                rests: false,
            },
            Mesh3d(leaf.clone()),
            MeshMaterial3d(skin.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(TAU * rand(6)))
                .with_scale(Vec3::splat(0.8 + 0.7 * rand(7))),
            bevy::pbr::NotShadowCaster,
        ));
    }
}

/// Pulls a heavy log smoothly along the ground behind `player_xz` using
/// realistic trailer kinematics.
#[cfg(test)]
pub fn update_dragged_log(log: &mut TimberLog, player_xz: Vec2, earth: &terrain::Earth) {
    drag_log(log,player_xz,|x,z|earth.height(x,z));
}
fn drag_log(log:&mut TimberLog,player_xz:Vec2,height:impl Fn(f32,f32)->f32) {
    let to_player = player_xz - log.pos.xz();
    let dist = to_player.length();
    let desired = DRAG_TRAIL + log.length * 0.42;
    if dist > desired + 0.01 {
        let dir = to_player / dist;
        log.yaw = dir.x.atan2(dir.y);
        let new_xz = player_xz - dir * desired;
        let y = height(new_xz.x, new_xz.y) + log.radius * 0.92;
        log.pos = Vec3::new(new_xz.x, y, new_xz.y);
    } else if dist > 0.05 {
        let dir = to_player / dist;
        let target_yaw = dir.x.atan2(dir.y);
        let diff = (target_yaw - log.yaw + std::f32::consts::PI).rem_euclid(TAU)
            - std::f32::consts::PI;
        log.yaw += diff * 0.14;
        log.pos.y = height(log.pos.x, log.pos.z) + log.radius * 0.92;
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
            build_chip(),
            grain::plank(),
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

    #[test]
    fn segment_distance_clamps_behind_root_to_root_end() {
        let fallen = FallenTree {
            id: 1,
            root: Vec3::new(10.0, 0.0, 4.0),
            dir: Vec2::X,
            height: 6.0,
            radius: 0.25,
            bark_color: Vec3::splat(0.5),
            limb_hits: 0,
            fall_age: 1.0,
            fall_duration: 1.0,
            rest_angle: 1.5,
            settled: true,
            stump_entity: None,
            trunk_entity: None,
            body: default(),
            wood: Vec3::ONE,
        };
        let behind = Vec2::new(8.5, 4.0);
        let (dist, closest) = fallen.segment_distance(behind);
        assert!((closest - fallen.root.xz()).length() < 1e-4, "got {closest:?}");
        assert!((dist - 1.5).abs() < 1e-4, "got {dist}");
    }
}
