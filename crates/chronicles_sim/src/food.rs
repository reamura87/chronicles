//! Decisions use the resident's own inventory and a supplied public offer.
//! A quote may be stale. Only the resource order commits the sale.
use chronicles_core::{ResourceAction, ResourceKind, ResourceOrder};
use chronicles_ids::CharacterId;

use crate::{SimulationCommand, SimulationEngine, SimulationError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoodRole {
    Student,
    Farmer,
    Vendor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MealChoice {
    Satisfied,
    Eat,
    Buy,
    NoOffer,
    CannotAfford,
    NoServing,
    VisitGarden,
}

#[derive(Debug, Clone, Copy)]
pub struct KnownOffer<'a> {
    pub seller: &'a CharacterId,
    pub price: u64,
}

impl SimulationEngine {
    /// The caller supplies the role and known offer for this scenario.
    /// Farmers use their harvest before cash. A student with a meal already
    /// in their bag need not spend a second time. Vendors keep listed stock
    /// separate from their own meals.
    pub fn meal_choice(
        &self,
        actor: &CharacterId,
        role: FoodRole,
        known_harvest: bool,
        offer: Option<KnownOffer<'_>>,
    ) -> Result<MealChoice, SimulationError> {
        let world = self.world();
        if !world.character_life(actor)?.is_alive() {
            return Err(chronicles_core::WorldError::CharacterAlreadyDead(actor.clone()).into());
        }
        if world.biological_needs(actor)?.food == 100 {
            return Ok(MealChoice::Satisfied);
        }
        if world.resources.carried(actor).food > 0 {
            return Ok(MealChoice::Eat);
        }
        if role == FoodRole::Farmer && known_harvest {
            return Ok(MealChoice::VisitGarden);
        }
        if role == FoodRole::Vendor {
            return Ok(MealChoice::NoServing);
        }
        let Some(quote) = offer.filter(|q| q.seller != actor && q.price > 0) else {
            return Ok(MealChoice::NoOffer);
        };
        if world.resources.balance(actor).is_none_or(|money| money < quote.price) {
            return Ok(MealChoice::CannotAfford);
        }
        Ok(MealChoice::Buy)
    }

    /// Explicit player actions and NPC decisions share the same order path.
    pub fn submit_meal(&mut self, actor: &CharacterId, action: MealAction<'_>) -> Result<(), SimulationError> {
        let action = match action {
            MealAction::Buy(quote) => ResourceAction::BuyFood {
                buyer: actor.clone(), seller: quote.seller.clone(), quoted_price: quote.price,
            },
            MealAction::Eat { target_level } => ResourceAction::Consume {
                character: actor.clone(), kind: ResourceKind::Food, target_level,
            },
        };
        let sequence = self.world().resources.next_sequence()?;
        self.execute(SimulationCommand::ResourceOrder(ResourceOrder { sequence, action }))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MealAction<'a> {
    Buy(KnownOffer<'a>),
    Eat { target_level: u8 },
}
