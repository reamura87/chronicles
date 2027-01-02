//! A travelling company belongs to one character, never to a camera or save slot.
//! The caller supplies social availability and the scenario's conversation reach.
use crate::SimulationEngine;
use chronicles_core::harvest::{
    NodeId, Source,
    load::{Load, Loose, Patch},
    minerals::Mineral,
    warehouse::{Produce, Stock, Warehouse},
};
use chronicles_core::{GroundPoint, WalkArea, WalkingStep};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod farming;
#[cfg(test)]
mod husbandry_tests;
mod livestock;
pub use livestock::{Domestic, Pasture};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Companion,
    Builder,
    Soldier,
    Woodcutter,
    Miner,
    CaveMiner,
    Forager,
    Farmer,
    Herder,
    Settler,
    Patrol,
    Guard,
}

impl Role {
    pub fn armed(self) -> bool {
        matches!(self, Self::Soldier | Self::Patrol | Self::Guard)
    }

    pub fn works(self) -> bool {
        matches!(
            self,
            Self::Woodcutter
                | Self::Miner
                | Self::CaveMiner
                | Self::Forager
                | Self::Settler
                | Self::Farmer
                | Self::Herder
        )
    }

    fn stationed(self) -> bool {
        self.works() || matches!(self, Self::Patrol | Self::Guard)
    }
}

/// A manifest, never a second inventory. A change of duty doesn't lose
/// supplies already carried. A dismissed worker keeps what they are holding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Haul {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ore: Option<NodeId>,
    pub materials: Load,
    pub food: u32,
    #[serde(default, skip_serializing_if = "Produce::empty")]
    pub produce: Produce,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Join,
    Assign(Role),
    Leave,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Company {
    leader: Option<CharacterId>,
    members: BTreeMap<CharacterId, Role>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    posts: BTreeMap<CharacterId, GroundPoint>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    hauls: BTreeMap<CharacterId, Haul>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    levels: BTreeMap<CharacterId, u8>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    founding: std::collections::BTreeSet<CharacterId>,
}

