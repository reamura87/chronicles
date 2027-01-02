//! Deterministic AI Architectural Composer.
//!
//! Takes either a blank canvas (auto-generating a culturally & historically
//! coherent floor plan) or a player's Sims-like blueprint sketch, and completes
//! perimeter walls, doorways, room connectors, windows, interior furnishings,
//! exterior fixtures, and architectural rationale adapted to `(Era, CultureKey)`.
//!
//! Also accepts optional structured `AiPlanProposal` JSON produced by a local
//! LLM (`chronicles_voice`), validating and realizing it through the same rules
//! so the simulation remains deterministic and coherent with or without an LLM.

use crate::blueprint::{
    Blueprint, DoorEntry, Facing, Fixture, FixtureKind, RoofStyle, RoomKind, WallAxis, WallEdge,
    WallKind,
};
use crate::mix;
use crate::style::{FoundationKind, style_for};
use chronicles_core::GroundPoint;
use chronicles_mind::culture::{CultureKey, culture as culture_info};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// High-level building archetype for AI auto-design on the blue paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HousePreset {
    #[default]
    Cottage,
    FamilyHome,
    ScholarHome,
    VillageHall,
    Lodge,
}

impl HousePreset {
    pub const ALL: [HousePreset; 5] = [
        HousePreset::Cottage,
        HousePreset::FamilyHome,
        HousePreset::ScholarHome,
        HousePreset::VillageHall,
        HousePreset::Lodge,
    ];

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&p| p == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn label_id(self) -> &'static str {
        match self {
            HousePreset::Cottage => "Rumah Sederhana",
            HousePreset::FamilyHome => "Rumah Keluarga",
            HousePreset::ScholarHome => "Rumah Cendekia",
            HousePreset::VillageHall => "Balai Pertemuan",
            HousePreset::Lodge => "Wisma Besar",
        }
    }
}

/// Optional structured proposal returned by a local LLM consultant.
/// Validated and realized by `apply_proposal` — never trusted raw.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPlanProposal {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub roof: Option<String>,
    #[serde(default)]
    pub rooms: Vec<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Generate a complete, culturally authentic architectural blueprint from scratch.
