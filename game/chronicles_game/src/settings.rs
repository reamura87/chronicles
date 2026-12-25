//! Interactive Settings Menu (`F1` or top-right button) with Render Distance,
//! Fog/Vista Clarity, LOD Quality preset, NPC-to-NPC interaction toggle, and
//! Audio Volume sliders. Saved automatically to `saves/settings.json`.

use super::*;
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const SETTINGS_PATH: &str = "saves/settings.json";
const TRACK_WIDTH: f32 = 210.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LodQuality {
    Low,
    #[default]
    Medium,
    High,
}

impl LodQuality {
    pub const ALL: [LodQuality; 3] = [LodQuality::Low, LodQuality::Medium, LodQuality::High];

    pub fn label_id(self) -> &'static str {
        match self {
            LodQuality::Low => "Performa",
            LodQuality::Medium => "Seimbang",
            LodQuality::High => "Tinggi",
        }
    }

    pub fn wood_radius(self) -> i32 {
        match self {
            LodQuality::Low => 1,
            LodQuality::Medium => 2,
            LodQuality::High => 3,
        }
    }

    pub fn canopy_radius(self) -> i32 {
        match self {
            LodQuality::Low => 2,
            LodQuality::Medium => 2,
            LodQuality::High => 4,
        }
    }

    pub fn near_canopy_radius(self) -> i32 {
        match self {
            LodQuality::Low => 0,
            LodQuality::Medium => 1,
            LodQuality::High => 2,
        }
    }

    pub fn shrub_radius(self) -> i32 {
        match self {
            LodQuality::Low => 1,
            LodQuality::Medium => 1,
            LodQuality::High => 2,
        }
    }

    /// Distance thresholds in metres for NPC LOD 0 -> 1 -> 2 -> 3 (culled).
    pub fn npc_tiers(self) -> [f32; 3] {
        match self {
            LodQuality::Low => [9.0, 20.0, 38.0],
            LodQuality::Medium => [12.0, 26.0, 52.0],
            LodQuality::High => [20.0, 42.0, 85.0],
        }
    }
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(skip)]
    pub open: bool,
    pub render_distance: f32,
    pub fog_clarity: f32,
    pub lod_quality: LodQuality,
    pub npc_chat_active: bool,
    pub neural_animation: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            open: false,
            render_distance: 120.0,
            fog_clarity: 0.85,
            lod_quality: LodQuality::Medium,
            npc_chat_active: true,
            neural_animation: true,
        }
    }
}

impl Settings {
    pub const MIN_RENDER_DISTANCE: f32 = 64.0;
    pub const MAX_RENDER_DISTANCE: f32 = 320.0;
    pub const MIN_CLARITY: f32 = 0.20;
    pub const MAX_CLARITY: f32 = 1.00;

    pub fn clamp(&mut self) {
        if !self.render_distance.is_finite() {
            self.render_distance = Self::default().render_distance;
        }
        if !self.fog_clarity.is_finite() {
            self.fog_clarity = Self::default().fog_clarity;
        }
        self.render_distance = self
            .render_distance
            .clamp(Self::MIN_RENDER_DISTANCE, Self::MAX_RENDER_DISTANCE);
        self.fog_clarity = self
            .fog_clarity
            .clamp(Self::MIN_CLARITY, Self::MAX_CLARITY);
    }

    pub fn chunk_radius(&self) -> i32 {
        ((self.render_distance / 36.0).round() as i32).clamp(2, 6)
    }

    pub fn fog_bounds(&self, focus: f32) -> (f32, f32) {
        let start = (self.render_distance * 0.42).max(focus + 8.0);
        let end = (self.render_distance * 1.15).max(start + 60.0);
        (start, end)
    }

    pub fn clear_fog_alpha(&self, base_alpha: f32) -> f32 {
        (base_alpha * (1.15 - 0.85 * self.fog_clarity)).clamp(0.10, 0.70)
    }

    pub fn camera_far(&self) -> f32 {
        (self.render_distance * 2.4).max(1000.0)
    }

    pub fn npc_cull_distance(&self) -> f32 {
        self.lod_quality.npc_tiers()[2].min(self.render_distance)
    }

    fn render_fraction(&self) -> f32 {
        ((self.render_distance - Self::MIN_RENDER_DISTANCE)
            / (Self::MAX_RENDER_DISTANCE - Self::MIN_RENDER_DISTANCE))
            .clamp(0.0, 1.0)
    }

