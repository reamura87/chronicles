//! Stone-tool recipes operate on copies until all requirements pass.
use super::minerals::Mineral;
use super::{HarvestLedger, Materials};
use crate::WorldState;
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goods {
    pub handles: u32,
    pub axes: u32,
    pub frames: u32,
    #[serde(default)]
    pub picks: u32,
    #[serde(default)]
    pub swords: u32,
    /// Strips of fibre to dress a wound with.
    #[serde(default)]
    pub bandages: u32,
}

impl Goods {
    // Include raw inputs embodied in finished goods when validating saves.
    pub(super) fn inputs(self) -> (u64, u64) {
        let axes = u64::from(self.axes);
        let frames = u64::from(self.frames);
        let tools = axes + u64::from(self.picks) + u64::from(self.swords);
        (u64::from(self.handles) + tools + 2 * frames, tools + frames)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Technique {
    Handwork,
    #[default]
    StoneTools,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipe {
    Handle,
    StoneAxe,
    Pick,
    /// Teeth of flint along a wooden blade.
    FlintSword,
    /// Forged from two pieces of ore and whetted on a stone.
    IronSword,
    WallFrame,
    /// Fibre beaten soft and rolled up.
    Bandage,
}

impl Recipe {
    /// Bundles of fibre in a bandage.
    pub const STRIPS: u32 = 2;
    /// Pieces of iron ore in a sword.
    pub const ORE: u32 = 2;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftError {
    Paused,
    Unavailable,
    Technique,
    Wood,
    Stone,
    Handle,
    Axe,
    Iron,
    Fibre,
    Overflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crafted {
    pub actor: CharacterId,
    pub recipe: Recipe,
    pub spent: Materials,
}

impl HarvestLedger {
    pub fn goods(&self, actor: &CharacterId) -> Goods {
        self.products.get(actor).copied().unwrap_or_default()
    }
}

impl WorldState {
    pub fn craft(&mut self, actor: &CharacterId, recipe: Recipe) -> Result<Crafted, CraftError> {
        if !self.character_life(actor).is_ok_and(|life| life.is_alive()) {
            return Err(CraftError::Unavailable);
        }
        let ledger = &mut self.harvest;
        if recipe == Recipe::Bandage {
            // Hands are enough for it.
            let mut load = ledger.load(actor);
            let mut goods = ledger.goods(actor);
            load.fibre = load.fibre.checked_sub(Recipe::STRIPS).ok_or(CraftError::Fibre)?;
            goods.bandages = goods.bandages.checked_add(1).ok_or(CraftError::Overflow)?;
            ledger.keep(actor, load);
            ledger.products.insert(actor.clone(), goods);
            return Ok(Crafted { actor: actor.clone(), recipe, spent: Materials::default() });
        }
        if recipe != Recipe::Handle && ledger.technique != Technique::StoneTools {
            return Err(CraftError::Technique);
        }
        let mut goods = ledger.goods(actor);
        let mut bag = ledger.carried(actor);
        let (output, spent) = match recipe {
            Recipe::Handle => (&mut goods.handles, Materials { wood: 1, stone: 0 }),
            Recipe::StoneAxe => {
                goods.handles = goods.handles.checked_sub(1).ok_or(CraftError::Handle)?;
                (&mut goods.axes, Materials { wood: 0, stone: 1 })
            }
            Recipe::Pick => {
                goods.handles = goods.handles.checked_sub(1).ok_or(CraftError::Handle)?;
                (&mut goods.picks, Materials { wood: 0, stone: 1 })
            }
            Recipe::FlintSword | Recipe::IronSword => {
                goods.handles = goods.handles.checked_sub(1).ok_or(CraftError::Handle)?;
                let stone = if recipe == Recipe::IronSword {
                    if ledger.mineral_count(actor, Mineral::Iron) < Recipe::ORE {
                        return Err(CraftError::Iron);
                    }
                    1
                } else {
                    2
                };
                (&mut goods.swords, Materials { wood: 0, stone })
            }
            Recipe::WallFrame => {
                if goods.axes == 0 {
                    return Err(CraftError::Axe);
                }
                (&mut goods.frames, Materials { wood: 2, stone: 1 })
            }
            Recipe::Bandage => unreachable!("made above"),
        };
        bag.wood = bag.wood.checked_sub(spent.wood).ok_or(CraftError::Wood)?;
        bag.stone = bag.stone.checked_sub(spent.stone).ok_or(CraftError::Stone)?;
        *output = output.checked_add(1).ok_or(CraftError::Overflow)?;
        ledger.carried.insert(actor.clone(), bag);
        ledger.products.insert(actor.clone(), goods);
        if recipe == Recipe::IronSword {
            ledger.spend_mineral(actor, Mineral::Iron, Recipe::ORE);
        }
        Ok(Crafted { actor: actor.clone(), recipe, spent })
    }

    /// One bandage is wound about somebody and gone. False if there is none.
    pub fn use_bandage(&mut self, actor: &CharacterId) -> bool {
        let mut goods = self.harvest.goods(actor);
        let Some(left) = goods.bandages.checked_sub(1) else { return false };
        goods.bandages = left;
        self.harvest.products.insert(actor.clone(), goods);
        true
    }
}
