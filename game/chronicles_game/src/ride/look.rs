//! What is seen of horses and carriages. The horses are grown once, on a
//! thread of their own and in three finenesses; every horse of a colour then
//! shares them and only has its own joints.
use super::Stable;
use crate::{
    build::carriage::{Carriage, Workshop},
    *,
};
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster},
    render::{
        mesh::{
            Indices, PrimitiveTopology, VertexAttributeValues,
            skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
        },
        primitives::Aabb,
        render_asset::RenderAssetUsages,
        render_resource::{AsBindGroup, ShaderRef},
    },
};
use chronicles_horse::{
    coat::Coat,
    flesh::Flesh,
    hair, rig,
    shape::Shape,
    tack::{self, Gear},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, mpsc},
};

pub(super) type Hide = ExtendedMaterial<StandardMaterial, Fur>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(super) struct Fur {
    #[uniform(100)]
    weather: Vec4,
}

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("6d0a7a52-1a5e-4c0f-8f0e-3f0f8f6b2c91");

impl MaterialExtension for Fur {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) fn install(app: &mut App) {
    if app.world().contains_resource::<AssetServer>() {
        app.add_plugins(MaterialPlugin::<Hide>::default())
            .add_systems(Startup, |mut shaders: ResMut<Assets<Shader>>| {
                shaders.insert(
                    SHADER.id(),
                    Shader::from_wgsl(include_str!("hide.wgsl"), "chronicles_hide.wgsl"),
                );
            });
    } else {
        app.init_resource::<Assets<Hide>>();
    }
    app.init_resource::<Stock>();
}

/// How coarse the skin of each fineness is, how much of its hair is grown,
/// and up to where, in metres, it is looked at.
const FINE: [(f32, f32, usize, f32); 3] = [
    (1.35, 1., 22, 9.),
    (2.6, 0.55, 12, 22.),
    (4.6, 0.16, 8, f32::MAX),
];
/// No horse is drawn farther away than this.
pub(super) const FAR: f32 = 130.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Piece {
    Hide(Coat),
    Gear(u8),
}

fn number(g: Gear) -> u8 {
    match g {
        Gear::Saddle => 0,
        Gear::Harness => 1,
        Gear::State => 2,
    }
}

type Grown = ((Piece, usize), Mesh);

/// Everything that is shared between horses, and between carriages.
#[derive(Resource, Default)]
pub(super) struct Stock {
    growing: Option<Mutex<mpsc::Receiver<Grown>>>,
    asked: BTreeSet<Piece>,
    pieces: BTreeMap<(Piece, usize), Handle<Mesh>>,
    carts: BTreeMap<Carriage, [Handle<Mesh>; 5]>,
    hide: Option<Handle<Hide>>,
    binds: Option<Handle<SkinnedMeshInverseBindposes>>,
    cord: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    cords: Vec<Entity>,
}

fn mesh(s: Shape) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, s.at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, s.normal)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, s.on)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, s.kind)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, s.tint)
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(s.bones),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, s.shares)
    .with_inserted_indices(Indices::U32(s.faces))
}

/// Grows what is wanted, what is seen from afar first.
fn grow(wanted: &[Piece], out: &mpsc::Sender<Grown>) {
    let flesh = Flesh::new();
    for (lod, &(coarse, hair, sides, _)) in FINE.iter().enumerate().rev() {
        let body = flesh.skin(coarse);
        for &piece in wanted {
            let shape = match piece {
                Piece::Hide(coat) => {
                    let mut s = coat.dress(&body, sides);
                    s.join(&hair::grow(&flesh, coat, hair));
                    s
                }
                Piece::Gear(_) if lod == 2 => continue,
                Piece::Gear(_) if lod == 1 => continue,
                Piece::Gear(g) => tack::make(
                    &flesh,
                    [Gear::Saddle, Gear::Harness, Gear::State][g as usize],
                ),
            };
            if out.send(((piece, lod), mesh(shape))).is_err() {
                return;
            }
        }
    }
}

/// The entities of one horse.
pub(super) struct Drawn {
    root: Entity,
    joints: Vec<Entity>,
    hide: Entity,
    gear: Option<Entity>,
    lod: usize,
}

/// The entities of one carriage: frame, front axle, body and four wheels.
pub(super) struct Built([Entity; 7]);

#[derive(Component)]
pub(super) struct Bone;

/// Takes everything out of the world that was drawn for a stable.
pub(super) fn clear(commands: &mut Commands, stable: &mut Stable) {
    for b in &mut stable.beasts {
        if let Some(d) = b.drawn.take() {
            commands.entity(d.root).despawn();
        }
    }
    for c in &mut stable.carts {
        if let Some(d) = c.drawn.take() {
            for e in d.0 {
                commands.entity(e).despawn();
            }
        }
    }
}

type Moves<'w, 's> =
    Query<'w, 's, (&'static mut Transform, Option<&'static mut Visibility>), With<Bone>>;

