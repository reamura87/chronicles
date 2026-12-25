//! Interactive Sims-like Architectural Blue-Paper ("Kertas Biru") drafting UI.
//!
//! Optimized with strict dirty-flag updates: zero per-frame string allocation
//! or node mutation when the player is not actively editing the blueprint.

use super::{BuildAction, BuildTool, Planner, Village, cell_click, edge_click};
use bevy::prelude::*;
use chronicles_build::{
    FixtureKind, MAX_GRID, RoomKind, WallEdge, WallKind, style_for,
};
use chronicles_mind::culture::culture;
use chronicles_mind::lang::Lang;

#[derive(Component)]
pub(super) struct BlueprintRoot;

#[derive(Component)]
pub(super) struct GridCellBtn {
    pub x: i8,
    pub z: i8,
}

#[derive(Component)]
pub(super) struct GridCellLabel {
    pub x: i8,
    pub z: i8,
}

#[derive(Component)]
pub(super) struct ActionBtn(pub BuildAction);

#[derive(Component)]
pub(super) struct InfoSummaryText;

#[derive(Component)]
pub(super) struct StatusBannerText;

#[derive(Component)]
pub(super) struct ToolStatusText;

const BLUE_PAPER_BG: Color = Color::srgba(0.04, 0.13, 0.25, 0.94);
const PANEL_BG: Color = Color::srgba(0.05, 0.10, 0.17, 0.94);
const BTN_BG: Color = Color::srgba(0.10, 0.24, 0.40, 0.96);
const BTN_ACCENT: Color = Color::srgba(0.14, 0.48, 0.34, 0.98);
const BTN_AI: Color = Color::srgba(0.18, 0.38, 0.62, 0.98);
const BORDER_CYAN: Color = Color::srgba(0.38, 0.72, 0.96, 0.65);

pub(super) fn spawn(mut commands: Commands) {
    commands
        .spawn((
            BlueprintRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(22.0),
                top: Val::Px(22.0),
                bottom: Val::Px(22.0),
                column_gap: Val::Px(14.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|root| {
            // Left: Classic Prussian-blue architectural blueprint drafting sheet
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(14.0)),
                    row_gap: Val::Px(8.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(BLUE_PAPER_BG),
                BorderColor(BORDER_CYAN),
            ))
            .with_children(|sheet| {
                sheet.spawn((
                    Text::new("BLUE PAPER ARSITEKTUR  |  KLIK GRID UNTUK MERANCANG"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.84, 0.95, 1.0)),
                ));

                // 10x10 interactive architectural grid
                sheet
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(2.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        for z in 0..MAX_GRID {
                            grid.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(2.0),
                                ..default()
                            })
                            .with_children(|row| {
                                for x in 0..MAX_GRID {
                                    row.spawn((
                                        Button,
                                        GridCellBtn { x, z },
                                        Node {
                                            width: Val::Px(34.0),
                                            height: Val::Px(34.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(Val::Px(2.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.07, 0.20, 0.36, 0.92)),
                                        BorderColor(Color::srgba(0.26, 0.54, 0.78, 0.38)),
                                    ))
                                    .with_children(|cell| {
                                        cell.spawn((
                                            GridCellLabel { x, z },
                                            Text::new(""),
                                            TextFont {
                                                font_size: 11.0,
                                                ..default()
                                            },
                                            TextColor(Color::WHITE),
                                        ));
                                    });
                                }
                            });
                        }
                    });

                sheet.spawn((
                    Text::new(
                        "Legenda: H=Utama B=Kamar K=Dapur S=Belajar G=Gudang P=Beranda | Garis hijau=Pintu, biru=Jendela\n\
                         Panah/WASD: Geser tapak di tanah | R: Putar arah perabot | Enter: Bangun | B/Esc: Tutup",
                    ),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.66, 0.84, 0.98)),
                ));
            });

            // Right: Architectural Inspector, Era/Culture selector, Tools & AI Composer
            root.spawn((
                Node {
                    width: Val::Px(360.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(14.0)),
                    row_gap: Val::Px(8.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor(BORDER_CYAN),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("PANEL ARSITEK DESA (ERA & BUDAYA)"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.92, 0.96, 1.0)),
                ));

                // Era / Culture / Roof selectors
                btn_row(
                    panel,
                    &[
                        ("< Era", BuildAction::PrevEra, BTN_BG),
                        ("Era >", BuildAction::NextEra, BTN_BG),
                        ("< Budaya", BuildAction::PrevCulture, BTN_BG),
                        ("Budaya >", BuildAction::NextCulture, BTN_BG),
                    ],
                );
                btn_row(
                    panel,
                    &[
                        ("Ganti Atap", BuildAction::CycleRoof, BTN_BG),
                        ("Preset Rumah", BuildAction::NextPreset, BTN_BG),
                    ],
                );

                // AI Architect actions
                btn_row(
                    panel,
                    &[
                        ("Susun AI (Era)", BuildAction::AiAdapt, BTN_AI),
                        ("Desain AI Baru", BuildAction::AiGenerate, BTN_AI),
                        ("Ide LLM", BuildAction::AiLlm, BTN_AI),
                    ],
                );

                // Sims-like Blueprint Drafting Tools
                btn_row(
                    panel,
                    &[
                        ("Ruang", BuildAction::SelectTool(BuildTool::Room), BTN_BG),
                        ("Pintu/Jend", BuildAction::SelectTool(BuildTool::Wall), BTN_BG),
                        ("Interior", BuildAction::SelectTool(BuildTool::Interior), BTN_BG),
                        ("Eksterior", BuildAction::SelectTool(BuildTool::Exterior), BTN_BG),
                        ("Hapus", BuildAction::SelectTool(BuildTool::Erase), BTN_BG),
                    ],
                );
                btn_row(
                    panel,
                    &[
                        ("< Item Alat", BuildAction::PrevItem, BTN_BG),
                        ("Item Alat >", BuildAction::NextItem, BTN_BG),
                        ("Bersihkan Denah", BuildAction::ClearAll, BTN_BG),
                    ],
                );

                panel.spawn((
                    ToolStatusText,
                    Text::new(""),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.98, 0.90, 0.62)),
                ));

                panel.spawn((
                    InfoSummaryText,
                    Text::new(""),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.84, 0.91, 0.96)),
                ));

                panel.spawn((
                    StatusBannerText,
                    Text::new(""),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.55, 0.96, 0.68)),
                ));

                btn_row(
                    panel,
                    &[
                        ("BANGUN SEKARANG (Enter)", BuildAction::StartBuild, BTN_ACCENT),
                        ("Tutup (Esc)", BuildAction::Close, BTN_BG),
                    ],
                );
            });
        });
}

