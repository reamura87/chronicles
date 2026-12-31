//! What the player carries, as pictures, and what can be made of it (`J` /
//! `` ` `` or the `Inventori  J` button).
//!
//! Everything owned across `timber`, `harvest` and `resources` lies on one
//! sheet: tiles above, recipes below, and the thing picked out at the side.
//! How it all looks is up to [`skin`].
use chronicles_core::farm::Crop;
use chronicles_core::harvest::minerals::Mineral;
use chronicles_mind::era::Age;
use skin::{Drawn, Ink, Shows, Sign, Spring, Tone};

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

    pub fn matches(self, item: ItemKind) -> bool {
        self == Self::All || self == item.category()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ItemKind {
    #[default]
    Axe,
    Pick,
    Sword,
    Plank,
    Wood,
    Stone,
    Ore(Mineral),
    Handle,
    WallFrame,
    Meal,
    Bandage,
    Coin,
    Branch,
    Fibre,
    Clay,
    Head,
    Cord,
    Fruit,
    /// Seed for the fields.
    Seed(chronicles_core::farm::Crop),
    /// Something to wear or to fight with, that is kept in [`gear`].
    Gear(item_art::Look),
}

impl ItemKind {
    /// Everything there is, in either way of playing.
    pub const EVERY: [Self; 27] = [
        Self::Ore(Mineral::Iron),
        Self::Ore(Mineral::Copper),
        Self::Ore(Mineral::Gold),
        Self::Ore(Mineral::Silver),
        Self::Ore(Mineral::Coal),
        Self::Ore(Mineral::Quartz),
        Self::Axe,
        Self::Pick,
        Self::Sword,
        Self::Handle,
        Self::Head,
        Self::Branch,
        Self::Wood,
        Self::Plank,
        Self::Stone,
        Self::Clay,
        Self::Fibre,
        Self::Cord,
        Self::WallFrame,
        Self::Meal,
        Self::Bandage,
        Self::Fruit,
        Self::Coin,
        Self::Seed(Crop::Grain),
        Self::Seed(Crop::Cabbage),
        Self::Seed(Crop::Flax),
        Self::Seed(Crop::Beans),
    ];

    pub const ALL: [Self; 23] = [
        Self::Axe,
        Self::Pick,
        Self::Sword,
        Self::Plank,
        Self::Wood,
        Self::Stone,
        Self::Clay,
        Self::Fibre,
        Self::Handle,
        Self::WallFrame,
        Self::Meal,
        Self::Bandage,
        Self::Coin,
        Self::Ore(Mineral::Iron),
        Self::Ore(Mineral::Copper),
        Self::Ore(Mineral::Gold),
        Self::Ore(Mineral::Silver),
        Self::Ore(Mineral::Coal),
        Self::Ore(Mineral::Quartz),
        Self::Seed(Crop::Grain),
        Self::Seed(Crop::Cabbage),
        Self::Seed(Crop::Flax),
        Self::Seed(Crop::Beans),
    ];

    fn items() -> &'static [Self] {
        if terrain::solo() {
            &[
                Self::Axe,
                Self::Pick,
                Self::Branch,
                Self::Stone,
                Self::Fibre,
                Self::Head,
                Self::Cord,
                Self::Fruit,
                Self::Plank,
                Self::Ore(Mineral::Iron),
                Self::Ore(Mineral::Copper),
                Self::Ore(Mineral::Gold),
                Self::Ore(Mineral::Silver),
                Self::Ore(Mineral::Coal),
                Self::Ore(Mineral::Quartz),
            ]
        } else {
            &Self::ALL
        }
    }

    pub fn name_id(self) -> &'static str {
        match self {
            Self::Axe if terrain::solo() => "Kapak batu",
            Self::Branch => "Dahan bercabang",
            Self::Fibre => "Serat tumbuhan",
            Self::Clay => "Lempung",
            Self::Head => "Mata batu",
            Self::Cord => "Tali pilin",
            Self::Fruit => "Buah liar",
            Self::Gear(_) => "Perlengkapan",
            Self::Seed(Crop::Grain) => "Benih Gandum",
            Self::Seed(Crop::Cabbage) => "Benih Kubis",
            Self::Seed(Crop::Flax) => "Benih Rami",
            Self::Seed(Crop::Beans) => "Benih Kacang",
            Self::Axe => "Kapak",
            Self::Pick => "Beliung",
            Self::Sword => "Pedang",
            Self::Plank => "Papan Kayu",
            Self::Wood => "Kayu",
            Self::Stone => "Batu",
            Self::Ore(m) => cave::name(m),
            Self::Handle => "Gagang Kayu",
            Self::WallFrame => "Rangka Dinding",
            Self::Meal => "Makanan",
            Self::Bandage => "Perban",
            Self::Coin => match skin::age() {
                Age::Stone => "Kerang Tukar",
                Age::Classical => "Koin Perak",
                Age::Medieval => "Keping Perak",
            },
        }
    }

    pub fn category(self) -> Category {
        match self {
            Self::Axe | Self::Pick | Self::Sword | Self::Gear(_) => Category::Tools,
            Self::Seed(_)
            | Self::Fibre
            | Self::Clay
            | Self::Head
            | Self::Cord
            | Self::Branch
            | Self::Plank
            | Self::Wood
            | Self::Ore(_)
            | Self::Stone
            | Self::Handle
            | Self::WallFrame => Category::Materials,
            Self::Fruit | Self::Meal | Self::Bandage | Self::Coin => Category::Consumables,
        }
    }

    pub fn description_id(self) -> &'static str {
        match self {
            Self::Axe if terrain::solo() => "Klik kiri di dekat pohon.",
            Self::Axe => "Klik kiri di dekat pohon. Y untuk menebas.",
            Self::Pick => "Klik kiri di dekat batu atau urat mineral di gua.",
            Self::Sword => "Tombol 1 untuk menghunus. Klik kiri menebas, klik kanan menusuk, F menangkis.",
            Self::Ore(Mineral::Copper) => "Urat hijau kebiruan. Sering ditemukan di batuan daerah kering.",
            Self::Ore(Mineral::Iron) => "Bijih merah karat yang umum di lorong dangkal. Untuk pedang.",
            Self::Ore(Mineral::Silver) => "Kilap putih keperakan. Cari di lapisan dalam pegunungan.",
            Self::Ore(Mineral::Gold) => "Butiran kuning dalam urat batu. Cari di bawah 24 meter.",
            Self::Ore(Mineral::Coal) => "Batu hitam berlapis. Lebih umum di bawah hutan beriklim sedang.",
            Self::Ore(Mineral::Quartz) => "Kristal bersisi enam. Banyak tumbuh di celah batuan pegunungan.",
            Self::Gear(_) => "Tekan U untuk memakai.",
            Self::Branch => "Untuk gagang.",
            Self::Seed(Crop::Grain) => "Shift+K untuk mengeluarkan cangkul. Panen terbanyak, tetapi menguras tanah.",
            Self::Seed(Crop::Cabbage) => "Shift+K untuk mengeluarkan cangkul. Paling cepat dipanen.",
            Self::Seed(Crop::Flax) => "Shift+K untuk mengeluarkan cangkul. Menghasilkan serat.",
            Self::Seed(Crop::Beans) => "Shift+K untuk mengeluarkan cangkul. Menyuburkan tanah.",
            Self::Fibre if terrain::solo() => "Dipilin menjadi tali.",
            Self::Fibre => "Untuk atap dan pengikat. Tumbuh di padang rumput.",
            Self::Clay => "Untuk dinding dan genting. Ada di tepi air.",
            Self::Head => "Untuk kapak batu.",
            Self::Cord => "Pengikat gagang kapak.",
            Self::Plank => "Untuk membangun.",
            Self::Wood => "Dari pohon atau pasar.",
            Self::Stone => "Dari batu besar atau tepi sungai.",
            Self::Handle => "Untuk kapak, beliung dan pedang.",
            Self::WallFrame => "Untuk mendirikan dinding.",
            Self::Fruit | Self::Meal => "Mengurangi rasa lapar.",
            Self::Bandage => "Menutup satu luka, agar bersih dan lebih cepat sembuh.",
            Self::Coin => "Alat tukar di pasar.",
        }
    }

    pub fn count(
        self,
        engine: &SimulationEngine,
        timber: Option<&timber::Timber>,
        player_index: usize,
    ) -> u32 {
        let id = direct::actor(player_index);
        let kit = timber.and_then(|t| t.night.as_ref()).map(|n| &n.kit);
        let world = engine.world();
        match self {
            Self::Seed(crop) => world.farm.seeds(&id, crop),
            Self::Axe => timber.map_or_else(
                || world.harvest.goods(&id).axes,
                |t| t.axe_count(engine, player_index),
            ),
            Self::Pick => timber.map_or_else(
                || world.harvest.goods(&id).picks,
                |t| t.pick_count(engine, player_index),
            ),
            Self::Sword => world.harvest.goods(&id).swords,
            Self::Gear(_) => 0,
            Self::Branch => kit.map_or(0, |k| k.branch),
            Self::Ore(m) => world.harvest.mineral_count(&id, m),
            Self::Fibre => kit.map_or_else(|| world.harvest.load(&id).fibre, |k| k.fibre),
            Self::Clay => world.harvest.load(&id).clay,
            Self::Head => kit.map_or(0, |k| k.head as u32),
            Self::Cord => kit.map_or(0, |k| k.cord as u32),
            Self::Fruit => kit.map_or(0, |k| k.fruit),
            Self::Stone if kit.is_some() => kit.unwrap().stone,
            Self::Plank => timber.map_or(0, |t| t.planks),
            Self::Wood => world.harvest.carried(&id).wood,
            Self::Stone => world.harvest.carried(&id).stone,
            Self::Handle => world.harvest.goods(&id).handles,
            Self::WallFrame => world.harvest.goods(&id).frames,
            Self::Meal => world.resources.carried(&id).food,
            Self::Bandage => world.harvest.goods(&id).bandages,
            Self::Coin => world
                .resources
                .balance(&id)
                .unwrap_or_default()
                .min(u32::MAX as u64) as u32,
        }
    }
}

