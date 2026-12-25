//! Living 100% procedural 3D fauna ecosystem (Ayam, Anjing, Babi Hutan,
//! Macan, Rusa, Kambing) with articulated transform animations, spatialized
//! procedural vocalizations, interactive petting (`F`), distance LOD, and
//! behind-camera culling.
//!
//! Performance design:
//! - One single shared `StandardMaterial` across all animals (vertex colours).
//! - Shared mesh handles per `(Species, variant)` — zero per-animal GPU copies.
//! - Pure transform-pivot animation (zero CPU skinning or mesh re-uploads).
//! - Strict behind-camera culling via `viewpoint::CameraCull`, distance culling,
//!   and staggered limb updates at medium range.

use super::*;
use bevy::render::view::RenderLayers;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

pub mod mesh;
pub use mesh::Species;

const PET_DURATION: f32 = 3.65;
const PET_RANGE_BASE: f32 = 2.2;
const PET_RANGE_CALM: f32 = 2.65;

pub struct FaunaPlugin;

impl Plugin for FaunaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Flock>()
            .init_resource::<Petting>()
            .add_systems(Startup, (spawn_initial, spawn_prompt))
            .add_systems(
                Update,
                (
                    sync_world_seed,
                    animate_and_ai,
                )
                    .chain()
                    .after(viewpoint::sync)
                    .after(direct::follow)
                    .after(figure::animate),
            );
    }
}

/// Active player petting interaction read by `talk::stage::play` so the
/// character crouches/leans to stroke the animal smoothly.
#[derive(Resource, Default, Clone, Debug)]
pub(crate) struct Petting {
    pub target_pos: Vec3,
    pub animal: Option<Entity>,
    pub age: f32,
    pub turn: u32,
    pub active: bool,
}

#[derive(Component)]
struct PetPrompt;

/// Deterministic lightweight PRNG per animal / world spawn.
#[derive(Clone, Copy, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        let mut z = self.0;
        self.0 = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / 16_777_216.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    Walk,
    Graze,
    Flee,
}

