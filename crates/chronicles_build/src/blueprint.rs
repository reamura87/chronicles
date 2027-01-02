//! Architectural blueprint ("blue paper") data model.
//!
//! Coordinates on a blueprint are integer 1-metre cells `(gx, gz)` with
//! `0 <= gx < width` and `0 <= gz < depth`. In world decimetres (`GroundPoint`),
//! cell `(gx, gz)` covers `[origin.x + gx*10 ..= origin.x + (gx+1)*10]` along X
//! and `[origin.z + gz*10 ..= origin.z + (gz+1)*10]` along Z.

use crate::sacred::Purpose;
use chronicles_core::{GroundPoint, WalkRect};
use chronicles_mind::culture::CultureKey;
use chronicles_mind::era::Era;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Maximum drafting canvas width/depth in metres.
pub const MAX_GRID: i8 = 20;
/// Existing town generators position their lots around a ten-metre canvas.
pub(crate) const PRESET_GRID: i8 = 10;

/// Stable persistent identifier for a village building (never a Bevy Entity).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct BuildingId(pub u64);

/// Room function painted on a blueprint cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RoomKind {
    Hall,
    Bedroom,
    Kitchen,
    Study,
    Storage,
    Porch,
}

impl RoomKind {
    pub const ALL: [RoomKind; 6] = [
        RoomKind::Hall,
        RoomKind::Bedroom,
        RoomKind::Kitchen,
        RoomKind::Study,
        RoomKind::Storage,
        RoomKind::Porch,
    ];

    pub fn label_id(self) -> &'static str {
        match self {
            RoomKind::Hall => "Ruang Utama",
            RoomKind::Bedroom => "Kamar Tidur",
            RoomKind::Kitchen => "Dapur",
            RoomKind::Study => "Ruang Belajar",
            RoomKind::Storage => "Gudang",
            RoomKind::Porch => "Beranda",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            RoomKind::Hall => "H",
            RoomKind::Bedroom => "B",
            RoomKind::Kitchen => "K",
            RoomKind::Study => "S",
            RoomKind::Storage => "G",
            RoomKind::Porch => "P",
        }
    }

    /// True if this cell is enclosed interior space under the main roof.
    pub fn is_indoor(self) -> bool {
        !matches!(self, RoomKind::Porch)
    }
}

/// Orientation of a wall edge on the blueprint grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WallAxis {
    /// Runs east-west along the north edge of cell `(x, z)` (separates `(x, z-1)` and `(x, z)`).
    Horizontal,
    /// Runs north-south along the west edge of cell `(x, z)` (separates `(x-1, z)` and `(x, z)`).
    Vertical,
}

/// Unique edge coordinate on the blueprint grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct WallEdge {
    pub axis: WallAxis,
    pub x: i8,
    pub z: i8,
}

impl WallEdge {
    pub fn north(x: i8, z: i8) -> Self {
        Self {
            axis: WallAxis::Horizontal,
            x,
            z,
        }
    }

    pub fn south(x: i8, z: i8) -> Self {
        Self {
            axis: WallAxis::Horizontal,
            x,
            z: z + 1,
        }
    }

    pub fn west(x: i8, z: i8) -> Self {
        Self {
            axis: WallAxis::Vertical,
            x,
            z,
        }
    }

    pub fn east(x: i8, z: i8) -> Self {
        Self {
            axis: WallAxis::Vertical,
            x: x + 1,
            z,
        }
    }

    /// The two cells separated by this edge.
    pub fn neighbors(self) -> [(i8, i8); 2] {
        match self.axis {
            WallAxis::Horizontal => [(self.x, self.z - 1), (self.x, self.z)],
            WallAxis::Vertical => [(self.x - 1, self.z), (self.x, self.z)],
        }
    }
}

/// Architectural treatment of a wall edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WallKind {
    /// Solid structural wall (blocks movement).
    Solid,
    /// Walkable doorway with frame and door leaf.
    Doorway,
    /// Wall with an era-styled window opening (blocks movement).
    Window,
    /// Open archway or colonnade (walkable).
    Arch,
}

impl WallKind {
    pub fn is_passable(self) -> bool {
        matches!(self, WallKind::Doorway | WallKind::Arch)
    }

