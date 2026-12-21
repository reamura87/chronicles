//! Market-day fixture. Prices, starting money, occupations and the local
//! trading area are scenario inputs, not global tuning or historical rates.
use super::{RESIDENTS, ResidentSelection, SimulationSession, needs};
use bevy::prelude::*;
use chronicles_core::{ResourceAction, ResourceKind, NeedSite};
use chronicles_ids::CharacterId;
use chronicles_sim::{SimulationEngine, food::{MealAction, FoodRole, KnownOffer, MealChoice}};

const ROLES: [FoodRole; 3] = [FoodRole::Student, FoodRole::Farmer, FoodRole::Vendor];

fn id(index: usize) -> CharacterId {
    CharacterId::from(RESIDENTS[index].id)
}

#[derive(Resource, Default)]
pub(super) struct Player {
    pub index: usize,
    pub trip: super::travel::Trip,
    pub feedback: String,
}

pub(super) fn start(engine: &mut SimulationEngine) {
    for (index, balance) in [8, 3, 0].into_iter().enumerate() {
        needs::order(engine, ResourceAction::OpenWallet { character: id(index), balance });
    }
    // Luma sets three servings aside for sale and keeps one for herself.
    let position = RESIDENTS[2].position;
    let kind = ResourceKind::Food;
    needs::order(engine, ResourceAction::Restock { position, kind, quantity: 4 });
    needs::order(engine, ResourceAction::Collect { character: id(2), position, kind, quantity: 4 });
    needs::order(engine, ResourceAction::ListFood { seller: id(2), quantity: 3, price: 3, radius: 100 });
}

pub(super) fn enabled(engine: &SimulationEngine) -> bool {
    engine.world().resources.stall(&id(2)).is_some()
}

/// The resident who keeps the food stall, while it has food to sell.
pub(super) fn vendor(engine: &SimulationEngine) -> Option<usize> {
    const SELLER: usize = 2;
    quote(engine, &id(SELLER)).map(|_| SELLER)
}

fn quote<'a>(engine: &SimulationEngine, seller: &'a CharacterId) -> Option<KnownOffer<'a>> {
    let stall = engine.world().resources.stall(seller)?;
    (stall.remaining > 0).then_some(KnownOffer { seller, price: stall.price })
}

/// Only the farmer knows the garden. Other residents still plan water and
/// rest visits, but cannot bypass the market through a free food fixture.
pub(super) fn include_food(
    engine: &mut SimulationEngine, index: usize, player: usize, garden: NeedSite,
) -> bool {
    if index == player {
        return false;
    }
    let actor = id(index);
    if engine.world().spatial_state(&actor).is_some_and(|state| state.need_visit().is_some()) {
        return false;
    }
    let seller = id(2);
    let offer = quote(engine, &seller);
    let harvest = ROLES[index] == FoodRole::Farmer && engine.world().resources.available(&garden);
    match engine.meal_choice(&actor, ROLES[index], harvest, offer) {
        Ok(MealChoice::VisitGarden) => return true,
        Ok(MealChoice::Buy) => {
            if let Some(offer) = offer {
                // Rejection leaves the buyer hungry and eligible to reconsider.
                let _ = engine.submit_meal(&actor, MealAction::Buy(offer));
            }
        }
        Ok(MealChoice::Eat) => {
            let _ = engine.submit_meal(&actor, MealAction::Eat { target_level: 100 });
        }
        _ => {}
    }
    false
}

pub(super) fn input(
    keyboard: Res<ButtonInput<KeyCode>>,
    selection: Res<ResidentSelection>,
    mut player: ResMut<Player>,
    mut session: ResMut<SimulationSession>,
) {
    let engine = &mut session.0;
    if !enabled(engine) {
        return;
    }
    if keyboard.just_pressed(KeyCode::KeyP) && player.index != selection.0 {
        if engine.is_paused() && player.trip != super::travel::Trip::Auto {
            player.feedback = "Resume before transferring".into();
            return;
        }
        if let Err(error) = super::travel::release(engine, &mut player) {
            player.feedback = error;
            return;
        }
        player.index = selection.0;
        player.feedback = "Control transferred".into();
    }
    if super::travel::keys(&keyboard, engine, &mut player, selection.0) { return; }
    let buy = keyboard.just_pressed(KeyCode::KeyM);
    if !buy && !keyboard.just_pressed(KeyCode::KeyC) {
        return;
    }
    if player.index != selection.0 {
        player.feedback = "Press P to control this resident".into();
        return;
    }
    if engine.is_paused() {
        player.feedback = "Resume before acting".into();
        return;
    }
    let seller = id(2);
    let actor = id(player.index);
    if buy && matches!(player.trip, super::travel::Trip::Market { .. }) {
        player.feedback = "Purchase pending at market".into();
        return;
    }
    let action = if buy {
        let Some(offer) = quote(engine, &seller) else {
            player.feedback = "Sold out".into();
            return;
        };
        MealAction::Buy(offer)
    } else {
        MealAction::Eat { target_level: 100 }
    };
    player.feedback = match engine.submit_meal(&actor, action) {
        Ok(()) if buy => "Bought one portion. C to eat".into(),
        Ok(()) => "Ate one portion".into(),
        Err(error) => error.to_string(),
    };
}

pub(super) fn details(engine: &SimulationEngine, selected: usize, player: &Player) -> String {
    let ledger = &engine.world().resources;
    let Some(stall) = ledger.stall(&id(2)) else { return String::new() };
    let balance = ledger.balance(&id(selected)).unwrap_or_default();
    let proceeds = ledger.balance(&id(2)).unwrap_or_default();
    format!(
        "\nMARKET | {:?} | Coins {} | Playing {}\nLuma: {} left at {} coins | Earned {}\nP: control   M: order   C: eat   {}\n{}",
        ROLES[selected], balance, RESIDENTS[player.index].name,
        stall.remaining, stall.price, proceeds, player.trip.label(), player.feedback
    )
}
