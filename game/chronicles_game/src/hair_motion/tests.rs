use super::*;

fn subject(style: u8) -> Profile {
    Profile {
        broad: false,
        iris: 1,
        style,
        cloth: 0,
        seed: 471938,
        origin: profile::Origin {
            lineage: 0,
            region: 0,
        },
        sliders: [50; profile::COUNT],
    }
}

fn bound(style: u8) -> Hair {
    let p = subject(style);
    Hair::bind(&mut Part::Locks.geometry(p), p)
}

#[test]
fn seeded_locks_are_repeatable_and_indexed_for_all_five_cuts() {
    for style in 0..5 {
        let mut p = subject(style);
        let m = Part::Locks.geometry(p);
        assert_eq!(m.xyz, Part::Locks.geometry(p).xyz);
        p.seed += 1;
        assert_ne!(m.xyz, Part::Locks.geometry(p).xyz);
        assert!(m.guides.len() > 200 && m.xyz.len() < 30000);
        assert_eq!(m.xyz.len(), m.colors.len());
        assert_eq!(m.xyz.len(), m.normals.len());
        assert!(m.indices.iter().all(|&i| (i as usize) < m.xyz.len()));
        assert_eq!(m.indices.len() % 3, 0);
        assert!(m.uv.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    }
}

fn mean_tip(hair: &Hair) -> Vec3 {
    hair.guides
        .iter()
        .map(|g| g.at[SEGMENTS] - g.rest[SEGMENTS])
        .sum::<Vec3>()
        / hair.guides.len() as f32
}

#[test]
fn crosswind_moves_tips_in_head_space_and_leaves_every_root_fixed() {
    for sign in [-1., 1.] {
        let mut hair = bound(3);
        for frame in 0..45 {
            hair.update(
                Vec3::ZERO,
                Quat::from_rotation_y(PI / 2.),
                Vec3::X * 6. * sign,
                1. / 60.,
                frame as f32 / 60.,
            );
        }
        assert!(mean_tip(&hair).z * sign > 0.003);
        for guide in &hair.guides {
            assert_eq!(guide.at[0], guide.rest[0]);
            for (p, q) in guide.at.iter().zip(&guide.rest) {
                assert!(p.distance(*q) <= guide.reach + 0.00001);
            }
        }
        for frame in 0..120 {
            hair.update(
                Vec3::ZERO,
                Quat::from_rotation_y(PI / 2.),
                Vec3::ZERO,
                1. / 60.,
                frame as f32 / 60.,
            );
        }
        assert!(mean_tip(&hair).length() < 0.0005);
    }
}

#[test]
fn walk_and_turn_are_inertial_and_teleports_reset_without_an_impulse() {
    let mut hair = bound(2);
    for frame in 0..12 {
        let t = frame as f32 / 60.;
        hair.update(Vec3::X * 2. * t, Quat::IDENTITY, Vec3::ZERO, 1. / 60., t);
    }
    assert!(mean_tip(&hair).x < -0.001);
    let head = Vec3::new(300., 0., 0.);
    hair.update(head, Quat::IDENTITY, Vec3::X, 1. / 30., 0.5);
    for g in &hair.guides {
        assert_eq!(g.rest, g.at);
    }
    hair.update(head, Quat::from_rotation_y(0.2), Vec3::ZERO, 1. / 30., 0.6);
    assert!(
        hair.guides
            .iter()
            .any(|g| g.at[SEGMENTS].distance(g.rest[SEGMENTS]) > 0.0003)
    );
}

#[test]
fn a_gale_changes_positions_and_normals_without_replacing_the_mesh() {
    let p = subject(1);
    let mut paint = Part::Locks.geometry(p);
    let mut hair = Hair::bind(&mut paint, p);
    let mut mesh = paint.finish();
    for frame in 0..20 {
        hair.update(
            Vec3::ZERO,
            Quat::IDENTITY,
            Vec3::new(18., 1., -9.),
            1. / 30.,
            frame as f32 / 30.,
        );
    }
    hair.write(&mut mesh);
    for (attr, rest) in [
        (Mesh::ATTRIBUTE_POSITION, &hair.vertices),
        (Mesh::ATTRIBUTE_NORMAL, &hair.normals),
    ] {
        let Some(VertexAttributeValues::Float32x3(data)) = mesh.attribute(attr) else {
            panic!()
        };
        assert_eq!(data.len(), rest.len());
        assert!(data.iter().flatten().all(|x| x.is_finite()));
        assert_ne!(data, rest);
        for guide in &hair.guides {
            let root = guide.strip.start;
            assert!(Vec3::from(data[root]).distance(Vec3::from(rest[root])) < 0.00001);
        }
    }
}
