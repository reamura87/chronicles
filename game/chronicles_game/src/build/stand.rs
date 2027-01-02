//! Houses in the world: which of their meshes are shown, and when they are
//! made. A house has one mesh for its walls and one for its roof, fine when
//! somebody is near and coarse from afar, and both are made on another thread
//! so that a frame never waits for them.
use super::{
    frame::Land,
    surface::{Drawing, Masonry, Materials},
    *,
};
use bevy::render::primitives::Aabb;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

/// Closer than this a house is shown with everything in it.
const NEAR: f32 = 46.0;
/// It keeps that until one is this far away.
const FAR: f32 = 58.0;
/// The same two where houses stand wall to wall, and from where on only their
/// outside is drawn.
const TOWN: [f32; 4] = [15.0, 19.0, 34.0, 39.0];
/// This many houses are a town.
const MANY: usize = 14;
/// How bright fires and lamps are, and the daylight in a room.
const LAMP: f32 = 80.;
const DAY: f32 = 130.;

/// Progress in steps, and how much is drawn: 2 is all of it.
type Look = (u16, u8);

struct Made {
    look: Look,
    /// What stands, then what is still only a drawing.
    stands: mesh::BuildingMeshes,
    wanted: Option<mesh::BuildingMeshes>,
}

pub(super) struct VisualSlot {
    pub root: Entity,
    pub roof: Entity,
    pub shell: Entity,
    wanted: [Entity; 2],
    /// The fire first, then the lamps.
    lights: Vec<(Entity, bool)>,
    pub base_y: f32,
    /// What the camera must know of it, once it stands.
    pub sight: Option<super::sight::Sight>,
    shown: Option<Look>,
    job: Option<Task<Made>>,
    /// The upper storeys, while the player is in the house.
    pub rooms: Option<super::aloft::Rooms>,
}

impl VisualSlot {
    #[cfg(test)]
    pub fn new(root: Entity, roof: Entity, light: Entity, base_y: f32) -> Self {
        Self::lit(root, roof, vec![(light, false)], base_y)
    }

    fn lit(root: Entity, roof: Entity, lights: Vec<(Entity, bool)>, base_y: f32) -> Self {
        Self {
            root,
            roof,
            shell: root,
            wanted: [root; 2],
            lights,
            base_y,
            sight: None,
            shown: None,
            job: None,
            rooms: None,
        }
    }
}

/// The drawing of a house in blueprint mode: its walls, or its roof.
#[derive(Component)]
pub(crate) struct GhostVisual {
    roof: bool,
}

impl GhostVisual {
    /// Something else that is drawn with it.
    pub fn extra() -> Self {
        Self { roof: false }
    }
}

/// A part of the land in the look of the houses.
pub(super) fn mesh_pair(mesh: Handle<Mesh>, mats: &Materials) -> impl Bundle {
    (
        RenderLayers::layer(0),
        Mesh3d(mesh),
        MeshMaterial3d(mats.solid.clone()),
    )
}

#[derive(Resource, Default)]
pub(super) struct GhostJob(Option<Task<mesh::BuildingMeshes>>);

/// An empty drawing, so that the first frame already has something to show.
pub(super) fn spawn_ghost(
    mut commands: Commands,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mats) = mats else { return };
    for roof in [false, true] {
        commands.spawn((
            GhostVisual { roof },
            RenderLayers::layer(0),
            Mesh3d(meshes.add(kit::Kit::new(1., false, false).mesh())),
            MeshMaterial3d(mats.plan.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::pbr::NotShadowCaster,
        ));
    }
}

