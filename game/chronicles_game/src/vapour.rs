//! Breath leaves the mouth when the animated lungs actually empty.
//! One static mesh and one shared, fixed-size buffer for the nearby cast.
use super::*;
use bevy::render::{
    mesh::Indices,
    render_resource::{AsBindGroup, ShaderRef},
    view::NoFrustumCulling,
};
const COUNT: usize = blood::PUFFS;
const SHADER: Handle<Shader> = bevy::asset::weak_handle!("68ac53fb-156f-49a0-aa7e-f14eabd8b0d7");

#[derive(Default, Component)]
pub(super) struct Exhale {
    last: Option<f32>,
    released: f32,
}

impl Exhale {
    fn sample(&mut self, full: f32) -> bool {
        let Some(prev) = self.last.replace(full) else {
            return false;
        };
        if full > prev {
            self.released = 0.;
        } else {
            self.released += prev - full;
        }
        // A resting breath displaces about half a rig unit. Rate and
        // depth already reflect speech, exertion, pain and body motion.
        const PORTION: f32 = 0.075;
        if self.released < PORTION {
            return false;
        }
        self.released %= PORTION;
        true
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
struct Mist {
    #[uniform(0)]
    centers: [Vec4; COUNT],
    #[uniform(1)]
    wisps: [Vec4; COUNT],
}
impl Material for Mist {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

pub(crate) struct Condensation;
impl Plugin for Condensation {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Mist> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(Update, draw.after(animate).after(weather::update));
    }
}

#[derive(Component)]
struct Bank;
fn setup(
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Mist>>,
) {
    let source = include_str!("vapour.wgsl").replace("CAPACITY", &COUNT.to_string());
    shaders.insert(
        SHADER.id(),
        Shader::from_wgsl(source, "chronicles_breath.wgsl"),
    );
    let mut p = Vec::with_capacity(COUNT * 4);
    let mut idx = Vec::with_capacity(COUNT * 6);
    for i in 0..COUNT {
        let slot = i as f32;
        p.extend([
            [-1., -1., slot],
            [1., -1., slot],
            [1., 1., slot],
            [-1., 1., slot],
        ]);
        idx.extend([0, 1, 2, 0, 2, 3].map(|k| i as u32 * 4 + k));
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_indices(Indices::U32(idx));
    commands.spawn((
        Bank,
        Name::new("Condensed breath"),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(Mist::default())),
        Visibility::Hidden,
        NoFrustumCulling,
        bevy::pbr::NotShadowCaster,
    ));
}

#[derive(Default, Clone, Copy)]
struct Puff {
    at: Vec3,
    jet: Vec3,
    air: Vec3,
    age: f32,
    density: f32,
    size: f32,
}

#[derive(Default)]
struct Pool {
    slots: [Puff; COUNT],
    next: usize,
    origin: IVec2,
}
impl Pool {
    fn release(&mut self, pose: &Pose, w: &weather::Weather) {
        let m = &pose.body.person;
        let mouth = pose
            .body
            .place()
            .point(m.body.marks.mouth.now(&m.body.skeleton, m.joints()).0);
        let scale = pose.size();
        let ahead = pose.gaze();
        let wind = w.air(mouth.xz(), w.time);
        self.slots[self.next] = Puff {
            at: mouth + ahead * 0.042 * scale,
            jet: (ahead - Vec3::Y * 0.14) * scale * (0.41 + 0.22 * pose.winded()),
            air: Vec3::new(wind.x * 0.28, 0.16, wind.y * 0.28),
            age: 0.,
            density: pose.frost_air.sqrt(),
            size: scale,
        };
        self.next = (self.next + 1) % COUNT;
    }
    fn advance(&mut self, dt: f32) -> bool {
        let mut live = false;
        for puff in &mut self.slots {
            if puff.density <= 0. {
                continue;
            }
            puff.age += dt;
            if puff.age >= 1. {
                puff.density = 0.;
            } else {
                live = true;
            }
        }
        live
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    mut pool: Local<Pool>,
    mut materials: ResMut<Assets<Mist>>,
    mut bank: Single<(&MeshMaterial3d<Mist>, &mut Visibility), With<Bank>>,
    mut people: Query<(&Pose, &mut Exhale, &Visibility), Without<Bank>>,
    w: Res<weather::Weather>,
    day: Res<daylight::Day>,
    time: Res<Time>,
    session: Res<SimulationSession>,
    view: Res<viewpoint::View>,
    control: Option<Res<direct::Control>>,
    aerial: Option<Res<highlands::Aerial>>,
) {
    let (handle, visible) = &mut *bank;
    let origin = control.as_deref().map_or(IVec2::ZERO, |c| c.origin);
    let hide = aerial.is_some() || view.portrait() || control.is_none();
    if pool.origin != origin || hide && **visible != Visibility::Hidden {
        *pool = Pool {
            origin,
            ..default()
        };
        visible.set_if_neq(Visibility::Hidden);
    }
    if hide || session.0.is_paused() {
        return;
    }
    let mut live = pool.advance(time.delta_secs());
    for (pose, mut breath, shown) in &mut people {
        if pose.lod > 1
            || pose.frost_air <= 0.
            || *shown == Visibility::Hidden
            || pose.stride.jumped
        {
            if breath.last.is_some() {
                *breath = default();
            }
            continue;
        }
        if breath.sample(pose.body.person.full) {
            pool.release(pose, &w);
            live = true;
        }
    }
    if !live {
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    let Some(m) = materials.get_mut(&handle.0) else {
        return;
    };
    visible.set_if_neq(Visibility::Visible);
    for (i, p) in pool.slots.iter().enumerate() {
        if p.density <= 0. {
            m.centers[i] = Vec4::ZERO;
            continue;
        }
        let t = p.age;
        let flow = 1. - (-3.8 * t).exp();
        let at = p.at + p.jet * flow + p.air * (t * t);
        m.centers[i] = at.extend(p.size * (0.04 + 0.185 * t.sqrt()));
        // Fade in just beyond the lips, drift and thin into the wind.
        let fade = terrain::smooth(t * 15.) * (1. - t).powi(2);
        m.wisps[i] = Vec4::new(t, p.density * fade, i as f32, day.light);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_breath_out_releases_mist_and_old_clouds_expire() {
        let mut breath = Exhale::default();
        for full in [0.05, 0.31, 0.50, 0.50, 0.45] {
            assert!(!breath.sample(full));
        }
        assert!(breath.sample(0.36));
        assert!(!breath.sample(0.355));
        assert!(!breath.sample(0.5));
        let mut pool = Pool::default();
        pool.slots[0].density = 1.;
        assert!(pool.advance(0.5));
        assert!(!pool.advance(0.5));
    }
}
