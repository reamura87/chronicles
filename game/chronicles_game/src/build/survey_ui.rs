//! Controls for the village layer of the existing blueprint sheet.
use super::*;
use crate::build::survey::Brush;

#[derive(Component)]
pub(in crate::build) struct VillagePanel(bool);

#[derive(Component, Clone, Copy)]
pub(in crate::build) enum CommandKey {
    Mode,
    Pick(Brush),
    Grid,
    Turn,
    Align,
    Do(Knob),
}
#[derive(Component)]
pub(in crate::build) enum Caption {
    Mode,
    Grid,
    Hint,
    Measure,
    Summary,
}

fn button(parent: &mut ChildSpawnerCommands, key: CommandKey, label: &str) {
    parent
        .spawn((
            Button,
            key,
            Node {
                padding: UiRect::axes(Val::Px(9.), Val::Px(5.)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(KEY),
            BorderRadius::all(Val::Px(5.)),
        ))
        .with_children(|node| {
            let mut text = node.spawn((
                Text::new(label),
                TextFont {
                    font_size: 15.,
                    ..default()
                },
                TextColor(INK),
            ));
            match key {
                CommandKey::Mode => {
                    text.insert(Caption::Mode);
                }
                CommandKey::Grid => {
                    text.insert(Caption::Grid);
                }
                _ => {}
            }
        });
}
pub(super) fn spawn_panel(commands: &mut Commands) {
    commands
        .spawn((
            VillagePanel(false),
            paper(Node {
                top: Val::Px(20.),
                left: Val::Px(292.),
                ..default()
            }),
            Visibility::Hidden,
            GlobalZIndex(31),
        ))
        .with_children(|p| button(p, CommandKey::Mode, "Desa [V]"));
    commands
        .spawn((
            VillagePanel(true),
            paper(Node {
                left: Val::Px(20.),
                top: Val::Px(20.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.),
                ..default()
            }),
            Visibility::Hidden,
            GlobalZIndex(31),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("RENCANA DESA"),
                TextColor(PALE),
                TextFont {
                    font_size: 14.,
                    ..default()
                },
            ));
            for b in Brush::ALL {
                button(p, CommandKey::Pick(b), b.name());
            }
            button(p, CommandKey::Grid, "Kisi [G]");
            button(p, CommandKey::Turn, "Putar [R]");
            button(p, CommandKey::Align, "Ikuti jalan [T]");
        });
    commands
        .spawn((
            VillagePanel(true),
            paper(Node {
                right: Val::Px(20.),
                bottom: Val::Px(20.),
                width: Val::Px(292.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.),
                ..default()
            }),
            Visibility::Hidden,
            GlobalZIndex(31),
        ))
        .with_children(|p| {
            p.spawn((
                Caption::Hint,
                Text::default(),
                TextColor(INK),
                TextFont {
                    font_size: 16.,
                    ..default()
                },
            ));
            p.spawn((
                Text::new("Panah  Geser kisi    WASD  Kamera\nShift+R  Putar balik    Home  0°\nRoda  Zoom    Klik kanan  Hapus"),
                TextColor(PALE),
                TextFont {
                    font_size: 14.,
                    ..default()
                },
            ));
            p.spawn((
                Caption::Measure,
                Text(String::with_capacity(100)),
                TextColor(INK),
                TextFont {
                    font_size: 14.,
                    ..default()
                },
            ));
            p.spawn((
                Caption::Summary,
                Text::default(),
                TextColor(GOOD),
                TextFont {
                    font_size: 15.,
                    ..default()
                },
            ));
            p.spawn(line(6.)).with_children(|row| {
                button(row, CommandKey::Do(Knob::Undo), "Urung");
                button(row, CommandKey::Do(Knob::Redo), "Ulangi");
            });
            button(p, CommandKey::Do(Knob::Stake), "Terapkan [Enter]");
        });
}

