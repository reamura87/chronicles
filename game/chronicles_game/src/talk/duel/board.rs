//! What a fight shows on the screen: how much life is left, above the wheels
//! of hunger, thirst and sleep; a small bar over the one who is fought; the
//! three answers to a robber; and what the hands can do.
use super::*;
use crate::build::hired::Busy;
use crate::talk::hire::{row, square, write};
use inventory::ItemKind;
use skin::{Drawn, Ink, Shows, Sign, Tone};

/// The bar of the player and the one over the other's head, in pixels.
const LONG: f32 = 198.;
const FOE: f32 = 84.;
const RED: Color = Color::srgb(0.70, 0.09, 0.07);
const PALE: Color = Color::srgb(0.93, 0.74, 0.44);

#[derive(Component)]
pub(crate) struct Card(pub Answer);

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bit {
    /// The player's life: all of it, the heart, what is left, what has just
    /// been lost.
    Life,
    Heart,
    Left,
    Lost,
    /// The same of the one before them.
    Foe,
    FoeLeft,
    FoeLost,
    Ask,
    Says,
    Sum,
    Chance,
    Patience,
    Hands,
}

fn part(color: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.),
            top: Val::Px(0.),
            bottom: Val::Px(0.),
            width: Val::Percent(100.),
            ..default()
        },
        BorderRadius::all(Val::Px(4.)),
        BackgroundColor(color),
    )
}

fn track(high: f32) -> Node {
    Node {
        height: Val::Px(high),
        flex_grow: 1.,
        border: UiRect::all(Val::Px(2.)),
        ..default()
    }
}

fn cap(side: f32) -> Node {
    Node {
        justify_content: JustifyContent::Center,
        ..Node {
            align_items: AlignItems::Center,
            ..square(side)
        }
    }
}

fn number(k: &str) -> impl Bundle {
    (
        Text::new(k),
        TextFont {
            font_size: 15.,
            ..default()
        },
        Ink::Main,
    )
}

