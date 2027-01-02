//! Engine-independent architectural blueprints ("blue paper"), era & culture
//! architectural grammar, deterministic AI layout composer, and animated
//! construction state for The Chronicles village system.
//!
//! No Bevy dependency: all spatial footprints, doorways, collision rectangles,
//! interior reachability, and construction progression live here and are tested
//! independently of rendering.

pub mod architect;
mod bearing;
pub use bearing::Bearing;
pub mod bill;
pub mod blueprint;
pub mod construction;
pub mod district;
mod frontage;
pub use frontage::Frontage;
pub mod rubble;
pub mod ruin;
pub mod sacred;
pub mod storeys;
pub mod style;
pub mod town;
pub mod walk;

pub use architect::{
    AiPlanProposal, HousePreset, adapt_to_era_culture, apply_proposal, generate_house,
};
pub use bill::bill;
pub use blueprint::{
    Blueprint, BlueprintError, BuildingId, Facing, Fixture, FixtureKind, MAX_GRID, RoofStyle,
    RoomKind, WallAxis, WallEdge, WallKind,
};
pub use construction::{BuildingRecord, ConstructionPhase, Stock};
pub use sacred::{Holy, HolyKind, Nave, Purpose};
pub use storeys::Flight;
pub use style::{ArchitecturalStyle, FoundationKind, RoofProfile, ScaffoldKind, style_for};

