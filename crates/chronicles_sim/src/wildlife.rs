//! Wildlife commands. The client supplies terrain observations and collision
//! contacts. No renderer handles, view distances or frame counters are saved.
use crate::SimulationEngine;
use chronicles_core::GroundPoint;
use chronicles_ids::AnimalId;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Species {
    Chicken = 1,
    Dog,
    Boar,
    Tiger,
    Deer,
    Goat,
    Cat,
    Lion,
    Bird,
    // Append-only. Discriminants are embedded in persisted AnimalId slots.
    Banteng = 10,
    Bear = 11,
}

impl Species {
    pub const ALL: [Self; 11] = [
        Self::Chicken,
        Self::Dog,
        Self::Boar,
        Self::Tiger,
        Self::Deer,
        Self::Goat,
        Self::Cat,
        Self::Lion,
        Self::Bird,
        Self::Banteng,
        Self::Bear,
    ];

    pub fn hunts(self, prey: Self) -> bool {
        use Species::*;
        matches!(
            (self, prey),
            (Tiger | Lion, Deer | Boar | Goat) | (Tiger, Banteng) | (Bear, Deer) | (Cat, Bird)
        )
    }

    pub fn domestic(self) -> bool {
        matches!(self, Self::Cat | Self::Dog | Self::Chicken | Self::Goat)
    }

    /// Each region has independent slots, even when a biome rules one out.
    /// The signed grid coordinates fit 24 bits each on the game planet.
    pub fn slot(self, region: [i32; 2], ordinal: u8) -> AnimalId {
        let [x, z] = region.map(|v| v as u64 & 0xff_ffff);
        AnimalId((x << 40) | (z << 16) | (self as u64) << 8 | u64::from(ordinal))
    }

