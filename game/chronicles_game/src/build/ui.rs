//! The sheet round the plan: tools as pictures along the bottom, the looks of
//! the house and what it takes on the right. Everything on it is changed only
//! when something about the plan has changed.
use super::{
    BuildAction, Dial, FloorAction, Knob, Planner, Tool, Village, Yard, bill, materials::ITEMS,
    symbols,
};
use crate::skin::Shows;
#[path = "survey_ui.rs"]
mod survey_controls;
pub(super) use survey_controls::{survey_input, survey_panel};
use crate::{SimulationSession, direct, market, timber};
use bevy::prelude::*;
use chronicles_build::{FixtureKind, RoomKind};
use chronicles_core::harvest::load::Load;
use chronicles_mind::{culture::culture, lang::Lang};

#[derive(Component)]
pub(super) struct Sheet;

#[derive(Component, Clone, Copy)]
pub(super) struct Press(BuildAction);

/// What a line of writing is about.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Says {
    Tool,
    Hint,
    Status,
    Name,
    Level,
    Of(Dial),
    /// How much of a material it takes, and how much one has.
    Need(usize),
    Have(usize),
    /// The same on the small card beside a staked plan.
    Site,
    Brought(usize),
}

/// The small card beside a staked plan, and how far it has come.
#[derive(Component)]
pub(super) struct Card;

#[derive(Component)]
pub(super) struct Bar;

const PAPER: Color = Color::srgba(0.030, 0.105, 0.215, 0.93);
const LINE: Color = Color::srgba(0.55, 0.80, 1.0, 0.42);
const KEY: Color = Color::srgba(0.10, 0.235, 0.41, 0.96);
const OVER: Color = Color::srgba(0.17, 0.36, 0.59, 1.0);
const HELD: Color = Color::srgba(0.86, 0.94, 1.0, 1.0);
const GO: Color = Color::srgba(0.13, 0.47, 0.35, 1.0);
const INK: Color = Color::srgb(0.90, 0.96, 1.0);
const PALE: Color = Color::srgb(0.60, 0.76, 0.90);
const GOOD: Color = Color::srgb(0.58, 0.95, 0.70);
const BAD: Color = Color::srgb(1.0, 0.66, 0.52);
const DARK: Color = Color::srgb(0.03, 0.12, 0.25);

fn write(says: Says, size: f32, color: Color) -> impl Bundle {
    let font = TextFont {
        font_size: size,
        ..default()
    };
    (says, Text::new(""), font, TextColor(color))
}

fn square(side: f32) -> Node {
    Node {
        width: Val::Px(side),
        height: Val::Px(side),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        flex_shrink: 0.,
        ..default()
    }
}

fn line(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(gap),
        ..default()
    }
}

/// A piece of the sheet. It keeps clicks from the plot behind it.
fn paper(node: Node) -> impl Bundle {
    (
        Node {
            border: UiRect::all(Val::Px(1.5)),
            padding: UiRect::all(Val::Px(12.)),
            position_type: PositionType::Absolute,
            ..node
        },
        BackgroundColor(PAPER),
        BorderColor(LINE),
        BorderRadius::all(Val::Px(8.)),
        Interaction::default(),
        bevy::ui::FocusPolicy::Block,
    )
}

struct Pens<'a> {
    images: Option<&'a mut Assets<Image>>,
    arrows: [Option<Handle<Image>>; 2],
}

impl Pens<'_> {
    fn key(&mut self, to: &mut ChildSpawnerCommands, action: BuildAction, side: f32) {
        let picture = self.images.as_mut().map(|images| {
            let pixels = match action {
                BuildAction::Take(t) => symbols::tool(t),
                BuildAction::Align | BuildAction::Floor(_) => symbols::knob(Knob::Turn),
                BuildAction::Do(k) => symbols::knob(k),
                BuildAction::Turn(_, on) => {
                    let arrow = &mut self.arrows[usize::from(on)];
                    return arrow
                        .get_or_insert_with(|| {
                            let k = if on { Knob::More } else { Knob::Less };
                            images.add(symbols::image(symbols::knob(k)))
                        })
                        .clone();
                }
            };
            images.add(symbols::image(pixels))
        });
        to.spawn((
            Button,
            Press(action),
            square(side),
            BackgroundColor(KEY),
            BorderRadius::all(Val::Px(6.)),
        ))
        .with_children(|b| {
            let mut e = b.spawn(square(side * 0.74));
            if let Some(p) = picture {
                e.insert(ImageNode::new(p).with_color(INK));
            }
        });
    }
}

