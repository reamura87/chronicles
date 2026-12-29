//! The market: who sells what for how much, what lies on the tables by day,
//! and the cloth over them by night.
//!
//! [`chores`] sends people behind the stalls and before them. Here goods and
//! coins change hands, for them as for whoever plays. What a trader has came
//! into town in the morning; it is counted in the ledger as such.
use super::{chores::Chores, stand, surface::Materials, *};
use crate::life;
use crate::skin::{Ink, Shows, Tone};
use crate::talk::hire::{row, square, write};
use chronicles_build::town::{Thing, ThingKind};
use chronicles_core::ResourceAction;
use chronicles_core::harvest::stall::Ware;
use inventory::ItemKind;

/// What each stall has in the morning. The first is the one with the food.
const TABLES: [[(Ware, u32); 3]; 4] = [
    [(Ware::Food, 6), (Ware::Fibre, 4), (Ware::Clay, 4)],
    [(Ware::Wood, 9), (Ware::Stone, 6), (Ware::Axe, 1)],
    [(Ware::Food, 4), (Ware::Wood, 6), (Ware::Clay, 6)],
    [(Ware::Pick, 1), (Ware::Stone, 6), (Ware::Fibre, 6)],
];
/// What somebody carries about for the day.
const POCKET: u64 = 5;
/// Cards on the board: three to buy, four to sell.
const CARDS: usize = 7;
const RAW: [Ware; 4] = [Ware::Wood, Ware::Stone, Ware::Clay, Ware::Fibre];

fn table(chores: &Chores, stall: usize) -> [(Ware, u32); 3] {
    TABLES[if chores.sells_food(stall) {
        0
    } else {
        1 + stall % 3
    }]
}

pub(super) fn item(ware: Ware) -> ItemKind {
    match ware {
        Ware::Food => ItemKind::Meal,
        Ware::Wood => ItemKind::Wood,
        Ware::Stone => ItemKind::Stone,
        Ware::Clay => ItemKind::Clay,
        Ware::Fibre => ItemKind::Fibre,
        Ware::Axe => ItemKind::Axe,
        Ware::Pick => ItemKind::Pick,
    }
}

#[derive(Resource, Default)]
pub(crate) struct Bazaar {
    /// The day the pockets were filled, and each stall.
    day: Option<u64>,
    stocked: std::collections::BTreeMap<usize, u64>,
    /// The stall the player deals at.
    pub shop: Option<usize>,
    /// What the board offers: whether it is bought, what, for how much.
    offers: Vec<(bool, Ware, u64)>,
    /// How many things residents bought, for the tests.
    pub trades: u32,
}

impl Bazaar {
    /// A morning, a sale. Everything here is done by the rules of the ledger
    /// or not at all.
    pub(super) fn step(
        &mut self,
        engine: &mut SimulationEngine,
        folk: &mut folk::Folk,
        chores: &mut Chores,
        me: usize,
    ) {
        let today = engine.tick() / u64::from(engine.ticks_per_day().max(1));
        if self.day != Some(today) {
            // On the first day everybody has what they were given.
            if self.day.is_some() {
                for i in (0..roster::len()).filter(|&i| i != me) {
                    let character = direct::actor(i);
                    let has = engine.world().resources.balance(&character);
                    let Some(want) = has.and_then(|b| POCKET.checked_sub(b)) else {
                        continue;
                    };
                    let mind = folk.mind(i).clone();
                    let amount = folk.society.allowance(&mind, want as i64) as u64;
                    if amount > 0 {
                        needs::tries(engine, ResourceAction::Earn { character, amount });
                    }
                }
            }
            self.day = Some(today);
        }
        for stall in 0..chores.stalls() {
            let Some(keeper) = chores.keeper(stall) else {
                continue;
            };
            if self.stocked.get(&stall) == Some(&today) {
                continue;
            }
            self.stocked.insert(stall, today);
            let character = direct::actor(keeper);
            for (ware, full) in table(chores, stall) {
                let quantity = full.saturating_sub(engine.world().wares(&character, ware));
                let character = character.clone();
                if quantity > 0 {
                    needs::tries(
                        engine,
                        ResourceAction::Supply {
                            character,
                            ware,
                            quantity,
                        },
                    );
                }
            }
            // Those who only want to eat are served from the listing.
            if market::vendor_id().as_ref() == Some(&character) {
                let action = ResourceAction::ListFood {
                    seller: character,
                    quantity: 3,
                    price: Ware::MEAL,
                    radius: 100,
                };
                needs::tries(engine, action);
            }
        }
        for (buyer, stall) in std::mem::take(&mut chores.sold) {
            let Some(keeper) = chores.keeper(stall) else {
                continue;
            };
            let id = direct::actor(buyer);
            let world = engine.world();
            let hungry = world.biological_needs(&id).is_ok_and(|n| n.food < 55);
            let wares = table(chores, stall);
            let first = (engine.tick() as usize + buyer) % wares.len();
            let coins = world.resources.balance(&id).unwrap_or(0);
            // Tools are for those who go to work with them.
            let wants = |w: Ware| !matches!(w, Ware::Axe | Ware::Pick) && w.price() <= coins;
            let some = (0..wares.len())
                .map(|k| wares[(first + k) % wares.len()].0)
                .filter(|w| wants(*w) && world.wares(&direct::actor(keeper), *w) > 0)
                .min_by_key(|w| hungry && *w != Ware::Food);
            if let Some(ware) = some
                && deal(engine, buyer, keeper, ware)
            {
                self.trades += 1;
            }
        }
    }

