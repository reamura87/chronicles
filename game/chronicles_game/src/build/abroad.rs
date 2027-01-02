//! What stands out in the country: mills and haystacks round the town, and
//! the places at the ends of its roads. Nobody lives there yet and no door
//! opens, so one mesh for every square is enough.
use super::{frame, kit::Kit, mesh, stand, surface::Materials, town};
use crate::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use chronicles_build::{Blueprint, town::Thing};
use country::Country;
use std::sync::Arc;

/// Four squares of the streets.
const WIDE: i32 = 32;

struct Part {
    entity: Entity,
    at: GroundPoint,
    job: Option<Task<Mesh>>,
}

#[derive(Resource, Default)]
pub(super) struct Abroad {
    of: Option<Arc<Country>>,
    parts: Vec<Part>,
}

fn cell(p: Vec2) -> (i32, i32) {
    let c = (p / WIDE as f32).floor().as_ivec2();
    (c.x, c.y)
}

fn middle(bp: &Blueprint) -> Vec2 {
    let n = bp.cells.len().max(1) as f32;
    let sum: Vec2 = bp
        .cells
        .keys()
        .map(|c| Vec2::new(f32::from(c.0) + 0.5, f32::from(c.1) + 0.5))
        .sum();
    Vec2::new(scene_units(bp.origin.x), scene_units(bp.origin.z)) + sum / n
}

/// Everything in one square, measured from its corner.
fn raise(c: &Country, square: (i32, i32)) -> Mesh {
    let o = Vec2::new((square.0 * WIDE) as f32, (square.1 * WIDE) as f32);
    let mut out = Kit::new(1., false, false);
    for t in c.things.iter().filter(|t| cell(Vec2::from(t.at)) == square) {
        let p = Vec2::from(t.at);
        out.stand(Vec3::new(p.x - o.x, c.height(p), p.y - o.y), t.facing.yaw());
        town::thing(&mut out, t, c.pattern());
        out.home();
    }
    let mut out = out.mesh();
    let mut add = |m: Mesh, by: Vec3| {
        if m.count_vertices() > 0 {
            let _ = out.merge(&m.translated_by(by));
        }
    };
    for q in &c.neighbours {
        let at = q.at.as_vec2();
        for h in &q.town.houses {
            if cell(at + middle(h)) != square {
                continue;
            }
            let p = at + Vec2::new(scene_units(h.origin.x), scene_units(h.origin.z));
            let base = h
                .cells
                .keys()
                .flat_map(|k| {
                    let k = Vec2::new(f32::from(k.0), f32::from(k.1));
                    [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(|d| c.height(p + k + d))
                })
                .fold(f32::MIN, f32::max);
            let land = frame::Land::new(|x, z| c.height(p + Vec2::new(x, z)) - base);
            let made = mesh::raise_far(h, &land);
            let by = Vec3::new(p.x - o.x, base, p.y - o.y);
            add(made.shell, by);
            add(made.roof, by);
        }
        // Its middle lies on a corner of the streets' squares, if on none here.
        const PLOT: i32 = town::PLOT;
        let from = (o - at - PLOT as f32).as_ivec2() / PLOT;
        for i in from.x - 1..=from.x + 4 {
            for j in from.y - 1..=from.y + 4 {
                let corner = at + Vec2::new((i * PLOT) as f32, (j * PLOT) as f32);
                if cell(corner + PLOT as f32 / 2.) != square || !q.town.within(i, j, PLOT) {
                    continue;
                }
                let mut k = Kit::new(1., false, false);
                let high = |x: f32, z: f32| c.height(at + Vec2::new(x, z));
                town::stand(&mut k, &q.town, &high, (i, j));
                let by = corner - o;
                add(k.mesh(), Vec3::new(by.x, 0., by.y));
            }
        }
    }
    out
}

/// Put it up once, when a world begins, and take it down with it.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    mut abroad: ResMut<Abroad>,
    village: Res<super::Village>,
    control: Res<direct::Control>,
    rig: Option<Res<CameraRig>>,
    view: Option<Res<viewpoint::View>>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut places: Query<&mut Transform>,
) {
    let Some(mats) = mats else { return };
    // A world without a town has nobody who would have cleared the land.
    // Whoever comes near another place finds it standing.
    let control = viewpoint::View::render_land(view.as_deref(), &control);
    let lens = view
        .as_deref()
        .and_then(viewpoint::View::flight_eye)
        .or_else(|| rig.as_deref().map(|r| r.target));
    let here = lens.map_or(IVec2::ZERO, |p| {
        control.global(p.x.round() as i32, p.z.round() as i32)
    });
    let now = village.town.as_ref().and_then(|_| country::soon(here));
    let same = match (&abroad.of, &now) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    if !same {
        for p in abroad.parts.drain(..) {
            commands.entity(p.entity).despawn();
        }
        if let Some(c) = &now {
            let mut squares = std::collections::BTreeSet::new();
            squares.extend(c.things.iter().map(|t: &Thing| cell(Vec2::from(t.at))));
            for q in &c.neighbours {
                let at = q.at.as_vec2();
                squares.extend(q.town.houses.iter().map(|h| cell(at + middle(h))));
                let r = q.town.reach / town::PLOT + 1;
                for i in -r..r {
                    for j in -r..r {
                        if q.town.within(i, j, town::PLOT) {
                            let p = Vec2::new(i as f32 + 0.5, j as f32 + 0.5);
                            squares.insert(cell(at + p * town::PLOT as f32));
                        }
                    }
                }
            }
            for square in squares {
                let of = c.clone();
                let job = AsyncComputeTaskPool::get().spawn(async move { raise(&of, square) });
                abroad.parts.push(Part {
                    entity: commands
                        .spawn((Transform::default(), Visibility::Visible))
                        .id(),
                    at: GroundPoint {
                        x: planet::wrap(c.middle.x + square.0 * WIDE) * 10,
                        z: (c.middle.y + square.1 * WIDE) * 10,
                    },
                    job: Some(job),
                });
            }
        }
        abroad.of = now;
    }
    for part in &mut abroad.parts {
        let p = control.local(part.at);
        if let Ok(mut t) = places.get_mut(part.entity)
            && (t.translation.x != p.x || t.translation.z != p.y)
        {
            t.translation = Vec3::new(p.x, 0., p.y);
        }
        if let Some(mesh) = part.job.as_mut().and_then(|t| block_on(poll_once(t))) {
            part.job = None;
            if mesh.count_vertices() > 0 {
                commands
                    .entity(part.entity)
                    .insert(stand::mesh_pair(meshes.add(mesh), &mats));
            }
        }
    }
}
