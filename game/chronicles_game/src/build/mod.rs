//! Village Procedural Architectural Building System (Stage 37).
//!
//! 1. `B` opens the plan of a house where it is to stand, seen from above by a
//!    camera of its own. Rooms are drawn out with the mouse, walls, doors and
//!    windows are set along their edges and furniture is put down (`draft`).
//! 2. `Enter` stakes the plan out. Nothing is built yet.
//! 3. People bring wood, stone, clay and fibre to it (`materials`), and it
//!    grows as far as what was brought reaches.
//! 4. A finished house can be walked into by everybody.
//!
//! Meshes are made on another thread, only when they change, and coarse ones
//! are shown from afar (`stand`). `WalkArea` is rebuilt only when a site is
//! fenced off or done.

use super::*;
use bevy::render::view::RenderLayers;
use chronicles_build::{
    Blueprint, BuildingId, BuildingRecord, Facing, Fixture, FixtureKind, HousePreset, RoomKind,
    VillageLedger, WallEdge, WallKind, adapt_to_era_culture, apply_proposal, bill, generate_house,
    style_for,
};
use chronicles_build::{Stock, WallAxis};
use chronicles_core::harvest::load::Load;
use chronicles_mind::culture::{CULTURES, CultureKey};
use chronicles_mind::era::Era;
use draft::{Handle as Knob, Tool};
pub(super) use materials::{Yard, loose_near, fruit_near, eat_fruit, ripe};
pub(super) use stand::GhostVisual;
use stand::{GhostJob, VisualSlot};
use std::collections::BTreeMap;

mod abroad;
mod ai;
pub(crate) mod aloft;
pub(crate) mod bazaar;
mod campfire;
pub(crate) mod carriage;
pub(crate) mod chores;
mod draft;
pub(crate) mod farm;
mod frame;
pub(crate) mod hired;
mod home;
mod hut;
mod kit;
mod materials;
pub(super) mod mesh;
mod roof;
mod sacred;
mod sight;
mod stand;
pub(super) mod statue;
mod surface;
mod symbols;
#[cfg(test)]
mod tests;
pub(crate) mod town;
mod ui;
mod walls;
pub(crate) mod war;

/// How many signs the planner draws for its buttons.
#[cfg(test)]
pub(crate) fn signs() -> usize {
    // Less and more stand on either side of each of the four dials.
    Tool::every().count() + Knob::ALL.len() - 2 + 2 * 4
}

/// Persistent + runtime village building registry.
#[derive(Resource, Default)]
pub(super) struct Village {
    pub ledger: VillageLedger,
    /// The streets, if it is a town.
    pub town: Option<std::sync::Arc<chronicles_build::town::Town>>,
    /// What carries them over the water.
    pub bridges: Vec<town::Bridge>,
    /// Signals `direct::Control` to rebuild `WalkArea` on the next sync.
    pub area_dirty: bool,
    /// Runtime mesh entities per building ID (transient presentation only).
    visuals: BTreeMap<BuildingId, VisualSlot>,
    /// Forces all cached building entities to respawn (e.g. after world seed reset).
    pub visuals_dirty: bool,
    /// A save can replace a settlement even when its seed stays the same.
    reload_fire: bool,
    /// Building currently housing the player (triggers Sims-style roof cutaway).
    pub player_inside: Option<BuildingId>,
    /// These were drawn anew and need other meshes.
    stale: Vec<BuildingId>,
    /// What the camera must know of the rooms over the player's own.
    above: Option<(BuildingId, Vec<sight::Sight>)>,
    /// Houses that are ruins: `war` draws them, and nobody goes upstairs.
    wrecks: std::collections::BTreeSet<BuildingId>,
    /// Rubble in the way, and rubble that is walked over.
    heaps: Heaps,
    /// How the rubble lies since a moment ago, until walkers know of it.
    new_heaps: Option<Heaps>,
    /// Where something in the streets was knocked to pieces.
    toppled: Vec<[f32; 2]>,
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
            let saved = rec.ruin();
            if saved.as_ref().is_some_and(|r| r.share() == 0.) {
                continue;
            }
            let base = self.base_y_for(rec.blueprint.id, &rec.blueprint, control);
            let style = style_for(rec.blueprint.era, rec.blueprint.culture);
            let fy = base + style.floor_height;
            let ox = scene_units(rec.blueprint.origin.x);
            let oz = scene_units(rec.blueprint.origin.z);
            let land = stand::land_of(&rec.blueprint, control, base);
            // The sill before the first step is floor as well.
            for (edge, facing) in rec.blueprint.stairs() {
                let (dx, dz) = facing.step();
                let out_to = style.wall_thickness * 0.5 + 0.06;
                let a = Vec2::new(ox + f32::from(edge.x), oz + f32::from(edge.z));
                let along = match edge.axis {
                    WallAxis::Horizontal => Vec2::X,
                    WallAxis::Vertical => Vec2::Y,
                };
                let b = a + along + Vec2::new(f32::from(dx), f32::from(dz)) * out_to;
                let (low, high) = (a.min(b), a.max(b));
                out.push(([low.x, low.y, high.x, high.y], fy));
            }
            for t in frame::treads(&rec.blueprint, &land) {
                let (a, b) = (t.low, t.high);
                out.push(([ox + a.x, oz + a.z, ox + b.x, oz + b.z], base + a.y));
            }

