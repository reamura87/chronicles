//! How a conversation looks. As the world stops, the camera swoops from the
//! isometric view to a shot over the player's shoulder, the background
//! falls out of focus, colour drains a little, dark bars close in and the
//! edges glow with the listener's mood. A quiet panel at the bottom holds
//! the talk; F1 opens a debug panel with what the mind made of each line.
//! Nothing here enters the simulation or a save.
use super::*;
use crate::daylight::SKY_RADIUS;
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::dof::{DepthOfField, DepthOfFieldMode};
use bevy::pbr::{CascadeShadowConfig, CascadeShadowConfigBuilder};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::ColorGrading;
use bevy::window::PrimaryWindow;
use bevy::winit::{UpdateMode, WinitSettings};
use chronicles_mind::dialogue::perform::Cue;
use chronicles_mind::soul::Emotion;
use chronicles_mind::wits;
use water_view::mirror::MainCamera;

const INK: Color = Color::srgba(0.02, 0.026, 0.03, 0.8);
const GOLD: Color = Color::srgb(0.96, 0.77, 0.46);
const PAPER: Color = Color::srgb(0.94, 0.93, 0.88);
const DIM: Color = Color::srgb(0.6, 0.65, 0.63);
/// The listener's face is framed with this vertical field of view.
const FOV: f32 = 0.62;
/// How far past the listener the settled shot shows the world, in metres.
const FOG_REACH: f32 = 56.;
/// Bevy's own far plane.
const FAR: f32 = 1000.;
/// From this depth the shot counts as settled.
const SETTLED: f32 = 0.99;

type Speakers<'w, 's> = Query<
    'w,
    's,
    (&'static ResidentVisual, &'static Transform),
    (With<figure::Pose>, Without<Camera3d>),
>;
type Lens<'a> = (
    Entity,
    &'a Transform,
    Option<&'a mut ColorGrading>,
    Option<&'a mut DepthOfField>,
);
type Piece<'a> = (
    &'a Bit,
    &'a mut Node,
    Option<&'a mut Visibility>,
    Option<&'a mut BackgroundColor>,
    Option<&'a mut BorderColor>,
    Option<&'a mut ImageNode>,
);
/// Each chip lasts this long, fading over its last second.
const CHIP: f32 = 4.5;

/// The camera shot of a conversation, worked out before the view syncs so
/// the reflections and the rain see the same camera.
#[derive(Resource, Default)]
pub(crate) struct Cut {
    /// The isometric camera and its view height as the conversation opened.
    from: Option<(Transform, f32)>,
    /// The camera this frame and its vertical field of view.
    pub shot: Option<(Transform, f32)>,
    /// Distance from the camera to the listener's face.
    focus: f32,
    /// How far the shot is from the isometric camera, for the fog.
    distance: f32,
    iso: f32,
    /// The far plane: nothing past the fog's end is drawn.
    pub far: f32,
    graded: bool,
    /// The sun's shadow cascades from before the shot settled.
    shadows: Option<CascadeShadowConfig>,
}

/// Every piece of the overlay, so one query can drive them all.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Bit {
    Veil,
    Vignette,
    Flash,
    Ripple,
    Top,
    Bottom,
    Panel,
    Speaker,
    MoodTag,
    Chip(usize),
    ChipText(usize),
    Earlier,
    Said,
    Gesture,
    Reply,
    Rule,
    Entry,
    Typed,
    Caret,
    Keys,
    VoiceNote,
    Debug,
    DebugText,
    Prompt,
    PromptPill,
    PromptKey,
    PromptKeyText,
    PromptText,
}

pub(crate) struct Scene;

impl Plugin for Scene {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cut>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                (
                    frame
                        .after(direct::follow)
                        .before(viewpoint::isolate)
                        .after(super::converse),
                    grade.after(viewpoint::lighting).after(daylight::illuminate),
                    (show, inspect, throttle).after(super::converse),
                ),
            );
    }
}

/// A square texture from a radial profile, white with alpha.
fn radial(size: u32, alpha: impl Fn(f32) -> f32) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2. - 1.;
            let v = (y as f32 + 0.5) / size as f32 * 2. - 1.;
            let a = alpha(u.hypot(v)).clamp(0., 1.);
            data.extend_from_slice(&[255, 255, 255, (a * 255.).round() as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn alpha(c: Color, a: f32) -> Color {
    c.with_alpha(c.alpha() * a)
}

fn font(size: f32) -> TextFont {
    TextFont {
        font_size: size,
        ..default()
    }
}

fn absolute() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..default()
    }
}