pub fn generate_house(
    seed: u64,
    era: Era,
    culture: CultureKey,
    origin: GroundPoint,
    preset: HousePreset,
) -> Blueprint {
    let mut bp = Blueprint::blank(origin, era, culture, seed);
    let style = style_for(era, culture);

    let prehistoric = era == Era::Paleolithic;
    // Choose footprint dimensions & room zoning tailored to preset + era + culture.
    let has_porch = !prehistoric
        && (matches!(
            style.foundation,
            FoundationKind::Stilts | FoundationKind::StonePlinth
        ) || matches!(culture, CultureKey::BlueWave | CultureKey::JungleRoots)
            || matches!(era, Era::Modern | Era::Renaissance));

    match preset {
        HousePreset::Cottage => {
            // 4x4 indoor (x=2..6, z=2..6) + optional south porch
            for x in 2..6 {
                for z in 2..6 {
                    let room = if x >= 4 && z < 4 {
                        RoomKind::Bedroom
                    } else if x < 4 && z < 4 {
                        RoomKind::Kitchen
                    } else {
                        RoomKind::Hall
                    };
                    bp.paint_cell(x, z, room);
                }
            }
            if has_porch {
                for x in 3..5 {
                    bp.paint_cell(x, 6, RoomKind::Porch);
                }
            }
            bp.name = default_house_name(era, culture, preset, seed);
        }
        HousePreset::FamilyHome => {
            // 6x5 indoor (x=1..7, z=2..7) with Hall, Bedroom, Kitchen, Storage/Study
            for x in 1..7 {
                for z in 2..7 {
                    let room = if x <= 2 && z <= 4 {
                        RoomKind::Bedroom
                    } else if x >= 5 && z <= 4 {
                        if era >= Era::Classical {
                            RoomKind::Study
                        } else {
                            RoomKind::Storage
                        }
                    } else if x >= 5 && z >= 5 {
                        RoomKind::Kitchen
                    } else {
                        RoomKind::Hall
                    };
                    bp.paint_cell(x, z, room);
                }
            }
            if has_porch {
                for x in 2..6 {
                    bp.paint_cell(x, 7, RoomKind::Porch);
                }
            }
            bp.name = default_house_name(era, culture, preset, seed);
        }
        HousePreset::ScholarHome => {
            // L-shaped architectural plan with generous Study & Courtyard-like Porch
            for x in 1..7 {
                for z in 2..6 {
                    let room = if x >= 4 {
                        if prehistoric {
                            RoomKind::Storage
                        } else {
                            RoomKind::Study
                        }
                    } else if z <= 3 {
                        RoomKind::Bedroom
                    } else {
                        RoomKind::Hall
                    };
                    bp.paint_cell(x, z, room);
                }
            }
            for x in 1..4 {
                bp.paint_cell(x, 6, RoomKind::Kitchen);
            }
            if !prehistoric {
                for x in 4..7 {
                    bp.paint_cell(x, 6, RoomKind::Porch);
                }
            }
            bp.name = default_house_name(era, culture, preset, seed);
        }
        HousePreset::Lodge => {
            bp.name = default_house_name(era, culture, preset, seed);
            for x in 1..=14 {
                for z in 1..=12 {
                    let room = match (x, z) {
                        (1..=4, 1..=5) => RoomKind::Kitchen,
                        (11..=14, 1..=5) => RoomKind::Storage,
                        _ => RoomKind::Hall,
                    };
                    bp.paint_cell(x, z, room);
                }
            }
            bp.walls.insert(WallEdge::south(8, 12), WallKind::Doorway);
            // Leave the west side of the hall free for a flight.
            adapt_plan(&mut bp, Some(&|x, z| x > 2 || z < 6));
            if bp.add_storey().is_ok() {
                lodge_rooms(&mut bp);
                // Only the one-storey version needs a bed in the hall.
                bp.fixtures.retain(|item| item.kind != FixtureKind::Bed);
            }
            return bp;
        }
        HousePreset::VillageHall => {
            // Grand 6x6 meeting hall with front colonnade porch (communal fire lodge in Paleolithic)
            for x in 1..7 {
                for z in 1..7 {
                    let room = if z == 1 && x <= 2 {
                        RoomKind::Storage
                    } else if z == 1 && x >= 5 {
                        if prehistoric {
                            RoomKind::Storage
                        } else {
                            RoomKind::Study
                        }
                    } else {
                        RoomKind::Hall
                    };
                    bp.paint_cell(x, z, room);
                }
            }
            if !prehistoric {
                for x in 2..6 {
                    bp.paint_cell(x, 7, RoomKind::Porch);
                }
            }
            bp.name = default_house_name(era, culture, preset, seed);
        }
    }

    adapt_to_era_culture(&mut bp);
    bp
}

/// The guest room is in the wing opposite the stair. The shorter wing
/// ends in a flat roof above the hall. Both plans remain ordinary rooms.
fn lodge_rooms(bp: &mut Blueprint) {
    let Some(f) = bp.stair else {
        return;
    };
    let steps = f.cells();
    let west = steps[0].0 + steps[3].0 <= 15;
    let x = |i| if west { i } else { 15 - i };
    let mut up = bp.storey(1);
    up.erase_region((x(11), 8), (x(14), 12));
    for i in 11..=14 {
        for z in 1..=5 {
            up.paint_cell(x(i), z, RoomKind::Bedroom);
        }
    }
    let door = WallEdge::south(x(12), 5);
    up.walls.insert(door, WallKind::Doorway);
    let clearance = BTreeSet::from(door.neighbors());
    furnish_rooms(&mut up, &clearance, Some(&|x, z| !f.reserved((x, z))));
    bp.replace_storey(1, up)
        .expect("the lodge has its upper hall");
}