#[cfg(test)]
fn snapshot(
    engine: &SimulationEngine,
    timber: Option<&timber::Timber>,
    player_index: usize,
) -> Vec<(ItemKind, u32)> {
    ItemKind::items()
        .iter()
        .map(|&kind| (kind, kind.count(engine, timber, player_index)))
        .collect()
}

/// Whether a card is only for the age of stone, or only for those after it.
#[derive(Component)]
struct OfAge(Option<bool>);

/// One thing that can be made, the key for it, and what goes into it.
pub struct Recipe {
    pub makes: ItemKind,
    pub key: KeyCode,
    pub needs: &'static [(ItemKind, u32)],
}

const FLINT_SWORD: Recipe = Recipe {
    makes: ItemKind::Sword,
    key: KeyCode::Digit3,
    needs: &[(ItemKind::Handle, 1), (ItemKind::Stone, 2)],
};
const IRON_SWORD: Recipe = Recipe {
    makes: ItemKind::Sword,
    key: KeyCode::Digit3,
    needs: &[
        (ItemKind::Handle, 1),
        (ItemKind::Stone, 1),
        (ItemKind::Ore(Mineral::Iron), 2),
    ],
};
/// A sword is another thing before there is iron.
static VILLAGE: [[Recipe; 6]; 2] = [village(FLINT_SWORD), village(IRON_SWORD)];