fn full() -> Node {
    Node {
        width: Val::Percent(100.),
        height: Val::Percent(100.),
        left: Val::Px(0.),
        top: Val::Px(0.),
        ..absolute()
    }
}

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let vignette = images.add(radial(256, |r| ease((r - 0.5) / 0.75).powf(1.4)));
    let ring = images.add(radial(256, |r| {
        let edge = 1. - ((r - 0.9) / 0.085).abs();
        let glow = 1. - ((r - 0.86) / 0.3).abs();
        edge.max(0.).powi(2) * 0.9 + glow.max(0.) * 0.25
    }));
    commands
        .spawn((Bit::Veil, full(), ZIndex(25), Visibility::Hidden))
        .with_children(|root| {
            root.spawn((
                Bit::Vignette,
                ImageNode::new(vignette).with_color(Color::NONE),
                full(),
            ));
            root.spawn((Bit::Flash, full(), BackgroundColor(Color::NONE)));
            root.spawn((
                Bit::Ripple,
                ImageNode::new(ring).with_color(Color::NONE),
                absolute(),
            ));
            for top in [true, false] {
                let place = if top {
                    Node {
                        top: Val::Px(0.),
                        ..absolute()
                    }
                } else {
                    Node {
                        bottom: Val::Px(0.),
                        ..absolute()
                    }
                };
                root.spawn((
                    if top { Bit::Top } else { Bit::Bottom },
                    Node {
                        width: Val::Percent(100.),
                        height: Val::Px(0.),
                        left: Val::Px(0.),
                        ..place
                    },
                    BackgroundColor(Color::NONE),
                ));
            }
            root.spawn((
                Bit::Panel,
                Node {
                    left: Val::Percent(18.),
                    width: Val::Percent(64.),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(Val::Px(22.), Val::Px(14.)),
                    row_gap: Val::Px(6.),
                    border: UiRect::all(Val::Px(1.)),
                    ..absolute()
                },
                BackgroundColor(Color::NONE),
                BorderColor(Color::NONE),
                BorderRadius::all(Val::Px(12.)),
            ))
            .with_children(|panel| {
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Bit::Speaker,
                            Text::new(""),
                            font(16.),
                            TextColor(Color::NONE),
                        ));
                        row.spawn((
                            Bit::MoodTag,
                            Text::new(""),
                            font(13.),
                            TextColor(Color::NONE),
                        ));
                        row.spawn(Node {
                            flex_grow: 1.,
                            ..default()
                        });
                        for k in 0..4 {
                            row.spawn((
                                Bit::Chip(k),
                                Node {
                                    padding: UiRect::axes(Val::Px(8.), Val::Px(2.)),
                                    display: Display::None,
                                    ..default()
                                },
                                BackgroundColor(Color::NONE),
                                BorderRadius::all(Val::Px(9.)),
                            ))
                            .with_children(|chip| {
                                chip.spawn((
                                    Bit::ChipText(k),
                                    Text::new(""),
                                    font(12.),
                                    TextColor(Color::NONE),
                                ));
                            });
                        }
                    });
                panel.spawn((
                    Bit::Earlier,
                    Text::new(""),
                    font(13.),
                    TextColor(Color::NONE),
                ));
                panel
                    .spawn((Bit::Said, Text::new(""), font(18.), TextColor(Color::NONE)))
                    .with_children(|said| {
                        said.spawn((
                            Bit::Gesture,
                            TextSpan::new(""),
                            font(15.),
                            TextColor(Color::NONE),
                        ));
                        said.spawn((
                            Bit::Reply,
                            TextSpan::new(""),
                            font(18.),
                            TextColor(Color::NONE),
                        ));
                    });
                panel.spawn((
                    Bit::Rule,
                    Node {
                        height: Val::Px(1.),
                        width: Val::Percent(100.),
                        margin: UiRect::vertical(Val::Px(3.)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ));
                panel
                    .spawn((
                        Bit::Entry,
                        Text::new("> "),
                        font(16.),
                        TextColor(Color::NONE),
                    ))
                    .with_children(|entry| {
                        entry.spawn((
                            Bit::Typed,
                            TextSpan::new(""),
                            font(16.),
                            TextColor(Color::NONE),
                        ));
                        entry.spawn((
                            Bit::Caret,
                            TextSpan::new("_"),
                            font(16.),
                            TextColor(Color::NONE),
                        ));
                    });
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .with_children(|foot| {
                        foot.spawn((Bit::Keys, Text::new(""), font(11.), TextColor(Color::NONE)));
                        foot.spawn((
                            Bit::VoiceNote,
                            Text::new(""),
                            font(11.),
                            TextColor(Color::NONE),
                        ));
                    });
            });
            root.spawn((
                Bit::Debug,
                Node {
                    top: Val::Percent(8.),
                    right: Val::Px(12.),
                    width: Val::Px(500.),
                    padding: UiRect::all(Val::Px(12.)),
                    display: Display::None,
                    ..absolute()
                },
                BackgroundColor(Color::srgba(0.008, 0.012, 0.016, 0.86)),
                BorderRadius::all(Val::Px(8.)),
            ))
            .with_children(|debug| {
                debug.spawn((
                    Bit::DebugText,
                    Text::new(""),
                    font(11.),
                    TextColor(Color::srgb(0.7, 0.9, 0.78)),
                ));
            });
        });
    commands
        .spawn((
            Bit::Prompt,
            Node {
                width: Val::Px(260.),
                justify_content: JustifyContent::Center,
                ..absolute()
            },
            ZIndex(24),
            Visibility::Hidden,
        ))
        .with_children(|prompt| {
            prompt
                .spawn((
                    Bit::PromptPill,
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.),
                        padding: UiRect::axes(Val::Px(10.), Val::Px(5.)),
                        ..default()
                    },
                    BackgroundColor(INK),
                    BorderRadius::all(Val::Px(14.)),
                ))
                .with_children(|pill| {
                    pill.spawn((
                        Bit::PromptKey,
                        Node {
                            padding: UiRect::axes(Val::Px(6.), Val::Px(1.)),
                            border: UiRect::all(Val::Px(1.)),
                            ..default()
                        },
                        BorderColor(GOLD),
                        BorderRadius::all(Val::Px(4.)),
                    ))
                    .with_children(|key| {
                        key.spawn((
                            Bit::PromptKeyText,
                            Text::new("Enter"),
                            font(11.),
                            TextColor(GOLD),
                        ));
                    });
                    pill.spawn((Bit::PromptText, Text::new(""), font(13.), TextColor(PAPER)));
                });
        });
}