            // Group painted cells by row `gz` and sort column indices `gx`.
            let mut rows: BTreeMap<i8, Vec<i8>> = BTreeMap::new();
            for &(gx, gz) in rec.blueprint.cells.keys() {
                if saved
                    .as_ref()
                    .is_some_and(|r| r.part(gx, gz, 0).is_some_and(|p| !p.stands()))
                {
                    continue;
                }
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

    /// The floor and the highest place for a lens over a point of the world,
    /// if that is in a finished house. All heights are the world's own.
    pub fn room(&self, control: &direct::Control, at: Vec3) -> Option<[f32; 2]> {
        self.sights(control).find_map(|(sight, bp, base)| {
            let o = control.local(bp.origin);
            sight
                .room(at.x - o.x, at.z - o.y)
                .map(|h| h.map(|y| y + base))
        })
    }

    /// How much of the way between two places a lens as thick as `r` can go
    /// before a wall, a lintel, a roof or something tall in a room stops it.
    pub fn free(&self, control: &direct::Control, from: Vec3, to: Vec3, r: f32) -> f32 {
        let walls = self.town.as_deref().map_or(1., |t| {
            let o = control.local(GroundPoint { x: 0, z: 0 });
            let [a, b] = [from, to].map(|p| p.xz() - o);
            let share = town::unwalled(t, [a, b], r);
            // Over the top of it there is nothing in the way.
            let p = from.lerp(to, share);
            let over = share < 1. && p.y > control.floor(p.x, p.z, true) + 8.5;
            if over { 1. } else { share }
        });
        self.sights(control).fold(walls, |most, (sight, bp, base)| {
            let o = control.local(bp.origin);
            let from = from - Vec3::new(o.x, base, o.y);
            most.min(sight.free(from, to - (from + Vec3::new(o.x, base, o.y)), r))
        })
    }

    fn sights(
        &self,
        control: &direct::Control,
    ) -> impl Iterator<Item = (&sight::Sight, &Blueprint, f32)> {
        let fresh = !self.visuals_dirty;
        let up = control.storey().filter(|s| s.1 > 0);
        self.visuals.iter().filter_map(move |(id, slot)| {
            let rec = self.ledger.buildings.get(id).filter(|_| fresh)?;
            if let Some((_, k)) = up.filter(|u| u.0 == *id)
                && let Some((_, above)) = self.above.as_ref().filter(|a| a.0 == *id)
                && let Some(sight) = above.get(usize::from(k) - 1)
            {
                let lift = rec.blueprint.rise() * f32::from(k);
                return Some((sight, &rec.blueprint, slot.base_y + lift));
            }
            Some((slot.sight.as_ref()?, &rec.blueprint, slot.base_y))
        })
    }

    /// Another town, or none, with its bridges.
    pub fn replace_town(
        &mut self,
        town: Option<std::sync::Arc<chronicles_build::town::Town>>,
        bridges: Vec<town::Bridge>,
    ) {
        self.town = town;
        self.bridges = bridges;
        self.area_dirty = true;
    }

    /// Replace the ledger on save load and clear stale runtime visual entities.
    pub fn replace_ledger(&mut self, ledger: VillageLedger) {
        self.reload_fire = true;
        self.ledger = ledger;
        self.area_dirty = true;
        self.visuals_dirty = true;
        self.player_inside = None;
        // Existing visual entities will be reconciled by `sync_visuals`.
    }
}

/// What of a plan is changed step by step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dial {
    Era,
    Culture,
    Roof,
    Preset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BuildAction {
    Take(Tool),
    Turn(Dial, bool),
    Do(Knob),
}

/// The plan that is being drawn.
#[derive(Resource)]
pub(super) struct Planner {
    pub open: bool,
    pub draft: Blueprint,
    pub tool: Tool,
    pub preset: HousePreset,
    pub facing: Facing,
    pub status: String,
    /// It could be staked out like this.
    pub good: bool,
    pub ui_dirty: bool,
    pub ghost_dirty: bool,
    pub start_requested: bool,
    /// Look into the rooms from above.
    pub roofless: bool,
    /// The staked plan that is drawn anew, if it is not a new one.
    pub editing: Option<BuildingId>,
    past: Vec<Blueprint>,
    future: Vec<Blueprint>,
    /// Where the pointer is, where it went down, and that in metres.
    hover: Option<draft::Spot>,
    from: Option<draft::Spot>,
    took: Option<Vec2>,
    /// How far the mouse went while the right button was down.
    swung: f32,
    gaze: draft::Gaze,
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
            tool: Tool::Room(RoomKind::Hall),
            preset: HousePreset::Cottage,
            facing: Facing::South,
            status: String::new(),
            good: false,
            ui_dirty: true,
            ghost_dirty: true,
            start_requested: false,
            roofless: true,
            editing: None,
            past: Vec::new(),
            future: Vec::new(),
            hover: None,
            from: None,
            took: None,
            swung: 0.,
            gaze: draft::Gaze::default(),
            pending_llm: None,
            seed_counter: 1,
        }
    }
}