    pub fn cycle(self) -> Option<WallKind> {
        match self {
            WallKind::Solid => Some(WallKind::Doorway),
            WallKind::Doorway => Some(WallKind::Window),
            WallKind::Window => Some(WallKind::Arch),
            WallKind::Arch => None,
        }
    }
}

/// Roof silhouette chosen by the player or left to the AI era/culture grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RoofStyle {
    #[default]
    Auto,
    Gable,
    Hip,
    SteepThatch,
    DomedYurt,
    FlatModern,
}

impl RoofStyle {
    pub const ALL: [RoofStyle; 6] = [
        RoofStyle::Auto,
        RoofStyle::Gable,
        RoofStyle::Hip,
        RoofStyle::SteepThatch,
        RoofStyle::DomedYurt,
        RoofStyle::FlatModern,
    ];

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&r| r == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn label_id(self) -> &'static str {
        match self {
            RoofStyle::Auto => "Otomatis (Era/Budaya)",
            RoofStyle::Gable => "Pelana (Gable)",
            RoofStyle::Hip => "Limasan (Hip)",
            RoofStyle::SteepThatch => "Curam (Ijuk/Jerami)",
            RoofStyle::DomedYurt => "Kubah (Yurt)",
            RoofStyle::FlatModern => "Datar Modern",
        }
    }
}

/// Cardinal facing for furniture and exterior props.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Facing {
    North,
    East,
    #[default]
    South,
    West,
}

impl Facing {
    pub fn yaw(self) -> f32 {
        match self {
            Facing::South => 0.0,
            Facing::East => std::f32::consts::FRAC_PI_2,
            Facing::North => std::f32::consts::PI,
            Facing::West => -std::f32::consts::FRAC_PI_2,
        }
    }

    pub fn turn(self) -> Self {
        match self {
            Facing::North => Facing::East,
            Facing::East => Facing::South,
            Facing::South => Facing::West,
            Facing::West => Facing::North,
        }
    }
}

/// Interior and exterior architectural fixtures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FixtureKind {
    // Interior
    Bed,
    Table,
    Chair,
    Hearth,
    Desk,
    Shelf,
    Rug,
    Lamp,
    Chest,
    // Exterior
    PorchSteps,
    Lantern,
    Planter,
    Bench,
    Chimney,
}

impl FixtureKind {
    pub const INTERIOR: [FixtureKind; 9] = [
        FixtureKind::Bed,
        FixtureKind::Table,
        FixtureKind::Chair,
        FixtureKind::Hearth,
        FixtureKind::Desk,
        FixtureKind::Shelf,
        FixtureKind::Rug,
        FixtureKind::Lamp,
        FixtureKind::Chest,
    ];

    pub const EXTERIOR: [FixtureKind; 5] = [
        FixtureKind::PorchSteps,
        FixtureKind::Lantern,
        FixtureKind::Planter,
        FixtureKind::Bench,
        FixtureKind::Chimney,
    ];

    pub fn is_exterior(self) -> bool {
        matches!(
            self,
            FixtureKind::PorchSteps
                | FixtureKind::Lantern
                | FixtureKind::Planter
                | FixtureKind::Bench
                | FixtureKind::Chimney
        )
    }

    pub fn label_id(self) -> &'static str {
        match self {
            FixtureKind::Bed => "Tempat Tidur",
            FixtureKind::Table => "Meja",
            FixtureKind::Chair => "Kursi",
            FixtureKind::Hearth => "Tungku/Perapian",
            FixtureKind::Desk => "Meja Belajar",
            FixtureKind::Shelf => "Rak Buku/Simpan",
            FixtureKind::Rug => "Karpet",
            FixtureKind::Lamp => "Lampu Dalam",
            FixtureKind::Chest => "Peti",
            FixtureKind::PorchSteps => "Tangga Masuk",
            FixtureKind::Lantern => "Lentera Luar",
            FixtureKind::Planter => "Pot/Taman",
            FixtureKind::Bench => "Bangku Teras",
            FixtureKind::Chimney => "Cerobong",
        }
    }
}

