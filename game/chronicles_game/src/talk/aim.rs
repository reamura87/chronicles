//! The small panel that asks where the knife is to go: a figure with the
//! place marked on it, and a row for each of them.
use super::blade::{Blade, PLACES};
use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const INK: Color = Color::srgba(0.045, 0.035, 0.040, 0.90);
const PAPER: Color = Color::srgb(0.93, 0.90, 0.86);
const DIM: Color = Color::srgb(0.62, 0.56, 0.54);
const RED: Color = Color::srgb(0.80, 0.12, 0.11);
/// The figure on the panel, in pixels.
const SIZE: UVec2 = UVec2::new(92, 212);

#[derive(Component)]
pub(super) struct Row(pub usize);

#[derive(Component, Clone, Copy)]
pub(super) enum Bit {
    Panel,
    Title,
    Mark,
    Back(usize),
    Name(usize),
}

/// Where each place is on the figure, seen from the front: its right is on
/// the left. From its middle and its top, as parts of the whole.
const SPOTS: [Vec2; 7] = [
    Vec2::new(0.06, 0.255),
    Vec2::new(0.02, 0.385),
    Vec2::new(-0.05, 0.300),
    Vec2::new(-0.118, 0.310),
    Vec2::new(0.118, 0.310),
    Vec2::new(-0.052, 0.590),
    Vec2::new(0.052, 0.590),
];

/// How far `p` is from a limb between two joints, less its own thickness.
fn limb(p: Vec2, a: Vec2, b: Vec2, [from, to]: [f32; 2]) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0., 1.);
    p.distance(a.lerp(b, t)) - (from + (to - from) * t)
}