#[derive(Component)]
pub(crate) struct Animal {
    pub species: Species,
    pub variant: u8,
    home: Vec2,
    roam_radius: f32,
    pos: Vec2,
    target: Vec2,
    yaw: f32,
    pitch: f32,
    state: State,
    timer: f32,
    phase: f32,
    voice_timer: f32,
    affection: f32,
    pet_hold: f32,
    rng: Rng,
    lod: u8,
    head: Entity,
    tail: Entity,
    legs: Vec<Entity>,
    wings: Option<[Entity; 2]>,
    rig: mesh::RigLayout,
    scale: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Flock {
    spawned: bool,
    dirty: bool,
    world_seed: u64,
    material: Handle<StandardMaterial>,
    cache: BTreeMap<(Species, u8), SharedMeshes>,
}

impl Flock {
    pub(crate) fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

struct SharedMeshes {
    body: Handle<Mesh>,
    head: Handle<Mesh>,
    legs: Vec<Handle<Mesh>>,
    tail: Handle<Mesh>,
    wings: Option<[Handle<Mesh>; 2]>,
    rig: mesh::RigLayout,
}

/// Spawn plan: `(species, min_r, max_r, count, roam_r, base_scale)`.
const HABITATS: [(Species, f32, f32, usize, f32, f32); 6] = [
    (Species::Chicken, 5.5, 20.0, 7, 8.5, 1.05),
    (Species::Dog, 7.0, 26.0, 4, 14.0, 1.05),
    (Species::Goat, 14.0, 36.0, 4, 15.0, 1.05),
    (Species::Boar, 25.0, 52.0, 4, 18.0, 1.08),
    (Species::Deer, 20.0, 48.0, 4, 20.0, 1.05),
    (Species::Tiger, 42.0, 70.0, 3, 22.0, 1.06),
];

/// Pure-terrain ground height matching the exact rendered terrain mesh:
/// near detail chunks use exact 1 m triangle bed height (`control.floor`), while
/// far-LOD chunks (`STEP = 4`) use the exact `4 m` coarse triangle interpolation
/// from `landscape.rs::build_far`. Never includes `building_floors` or ocean surface.
pub(crate) fn fauna_ground_y(
    control: &direct::Control,
    chunks: Option<&landscape::Chunks>,
    focus_chunk: (i32, i32),
    world_x: f32,
    world_z: f32,
) -> f32 {
    let lx = world_x - control.origin.x as f32;
    let lz = world_z - control.origin.y as f32;
    let key = terrain::chunk(lx, lz);
    let is_far = chunks
        .and_then(|ch| ch.is_far(key))
        .unwrap_or_else(|| (key.0 - focus_chunk.0).abs().max((key.1 - focus_chunk.1).abs()) > 2);
    if !is_far {
        return control.floor(lx, lz, false);
    }
    let i = (lx.floor() as i32).div_euclid(4) * 4;
    let j = (lz.floor() as i32).div_euclid(4) * 4;
    let u = (lx - i as f32) * 0.25;
    let v = (lz - j as f32) * 0.25;
    let h00 = control.vertex(i, j);
    let h10 = control.vertex(i + 4, j);
    let h01 = control.vertex(i, j + 4);
    let h11 = control.vertex(i + 4, j + 4);
    if u + v <= 1.0 {
        h00 * (1.0 - u - v) + h10 * u + h01 * v
    } else {
        h11 * (u + v - 1.0) + h10 * (1.0 - v) + h01 * (1.0 - u)
    }
}

fn point_clear(control: &direct::Control, p: Vec2) -> bool {
    let dm = GroundPoint {
        x: (p.x * 10.0).round() as i32,
        z: (p.y * 10.0).round() as i32,
    };
    if dm.x.abs().max(dm.z.abs()) > terrain::LIMIT - 120 {
        return false;
    }
    if p.length() < 4.5 {
        return false;
    }
    let ix = p.x.floor() as i32;
    let iz = p.y.floor() as i32;
    if control.water.blocked(ix, iz)
        || control.water.blocked(ix + 1, iz)
        || control.water.blocked(ix, iz + 1)
        || control.water.blocked(ix + 1, iz + 1)
    {
        return false;
    }
    if terrain::land().ocean(p.x, p.y) <= 2.5 {
        return false;
    }
    let h = control.earth.height(p.x, p.y);
    if h <= terrain::WATER + 0.12 {
        return false;
    }
    let slope_x = (control.earth.height(p.x + 0.8, p.y) - control.earth.height(p.x - 0.8, p.y)).abs();
    let slope_z = (control.earth.height(p.x, p.y + 0.8) - control.earth.height(p.x, p.y - 0.8)).abs();
    if slope_x > 0.72 || slope_z > 0.72 {
        return false;
    }
    if control
        .building_obstacles
        .iter()
        .any(|r| dm.x >= r.min.x - 4 && dm.x <= r.max.x + 4 && dm.z >= r.min.z - 4 && dm.z <= r.max.z + 4)
    {
        return false;
    }
    if control.building_floors.iter().any(|([min_x, min_z, max_x, max_z], _)| {
        p.x >= min_x - 1.2 && p.x <= max_x + 1.2 && p.y >= min_z - 1.2 && p.y <= max_z + 1.2
    }) {
        return false;
    }
    if !control.area.open(dm) {
        return false;
    }
    true
}

fn find_spawn(rng: &mut Rng, control: &direct::Control, min_r: f32, max_r: f32) -> Option<Vec2> {
    for _ in 0..48 {
        let ang = rng.range(0.0, TAU);
        let rad = rng.range(min_r, max_r);
        let cand = Vec2::new(ang.cos() * rad, ang.sin() * rad);
        if point_clear(control, cand) {
            return Some(cand);
        }
    }
    None
}

fn initial_call_delay(species: Species, rng: &mut Rng) -> f32 {
    match species {
        Species::Chicken => rng.range(4.0, 14.0),
        Species::Dog => rng.range(7.0, 18.0),
        Species::Goat => rng.range(9.0, 22.0),
        Species::Boar => rng.range(10.0, 24.0),
        Species::Deer => rng.range(12.0, 28.0),
        Species::Tiger => rng.range(14.0, 32.0),
    }
}

fn spawn_prompt(mut commands: Commands) {
    commands.spawn((
        PetPrompt,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
            ..default()
        },
        BorderRadius::all(Val::Px(6.0)),
        BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.78)),
        Visibility::Hidden,
        GlobalZIndex(25),
        Text::new(""),
        TextFont {
            font_size: 13.0,
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.92, 0.84)),
    ));
}

