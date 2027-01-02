//! Render the streamed landscape from the reflected eye, before the main
//! camera. The second pass shares mesh and atlas handles, including wind.
//! Only scenery participates, so the water can never sample its own target.
use super::*;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::{
        render_resource::{
            AsBindGroup, Extent3d, ShaderRef, TextureDimension, TextureFormat, TextureUsages,
        },
        view::RenderLayers,
    },
    window::PrimaryWindow,
};

pub struct Reflections;
mod footprint;
pub(crate) use footprint::Footprint;
#[derive(Component)]
pub(crate) struct Mirror;
pub(crate) type MainCamera = (With<Camera3d>, Without<Mirror>);
#[derive(Resource)]
pub(crate) struct Target(pub Handle<Image>);

const LAYER: usize = 2;
const SHADER: Handle<Shader> = bevy::asset::weak_handle!("97cf904f-fee2-41bd-bbb6-94ff30b6e614");
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Silhouette {
    #[uniform(100)]
    conditions: Vec4,
    #[uniform(101)]
    storm: Vec4,
    #[uniform(102)]
    sag: Vec4,
    #[uniform(103)]
    ground: Vec4,
    #[uniform(106)]
    foehn: f32,
    /// How high the water is that shows it. Below this nothing is mirrored.
    #[uniform(107)]
    level: f32,
}
type Scenery = ExtendedMaterial<StandardMaterial, Silhouette>;
impl MaterialExtension for Silhouette {
    fn vertex_shader() -> ShaderRef {
        breeze::WIND.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

impl Plugin for Reflections {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Scenery> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .init_resource::<Footprint>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                instances.after(vegetation::stream),
                sync.after(viewpoint::lighting).after(super::draw),
                footprint::cull.after(sync).after(instances),
            ),
        );
    }
}

fn extent(window: &Window, max_dim: f32) -> Extent3d {
    let w = window.physical_width().max(1);
    let h = window.physical_height().max(1);
    let scale = (max_dim / w.max(h) as f32).min(0.5);
    Extent3d {
        width: ((w as f32 * scale).round() as u32).max(1),
        height: ((h as f32 * scale).round() as u32).max(1),
        depth_or_array_layers: 1,
    }
}