/// Apply an optional LLM architectural proposal onto a blueprint and run the
/// deterministic AI composer to guarantee valid, walkable, era-authentic layout.
pub fn apply_proposal(bp: &mut Blueprint, proposal: &AiPlanProposal) {
    let preset = match proposal
        .preset
        .as_deref()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some(s) if s.contains("family") || s.contains("keluarga") => HousePreset::FamilyHome,
        Some(s) if s.contains("scholar") || s.contains("study") || s.contains("belajar") => {
            HousePreset::ScholarHome
        }
        Some(s) if s.contains("hall") || s.contains("balai") => HousePreset::VillageHall,
        _ => HousePreset::Cottage,
    };

    if bp.cells.is_empty() {
        let (origin, bearing) = (bp.origin, bp.bearing);
        *bp = generate_house(bp.seed, bp.era, bp.culture, bp.origin, preset);
        bp.origin = origin;
        bp.bearing = bearing;
    }

    if let Some(roof) = proposal.roof.as_deref() {
        let low = roof.to_ascii_lowercase();
        bp.roof = if low.contains("flat") || low.contains("datar") || low.contains("modern") {
            RoofStyle::FlatModern
        } else if low.contains("yurt") || low.contains("dome") || low.contains("kubah") {
            RoofStyle::DomedYurt
        } else if low.contains("thatch") || low.contains("curam") || low.contains("ijuk") {
            RoofStyle::SteepThatch
        } else if low.contains("hip") || low.contains("limasan") {
            RoofStyle::Hip
        } else if low.contains("gable") || low.contains("pelana") {
            RoofStyle::Gable
        } else {
            RoofStyle::Auto
        };
    }

    // Honor requested rooms by upgrading an interior room zone if possible.
    let wants_study = proposal.rooms.iter().any(|r| {
        r.to_ascii_lowercase().contains("study") || r.to_ascii_lowercase().contains("belajar")
    });
    if wants_study && !bp.cells.values().any(|&k| k == RoomKind::Study) {
        for kind in bp.cells.values_mut() {
            if *kind == RoomKind::Storage {
                *kind = RoomKind::Study;
                break;
            }
        }
    }

    adapt_to_era_culture(bp);

    if let Some(name) = proposal
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        bp.name = name.chars().take(36).collect();
    }
    if let Some(note) = proposal
        .note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        bp.design_notes.insert(0, format!("AI: {note}"));
    }
}

/// Analyze any blueprint (player-sketched or generated) and automatically compose:
/// 1. Perimeter walls & guaranteed main entrance doorway.
/// 2. Interior room-to-room doorways/arches so every room is connected.
/// 3. Era & culture-appropriate windows on exterior walls.
/// 4. Interior furniture per room (respecting doorway & walkway clearance).
/// 5. Exterior elements (steps, lantern, chimney, planters/bench).
/// 6. Clear Indonesian architectural rationale in `design_notes`.
pub fn adapt_to_era_culture(bp: &mut Blueprint) {
    adapt_plan(bp, None);
}

