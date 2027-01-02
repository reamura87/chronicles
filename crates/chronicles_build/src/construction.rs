//! Era-adaptive animated construction progression.
//!
//! Buildings never pop into existence instantaneously: each validated
//! `Blueprint` progresses deterministically through five architectural stages
//! (`SitePrep` → `Framing` → `WallsAndOpenings` → `Roofing` → `Finishing`)
//! before entering `Complete` state with walkable interior collision.

use crate::bill::bill;
use crate::blueprint::Blueprint;
use crate::style::style_for;
use crate::walk;
use chronicles_core::WalkRect;
use chronicles_core::harvest::load::Load;
use serde::{Deserialize, Serialize};

/// Distinct visual & structural phases of building construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConstructionPhase {
    /// 0.00..0.18 — Stakes, layout lines, foundation plinth / stilts / concrete slab.
    SitePrep,
    /// 0.18..0.42 — Structural posts, beams, trusses, and era-specific scaffolding.
    Framing,
    /// 0.42..0.68 — Walls rising course-by-course, door & window frames installed.
    WallsAndOpenings,
    /// 0.68..0.88 — Roof rafters, thatch/tile/slate/concrete roofing, chimney.
    Roofing,
    /// 0.88..1.00 — Scaffolding dismantled, interior furnishings & exterior fixtures placed.
    Finishing,
    /// 1.00 — Completed, habitable building with walkable doorway and interior.
    Complete,
}

impl ConstructionPhase {
    pub fn from_progress(progress: f32) -> Self {
        if progress >= 1.0 {
            ConstructionPhase::Complete
        } else if progress >= 0.88 {
            ConstructionPhase::Finishing
        } else if progress >= 0.68 {
            ConstructionPhase::Roofing
        } else if progress >= 0.42 {
            ConstructionPhase::WallsAndOpenings
        } else if progress >= 0.18 {
            ConstructionPhase::Framing
        } else {
            ConstructionPhase::SitePrep
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            ConstructionPhase::SitePrep => "Persiapan & Pondasi",
            ConstructionPhase::Framing => "Rangka & Perancah",
            ConstructionPhase::WallsAndOpenings => "Dinding, Pintu & Jendela",
            ConstructionPhase::Roofing => "Rangka & Penutup Atap",
            ConstructionPhase::Finishing => "Interior & Penyelesaian",
            ConstructionPhase::Complete => "Selesai (Siap Huni)",
        }
    }
}

/// Normalized `[0, 1]` sub-progress values for every animated architectural layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseWeights {
    pub stakes: f32,
    pub foundation: f32,
    pub scaffold: f32,
    pub frame: f32,
    pub walls: f32,
    pub openings: f32,
    pub roof_frame: f32,
    pub roof_cover: f32,
    pub interior: f32,
    pub exterior: f32,
}

impl PhaseWeights {
    pub fn at(progress: f32) -> Self {
        let p = progress.clamp(0.0, 1.0);
        let ramp = |a: f32, b: f32| ((p - a) / (b - a)).clamp(0.0, 1.0);
        let stakes = if p < 0.86 {
            ramp(0.0, 0.04)
        } else {
            1.0 - ramp(0.86, 0.93)
        };
        let scaffold = if p < 0.88 {
            ramp(0.16, 0.24)
        } else {
            1.0 - ramp(0.88, 0.97)
        };
        Self {
            stakes,
            foundation: ramp(0.02, 0.18),
            scaffold,
            frame: ramp(0.18, 0.42),
            walls: ramp(0.42, 0.64),
            openings: ramp(0.56, 0.68),
            roof_frame: ramp(0.68, 0.77),
            roof_cover: ramp(0.75, 0.88),
            interior: ramp(0.88, 0.98),
            exterior: ramp(0.90, 1.00),
        }
    }
}

/// What was brought to a site.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Stock {
    pub brought: Load,
    /// How much of the wood came as sawn boards.
    pub planks: u32,
}

/// Persistent world record of a placed building (under construction or complete).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingRecord {
    pub blueprint: Blueprint,
    /// Normalized construction completion in `[0.0, 1.0]`.
    pub progress: f32,
    /// What was brought for it so far. Houses without this need nothing: the
    /// village's own, and those from before there was a bill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<Stock>,
    /// Only lava-damaged buildings carry a saved state for each blueprint part.
    /// Integrity, fuel remaining and heat. Runtime mesh IDs are never saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) scorch: Vec<[f32; 3]>,
}

impl BuildingRecord {
    pub fn new(blueprint: Blueprint) -> Self {
        Self {
            blueprint,
            progress: 0.0,
            stock: None,
            scorch: Vec::new(),
        }
    }

