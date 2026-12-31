//! Asking somebody for work while talking to them: a small board at the side
//! with a card for each thing they need done, and what is said about it.
//!
//! The rules are in [`chronicles_mind::hire`]. Nothing here needs the voice:
//! what is agreed on is said word for word as the rules have it.
use super::*;
use chronicles_core::ResourceAction;
use chronicles_core::harvest::stall::Ware;
use chronicles_mind::hire::{Calling, Reply, Wish, wish};
use inventory::ItemKind;
use skin::{Drawn, Ink, Shows, Sign, Tone};

/// What the player means by the line, when it came from a card or a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Means {
    /// Whatever there is to say about work now.
    Work,
    Take(Calling),
}

/// Everybody who can still give somebody work.
fn present(folk: &folk::Folk, engine: &SimulationEngine) -> Vec<CharacterId> {
    (0..roster::len())
        .filter(|&i| {
            engine
                .world()
                .character_life(&direct::actor(i))
                .is_ok_and(|l| l.is_alive())
        })
        .map(|i| folk.mind(i).clone())
        .collect()
}

/// The player's line for a card or the key.
pub(super) fn phrase(folk: &folk::Folk, partner: usize, means: Means) -> String {
    let (society, lang) = (&folk.society, folk.society.lang);
    match means {
        Means::Take(c) => {
            let name = c.name(society.era, lang);
            match lang {
                Lang::En => format!("I will be your {name}."),
                Lang::Id => format!("Aku mau jadi {name}."),
            }
        }
        Means::Work => match &society.board.open {
            Some(c) if &c.employer == folk.mind(partner) => {
                lang.pick("About the work you gave me.", "Soal pekerjaan darimu.")
            }
            _ => lang.pick("Do you have work for me?", "Ada pekerjaan untukku?"),
        }
        .to_owned(),
    }
}

/// What a gatherer has with them goes to whoever asked for it.
fn deliver(
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    planks: Option<&mut u32>,
    [me, npc]: [usize; 2],
) {
    let Some(c) = folk.society.board.open.clone() else {
        return;
    };
    let (Calling::Gatherer, Some(ware)) = (c.calling, c.ware) else {
        return;
    };
    if &c.employer != folk.mind(npc) {
        return;
    }
    let (seller, buyer) = (direct::actor(me), direct::actor(npc));
    let quantity = engine
        .world()
        .wares(&seller, ware)
        .min(c.goal.saturating_sub(c.done));
    let action = ResourceAction::Trade {
        buyer,
        seller,
        ware,
        quantity,
        price: 0,
    };
    let mut brought = 0;
    if quantity > 0 && needs::tries(engine, action) {
        brought = quantity;
    }
    // Sawn boards are wood as well.
    if let Some(planks) = planks.filter(|_| ware == Ware::Wood) {
        let more = (*planks).min(c.goal.saturating_sub(c.done + brought));
        *planks -= more;
        brought += more;
    }
    if brought > 0 {
        folk.society.work_done(Calling::Gatherer, brought);
    }
}

/// What they answer to a line about work, and what comes of it at once.
/// Nothing if the line is about something else.
pub(super) fn answer(
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    [me, npc]: [usize; 2],
    planks: Option<&mut u32>,
    line: &str,
    means: Option<Means>,
) -> Option<(Reply, Spoken)> {
    let meant = match means {
        Some(Means::Take(c)) => Wish::Ask(Some(c)),
        Some(Means::Work) => Wish::Ask(None),
        None => wish(line)?,
    };
    let (worker, boss) = (folk.mind(me).clone(), folk.mind(npc).clone());
    let present = present(folk, engine);
    folk.society.heir(&present);
    let ours = |folk: &folk::Folk| {
        let open = folk.society.board.open.as_ref();
        open.is_some_and(|c| c.employer == boss)
    };
    if meant == Wish::Report && !ours(folk) {
        // They may well mean something else.
        return None;
    }
    let reply = if meant == Wish::Quit {
        if !ours(folk) {
            return None;
        }
        folk.society.quit_work();
        Reply::Released
    } else {
        deliver(folk, engine, planks, [me, npc]);
        let asked = match meant {
            Wish::Ask(c) => c,
            _ => None,
        };
        match folk.society.ask_work(&boss, &worker, asked, &present) {
            // The word is given with the card.
            Reply::Offers(_) if matches!(means, Some(Means::Take(_))) => {
                let hired = asked.and_then(|c| folk.society.hire(&boss, &worker, c));
                hired.map_or(Reply::Nothing, Reply::Hired)
            }
            Reply::Paid(_) => match folk.society.pay_out(&boss) {
                Some(c) => {
                    let amount = u64::try_from(c.pay).unwrap_or(0);
                    let character = direct::actor(me);
                    needs::tries(engine, ResourceAction::Earn { character, amount });
                    Reply::Paid(c)
                }
                None => Reply::Nothing,
            },
            other => other,
        }
    };
    let lang = folk.society.lang;
    let (reply_line, gesture) = folk.society.work_line(&boss, &worker, &reply, lang);
    let spoken = Spoken {
        reading: None,
        reply: reply_line,
        gesture,
        body: Vec::new(),
    };
    Some((reply, spoken))
}