pub(crate) fn adapt_plan(bp: &mut Blueprint, usable: Option<&dyn Fn(i8, i8) -> bool>) {
    // If empty, seed a compact 4x4 cottage so AI always produces a buildable house.
    if !bp.cells.values().any(|k| k.is_indoor()) {
        let (origin, bearing) = (bp.origin, bp.bearing);
        *bp = generate_house(bp.seed, bp.era, bp.culture, bp.origin, HousePreset::Cottage);
        bp.origin = origin;
        bp.bearing = bearing;
        return;
    }

    let style = style_for(bp.era, bp.culture);
    bp.prune_orphaned_walls();

    // 1. Ensure every exterior indoor edge has a wall (preserving existing doors/windows).
    let indoor_cells: Vec<(i8, i8)> = bp
        .cells
        .iter()
        .filter(|(_, k)| k.is_indoor())
        .map(|(&c, _)| c)
        .collect();

    for &(x, z) in &indoor_cells {
        for (edge, other) in [
            (WallEdge::north(x, z), (x, z - 1)),
            (WallEdge::south(x, z), (x, z + 1)),
            (WallEdge::west(x, z), (x - 1, z)),
            (WallEdge::east(x, z), (x + 1, z)),
        ] {
            match bp.cells.get(&other).copied() {
                None => {
                    bp.walls.entry(edge).or_insert(WallKind::Solid);
                }
                Some(RoomKind::Porch) => {
                    bp.walls.entry(edge).or_insert(WallKind::Solid);
                }
                Some(other_kind) => {
                    let mine = bp.cells[&(x, z)];
                    if mine != other_kind {
                        bp.walls.entry(edge).or_insert(WallKind::Solid);
                    }
                }
            }
        }
    }

    // 2. Guarantee at least one exterior front Doorway (preferring south edge or porch boundary).
    let mut main_door: Option<DoorEntry> = bp.exterior_entries().into_iter().next();
    if main_door.is_none() {
        let size = if indoor_cells
            .iter()
            .any(|&(x, _)| x >= crate::blueprint::PRESET_GRID)
        {
            bp.width
        } else {
            crate::blueprint::PRESET_GRID
        };
        let mut candidates: Vec<(i32, DoorEntry)> = Vec::new();
        for &(x, z) in &indoor_cells {
            let room = bp.cells[&(x, z)];
            for (edge, out, dir_score) in [
                (WallEdge::south(x, z), (x, z + 1), 30),
                (WallEdge::east(x, z), (x + 1, z), 15),
                (WallEdge::west(x, z), (x - 1, z), 15),
                (WallEdge::north(x, z), (x, z - 1), 10),
            ] {
                let is_out = bp.cells.get(&out).is_none_or(|k| !k.is_indoor());
                if !is_out {
                    continue;
                }
                let porch_bonus = if bp.cells.get(&out) == Some(&RoomKind::Porch) {
                    40
                } else {
                    0
                };
                let hall_bonus = if room == RoomKind::Hall { 25 } else { 0 };
                let center_bonus = 10 - (i32::from(x) - i32::from(size / 2)).abs();
                candidates.push((
                    dir_score + porch_bonus + hall_bonus + center_bonus,
                    DoorEntry {
                        edge,
                        inside: (x, z),
                        outside: out,
                    },
                ));
            }
        }
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        if let Some((_, entry)) = candidates.first().copied() {
            bp.walls.insert(entry.edge, WallKind::Doorway);
            main_door = Some(entry);
        }
    }

    // 3. Connect any disconnected interior components with Doorways (or Arches into Hall).
    connect_interior_rooms(bp);

    // 4. Place balanced era-appropriate windows on exterior Solid walls.
    let window_cadence = match (bp.era, bp.culture) {
        (Era::Paleolithic, _) => 0, // Shelters rely on doorway & smoke hole
        (Era::Modern, _) => 1,      // Generous modern glazing
        (_, CultureKey::NorthernMist) => 3, // Smaller/fewer windows to keep warmth
        (_, CultureKey::BlueWave | CultureKey::JungleRoots) => 2, // Breezy ventilation
        _ => 2,
    };
    if window_cadence > 0 {
        let mut ext_edges: Vec<WallEdge> = bp
            .walls
            .iter()
            .filter(|(e, k)| **k == WallKind::Solid && bp.is_exterior_indoor_edge(**e))
            .map(|(&e, _)| e)
            .collect();
        ext_edges.sort();
        for (idx, edge) in ext_edges.into_iter().enumerate() {
            if bp.era == Era::Modern {
                // Place modern windows on most non-door exterior faces, skipping tight corners.
                if idx % 2 == 0 || mix(bp.seed, i64::from(edge.x), i64::from(edge.z), 41) > 0.35 {
                    bp.walls.insert(edge, WallKind::Window);
                }
            } else if idx % window_cadence == 1 {
                bp.walls.insert(edge, WallKind::Window);
            }
        }
    }

    // 5. Compute doorway threshold cells so furniture never blocks entries or room transitions.
    let mut clearance: BTreeSet<(i8, i8)> = BTreeSet::new();
    for (&edge, &kind) in &bp.walls {
        if kind.is_passable() {
            for cell in edge.neighbors() {
                clearance.insert(cell);
            }
        }
    }

    // 6. Auto-furnish interior rooms (keeping any player-placed fixtures intact, adding missing essentials).
    furnish_rooms(bp, &clearance, usable);

    // 7. Auto-compose exterior fixtures (steps at main door, lantern, chimney over hearth, planters).
    compose_exterior(bp, main_door, style.foundation);

    // 8. Build concise Indonesian architectural rationale for the Blue Paper panel.
    let cult = culture_info(bp.culture);
    let roof_label = match style.resolve_roof(bp.roof) {
        crate::style::RoofProfile::Gable => "atap pelana",
        crate::style::RoofProfile::Hip => "atap limasan",
        crate::style::RoofProfile::SteepThatch => "atap curam penahan hujan/dingin",
        crate::style::RoofProfile::DomedYurt => "atap kubah rangka ringan",
        crate::style::RoofProfile::FlatModern => "atap datar beton & kanopi modern",
    };
    let indoor_area = if bp.frontage.is_some() {
        indoor_cells
            .iter()
            .map(|&c| bp.area_of(c))
            .sum::<f32>()
            .round() as usize
    } else {
        indoor_cells.len()
    };
    let room_types: BTreeSet<RoomKind> = bp.cells.values().copied().collect();
    let glazing = if style.glass_windows {
        "jendela berkaca"
    } else if bp.era == Era::Paleolithic {
        "bukaan sirkulasi alami"
    } else {
        "jendela berdaun kayu/kisi"
    };
    bp.design_notes = vec![
        format!(
            "Zaman {} | Budaya {} ({})",
            bp.era.name().get(Lang::Id),
            cult.name.get(Lang::Id),
            cult.material.get(Lang::Id)
        ),
        format!(
            "Struktur: {}, {}, {} (luas dalam {} m2, {} zona).",
            style.summary_id(),
            roof_label,
            glazing,
            indoor_area,
            room_types.len()
        ),
        format!(
            "Interior {} perabot & akses pintu terverifikasi dapat dimasuki player/NPC.",
            bp.fixtures.iter().filter(|f| !f.kind.is_exterior()).count()
        ),
    ];
}