const fn village(sword: Recipe) -> [Recipe; 6] {
    [
    Recipe {
        makes: ItemKind::Handle,
        key: KeyCode::Digit5,
        needs: &[(ItemKind::Wood, 1)],
    },
    Recipe {
        makes: ItemKind::Axe,
        key: KeyCode::Digit6,
        needs: &[(ItemKind::Handle, 1), (ItemKind::Stone, 1)],
    },
    Recipe {
        makes: ItemKind::Pick,
        key: KeyCode::Digit0,
        needs: &[(ItemKind::Handle, 1), (ItemKind::Stone, 1)],
    },
    Recipe {
        makes: ItemKind::WallFrame,
        key: KeyCode::Digit7,
        needs: &[
            (ItemKind::Axe, 1),
            (ItemKind::Wood, 2),
            (ItemKind::Stone, 1),
        ],
    },
        sword,
        Recipe {
            makes: ItemKind::Bandage,
            key: KeyCode::Minus,
            needs: &[(ItemKind::Fibre, 2)],
        },
    ]
}

const SOLO: [Recipe; 4] = [
    Recipe {
        makes: ItemKind::Head,
        key: KeyCode::Digit5,
        needs: &[(ItemKind::Stone, 2)],
    },
    Recipe {
        makes: ItemKind::Cord,
        key: KeyCode::Digit6,
        needs: &[(ItemKind::Fibre, 2)],
    },
    Recipe {
        makes: ItemKind::Axe,
        key: KeyCode::Digit7,
        needs: &[
            (ItemKind::Branch, 1),
            (ItemKind::Head, 1),
            (ItemKind::Cord, 1),
        ],
    },
    Recipe {
        makes: ItemKind::Pick,
        key: KeyCode::Digit0,
        needs: &[
            (ItemKind::Branch, 1),
            (ItemKind::Stone, 2),
            (ItemKind::Fibre, 2),
        ],
    },
];

pub fn recipes() -> &'static [Recipe] {
    if terrain::solo() {
        &SOLO
    } else {
        &VILLAGE[usize::from(skin::age() != Age::Stone)]
    }
}

#[derive(Resource, Debug, Default)]
pub struct Inventory {
    pub open: bool,
    /// The sheet of what is worn is open ([`gear`]).
    pub beside: bool,
    pub category: Category,
    pub selected: ItemKind,
    /// A piece of what was taken from others, by its place in the bag. It is
    /// picked out instead of `selected`.
    pub loot: Option<usize>,
    pub notice: String,
}

impl Inventory {
    /// Whether one of the two sheets has the keys and the mouse.
    pub fn busy(&self) -> bool {
        self.open || self.beside
    }
}

/// Run condition mirroring `settings::closed` and `creation::closed`.
pub(super) fn closed(inv: Option<Res<Inventory>>) -> bool {
    !inv.is_some_and(|i| i.busy())
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inventory>()
            .add_systems(Startup, spawn_ui)
            .add_systems(Update, (handle_input, sync_ui, roll).chain());
    }
}

// --- UI Marker Components ---
#[derive(Component)]
struct InventoryRoot;
#[derive(Component, Clone, Copy)]
enum InvText {
    HeaderTitle,
    HeaderCoins,
    SlotQty(ItemKind),
    /// What is there of what a recipe needs.
    Need(ItemKind, u32),
    DetailTitle,
    DetailQty,
    DetailDesc,
    DetailPrimaryLabel,
    DetailNotice,
}
#[derive(Component, Clone, Copy)]
enum ActionBtn {
    Close,
    SetCategory(Category),
    SelectItem(ItemKind),
    SelectLoot(usize),
    UseOrEquip,
    Craft(ItemKind),
}
#[derive(Component, Clone, Copy)]
struct CategoryLabel(Category);
#[derive(Component, Clone, Copy)]
struct SlotCard(ItemKind);
/// A tile for something from the bag of [`gear`].
#[derive(Component, Clone, Copy)]
struct LootCard(usize);
/// How many there are at most. More than that is only in the other sheet.
const LOOT: usize = 24;
/// The tiles, which go up and down under the wheel.
#[derive(Component)]
struct Grid;
#[derive(Component)]
struct PrimaryBtnNode;
/// The small hammer that lights up when everything is there.
#[derive(Component, Clone, Copy)]
struct CraftMark(ItemKind);
/// What the button at the side does.
#[derive(Component)]
struct PrimarySign;
#[derive(Component)]
struct PortraitFrame;
/// The large picture at the side.
#[derive(Component)]
struct Portrait;