/// Placed interior or exterior architectural fixture on a blueprint cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub kind: FixtureKind,
    pub cell: (i8, i8),
    pub facing: Facing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlueprintError {
    EmptyFootprint,
    GridOutOfBounds,
    MissingExteriorDoorway,
    UnreachableInterior,
    UnsupportedFloor,
    BlockedStairs,
    UnreachableDeck,
    StairConflict,
    UnsupportedDeck,
    UpperExit,
    TooManyFloors,
    OverlapsExisting,
}

impl std::fmt::Display for BlueprintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlueprintError::EmptyFootprint => write!(f, "Denah belum memiliki lantai/ruang"),
            BlueprintError::GridOutOfBounds => write!(f, "Ukuran denah di luar batas"),
            BlueprintError::MissingExteriorDoorway => {
                write!(f, "Bangunan butuh minimal satu pintu masuk dari luar")
            }
            BlueprintError::UnreachableInterior => {
                write!(f, "Ada ruang dalam yang tertutup tanpa pintu penghubung")
            }
            BlueprintError::UnsupportedFloor => {
                write!(f, "Lantai atas perlu ruang penopang tepat di bawahnya")
            }
            BlueprintError::BlockedStairs => write!(
                f,
                "Sisakan 4 petak lurus di sisi dinding dan ruang di kedua ujung tangga"
            ),
            BlueprintError::UnreachableDeck => {
                write!(
                    f,
                    "Buka jalur dari setiap bagian balkon ke pintu atau lengkung"
                )
            }
            BlueprintError::StairConflict => {
                write!(f, "Pisahkan kedua tangga dan sisakan jalur antarakses")
            }
            BlueprintError::UnsupportedDeck => {
                write!(f, "Tambahkan tiang pengganti di dekat tepi yang menjorok")
            }
            BlueprintError::UpperExit => {
                write!(f, "Pintu lantai atas harus menuju ruangan atau balkon")
            }
            BlueprintError::TooManyFloors => write!(f, "Bangunan dapat memiliki 1 sampai 4 lantai"),
            BlueprintError::OverlapsExisting => {
                write!(f, "Lokasi menumpuk dengan bangunan yang sudah ada")
            }
        }
    }
}

/// An exterior entrance edge together with its indoor and outdoor cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DoorEntry {
    pub edge: WallEdge,
    pub inside: (i8, i8),
    pub outside: (i8, i8),
}

/// Complete architectural blueprint ("blue paper").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub id: BuildingId,
    pub name: String,
    /// World position of local (0, 0) in decimetres.
    pub origin: GroundPoint,
    #[serde(default, skip_serializing_if = "crate::Bearing::straight")]
    pub bearing: crate::Bearing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frontage: Option<Box<crate::Frontage>>,
    pub width: i8,
    pub depth: i8,
    pub era: Era,
    pub culture: CultureKey,
    pub seed: u64,
    pub roof: RoofStyle,
    /// The ground plan is stored inline. Generated towns and old saves can
    /// still derive their upper rooms when no explicit plans are present.
    #[serde(default = "one")]
    pub floors: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "shared_levels")]
    pub upper: Vec<std::sync::Arc<crate::storeys::StoreyPlan>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stair: Option<crate::Flight>,
    /// Overrides for the runs leaving floors two and three. Older plans
    /// repeat the first run and need no additional data.
    #[serde(default, skip_serializing_if = "no_overrides")]
    pub(crate) additional_stairs: [Option<crate::Flight>; 2],
    /// A one-storey view shares the source's custom rail and post choices.
    #[serde(skip)]
    pub(crate) view: Option<(
        std::sync::Arc<crate::storeys::StoreyPlan>,
        Option<crate::Flight>,
    )>,
    /// What it is for. Older saves know only homes.
    #[serde(default)]
    pub purpose: Purpose,
    #[serde(with = "map_entries")]
    pub cells: BTreeMap<(i8, i8), RoomKind>,
    #[serde(with = "map_entries")]
    pub walls: BTreeMap<WallEdge, WallKind>,
    pub fixtures: Vec<Fixture>,
    #[serde(default)]
    pub design_notes: Vec<String>,
}