pub(super) fn spawn(mut commands: Commands, images: Option<ResMut<Assets<Image>>>) {
    survey_controls::spawn_panel(&mut commands);
    let mut images = images;
    let mut pens = Pens {
        images: images.as_deref_mut(),
        arrows: default(),
    };
    commands
        .spawn((
            Sheet,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            GlobalZIndex(30),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            tools(root, &mut pens);
            looks(root, &mut pens);
            root.spawn(paper(Node {
                left: Val::Px(20.),
                top: Val::Px(20.),
                column_gap: Val::Px(6.),
                ..default()
            }))
            .with_children(|p| {
                for k in [Knob::Close, Knob::Undo, Knob::Redo, Knob::Roof, Knob::Turn] {
                    pens.key(p, BuildAction::Do(k), 40.);
                }
            });
        });
    commands
        .spawn((
            Card,
            paper(Node {
                right: Val::Px(22.),
                top: Val::Percent(38.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.),
                ..default()
            }),
            GlobalZIndex(12),
            Visibility::Hidden,
        ))
        .insert(Interaction::None)
        .with_children(|c| {
            c.spawn(write(Says::Site, 15., INK));
            c.spawn(line(10.)).with_children(|row| {
                for (k, item) in ITEMS.into_iter().enumerate() {
                    material(row, item, Says::Brought(k), None);
                }
            });
            c.spawn((
                Node {
                    height: Val::Px(5.),
                    width: Val::Percent(100.),
                    ..default()
                },
                BackgroundColor(KEY),
                BorderRadius::all(Val::Px(3.)),
            ))
            .with_child((
                Bar,
                Node {
                    height: Val::Percent(100.),
                    width: Val::Percent(0.),
                    ..default()
                },
                BackgroundColor(GOOD),
                BorderRadius::all(Val::Px(3.)),
            ));
        });
}

fn material(
    to: &mut ChildSpawnerCommands,
    item: crate::inventory::ItemKind,
    n: Says,
    more: Option<Says>,
) {
    to.spawn(Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        min_width: Val::Px(54.),
        ..default()
    })
    .with_children(|c| {
        c.spawn((Shows { item, pale: false }, square(46.)));
        c.spawn(write(n, 15., INK));
        if let Some(more) = more {
            c.spawn(write(more, 11., PALE));
        }
    });
}

/// Rooms, walls and what is put in them.
fn tools(root: &mut ChildSpawnerCommands, pens: &mut Pens) {
    let groups: [Vec<Tool>; 4] = [
        RoomKind::ALL.map(Tool::Room).to_vec(),
        Tool::HANDS.to_vec(),
        FixtureKind::INTERIOR.map(Tool::Thing).to_vec(),
        FixtureKind::EXTERIOR.map(Tool::Thing).to_vec(),
    ];
    root.spawn(paper(Node {
        left: Val::Px(20.),
        bottom: Val::Px(20.),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.),
        ..default()
    }))
    .with_children(|p| {
        p.spawn(line(12.)).with_children(|l| {
            l.spawn(write(Says::Tool, 17., INK));
            l.spawn(write(Says::Hint, 13., PALE));
        });
        p.spawn(line(12.)).with_children(|all| {
            for (n, group) in groups.into_iter().enumerate() {
                if n > 0 {
                    all.spawn((
                        Node {
                            width: Val::Px(1.5),
                            height: Val::Px(88.),
                            ..default()
                        },
                        BackgroundColor(LINE),
                    ));
                }
                let across = group.len().div_ceil(2);
                all.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.),
                    ..default()
                })
                .with_children(|rows| {
                    for part in group.chunks(across) {
                        rows.spawn(line(5.)).with_children(|r| {
                            for &t in part {
                                pens.key(r, BuildAction::Take(t), 44.);
                            }
                        });
                    }
                });
            }
        });
    });
}

