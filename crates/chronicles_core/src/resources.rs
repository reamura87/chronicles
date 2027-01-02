//! Whole servings held at a ground position or carried by one character.
//! There is no implicit production, spoilage, or change to a need on pickup.

use std::collections::BTreeMap;

use chronicles_ids::CharacterId;
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::harvest::stall::Ware;
use crate::{BiologicalNeedKind, GroundPoint, NeedSite, WorldError, WorldState};

/// How near two have to stand to trade, in decimetres.
pub const TRADE_REACH: i64 = 40;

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
    /// Use a nearby drinking or sleeping site from the scenario.
    UseSite { character: CharacterId, site: NeedSite },
    /// One initial endowment. Existing accounts cannot be overwritten.
    OpenWallet { character: CharacterId, balance: u64 },
    /// Coins go from one purse to another: wages, or what is taken. The purse
    /// of the dead can still be emptied.
    Pay { from: CharacterId, to: CharacterId, amount: u64 },
    /// Coins from outside of this ledger: what a household, or the treasury
    /// of the town, gives out. The caller takes them from there.
    Earn { character: CharacterId, amount: u64 },
    /// Goods from outside, as [`ResourceAction::Restock`] is for sites.
    Supply { character: CharacterId, ware: Ware, quantity: u32 },
    /// Deliver goods from the carrier's bag into the receiving settlement.
    Deliver { character: CharacterId, ware: Ware, quantity: u32, gate: GroundPoint },
    /// Goods for coins, `price` for all of them, between two who stand
    /// together.
    Trade { buyer: CharacterId, seller: CharacterId, ware: Ware, quantity: u32, price: u64 },
    /// Reserve food from the seller's bag in a local stall.
    ListFood { seller: CharacterId, quantity: u32, price: u64, radius: u32 },
    /// The buyer confirms a quote, never sets the price.
    BuyFood { buyer: CharacterId, seller: CharacterId, quoted_price: u64 },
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
    #[error("trading paused")]
    TradingPaused,
    #[error("wallet already exists")]
    DuplicateWallet,
    #[error("missing wallet")]
    MissingWallet,
    #[error("seller already has stock on sale")]
    ActiveListing,
    #[error("no food for sale")]
    SoldOut,
    #[error("price must be positive")]
    InvalidPrice,
    #[error("price changed")]
    StaleQuote,
    #[error("insufficient funds")]
    InsufficientFunds,
    #[error("cannot buy from yourself")]
    SelfTrade,
    #[error("outside the market area")]
    OutsideMarket,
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
    /// Present when eating, drinking or resting changed satisfaction.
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
    #[serde(default)]
    wallets: BTreeMap<CharacterId, u64>,
    #[serde(default)]
    stalls: BTreeMap<CharacterId, FoodStall>,
    #[serde(default)]
    purchases: Vec<FoodPurchase>,
    // Separate integer keys keep JSON saves compatible with negative coordinates.
    sites: BTreeMap<i32, BTreeMap<i32, Inventory>>,
    bags: BTreeMap<CharacterId, Inventory>,
    last: Option<ResourceOrder>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodStall {
    pub center: GroundPoint,
    pub radius: u32,
    pub price: u64,
    pub remaining: u32,
}