// Only the plans are persistent. Sharing snapshots is a runtime detail.
mod shared_levels {
    use crate::storeys::StoreyPlan;
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;
    pub fn serialize<S: Serializer>(levels: &[Arc<StoreyPlan>], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(levels.iter().map(Arc::as_ref))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Arc<StoreyPlan>>, D::Error> {
        let plans = Vec::<StoreyPlan>::deserialize(d)?;
        if plans.len() >= usize::from(crate::storeys::MAX_FLOORS) {
            return Err(serde::de::Error::custom("Too many storeys"));
        }
        Ok(plans.into_iter().map(Arc::new).collect())
    }
}

fn no_overrides(v: &[Option<crate::Flight>; 2]) -> bool {
    v.iter().all(Option::is_none)
}

fn one() -> u8 {
    1
}

pub(crate) mod map_entries {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<K, V, S>(map: &BTreeMap<K, V>, serializer: S) -> Result<S::Ok, S::Error>
    where
        K: Serialize,
        V: Serialize,
        S: Serializer,
    {
        let entries: Vec<(&K, &V)> = map.iter().collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        K: Ord + Deserialize<'de>,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let entries: Vec<(K, V)> = Vec::deserialize(deserializer)?;
        Ok(entries.into_iter().collect())
    }
}

impl Blueprint {
    pub fn blank(origin: GroundPoint, era: Era, culture: CultureKey, seed: u64) -> Self {
        let snapped = GroundPoint {
            x: (origin.x / 10) * 10,
            z: (origin.z / 10) * 10,
        };
        Self {
            id: BuildingId(0),
            name: "Rumah Baru".into(),
            origin: snapped,
            bearing: crate::Bearing::default(),
            frontage: None,
            width: MAX_GRID,
            depth: MAX_GRID,
            era,
            culture,
            seed,
            roof: RoofStyle::Auto,
            floors: 1,
            upper: Vec::new(),
            stair: None,
            additional_stairs: [None; 2],
            view: None,
            purpose: Purpose::Home,
            cells: BTreeMap::new(),
            walls: BTreeMap::new(),
            fixtures: Vec::new(),
            design_notes: Vec::new(),
        }
    }

    pub fn in_canvas(&self, x: i8, z: i8) -> bool {
        x >= 0
            && z >= 0
            && x < self.width
            && z < self.depth
            && self.frontage.as_ref().is_none_or(|f| {
                let (_, _, a, b) = f.span(i32::from(x), i32::from(z));
                a.max(b) <= i32::from(MAX_GRID)
            })
    }

    /// Paint a room cell and auto-update perimeter solid walls for convenience
    /// (preserving any existing doorways/windows/arches).
    pub fn paint_cell(&mut self, x: i8, z: i8, kind: RoomKind) {
        if !self.in_canvas(x, z) {
            return;
        }
        let old = self.cells.insert((x, z), kind);
        if self.upper_view() && kind == RoomKind::Porch && old.is_some_and(|r| r.is_indoor()) {
            // Replace the former facade with an open balustrade.
            for e in [
                WallEdge::north(x, z),
                WallEdge::south(x, z),
                WallEdge::west(x, z),
                WallEdge::east(x, z),
            ] {
                if e.neighbors().iter().any(|c| !self.cells.contains_key(c)) {
                    self.walls.remove(&e);
                }
            }
        }
        self.sync_cell_walls(x, z);
    }

    /// Erase a room cell and clean up orphaned walls & fixtures.
    pub fn erase_cell(&mut self, x: i8, z: i8) {
        self.cells.remove(&(x, z));
        self.fixtures
            .retain(|f| f.cell != (x, z) || f.kind.is_exterior());
        self.prune_orphaned_walls();
        for (nx, nz) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
            if self.cells.contains_key(&(nx, nz)) {
                self.sync_cell_walls(nx, nz);
            }
        }
    }

