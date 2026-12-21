//! Power: offices, laws, legitimacy, factions, rumours and schemes. The
//! player may hold any office or none; the same rules bind everyone.
use crate::deed::Deed;
use crate::era::Era;
use crate::lang::Bi;
use crate::soul::Rank;
use crate::work::Trade;
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OfficeKind {
    Ruler,
    Councillor,
    Judge,
    HighPriest,
    Treasurer,
    Captain,
}

impl OfficeKind {
    pub const ALL: [OfficeKind; 6] = [
        OfficeKind::Ruler,
        OfficeKind::Councillor,
        OfficeKind::Judge,
        OfficeKind::HighPriest,
        OfficeKind::Treasurer,
        OfficeKind::Captain,
    ];

    pub fn title(self, era: Era) -> Bi {
        use Era::*;
        use OfficeKind::*;
        match (self, era) {
            (Ruler, Paleolithic) => Bi::new("leader of the band", "pemimpin kelompok"),
            (Ruler, Neolithic) => Bi::new("headman", "kepala kampung"),
            (Ruler, BronzeAge) => Bi::new("priest-king", "raja-pendeta"),
            (Ruler, IronAge) => Bi::new("chieftain", "kepala suku"),
            (Ruler, Classical) => Bi::new("governor", "gubernur"),
            (Ruler, Industrial) => Bi::new("mayor", "wali kota"),
            (Ruler, Modern) => Bi::new("regent", "bupati"),
            (Ruler, _) => Bi::new("lord", "adipati"),
            (Councillor, Paleolithic | Neolithic) => Bi::new("elder", "tetua"),
            (Councillor, Industrial | Modern) => Bi::new("council member", "anggota dewan"),
            (Councillor, _) => Bi::new("councillor", "penasihat"),
            (Judge, Paleolithic | Neolithic) => Bi::new("eldest of the elders", "tetua tertua"),
            (Judge, _) => Bi::new("judge", "hakim"),
            (HighPriest, _) => Bi::new("high priest", "pemuka agama tertinggi"),
            (Treasurer, Paleolithic | Neolithic) => {
                Bi::new("keeper of the stores", "penjaga lumbung")
            }
            (Treasurer, _) => Bi::new("treasurer", "bendahara"),
            (Captain, Paleolithic | Neolithic) => Bi::new("first hunter", "pemburu utama"),
            (Captain, Industrial | Modern) => Bi::new("police chief", "kepala polisi"),
            (Captain, _) => Bi::new("captain of the guard", "kepala pengawal"),
        }
    }