pub(in crate::build) fn survey_input(
    mut p: ResMut<Planner>,
    v: Res<Village>,
    c: Res<direct::Control>,
    keys: Query<(&Interaction, &CommandKey), Changed<Interaction>>,
) {
    if !p.open {
        return;
    }
    for (interaction, key) in &keys {
        if *interaction == Interaction::Pressed {
            match *key {
                CommandKey::Mode => p.switch_board(&v, &c),
                _ if !p.board.active => continue,
                CommandKey::Pick(b) => p.board.choose(b),
                CommandKey::Grid => p.board.cycle(),
                CommandKey::Turn => {
                    let degrees = p.board.degrees() + crate::build::survey::TURN;
                    p.rotate_grid(degrees);
                }
                CommandKey::Align => p.align(&v, &c),
                CommandKey::Do(knob) => p.village_key(knob, &v, &c),
            }
        }
        p.ui_dirty = true;
    }
}

type Cursor = (Option<(i32, i32)>, Option<(i32, i32)>);
pub(in crate::build) fn survey_panel(
    mut p: ResMut<Planner>,
    c: Res<direct::Control>,
    mut cursor: Local<Cursor>,
    mut panels: Query<(&VillagePanel, &mut Visibility)>,
    mut captions: Query<(&Caption, &mut Text, &mut TextColor)>,
    mut buttons: Query<(&CommandKey, &Interaction, &mut BackgroundColor)>,
) {
    for (panel, mut vis) in &mut panels {
        vis.set_if_neq(if p.open && (!panel.0 || p.board.active) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    let b = &p.board;
    let next = (b.hover, b.from);
    if !p.open || (!p.ui_dirty && (!b.active || *cursor == next)) {
        return;
    }
    *cursor = next;
    for (caption, mut text, mut color) in &mut captions {
        match caption {
            Caption::Measure => {
                use std::fmt::Write;
                text.0.clear();
                if let Some((x, z)) = b.hover {
                    let n = b.snap();
                    let (i, j) = b.from.unwrap_or((x, z));
                    let (a, r) = b.bucket((x, z));
                    let (u, v) = b.bucket((i, j));
                    let (w, h) = match b.brush {
                        Brush::Pen => (5, 5),
                        Brush::Gate => (1, 1),
                        _ => (n * (1 + (u - a).abs()), n * (1 + (v - r).abs())),
                    };
                    let y = c.vertex(x - c.origin.x, z - c.origin.y);
                    let delta = b.sketch.elevation.get(&(x, z)).copied().unwrap_or(0);
                    let _ = write!(text.0, "Petak {x}, {z}  ·  {w} × {h} m\nTinggi {y:.2} m");
                    if delta != 0 {
                        let _ = write!(text.0, "  →  {:.2} m", y + 0.25 * f32::from(delta));
                    }
                    if b.no_route() {
                        text.0.push_str("\nJalur terhalang. Coba kisi lebih kecil.");
                    }
                    if let Some(litres) = c.water.field(x, z) {
                        let _ = write!(text.0, "\nAir tersimpan {litres} L");
                    }
                }
            }
            _ if !p.ui_dirty => continue,
            Caption::Mode => set(
                &mut text,
                if p.board.active {
                    "Rumah [V]"
                } else {
                    "Desa [V]"
                }
                .into(),
            ),
            Caption::Grid => set(
                &mut text,
                format!("{} m · {}° [G]", p.board.snap(), p.board.degrees()),
            ),
            Caption::Hint => set(&mut text, p.board.brush.hint().into()),
            Caption::Summary => {
                set(&mut text, p.status.clone());
                color.set_if_neq(TextColor(if p.good { GOOD } else { BAD }));
            }
        }
    }
    if !p.ui_dirty {
        return;
    }
    for (key, ix, mut color) in &mut buttons {
        let selected = match *key {
            CommandKey::Pick(b) => b == p.board.brush,
            CommandKey::Do(Knob::Stake) => p.good,
            _ => false,
        };
        color.set_if_neq(BackgroundColor(if *ix != Interaction::None {
            OVER
        } else if selected {
            GO
        } else {
            KEY
        }));
    }
    if p.board.active {
        p.ui_dirty = false;
    }
}