    fn clarity_fraction(&self) -> f32 {
        ((self.fog_clarity - Self::MIN_CLARITY) / (Self::MAX_CLARITY - Self::MIN_CLARITY))
            .clamp(0.0, 1.0)
    }

    pub fn load_from_disk() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let Ok(raw) = fs::read_to_string(SETTINGS_PATH) else {
            return Self::default();
        };
        let mut s: Self = serde_json::from_str(&raw).unwrap_or_default();
        s.open = false;
        s.clamp();
        s
    }

    pub fn save_to_disk(&self) {
        if cfg!(test) {
            return;
        }
        let path = Path::new(SETTINGS_PATH);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}

/// Run condition mirroring `studio::closed` and `build::closed`.
pub(super) fn closed(settings: Option<Res<Settings>>) -> bool {
    !settings.is_some_and(|s| s.open)
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        let initial = Settings::load_from_disk();
        app.insert_resource(initial)
            .add_systems(Startup, spawn_menu)
            .add_systems(Update, (handle_input, sync_ui).chain());
    }
}

#[derive(Component)]
struct SettingsRoot;

#[derive(Component, Clone, Copy)]
enum SliderKind {
    RenderDistance,
    Clarity,
    Volume,
}

#[derive(Component, Clone, Copy)]
struct SliderFill(SliderKind);

#[derive(Component, Clone, Copy)]
struct SliderValue(SliderKind);

#[derive(Component, Clone, Copy)]
enum ActionBtn {
    Close,
    Reset,
    RenderStep(f32),
    ClarityStep(f32),
    VolumeStep(i16),
    ToggleMute,
    SetLod(LodQuality),
    ToggleNpcChat,
    ToggleNeuralAnim,
}

#[derive(Component, Clone, Copy)]
struct LodLabel(LodQuality);

#[derive(Component)]
struct NpcChatLabel;

#[derive(Component)]
struct NeuralAnimLabel;

#[derive(Component)]
struct MuteLabel;

const PANEL_BG: Color = Color::srgba(0.055, 0.068, 0.072, 0.94);
const BTN_BG: Color = Color::srgba(0.14, 0.17, 0.18, 0.95);
const BTN_ACTIVE: Color = Color::srgba(0.22, 0.50, 0.42, 0.98);
const TRACK_BG: Color = Color::srgba(0.13, 0.15, 0.16, 1.0);
const FILL_RENDER: Color = Color::srgba(0.28, 0.68, 0.58, 1.0);
const FILL_CLARITY: Color = Color::srgba(0.36, 0.62, 0.88, 1.0);
const FILL_VOLUME: Color = Color::srgba(0.84, 0.66, 0.30, 1.0);
const TEXT_MAIN: Color = Color::srgba(0.93, 0.95, 0.92, 1.0);
const TEXT_MUTED: Color = Color::srgba(0.76, 0.82, 0.78, 0.92);