/// Pictures lie above the wear of the writing, numbers above the pictures.
const WEAR: GlobalZIndex = GlobalZIndex(36);
const PICTURE: GlobalZIndex = GlobalZIndex(37);
const NUMBER: GlobalZIndex = GlobalZIndex(38);

fn write(text: &str, size: f32, ink: Ink) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: size,
            ..default()
        },
        ink,
    )
}

fn picture(item: ItemKind, side: f32) -> impl Bundle {
    (
        Shows { item, pale: false },
        Node {
            width: Val::Px(side),
            height: Val::Px(side),
            ..default()
        },
        PICTURE,
    )
}

fn sign(sign: Sign, ink: Ink, side: f32) -> impl Bundle {
    (
        Drawn(sign, ink),
        Node {
            width: Val::Px(side),
            height: Val::Px(side),
            ..default()
        },
        PICTURE,
    )
}

fn press(action: ActionBtn, tone: Tone) -> impl Bundle {
    (
        action,
        Button,
        Node {
            padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderRadius::all(Val::Px(4.0)),
        tone,
    )
}

fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(gap),
        ..default()
    }
}

fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(gap),
        ..default()
    }
}

fn spawn_ui(mut commands: Commands) {
    if talk::bare() {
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
            Tone::Veil,
            Visibility::Hidden,
            GlobalZIndex(35),
            Name::new("InventoryOverlay"),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(904.0),
                    padding: UiRect::axes(Val::Px(46.0), Val::Px(60.0)),
                    column_gap: Val::Px(58.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                Tone::Sheet { fold: 66 },
            ))
            .with_children(|sheet| {
                sheet
                    .spawn(Node {
                        width: Val::Px(520.0),
                        flex_shrink: 0.0,
                        ..column(9.0)
                    })
                    .with_children(spawn_goods);
                sheet
                    .spawn(Node {
                        width: Val::Px(230.0),
                        flex_shrink: 0.0,
                        ..column(8.0)
                    })
                    .with_children(spawn_detail);
                sheet.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    Tone::Grain,
                    WEAR,
                ));
            });
        });
}

/// The left side: what there is, and below it what can be made.
fn spawn_goods(left: &mut ChildSpawnerCommands) {
    left.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        ..row(10.0)
    })
    .with_children(|head| {
        head.spawn(row(9.0)).with_children(|who| {
            who.spawn(sign(Sign::Bag, Ink::Main, 34.0));
            who.spawn((InvText::HeaderTitle, write("", 20.0, Ink::Main)));
        });
        if !terrain::solo() {
            head.spawn(row(4.0)).with_children(|purse| {
                purse.spawn(picture(ItemKind::Coin, 36.0));
                purse.spawn((InvText::HeaderCoins, write("", 17.0, Ink::Accent)));
            });
        }
    });
    left.spawn(row(7.0)).with_children(|tabs| {
        for cat in Category::ALL {
            tabs.spawn((
                CategoryLabel(cat),
                press(ActionBtn::SetCategory(cat), Tone::Button),
            ))
            .with_children(|tab| {
                match cat {
                    Category::All => tab.spawn(sign(Sign::Grid, Ink::Main, 30.0)),
                    Category::Tools => tab.spawn(picture(ItemKind::Axe, 34.0)),
                    Category::Materials => tab.spawn(picture(ItemKind::Stone, 34.0)),
                    Category::Consumables if terrain::solo() => {
                        tab.spawn(picture(ItemKind::Fruit, 34.0))
                    }
                    Category::Consumables => tab.spawn(picture(ItemKind::Meal, 34.0)),
                };
            });
        }
    });
    left.spawn((
        Grid,
        Node {
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::FlexStart,
            // Three rows. What is below them comes up with the wheel.
            height: Val::Px(214.0),
            column_gap: Val::Px(8.0),
            row_gap: Val::Px(6.0),
            overflow: Overflow::scroll_y(),
            ..default()
        },
    ))
    .with_children(|grid| {
        for &kind in ItemKind::items() {
            grid.spawn((
                SlotCard(kind),
                ActionBtn::SelectItem(kind),
                Button,
                Node {
                    width: Val::Px(80.0),
                    height: Val::Px(67.0),
                    justify_content: JustifyContent::Center,
                    ..row(0.0)
                },
                BorderRadius::all(Val::Px(10.0)),
                Tone::Slot,
            ))
            .with_children(|tile| {
                tile.spawn(picture(kind, 56.0));
                tile.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(9.0),
                        top: Val::Px(7.0),
                        ..default()
                    },
                    NUMBER,
                ))
                .with_child((InvText::SlotQty(kind), write("", 17.0, Ink::Main)));
            });
        }
        // What was taken from others lies behind everything else.
        for k in 0..if terrain::solo() { 0 } else { LOOT } {
            grid.spawn((
                LootCard(k),
                ActionBtn::SelectLoot(k),
                Button,
                Node {
                    width: Val::Px(80.0),
                    height: Val::Px(67.0),
                    justify_content: JustifyContent::Center,
                    display: Display::None,
                    ..row(0.0)
                },
                BorderRadius::all(Val::Px(10.0)),
                Tone::Slot,
            ))
            .with_child((LootCard(k), picture(ItemKind::Coin, 56.0)));
        }
    });
    left.spawn(sign(Sign::Hammer, Ink::Accent, 30.0));
    left.spawn(Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: Val::Px(8.0),
        row_gap: Val::Px(7.0),
        ..default()
    })
    .with_children(|cards| {
        // Both ways to a sword are there, and only that of the age is shown.
        let other = [&FLINT_SWORD, &IRON_SWORD].map(|r| (r, true));
        let other = other.into_iter().filter(|_| !terrain::solo());
        let same = recipes().iter().filter(|r| r.makes != ItemKind::Sword);
        for (recipe, sword) in same.map(|r| (r, false)).chain(other) {
            let flint = recipe.needs.len() == 2;
            cards
                .spawn((
                    OfAge(sword.then_some(flint)),
                    ActionBtn::Craft(recipe.makes),
                    Button,
                    Node {
                        width: Val::Px(256.0),
                        height: Val::Px(83.0),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        ..row(2.0)
                    },
                    BorderRadius::all(Val::Px(4.0)),
                    Tone::Button,
                ))
                .with_children(|card| spawn_recipe(card, recipe));
        }
    });
}

