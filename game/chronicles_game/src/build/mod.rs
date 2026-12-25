//! Village Procedural Architectural Building System (Stage 37).
//!
//! Workflow:
//! 1. Press `B` in direct play to open the Sims-like **Blue Paper** drafting mode
//!    with a live 3D blueprint hologram on the terrain.
//! 2. Sketch rooms, walls, doorways, windows, interior furniture, and exterior
//!    details manually — or let the **AI Architect** compose/adapt the blueprint
//!    automatically for any of the 10 real-world `Era`s and 6 `CultureKey`s
//!    (with optional local LLM consultation).
//! 3. Press `Enter` or click **Bangun Sekarang**: the building animates through
//!    5 era-adapted construction phases (site stakes & foundation -> framing &
//!    scaffolding -> walls & openings -> roof & chimney -> interior/exterior
//!    finishing) before becoming complete.
//! 4. Completed buildings open their doorways in `WalkArea` so both the player
//!    and NPCs can walk inside; the roof automatically cuts away while inside.
//!
//! Performance discipline:
//! - One shared opaque `StandardMaterial` and one shared ghost material.
//! - Zero per-frame mesh rebuilds once a building completes; active construction
//!   quantizes mesh updates to 12 Hz.
//! - `WalkArea` rebuilds only when a site starts or completes.
//! - Distance-culled shadowless interior lights.

use super::*;
use bevy::render::view::RenderLayers;
use chronicles_build::{
    Blueprint, BuildingId, BuildingRecord, ConstructionPhase, Facing, Fixture, FixtureKind,
    HousePreset, RoomKind, VillageLedger, WallEdge, WallKind, adapt_to_era_culture,
    apply_proposal, generate_house, style_for,
};
use chronicles_mind::culture::{CULTURES, CultureKey};
use chronicles_mind::era::Era;
use std::collections::BTreeMap;

mod ai;
pub(super) mod mesh;
mod ui;
#[cfg(test)]
mod tests;

/// Shared materials reused by every procedural building (maximizes GPU batching).
#[derive(Resource)]
struct Materials {
    solid: Handle<StandardMaterial>,
    ghost_ok: Handle<StandardMaterial>,
    ghost_bad: Handle<StandardMaterial>,
}

/// Persistent + runtime village building registry.
#[derive(Resource, Default)]
pub(super) struct Village {
    pub ledger: VillageLedger,
    /// Signals `direct::Control` to rebuild `WalkArea` on the next sync.
    pub area_dirty: bool,
    /// Runtime mesh entities per building ID (transient presentation only).
    visuals: BTreeMap<BuildingId, VisualSlot>,
    /// Forces all cached building entities to respawn (e.g. after world seed reset).
    pub visuals_dirty: bool,
    /// Building currently housing the player (triggers Sims-style roof cutaway).
    pub player_inside: Option<BuildingId>,
}

struct VisualSlot {
    root: Entity,
    roof: Entity,
    light: Entity,
    shell_mesh: Handle<Mesh>,
    roof_mesh: Handle<Mesh>,
    /// Last quantized progress (`0..=120`) rendered into `shell_mesh`/`roof_mesh`.
    last_quant: u16,
    base_y: f32,
}

impl Village {
    /// Resolve a building's terrain anchor height, ignoring stale cached visuals
    /// while `visuals_dirty` is set after a world reset or save load.
    fn base_y_for(&self, id: BuildingId, bp: &Blueprint, control: &direct::Control) -> f32 {
        if !self.visuals_dirty
            && let Some(v) = self.visuals.get(&id)
        {
            return v.base_y;
        }
        anchor_ground_y(bp, control)
    }

    /// Compute cached world-metre floor AABBs for every completed building's
    /// exact painted cells so `Control::ground_y` smoothly steps player & NPC
    /// feet onto interior floors without elevating empty outdoor yard notches.
    pub fn floor_boxes(&self, control: &direct::Control) -> Vec<([f32; 4], f32)> {
        let mut out = Vec::new();
        for rec in self.ledger.buildings.values() {
            if !rec.is_complete() || rec.blueprint.cells.is_empty() {
                continue;
            }
            let base = self.base_y_for(rec.blueprint.id, &rec.blueprint, control);
            let style = style_for(rec.blueprint.era, rec.blueprint.culture);
            let fy = base + style.floor_height;
            let ox = scene_units(rec.blueprint.origin.x);
            let oz = scene_units(rec.blueprint.origin.z);

            // Group painted cells by row `gz` and sort column indices `gx`.
            let mut rows: BTreeMap<i8, Vec<i8>> = BTreeMap::new();
            for &(gx, gz) in rec.blueprint.cells.keys() {
                rows.entry(gz).or_default().push(gx);
            }
            // Merge contiguous horizontal runs per row, then merge identical spans vertically.
            let mut active: BTreeMap<(i8, i8), (i8, i8)> = BTreeMap::new();
            for (gz, mut xs) in rows {
                xs.sort_unstable();
                let mut runs = Vec::new();
                let mut start = xs[0];
                let mut end = xs[0] + 1;
                for &x in &xs[1..] {
                    if x == end {
                        end += 1;
                    } else {
                        runs.push((start, end));
                        start = x;
                        end = x + 1;
                    }
                }
                runs.push((start, end));

                let mut next_active: BTreeMap<(i8, i8), (i8, i8)> = BTreeMap::new();
                for span in runs {
                    if let Some((z0, _)) = active.remove(&span) {
                        next_active.insert(span, (z0, gz + 1));
                    } else {
                        next_active.insert(span, (gz, gz + 1));
                    }
                }
                for ((x0, x1), (z0, z1)) in active {
                    out.push((
                        [
                            ox + f32::from(x0),
                            oz + f32::from(z0),
                            ox + f32::from(x1),
                            oz + f32::from(z1),
                        ],
                        fy,
                    ));
                }
                active = next_active;
            }
            for ((x0, x1), (z0, z1)) in active {
                out.push((
                    [
                        ox + f32::from(x0),
                        oz + f32::from(z0),
                        ox + f32::from(x1),
                        oz + f32::from(z1),
                    ],
                    fy,
                ));
            }
        }
        out
    }

