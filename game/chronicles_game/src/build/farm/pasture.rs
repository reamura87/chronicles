//! Shared meshes for the village manger, with and without fresh fodder.
use super::*;
use chronicles_sim::company::Pasture;

const STAGES: usize = 2 * (Pasture::SIDES as usize + 1);

/// Three solid sides, plus two short front panels and an open keeper gate.
pub(crate) fn yard_walls(pen: Pasture) -> [chronicles_core::WalkRect; 5] {
    let GroundPoint { x, z } = pen.at;
    let h = Pasture::HALF;
    let end = h - 8;
    let mid = h - end / 2;
    [
        direct::rect(x, z - h, h, 3),
        direct::rect(x - h, z, 3, h),
        direct::rect(x + h, z, 3, h),
        direct::rect(x - mid, z + h, end / 2, 3),
        direct::rect(x + mid, z + h, end / 2, 3),
    ]
}

fn enclosure(k: &mut Kit, sides: u8, wood: Vec3) {
    let h = Pasture::HALF as f32 * 0.1;
    let a = Vec3::new(-h, 0., -h);
    let b = Vec3::new(h, 0., -h);
    let c = Vec3::new(-h, 0., h);
    let d = Vec3::new(h, 0., h);
    let mut panel = |p: Vec3, q: Vec3| {
        for foot in [p, q] {
            k.rod(
                foot - Vec3::Y * 0.5,
                foot + Vec3::Y * 1.22,
                [0.088, 0.065],
                7,
                Pole,
                wood,
            );
        }
        for y in [0.28, 0.65, 1.04] {
            k.beam(
                p + Vec3::Y * y,
                q + Vec3::Y * y,
                0.067,
                0.118,
                Vec3::Y,
                Timber,
                wood,
            );
        }
    };
    for (p, q) in [(a, b), (a, c), (b, d)].into_iter().take(sides as usize) {
        panel(p, q);
    }
    if sides < Pasture::SIDES {
        return;
    }
    for edge in [c, d] {
        panel(edge, Vec3::new(edge.x.signum() * 0.8, 0., h));
    }
    // Weather shelter above the back of the yard, with a pitched plank roof.
    for x in [-1.8, 0., 1.8] {
        let lower = Vec3::new(x, 1.68, -h);
        let upper = Vec3::new(x, 2.14, -0.95);
        for top in [lower, upper] {
            k.rod(Vec3::new(x, -0.5, top.z), top, [0.09, 0.067], 8, Pole, wood);
        }
        k.beam(lower, upper, 0.12, 0.14, Vec3::Y, Timber, wood);
    }
    for i in 0..18 {
        let x = (i as f32 - 8.5) * 0.224;
        k.beam(
            Vec3::new(x, 1.74, -h - 0.18),
            Vec3::new(x, 2.29, -0.82),
            0.227,
            0.079,
            Vec3::Y,
            Timber,
            wood * (0.76 + 0.045 * (i % 4) as f32),
        );
    }
}

#[derive(Component)]
pub(in crate::build) struct Manger(u64);

fn draw(full: bool, sides: u8) -> Mesh {
    let mut k = Kit::new(1., false, true);
    let wood = Vec3::new(0.68, 0.52, 0.37);
    k.block(
        Vec3::new(-0.64, 0.2, -0.14),
        Vec3::new(0.64, 0.24, 0.14),
        Timber,
        wood,
    );
    for side in [-1., 1.] {
        let x = side * 0.62;
        k.block(
            Vec3::new(x - 0.03, 0.2, -0.21),
            Vec3::new(x + 0.03, 0.49, 0.21),
            Timber,
            wood,
        );
        let z = side * 0.17;
        k.beam(
            Vec3::new(-0.6, 0.345, z),
            Vec3::new(0.6, 0.345, z),
            0.045,
            0.27,
            Vec3::new(0., 1., side * 0.29),
            Timber,
            wood,
        );
        for dz in [-1., 1.] {
            k.rod(
                Vec3::new(x * 0.8, -0.19, dz * 0.22),
                Vec3::new(x * 0.8, 0.35, -dz * 0.12),
                [0.045, 0.034],
                7,
                Pole,
                wood,
            );
        }
    }
    if full {
        for i in 0..7 {
            let x = i as f32 * 0.16 - 0.48;
            k.stone(
                Vec3::new(x, 0.4, 0.),
                Vec3::new(0.16, 0.12, 0.155),
                i,
                Thatch,
                Vec3::new(0.72, 0.7, 0.35),
            );
        }
    }
    enclosure(&mut k, sides, wood);
    k.mesh()
}

#[derive(Default)]
pub(in crate::build) struct Mangers {
    checked: Option<(u64, IVec2, usize, u64)>,
    art: [Option<Handle<Mesh>>; STAGES],
    nearby: Vec<(u64, Vec3, usize)>,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::build) fn show(
    mut commands: Commands,
    session: Res<SimulationSession>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut visible: Query<(Entity, &Manger, &mut Mesh3d, &mut Transform)>,
    mut cache: Local<Mangers>,
) {
    let Some(mats) = mats else { return };
    let sim = &session.0;
    let pens = sim.pastures();
    if pens.len() == 0 && visible.is_empty() {
        return;
    }
    let stamp = (sim.tick(), control.origin, pens.len(), sim.herd_revision());
    if cache.checked == Some(stamp) {
        return;
    }
    cache.checked = Some(stamp);
    let Some(at) = sim
        .world()
        .spatial_state(&direct::actor(player.index))
        .map(|s| s.position())
    else {
        return;
    };
    let cache = &mut *cache;
    let art = &mut cache.art;
    let near = &mut cache.nearby;
    near.clear();
    for (id, pen) in pens {
        if pen.at.distance_squared(at) > i128::from((SEEN * 10.) as i32).pow(2) {
            continue;
        }
        let p = control.local(pen.at);
        let pos = Vec3::new(p.x, control.ground_y(p.x, p.y), p.y);
        let full = pen.fodder > 0 || pen.ready.is_some_and(|tick| tick > sim.tick());
        let kind = 2 * usize::from(pen.rails) + usize::from(full);
        art[kind].get_or_insert_with(|| meshes.add(draw(full, pen.rails)));
        near.push((id, pos, kind));
    }
    for (entity, manger, mut mesh, mut transform) in &mut visible {
        let Some(k) = near.iter().position(|(id, ..)| *id == manger.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let (_, pos, kind) = near.swap_remove(k);
        if Some(&mesh.0) != art[kind].as_ref() {
            mesh.0 = art[kind].as_ref().unwrap().clone();
        }
        if transform.translation != pos {
            transform.translation = pos;
        }
    }
    for (id, pos, kind) in near.drain(..) {
        commands.spawn((
            Manger(id),
            stand::mesh_pair(art[kind].as_ref().unwrap().clone(), &mats),
            Transform::from_translation(pos),
            Name::new("Kandang dan palung ternak"),
        ));
    }
}

#[test]
fn empty_and_full_mangers_have_geometry() {
    let mut previous = 0;
    for sides in 0..=Pasture::SIDES {
        let bare = draw(false, sides).count_vertices();
        assert!(bare > previous && draw(true, sides).count_vertices() > bare);
        previous = bare;
    }
}