    pub fn scorched(&self) -> bool {
        !self.scorch.is_empty()
    }

    pub fn remember_fire(&mut self, ruin: &crate::ruin::Ruin) {
        self.scorch.clear();
        self.scorch
            .extend(ruin.parts.iter().map(|p| [p.whole, p.left, p.heat]));
    }

    pub fn ruin(&self) -> Option<crate::ruin::Ruin> {
        if !self.scorched() {
            return None;
        }
        let mut ruin = crate::ruin::Ruin::new(&self.blueprint);
        if ruin.parts.len() != self.scorch.len() {
            return None;
        }
        for (part, &[whole, fuel, heat]) in ruin.parts.iter_mut().zip(&self.scorch) {
            if !(0.0..=1.0).contains(&whole)
                || !(0.0..=part.wood).contains(&fuel)
                || !(0.0..=2.0).contains(&heat)
            {
                return None;
            }
            part.whole = whole;
            part.left = fuel;
            part.heat = heat;
        }
        ruin.changed = 1;
        Some(ruin)
    }

    /// What must still be brought.
    pub fn lacks(&self) -> Load {
        match self.stock {
            Some(s) if !self.is_complete() => bill(&self.blueprint).less(s.brought),
            _ => Load::default(),
        }
    }

    /// How far the work can go with what is there.
    pub fn reach(&self) -> f32 {
        self.stock
            .map_or(1., |s| s.brought.share_of(bill(&self.blueprint)))
    }

    /// Only stakes and lines: nothing has been put up yet.
    pub fn is_plan(&self) -> bool {
        self.stock.is_some() && self.progress <= 0.
    }

    pub fn phase(&self) -> ConstructionPhase {
        ConstructionPhase::from_progress(self.progress)
    }

    pub fn is_complete(&self) -> bool {
        self.progress >= 1.0
    }

    pub fn weights(&self) -> PhaseWeights {
        PhaseWeights::at(self.progress)
    }

    /// Advance construction by `dt_secs` of simulation time.
    /// Returns `true` on the exact step when the building transitions to `Complete`.
    pub fn advance(&mut self, dt_secs: f32) -> bool {
        if self.is_complete() || dt_secs <= 0.0 {
            return false;
        }
        let duration = style_for(self.blueprint.era, self.blueprint.culture)
            .build_seconds
            .max(4.0);
        let most = self.reach().max(self.progress);
        self.progress = (self.progress + dt_secs / duration).min(most);
        self.is_complete()
    }

    /// Collision obstacles: while under construction, cordon off the work site;
    /// once complete, open doorways and walkable interior rooms!
    pub fn walk_obstacles(&self) -> Vec<WalkRect> {
        if let Some(r) = self.ruin() {
            let mut standing = self.blueprint.clone();
            standing.walls.retain(|&edge, _| r.stands_at(edge, 0));
            standing.wall_obstacles()
        } else if self.is_complete() {
            self.blueprint.walk_obstacles()
        } else if self.is_plan() {
            Vec::new()
        } else {
            let bp = &self.blueprint;
            let pad = walk::BESIDE_WALL;
            // A rectangular cottage and its porch still share one fence.
            if !bp.shaped()
                && bp.upper.is_empty()
                && let Some((x, z, a, b)) = bp.indoor_cell_bounds()
                && (a - x + 1) as usize * (b - z + 1) as usize
                    == bp.cells.values().filter(|r| r.is_indoor()).count()
            {
                return bp.footprint_rect(pad).into_iter().collect();
            }
            // Keys are ordered by (x, z). Merge adjoining bays in a run,
            // stopping at courtyards, alleys and other missing cells.
            let mut spans: Vec<WalkRect> = Vec::new();
            for &(i, j) in bp.projected_cells() {
                let x = bp.origin.x + i32::from(i) * 10;
                let z = bp.origin.z + i32::from(j) * 10;
                if let Some(last) = spans.last_mut()
                    && last.min.x == x - pad
                    && last.max.z == z + pad
                {
                    last.max.z += 10;
                } else {
                    spans.push(WalkRect {
                        min: chronicles_core::GroundPoint {
                            x: x - pad,
                            z: z - pad,
                        },
                        max: chronicles_core::GroundPoint {
                            x: x + 10 + pad,
                            z: z + 10 + pad,
                        },
                    });
                }
            }
            bp.turn_obstacles(spans)
        }
    }

    pub fn valid(&self) -> bool {
        self.progress.is_finite()
            && (0.0..=1.0).contains(&self.progress)
            && self.blueprint.validate().is_ok()
            && (!self.scorched() || (self.is_complete() && self.ruin().is_some()))
    }
}
