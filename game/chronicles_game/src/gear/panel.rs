//! One sheet for all that can be put on: what the player wears at the left,
//! what lies before them at the right, and what the thing under the mouse is
//! good for below. It opens on somebody dead (`E`) or on one's own bag (`U`).
use super::*;
use crate::build::hired::Busy;
use crate::talk::hire::{row, square, write};
use chronicles_core::ResourceAction;
use chronicles_mind::crime::Crime;
use inventory::{Inventory, ItemKind};
use skin::{Drawn, Ink, Shows, Sign, Spring, Tone};

/// Metres at which one can reach into somebody's bag.
const REACH: f32 = 2.0;
/// Metres within which somebody sees it.
const SEEN: f32 = 14.;
/// Tiles at the right, five to a row.
const TILES: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    /// One's own bag.
    Own,
    /// Somebody who lies there.
    Body(usize),
}

#[derive(Resource, Default)]
pub(crate) struct Gear {
    pub open: Option<View>,
    /// Who lies within reach.
    pub near: Option<usize>,
    /// The tile that was last under the mouse.
    pick: Option<Tile>,
}

pub(crate) struct GearPlugin;

impl Plugin for GearPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gear>()
            .add_systems(Startup, spawn)
            .add_systems(
                PreUpdate,
                input
                    .after(bevy::input::InputSystem)
                    .after(bevy::ui::UiSystem::Focus),
            )
            .add_systems(Update, show);
    }
}