/// The next of a ring, or the one before.
fn step<T: Copy + PartialEq>(all: &[T], now: T, on: bool) -> T {
    let i = all.iter().position(|x| *x == now).unwrap_or(0);
    all[(i + if on { 1 } else { all.len() - 1 }) % all.len()]
}

impl Planner {
    fn next_seed(&mut self) -> u64 {
        self.seed_counter = self.seed_counter.wrapping_add(1);
        profile::SEED ^ (self.seed_counter.wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }

    fn draw_new(&mut self) {
        let seed = self.next_seed();
        let d = &self.draft;
        self.draft = generate_house(seed, d.era, d.culture, d.origin, self.preset);
    }

    pub(super) fn apply_action(
        &mut self,
        action: BuildAction,
        village: &Village,
        control: &direct::Control,
    ) {
        match action {
            BuildAction::Take(t) => self.tool = t,
            BuildAction::Turn(dial, on) => {
                self.remember();
                match dial {
                    Dial::Era => self.draft.era = step(&Era::ALL, self.draft.era, on),
                    Dial::Culture => {
                        let all: Vec<_> = CULTURES.iter().map(|c| c.key).collect();
                        self.draft.culture = step(&all, self.draft.culture, on);
                    }
                    Dial::Roof => {
                        self.draft.roof =
                            step(&chronicles_build::RoofStyle::ALL, self.draft.roof, on);
                    }
                    Dial::Preset => {
                        self.preset = step(&HousePreset::ALL, self.preset, on);
                        self.draw_new();
                    }
                }
                // What was drawn by hand stays as it is.
                self.judge(village, control);
            }
            BuildAction::Do(knob) => {
                match knob {
                    Knob::Undo => self.undo(),
                    Knob::Redo => self.redo(),
                    Knob::Roof => self.roofless = !self.roofless,
                    Knob::Turn => self.facing = self.facing.turn(),
                    Knob::New => {
                        self.remember();
                        self.draw_new();
                    }
                    Knob::Tidy => {
                        self.remember();
                        adapt_to_era_culture(&mut self.draft);
                    }
                    Knob::Clear => {
                        self.remember();
                        self.draft.cells.clear();
                        self.draft.walls.clear();
                        self.draft.fixtures.clear();
                        self.draft.design_notes.clear();
                    }
                    Knob::Stake => {
                        self.start_requested = true;
                        return;
                    }
                    Knob::Close => self.open = false,
                    Knob::Idea => {
                        let seed = self.next_seed();
                        let d = &self.draft;
                        self.pending_llm = Some(ai::PendingConsult::spawn(d.era, d.culture, seed));
                        self.status = "Bertanya pada arsitek...".into();
                        self.touch();
                        return;
                    }
                    Knob::Less | Knob::More => (),
                }
                self.judge(village, control);
            }
        }
        self.touch();
    }
}

/// Run condition mirroring `studio::closed`: ordinary movement pauses while Blueprint Mode is open.
pub(super) fn closed(planner: Option<Res<Planner>>) -> bool {
    planner.is_none_or(|p| !p.open)
}

pub(super) struct VillageBuild;

impl Plugin for VillageBuild {
    fn build(&self, app: &mut App) {
        app.init_resource::<Village>()
            .init_resource::<Planner>()
            .init_resource::<GhostJob>()
            .init_resource::<Yard>()
            .init_resource::<town::Streets>()
            .init_resource::<abroad::Abroad>()
            .init_resource::<chores::Chores>()
            .init_resource::<war::War>()
            .init_resource::<war::Din>()
            .add_systems(
                Update,
                (
                    chores::tend
                        .before(advance_simulation)
                        .run_if(resource_exists::<SimulationSession>),
                    chores::show
                        .after(figure::animate)
                        .run_if(resource_exists::<Assets<Mesh>>),
                    (hired::input, bazaar::input)
                        .chain()
                        .before(direct::input)
                        .before(chores::tend)
                        .run_if(resource_exists::<SimulationSession>),
                    (bazaar::tend, hired::rings)
                        .after(chores::tend)
                        .run_if(resource_exists::<SimulationSession>),
                    (bazaar::show, hired::camp, campfire::show.after(planet::rebase)).run_if(resource_exists::<Assets<Mesh>>),
                    hired::draw.after(materials::work),
                    bazaar::draw,
                )
                    .run_if(resource_exists::<direct::Control>),
            )
            .add_systems(Update, town::travel)
            .add_systems(PostUpdate, town::clear_air)
            .add_systems(
                Update,
                (town::show, abroad::show)
                    .run_if(resource_exists::<Assets<Mesh>>)
                    .run_if(resource_exists::<direct::Control>),
            )
            .init_resource::<bazaar::Bazaar>()
            .init_resource::<farm::Farm>()
            .add_systems(
                Update,
                (
                    farm::input
                        .after(hired::input)
                        .before(direct::input)
                        .before(materials::work),
                    farm::tend.before(chores::tend),
                    farm::panel,
                    farm::show.run_if(resource_exists::<Assets<Mesh>>),
                )
                    .run_if(resource_exists::<SimulationSession>)
                    .run_if(resource_exists::<direct::Control>),
            )
            .add_systems(Startup, (ui::spawn, hired::spawn, bazaar::spawn, farm::spawn))
            .add_systems(
                Update,
                (
                    toggle_and_input,
                    ui::interact,
                    draft::hand,
                    poll_llm,
                    try_commit_build,
                    stand::sync_visuals.run_if(resource_exists::<Assets<Mesh>>),
                    advance_construction,
                    stand::sync_ghost.run_if(resource_exists::<Assets<Mesh>>),
                    aloft::tend,
                    stand::tend,
                    aloft::rooms.run_if(resource_exists::<Assets<Mesh>>),
                    stand::day_within,
                    draft::mark.run_if(resource_exists::<Assets<Mesh>>),
                    materials::lay,
                    materials::work.after(direct::input),
                    ui::draw,
                    ui::card,
                )
                    .chain()
                    .run_if(resource_exists::<direct::Control>),
            );
        // Tests without a screen have no materials.
        if app.is_plugin_added::<bevy::pbr::PbrPlugin>() {
            app.add_plugins((
                MaterialPlugin::<surface::Masonry>::default(),
                MaterialPlugin::<surface::Drawing> {
                    prepass_enabled: false,
                    shadows_enabled: false,
                    ..default()
                },
            ))
            .add_systems(
                Startup,
                (surface::setup, (stand::spawn_ghost, draft::spawn_marks)).chain(),
            )
            .add_systems(Update, surface::keep)
            .add_plugins(war::Fumes)
            .add_systems(
                Update,
                (war::command, war::fly, war::tumble, war::burn, war::settle)
                    .chain()
                    .after(stand::sync_visuals)
                    .run_if(resource_exists::<direct::Control>)
                    .run_if(resource_exists::<SimulationSession>),
            );
        }
    }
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
    // Nearest first, so that one sees the plot from where one stands.
    let mut probe = generate_house(
        profile::SEED,
        era,
        culture,
        player_pos,
        HousePreset::Cottage,
    );
    let mut ways: Vec<_> = (-15..=15_i32)
        .flat_map(|x| (-15..=15_i32).map(move |z| (x * 20 - 50, z * 20 - 50)))
        .collect();
    ways.sort_by_key(|(x, z)| (x + 50).pow(2) + (z + 50).pow(2));
    for (dx, dz) in ways {
        let at = GroundPoint {
            x: px + dx,
            z: pz + dz,
        };
        probe.origin = at;
        let over = probe
            .footprint_rect(4)
            .is_some_and(|r| r.contains(player_pos));
        if !over && site_clear(&probe, control, village).is_ok() {
            return at;
        }
    }
    GroundPoint {
        x: px + 40,
        z: pz - 80,
    }
}

/// Validate that a blueprint's terrain footprint is clear of water, steep cliffs,
/// town stalls, existing buildings, and standing residents.
pub(super) fn site_clear(
    bp: &Blueprint,
    control: &direct::Control,
    village: &Village,
) -> Result<(), &'static str> {
    site_free(bp, control, village, None)
}

