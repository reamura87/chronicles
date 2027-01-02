//! A small frame-time readout and a toggle for the information panel.
//! The panel starts hidden so the world is unobstructed; F6 or the corner
//! button shows it, and `--show-panel` starts with it open. Nothing here
//! touches the world, camera or lighting.
use skin::{Drawn, Sign};

use super::*;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};

#[derive(Resource, Default)]
pub struct Panel {
    pub shown: bool,
}

/// Anchor for readouts below the rightmost button. Absolute children
/// follow this row without affecting the width of the toolbar.
#[derive(Component)]
pub(crate) struct Corner;

#[derive(Component)]
struct Readout;

#[derive(Component)]
struct Toggle;

/// The small pictures of the hour, the weather and the sound.
#[derive(Component, Clone, Copy)]
enum Status {
    Hour,
    Weather,
    Sound,
}

#[derive(Component)]
struct SettingsToggle;

#[derive(Component)]
struct CreationToggle;

#[derive(Component)]
struct InventoryToggle;

#[derive(Component)]
pub(crate) struct MapToggle;

/// The way to the nearest cave.
#[derive(Component)]
pub(crate) struct CaveToggle;

pub struct Overlay;

impl Plugin for Overlay {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
            app.add_plugins(FrameTimeDiagnosticsPlugin::default());
        }
        let shown = std::env::args().any(|arg| arg == "--show-panel");
        app.insert_resource(Panel { shown })
            .add_systems(Startup, spawn)
            .add_systems(Update, (toggle, readout))
            .add_systems(
                PostUpdate,
                (show_panel, commit_panel, picture_status).before(bevy::ui::UiSystem::Prepare),
            );
    }
}

pub(crate) fn pill() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(11.), Val::Px(4.)),
        column_gap: Val::Px(5.),
        align_items: AlignItems::Center,
        ..default()
    }
}

pub(crate) fn words(text: &str) -> impl Bundle + use<> {
    (
        Text::new(text),
        TextFont {
            font_size: 12.,
            ..default()
        },
        skin::Ink::Main,
    )
}

pub(crate) fn drawn(sign: Sign) -> impl Bundle {
    (
        Drawn(sign, skin::Ink::Main),
        Node {
            width: Val::Px(24.),
            height: Val::Px(24.),
            ..default()
        },
    )
}

fn spawn(mut commands: Commands, control: Option<Res<direct::Control>>) {
    if talk::films() {
        return;
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.),
                right: Val::Px(10.),
                column_gap: Val::Px(8.),
                align_items: AlignItems::Center,
                ..default()
            },
            Corner,
            ZIndex(20),
        ))
        .with_children(|row| {
            row.spawn((pill(), skin::Tone::Cap, BorderRadius::all(Val::Px(6.))))
                .with_children(|status| {
                    status.spawn((Status::Hour, drawn(Sign::Sun)));
                    status.spawn((Status::Weather, drawn(Sign::Cloud)));
                    status.spawn((Status::Sound, drawn(Sign::Sound)));
                    status.spawn((Readout, words("")));
                });
            let mut world = row.spawn((CreationToggle, Button, pill(), skin::Tone::Button));
            if terrain::solo() {
                world.insert(Node {
                    display: Display::None,
                    ..default()
                });
            }
            world.with_children(|b| {
                b.spawn(drawn(Sign::World));
                b.spawn(words("F4"));
            });
            if control.is_some() {
                row.spawn((MapToggle, Button, pill(), skin::Tone::Button))
                    .with_child(words("Peta [M]"));
            }
            row.spawn((InventoryToggle, Button, pill(), skin::Tone::Button))
                .with_children(|b| {
                    b.spawn(drawn(Sign::Bag));
                    b.spawn(words("J"));
                });
            row.spawn((CaveToggle, Button, pill(), skin::Tone::Button))
                .with_children(|b| {
                    b.spawn(drawn(Sign::Cave));
                    b.spawn(words("."));
                });
            row.spawn((SettingsToggle, Button, pill(), skin::Tone::Button))
                .with_children(|b| {
                    b.spawn(drawn(Sign::Gear));
                    b.spawn(words("F1"));
                });
            row.spawn((Toggle, Button, pill(), skin::Tone::Button))
                .with_children(|b| {
                    b.spawn(drawn(Sign::Eye));
                    b.spawn(words("F6"));
                });
        });
}