fn spawn_menu(mut commands: Commands) {
    if talk::films() {
        return;
    }
    commands
        .spawn((
            SettingsRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.38)),
            Visibility::Hidden,
            ZIndex(60),
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        width: Val::Px(460.0),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(Val::Px(18.0)),
                        row_gap: Val::Px(12.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(8.0)),
                    BackgroundColor(PANEL_BG),
                    BorderColor(Color::srgba(0.45, 0.62, 0.56, 0.55)),
                ))
                .with_children(|card| {
                    // Header
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new("PENGATURAN  (F1 / Esc)"),
                            TextFont {
                                font_size: 16.0,
                                ..default()
                            },
                            TextColor(TEXT_MAIN),
                        ));
                        spawn_small_btn(row, "X", ActionBtn::Close, BTN_BG);
                    });

                    spawn_slider_row(
                        card,
                        "Jarak Pandang (Render Distance)",
                        SliderKind::RenderDistance,
                        FILL_RENDER,
                        ActionBtn::RenderStep(-16.0),
                        ActionBtn::RenderStep(16.0),
                    );
                    spawn_slider_row(
                        card,
                        "Kejernihan Pemandangan",
                        SliderKind::Clarity,
                        FILL_CLARITY,
                        ActionBtn::ClarityStep(-0.10),
                        ActionBtn::ClarityStep(0.10),
                    );

                    // LOD Quality
                    card.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn((
                            Text::new("Kualitas LOD (Optimalisasi)"),
                            TextFont {
                                font_size: 13.0,
                                ..default()
                            },
                            TextColor(TEXT_MUTED),
                        ));
                        col.spawn(Node {
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|row| {
                            for quality in LodQuality::ALL {
                                row.spawn((
                                    Button,
                                    ActionBtn::SetLod(quality),
                                    LodLabel(quality),
                                    Node {
                                        padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                                        ..default()
                                    },
                                    BorderRadius::all(Val::Px(4.0)),
                                    BackgroundColor(BTN_BG),
                                ))
                                .with_children(|btn| {
                                    btn.spawn((
                                        Text::new(quality.label_id()),
                                        TextFont {
                                            font_size: 12.5,
                                            ..default()
                                        },
                                        TextColor(TEXT_MAIN),
                                    ));
                                });
                            }
                        });
                    });

                    // NPC Interactions toggle
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new("Interaksi Antar NPC"),
                            TextFont {
                                font_size: 13.0,
                                ..default()
                            },
                            TextColor(TEXT_MUTED),
                        ));
                        row.spawn((
                            Button,
                            ActionBtn::ToggleNpcChat,
                            Node {
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(4.0)),
                            BackgroundColor(BTN_ACTIVE),
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                NpcChatLabel,
                                Text::new("Aktif"),
                                TextFont {
                                    font_size: 12.5,
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                        });
                    });

                    // Neural / LLM animation toggle (keeps procedural as base/fallback)
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new("Animasi Karakter"),
                            TextFont {
                                font_size: 13.0,
                                ..default()
                            },
                            TextColor(TEXT_MUTED),
                        ));
                        row.spawn((
                            Button,
                            ActionBtn::ToggleNeuralAnim,
                            Node {
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(4.0)),
                            BackgroundColor(BTN_ACTIVE),
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                NeuralAnimLabel,
                                Text::new("Neural / LLM"),
                                TextFont {
                                    font_size: 12.5,
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                        });
                    });

                    // Volume slider
                    spawn_slider_row(
                        card,
                        "Volume Suara",
                        SliderKind::Volume,
                        FILL_VOLUME,
                        ActionBtn::VolumeStep(-10),
                        ActionBtn::VolumeStep(10),
                    );
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::FlexEnd,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Button,
                            ActionBtn::ToggleMute,
                            Node {
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(4.0)),
                            BackgroundColor(BTN_BG),
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                MuteLabel,
                                Text::new("Bisu: Tidak"),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                        });
                    });

                    // Footer
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_small_btn(row, "Reset Default", ActionBtn::Reset, BTN_BG);
                        spawn_small_btn(row, "Tutup (Esc)", ActionBtn::Close, BTN_ACTIVE);
                    });
                });
        });
}

fn spawn_small_btn(parent: &mut ChildSpawnerCommands, label: &str, action: ActionBtn, bg: Color) {
    parent
        .spawn((
            Button,
            action,
            Node {
                padding: UiRect::axes(Val::Px(11.0), Val::Px(5.0)),
                ..default()
            },
            BorderRadius::all(Val::Px(4.0)),
            BackgroundColor(bg),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font_size: 12.5,
                    ..default()
                },
                TextColor(TEXT_MAIN),
            ));
        });
}