#[allow(clippy::type_complexity)] // Bevy system parameters
#[allow(clippy::too_many_arguments)]
pub(super) fn sync_ghost(
    mut commands: Commands,
    mut planner: ResMut<Planner>,
    village: Res<Village>,
    control: Res<direct::Control>,
    mats: Option<Res<Materials>>,
    mut job: ResMut<GhostJob>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ghost: Query<
        (
            Entity,
            &GhostVisual,
            &mut Mesh3d,
            &mut MeshMaterial3d<Drawing>,
            &mut Transform,
            &mut Visibility,
        ),
        Without<draft::Marks>,
    >,
) {
    let Some(mats) = mats else { return };
    let ready = job.0.as_mut().and_then(|t| block_on(poll_once(t)));
    if let Some(made) = ready {
        job.0 = None;
        let [walls, roof] = [made.shell, made.roof].map(|m| meshes.add(m));
        for (e, g, mut mesh, ..) in &mut ghost {
            commands.entity(e).remove::<Aabb>();
            mesh.0 = if g.roof { roof.clone() } else { walls.clone() };
        }
    }
    let at = (planner.open && !planner.board.active).then(|| {
        let o = control.local(planner.draft.origin);
        Vec3::new(o.x, planner.base(&control), o.y)
    });
    let roofless = planner.roofless;
    for (_, g, _, _, mut place, mut vis) in &mut ghost {
        vis.set_if_neq(if at.is_none() || (g.roof && roofless) {
            Visibility::Hidden
        } else {
            Visibility::Visible
        });
        if let Some(at) = at {
            place.set_if_neq(placed(&planner.draft, at));
        }
    }
    if !planner.open || planner.board.active || !planner.ghost_dirty || job.0.is_some() {
        return;
    }
    planner.ghost_dirty = false;
    // A pointer preview does not move the committed footprint. Dragging
    // the site is the exception. Staking always checks the land again.
    let good = if planner.tool == Tool::Move && planner.from.is_some() {
        site_free(&planner.draft, &control, &village, planner.editing).is_ok()
    } else {
        planner.plot_clear
    };
    for (_, _, _, mut mat, ..) in &mut ghost {
        let want = if good { &mats.plan } else { &mats.refused };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
    let base = planner.base(&control);
    let bp = planner.shown();
    let level = planner.level;
    let cut = roofless && !bp.upper.is_empty();
    let land = if cut && level > 0 {
        Land::flat()
    } else {
        land_of(&bp, &control, base)
    };
    job.0 = Some(AsyncComputeTaskPool::get().spawn(async move {
        if cut {
            mesh::cutaway(&bp, &land, level)
        } else {
            mesh::raise(&bp, &land, 1., false, true)
        }
    }));
}

pub(super) fn land_of(bp: &Blueprint, control: &direct::Control, base: f32) -> Land {
    let origin = IVec2::new(bp.origin.x.div_euclid(10), bp.origin.z.div_euclid(10));
    let basis = axis(bp);
    let side = bp
        .projected_cells()
        .map(|&(x, z)| i32::from(x.max(z)) + 1)
        .max()
        .unwrap_or(1);
    if !planet::home(origin.x, origin.y) {
        let offset = Vec2::new(
            scene_units(bp.origin.x.rem_euclid(10)),
            scene_units(bp.origin.z.rem_euclid(10)),
        );
        return Land::sample(side, |x, z| {
            let g = origin
                + (offset + basis.rotate(super::shape(bp, Vec2::new(x, z))))
                    .round()
                    .as_ivec2();
            control.surface(g).site.bed - base
        });
    }
    let o = (scene_units(bp.origin.x), scene_units(bp.origin.z));
    Land::sample(side, |x, z| {
        let q = basis.rotate(super::shape(bp, Vec2::new(x, z)));
        control.earth.height(o.0 + q.x, o.1 + q.y) - base
    })
}

/// Where people look from, near enough.
fn eye(
    session: &SimulationSession,
    player: &market::Player,
    rig: Option<&CameraRig>,
    control: &direct::Control,
    flight: Option<Vec3>,
) -> (Option<GroundPoint>, Vec2) {
    let at = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
        .map(|s| s.position());
    // Keep physical occupancy on the actor, and visual range on the lens.
    let focus = flight.map(|eye| control.point(eye)).or(at).map_or_else(
        || rig.map_or(Vec2::ZERO, |r| Vec2::new(r.target.x, r.target.z)),
        |p| Vec2::new(scene_units(p.x), scene_units(p.z)),
    );
    (at, focus)
}

fn middle(bp: &Blueprint) -> Vec2 {
    let o = Vec2::new(scene_units(bp.origin.x), scene_units(bp.origin.z));
    let half = bp
        .indoor_cell_bounds()
        .map_or(Vec2::ZERO, |(x0, z0, x1, z1)| {
            Vec2::new(
                f32::from(x0) + f32::from(x1) + 1.,
                f32::from(z0) + f32::from(z1) + 1.,
            ) * 0.5
        });
    o + axis(bp).rotate(super::shape(bp, half))
}

/// Put up, renew and take down the meshes of the village.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn sync_visuals(
    mut commands: Commands,
    mut village: ResMut<Village>,
    control: Res<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    rig: Option<Res<CameraRig>>,
    view: Option<Res<viewpoint::View>>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut places: Query<&mut Transform>,
    mut shapes: Query<&mut Mesh3d>,
) {
    let Some(mats) = mats else { return };
    if village.ledger.is_empty() && village.visuals.is_empty() {
        return;
    }
    let village = &mut *village;
    let all = std::mem::take(&mut village.visuals_dirty);
    let stale = std::mem::take(&mut village.stale);
    let ledger = &village.ledger;
    let flight = view.as_deref().and_then(viewpoint::View::flight_eye);
    let control = viewpoint::View::render_land(view.as_deref(), &control);
    let (_, focus) = eye(&session, &player, rig.as_deref(), control, flight);
    let resident = |bp: &Blueprint| {
        control.area.bounds.contains(bp.origin)
            || Vec2::new(scene_units(bp.origin.x), scene_units(bp.origin.z))
                .distance_squared(focus) <= (country::FAR as f32).powi(2)
    };
    village.visuals.retain(|id, slot| {
        let keep = !all && !stale.contains(id)
            && ledger.buildings.get(id).is_some_and(|b| resident(&b.blueprint));
        if !keep {
            commands.entity(slot.root).despawn();
        }
        keep
    });
    let many = village.ledger.buildings.len() >= MANY;
    for (&id, record) in &village.ledger.buildings {
        let bp = &record.blueprint;
        if !resident(bp) {
            continue;
        }
        let slot = village
            .visuals
            .entry(id)
            .or_insert_with(|| put_up(&mut commands, &mut meshes, &mats, bp, control));
        // The origin of the world moves with the player.
        let at = control.local(bp.origin);
        if let Ok(mut t) = places.get_mut(slot.root)
            && (t.translation.x != at.x || t.translation.z != at.y)
        {
            t.translation.x = at.x;
            t.translation.z = at.y;
        }
        if record.is_complete() && slot.sight.is_none() {
            slot.sight = Some(super::sight::Sight::new(bp));
        }
        if village.wrecks.contains(&id) {
            slot.job = None;
            continue;
        }
        if let Some(made) = slot.job.as_mut().and_then(|t| block_on(poll_once(t))) {
            slot.job = None;
            slot.shown = Some(made.look);
            let mut hang = |e: Entity, mut m: Mesh| {
                if let Ok(mut shape) = shapes.get_mut(e) {
                    // The blueprint owns all later edits. Damage and LOD
                    // changes replace these meshes rather than reading them.
                    m.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
                    shape.0 = meshes.add(m);
                }
            };
            for e in [slot.shell, slot.roof, slot.wanted[0], slot.wanted[1]] {
                // Bevy measures a mesh only once, and this is another one.
                commands.entity(e).remove::<Aabb>();
            }
            hang(slot.shell, made.stands.shell);
            hang(slot.roof, made.stands.roof);
            let wanted = made.wanted.map_or_else(
                || [(); 2].map(|()| kit::Kit::new(1., false, false).mesh()),
                |w| [w.shell, w.roof],
            );
            for (e, m) in slot.wanted.into_iter().zip(wanted) {
                hang(e, m);
            }
        }
        let far = middle(bp).distance(focus);
        let far = flight.map_or(far, |eye| far.hypot(eye.y - slot.base_y));
        let had = slot.shown.map_or(0, |s| s.1);
        let [near, near_off, mid, mid_off] = if many {
            TOWN
        } else {
            [NEAR, FAR, f32::INFINITY, f32::INFINITY]
        };
        let level = if far < if had == 2 { near_off } else { near } {
            2
        } else {
            u8::from(far < if had >= 1 { mid_off } else { mid } || !record.is_complete())
        };
        let step = if record.is_complete() {
            120
        } else {
            (record.progress * 119.0).floor() as u16
        };
        let look = (step, level);
        if slot.job.is_none() && slot.shown != Some(look) {
            let land = land_of(bp, control, slot.base_y);
            let bp = bp.clone();
            slot.job = Some(AsyncComputeTaskPool::get().spawn(async move {
                let now = if step == 120 {
                    1.
                } else {
                    f32::from(step) / 119.
                };
                Made {
                    look,
                    stands: if level == 0 {
                        mesh::raise_far(&bp, &land)
                    } else {
                        mesh::raise(&bp, &land, now, false, level == 2)
                    },
                    wanted: (step < 120).then(|| mesh::raise(&bp, &land, now, true, false)),
                }
            }));
        }
    }
}