impl Company {
    pub fn leader(&self) -> Option<&CharacterId> {
        self.leader.as_ref()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    pub fn role(&self, id: &CharacterId) -> Option<Role> {
        self.members.get(id).copied()
    }

    pub fn post(&self, id: &CharacterId) -> Option<GroundPoint> {
        self.posts.get(id).copied()
    }

    pub fn may_stake(&self, id: &CharacterId) -> bool {
        self.founding.contains(id)
    }

    pub fn assigned_site(&mut self, id: &CharacterId) {
        self.founding.remove(id);
    }

    pub fn valid(&self, sim: &SimulationEngine) -> bool {
        let known = |id: &CharacterId| sim.world().spatial_state(id).is_some();
        if self.posts.iter().any(|(id, at)| {
            !self.role(id).is_some_and(Role::stationed) || at.x == i32::MIN || at.z == i32::MIN
        }) || self
            .members
            .iter()
            .any(|(id, role)| role.stationed() != self.posts.contains_key(id))
            || self
                .founding
                .iter()
                .any(|id| self.role(id) != Some(Role::Settler))
            || self.hauls.iter().any(|(id, h)| {
                self.role(id).is_none()
                    || h.produce.limited(h.food) != h.produce
                    || h.ore.is_some_and(|n| !sim.world().harvest.holds_ore(id, n))
            })
            || self
                .levels
                .keys()
                .any(|id| self.role(id) != Some(Role::CaveMiner))
        {
            return false;
        }
        match self.leader() {
            None => self.is_empty(),
            Some(by) => {
                !self.is_empty() && known(by) && self.members.keys().all(|id| id != by && known(id))
            }
        }
    }

    /// Only an explicit invitation can create membership. A repeated invitation
    /// cannot silently take a soldier off duty or transfer another leader's party.
    pub fn order(
        &mut self,
        sim: &SimulationEngine,
        by: &CharacterId,
        who: &CharacterId,
        order: Order,
        reach: u32,
    ) -> bool {
        let place = |id: &CharacterId| {
            if !sim
                .world()
                .character_life(id)
                .is_ok_and(|life| life.is_alive())
            {
                return None;
            }
            Some(sim.world().spatial_state(id)?.position())
        };
        let Some((a, b)) = place(by).zip(place(who)) else {
            return false;
        };
        if by == who
            || self.level(who).is_some()
            || self.leader().is_some_and(|l| l != by)
            || a.distance_squared(b) > i128::from(reach).pow(2)
        {
            return false;
        }
        match (order, self.members.get_mut(who)) {
            (Order::Join, None) => {
                self.leader.get_or_insert_with(|| by.clone());
                self.members.insert(who.clone(), Role::Companion);
            }
            (Order::Assign(role), Some(old)) => {
                *old = role;
                if role.stationed() {
                    self.posts.insert(who.clone(), a);
                } else {
                    self.posts.remove(who);
                }
                if role == Role::Settler {
                    self.founding.insert(who.clone());
                } else {
                    self.founding.remove(who);
                }
            }
            (Order::Leave, Some(_)) => self.remove(who),
            _ => return false,
        }
        true
    }

    /// Death, a change of protagonist or conscription ends the old orders.
    pub fn remove(&mut self, who: &CharacterId) {
        self.levels.remove(who);
        self.members.remove(who);
        self.founding.remove(who);
        self.posts.remove(who);
        self.hauls.remove(who);
        if self.members.is_empty() {
            self.leader = None;
        }
    }

    pub fn haul(&self, sim: &SimulationEngine, who: &CharacterId) -> Haul {
        let Some(h) = self.hauls.get(who) else {
            return Haul::default();
        };
        let food = h.food.min(sim.world().resources.carried(who).food);
        Haul {
            ore: h.ore.filter(|&n| sim.world().harvest.holds_ore(who, n)),
            materials: h.materials.least(sim.world().harvest.load(who)),
            food,
            produce: h.produce.limited(food),
        }
    }

    pub fn fell_or_quarry(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        node: NodeId,
        sites: &std::collections::BTreeSet<NodeId>,
    ) -> bool {
        if !matches!(
            (self.role(who), node.source),
            (Some(Role::Settler), _)
                | (Some(Role::Woodcutter), Source::Tree)
                | (Some(Role::Miner), Source::Boulder)
        ) {
            return false;
        }
        let mut pack = self.haul(sim, who);
        let Ok(receipt) = sim.gather(who, node, sites) else {
            return false;
        };
        pack.materials = pack.materials.plus(Load {
            wood: receipt.gained.wood,
            stone: receipt.gained.stone,
            ..Load::default()
        });
        self.hauls.insert(who.clone(), pack);
        true
    }

    pub fn collect(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        patch: Patch,
        rest: u64,
    ) -> bool {
        let mut pack = self.haul(sim, who);
        match (self.role(who), patch.kind) {
            (Some(Role::Forager), Loose::Fruit) if sim.pack_fruit(who, patch, rest) => {
                pack.food += 1
            }
            (Some(Role::Settler), Loose::Clay | Loose::Fibre | Loose::Stone | Loose::Branch)
            | (Some(Role::Herder), Loose::Fibre | Loose::Branch)
                if rest > 0 =>
            {
                let Some(gain) = sim.pick(who, patch, rest) else {
                    return false;
                };
                pack.materials = pack.materials.plus(gain);
            }
            _ => return false,
        }
        self.hauls.insert(who.clone(), pack);
        true
    }

    pub fn supply(&mut self, sim: &mut SimulationEngine, who: &CharacterId, want: Load) -> Load {
        if sim.is_paused() || !sim.world().character_life(who).is_ok_and(|s| s.is_alive()) {
            return Load::default();
        }
        let mut pack = self.haul(sim, who);
        let given = sim.hand_over(who, pack.materials.least(want));
        if !given.is_empty() {
            pack.materials = pack.materials.less(given);
            self.hauls.insert(who.clone(), pack);
        }
        given
    }

    pub fn level(&self, who: &CharacterId) -> Option<u8> {
        self.levels.get(who).copied()
    }

    pub fn set_level(&mut self, who: &CharacterId, level: Option<u8>) {
        if self.role(who) != Some(Role::CaveMiner) || self.level(who) == level {
            return;
        }
        if let Some(level) = level {
            self.levels.insert(who.clone(), level);
        } else {
            self.levels.remove(who);
        }
    }

    pub fn mine(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        node: NodeId,
        level: u8,
        catalog: impl FnOnce(NodeId) -> Option<Mineral>,
    ) -> bool {
        if self.level(who) != Some(level)
            || self.haul(sim, who) != Haul::default()
            || sim.mine_deposit(who, node, catalog).is_err()
        {
            return false;
        }
        self.hauls.insert(
            who.clone(),
            Haul {
                ore: Some(node),
                ..Haul::default()
            },
        );
        true
    }

    pub fn deposit(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        place: Warehouse,
    ) -> bool {
        let pack = self.haul(sim, who);
        if self.level(who).is_some()
            || !sim.store_haul(
                who,
                place,
                Stock {
                    materials: pack.materials,
                    food: pack.food,
                    produce: pack.produce,
                },
                pack.ore,
            )
        {
            return false;
        }
        self.hauls.remove(who);
        true
    }

    pub fn fetch(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        place: Warehouse,
        want: Load,
    ) -> bool {
        let yard = self.role(who) == Some(Role::Herder)
            && self.haul(sim, who) == Haul::default()
            && sim.herd_alive(place.building)
            && match sim.pasture(place.building) {
                None => want == Loose::Fibre.yields(),
                Some(pen) => {
                    want == Loose::Fibre.yields() && pen.wants_feed(sim.tick())
                        || want == pen.wood() && pen.ready.is_some_and(|t| t > sim.tick())
                }
            };
        if (!yard && self.role(who) != Some(Role::Settler)) || want.is_empty() {
            return false;
        }
        let mut pack = self.haul(sim, who);
        let Some(stock) = sim.take_stock(who, place, Some(want)) else {
            return false;
        };
        if stock.materials.is_empty() {
            return false;
        }
        pack.materials = pack.materials.plus(stock.materials);
        self.hauls.insert(who.clone(), pack);
        true
    }

    pub fn deliver(&mut self, sim: &mut SimulationEngine, who: &CharacterId, reach: u32) -> bool {
        let Some(to) = self.leader() else {
            return false;
        };
        let pack = self.haul(sim, who);
        if self.level(who).is_some() || pack == Haul::default() {
            return false;
        }
        let done = if let Some(node) = pack.ore {
            sim.give_ore(who, to, node, reach)
        } else {
            sim.pass_haul(who, to, pack.materials, pack.food, reach)
        };
        if !done {
            return false;
        }
        self.hauls.remove(who);
        true
    }

    /// Use the same collision, time, hunger and event accounting as a caravan.
    pub fn step(
        &self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        goal: GroundPoint,
        pace: u32,
        area: &WalkArea,
    ) -> Option<WalkingStep> {
        self.role(who)?;
        if !sim
            .world()
            .character_life(self.leader()?)
            .is_ok_and(|life| life.is_alive())
        {
            return None;
        }
        sim.follow_road(who, goal, pace, area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SimulationCommand;
    use chronicles_core::{Character, WalkRect};
    use chronicles_time::GameDate;

    #[test]
    fn a_load_survives_a_save_and_only_changes_hands_once_at_close_range() {
        let date = GameDate::new(1200, 1, 1).unwrap();
        let mut sim = SimulationEngine::new(date, 7, 10);
        let [a, b] = ["leader", "worker"].map(CharacterId::from);
        for (id, x) in [(&a, 0), (&b, 10)] {
            sim.execute(SimulationCommand::AddCharacter(Character {
                id: id.clone(),
                name: id.0.clone(),
                birth_date: GameDate::new(1170, 1, 1).unwrap(),
                home_village: None,
            }))
            .unwrap();
            sim.execute(SimulationCommand::PlaceCharacter {
                character: id.clone(),
                position: GroundPoint { x, z: 0 },
            })
            .unwrap();
        }
        let mut party = Company::default();
        assert!(party.order(&sim, &a, &b, Order::Join, 10));
        assert!(party.order(&sim, &a, &b, Order::Assign(Role::Woodcutter), 10));
        let node = NodeId {
            seed: 7,
            x: 20,
            z: 0,
            source: Source::Tree,
        };
        let sites = [node].into_iter().collect();
        assert!(party.fell_or_quarry(&mut sim, &b, node, &sites));
        assert!(!party.fell_or_quarry(&mut sim, &b, node, &sites));
        assert!(party.order(&sim, &a, &b, Order::Assign(Role::Forager), 10));
        let patch = Patch {
            x: 10,
            z: 10,
            kind: Loose::Fruit,
        };
        assert!(party.collect(&mut sim, &b, patch, 10));
        assert!(!party.collect(&mut sim, &b, patch, 10));
        let mut party: Company =
            serde_json::from_str(&serde_json::to_string(&party).unwrap()).unwrap();
        assert!(party.valid(&sim));
        assert!(!party.deliver(&mut sim, &b, 9));
        assert_eq!(sim.world().resources.carried(&b).food, 1);
        assert!(party.deliver(&mut sim, &b, 10));
        assert!(!party.deliver(&mut sim, &b, 10));
        assert_eq!(sim.world().resources.carried(&a).food, 1);
        assert_eq!(sim.world().resources.carried(&b).food, 0);
        assert_eq!(sim.world().harvest.load(&a).wood, 3);
        assert!(sim.world().harvest_valid());
    }

    #[test]
    fn orders_require_contact_and_survive_serialization_without_stealing_command() {
        let date = GameDate::new(1200, 1, 1).unwrap();
        let mut sim = SimulationEngine::new(date, 7, 10);
        let [a, b, c] = ["a", "b", "c"].map(CharacterId::from);
        let point = |x| GroundPoint { x, z: 0 };
        for (id, x) in [(&a, 0), (&b, 10), (&c, 20)] {
            sim.execute(SimulationCommand::AddCharacter(Character {
                id: id.clone(),
                name: format!("Person {x}"),
                birth_date: GameDate::new(1170, 1, 1).unwrap(),
                home_village: None,
            }))
            .unwrap();
            sim.execute(SimulationCommand::PlaceCharacter {
                character: id.clone(),
                position: point(x),
            })
            .unwrap();
        }
        let mut party = Company::default();
        let soldier = Order::Assign(Role::Soldier);
        assert!(!party.order(&sim, &a, &a, Order::Join, 10));
        assert!(!party.order(&sim, &a, &c, Order::Join, 10));
        assert!(!party.order(&sim, &a, &b, soldier, 10));
        assert!(party.order(&sim, &a, &b, Order::Join, 10));
        assert!(!party.order(&sim, &c, &b, soldier, 10));
        assert!(party.order(&sim, &a, &b, soldier, 10));
        assert!(!party.order(&sim, &a, &b, Order::Join, 10));
        let mut loaded: Company =
            serde_json::from_slice(&serde_json::to_vec(&party).unwrap()).unwrap();
        assert!(loaded.valid(&sim));
        let mut invalid = loaded.clone();
        invalid.leader = Some(b.clone());
        assert!(!invalid.valid(&sim));
        invalid.leader = Some(CharacterId::from("missing"));
        assert!(!invalid.valid(&sim));
        assert_eq!(loaded.role(&b), Some(Role::Soldier));
        let mut area = WalkArea {
            bounds: WalkRect {
                min: point(0),
                max: point(20),
            },
            obstacles: vec![WalkRect {
                min: point(8),
                max: point(9),
            }],
        };
        assert!(loaded.step(&mut sim, &b, point(0), 4, &area).is_none());
        area.obstacles.clear();
        assert_eq!(
            loaded.step(&mut sim, &b, point(0), 4, &area).unwrap().to,
            point(6)
        );
        assert!(loaded.order(&sim, &a, &b, Order::Leave, 10));
        assert!(loaded.is_empty() && loaded.valid(&sim));
        assert!(loaded.step(&mut sim, &b, point(0), 4, &area).is_none());
    }
}
