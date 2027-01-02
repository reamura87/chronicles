//! Use the saved calendar and fractional simulation tick for every daylight cue.
use super::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use std::f32::consts::TAU;
use terrain::smooth;

mod fields;
mod palette;
pub(crate) mod peaks;
mod sea;
pub(crate) mod stars;
pub(crate) use sea::{Offshore, center as shelf_center};
pub struct Cycle;
#[derive(Component)]
pub struct KeyLight;
#[derive(Component)]
pub struct RimLight;

impl Plugin for Cycle {
    fn build(&self, app: &mut App) {
        app.init_resource::<Day>()
            .init_resource::<SunPreview>()
            .add_plugins(MaterialPlugin::<Sky> {
                prepass_enabled: false,
                shadows_enabled: false,
                ..default()
            })
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    (clock.after(advance_simulation), set_preview).chain(),
                    illuminate.after(viewpoint::lighting).after(weather::update),
                    peaks::sync,
                    forest_light,
                )
                    .chain(),
            );
    }
}

// Limit ray marching to a local volume in perspective play. The ordinary
// distance fog remains responsible for the horizon at every quality.
fn forest_light(
    mut commands: Commands,
    control: Option<Res<direct::Control>>,
    settings: Option<Res<settings::Settings>>,
    (view, weather): (Res<viewpoint::View>, Res<weather::Weather>),
    mut camera: Query<
        (
            Entity,
            &Transform,
            &Projection,
            Option<&mut bevy::pbr::VolumetricFog>,
        ),
        water_view::mirror::MainCamera,
    >,
    canopies: Query<&bevy::render::primitives::Aabb, With<vegetation::SunCanopy>>,
    mut volume: Query<(Entity, &mut Transform, &mut bevy::pbr::FogVolume), Without<Camera3d>>,
) {
    let Ok((entity, eye, projection, active)) = camera.single_mut() else {
        return;
    };
    let sky_blocked = control
        .as_deref()
        .is_some_and(|c| c.cave.is_some_and(|v| v.buried(c.point(eye.translation))));
    use settings::LodQuality;
    let quality = settings.as_ref().map_or(LodQuality::Low, |s| s.lod_quality);
    // Consult the already streamed crowns. Never regenerate prop lists
    // from the lighting system or dispatch the medium pass over open sea.
    let forest = || {
        canopies.iter().any(|bounds| {
            // Canopy batches contain local-world vertices and have identity
            // transforms. Ignore low ground cover and cameras above the trees.
            let gap = (eye.translation - Vec3::from(bounds.center)).abs()
                - Vec3::from(bounds.half_extents);
            bounds.half_extents.y > 1.25 && gap.max_element() < 13.5
        })
    };
    let enable = !sky_blocked
        && matches!(projection, Projection::Perspective(_))
        && !view.portrait()
        && (quality >= LodQuality::High || (quality == LodQuality::Medium && forest()));
    if !enable {
        if active.is_some() {
            commands.entity(entity).remove::<bevy::pbr::VolumetricFog>();
        }
        if let Ok((id, _, _)) = volume.single_mut() {
            commands.entity(id).despawn();
        }
        return;
    }
    let (steps, diameter) = if quality >= LodQuality::High {
        (16, 48.)
    } else {
        (9, 27.)
    };
    let scale = Vec3::splat(diameter);
    let density = 0.0036 + 0.0090 * weather.mist();
    if let Some(mut fog) = active {
        if fog.step_count != steps {
            fog.step_count = steps;
        }
    } else {
        commands.entity(entity).insert(bevy::pbr::VolumetricFog {
            step_count: steps,
            jitter: 0.065,
            ambient_intensity: 0.055,
            ..default()
        });
    }
    if let Ok((_, mut transform, mut fog)) = volume.single_mut() {
        transform.translation = eye.translation;
        transform.scale = scale;
        fog.density_factor = density;
    } else {
        commands.spawn((
            bevy::pbr::FogVolume {
                density_factor: density,
                scattering_asymmetry: 0.61,
                fog_color: Color::srgb(0.94, 0.965, 1.),
                ..default()
            },
            Transform::from_translation(eye.translation).with_scale(scale),
        ));
    }
}

/// Presentation only. The simulation, water balance and calendar keep
/// reading their own clock even when the sun is held in place.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub(super) struct SunPreview(Option<u8>);

