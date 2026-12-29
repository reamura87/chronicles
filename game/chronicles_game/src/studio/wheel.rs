//! The colour wheel: round it goes the hue, outwards it gets stronger, and
//! beside it stands how light it is. What is painted there is what whoever is
//! looked at gets, since both ask `figure::mixed`.
//!
//! The studio has it on a page and the screen of a new world beside its rows.
use super::panel::{GOLD, INK, LIGHT, LINE, MUTED, ORIGIN, WIDTH, X, place};
use super::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::RelativeCursorPosition;
use profile::{Dye, Profile, UNDYED};
use std::f32::consts::TAU;

/// The page of the studio it stands on.
pub(super) const PAGE: usize = 9;
const DISC: usize = 128;
const BAR: usize = 64;
const QUICK: usize = 10;

/// Colours to start from: hue, strength and lightness of each.
const STARTS: [[[u8; 3]; QUICK]; 5] = [
    // Skin: light to dark, over rosy, golden and olive.
    [
        [2, 30, 98],
        [8, 20, 88],
        [10, 45, 78],
        [14, 40, 66],
        [5, 35, 57],
        [9, 60, 47],
        [3, 30, 38],
        [8, 45, 27],
        [4, 55, 16],
        [66, 14, 6],
    ],
    // Hair: black, browns, copper, blond, silver, and what nobody grows.
    [
        [70, 20, 3],
        [6, 45, 12],
        [6, 58, 26],
        [5, 72, 42],
        [3, 84, 58],
        [10, 58, 74],
        [12, 30, 92],
        [60, 6, 78],
        [60, 62, 50],
        [92, 58, 64],
    ],
    // Eyes.
    [
        [7, 74, 14],
        [8, 78, 42],
        [11, 78, 66],
        [22, 52, 46],
        [36, 52, 42],
        [49, 56, 58],
        [57, 60, 70],
        [60, 74, 44],
        [58, 16, 66],
        [76, 48, 58],
    ],
    // Lips.
    [
        [2, 38, 82],
        [99, 48, 74],
        [97, 60, 78],
        [94, 62, 84],
        [99, 78, 66],
        [98, 88, 48],
        [96, 82, 30],
        [3, 64, 58],
        [5, 46, 44],
        [88, 50, 42],
    ],
    // Clothes.
    [
        [99, 62, 56],
        [5, 68, 62],
        [11, 62, 78],
        [25, 46, 48],
        [38, 52, 40],
        [50, 48, 52],
        [60, 60, 52],
        [76, 46, 46],
        [9, 18, 90],
        [62, 16, 16],
    ],
];

/// Whose wheel it is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Studio,
    World,
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Page,
    Chip(Dye),
    Swatch(Dye),
    Name(Dye),
    Disc,
    Ring,
    Bar,
    Notch,
    Now,
    Numbers,
    /// Back to what they were born with, and any other.
    Born,
    Chance,
    Quick(usize),
}

/// What the wheel colours.
#[derive(Resource, Default)]
pub struct Mixer {
    dye: Dye,
    draws: u32,
}

fn shares(mix: [u8; 3]) -> [f32; 3] {
    mix.map(|v| f32::from(v) / 100.)
}

fn paint(c: Vec3) -> Color {
    Color::linear_rgb(c.x, c.y, c.z)
}

/// Where on the wheel the colour lies that somebody was born with, about.
fn near(p: Profile, dye: Dye) -> [u8; 3] {
    let c = figure::colour(p, dye);
    let (from, span) = match dye {
        Dye::Skin => return [6, 0, 100 - p.sliders[8]],
        Dye::Hair => (0.10, 0.90),
        Dye::Eyes => (0.24, 0.76),
        Dye::Lips => (0.20, 0.80),
        Dye::Clothes => (0.10, 0.88),
    };
    let hsv = Hsva::from(paint(c.min(Vec3::ONE)));
    let part = |x: f32| (100. * x.clamp(0., 1.)).round() as u8;
    [
        part(hsv.hue / 360.),
        part(hsv.saturation),
        part((hsv.value - from) / span),
    ]
}