/// Pictures of what goes in and of what comes out. All of it is the button.
fn spawn_recipe(card: &mut ChildSpawnerCommands, recipe: &Recipe) {
    card.spawn(row(1.0)).with_children(|needs| {
        for &(kind, count) in recipe.needs {
            needs
                .spawn(Node {
                    align_items: AlignItems::Center,
                    ..column(0.0)
                })
                .with_children(|need| {
                    need.spawn(picture(kind, 46.0));
                    need.spawn((InvText::Need(kind, count), write("", 12.0, Ink::Bad)));
                });
        }
    });
    card.spawn(row(5.0)).with_children(|gives| {
        gives.spawn(sign(Sign::Arrow, Ink::Accent, 22.0));
        gives
            .spawn(Node {
                align_items: AlignItems::Center,
                ..column(1.0)
            })
            .with_children(|made| {
                made.spawn(picture(recipe.makes, 48.0));
                made.spawn((
                    CraftMark(recipe.makes),
                    Node {
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(1.0)),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(4.0)),
                    Tone::Button,
                ))
                .with_child(sign(Sign::Hammer, Ink::Main, 20.0));
            });
    });
}

/// The right side: the one that is picked out.
fn spawn_detail(side: &mut ChildSpawnerCommands) {
    side.spawn(Node {
        justify_content: JustifyContent::FlexEnd,
        ..row(0.0)
    })
    .with_children(|top| {
        top.spawn(press(ActionBtn::Close, Tone::Button))
            .with_child(sign(Sign::Cross, Ink::Main, 22.0));
    });
    side.spawn(Node {
        justify_content: JustifyContent::Center,
        ..row(0.0)
    })
    .with_children(|mid| {
        mid.spawn((
            Node {
                width: Val::Px(168.0),
                height: Val::Px(168.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Tone::Slot,
            PortraitFrame,
        ))
        .with_children(|frame| {
            frame.spawn((Portrait, picture(ItemKind::Axe, 134.0)));
        });
    });
    side.spawn((InvText::DetailTitle, write("", 19.0, Ink::Main)));
    side.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        ..row(0.0)
    })
    .with_children(|meta| {
        meta.spawn((InvText::DetailQty, write("", 13.0, Ink::Accent)));
    });
    side.spawn((InvText::DetailDesc, write("", 13.0, Ink::Main)));
    side.spawn((PrimaryBtnNode, press(ActionBtn::UseOrEquip, Tone::Start)))
        .with_children(|button| {
            button.spawn((PrimarySign, sign(Sign::Hand, Ink::Main, 30.0)));
            button.spawn((InvText::DetailPrimaryLabel, write("", 14.0, Ink::Main)));
        });
    side.spawn((InvText::DetailNotice, write("", 12.5, Ink::Accent)));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn handle_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut inv: ResMut<Inventory>,
    control: Option<Res<direct::Control>>,
    player: Res<market::Player>,
    mut session: ResMut<SimulationSession>,
    (mut timber, mut duel, mut folk): (
        Option<ResMut<timber::Timber>>,
        Option<ResMut<talk::duel::Duel>>,
        Option<ResMut<folk::Folk>>,
    ),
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
        || creation.is_some_and(|c| c.open)
        || inv.beside;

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
                    && let Some(first) = ItemKind::items().iter().copied().find(|&k| cat.matches(k))
                {
                    inv.selected = first;
                }
                if !cat.matches(ItemKind::Sword) {
                    inv.loot = None;
                }
            }
            ActionBtn::SelectItem(kind) => {
                inv.selected = kind;
                inv.loot = None;
                inv.notice.clear();
            }
            ActionBtn::SelectLoot(k) => {
                inv.loot = Some(k);
                inv.notice.clear();
            }
            ActionBtn::UseOrEquip if inv.loot.is_some() => {
                let (Some(k), Some(folk)) = (inv.loot, folk.as_deref_mut()) else {
                    continue;
                };
                let id = direct::actor(player.index);
                let name = folk.gear.bag(&id).get(k).map(gear::Piece::name);
                if let (Some(name), Some(_)) = (name, folk.gear.wear(&id, k)) {
                    inv.notice = format!("{name} dipakai.");
                }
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
                    } else {
                        inv.notice = "Kapak tidak dapat dipasang pada mode ini.".into();
                    }
                }
                ItemKind::Sword => {
                    if let Some(duel) = duel.as_deref_mut()
                        && inv.selected.count(&session.0, None, player.index) > 0
                    {
                        duel.out = !duel.out;
                        inv.open = false;
                    }
                }
                ItemKind::Fruit => {
                    if let Some(n) = timber.as_deref_mut().and_then(|t| t.night.as_mut()) {
                        inv.notice = n.eat(&mut session.0).into();
                    }
                }
                ItemKind::Meal => {
                    let id = direct::actor(player.index);
                    match session.0.submit_meal(
                        &id,
                        chronicles_sim::food::MealAction::Eat { target_level: 100 },
                    ) {
                        Ok(()) => inv.notice = "Memakan 1 porsi makanan.".into(),
                        Err(_) => inv.notice = "Tidak ada makanan untuk dimakan.".into(),
                    }
                }
                ItemKind::Bandage => {
                    if let Some(folk) = folk.as_deref_mut() {
                        inv.notice = folk.bandage(&mut session.0, player.index);
                    }
                }
                _ => {}
            },
            ActionBtn::Craft(kind) => {
                let Some(recipe) = recipes().iter().find(|r| r.makes == kind) else {
                    continue;
                };
                inv.selected = kind;
                inv.loot = None;
                if terrain::solo() {
                    if let Some(t) = timber.as_deref_mut()
                        && t.swing.is_none()
                        && !t.is_dragging()
                        && let Some(n) = t.night.as_mut()
                    {
                        match n.begin(recipe.key) {
                            Ok(()) => {
                                inv.open = false;
                                inv.notice.clear();
                            }
                            Err(msg) => inv.notice = msg.into(),
                        }
                    }
                    return;
                }
                let before = kind.count(&session.0, timber.as_deref(), player.index);
                gathering::craft(&mut session.0, player.index, recipe.key);
                let after = kind.count(&session.0, timber.as_deref(), player.index);
                inv.notice = if after > before {
                    format!("{} selesai dibuat.", kind.name_id())
                } else {
                    "Bahan belum cukup, atau caranya belum dikuasai.".into()
                };
            }
        }
    }
}

