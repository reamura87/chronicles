//! A small frame-time readout and a toggle for the information panel.
//! The panel starts hidden so the world is unobstructed; F6 or the corner
//! button shows it, and `--show-panel` starts with it open. Nothing here
//! touches the world, camera or lighting.
use super::*;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};

#[derive(Resource, Default)]
pub struct Panel {
    pub shown: bool,
}

#[derive(Component)]
struct Readout;

#[derive(Component)]
struct Toggle;

#[derive(Component)]
struct ToggleLabel;

#[derive(Component)]
struct SettingsToggle;

#[derive(Component)]
struct CreationToggle;

#[derive(Component)]
struct InventoryToggle;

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
                (show_panel, commit_panel).before(bevy::ui::UiSystem::Prepare),
            );
    }
}

const QUIET: Color = Color::srgba(0.90, 0.93, 0.88, 0.72);

fn label(shown: bool) -> &'static str {
    if shown { "Hide UI  F6" } else { "Show UI  F6" }
}

fn spawn(mut commands: Commands) {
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
            ZIndex(20),
        ))
        .with_children(|row| {
            row.spawn((
                Readout,
                Text::new(""),
                TextFont {
                    font_size: 12.,
                    ..default()
                },
                TextColor(QUIET),
            ));
            row.spawn((
                CreationToggle,
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(7.), Val::Px(3.)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.18, 0.12, 0.06, 0.72)),
            ))
            .with_children(|button| {
                button.spawn((
                    Text::new("Dunia Baru  F4"),
                    TextFont {
                        font_size: 12.,
                        ..default()
                    },
                    TextColor(QUIET),
                ));
            });
            row.spawn((
                InventoryToggle,
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(7.), Val::Px(3.)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.14, 0.12, 0.08, 0.72)),
            ))
            .with_children(|button| {
                button.spawn((
                    Text::new("Inventori  J"),
                    TextFont {
                        font_size: 12.,
                        ..default()
                    },
                    TextColor(QUIET),
                ));
            });
            row.spawn((
                SettingsToggle,
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(7.), Val::Px(3.)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.035, 0.045, 0.04, 0.55)),
            ))
            .with_children(|button| {
                button.spawn((
                    Text::new("Pengaturan  F1"),
                    TextFont {
                        font_size: 12.,
                        ..default()
                    },
                    TextColor(QUIET),
                ));
            });
            row.spawn((
                Toggle,
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(7.), Val::Px(3.)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.035, 0.045, 0.04, 0.55)),
            ))
            .with_children(|button| {
                button.spawn((
                    ToggleLabel,
                    Text::new(label(false)),
                    TextFont {
                        font_size: 12.,
                        ..default()
                    },
                    TextColor(QUIET),
                ));
            });
        });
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
    mut labels: Query<&mut Text, With<ToggleLabel>>,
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
    if panel.is_changed() {
        for mut text in &mut labels {
            text.0 = label(panel.shown).into();
        }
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
        text.0 = format!("{fps:.0} FPS   {ms:.1} ms   max {worst:.0} ms");
        if let (Some(day),Some(sound))=(day,volume) {
            let at=preview.as_deref().and_then(daylight::SunPreview::hour);
            let minutes=at.map_or_else(||(day.hour*60.) as u32, |h|u32::from(h)*60);
            let mode=if at.is_some() {"Sun locked  [ ]  End: live"} else {"Ins: noon"};
            let level=if sound.muted {"Off".to_owned()} else {format!("{}%",sound.percent)};
            let sky=weather.as_deref().map_or_else(String::new,weather::Weather::label);
            text.0=format!("{:02}:{:02}  {mode}   {sky}   Sound {level}  N  -/+     {}",minutes/60,minutes%60,text.0);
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