fn connect_interior_rooms(bp: &mut Blueprint) {
    loop {
        let entries = bp.exterior_entries();
        let Some(first_entry) = entries.first().copied() else {
            return;
        };
        let mut seen = BTreeSet::new();
        let mut queue = VecDeque::new();
        for entry in &entries {
            if seen.insert(entry.inside) {
                queue.push_back(entry.inside);
            }
        }
        while let Some((x, z)) = queue.pop_front() {
            for (edge, next) in [
                (WallEdge::north(x, z), (x, z - 1)),
                (WallEdge::south(x, z), (x, z + 1)),
                (WallEdge::west(x, z), (x - 1, z)),
                (WallEdge::east(x, z), (x + 1, z)),
            ] {
                if !bp.cells.get(&next).is_some_and(|k| k.is_indoor()) {
                    continue;
                }
                if bp.walls.get(&edge).is_some_and(|w| !w.is_passable()) {
                    continue;
                }
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }

        // Find a blocking interior wall separating a reachable cell from an unreachable indoor cell.
        let mut bridge: Option<(WallEdge, RoomKind, RoomKind)> = None;
        for &(x, z) in &seen {
            let from_kind = bp.cells[&(x, z)];
            for (edge, next) in [
                (WallEdge::south(x, z), (x, z + 1)),
                (WallEdge::east(x, z), (x + 1, z)),
                (WallEdge::north(x, z), (x, z - 1)),
                (WallEdge::west(x, z), (x - 1, z)),
            ] {
                if seen.contains(&next) {
                    continue;
                }
                if let Some(&to_kind) = bp.cells.get(&next).filter(|k| k.is_indoor()) {
                    bridge = Some((edge, from_kind, to_kind));
                    break;
                }
            }
            if bridge.is_some() {
                break;
            }
        }

        match bridge {
            Some((edge, a, b)) => {
                // Hall-to-Kitchen or Hall-to-Study gets an Arch in open/modern eras, otherwise Doorway.
                let opening = if (a == RoomKind::Hall || b == RoomKind::Hall)
                    && matches!(a, RoomKind::Kitchen | RoomKind::Hall)
                    && bp.era >= Era::Classical
                {
                    WallKind::Arch
                } else {
                    WallKind::Doorway
                };
                bp.walls.insert(edge, opening);
            }
            None => {
                let _ = first_entry;
                break;
            }
        }
    }
}

fn furnish_rooms(
    bp: &mut Blueprint,
    clearance: &BTreeSet<(i8, i8)>,
    usable: Option<&dyn Fn(i8, i8) -> bool>,
) {
    // Group indoor cells by RoomKind.
    let mut by_room: BTreeMap<RoomKind, Vec<(i8, i8)>> = BTreeMap::new();
    for (&cell, &kind) in &bp.cells {
        if kind.is_indoor()
            && usable.is_none_or(|can| can(cell.0, cell.1) && !clearance.contains(&cell))
        {
            by_room.entry(kind).or_default().push(cell);
        }
    }

    let mut occupied: BTreeSet<(i8, i8)> = bp
        .fixtures
        .iter()
        .filter(|f| {
            !f.kind.is_exterior() && !matches!(f.kind, FixtureKind::Rug | FixtureKind::Lamp)
        })
        .map(|f| f.cell)
        .collect();

    let has_kind =
        |fixtures: &[Fixture], kind: FixtureKind| fixtures.iter().any(|f| f.kind == kind);

    let pick_wall_cell = |cells: &[(i8, i8)],
                          bp: &Blueprint,
                          occupied: &BTreeSet<(i8, i8)>,
                          avoid_clear: bool|
     -> Option<((i8, i8), Facing)> {
        for &(x, z) in cells {
            if occupied.contains(&(x, z)) || (avoid_clear && clearance.contains(&(x, z))) {
                continue;
            }
            // Prefer backing against a solid wall.
            for (edge, facing) in [
                (WallEdge::north(x, z), Facing::South),
                (WallEdge::west(x, z), Facing::East),
                (WallEdge::east(x, z), Facing::West),
                (WallEdge::south(x, z), Facing::North),
            ] {
                if bp.walls.get(&edge) == Some(&WallKind::Solid) {
                    return Some(((x, z), facing));
                }
            }
        }
        // Fallback: any non-occupied cell.
        cells
            .iter()
            .copied()
            .find(|c| !occupied.contains(c) && (!avoid_clear || !clearance.contains(c)))
            .map(|c| (c, Facing::South))
    };

    // Bedroom: Bed + Chest
    if let Some(cells) = by_room.get(&RoomKind::Bedroom) {
        if !has_kind(&bp.fixtures, FixtureKind::Bed)
            && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
                .or_else(|| pick_wall_cell(cells, bp, &occupied, false))
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Bed,
                cell,
                facing,
            });
            occupied.insert(cell);
        }
        if !has_kind(&bp.fixtures, FixtureKind::Chest)
            && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Chest,
                cell,
                facing,
            });
            occupied.insert(cell);
        }
    }

    // Kitchen (or Hall if no Kitchen): Hearth + Table
    let hearth_room = by_room
        .get(&RoomKind::Kitchen)
        .or_else(|| by_room.get(&RoomKind::Hall));
    if let Some(cells) = hearth_room
        && !has_kind(&bp.fixtures, FixtureKind::Hearth)
        && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
            .or_else(|| pick_wall_cell(cells, bp, &occupied, false))
    {
        bp.fixtures.push(Fixture {
            kind: FixtureKind::Hearth,
            cell,
            facing,
        });
        occupied.insert(cell);
    }

    // Study: Desk + Shelf (especially from Classical / Bronze writing eras onward)
    if let Some(cells) = by_room.get(&RoomKind::Study) {
        if !has_kind(&bp.fixtures, FixtureKind::Desk)
            && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
                .or_else(|| pick_wall_cell(cells, bp, &occupied, false))
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Desk,
                cell,
                facing,
            });
            occupied.insert(cell);
        }
        if !has_kind(&bp.fixtures, FixtureKind::Shelf)
            && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Shelf,
                cell,
                facing,
            });
            occupied.insert(cell);
        }
    }

    // Storage: Chest + Shelf
    if let Some(cells) = by_room.get(&RoomKind::Storage)
        && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
    {
        bp.fixtures.push(Fixture {
            kind: FixtureKind::Chest,
            cell,
            facing,
        });
        occupied.insert(cell);
    }

    // Hall: Table + Chair + Rug + Lamp
    if let Some(cells) = by_room.get(&RoomKind::Hall) {
        if !has_kind(&bp.fixtures, FixtureKind::Table)
            && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Table,
                cell,
                facing,
            });
            occupied.insert(cell);
        }
        if !has_kind(&bp.fixtures, FixtureKind::Chair)
            && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Chair,
                cell,
                facing,
            });
            occupied.insert(cell);
        }
        if !has_kind(&bp.fixtures, FixtureKind::Rug)
            && let Some(&mid) = cells.get(cells.len() / 2)
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Rug,
                cell: mid,
                facing: Facing::South,
            });
        }
        if !has_kind(&bp.fixtures, FixtureKind::Lamp)
            && let Some(&mid) = cells.first()
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Lamp,
                cell: mid,
                facing: Facing::South,
            });
        }
    }

    // Ensure at least a Bed exists in a 1-room cottage.
    if !has_kind(&bp.fixtures, FixtureKind::Bed)
        && !bp
            .upper
            .iter()
            .any(|up| has_kind(&up.fixtures, FixtureKind::Bed))
        && let Some(cells) = by_room.get(&RoomKind::Hall)
        && let Some((cell, facing)) = pick_wall_cell(cells, bp, &occupied, true)
    {
        bp.fixtures.push(Fixture {
            kind: FixtureKind::Bed,
            cell,
            facing,
        });
    }
}