    /// Power the office gives over others, `[0, 1]`.
    pub fn power(self) -> f32 {
        match self {
            OfficeKind::Ruler => 1.0,
            OfficeKind::Judge | OfficeKind::Captain => 0.6,
            OfficeKind::HighPriest | OfficeKind::Treasurer => 0.5,
            OfficeKind::Councillor => 0.4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Office {
    pub kind: OfficeKind,
    pub holder: Option<CharacterId>,
    pub since: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Succession {
    /// The elders choose among themselves.
    Elders,
    /// The ruler's eldest heir inherits.
    Hereditary,
    /// The citizens vote.
    Election,
}

impl Succession {
    pub fn of(era: Era) -> Succession {
        match era {
            Era::Paleolithic | Era::Neolithic => Succession::Elders,
            Era::Modern => Succession::Election,
            _ => Succession::Hereditary,
        }
    }
}

/// Laws the ruler sets. Each is in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Laws {
    /// Share of income taken as tax.
    pub tax: f32,
    /// Harshness of punishment.
    pub severity: f32,
    /// Acceptance of other faiths and customs.
    pub tolerance: f32,
    /// Share of the treasury given out as relief to the hungry.
    pub relief: f32,
}

impl Default for Laws {
    fn default() -> Self {
        Self {
            tax: 0.1,
            severity: 0.5,
            tolerance: 0.5,
            relief: 0.2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Law {
    Tax,
    Severity,
    Tolerance,
    Relief,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Realm {
    pub name: String,
    pub succession: Succession,
    pub offices: Vec<Office>,
    pub laws: Laws,
    pub treasury: i64,
    pub legitimacy: f32,
    pub unrest: f32,
}

impl Realm {
    pub fn holder(&self, kind: OfficeKind) -> Option<&CharacterId> {
        self.offices
            .iter()
            .find(|o| o.kind == kind)
            .and_then(|o| o.holder.as_ref())
    }

    pub fn office_of(&self, who: &CharacterId) -> Option<OfficeKind> {
        self.offices
            .iter()
            .filter(|o| o.holder.as_ref() == Some(who))
            .map(|o| o.kind)
            .min()
    }

    /// The official who hears complaints: the judge, or the ruler if none.
    pub fn justice(&self) -> Option<&CharacterId> {
        self.holder(OfficeKind::Judge)
            .or_else(|| self.holder(OfficeKind::Ruler))
    }

    pub fn set(&mut self, law: Law, value: f32) -> f32 {
        let slot = match law {
            Law::Tax => &mut self.laws.tax,
            Law::Severity => &mut self.laws.severity,
            Law::Tolerance => &mut self.laws.tolerance,
            Law::Relief => &mut self.laws.relief,
        };
        let before = *slot;
        *slot = value.clamp(0.0, 1.0);
        before
    }
}

/// Interest groups people side with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Faction {
    Elite,
    Clergy,
    Merchants,
    Commoners,
    Soldiers,
}

impl Faction {
    pub fn of(rank: Rank, trade: Option<Trade>) -> Faction {
        match (rank, trade) {
            (Rank::Noble | Rank::Sovereign | Rank::Elite, _) => Faction::Elite,
            (_, Some(Trade::Faith)) => Faction::Clergy,
            (_, Some(Trade::Commerce)) => Faction::Merchants,
            (_, Some(Trade::Arms)) => Faction::Soldiers,
            _ => Faction::Commoners,
        }
    }

    pub fn name(self) -> Bi {
        match self {
            Faction::Elite => Bi::new("the great families", "kaum bangsawan"),
            Faction::Clergy => Bi::new("the clergy", "kaum agamawan"),
            Faction::Merchants => Bi::new("the merchants", "kaum saudagar"),
            Faction::Commoners => Bi::new("the common folk", "rakyat kecil"),
            Faction::Soldiers => Bi::new("the armed men", "kaum bersenjata"),
        }
    }

    /// How a faction feels about each law: (tax, severity, tolerance, relief) preferences.
    pub fn preferred(self) -> Laws {
        match self {
            Faction::Elite => Laws {
                tax: 0.15,
                severity: 0.65,
                tolerance: 0.4,
                relief: 0.1,
            },
            Faction::Clergy => Laws {
                tax: 0.12,
                severity: 0.6,
                tolerance: 0.2,
                relief: 0.5,
            },
            Faction::Merchants => Laws {
                tax: 0.05,
                severity: 0.5,
                tolerance: 0.8,
                relief: 0.15,
            },
            Faction::Commoners => Laws {
                tax: 0.03,
                severity: 0.35,
                tolerance: 0.55,
                relief: 0.7,
            },
            Faction::Soldiers => Laws {
                tax: 0.2,
                severity: 0.75,
                tolerance: 0.4,
                relief: 0.2,
            },
        }
    }

    /// Satisfaction with laws, `[0, 1]`.
    pub fn content_with(self, laws: &Laws) -> f32 {
        let p = self.preferred();
        let gap = (laws.tax - p.tax).abs() * 2.0
            + (laws.severity - p.severity).abs()
            + (laws.tolerance - p.tolerance).abs()
            + (laws.relief - p.relief).abs();
        (1.0 - gap / 3.0).clamp(0.0, 1.0)
    }
}

/// A story going around. False rumours are lies someone started.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rumour {
    pub story: u64,
    pub about: CharacterId,
    pub victim: Option<CharacterId>,
    pub deed: Deed,
    pub truth: bool,
    pub origin: CharacterId,
    pub day: i64,
    pub reach: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SchemeKind {
    /// Take the target's office.
    Overthrow,
    /// Ruin the target's good name.
    Discredit,
    /// Ruin the target's livelihood.
    Ruin,
    /// Answer a grievance by force, carried out by the game.
    Revenge,
}

impl SchemeKind {
    pub fn name(self) -> Bi {
        match self {
            SchemeKind::Overthrow => {
                Bi::new("a plot to seize power", "komplotan merebut kekuasaan")
            }
            SchemeKind::Discredit => Bi::new(
                "a plot to disgrace someone",
                "komplotan mempermalukan seseorang",
            ),
            SchemeKind::Ruin => Bi::new(
                "a plot to ruin someone",
                "komplotan menghancurkan usaha seseorang",
            ),
            SchemeKind::Revenge => Bi::new("a plot of revenge", "komplotan balas dendam"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scheme {
    pub id: u32,
    pub kind: SchemeKind,
    pub leader: CharacterId,
    pub target: CharacterId,
    pub members: Vec<CharacterId>,
    pub progress: f32,
    pub started: i64,
    pub exposed: bool,
    pub finished: bool,
}

impl Scheme {
    pub fn involves(&self, who: &CharacterId) -> bool {
        &self.leader == who || self.members.contains(who)
    }

    pub fn active(&self) -> bool {
        !self.finished && !self.exposed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factions_disagree_about_laws() {
        let heavy = Laws {
            tax: 0.4,
            severity: 0.8,
            tolerance: 0.2,
            relief: 0.0,
        };
        assert!(Faction::Commoners.content_with(&heavy) < Faction::Soldiers.content_with(&heavy));
        assert_eq!(
            Faction::of(Rank::Commoner, Some(Trade::Commerce)),
            Faction::Merchants
        );
        assert_eq!(Succession::of(Era::Modern), Succession::Election);
    }
}