    /// Interior vertical bounds `(floor_y, ceil_y)` in world metres while the
    /// player is inside a completed building.
    pub fn interior_bounds(&self, control: &direct::Control) -> Option<(f32, f32)> {
        let id = self.player_inside?;
        let rec = self.ledger.buildings.get(&id)?;
        let base = self.base_y_for(id, &rec.blueprint, control);
        let style = style_for(rec.blueprint.era, rec.blueprint.culture);
        let floor_y = base + style.floor_height;
        let ceil_y = floor_y + style.wall_height;
        Some((floor_y, ceil_y))
    }

    /// Wall collision boxes in world metres for `cinema.rs` camera collision.
    pub fn camera_walls(&self) -> Vec<([f32; 2], f32, [f32; 3])> {
        if self.ledger.is_empty() || self.visuals_dirty {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (&id, rec) in &self.ledger.buildings {
            if !rec.is_complete() {
                continue;
            }
            let base = self.visuals.get(&id).map_or(0.0, |v| v.base_y);
            let style = style_for(rec.blueprint.era, rec.blueprint.culture);
            for (xz, half) in rec.blueprint.wall_boxes_metres(style.wall_height) {
                out.push((xz, base + style.floor_height, half));
            }
        }
        out
    }

    /// Replace the ledger on save load and clear stale runtime visual entities.
    pub fn replace_ledger(&mut self, ledger: VillageLedger) {
        self.ledger = ledger;
        self.area_dirty = true;
        self.visuals_dirty = true;
        self.player_inside = None;
        // Existing visual entities will be reconciled by `sync_visuals`.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum BuildTool {
    #[default]
    Room,
    Wall,
    Interior,
    Exterior,
    Erase,
}

impl BuildTool {
    pub fn label_id(self) -> &'static str {
        match self {
            BuildTool::Room => "Ruang",
            BuildTool::Wall => "Pintu/Jendela",
            BuildTool::Interior => "Interior",
            BuildTool::Exterior => "Eksterior",
            BuildTool::Erase => "Hapus",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BuildAction {
    PrevEra,
    NextEra,
    PrevCulture,
    NextCulture,
    CycleRoof,
    NextPreset,
    AiAdapt,
    AiGenerate,
    AiLlm,
    SelectTool(BuildTool),
    PrevItem,
    NextItem,
    ClearAll,
    StartBuild,
    Close,
}

/// Interactive Blueprint ("Blue Paper") editor state.
#[derive(Resource)]
pub(super) struct Planner {
    pub open: bool,
    pub draft: Blueprint,
    pub tool: BuildTool,
    pub room_idx: usize,
    pub interior_idx: usize,
    pub exterior_idx: usize,
    pub preset: HousePreset,
    pub facing: Facing,
    pub status: String,
    pub ui_dirty: bool,
    pub ghost_dirty: bool,
    pub start_requested: bool,
    pending_llm: Option<ai::PendingConsult>,
    seed_counter: u64,
}

impl Default for Planner {
    fn default() -> Self {
        let draft = generate_house(
            profile::SEED ^ 0xB01D,
            Era::Medieval,
            CultureKey::RiverCurrent,
            GroundPoint { x: 40, z: -80 },
            HousePreset::Cottage,
        );
        Self {
            open: false,
            draft,
            tool: BuildTool::Room,
            room_idx: 0,
            interior_idx: 0,
            exterior_idx: 0,
            preset: HousePreset::Cottage,
            facing: Facing::South,
            status: "Siap dirancang atau disusun AI".into(),
            ui_dirty: true,
            ghost_dirty: true,
            start_requested: false,
            pending_llm: None,
            seed_counter: 1,
        }
    }
}

impl Planner {
    pub fn active_item_label(&self) -> &'static str {
        match self.tool {
            BuildTool::Room => RoomKind::ALL[self.room_idx % RoomKind::ALL.len()].label_id(),
            BuildTool::Wall => "Klik kotak: ubah dinding tepi",
            BuildTool::Interior => {
                FixtureKind::INTERIOR[self.interior_idx % FixtureKind::INTERIOR.len()].label_id()
            }
            BuildTool::Exterior => {
                FixtureKind::EXTERIOR[self.exterior_idx % FixtureKind::EXTERIOR.len()].label_id()
            }
            BuildTool::Erase => "Hapus lantai / perabot",
        }
    }

    fn next_seed(&mut self) -> u64 {
        self.seed_counter = self.seed_counter.wrapping_add(1);
        profile::SEED ^ (self.seed_counter.wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }

    pub(super) fn apply_action(&mut self, action: BuildAction, _village: &mut Village) {
        match action {
            BuildAction::PrevEra => {
                let i = (usize::from(self.draft.era.index()) + Era::ALL.len() - 1) % Era::ALL.len();
                self.draft.era = Era::ALL[i];
                adapt_to_era_culture(&mut self.draft);
                self.status = format!("Zaman diubah ke {}", self.draft.era.name().get(chronicles_mind::lang::Lang::Id));
            }
            BuildAction::NextEra => {
                let i = (usize::from(self.draft.era.index()) + 1) % Era::ALL.len();
                self.draft.era = Era::ALL[i];
                adapt_to_era_culture(&mut self.draft);
                self.status = format!("Zaman diubah ke {}", self.draft.era.name().get(chronicles_mind::lang::Lang::Id));
            }
            BuildAction::PrevCulture => {
                let cur = CULTURES.iter().position(|c| c.key == self.draft.culture).unwrap_or(0);
                let next = (cur + CULTURES.len() - 1) % CULTURES.len();
                self.draft.culture = CULTURES[next].key;
                adapt_to_era_culture(&mut self.draft);
                self.status = format!("Budaya diubah ke {}", CULTURES[next].name.get(chronicles_mind::lang::Lang::Id));
            }
            BuildAction::NextCulture => {
                let cur = CULTURES.iter().position(|c| c.key == self.draft.culture).unwrap_or(0);
                let next = (cur + 1) % CULTURES.len();
                self.draft.culture = CULTURES[next].key;
                adapt_to_era_culture(&mut self.draft);
                self.status = format!("Budaya diubah ke {}", CULTURES[next].name.get(chronicles_mind::lang::Lang::Id));
            }
            BuildAction::CycleRoof => {
                self.draft.roof = self.draft.roof.next();
                adapt_to_era_culture(&mut self.draft);
                self.status = format!("Atap: {}", self.draft.roof.label_id());
            }
            BuildAction::NextPreset => {
                self.preset = self.preset.next();
                let seed = self.next_seed();
                self.draft = generate_house(
                    seed,
                    self.draft.era,
                    self.draft.culture,
                    self.draft.origin,
                    self.preset,
                );
                self.status = format!("Preset: {}", self.preset.label_id());
            }
            BuildAction::AiAdapt => {
                adapt_to_era_culture(&mut self.draft);
                self.status = "AI Arsitek menyusun pintu, jendela, atap & interior sesuai era!".into();
            }
            BuildAction::AiGenerate => {
                let seed = self.next_seed();
                self.draft = generate_house(
                    seed,
                    self.draft.era,
                    self.draft.culture,
                    self.draft.origin,
                    self.preset,
                );
                self.status = format!("AI merancang denah baru: {}", self.draft.name);
            }
            BuildAction::AiLlm => {
                let seed = self.next_seed();
                self.pending_llm = Some(ai::PendingConsult::spawn(
                    self.draft.era,
                    self.draft.culture,
                    seed,
                ));
                self.status = "Menghubungi LLM lokal untuk gagasan arsitektur...".into();
            }
            BuildAction::SelectTool(t) => {
                self.tool = t;
            }
            BuildAction::PrevItem => match self.tool {
                BuildTool::Room => {
                    self.room_idx = (self.room_idx + RoomKind::ALL.len() - 1) % RoomKind::ALL.len();
                }
                BuildTool::Interior => {
                    self.interior_idx =
                        (self.interior_idx + FixtureKind::INTERIOR.len() - 1) % FixtureKind::INTERIOR.len();
                }
                BuildTool::Exterior => {
                    self.exterior_idx =
                        (self.exterior_idx + FixtureKind::EXTERIOR.len() - 1) % FixtureKind::EXTERIOR.len();
                }
                _ => {}
            },
            BuildAction::NextItem => match self.tool {
                BuildTool::Room => self.room_idx = (self.room_idx + 1) % RoomKind::ALL.len(),
                BuildTool::Interior => {
                    self.interior_idx = (self.interior_idx + 1) % FixtureKind::INTERIOR.len();
                }
                BuildTool::Exterior => {
                    self.exterior_idx = (self.exterior_idx + 1) % FixtureKind::EXTERIOR.len();
                }
                _ => {}
            },
            BuildAction::ClearAll => {
                self.draft.cells.clear();
                self.draft.walls.clear();
                self.draft.fixtures.clear();
                self.draft.design_notes.clear();
                self.status = "Denah dikosongkan. Gambar ruang atau klik Desain AI Baru.".into();
            }
            BuildAction::StartBuild => {
                self.start_requested = true;
            }
            BuildAction::Close => {
                self.open = false;
            }
        }
        self.ui_dirty = true;
        self.ghost_dirty = true;
    }
}

pub(super) fn cell_click(planner: &mut Planner, x: i8, z: i8) {
    match planner.tool {
        BuildTool::Room => {
            let room = RoomKind::ALL[planner.room_idx % RoomKind::ALL.len()];
            planner.draft.paint_cell(x, z, room);
            planner.status = format!("Lantai {} ditambah di ({x},{z})", room.label_id());
        }
        BuildTool::Interior => {
            let kind = FixtureKind::INTERIOR[planner.interior_idx % FixtureKind::INTERIOR.len()];
            if planner.draft.cells.get(&(x, z)).is_some_and(|r| r.is_indoor()) {
                planner.draft.fixtures.retain(|f| f.cell != (x, z) || f.kind.is_exterior());
                planner.draft.fixtures.push(Fixture {
                    kind,
                    cell: (x, z),
                    facing: planner.facing,
                });
                planner.status = format!("{} ditaruh di ({x},{z})", kind.label_id());
            } else {
                planner.status = "Perabot interior harus ditaruh di atas ruang dalam!".into();
            }
        }
        BuildTool::Exterior => {
            let kind = FixtureKind::EXTERIOR[planner.exterior_idx % FixtureKind::EXTERIOR.len()];
            planner.draft.fixtures.retain(|f| f.cell != (x, z) || !f.kind.is_exterior());
            planner.draft.fixtures.push(Fixture {
                kind,
                cell: (x, z),
                facing: planner.facing,
            });
            planner.status = format!("Eksterior {} ditaruh di ({x},{z})", kind.label_id());
        }
        BuildTool::Erase => {
            let before = planner.draft.fixtures.len();
            planner.draft.fixtures.retain(|f| f.cell != (x, z));
            if planner.draft.fixtures.len() == before {
                planner.draft.erase_cell(x, z);
            }
            planner.status = format!("Kotak ({x},{z}) dibersihkan");
        }
        BuildTool::Wall => {}
    }
    planner.ui_dirty = true;
    planner.ghost_dirty = true;
}

pub(super) fn edge_click(planner: &mut Planner, x: i8, z: i8) {
    // Cycle the first wall touching `(x, z)` (preferring South, then East, North, West).
    let candidates = [
        WallEdge::south(x, z),
        WallEdge::east(x, z),
        WallEdge::north(x, z),
        WallEdge::west(x, z),
    ];
    let target = candidates
        .into_iter()
        .find(|e| planner.draft.walls.contains_key(e))
        .unwrap_or(WallEdge::south(x, z));
    let next = match planner.draft.walls.get(&target).copied() {
        None => Some(WallKind::Solid),
        Some(k) => k.cycle(),
    };
    match next {
        Some(k) => {
            planner.draft.walls.insert(target, k);
            planner.status = format!("Dinding diubah menjadi {k:?}");
        }
        None => {
            planner.draft.walls.remove(&target);
            planner.status = "Bukaaan dinding dilepas".into();
        }
    }
    planner.ui_dirty = true;
    planner.ghost_dirty = true;
}

#[derive(Component)]
pub(super) struct GhostVisual;

/// Run condition mirroring `studio::closed`: ordinary movement pauses while Blueprint Mode is open.
pub(super) fn closed(planner: Option<Res<Planner>>) -> bool {
    planner.is_none_or(|p| !p.open)
}

pub(super) struct VillageBuild;

impl Plugin for VillageBuild {
    fn build(&self, app: &mut App) {
        app.init_resource::<Village>()
            .init_resource::<Planner>()
            .add_systems(
                Startup,
                (
                    setup_materials.run_if(
                        resource_exists::<Assets<Mesh>>
                            .and(resource_exists::<Assets<StandardMaterial>>),
                    ),
                    ui::spawn,
                ),
            )
            .add_systems(
                Update,
                (
                    toggle_and_input,
                    ui::interact,
                    poll_llm,
                    try_commit_build,
                    sync_visuals.run_if(resource_exists::<Assets<Mesh>>),
                    advance_construction,
                    sync_ghost.run_if(resource_exists::<Assets<Mesh>>),
                    update_roof_cutaway,
                    ui::draw,
                )
                    .chain()
                    .run_if(resource_exists::<direct::Control>),
            );
    }
}

fn setup_materials(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let solid = materials.add(StandardMaterial {
        perceptual_roughness: 0.86,
        ..default()
    });
    let ghost_ok = materials.add(StandardMaterial {
        base_color: Color::srgba(0.32, 0.78, 1.0, 0.45),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let ghost_bad = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.28, 0.25, 0.48),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    commands.spawn((
        GhostVisual,
        RenderLayers::layer(0),
        // Always supply a mesh with valid vertex attributes (stride > 0) so
        // Bevy's mesh allocator never divides by a zero vertex size.
        Mesh3d(meshes.add(mesh::build_ghost(
            &Blueprint::blank(
                GroundPoint { x: 0, z: 0 },
                Era::Medieval,
                CultureKey::RiverCurrent,
                0,
            ),
            true,
        ))),
        MeshMaterial3d(ghost_ok.clone()),
        Transform::default(),
        Visibility::Hidden,
        bevy::pbr::NotShadowCaster,
    ));
    commands.insert_resource(Materials {
        solid,
        ghost_ok,
        ghost_bad,
    });
}

/// Find a clean, flat, dry, unobstructed build origin near the player.
fn suggest_origin(
    player_pos: GroundPoint,
    control: &direct::Control,
    village: &Village,
    era: Era,
    culture: CultureKey,
) -> GroundPoint {
    let px = (player_pos.x / 10) * 10;
    let pz = (player_pos.z / 10) * 10;
    // Search rings around the player within the local valley so the house sits cleanly on dry meadow.
    for (dx, dz) in [
        (30, -90),
        (-90, -80),
        (30, 30),
        (-90, 30),
        (50, -40),
        (-100, -30),
        (0, -110),
    ] {
        let cand = GroundPoint {
            x: (px + dx).clamp(-340, 260),
            z: (pz + dz).clamp(-340, 260),
        };
        let probe = generate_house(profile::SEED, era, culture, cand, HousePreset::Cottage);
        if site_clear(&probe, control, village).is_ok() {
            return cand;
        }
    }
    GroundPoint {
        x: (px + 40).clamp(-340, 260),
        z: (pz - 80).clamp(-340, 260),
    }
}

/// Validate that a blueprint's terrain footprint is clear of water, steep cliffs,
/// town stalls, existing buildings, and standing residents.
pub(super) fn site_clear(
    bp: &Blueprint,
    control: &direct::Control,
    village: &Village,
) -> Result<(), &'static str> {
    if bp.cells.is_empty() {
        return Err("Denah masih kosong");
    }
    if village.ledger.overlaps(bp) {
        return Err("Menumpuk bangunan lain");
    }
    let Some(rect) = bp.footprint_rect(4) else {
        return Err("Denah masih kosong");
    };
    if rect.min.x.abs().max(rect.max.x.abs()) > terrain::LIMIT - 40
        || rect.min.z.abs().max(rect.max.z.abs()) > terrain::LIMIT - 40
    {
        return Err("Di luar batas lembah desa");
    }
    // Keep clear of the central clearing (campfire glade in procedural mode, plaza in debug-001).
    let plaza = if roster::is_procedural() {
        chronicles_core::WalkRect {
            min: GroundPoint { x: -24, z: -24 },
            max: GroundPoint { x: 24, z: 24 },
        }
    } else {
        chronicles_core::WalkRect {
            min: GroundPoint { x: -38, z: -44 },
            max: GroundPoint { x: 38, z: 32 },
        }
    };
    if rect.min.x <= plaza.max.x
        && rect.max.x >= plaza.min.x
        && rect.min.z <= plaza.max.z
        && rect.max.z >= plaza.min.z
    {
        return Err("Terlalu dekat alun-alun pasar");
    }
    // Check water depth & terrain slope across every painted cell.
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(gx, gz) in bp.cells.keys() {
        let wx = bp.origin.x / 10 + i32::from(gx);
        let wz = bp.origin.z / 10 + i32::from(gz);
        if control.water.blocked(wx, wz) {
            return Err("Lahan tergenang air/sungai");
        }
        let h = control.earth.height(wx as f32 + 0.5, wz as f32 + 0.5);
        min_y = min_y.min(h);
        max_y = max_y.max(h);
    }
    if max_y - min_y > 1.85 {
        return Err("Lereng terlalu curam");
    }
    Ok(())
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn toggle_and_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut planner: ResMut<Planner>,
    village: Res<Village>,
    control: Res<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    folk: Option<Res<folk::Folk>>,
    (editor, talk, creation): (
        Option<Res<studio::Editor>>,
        Option<Res<talk::Talk>>,
        Option<Res<creation::Creation>>,
    ),
) {
    let blocked = editor.is_some_and(|e| e.open)
        || talk.is_some_and(|t| t.session.is_some())
        || creation.is_some_and(|c| c.open)
        || control.aim.is_some()
        || control.lies;
    if blocked {
        if planner.open {
            planner.open = false;
            planner.ui_dirty = true;
            planner.ghost_dirty = true;
        }
        return;
    }

    if keys.just_pressed(KeyCode::KeyB) {
        planner.open = !planner.open;
        if planner.open {
            // Sync initial Era & Culture with the living village and find a clean nearby site!
            let (era, cult) = folk
                .as_deref()
                .map_or((Era::Medieval, CultureKey::RiverCurrent), |f| {
                    let c = f
                        .society
                        .people
                        .first()
                        .map_or(CultureKey::RiverCurrent, |p| p.culture);
                    (f.society.era, c)
                });
            let at = session
                .0
                .world()
                .spatial_state(&direct::actor(player.index))
                .map_or(GroundPoint { x: 0, z: 0 }, |s| s.position());
            let origin = suggest_origin(at, &control, &village, era, cult);
            if planner.draft.cells.is_empty() {
                let seed = planner.next_seed();
                planner.draft = generate_house(seed, era, cult, origin, planner.preset);
            } else {
                planner.draft.origin = origin;
            }
            planner.status = match site_clear(&planner.draft, &control, &village) {
                Ok(()) => "Tapak siap! Edit di kertas biru atau tekan Enter untuk membangun.".into(),
                Err(why) => format!("Geser tapak (WASD/Panah): {why}"),
            };
        }
        planner.ui_dirty = true;
        planner.ghost_dirty = true;
        return;
    }

    if !planner.open {
        return;
    }

    if keys.just_pressed(KeyCode::Escape) {
        planner.open = false;
        planner.ui_dirty = true;
        planner.ghost_dirty = true;
        return;
    }

    if keys.just_pressed(KeyCode::KeyR) {
        planner.facing = planner.facing.turn();
        planner.ui_dirty = true;
    }

    if keys.just_pressed(KeyCode::Enter) {
        planner.start_requested = true;
    }

    // Move the site on the terrain in 1-metre increments using WASD or Arrow keys.
    let mut dx = 0_i32;
    let mut dz = 0_i32;
    if keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft) {
        dx -= 10;
    }
    if keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight) {
        dx += 10;
    }
    if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) {
        dz -= 10;
    }
    if keys.just_pressed(KeyCode::KeyS) || keys.just_pressed(KeyCode::ArrowDown) {
        dz += 10;
    }
    if dx != 0 || dz != 0 {
        planner.draft.origin.x = (planner.draft.origin.x + dx).clamp(-terrain::LIMIT + 80, terrain::LIMIT - 80);
        planner.draft.origin.z = (planner.draft.origin.z + dz).clamp(-terrain::LIMIT + 80, terrain::LIMIT - 80);
        planner.status = match site_clear(&planner.draft, &control, &village) {
            Ok(()) => "Tapak bersih dan siap dibangun.".into(),
            Err(why) => format!("Tapak terhalang: {why}"),
        };
        planner.ui_dirty = true;
        planner.ghost_dirty = true;
    }
}

fn poll_llm(mut planner: ResMut<Planner>) {
    let Some(pending) = &planner.pending_llm else {
        return;
    };
    let Some(result) = pending.try_take() else {
        return;
    };
    planner.pending_llm = None;
    match result {
        Ok(proposal) => {
            apply_proposal(&mut planner.draft, &proposal);
            planner.status = format!("Gagasan LLM diterapkan: {}", planner.draft.name);
        }
        Err(why) => {
            adapt_to_era_culture(&mut planner.draft);
            planner.status = why;
        }
    }
    planner.ui_dirty = true;
    planner.ghost_dirty = true;
}

fn try_commit_build(
    mut planner: ResMut<Planner>,
    mut village: ResMut<Village>,
    mut control: ResMut<direct::Control>,
    mut player: ResMut<market::Player>,
    session: Res<SimulationSession>,
) {
    if !planner.start_requested {
        return;
    }
    planner.start_requested = false;

    // Auto-adapt via AI if the player forgot a doorway or left disconnected rooms.
    if planner.draft.validate().is_err() {
        adapt_to_era_culture(&mut planner.draft);
    }

    if let Err(why) = site_clear(&planner.draft, &control, &village) {
        planner.status = format!("Tidak bisa membangun di sini: {why}");
        planner.ui_dirty = true;
        return;
    }

    // Refuse building directly on top of a standing resident.
    if let Some(rect) = planner.draft.footprint_rect(4) {
        for i in 0..roster::len() {
            if let Some(st) = session.0.world().spatial_state(&direct::actor(i)) {
                let p = st.position();
                if p.x >= rect.min.x && p.x <= rect.max.x && p.z >= rect.min.z && p.z <= rect.max.z
                {
                    planner.status = "Ada warga berdiri di tapak bangunan!".into();
                    planner.ui_dirty = true;
                    return;
                }
            }
        }
    }

    let bp = planner.draft.clone();
    match village.ledger.start_construction(bp) {
        Ok(id) => {
            let name = village.ledger.buildings[&id].blueprint.name.clone();
            village.area_dirty = true;
            rebuild_walk_area(&mut control, &village);
            planner.open = false;
            planner.ui_dirty = true;
            planner.ghost_dirty = true;
            player.feedback = format!("Membangun {name}...");
        }
        Err(err) => {
            planner.status = format!("Denah belum valid: {err}");
            planner.ui_dirty = true;
        }
    }
}

/// Rebuild `direct::Control::area`, cached building colliders, and interior floor heights.
pub(super) fn rebuild_walk_area(control: &mut direct::Control, village: &Village) {
    control.building_obstacles = village.ledger.walk_obstacles();
    control.building_floors = village.floor_boxes(control);
    control.area = direct::area_with_buildings(
        &control.removed,
        &control.earth,
        &control.water,
        &control.building_obstacles,
    );
}

fn advance_construction(
    time: Res<Time>,
    speed: Res<SimulationSpeed>,
    session: Res<SimulationSession>,
    talk: Option<Res<talk::Talk>>,
    mut village: ResMut<Village>,
    mut control: ResMut<direct::Control>,
    mut player: ResMut<market::Player>,
) {
    if village.area_dirty {
        rebuild_walk_area(&mut control, &village);
        village.area_dirty = false;
    }
    if session.0.is_paused() || talk.is_some_and(|t| t.still()) {
        return;
    }
    // Fast early-out: zero per-frame cost when all buildings are complete.
    if !village.ledger.buildings.values().any(|b| !b.is_complete()) {
        return;
    }

    let dt = time.delta_secs() * f32::from(speed.0.max(1));
    let completed = village.ledger.advance(dt);
    if completed {
        rebuild_walk_area(&mut control, &village);
        if let Some(done) = village
            .ledger
            .buildings
            .values()
            .rev()
            .find(|b| b.is_complete())
        {
            player.feedback = format!("{} selesai dibangun! Silakan masuk.", done.blueprint.name);
        }
    }
}

fn sync_ghost(
    mut planner: ResMut<Planner>,
    village: Res<Village>,
    control: Res<direct::Control>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ghost: Query<
        (&Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &mut Transform, &mut Visibility),
        With<GhostVisual>,
    >,
) {
    let Ok((mesh3d, mut mat3d, mut transform, mut vis)) = ghost.single_mut() else {
        return;
    };
    if !planner.open {
        vis.set_if_neq(Visibility::Hidden);
        return;
    }
    vis.set_if_neq(Visibility::Visible);
    if !planner.ghost_dirty {
        return;
    }
    planner.ghost_dirty = false;

    let valid = site_clear(&planner.draft, &control, &village).is_ok();
    let ox = scene_units(planner.draft.origin.x);
    let oz = scene_units(planner.draft.origin.z);
    let base_y = anchor_ground_y(&planner.draft, &control);
    let local_o = control.local(planner.draft.origin);
    transform.translation = Vec3::new(local_o.x, base_y, local_o.y);
    let _ = (ox, oz);

    if let Some(m) = meshes.get_mut(&mesh3d.0) {
        *m = mesh::build_ghost(&planner.draft, valid);
    }
    if let Some(mats) = mats {
        mat3d.0 = if valid {
            mats.ghost_ok.clone()
        } else {
            mats.ghost_bad.clone()
        };
    }
}

fn anchor_ground_y(bp: &Blueprint, control: &direct::Control) -> f32 {
    let mut max_y = f32::NEG_INFINITY;
    let ox = scene_units(bp.origin.x);
    let oz = scene_units(bp.origin.z);
    for &(gx, gz) in bp.cells.keys() {
        let wx = ox + f32::from(gx);
        let wz = oz + f32::from(gz);
        for (dx, dz) in [(0.0_f32, 0.0_f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)] {
            max_y = max_y.max(control.earth.height(wx + dx, wz + dz));
        }
    }
    if max_y.is_finite() {
        max_y
    } else {
        control.earth.height(ox, oz)
    }
}

/// Spawn/update/despawn procedural building meshes.
/// Completed buildings never rebuild their mesh; active construction updates
/// at most 120 discrete steps (smooth ~6-12 Hz, zero wasted frame churn).
fn sync_visuals(
    mut commands: Commands,
    mut village: ResMut<Village>,
    control: Res<direct::Control>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut transforms: Query<&mut Transform>,
) {
    let Some(mats) = mats else {
        return;
    };

    if village.visuals_dirty {
        for (_, slot) in std::mem::take(&mut village.visuals) {
            commands.entity(slot.root).despawn();
        }
        village.visuals_dirty = false;
    }

    // Despawn entities for any building removed (e.g. after save load).
    let stale: Vec<BuildingId> = village
        .visuals
        .keys()
        .copied()
        .filter(|id| !village.ledger.buildings.contains_key(id))
        .collect();
    for id in stale {
        if let Some(slot) = village.visuals.remove(&id) {
            commands.entity(slot.root).despawn();
        }
    }

    let village = &mut *village;
    let ids: Vec<BuildingId> = village.ledger.buildings.keys().copied().collect();
    for id in ids {
        let record = &village.ledger.buildings[&id];
        let quant = if record.is_complete() {
            120
        } else {
            (record.progress * 119.0).floor() as u16
        };

        if let Some(slot) = village.visuals.get_mut(&id) {
            // Keep world position rebased if planet origin shifts.
            let local_o = control.local(record.blueprint.origin);
            if let Ok(mut t) = transforms.get_mut(slot.root) {
                t.translation.x = local_o.x;
                t.translation.z = local_o.y;
            }
            if slot.last_quant != quant {
                slot.last_quant = quant;
                let built = mesh::build_meshes(record);
                if let Some(m) = meshes.get_mut(&slot.shell_mesh) {
                    *m = built.shell;
                }
                if let Some(m) = meshes.get_mut(&slot.roof_mesh) {
                    *m = built.roof;
                }
            }
            continue;
        }

        // First spawn for this building!
        let base_y = anchor_ground_y(&record.blueprint, &control);
        let local_o = control.local(record.blueprint.origin);
        let built = mesh::build_meshes(record);
        let shell_mesh = meshes.add(built.shell);
        let roof_mesh = meshes.add(built.roof);
        let style = style_for(record.blueprint.era, record.blueprint.culture);
        let light_pos = record
            .blueprint
            .primary_interior_point()
            .map_or(Vec3::new(2.0, style.floor_height + 2.1, 2.0), |p| {
                Vec3::new(
                    scene_units(p.x - record.blueprint.origin.x),
                    style.floor_height + style.wall_height - 0.45,
                    scene_units(p.z - record.blueprint.origin.z),
                )
            });

        let mut roof_ent = Entity::PLACEHOLDER;
        let mut light_ent = Entity::PLACEHOLDER;
        let root = commands
            .spawn((
                Transform::from_xyz(local_o.x, base_y, local_o.y),
                Visibility::Visible,
            ))
            .with_children(|parent| {
                parent.spawn((
                    RenderLayers::layer(0),
                    Mesh3d(shell_mesh.clone()),
                    MeshMaterial3d(mats.solid.clone()),
                ));
                roof_ent = parent
                    .spawn((
                        RenderLayers::layer(0),
                        Mesh3d(roof_mesh.clone()),
                        MeshMaterial3d(mats.solid.clone()),
                    ))
                    .id();
                light_ent = parent
                    .spawn((
                        PointLight {
                            color: Color::srgb(1.0, 0.84, 0.56),
                            intensity: 0.0,
                            range: 9.5,
                            shadows_enabled: false, // zero shadow-map cost!
                            ..default()
                        },
                        Transform::from_translation(light_pos),
                    ))
                    .id();
            })
            .id();

        village.visuals.insert(
            id,
            VisualSlot {
                root,
                roof: roof_ent,
                light: light_ent,
                shell_mesh,
                roof_mesh,
                last_quant: quant,
                base_y,
            },
        );
    }
}

/// Sims-style O(1) roof cutaway in top-down isometric mode (`K`) when the
/// player walks inside a building (kept visible in third-person cinema view),
/// plus distance-culled interior warm lighting (within 18 m only).
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn update_roof_cutaway(
    mut village: ResMut<Village>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    cinema: Option<Res<cinema::Cinema>>,
    settings: Option<Res<settings::Settings>>,
    rig: Option<Res<CameraRig>>,
    (view, editor): (Option<Res<viewpoint::View>>, Option<Res<studio::Editor>>),
    camera: Query<(&Transform, &Projection), water_view::mirror::MainCamera>,
    mut vis_q: Query<&mut Visibility>,
    mut light_q: Query<&mut PointLight>,
) {
    if village.ledger.is_empty() {
        village.player_inside = None;
        return;
    }
    let at = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
        .map(|s| s.position());

    let inside_id = at.and_then(|p| {
        village
            .ledger
            .buildings
            .iter()
            .find(|(_, b)| b.is_complete() && b.blueprint.inside_indoor(p))
            .map(|(&id, _)| id)
    });
    village.player_inside = inside_id;
    let cull_sq = settings.as_deref().map_or(f32::INFINITY, |s| {
        let d = s.render_distance + 24.0;
        d * d
    });
    let cam_cull = view.as_deref().and_then(|v| {
        camera
            .single()
            .ok()
            .and_then(|c| viewpoint::CameraCull::from_camera(c, v, editor.as_deref()))
    });
    let focus_m = at.map_or_else(
        || rig.as_deref().map_or(Vec2::ZERO, |r| Vec2::new(r.target.x, r.target.z)),
        |p| Vec2::new(scene_units(p.x), scene_units(p.z)),
    );

    for (&id, slot) in &village.visuals {
        let Some(rec) = village.ledger.buildings.get(&id) else {
            continue;
        };
        let b_pos = Vec2::new(
            scene_units(rec.blueprint.origin.x),
            scene_units(rec.blueprint.origin.z),
        );
        let in_range = b_pos.distance_squared(focus_m) <= cull_sq;
        let behind = inside_id != Some(id) && cam_cull.is_some_and(|c| c.behind(b_pos, 16.0));
        if let Ok(mut root_vis) = vis_q.get_mut(slot.root) {
            root_vis.set_if_neq(if in_range && !behind {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
        let hide_roof = inside_id == Some(id) && !cinema.as_deref().is_some_and(|c| c.on);
        if let Ok(mut vis) = vis_q.get_mut(slot.roof) {
            let target = if hide_roof {
                Visibility::Hidden
            } else {
                Visibility::Visible
            };
            vis.set_if_neq(target);
        }
        // Activate warm interior light only when complete and within 18 m of player.
        if let Ok(mut light) = light_q.get_mut(slot.light) {
            let near = at.is_some_and(|p| {
                let c = rec.blueprint.primary_interior_point().unwrap_or(rec.blueprint.origin);
                p.distance_squared(c) <= 180 * 180
            });
            let want = if rec.is_complete() && near {
                style_for(rec.blueprint.era, rec.blueprint.culture).warm_lamp_intensity * 22.0
            } else {
                0.0
            };
            if (light.intensity - want).abs() > 1.0 {
                light.intensity = want;
            }
        }
    }
}

/// Spawn a multi-era demonstration village for `--build-preview` showing:
/// - A completed Medieval RiverCurrent home (ready to walk right inside!),
/// - A Modern BlueWave home actively animating through its construction phases,
/// - A Neolithic JungleRoots stilt home midway through framing/roofing.
pub(super) fn seed_preview(village: &mut Village) {
    let mut medieval = generate_house(
        profile::SEED ^ 101,
        Era::Medieval,
        CultureKey::RiverCurrent,
        GroundPoint { x: 40, z: -90 },
        HousePreset::FamilyHome,
    );
    medieval.name = "Rumah Keluarga Arus Sungai".into();
    if let Ok(id) = village.ledger.start_construction(medieval)
        && let Some(r) = village.ledger.buildings.get_mut(&id)
    {
        r.progress = 1.0; // Ready to walk inside immediately!
    }

    let mut modern = generate_house(
        profile::SEED ^ 202,
        Era::Modern,
        CultureKey::BlueWave,
        GroundPoint { x: -100, z: -90 },
        HousePreset::ScholarHome,
    );
    modern.name = "Wisma Modern Ombak Biru".into();
    let _ = village.ledger.start_construction(modern); // Animates from 0% -> 100%!

    let mut stilt = generate_house(
        profile::SEED ^ 303,
        Era::Neolithic,
        CultureKey::JungleRoots,
        GroundPoint { x: 40, z: 40 },
        HousePreset::Cottage,
    );
    stilt.name = "Rumah Panggung Akar Rimba".into();
    if let Ok(id) = village.ledger.start_construction(stilt)
        && let Some(r) = village.ledger.buildings.get_mut(&id)
    {
        r.progress = 0.25; // Mid-framing animation!
    }
    village.area_dirty = true;
}

/// Headless CPU performance benchmark (`--profile-build`) verifying lean
/// vertex counts and sub-millisecond mesh generation across eras.
pub(super) fn profile() {
    use std::time::Instant;
    println!("=== Chronicles Build Performance Profile ===");
    for (era, cult, preset) in [
        (Era::Paleolithic, CultureKey::WindPlains, HousePreset::Cottage),
        (Era::Neolithic, CultureKey::JungleRoots, HousePreset::Cottage),
        (Era::Medieval, CultureKey::RiverCurrent, HousePreset::FamilyHome),
        (Era::Industrial, CultureKey::FirePeak, HousePreset::ScholarHome),
        (Era::Modern, CultureKey::BlueWave, HousePreset::VillageHall),
    ] {
        let t0 = Instant::now();
        let bp = generate_house(profile::SEED, era, cult, GroundPoint { x: 40, z: 40 }, preset);
        let gen_us = t0.elapsed().as_micros();

        let mut rec = BuildingRecord::new(bp);
        rec.progress = 1.0;
        let t1 = Instant::now();
        let built = mesh::build_meshes(&rec);
        let mesh_us = t1.elapsed().as_micros();

        let verts = built.shell.count_vertices() + built.roof.count_vertices();
        println!(
            "{:12?} / {:12?} ({:11?}) -> blueprint {:4} us | mesh {:5} us | {:5} welded verts",
            era, cult, preset, gen_us, mesh_us, verts
        );
    }
}

/// Summary line for the main HUD showing active construction progress or interior name.
pub(super) fn hud_line(village: &Village) -> String {
    if let Some(id) = village.player_inside
        && let Some(b) = village.ledger.buildings.get(&id)
    {
        return format!("\nDi dalam: {}   (B Bangun)", b.blueprint.name);
    }
    if let Some(active) = village.ledger.buildings.values().find(|b| !b.is_complete()) {
        return format!(
            "\nMembangun {}: {:.0}% ({})   (B Bangun)",
            active.blueprint.name,
            active.progress * 100.0,
            active.phase().label_id()
        );
    }
    if !village.ledger.is_empty() {
        return format!(
            "\nDesa: {} bangunan selesai   (B Blue Paper)",
            village.ledger.len()
        );
    }
    "\nB  Blue Paper (Bangun Rumah)".into()
}

/// Phase label helper for tests and HUD.
#[allow(dead_code)]
pub(super) fn phase_of(village: &Village, id: BuildingId) -> Option<ConstructionPhase> {
    village.ledger.buildings.get(&id).map(BuildingRecord::phase)
}
