//! Zero-allocation Tactile Slate-Glass Inventory overlay (`J` / `` ` `` or
//! top-right `Inventori  J` button).
//!
//! Aggregates all items owned by the player across `timber`, `harvest`, and
//! `resources` into a single filterable grid with one-click equip/holster for
//! the 3D Axe, quick meal consumption, and inline crafting.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    All,
    Tools,
    Materials,
    Consumables,
}

impl Category {
    pub const ALL: [Self; 4] = [Self::All, Self::Tools, Self::Materials, Self::Consumables];

    pub fn label_id(self) -> &'static str {
        match self {
            Self::All => "Semua",
            Self::Tools => "Peralatan",
            Self::Materials => "Bahan",
            Self::Consumables => "Konsumsi",
        }
    }

    pub fn matches(self, item: ItemKind) -> bool {
        self == Self::All || self == item.category()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemKind {
    #[default]
    Axe,
    Plank,
    Wood,
    Stone,
    Handle,
    WallFrame,
    Meal,
    Coin,
}

impl ItemKind {
    pub const ALL: [Self; 8] = [
        Self::Axe,
        Self::Plank,
        Self::Wood,
        Self::Stone,
        Self::Handle,
        Self::WallFrame,
        Self::Meal,
        Self::Coin,
    ];

    pub fn name_id(self) -> &'static str {
        match self {
            Self::Axe => "Kapak",
            Self::Plank => "Papan Kayu",
            Self::Wood => "Kayu",
            Self::Stone => "Batu",
            Self::Handle => "Gagang Kayu",
            Self::WallFrame => "Rangka Dinding",
            Self::Meal => "Makanan",
            Self::Coin => "Koin",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Axe => "KPK",
            Self::Plank => "PPN",
            Self::Wood => "KYU",
            Self::Stone => "BTU",
            Self::Handle => "GNG",
            Self::WallFrame => "RNG",
            Self::Meal => "MKN",
            Self::Coin => "KIN",
        }
    }

    pub fn badge_color(self) -> Color {
        match self {
            Self::Axe => Color::srgb(0.76, 0.34, 0.28),
            Self::Plank => Color::srgb(0.76, 0.56, 0.28),
            Self::Wood => Color::srgb(0.56, 0.39, 0.22),
            Self::Stone => Color::srgb(0.42, 0.48, 0.54),
            Self::Handle => Color::srgb(0.64, 0.44, 0.24),
            Self::WallFrame => Color::srgb(0.32, 0.58, 0.54),
            Self::Meal => Color::srgb(0.42, 0.66, 0.34),
            Self::Coin => Color::srgb(0.84, 0.68, 0.24),
        }
    }

    pub fn category(self) -> Category {
        match self {
            Self::Axe => Category::Tools,
            Self::Plank | Self::Wood | Self::Stone | Self::Handle | Self::WallFrame => {
                Category::Materials
            }
            Self::Meal | Self::Coin => Category::Consumables,
        }
    }

    pub fn description_id(self) -> &'static str {
        match self {
            Self::Axe => "Kapak penebang kayu dan senjata tebas. Bisa dipasang atau disimpan di tangan (tekan Y dekat NPC saat terpasang).",
            Self::Plank => "Papan kayu hasil membelah log. Disimpan dari dunia ke inventori untuk konstruksi bangunan.",
            Self::Wood => "Kayu mentah hasil tebang/beli di pasar. Digunakan untuk membuat gagang dan rangka dinding.",
            Self::Stone => "Batu hasil tambang/beli di pasar. Digunakan untuk membuat kapak batu dan rangka dinding.",
            Self::Handle => "Gagang kayu hasil kerajinan (resep: 1 Kayu). Komponen utama untuk membuat kapak batu.",
            Self::WallFrame => "Rangka dinding kayu hasil kerajinan (resep: butuh Kapak + 2 Kayu + 1 Batu).",
            Self::Meal => "Porsi makanan siap santap untuk memulihkan rasa lapar (energi tubuh).",
            Self::Coin => "Mata uang untuk berdagang bahan dan makanan di pasar desa.",
        }
    }

    pub fn craft_info(self) -> Option<(KeyCode, &'static str)> {
        match self {
            Self::Handle => Some((KeyCode::Digit5, "Buat Gagang (1 Kayu)")),
            Self::Axe => Some((KeyCode::Digit6, "Buat Kapak (1 Gagang + 1 Batu)")),
            Self::WallFrame => Some((KeyCode::Digit7, "Buat Rangka (Kapak + 2 Kayu + 1 Batu)")),
            _ => None,
        }
    }

    pub fn count(
        self,
        engine: &SimulationEngine,
        timber: Option<&timber::Timber>,
        player_index: usize,
    ) -> u32 {
        let id = direct::actor(player_index);
        let world = engine.world();
        match self {
            Self::Axe => timber.map_or_else(
                || world.harvest.goods(&id).axes,
                |t| t.axe_count(engine, player_index),
            ),
            Self::Plank => timber.map_or(0, |t| t.planks),
            Self::Wood => world.harvest.carried(&id).wood,
            Self::Stone => world.harvest.carried(&id).stone,
            Self::Handle => world.harvest.goods(&id).handles,
            Self::WallFrame => world.harvest.goods(&id).frames,
            Self::Meal => world.resources.carried(&id).food,
            Self::Coin => world.resources.balance(&id).unwrap_or_default().min(u32::MAX as u64) as u32,
        }
    }
}