fn put_up(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &Materials,
    bp: &Blueprint,
    control: &direct::Control,
) -> VisualSlot {
    let base_y = anchor_ground_y(bp, control);
    let at = control.local(bp.origin);
    let empty = meshes.add(kit::Kit::new(1., false, false).mesh());
    let style = style_for(bp.era, bp.culture);
    let root = commands
        .spawn((
            placed(bp, Vec3::new(at.x, base_y, at.y)),
            Visibility::Visible,
        ))
        .id();
    let mut part = |material: &Handle<Masonry>| {
        commands
            .spawn((
                RenderLayers::layer(0),
                Mesh3d(empty.clone()),
                MeshMaterial3d(material.clone()),
                ChildOf(root),
            ))
            .id()
    };
    let (shell, roof) = (part(&mats.solid), part(&mats.solid));
    let wanted = [(); 2].map(|()| {
        commands
            .spawn((
                RenderLayers::layer(0),
                Mesh3d(empty.clone()),
                MeshMaterial3d(mats.wanted.clone()),
                bevy::pbr::NotShadowCaster,
                ChildOf(root),
            ))
            .id()
    });
    // Three are enough: the fire, and the lamps farthest from it.
    let mut spots = home::lights(bp);
    if let Some(&(first, _)) = spots.first() {
        spots[1..].sort_by(|a, b| b.0.distance(first).total_cmp(&a.0.distance(first)));
    }
    let lights = spots
        .into_iter()
        .take(3)
        .map(|(at, fire)| {
            let [x, z] = bp.plan_point(at.x, at.z);
            let at = Vec3::new(x, at.y, z);
            let light = PointLight {
                color: Color::srgb(1.0, 0.70, 0.40),
                intensity: 0.0,
                range: 11.0,
                radius: 0.12,
                shadows_enabled: false,
                ..default()
            };
            let at = Transform::from_translation(at + Vec3::Y * (style.floor_height + 0.35));
            (commands.spawn((light, at, ChildOf(root))).id(), fire)
        })
        .collect();
    VisualSlot {
        shell,
        wanted,
        ..VisualSlot::lit(root, roof, lights, base_y)
    }
}