/// Faces the debug panel and the studio can show: every cue but the
/// head's nod and shake.
pub(crate) const FACES: [Cue; 27] = {
    let mut out = [Cue::Calm; 27];
    let (mut i, mut k) = (0, 0);
    while i < Cue::ALL.len() {
        if !matches!(Cue::ALL[i], Cue::Nod | Cue::Shake) {
            out[k] = Cue::ALL[i];
            k += 1;
        }
        i += 1;
    }
    out
};

pub(super) fn face_name(cue: Cue) -> String {
    format!("{} ({})", cue.name().get(Lang::Id), cue.key())
}

/// A face by its name in either language, a word for it, or the stance or
/// feeling it shows.
pub(super) fn face_named(name: &str) -> Option<Cue> {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    let named = |c: &Cue| c.key() == name || c.name().get(Lang::Id) == name;
    let begins = |c: &Cue| c.key().starts_with(&name) || c.name().get(Lang::Id).starts_with(&name);
    FACES
        .iter()
        .copied()
        .find(named)
        .or_else(|| Cue::parse(&name).map(|(c, _)| c).filter(|c| !c.gesture()))
        .or_else(|| FACES.iter().copied().find(begins))
        .or_else(|| {
            mood::STANCES
                .iter()
                .find(|s| mood::label(**s) == name || format!("{s:?}").to_lowercase() == name)
                .map(|s| Cue::of_stance(*s).0)
        })
        .or_else(|| {
            Emotion::ALL
                .iter()
                .find(|e| {
                    e.name().get(Lang::Id) == name
                        || e.name().get(Lang::En) == name
                        || format!("{e:?}").to_lowercase() == name
                })
                .map(|e| Cue::of_emotion(*e))
        })
}