    fn list(&mut self, engine: &SimulationEngine, chores: &Chores, stall: usize, me: usize) {
        let buys = table(chores, stall).map(|(w, _)| (true, w, w.price()));
        let id = direct::actor(me);
        let has = RAW
            .into_iter()
            .filter(|w| engine.world().wares(&id, *w) > 0);
        self.offers = buys.into_iter().collect();
        self.offers.extend(has.map(|w| (false, w, w.price())));
    }
}

/// One of it for what it costs.
fn deal(engine: &mut SimulationEngine, buyer: usize, seller: usize, ware: Ware) -> bool {
    let action = ResourceAction::Trade {
        buyer: direct::actor(buyer),
        seller: direct::actor(seller),
        ware,
        quantity: 1,
        price: ware.price(),
    };
    needs::tries(engine, action)
}

pub(super) fn tend(
    mut bazaar: ResMut<Bazaar>,
    mut chores: ResMut<Chores>,
    folk: Option<ResMut<folk::Folk>>,
    mut session: ResMut<SimulationSession>,
    village: Res<Village>,
    player: Option<ResMut<market::Player>>,
) {
    let (Some(mut folk), Some(mut player)) = (folk, player) else {
        return;
    };
    let closed = village.town.is_some() && !life::market_hours(&session.0);
    if player.closed != closed {
        player.closed = closed;
    }
    if village.town.is_none() || session.0.is_paused() {
        return;
    }
    let due = !chores.sold.is_empty()
        || bazaar
            .bypass_change_detection()
            .morning(&session.0, &chores);
    if due {
        bazaar.step(&mut session.0, &mut folk, &mut chores, player.index);
    }
}

impl Bazaar {
    /// Whether a day or a stall has begun since the last look.
    fn morning(&self, engine: &SimulationEngine, chores: &Chores) -> bool {
        let today = engine.tick() / u64::from(engine.ticks_per_day().max(1));
        self.day != Some(today)
            || (0..chores.stalls())
                .any(|k| self.stocked.get(&k) != Some(&today) && chores.keeper(k).is_some())
    }
}

/// The table of a stall as it is by day, or by night.
#[derive(Component)]
pub(super) struct Table(bool);

