//! Engine-independent architectural blueprints ("blue paper"), era & culture
//! architectural grammar, deterministic AI layout composer, and animated
//! construction state for The Chronicles village system.
//!
//! No Bevy dependency: all spatial footprints, doorways, collision rectangles,
//! interior reachability, and construction progression live here and are tested
//! independently of rendering.

pub mod architect;
pub mod blueprint;
pub mod construction;
pub mod style;

pub use architect::{
    AiPlanProposal, HousePreset, adapt_to_era_culture, apply_proposal, generate_house,
};
pub use blueprint::{
    Blueprint, BlueprintError, BuildingId, Facing, Fixture, FixtureKind, MAX_GRID, RoofStyle,
    RoomKind, WallAxis, WallEdge, WallKind,
};
pub use construction::{BuildingRecord, ConstructionPhase};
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
}

impl VillageLedger {
    pub fn is_empty(&self) -> bool {
        self.buildings.is_empty()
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

    /// Check whether a candidate blueprint's world footprint overlaps any
    /// existing building (including a 1 m breathing margin).
    pub fn overlaps(&self, candidate: &Blueprint) -> bool {
        let Some(cand) = candidate.footprint_rect(10) else {
            return false;
        };
        self.buildings.values().any(|b| {
            b.blueprint
                .footprint_rect(0)
                .is_some_and(|existing| rects_overlap(cand, existing))
        })
    }

    /// Advance every active construction site by `dt_secs` of simulation time.
    /// Returns true if any building completed on this step (caller should
    /// rebuild `WalkArea`).
    pub fn advance(&mut self, dt_secs: f32) -> bool {
        let mut completed_any = false;
        for record in self.buildings.values_mut() {
            if record.advance(dt_secs) {
                completed_any = true;
            }
        }
        completed_any
    }

    /// All collision rectangles for every building in the village.
    pub fn walk_obstacles(&self) -> Vec<WalkRect> {
        let mut out = Vec::new();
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
            if record.is_complete() {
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
        for (&id, record) in &self.buildings {
            if record.blueprint.id != id || id.0 == 0 || id.0 > self.next_id {
                return false;
            }
            if !record.valid() {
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
                if rects_overlap(ra, rb) {
                    return false;
                }
            }
        }
        true
    }
}

fn rects_overlap(a: WalkRect, b: WalkRect) -> bool {
    a.min.x <= b.max.x && a.max.x >= b.min.x && a.min.z <= b.max.z && a.max.z >= b.min.z
}
