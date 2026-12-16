//! Whole servings held at a ground position or carried by one character.
//! There is no implicit production, spoilage, or change to a need on pickup.

use std::collections::BTreeMap;

use chronicles_ids::CharacterId;
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{BiologicalNeedKind, GroundPoint, NeedSite, WorldError, WorldState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceKind {
    Food,
    Water,
}

impl ResourceKind {
    pub fn for_need(kind: BiologicalNeedKind) -> Option<Self> {
        match kind {
            BiologicalNeedKind::Food => Some(Self::Food),
            BiologicalNeedKind::Water => Some(Self::Water),
            BiologicalNeedKind::Sleep => None,
        }
    }

    pub fn need(self) -> BiologicalNeedKind {
        match self {
            Self::Food => BiologicalNeedKind::Food,
            Self::Water => BiologicalNeedKind::Water,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub food: u32,
    pub water: u32,
}

impl Inventory {
    pub fn count(self, kind: ResourceKind) -> u32 {
        match kind {
            ResourceKind::Food => self.food,
            ResourceKind::Water => self.water,
        }
    }

    fn set(&mut self, kind: ResourceKind, value: u32) {
        match kind {
            ResourceKind::Food => self.food = value,
            ResourceKind::Water => self.water = value,
        }
    }

    fn add(&mut self, kind: ResourceKind, quantity: u32) -> Result<(), ResourceError> {
        let amount = self.count(kind).checked_add(quantity).ok_or(ResourceError::Overflow)?;
        self.set(kind, amount);
        Ok(())
    }

    fn take(&mut self, kind: ResourceKind, quantity: u32) -> Result<(), ResourceError> {
        let amount = self.count(kind).checked_sub(quantity).ok_or(ResourceError::Insufficient)?;
        self.set(kind, amount);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceAction {
    Restock {
        position: GroundPoint,
        kind: ResourceKind,
        quantity: u32,
    },
    Collect {
        character: CharacterId,
        position: GroundPoint,
        kind: ResourceKind,
        quantity: u32,
    },
    Deposit {
        character: CharacterId,
        position: GroundPoint,
        kind: ResourceKind,
        quantity: u32,
    },
    /// Spend exactly one carried serving. The caller supplies the resulting
    /// satisfaction explicitly, subject to the existing normalized bounds.
    Consume {
        character: CharacterId,
        kind: ResourceKind,
        target_level: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceOrder {
    pub sequence: u64,
    pub action: ResourceAction,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ResourceError {
    #[error("resource quantity must be positive")]
    EmptyQuantity,
    #[error("insufficient servings")]
    Insufficient,
    #[error("resource count would overflow")]
    Overflow,
    #[error("character must be at the transfer position")]
    WrongPosition,
    #[error("a serving must improve the associated need")]
    NoImprovement,
    #[error("stale, conflicting or skipped resource sequence")]
    SequenceConflict,
    #[error(transparent)]
    World(#[from] WorldError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceReceipt {
    pub order: ResourceOrder,
    pub date: GameDate,
    /// Present only when a carried serving was consumed.
    pub previous_level: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteUse {
    NoServingNeeded,
    Used(ResourceKind),
    Depleted(ResourceKind),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceLedger {
    // Separate integer keys keep JSON saves compatible with negative coordinates.
    sites: BTreeMap<i32, BTreeMap<i32, Inventory>>,
    bags: BTreeMap<CharacterId, Inventory>,
    last: Option<ResourceOrder>,
}

impl ResourceLedger {
    pub fn stock(&self, at: GroundPoint) -> Inventory {
        self.sites.get(&at.x).and_then(|row| row.get(&at.z)).copied().unwrap_or_default()
    }

    pub fn carried(&self, character: &CharacterId) -> Inventory {
        self.bags.get(character).copied().unwrap_or_default()
    }

    pub fn available(&self, site: &NeedSite) -> bool {
        ResourceKind::for_need(site.kind)
            .is_none_or(|kind| self.stock(site.position).count(kind) > 0)
    }

    pub fn next_sequence(&self) -> Result<u64, ResourceError> {
        self.last.as_ref().map_or(0, |last| last.sequence)
            .checked_add(1).ok_or(ResourceError::SequenceConflict)
    }

    pub(crate) fn remove_owner(&mut self, id: &CharacterId) {
        self.bags.remove(id);
    }

    fn store(&mut self, at: GroundPoint, stock: Inventory) {
        self.sites.entry(at.x).or_default().insert(at.z, stock);
    }

    /// Called only after confirming the resident arrived and would benefit.
    pub(crate) fn serve(&mut self, site: NeedSite) -> SiteUse {
        let Some(kind) = ResourceKind::for_need(site.kind) else {
            return SiteUse::NoServingNeeded;
        };
        let mut stock = self.stock(site.position);
        if stock.take(kind, 1).is_err() {
            return SiteUse::Depleted(kind);
        }
        self.store(site.position, stock);
        SiteUse::Used(kind)
    }
}

/// A carried serving competes at zero distance for the same need.
/// Only explicitly known sites contribute their target levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvisionPlan {
    Visit(NeedSite),
    UseBag { kind: ResourceKind, target_level: u8 },
}

impl WorldState {
    pub fn plan_provision(
        &self,
        character: &CharacterId,
        known_sites: &[NeedSite],
    ) -> Result<Option<ProvisionPlan>, WorldError> {
        if !self.character_life(character)?.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(character.clone()));
        }
        if known_sites.iter().any(|site| site.target_level > 100) {
            return Err(WorldError::InvalidBiologicalNeedLevel);
        }
        let state = self.spatial_state(character)
            .ok_or_else(|| WorldError::CharacterNotPlaced(character.clone()))?;
        if state.need_visit().is_some() {
            return Ok(None);
        }
        let bag = self.resources.carried(character);
        let mut choices = Vec::new();
        for &site in known_sites {
            if ResourceKind::for_need(site.kind).is_some_and(|kind| bag.count(kind) > 0) {
                choices.push(NeedSite { position: state.position(), ..site });
            } else if self.resources.available(&site) {
                choices.push(site);
            }
        }
        let needs = self.biological_needs(character)?;
        let Some(goal) = crate::choose_need_site(needs, state.position(), &choices)? else {
            return Ok(None);
        };
        if let Some(kind) = ResourceKind::for_need(goal.kind)
            && bag.count(kind) > 0
        {
            return Ok(Some(ProvisionPlan::UseBag { kind, target_level: goal.target_level }));
        }
        Ok(Some(ProvisionPlan::Visit(goal)))
    }

    fn require_resource_owner(&self, id: &CharacterId) -> Result<(), ResourceError> {
        if !self.character_life(id)?.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()).into());
        }
        Ok(())
    }

    /// Explicit orders use a monotonic sequence. Immediate identical retries
    /// are silent. Older requests cannot be applied twice after another order.
    pub fn apply_resource_order(
        &mut self,
        order: ResourceOrder,
    ) -> Result<Option<ResourceReceipt>, ResourceError> {
        if self.resources.last.as_ref() == Some(&order) {
            return Ok(None);
        }
        if order.sequence != self.resources.next_sequence()? {
            return Err(ResourceError::SequenceConflict);
        }
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        let mut previous_level = None;
        match &order.action {
            ResourceAction::Restock { position, kind, quantity } => {
                if *quantity == 0 {
                    return Err(ResourceError::EmptyQuantity);
                }
                let mut stock = self.resources.stock(*position);
                stock.add(*kind, *quantity)?;
                self.resources.store(*position, stock);
            }
            ResourceAction::Collect { character, position, kind, quantity }
            | ResourceAction::Deposit { character, position, kind, quantity } => {
                self.require_resource_owner(character)?;
                if *quantity == 0 {
                    return Err(ResourceError::EmptyQuantity);
                }
                if self.spatial_state(character).map(|state| state.position()) != Some(*position) {
                    return Err(ResourceError::WrongPosition);
                }
                // Check both balances on local copies before committing either.
                let mut stock = self.resources.stock(*position);
                let mut bag = self.resources.carried(character);
                if matches!(&order.action, ResourceAction::Collect { .. }) {
                    stock.take(*kind, *quantity)?;
                    bag.add(*kind, *quantity)?;
                } else {
                    bag.take(*kind, *quantity)?;
                    stock.add(*kind, *quantity)?;
                }
                self.resources.store(*position, stock);
                self.resources.bags.insert(character.clone(), bag);
            }
            ResourceAction::Consume { character, kind, target_level } => {
                self.require_resource_owner(character)?;
                let need = kind.need();
                if *target_level > 100 {
                    return Err(WorldError::InvalidBiologicalNeedLevel.into());
                }
                if self.biological_needs(character)?.level(need) >= *target_level {
                    return Err(ResourceError::NoImprovement);
                }
                let mut bag = self.resources.carried(character);
                bag.take(*kind, 1)?;
                let (_, before) = self.set_biological_need_level(character, need, *target_level)?;
                previous_level = Some(before);
                self.resources.bags.insert(character.clone(), bag);
            }
        }
        self.resources.last = Some(order.clone());
        Ok(Some(ResourceReceipt { order, date, previous_level }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Character;
    use ResourceKind::{Food, Water};

    const HERE: GroundPoint = GroundPoint { x: -10, z: 3 };
    const THERE: GroundPoint = GroundPoint { x: -5, z: 3 };

    fn id(name: &str) -> CharacterId {
        CharacterId::from(name)
    }

    fn setup() -> WorldState {
        let mut world = WorldState {
            date: Some(GameDate::new(2026, 1, 1).unwrap()),
            ..WorldState::default()
        };
        for name in ["b", "a"] {
            world.add_character(Character {
                id: id(name),
                name: name.to_owned(),
                birth_date: GameDate::new(2000, 1, 1).unwrap(),
                home_village: None,
            }).unwrap();
            world.place_character(&id(name), HERE).unwrap();
            world.set_biological_need_level(&id(name), BiologicalNeedKind::Food, 0).unwrap();
        }
        world
    }

    fn site(kind: BiologicalNeedKind, position: GroundPoint) -> NeedSite {
        NeedSite { kind, position, target_level: 100 }
    }

    fn apply(world: &mut WorldState, action: ResourceAction) -> Result<ResourceReceipt, ResourceError> {
        let sequence = world.resources.next_sequence()?;
        Ok(world.apply_resource_order(ResourceOrder { sequence, action })?.unwrap())
    }

    fn stock(world: &mut WorldState, position: GroundPoint, quantity: u32) {
        apply(world, ResourceAction::Restock { position, kind: Food, quantity }).unwrap();
    }

    fn collect(quantity: u32) -> ResourceAction {
        ResourceAction::Collect { character: id("a"), position: HERE, kind: Food, quantity }
    }

    fn consume(level: u8) -> ResourceAction {
        ResourceAction::Consume { character: id("a"), kind: Food, target_level: level }
    }

    #[test]
    fn transfers_conserve_servings_and_consumption_is_personal() {
        let mut world = setup();
        stock(&mut world, HERE, 6);
        apply(&mut world, collect(4)).unwrap();
        assert_eq!(world.resources.carried(&id("a")).food, 4);
        assert_eq!(world.resources.stock(HERE).food, 2);
        assert_eq!(world.biological_needs(&id("a")).unwrap().food, 0);
        apply(&mut world, ResourceAction::Deposit {
            character: id("a"), position: HERE, kind: Food, quantity: 2,
        }).unwrap();
        let result = apply(&mut world, consume(75)).unwrap();
        assert_eq!(result.previous_level, Some(0));
        assert_eq!(world.resources.carried(&id("a")).food, 1);
        assert_eq!(world.resources.stock(HERE).food, 4);
        assert_eq!(world.biological_needs(&id("a")).unwrap().food, 75);
        assert_eq!(world.biological_needs(&id("a")).unwrap().water, 100);
        assert_eq!(world.resources.carried(&id("b")), Inventory::default());
        assert_eq!(world.biological_needs(&id("b")).unwrap().food, 0);
    }

    #[test]
    fn rejected_transfers_never_mutate_either_endpoint_or_sequence() {
        let mut world = setup();
        stock(&mut world, HERE, 2);
        let before = world.resources.clone();
        for (action, error) in [
            (collect(0), ResourceError::EmptyQuantity),
            (collect(3), ResourceError::Insufficient),
            (consume(100), ResourceError::Insufficient),
            (consume(0), ResourceError::NoImprovement),
            (consume(101), ResourceError::World(WorldError::InvalidBiologicalNeedLevel)),
            (ResourceAction::Collect {
                character: id("b"), position: THERE, kind: Food, quantity: 1,
            }, ResourceError::WrongPosition),
            (ResourceAction::Deposit {
                character: id("b"), position: HERE, kind: Water, quantity: 1,
            }, ResourceError::Insufficient),
        ] {
            assert_eq!(apply(&mut world, action), Err(error));
            assert_eq!(world.resources, before);
        }
        assert_eq!(world.biological_needs(&id("a")).unwrap().food, 0);
    }

    #[test]
    fn overflow_cannot_destroy_or_create_stock() {
        let mut world = setup();
        stock(&mut world, HERE, u32::MAX);
        apply(&mut world, collect(u32::MAX)).unwrap();
        stock(&mut world, HERE, u32::MAX);
        let before = world.resources.clone();
        for action in [
            collect(1),
            ResourceAction::Deposit { character: id("a"), position: HERE, kind: Food, quantity: 1 },
            ResourceAction::Restock { position: HERE, kind: Food, quantity: 1 },
        ] {
            assert_eq!(apply(&mut world, action), Err(ResourceError::Overflow));
            assert_eq!(world.resources, before);
        }
    }

    #[test]
    fn legacy_saves_start_empty_and_order_retries_survive_reload() {
        let legacy: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert_eq!(legacy.resources, ResourceLedger::default());
        let mut world = setup();
        stock(&mut world, HERE, 3);
        let receipt = apply(&mut world, collect(1)).unwrap();
        let json = serde_json::to_string(&world).unwrap();
        let mut loaded: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.apply_resource_order(receipt.order.clone()), Ok(None));
        for sequence in [1, 2, 4] {
            let order = ResourceOrder { sequence, action: collect(2) };
            assert_eq!(loaded.apply_resource_order(order), Err(ResourceError::SequenceConflict));
        }
        assert_eq!(loaded.resources, world.resources);
        apply(&mut loaded, consume(100)).unwrap();
        assert_eq!(loaded.apply_resource_order(receipt.order), Err(ResourceError::SequenceConflict));
        assert_eq!(loaded.resources.carried(&id("a")).food, 0);
        assert_eq!(loaded.resources.stock(HERE).food, 2);
    }

    #[test]
    fn stable_arrival_order_prevents_double_spending_the_last_serving() {
        let mut world = setup();
        stock(&mut world, THERE, 1);
        let food = site(BiologicalNeedKind::Food, THERE);
        for name in ["b", "a"] {
            assert_eq!(world.seek_needs(&id(name), &[food], 5), Ok(Some(food)));
        }
        assert_eq!(world.resources.stock(THERE).food, 1);
        world.advance_walking();
        let results = world.resolve_need_visits();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].character, id("a"));
        assert_eq!(results[0].site_use, SiteUse::Used(Food));
        assert_eq!(results[1].site_use, SiteUse::Depleted(Food));
        assert_eq!(world.resources.stock(THERE).food, 0);
        assert_eq!(world.biological_needs(&id("a")).unwrap().food, 100);
        assert_eq!(world.biological_needs(&id("b")).unwrap().food, 0);
        assert!(world.resolve_need_visits().is_empty());
        world.advance_walking();
        assert_eq!(world.seek_needs(&id("b"), &[food], 5), Ok(None));
        stock(&mut world, THERE, 1);
        assert_eq!(world.seek_needs(&id("b"), &[food], 5), Ok(Some(food)));
    }

    #[test]
    fn planning_skips_empty_sites_and_uses_a_spare_without_walking() {
        let mut world = setup();
        let owner = id("a");
        let near = site(BiologicalNeedKind::Food, HERE);
        let far = site(BiologicalNeedKind::Food, THERE);
        stock(&mut world, THERE, 3);
        assert_eq!(world.plan_provision(&owner, &[near]), Ok(None));
        assert_eq!(world.plan_provision(&owner, &[near, far]), Ok(Some(ProvisionPlan::Visit(far))));
        stock(&mut world, HERE, 1);
        apply(&mut world, collect(1)).unwrap();
        assert_eq!(world.plan_provision(&owner, &[near, far]), Ok(Some(ProvisionPlan::UseBag {
            kind: Food, target_level: 100,
        })));
        apply(&mut world, consume(100)).unwrap();
        assert_eq!(world.plan_provision(&owner, &[near, far]), Ok(None));
        assert_eq!(world.resources.stock(THERE).food, 3);
    }

    #[test]
    fn rest_needs_no_stock_and_an_empty_food_site_cannot_block_it() {
        let mut world = setup();
        let owner = id("b");
        world.set_biological_need_level(&owner, BiologicalNeedKind::Sleep, 15).unwrap();
        let bed = site(BiologicalNeedKind::Sleep, HERE);
        let meal = site(BiologicalNeedKind::Food, HERE);
        assert_eq!(world.seek_needs(&owner, &[meal, bed], 1), Ok(Some(bed)));
        assert_eq!(world.resolve_need_visits()[0].site_use, SiteUse::NoServingNeeded);
        assert_eq!(world.resources, ResourceLedger::default());
        assert_eq!(world.biological_needs(&owner).unwrap().sleep, 100);
        assert_eq!(world.biological_needs(&owner).unwrap().food, 0);
    }

    #[test]
    fn death_freezes_the_bag_and_removal_cleans_only_the_owner() {
        let mut world = setup();
        stock(&mut world, HERE, 3);
        apply(&mut world, collect(1)).unwrap();
        apply(&mut world, ResourceAction::Collect {
            character: id("b"), position: HERE, kind: Food, quantity: 1,
        }).unwrap();
        world.kill_character(&id("a")).unwrap();
        assert_eq!(apply(&mut world, consume(100)), Err(ResourceError::World(WorldError::CharacterAlreadyDead(id("a")))));
        assert_eq!(world.resources.carried(&id("a")).food, 1);
        world.remove_character(&id("a")).unwrap();
        assert_eq!(world.resources.carried(&id("a")).food, 0);
        assert_eq!(world.resources.carried(&id("b")).food, 1);
        assert_eq!(world.resources.stock(HERE).food, 1);
    }
}
