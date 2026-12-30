//! A question somebody asks the player, with a card for each answer: the
//! guard who has come for them, the cell they sit in, the call to arms. Keys
//! or the mouse pick one; the pictures say what it is.
use super::hire::{row, square, write};
use super::*;
use inventory::ItemKind;
use skin::{Drawn, Ink, Shows, Sign, Tone};

/// Who asks. Only one of them can at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Of {
    Law,
    Cell,
    Call,
    /// The band holds the player, who is a child.
    Captive,
    /// Somebody's child is held.
    Plea,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pic {
    Sign(Sign, Ink),
    Coins,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Card {
    pub pic: Pic,
    pub text: String,
    /// It is there to be seen, but not to be had.
    pub off: bool,
}

impl Card {
    pub fn new(sign: Sign, ink: Ink, text: impl Into<String>) -> Self {
        Self {
            pic: Pic::Sign(sign, ink),
            text: text.into(),
            off: false,
        }
    }

    pub fn coins(text: impl Into<String>, off: bool) -> Self {
        Self {
            pic: Pic::Coins,
            text: text.into(),
            off,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Deck {
    pub of: Of,
    pub says: String,
    pub cards: Vec<Card>,
    /// How much of the time for it is left, from 0 to 1.
    pub left: f32,
}

/// Most answers to one question.
const MOST: usize = 4;
const WIDE: f32 = 190.;

#[derive(Resource, Default)]
pub(crate) struct Cards {
    pub(super) deck: Option<Deck>,
    picked: Option<(Of, usize)>,
    /// The needle of a lock and where it catches, from 0 to 1.
    pub(super) lock: Option<Lock>,
    /// The player tried it.
    pub(super) tries: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lock {
    pub needle: f32,
    pub at: f32,
    pub wide: f32,
    /// Pins that hold already, and that there are.
    pub pins: [u8; 2],
}

impl Cards {
    pub(super) fn lays(&mut self, deck: Deck) {
        if self.deck.as_ref().is_none_or(|d| d.of != deck.of) {
            self.picked = None;
        }
        self.deck = Some(deck);
    }

    /// What was picked, once.
    pub(super) fn takes(&mut self, of: Of) -> Option<usize> {
        let (_, k) = self.picked.take_if(|p| p.0 == of)?;
        Some(k)
    }

    /// The player picks one of whatever is asked now.
    pub(super) fn answers(&mut self, k: usize) {
        self.picked = self.deck.as_ref().map(|d| (d.of, k));
    }

    #[cfg(test)]
    pub(super) fn picks(&mut self, of: Of, k: usize) {
        self.picked = Some((of, k));
    }

    pub(super) fn folds(&mut self, of: Of) {
        self.deck.take_if(|d| d.of == of);
        self.picked.take_if(|p| p.0 == of);
    }
}

#[derive(Component)]
pub(crate) struct Answers(usize);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bit {
    Board,
    Says,
    Card(usize),
    Sign(usize),
    Coin(usize),
    Text(usize),
    Left,
    Lock,
    Catch,
    Needle,
    Pins,
    Wanted,
    Bounty,
}

const KEYS: [KeyCode; MOST] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
];

/// Before anything else reads the keys.
pub(super) fn read(
    mut cards: ResMut<Cards>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    rows: Query<(&Interaction, &Answers), Changed<Interaction>>,
    talk: Res<Talk>,
    editor: Option<Res<studio::Editor>>,
) {
    if talk.session.is_some() || editor.is_some_and(|e| e.open) {
        return;
    }
    if cards.lock.is_some() && keys.just_pressed(KeyCode::KeyE) {
        keys.reset(KeyCode::KeyE);
        cards.tries = true;
    }
    let Some(deck) = &cards.deck else { return };
    let (of, open): (_, Vec<bool>) = (deck.of, deck.cards.iter().map(|c| !c.off).collect());
    let mut pick = None;
    for (k, key) in KEYS.into_iter().enumerate().take(open.len()) {
        if keys.just_pressed(key) {
            pick = Some(k);
        }
        keys.reset(key);
    }
    for (how, row) in &rows {
        if *how == Interaction::Pressed {
            pick = Some(row.0);
        }
    }
    if let Some(k) = pick.filter(|&k| open.get(k) == Some(&true)) {
        cards.picked = Some((of, k));
    }
}

fn dark() -> Color {
    Color::srgba(0.07, 0.045, 0.035, 0.72)
}

fn bar(high: f32) -> impl Bundle {
    (
        Node {
            width: Val::Px(WIDE),
            height: Val::Px(high),
            ..default()
        },
        BorderRadius::all(Val::Px(3.)),
        BackgroundColor(dark()),
    )
}

fn along(color: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.),
            bottom: Val::Px(0.),
            width: Val::Percent(0.),
            ..default()
        },
        BackgroundColor(color),
    )
}

pub(crate) fn spawn(mut commands: Commands) {
    if bare() {
        return;
    }
    commands
        .spawn((
            Bit::Board,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Percent(4.),
                top: Val::Percent(30.),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(8.),
                ..default()
            },
            GlobalZIndex(27),
            Visibility::Hidden,
        ))
        .with_children(|all| {
            all.spawn((
                Node {
                    width: Val::Px(270.),
                    padding: UiRect::axes(Val::Px(14.), Val::Px(10.)),
                    ..default()
                },
                BorderRadius::all(Val::Px(6.)),
                Tone::Note,
            ))
            .with_child((Bit::Says, write(14., Ink::Main)));
            for k in 0..MOST {
                all.spawn((
                    Bit::Card(k),
                    Answers(k),
                    Button,
                    Node {
                        width: Val::Px(WIDE),
                        padding: UiRect::axes(Val::Px(14.), Val::Px(7.)),
                        ..row(12.)
                    },
                    BorderRadius::all(Val::Px(6.)),
                    Tone::Button,
                ))
                .with_children(|card| {
                    card.spawn((
                        Node {
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..square(26.)
                        },
                        Tone::Cap,
                    ))
                    .with_child((
                        Text::new((k + 1).to_string()),
                        TextFont {
                            font_size: 15.,
                            ..default()
                        },
                        Ink::Main,
                    ));
                    card.spawn((Bit::Sign(k), Drawn(Sign::Cross, Ink::Main), square(44.)));
                    let item = ItemKind::Coin;
                    card.spawn((Bit::Coin(k), Shows { item, pale: false }, square(44.)));
                    card.spawn((Bit::Text(k), write(17., Ink::Accent)));
                });
            }
            all.spawn(bar(6.))
                .with_child((Bit::Left, along(Color::srgb(0.93, 0.74, 0.44))));
            all.spawn((Bit::Lock, bar(22.))).with_children(|lock| {
                lock.spawn((Bit::Catch, along(Color::srgb(0.36, 0.62, 0.28))));
                lock.spawn((Bit::Needle, along(Color::srgb(0.96, 0.92, 0.80))));
                lock.spawn((
                    Bit::Pins,
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(6.),
                        top: Val::Px(26.),
                        ..default()
                    },
                    Text::default(),
                    TextFont {
                        font_size: 15.,
                        ..default()
                    },
                    Ink::Main,
                ));
            });
        });
    // What is on the player's head, over the bar of their life.
    commands
        .spawn((
            Bit::Wanted,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.),
                bottom: Val::Px(14. + 62. + 8. + 28. + 8.),
                padding: UiRect::axes(Val::Px(8.), Val::Px(4.)),
                ..row(6.)
            },
            BorderRadius::all(Val::Px(6.)),
            Tone::Button,
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|w| {
            w.spawn((Drawn(Sign::Bars, Ink::Bad), square(26.)));
            w.spawn((Bit::Bounty, write(16., Ink::Bad)));
            let item = ItemKind::Coin;
            w.spawn((Shows { item, pale: false }, square(24.)));
        });
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(crate) fn show(
    cards: Res<Cards>,
    folk: Option<Res<folk::Folk>>,
    busy: crate::build::hired::Busy,
    mut bits: Query<(
        &Bit,
        &mut Node,
        Option<&mut Visibility>,
        Option<&mut Text>,
        Option<&mut Drawn>,
    )>,
) {
    let deck = cards.deck.as_ref();
    let bounty = folk.map_or(0, |f| f.society.record.bounty);
    let free = !busy.is();
    let shows = |node: &mut Mut<Node>, on: bool| {
        let to = if on { Display::Flex } else { Display::None };
        if node.display != to {
            node.display = to;
        }
    };
    let writes = |text: Option<Mut<Text>>, to: &str| {
        if let Some(mut t) = text
            && t.0 != to
        {
            to.clone_into(&mut t.0);
        }
    };
    for (bit, mut node, seen, text, drawn) in &mut bits {
        let lit = match bit {
            Bit::Board => Some(deck.is_some()),
            Bit::Wanted => Some(bounty > 0 && free),
            _ => None,
        };
        if let (Some(lit), Some(mut seen)) = (lit, seen) {
            seen.set_if_neq(if lit {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        if *bit == Bit::Bounty {
            if bounty > 0 {
                writes(text, &bounty.to_string());
            }
            continue;
        }
        let Some(deck) = deck else { continue };
        let card = |k: usize| deck.cards.get(k);
        let place = |node: &mut Mut<Node>, left: f32, wide: f32| {
            // Whole steps, so that a bar at rest costs nothing.
            let step = |v: f32| Val::Percent((v.clamp(0., 1.) * 400.).round() / 4.);
            let (l, w) = (step(left), step(wide));
            if node.left != l || node.width != w {
                (node.left, node.width) = (l, w);
            }
        };
        match *bit {
            Bit::Says => writes(text, &deck.says),
            Bit::Card(k) => shows(&mut node, card(k).is_some()),
            Bit::Text(k) => writes(text, card(k).map_or("", |c| &c.text)),
            Bit::Coin(k) => shows(&mut node, card(k).is_some_and(|c| c.pic == Pic::Coins)),
            Bit::Sign(k) => {
                let sign = card(k).and_then(|c| match c.pic {
                    Pic::Sign(s, ink) => Some(Drawn(s, if c.off { Ink::Faint } else { ink })),
                    Pic::Coins => None,
                });
                shows(&mut node, sign.is_some());
                if let (Some(sign), Some(mut drawn)) = (sign, drawn) {
                    drawn.set_if_neq(sign);
                }
            }
            Bit::Left => place(&mut node, 0., deck.left),
            Bit::Lock => shows(&mut node, cards.lock.is_some()),
            Bit::Catch => {
                if let Some(l) = cards.lock {
                    place(&mut node, l.at - 0.5 * l.wide, l.wide);
                }
            }
            Bit::Needle => {
                if let Some(l) = cards.lock {
                    place(&mut node, l.needle - 0.01, 0.02);
                }
            }
            Bit::Pins => {
                if let Some(l) = cards.lock {
                    writes(text, &format!("[E]  {}/{}", l.pins[0], l.pins[1]));
                }
            }
            _ => {}
        }
    }
}