/// Choose the shot: over the player's right shoulder onto the listener's
/// face, reached by a swoop from the isometric camera that starts as a far
/// telephoto lens matching the orthographic view, so the cut is seamless.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn frame(
    talk: Res<Talk>,
    player: Res<market::Player>,
    control: Res<direct::Control>,
    roots: Speakers,
    camera: Query<(&Transform, &Projection), MainCamera>,
    mut cut: ResMut<Cut>,
) {
    let (Some(s), true) = (talk.session.as_ref(), talk.depth > 0.) else {
        cut.from = None;
        cut.shot = None;
        return;
    };
    let at = |i: usize| {
        roots
            .iter()
            .find(|(r, _)| r.0 == direct::actor(i))
            .map(|(_, t)| (t.translation, t.scale.y))
    };
    let (Some((me, my_scale)), Some((them, their_scale))) = (at(player.index), at(s.partner))
    else {
        return;
    };
    if cut.from.is_none() {
        let Ok((t, lens)) = camera.single() else {
            return;
        };
        let height = match lens {
            Projection::Orthographic(o) => o.area.height().max(1.),
            Projection::Perspective(p) => 2. * 20. * (p.fov * 0.5).tan(),
            _ => 10.,
        };
        cut.from = Some((*t, height));
    }
    let Some((from, height)) = cut.from else {
        return;
    };
    // The shot at rest.
    let across = (them - me).xz();
    let ahead = if across.length() > 0.05 {
        across.normalize()
    } else {
        Vec2::Y
    };
    let forward = Vec3::new(ahead.x, 0., ahead.y);
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let face = them + Vec3::Y * 1.5 * their_scale;
    let gap = across.length().clamp(0.6, 2.6);
    let mut eye = me - forward * (1.0 + 0.18 * gap) + right * 0.78 + Vec3::Y * 1.78 * my_scale;
    // A slow push toward the listener keeps the frozen frame alive.
    eye += (face - eye).normalize_or_zero() * (s.age * 0.03).min(0.22);
    eye.y = eye.y.max(control.floor(eye.x, eye.z, true) + 0.45);
    let look = face.lerp(me + Vec3::Y * 1.55 * my_scale, 0.1) - Vec3::Y * 0.04;
    let rest = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let near = eye.distance(look);
    // The isometric camera, seen as a telephoto lens from far behind.
    let back = *from.forward();
    let depth_of_view = (look - from.translation).dot(back).max(1.);
    let far = depth_of_view + 55.;
    let start = from.translation + back * depth_of_view;
    let k = ease(talk.depth);
    let (yaw0, pitch0, _) = from.rotation.to_euler(EulerRot::YXZ);
    let (yaw1, pitch1, _) = rest.rotation.to_euler(EulerRot::YXZ);
    let turn = (yaw1 - yaw0).sin().atan2((yaw1 - yaw0).cos());
    let rotation = Quat::from_euler(
        EulerRot::YXZ,
        yaw0 + turn * k,
        pitch0 + (pitch1 - pitch0) * k,
        0.,
    );
    let distance = (far.ln() + (near.ln() - far.ln()) * k).exp();
    let view_height =
        ((height).ln() + ((2. * near * (FOV * 0.5).tan()).ln() - height.ln()) * k).exp();
    let target = start.lerp(look, k);
    let eye = target - rotation * Vec3::NEG_Z * distance;
    let fov = 2. * (view_height * 0.5 / distance).atan();
    cut.shot = Some((
        Transform::from_translation(eye).with_rotation(rotation),
        fov,
    ));
    cut.focus = eye.distance(face);
    cut.distance = distance;
    cut.iso = depth_of_view;
    // Only the settled shot cuts the world short; the swoop keeps it all.
    cut.far = if talk.depth >= SETTLED {
        distance + FOG_REACH + 4.
    } else {
        FAR
    };
}