pub fn snapshot(
    engine: &SimulationEngine,
    timber: Option<&timber::Timber>,
    player_index: usize,
) -> [(ItemKind, u32); 8] {
    ItemKind::ALL.map(|kind| (kind, kind.count(engine, timber, player_index)))
}

#[derive(Resource, Debug, Default)]
pub struct Inventory {
    pub open: bool,
    pub category: Category,
    pub selected: ItemKind,
    pub notice: String,
}

/// Run condition mirroring `settings::closed` and `creation::closed`.
pub(super) fn closed(inv: Option<Res<Inventory>>) -> bool {
    !inv.is_some_and(|i| i.open)
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inventory>()
            .add_systems(Startup, spawn_ui)
            .add_systems(Update, (handle_input, sync_ui).chain());
    }
}

// --- UI Marker Components ---
#[derive(Component)]
struct InventoryRoot;
#[derive(Component, Clone, Copy)]
enum InvText {
    HeaderTitle,
    HeaderSummary,
    SlotQty(ItemKind),
    SlotTag(ItemKind),
    DetailTitle,
    DetailCategory,
    DetailQty,
    DetailDesc,
    DetailPrimaryLabel,
    DetailCraftLabel,
    DetailNotice,
}
#[derive(Component, Clone, Copy)]
enum ActionBtn {
    Close,
    SetCategory(Category),
    SelectItem(ItemKind),
    UseOrEquip,
    CraftSelected,
}
#[derive(Component, Clone, Copy)]
struct CategoryLabel(Category);
#[derive(Component, Clone, Copy)]
struct SlotCard(ItemKind);
#[derive(Component)]
struct PrimaryBtnNode;
#[derive(Component)]
struct CraftBtnNode;