/// A place something can lie in.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tile {
    /// On the player.
    Worn(Slot),
    /// In the bag, or on the dead.
    Lies(usize),
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bit {
    Root,
    /// The picture in a tile, and how whole it is.
    Holds(Tile),
    Whole(Tile),
    Title,
    Name,
    Count(Count),
    Than(Count),
    Coins,
    CoinRow,
    All,
    Weight,
    Repute(u32),
    Bounty,
    BountyRow,
    /// What `E` does, over the dead.
    Hint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Count {
    Cut,
    Stab,
    HoldsCut,
    HoldsStab,
    Whole,
    Kilos,
}

impl Count {
    const ALL: [Self; 6] = [
        Self::Cut,
        Self::Stab,
        Self::HoldsCut,
        Self::HoldsStab,
        Self::Whole,
        Self::Kilos,
    ];

    fn of(self, p: &Piece) -> f32 {
        match self {
            Self::Cut => p.harm()[0],
            Self::Stab => p.harm()[1],
            Self::HoldsCut => p.guard()[0],
            Self::HoldsStab => p.guard()[1],
            Self::Whole => p.whole,
            Self::Kilos => p.weight(),
        }
    }

    fn sign(self) -> Sign {
        match self {
            Self::Cut | Self::HoldsCut => Sign::Sword,
            Self::Stab | Self::HoldsStab => Sign::Stab,
            Self::Whole => Sign::Hammer,
            Self::Kilos => Sign::Bag,
        }
    }

    fn guards(self) -> bool {
        matches!(self, Self::HoldsCut | Self::HoldsStab)
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Press {
    Close,
    All,
}

/// What stands for a thing in the pictures.
pub(crate) fn picture(p: &Piece) -> ItemKind {
    use crate::item_art::Look;
    ItemKind::Gear(match p.kind {
        Kind::Sword(arm) => Look::Sword(arm),
        Kind::Cloak(_) => Look::Cloak,
        Kind::Set(..) if p.guard()[0] > 18. => Look::Cuirass,
        Kind::Set(..) => Look::Tunic,
        Kind::Hat(k) => match profile::HATS[usize::from(k)].0 {
            Hat::Helmet => Look::Helm,
            Hat::Kettle => Look::Kettle,
            Hat::Mail => Look::Coif,
            Hat::Crown | Hat::Tiara | Hat::Circlet => Look::Crown,
            _ => Look::Cap,
        },
        Kind::Over(k) => match profile::OVERS[usize::from(k)] {
            "Mail shirt" | "Mail hauberk" => Look::Mail,
            "Gambeson" => Look::Quilt,
            "Brigandine" | "Studded leather" => Look::Studs,
            "Scale armour" => Look::Scale,
            "Lamellar" => Look::Lamellar,
            "Linen cuirass" => Look::Linen,
            "Hide armour" | "Jerkin" | "Fur collar" => Look::Hide,
            "Bone armour" => Look::Bone,
            "Banded cuirass" => Look::Bands,
            "Breastplate" => Look::Cuirass,
            "Plate harness" => Look::Harness,
            _ => Look::Cloak,
        },
    })
}

/// What goes into an empty place.
fn hint(slot: Slot) -> ItemKind {
    use crate::item_art::Look;
    ItemKind::Gear(match slot {
        Slot::Head => Look::Helm,
        Slot::Over => Look::Mail,
        Slot::Body => Look::Tunic,
        Slot::Weapon => Look::Sword(Arm::default()),
        Slot::Cloak => Look::Cloak,
    })
}

fn tile(tile: Tile, side: f32) -> impl Bundle {
    (
        tile,
        Button,
        Node {
            justify_content: JustifyContent::Center,
            ..Node {
                align_items: AlignItems::Center,
                ..square(side)
            }
        },
        BorderRadius::all(Val::Px(6.)),
        Tone::Slot,
    )
}

fn fill(at: &mut ChildSpawnerCommands, t: Tile, side: f32) {
    let item = ItemKind::Coin;
    at.spawn((
        Bit::Holds(t),
        Shows { item, pale: false },
        square(side - 14.),
        Visibility::Hidden,
    ));
    at.spawn((
        Bit::Whole(t),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(7.),
            bottom: Val::Px(4.),
            height: Val::Px(4.),
            width: Val::Px(0.),
            ..default()
        },
        BorderRadius::all(Val::Px(2.)),
        BackgroundColor(Color::srgb(0.42, 0.62, 0.26)),
    ));
}

fn sign(s: Sign, ink: Ink, side: f32) -> impl Bundle {
    (Drawn(s, ink), square(side))
}

fn spawn(mut commands: Commands) {
    if talk::bare() {
        return;
    }
    commands
        .spawn((
            Bit::Hint,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.),
                bottom: Val::Percent(24.),
                padding: UiRect::axes(Val::Px(10.), Val::Px(6.)),
                ..row(8.)
            },
            BorderRadius::all(Val::Px(6.)),
            Tone::Button,
            GlobalZIndex(24),
            Visibility::Hidden,
        ))
        .with_children(|hint| {
            hint.spawn((
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..square(26.)
                },
                Tone::Cap,
            ))
            .with_child((
                Text::new("E"),
                TextFont {
                    font_size: 15.,
                    ..default()
                },
                Ink::Main,
            ));
            hint.spawn(sign(Sign::Hand, Ink::Main, 32.));
            hint.spawn(sign(Sign::Bag, Ink::Accent, 32.));
        });
    let column = |gap: f32| Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(gap),
        ..default()
    };
    commands
        .spawn((
            Bit::Root,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Tone::Veil,
            Visibility::Hidden,
            GlobalZIndex(35),
            Name::new("Gear"),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(760.),
                    padding: UiRect::axes(Val::Px(52.), Val::Px(54.)),
                    flex_shrink: 0.,
                    ..column(16.)
                },
                Tone::Sheet { fold: 34 },
            ))
            .with_children(|sheet| {
                sheet
                    .spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        ..row(12.)
                    })
                    .with_children(|head| {
                        head.spawn(row(10.)).with_children(|h| {
                            h.spawn(sign(Sign::Shield, Ink::Main, 32.));
                            h.spawn((Bit::Title, write(20., Ink::Main)));
                        });
                        head.spawn(row(10.)).with_children(|h| {
                            // How they are thought of, and what is on their head.
                            h.spawn(row(1.)).with_children(|r| {
                                for k in 0..5 {
                                    r.spawn((Bit::Repute(k), sign(Sign::Heart, Ink::Faint, 22.)));
                                }
                            });
                            h.spawn((Bit::BountyRow, row(3.), Visibility::Hidden))
                                .with_children(|r| {
                                    r.spawn(sign(Sign::Threat, Ink::Bad, 26.));
                                    r.spawn((Bit::Bounty, write(16., Ink::Bad)));
                                });
                            h.spawn((
                                Press::Close,
                                Button,
                                Node {
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..square(32.)
                                },
                                BorderRadius::all(Val::Px(4.)),
                                Tone::Button,
                            ))
                            .with_child(sign(
                                Sign::Cross,
                                Ink::Main,
                                20.,
                            ));
                        });
                    });
                sheet.spawn(row(44.)).with_children(|mid| {
                    // Laid out as they are worn.
                    mid.spawn(Node {
                        width: Val::Px(176.),
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(8.),
                        column_gap: Val::Px(8.),
                        flex_shrink: 0.,
                        ..default()
                    })
                    .with_children(|own| {
                        for slot in [
                            Slot::Head,
                            Slot::Over,
                            Slot::Body,
                            Slot::Weapon,
                            Slot::Cloak,
                        ] {
                            let t = Tile::Worn(slot);
                            own.spawn(tile(t, 80.)).with_children(|c| fill(c, t, 80.));
                        }
                    });
                    mid.spawn(column(10.)).with_children(|right| {
                        right
                            .spawn(Node {
                                width: Val::Px(5. * 78.),
                                flex_wrap: FlexWrap::Wrap,
                                row_gap: Val::Px(8.),
                                column_gap: Val::Px(8.),
                                ..default()
                            })
                            .with_children(|all| {
                                for k in 0..TILES {
                                    let t = Tile::Lies(k);
                                    all.spawn(tile(t, 70.)).with_children(|c| fill(c, t, 70.));
                                }
                            });
                        right
                            .spawn(Node {
                                justify_content: JustifyContent::SpaceBetween,
                                min_height: Val::Px(44.),
                                ..row(8.)
                            })
                            .with_children(|low| {
                                low.spawn((Bit::CoinRow, row(4.))).with_children(|c| {
                                    let item = ItemKind::Coin;
                                    c.spawn((Shows { item, pale: false }, square(34.)));
                                    c.spawn((Bit::Coins, write(17., Ink::Accent)));
                                });
                                low.spawn(row(4.)).with_children(|c| {
                                    c.spawn(sign(Sign::Bag, Ink::Main, 26.));
                                    c.spawn((Bit::Weight, write(15., Ink::Main)));
                                });
                                low.spawn((
                                    Press::All,
                                    Bit::All,
                                    Button,
                                    Node {
                                        padding: UiRect::axes(Val::Px(12.), Val::Px(5.)),
                                        ..row(8.)
                                    },
                                    BorderRadius::all(Val::Px(4.)),
                                    Tone::Start,
                                ))
                                .with_children(|c| {
                                    c.spawn((
                                        Text::new("E"),
                                        TextFont {
                                            font_size: 15.,
                                            ..default()
                                        },
                                        Ink::Main,
                                    ));
                                    c.spawn(sign(Sign::Hand, Ink::Main, 28.));
                                    c.spawn(sign(Sign::Grid, Ink::Main, 24.));
                                });
                            });
                    });
                });
                // What it is good for, and how that compares.
                sheet
                    .spawn(Node {
                        min_height: Val::Px(40.),
                        ..row(13.)
                    })
                    .with_children(|low| {
                        low.spawn(Node {
                            width: Val::Px(204.),
                            flex_shrink: 0.,
                            ..default()
                        })
                        .with_child((Bit::Name, write(17., Ink::Main)));
                        for c in Count::ALL {
                            low.spawn(row(3.)).with_children(|one| {
                                if c.guards() {
                                    one.spawn(sign(Sign::Shield, Ink::Main, 22.));
                                }
                                one.spawn(sign(c.sign(), Ink::Main, 22.));
                                one.spawn((Bit::Count(c), write(15., Ink::Main)));
                                one.spawn((Bit::Than(c), write(13., Ink::Good)));
                            });
                        }
                    });
            });
        });
}

