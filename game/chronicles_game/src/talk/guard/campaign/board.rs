//! `L`: the towns round this one, and how they stand to it. A banner for each
//! of them, a bar that goes to the left where there is hatred, and how many
//! swords they have.
use super::super::super::hire::{row, square, write};
use super::*;
use crate::build::hired::Busy;

const ROWS: usize = 6;
/// Half of the bar, in pixels.
const HALF: f32 = 58.;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Board,
    Home,
    Row(usize),
    Cloth(usize),
    Figure(usize),
    Name(usize),
    Fill(usize),
    Swords(usize),
    News,
}

pub(crate) fn spawn(mut commands: Commands) {
    if bare() {
        return;
    }
    let bar = |height: f32| Node {
        width: Val::Px(2. * HALF),
        height: Val::Px(height),
        ..default()
    };
    commands
        .spawn((
            Part::Board,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(3.),
                top: Val::Percent(22.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(9.),
                padding: UiRect::axes(Val::Px(46.), Val::Px(46.)),
                ..default()
            },
            BorderRadius::all(Val::Px(8.)),
            skin::Tone::Sheet { fold: 0 },
            GlobalZIndex(26),
            Visibility::Hidden,
        ))
        .with_children(|all| {
            all.spawn(row(10.)).with_children(|r| {
                r.spawn((skin::Drawn(Sign::Banner, Ink::Accent), square(30.)));
                r.spawn((Part::Home, write(17., Ink::Main)));
            });
            for k in 0..ROWS {
                all.spawn((Part::Row(k), row(12.))).with_children(|r| {
                    r.spawn((
                        Part::Cloth(k),
                        Node {
                            width: Val::Px(30.),
                            height: Val::Px(22.),
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor::default(),
                    ))
                    .with_child((
                        Part::Figure(k),
                        Node {
                            width: Val::Px(8.),
                            height: Val::Percent(100.),
                            ..default()
                        },
                        BackgroundColor::default(),
                    ));
                    r.spawn(Node {
                        width: Val::Px(170.),
                        ..default()
                    })
                    .with_child((Part::Name(k), write(14., Ink::Main)));
                    r.spawn((bar(12.), BorderRadius::all(Val::Px(3.)), skin::Tone::Track))
                        .with_child((
                            Part::Fill(k),
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(2.),
                                height: Val::Px(8.),
                                ..default()
                            },
                            BackgroundColor::default(),
                        ));
                    r.spawn((skin::Drawn(Sign::Sword, Ink::Faint), square(18.)));
                    r.spawn((Part::Swords(k), write(14., Ink::Faint)));
                });
            }
            all.spawn(Node {
                max_width: Val::Px(400.),
                ..default()
            })
            .with_child((Part::News, write(13., Ink::Faint)));
        });
}

/// Left edge, width and colour of a bar.
fn bar(tie: i32) -> (f32, f32, Color) {
    let wide = HALF * tie.unsigned_abs().min(100) as f32 / 100.;
    let left = if tie < 0 { HALF - wide } else { HALF };
    let ink = if tie < 0 {
        Color::srgb(0.66, 0.13, 0.09)
    } else {
        Color::srgb(0.24, 0.50, 0.19)
    };
    (left, wide.max(2.), ink)
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(crate) fn show(
    keys: Res<ButtonInput<KeyCode>>,
    folk: Option<Res<folk::Folk>>,
    busy: Busy,
    mut open: Local<bool>,
    mut parts: Query<(
        &Part,
        &mut Node,
        Option<&mut Visibility>,
        Option<&mut Text>,
        Option<&mut BackgroundColor>,
    )>,
) {
    let was = *open;
    if busy.is() {
        *open = false;
    } else if keys.just_pressed(KeyCode::KeyL) {
        *open = !*open;
    } else if keys.just_pressed(KeyCode::Escape) {
        *open = false;
    }
    let Some(folk) = folk.filter(|_| *open || was) else {
        return;
    };
    let s = &folk.society;
    let lang = s.lang;
    let own = banner::arms(&s.realm.name, None);
    let foe = s.foreign.campaign.as_ref().map(|c| c.city);
    for (part, mut node, seen, text, back) in &mut parts {
        let city = |k: usize| s.foreign.cities.get(k);
        let mut said = None;
        let mut ink = None;
        match *part {
            Part::Board => {
                if let Some(mut seen) = seen {
                    seen.set_if_neq(if *open {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
                continue;
            }
            Part::Home => said = Some(s.realm.name.clone()),
            Part::Row(k) => {
                let shown = if city(k).is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != shown {
                    node.display = shown;
                }
            }
            Part::Cloth(k) | Part::Figure(k) => {
                let arms = city(k).map(|c| banner::arms(&c.name, Some(own)));
                let cloth = matches!(part, Part::Cloth(_));
                ink = arms.map(|a| a.color(cloth));
            }
            Part::Name(k) => {
                said = city(k).map(|c| {
                    let war = match (foe == Some(k), c.vassal) {
                        (true, _) => lang.pick(" (war)", " (perang)"),
                        (_, true) => lang.pick(" (pays tribute)", " (membayar upeti)"),
                        _ => "",
                    };
                    format!("{}{war}", c.name)
                });
            }
            Part::Fill(k) => {
                let (left, wide, color) = bar(city(k).map_or(0, |c| c.tie));
                if node.left != Val::Px(left) || node.width != Val::Px(wide) {
                    (node.left, node.width) = (Val::Px(left), Val::Px(wide));
                }
                ink = Some(color);
            }
            Part::Swords(k) => said = city(k).map(|c| c.soldiers.to_string()),
            Part::News => said = Some(s.news_of_towns(lang).unwrap_or_default()),
        }
        if let (Some(mut text), Some(said)) = (text, said)
            && text.0 != said
        {
            text.0 = said;
        }
        if let (Some(mut back), Some(ink)) = (back, ink) {
            back.set_if_neq(BackgroundColor(ink));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hatred_goes_to_the_left_and_everybody_has_a_row() {
        let world = super::super::super::tests::town();
        let mut s = world.resource::<folk::Folk>().society.clone();
        let _ = s.tick_day();
        assert!((2..=ROWS).contains(&s.foreign.cities.len()));
        let (a, b) = (bar(-100), bar(50));
        assert_eq!((a.0, a.1), (0., HALF));
        assert_eq!((b.0, b.1), (HALF, 0.5 * HALF));
        IntoSystem::into_system(show).initialize(&mut World::new());
    }
}