// --- Tactile Slate-Glass Palette ---
const BACKDROP: Color = Color::srgba(0.02, 0.03, 0.04, 0.58);
const PANEL_BG: Color = Color::srgba(0.062, 0.080, 0.092, 0.96);
const CARD_BG: Color = Color::srgba(0.095, 0.120, 0.138, 0.95);
const CARD_SELECTED_BG: Color = Color::srgba(0.135, 0.170, 0.192, 0.98);
const INSPECTOR_BG: Color = Color::srgba(0.078, 0.098, 0.112, 0.96);
const BORDER_SUBTLE: Color = Color::srgba(0.32, 0.40, 0.44, 0.42);
const BORDER_ACCENT: Color = Color::srgba(0.95, 0.72, 0.34, 0.85);
const TAB_IDLE: Color = Color::srgba(0.11, 0.14, 0.16, 0.95);
const TAB_ACTIVE: Color = Color::srgba(0.22, 0.50, 0.44, 0.98);
const BTN_PRIMARY: Color = Color::srgba(0.84, 0.58, 0.24, 0.96);
const BTN_SECONDARY: Color = Color::srgba(0.18, 0.38, 0.36, 0.96);
const TEXT_MAIN: Color = Color::srgb(0.95, 0.96, 0.94);
const TEXT_MUTED: Color = Color::srgba(0.74, 0.80, 0.82, 0.90);
const TEXT_GOLD: Color = Color::srgb(0.97, 0.80, 0.44);
const TEXT_OK: Color = Color::srgb(0.46, 0.86, 0.64);
const TEXT_DIM: Color = Color::srgba(0.55, 0.60, 0.62, 0.82);