fn btn_row(parent: &mut ChildSpawnerCommands, buttons: &[(&str, BuildAction, Color)]) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(6.0),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|row| {
            for &(label, action, color) in buttons {
                row.spawn((
                    Button,
                    ActionBtn(action),
                    Node {
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(color),
                    BorderColor(Color::srgba(0.62, 0.84, 1.0, 0.45)),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new(label),
                        TextFont {
                            font_size: 11.5,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                });
            }
        });
}

/// Handle button clicks on the blue-paper grid and right-hand architect panel.
pub(super) fn interact(
    mut planner: ResMut<Planner>,
    mut village: ResMut<Village>,
    grid_btns: Query<(&Interaction, &GridCellBtn), Changed<Interaction>>,
    action_btns: Query<(&Interaction, &ActionBtn), Changed<Interaction>>,
) {
    if !planner.open {
        return;
    }

    for (interaction, cell) in &grid_btns {
        if *interaction == Interaction::Pressed {
            if planner.tool == BuildTool::Wall {
                edge_click(&mut planner, cell.x, cell.z);
            } else {
                cell_click(&mut planner, cell.x, cell.z);
            }
        }
    }

    for (interaction, act) in &action_btns {
        if *interaction == Interaction::Pressed {
            planner.apply_action(act.0, &mut village);
        }
    }
}