/// The sky and the sound, each as the picture that fits just now.
fn picture_status(
    day: Option<Res<daylight::Day>>,
    preview: Option<Res<daylight::SunPreview>>,
    weather: Option<Res<weather::Weather>>,
    volume: Option<Res<soundscape::Volume>>,
    mut all: Query<(&Status, &mut Drawn, &mut Node)>,
) {
    let hour = preview
        .as_deref()
        .and_then(daylight::SunPreview::hour)
        .map(f32::from)
        .or(day.map(|d| d.hour))
        .unwrap_or(12.);
    let light = if (6. ..18.).contains(&hour) {
        Sign::Sun
    } else {
        Sign::Moon
    };
    let clear = weather
        .as_ref()
        .is_none_or(|w| w.kind() == weather::Kind::Clear);
    for (status, mut drawn, mut node) in &mut all {
        // A clear sky is what the first picture shows.
        let display = if clear && matches!(status, Status::Weather) {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        let sign = match status {
            Status::Hour => light,
            Status::Weather => match weather.as_ref().map(|w| w.kind()) {
                Some(weather::Kind::Rain | weather::Kind::Storm) => Sign::Rain,
                Some(weather::Kind::Snow) => Sign::Snow,
                Some(weather::Kind::Cloud | weather::Kind::Fog) => Sign::Cloud,
                _ => light,
            },
            Status::Sound if volume.as_ref().is_some_and(|v| v.muted) => Sign::Mute,
            Status::Sound => Sign::Sound,
        };
        drawn.set_if_neq(Drawn(sign, skin::Ink::Main));
    }
}

#[allow(clippy::too_many_arguments)]
fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<&Interaction, (Changed<Interaction>, With<Toggle>)>,
    settings_btns: Query<&Interaction, (Changed<Interaction>, With<SettingsToggle>)>,
    inv_btns: Query<&Interaction, (Changed<Interaction>, With<InventoryToggle>)>,
    creation_btns: Query<&Interaction, (Changed<Interaction>, With<CreationToggle>)>,
    mut settings: Option<ResMut<settings::Settings>>,
    mut inventory: Option<ResMut<inventory::Inventory>>,
    mut creation: Option<ResMut<creation::Creation>>,
    mut panel: ResMut<Panel>,
) {
    if creation_btns.iter().any(|i| *i == Interaction::Pressed)
        && let Some(c) = creation.as_deref_mut()
        && (!c.open || c.has_started)
    {
        c.open = !c.open;
    }
    let creating = creation.as_deref().is_some_and(|c| c.open);
    if !creating
        && inv_btns.iter().any(|i| *i == Interaction::Pressed)
        && let Some(inv) = inventory.as_deref_mut()
    {
        inv.open = !inv.open;
    }
    if !creating
        && settings_btns.iter().any(|i| *i == Interaction::Pressed)
        && let Some(s) = settings.as_deref_mut()
    {
        s.open = !s.open;
    }
    let clicked = buttons.iter().any(|i| *i == Interaction::Pressed);
    if (!creating && keys.just_pressed(KeyCode::F6)) || clicked {
        panel.shown = !panel.shown;
    }
}

// Refresh four times a second so the readout itself costs no layout per frame.
// The worst frame of each window exposes hitches that an average hides.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn readout(
    store: Res<DiagnosticsStore>,
    day: Option<Res<daylight::Day>>,
    preview: Option<Res<daylight::SunPreview>>,
    weather: Option<Res<weather::Weather>>,
    volume: Option<Res<soundscape::Volume>>,
    panel: Res<Panel>,
    time: Res<Time<Real>>,
    mut window: Local<(f32, f32)>,
    mut text: Query<&mut Text, With<Readout>>,
) {
    let delta = time.delta_secs();
    window.0 += delta;
    window.1 = window.1.max(delta);
    if window.0 < 0.25 {
        return;
    }
    let worst = std::mem::take(&mut *window).1 * 1000.;
    let fps = store
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed());
    let ms = store
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed());
    if let (Some(fps), Some(ms), Ok(mut text)) = (fps, ms, text.single_mut()) {
        text.0 = format!("{fps:.0} FPS");
        // The words come with the panel; the pictures say the rest.
        if !panel.shown {
            return;
        }
        text.0 = format!("{fps:.0} FPS   {ms:.1} ms   max {worst:.0} ms");
        if let (Some(day), Some(sound)) = (day, volume) {
            let at = preview.as_deref().and_then(daylight::SunPreview::hour);
            let minutes = at.map_or_else(|| (day.hour * 60.) as u32, |h| u32::from(h) * 60);
            let mode = if at.is_some() {
                "Sun locked  [ ]  End: live"
            } else {
                "Ins: noon"
            };
            let level = if sound.muted {
                "Off".to_owned()
            } else {
                format!("{}%", sound.percent)
            };
            let sky = weather
                .as_deref()
                .map_or_else(String::new, weather::Weather::label);
            text.0 = format!(
                "{:02}:{:02}  {mode}   {sky}   Sound {level}  N  -/+     {}",
                minutes / 60,
                minutes % 60,
                text.0
            );
        }
    }
}

fn show_panel(
    panel: Res<Panel>,
    editor: Option<Res<studio::Editor>>,
    mut hud: Query<&mut Visibility, With<studio::HudBox>>,
) {
    let shown = panel.shown && !editor.is_some_and(|e| e.open);
    let next = if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut hud {
        v.set_if_neq(next);
    }
}

// Panel writers rebuild the string every frame without flagging a change.
// Re-shape the text only when it is visible and its content actually differs.
fn commit_panel(
    panel: Res<Panel>,
    mut last: Local<String>,
    mut texts: Query<&mut Text, With<SimulationHud>>,
) {
    if !panel.shown {
        return;
    }
    for mut text in &mut texts {
        if text.0 != *last {
            last.clone_from(&text.0);
            text.set_changed();
        }
    }
}
