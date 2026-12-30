//! Only the player camera owns post-processing. Reflection cameras do not
//! share its history, motion vectors, or selection in the settings panel.
use super::*;
use bevy::core_pipeline::{
    bloom::{Bloom, BloomPrefilter},
    experimental::taa::TemporalAntiAliasing,
    fxaa::Fxaa,
    motion_blur::MotionBlur,
    prepass::MotionVectorPrepass,
};
use bevy::render::camera::{MipBias, TemporalJitter};

#[derive(Component)]
pub(crate) struct PlayerCamera;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AntiAliasing {
    Off,
    Fxaa,
    #[default]
    Taa,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blur {
    #[default]
    Off,
    Light,
    Cinematic,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Glow {
    Off,
    #[default]
    Soft,
    Cinematic,
}

/// Shade in corners, shafts of the sun, and colours of the finished picture.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shader {
    Off,
    Soft,
    #[default]
    Rich,
}

impl Shader {
    pub(crate) fn strength(self) -> f32 {
        match self {
            Self::Off => 0.,
            Self::Soft => 0.55,
            Self::Rich => 1.,
        }
    }
}

pub(super) fn rows(card: &mut ChildSpawnerCommands) {
    use ActionBtn::*;
    let mut options = |label: &str, choices: [(&str, ActionBtn); 3]| {
        card.spawn(Node {
            width: Val::Percent(100.),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: 13.,
                    ..default()
                },
                TEXT_MUTED,
            ));
            row.spawn(Node {
                column_gap: Val::Px(5.),
                ..default()
            })
            .with_children(|buttons| {
                for (name, action) in choices {
                    spawn_small_btn(buttons, name, action, BTN_BG);
                }
            });
        });
    };
    options(
        "Anti-aliasing",
        [
            ("Mati", SetAa(AntiAliasing::Off)),
            ("FXAA", SetAa(AntiAliasing::Fxaa)),
            ("TAA", SetAa(AntiAliasing::Taa)),
        ],
    );
    options(
        "Motion blur",
        [
            ("Mati", SetBlur(Blur::Off)),
            ("Ringan", SetBlur(Blur::Light)),
            ("Sinematik", SetBlur(Blur::Cinematic)),
        ],
    );
    options(
        "Shader",
        [
            ("Mati", SetShader(Shader::Off)),
            ("Lembut", SetShader(Shader::Soft)),
            ("Kaya", SetShader(Shader::Rich)),
        ],
    );
    options(
        "Bloom",
        [
            ("Mati", SetGlow(Glow::Off)),
            ("Lembut", SetGlow(Glow::Soft)),
            ("Sinematik", SetGlow(Glow::Cinematic)),
        ],
    );
}

#[derive(Clone, Copy)]
pub(super) struct State {
    cut: bool,
    id: Entity,
    aa: AntiAliasing,
    blur: Blur,
    glow: Glow,
    perspective: bool,
    pose: Transform,
}

pub(super) fn apply(
    mut commands: Commands,
    settings: Res<Settings>,
    camera: Query<(Entity, &Projection, &Transform), With<PlayerCamera>>,
    mut last: Local<Option<State>>,
) {
    let Ok((id, projection, pose)) = camera.single() else {
        return;
    };
    let perspective = matches!(projection, Projection::Perspective(_));
    // Bevy 0.16 only jitters perspective projections.
    let aa = match (settings.anti_aliasing, perspective) {
        (AntiAliasing::Taa, false) => AntiAliasing::Fxaa,
        (choice, _) => choice,
    };
    let blur = settings.motion_blur;
    let glow = settings.bloom;
    let previous = (*last).filter(|s| s.id == id);
    let cut = previous.is_none_or(|p| {
        p.perspective != perspective
            || p.pose.translation.distance_squared(pose.translation) > 9.
            || p.pose.rotation.dot(pose.rotation).abs() < 0.96
    });
    *last = Some(State {
        id,
        aa,
        blur,
        glow,
        perspective,
        pose: *pose,
        cut,
    });
    let mut camera = commands.entity(id);
    if previous.is_none_or(|p| p.aa != aa) {
        if aa == AntiAliasing::Taa {
            // Avoid the sharpening bias that reintroduces shimmer in cutouts.
            camera
                .remove::<Fxaa>()
                .insert((TemporalAntiAliasing::default(), MipBias(0.)));
        } else {
            camera.remove::<(TemporalAntiAliasing, TemporalJitter, MipBias)>();
            if aa == AntiAliasing::Fxaa {
                camera.insert(Fxaa::default());
            } else {
                camera.remove::<Fxaa>();
            }
        }
    } else if cut && aa == AntiAliasing::Taa {
        camera.insert(TemporalAntiAliasing::default());
    }
    // Don't smear across teleports or a switch between cameras.
    if previous.is_none_or(|p| p.blur != blur || p.cut != cut) {
        match blur {
            Blur::Off => {
                camera.remove::<MotionBlur>();
            }
            mode => {
                let (angle, samples) = if mode == Blur::Light {
                    (0.22, 4)
                } else {
                    (0.46, 8)
                };
                camera.insert(MotionBlur {
                    shutter_angle: if cut { 0. } else { angle },
                    samples,
                });
            }
        }
    }
    if blur == Blur::Off
        && aa != AntiAliasing::Taa
        && previous.is_none_or(|p| p.aa != aa || p.blur != blur)
    {
        camera.remove::<MotionVectorPrepass>();
    }
    if previous.is_none_or(|p| p.glow != glow) {
        if glow == Glow::Off {
            camera.remove::<Bloom>();
        } else {
            let soft = glow == Glow::Soft;
            camera.insert(Bloom {
                intensity: if soft { 0.043 } else { 0.079 },
                low_frequency_boost: if soft { 0.17 } else { 0.29 },
                max_mip_dimension: 384,
                prefilter: BloomPrefilter {
                    threshold: if soft { 1.10 } else { 0.85 },
                    threshold_softness: 0.52,
                },
                ..Bloom::NATURAL
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_effects_and_releases_motion_vectors_only_after_both_are_off() {
        let mut app = App::new();
        app.init_resource::<Settings>().add_systems(Update, apply);
        let id = app
            .world_mut()
            .spawn((
                PlayerCamera,
                Projection::Perspective(default()),
                Transform::default(),
            ))
            .id();
        app.update();
        assert!(app.world().get::<TemporalAntiAliasing>(id).is_some());
        assert!(app.world().get::<MotionVectorPrepass>(id).is_some());
        app.world_mut().resource_mut::<Settings>().motion_blur = Blur::Light;
        app.world_mut()
            .entity_mut(id)
            .insert(Projection::Orthographic(
                OrthographicProjection::default_3d(),
            ));
        app.update();
        assert!(app.world().get::<Fxaa>(id).is_some());
        assert!(app.world().get::<TemporalJitter>(id).is_none());
        assert!(app.world().get::<MotionBlur>(id).is_some());
        assert!(app.world().get::<MotionVectorPrepass>(id).is_some());
        let mut s = app.world_mut().resource_mut::<Settings>();
        s.anti_aliasing = AntiAliasing::Off;
        s.motion_blur = Blur::Off;
        s.bloom = Glow::Off;
        app.update();
        assert!(app.world().get::<Fxaa>(id).is_none());
        assert!(app.world().get::<MotionBlur>(id).is_none());
        assert!(app.world().get::<MotionVectorPrepass>(id).is_none());
        assert!(app.world().get::<Bloom>(id).is_none());
    }
}