    /// A drag in the editor removes all fixtures in the selected area.
    /// Prune once per stroke and close only newly exposed boundaries so
    /// hand-drawn partitions in the surviving rooms are left intact.
    pub fn erase_region(&mut self, from: (i8, i8), to: (i8, i8)) {
        let xs = from.0.min(to.0)..=from.0.max(to.0);
        let zs = from.1.min(to.1)..=from.1.max(to.1);
        let selected = |(x, z)| xs.contains(&x) && zs.contains(&z);
        self.fixtures.retain(|item| !selected(item.cell));
        let upper = self.upper_view();
        let cells = &self.cells;
        for &(x, z) in cells.keys().filter(|&&p| selected(p)) {
            for edge in [
                WallEdge::north(x, z),
                WallEdge::south(x, z),
                WallEdge::west(x, z),
                WallEdge::east(x, z),
            ] {
                if edge
                    .neighbors()
                    .iter()
                    .any(|&p| !selected(p) && cells.get(&p).is_some_and(|r| r.is_indoor()))
                {
                    let wall = self.walls.entry(edge).or_insert(WallKind::Solid);
                    if wall.is_passable() && (upper || cells[&(x, z)].is_indoor()) {
                        *wall = WallKind::Solid;
                    }
                }
            }
        }
        self.cells.retain(|&p, _| !selected(p));
        self.prune_orphaned_walls();
    }

    fn sync_cell_walls(&mut self, x: i8, z: i8) {
        let Some(&kind) = self.cells.get(&(x, z)) else {
            return;
        };
        for edge in [
            WallEdge::north(x, z),
            WallEdge::south(x, z),
            WallEdge::west(x, z),
            WallEdge::east(x, z),
        ] {
            let [a, b] = edge.neighbors();
            let other = if a == (x, z) { b } else { a };
            match self.cells.get(&other).copied() {
                None => {
                    if kind.is_indoor() {
                        self.walls.entry(edge).or_insert(WallKind::Solid);
                    }
                }
                Some(other_kind) => {
                    if other_kind == kind {
                        // Merging same room: remove default solid wall between them.
                        if self.walls.get(&edge) == Some(&WallKind::Solid) {
                            self.walls.remove(&edge);
                        }
                    } else if kind.is_indoor() != other_kind.is_indoor() {
                        // Indoor/Porch boundary gets a wall unless already open/doorway.
                        self.walls.entry(edge).or_insert(WallKind::Solid);
                    } else {
                        // Different indoor rooms get a partition wall by default.
                        self.walls.entry(edge).or_insert(WallKind::Solid);
                    }
                }
            }
        }
    }

    pub fn prune_orphaned_walls(&mut self) {
        self.walls.retain(|edge, _| {
            let [a, b] = edge.neighbors();
            self.cells.contains_key(&a) || self.cells.contains_key(&b)
        });
    }

    /// Whether an edge separates an indoor cell from outside or an outdoor porch.
    pub fn is_exterior_indoor_edge(&self, edge: WallEdge) -> bool {
        let [a, b] = edge.neighbors();
        let ia = self.cells.get(&a).is_some_and(|k| k.is_indoor());
        let ib = self.cells.get(&b).is_some_and(|k| k.is_indoor());
        ia != ib
    }

    /// Whether an edge lies on the outer boundary of the whole footprint (including porch).
    pub fn is_outer_boundary(&self, edge: WallEdge) -> bool {
        let [a, b] = edge.neighbors();
        self.cells.contains_key(&a) != self.cells.contains_key(&b)
    }

    /// World decimetre center of local cell `(gx, gz)`.
    pub fn cell_center(&self, gx: i8, gz: i8) -> GroundPoint {
        self.world_point(i32::from(gx) * 10 + 5, i32::from(gz) * 10 + 5)
    }

    /// Bounds before turning, for local geometry and the editor.
    pub fn layout_rect(&self, pad: i32) -> Option<WalkRect> {
        let mut min_x = i8::MAX;
        let mut max_x = i8::MIN;
        let mut min_z = i8::MAX;
        let mut max_z = i8::MIN;
        for &(x, z) in self.projected_cells() {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_z = min_z.min(z);
            max_z = max_z.max(z);
        }
        if min_x > max_x {
            return None;
        }
        Some(WalkRect {
            min: GroundPoint {
                x: self.origin.x + i32::from(min_x) * 10 - pad,
                z: self.origin.z + i32::from(min_z) * 10 - pad,
            },
            max: GroundPoint {
                x: self.origin.x + (i32::from(max_x) + 1) * 10 + pad,
                z: self.origin.z + (i32::from(max_z) + 1) * 10 + pad,
            },
        })
    }