/// Fog, focus, colour and a soft key light for the conversation shot.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn grade(
    mut commands: Commands,
    talk: Res<Talk>,
    mut cut: ResMut<Cut>,
    mut fog: Query<&mut DistanceFog, MainCamera>,
    mut cameras: Query<Lens, MainCamera>,
    fill: Query<Entity, With<viewpoint::PortraitFill>>,
    mut lights: Query<(&mut DirectionalLight, &mut Transform), Without<Camera3d>>,
    (mut sun, mut sky, clear): (
        Query<&mut CascadeShadowConfig, With<daylight::KeyLight>>,
        Query<
            &mut Transform,
            (
                With<MeshMaterial3d<daylight::Sky>>,
                Without<DirectionalLight>,
                Without<Camera3d>,
            ),
        >,
        Res<ClearColor>,
    ),
) {
    let settled = talk.depth >= SETTLED && cut.shot.is_some();
    // The sky dome follows the camera; it shrinks to sit just inside the
    // settled shot's far plane, behind the fog, so the sky still shows.
    if let Ok(mut dome) = sky.single_mut() {
        let scale = if settled {
            (cut.far - 1.) / SKY_RADIUS
        } else {
            1.
        };
        if dome.scale.x != scale {
            dome.scale = Vec3::splat(scale);
        }
    }
    // Once the shot settles, the sun's shadows reach only as far as the shot
    // can see, so the graphics card draws far fewer of them.
    if let Ok(mut config) = sun.single_mut() {
        if settled && cut.shadows.is_none() {
            cut.shadows = Some(config.clone());
            *config = CascadeShadowConfigBuilder {
                num_cascades: 2,
                minimum_distance: 0.1,
                first_cascade_far_bound: 6.,
                maximum_distance: 36.,
                overlap_proportion: 0.2,
            }
            .build();
        } else if !settled && let Some(old) = cut.shadows.take() {
            *config = old;
        }
    }
    let Ok((camera, view, grading, focus)) = cameras.single_mut() else {
        return;
    };
    let k = ease(talk.depth);
    if cut.shot.is_none() || k <= 0. {
        if focus.is_some() {
            commands.entity(camera).remove::<DepthOfField>();
        }
        if std::mem::take(&mut cut.graded)
            && let Some(mut grading) = grading
        {
            grading.global.post_saturation = 1.;
            grading.global.exposure = 0.;
            grading.global.temperature = 0.;
        }
        return;
    }
    if let Ok(mut fog) = fog.single_mut() {
        // At the start the fog sits where the isometric view had it. It
        // closes before the far plane and thickens fully, so the world the
        // shot leaves undrawn is hidden.
        let start = cut.distance + (29. - cut.iso) * (1. - k) + 5. * k;
        let near = (start + 72.).min(cut.distance + FOG_REACH).max(start + 8.);
        let end = start + 72. + (near - start - 72.) * k;
        fog.falloff = FogFalloff::Linear { start, end };
        // Past its end the fog becomes the sky's own horizon colour.
        let thin = fog.color.to_linear();
        let horizon = clear.0.to_linear();
        fog.color = Color::LinearRgba(LinearRgba {
            red: thin.red + (horizon.red - thin.red) * k,
            green: thin.green + (horizon.green - thin.green) * k,
            blue: thin.blue + (horizon.blue - thin.blue) * k,
            alpha: thin.alpha + (1. - thin.alpha) * k,
        });
    }
    let stops = 40. + (2.4 - 40.) * k * k;
    match focus {
        Some(mut f) => {
            f.focal_distance = cut.focus;
            f.aperture_f_stops = stops;
        }
        None => {
            commands.entity(camera).insert(DepthOfField {
                mode: DepthOfFieldMode::Gaussian,
                focal_distance: cut.focus,
                aperture_f_stops: stops,
                max_circle_of_confusion_diameter: 28.,
                ..default()
            });
        }
    }
    if let Some(mut grading) = grading {
        grading.global.post_saturation = 1. - 0.24 * k;
        grading.global.exposure = -0.06 * k;
        grading.global.temperature = -0.05 * k;
        cut.graded = true;
    }
    if let Ok(id) = fill.single()
        && let Ok((mut light, mut transform)) = lights.get_mut(id)
    {
        light.illuminance = 2400. * k;
        transform.rotation =
            view.rotation * Quat::from_rotation_y(0.42) * Quat::from_rotation_x(0.12);
    }
}

/// While the voice thinks and writes, draw at 24 frames a second so the
/// graphics card has room for the model. The world is still and the shot
/// barely moves, so nothing is lost.
fn throttle(talk: Res<Talk>, settings: Option<ResMut<WinitSettings>>) {
    let Some(mut settings) = settings else { return };
    let working = talk.session.as_ref().is_some_and(|s| s.working());
    let mode = if working {
        UpdateMode::reactive_low_power(std::time::Duration::from_millis(42))
    } else {
        UpdateMode::Continuous
    };
    if settings.focused_mode != mode {
        settings.focused_mode = mode;
    }
}

fn dots(t: f32) -> &'static str {
    ["", ".", "..", "..."][((t * 2.6) as usize) % 4]
}

fn voice_note(state: &VoiceState) -> &'static str {
    match state {
        VoiceState::Idle => "",
        VoiceState::Starting => "AI lokal dimuat...",
        VoiceState::Ready(_) => "AI lokal",
        VoiceState::Off(_) => "balasan bawaan",
    }
}