#[derive(Default, PartialEq, Eq)]
struct UiCache {
    initialized: bool,
    age: Option<Age>,
    player_index: usize,
    category: Category,
    selected: ItemKind,
    axe_equipped: bool,
    has_timber: bool,
    counts: Vec<u32>,
    loot: Vec<ItemKind>,
    /// The one that is picked out: its name, how whole it is, and its worth.
    chosen: Option<(&'static str, u32, u64, [i32; 4])>,
    notice: String,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_ui(
    inv: Res<Inventory>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    (timber, folk): (Option<Res<timber::Timber>>, Option<Res<folk::Folk>>),
    mut cache: Local<UiCache>,
    mut root_vis: Query<&mut Visibility, With<InventoryRoot>>,
    mut tabs: Query<(&CategoryLabel, &mut Tone)>,
    mut slots: Query<(&SlotCard, &mut Node, &mut Tone, &mut Spring), Without<CategoryLabel>>,
    (mut loots, mut found): (
        Query<
            (&LootCard, &mut Node, &mut Tone),
            (Without<SlotCard>, Without<CategoryLabel>, Without<CraftMark>, Without<PrimaryBtnNode>, Without<OfAge>),
        >,
        Query<(&LootCard, &mut Shows), Without<Button>>,
    ),
    mut crafts: Query<
        (&CraftMark, &mut Tone, &mut Spring),
        (Without<CategoryLabel>, Without<SlotCard>),
    >,
    mut frame: Query<&mut Spring, (With<PortraitFrame>, Without<SlotCard>, Without<CraftMark>)>,
    mut primary_sign: Query<&mut Drawn, With<PrimarySign>>,
    mut texts: Query<(&InvText, &mut Text, &mut Ink)>,
    mut pictures: Query<(&mut Shows, Has<Portrait>, &ChildOf), Without<LootCard>>,
    mut primary_btn: Query<&mut Node, (With<PrimaryBtnNode>, Without<SlotCard>)>,
    mut cards: Query<(&OfAge, &mut Node), (Without<PrimaryBtnNode>, Without<SlotCard>)>,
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

    let count = |k: ItemKind| k.count(&session.0, timber.as_deref(), player.index);
    let bag = folk.as_deref().map_or(&[][..], |f| f.gear.bag(&direct::actor(player.index)));
    let picked = inv.loot.and_then(|k| bag.get(k));
    let now = UiCache {
        initialized: true,
        age: Some(skin::age()),
        player_index: player.index,
        category: inv.category,
        selected: inv.selected,
        axe_equipped: timber.as_deref().is_some_and(|t| t.axe_equipped),
        has_timber: timber.is_some(),
        counts: ItemKind::items().iter().map(|&k| count(k)).collect(),
        loot: bag.iter().take(LOOT).map(gear::picture).collect(),
        chosen: picked.map(|p| {
            let does = [p.harm(), p.guard()].map(|v| v.map(|v| v.round() as i32));
            (p.name(), p.whole.round() as u32, p.worth(), [does[0][0], does[0][1], does[1][0], does[1][1]])
        }),
        notice: inv.notice.clone(),
    };
    if *cache == now {
        return;
    }
    // Whatever is new or picked out gives a jump.
    let old = std::mem::replace(&mut *cache, now);
    if old.selected != cache.selected || old.chosen != cache.chosen {
        for mut s in &mut frame {
            s.knock();
        }
    }
    let grew = |k: ItemKind| {
        old.initialized
            && old.player_index == cache.player_index
            && ItemKind::items()
                .iter()
                .position(|&i| i == k)
                .is_some_and(|i| cache.counts[i] > old.counts[i])
    };
    if old.age != cache.age {
        for (of, mut node) in &mut cards {
            let there = of.0.is_none_or(|stone| stone == (skin::age() == Age::Stone));
            node.display = if there { Display::Flex } else { Display::None };
        }
    }
    let counts = cache.counts.clone();
    let count_of = |k: ItemKind| {
        ItemKind::items()
            .iter()
            .position(|&i| i == k)
            .map_or(0, |i| counts[i])
    };

    for (tab, mut tone) in &mut tabs {
        tone.set_if_neq(if tab.0 == inv.category {
            Tone::Active
        } else {
            Tone::Button
        });
    }
    for (card, mut node, mut tone, mut spring) in &mut slots {
        if grew(card.0) || (card.0 == cache.selected && old.selected != card.0) {
            spring.knock();
        }
        // Ore that was never found takes no room.
        let there = !matches!(card.0, ItemKind::Ore(_)) || count_of(card.0) > 0;
        let display = if inv.category.matches(card.0) && there {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        tone.set_if_neq(if card.0 == inv.selected && cache.chosen.is_none() {
            Tone::Chosen
        } else {
            Tone::Slot
        });
    }
    for (card, mut node, mut tone) in &mut loots {
        let there = card.0 < cache.loot.len() && inv.category.matches(ItemKind::Sword);
        let display = if there { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        tone.set_if_neq(if inv.loot == Some(card.0) { Tone::Chosen } else { Tone::Slot });
    }
    for (card, mut shows) in &mut found {
        if let Some(&item) = cache.loot.get(card.0) {
            shows.set_if_neq(Shows { item, pale: false });
        }
    }
    let portrait = inv.loot.and_then(|k| cache.loot.get(k)).copied();
    for (&CraftMark(kind), mut tone, mut spring) in &mut crafts {
        let ready = recipes()
            .iter()
            .filter(|r| r.makes == kind)
            .all(|r| r.needs.iter().all(|n| count_of(n.0) >= n.1));
        let next = if ready { Tone::Start } else { Tone::Button };
        if *tone != next {
            *tone = next;
            spring.knock();
        }
    }
    for (mut shows, large, parent) in &mut pictures {
        if let Some(item) = portrait.filter(|_| large) {
            shows.set_if_neq(Shows { item, pale: false });
            continue;
        }
        let item = if large { inv.selected } else { shows.item };
        // Only the tiles go pale; a recipe shows what it is about.
        let tile = slots.contains(parent.parent());
        shows.set_if_neq(Shows {
            item,
            pale: (large || tile) && count_of(item) == 0,
        });
    }

    let sel = inv.selected;
    let sel_qty = count_of(sel);
    let primary_label = match sel {
        _ if cache.chosen.is_some() => Some("Pakai"),
        ItemKind::Axe if cache.has_timber && sel_qty > 0 => Some(if cache.axe_equipped {
            "Simpan"
        } else {
            "Pakai"
        }),
        ItemKind::Sword if sel_qty > 0 => Some("Hunus / sarungkan"),
        ItemKind::Meal | ItemKind::Fruit if sel_qty > 0 => Some("Makan"),
        ItemKind::Bandage if sel_qty > 0 => Some("Balut luka"),
        _ => None,
    };
    for mut d in &mut primary_sign {
        let sign = if sel == ItemKind::Axe && cache.axe_equipped {
            Sign::Bag
        } else {
            Sign::Hand
        };
        d.set_if_neq(Drawn(sign, Ink::Main));
    }
    for mut node in &mut primary_btn {
        let display = if primary_label.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (tag, mut text, mut ink) in &mut texts {
        let piece = cache.chosen.and_then(|(name, whole, worth, does)| {
            let [cut, stab, off, back] = does;
            Some(match *tag {
                InvText::DetailTitle => (name.to_owned(), Ink::Main),
                InvText::DetailQty => (format!("Utuh {whole}%   {worth} koin"), Ink::Accent),
                InvText::DetailDesc if cut > 0 => (
                    format!("Tebasan {cut}, tusukan {stab}. Bisa dijual di lapak pasar."),
                    Ink::Main,
                ),
                InvText::DetailDesc => (
                    format!("Menahan tebasan {off}, tusukan {back}. Bisa dijual di lapak pasar."),
                    Ink::Main,
                ),
                _ => return None,
            })
        });
        let (want, tint) = piece.unwrap_or_else(|| match *tag {
            InvText::HeaderTitle => (roster::name(player.index).to_string(), Ink::Main),
            InvText::HeaderCoins => (count_of(ItemKind::Coin).to_string(), Ink::Accent),
            InvText::SlotQty(kind) => match count_of(kind) {
                0 => (String::new(), Ink::Main),
                n => (n.to_string(), Ink::Main),
            },
            InvText::Need(kind, need) => {
                let have = count_of(kind);
                (
                    format!("{}/{need}", have.min(99)),
                    if have >= need { Ink::Good } else { Ink::Bad },
                )
            }
            InvText::DetailTitle => (sel.name_id().into(), Ink::Main),
            InvText::DetailQty => (
                match sel_qty {
                    0 => String::new(),
                    n if sel == ItemKind::Axe && cache.axe_equipped => format!("{n}, dipakai"),
                    n => format!("x {n}"),
                },
                Ink::Accent,
            ),
            InvText::DetailDesc => (sel.description_id().into(), Ink::Main),
            InvText::DetailPrimaryLabel => (primary_label.unwrap_or("").into(), Ink::Main),
            InvText::DetailNotice => (inv.notice.clone(), Ink::Accent),
        });
        if text.0 != want {
            text.0 = want;
        }
        ink.set_if_neq(tint);
    }
}

/// The wheel moves the tiles.
fn roll(
    inv: Res<Inventory>,
    wheel: Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
    mut grid: Query<(&mut ScrollPosition, &ComputedNode), With<Grid>>,
) {
    use bevy::input::mouse::MouseScrollUnit;
    let Some(wheel) = wheel.filter(|w| inv.open && w.delta.y != 0.) else {
        return;
    };
    let step = match wheel.unit {
        MouseScrollUnit::Line => 40.,
        MouseScrollUnit::Pixel => 1.,
    };
    for (mut at, node) in &mut grid {
        let most = (node.content_size().y - node.size().y) * node.inverse_scale_factor();
        at.offset_y = (at.offset_y - wheel.delta.y * step).clamp(0., most.max(0.));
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
        assert_eq!(get(ItemKind::Pick), 1);
        assert_eq!(get(ItemKind::Plank), 5);
        assert_eq!(
            get(ItemKind::Wood),
            engine
                .world()
                .harvest
                .carried(&direct::actor(player.index))
                .wood
        );
        assert_eq!(
            get(ItemKind::Stone),
            engine
                .world()
                .harvest
                .carried(&direct::actor(player.index))
                .stone
        );
        assert_eq!(
            get(ItemKind::Meal),
            engine
                .world()
                .resources
                .carried(&direct::actor(player.index))
                .food
        );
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
        assert_eq!(ItemKind::ALL.len(), 23);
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

    #[test]
    fn axe_equip_button_hidden_without_timber_and_click_reports_notice() {
        let mut engine = preview_engine(false);
        let player = direct::initialize(&mut engine);
        let mut app = App::new();
        app.insert_resource(SimulationSession(engine))
            .insert_resource(player)
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(InventoryPlugin);
        app.update();
        {
            let mut inv = app.world_mut().resource_mut::<Inventory>();
            inv.open = true;
            inv.selected = ItemKind::Axe;
        }
        app.update();
        let primary_display = app
            .world_mut()
            .query_filtered::<&Node, With<PrimaryBtnNode>>()
            .single(app.world())
            .unwrap()
            .display;
        assert_eq!(primary_display, Display::None);

        let btn_entity = app
            .world_mut()
            .query_filtered::<Entity, With<PrimaryBtnNode>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .entity_mut(btn_entity)
            .insert(Interaction::Pressed);
        app.update();
        assert_eq!(
            app.world().resource::<Inventory>().notice,
            "Kapak tidak dapat dipasang pada mode ini."
        );
    }

    #[test]
    fn recipes_ask_for_what_crafting_takes() {
        let mut engine = preview_engine(false);
        let player = direct::initialize(&mut engine);
        let mut app = App::new();
        app.insert_resource(player)
            .insert_resource(SimulationSession(engine))
            .init_resource::<timber::Timber>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(InventoryPlugin);
        app.update();
        app.world_mut().resource_mut::<Inventory>().open = true;
        for recipe in recipes() {
            let count = |app: &App, k: ItemKind| {
                let w = app.world();
                k.count(
                    &w.resource::<SimulationSession>().0,
                    w.get_resource::<timber::Timber>(),
                    w.resource::<market::Player>().index,
                )
            };
            let had: Vec<_> = recipe.needs.iter().map(|n| count(&app, n.0)).collect();
            let made = count(&app, recipe.makes);
            let enough = recipe.needs.iter().zip(&had).all(|(n, h)| *h >= n.1);
            let button = app
                .world_mut()
                .query::<(Entity, &ActionBtn)>()
                .iter(app.world())
                .find(|(_, a)| matches!(a, ActionBtn::Craft(k) if *k == recipe.makes))
                .map(|(e, _)| e)
                .expect("a button for every recipe");
            app.world_mut()
                .entity_mut(button)
                .insert(Interaction::Pressed);
            app.update();
            app.world_mut().entity_mut(button).insert(Interaction::None);
            app.update();
            let gained = count(&app, recipe.makes) - made;
            assert!(gained <= u32::from(enough), "{:?}", recipe.makes);
            for (need, had) in recipe.needs.iter().zip(had) {
                // The axe is a tool and stays.
                let spent = if need.0 == ItemKind::Axe { 0 } else { need.1 };
                assert_eq!(count(&app, need.0), had - spent * gained);
            }
        }
    }
}
