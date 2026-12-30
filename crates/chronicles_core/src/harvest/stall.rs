//! Goods that change hands at a market stall or when work is delivered.
//! What a trader brings from elsewhere is counted, so that the ledger still
//! knows where every piece of wood and stone came from.
use super::craft::Goods;
use super::{HarvestLedger, Materials};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Ware {
    Food,
    Wood,
    Stone,
    Clay,
    Fibre,
    Axe,
    Pick,
    Sword,
}

impl Ware {
    pub const ALL: [Self; 8] = [
        Self::Food,
        Self::Wood,
        Self::Stone,
        Self::Clay,
        Self::Fibre,
        Self::Axe,
        Self::Pick,
        Self::Sword,
    ];
    /// Coins for a meal at the market.
    pub const MEAL: u64 = 3;
    /// Coins for the hands that make a tool: a day of a toolmaker.
    const MADE: u64 = 4;

    /// Wood and stone in one of it.
    pub fn inputs(self) -> (u64, u64) {
        match self {
            Self::Wood => (1, 0),
            Self::Stone => (0, 1),
            Self::Axe => Goods {
                axes: 1,
                ..Goods::default()
            }
            .inputs(),
            Self::Pick => Goods {
                picks: 1,
                ..Goods::default()
            }
            .inputs(),
            Self::Sword => Goods {
                swords: 1,
                ..Goods::default()
            }
            .inputs(),
            _ => (0, 0),
        }
    }

    /// Coins for one: a coin for each piece of what it is made of, as
    /// material is sold for, and a day's work on top of it for a tool.
    pub fn price(self) -> u64 {
        let (wood, stone) = self.inputs();
        match self {
            Self::Food => Self::MEAL,
            Self::Axe | Self::Pick => wood + stone + Self::MADE,
            // A smith is at it for three days.
            Self::Sword => wood + stone + 3 * Self::MADE,
            _ => 1,
        }
    }
}

impl HarvestLedger {
    /// How many somebody carries. Food lies in another ledger.
    pub fn wares(&self, owner: &CharacterId, ware: Ware) -> u32 {
        let load = self.load(owner);
        let goods = self.goods(owner);
        match ware {
            Ware::Food => 0,
            Ware::Wood => load.wood,
            Ware::Stone => load.stone,
            Ware::Clay => load.clay,
            Ware::Fibre => load.fibre,
            Ware::Axe => goods.axes,
            Ware::Pick => goods.picks,
            Ware::Sword => goods.swords,
        }
    }

    fn put(&mut self, owner: &CharacterId, ware: Ware, count: u32) {
        let mut load = self.load(owner);
        let mut goods = self.goods(owner);
        match ware {
            Ware::Food => return,
            Ware::Wood => load.wood = count,
            Ware::Stone => load.stone = count,
            Ware::Clay => load.clay = count,
            Ware::Fibre => load.fibre = count,
            Ware::Axe => goods.axes = count,
            Ware::Pick => goods.picks = count,
            Ware::Sword => goods.swords = count,
        }
        if matches!(ware, Ware::Axe | Ware::Pick | Ware::Sword) {
            self.products.insert(owner.clone(), goods);
        } else {
            self.keep(owner, load);
        }
    }

    /// Moves them from one bag to another, or does nothing at all.
    pub(crate) fn pass(
        &mut self,
        from: &CharacterId,
        to: &CharacterId,
        ware: Ware,
        count: u32,
    ) -> bool {
        let (Some(left), Some(got)) = (
            self.wares(from, ware).checked_sub(count),
            self.wares(to, ware).checked_add(count),
        ) else {
            return false;
        };
        if from != to {
            self.put(from, ware, left);
            self.put(to, ware, got);
        }
        true
    }

    /// Materials leave the character ledger at a depot. Finished tools take
    /// their inputs with them, including wood or stone harvested locally.
    pub(crate) fn ship(&mut self, owner: &CharacterId, ware: Ware, count: u32) -> bool {
        let Some(left) = self.wares(owner, ware).checked_sub(count) else {
            return false;
        };
        let (wood, stone) = ware.inputs();
        let total = |had: u32, units| u32::try_from(u64::from(had) + u64::from(count) * units).ok();
        let (Some(wood), Some(stone)) = (
            total(self.shipped.wood, wood),
            total(self.shipped.stone, stone),
        ) else {
            return false;
        };
        self.put(owner, ware, left);
        self.shipped = Materials { wood, stone };
        true
    }

    /// Brought here from elsewhere, or made by hand out of what an employer
    /// had. Its wood and stone are counted as having come in.
    pub(crate) fn bring(&mut self, to: &CharacterId, ware: Ware, count: u32) -> bool {
        let one = ware.inputs();
        let more =
            |had: u32, each: u64| u32::try_from(u64::from(had) + each * u64::from(count)).ok();
        let (Some(wood), Some(stone), Some(got)) = (
            more(self.brought.wood, one.0),
            more(self.brought.stone, one.1),
            self.wares(to, ware).checked_add(count),
        ) else {
            return false;
        };
        self.brought = Materials { wood, stone };
        self.put(to, ware, got);
        true
    }
}