fn compose_exterior(bp: &mut Blueprint, main_door: Option<DoorEntry>, foundation: FoundationKind) {
    let has_kind =
        |fixtures: &[Fixture], kind: FixtureKind| fixtures.iter().any(|f| f.kind == kind);

    if let Some(DoorEntry {
        edge,
        inside,
        outside,
    }) = main_door
    {
        let facing = match edge.axis {
            WallAxis::Horizontal if outside.1 > inside.1 => Facing::South,
            WallAxis::Horizontal => Facing::North,
            WallAxis::Vertical if outside.0 > inside.0 => Facing::East,
            WallAxis::Vertical => Facing::West,
        };
        if !has_kind(&bp.fixtures, FixtureKind::PorchSteps)
            && !matches!(foundation, FoundationKind::EarthRing)
            && bp.era != Era::Paleolithic
        {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::PorchSteps,
                cell: outside,
                facing,
            });
        }
        if !has_kind(&bp.fixtures, FixtureKind::Lantern) {
            bp.fixtures.push(Fixture {
                kind: FixtureKind::Lantern,
                cell: outside,
                facing,
            });
        }
        // Add a cultural exterior touch beside the entrance (planter or bench).
        let side = match facing {
            Facing::South | Facing::North => (outside.0 + 1, outside.1),
            Facing::East | Facing::West => (outside.0, outside.1 + 1),
        };
        if !bp.cells.get(&side).is_some_and(|k| k.is_indoor()) {
            let ext_kind = match bp.culture {
                CultureKey::JungleRoots | CultureKey::RiverCurrent | CultureKey::BlueWave => {
                    FixtureKind::Planter
                }
                _ => FixtureKind::Bench,
            };
            if !has_kind(&bp.fixtures, ext_kind) {
                bp.fixtures.push(Fixture {
                    kind: ext_kind,
                    cell: side,
                    facing,
                });
            }
        }
    }

    // Place a chimney above the hearth from Iron Age through Industrial (and FirePeak/NorthernMist).
    // Paleolithic shelters vent smoke directly through the central roof smoke hole.
    if bp.era != Era::Paleolithic
        && !has_kind(&bp.fixtures, FixtureKind::Chimney)
        && (bp.era >= Era::IronAge && bp.era <= Era::Industrial
            || matches!(bp.culture, CultureKey::FirePeak | CultureKey::NorthernMist))
        && let Some(hearth) = bp.fixtures.iter().find(|f| f.kind == FixtureKind::Hearth)
    {
        bp.fixtures.push(Fixture {
            kind: FixtureKind::Chimney,
            cell: hearth.cell,
            facing: hearth.facing,
        });
    }
}

fn default_house_name(era: Era, culture: CultureKey, preset: HousePreset, seed: u64) -> String {
    let cult = culture_info(culture);
    let idx = (mix(seed, i64::from(era.index()), culture as i64, 17)
        * cult.house_words.len() as f32) as usize;
    let word = cult.house_words[idx.min(cult.house_words.len() - 1)];
    if era == Era::Paleolithic {
        let label = match preset {
            HousePreset::Cottage => "Pondok Purba",
            HousePreset::FamilyHome => "Gubuk Kulit",
            HousePreset::ScholarHome => "Pondok Batu",
            HousePreset::VillageHall => "Balai Api Suku",
            HousePreset::Lodge => "Balai Besar",
        };
        return format!("{label} {word}");
    }
    format!("{} {}", preset.label_id(), word)
}
