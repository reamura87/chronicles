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

use chronicles_sim::caravan::commerce::{self, HOME, TABLES};

fn price(folk: &folk::Folk, today: u64, ware: Ware) -> u64 {
    folk.commerce
        .depot(HOME)
        .map_or_else(|| ware.price(), |d| d.price(ware, today))
}

fn player_price(folk: &folk::Folk, today: u64, ware: Ware, buys: bool) -> u64 {
    let local = price(folk, today, ware);
    let ask = folk.society.record.asks(local);
    if buys {
        ask
    } else {
        let bid = folk
            .commerce
            .depot(HOME)
            .map_or(local, |d| d.bid(ware, today, 1));
        bid.min(folk.society.record.asks(bid))
    }
}

/// What somebody carries about for the day.
const POCKET: u64 = 5;
/// Cards on the board: three to buy, four to sell. More to sell than that
/// goes on another page.
const CARDS: usize = 7;
const BUYS: usize = 3;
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
        Ware::Sword => ItemKind::Sword,
    }
}

const TOOLS: [Ware; 3] = [Ware::Axe, Ware::Pick, Ware::Sword];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Good {
    Ware(Ware),
    /// Something to wear or to fight with, by its place in the player's bag.
    Piece(usize),
}

/// One card on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Offer {
    /// Whether the player buys it, or sells it.
    buys: bool,
    good: Good,
    item: ItemKind,
    price: u64,
}

/// What a stall gives for something out of the bag of whoever plays.
fn piece_price(folk: &folk::Folk, piece: &gear::Piece) -> u64 {
    let worth = piece.worth();
    worth.min(folk.society.record.asks(worth))
}

#[derive(Resource, Default)]
pub(crate) struct Bazaar {
    /// The day the pockets were filled, and each stall.
    day: Option<u64>,
    stocked: std::collections::BTreeMap<usize, u64>,
    /// The stall the player deals at.
    pub shop: Option<usize>,
    /// What the board offers on the page that is up.
    offers: Vec<Offer>,
    page: usize,
    pages: usize,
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
            if roster::is_procedural() && realm::folded(roster::world_seed()) {
                planet::atlas::journal::caravan::register(
                    &mut folk.commerce,
                    roster::world_seed(),
                    HOME,
                );
            }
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
                if quantity > 0 {
                    folk.commerce.issue(engine, &character, ware, quantity);
                }
            }
            // Those who only want to eat are served from the listing.
            if market::vendor_id().as_ref() == Some(&character) {
                let action = ResourceAction::ListFood {
                    quantity: engine.world().wares(&character, Ware::Food).min(3),
                    seller: character,
                    price: price(folk, today, Ware::Food),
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
            let wants = |w: Ware| {
                !matches!(w, Ware::Axe | Ware::Pick | Ware::Sword) && price(folk, today, w) <= coins
            };
            let some = (0..wares.len())
                .map(|k| wares[(first + k) % wares.len()].0)
                .filter(|w| wants(*w) && world.wares(&direct::actor(keeper), *w) > 0)
                .min_by_key(|w| hungry && *w != Ware::Food);
            if let Some(ware) = some
                && deal(engine, buyer, keeper, ware, price(folk, today, ware))
            {
                self.trades += 1;
            }
        }
    }

    fn list(
        &mut self,
        engine: &SimulationEngine,
        (chores, folk): (&Chores, &folk::Folk),
        stall: usize,
        me: usize,
    ) {
        // A bad name costs something at every stall.
        let today = commerce::day(engine);
        let ware = |buys: bool, w: Ware| Offer {
            buys,
            good: Good::Ware(w),
            item: item(w),
            price: player_price(folk, today, w, buys),
        };
        let id = direct::actor(me);
        let has = |w: &Ware| engine.world().wares(&id, *w) > 0;
        // The best of what was taken from others first, then what was made
        // and what was gathered.
        let mut sells: Vec<Offer> = folk
            .gear
            .bag(&id)
            .iter()
            .enumerate()
            .map(|(k, p)| Offer {
                buys: false,
                good: Good::Piece(k),
                item: gear::picture(p),
                price: piece_price(folk, p),
            })
            .collect();
        sells.sort_by_key(|o| std::cmp::Reverse(o.price));
        let own = TOOLS.into_iter().chain(RAW).filter(has);
        sells.extend(own.map(|w| ware(false, w)));
        let most = CARDS - BUYS;
        self.pages = sells.len().div_ceil(most).max(1);
        self.page = self.page.min(self.pages - 1);
        self.offers.clear();
        self.offers.extend(table(chores, stall).map(|(w, _)| ware(true, w)));
        self.offers
            .extend(sells.into_iter().skip(self.page * most).take(most));
    }
}