/// Whether a change is good news for the player.
fn kind(label: &str, up: bool) -> bool {
    matches!(label, "takut" | "kesal") != up
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn show(
    talk: Res<Talk>,
    speech: Res<Speech>,
    time: Res<Time>,
    real: Option<Res<Time<Real>>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), MainCamera>,
    roots: Query<(&ResidentVisual, &Transform), With<figure::Pose>>,
    mut nodes: Query<Piece>,
    mut texts: Query<(&Bit, &mut Text, &mut TextColor)>,
    mut spans: Query<(&Bit, &mut TextSpan, &mut TextColor), Without<Text>>,
) {
    let clock = real.map_or(time.elapsed_secs(), |r| r.elapsed_secs());
    let (width, height) = windows
        .single()
        .map_or((1280., 720.), |w| (w.width(), w.height()));
    let k = ease(talk.depth);
    let s = talk.session.as_ref();
    let head = |i: usize| {
        let (c, g) = camera.single().ok()?;
        let (_, t) = roots.iter().find(|(r, _)| r.0 == direct::actor(i))?;
        c.world_to_viewport(g, t.translation + Vec3::Y * 2.0 * t.scale.y)
            .ok()
    };
    let tint = mood::tint(s.and_then(|s| s.mood()));
    let age = s.map_or(9., |s| s.age);
    let ripple_at = s
        .and_then(|s| head(s.partner))
        .unwrap_or(Vec2::new(width * 0.5, height * 0.45));
    // Someone coming over to ask is marked as they come.
    let near_at = talk
        .near
        .or(talk.caller)
        .filter(|_| s.is_none())
        .and_then(head);
    for (bit, mut node, visibility, background, border, image) in &mut nodes {
        let show = |v: Option<Mut<Visibility>>, on: bool| {
            if let Some(mut v) = v {
                v.set_if_neq(if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        };
        match bit {
            Bit::Veil => show(visibility, k > 0.),
            Bit::Vignette => {
                if let Some(mut image) = image {
                    image.color = tint.with_alpha(0.92 * k);
                }
            }
            Bit::Flash => {
                if let Some(mut bg) = background {
                    bg.0 = Color::srgba(0.86, 0.93, 1., 0.2 * (1. - age / 0.28).max(0.));
                }
            }
            Bit::Ripple => {
                let t = ease(age / 0.9);
                let size = 40. + t * width.max(height) * 1.7;
                node.width = Val::Px(size);
                node.height = Val::Px(size);
                node.left = Val::Px(ripple_at.x - size * 0.5);
                node.top = Val::Px(ripple_at.y - size * 0.5);
                if let Some(mut image) = image {
                    image.color = Color::srgba(0.82, 0.9, 1., 0.55 * (1. - t));
                }
            }
            Bit::Top | Bit::Bottom => {
                node.height = Val::Px(height * 0.065 * k);
                if let Some(mut bg) = background {
                    bg.0 = Color::srgba(0., 0., 0., k);
                }
            }
            Bit::Panel => {
                node.bottom = Val::Px(height * 0.085 + (1. - k) * 26.);
                if let Some(mut bg) = background {
                    bg.0 = alpha(INK, k);
                }
                if let Some(mut b) = border {
                    b.0 = alpha(GOLD.with_alpha(0.2), k);
                }
            }
            Bit::Rule => {
                if let Some(mut bg) = background {
                    bg.0 = alpha(GOLD.with_alpha(0.14), k);
                }
            }
            Bit::Chip(i) => {
                let chip = s.and_then(|s| s.chips.get(*i));
                node.display = if chip.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if let (Some(chip), Some(mut bg)) = (chip, background) {
                    let fade = k * (CHIP - chip.age).clamp(0., 1.) * (chip.age / 0.25).min(1.);
                    let tone = if kind(chip.label, chip.up) {
                        Color::srgba(0.34, 0.25, 0.1, 0.9)
                    } else {
                        Color::srgba(0.32, 0.08, 0.08, 0.9)
                    };
                    bg.0 = alpha(tone, fade);
                }
            }
            Bit::Debug => {
                node.display = if talk.debug && s.is_some() {
                    Display::Flex
                } else {
                    Display::None
                }
            }
            Bit::Prompt => {
                show(visibility, near_at.is_some() || talk.notice.is_some());
                let at = near_at.unwrap_or(Vec2::new(width * 0.5, height * 0.6));
                node.left = Val::Px(at.x - 130.);
                node.top = Val::Px(at.y - 34.);
            }
            Bit::PromptKey => {
                node.display = if near_at.is_some() && talk.near.is_some() {
                    Display::Flex
                } else {
                    Display::None
                }
            }
            _ => {}
        }
    }
    let Some(s) = s else {
        for (bit, mut text, _) in &mut texts {
            if *bit == Bit::PromptText {
                let line = match (&talk.notice, talk.near, talk.caller) {
                    (Some((note, _)), _, _) => note.clone(),
                    (None, Some(i), Some(c)) if i == c => {
                        format!("{} ingin bicara denganmu", RESIDENTS[i].name)
                    }
                    (None, Some(i), _) => format!("Bicara dengan {}", RESIDENTS[i].name),
                    (None, None, Some(c)) => format!("{} menghampirimu", RESIDENTS[c].name),
                    _ => String::new(),
                };
                if text.0 != line {
                    text.0 = line;
                }
            }
        }
        return;
    };
    let last = s.log.last();
    let reply = last.filter(|e| e.npc);
    let earlier = match last {
        Some(e) if e.npc => s
            .log
            .iter()
            .rev()
            .nth(1)
            .map(|e| format!("Kamu:  {}", e.text)),
        Some(e) => Some(format!("Kamu:  {}", e.text)),
        None => Some(s.intro.clone()),
    }
    .unwrap_or_default();
    let thinking = s.thinking();
    let placeholder = if thinking.is_some() {
        format!("{} sedang menjawab", s.name)
    } else if s.ended {
        "Percakapan selesai. Enter atau Esc untuk pergi.".to_owned()
    } else {
        format!("Ketik sesuatu untuk {}, lalu Enter", s.name)
    };
    let mood_word = match s.mood() {
        _ if s.pondering() => "berpikir".to_owned(),
        Some(stance) => mood::label(stance).to_owned(),
        None => "mendengarkan".to_owned(),
    };
    let keys = if reply.is_some_and(|e| !e.done()) {
        "Enter lewati    Esc selesai    F1 debug"
    } else {
        "Enter kirim    Esc selesai    F1 debug"
    };
    for (bit, mut text, mut color) in &mut texts {
        let (line, tone) = match bit {
            Bit::Speaker => (s.name.to_uppercase(), GOLD),
            Bit::MoodTag => (mood_word.clone(), DIM),
            Bit::Earlier => (earlier.clone(), DIM.with_alpha(0.85)),
            Bit::Said => (String::new(), PAPER),
            Bit::Entry => ("> ".to_owned(), GOLD),
            Bit::Keys => (keys.to_owned(), DIM.with_alpha(0.8)),
            Bit::VoiceNote => (voice_note(&speech.state()).to_owned(), DIM.with_alpha(0.8)),
            Bit::ChipText(i) => match s.chips.get(*i) {
                Some(chip) => {
                    let fade = (CHIP - chip.age).clamp(0., 1.) * (chip.age / 0.25).min(1.);
                    let tone = if kind(chip.label, chip.up) {
                        GOLD
                    } else {
                        Color::srgb(1., 0.72, 0.68)
                    };
                    (
                        format!("{} {}", if chip.up { "+" } else { "-" }, chip.label),
                        tone.with_alpha(fade),
                    )
                }
                None => (String::new(), Color::NONE),
            },
            Bit::PromptText => (String::new(), PAPER),
            _ => continue,
        };
        if text.0 != line {
            text.0 = line;
        }
        color.set_if_neq(TextColor(alpha(tone, k)));
    }
    let caret_on = thinking.is_none() && !s.ended && (clock * 1.8).fract() < 0.6;
    for (bit, mut span, mut color) in &mut spans {
        let (line, tone) = match bit {
            Bit::Gesture => match (reply, thinking) {
                (Some(e), None) if !e.gesture.is_empty() => (format!("({}) ", e.gesture), DIM),
                _ => (String::new(), DIM),
            },
            Bit::Reply => match (reply, thinking) {
                (_, Some(t)) => (dots(t).to_owned(), DIM),
                (Some(e), None) => (e.spoken(), PAPER),
                (None, None) => (String::new(), PAPER),
            },
            Bit::Typed if s.input.is_empty() => (placeholder.clone(), DIM.with_alpha(0.7)),
            Bit::Typed => (s.input.clone(), PAPER),
            Bit::Caret => ("_".to_owned(), if caret_on { GOLD } else { Color::NONE }),
            _ => continue,
        };
        if span.0 != line {
            span.0 = line;
        }
        color.set_if_neq(TextColor(alpha(tone, k)));
    }
}

/// The debug panel: what the mind made of the last line, the listener's
/// feelings and regard for the player, the live face and the voice.
fn inspect(
    talk: Res<Talk>,
    speech: Res<Speech>,
    folk: Res<folk::Folk>,
    player: Res<market::Player>,
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut texts: Query<(&Bit, &mut Text)>,
) {
    let (Some(s), true) = (talk.session.as_ref(), talk.debug) else {
        return;
    };
    let society = &folk.society;
    let npc = folk.mind(s.partner);
    let me = folk.mind(player.index);
    let mut out = vec!["CONVERSATION DEBUG   F1 hides".to_owned()];
    out.push(match speech.state() {
        VoiceState::Idle => "voice    not started".to_owned(),
        VoiceState::Starting => "voice    loading the local model".to_owned(),
        VoiceState::Ready(at) => format!("voice    ready  {at}"),
        VoiceState::Off(why) => format!("voice    off: {}", plain(&why)),
    });
    if let Some(p) = society.get(npc) {
        out.push(format!(
            "listener {}  age {}  {}  at {}",
            p.name,
            p.age(society.date),
            p.doing.name().get(Lang::En),
            p.place.name(society.era).get(Lang::En)
        ));
        let feeling = p.affect.dominant().map_or_else(
            || "calm".to_owned(),
            |(e, v)| format!("{} {:.2}", e.name().get(Lang::En), v),
        );
        out.push(format!(
            "feeling  {feeling}   valence {:+.2}   stress {:.2}",
            p.affect.valence(),
            p.affect.stress
        ));
        if let Some(b) = p.bonds.get(me) {
            out.push(format!(
                "regard   affection {:+.2}  respect {:+.2}  trust {:.2}  fear {:.2}  resentment {:.2}  familiarity {:.2}",
                b.affection,
                b.respect,
                b.trust(),
                b.fear,
                b.resentment,
                b.familiarity
            ));
        }
    }
    if let Some((_, pose)) = poses.iter().find(|(r, _)| r.0 == direct::actor(s.partner)) {
        let f = pose.face;
        out.push(format!(
            "face     smile {:+.2} open {:.2} brow {:+.2} inner {:+.2} lids {:+.2} squint {:.2} skew {:+.2} gaze {:+.1},{:+.1}",
            f.smile, f.open, f.brow, f.inner, f.lids, f.squint, f.skew, f.gaze.x, f.gaze.y
        ));
    }
    let wit = match wits::Wit::of(s.quick) {
        wits::Wit::Slow => "slow",
        wits::Wit::Ordinary => "ordinary",
        wits::Wit::Sharp => "sharp",
    };
    let arrived = |t: Option<f32>| t.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s"));
    out.push(format!(
        "mind     quickness {:.2} ({wit})   thinks {:.1} s   speaks {:.0} letters/s{}",
        s.quick,
        s.pause,
        s.pace,
        s.timing()
            .map_or_else(String::new, |(heard, whole)| format!(
                "   first words {}   whole {}",
                arrived(heard),
                arrived(whole)
            ))
    ));
    out.push(format!(
        "scene    depth {:.2}   patience {:.1}{}",
        talk.depth,
        s.patience(),
        s.thinking()
            .map_or_else(String::new, |t| format!("   thinking {t:.1} s"))
    ));
    let act = s.act;
    out.push(match s.preview {
        Some((cue, showing)) => format!("face     preview {} #{showing}", face_name(cue)),
        None => format!(
            "face     {} {:.2}{}   showing #{}   openness {:.2}",
            face_name(act.cue),
            act.strength,
            act.tint.map_or_else(String::new, |(cue, k)| format!(
                " over {} {k:.2}",
                cue.key()
            )),
            act.variant,
            s.show
        ),
    });
    if !s.info.is_empty() {
        out.push("-- last line --".to_owned());
        out.extend(s.info.iter().cloned());
    }
    if s.show_moment && !s.moment.is_empty() {
        out.push("-- brief for the voice --".to_owned());
        out.push(plain(&s.moment).chars().take(900).collect());
    }
    out.push("/e [name] [n] or off face   /suara voice on or off   /prompt voice brief".to_owned());
    let line = out.join("\n");
    for (bit, mut text) in &mut texts {
        if *bit == Bit::DebugText && text.0 != line {
            text.0.clone_from(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The render systems do not run in the other tests; at least check
    /// that Bevy accepts their queries side by side.
    #[test]
    fn the_shot_systems_ask_for_disjoint_data() {
        let mut world = World::new();
        let mut systems: Vec<Box<dyn System<In = (), Out = ()>>> = vec![
            Box::new(IntoSystem::into_system(frame)),
            Box::new(IntoSystem::into_system(grade)),
            Box::new(IntoSystem::into_system(throttle)),
            Box::new(IntoSystem::into_system(show)),
            Box::new(IntoSystem::into_system(inspect)),
        ];
        for system in &mut systems {
            system.initialize(&mut world);
        }
    }

    #[test]
    fn debug_faces_are_found_by_name_in_either_language() {
        assert_eq!(face_named("marah"), Some(Cue::Angry));
        assert_eq!(face_named("angry"), Some(Cue::Angry));
        assert_eq!(face_named("sedih"), Some(Cue::Sad));
        assert_eq!(face_named("tertawa"), Some(Cue::Laugh));
        assert_eq!(face_named("cemburu"), Some(Cue::Jealous));
        assert_eq!(face_named("hangat"), Some(Cue::Smile), "a stance");
        assert_eq!(face_named("grief"), Some(Cue::Cry), "a feeling");
        assert_eq!(face_named("berduka"), Some(Cue::Cry));
        assert_eq!(face_named("zzz"), None);
        assert!(FACES.iter().all(|c| !c.gesture()));
        let mut seen = FACES.to_vec();
        seen.dedup();
        assert_eq!(seen.len(), FACES.len());
    }

    #[test]
    fn overlay_textures_fade_from_clear_centre_to_dark_rim() {
        let image = radial(16, |r| ease((r - 0.5) / 0.75));
        let data = image.data.unwrap();
        let alpha = |x: usize, y: usize| data[(y * 16 + x) * 4 + 3];
        assert_eq!(alpha(8, 8), 0);
        assert!(alpha(0, 0) > 200);
    }
}