fn spawn_slider_row(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    kind: SliderKind,
    fill_color: Color,
    dec: ActionBtn,
    inc: ActionBtn,
) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(5.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|head| {
                head.spawn((
                    Text::new(title),
                    TextFont {
                        font_size: 13.0,
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));
                head.spawn((
                    SliderValue(kind),
                    Text::new(""),
                    TextFont {
                        font_size: 13.0,
                        ..default()
                    },
                    TextColor(TEXT_MAIN),
                ));
            });

            col.spawn(Node {
                width: Val::Percent(100.0),
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                spawn_small_btn(row, "-", dec, BTN_BG);
                row.spawn((
                    Button,
                    kind,
                    Node {
                        width: Val::Px(TRACK_WIDTH),
                        height: Val::Px(14.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(7.0)),
                    BackgroundColor(TRACK_BG),
                ))
                .with_children(|track| {
                    track.spawn((
                        SliderFill(kind),
                        Node {
                            width: Val::Percent(50.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BorderRadius::all(Val::Px(7.0)),
                        BackgroundColor(fill_color),
                    ));
                });
                spawn_small_btn(row, "+", inc, BTN_BG);
            });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn handle_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut settings: ResMut<Settings>,
    mut volume: Option<ResMut<soundscape::Volume>>,
    (editor, talk, creation): (
        Option<Res<studio::Editor>>,
        Option<Res<talk::Talk>>,
        Option<Res<creation::Creation>>,
    ),
    actions: Query<(&Interaction, &ActionBtn), Changed<Interaction>>,
    tracks: Query<(&Interaction, &SliderKind, &ComputedNode, &GlobalTransform)>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if editor.is_some_and(|e| e.open)
        || talk.is_some_and(|t| t.still())
        || creation.is_some_and(|c| c.open)
    {
        settings.open = false;
        return;
    }
    let mut dirty = false;
    if keys.just_pressed(KeyCode::F1) {
        settings.open = !settings.open;
    }
    if settings.open && keys.just_pressed(KeyCode::Escape) {
        settings.open = false;
        keys.clear_just_pressed(KeyCode::Escape);
        return;
    }
    if !settings.open {
        return;
    }

    for (interaction, action) in &actions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            ActionBtn::Close => {
                settings.open = false;
            }
            ActionBtn::Reset => {
                let was_open = settings.open;
                *settings = Settings {
                    open: was_open,
                    ..Settings::default()
                };
                if let Some(v) = volume.as_deref_mut() {
                    *v = soundscape::Volume::default();
                }
                dirty = true;
            }
            ActionBtn::RenderStep(delta) => {
                settings.render_distance += delta;
                settings.clamp();
                dirty = true;
            }
            ActionBtn::ClarityStep(delta) => {
                settings.fog_clarity += delta;
                settings.clamp();
                dirty = true;
            }
            ActionBtn::VolumeStep(delta) => {
                if let Some(v) = volume.as_deref_mut() {
                    v.percent = (i16::from(v.percent) + delta).clamp(0, 100) as u8;
                    if v.percent > 0 {
                        v.muted = false;
                    }
                }
            }
            ActionBtn::ToggleMute => {
                if let Some(v) = volume.as_deref_mut() {
                    v.muted = !v.muted;
                }
            }
            ActionBtn::SetLod(q) => {
                settings.lod_quality = q;
                dirty = true;
            }
            ActionBtn::ToggleNpcChat => {
                settings.npc_chat_active = !settings.npc_chat_active;
                dirty = true;
            }
            ActionBtn::ToggleNeuralAnim => {
                settings.neural_animation = !settings.neural_animation;
                dirty = true;
            }
        }
    }

    // Smooth click-and-drag support on every slider track.
    if let Ok(window) = windows.single()
        && let Some(cursor) = window.cursor_position()
    {
        for (interaction, kind, node, tf) in &tracks {
            if *interaction != Interaction::Pressed {
                continue;
            }
            let inv = node.inverse_scale_factor();
            let width = (node.size().x * inv).max(1.0);
            let center_x = tf.translation().x * inv;
            let left = center_x - width * 0.5;
            let t = ((cursor.x - left) / width).clamp(0.0, 1.0);
            match *kind {
                SliderKind::RenderDistance => {
                    let next = Settings::MIN_RENDER_DISTANCE
                        + t * (Settings::MAX_RENDER_DISTANCE - Settings::MIN_RENDER_DISTANCE);
                    if (settings.render_distance - next).abs() > 0.5 {
                        settings.render_distance = next.round();
                        settings.clamp();
                        dirty = true;
                    }
                }
                SliderKind::Clarity => {
                    let next = Settings::MIN_CLARITY
                        + t * (Settings::MAX_CLARITY - Settings::MIN_CLARITY);
                    if (settings.fog_clarity - next).abs() > 0.005 {
                        settings.fog_clarity = next;
                        settings.clamp();
                        dirty = true;
                    }
                }
                SliderKind::Volume => {
                    if let Some(v) = volume.as_deref_mut() {
                        let next = (t * 100.0).round() as u8;
                        if v.percent != next {
                            v.percent = next;
                            if next > 0 {
                                v.muted = false;
                            }
                        }
                    }
                }
            }
        }
    }

    if dirty {
        settings.save_to_disk();
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_ui(
    settings: Res<Settings>,
    volume: Option<Res<soundscape::Volume>>,
    mut root: Query<&mut Visibility, With<SettingsRoot>>,
    mut fills: Query<(&SliderFill, &mut Node)>,
    mut values: Query<
        (&SliderValue, &mut Text),
        (Without<NpcChatLabel>, Without<NeuralAnimLabel>, Without<MuteLabel>),
    >,
    mut lod_btns: Query<(&LodLabel, &mut BackgroundColor)>,
    mut chat_btn: Query<&mut BackgroundColor, (With<ActionBtn>, Without<LodLabel>)>,
    mut chat_lbl: Query<
        &mut Text,
        (With<NpcChatLabel>, Without<SliderValue>, Without<NeuralAnimLabel>, Without<MuteLabel>),
    >,
    mut neural_lbl: Query<
        &mut Text,
        (With<NeuralAnimLabel>, Without<SliderValue>, Without<NpcChatLabel>, Without<MuteLabel>),
    >,
    mut mute_lbl: Query<
        &mut Text,
        (With<MuteLabel>, Without<SliderValue>, Without<NpcChatLabel>, Without<NeuralAnimLabel>),
    >,
    action_q: Query<(Entity, &ActionBtn)>,
) {
    let target_vis = if settings.open {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut root {
        v.set_if_neq(target_vis);
    }
    if !settings.open {
        return;
    }

    let vol_pct = volume.as_deref().map_or(70, |v| v.percent);
    let muted = volume.as_deref().is_some_and(|v| v.muted);
    let chunks = settings.chunk_radius() * 2 + 1;

    for (fill, mut node) in &mut fills {
        let frac = match fill.0 {
            SliderKind::RenderDistance => settings.render_fraction(),
            SliderKind::Clarity => settings.clarity_fraction(),
            SliderKind::Volume => f32::from(vol_pct) / 100.0,
        };
        node.width = Val::Percent(frac * 100.0);
    }
    for (val, mut text) in &mut values {
        let next = match val.0 {
            SliderKind::RenderDistance => {
                format!("{:.0} m  (Chunk {chunks}x{chunks})", settings.render_distance)
            }
            SliderKind::Clarity => format!("{:.0}%", settings.fog_clarity * 100.0),
            SliderKind::Volume => {
                if muted {
                    "Bisu".to_owned()
                } else {
                    format!("{vol_pct}%")
                }
            }
        };
        if text.0 != next {
            text.0 = next;
        }
    }
    for (lod, mut bg) in &mut lod_btns {
        bg.0 = if lod.0 == settings.lod_quality {
            BTN_ACTIVE
        } else {
            BTN_BG
        };
    }
    for (entity, action) in &action_q {
        if matches!(action, ActionBtn::ToggleNpcChat)
            && let Ok(mut bg) = chat_btn.get_mut(entity)
        {
            bg.0 = if settings.npc_chat_active {
                BTN_ACTIVE
            } else {
                BTN_BG
            };
        }
        if matches!(action, ActionBtn::ToggleNeuralAnim)
            && let Ok(mut bg) = chat_btn.get_mut(entity)
        {
            bg.0 = if settings.neural_animation {
                BTN_ACTIVE
            } else {
                BTN_BG
            };
        }
    }
    for mut text in &mut chat_lbl {
        let next = if settings.npc_chat_active {
            "Aktif"
        } else {
            "Nonaktif"
        };
        if text.0 != next {
            text.0 = next.into();
        }
    }
    for mut text in &mut neural_lbl {
        let next = if settings.neural_animation {
            "Neural / LLM"
        } else {
            "Prosedural"
        };
        if text.0 != next {
            text.0 = next.into();
        }
    }
    for mut text in &mut mute_lbl {
        let next = if muted { "Bisu: Ya" } else { "Bisu: Tidak" };
        if text.0 != next {
            text.0 = next.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_clamp_radii_fog_and_json_round_trip() {
        let mut s = Settings::default();
        assert_eq!(s.chunk_radius(), 3);
        assert!(s.camera_far() >= 1000.0);
        let (st_def, en_def) = s.fog_bounds(33.0);
        assert!(en_def > st_def);

        s.render_distance = 64.0;
        s.fog_clarity = 0.2;
        s.clamp();
        assert_eq!(s.chunk_radius(), 2);
        let (_st_low, en_low) = s.fog_bounds(33.0);
        assert!(en_def > en_low, "higher render distance must push fog end out");
        assert!(
            Settings::default().clear_fog_alpha(0.54) < s.clear_fog_alpha(0.54),
            "higher clarity must reduce clear-day fog haze"
        );

        s.render_distance = 9999.0;
        s.fog_clarity = f32::NAN;
        s.clamp();
        assert_eq!(s.render_distance, Settings::MAX_RENDER_DISTANCE);
        assert_eq!(s.fog_clarity, Settings::default().fog_clarity);
        assert_eq!(s.chunk_radius(), 6);

        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
        assert!(Settings::default().neural_animation);
        assert!(!back.open);

        assert!(LodQuality::Low.npc_tiers()[2] < LodQuality::Medium.npc_tiers()[2]);
        assert!(LodQuality::Medium.npc_tiers()[2] < LodQuality::High.npc_tiers()[2]);
    }
}
