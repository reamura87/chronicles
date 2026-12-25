//! Use the saved calendar and fractional simulation tick for every daylight cue.
use super::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use std::f32::consts::TAU;
use terrain::smooth;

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
                )
                    .chain(),
            );
    }
}

/// Presentation only. The simulation, water balance and calendar keep
/// reading their own clock even when the sun is held in place.
#[derive(Resource, Default, Clone, Copy)]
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
    preview.choose(&keys, day.hour);
}

#[derive(Resource, Clone, Copy)]
pub struct Day {
    pub hour: f32,
    pub light: f32,
    pub twilight: f32,
    sun: Vec3,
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
            hour,
            light,
            twilight,
            sun,
        }
    }
    fn palette(self, night: Vec3, noon: Vec3, gold: Vec3) -> Vec3 {
        night.lerp(noon, self.light).lerp(gold, self.twilight)
    }
}
pub(super) fn clock(
    session: Res<SimulationSession>,
    ticks: Res<TickAccumulator>,
    mut day: ResMut<Day>,
) {
    *day = Day::sample(
        session.0.tick(),
        session.0.ticks_per_day(),
        ticks.0 / TICK_SECONDS,
    );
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
}
/// Radius of the sky dome around the camera, in metres.
pub(crate) const SKY_RADIUS: f32 = 360.;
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
    mut shaders: ResMut<Assets<Shader>>,
) {
    shaders.insert(SKY.id(), Shader::from_wgsl(SOURCE, "chronicles_sky.wgsl"));
    // Inward winding so the camera sees the inside of the sky dome.
    let mut dome = Sphere::new(SKY_RADIUS).mesh().uv(32, 16);
    dome.invert_winding().unwrap();
    commands.spawn((
        Mesh3d(meshes.add(dome)),
        MeshMaterial3d(materials.add(Sky {
            sun: Vec4::ZERO,
            zenith: Vec4::ZERO,
            horizon: Vec4::ZERO,
            clouds: Vec4::ZERO,
        })),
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
    view: Res<viewpoint::View>,
    settings: Option<Res<settings::Settings>>,
    mut ambient: ResMut<AmbientLight>,
    mut clear: ResMut<ClearColor>,
    camera: Single<(&Transform, &Projection, &mut DistanceFog), water_view::mirror::MainCamera>,
    mut key: Single<(&mut DirectionalLight, &mut Transform), (With<KeyLight>, Without<Camera3d>)>,
    mut rim: Single<&mut DirectionalLight, (With<RimLight>, Without<KeyLight>)>,
    mut sky: Single<
        (&MeshMaterial3d<Sky>, &mut Transform, &mut Visibility),
        (Without<Camera3d>, Without<KeyLight>),
    >,
    mut materials: ResMut<Assets<Sky>>,
) {
    // Neutral studio lighting keeps wardrobe and skin comparisons reliable.
    let d = if let Some(hour) = preview.hour() {
        Day::sample(u64::from(hour), 24, 0.)
    } else if view.portrait() {
        // The lamp stands to one side, so that every form has its shade.
        Day {
            sun: Vec3::new(-0.46, 0.66, 0.60).normalize(),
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
    let grey = Vec3::new(0.59, 0.68, 0.76) * (0.35 + 0.65 * d.light);
    let horizon = d.palette(
        Vec3::new(0.095, 0.145, 0.25),
        Vec3::new(0.62, 0.75, 0.82),
        Vec3::new(0.95, 0.55, 0.36),
    );
    let zenith = d.palette(
        Vec3::new(0.022, 0.037, 0.11),
        Vec3::new(0.21, 0.48, 0.72),
        Vec3::new(0.27, 0.22, 0.41),
    );
    let horizon = horizon.lerp(grey, cloud * 0.86) + Vec3::splat(flash * 0.24);
    let (eye, projection, mut fog) = camera.into_inner();
    clear.0 = rgb(horizon);
    let base_alpha = 0.54 + 0.16 * d.twilight;
    let clear_alpha = settings
        .as_deref()
        .map_or(base_alpha, |s| s.clear_fog_alpha(base_alpha));
    fog.color = rgb(horizon * 0.80).with_alpha(clear_alpha);
    fog.directional_light_color = rgb(horizon).with_alpha(0.13);
    if mist > 0.001 {
        let center = view
            .landmark()
            .unwrap_or_else(|| eye.translation + *eye.forward() * 33.);
        let distance = if matches!(projection, Projection::Perspective(_)) {
            6.
        } else {
            eye.translation.distance(center)
        };
        let distance = if let FogFalloff::Linear { start, .. } = fog.falloff {
            distance.max(start + 4.)
        } else {
            distance
        };
        fog.color = rgb(horizon * 0.91).with_alpha(0.51 + 0.29 * mist);
        fog.falloff = FogFalloff::Linear {
            start: (distance - 4. - 2.5 * mist).max(0.),
            end: distance + 68. - 58. * mist.sqrt(),
        };
    }
    ambient.color = rgb(d.palette(
        Vec3::new(0.49, 0.63, 1.),
        Vec3::new(0.76, 0.865, 1.),
        Vec3::new(0.89, 0.74, 0.83),
    ));
    ambient.brightness = 110. + 135. * d.light + 35. * d.twilight + 85. * cloud + 590. * flash;
    let day_side = d.sun.y >= 0.;
    let dir = if day_side { d.sun } else { -d.sun };
    let sunrise = smooth(dir.y / 0.29);
    let (light, transform) = &mut *key;
    light.illuminance = if day_side {
        (4550. + 3550. * d.light) * sunrise
    } else {
        1700. * sunrise
    };
    light.color = if day_side {
        rgb(Vec3::new(1., 0.89, 0.74).lerp(Vec3::new(1., 0.55, 0.25), d.twilight))
    } else {
        Color::srgb(0.51, 0.70, 1.)
    };
    transform.look_to(-Vec3::new(dir.x, dir.y.max(0.11), dir.z), Vec3::Y);
    light.illuminance *= 1. - 0.87 * cloud;
    if view.portrait() {
        // A wide soft lamp, whiter than the sun.
        let c = light.color.to_linear();
        light.color = c.mix(&LinearRgba::rgb(0.97, 0.94, 0.91), 0.80).into();
        ambient.brightness *= 1.30;
    }
    rim.illuminance = (430. + 910. * d.light) * (1. - 0.37 * cloud) + 11300. * flash;
    if view.portrait() {
        rim.illuminance *= 1.3;
    }
    rim.color = rgb(d.palette(
        Vec3::new(0.46, 0.59, 0.95),
        Vec3::new(0.74, 0.83, 1.),
        Vec3::new(1., 0.72, 0.55),
    ));
    let (handle, position, visible) = &mut *sky;
    if matches!(projection, Projection::Perspective(_)) && !view.portrait() {
        **visible = Visibility::Visible;
        position.translation = eye.translation;
        let linear = |v| Vec4::from_array(rgb(v).to_linear().to_f32_array());
        if let Some(mat) = materials.get_mut(&handle.0) {
            *mat = Sky {
                sun: d.sun.extend(d.light),
                zenith: linear(zenith),
                horizon: linear(horizon),
                clouds: Vec4::new(cloud, weather.time, flash, mist),
            };
        }
    } else {
        **visible = Visibility::Hidden;
    }
}

const SOURCE: &str = r#"
#import bevy_pbr::{forward_io::VertexOutput,mesh_view_bindings::view}
@group(2) @binding(0) var<uniform> sun:vec4<f32>;
@group(2) @binding(1) var<uniform> zenith:vec4<f32>;
@group(2) @binding(2) var<uniform> horizon:vec4<f32>;
@group(2) @binding(3) var<uniform> clouds:vec4<f32>;
fn hash(p:vec3<f32>)->f32 {
    let v=fract(p*vec3<f32>(0.1031,0.1030,0.0973));
    let h=v+dot(v,v.yxz+33.33);
    return fract((h.x+h.y)*h.z);
}
fn noise(q:vec2<f32>)->f32 {
    let p=vec3<f32>(floor(q),8.);
    let f=smoothstep(vec2<f32>(0.),vec2<f32>(1.),fract(q));
    return mix(mix(hash(p),hash(p+vec3<f32>(1.,0.,0.)),f.x),
        mix(hash(p+vec3<f32>(0.,1.,0.)),hash(p+vec3<f32>(1.,1.,0.)),f.x),f.y);
}
@fragment
fn fragment(in:VertexOutput)->@location(0) vec4<f32> {
    let ray=normalize(in.world_position.xyz-view.world_position);
    var sky=mix(horizon.rgb,zenith.rgb,sqrt(clamp(ray.y*1.36,0.,1.)));
    let grid=ray*114.;
    let cell=floor(grid);
    let seed=hash(cell);
    let offset=vec3<f32>(seed,hash(cell+17.),hash(cell-9.))*0.68+0.16;
    let star=1.-smoothstep(0.01,0.132,length(fract(grid)-offset));
    sky+=vec3<f32>(0.67,0.80,1.)*star*seed*seed*(1.-sun.w)*smoothstep(0.,0.22,ray.y);
    let a=dot(ray,sun.xyz);
    let sunlit=vec3<f32>(1.,0.76,0.43)*(smoothstep(0.99980,0.99989,a)+0.48*pow(max(a,0.),98.));
    let moon=vec3<f32>(0.64,0.81,1.)*(smoothstep(0.99965,0.99975,-a)+0.084*pow(max(-a,0.),85.));
    sky+=(sunlit+moon)*smoothstep(-0.024,0.025,ray.y);
    let uv=ray.xz*1.65/max(0.055,ray.y+0.17)-clouds.y*vec2<f32>(0.075,0.031);
    let density=noise(uv)*0.56+noise(uv*2.3)*0.26+noise(uv*5.4)*0.13+noise(uv*11.)*0.05;
    let cover=smoothstep(0.76,1.17,density+clouds.x*0.74)*clouds.x;
    let blanket=horizon.rgb*(1.-density*0.76)+vec3<f32>(0.48,0.66,1.)*clouds.z;
    return vec4<f32>(mix(sky,blanket,cover),1.);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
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