type Stuff<'w> = (
    ResMut<'w, Assets<Hide>>,
    ResMut<'w, Assets<StandardMaterial>>,
    ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
);

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    mut stable: ResMut<Stable>,
    mut teams: ResMut<super::caravan::Teams>,
    mut stock: ResMut<Stock>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut hides, mut plain, mut binds): Stuff,
    workshop: Workshop,
    weather: Option<Res<weather::Weather>>,
    camera: Query<&Transform, (water_view::mirror::MainCamera, Without<Bone>)>,
    mut moves: Moves,
    mut worn: Query<&mut Mesh3d, With<Bone>>,
) {
    let (stable, stock) = (&mut *stable, &mut *stock);
    if stable.beasts.is_empty() && teams.0.is_empty() && stock.cords.is_empty() {
        return;
    }
    // What is needed and not there yet is grown in the background.
    let wanted: BTreeSet<Piece> = stable
        .beasts
        .iter()
        .chain(teams.0.values().flat_map(|s| s.beasts.iter()))
        .flat_map(|b| {
            [
                Some(Piece::Hide(b.coat)),
                b.gear.map(|g| Piece::Gear(number(g))),
            ]
        })
        .flatten()
        .filter(|p| !stock.asked.contains(p))
        .collect();
    if !wanted.is_empty() && stock.growing.is_none() {
        let (send, take) = mpsc::channel();
        stock.asked.extend(&wanted);
        stock.growing = Some(Mutex::new(take));
        let wanted: Vec<_> = wanted.into_iter().collect();
        std::thread::Builder::new()
            .name("horses".into())
            .spawn(move || grow(&wanted, &send))
            .expect("a thread to grow horses on");
    }
    if let Some(take) = &stock.growing {
        // One at a time, or the picture would stop for them.
        let next = take.lock().expect("nobody else listens").try_recv();
        match next {
            Ok((k, m)) => {
                stock.pieces.insert(k, meshes.add(m));
            }
            Err(mpsc::TryRecvError::Disconnected) => stock.growing = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    let wet = weather.map_or(Vec4::ZERO, |w| w.surface_conditions());
    let hide = stock
        .hide
        .get_or_insert_with(|| {
            hides.add(Hide {
                base: StandardMaterial {
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                },
                extension: Fur { weather: wet },
            })
        })
        .clone();
    if hides.get(&hide).is_some_and(|m| m.extension.weather != wet)
        && let Some(m) = hides.get_mut(&hide)
    {
        m.extension.weather = wet;
    }
    let binds = stock
        .binds
        .get_or_insert_with(|| binds.add(vec![Mat4::IDENTITY; rig::COUNT]))
        .clone();
    let camera = camera.single().ok();
    let eye = camera.map_or(Vec3::ZERO, |c| c.translation);
    let ahead = camera.map_or(Vec3::Z, |c| *c.forward());

    let mut cords: Vec<(Vec3, Vec3, f32)> = std::mem::take(&mut stable.cords);
    for stable in std::iter::once(&mut *stable).chain(teams.0.values_mut()) {
        cords.append(&mut stable.cords);
        for b in &mut stable.beasts {
            let at = b.horse.world(Vec3::Y);
            let far = at.distance(eye);
            let lod = FINE.iter().position(|f| far < f.3).unwrap_or(2);
            let pick = |stock: &Stock, piece: Piece| {
                // The fineness it should have, or the nearest that is grown.
                (lod..3)
                    .chain((0..lod).rev())
                    .find_map(|l| stock.pieces.get(&(piece, l)).cloned())
            };
            let Some(skin) = pick(stock, Piece::Hide(b.coat)) else {
                continue;
            };
            let gear = b.gear.and_then(|g| pick(stock, Piece::Gear(number(g))));
            let place = b.place();
            let d = b.drawn.get_or_insert_with(|| {
                let root = commands
                    .spawn((
                        Bone,
                        Transform::default(),
                        Visibility::Hidden,
                        Name::new("Horse"),
                    ))
                    .id();
                let joints: Vec<_> = (0..rig::COUNT)
                    .map(|_| {
                        commands
                            .spawn((Bone, ChildOf(root), Transform::IDENTITY))
                            .id()
                    })
                    .collect();
                let hide = commands
                    .spawn(dressed(root, skin.clone(), &hide, &binds, &joints))
                    .id();
                Drawn {
                    root,
                    joints,
                    hide,
                    gear: None,
                    lod: 9,
                }
            });
            if d.gear.is_none()
                && let Some(m) = gear
            {
                d.gear = Some(
                    commands
                        .spawn((
                            // What lies on the horse is in its shadow already.
                            NotShadowCaster,
                            dressed(d.root, m, &hide, &binds, &d.joints),
                        ))
                        .id(),
                );
            }
            if let Ok(mut m) = worn.get_mut(d.hide)
                && m.0 != skin
            {
                m.0 = skin;
                d.lod = lod;
            }
            // Nobody sees what is far away or behind them, but for its shadow.
            let seen = far < FAR && ((at - eye).dot(ahead) > -7. || far < 9.);
            if let Ok((mut t, Some(mut v))) = moves.get_mut(d.root) {
                v.set_if_neq(if seen {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                t.set_if_neq(place);
            }
            if let Some(Ok((_, Some(mut v)))) = d.gear.map(|g| moves.get_mut(g)) {
                v.set_if_neq(if far < 45. {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            if !seen || !b.fresh {
                continue;
            }
            b.fresh = false;
            for (e, m) in d.joints.iter().zip(&b.horse.pose.0) {
                if let Ok((mut t, _)) = moves.get_mut(*e) {
                    *t = Transform {
                        translation: m.shift,
                        rotation: m.turn,
                        scale: m.size,
                    };
                }
            }
        }

        for c in &mut stable.carts {
            let parts = stock
                .carts
                .entry(c.kind)
                .or_insert_with(|| c.kind.parts().map(|m| meshes.add(m)))
                .clone();
            if c.drawn.is_none() && workshop.ready() {
                let spawn = |k: usize| {
                    let mesh = parts[[0, 1, 2, 3, 3, 4, 4][k]].clone();
                    let mut e = commands.spawn((
                        Bone,
                        Mesh3d(mesh),
                        Transform::default(),
                        Visibility::Hidden,
                        Name::new("Carriage"),
                    ));
                    workshop.paint(&mut e);
                    e.id()
                };
                c.drawn = Some(Built(std::array::from_fn({
                    let mut spawn = spawn;
                    move |k| spawn(k)
                })));
            }
            let Some(d) = &c.drawn else { continue };
            let far = c.frame.translation.distance(eye);
            let seen = if far < FAR {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            let wheel = |k: usize| {
                let (front, x) = (k < 2, if k % 2 == 0 { 1. } else { -1. });
                let r = c.axles.wheels[usize::from(!front)];
                let on = if front { c.gear } else { c.frame };
                let at = Vec3::new(x * c.axles.track, r, if front { 0. } else { -c.axles.base });
                // The wheel on the right is one from the left, turned about.
                let turn = if x > 0. { 0. } else { std::f32::consts::PI };
                let spin = c.team.rolled[usize::from(!front)] * x;
                on * Transform::from_translation(at)
                    .with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(spin))
            };
            let all = [
                c.frame,
                c.gear,
                c.body,
                wheel(0),
                wheel(1),
                wheel(2),
                wheel(3),
            ];
            for (e, to) in d.0.iter().zip(all) {
                if let Ok((mut t, v)) = moves.get_mut(*e) {
                    t.set_if_neq(to);
                    if let Some(mut v) = v {
                        v.set_if_neq(seen);
                    }
                }
            }
        }
    }
    // Reins, traces and straps are round pieces from place to place.
    cords.retain(|(a, _, _)| a.distance(eye) < 18.);
    let (rod, leather) = stock
        .cord
        .get_or_insert_with(|| {
            (
                meshes.add(Cylinder::new(1., 1.).mesh().resolution(6)),
                plain.add(StandardMaterial {
                    base_color: Color::srgb(0.115, 0.062, 0.038),
                    perceptual_roughness: 0.52,
                    ..default()
                }),
            )
        })
        .clone();
    while stock.cords.len() < cords.len() {
        let piece = (
            Bone,
            NotShadowCaster,
            Mesh3d(rod.clone()),
            MeshMaterial3d(leather.clone()),
            Transform::default(),
            Visibility::Hidden,
        );
        stock.cords.push(commands.spawn(piece).id());
    }
    for (i, e) in stock.cords.iter().enumerate() {
        let Ok((mut t, Some(mut v))) = moves.get_mut(*e) else {
            continue;
        };
        let Some(&(a, b, r)) = cords.get(i) else {
            v.set_if_neq(Visibility::Hidden);
            continue;
        };
        v.set_if_neq(Visibility::Inherited);
        let d = b - a;
        t.set_if_neq(Transform {
            translation: (a + b) * 0.5,
            rotation: Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)),
            scale: Vec3::new(r, d.length() + r, r),
        });
    }
    cords.clear();
    stable.cords = cords;
}

fn dressed(
    root: Entity,
    mesh: Handle<Mesh>,
    hide: &Handle<Hide>,
    binds: &Handle<SkinnedMeshInverseBindposes>,
    joints: &[Entity],
) -> impl Bundle {
    (
        Bone,
        ChildOf(root),
        Mesh3d(mesh),
        MeshMaterial3d(hide.clone()),
        SkinnedMesh {
            inverse_bindposes: binds.clone(),
            joints: joints.to_vec(),
        },
        // Wide enough for one that stands on its hind legs.
        Aabb::from_min_max(Vec3::new(-1.1, -0.2, -2.0), Vec3::new(1.1, 3.0, 2.2)),
        Transform::IDENTITY,
        Visibility::Inherited,
    )
}