fn figure() -> Image {
    let v = Vec2::new;
    let mut data = Vec::with_capacity((SIZE.x * SIZE.y * 4) as usize);
    for y in 0..SIZE.y {
        for x in 0..SIZE.x {
            let p = v(x as f32 + 0.5 - 0.5 * SIZE.x as f32, y as f32 + 0.5) / SIZE.y as f32;
            let q = v(p.x.abs(), p.y);
            let parts = [
                limb(q, v(0., 0.060), v(0., 0.085), [0.046, 0.036]),
                limb(q, v(0., 0.12), v(0., 0.17), [0.022, 0.030]),
                limb(q, v(0.045, 0.205), v(0.034, 0.340), [0.052, 0.042]),
                limb(q, v(0., 0.22), v(0., 0.46), [0.060, 0.062]),
                limb(q, v(0.040, 0.43), v(0.046, 0.48), [0.044, 0.046]),
                limb(q, v(0.098, 0.200), v(0.126, 0.345), [0.030, 0.022]),
                limb(q, v(0.126, 0.345), v(0.146, 0.480), [0.022, 0.014]),
                limb(q, v(0.148, 0.490), v(0.150, 0.525), [0.015, 0.010]),
                limb(q, v(0.050, 0.485), v(0.052, 0.700), [0.046, 0.029]),
                limb(q, v(0.052, 0.700), v(0.054, 0.930), [0.030, 0.016]),
                limb(q, v(0.054, 0.945), v(0.068, 0.968), [0.017, 0.013]),
            ];
            let d = parts.into_iter().fold(f32::MAX, f32::min) * SIZE.y as f32;
            let inside = (0.5 - d).clamp(0., 1.);
            // Lighter at the edge, as if it were lit from behind.
            let rim = (1. + d / 5.).clamp(0., 1.) * inside;
            let shade = 0.30 + 0.55 * rim * rim;
            let level = (shade * 255.) as u8;
            data.extend_from_slice(&[level, level, level, (inside * 235.) as u8]);
        }
    }
    let extent = Extent3d {
        width: SIZE.x,
        height: SIZE.y,
        depth_or_array_layers: 1,
    };
    Image::new(
        extent,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn font(size: f32) -> TextFont {
    TextFont {
        font_size: size,
        ..default()
    }
}

pub(super) fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let figure = images.add(figure());
    let place = Node {
        position_type: PositionType::Absolute,
        right: Val::Percent(7.),
        top: Val::Percent(26.),
        padding: UiRect::all(Val::Px(16.)),
        column_gap: Val::Px(18.),
        border: UiRect::left(Val::Px(3.)),
        ..default()
    };
    let panel = (
        Bit::Panel,
        place,
        BackgroundColor(INK),
        BorderColor(RED),
        BorderRadius::right(Val::Px(8.)),
        ZIndex(26),
        Visibility::Hidden,
    );
    commands.spawn(panel).with_children(|panel| {
        panel
            .spawn((
                ImageNode::new(figure),
                Node {
                    width: Val::Px(SIZE.x as f32),
                    height: Val::Px(SIZE.y as f32),
                    ..default()
                },
            ))
            .with_children(|body| {
                body.spawn((
                    Bit::Mark,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(12.),
                        height: Val::Px(12.),
                        border: UiRect::all(Val::Px(2.)),
                        ..default()
                    },
                    BackgroundColor(RED),
                    BorderColor(PAPER),
                    BorderRadius::MAX,
                ));
            });
        let column = Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(3.),
            min_width: Val::Px(168.),
            ..default()
        };
        panel.spawn(column).with_children(|list| {
            list.spawn((Bit::Title, Text::new(""), font(15.), TextColor(PAPER)));
            for (k, (_, name)) in PLACES.iter().enumerate() {
                let row = Node {
                    padding: UiRect::axes(Val::Px(8.), Val::Px(3.)),
                    ..default()
                };
                list.spawn((
                    Bit::Back(k),
                    Row(k),
                    Button,
                    row,
                    BackgroundColor(Color::NONE),
                    BorderRadius::all(Val::Px(4.)),
                ))
                .with_children(|row| {
                    row.spawn((
                        Bit::Name(k),
                        Text::new(format!("{}   {name}", k + 1)),
                        font(14.),
                        TextColor(DIM),
                    ));
                });
            }
            list.spawn((
                Text::new("Angka atau klik. Esc batal"),
                font(11.),
                TextColor(DIM),
            ));
        });
    });
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn show(
    blade: Res<Blade>,
    mut nodes: Query<(
        &Bit,
        &mut Node,
        Option<&mut Visibility>,
        Option<&mut BackgroundColor>,
        Option<&mut Text>,
        Option<&mut TextColor>,
    )>,
) {
    let shown = blade.menu;
    for (bit, mut node, seen, back, text, color) in &mut nodes {
        match *bit {
            Bit::Panel => {
                if let Some(mut seen) = seen {
                    seen.set_if_neq(match shown {
                        Some(_) => Visibility::Inherited,
                        None => Visibility::Hidden,
                    });
                }
            }
            Bit::Title => {
                let line = shown.map_or(String::new(), |i| {
                    if blade.with_axe {
                        format!("Tebas {} dengan kapak di mana?", roster::name(i))
                    } else {
                        format!("Tusuk {} di mana?", roster::name(i))
                    }
                });
                if let Some(mut text) = text
                    && text.0 != line
                {
                    text.0 = line;
                }
            }
            Bit::Mark => {
                let at = SPOTS[blade.pick % SPOTS.len()] * SIZE.y as f32;
                let to = [at.x + 0.5 * SIZE.x as f32 - 6., at.y - 6.].map(Val::Px);
                if [node.left, node.top] != to {
                    [node.left, node.top] = to;
                }
            }
            Bit::Back(k) => {
                if let Some(mut back) = back {
                    let on = k == blade.pick;
                    let tone = if on {
                        RED.with_alpha(0.55)
                    } else {
                        Color::NONE
                    };
                    back.set_if_neq(BackgroundColor(tone));
                }
            }
            Bit::Name(k) => {
                if let Some(mut color) = color {
                    color.set_if_neq(TextColor(if k == blade.pick { PAPER } else { DIM }));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_lies_on_the_figure() {
        let image = figure();
        let data = image.data.as_ref().unwrap();
        for (spot, (_, name)) in SPOTS.iter().zip(PLACES) {
            let at = *spot * SIZE.y as f32 + Vec2::X * 0.5 * SIZE.x as f32;
            let i = 4 * (at.y as usize * SIZE.x as usize + at.x as usize) + 3;
            assert!(data[i] > 200, "{name} is off the figure at {at}");
        }
    }
}