impl SunPreview {
    pub fn hour(&self) -> Option<u8> {
        self.0
    }

    fn choose(&mut self, keys: &ButtonInput<KeyCode>, hour: f32) {
        if keys.just_pressed(KeyCode::End) || keys.just_pressed(KeyCode::F9) {
            self.0 = None;
        } else if keys.just_pressed(KeyCode::Insert) {
            self.0 = Some(12);
        } else {
            let delta = i32::from(keys.just_pressed(KeyCode::BracketRight))
                - i32::from(keys.just_pressed(KeyCode::BracketLeft));
            if delta != 0 {
                let at = self.0.unwrap_or(hour.floor() as u8);
                self.0 = Some((i32::from(at) + delta).rem_euclid(24) as u8);
            }
        }
    }
}

fn set_preview(mut preview: ResMut<SunPreview>, keys: Res<ButtonInput<KeyCode>>, day: Res<Day>) {
    if highlands::filming() {
        preview.set_if_neq(SunPreview(Some(11)));
        return;
    }
    preview.choose(&keys, day.hour);
}

#[derive(Resource, Clone, Copy)]
pub struct Day {
    pub date: GameDate,
    pub hour: f32,
    pub light: f32,
    pub twilight: f32,
    pub(super) sun: Vec3,
}
impl Default for Day {
    fn default() -> Self {
        Self::sample(0, 120, 0.)
    }
}
impl Day {
    pub(super) fn sample(tick: u64, period: u32, fraction: f32) -> Self {
        let cycle = (tick % u64::from(period)) as f32 + fraction;
        let hour = (24. * cycle / period as f32).rem_euclid(24.);
        let (altitude, east) = ((hour - 6.) * TAU / 24.).sin_cos();
        let sun = Vec3::new(east, altitude * 0.85, altitude * 0.527).normalize();
        let light = smooth((altitude + 0.20) / 0.64);
        let twilight = smooth(1. - (altitude - 0.075).abs() / 0.42);
        Self {
            date: GameDate {
                year: 2026,
                month: 1,
                day: 1,
            },
            hour,
            light,
            twilight,
            sun,
        }
    }
}
pub(super) fn clock(
    session: Res<SimulationSession>,
    ticks: Res<TickAccumulator>,
    mut day: ResMut<Day>,
) {
    let mut sampled = Day::sample(
        session.0.tick(),
        session.0.ticks_per_day(),
        ticks.0 / TICK_SECONDS,
    );
    sampled.date = session.0.date();
    *day = sampled;
}
fn rgb(v: Vec3) -> Color {
    Color::srgb(v.x, v.y, v.z)
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct Sky {
    #[uniform(0)]
    sun: Vec4,
    #[uniform(1)]
    zenith: Vec4,
    #[uniform(2)]
    horizon: Vec4,
    #[uniform(3)]
    clouds: Vec4,
    #[uniform(4)]
    strata: Vec4,
    #[uniform(5)]
    observer: Vec4,
    #[uniform(6)]
    air: Vec4,
    #[texture(7)]
    #[sampler(8)]
    relief: Handle<Image>,
    #[texture(9, dimension = "3d")]
    #[sampler(10)]
    vapor: Handle<Image>,
    #[uniform(11)]
    ground_fog: Vec4,
    #[uniform(12)]
    celestial: stars::CelestialUniform,
    #[uniform(13)]
    stars: stars::StarCatalog,
    #[texture(14)]
    #[sampler(15)]
    milky_way: Handle<Image>,
    #[uniform(16)]
    shelf_origin: Vec4,
}
/// Radius of the sky dome around the camera, in metres.
pub(crate) const SKY_RADIUS: f32 = 26_000.;
const SKY: Handle<Shader> = bevy::asset::weak_handle!("61452828-3b98-40ec-9a04-5e2dbb290ad7");
impl Material for Sky {
    fn fragment_shader() -> ShaderRef {
        SKY.into()
    }
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Sky>>,
    mut images: ResMut<Assets<Image>>,
    mut shaders: ResMut<Assets<Shader>>,
) {
    shaders.insert(SKY.id(), Shader::from_wgsl(SOURCE, "chronicles_sky.wgsl"));
    // Inward winding so the camera sees the inside of the sky dome.
    let mut dome = Sphere::new(SKY_RADIUS).mesh().uv(48, 24);
    dome.invert_winding().unwrap();
    let atmosphere = materials.add(Sky {
        sun: Vec4::ZERO,
        zenith: Vec4::ZERO,
        horizon: Vec4::ZERO,
        clouds: Vec4::ZERO,
        strata: Vec4::ZERO,
        observer: Vec4::ZERO,
        air: Vec4::ZERO,
        relief: images.add(fields::generate(false)),
        vapor: images.add(fields::generate(true)),
        ground_fog: Vec4::ZERO,
        shelf_origin: Vec4::ZERO,
        celestial: stars::CelestialUniform::default(),
        stars: stars::catalog(),
        milky_way: images.add(stars::generate_milky_way()),
    });
    commands.spawn((
        Offshore,
        Mesh3d(meshes.add(sea::ring())),
        MeshMaterial3d(atmosphere.clone()),
        Visibility::Hidden,
        bevy::pbr::NotShadowCaster,
        Name::new("Open ocean"),
    ));
    commands.spawn((
        Mesh3d(meshes.add(dome)),
        MeshMaterial3d(atmosphere),
        Visibility::Hidden,
        bevy::pbr::NotShadowCaster,
        Name::new("Celestial sphere"),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn illuminate(
    day: Res<Day>,
    preview: Res<SunPreview>,
    weather: Res<weather::Weather>,
    control: Option<Res<direct::Control>>,
    rig: Option<Res<CameraRig>>,
    view: Res<viewpoint::View>,
    settings: Option<Res<settings::Settings>>,
    mut ambient: ResMut<AmbientLight>,
    mut clear: ResMut<ClearColor>,
    camera: Single<
        (
            &Transform,
            &Projection,
            &mut DistanceFog,
            Option<&mut bevy::render::view::ColorGrading>,
        ),
        water_view::mirror::MainCamera,
    >,
    mut key: Single<
        (&mut DirectionalLight, &mut Transform, &mut Visibility),
        (With<KeyLight>, Without<Camera3d>),
    >,
    mut rim: Single<&mut DirectionalLight, (With<RimLight>, Without<KeyLight>)>,
    mut sky: Single<
        (&MeshMaterial3d<Sky>, &mut Transform, &mut Visibility),
        (
            Without<Camera3d>,
            Without<KeyLight>,
            Without<Offshore>,
            Without<peaks::Mountains>,
        ),
    >,
    mut sea: Single<
        (&mut Transform, &mut Visibility),
        (With<Offshore>, Without<Camera3d>, Without<KeyLight>),
    >,
    mut materials: ResMut<Assets<Sky>>,
) {
    // Neutral studio lighting keeps wardrobe and skin comparisons reliable.
    let d = if let Some(hour) = preview.hour() {
        let mut s = Day::sample(u64::from(hour), 24, 0.);
        s.date = day.date;
        s
    } else if view.portrait() {
        // The lamp stands to one side, so that every form has its shade.
        Day {
            sun: Vec3::new(-0.52, 0.60, 0.62).normalize(),
            date: day.date,
            ..Day::sample(60, 120, 0.)
        }
    } else {
        *day
    };
    let (cloud, mist, flash) = if view.portrait() {
        (0., 0., 0.)
    } else {
        (weather.cloud(), weather.mist(), weather.flash)
    };
    let quiet = crate::terrain::solo() && !view.portrait();
    let flash = if quiet { flash * 0.12 } else { flash };
    let colors = d.palette(cloud, flash);
    let horizon = colors.horizon;
    let (eye, projection, mut fog, grading) = camera.into_inner();
    let land = control
        .as_deref()
        .map(|c| viewpoint::View::render_land(Some(&view), c));
    let ash = land
        .filter(|c| !view.portrait() && c.cave.is_none())
        .and_then(|c| {
            let g = c.global(
                eye.translation.x.floor() as i32,
                eye.translation.z.floor() as i32,
            );
            let airborne = highlands::activity::Hazard::at(g, c.water.clock)?.ash(g);
            let height = rig
                .as_deref()
                .map_or(0., |r| eye.translation.y - r.target.y);
            Some(airborne * (1. - smooth((height - 32.) / 340.)))
        })
        .unwrap_or(0.);
    let outside = d.light.max(colors.warmth * 0.90);
    clear.0 = rgb(horizon);
    let base_alpha = 0.54 + 0.16 * d.twilight;
    let clear_alpha = settings
        .as_deref()
        .map_or(base_alpha, |s| s.clear_fog_alpha(base_alpha));
    let haze = colors.air;
    fog.color = rgb(haze * 0.85).with_alpha(clear_alpha);
    fog.directional_light_color = rgb(horizon).with_alpha(0.13);
    // Keep a continuous air column as clear weather becomes rain or fog.
    // Orthographic play uses the bounds set by the camera controller.
    if matches!(projection, Projection::Perspective(_)) && !view.portrait() {
        let clarity = settings.as_deref().map_or(0.85, |s| s.fog_clarity);
        let visibility = settings.as_deref().map_or(120., |s| s.render_distance);
        let detail = settings
            .as_deref()
            .map_or(0., |s| s.world_detail as f32 / 100.);
        let density = palette::extinction(visibility, clarity, detail, outside, cloud);
        // Where the land lies open one sees far over it, and what is near
        // must not be hazier than the hills behind it.
        let density = if crate::country::now().is_some() {
            density.min(0.0015)
        } else {
            density
        };
        // Above the valley haze the near mesh must stay visible right up to
        // the mountain rings, including when the eye looks down from above.
        let altitude = smooth((eye.translation.y - highlands::FOOT) / 530.);
        let aerial = view
            .landmark()
            .or_else(|| rig.as_deref().map(|r| r.target))
            .map_or(0., |at| smooth((eye.translation.y - at.y - 32.) / 340.));
        let thin = altitude * clarity * (1. - 0.8 * cloud);
        let limit = 0.0013_f32.lerp(0.00019, aerial);
        let density = if view.flight_eye().is_some() {
            density.min(limit)
        } else {
            density
        };
        let density = density.lerp(density.min(limit), smooth(thin * 1.35));
        // Fog takes the blue out of the air: it is as grey as the light in it.
        let air = haze.lerp(horizon * 0.91, mist);
        let grey = Vec3::splat(air.dot(Vec3::new(0.2126, 0.7152, 0.0722)));
        fog.color = rgb(air.lerp(grey, 0.65 * mist)).with_alpha(1.);
        fog.directional_light_color = rgb(colors.sun).with_alpha(0.095 * d.light * (1. - cloud));
        fog.falloff = FogFalloff::ExponentialSquared {
            // The next houses are always to be seen.
            density: density + 0.016 * mist.powf(1.4),
        };
    } else if mist > 0.001 {
        let center = view
            .landmark()
            .unwrap_or_else(|| eye.translation + *eye.forward() * 33.);
        let distance = eye.translation.distance(center);
        let distance = if let FogFalloff::Linear { start, .. } = fog.falloff {
            distance.max(start + 4.)
        } else {
            distance
        };
        fog.color = rgb(haze * 0.91).with_alpha(0.51 + 0.29 * mist);
        fog.falloff = FogFalloff::Linear {
            start: (distance - 4. - 2.5 * mist).max(0.),
            end: distance + 68. - 58. * mist.sqrt(),
        };
    }
    if ash > 0. {
        let dust = Vec3::new(0.45, 0.415, 0.39) * (0.15 + 0.85 * d.light);
        fog.color = fog.color.mix(&rgb(dust), smooth(ash)).with_alpha(1.);
        let opacity = highlands::activity::extinction(ash);
        match &mut fog.falloff {
            FogFalloff::ExponentialSquared { density } => *density = density.hypot(opacity),
            FogFalloff::Linear { start, end } => {
                *end = end.min(*start + 4. + highlands::activity::visibility(ash));
            }
            _ => {}
        }
    }
    ambient.color = rgb(if view.portrait() {
        Vec3::new(0.75, 0.9, 1.)
    } else {
        colors.fill
    });
    ambient.brightness = 110. + 175. * d.light + 55. * d.twilight + 85. * cloud + 590. * flash;
    let day_side = d.sun.y >= 0.;
    let dir = if day_side { d.sun } else { -d.sun };
    let sunrise = smooth(dir.y / if day_side { 0.21 } else { 0.29 });
    let (light, transform, key_visible) = &mut *key;
    light.illuminance = if day_side {
        (4550. + 3550. * d.light) * sunrise * if view.portrait() { 1.22 } else { 1.24 }
    } else {
        1700. * sunrise
    };
    light.color = if day_side {
        rgb(if view.portrait() {
            Vec3::new(1., 0.95, 0.85)
        } else {
            colors.sun
        })
    } else {
        Color::srgb(0.51, 0.70, 1.)
    };
    transform.look_to(-Vec3::new(dir.x, dir.y.max(0.11), dir.z), Vec3::Y);
    light.illuminance *= 1. - 0.87 * cloud;
    if view.portrait() {
        // A wide soft lamp, whiter than the sun.
        let c = light.color.to_linear();
        light.color = c.mix(&LinearRgba::rgb(1.0, 0.93, 0.86), 0.80).into();
        ambient.brightness *= 0.52;
        light.illuminance *= 0.92;
    }
    rim.illuminance = (430. + 910. * d.light) * (1. - 0.37 * cloud) + 11300. * flash;
    if quiet {
        light.illuminance *= 1.04;
        ambient.brightness += 76. * d.light;
        rim.illuminance *= 0.48;
    }
    if view.portrait() {
        rim.illuminance *= 5.0;
    }
    rim.color = rgb(if view.portrait() {
        Vec3::new(0.80, 0.88, 1.)
    } else {
        colors.rim
    });
    let (shade, deep) = control
        .as_deref()
        .and_then(|c| {
            let v = c.cave?;
            let q = v.position(c.point(rig.as_deref()?.target));
            Some((1. - v.daylight(q), smooth((v.depth(q) - 9.) / 52.)))
        })
        .unwrap_or((0., 0.));
    if let Some(mut grade) = grading {
        let strength = if view.portrait() {
            0.
        } else {
            outside * (1. - shade) * (1. - 0.46 * mist)
        };
        palette::grade(&mut grade, strength);
    }
    // Zero illuminance still incurs three shadow cascades. Stop extracting
    // the sun entirely once the last of the entrance light has faded.
    key_visible.set_if_neq(if shade >= 1. {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    light.illuminance *= 1. - ash;
    rim.illuminance *= 1. - ash;
    if shade > 0. {
        light.illuminance *= 1. - shade;
        rim.illuminance *= 1. - shade;
        ambient.brightness = ambient.brightness.lerp(183. - 110. * deep, shade);
        fog.color = fog.color.mix(
            &Color::srgb(
                0.138 - 0.065 * deep,
                0.181 - 0.077 * deep,
                0.214 - 0.088 * deep,
            ),
            shade,
        );
        fog.falloff = FogFalloff::ExponentialSquared {
            density: 0.008 + 0.014 * shade + 0.01 * deep,
        };
    }
    let (sea_position, sea_visible) = &mut *sea;
    if let Some(rig) = rig.as_deref()
        && matches!(projection, Projection::Perspective(_))
        && !view.portrait()
        && settings.is_some()
        && control.is_some()
        && shade < 1.
    {
        let at = sea::center(terrain::focus(rig, Some(&view)));
        sea_position.set_if_neq(Transform::from_translation(at));
        sea_visible.set_if_neq(Visibility::Visible);
    } else {
        sea_visible.set_if_neq(Visibility::Hidden);
    }
    let (handle, position, visible) = &mut *sky;
    if matches!(projection, Projection::Perspective(_)) && !view.portrait() && shade < 1. {
        **visible = Visibility::Visible;
        position.translation = eye.translation;
        let linear = |v| Vec4::from_array(rgb(v).to_linear().to_f32_array());
        if let Some(mat) = materials.get_mut(&handle.0) {
            let origin = land.map_or(IVec2::ZERO, |c| c.origin);
            let focus = view.landmark().or_else(|| rig.as_deref().map(|r| r.target));
            let height = focus.map_or(0., |p| eye.translation.y - p.y);
            let range = settings.as_deref().map_or(120., |s| s.render_distance);
            let phase = terrain::land().hash(42, 71, 941) * 512.;
            let world = origin.as_vec2() + eye.translation.xz() + Vec2::splat(phase);
            let global_x = origin.x + eye.translation.x.round() as i32;
            let global_z = origin.y + eye.translation.z.round() as i32;
            let lat_deg = planet::latitude(global_z);
            let lon_deg = planet::longitude(global_x);
            mat.shelf_origin = sea_position.translation.xz().extend(ash).extend(0.);
            mat.sun = d.sun.extend(d.light);
            mat.zenith = linear(colors.zenith);
            // Carry the low-sun factor in the unused alpha lane, so the
            // sky, clouds, peaks and reflections follow the same transition.
            mat.horizon = linear(horizon).with_w(colors.warmth);
            mat.clouds = Vec4::new(cloud, weather.time, flash, mist);
            mat.strata = weather.layers;
            mat.observer = Vec4::new(world.x, world.y, height, 0.74 + 0.26 * range / 320.);
            mat.air = Vec4::new(
                weather.drift.x,
                weather.drift.y,
                mist,
                settings.as_deref().map_or(0.5, |s| {
                    let preset = match s.lod_quality {
                        settings::LodQuality::Low => 0.,
                        settings::LodQuality::Medium => 0.5,
                        settings::LodQuality::High => 0.78,
                        settings::LodQuality::Max => 1.,
                    };
                    f32::max(preset, f32::from(s.world_detail) / 100.)
                }),
            );
            mat.ground_fog = Vec4::from_array(fog.color.to_linear().to_f32_array()).with_w(
                if let FogFalloff::ExponentialSquared { density } = fog.falloff {
                    density
                } else {
                    0.0035
                },
            );
            mat.celestial = stars::celestial_uniform(
                d.date,
                d.hour,
                lat_deg,
                lon_deg,
                d.sun.y,
                cloud,
                weather.time,
            );
        }
    } else {
        **visible = Visibility::Hidden;
    }
}

const SOURCE: &str = concat!(include_str!("sky.wgsl"), "\n", include_str!("shelf.wgsl"));

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shafts_follow_visible_canopy_and_quality_without_duplicate_volumes() {
        use bevy::pbr::{FogVolume, VolumetricFog};
        let mut app = App::new();
        app.init_resource::<settings::Settings>()
            .init_resource::<viewpoint::View>()
            .init_resource::<weather::Weather>()
            .add_systems(Update, forest_light);
        let eye = app
            .world_mut()
            .spawn((Camera3d::default(), Projection::Perspective(default())))
            .id();
        app.update();
        assert!(app.world().get::<VolumetricFog>(eye).is_none());
        let tree = app
            .world_mut()
            .spawn((
                vegetation::SunCanopy,
                bevy::render::primitives::Aabb::from_min_max(Vec3::ZERO, Vec3::splat(6.)),
            ))
            .id();
        app.update();
        assert_eq!(app.world().get::<VolumetricFog>(eye).unwrap().step_count, 9);
        app.world_mut()
            .resource_mut::<settings::Settings>()
            .lod_quality = settings::LodQuality::High;
        app.update();
        assert_eq!(
            app.world().get::<VolumetricFog>(eye).unwrap().step_count,
            16
        );
        let mut volumes = app.world_mut().query::<&FogVolume>();
        assert_eq!(volumes.iter(app.world()).count(), 1);
        app.world_mut()
            .resource_mut::<settings::Settings>()
            .lod_quality = settings::LodQuality::Low;
        app.update();
        assert!(app.world().get::<VolumetricFog>(eye).is_none());
        assert_eq!(volumes.iter(app.world()).count(), 0);
        app.world_mut().despawn(tree);
    }

    #[test]
    fn preview_can_hold_noon_wrap_and_return_to_live_time() {
        let mut preview = SunPreview::default();
        for (key, expected) in [
            (KeyCode::BracketLeft, Some(23)),
            (KeyCode::BracketRight, Some(0)),
            (KeyCode::Insert, Some(12)),
            (KeyCode::BracketRight, Some(13)),
            (KeyCode::End, None),
            (KeyCode::Insert, Some(12)),
            (KeyCode::F9, None),
        ] {
            let mut keys = ButtonInput::default();
            keys.press(key);
            preview.choose(&keys, 0.75);
            assert_eq!(preview.hour(), expected);
        }
    }

    #[test]
    fn night_wraps_and_twilight_tracks_the_fractional_tick() {
        let at = |t, f| Day::sample(t, 120, f);
        assert_eq!(at(120, 0.).hour, 0.);
        assert_eq!(at(60, 0.).light, 1.);
        assert_eq!(at(0, 0.).light, 0.);
        assert!(at(30, 0.).twilight > 0.85 && at(90, 0.).twilight > 0.85);
        assert!(at(30, 0.5).light > at(30, 0.).light);
        assert!(at(119, 0.999).sun.distance(at(0, 0.).sun) < 0.0001);
    }
}