/// What stands in the way when only trees and rocks do.
const GROWN: &str = "Ada pohon atau batu besar di tapak: tebang atau tambang dulu";

/// The people who founded a village cleared its plots long ago.
pub(super) fn clear_plot(bp: &Blueprint, control: &mut direct::Control, village: &Village) -> bool {
    match site_clear(bp, control, village) {
        Ok(()) => true,
        Err(GROWN) => {
            let Some(rect) = bp.footprint_rect(4) else {
                return false;
            };
            let gone: Vec<_> = control
                .sites
                .iter()
                .filter(|id| rect.contains(id.position()))
                .copied()
                .collect();
            for id in gone {
                control.sites.remove(&id);
                control.removed.insert(id);
            }
            true
        }
        Err(_) => false,
    }
}

/// The same for a staked plan that is drawn anew: it may lie on itself.
fn site_free(
    bp: &Blueprint,
    control: &direct::Control,
    village: &Village,
    but: Option<BuildingId>,
) -> Result<(), &'static str> {
    if bp.cells.is_empty() {
        return Err("Denah masih kosong");
    }
    if village.ledger.overlaps_but(bp, but) {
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
    if max_y - min_y > 1.6 {
        return Err("Lereng terlalu curam");
    }
    // Whatever grows or lies there is cleared away first.
    let stands = control.sites.iter().any(|id| {
        let p = id.position();
        !control.removed.contains(id)
            && (rect.min.x..=rect.max.x).contains(&p.x)
            && (rect.min.z..=rect.max.z).contains(&p.z)
    });
    if stands {
        return Err(GROWN);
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

    if terrain::solo() {
        return;
    }
    if keys.just_pressed(KeyCode::KeyB) {
        planner.open = !planner.open;
        if planner.open {
            // Sync initial Era & Culture with the living village and find a clean nearby site!
            let (era, cult) =
                folk.as_deref()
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
            // Beside a plan that is not built yet, that one is drawn on.
            planner.editing = materials::plan_near(&village, at, 40);
            if let Some(r) = planner
                .editing
                .and_then(|id| village.ledger.buildings.get(&id))
            {
                planner.draft = r.blueprint.clone();
            } else {
                let origin = suggest_origin(at, &control, &village, era, cult);
                if planner.draft.cells.is_empty() || planner.draft.era != era {
                    let seed = planner.next_seed();
                    planner.draft = generate_house(seed, era, cult, origin, planner.preset);
                } else {
                    planner.draft.origin = origin;
                }
            }
            planner.past.clear();
            planner.future.clear();
            planner.gaze = draft::Gaze::default();
            planner.judge(&village, &control);
        }
        planner.touch();
        return;
    }

    if !planner.open {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let pressed = |k| keys.just_pressed(k);
    let knob = if pressed(KeyCode::Escape) {
        Knob::Close
    } else if ctrl && pressed(KeyCode::KeyZ) {
        Knob::Undo
    } else if ctrl && pressed(KeyCode::KeyY) {
        Knob::Redo
    } else if pressed(KeyCode::KeyR) {
        Knob::Turn
    } else if pressed(KeyCode::KeyT) {
        Knob::Roof
    } else if pressed(KeyCode::Enter) {
        Knob::Stake
    } else {
        // The plot moves by whole metres.
        let way = |a, b| i32::from(pressed(a)) - i32::from(pressed(b));
        let dx = way(KeyCode::ArrowRight, KeyCode::ArrowLeft);
        let dz = way(KeyCode::ArrowDown, KeyCode::ArrowUp);
        if dx != 0 || dz != 0 {
            planner.remember();
            draft::shift(&mut planner.draft, dx, dz);
            planner.judge(&village, &control);
            planner.touch();
        }
        return;
    };
    planner.apply_action(BuildAction::Do(knob), &village, &control);
}

fn poll_llm(mut planner: ResMut<Planner>, village: Res<Village>, control: Res<direct::Control>) {
    let Some(pending) = &planner.pending_llm else {
        return;
    };
    let Some(result) = pending.try_take() else {
        return;
    };
    planner.pending_llm = None;
    planner.remember();
    match result {
        Ok(proposal) => apply_proposal(&mut planner.draft, &proposal),
        Err(_) => planner.draw_new(),
    }
    planner.judge(&village, &control);
    planner.touch();
}

/// Stake the plan out, or put the new one in the place of the old.
fn try_commit_build(
    mut planner: ResMut<Planner>,
    mut village: ResMut<Village>,
    mut control: ResMut<direct::Control>,
    mut player: ResMut<market::Player>,
    mut session: ResMut<SimulationSession>,
    mut timber: Option<ResMut<timber::Timber>>,
) {
    if !planner.start_requested {
        return;
    }
    planner.start_requested = false;
    let id = direct::actor(player.index);
    let old = planner.editing;
    // An empty plan in the place of a staked one takes the stakes out.
    let done = if let Some(old) = old.filter(|_| planner.draft.cells.is_empty()) {
        let had = village.ledger.buildings.remove(&old);
        Ok((None, had.and_then(|r| r.stock).unwrap_or_default()))
    } else {
        planner.judge(&village, &control);
        if !planner.good {
            return;
        }
        let bp = planner.draft.clone();
        match old {
            Some(old) => village.ledger.redraw(old, bp).map(|s| (Some(old), s)),
            None => village
                .ledger
                .stake(bp)
                .map(|id| (Some(id), Stock::default())),
        }
    };
    match done {
        Ok((new, back)) => {
            // What it no longer takes goes back into the bag.
            let bag = Load {
                wood: back.brought.wood - back.planks,
                ..back.brought
            };
            session.0.hand_back(&id, bag);
            if let Some(t) = timber.as_deref_mut() {
                t.planks += back.planks;
            }
            if let Some(old) = old {
                village.stale.push(old);
            }
            rebuild_walk_area(&mut control, &village);
            planner.open = false;
            planner.touch();
            player.feedback = match new.and_then(|id| village.ledger.buildings.get(&id)) {
                Some(r) => format!(
                    "{} dipatok. Perlu {}",
                    r.blueprint.name,
                    materials::words(r.lacks())
                ),
                None => "Patok dicabut".into(),
            };
        }
        Err(err) => {
            planner.status = err.to_string();
            planner.touch();
        }
    }
}

/// The nearest place to stand for somebody whose own is inside a wall.
pub(super) fn way_out(
    area: &chronicles_core::WalkArea,
    walls: &[chronicles_core::WalkRect],
    p: GroundPoint,
) -> Option<GroundPoint> {
    if area.open(p) || !walls.iter().any(|w| w.contains(p)) {
        return None;
    }
    (1..=14_i32).find_map(|r| {
        (-r..=r)
            .flat_map(|x| (-r..=r).map(move |z| (x, z)))
            .filter(|(x, z)| x.abs().max(z.abs()) == r)
            .map(|(x, z)| GroundPoint {
                x: p.x + x,
                z: p.z + z,
            })
            .filter(|&q| area.open(q))
            .min_by_key(|q| q.distance_squared(p))
    })
}

/// After walls have changed nobody is left standing in one.
fn step_out(session: &mut SimulationSession, control: &direct::Control) {
    for i in 0..roster::len() {
        let id = direct::actor(i);
        let at = session.0.world().spatial_state(&id).map(|s| s.position());
        // Whoever is upstairs has walls of their own.
        if control.upstairs(i) {
            continue;
        }
        if let Some(to) = at.and_then(|p| way_out(&control.area, &control.building_obstacles, p)) {
            let _ = session.0.relocate_debug(&id, to, &control.area);
        }
    }
}

/// Rubble in the way, and rubble that is walked over with how high it lies.
type Heaps = (Vec<chronicles_core::WalkRect>, Vec<([f32; 4], f32)>);

/// Puts one run of things in the place of another. Not if that is not there.
pub(super) fn exchange<T: PartialEq + Clone>(all: &mut Vec<T>, old: &[T], new: &[T]) -> bool {
    if old.is_empty() {
        all.extend_from_slice(new);
        return true;
    }
    let Some(i) = all.windows(old.len()).position(|w| w == old) else {
        return false;
    };
    all.splice(i..i + old.len(), new.iter().cloned());
    true
}

/// Only the rubble lies differently. To look over the whole town again would
/// take longer than a picture does.
fn move_heaps(control: &mut direct::Control, village: &mut Village) {
    let Some(new) = village.new_heaps.take() else {
        return;
    };
    let old = std::mem::replace(&mut village.heaps, new);
    let new = &village.heaps;
    let done = exchange(&mut control.building_obstacles, &old.0, &new.0)
        && exchange(&mut control.area.obstacles, &old.0, &new.0)
        && exchange(&mut control.building_floors, &old.1, &new.1);
    village.area_dirty |= !done;
}

/// Rebuild `direct::Control::area`, cached building colliders, and interior floor heights.
pub(super) fn rebuild_walk_area(control: &mut direct::Control, village: &Village) {
    control.roofs.rebuild(&village.ledger);
    control.building_obstacles = village.ledger.walk_obstacles();
    if let Some(town) = &village.town {
        control.building_obstacles.extend(town.obstacles());
        if let Some(c) = country::now() {
            control.building_obstacles.extend(c.near_home());
        }
    }
    control
        .building_obstacles
        .extend(village.heaps.0.iter().copied());
    control
        .building_obstacles
        .extend(control.parked.iter().copied());
    control.building_floors = village.floor_boxes(control);
    control
        .building_floors
        .extend(village.heaps.1.iter().copied());
    control.water.decks.clear();
    for b in village.town.iter().flat_map(|_| &village.bridges) {
        control.water.decks.extend(b.tiles());
        control.building_floors.extend(b.floors());
    }
    control.area = direct::area_with_buildings(
        &control.removed,
        &control.earth,
        &control.water,
        &control.building_obstacles,
    );
    let lanes = town::lanes(village.town.as_ref());
    if !std::sync::Arc::ptr_eq(&lanes, &control.lanes) {
        control.lanes = lanes;
    }
}

fn advance_construction(
    time: Res<Time>,
    speed: Res<SimulationSpeed>,
    mut session: ResMut<SimulationSession>,
    talk: Option<Res<talk::Talk>>,
    mut village: ResMut<Village>,
    mut control: ResMut<direct::Control>,
    mut player: ResMut<market::Player>,
) {
    if village.new_heaps.is_some() {
        move_heaps(&mut control, &mut village);
        step_out(&mut session, &control);
    }
    if village.area_dirty {
        rebuild_walk_area(&mut control, &village);
        step_out(&mut session, &control);
        village.area_dirty = false;
    }
    if session.0.is_paused() || talk.is_some_and(|t| t.still()) {
        return;
    }
    // Fast early-out: zero per-frame cost when all buildings are complete.
    let goes = |b: &BuildingRecord| !b.is_complete() && b.progress < b.reach();
    if !village.ledger.buildings.values().any(goes) {
        return;
    }

    let dt = time.delta_secs() * f32::from(speed.0.max(1));
    // Nobody is fenced in: the first post waits until the plot is clear.
    let world = session.0.world();
    let people: Vec<_> = (0..roster::len())
        .filter_map(|i| Some(world.spatial_state(&direct::actor(i))?.position()))
        .collect();
    let taken = |b: &BuildingRecord| {
        b.is_plan()
            && b.blueprint
                .footprint_rect(6)
                .is_some_and(|r| people.iter().any(|&p| r.contains(p)))
    };
    let me = world
        .spatial_state(&direct::actor(player.index))
        .map(|s| s.position());
    let waits = village.ledger.buildings.values().any(|b| {
        goes(b)
            && b.is_plan()
            && me.is_some_and(|p| b.blueprint.footprint_rect(6).is_some_and(|r| r.contains(p)))
    });
    if waits && player.feedback.is_empty() {
        player.feedback = "Keluar dari tapak supaya pembangunan mulai".into();
    }
    let open: Vec<_> = village
        .ledger
        .buildings
        .iter()
        .filter(|(_, b)| !b.is_complete())
        .map(|(&id, _)| id)
        .collect();
    if village.ledger.advance_where(dt, |b| !taken(b)) {
        rebuild_walk_area(&mut control, &village);
        step_out(&mut session, &control);
        let done = open
            .iter()
            .filter_map(|id| village.ledger.buildings.get(id))
            .find(|b| b.is_complete());
        if let Some(done) = done {
            player.feedback = format!("{} selesai dibangun! Silakan masuk.", done.blueprint.name);
        }
    }
}

fn anchor_ground_y(bp: &Blueprint, control: &direct::Control) -> f32 {
    let origin = IVec2::new(bp.origin.x.div_euclid(10), bp.origin.z.div_euclid(10));
    if !planet::home(origin.x, origin.y) && !bp.cells.is_empty() {
        return bp
            .cells
            .keys()
            .map(|&(x, z)| {
                let g = origin + IVec2::new(i32::from(x), i32::from(z));
                control.surface(g).site.bed
            })
            .fold(f32::NEG_INFINITY, f32::max);
    }
    let mut max_y = f32::NEG_INFINITY;
    let ox = scene_units(bp.origin.x);
    let oz = scene_units(bp.origin.z);
    for &(gx, gz) in bp.cells.keys() {
        let wx = ox + f32::from(gx);
        let wz = oz + f32::from(gz);
        for (dx, dz) in [
            (0.0_f32, 0.0_f32),
            (1.0, 0.0),
            (0.0, 1.0),
            (1.0, 1.0),
            (0.5, 0.5),
        ] {
            max_y = max_y.max(control.earth.height(wx + dx, wz + dz));
        }
    }
    if max_y.is_finite() {
        max_y
    } else {
        control.earth.height(ox, oz)
    }
}

/// Debug fixture on an actual channel, away from the player on the bank.
pub(super) fn lava_preview(village: &mut Village, at: IVec2) {
    let mut bp = generate_house(
        terrain::land().0,
        Era::Medieval,
        CultureKey::RiverCurrent,
        GroundPoint {
            x: at.x * 10,
            z: at.y * 10,
        },
        HousePreset::Cottage,
    );
    let &(x, z) = bp
        .cells
        .keys()
        .nth(bp.cells.len() / 2)
        .expect("cottage has rooms");
    bp.origin.x -= i32::from(x) * 10;
    bp.origin.z -= i32::from(z) * 10;
    village.ledger.settle(bp).expect("valid cottage");
    village.area_dirty = true;
}

/// The houses of `--build-preview`: a hut of hunters, a house of columns and
/// one of oak, all finished, and a fourth that is still going up.
pub(super) fn seed_preview(village: &mut Village) {
    for (salt, era, culture, x, z, preset, name, progress) in [
        (
            101,
            Era::Medieval,
            CultureKey::RiverCurrent,
            40,
            -90,
            HousePreset::FamilyHome,
            "Rumah Rangka Kayu",
            1.,
        ),
        (
            202,
            Era::Classical,
            CultureKey::RiverCurrent,
            -110,
            -90,
            HousePreset::FamilyHome,
            "Rumah Bertiang",
            1.,
        ),
        (
            303,
            Era::Paleolithic,
            CultureKey::WindPlains,
            40,
            40,
            HousePreset::Cottage,
            "Tenda Pemburu",
            1.,
        ),
        (
            404,
            Era::Medieval,
            CultureKey::RiverCurrent,
            -110,
            40,
            HousePreset::Cottage,
            "Rumah yang Dibangun",
            0.55,
        ),
    ] {
        let mut bp = generate_house(
            profile::SEED ^ salt,
            era,
            culture,
            GroundPoint { x, z },
            preset,
        );
        bp.name = name.into();
        if let Ok(id) = village.ledger.start_construction(bp)
            && let Some(r) = village.ledger.buildings.get_mut(&id)
        {
            r.progress = progress;
        }
    }
    village.area_dirty = true;
}

/// Headless CPU performance benchmark (`--profile-build`) verifying lean
/// vertex counts and sub-millisecond mesh generation across eras.
pub(super) fn profile() {
    use std::time::Instant;
    println!("=== Chronicles Build Performance Profile ===");
    for (era, cult, preset) in [
        (
            Era::Paleolithic,
            CultureKey::WindPlains,
            HousePreset::Cottage,
        ),
        (
            Era::Neolithic,
            CultureKey::JungleRoots,
            HousePreset::Cottage,
        ),
        (
            Era::Classical,
            CultureKey::RiverCurrent,
            HousePreset::FamilyHome,
        ),
        (
            Era::Medieval,
            CultureKey::RiverCurrent,
            HousePreset::FamilyHome,
        ),
        (
            Era::Industrial,
            CultureKey::FirePeak,
            HousePreset::ScholarHome,
        ),
        (Era::Modern, CultureKey::BlueWave, HousePreset::VillageHall),
    ] {
        let t0 = Instant::now();
        let bp = generate_house(
            profile::SEED,
            era,
            cult,
            GroundPoint { x: 40, z: 40 },
            preset,
        );
        let gen_us = t0.elapsed().as_micros();

        let mut rec = BuildingRecord::new(bp);
        rec.progress = 1.0;
        let t1 = Instant::now();
        let built = mesh::build_meshes(&rec);
        let mesh_us = t1.elapsed().as_micros();
        let t2 = Instant::now();
        let far = mesh::raise(&rec.blueprint, &frame::Land::flat(), 1., false, false);
        let far_us = t2.elapsed().as_micros();
        let bare = mesh::raise_far(&rec.blueprint, &frame::Land::flat());
        let count = |m: &mesh::BuildingMeshes| m.shell.count_vertices() + m.roof.count_vertices();
        println!(
            "{era:?} / {cult:?} ({preset:?}): plan {gen_us} us | near {mesh_us} us, {} verts | far {far_us} us, {} verts | bare {} verts",
            count(&built),
            count(&far),
            count(&bare),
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
        let lacks = active.lacks();
        if !lacks.is_empty() && active.progress >= active.reach() {
            return format!(
                "\n{}: perlu {}   (B Ubah denah)",
                active.blueprint.name,
                materials::words(lacks)
            );
        }
        return format!(
            "\nMembangun {}: {:.0}% ({})   (B Bangun)",
            active.blueprint.name,
            active.progress * 100.0,
            active.phase().label_id()
        );
    }
    if !village.ledger.is_empty() {
        return format!(
            "\nDesa: {} bangunan selesai   (B Denah)",
            village.ledger.len()
        );
    }
    "\nB  Denah rumah".into()
}