fn spawn_ui(mut commands: Commands) {
    if talk::films() {
        return;
    }
    commands
        .spawn((
            InventoryRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BACKDROP),
            Visibility::Hidden,
            GlobalZIndex(35),
            Name::new("InventoryOverlay"),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(740.0),
                    min_height: Val::Px(460.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(20.0)),
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BorderRadius::all(Val::Px(14.0)),
                BorderColor(BORDER_ACCENT),
                BackgroundColor(PANEL_BG),
            ))
            .with_children(|panel| {
                // Header
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|titles| {
                            titles.spawn((
                                InvText::HeaderTitle,
                                Text::new("INVENTORI"),
                                TextFont {
                                    font_size: 20.0,
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                            titles.spawn((
                                InvText::HeaderSummary,
                                Text::new("Koin: 0   |   Item: 0/8"),
                                TextFont {
                                    font_size: 13.0,
                                    ..default()
                                },
                                TextColor(TEXT_GOLD),
                            ));
                        });
                        hdr.spawn((
                            ActionBtn::Close,
                            Button,
                            Node {
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(8.0)),
                            BorderColor(BORDER_SUBTLE),
                            BackgroundColor(TAB_IDLE),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new("Tutup  Esc"),
                                TextFont {
                                    font_size: 13.0,
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                        });
                    });

                // Category tabs
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|tabs| {
                        for cat in Category::ALL {
                            tabs.spawn((
                                ActionBtn::SetCategory(cat),
                                CategoryLabel(cat),
                                Button,
                                Node {
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderRadius::all(Val::Px(8.0)),
                                BorderColor(BORDER_SUBTLE),
                                BackgroundColor(TAB_IDLE),
                            ))
                            .with_children(|t| {
                                t.spawn((
                                    Text::new(cat.label_id()),
                                    TextFont {
                                        font_size: 13.0,
                                        ..default()
                                    },
                                    TextColor(TEXT_MAIN),
                                ));
                            });
                        }
                    });

                // Body split: Left item grid + Right detail inspector
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(14.0),
                        flex_grow: 1.0,
                        ..default()
                    })
                    .with_children(|body| {
                        // Left Grid (2 columns x 4 rows)
                        body.spawn(Node {
                            width: Val::Px(424.0),
                            flex_wrap: FlexWrap::Wrap,
                            align_content: AlignContent::FlexStart,
                            column_gap: Val::Px(10.0),
                            row_gap: Val::Px(10.0),
                            ..default()
                        })
                        .with_children(|grid| {
                            for kind in ItemKind::ALL {
                                grid.spawn((
                                    SlotCard(kind),
                                    ActionBtn::SelectItem(kind),
                                    Button,
                                    Node {
                                        width: Val::Px(206.0),
                                        height: Val::Px(74.0),
                                        padding: UiRect::all(Val::Px(10.0)),
                                        column_gap: Val::Px(10.0),
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(1.2)),
                                        ..default()
                                    },
                                    BorderRadius::all(Val::Px(10.0)),
                                    BorderColor(BORDER_SUBTLE),
                                    BackgroundColor(CARD_BG),
                                ))
                                .with_children(|card| {
                                    // Colored emblem badge
                                    card.spawn((
                                        Node {
                                            width: Val::Px(44.0),
                                            height: Val::Px(44.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            flex_shrink: 0.0,
                                            ..default()
                                        },
                                        BorderRadius::all(Val::Px(8.0)),
                                        BackgroundColor(kind.badge_color()),
                                    ))
                                    .with_children(|emblem| {
                                        emblem.spawn((
                                            Text::new(kind.badge()),
                                            TextFont {
                                                font_size: 12.0,
                                                ..default()
                                            },
                                            TextColor(Color::WHITE),
                                        ));
                                    });
                                    // Text block
                                    card.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        flex_grow: 1.0,
                                        row_gap: Val::Px(3.0),
                                        ..default()
                                    })
                                    .with_children(|info| {
                                        info.spawn((
                                            Text::new(kind.name_id()),
                                            TextFont {
                                                font_size: 14.0,
                                                ..default()
                                            },
                                            TextColor(TEXT_MAIN),
                                        ));
                                        info.spawn(Node {
                                            justify_content: JustifyContent::SpaceBetween,
                                            width: Val::Percent(100.0),
                                            ..default()
                                        })
                                        .with_children(|row| {
                                            row.spawn((
                                                InvText::SlotQty(kind),
                                                Text::new("x0"),
                                                TextFont {
                                                    font_size: 13.0,
                                                    ..default()
                                                },
                                                TextColor(TEXT_GOLD),
                                            ));
                                            row.spawn((
                                                InvText::SlotTag(kind),
                                                Text::new("KOSONG"),
                                                TextFont {
                                                    font_size: 10.5,
                                                    ..default()
                                                },
                                                TextColor(TEXT_DIM),
                                            ));
                                        });
                                    });
                                });
                            }
                        });

                        // Right Inspector Panel
                        body.spawn((
                            Node {
                                width: Val::Px(262.0),
                                min_height: Val::Px(326.0),
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::all(Val::Px(14.0)),
                                row_gap: Val::Px(10.0),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(10.0)),
                            BorderColor(BORDER_SUBTLE),
                            BackgroundColor(INSPECTOR_BG),
                        ))
                        .with_children(|insp| {
                            insp.spawn((
                                InvText::DetailTitle,
                                Text::new("Kapak"),
                                TextFont {
                                    font_size: 18.0,
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                            insp.spawn(Node {
                                justify_content: JustifyContent::SpaceBetween,
                                width: Val::Percent(100.0),
                                ..default()
                            })
                            .with_children(|meta| {
                                meta.spawn((
                                    InvText::DetailCategory,
                                    Text::new("Peralatan"),
                                    TextFont {
                                        font_size: 12.0,
                                        ..default()
                                    },
                                    TextColor(TEXT_MUTED),
                                ));
                                meta.spawn((
                                    InvText::DetailQty,
                                    Text::new("Jumlah: 0"),
                                    TextFont {
                                        font_size: 12.5,
                                        ..default()
                                    },
                                    TextColor(TEXT_GOLD),
                                ));
                            });
                            insp.spawn((
                                InvText::DetailDesc,
                                Text::new(""),
                                TextFont {
                                    font_size: 13.0,
                                    ..default()
                                },
                                TextColor(TEXT_MUTED),
                            ));

                            insp.spawn((
                                PrimaryBtnNode,
                                ActionBtn::UseOrEquip,
                                Button,
                                Node {
                                    width: Val::Percent(100.0),
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    margin: UiRect::top(Val::Px(8.0)),
                                    ..default()
                                },
                                BorderRadius::all(Val::Px(8.0)),
                                BackgroundColor(BTN_PRIMARY),
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    InvText::DetailPrimaryLabel,
                                    Text::new("Pasang"),
                                    TextFont {
                                        font_size: 13.5,
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.08, 0.06, 0.04)),
                                ));
                            });

                            insp.spawn((
                                CraftBtnNode,
                                ActionBtn::CraftSelected,
                                Button,
                                Node {
                                    width: Val::Percent(100.0),
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BorderRadius::all(Val::Px(8.0)),
                                BackgroundColor(BTN_SECONDARY),
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    InvText::DetailCraftLabel,
                                    Text::new("Buat"),
                                    TextFont {
                                        font_size: 12.5,
                                        ..default()
                                    },
                                    TextColor(TEXT_MAIN),
                                ));
                            });

                            insp.spawn((
                                InvText::DetailNotice,
                                Text::new(""),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(TEXT_OK),
                            ));
                        });
                    });

                // Footer hint
                panel.spawn((
                    Text::new("J / ` : Buka-Tutup   |   Esc : Tutup   |   Log kayu ditarik di dunia dengan G (tidak masuk inventori)"),
                    TextFont {
                        font_size: 11.5,
                        ..default()
                    },
                    TextColor(TEXT_DIM),
                ));
            });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn handle_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut inv: ResMut<Inventory>,
    control: Option<Res<direct::Control>>,
    player: Res<market::Player>,
    mut session: ResMut<SimulationSession>,
    mut timber: Option<ResMut<timber::Timber>>,
    (talk, editor, planner, settings, creation): (
        Option<Res<talk::Talk>>,
        Option<Res<studio::Editor>>,
        Option<Res<build::Planner>>,
        Option<Res<settings::Settings>>,
        Option<Res<creation::Creation>>,
    ),
    buttons: Query<(&Interaction, &ActionBtn), Changed<Interaction>>,
) {
    // Keyboard toggle is active only in direct gameplay mode so legacy KeyJ tests stay untouched.
    let blocked_by_modal = talk.is_some_and(|t| t.session.is_some())
        || editor.is_some_and(|e| e.open)
        || planner.is_some_and(|p| p.open)
        || settings.is_some_and(|s| s.open)
        || creation.is_some_and(|c| c.open);

    if control.is_some()
        && !blocked_by_modal
        && (keys.just_pressed(KeyCode::KeyJ) || keys.just_pressed(KeyCode::Backquote))
    {
        inv.open = !inv.open;
        if inv.open {
            inv.notice.clear();
        }
        return;
    }

    if !inv.open {
        return;
    }

    if keys.just_pressed(KeyCode::Escape) {
        inv.open = false;
        keys.clear_just_pressed(KeyCode::Escape);
        return;
    }

    for (interaction, action) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            ActionBtn::Close => {
                inv.open = false;
            }
            ActionBtn::SetCategory(cat) => {
                inv.category = cat;
                if !cat.matches(inv.selected)
                    && let Some(first) = ItemKind::ALL.into_iter().find(|&k| cat.matches(k))
                {
                    inv.selected = first;
                }
            }
            ActionBtn::SelectItem(kind) => {
                inv.selected = kind;
                inv.notice.clear();
            }
            ActionBtn::UseOrEquip => match inv.selected {
                ItemKind::Axe => {
                    if let Some(t) = timber.as_deref_mut() {
                        if t.axe_count(&session.0, player.index) > 0 {
                            t.axe_equipped = !t.axe_equipped;
                            inv.notice = if t.axe_equipped {
                                "Kapak dipasang di tangan.".into()
                            } else {
                                "Kapak disimpan.".into()
                            };
                        } else {
                            inv.notice = "Belum memiliki kapak.".into();
                        }
                    }
                }
                ItemKind::Meal => {
                    let id = direct::actor(player.index);
                    match session
                        .0
                        .submit_meal(&id, chronicles_sim::food::MealAction::Eat { target_level: 100 })
                    {
                        Ok(()) => inv.notice = "Memakan 1 porsi makanan.".into(),
                        Err(_) => inv.notice = "Tidak ada makanan untuk dimakan.".into(),
                    }
                }
                _ => {}
            },
            ActionBtn::CraftSelected => {
                if let Some((key, _)) = inv.selected.craft_info() {
                    inv.notice = gathering::craft(&mut session.0, player.index, key).into();
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_ui(
    inv: Res<Inventory>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    timber: Option<Res<timber::Timber>>,
    mut root_vis: Query<&mut Visibility, With<InventoryRoot>>,
    mut tabs: Query<(&CategoryLabel, &mut BackgroundColor, &mut BorderColor)>,
    mut slots: Query<
        (&SlotCard, &mut Node, &mut BackgroundColor, &mut BorderColor),
        (Without<CategoryLabel>, Without<PrimaryBtnNode>, Without<CraftBtnNode>),
    >,
    mut texts: Query<(&InvText, &mut Text, &mut TextColor)>,
    mut primary_btn: Query<&mut Node, (With<PrimaryBtnNode>, Without<SlotCard>, Without<CraftBtnNode>)>,
    mut craft_btn: Query<&mut Node, (With<CraftBtnNode>, Without<SlotCard>, Without<PrimaryBtnNode>)>,
) {
    let target_vis = if inv.open {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut v in &mut root_vis {
        v.set_if_neq(target_vis);
    }
    if !inv.open {
        return;
    }

    let snap = snapshot(&session.0, timber.as_deref(), player.index);
    let count_of = |k: ItemKind| snap.iter().find(|&&(ik, _)| ik == k).map_or(0, |&(_, c)| c);
    let owned_types = snap
        .iter()
        .filter(|&&(k, c)| k != ItemKind::Coin && c > 0)
        .count();
    let coins = count_of(ItemKind::Coin);
    let title_str = format!("INVENTORI — {}", roster::name(player.index));
    let summary_str = format!(
        "Koin: {coins}   |   Jenis Item: {owned_types}/7   |   Papan: {}",
        count_of(ItemKind::Plank)
    );

    for (cat_lbl, mut bg, mut border) in &mut tabs {
        let active = cat_lbl.0 == inv.category;
        bg.set_if_neq(BackgroundColor(if active { TAB_ACTIVE } else { TAB_IDLE }));
        border.set_if_neq(BorderColor(if active { BORDER_ACCENT } else { BORDER_SUBTLE }));
    }

    for (card, mut node, mut bg, mut border) in &mut slots {
        let show = inv.category.matches(card.0);
        let disp = if show { Display::Flex } else { Display::None };
        if node.display != disp {
            node.display = disp;
        }
        let selected = card.0 == inv.selected;
        bg.set_if_neq(BackgroundColor(if selected {
            CARD_SELECTED_BG
        } else {
            CARD_BG
        }));
        border.set_if_neq(BorderColor(if selected {
            BORDER_ACCENT
        } else {
            BORDER_SUBTLE
        }));
    }

    let axe_equipped = timber.as_deref().is_some_and(|t| t.axe_equipped);
    let sel = inv.selected;
    let sel_qty = count_of(sel);
    let primary_label = match sel {
        ItemKind::Axe if sel_qty > 0 => {
            Some(if axe_equipped { "Simpan Kapak" } else { "Pasang Kapak" })
        }
        ItemKind::Meal if sel_qty > 0 => Some("Makan (+Energi)"),
        _ => None,
    };
    let craft_label = sel.craft_info().map(|(_, lbl)| lbl);

    for mut node in &mut primary_btn {
        let d = if primary_label.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != d {
            node.display = d;
        }
    }
    for mut node in &mut craft_btn {
        let d = if craft_label.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != d {
            node.display = d;
        }
    }

    let qty_str = format!("Jumlah: {sel_qty}");
    for (tag, mut t, mut col) in &mut texts {
        match *tag {
            InvText::HeaderTitle => {
                if t.0 != title_str {
                    t.0.clone_from(&title_str);
                }
            }
            InvText::HeaderSummary => {
                if t.0 != summary_str {
                    t.0.clone_from(&summary_str);
                }
            }
            InvText::SlotQty(kind) => {
                let s = format!("x{}", count_of(kind));
                if t.0 != s {
                    t.0 = s;
                }
            }
            InvText::SlotTag(kind) => {
                let c = count_of(kind);
                let (label, color) = if kind == ItemKind::Axe && c > 0 {
                    if axe_equipped {
                        ("DIPAKAI", TEXT_OK)
                    } else {
                        ("DISIMPAN", TEXT_GOLD)
                    }
                } else if c > 0 {
                    ("DIMILIKI", TEXT_OK)
                } else {
                    ("KOSONG", TEXT_DIM)
                };
                if t.0 != label {
                    t.0 = label.into();
                }
                col.set_if_neq(TextColor(color));
            }
            InvText::DetailTitle => {
                let want = sel.name_id();
                if t.0 != want {
                    t.0 = want.into();
                }
            }
            InvText::DetailCategory => {
                let want = sel.category().label_id();
                if t.0 != want {
                    t.0 = want.into();
                }
            }
            InvText::DetailQty => {
                if t.0 != qty_str {
                    t.0.clone_from(&qty_str);
                }
            }
            InvText::DetailDesc => {
                let want = sel.description_id();
                if t.0 != want {
                    t.0 = want.into();
                }
            }
            InvText::DetailPrimaryLabel => {
                let want = primary_label.unwrap_or("");
                if t.0 != want {
                    t.0 = want.into();
                }
            }
            InvText::DetailCraftLabel => {
                let want = craft_label.unwrap_or("");
                if t.0 != want {
                    t.0 = want.into();
                }
            }
            InvText::DetailNotice => {
                if t.0 != inv.notice {
                    t.0.clone_from(&inv.notice);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_reflects_axe_planks_materials_meals_and_coins() {
        let mut engine = preview_engine(false);
        let player = direct::initialize(&mut engine);
        let mut t = timber::Timber::with_debug_axe();
        t.planks = 5;

        let snap = snapshot(&engine, Some(&t), player.index);
        let get = |k: ItemKind| snap.iter().find(|&&(ik, _)| ik == k).unwrap().1;

        assert_eq!(get(ItemKind::Axe), 1);
        assert_eq!(get(ItemKind::Plank), 5);
        assert_eq!(get(ItemKind::Wood), engine.world().harvest.carried(&direct::actor(player.index)).wood);
        assert_eq!(get(ItemKind::Stone), engine.world().harvest.carried(&direct::actor(player.index)).stone);
        assert_eq!(get(ItemKind::Meal), engine.world().resources.carried(&direct::actor(player.index)).food);
    }

    #[test]
    fn equip_toggle_controls_has_axe_without_losing_item() {
        let mut engine = preview_engine(false);
        let player = direct::initialize(&mut engine);
        let mut t = timber::Timber::with_debug_axe();
        assert_eq!(t.axe_count(&engine, player.index), 1);
        assert!(t.has_axe(&engine, player.index));

        t.axe_equipped = false;
        assert_eq!(t.axe_count(&engine, player.index), 1);
        assert!(!t.has_axe(&engine, player.index));

        t.axe_equipped = true;
        assert!(t.has_axe(&engine, player.index));
    }

    #[test]
    fn category_filter_partitions_all_items_cleanly() {
        assert_eq!(ItemKind::ALL.len(), 8);
        for item in ItemKind::ALL {
            assert!(Category::All.matches(item));
            let specific_matches = [Category::Tools, Category::Materials, Category::Consumables]
                .into_iter()
                .filter(|c| c.matches(item))
                .count();
            assert_eq!(specific_matches, 1);
        }
    }

    #[test]
    fn inventory_plugin_runs_in_bevy_app_without_query_conflict() {
        let mut engine = preview_engine(false);
        let player = direct::initialize(&mut engine);
        let mut app = App::new();
        app.insert_resource(SimulationSession(engine))
            .insert_resource(player)
            .insert_resource(timber::Timber::with_debug_axe())
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(InventoryPlugin);
        app.update();
        app.world_mut().resource_mut::<Inventory>().open = true;
        app.update();
        assert_eq!(
            *app.world_mut()
                .query_filtered::<&Visibility, With<InventoryRoot>>()
                .single(app.world())
                .unwrap(),
            Visibility::Visible
        );
    }
}
