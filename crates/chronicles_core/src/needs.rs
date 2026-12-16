use serde::{Deserialize, Serialize};

/// Foundational physiological needs represented as satisfaction, not urgency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BiologicalNeedKind {
    Food,
    Water,
    Sleep,
}

/// Persistent physiological satisfaction levels (0 = unsatisfied, 100 = fully satisfied).
///
/// Values change only through explicit simulation commands. Time-based decay and
/// downstream effects are intentionally not part of this data foundation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BiologicalNeeds {
    pub food: u8,
    pub water: u8,
    pub sleep: u8,
}

impl Default for BiologicalNeeds {
    fn default() -> Self {
        Self {
            food: 100,
            water: 100,
            sleep: 100,
        }
    }
}

impl BiologicalNeeds {
    pub fn level(&self, kind: BiologicalNeedKind) -> u8 {
        match kind {
            BiologicalNeedKind::Food => self.food,
            BiologicalNeedKind::Water => self.water,
            BiologicalNeedKind::Sleep => self.sleep,
        }
    }

    pub fn set_level(&mut self, kind: BiologicalNeedKind, level: u8) {
        match kind {
            BiologicalNeedKind::Food => self.food = level,
            BiologicalNeedKind::Water => self.water = level,
            BiologicalNeedKind::Sleep => self.sleep = level,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.food <= 100 && self.water <= 100 && self.sleep <= 100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_needs_are_fully_satisfied() {
        assert_eq!(
            BiologicalNeeds::default(),
            BiologicalNeeds {
                food: 100,
                water: 100,
                sleep: 100
            }
        );
    }

    #[test]
    fn each_need_can_be_read_and_updated_independently() {
        let mut needs = BiologicalNeeds::default();
        needs.set_level(BiologicalNeedKind::Food, 35);
        assert_eq!(needs.level(BiologicalNeedKind::Food), 35);
        assert_eq!(needs.level(BiologicalNeedKind::Water), 100);
        assert_eq!(needs.level(BiologicalNeedKind::Sleep), 100);
    }

    #[test]
    fn needs_round_trip_through_serde() {
        let needs = BiologicalNeeds {
            food: 0,
            water: 45,
            sleep: 80,
        };
        let json = serde_json::to_string(&needs).unwrap();
        assert_eq!(
            serde_json::from_str::<BiologicalNeeds>(&json).unwrap(),
            needs
        );
    }
}