impl FoodStall {
    pub fn contains(&self, at: GroundPoint) -> bool {
        let dx = self.center.x.abs_diff(at.x);
        let dz = self.center.z.abs_diff(at.z);
        dx <= self.radius && dz <= self.radius - dx
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodPurchase {
    pub sequence: u64,
    pub date: GameDate,
    pub buyer: CharacterId,
    pub seller: CharacterId,
    pub price: u64,
}

impl ResourceLedger {
    pub fn balance(&self, character: &CharacterId) -> Option<u64> {
        self.wallets.get(character).copied()
    }

    pub fn stall(&self, seller: &CharacterId) -> Option<FoodStall> {
        self.stalls.get(seller).copied()
    }

    pub fn purchases(&self) -> &[FoodPurchase] {
        &self.purchases
    }

    pub fn stock(&self, at: GroundPoint) -> Inventory {
        self.sites.get(&at.x).and_then(|row| row.get(&at.z)).copied().unwrap_or_default()
    }

    pub(crate) fn unload_food(&mut self, owner: &CharacterId, quantity:u32) -> bool {
        quantity == 0 || self.bags.get_mut(owner).is_some_and(|bag| bag.take(ResourceKind::Food,quantity).is_ok())
    }

    /// Meals from the owner's own ground. False if their bag is full.
    pub(crate) fn reap(&mut self, owner: &CharacterId, meals: u32) -> bool {
        let mut bag = self.carried(owner);
        let fits = bag.add(ResourceKind::Food, meals).is_ok();
        if fits {
            self.bags.insert(owner.clone(), bag);
        }
        fits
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

    /// No coin and nothing in the bag.
    pub(crate) fn empty_hands(&mut self, id: &CharacterId) {
        self.bags.remove(id);
        if let Some(coins) = self.wallets.get_mut(id) {
            *coins = 0;
        }
    }

    pub(crate) fn remove_owner(&mut self, id: &CharacterId) {
        self.bags.remove(id);
        self.wallets.remove(id);
        self.stalls.remove(id);
        // Completed sales stay in world history.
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

    /// Move only the assigned haul. Check both bags and positions before
    /// changing either inventory, including food consumed during the trip.
    pub fn pass_haul(
        &mut self,
        from: &CharacterId,
        to: &CharacterId,
        materials: crate::harvest::load::Load,
        food: u32,
        reach: u32,
    ) -> bool {
        let position = |id: &CharacterId| {
            self.character_life(id).ok()?.is_alive().then_some(self.spatial_state(id)?.position())
        };
        let Some((a, b)) = position(from).zip(position(to)) else { return false };
        if from == to || a.distance_squared(b) > i128::from(reach).pow(2) {
            return false;
        }
        let held = self.harvest.load(from);
        let other = self.harvest.load(to);
        let mut left = self.resources.carried(from);
        let mut right = self.resources.carried(to);
        if materials.least(held) != materials
            || other.each().into_iter().zip(materials.each()).any(|(n, m)| n.checked_add(m).is_none())
            || left.take(ResourceKind::Food, food).is_err()
            || right.add(ResourceKind::Food, food).is_err()
        {
            return false;
        }
        if food > 0 {
            self.resources.bags.insert(from.clone(), left);
            self.resources.bags.insert(to.clone(), right);
        }
        if !materials.is_empty() {
            self.harvest.keep(from, held.less(materials));
            self.harvest.keep(to, other.plus(materials));
        }
        true
    }

    fn require_resource_owner(&self, id: &CharacterId) -> Result<(), ResourceError> {
        if !self.character_life(id)?.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()).into());
        }
        Ok(())
    }

    /// The demo stall also trades the seller's gathered stock at one coin per unit.
    pub fn buy_material(&mut self, buyer: &CharacterId, seller: &CharacterId,
        source: crate::harvest::Source) -> Result<(), ResourceError> {
        if buyer == seller {
            return Err(ResourceError::SelfTrade);
        }
        let stall = self.resources.stall(seller).ok_or(ResourceError::SoldOut)?;
        for party in [buyer, seller] {
            self.require_resource_owner(party)?;
            let at = self.spatial_state(party).ok_or(ResourceError::WrongPosition)?.position();
            if !stall.contains(at) {
                return Err(ResourceError::OutsideMarket);
            }
        }
        let mut stock = self.harvest.carried(seller);
        let mut bag = self.harvest.carried(buyer);
        let (from, to) = match source {
            crate::harvest::Source::Tree => (&mut stock.wood, &mut bag.wood),
            crate::harvest::Source::Boulder => (&mut stock.stone, &mut bag.stone),
        };
        *from = from.checked_sub(1).ok_or(ResourceError::SoldOut)?;
        *to = to.checked_add(1).ok_or(ResourceError::Overflow)?;
        let debit = self.resources.balance(buyer).ok_or(ResourceError::MissingWallet)?
            .checked_sub(1).ok_or(ResourceError::InsufficientFunds)?;
        let credit = self.resources.balance(seller).ok_or(ResourceError::MissingWallet)?
            .checked_add(1).ok_or(ResourceError::Overflow)?;
        self.resources.wallets.insert(buyer.clone(), debit);
        self.resources.wallets.insert(seller.clone(), credit);
        self.harvest.carried.insert(buyer.clone(), bag);
        self.harvest.carried.insert(seller.clone(), stock);
        Ok(())
    }

    /// Coins from one purse to the other, or nothing.
    fn pay(&mut self, from: &CharacterId, to: &CharacterId, amount: u64) -> Result<(), ResourceError> {
        let debit = self.resources.balance(from).ok_or(ResourceError::MissingWallet)?
            .checked_sub(amount).ok_or(ResourceError::InsufficientFunds)?;
        let credit = self.resources.balance(to).ok_or(ResourceError::MissingWallet)?
            .checked_add(amount).ok_or(ResourceError::Overflow)?;
        if from != to {
            self.resources.wallets.insert(from.clone(), debit);
            self.resources.wallets.insert(to.clone(), credit);
        }
        Ok(())
    }

    /// How many of it somebody carries.
    pub fn wares(&self, owner: &CharacterId, ware: Ware) -> u32 {
        match ware {
            Ware::Food => self.resources.carried(owner).food,
            _ => self.harvest.wares(owner, ware),
        }
    }

    fn trade(
        &mut self,
        buyer: &CharacterId,
        seller: &CharacterId,
        ware: Ware,
        quantity: u32,
        price: u64,
    ) -> Result<(), ResourceError> {
        if buyer == seller {
            return Err(ResourceError::SelfTrade);
        }
        if quantity == 0 {
            return Err(ResourceError::EmptyQuantity);
        }
        let mut places = [GroundPoint { x: 0, z: 0 }; 2];
        for (party, at) in [buyer, seller].into_iter().zip(&mut places) {
            self.require_resource_owner(party)?;
            *at = self.spatial_state(party).ok_or(ResourceError::WrongPosition)?.position();
        }
        let far = |a: i32, b: i32| i64::from(a) - i64::from(b);
        let (dx, dz) = (far(places[0].x, places[1].x), far(places[0].z, places[1].z));
        if dx * dx + dz * dz > TRADE_REACH * TRADE_REACH {
            return Err(ResourceError::OutsideMarket);
        }
        if self.wares(seller, ware) < quantity {
            return Err(ResourceError::SoldOut);
        }
        if self.wares(buyer, ware).checked_add(quantity).is_none() {
            return Err(ResourceError::Overflow);
        }
        self.pay(buyer, seller, price)?;
        // Nothing below can fail: both bags were looked at.
        if ware == Ware::Food {
            let mut from = self.resources.carried(seller);
            let mut to = self.resources.carried(buyer);
            from.food -= quantity;
            to.food += quantity;
            self.resources.bags.insert(seller.clone(), from);
            self.resources.bags.insert(buyer.clone(), to);
        } else {
            self.harvest.pass(seller, buyer, ware, quantity);
        }
        Ok(())
    }

    fn buy_food(
        &mut self,
        buyer: &CharacterId,
        seller: &CharacterId,
        quote: u64,
        sequence: u64,
        date: GameDate,
    ) -> Result<(), ResourceError> {
        if buyer == seller {
            return Err(ResourceError::SelfTrade);
        }
        self.require_resource_owner(buyer)?;
        self.require_resource_owner(seller)?;
        let mut stall = self.resources.stall(seller).ok_or(ResourceError::SoldOut)?;
        if stall.remaining == 0 {
            return Err(ResourceError::SoldOut);
        }
        if stall.price == 0 {
            return Err(ResourceError::InvalidPrice);
        }
        if quote != stall.price {
            return Err(ResourceError::StaleQuote);
        }
        for party in [buyer, seller] {
            let position = self.spatial_state(party).ok_or(ResourceError::WrongPosition)?.position();
            if !stall.contains(position) {
                return Err(ResourceError::OutsideMarket);
            }
        }
        let debit = self.resources.balance(buyer).ok_or(ResourceError::MissingWallet)?
            .checked_sub(quote).ok_or(ResourceError::InsufficientFunds)?;
        let credit = self.resources.balance(seller).ok_or(ResourceError::MissingWallet)?
            .checked_add(quote).ok_or(ResourceError::Overflow)?;
        let mut bag = self.resources.carried(buyer);
        bag.add(ResourceKind::Food, 1)?;
        // No fallible operations after the first write.
        stall.remaining -= 1;
        self.resources.wallets.insert(buyer.clone(), debit);
        self.resources.wallets.insert(seller.clone(), credit);
        self.resources.bags.insert(buyer.clone(), bag);
        self.resources.stalls.insert(seller.clone(), stall);
        self.resources.purchases.push(FoodPurchase {
            sequence, date, buyer: buyer.clone(), seller: seller.clone(), price: quote,
        });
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
            ResourceAction::UseSite { character, site } => {
                self.require_resource_owner(character)?;
                let at = self.spatial_state(character).ok_or(ResourceError::WrongPosition)?.position();
                if at.distance_squared(site.position) > 36 {
                    return Err(ResourceError::WrongPosition);
                }
                if site.kind == BiologicalNeedKind::Food || site.target_level > 100 {
                    return Err(WorldError::InvalidBiologicalNeedLevel.into());
                }
                if self.biological_needs(character)?.level(site.kind) >= site.target_level {
                    return Err(ResourceError::NoImprovement);
                }
                let mut stock = self.resources.stock(site.position);
                if site.kind == BiologicalNeedKind::Water {
                    stock.take(ResourceKind::Water, 1)?;
                }
                let (_, before) = self.set_biological_need_level(character, site.kind, site.target_level)?;
                if site.kind == BiologicalNeedKind::Water {
                    self.resources.store(site.position, stock);
                }
                previous_level = Some(before);
            }
            ResourceAction::OpenWallet { character, balance } => {
                self.require_resource_owner(character)?;
                if self.resources.balance(character).is_some() {
                    return Err(ResourceError::DuplicateWallet);
                }
                self.resources.wallets.insert(character.clone(), *balance);
            }
            ResourceAction::Pay { from, to, amount } => {
                self.require_resource_owner(to)?;
                self.pay(from, to, *amount)?;
            }
            ResourceAction::Earn { character, amount } => {
                self.require_resource_owner(character)?;
                let purse = self.resources.balance(character).ok_or(ResourceError::MissingWallet)?
                    .checked_add(*amount).ok_or(ResourceError::Overflow)?;
                self.resources.wallets.insert(character.clone(), purse);
            }
            ResourceAction::Supply { character, ware, quantity } => {
                self.require_resource_owner(character)?;
                if *quantity == 0 {
                    return Err(ResourceError::EmptyQuantity);
                }
                if *ware == Ware::Food {
                    let mut bag = self.resources.carried(character);
                    bag.add(ResourceKind::Food, *quantity)?;
                    self.resources.bags.insert(character.clone(), bag);
                } else if !self.harvest.bring(character, *ware, *quantity) {
                    return Err(ResourceError::Overflow);
                }
            }
            ResourceAction::Deliver { character, ware, quantity, gate } => {
                self.require_resource_owner(character)?;
                if self.spatial_state(character).is_none_or(|s| s.position() != *gate) {
                    return Err(ResourceError::WrongPosition);
                }
                if *quantity == 0 {
                    return Err(ResourceError::EmptyQuantity);
                }
                if self.wares(character, *ware) < *quantity {
                    return Err(ResourceError::Insufficient);
                }
                if *ware == Ware::Food {
                    let mut bag = self.resources.carried(character);
                    bag.take(ResourceKind::Food, *quantity)?;
                    self.resources.bags.insert(character.clone(), bag);
                } else if !self.harvest.ship(character, *ware, *quantity) {
                    return Err(ResourceError::Overflow);
                }
            }
            ResourceAction::Trade { buyer, seller, ware, quantity, price } => {
                self.trade(buyer, seller, *ware, *quantity, *price)?;
            }
            ResourceAction::ListFood { seller, quantity, price, radius } => {
                self.require_resource_owner(seller)?;
                self.resources.balance(seller).ok_or(ResourceError::MissingWallet)?;
                if *quantity == 0 {
                    return Err(ResourceError::EmptyQuantity);
                }
                if *price == 0 {
                    return Err(ResourceError::InvalidPrice);
                }
                if self.resources.stall(seller).is_some_and(|s| s.remaining > 0) {
                    return Err(ResourceError::ActiveListing);
                }
                let center = self.spatial_state(seller).ok_or(ResourceError::WrongPosition)?.position();
                let mut bag = self.resources.carried(seller);
                bag.take(ResourceKind::Food, *quantity)?;
                self.resources.bags.insert(seller.clone(), bag);
                self.resources.stalls.insert(seller.clone(), FoodStall {
                    center, radius: *radius, price: *price, remaining: *quantity,
                });
            }
            ResourceAction::BuyFood { buyer, seller, quoted_price } => {
                self.buy_food(buyer, seller, *quoted_price, order.sequence, date)?;
            }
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
    fn trade_moves_goods_and_coins_together_or_not_at_all() {
        let mut world = setup();
        let (a, b) = (id("a"), id("b"));
        for (who, balance) in [(&a, 8), (&b, 0)] {
            apply(&mut world, ResourceAction::OpenWallet { character: who.clone(), balance }).unwrap();
        }
        for (ware, quantity) in [(Ware::Food, 3), (Ware::Wood, 4), (Ware::Axe, 1), (Ware::Clay, 2)] {
            apply(&mut world, ResourceAction::Supply { character: b.clone(), ware, quantity }).unwrap();
        }
        assert!(world.harvest_valid());
        let trade = |ware, quantity, price| ResourceAction::Trade {
            buyer: a.clone(), seller: b.clone(), ware, quantity, price,
        };
        apply(&mut world, trade(Ware::Food, 1, 3)).unwrap();
        apply(&mut world, trade(Ware::Axe, 1, 4)).unwrap();
        assert_eq!((world.wares(&a, Ware::Food), world.wares(&b, Ware::Food)), (1, 2));
        assert_eq!((world.wares(&a, Ware::Axe), world.wares(&b, Ware::Axe)), (1, 0));
        assert_eq!((world.resources.balance(&a), world.resources.balance(&b)), (Some(1), Some(7)));
        let before = serde_json::to_string(&world).unwrap();
        assert_eq!(apply(&mut world, trade(Ware::Wood, 1, 2)), Err(ResourceError::InsufficientFunds));
        assert_eq!(apply(&mut world, trade(Ware::Axe, 1, 0)), Err(ResourceError::SoldOut));
        assert_eq!(serde_json::to_string(&world).unwrap(), before);
        apply(&mut world, ResourceAction::Earn { character: a.clone(), amount: 5 }).unwrap();
        apply(&mut world, ResourceAction::Pay { from: a.clone(), to: b.clone(), amount: 6 }).unwrap();
        assert_eq!((world.resources.balance(&a), world.resources.balance(&b)), (Some(0), Some(13)));
        assert!(world.harvest_valid());
        let back: WorldState = serde_json::from_str(&serde_json::to_string(&world).unwrap()).unwrap();
        assert!(back.harvest_valid());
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

    fn market(cash: u64, proceeds: u64, portions: u32) -> WorldState {
        let mut world = setup();
        for (name, balance) in [("a", proceeds), ("b", cash)] {
            apply(&mut world, ResourceAction::OpenWallet { character: id(name), balance }).unwrap();
        }
        stock(&mut world, HERE, portions);
        apply(&mut world, collect(portions)).unwrap();
        apply(&mut world, listing(portions)).unwrap();
        world
    }

    #[test]
    fn trade_uses_real_stock_and_never_spends_on_rejection() {
        use crate::harvest::{NodeId, Source};
        let mut world = market(1, 0, 2);
        let tree = NodeId { seed: 5, x: HERE.x, z: HERE.z, source: Source::Tree };
        world.gather(&id("a"), tree, &std::collections::BTreeSet::from([tree])).unwrap();
        assert_eq!(world.buy_material(&id("b"), &id("a"), Source::Boulder), Err(ResourceError::SoldOut));
        world.buy_material(&id("b"), &id("a"), Source::Tree).unwrap();
        assert_eq!(world.buy_material(&id("b"), &id("a"), Source::Tree), Err(ResourceError::InsufficientFunds));
        assert_eq!(world.resources.balance(&id("a")), Some(1));
        assert_eq!(world.resources.balance(&id("b")), Some(0));
        assert_eq!(world.harvest.carried(&id("a")).wood, 2);
        assert_eq!(world.harvest.carried(&id("b")).wood, 1);
        world.craft(&id("b"), crate::harvest::craft::Recipe::Handle).unwrap();
        assert!(world.harvest_valid());
    }

    fn listing(quantity: u32) -> ResourceAction {
        ResourceAction::ListFood { seller: id("a"), price: 3, quantity, radius: 0 }
    }

    fn buy(name: &str, quoted_price: u64) -> ResourceAction {
        ResourceAction::BuyFood { seller: id("a"), buyer: id(name), quoted_price }
    }

    fn reject(world: &mut WorldState, action: ResourceAction, reason: ResourceError) {
        let before = serde_json::to_value(&*world).unwrap();
        assert_eq!(apply(world, action), Err(reason));
        assert_eq!(serde_json::to_value(&*world).unwrap(), before);
    }

    #[test]
    fn purchase_moves_one_serving_but_eating_is_separate() {
        let mut world = market(9, 1, 2);
        assert_eq!(world.resources.carried(&id("a")).food, 0);
        let receipt = apply(&mut world, buy("b", 3)).unwrap();
        assert_eq!(world.resources.balance(&id("a")), Some(4));
        assert_eq!(world.resources.balance(&id("b")), Some(6));
        assert_eq!(world.resources.stall(&id("a")).unwrap().remaining, 1);
        assert_eq!(world.resources.carried(&id("b")).food, 1);
        assert_eq!(world.biological_needs(&id("b")).unwrap().food, 0);
        assert_eq!(world.resources.purchases()[0].sequence, receipt.order.sequence);
        let json = serde_json::to_string(&world).unwrap();
        let mut loaded: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.resources, world.resources);
        assert_eq!(loaded.apply_resource_order(receipt.order.clone()), Ok(None));
        apply(&mut loaded, ResourceAction::Consume {
            character: id("b"), kind: Food, target_level: 100,
        }).unwrap();
        assert_eq!(loaded.biological_needs(&id("b")).unwrap().food, 100);
        assert_eq!(loaded.resources.carried(&id("b")).food, 0);
        assert_eq!(loaded.apply_resource_order(receipt.order), Err(ResourceError::SequenceConflict));
        assert_eq!(loaded.resources.purchases().len(), 1);
    }

    #[test]
    fn rejected_trades_leave_both_parties_and_sequence_unchanged() {
        let mut world = market(2, 0, 1);
        reject(&mut world, buy("b", 3), ResourceError::InsufficientFunds);
        reject(&mut world, buy("b", 1), ResourceError::StaleQuote);
        reject(&mut world, buy("a", 3), ResourceError::SelfTrade);
        reject(&mut world, listing(2), ResourceError::ActiveListing);
        reject(&mut world, ResourceAction::OpenWallet { character: id("b"), balance: 999 }, ResourceError::DuplicateWallet);
        let mut world = market(3, u64::MAX, 1);
        reject(&mut world, buy("b", 3), ResourceError::Overflow);
        let mut world = market(3, 0, 1);
        world.resources.bags.entry(id("b")).or_default().food = u32::MAX;
        reject(&mut world, buy("b", 3), ResourceError::Overflow);
    }

    #[test]
    fn one_portion_goes_to_first_valid_order_only() {
        let mut world = market(3, 0, 1);
        world.add_character(Character {
            id: id("c"), name: "c".into(), birth_date: GameDate::new(2000, 1, 1).unwrap(),
            home_village: None,
        }).unwrap();
        world.place_character(&id("c"), HERE).unwrap();
        apply(&mut world, ResourceAction::OpenWallet { character: id("c"), balance: 5 }).unwrap();
        apply(&mut world, buy("c", 3)).unwrap();
        reject(&mut world, buy("b", 3), ResourceError::SoldOut);
        assert_eq!(world.resources.balance(&id("b")), Some(3));
        assert_eq!(world.resources.balance(&id("c")), Some(2));
        assert_eq!(world.resources.purchases().len(), 1);
    }

    #[test]
    fn market_checks_position_life_and_removal() {
        let mut world = market(6, 0, 2);
        world.spatial.remove(&id("b"));
        world.place_character(&id("b"), THERE).unwrap();
        reject(&mut world, buy("b", 3), ResourceError::OutsideMarket);
        world.spatial.remove(&id("b"));
        world.place_character(&id("b"), HERE).unwrap();
        apply(&mut world, buy("b", 3)).unwrap();
        world.kill_character(&id("a")).unwrap();
        reject(&mut world, buy("b", 3), ResourceError::World(WorldError::CharacterAlreadyDead(id("a"))));
        world.remove_character(&id("a")).unwrap();
        assert!(world.resources.stall(&id("a")).is_none());
        assert!(world.resources.balance(&id("a")).is_none());
        assert_eq!(world.resources.purchases().len(), 1);
    }

    #[test]
    fn pre_market_ledgers_preserve_existing_bags() {
        let mut world = setup();
        stock(&mut world, HERE, 2);
        apply(&mut world, collect(1)).unwrap();
        let mut value = serde_json::to_value(&world).unwrap();
        for key in ["wallets", "stalls", "purchases"] {
            value["resources"].as_object_mut().unwrap().remove(key);
        }
        let restored: WorldState = serde_json::from_value(value).unwrap();
        assert_eq!(restored.resources, world.resources);
    }
}