/// Its age and looks, what it takes, and the stakes.
fn looks(root: &mut ChildSpawnerCommands, pens: &mut Pens) {
    root.spawn(paper(Node {
        right: Val::Px(20.),
        top: Val::Px(20.),
        width: Val::Px(290.),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(9.),
        ..default()
    }))
    .with_children(|p| {
        p.spawn(write(Says::Name, 18., INK));
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..line(3.)
        })
        .with_children(|r| {
            r.spawn(write(Says::Level, 14., INK));
            for (action, label) in [
                (FloorAction::Down, "<"),
                (FloorAction::Up, ">"),
                (FloorAction::Add, "+ Baru"),
                (FloorAction::Remove, "Hapus"),
            ] {
                r.spawn((
                    Button,
                    Press(BuildAction::Floor(action)),
                    BackgroundColor(KEY),
                    BorderRadius::all(Val::Px(5.)),
                    Node {
                        padding: UiRect::axes(Val::Px(6.), Val::Px(5.)),
                        ..default()
                    },
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new(label),
                        TextFont {
                            font_size: 13.,
                            ..default()
                        },
                        TextColor(INK),
                    ));
                });
            }
        });
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..line(4.)
        })
        .with_children(|row| {
            use chronicles_build::storeys::StairShape;
            row.spawn((
                Text::new("Tangga"),
                TextFont {
                    font_size: 13.,
                    ..default()
                },
                TextColor(INK),
            ));
            for kind in [StairShape::Straight, StairShape::L, StairShape::U] {
                pens.key(row, BuildAction::Take(Tool::Stair(kind, false)), 30.);
            }
            row.spawn((
                Button,
                Press(BuildAction::Take(Tool::Room(RoomKind::Porch))),
                BackgroundColor(KEY),
                BorderRadius::all(Val::Px(5.)),
                Node {
                    padding: UiRect::axes(Val::Px(9.), Val::Px(5.)),
                    ..default()
                },
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new("Balkon"),
                    TextFont {
                        font_size: 13.,
                        ..default()
                    },
                    TextColor(INK),
                ));
            });
        });
        for dial in [
            Dial::Era,
            Dial::Culture,
            Dial::Roof,
            Dial::Preset,
            Dial::Angle,
        ] {
            p.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                ..line(6.)
            })
            .with_children(|r| {
                pens.key(r, BuildAction::Turn(dial, false), 28.);
                if dial == Dial::Angle {
                    r.spawn((
                        Button,
                        Press(BuildAction::Align),
                        BackgroundColor(KEY),
                        BorderRadius::all(Val::Px(5.)),
                        Node {
                            padding: UiRect::all(Val::Px(5.)),
                            ..default()
                        },
                    ))
                    .with_children(|b| {
                        b.spawn(write(Says::Of(dial), 14., INK));
                    });
                } else {
                    r.spawn(write(Says::Of(dial), 14., INK));
                }
                pens.key(r, BuildAction::Turn(dial, true), 28.);
            });
        }
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..line(6.)
        })
        .with_children(|r| {
            for k in [Knob::New, Knob::Tidy, Knob::Idea, Knob::Clear] {
                pens.key(r, BuildAction::Do(k), 44.);
            }
        });
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..line(4.)
        })
        .with_children(|r| {
            for (k, item) in ITEMS.into_iter().enumerate() {
                material(r, item, Says::Need(k), Some(Says::Have(k)));
            }
        });
        p.spawn(write(Says::Status, 13., GOOD));
        p.spawn((
            Button,
            Press(BuildAction::Do(Knob::Stake)),
            Node {
                height: Val::Px(50.),
                justify_content: JustifyContent::Center,
                ..line(10.)
            },
            BackgroundColor(GO),
            BorderRadius::all(Val::Px(6.)),
        ))
        .with_children(|b| {
            if let Some(i) = pens.images.as_mut() {
                let picture = i.add(symbols::image(symbols::knob(Knob::Stake)));
                b.spawn((square(34.), ImageNode::new(picture).with_color(INK)));
            }
            b.spawn((
                Text::new("Patok"),
                TextFont {
                    font_size: 18.,
                    ..default()
                },
                TextColor(INK),
            ));
        });
    });
}

pub(super) fn interact(
    mut planner: ResMut<Planner>,
    village: Res<Village>,
    control: Res<direct::Control>,
    keys: Query<(&Interaction, &Press), Changed<Interaction>>,
) {
    if !planner.open || planner.board.active {
        return;
    }
    let mut any = false;
    for (interaction, key) in &keys {
        any = true;
        if *interaction == Interaction::Pressed {
            planner.apply_action(key.0, &village, &control);
        }
    }
    if any {
        planner.ui_dirty = true;
    }
}

fn set(text: &mut Mut<Text>, now: String) {
    if text.0 != now {
        text.0 = now;
    }
}

