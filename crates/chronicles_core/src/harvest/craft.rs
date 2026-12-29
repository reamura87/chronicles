//! Stone-tool recipes operate on copies until all requirements pass.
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
}

impl Goods {
    // Include raw inputs embodied in finished goods when validating saves.
    pub(super) fn inputs(self) -> (u64, u64) {
        let axes = u64::from(self.axes);
        let frames = u64::from(self.frames);
        let tools = axes + u64::from(self.picks);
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
    WallFrame,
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
            Recipe::WallFrame => {
                if goods.axes == 0 {
                    return Err(CraftError::Axe);
                }
                (&mut goods.frames, Materials { wood: 2, stone: 1 })
            }
        };
        bag.wood = bag.wood.checked_sub(spent.wood).ok_or(CraftError::Wood)?;
        bag.stone = bag.stone.checked_sub(spent.stone).ok_or(CraftError::Stone)?;
        *output = output.checked_add(1).ok_or(CraftError::Overflow)?;
        ledger.carried.insert(actor.clone(), bag);
        ledger.products.insert(actor.clone(), goods);
        Ok(Crafted { actor: actor.clone(), recipe, spent })
    }
}