fn spawn_flock(
    commands: &mut Commands,
    control: &direct::Control,
    flock: &mut Flock,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    flock.spawned = true;
    flock.dirty = false;
    flock.world_seed = terrain::land().0;
    let shared_mat = if flock.material == Handle::default() {
        let m = materials.add(StandardMaterial {
            perceptual_roughness: 0.84,
            metallic: 0.0,
            reflectance: 0.28,
            ..default()
        });
        flock.material = m.clone();
        m
    } else {
        flock.material.clone()
    };

    let mut rng = Rng::new(terrain::land().0 ^ 0xFA0A_2026);
    for (species, min_r, max_r, count, roam_r, base_scale) in HABITATS {
        for idx in 0..count {
            let variant = (idx as u8) % species.variant_count();
            let bundle = flock.cache.entry((species, variant)).or_insert_with(|| {
                let raw = mesh::build_species(species, variant);
                SharedMeshes {
                    body: meshes.add(raw.body),
                    head: meshes.add(raw.head),
                    legs: raw.legs.into_iter().map(|m| meshes.add(m)).collect(),
                    tail: meshes.add(raw.tail),
                    wings: raw.wings.map(|[l, r]| [meshes.add(l), meshes.add(r)]),
                    rig: raw.rig,
                }
            });
            let Some(pos) = find_spawn(&mut rng, control, min_r, max_r) else {
                continue;
            };
            let lx = pos.x - control.origin.x as f32;
            let lz = pos.y - control.origin.y as f32;
            let y = fauna_ground_y(control, None, (0, 0), pos.x, pos.y) - 0.015;
            let yaw = rng.range(0.0, TAU);
            let scale = base_scale * rng.range(0.92, 1.10);
            let cast_shadows = bundle.rig.shadow_always;
            let rig = bundle.rig.clone();

            let mut head_ent = Entity::PLACEHOLDER;
            let mut tail_ent = Entity::PLACEHOLDER;
            let mut leg_ents = Vec::with_capacity(bundle.legs.len());
            let mut wing_ents = None;

            let mut root_ec = commands.spawn((
                Transform::from_xyz(lx, y, lz)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(scale)),
                Visibility::Visible,
                Name::new(format!("Fauna {}", species.label_id())),
            ));
            root_ec.with_children(|p| {
                let mut body_ec = p.spawn((
                    RenderLayers::layer(0),
                    Mesh3d(bundle.body.clone()),
                    MeshMaterial3d(shared_mat.clone()),
                ));
                if !cast_shadows {
                    body_ec.insert(bevy::pbr::NotShadowCaster);
                }
                let mut h_ec = p.spawn((
                    RenderLayers::layer(0),
                    Mesh3d(bundle.head.clone()),
                    MeshMaterial3d(shared_mat.clone()),
                    Transform::from_translation(rig.head_pivot),
                ));
                if !cast_shadows {
                    h_ec.insert(bevy::pbr::NotShadowCaster);
                }
                head_ent = h_ec.id();

                let mut t_ec = p.spawn((
                    RenderLayers::layer(0),
                    Mesh3d(bundle.tail.clone()),
                    MeshMaterial3d(shared_mat.clone()),
                    Transform::from_translation(rig.tail_pivot),
                ));
                if !cast_shadows {
                    t_ec.insert(bevy::pbr::NotShadowCaster);
                }
                tail_ent = t_ec.id();

                for (i, leg_mesh) in bundle.legs.iter().enumerate() {
                    let mut l_ec = p.spawn((
                        RenderLayers::layer(0),
                        Mesh3d(leg_mesh.clone()),
                        MeshMaterial3d(shared_mat.clone()),
                        Transform::from_translation(rig.leg_pivots[i]),
                    ));
                    if !cast_shadows {
                        l_ec.insert(bevy::pbr::NotShadowCaster);
                    }
                    leg_ents.push(l_ec.id());
                }

                if let (Some([wl, wr]), Some([pl, pr])) = (&bundle.wings, rig.wing_pivots) {
                    let el = p
                        .spawn((
                            RenderLayers::layer(0),
                            Mesh3d(wl.clone()),
                            MeshMaterial3d(shared_mat.clone()),
                            Transform::from_translation(pl),
                            bevy::pbr::NotShadowCaster,
                        ))
                        .id();
                    let er = p
                        .spawn((
                            RenderLayers::layer(0),
                            Mesh3d(wr.clone()),
                            MeshMaterial3d(shared_mat.clone()),
                            Transform::from_translation(pr),
                            bevy::pbr::NotShadowCaster,
                        ))
                        .id();
                    wing_ents = Some([el, er]);
                }
            });

            let seed = rng.next_u64();
            let mut a_rng = Rng::new(seed);
            let voice_timer = initial_call_delay(species, &mut a_rng);
            root_ec.insert(Animal {
                species,
                variant,
                home: pos,
                roam_radius: roam_r,
                pos,
                target: pos,
                yaw,
                pitch: 0.0,
                state: State::Idle,
                timer: a_rng.range(1.0, 4.5),
                phase: a_rng.range(0.0, TAU),
                voice_timer,
                affection: match species {
                    Species::Dog => 0.45,
                    Species::Chicken | Species::Goat => 0.15,
                    _ => 0.0,
                },
                pet_hold: 0.0,
                rng: a_rng,
                lod: 0,
                head: head_ent,
                tail: tail_ent,
                legs: leg_ents,
                wings: wing_ents,
                rig,
                scale,
            });
        }
    }
}

fn spawn_initial(
    mut commands: Commands,
    control: Option<Res<direct::Control>>,
    mut flock: ResMut<Flock>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if flock.spawned || talk::films() {
        return;
    }
    let (Some(control), Some(mut meshes), Some(mut materials)) = (control, meshes, materials) else {
        return;
    };
    spawn_flock(&mut commands, &control, &mut flock, &mut meshes, &mut materials);
}

fn sync_world_seed(
    mut commands: Commands,
    control: Option<Res<direct::Control>>,
    mut flock: ResMut<Flock>,
    mut petting: ResMut<Petting>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    existing: Query<Entity, With<Animal>>,
) {
    if !flock.spawned || (!flock.dirty && flock.world_seed == terrain::land().0) || talk::films() {
        return;
    }
    let (Some(control), Some(mut meshes), Some(mut materials)) = (control, meshes, materials) else {
        return;
    };
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    *petting = Petting::default();
    spawn_flock(&mut commands, &control, &mut flock, &mut meshes, &mut materials);
}