pub(crate) fn spawn(mut commands: Commands) {
    if bare() {
        return;
    }
    let dark = Color::srgba(0.07, 0.045, 0.035, 0.72);
    // Above the three wheels, as wide as they are together.
    commands
        .spawn((
            Bit::Life,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.),
                bottom: Val::Px(14. + 62. + 8.),
                width: Val::Px(LONG),
                ..row(6.)
            },
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|life| {
            life.spawn((
                Bit::Heart,
                Drawn(Sign::Heart, Ink::Bad),
                Node {
                    flex_shrink: 0.,
                    ..square(28.)
                },
            ));
            life.spawn((
                track(17.),
                BorderRadius::all(Val::Px(6.)),
                BackgroundColor(dark),
                BorderColor(Color::srgba(0.90, 0.80, 0.58, 0.55)),
            ))
            .with_children(|t| {
                t.spawn((Bit::Lost, part(PALE)));
                t.spawn((Bit::Left, part(RED)));
            });
        });
    commands
        .spawn((
            Bit::Foe,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(FOE),
                ..row(0.)
            },
            GlobalZIndex(19),
            Visibility::Hidden,
        ))
        .with_children(|foe| {
            foe.spawn((
                track(9.),
                BorderRadius::all(Val::Px(4.)),
                BackgroundColor(dark),
                BorderColor(Color::srgba(0.90, 0.80, 0.58, 0.35)),
            ))
            .with_children(|t| {
                t.spawn((Bit::FoeLost, part(PALE)));
                t.spawn((Bit::FoeLeft, part(RED)));
            });
        });
    // Pay, threaten, or draw.
    commands
        .spawn((
            Bit::Ask,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Percent(4.),
                top: Val::Percent(34.),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(8.),
                ..default()
            },
            GlobalZIndex(27),
            Visibility::Hidden,
        ))
        .with_children(|ask| {
            ask.spawn((
                Node {
                    width: Val::Px(250.),
                    padding: UiRect::axes(Val::Px(14.), Val::Px(10.)),
                    ..default()
                },
                BorderRadius::all(Val::Px(6.)),
                Tone::Note,
            ))
            .with_child((Bit::Says, write(14., Ink::Main)));
            let all = [
                Answer::Pays,
                Answer::Threatens,
                Answer::Strikes,
                Answer::Wonders,
            ];
            for (k, answer) in all.into_iter().enumerate() {
                ask.spawn((
                    Card(answer),
                    Button,
                    Node {
                        width: Val::Px(172.),
                        padding: UiRect::axes(Val::Px(14.), Val::Px(7.)),
                        ..row(12.)
                    },
                    BorderRadius::all(Val::Px(6.)),
                    Tone::Button,
                ))
                .with_children(|card| {
                    card.spawn((cap(26.), Tone::Cap))
                        .with_child(number(["1", "2", "3", "4"][k]));
                    match answer {
                        Answer::Pays => {
                            let item = ItemKind::Coin;
                            card.spawn((Shows { item, pale: false }, square(46.)));
                            card.spawn((Bit::Sum, write(20., Ink::Accent)));
                        }
                        Answer::Threatens => {
                            card.spawn((Drawn(Sign::Threat, Ink::Main), square(46.)));
                            card.spawn((Bit::Chance, write(18., Ink::Good)));
                        }
                        Answer::Strikes => {
                            card.spawn((Drawn(Sign::Sword, Ink::Bad), square(46.)));
                        }
                        Answer::Wonders => {
                            card.spawn((Drawn(Sign::Talk, Ink::Main), square(46.)));
                        }
                    }
                });
            }
            // How long they will wait.
            ask.spawn((
                Node {
                    width: Val::Px(172.),
                    height: Val::Px(6.),
                    ..default()
                },
                BorderRadius::all(Val::Px(3.)),
                BackgroundColor(dark),
            ))
            .with_child((Bit::Patience, part(PALE)));
        });
    // What the hands can do, in the other corner.
    commands
        .spawn((
            Bit::Hands,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(14.),
                bottom: Val::Px(14.),
                ..row(8.)
            },
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|hands| {
            for (press, does) in [
                (Some(Sign::Mouse), Sign::Sword),
                (Some(Sign::RightMouse), Sign::Stab),
                (None, Sign::Shield),
            ] {
                hands
                    .spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(8.), Val::Px(5.)),
                            ..row(4.)
                        },
                        BorderRadius::all(Val::Px(6.)),
                        Tone::Button,
                    ))
                    .with_children(|one| {
                        one.spawn((Drawn(does, Ink::Main), square(34.)));
                        one.spawn((cap(26.), Tone::Cap)).with_children(|c| {
                            match press {
                                Some(sign) => c.spawn((Drawn(sign, Ink::Main), square(22.))),
                                None => c.spawn(number("F")),
                            };
                        });
                    });
            }
        });
}

/// A share that runs after another one: what is there, and what was there a
/// moment ago.
#[derive(Clone, Copy)]
pub(crate) struct Ebb {
    left: f32,
    lost: f32,
    waits: f32,
    of: Option<usize>,
}

impl Default for Ebb {
    fn default() -> Self {
        Self {
            left: 1.,
            lost: 1.,
            waits: 0.,
            of: None,
        }
    }
}