    fn of(id: AnimalId) -> Option<Self> {
        Self::ALL
            .get(((id.0 >> 8) as u8).checked_sub(1)? as usize)
            .copied()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Casualty {
    pub at: GroundPoint,
    pub heading_mrad: i16,
    pub predator: Option<AnimalId>,
    /// Environmental deaths never count as a hunt or create a blood pool.
    #[serde(default)]
    pub burned: bool,
    elapsed: Duration,
}

impl Casualty {
    // Time of the collapse animation, including the last shallow breaths.
    pub const COLLAPSE: Duration = Duration::from_millis(3650);

    pub fn progress(self) -> f32 {
        self.elapsed.min(Self::COLLAPSE).as_secs_f32() / Self::COLLAPSE.as_secs_f32()
    }

    pub fn dead(self) -> bool {
        self.elapsed >= Self::COLLAPSE
    }
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub(crate) struct Wildlife {
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub(crate) pastures: BTreeMap<u64, crate::company::Pasture>,
    /// Presentation invalidation only. A restored world rebuilds the visible flock.
    #[serde(skip)]
    pub(crate) herd_revision: u64,
    fallen: BTreeMap<AnimalId, Casualty>,
    /// Milliseconds of direct thermal exposure. Only injured animals have entries.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    burns: BTreeMap<AnimalId, u16>,
}

impl SimulationEngine {
    pub fn casualty(&self, id: AnimalId) -> Option<Casualty> {
        self.wildlife.fallen.get(&id).copied()
    }

    pub fn fauna_burn(&self, id: AnimalId) -> f32 {
        f32::from(self.wildlife.burns.get(&id).copied().unwrap_or_default())
            / Casualty::COLLAPSE.as_millis() as f32
    }

    /// Unlike a hunter, hot ground can also hurt a domestic animal.
    pub fn scorch_fauna(
        &mut self,
        id: AnimalId,
        at: GroundPoint,
        heading_mrad: i16,
        contact: Duration,
    ) {
        if self.is_paused()
            || contact.as_millis() == 0
            || Species::of(id).is_none()
            || self.wildlife.fallen.contains_key(&id)
        {
            return;
        }
        let dose = self.wildlife.burns.entry(id).or_default();
        *dose = dose.saturating_add(contact.as_millis().min(u128::from(u16::MAX)) as u16);
        if u128::from(*dose) >= Casualty::COLLAPSE.as_millis() {
            self.wildlife.burns.remove(&id);
            self.wildlife.fallen.insert(
                id,
                Casualty {
                    at,
                    heading_mrad,
                    predator: None,
                    burned: true,
                    elapsed: Duration::ZERO,
                },
            );
        }
    }

    /// A confirmed strike is final. Two hunters cannot both claim a victim.
    /// Companion animals are excluded from the player's hunt.
    pub fn strike_fauna(
        &mut self,
        id: AnimalId,
        at: GroundPoint,
        heading_mrad: i16,
        predator: Option<AnimalId>,
    ) -> bool {
        let Some(prey) = Species::of(id) else {
            return false;
        };
        if self.is_paused() || self.casualty(id).is_some() {
            return false;
        }
        match predator {
            Some(hunter)
                if self.casualty(hunter).is_some()
                    || !Species::of(hunter).is_some_and(|s| s.hunts(prey)) =>
            {
                return false;
            }
            None if prey.domestic() => return false,
            _ => {}
        }
        self.wildlife.burns.remove(&id);
        self.wildlife.fallen.insert(
            id,
            Casualty {
                at,
                heading_mrad,
                predator,
                burned: false,
                elapsed: Duration::ZERO,
            },
        );
        true
    }

    pub fn advance_collapse(&mut self, id: AnimalId, delta: Duration) -> Option<Casualty> {
        let paused = self.is_paused();
        let casualty = self.wildlife.fallen.get_mut(&id)?;
        if !paused && !casualty.dead() {
            casualty.elapsed = casualty
                .elapsed
                .saturating_add(delta)
                .min(Casualty::COLLAPSE);
        }
        Some(*casualty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SimulationCommand;
    use chronicles_time::GameDate;

    #[test]
    fn wildlife_slots_remain_stable_when_adding_large_animals() {
        use Species::*;
        for (i, sp) in [
            Chicken, Dog, Boar, Tiger, Deer, Goat, Cat, Lion, Bird, Banteng, Bear,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(sp as usize, i + 1);
            let id = sp.slot([-12, 35], 2);
            assert_eq!(Species::of(id), Some(sp));
        }
        assert!(Tiger.hunts(Banteng) && Bear.hunts(Deer));
        assert!(!Bear.hunts(Banteng) && !Banteng.hunts(Deer));
        assert!(!Bear.domestic() && !Banteng.domestic());
    }

    #[test]
    fn lava_injures_companions_without_changing_hunting_permissions() {
        let mut engine = SimulationEngine::new(GameDate::new(2026, 1, 1).unwrap(), 4217, 4);
        let dog = Species::Dog.slot([-8, 3], 0);
        let at = GroundPoint { x: 115, z: -23 };
        let dose = Casualty::COLLAPSE / 2;
        engine.scorch_fauna(dog, at, 0, dose);
        assert_eq!(engine.fauna_burn(dog), 0.5);
        assert!(!engine.strike_fauna(dog, at, 0, None));
        let mut loaded: SimulationEngine =
            serde_json::from_value(serde_json::to_value(engine).unwrap()).unwrap();
        loaded.execute(SimulationCommand::Pause).unwrap();
        loaded.scorch_fauna(dog, at, 0, dose);
        assert!(loaded.casualty(dog).is_none());
        loaded.execute(SimulationCommand::Resume).unwrap();
        loaded.scorch_fauna(dog, at, 0, dose);
        let fallen = loaded.casualty(dog).unwrap();
        assert!(fallen.burned && !fallen.dead() && fallen.predator.is_none());
        assert!(
            loaded
                .advance_collapse(dog, Casualty::COLLAPSE)
                .unwrap()
                .dead()
        );
    }

    #[test]
    fn hunt_is_exclusive_pauses_and_survives_checkpoint() {
        let mut engine = SimulationEngine::new(GameDate::new(2026, 1, 1).unwrap(), 4217, 4);
        let id = |s: Species| s.slot([-8, 3], 0);
        let at = GroundPoint { x: 115, z: -23 };
        let deer = id(Species::Deer);
        let tiger = id(Species::Tiger);
        assert_ne!(deer, Species::Deer.slot([8, 3], 0));
        assert!(!engine.strike_fauna(id(Species::Dog), at, 0, None));
        assert!(!engine.strike_fauna(deer, at, 0, Some(id(Species::Cat))));
        assert!(engine.strike_fauna(deer, at, 125, Some(tiger)));
        assert!(!engine.strike_fauna(deer, at, 0, None));
        engine.execute(SimulationCommand::Pause).unwrap();
        assert_eq!(
            engine
                .advance_collapse(deer, Casualty::COLLAPSE)
                .unwrap()
                .progress(),
            0.
        );
        engine.execute(SimulationCommand::Resume).unwrap();
        let half = engine
            .advance_collapse(deer, Casualty::COLLAPSE / 2)
            .unwrap();
        assert!(!half.dead());
        let mut data = serde_json::to_value(&engine).unwrap();
        let mut loaded: SimulationEngine = serde_json::from_value(data.clone()).unwrap();
        let end = loaded
            .advance_collapse(deer, Casualty::COLLAPSE / 2)
            .unwrap();
        assert!(end.dead());
        assert_eq!(end.predator, Some(tiger));
        assert_eq!(end.at, at);
        assert!(loaded.strike_fauna(tiger, at, 0, None));
        assert!(!loaded.strike_fauna(id(Species::Boar), at, 0, Some(tiger)));
        data.as_object_mut().unwrap().remove("wildlife");
        let old: SimulationEngine = serde_json::from_value(data).unwrap();
        assert!(old.casualty(deer).is_none());
    }
}