/// Refresh blue-paper grid cell colors, wall border markers, and info text
/// strictly when `planner.ui_dirty` is flagged.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn draw(
    mut planner: ResMut<Planner>,
    village: Res<Village>,
    mut root_vis: Query<&mut Visibility, With<BlueprintRoot>>,
    mut cells: Query<(&GridCellBtn, &mut BackgroundColor, &mut BorderColor)>,
    mut labels: Query<(&GridCellLabel, &mut Text)>,
    mut tool_text: Query<
        &mut Text,
        (
            With<ToolStatusText>,
            Without<GridCellLabel>,
            Without<InfoSummaryText>,
            Without<StatusBannerText>,
        ),
    >,
    mut info_text: Query<
        &mut Text,
        (
            With<InfoSummaryText>,
            Without<GridCellLabel>,
            Without<ToolStatusText>,
            Without<StatusBannerText>,
        ),
    >,
    mut status_text: Query<
        &mut Text,
        (
            With<StatusBannerText>,
            Without<GridCellLabel>,
            Without<ToolStatusText>,
            Without<InfoSummaryText>,
        ),
    >,
) {
    if let Ok(mut vis) = root_vis.single_mut() {
        let want = if planner.open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        vis.set_if_neq(want);
    }
    if !planner.open || !planner.ui_dirty {
        return;
    }
    planner.ui_dirty = false;

    let bp = &planner.draft;
    let style = style_for(bp.era, bp.culture);

    for (btn, mut bg, mut border) in &mut cells {
        let room = bp.cells.get(&(btn.x, btn.z)).copied();
        *bg = BackgroundColor(match room {
            Some(RoomKind::Hall) => Color::srgba(0.18, 0.45, 0.72, 0.96),
            Some(RoomKind::Bedroom) => Color::srgba(0.32, 0.34, 0.68, 0.96),
            Some(RoomKind::Kitchen) => Color::srgba(0.56, 0.36, 0.22, 0.96),
            Some(RoomKind::Study) => Color::srgba(0.18, 0.50, 0.54, 0.96),
            Some(RoomKind::Storage) => Color::srgba(0.32, 0.36, 0.40, 0.96),
            Some(RoomKind::Porch) => Color::srgba(0.24, 0.40, 0.30, 0.92),
            None => Color::srgba(0.06, 0.17, 0.31, 0.90),
        });
        // Highlight if any edge of this cell holds a doorway (green), window (cyan), or solid wall (white).
        let edges = [
            WallEdge::north(btn.x, btn.z),
            WallEdge::south(btn.x, btn.z),
            WallEdge::west(btn.x, btn.z),
            WallEdge::east(btn.x, btn.z),
        ];
        let has = |k: WallKind| edges.iter().any(|e| bp.walls.get(e) == Some(&k));
        *border = BorderColor(if has(WallKind::Doorway) || has(WallKind::Arch) {
            Color::srgba(0.32, 0.96, 0.58, 0.98)
        } else if has(WallKind::Window) {
            Color::srgba(0.46, 0.88, 1.0, 0.95)
        } else if has(WallKind::Solid) {
            Color::srgba(0.92, 0.96, 1.0, 0.88)
        } else {
            Color::srgba(0.26, 0.54, 0.78, 0.28)
        });
    }

    for (lbl, mut text) in &mut labels {
        let mut s = String::new();
        if let Some(r) = bp.cells.get(&(lbl.x, lbl.z)) {
            s.push_str(r.short());
        }
        if let Some(f) = bp.fixtures.iter().find(|f| f.cell == (lbl.x, lbl.z)) {
            s.push(fixture_glyph(f.kind));
        }
        text.0 = s;
    }

    if let Ok(mut t) = tool_text.single_mut() {
        t.0 = format!(
            "Alat: {}  |  Item: {}  |  Arah: {:?}",
            planner.tool.label_id(),
            planner.active_item_label(),
            planner.facing
        );
    }

    if let Ok(mut t) = info_text.single_mut() {
        let cult = culture(bp.culture);
        let notes = bp.design_notes.join("\n");
        t.0 = format!(
            "Nama: {}\nZaman: {}  |  Budaya: {}\nAtap: {}  |  Durasi bangun: {:.0} dtk\n\
             Tapak: ({}, {})  |  Bangunan desa: {}\n{notes}",
            bp.name,
            bp.era.name().get(Lang::Id),
            cult.name.get(Lang::Id),
            bp.roof.label_id(),
            style.build_seconds,
            bp.origin.x / 10,
            bp.origin.z / 10,
            village.ledger.len(),
        );
    }

    if let Ok(mut t) = status_text.single_mut() {
        t.0 = planner.status.clone();
    }
}

fn fixture_glyph(kind: FixtureKind) -> char {
    match kind {
        FixtureKind::Bed => 't',
        FixtureKind::Table => 'm',
        FixtureKind::Chair => 'k',
        FixtureKind::Hearth => 'a',
        FixtureKind::Desk => 'd',
        FixtureKind::Shelf => 'r',
        FixtureKind::Rug => '~',
        FixtureKind::Lamp => '*',
        FixtureKind::Chest => 'c',
        FixtureKind::PorchSteps => '^',
        FixtureKind::Lantern => 'o',
        FixtureKind::Planter => '+',
        FixtureKind::Bench => '=',
        FixtureKind::Chimney => '#',
    }
}