    /// Bounding box in local cell coordinates `(min_x, min_z, max_x, max_z)` inclusive for indoor cells.
    pub fn indoor_cell_bounds(&self) -> Option<(i8, i8, i8, i8)> {
        let mut min_x = i8::MAX;
        let mut max_x = i8::MIN;
        let mut min_z = i8::MAX;
        let mut max_z = i8::MIN;
        for (&(x, z), &kind) in &self.cells {
            if !kind.is_indoor() {
                continue;
            }
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_z = min_z.min(z);
            max_z = max_z.max(z);
        }
        (min_x <= max_x).then_some((min_x, min_z, max_x, max_z))
    }

    /// True if `point` (in world decimetres) falls on any painted cell of this building.
    pub fn contains_point(&self, point: GroundPoint) -> bool {
        let (gx, gz) = self.cell_at(point);
        i8::try_from(gx)
            .ok()
            .zip(i8::try_from(gz).ok())
            .is_some_and(|c| self.cells.contains_key(&c))
    }

    /// True if `point` is specifically inside an indoor (roofed) cell.
    pub fn inside_indoor(&self, point: GroundPoint) -> bool {
        let (gx, gz) = self.cell_at(point);
        i8::try_from(gx)
            .ok()
            .zip(i8::try_from(gz).ok())
            .and_then(|c| self.cells.get(&c))
            .is_some_and(|k| k.is_indoor())
    }

    /// All exterior entry edges (either `Doorway` or `Arch` or open edge into an indoor cell).
    pub fn exterior_entries(&self) -> Vec<DoorEntry> {
        let mut out = Vec::new();
        for (&(x, z), &kind) in &self.cells {
            if !kind.is_indoor() {
                continue;
            }
            for (edge, outside) in [
                (WallEdge::north(x, z), (x, z - 1)),
                (WallEdge::south(x, z), (x, z + 1)),
                (WallEdge::west(x, z), (x - 1, z)),
                (WallEdge::east(x, z), (x + 1, z)),
            ] {
                let is_out = self.cells.get(&outside).is_none_or(|k| !k.is_indoor());
                if !is_out {
                    continue;
                }
                let passable = self.walls.get(&edge).is_none_or(|w| w.is_passable());
                if passable {
                    out.push(DoorEntry {
                        edge,
                        inside: (x, z),
                        outside,
                    });
                }
            }
        }
        out
    }

    /// Primary indoor walkable point (center of Hall, or first reachable indoor cell).
    pub fn primary_interior_point(&self) -> Option<GroundPoint> {
        let mut halls: Vec<(i8, i8)> = self
            .cells
            .iter()
            .filter(|(_, k)| **k == RoomKind::Hall)
            .map(|(&c, _)| c)
            .collect();
        if halls.is_empty() {
            halls = self
                .cells
                .iter()
                .filter(|(_, k)| k.is_indoor())
                .map(|(&c, _)| c)
                .collect();
        }
        if halls.is_empty() {
            return None;
        }
        // Pick the cell closest to the centroid that does not hold a bulky fixture.
        let cx = halls.iter().map(|c| f32::from(c.0)).sum::<f32>() / halls.len() as f32;
        let cz = halls.iter().map(|c| f32::from(c.1)).sum::<f32>() / halls.len() as f32;
        let full = self.full_cells();
        let free = |cell: (i8, i8)| !full.contains(&cell);
        halls
            .iter()
            .copied()
            .min_by(|a, b| {
                let fa = u8::from(!free(*a));
                let fb = u8::from(!free(*b));
                let da = (f32::from(a.0) - cx).hypot(f32::from(a.1) - cz);
                let db = (f32::from(b.0) - cx).hypot(f32::from(b.1) - cz);
                fa.cmp(&fb).then_with(|| da.total_cmp(&db))
            })
            .map(|(x, z)| self.cell_center(x, z))
    }