fn turn_towards(cur: f32, target: f32, max_step: f32) -> f32 {
    let mut diff = (target - cur) % TAU;
    if diff > std::f32::consts::PI {
        diff -= TAU;
    } else if diff < -std::f32::consts::PI {
        diff += TAU;
    }
    cur + diff.clamp(-max_step, max_step)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate_and_ai(
    time: Res<Time>,
    control: Option<Res<direct::Control>>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    view: Res<viewpoint::View>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut petting: ResMut<Petting>,
    (editor, talk, settings, planner, creation, day, sound, chunks, rig): (
        Option<Res<studio::Editor>>,
        Option<Res<talk::Talk>>,
        Option<Res<settings::Settings>>,
        Option<Res<build::Planner>>,
        Option<Res<creation::Creation>>,
        Option<Res<daylight::Day>>,
        Option<Res<soundscape::Sound>>,
        Option<Res<landscape::Chunks>>,
        Option<Res<CameraRig>>,
    ),
    camera: Query<(&Camera, &GlobalTransform, &Transform, &Projection), (water_view::mirror::MainCamera, Without<Animal>)>,
    mut frame: Local<u32>,
    mut animals: Query<(Entity, &mut Animal, &mut Transform, &mut Visibility), (Without<Camera3d>, Without<PetPrompt>)>,
    mut parts: Query<&mut Transform, (Without<Animal>, Without<Camera3d>, Without<PetPrompt>)>,
    mut prompt: Query<(&mut Node, &mut Text, &mut Visibility), With<PetPrompt>>,
) {
    let Some(control) = control.as_deref() else {
        return;
    };
    *frame = frame.wrapping_add(1);
    let overlay_open = view.portrait()
        || editor.as_deref().is_some_and(|e| e.open)
        || settings.as_deref().is_some_and(|s| s.open)
        || planner.as_deref().is_some_and(|p| p.open)
        || creation.as_deref().is_some_and(|c| c.open)
        || talk.as_deref().is_some_and(|t| t.still());

    let hide_all = view.portrait() || editor.as_deref().is_some_and(|e| e.open);
    if hide_all {
        petting.active = false;
        for (_, _, _, mut vis) in &mut animals {
            vis.set_if_neq(Visibility::Hidden);
        }
        if let Ok((_, _, mut pvis)) = prompt.single_mut() {
            pvis.set_if_neq(Visibility::Hidden);
        }
        return;
    }

    let dt = if session.0.is_paused() || talk.as_deref().is_some_and(|t| t.still()) {
        0.0
    } else {
        time.delta_secs().min(0.05)
    };
    let cam = camera.single().ok();
    let cam_cull = cam.and_then(|(_, _, tf, proj)| viewpoint::CameraCull::from_camera((tf, proj), &view, editor.as_deref()));
    let cam_pos = cam.map_or(Vec3::ZERO, |(_, _, tf, _)| tf.translation);
    let cam_right = cam.map_or(Vec3::X, |(_, _, tf, _)| *tf.right()).xz().normalize_or(Vec2::X);
    let focus_chunk = rig.as_deref().map_or((0, 0), |r| terrain::focus(r, Some(&view)));
    let chunks_ref = chunks.as_deref();

    let player_xz = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
        .map_or(cam_pos.xz(), |s| Vec2::new(scene_units(s.position().x), scene_units(s.position().z)));
    let max_dist = settings
        .as_deref()
        .map_or(72.0, |s| s.render_distance.min(s.lod_quality.npc_tiers()[2] + 22.0));
    let is_morning = day.as_deref().is_some_and(|d| (5.5..=9.5).contains(&d.hour));
    let allow_sound = !session.0.is_paused() && dt > 0.0;

    // Cancel petting immediately on movement or overlay open.
    let moving_input = keys.as_deref().is_some_and(|k| {
        k.pressed(KeyCode::KeyW)
            || k.pressed(KeyCode::KeyA)
            || k.pressed(KeyCode::KeyS)
            || k.pressed(KeyCode::KeyD)
            || k.pressed(KeyCode::ArrowUp)
            || k.pressed(KeyCode::ArrowDown)
            || k.pressed(KeyCode::ArrowLeft)
            || k.pressed(KeyCode::ArrowRight)
            || k.just_pressed(KeyCode::Enter)
    });
    if petting.active && (overlay_open || moving_input || session.0.is_paused()) {
        petting.active = false;
        petting.animal = None;
    } else if petting.active {
        petting.age += dt;
        if petting.age >= PET_DURATION {
            petting.active = false;
            petting.animal = None;
        }
    }

    let mut nearest_pettable: Option<(Entity, Species, Vec3, f32)> = None;

    for (idx, (entity, mut a, mut tf, mut vis)) in animals.iter_mut().enumerate() {
        let dist_player = a.pos.distance(player_xz);
        let dist_cam = a.pos.distance(cam_pos.xz());
        let is_being_pet = petting.active && petting.animal == Some(entity);

        if is_being_pet {
            let gy = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y) - 0.015;
            let lx = a.pos.x - control.origin.x as f32;
            let lz = a.pos.y - control.origin.y as f32;
            petting.target_pos = Vec3::new(lx, gy + a.species.pet_height() * a.scale, lz);
            a.pet_hold = a.pet_hold.max(0.25);
        } else if a.pet_hold > 0.0 {
            a.pet_hold = (a.pet_hold - dt).max(0.0);
        }

        // Track closest eligible animal for the floating `[F] Elus` prompt.
        let range = if a.affection > 0.3 { PET_RANGE_CALM } else { PET_RANGE_BASE };
        if !overlay_open && !petting.active && a.state != State::Flee && dist_player <= range {
            let gy = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y) - 0.015;
            let lx = a.pos.x - control.origin.x as f32;
            let lz = a.pos.y - control.origin.y as f32;
            let anchor = Vec3::new(lx, gy + a.species.pet_height() * a.scale + 0.36, lz);
            if nearest_pettable.is_none_or(|(_, _, _, best_d)| dist_player < best_d) {
                nearest_pettable = Some((entity, a.species, anchor, dist_player));
            }
        }

        // Gentle AI tick only for animals within active simulation bubble.
        if dt > 0.0 && dist_cam < max_dist + 28.0 {
            if a.pet_hold > 0.0 {
                // Calmly pause and turn head/body gently toward the player while petted.
                a.state = State::Idle;
                let to_p = (player_xz - a.pos).normalize_or(Vec2::new(a.yaw.sin(), a.yaw.cos()));
                let want_yaw = to_p.x.atan2(to_p.y);
                a.yaw = turn_towards(a.yaw, want_yaw, 2.2 * dt);
                a.phase = (a.phase + dt * 2.3) % TAU;
            } else {
                let (walk_spd, flee_spd) = a.species.speeds();
                let to_player = a.pos - player_xz;
                let base_flee = match a.species {
                    Species::Chicken => 3.6,
                    Species::Deer => 8.5,
                    Species::Boar => 5.6,
                    Species::Goat => 3.2,
                    Species::Dog | Species::Tiger => 0.0,
                };
                // Petted animals grow calmer and trust the player!
                let flee_range = base_flee * (1.0 - a.affection * 0.88).max(0.0);
                if flee_range > 0.35 && dist_player < flee_range && a.state != State::Flee {
                    let away = to_player.normalize_or(Vec2::new(a.yaw.sin(), a.yaw.cos()));
                    let cand = a.pos + away * 9.0;
                    if point_clear(control, cand) {
                        a.target = cand;
                        a.state = State::Flee;
                        a.timer = a.rng.range(1.6, 3.0);
                        if a.voice_timer > 0.6 {
                            a.voice_timer = 0.05;
                        }
                    }
                }

                a.timer -= dt;
                if a.timer <= 0.0 {
                    let roll = a.rng.unit();
                    match a.state {
                        State::Idle => {
                            if roll < 0.56 {
                                for _ in 0..8 {
                                    let ang = a.rng.range(0.0, TAU);
                                    let max_r = a.roam_radius;
                                    let rad = a.rng.range(2.5, max_r);
                                    let cand = a.home + Vec2::new(ang.cos() * rad, ang.sin() * rad);
                                    if point_clear(control, cand) {
                                        a.target = cand;
                                        a.state = State::Walk;
                                        a.timer = a.rng.range(3.5, 8.5);
                                        break;
                                    }
                                }
                                if a.state == State::Idle {
                                    a.timer = a.rng.range(1.5, 3.5);
                                }
                            } else if roll < 0.86 {
                                a.state = State::Graze;
                                a.timer = a.rng.range(2.8, 6.0);
                            } else {
                                a.timer = a.rng.range(2.0, 4.5);
                            }
                        }
                        State::Walk | State::Flee => {
                            a.state = if roll < 0.5 { State::Idle } else { State::Graze };
                            a.timer = a.rng.range(2.0, 5.2);
                        }
                        State::Graze => {
                            a.state = State::Idle;
                            a.timer = a.rng.range(1.4, 3.8);
                        }
                    }
                }

                let moving = matches!(a.state, State::Walk | State::Flee);
                if moving {
                    let to_t = a.target - a.pos;
                    let rem = to_t.length();
                    if rem < 0.55 {
                        a.state = State::Idle;
                        a.timer = a.rng.range(1.6, 4.2);
                    } else {
                        let dir = to_t / rem;
                        let target_yaw = dir.x.atan2(dir.y);
                        let turn_rate = if a.state == State::Flee { 5.2 } else { 2.4 };
                        a.yaw = turn_towards(a.yaw, target_yaw, turn_rate * dt);
                        let spd = if a.state == State::Flee { flee_spd } else { walk_spd };
                        let next = a.pos + Vec2::new(a.yaw.sin(), a.yaw.cos()) * spd * dt;
                        if point_clear(control, next) {
                            a.pos = next;
                        } else {
                            a.state = State::Idle;
                            a.timer = a.rng.range(0.6, 1.5);
                        }
                    }
                    let pace = if a.state == State::Flee { 1.9 } else { 1.0 };
                    a.phase = (a.phase + dt * a.rig.gait_freq * pace) % TAU;
                } else {
                    a.phase = (a.phase + dt * 1.9) % TAU;
                }
            }

            // Procedural spatialized vocalizations.
            a.voice_timer -= dt;
            if allow_sound && a.voice_timer <= 0.0 && a.pet_hold <= 0.0 {
                let hear = a.species.hear_radius();
                if dist_player < hear {
                    let falloff = (1.0 - dist_player / hear).powi(2);
                    let base_gain = match a.species {
                        Species::Chicken if a.variant == 0 && is_morning => 0.90,
                        Species::Chicken => 0.52,
                        Species::Dog => 0.65,
                        Species::Boar => 0.62,
                        Species::Tiger => if dist_player < 18.0 { 0.85 } else { 0.55 },
                        Species::Deer => 0.45,
                        Species::Goat => 0.58,
                    };
                    let gain = (base_gain * falloff).clamp(0.0, 1.0);
                    let rel = (a.pos - player_xz).normalize_or(Vec2::ZERO);
                    let pan = rel.dot(cam_right).clamp(-1.0, 1.0);
                    let call_variant = match a.species {
                        Species::Chicken => if a.variant == 0 { 0 } else { 1 },
                        Species::Dog => u8::from(a.rng.unit() > 0.45),
                        _ => 0,
                    };
                    let pitch = a.rng.range(0.90, 1.12);
                    if let Some(snd) = sound.as_deref() {
                        snd.trigger_fauna(a.species, call_variant, gain, pan, pitch);
                    }
                }
                a.voice_timer = match a.species {
                    Species::Chicken if a.variant == 0 && is_morning => a.rng.range(9.0, 19.0),
                    Species::Chicken => a.rng.range(8.0, 22.0),
                    Species::Dog => a.rng.range(12.0, 28.0),
                    Species::Goat => a.rng.range(14.0, 32.0),
                    Species::Boar => a.rng.range(16.0, 36.0),
                    Species::Deer => a.rng.range(18.0, 40.0),
                    Species::Tiger => a.rng.range(16.0, 38.0),
                };
            }
        }

        // Distance + strict behind-camera culling.
        let behind = cam_cull.is_some_and(|c| c.behind(a.pos, 6.0));
        if behind || dist_cam > max_dist {
            a.lod = 3;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        vis.set_if_neq(Visibility::Visible);
        a.lod = if dist_cam < 18.0 {
            0
        } else if dist_cam < 34.0 {
            1
        } else {
            2
        };

        // Ground height + smooth terrain slope pitch matching rendered near/far LOD mesh.
        let lx = a.pos.x - control.origin.x as f32;
        let lz = a.pos.y - control.origin.y as f32;
        let fwd = Vec2::new(a.yaw.sin(), a.yaw.cos());
        let half_span = if a.species == Species::Chicken { 0.12 } else { 0.36 * a.scale };
        let center_y = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y);
        let front_y = fauna_ground_y(
            control,
            chunks_ref,
            focus_chunk,
            a.pos.x + fwd.x * half_span,
            a.pos.y + fwd.y * half_span,
        );
        let back_y = fauna_ground_y(
            control,
            chunks_ref,
            focus_chunk,
            a.pos.x - fwd.x * half_span,
            a.pos.y - fwd.y * half_span,
        );
        let base_y = center_y.min(0.5 * (front_y + back_y)) - 0.015;
        let target_pitch = (back_y - front_y).atan2(half_span * 2.0).clamp(-0.35, 0.35);
        a.pitch += (target_pitch - a.pitch) * (dt * 6.0).clamp(0.0, 1.0);

        let moving = matches!(a.state, State::Walk | State::Flee);
        let bob = if moving {
            let amp = if a.state == State::Flee { 0.028 } else { 0.016 };
            (a.phase * 2.0).sin().abs() * amp
        } else {
            0.0
        };
        tf.translation = Vec3::new(lx, base_y + bob, lz);
        tf.rotation = Quat::from_rotation_y(a.yaw) * Quat::from_rotation_x(a.pitch);
        tf.scale = Vec3::splat(a.scale);

        // Skip child limb animations for far animals; stagger mid-range every 2 frames.
        if a.lod >= 2 || (a.lod == 1 && (*frame + idx as u32) % 2 != 0) {
            continue;
        }

        let phase = a.phase;
        let swing_amp = if moving {
            a.rig.leg_swing * if a.state == State::Flee { 1.35 } else { 1.0 }
        } else {
            0.0
        };

        // Diagonal quadruped gait / alternating biped strut.
        let leg_count = a.legs.len();
        for (i, &leg_ent) in a.legs.iter().enumerate() {
            if let Ok(mut lt) = parts.get_mut(leg_ent) {
                let offset = if leg_count == 2 {
                    if i == 0 { 0.0 } else { std::f32::consts::PI }
                } else {
                    match i {
                        0 | 3 => 0.0,
                        _ => std::f32::consts::PI,
                    }
                };
                lt.rotation = Quat::from_rotation_x((phase + offset).sin() * swing_amp);
            }
        }

        // Head pitch/yaw animation (warm petting lean, pecking, grazing, stalking, idle).
        if let Ok(mut ht) = parts.get_mut(a.head) {
            let (hp, hy, hr) = if a.pet_hold > 0.0 {
                match a.species {
                    Species::Chicken => (0.12 + 0.14 * (phase * 2.2).sin(), 0.10 * phase.sin(), 0.10 * phase.cos()),
                    Species::Dog => (-0.18 + 0.08 * (phase * 2.6).sin(), 0.16 * phase.sin(), 0.16 * (phase * 0.8).cos()),
                    _ => (-0.10 + 0.09 * (phase * 1.9).sin(), 0.12 * phase.sin(), 0.10 * phase.cos()),
                }
            } else {
                let (p, y) = match a.state {
                    State::Graze if a.species == Species::Chicken => {
                        (0.85 + 0.38 * (phase * 4.5).sin().max(0.0), 0.12 * (phase * 1.4).sin())
                    }
                    State::Graze if a.species == Species::Boar => {
                        (0.62 + 0.14 * (phase * 3.0).sin(), 0.15 * (phase * 1.5).sin())
                    }
                    State::Graze => (0.72 + 0.08 * (phase * 2.0).sin(), 0.14 * (phase * 0.9).sin()),
                    State::Flee if a.species == Species::Chicken => (-0.18, 0.0),
                    State::Walk if a.species == Species::Chicken => (0.14 * (phase * 2.0).sin(), 0.0),
                    State::Walk if a.species == Species::Tiger => (0.14 + 0.04 * phase.sin(), 0.08 * phase.cos()),
                    _ => (0.04 * phase.sin(), 0.22 * (phase * 0.65).sin()),
                };
                (p, y, 0.0)
            };
            ht.rotation = Quat::from_rotation_y(hy) * Quat::from_rotation_x(hp) * Quat::from_rotation_z(hr);
        }

        // Tail animation (ecstatic fast wag when petted on dogs, smooth feline sway on tigers).
        if let Ok(mut tlt) = parts.get_mut(a.tail) {
            let wag = match a.species {
                Species::Dog if a.pet_hold > 0.0 => (phase * 6.5).sin() * 0.72,
                Species::Dog => {
                    let rate = if dist_player < 7.0 { 4.2 } else { 2.2 };
                    (phase * rate).sin() * 0.55
                }
                Species::Tiger if a.pet_hold > 0.0 => (phase * 1.8).sin() * 0.45,
                Species::Tiger => (phase * 1.2).sin() * 0.38,
                Species::Chicken if a.pet_hold > 0.0 => (phase * 3.0).sin() * 0.24,
                Species::Chicken => (phase * 1.8).sin() * 0.16,
                _ => (phase * if a.pet_hold > 0.0 { 3.6 } else { 2.4 }).sin() * if a.pet_hold > 0.0 { 0.38 } else { 0.28 },
            };
            tlt.rotation = Quat::from_rotation_y(wag);
        }

        // Chicken wings flap while fleeing or settle softly when petted.
        if let Some([wl, wr]) = a.wings {
            let flap = if a.state == State::Flee {
                0.35 + (phase * 4.5).sin().abs() * 0.95
            } else if a.pet_hold > 0.0 {
                0.08 + (phase * 2.4).sin().abs() * 0.12
            } else {
                0.0
            };
            if let Ok(mut l_t) = parts.get_mut(wl) {
                l_t.rotation = Quat::from_rotation_z(-flap);
            }
            if let Ok(mut r_t) = parts.get_mut(wr) {
                r_t.rotation = Quat::from_rotation_z(flap);
            }
        }
    }

    // Trigger petting when player presses F next to an eligible animal.
    let f_pressed = keys.as_deref().is_some_and(|k| k.just_pressed(KeyCode::KeyF));
    if f_pressed && !overlay_open && !petting.active && let Some((ent, species, _, _)) = nearest_pettable
        && let Ok((_, mut a, _, _)) = animals.get_mut(ent)
    {
        let gy = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y) - 0.015;
        let lx = a.pos.x - control.origin.x as f32;
        let lz = a.pos.y - control.origin.y as f32;
        petting.active = true;
        petting.animal = Some(ent);
        petting.target_pos = Vec3::new(lx, gy + species.pet_height() * a.scale, lz);
        petting.age = 0.0;
        petting.turn = petting.turn.wrapping_add(1);

        a.pet_hold = PET_DURATION;
        a.affection = (a.affection + 0.35).min(1.0);
        a.state = State::Idle;
        a.timer = a.rng.range(3.0, 5.5);

        if let Some(snd) = sound.as_deref() {
            let rel = (a.pos - player_xz).normalize_or(Vec2::ZERO);
            let pan = rel.dot(cam_right).clamp(-1.0, 1.0);
            let call_variant = match species {
                Species::Chicken => 1,
                Species::Dog => 1,
                _ => 0,
            };
            snd.trigger_fauna(species, call_variant, 0.55, pan, a.rng.range(1.02, 1.16));
        }
    }

    // Project lightweight world prompt above nearest pettable animal.
    if let Ok((mut node, mut text, mut pvis)) = prompt.single_mut() {
        if let (Some((_, species, anchor, _)), Some((camera, cam_gtf, _, _))) = (nearest_pettable, cam)
            && let Ok(vp) = camera.world_to_viewport(cam_gtf, anchor)
        {
            node.left = Val::Px((vp.x - 68.0).max(8.0));
            node.top = Val::Px((vp.y - 16.0).max(8.0));
            let label = format!("F   Elus {}", species.label_id());
            if text.0 != label {
                text.0 = label;
            }
            pvis.set_if_neq(Visibility::Visible);
        } else {
            pvis.set_if_neq(Visibility::Hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_procedural_fauna_meshes_are_valid_lean_and_grounded() {
        let mut total_tris = 0usize;
        for sp in Species::ALL {
            for v in 0..sp.variant_count() {
                let raw = mesh::build_species(sp, v);
                let mut sp_tris = 0usize;
                for m in std::iter::once(&raw.body)
                    .chain(std::iter::once(&raw.head))
                    .chain(std::iter::once(&raw.tail))
                    .chain(raw.legs.iter())
                    .chain(raw.wings.iter().flat_map(|w| w.iter()))
                {
                    let pos = m
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .expect("positions")
                        .as_float3()
                        .unwrap();
                    let nrm = m
                        .attribute(Mesh::ATTRIBUTE_NORMAL)
                        .expect("normals")
                        .as_float3()
                        .unwrap();
                    assert!(!pos.is_empty(), "{sp:?} v{v} empty mesh");
                    assert_eq!(pos.len(), nrm.len());
                    assert!(pos.iter().flatten().all(|x| x.is_finite()));
                    assert!(nrm.iter().flatten().all(|x| x.is_finite()));
                    sp_tris += pos.len() / 3;
                }
                assert!(
                    (600..=6500).contains(&sp_tris),
                    "{sp:?} v{v} tri budget unexpected: {sp_tris}"
                );
                let leg_pos = raw.legs[0]
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                let min_y = leg_pos
                    .iter()
                    .map(|p| raw.rig.leg_pivots[0].y + p[1])
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    (-0.04..=0.05).contains(&min_y),
                    "{sp:?} v{v} feet not grounded: min_y={min_y}"
                );
                total_tris += sp_tris;
            }
        }
        assert!(total_tris > 10_000);
        assert!(Species::Chicken.pet_height() > 0.0);
        assert!(Species::Chicken.pet_height() < Species::Dog.pet_height());
        assert!(Species::Dog.pet_height() < Species::Deer.pet_height());
    }

    #[test]
    fn all_fauna_species_feet_touch_ground_plane() {
        for sp in Species::ALL {
            for v in 0..sp.variant_count() {
                let raw = mesh::build_species(sp, v);
                for (li, leg_mesh) in raw.legs.iter().enumerate() {
                    let leg_pos = leg_mesh
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .expect("leg positions")
                        .as_float3()
                        .unwrap();
                    let min_y = leg_pos
                        .iter()
                        .map(|p| raw.rig.leg_pivots[li].y + p[1])
                        .fold(f32::INFINITY, f32::min);
                    assert!(
                        (-0.04..=0.015).contains(&min_y),
                        "{sp:?} v{v} leg {li} not grounded: min_y={min_y}"
                    );
                }
            }
        }
    }

    #[test]
    fn fauna_ground_y_matches_detail_and_far_lod_and_ignores_buildings() {
        let mut control = direct::Control::default();
        // Inject a fake elevated building floor box at (6..12, 6..12) with fy = 9.0 m.
        control.building_floors.push(([6.0, 6.0, 12.0, 12.0], 9.0));

        // fauna_ground_y must ignore building_floors and return pure terrain bed height.
        let bare_in = control.floor(9.0, 9.0, false);
        let fauna_in = fauna_ground_y(&control, None, (0, 0), 9.0, 9.0);
        assert!(
            (fauna_in - bare_in).abs() < 1e-5,
            "fauna_ground_y ({fauna_in}) must ignore building_floors and match bare terrain ({bare_in})"
        );
        // point_clear must reject positions inside or too close to the building footprint.
        assert!(!point_clear(&control, Vec2::new(9.0, 9.0)));
        assert!(!point_clear(&control, Vec2::new(5.5, 9.0)));

        // Far-LOD coordinate (50.5, 14.5) with focus_chunk (0, 0): chunk is (3, 0), dist = 3 > 2.
        let (wx, wz) = (50.5_f32, 14.5_f32);
        let far_y = fauna_ground_y(&control, None, (0, 0), wx, wz);
        let (i, j) = ((wx.floor() as i32).div_euclid(4) * 4, (wz.floor() as i32).div_euclid(4) * 4);
        let (u, v) = ((wx - i as f32) * 0.25, (wz - j as f32) * 0.25);
        let h00 = control.vertex(i, j);
        let h10 = control.vertex(i + 4, j);
        let h01 = control.vertex(i, j + 4);
        let h11 = control.vertex(i + 4, j + 4);
        let expected_far = if u + v <= 1.0 {
            h00 * (1.0 - u - v) + h10 * u + h01 * v
        } else {
            h11 * (u + v - 1.0) + h10 * (1.0 - v) + h01 * (1.0 - u)
        };
        assert!(
            (far_y - expected_far).abs() < 1e-5,
            "far-LOD fauna_ground_y ({far_y}) must match build_far triangle ({expected_far})"
        );
    }
}