use chronicles_core::{GroundPoint, WalkRect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Deterministic mixer for procedural architectural variation.
pub fn mix(seed: u64, a: i64, b: i64, salt: u64) -> f32 {
    let mut v = seed
        ^ (a as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (b as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ salt.wrapping_mul(0x94d0_49bb_1331_11eb);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((v ^ (v >> 31)) >> 40) as f32 / 16_777_216.0
}

/// Persistent collection of village buildings and active construction sites.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VillageLedger {
    next_id: u64,
    pub buildings: BTreeMap<BuildingId, BuildingRecord>,
    #[serde(default, skip_serializing_if = "district::District::is_empty")]
    pub district: district::District,
}

impl VillageLedger {
    pub fn is_empty(&self) -> bool {
        self.buildings.is_empty() && self.district.is_empty()
    }

    pub fn len(&self) -> usize {
        self.buildings.len()
    }

    pub fn allocate_id(&mut self) -> BuildingId {
        self.next_id = self.next_id.saturating_add(1);
        BuildingId(self.next_id)
    }

    /// Register a validated blueprint as a new construction site.
    pub fn start_construction(
        &mut self,
        mut blueprint: Blueprint,
    ) -> Result<BuildingId, BlueprintError> {
        blueprint.validate()?;
        if self.overlaps(&blueprint) {
            return Err(BlueprintError::OverlapsExisting);
        }
        let id = self.allocate_id();
        blueprint.id = id;
        let record = BuildingRecord::new(blueprint);
        self.buildings.insert(id, record);
        Ok(id)
    }

    /// Put up a finished house of a town, whose streets keep houses apart.
    pub fn settle(&mut self, mut blueprint: Blueprint) -> Result<BuildingId, BlueprintError> {
        blueprint.validate()?;
        let id = self.allocate_id();
        blueprint.id = id;
        let mut record = BuildingRecord::new(blueprint);
        record.progress = 1.;
        self.buildings.insert(id, record);
        Ok(id)
    }

    /// Atomic batch. Roll back allocated numbers as well as records if a
    /// later footprint collides. Do not copy the rest of a generated town.
    pub fn stake_block(&mut self, plans: Vec<Blueprint>) -> Result<(), BlueprintError> {
        let before = self.next_id;
        for bp in plans {
            if let Err(e) = self.stake(bp) {
                while self.next_id > before {
                    self.buildings.remove(&BuildingId(self.next_id));
                    self.next_id -= 1;
                }
                return Err(e);
            }
        }
        Ok(())
    }

    /// Stake out a plan. It is built from what people bring to it.
    pub fn stake(&mut self, blueprint: Blueprint) -> Result<BuildingId, BlueprintError> {
        let id = self.start_construction(blueprint)?;
        if let Some(r) = self.buildings.get_mut(&id) {
            r.stock = Some(Stock::default());
        }
        Ok(id)
    }

    /// Draw a staked plan anew. What was brought and is no longer wanted is
    /// returned.
    pub fn redraw(
        &mut self,
        id: BuildingId,
        mut blueprint: Blueprint,
    ) -> Result<Stock, BlueprintError> {
        blueprint.validate()?;
        if self.overlaps_but(&blueprint, Some(id)) {
            return Err(BlueprintError::OverlapsExisting);
        }
        blueprint.id = id;
        let had = self.buildings.get(&id).and_then(|r| r.stock);
        let had = had.unwrap_or_default();
        let brought = had.brought.least(bill(&blueprint));
        let planks = had.planks.min(brought.wood);
        let record = BuildingRecord {
            stock: Some(Stock { brought, planks }),
            ..BuildingRecord::new(blueprint)
        };
        self.buildings.insert(id, record);
        Ok(Stock {
            brought: had.brought.less(brought),
            planks: had.planks - planks,
        })
    }

    /// Check whether a candidate blueprint's world footprint overlaps any
    /// existing building (including a 1 m breathing margin).
    pub fn overlaps(&self, candidate: &Blueprint) -> bool {
        self.overlaps_but(candidate, None)
    }

    /// The same, without the one that is being drawn anew.
    pub fn overlaps_but(&self, candidate: &Blueprint, but: Option<BuildingId>) -> bool {
        if self.district.conflicts(candidate) {
            return true;
        }
        let Some(cand) = candidate.footprint_rect(10) else {
            return false;
        };
        self.buildings
            .iter()
            .filter(|(id, _)| Some(**id) != but)
            .any(|(_, b)| {
                b.blueprint.footprint_rect(0).is_some_and(|existing| {
                    rects_overlap(cand, existing) && footprints_touch(candidate, &b.blueprint, 20)
                })
            })
    }

    /// Advance every active construction site by `dt_secs` of simulation time.
    /// Returns true if any building completed on this step (caller should
    /// rebuild `WalkArea`).
    pub fn advance(&mut self, dt_secs: f32) -> bool {
        self.advance_where(dt_secs, |_| true)
    }

    /// The same, at the sites where work can go on.
    pub fn advance_where(&mut self, dt_secs: f32, goes: impl Fn(&BuildingRecord) -> bool) -> bool {
        self.advance_with_labour(dt_secs, |b| usize::from(goes(b)))
    }

    /// Labour counts only at this site. Every hand contributes the same elapsed
    /// time and the normal stock limit and fencing transitions still apply.
    pub fn advance_with_labour(&mut self, dt_secs: f32, hands: impl Fn(&BuildingRecord) -> usize) -> bool {
        let mut completed_any = false;
        for record in self.buildings.values_mut() {
            let count = hands(record);
            if count == 0 {
                continue;
            }
            let plan = record.is_plan();
            let done = record.advance(dt_secs * count as f32);
            // A site is fenced off as soon as something stands on it.
            if done || plan != record.is_plan() {
                completed_any = true;
            }
        }
        completed_any
    }

    /// All collision rectangles for every building in the village.
    pub fn walk_obstacles(&self) -> Vec<WalkRect> {
        let mut out = self.district.walls().collect::<Vec<_>>();
        for record in self.buildings.values() {
            out.extend(record.walk_obstacles());
        }
        out
    }

    /// Find which completed building (if any) contains a world point.
    pub fn building_at(&self, point: GroundPoint) -> Option<&BuildingRecord> {
        self.buildings
            .values()
            .find(|b| b.is_complete() && b.blueprint.contains_point(point))
    }

    /// Find any building (even under construction) whose exterior bounds contain `point`.
    pub fn any_building_at(&self, point: GroundPoint) -> Option<&BuildingRecord> {
        self.buildings
            .values()
            .find(|b| b.blueprint.contains_point(point))
    }

    /// Interior visitable points across all completed buildings, in deterministic order.
    pub fn completed_interior_spots(&self) -> Vec<(BuildingId, GroundPoint)> {
        let mut spots = Vec::new();
        for (&id, record) in &self.buildings {
            if record.is_complete()
                && !record.scorched()
                && let Some(spot) = record.blueprint.primary_interior_point()
            {
                spots.push((id, spot));
            }
        }
        spots
    }

    /// All distinct interior cells and porch/yard anchor for each completed building.
    pub fn completed_home_slots(&self) -> Vec<(BuildingId, Vec<GroundPoint>, Option<GroundPoint>)> {
        let mut out = Vec::new();
        for (&id, record) in &self.buildings {
            if record.is_complete() && !record.scorched() {
                let pts = record.blueprint.interior_walk_points();
                if !pts.is_empty() {
                    out.push((id, pts, record.blueprint.porch_or_yard_point()));
                }
            }
        }
        out
    }

    /// Validate deserialized ledger before swapping live state.
    pub fn valid(&self) -> bool {
        if !self.district.valid() {
            return false;
        }
        for (&id, record) in &self.buildings {
            if record.blueprint.id != id || id.0 == 0 || id.0 > self.next_id {
                return false;
            }
            if !record.valid() || self.district.conflicts(&record.blueprint) {
                return false;
            }
        }
        let ids: Vec<_> = self.buildings.keys().copied().collect();
        for (i, a) in ids.iter().enumerate() {
            let Some(ra) = self.buildings[a].blueprint.footprint_rect(0) else {
                return false;
            };
            for b in &ids[i + 1..] {
                let Some(rb) = self.buildings[b].blueprint.footprint_rect(0) else {
                    return false;
                };
                if rects_overlap(ra, rb)
                    && footprints_touch(
                        &self.buildings[a].blueprint,
                        &self.buildings[b].blueprint,
                        11,
                    )
                {
                    return false;
                }
            }
        }
        true
    }
}

/// Bounding rectangles can overlap around a bend even when the footprints
/// leave a clear street. Only refine pairs which pass the broad check.
fn footprints_touch(a: &Blueprint, b: &Blueprint, exclusive: u32) -> bool {
    if a.shaped() || b.shaped() {
        return bearing::overlap(a, b, exclusive);
    }
    bearing::grid_overlap(a, b, exclusive)
}

fn rects_overlap(a: WalkRect, b: WalkRect) -> bool {
    a.min.x <= b.max.x && a.max.x >= b.min.x && a.min.z <= b.max.z && a.max.z >= b.min.z
}