/// Lays out the wares when the market opens and covers them when it closes.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    village: Res<Village>,
    control: Res<direct::Control>,
    session: Option<Res<SimulationSession>>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut laid: Local<Option<std::sync::Arc<chronicles_build::town::Town>>>,
    mut tables: Query<(Entity, &Table, &mut Visibility)>,
) {
    let (Some(mats), Some(session)) = (mats, session) else {
        return;
    };
    let same = match (&*laid, &village.town) {
        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
        (None, None) => return,
        _ => false,
    };
    let open = life::market_hours(&session.0);
    let look = |by_day: bool| {
        if by_day == open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        }
    };
    if same {
        for (_, table, mut seen) in &mut tables {
            seen.set_if_neq(look(table.0));
        }
        return;
    }
    for (e, ..) in &tables {
        commands.entity(e).despawn();
    }
    laid.clone_from(&village.town);
    let Some(town) = &village.town else { return };
    let stalls = town.things.iter().filter(|t| t.kind == ThingKind::Stall);
    for t in stalls {
        let t: &Thing = t;
        let p = control.local(GroundPoint {
            x: (t.at[0] * 10.) as i32,
            z: (t.at[1] * 10.) as i32,
        });
        let at = Vec3::new(p.x, control.earth.height(t.at[0], t.at[1]), p.y);
        let place =
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(t.facing.yaw()));
        for by_day in [true, false] {
            let mesh = meshes.add(town::wares(t, town.pattern, by_day));
            commands.spawn((
                Table(by_day),
                stand::mesh_pair(mesh, &mats),
                place,
                look(by_day),
                Name::new("Stall table"),
            ));
        }
    }
}

#[derive(Component)]
pub(super) struct Card(usize);

#[derive(Component, Clone, Copy)]
pub(super) enum Bit {
    Board,
    Purse,
    Card(usize),
    Left(usize),
    Right(usize),
    Price(usize),
}

/// The board at the side of the picture while the player is at a stall.
pub(super) fn spawn(mut commands: Commands) {
    if talk::bare() {
        return;
    }
    let text = |size: f32, ink: Ink| write(size, ink);
    let shows = |item: ItemKind| Shows { item, pale: false };
    commands
        .spawn((
            Bit::Board,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Percent(4.),
                top: Val::Percent(22.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.),
                ..default()
            },
            GlobalZIndex(27),
            Visibility::Hidden,
        ))
        .with_children(|board| {
            board
                .spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(12.), Val::Px(3.)),
                        align_self: AlignSelf::FlexEnd,
                        ..row(5.)
                    },
                    Tone::Button,
                    BorderRadius::all(Val::Px(6.)),
                ))
                .with_children(|purse| {
                    purse.spawn((shows(ItemKind::Coin), square(30.)));
                    purse.spawn((Bit::Purse, text(18., Ink::Accent)));
                });
            for k in 0..CARDS {
                board
                    .spawn((
                        Bit::Card(k),
                        Card(k),
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(12.), Val::Px(4.)),
                            ..row(8.)
                        },
                        BorderRadius::all(Val::Px(6.)),
                        Tone::Button,
                    ))
                    .with_children(|card| {
                        card.spawn((
                            Node {
                                justify_content: JustifyContent::Center,
                                ..square(24.)
                            },
                            Tone::Cap,
                        ))
                        .with_child((
                            Text::new(format!("{}", k + 1)),
                            TextFont {
                                font_size: 15.,
                                ..default()
                            },
                            Ink::Main,
                        ));
                        // What is given, and what is had for it.
                        card.spawn((Bit::Left(k), shows(ItemKind::Coin), square(40.)));
                        card.spawn((skin::Drawn(skin::Sign::Arrow, Ink::Accent), square(20.)));
                        card.spawn((Bit::Right(k), shows(ItemKind::Meal), square(44.)));
                        card.spawn((Bit::Price(k), text(16., Ink::Main)));
                    });
            }
        });
}

