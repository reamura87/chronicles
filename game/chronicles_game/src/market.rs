//! Market-day fixture. Prices, starting money, occupations and the local
//! trading area are scenario inputs, not global tuning or historical rates.
use super::{ResidentSelection, SimulationSession, needs, roster};
use bevy::prelude::*;
use chronicles_core::{ResourceAction, ResourceKind, NeedSite};
use chronicles_ids::CharacterId;
use chronicles_sim::{SimulationEngine, food::{MealAction, FoodRole, KnownOffer, MealChoice}};

fn id(index: usize) -> CharacterId {
    roster::id(index)
}

fn role_of(index: usize) -> FoodRole {
    roster::entry(index).role.food_role()
}

pub(super) fn vendor_id() -> Option<CharacterId> {
    roster::vendor_index().map(id)
}

#[derive(Resource, Default)]
pub(super) struct Player {
    pub index: usize,
    pub trip: super::travel::Trip,
    pub feedback: String,
    /// The market is closed.
    pub closed: bool,
}

pub(super) fn start(engine: &mut SimulationEngine) {
    let seller = roster::vendor_index();
    for index in 0..roster::len() {
        let balance = if Some(index) == seller {
            0
        } else if index == 0 {
            8
        } else if role_of(index) == FoodRole::Farmer {
            3
        } else {
            5
        };
        needs::order(engine, ResourceAction::OpenWallet { character: id(index), balance });
    }
    if let Some(vi) = seller {
        let vendor = id(vi);
        let position = engine
            .world()
            .spatial_state(&vendor)
            .map_or_else(|| roster::entry(vi).spawn, |s| s.position());
        let kind = ResourceKind::Food;
        needs::order(engine, ResourceAction::Restock { position, kind, quantity: 4 });
        needs::order(engine, ResourceAction::Collect { character: vendor.clone(), position, kind, quantity: 4 });
        use chronicles_core::harvest::stall::Ware;
        use chronicles_sim::caravan::commerce::HOME;
        let seed = roster::world_seed();
        let price = if roster::is_procedural() && crate::realm::folded(seed) {
            crate::planet::atlas::journal::caravan::opening_market(seed, HOME)
                .map_or(Ware::MEAL, |depot| depot.price(Ware::Food, 0))
        } else {
            Ware::MEAL
        };
        needs::order(engine, ResourceAction::ListFood { seller: vendor, quantity: 3, price, radius: 100 });
    }
}

pub(super) fn enabled(engine: &SimulationEngine) -> bool {
    vendor_id().is_some_and(|s| engine.world().resources.stall(&s).is_some())
}

/// The resident who keeps the food stall, while it has food to sell.
pub(super) fn vendor(engine: &SimulationEngine) -> Option<usize> {
    let vi = roster::vendor_index()?;
    let seller = id(vi);
    quote(engine, &seller).map(|_| vi)
}

fn quote<'a>(engine: &SimulationEngine, seller: &'a CharacterId) -> Option<KnownOffer<'a>> {
    let stall = engine.world().resources.stall(seller)?;
    (stall.remaining > 0).then_some(KnownOffer { seller, price: stall.price })
}

/// Only the farmer knows the garden. Other residents still plan water and
/// rest visits, but cannot bypass the market through a free food fixture.
pub(super) fn include_food(
    engine: &mut SimulationEngine, index: usize, player: usize, garden: NeedSite, open: bool,
) -> bool {
    if index == player {
        return false;
    }
    let actor = id(index);
    if engine.world().spatial_state(&actor).is_some_and(|state| state.need_visit().is_some()) {
        return false;
    }
    let Some(seller) = vendor_id() else { return false };
    let offer = quote(engine, &seller).filter(|_| open);
    let role = role_of(index);
    let harvest = role == FoodRole::Farmer && engine.world().resources.available(&garden);
    match engine.meal_choice(&actor, role, harvest, offer) {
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
    if buy && player.closed {
        player.feedback = "Market is closed".into();
        return;
    }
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
    let Some(seller) = vendor_id() else {
        player.feedback = "No seller".into();
        return;
    };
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
    let Some(seller) = vendor_id() else { return String::new() };
    let Some(stall) = ledger.stall(&seller) else { return String::new() };
    let balance = ledger.balance(&id(selected)).unwrap_or_default();
    let proceeds = ledger.balance(&seller).unwrap_or_default();
    let seller_name = roster::vendor_index().map_or_else(|| "Vendor".to_owned(), roster::name);
    format!(
        "\nMARKET | {:?} | Coins {} | Playing {}\n{seller_name}: {} left at {} coins | Earned {}\nP: control   M: order   C: eat   {}\n{}",
        role_of(selected), balance, roster::name(player.index),
        stall.remaining, stall.price, proceeds, player.trip.label(), player.feedback
    )
}