/// One of it for what it costs.
fn deal(
    engine: &mut SimulationEngine,
    buyer: usize,
    seller: usize,
    ware: Ware,
    price: u64,
) -> bool {
    let action = ResourceAction::Trade {
        buyer: direct::actor(buyer),
        seller: direct::actor(seller),
        ware,
        quantity: 1,
        price,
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
    /// Turns to what else there is to sell.
    More,
    Page,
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
            board
                .spawn((
                    Bit::More,
                    Card(CARDS),
                    Button,
                    Node {
                        padding: UiRect::axes(Val::Px(12.), Val::Px(4.)),
                        display: Display::None,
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
                        Text::new(format!("{}", CARDS + 1)),
                        TextFont {
                            font_size: 15.,
                            ..default()
                        },
                        Ink::Main,
                    ));
                    card.spawn((skin::Drawn(skin::Sign::Bag, Ink::Main), square(30.)));
                    card.spawn((skin::Drawn(skin::Sign::Arrow, Ink::Accent), square(20.)));
                    card.spawn((Bit::Page, text(16., Ink::Main)));
                });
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
    folk: Option<ResMut<folk::Folk>>,
    busy: hired::Busy,
    cards: Query<(&Interaction, &Card), Changed<Interaction>>,
) {
    let Some(mut folk) = folk else { return };
    let me = player.index;
    let at = roster::with_active(|r| {
        let actor = &r.entries.get(me)?.id;
        session.0.world().spatial_state(actor).map(|s| s.position())
    });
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
            bazaar.page = 0;
            bazaar.list(&session.0, (&chores, &folk), stall, me);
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
    const DIGITS: [KeyCode; CARDS + 1] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
    ];
    let typed = DIGITS.iter().position(|k| keys.just_pressed(*k));
    for k in DIGITS {
        keys.clear_just_pressed(k);
    }
    let clicked = cards
        .iter()
        .find(|(i, _)| **i == Interaction::Pressed)
        .map(|(_, c)| c.0);
    let press = typed.or(clicked);
    if press == Some(CARDS) {
        bazaar.page = (bazaar.page + 1) % bazaar.pages.max(1);
        bazaar.list(&session.0, (&chores, &folk), stall, me);
        return;
    }
    let Some(&offer) = press.and_then(|k| bazaar.offers.get(k)) else {
        return;
    };
    let Offer { buys, price, .. } = offer;
    let ware = match offer.good {
        Good::Ware(ware) => ware,
        Good::Piece(k) => {
            player.feedback = sell(&mut session.0, &mut folk, me, k, price).into();
            bazaar.list(&session.0, (&chores, &folk), stall, me);
            return;
        }
    };
    let today = commerce::day(&session.0);
    let current = player_price(&folk, today, ware, buys);
    if current != price {
        player.feedback = "Harga berubah. Periksa tawaran terbaru.".into();
        bazaar.list(&session.0, (&chores, &folk), stall, me);
        return;
    }
    let (buyer, seller) = if buys { (me, keeper) } else { (keeper, me) };
    if !buys && TOOLS.contains(&ware) {
        // For a tool a trader goes to what the household has put by.
        let character = direct::actor(keeper);
        let has = session.0.world().resources.balance(&character).unwrap_or(0);
        if let Some(want) = price.checked_sub(has).filter(|w| *w > 0) {
            let mind = folk.mind(keeper).clone();
            let amount = folk.society.allowance(&mind, want as i64) as u64;
            if amount > 0 {
                needs::tries(&mut session.0, ResourceAction::Earn { character, amount });
            }
        }
    }
    let coins = session.0.world().resources.balance(&direct::actor(buyer));
    let stock = session.0.world().wares(&direct::actor(seller), ware);
    player.feedback = if deal(&mut session.0, buyer, seller, ware, price) {
        if !buys {
            folk.commerce.consign(&mut session.0, &direct::actor(keeper), ware);
        }
        String::new()
    } else if stock == 0 {
        "Sudah habis".into()
    } else if coins.unwrap_or(0) < price && buys {
        "Koin tidak cukup".into()
    } else {
        "Pedagang kehabisan koin".into()
    };
    bazaar.list(&session.0, (&chores, &folk), stall, me);
}