fn stands(p: Profile, dye: Dye) -> [u8; 3] {
    let at = dye.at();
    let own = [0, 1, 2].map(|i| p.sliders[at + i]);
    if own == UNDYED { near(p, dye) } else { own }
}

/// The middle of all three means that nothing is mixed, so it is passed by.
fn sure(mix: [u8; 3]) -> [u8; 3] {
    if mix == UNDYED { [50, 50, 51] } else { mix }
}

fn pixel(out: &mut Vec<u8>, c: Vec3, alpha: f32) {
    let c = Srgba::from(paint(c.min(Vec3::ONE)));
    out.extend([c.red, c.green, c.blue, alpha].map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
}

fn disc(p: Profile, dye: Dye, light: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity(DISC * DISC * 4);
    let mid = DISC as f32 * 0.5;
    for y in 0..DISC {
        for x in 0..DISC {
            let at = Vec2::new(x as f32 + 0.5 - mid, y as f32 + 0.5 - mid);
            let r = at.length();
            let alpha = mid - r;
            if alpha <= 0. {
                out.extend([0; 4]);
                continue;
            }
            let hue = at.y.atan2(at.x).rem_euclid(TAU) / TAU;
            pixel(
                &mut out,
                figure::mixed(p, dye, [hue, r / mid, light]),
                alpha,
            );
        }
    }
    out
}

fn bar(p: Profile, dye: Dye, [hue, strong, _]: [f32; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(BAR * 4);
    for y in 0..BAR {
        let light = 1. - (y as f32 + 0.5) / BAR as f32;
        pixel(&mut out, figure::mixed(p, dye, [hue, strong, light]), 1.);
    }
    out
}

fn image(images: Option<&mut Assets<Image>>, w: usize, h: usize) -> ImageNode {
    let size = Extent3d {
        width: w as u32,
        height: h as u32,
        depth_or_array_layers: 1,
    };
    let blank = Image::new_fill(
        size,
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    ImageNode::new(images.map_or_else(Handle::default, |all| all.add(blank)))
}

/// How high the whole of it is around a wheel this wide.
pub(crate) const fn height(wide: f32) -> f32 {
    48. + wide + 34.
}

/// Lays the wheel out in a box of [`WIDTH`] by [`height`].
pub(crate) fn build(
    parent: &mut ChildSpawnerCommands,
    host: Host,
    wide: f32,
    mut images: Option<&mut Assets<Image>>,
) {
    let names = match host {
        Host::Studio => ["Skin", "Hair", "Eyes", "Lips", "Clothes"],
        Host::World => ["Kulit", "Rambut", "Mata", "Bibir", "Baju"],
    };
    let (born, chance) = match host {
        Host::Studio => ("Natural", "Random"),
        Host::World => ("Alami", "Acak"),
    };
    let round = |r: f32| BorderRadius::all(Val::Px(r));
    let text = |s: &str, size: f32| {
        (
            Text::new(s),
            TextFont {
                font_size: size,
                ..default()
            },
            TextColor(LIGHT),
            TextLayout::new_with_justify(JustifyText::Center),
        )
    };
    for (i, dye) in Dye::ALL.into_iter().enumerate() {
        let box_ = place(54. * i as f32, 0., 52., 40.);
        parent
            .spawn((
                host,
                Piece::Chip(dye),
                Button,
                box_,
                round(6.),
                BackgroundColor(LINE),
            ))
            .with_children(|chip| {
                chip.spawn((
                    host,
                    Piece::Swatch(dye),
                    place(5., 5., 42., 14.),
                    round(4.),
                    BackgroundColor(LINE),
                ));
                chip.spawn((
                    host,
                    Piece::Name(dye),
                    text(names[i], 11.),
                    place(0., 23., 52., 14.),
                ));
            });
    }
    let top = 48.;
    let grip = RelativeCursorPosition::default;
    parent
        .spawn((
            host,
            Piece::Disc,
            Button,
            grip(),
            place(0., top, wide, wide),
            BackgroundColor(Color::NONE),
            image(images.as_deref_mut(), DISC, DISC),
        ))
        .with_children(|disc| {
            disc.spawn((
                host,
                Piece::Ring,
                Node {
                    border: UiRect::all(Val::Px(2.)),
                    margin: UiRect::new(Val::Px(-7.), Val::ZERO, Val::Px(-7.), Val::ZERO),
                    ..place(0., 0., 14., 14.)
                },
                BorderColor(Color::WHITE),
                Outline::new(Val::Px(1.), Val::ZERO, INK),
                BorderRadius::MAX,
            ));
        });
    parent
        .spawn((
            host,
            Piece::Bar,
            Button,
            grip(),
            place(wide + 10., top, 20., wide),
            BackgroundColor(Color::NONE),
            image(images, 1, BAR),
        ))
        .with_children(|bar| {
            bar.spawn((
                host,
                Piece::Notch,
                Node {
                    margin: UiRect::top(Val::Px(-2.)),
                    ..place(-3., 0., 26., 4.)
                },
                BackgroundColor(Color::WHITE),
                Outline::new(Val::Px(1.), Val::ZERO, INK),
                round(2.),
            ));
        });
    let side = wide + 42.;
    let rest = WIDTH - side;
    parent.spawn((
        host,
        Piece::Now,
        place(side, top, rest, 30.),
        round(6.),
        BackgroundColor(LINE),
    ));
    parent.spawn((
        host,
        Piece::Numbers,
        Text::new(""),
        TextFont {
            font_size: 11.,
            ..default()
        },
        TextColor(LIGHT),
        place(side, top + 36., rest, 42.),
    ));
    for (piece, label, up) in [(Piece::Born, born, 50.), (Piece::Chance, chance, 24.)] {
        parent
            .spawn((
                host,
                piece,
                Button,
                place(side, top + wide - up, rest, 22.),
                round(5.),
                BackgroundColor(LINE),
            ))
            .with_children(|b| {
                b.spawn((text(label, 11.), place(0., 4., rest, 14.)));
            });
    }
    for i in 0..QUICK {
        parent.spawn((
            host,
            Piece::Quick(i),
            Button,
            place(27. * i as f32, top + wide + 10., 24., 20.),
            round(5.),
            BackgroundColor(LINE),
        ));
    }
}

/// The wheel of the studio's page is as wide as this.
const WIDE: f32 = 156.;

pub fn spawn_wheel(mut commands: Commands, mut images: Option<ResMut<Assets<Image>>>) {
    commands
        .spawn((
            Host::Studio,
            Piece::Page,
            Node {
                display: Display::None,
                ..place(ORIGIN.x + X, ORIGIN.y + panel::TOP, WIDTH, height(WIDE))
            },
            ZIndex(9),
        ))
        .with_children(|page| build(page, Host::Studio, WIDE, images.as_deref_mut()));
}

pub(super) const HEIGHT: f32 = height(WIDE) + 8.;

/// Whose wheel is open, and who gets the colours.
fn host(
    editor: &Editor,
    creation: Option<&creation::Creation>,
    selection: &ResidentSelection,
    player: Option<&market::Player>,
) -> Option<(Host, CharacterId)> {
    if creation.is_some_and(|c| c.open) {
        Some((Host::World, direct::actor(player.map_or(0, |p| p.index))))
    } else if editor.open && editor.section == PAGE && !editor.eye_detail() {
        Some((Host::Studio, direct::actor(selection.0)))
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub fn mix(
    mut mixer: ResMut<Mixer>,
    mut editor: ResMut<Editor>,
    mut creation: Option<ResMut<creation::Creation>>,
    selection: Res<ResidentSelection>,
    player: Option<Res<market::Player>>,
    cast: Res<figure::Cast>,
    mut edits: ResMut<Edits>,
    time: Res<Time>,
    pieces: Query<(
        &Host,
        &Piece,
        Ref<Interaction>,
        Option<&RelativeCursorPosition>,
    )>,
) {
    let open = host(&editor, creation.as_deref(), &selection, player.as_deref());
    let Some((here, id)) = open else { return };
    let Some(&p) = cast.profiles.get(&id) else {
        return;
    };
    let dye = mixer.dye;
    let now = stands(p, dye);
    let mut next = None;
    for (whose, piece, press, grip) in &pieces {
        if *whose != here || *press != Interaction::Pressed {
            continue;
        }
        let part = |x: f32| (100. * x).round().clamp(0., 100.) as u8;
        let at = grip.and_then(|g| g.normalized);
        // A wheel and a bar are held; all else is pressed once.
        match (*piece, at) {
            (Piece::Disc, Some(at)) => {
                let v = (at - 0.5) * 2.;
                let hue = v.y.atan2(v.x).rem_euclid(TAU) / TAU;
                next = Some(sure([part(hue), part(v.length().min(1.)), now[2]]));
            }
            (Piece::Bar, Some(at)) => next = Some(sure([now[0], now[1], part(1. - at.y)])),
            _ if !press.is_changed() => {}
            (Piece::Chip(to), _) => {
                mixer.dye = to;
                if here == Host::Studio {
                    // Clothes are looked at on the whole of somebody.
                    editor.frame(to == Dye::Clothes);
                }
            }
            (Piece::Quick(i), _) => next = Some(STARTS[dye as usize][i]),
            (Piece::Born, _) => next = Some(UNDYED),
            (Piece::Chance, _) => {
                mixer.draws += 1;
                let salt = format!("dye {} {}", time.elapsed().as_nanos(), mixer.draws);
                let n = chronicles_mind::rand::hash_str(&salt);
                let some = |shift: u32| ((n >> shift) % 101) as u8;
                let strong = if dye == Dye::Skin {
                    some(20) / 2
                } else {
                    some(20)
                };
                next = Some(sure([some(4), strong, some(40)]));
            }
            _ => {}
        }
    }
    let at = dye.at();
    let Some(next) = next.filter(|n| p.sliders[at..at + 3] != *n) else {
        return;
    };
    if let (Host::World, Some(creation)) = (here, creation.as_deref_mut()) {
        creation.dye(dye, next);
    } else {
        let mut looks = p.sliders;
        looks[at..at + 3].copy_from_slice(&next);
        edits.0.insert(id, looks);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub fn draw_wheel(
    mixer: Res<Mixer>,
    editor: Res<Editor>,
    creation: Option<Res<creation::Creation>>,
    selection: Res<ResidentSelection>,
    player: Option<Res<market::Player>>,
    cast: Res<figure::Cast>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut pieces: Query<(
        &Host,
        &Piece,
        &mut Node,
        Option<&mut BackgroundColor>,
        Option<&mut Text>,
        Option<&mut TextColor>,
        Option<&ImageNode>,
    )>,
    mut last: Local<Option<(Option<Host>, Dye, Option<Profile>)>>,
) {
    let open = host(&editor, creation.as_deref(), &selection, player.as_deref());
    let p = open
        .as_ref()
        .and_then(|(_, id)| cast.profiles.get(id))
        .copied();
    let here = open.map(|o| o.0);
    let dye = mixer.dye;
    let state = (here, dye, p);
    if last.as_ref() == Some(&state) {
        return;
    }
    let before = last.replace(state);
    let mixed = p.map(|p| stands(p, dye));
    // What either picture was painted with.
    let same = |of: &dyn Fn(Profile) -> [u8; 4]| {
        before.is_some_and(|(whose, was, q)| whose == here && was == dye && q.map(of) == p.map(of))
    };
    let skin = |q: Profile| {
        dye == Dye::Lips
            && p.is_some_and(|p| figure::colour(p, Dye::Skin) != figure::colour(q, Dye::Skin))
    };
    let kept = before.and_then(|b| b.2).is_none_or(|q| !skin(q));
    let keep_disc = kept && same(&|q| [stands(q, dye)[2], 0, 0, 0]);
    let keep_bar = kept && same(&|q| [stands(q, dye)[0], stands(q, dye)[1], 0, 0]);
    for (&whose, &piece, mut node, back, text, ink, picture) in &mut pieces {
        if piece == Piece::Page {
            let to = if here == Some(whose) {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != to {
                node.display = to;
            }
            continue;
        }
        let (Some(p), Some(mix)) = (p.filter(|_| here == Some(whose)), mixed) else {
            continue;
        };
        let [hue, strong, light] = shares(mix);
        let fill = |c: Color| {
            if let Some(mut back) = back {
                back.set_if_neq(BackgroundColor(c));
            }
        };
        match piece {
            Piece::Page => {}
            Piece::Chip(of) => fill(if of == dye { GOLD } else { LINE }),
            Piece::Name(of) => {
                if let Some(mut ink) = ink {
                    ink.0 = if of == dye { INK } else { LIGHT };
                }
            }
            Piece::Swatch(of) => fill(paint(figure::colour(p, of))),
            Piece::Now => fill(paint(figure::colour(p, dye))),
            Piece::Quick(i) => fill(paint(figure::mixed(
                p,
                dye,
                shares(STARTS[dye as usize][i]),
            ))),
            Piece::Born => fill(if p.dyed(dye).is_none() { MUTED } else { LINE }),
            Piece::Chance => {}
            Piece::Numbers => {
                if let Some(mut text) = text {
                    let [a, b, c] = match whose {
                        Host::Studio => ["Hue", "Rich", "Light"],
                        Host::World => ["Rona", "Pekat", "Terang"],
                    };
                    let turn = (hue * 360.).round();
                    text.0 = format!("{a} {turn}\n{b} {}\n{c} {}", mix[1], mix[2]);
                }
            }
            Piece::Ring => {
                let at = Vec2::from_angle(hue * TAU) * strong * 50. + 50.;
                (node.left, node.top) = (Val::Percent(at.x), Val::Percent(at.y));
            }
            Piece::Notch => node.top = Val::Percent(100. * (1. - light)),
            Piece::Disc | Piece::Bar => {
                let wheel = piece == Piece::Disc;
                if if wheel { keep_disc } else { keep_bar } {
                    continue;
                }
                let target = images.as_deref_mut().zip(picture);
                if let Some(image) = target.and_then(|(all, node)| all.get_mut(&node.image)) {
                    image.data = Some(if wheel {
                        disc(p, dye, light)
                    } else {
                        bar(p, dye, [hue, strong, light])
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn someone() -> Profile {
        let engine = preview_engine(true);
        profile::generate(engine.world(), profile::SEED)[&direct::actor(1)]
    }

    #[test]
    fn the_wheel_shows_the_colour_that_somebody_gets() {
        let mut p = someone();
        for dye in Dye::ALL {
            let mix = sure([57, 60, 70]);
            p.sliders[dye.at()..dye.at() + 3].copy_from_slice(&mix);
            let got = figure::colour(p, dye);
            assert_eq!(got, figure::mixed(p, dye, shares(mix)));
            // The place on the picture that its ring lies on has that colour.
            let all = disc(p, dye, 0.70);
            let at = Vec2::from_angle(0.57 * TAU) * 0.60 * 64. + 64.;
            let i = (at.y as usize * DISC + at.x as usize) * 4;
            let want = Srgba::from(paint(got.min(Vec3::ONE)));
            for (k, c) in [want.red, want.green, want.blue].into_iter().enumerate() {
                let seen = f32::from(all[i + k]) / 255.;
                assert!((seen - c).abs() < 0.04, "{dye:?} {k}: {seen} for {c}");
            }
            assert_eq!(all.len(), DISC * DISC * 4);
        }
    }

    #[test]
    fn a_mixed_colour_is_never_taken_for_none() {
        let mut p = someone();
        for dye in Dye::ALL {
            assert_eq!(p.dyed(dye), None);
            let at = dye.at();
            p.sliders[at..at + 3].copy_from_slice(&sure(UNDYED));
            assert!(p.dyed(dye).is_some());
            assert!(STARTS[dye as usize].iter().all(|s| *s != UNDYED));
        }
    }

    #[test]
    fn skin_stays_the_colour_of_skin_all_round_the_wheel() {
        let p = someone();
        for hue in 0..20 {
            for light in 0..=10 {
                let c = figure::mixed(p, Dye::Skin, [hue as f32 / 20., 1., light as f32 / 10.]);
                assert!(c.is_finite() && c.min_element() > 0.);
                assert!(c.x > c.z * 0.75, "blue skin at {hue}: {c}");
            }
        }
    }
}
