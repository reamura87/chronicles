//! Era-adaptive animated construction progression.
//!
//! Buildings never pop into existence instantaneously: each validated
//! `Blueprint` progresses deterministically through five architectural stages
//! (`SitePrep` → `Framing` → `WallsAndOpenings` → `Roofing` → `Finishing`)
//! before entering `Complete` state with walkable interior collision.

use crate::blueprint::Blueprint;
use crate::style::style_for;
use chronicles_core::WalkRect;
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

/// Persistent world record of a placed building (under construction or complete).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingRecord {
    pub blueprint: Blueprint,
    /// Normalized construction completion in `[0.0, 1.0]`.
    pub progress: f32,
}

impl BuildingRecord {
    pub fn new(blueprint: Blueprint) -> Self {
        Self {
            blueprint,
            progress: 0.0,
        }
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
        self.progress = (self.progress + dt_secs / duration).min(1.0);
        self.is_complete()
    }

    /// Collision obstacles: while under construction, cordon off the work site;
    /// once complete, open doorways and walkable interior rooms!
    pub fn walk_obstacles(&self) -> Vec<WalkRect> {
        if self.is_complete() {
            self.blueprint.walk_obstacles()
        } else {
            self.blueprint.footprint_rect(2).into_iter().collect()
        }
    }

    pub fn valid(&self) -> bool {
        self.progress.is_finite()
            && (0.0..=1.0).contains(&self.progress)
            && self.blueprint.validate().is_ok()
    }
}
