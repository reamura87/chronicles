//! Scenario-supplied costs in whole satisfaction points per simulation tick.
//! No wall clock, hidden carry, RNG, damage or automatic recovery.
use std::collections::BTreeSet;
use chronicles_core::{BiologicalNeedKind, WorldState};
use chronicles_ids::CharacterId;
use crate::SimulationCommand;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeedCost {
    pub food: u8,
    pub water: u8,
    pub sleep: u8,
}

impl NeedCost {
    fn points(self, kind: BiologicalNeedKind) -> u8 {
        match kind {
            BiologicalNeedKind::Food => self.food,
            BiologicalNeedKind::Water => self.water,
            BiologicalNeedKind::Sleep => self.sleep,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeedPolicy {
    pub elapsed: NeedCost,
    pub walking_extra: NeedCost,
}

impl NeedPolicy {
    /// Stable character and need order. Skip uninitialized legacy records
    /// until migration, never emit a no-op at the floor.
    pub(crate) fn changes(
        self,
        world: &WorldState,
        moved: &BTreeSet<CharacterId>,
    ) -> Vec<SimulationCommand> {
        use BiologicalNeedKind::{Food, Water, Sleep};
        let mut commands = Vec::new();
        for id in world.characters.keys() {
            if !world.character_life(id).is_ok_and(|life| life.is_alive()) {
                continue;
            }
            let Some(needs) = world.biological_needs.get(id) else { continue };
            let walking = moved.contains(id);
            for kind in [Food, Water, Sleep] {
                let extra = if walking { self.walking_extra.points(kind) } else { 0 };
                let cost = self.elapsed.points(kind).saturating_add(extra);
                let before = needs.level(kind);
                let level = before.saturating_sub(cost);
                if level < before {
                    commands.push(SimulationCommand::SetBiologicalNeedLevel {
                        character: id.clone(),
                        kind,
                        level,
                    });
                }
            }
        }
        commands
    }
}