/// One of the cards, by its place.
#[derive(Component)]
pub(super) struct Card(pub usize);

/// Asks about work.
#[derive(Component)]
pub(super) struct Ask;

#[derive(Component, Clone, Copy)]
pub(super) enum Bit {
    Board,
    Pill,
    Card(usize),
    Picture(usize),
    Pay(usize),
    Name(usize),
}

/// The picture of a trade: a thing, or a sign.
pub(crate) fn picture(c: Calling) -> ItemKind {
    match c {
        Calling::Porter => ItemKind::Plank,
        Calling::Gatherer => ItemKind::Branch,
        Calling::Smith => ItemKind::Head,
        Calling::Hunter => ItemKind::Axe,
    }
}

pub(crate) fn square(side: f32) -> Node {
    Node {
        width: Val::Px(side),
        height: Val::Px(side),
        ..default()
    }
}

pub(crate) fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(gap),
        ..default()
    }
}

pub(crate) fn write(size: f32, ink: Ink) -> impl Bundle {
    (
        Text::new(""),
        TextFont {
            font_size: size,
            ..default()
        },
        ink,
    )
}

pub(super) fn spawn(mut commands: Commands) {
    if bare() {
        return;
    }
    let place = Node {
        position_type: PositionType::Absolute,
        right: Val::Percent(4.),
        top: Val::Percent(30.),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.),
        ..default()
    };
    commands
        .spawn((
            Bit::Board,
            place.clone(),
            GlobalZIndex(27),
            Visibility::Hidden,
        ))
        .with_children(|board| {
            for k in 0..Calling::ALL.len() {
                board
                    .spawn((
                        Bit::Card(k),
                        Card(k),
                        Button,
                        Node {
                            width: Val::Px(236.),
                            padding: UiRect::axes(Val::Px(14.), Val::Px(7.)),
                            ..row(10.)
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
                        let item = ItemKind::Plank;
                        card.spawn((Bit::Picture(k), Shows { item, pale: false }, square(50.)));
                        card.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|text| {
                            text.spawn((Bit::Name(k), write(13., Ink::Main)));
                            text.spawn(row(3.)).with_children(|pay| {
                                let item = ItemKind::Coin;
                                pay.spawn((Shows { item, pale: false }, square(24.)));
                                pay.spawn((Bit::Pay(k), write(16., Ink::Accent)));
                            });
                        });
                    });
            }
        });
    commands
        .spawn((
            Bit::Pill,
            Ask,
            Button,
            Node {
                padding: UiRect::axes(Val::Px(12.), Val::Px(6.)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.),
                ..place
            },
            GlobalZIndex(27),
            Tone::Button,
            BorderRadius::all(Val::Px(6.)),
            Visibility::Hidden,
        ))
        .with_children(|pill| {
            pill.spawn((Drawn(Sign::Hammer, Ink::Accent), square(34.)));
            pill.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(6.), Val::Px(2.)),
                    ..default()
                },
                Tone::Cap,
            ))
            .with_child((
                Text::new("F2"),
                TextFont {
                    font_size: 13.,
                    ..default()
                },
                Ink::Main,
            ));
        });
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn show(
    talk: Res<Talk>,
    blade: Res<blade::Blade>,
    folk: Res<folk::Folk>,
    mut bits: Query<(
        &Bit,
        &mut Node,
        Option<&mut Visibility>,
        Option<&mut Shows>,
        Option<&mut Text>,
    )>,
) {
    let session = talk
        .session
        .as_ref()
        .filter(|s| !s.leaving && !s.ended && !s.reaching && blade.menu.is_none());
    let cards: &[Calling] = session.map_or(&[], |s| &s.work);
    let society = &folk.society;
    for (bit, mut node, seen, shows, text) in &mut bits {
        let lit = match *bit {
            Bit::Board => !cards.is_empty(),
            Bit::Pill => {
                let still = session.is_some_and(|s| s.waiting.is_none());
                still && cards.is_empty() && talk.film < 0.5
            }
            Bit::Card(k) => {
                let display = if k < cards.len() {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
                continue;
            }
            Bit::Picture(k) => {
                if let (Some(mut shows), Some(&c)) = (shows, cards.get(k)) {
                    shows.set_if_neq(Shows {
                        item: picture(c),
                        pale: false,
                    });
                }
                continue;
            }
            Bit::Name(k) | Bit::Pay(k) => {
                if let (Some(mut text), Some(&c)) = (text, cards.get(k)) {
                    let words = if matches!(bit, Bit::Name(_)) {
                        c.name(society.era, society.lang).to_owned()
                    } else {
                        society.pay_for(c).to_string()
                    };
                    if text.0 != words {
                        text.0 = words;
                    }
                }
                continue;
            }
        };
        if let Some(mut seen) = seen {
            seen.set_if_neq(if lit {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}