/// Daylight that comes in by the doors and windows and goes round in the room
/// one is in. It hangs near the ceiling between the lens and the player.
#[derive(Component)]
pub(super) struct Within;

#[allow(clippy::too_many_arguments)]
pub(super) fn day_within(
    mut commands: Commands,
    village: Res<Village>,
    control: Res<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    ambient: Option<Res<AmbientLight>>,
    time: Res<Time>,
    camera: Query<&Transform, (water_view::mirror::MainCamera, Without<Within>)>,
    mut lamp: Query<(&mut PointLight, &mut Transform), With<Within>>,
) {
    let Ok((mut light, mut place)) = lamp.single_mut() else {
        if !village.ledger.is_empty() && lamp.is_empty() {
            let light = PointLight {
                color: Color::srgb(0.93, 0.96, 1.0),
                intensity: 0.,
                range: 9.,
                radius: 0.5,
                shadows_enabled: false,
                ..default()
            };
            commands.spawn((Within, light, Transform::default()));
        }
        return;
    };
    let at = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
        .filter(|_| village.player_inside.is_some())
        .map(|s| control.local(s.position()));
    let room = at.and_then(|p| {
        let y = control.own_ground(p.x, p.y);
        Some((p, village.room(&control, Vec3::new(p.x, y + 1., p.y))?))
    });
    let want = if let Some((p, [low, high])) = room {
        let lens = camera.single().map_or(p, |t| t.translation.xz());
        // Well before the wall in between, or it would burn a hole in it.
        let way = (lens - p).normalize_or(Vec2::Y);
        let y = (high - 0.35).min(low + 2.1);
        let from = Vec3::new(p.x, low + 1.2, p.y);
        let long = 1.8;
        let free = village.free(
            &control,
            from,
            from + Vec3::new(way.x, 0., way.y) * long,
            0.1,
        );
        let to = p + way * (free * long - 0.9).min(0.9);
        place.translation = Vec3::new(to.x, y, to.y);
        ambient.map_or(200., |a| a.brightness) * DAY
    } else {
        0.
    };
    // Eyes take a moment to get used to a room.
    let next = light.intensity + (want - light.intensity) * (1. - (-3.5 * time.delta_secs()).exp());
    let next = if (next - want).abs() < 1. { want } else { next };
    if light.intensity != next {
        light.intensity = next;
    }
}