impl Ebb {
    fn goes(&mut self, of: usize, now: f32, dt: f32) {
        if self.of != Some(of) {
            (self.of, self.left, self.lost) = (Some(of), now, now);
        }
        if now < self.left - 0.004 {
            self.waits = 0.45;
        }
        let ease = |k: f32| 1. - (-k * dt).exp();
        self.left += (now - self.left) * ease(14.);
        self.waits -= dt;
        if self.waits <= 0. {
            self.lost += (self.left - self.lost) * ease(4.5);
        }
        self.lost = self.lost.max(self.left);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn show(
    duel: Res<Duel>,
    folk: Option<Res<folk::Folk>>,
    player: Res<market::Player>,
    control: Option<Res<direct::Control>>,
    busy: Busy,
    time: Res<Time>,
    camera: Query<(&Camera, &GlobalTransform), water_view::mirror::MainCamera>,
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut bits: Query<(
        &Bit,
        &mut Node,
        &mut Transform,
        Option<&mut Visibility>,
        Option<&mut Text>,
    )>,
    mut ebbs: Local<[Ebb; 2]>,
) {
    let Some(folk) = folk else { return };
    let me = player.index;
    let life = |i: usize| {
        let p = folk.society.get(folk.mind(i));
        p.filter(|p| p.alive())
            .map_or(0., |p| p.body.vigour.clamp(0., 1.))
    };
    let dt = time.delta_secs();
    let lies = control.is_some_and(|c| c.lies);
    let free = !busy.is() || lies;
    ebbs[0].goes(me, life(me), dt);
    let foe = duel
        .fencer(me)
        .and_then(|f| f.foe)
        .filter(|_| duel.fights() && free);
    let over = foe.and_then(|i| {
        ebbs[1].goes(i, life(i), dt);
        let id = direct::actor(i);
        let pose = poses.iter().find(|(r, _)| r.0 == id)?.1;
        let at = pose.eyes() + Vec3::Y * 0.42;
        camera
            .iter()
            .find_map(|(c, t)| c.world_to_viewport(t, at).ok())
    });
    let asks = match duel.stage {
        Stage::Asks { sum, age, .. } if free => Some((sum, age)),
        _ => None,
    };
    for (bit, mut node, mut turn, seen, text) in &mut bits {
        let lit = match bit {
            Bit::Life => Some(free),
            Bit::Foe => Some(over.is_some()),
            Bit::Ask => Some(asks.is_some()),
            Bit::Hands => Some((duel.fights() || duel.out) && free && !lies),
            _ => None,
        };
        if let (Some(lit), Some(mut seen)) = (lit, seen) {
            seen.set_if_neq(if lit {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        let share = match bit {
            Bit::Left => ebbs[0].left,
            Bit::Lost => ebbs[0].lost,
            Bit::FoeLeft => ebbs[1].left,
            Bit::FoeLost => ebbs[1].lost,
            Bit::Patience => asks.map_or(0., |a| 1. - a.1 / bandits::PATIENCE),
            Bit::Heart => {
                // It beats faster the less there is left.
                let left = ebbs[0].left;
                let quick = 1.1 + 2.2 * (1. - left);
                let strong = if duel.fights() || left < 0.35 {
                    0.13
                } else {
                    0.03
                };
                let t = (time.elapsed_secs() * quick).fract();
                let beat = (-t * 7.).exp() + 0.6 * (-((t - 0.24) * 11.).powi(2)).exp();
                let size = Vec3::splat(1. + strong * beat);
                turn.set_if_neq(turn.with_scale(size));
                continue;
            }
            Bit::Foe => {
                if let Some(p) = over {
                    let (x, y) = (Val::Px((p.x - 0.5 * FOE).round()), Val::Px(p.y.round()));
                    if node.left != x || node.top != y {
                        (node.left, node.top) = (x, y);
                    }
                }
                continue;
            }
            Bit::Says => {
                if let Some(mut text) = text.filter(|t| asks.is_some() && t.0 != duel.asked) {
                    text.0.clone_from(&duel.asked);
                }
                continue;
            }
            Bit::Sum | Bit::Chance => {
                if let (Some(mut text), Some((sum, _))) = (text, asks) {
                    let words = if *bit == Bit::Sum {
                        format!("-{sum}")
                    } else {
                        format!("{:.0}%", 100. * duel.chance)
                    };
                    if text.0 != words {
                        text.0 = words;
                    }
                }
                continue;
            }
            _ => continue,
        };
        // Whole steps, so that a bar at rest costs nothing.
        let width = Val::Percent((share.clamp(0., 1.) * 400.).round() / 4.);
        if node.width != width {
            node.width = width;
        }
    }
}