    /// All distinct indoor walkable cell centers, without those that
    /// furniture fills, sorted deterministically (Bedroom, Hall, Study,
    /// Kitchen, then Storage).
    pub fn interior_walk_points(&self) -> Vec<GroundPoint> {
        let full = self.full_cells();
        let room_rank = |kind: RoomKind| -> u8 {
            match kind {
                RoomKind::Bedroom => 0,
                RoomKind::Hall => 1,
                RoomKind::Study => 2,
                RoomKind::Kitchen => 3,
                RoomKind::Storage => 4,
                RoomKind::Porch => 5,
            }
        };
        let mut cells: Vec<((i8, i8), RoomKind)> = self
            .cells
            .iter()
            .filter(|(_, k)| k.is_indoor())
            .map(|(&c, &k)| (c, k))
            .collect();
        // Nobody stands in a bed or on a table.
        if cells.iter().any(|(c, _)| !full.contains(c)) {
            cells.retain(|(c, _)| !full.contains(c));
        }
        cells.sort_by_key(|&(c, k)| (room_rank(k), c.0, c.1));
        cells
            .into_iter()
            .map(|((x, z), _)| self.cell_center(x, z))
            .collect()
    }

    /// Porch center if painted, otherwise the exterior tile outside the first doorway.
    pub fn porch_or_yard_point(&self) -> Option<GroundPoint> {
        if let Some((&(x, z), _)) = self
            .cells
            .iter()
            .filter(|(_, k)| **k == RoomKind::Porch)
            .min_by_key(|&(&(x, z), _)| (z, x))
        {
            return Some(self.cell_center(x, z));
        }
        self.exterior_entries()
            .into_iter()
            .next()
            .map(|entry| self.cell_center(entry.outside.0, entry.outside.1))
    }

    /// Validate footprint, bounds, exterior entrance, and interior connectivity.
    pub fn validate(&self) -> Result<(), BlueprintError> {
        if self.frontage.as_ref().is_some_and(|f| !f.valid())
            || !self.bearing.valid()
            || self.width <= 0
            || self.depth <= 0
            || self.width > MAX_GRID
            || self.depth > MAX_GRID
        {
            return Err(BlueprintError::GridOutOfBounds);
        }
        if self.cells.is_empty() || !self.cells.values().any(|k| k.is_indoor()) {
            return Err(BlueprintError::EmptyFootprint);
        }
        for &(x, z) in self.cells.keys() {
            if !self.in_canvas(x, z) {
                return Err(BlueprintError::GridOutOfBounds);
            }
        }
        let entries = self.exterior_entries();
        if entries.is_empty() {
            return Err(BlueprintError::MissingExteriorDoorway);
        }
        // BFS from every exterior entry cell across passable interior edges.
        let mut seen = BTreeSet::new();
        let mut queue = VecDeque::new();
        for entry in entries {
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
                if !self.cells.get(&next).is_some_and(|k| k.is_indoor()) {
                    continue;
                }
                if self.walls.get(&edge).is_some_and(|w| !w.is_passable()) {
                    continue;
                }
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        let indoor_count = self.cells.values().filter(|k| k.is_indoor()).count();
        if seen.len() != indoor_count {
            return Err(BlueprintError::UnreachableInterior);
        }
        self.validate_storeys()
    }

    /// World-space bounding boxes `(center_x, center_z, half_x, height, half_z)` of
    /// solid exterior walls for camera collision (`cinema.rs`).
    pub fn wall_boxes_metres(&self, wall_height: f32) -> Vec<([f32; 2], [f32; 3])> {
        let mut out = Vec::new();
        for (&edge, &kind) in &self.walls {
            if kind.is_passable() {
                continue;
            }
            let x0 = self.origin.x as f32 * 0.1;
            let z0 = self.origin.z as f32 * 0.1;
            let [c, s] = self.bearing.unit();
            let (dx, dz, w, d) = match edge.axis {
                WallAxis::Horizontal => (0.5, 0., 0.55, 0.16),
                WallAxis::Vertical => (0., 0.5, 0.16, 0.55),
            };
            let (x, z) = (f32::from(edge.x) + dx, f32::from(edge.z) + dz);
            let center = [x0 + c * x - s * z, z0 + s * x + c * z];
            let extent = [
                c.abs() * w + s.abs() * d,
                wall_height,
                s.abs() * w + c.abs() * d,
            ];
            out.push((center, extent));
        }
        out
    }
}