/// The keys and clicks of whoever stands at a stall. What is used here means
/// nothing else to the game.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut bazaar: ResMut<Bazaar>,
    chores: Res<Chores>,
    mut session: ResMut<SimulationSession>,
    mut player: ResMut<market::Player>,
    busy: hired::Busy,
    cards: Query<(&Interaction, &Card), Changed<Interaction>>,
) {
    let me = player.index;
    let id = direct::actor(me);
    let at = session.0.world().spatial_state(&id).map(|s| s.position());
    let here = at.filter(|_| !busy.is() && !session.0.is_paused());
    let Some((stall, keeper)) = here.and_then(|at| chores.stall_at(at)) else {
        if bazaar.shop.is_some() {
            bazaar.shop = None;
        }
        return;
    };
    let calls = keys.just_pressed(KeyCode::KeyE);
    if bazaar.shop != Some(stall) {
        // Whoever brings a load to the stall puts it down first.
        if calls && !hired::handy(&chores, me, at) {
            keys.clear_just_pressed(KeyCode::KeyE);
            keys.release(KeyCode::KeyE);
            bazaar.shop = Some(stall);
            bazaar.list(&session.0, &chores, stall, me);
        }
        return;
    }
    if calls || keys.just_pressed(KeyCode::Escape) {
        keys.clear_just_pressed(KeyCode::Escape);
        keys.clear_just_pressed(KeyCode::KeyE);
        keys.release(KeyCode::KeyE);
        bazaar.shop = None;
        return;
    }
    const DIGITS: [KeyCode; CARDS] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
    ];
    let typed = DIGITS.iter().position(|k| keys.just_pressed(*k));
    for k in DIGITS {
        keys.clear_just_pressed(k);
    }
    let clicked = cards
        .iter()
        .find(|(i, _)| **i == Interaction::Pressed)
        .map(|(_, c)| c.0);
    let Some(&(buys, ware, price)) = typed.or(clicked).and_then(|k| bazaar.offers.get(k)) else {
        return;
    };
    let (buyer, seller) = if buys { (me, keeper) } else { (keeper, me) };
    let coins = session.0.world().resources.balance(&direct::actor(buyer));
    let stock = session.0.world().wares(&direct::actor(seller), ware);
    player.feedback = if deal(&mut session.0, buyer, seller, ware) {
        String::new()
    } else if stock == 0 {
        "Sudah habis".into()
    } else if coins.unwrap_or(0) < price && buys {
        "Koin tidak cukup".into()
    } else {
        "Pedagang kehabisan koin".into()
    };
    bazaar.list(&session.0, &chores, stall, me);
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn draw(
    bazaar: Res<Bazaar>,
    chores: Res<Chores>,
    session: Option<Res<SimulationSession>>,
    player: Res<market::Player>,
    mut bits: Query<(
        &Bit,
        &mut Node,
        Option<&mut Visibility>,
        Option<&mut Shows>,
        Option<&mut Text>,
        Option<&mut Ink>,
    )>,
) {
    let Some(session) = session else { return };
    let world = session.0.world();
    let open = bazaar.shop.is_some();
    let purse = world
        .resources
        .balance(&direct::actor(player.index))
        .unwrap_or(0);
    let keeper = bazaar
        .shop
        .and_then(|k| chores.keeper(k))
        .map(direct::actor);
    for (bit, mut node, seen, shows, text, ink) in &mut bits {
        if !open && !matches!(bit, Bit::Board) {
            continue;
        }
        let write = |text: Option<Mut<Text>>, words: String| {
            if let Some(mut text) = text
                && text.0 != words
            {
                text.0 = words;
            }
        };
        match *bit {
            Bit::Board => {
                if let Some(mut seen) = seen {
                    seen.set_if_neq(if open {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
            }
            Bit::Purse => write(text, purse.to_string()),
            Bit::Card(k) => {
                let display = if k < bazaar.offers.len() {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
            Bit::Left(k) | Bit::Right(k) => {
                let Some(&(buys, ware, price)) = bazaar.offers.get(k) else {
                    continue;
                };
                let goods = buys == matches!(bit, Bit::Right(_));
                let gone = keeper.as_ref().is_some_and(|s| world.wares(s, ware) == 0);
                let pale = if goods {
                    buys && gone
                } else {
                    buys && purse < price
                };
                let item = if goods { item(ware) } else { ItemKind::Coin };
                if let Some(mut shows) = shows {
                    shows.set_if_neq(Shows { item, pale });
                }
            }
            Bit::Price(k) => {
                let Some(&(buys, _, price)) = bazaar.offers.get(k) else {
                    continue;
                };
                write(text, price.to_string());
                if let Some(mut ink) = ink {
                    let short = buys && purse < price;
                    ink.set_if_neq(if short { Ink::Bad } else { Ink::Main });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
