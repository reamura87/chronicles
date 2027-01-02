//! A warehouse is identified by the persistent building number. The caller
//! supplies its current access rectangle, just as it supplies a gathering site.
//! A mineral never leaves the extraction ledger. Only its custodian changes.
use super::{HarvestLedger, NodeId, load::Load, minerals::Mineral};
use crate::{WalkRect, WorldState};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Warehouse {
    pub building: u64,
    pub access: WalkRect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    pub materials: Load,
    pub food: u32,
    /// Subtotals of food. Older, unlabelled portions include gathered fruit.
    #[serde(default, skip_serializing_if = "Produce::empty")]
    pub produce: Produce,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Produce {
    pub harvest: u32,
    pub eggs: u32,
    pub milk: u32,
}

impl Produce {
    pub fn empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn limited(self, food: u32) -> Self {
        let harvest = self.harvest.min(food);
        let eggs = self.eggs.min(food - harvest);
        let milk = self.milk.min(food - harvest - eggs);
        Self {
            harvest,
            eggs,
            milk,
        }
    }

    fn plus(self, other: Self) -> Self {
        Self {
            harvest: self.harvest + other.harvest,
            eggs: self.eggs + other.eggs,
            milk: self.milk + other.milk,
        }
    }
}

impl HarvestLedger {
    pub fn stored(&self, id: u64) -> Stock {
        self.stores.get(&id).copied().unwrap_or_default()
    }

    pub fn warehouses(&self) -> impl Iterator<Item = u64> + '_ {
        self.stores.keys().copied()
    }

    pub fn stored_minerals(&self, id: u64) -> impl Iterator<Item = Mineral> + '_ {
        self.deposits
            .iter()
            .filter(move |d| d.warehouse == Some(id))
            .map(|d| d.mineral)
    }

    pub fn holds_ore(&self, actor: &CharacterId, node: NodeId) -> bool {
        self.deposits
            .binary_search_by_key(&node, |d| d.node)
            .is_ok_and(|i| self.deposits[i].owner.as_ref() == Some(actor))
    }
}

fn fits(a: Load, b: Load) -> bool {
    a.each()
        .into_iter()
        .zip(b.each())
        .all(|(a, b)| a.checked_add(b).is_some())
}

impl WorldState {
    /// The daily household schedule consumes whole portions. Remaining
    /// fractions stay with the household. Milk and eggs are used first.
    pub fn issue_food(&mut self, building: u64, requested: u32) -> u32 {
        let Some(store) = self.harvest.stores.get_mut(&building) else {
            return 0;
        };
        let taken = requested.min(store.food);
        store.food -= taken;
        let p = &mut store.produce;
        let milk = taken.min(p.milk);
        let eggs = (taken - milk).min(p.eggs);
        p.milk -= milk;
        p.eggs -= eggs;
        p.harvest = p.harvest.saturating_sub(taken - milk - eggs);
        taken
    }

    /// The pen and its living animals are checked in the simulation.
    /// Commit the feed and the collected servings together.
    pub fn tend_livestock(&mut self, who: &CharacterId, fodder: u32, meals: u32) -> bool {
        let held = self.harvest.load(who);
        if !self.character_life(who).is_ok_and(|s| s.is_alive())
            || held.fibre < fodder
            || meals > 0 && !self.resources.reap(who, meals)
        {
            return false;
        }
        if fodder > 0 {
            self.harvest.keep(
                who,
                Load {
                    fibre: held.fibre - fodder,
                    ..held
                },
            );
        }
        true
    }

    fn at_store(&self, who: &CharacterId, place: Warehouse) -> bool {
        place.building != 0
            && self.character_life(who).is_ok_and(|s| s.is_alive())
            && self
                .spatial_state(who)
                .is_some_and(|s| place.access.contains(s.position()))
    }

    pub fn store_haul(
        &mut self,
        who: &CharacterId,
        place: Warehouse,
        load: Stock,
        ore: Option<NodeId>,
    ) -> bool {
        let held = self.harvest.load(who);
        let stock = self.harvest.stored(place.building);
        let Some(food) = stock.food.checked_add(load.food) else {
            return false;
        };
        if !self.at_store(who, place)
            || (load == Stock::default() && ore.is_none())
            || load.produce.limited(load.food) != load.produce
            || held.least(load.materials) != load.materials
            || !fits(stock.materials, load.materials)
            || ore.is_some_and(|n| !self.harvest.holds_ore(who, n))
            || !self.resources.unload_food(who, load.food)
        {
            return false;
        }
        if let Some(node) = ore {
            let i = self
                .harvest
                .deposits
                .binary_search_by_key(&node, |d| d.node)
                .expect("validated receipt");
            let receipt = &mut self.harvest.deposits[i];
            receipt.owner = None;
            receipt.warehouse = Some(place.building);
        }
        self.harvest.keep(who, held.less(load.materials));
        self.harvest.stores.insert(
            place.building,
            Stock {
                materials: stock.materials.plus(load.materials),
                food,
                produce: stock.produce.plus(load.produce),
            },
        );
        true
    }

    /// A builder takes only the missing materials. A player collects the
    /// entire stock, including provisions and the original ore receipts.
    pub fn take_stock(
        &mut self,
        who: &CharacterId,
        place: Warehouse,
        want: Option<Load>,
    ) -> Option<Stock> {
        if !self.at_store(who, place) {
            return None;
        }
        let stock = self.harvest.stored(place.building);
        let held = self.harvest.load(who);
        let materials = want.map_or(stock.materials, |w| stock.materials.least(w));
        let food = if want.is_none() { stock.food } else { 0 };
        if !fits(held, materials) || (food > 0 && !self.resources.reap(who, food)) {
            return None;
        }
        if want.is_none() {
            for d in &mut self.harvest.deposits {
                if d.warehouse == Some(place.building) {
                    d.warehouse = None;
                    d.owner = Some(who.clone());
                }
            }
            self.harvest.stores.remove(&place.building);
        } else if let Some(s) = self.harvest.stores.get_mut(&place.building) {
            s.materials = s.materials.less(materials);
        }
        self.harvest.keep(who, held.plus(materials));
        Some(Stock {
            materials,
            food,
            produce: stock.produce.limited(food),
        })
    }

    pub fn give_ore(
        &mut self,
        from: &CharacterId,
        to: &CharacterId,
        node: NodeId,
        reach: u32,
    ) -> bool {
        if !self.harvest.holds_ore(from, node)
            || !self.pass_haul(from, to, Load::default(), 0, reach)
        {
            return false;
        }
        let i = self
            .harvest
            .deposits
            .binary_search_by_key(&node, |d| d.node)
            .expect("validated receipt");
        self.harvest.deposits[i].owner = Some(to.clone());
        true
    }
}