fn setup(
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut images: ResMut<Assets<Image>>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let source = SOURCE
        .replace("WATER_LEVEL", &format!("{:.5}", terrain::WATER))
        .replace("FALL_Z", &format!("{:.5}", relief::FALL))
        .replace("FALL_DROP", &format!("{:.5}", relief::DROP));
    shaders.insert(
        SHADER.id(),
        Shader::from_wgsl(source, "chronicles_mirror.wgsl"),
    );
    let mut image = Image::new_fill(
        extent(&window, 560.0),
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Bgra8UnormSrgb,
        default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let target = images.add(image);
    commands.spawn((
        Mirror,
        Camera3d::default(),
        Camera {
            order: -1,
            target: target.clone().into(),
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        Msaa::Off,
        RenderLayers::layer(LAYER),
        Name::new("Water reflections"),
    ));
    commands.insert_resource(Target(target));
}

/// Foliage meshes that just received their material.
type NewFoliage<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Mesh3d,
        &'static MeshMaterial3d<breeze::Foliage>,
        Option<&'static landscape::Plants>,
        Option<&'static bevy::render::primitives::Aabb>,
    ),
    (
        Added<MeshMaterial3d<breeze::Foliage>>,
        Without<landscape::FarChunk>,
        Without<landscape::GrassInstance>,
        Without<timber::TimberVisual>,
        Without<landscape::Shade>,
    ),
>;

// Child lifetime and transform follow streamed terrain, canopies and falling
// leaves. Each procedural atlas needs just one extra material.
fn instances(
    mut commands: Commands,
    sources: NewFoliage,
    originals: Res<Assets<breeze::Foliage>>,
    mut materials: ResMut<Assets<Scenery>>,
    mut cache: Local<std::collections::HashMap<AssetId<breeze::Foliage>, Handle<Scenery>>>,
) {
    for (parent, mesh, material, low, bounds) in &sources {
        let Some(source) = originals.get(&material.0) else {
            continue;
        };
        // The dry galleries and their ore are enclosed beneath the surface.
        if source.extension.stone {continue;}
        let reflected = cache.entry(material.0.id()).or_insert_with(|| {
            materials.add(Scenery {
                base: StandardMaterial {
                    base_color_texture: source.base.base_color_texture.clone(),
                    cull_mode: None,
                    ..default()
                },
                extension: Silhouette {
                    storm: source.extension.storm,
                    conditions: source.extension.weather,
                    sag: source.extension.sag,
                    ground: source.extension.ground,
                    foehn: source.extension.foehn,
                    level: STEPPED,
                },
            })
        });
        let mut child = commands.spawn((
            ChildOf(parent),
            low.map_or_else(|| mesh.clone(), |l| Mesh3d(l.thin.clone())),
            MeshMaterial3d(reflected.clone()),
            RenderLayers::layer(LAYER),
            bevy::pbr::NotShadowCaster,
            Name::new("Reflected scenery"),
        ));
        if let Some(b)=bounds {child.insert(*b);}
        if low.is_some() {
            child.insert(footprint::Low);
        }
    }
}

fn mirrored(t: &Transform, plane: f32) -> Transform {
    let flip = Vec3::new(1., -1., 1.);
    // Negating reflected up keeps a right-handed basis. The water shader
    // compensates by reversing the texture's vertical coordinate.
    Transform::from_translation(t.translation * flip + 2. * plane * Vec3::Y)
        .looking_to(*t.forward() * flip, -*t.up() * flip)
}

/// Instead of a height: the levels of the test basin.
const STEPPED: f32 = -1e6;

/// How high the water is that is nearest to this place.
fn level(control: &direct::Control, center: Vec3) -> f32 {
    let z = center.z.round() as i32;
    let x = terrain::land().river(center.z).round() as i32;
    if !planet::home(center.x as i32, z) {
        let g = control.global(center.x.round() as i32, z);
        // Ring after ring, as far as a river can still be seen well.
        for r in [0., 2., 4., 7., 11., 16., 23., 32.] {
            let n = if r == 0. { 1 } else { 12 };
            for k in 0..n {
                let to = Vec2::from_angle(std::f32::consts::TAU * k as f32 / n as f32) * r;
                let sample = control.surface(g + to.round().as_ivec2()).site;
                if sample.water > 0.02 {
                    return sample.surface();
                }
            }
        }
        terrain::WATER
    } else if (center.x - x as f32).abs() < 40. && control.water.depth(x, z) > 0. {
        control.earth.vertex(x, z) + control.water.depth(x, z)
    } else {
        terrain::land().stage(center.z)
    }
}

#[allow(clippy::too_many_arguments)]
fn sync(
    main: Single<(&Transform, &Projection, &RenderLayers), MainCamera>,
    mut mirror: Single<(&mut Transform, &mut Projection, &mut Camera), With<Mirror>>,
    window: Single<&Window, With<PrimaryWindow>>,
    target: Res<Target>,
    mut images: ResMut<Assets<Image>>,
    surface: Query<&MeshMaterial3d<light::Water>, With<Surface>>,
    mut materials: ResMut<Assets<light::Water>>,
    view: Res<viewpoint::View>,
    rig: Res<CameraRig>,
    control: Res<direct::Control>,
    weather: Res<weather::Weather>,
    mut scenery: ResMut<Assets<Scenery>>,
    talk: Option<Res<crate::talk::Talk>>,
    (settings, editor): (Option<Res<settings::Settings>>, Option<Res<studio::Editor>>),
    mut parity: Local<(u32, Vec3, Vec3)>,
) {
    let conditions = weather.surface_conditions();
    let foehn = weather.foliage_gust();
    if scenery.iter().any(|(_, s)| {
        s.extension.storm != weather.storm
            || s.extension.conditions != conditions
            || s.extension.foehn != foehn
    }) {
        for (_, s) in scenery.iter_mut() {
            s.extension.storm = weather.storm;
            s.extension.conditions = conditions;
            s.extension.foehn = foehn;
        }
    }
    let control = viewpoint::View::render_land(Some(&view), &control);
    let (eye, lens, layers) = *main;
    let (transform, projection, camera) = &mut *mirror;
    let quality = settings
        .as_deref()
        .map_or(settings::LodQuality::Medium, |s| s.lod_quality);
    // A settled conversation shot holds still: its last reflection will do,
    // and the graphics card is left to the voice.
    let eligible = layers.intersects(&RenderLayers::layer(0))
        && !control.cave.is_some_and(|v|v.buried(control.point(rig.target)))
        && !control.dry_window(terrain::focus(&rig, Some(&view)))
        && !talk.is_some_and(|t| t.depth >= 0.99)
        && !editor.is_some_and(|e| e.open);
    if !eligible {
        camera.is_active = false;
        return;
    }
    parity.0 = parity.0.wrapping_add(1);
    let moved = eye.translation.distance_squared(parity.1) > 0.35 * 0.35
        || (*eye.forward()).dot(parity.2) < 0.998;
    let half_rate = matches!(
        quality,
        settings::LodQuality::Low | settings::LodQuality::Medium
    );
    if half_rate && !moved && parity.0 % 2 != 0 {
        camera.is_active = false;
        return;
    }
    parity.1 = eye.translation;
    parity.2 = *eye.forward();
    camera.is_active = true;
    let max_dim = match quality {
        settings::LodQuality::Low => 384.0,
        settings::LodQuality::Medium => 560.0,
        settings::LodQuality::High | settings::LodQuality::Max => 800.0,
    };
    let size = extent(&window, max_dim);
    if images
        .get(&target.0)
        .is_some_and(|img| img.texture_descriptor.size != size)
    {
        images.get_mut(&target.0).unwrap().resize(size);
    }
    let center = view.landmark().unwrap_or(rig.target);
    let plane = level(control, center);
    // The test basin has two levels and a fall between them.
    let floor = if terrain::land().is_classic() && planet::home(center.x as i32, center.z as i32) {
        STEPPED
    } else {
        plane
    };
    if scenery
        .iter()
        .any(|(_, s)| (s.extension.level - floor).abs() > 0.004)
    {
        for (_, s) in scenery.iter_mut() {
            s.extension.level = floor;
        }
    }
    if let Ok(handle) = surface.single() {
        if materials
            .get(&handle.0)
            .is_some_and(|m| m.extension.plane != plane)
        {
            materials.get_mut(&handle.0).unwrap().extension.plane = plane;
        }
    }
    **transform = mirrored(eye, plane);
    **projection = lens.clone();
}

// Clip submerged geometry before depth testing so the riverbed cannot hide
// the banks when looking upwards. Follow the two levels at the waterfall.
const SOURCE: &str = r#"
#import bevy_pbr::{
    forward_io::VertexOutput,
    pbr_bindings::{base_color_texture, base_color_sampler},
}
@group(2) @binding(107) var<uniform> mirror_level:f32;
@fragment
fn fragment(in:VertexOutput)->@location(0) vec4<f32> {
    let p=in.world_position.xyz;
    var level=mirror_level;
    if level<=-1.0e5 {
        level=WATER_LEVEL + FALL_DROP*smoothstep(0.,1.,FALL_Z - p.z) + 0.013*max(-p.z-42.,0.);
    }
    let albedo=textureSample(base_color_texture,base_color_sampler,in.uv)*in.color;
    if p.y<level-0.012 || albedo.a<0.38 {discard;}
    let sun=normalize(vec3<f32>(-0.34,0.72,0.61));
    let diffuse=0.36+0.85*max(dot(normalize(in.world_normal),sun),0.);
    return vec4<f32>(albedo.rgb*diffuse,1.);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streamed_reflections_share_meshes_and_leave_with_their_source() {
        let mut app = App::new();
        app.init_resource::<Assets<breeze::Foliage>>()
            .init_resource::<Assets<Scenery>>()
            .add_systems(Update, instances);
        let handle = app
            .world_mut()
            .resource_mut::<Assets<breeze::Foliage>>()
            .add(breeze::Foliage::default());
        let parent = app
            .world_mut()
            .spawn((Mesh3d::default(), MeshMaterial3d(handle)))
            .id();
        app.world_mut().spawn((Surface, Mesh3d::default()));
        app.update();
        app.update();
        let world = app.world_mut();
        let mut reflected = world
            .query_filtered::<(&ChildOf, &Mesh3d, &RenderLayers), With<MeshMaterial3d<Scenery>>>();
        let (child, mesh, layers) = reflected.single(world).unwrap();
        assert_eq!(child.parent(), parent);
        assert_eq!(mesh.0, world.get::<Mesh3d>(parent).unwrap().0);
        assert_eq!(layers, &RenderLayers::layer(LAYER));
        world.despawn(parent);
        assert_eq!(reflected.iter(world).count(), 0);
    }

    #[test]
    fn reflected_eye_preserves_width_and_reverses_screen_height() {
        for plane in [terrain::WATER, terrain::land().stage(relief::FALL - 2.)] {
            let eye = Transform::from_xyz(3., 11., 16.).looking_at(Vec3::Y * plane, Vec3::Y);
            let reflected = mirrored(&eye, plane);
            let p = Vec3::new(1., plane, 2.);
            let a = eye.compute_matrix().inverse().transform_point3(p);
            let b = reflected.compute_matrix().inverse().transform_point3(p);
            assert!(a.distance(b * Vec3::new(1., -1., 1.)) < 0.0001);
        }
    }
}