/// Take the roof off for the view from above, hide what lies behind the
/// camera, and light the fires of the houses one is near to.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    time: Res<Time>,
    mut village: ResMut<Village>,
    (session, control): (Res<SimulationSession>, Res<direct::Control>),
    player: Res<market::Player>,
    cinema: Option<Res<cinema::Cinema>>,
    settings: Option<Res<settings::Settings>>,
    rig: Option<Res<CameraRig>>,
    (view, editor): (Option<Res<viewpoint::View>>, Option<Res<studio::Editor>>),
    camera: Query<(&Transform, &Projection), water_view::mirror::MainCamera>,
    mut seen: Query<&mut Visibility>,
    mut lights: Query<&mut PointLight>,
) {
    if village.ledger.is_empty() {
        if village.player_inside.is_some() {
            village.player_inside = None;
        }
        return;
    }
    let flight = view.as_deref().and_then(viewpoint::View::flight_eye);
    let land = viewpoint::View::render_land(view.as_deref(), &control);
    let (at, focus) = eye(&session, &player, rig.as_deref(), land, flight);
    let inside = at.and_then(|p| {
        village
            .ledger
            .buildings
            .iter()
            .find(|(_, b)| b.is_complete() && b.blueprint.inside_indoor(p))
            .map(|(&id, _)| id)
    });
    // Upstairs a room may lie over the porch.
    let inside = control.storey().map(|s| s.0).or(inside);
    if village.player_inside != inside {
        village.player_inside = inside;
    }
    let reach = if flight.is_some() {
        country::FAR as f32
    } else {
        settings
            .as_deref()
            .map_or(f32::INFINITY, |s| s.render_distance + 24.0)
    };
    let cull = view.as_deref().and_then(|v| {
        camera
            .single()
            .ok()
            .and_then(|c| viewpoint::CameraCull::from_camera(c, v, editor.as_deref()))
    });
    let mut show = |e: Entity, yes: bool, as_is: Visibility| {
        if let Ok(mut v) = seen.get_mut(e) {
            v.set_if_neq(if yes { as_is } else { Visibility::Hidden });
        }
    };
    let now = time.elapsed_secs();
    let lit = if village.visuals.len() >= MANY {
        12.
    } else {
        26.
    };
    for (&id, slot) in &village.visuals {
        let Some(rec) = village.ledger.buildings.get(&id) else {
            continue;
        };
        let mid = middle(&rec.blueprint);
        let far = mid.distance(focus);
        let mine = flight.is_none() && inside == Some(id);
        let local_mid = land.local(rec.blueprint.origin)
            + (mid - Vec2::new(scene_units(rec.blueprint.origin.x), scene_units(rec.blueprint.origin.z)));
        let behind = !mine && cull.is_some_and(|c| c.behind(local_mid, 16.0));
        show(slot.root, far <= reach && !behind, Visibility::Visible);
        let rooms = slot.rooms.as_ref().is_some_and(|r| !r.parts.is_empty());
        let off = mine && (rooms || !cinema.as_deref().is_some_and(|c| c.on));
        show(slot.roof, !off, Visibility::Visible);
        for (n, &(e, fire)) in slot.lights.iter().enumerate() {
            let Ok(mut light) = lights.get_mut(e) else {
                continue;
            };
            let want = if rec.is_complete() && far < lit {
                let base = style_for(rec.blueprint.era, rec.blueprint.culture).warm_lamp_intensity;
                // Fire is never still.
                let t = now * if fire { 1. } else { 0.4 } + (id.0 + n as u64) as f32 * 3.7;
                let live = 1. + 0.10 * (t * 9.1).sin() * (t * 5.3).cos() + 0.05 * (t * 17.).sin();
                base * LAMP * live * if fire { 1.5 } else { 1. }
            } else {
                0.
            };
            if light.intensity != want {
                light.intensity = want;
            }
        }
    }
}