/// What lies at the right, with the slot it is taken from.
fn lies(store: &Store, view: View, me: usize) -> Vec<(Option<Slot>, Piece)> {
    match view {
        View::Own => {
            let rack = store.rack(&direct::actor(me));
            let bag = rack.map_or(&[][..], |r| &r.bag);
            bag.iter().map(|p| (None, p.clone())).collect()
        }
        View::Body(i) => {
            let rack = store.rack(&direct::actor(i));
            let worn = rack.into_iter().flat_map(|r| &r.worn);
            worn.map(|(s, p)| (Some(*s), p.clone())).collect()
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn input(
    mut gear: ResMut<Gear>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    folk: Option<ResMut<folk::Folk>>,
    session: Option<ResMut<SimulationSession>>,
    (player, cast): (Res<market::Player>, Res<figure::Cast>),
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    tiles: Query<(&Interaction, &Tile)>,
    presses: Query<(&Interaction, &Press), Changed<Interaction>>,
    // They look at the same things: one after the other.
    mut access: ParamSet<(Busy, Option<ResMut<talk::Talk>>, ResMut<Inventory>)>,
    duel: Option<Res<talk::duel::Duel>>,
) {
    let (Some(mut folk), Some(mut session)) = (folk, session) else {
        return;
    };
    let engine = &mut session.0;
    let me = player.index;
    let mine = direct::actor(me);
    let busy = access.p0().is();
    let free = gear.open.is_none() && !busy;
    let fights = duel.is_some_and(|d| d.fights());
    // Who lies within reach.
    gear.near = None;
    if free && !fights {
        let at = |i: usize| {
            let id = direct::actor(i);
            let pose = poses.iter().find(|(r, _)| r.0 == id)?.1;
            (!pose.buried()).then(|| pose.at().xz())
        };
        if let Some(here) = at(me) {
            let all = poses.iter().filter_map(|(r, p)| {
                let i = roster::index_of(&r.0)?;
                let far = p.at().xz().distance(here);
                // There is something left to take, as far as one knows.
                let empty = || {
                    let none = |r: &Rack| r.worn.is_empty() && r.bag.is_empty();
                    folk.gear.rack(&r.0).is_some_and(none)
                        && engine.world().resources.balance(&r.0).unwrap_or(0) == 0
                };
                let dead = i != me && far < REACH && !p.buried();
                (dead && !identity::alive(engine, &r.0) && !empty()).then_some((far, i))
            });
            gear.near = all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1);
        }
    }
    let Some(view) = gear.open else {
        if free && keys.just_pressed(KeyCode::KeyU) {
            keys.clear_just_pressed(KeyCode::KeyU);
            (gear.open, gear.pick) = (Some(View::Own), Some(Tile::Lies(0)));
        } else if let Some(i) = gear.near.filter(|_| keys.just_pressed(KeyCode::KeyE)) {
            // Before anything else that `E` could mean here.
            keys.reset(KeyCode::KeyE);
            let armed = talk::duel::owns(&folk, engine, i, me);
            if let Some(p) = cast.profiles.get(&direct::actor(i)) {
                folk.gear.settle(&direct::actor(i), *p, armed);
            }
            (gear.open, gear.pick) = (Some(View::Body(i)), Some(Tile::Lies(0)));
        }
        access.p2().beside = gear.open.is_some();
        return;
    };
    let mut leaves = keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyU);
    let mut all = keys.just_pressed(KeyCode::KeyE) && view != View::Own;
    for (how, press) in &presses {
        if *how == Interaction::Pressed {
            leaves |= *press == Press::Close;
            all |= *press == Press::All;
        }
    }
    let (left, right) = (
        mouse.just_pressed(MouseButton::Left),
        mouse.just_pressed(MouseButton::Right),
    );
    let mut tells: Option<String> = None;
    let mut crime = false;
    let over = tiles.iter().find(|(how, _)| **how != Interaction::None);
    if let Some((_, tile)) = over {
        gear.pick = Some(*tile);
    }
    let here = lies(&folk.gear, view, me);
    let takes = |folk: &mut folk::Folk, i: usize, slot: Slot| {
        let them = direct::actor(i);
        folk.gear.takes(&them, slot, &mine).is_some() && robbing(&folk.society, folk.mind(i))
    };
    match (over.map(|o| *o.1), view) {
        (Some(Tile::Worn(slot)), _) if left || right => {
            folk.gear.sheds(&mine, slot);
        }
        (Some(Tile::Lies(k)), View::Own) if left && k < here.len() => {
            folk.gear.wear(&mine, k);
        }
        (Some(Tile::Lies(k)), View::Own) if right => {
            if let Some(p) = folk.gear.drops(&mine, k) {
                tells = Some(format!("{} ditinggalkan", p.name()));
            }
        }
        (Some(Tile::Lies(k)), View::Body(i)) if left || right => {
            if let Some((Some(slot), _)) = here.get(k) {
                crime |= takes(&mut folk, i, *slot);
                let last = folk.gear.rack(&mine).map_or(0, |r| r.bag.len());
                if right && last > 0 {
                    // Taken, and put on at once.
                    folk.gear.wear(&mine, last - 1);
                }
            }
        }
        _ => {}
    }
    if let View::Body(i) = view {
        if all {
            for (slot, _) in &here {
                crime |= slot.is_some_and(|s| takes(&mut folk, i, s));
            }
        }
        // The coins come along with the first thing, or by themselves.
        let from = direct::actor(i);
        let purse = engine.world().resources.balance(&from).unwrap_or(0);
        let some = all || here.is_empty() && leaves;
        if some && purse > 0 {
            let pays = ResourceAction::Pay {
                from,
                to: mine.clone(),
                amount: purse,
            };
            if needs::tries(engine, pays) {
                tells = Some(format!("+{purse} koin"));
                crime |= robbing(&folk.society, folk.mind(i));
            }
        }
        leaves |= all;
    }
    if crime {
        let here = poses.iter().find(|(r, _)| r.0 == mine).map(|p| p.1.at());
        let sees = here.is_some_and(|here| {
            poses.iter().any(|(r, p)| {
                let i = roster::index_of(&r.0).filter(|&i| i != me);
                let lawful = |i: usize| robbing(&folk.society, folk.mind(i));
                p.at().distance(here) < SEEN
                    && i.is_some_and(lawful)
                    && identity::alive(engine, &r.0)
            })
        });
        // One theft for everything taken off one body.
        let known = matches!(view, View::Body(i) if folk.gear.robbed == Some(i));
        if sees && !known {
            if let View::Body(i) = view {
                folk.gear.robbed = Some(i);
            }
            folk.society.offend(Crime::Theft);
            let who = folk.mind(me).clone();
            let near = chronicles_mind::society::Witnesses::Nearby;
            folk.society.deed(&who, Crime::Theft.deed(), None, near, "");
            tells = Some("Seseorang melihatmu menjarah".to_owned());
        }
    }
    if let (Some(text), Some(talk)) = (tells, access.p1().as_deref_mut()) {
        talk.notice = Some((text, 0.));
    }
    if leaves {
        gear.open = None;
        keys.reset(KeyCode::Escape);
    }
    access.p2().beside = gear.open.is_some();
    // Nothing that is pressed here is meant for the world.
    for key in [KeyCode::KeyE, KeyCode::KeyU] {
        keys.clear_just_pressed(key);
    }
    for button in [MouseButton::Left, MouseButton::Right] {
        mouse.clear_just_pressed(button);
    }
}

#[allow(clippy::type_complexity)] // Bevy system parameters
fn show(
    gear: Res<Gear>,
    folk: Option<Res<folk::Folk>>,
    session: Option<Res<SimulationSession>>,
    player: Res<market::Player>,
    mut bits: Query<(
        &Bit,
        Option<&mut Visibility>,
        Option<&mut Text>,
        Option<&mut Ink>,
        Option<&mut Shows>,
        Option<&mut Drawn>,
        &mut Node,
    )>,
    mut tones: Query<(&Tile, &mut Tone, &mut Spring)>,
    mut was: Local<Option<View>>,
) {
    let (Some(folk), Some(session)) = (folk, session) else {
        return;
    };
    let seen = |lit: bool| {
        if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    let changed = std::mem::replace(&mut *was, gear.open) != gear.open;
    let Some(view) = gear.open else {
        for (bit, vis, ..) in &mut bits {
            let lit = match bit {
                Bit::Root => false,
                Bit::Hint => gear.near.is_some(),
                _ => continue,
            };
            if let Some(mut v) = vis {
                v.set_if_neq(seen(lit));
            }
        }
        return;
    };
    let me = player.index;
    let mine = direct::actor(me);
    let here = lies(&folk.gear, view, me);
    let own = folk.gear.rack(&mine);
    let holds = |t: Tile| match t {
        Tile::Worn(s) => own.and_then(|r| r.worn.get(&s)),
        Tile::Lies(k) => here.get(k).map(|h| &h.1),
    };
    let picked = gear.pick.and_then(holds);
    let beside = match gear.pick {
        Some(Tile::Lies(_)) => picked.and_then(|p| holds(Tile::Worn(p.slot()))),
        _ => None,
    };
    let engine = &session.0;
    let purse = |i: usize| {
        let id = direct::actor(i);
        engine.world().resources.balance(&id).unwrap_or(0)
    };
    let record = &folk.society.record;
    for (bit, vis, text, ink, shows, drawn, mut node) in &mut bits {
        let mut lit = None;
        let mut words = None;
        let mut tone = None;
        match *bit {
            Bit::Root => lit = Some(true),
            Bit::Hint => lit = Some(false),
            Bit::Holds(t) => {
                let piece = holds(t);
                let item = match (piece, t) {
                    (Some(p), _) => Some(picture(p)),
                    (None, Tile::Worn(slot)) => Some(hint(slot)),
                    _ => None,
                };
                lit = Some(item.is_some());
                if let (Some(item), Some(mut s)) = (item, shows) {
                    let pale = piece.is_none();
                    s.set_if_neq(Shows { item, pale });
                }
            }
            Bit::Whole(t) => {
                let wide = Val::Px(holds(t).map_or(0., |p| (0.5 * p.whole).round()));
                if node.width != wide {
                    node.width = wide;
                }
            }
            Bit::Title => {
                words = Some(match view {
                    View::Own => "Perlengkapan".to_owned(),
                    View::Body(i) => roster::name(i),
                });
            }
            Bit::Name => words = Some(picked.map_or("", Piece::name).to_owned()),
            Bit::Count(c) => {
                words = Some(picked.map_or("-".to_owned(), |p| match c {
                    Count::Kilos => format!("{:.1}", c.of(p)),
                    _ => format!("{:.0}", c.of(p)),
                }));
            }
            Bit::Than(c) => {
                // Against what one has on there now, bare skin included.
                let new = picked.filter(|_| matches!(gear.pick, Some(Tile::Lies(_))));
                let than = new.map_or(0., |p| c.of(p) - beside.map_or(0., |b| c.of(b)));
                let fine = if c == Count::Kilos { 0.05 } else { 0.5 };
                let flat = than.abs() < fine || c == Count::Whole;
                words = Some(match (flat, c) {
                    (true, _) => String::new(),
                    (_, Count::Kilos) => format!("{than:+.1}"),
                    _ => format!("{than:+.0}"),
                });
                let better = (than > 0.) != (c == Count::Kilos);
                tone = Some(if better { Ink::Good } else { Ink::Bad });
            }
            Bit::Coins => {
                words = Some(match view {
                    View::Own => purse(me).to_string(),
                    View::Body(i) => purse(i).to_string(),
                });
            }
            Bit::CoinRow => {}
            Bit::All => lit = Some(view != View::Own),
            Bit::Weight => {
                words = Some(format!("{:.1} kg", own.map_or(0., Rack::weight)));
                let slow = own.is_some_and(|r| r.pace() < 0.98);
                tone = Some(if slow { Ink::Bad } else { Ink::Main });
            }
            Bit::Repute(k) => {
                let full = record.hearts() > 2 * k;
                if let Some(mut d) = drawn {
                    let ink = if full { Ink::Bad } else { Ink::Faint };
                    d.set_if_neq(Drawn(Sign::Heart, ink));
                }
            }
            Bit::Bounty => words = Some(record.bounty.to_string()),
            Bit::BountyRow => lit = Some(record.bounty > 0),
        }
        if let (Some(lit), Some(mut v)) = (lit, vis) {
            v.set_if_neq(seen(lit));
        }
        if let (Some(words), Some(mut text)) = (words, text)
            && text.0 != words
        {
            text.0 = words;
        }
        if let (Some(tone), Some(mut ink)) = (tone, ink) {
            ink.set_if_neq(tone);
        }
    }
    for (tile, mut tone, mut spring) in &mut tones {
        let want = if gear.pick == Some(*tile) && holds(*tile).is_some() {
            Tone::Chosen
        } else {
            Tone::Slot
        };
        if tone.set_if_neq(want) && want == Tone::Chosen && !changed {
            spring.knock();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_asks_for_the_same_thing_twice() {
        let mut world = World::new();
        IntoSystem::into_system(input).initialize(&mut world);
        IntoSystem::into_system(show).initialize(&mut world);
    }
}