/// What the player carries, sawn boards among the wood.
fn bag(
    session: &SimulationSession,
    player: &market::Player,
    timber: Option<&timber::Timber>,
) -> Load {
    let load = session.0.world().harvest.load(&direct::actor(player.index));
    load.plus(Load {
        wood: timber.map_or(0, |t| t.planks),
        ..Load::default()
    })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn draw(
    mut planner: ResMut<Planner>,
    village: Res<Village>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    timber: Option<Res<timber::Timber>>,
    mut sheet: Query<&mut Visibility, With<Sheet>>,
    mut keys: Query<(&Press, &Interaction, &mut BackgroundColor, &Children)>,
    mut pictures: Query<&mut ImageNode>,
    mut texts: Query<(&Says, &mut Text, &mut TextColor)>,
) {
    if let Ok(mut v) = sheet.single_mut() {
        v.set_if_neq(if planner.open && !planner.board.active {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    if !planner.open || planner.board.active || !planner.ui_dirty {
        return;
    }
    planner.ui_dirty = false;
    for (key, over, mut back, inside) in &mut keys {
        let stake = key.0 == BuildAction::Do(Knob::Stake);
        let held = match key.0 {
            BuildAction::Take(Tool::Stair(kind, _)) => {
                matches!(planner.tool,Tool::Stair(current,_) if kind==current)
            }
            BuildAction::Take(t) => t == planner.tool,
            BuildAction::Do(Knob::Roof) => !planner.roofless,
            _ => false,
        };
        let color = if held {
            HELD
        } else if stake && planner.good {
            GO
        } else if *over != Interaction::None {
            OVER
        } else {
            KEY
        };
        back.set_if_neq(BackgroundColor(color));
        for &e in inside {
            if let Ok(mut p) = pictures.get_mut(e) {
                p.color = if held { DARK } else { INK };
            }
        }
    }
    let bp = &planner.draft;
    let brought = planner
        .editing
        .and_then(|id| village.ledger.buildings.get(&id)?.stock)
        .map_or(Load::default(), |s| s.brought);
    let need = bill(bp).each();
    let have = bag(&session, &player, timber.as_deref())
        .plus(brought)
        .each();
    for (says, mut text, mut color) in &mut texts {
        let (now, ink) = match *says {
            Says::Tool if planner.level > 0 && planner.tool == Tool::Room(RoomKind::Porch) => {
                ("Balkon / teras".into(), INK)
            }
            Says::Tool if matches!(planner.tool, Tool::Stair(..)) => {
                let from = planner.level.min(bp.floors.saturating_sub(2)) + 1;
                (
                    format!("{} · {} → {}", planner.tool.name(), from, from + 1),
                    INK,
                )
            }
            Says::Tool => (planner.tool.name().into(), INK),
            Says::Hint => (planner.tool.hint().into(), PALE),
            Says::Status => (
                planner.status.clone(),
                if planner.good { GOOD } else { BAD },
            ),
            Says::Name => (bp.name.clone(), INK),
            Says::Level => (format!("Lantai {}/{}", planner.level + 1, bp.floors), INK),
            Says::Of(Dial::Angle) => (format!("{}° · Ikuti jalan [F]", bp.bearing.degrees()), INK),
            Says::Of(Dial::Era) => (bp.era.name().get(Lang::Id).into(), INK),
            Says::Of(Dial::Culture) => (culture(bp.culture).name.get(Lang::Id).into(), INK),
            Says::Of(Dial::Roof) => (bp.roof.label_id().into(), INK),
            Says::Of(Dial::Preset) => (planner.preset.label_id().into(), INK),
            Says::Need(k) => (
                need[k].to_string(),
                if have[k] >= need[k] { GOOD } else { INK },
            ),
            Says::Have(k) => (format!("punya {}", have[k]), PALE),
            Says::Site | Says::Brought(_) => continue,
        };
        set(&mut text, now);
        color.set_if_neq(TextColor(ink));
    }
}

/// Beside a staked plan: what it takes and what is there.
#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn card(
    planner: Res<Planner>,
    village: Res<Village>,
    yard: Res<Yard>,
    mut card: Query<&mut Visibility, With<Card>>,
    mut bar: Query<&mut Node, With<Bar>>,
    mut texts: Query<(&Says, &mut Text, &mut TextColor)>,
) {
    let Ok(mut seen) = card.single_mut() else {
        return;
    };
    let site = yard
        .site
        .filter(|_| !planner.open)
        .and_then(|id| village.ledger.buildings.get(&id));
    let stock = site.and_then(|r| Some((r, r.stock?)));
    let Some((site, stock)) = stock else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Visible);
    let (need, there) = (bill(&site.blueprint).each(), stock.brought.each());
    if let Ok(mut b) = bar.single_mut() {
        let wide = Val::Percent((site.progress * 100.).round());
        if b.width != wide {
            b.width = wide;
        }
    }
    for (says, mut text, mut color) in &mut texts {
        let (now, ink) = match *says {
            Says::Site => (site.blueprint.name.clone(), INK),
            Says::Brought(k) => (
                format!("{}/{}", there[k], need[k]),
                if there[k] >= need[k] { GOOD } else { INK },
            ),
            _ => continue,
        };
        set(&mut text, now);
        color.set_if_neq(TextColor(ink));
    }
}