/// A piece out of the bag for what it is worth. It goes on to other towns,
/// and what is paid for it comes from there.
fn sell(
    engine: &mut SimulationEngine,
    folk: &mut folk::Folk,
    me: usize,
    k: usize,
    price: u64,
) -> &'static str {
    let character = direct::actor(me);
    let same = |p: &gear::Piece| piece_price(folk, p) == price;
    if !folk.gear.bag(&character).get(k).is_some_and(same) {
        return "Harga berubah. Periksa tawaran terbaru.";
    }
    let pays = ResourceAction::Earn {
        character: character.clone(),
        amount: price,
    };
    if !needs::tries(engine, pays) {
        return "Tidak bisa dijual sekarang";
    }
    folk.gear.drops(&character, k);
    ""
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn draw(
    bazaar: Res<Bazaar>,
    chores: Res<Chores>,
    session: Option<Res<SimulationSession>>,
    player: Res<market::Player>,
    mut previous: Local<Option<(u64, [bool; CARDS])>>,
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
    // No mirror lookup with a closed stall. Borrow IDs and retain the
    // visible counts, so an idle board needs no strings or component writes.
    let now = bazaar.shop.map(|stall| {
        roster::with_active(|r| {
            let purse = r
                .entries
                .get(player.index)
                .and_then(|p| world.resources.balance(&p.id))
                .unwrap_or(0);
            let mut empty = [false; CARDS];
            if let Some(shop) = chores.keeper(stall).and_then(|i| r.entries.get(i)) {
                for (out, o) in empty.iter_mut().zip(&bazaar.offers) {
                    let Good::Ware(w) = o.good else { continue };
                    *out = o.buys && world.wares(&shop.id, w) == 0;
                }
            }
            (purse, empty)
        })
    });
    if *previous == now && (now.is_none() || !bazaar.is_changed()) {
        return;
    }
    *previous = now;
    let open = now.is_some();
    let (purse, empty) = now.unwrap_or_default();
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
            Bit::More => {
                let more = if bazaar.pages > 1 { Display::Flex } else { Display::None };
                if node.display != more {
                    node.display = more;
                }
            }
            Bit::Page => write(text, format!("{}/{}", bazaar.page + 1, bazaar.pages)),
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
                let Some(&Offer { buys, item, price, .. }) = bazaar.offers.get(k) else {
                    continue;
                };
                let goods = buys == matches!(bit, Bit::Right(_));
                let gone = empty[k];
                let pale = if goods {
                    buys && gone
                } else {
                    buys && purse < price
                };
                let item = if goods { item } else { ItemKind::Coin };
                if let Some(mut shows) = shows {
                    shows.set_if_neq(Shows { item, pale });
                }
            }
            Bit::Price(k) => {
                let Some(&Offer { buys, price, .. }) = bazaar.offers.get(k) else {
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
