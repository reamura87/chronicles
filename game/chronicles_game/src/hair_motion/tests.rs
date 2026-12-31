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
        era: chronicles_mind::era::Era::Medieval,
        sliders: profile::neutral(),
        weight: profile::PLAIN.0,
        years: profile::PLAIN.1,
        noble: 0,
        arms: 0,
    }
}

fn bound(style: u8) -> Hair {
    let p = subject(style);
    Hair::bind(&mut Part::Locks.geometry(p), p)
}

#[test]
fn seeded_locks_are_repeatable_and_indexed_for_all_cuts() {
    for style in 0..=profile::OWN {
        let mut p = subject(style);
        let m = Part::Locks.geometry(p);
        assert_eq!(m.xyz, Part::Locks.geometry(p).xyz);
        p.seed += 1;
        assert_ne!(m.xyz, Part::Locks.geometry(p).xyz);
        println!("{style}: {} locks, {} corners", m.guides.len(), m.xyz.len());
        assert!(m.guides.len() > 160 && m.xyz.len() < 28000);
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

fn worn(other: f32) -> shape::Worn {
    shape::Worn {
        other,
        tucked: [0.; 2],
    }
}

/// The middle of the lock at each of its rows.
fn spine(v: &[[f32; 3]], s: &Strip) -> [Vec3; STEPS + 1] {
    std::array::from_fn(|j| {
        let first = s.start + j * s.columns;
        (Vec3::from(v[first]) + Vec3::from(v[first + s.columns - 1])) * 0.5
    })
}

fn long(v: &[Vec3]) -> f32 {
    v.windows(2).map(|w| w[0].distance(w[1])).sum()
}

#[test]
fn hair_is_tied_and_let_down_with_the_locks_it_has() {
    for style in 0..=profile::OWN {
        for seed in [471938, 11 << 23, 7 << 23] {
            let p = Profile {
                seed,
                ..subject(style)
            };
            let Some(way) = face::Way::other(p) else {
                let plaited = face::Way::of(p).tied() && matches!(style, 12 | 16 | 31);
                assert!(profile::cropped(p) || plaited, "{style}");
                continue;
            };
            assert_ne!(way.tied(), face::Way::of(p).tied());
            let own = Part::Locks.geometry(p);
            let other = locks(p, way);
            assert_eq!(own.indices, other.indices);
            assert_eq!(own.uv, other.uv);
            assert_eq!(own.xyz.len(), other.xyz.len());
            let mut hair = bound(style);
            if seed != subject(style).seed {
                hair = Hair::bind(&mut Part::Locks.geometry(p), p);
            }
            let same = |hair: &Hair, m: &Paint| {
                for (a, b) in hair.vertices.iter().zip(&m.xyz) {
                    assert!(Vec3::from(*a).distance(Vec3::from(*b)) < 0.00002);
                }
                for (a, b) in hair.normals.iter().zip(&m.normals) {
                    assert!(Vec3::from(*a).distance(Vec3::from(*b)) < 0.001);
                }
            };
            for k in [0.2, 0.5, 0.8, 1.] {
                hair.wear(p, worn(k));
                assert!(hair.vertices.iter().flatten().all(|x| x.is_finite()));
                assert!(hair.normals.iter().flatten().all(|x| x.is_finite()));
            }
            same(&hair, &other);
            for k in [0.7, 0.3, 0.] {
                hair.wear(p, worn(k));
            }
            same(&hair, &own);
        }
    }
}

#[test]
fn no_lock_grows_or_jumps_on_its_way_into_the_band() {
    for style in [1, 3, 5, 6, 8] {
        let p = subject(style);
        let mut hair = bound(style);
        let own: Vec<_> = hair
            .guides
            .iter()
            .map(|g| long(&spine(&hair.vertices, &g.strip)))
            .collect();
        hair.wear(p, worn(1.));
        let other: Vec<_> = hair
            .guides
            .iter()
            .map(|g| long(&spine(&hair.vertices, &g.strip)))
            .collect();
        let mut last: Option<Vec<[Vec3; STEPS + 1]>> = None;
        const STEPS_IN: usize = 90;
        for i in 0..=STEPS_IN {
            hair.wear(p, worn(1. - i as f32 / STEPS_IN as f32));
            let now: Vec<_> = hair
                .guides
                .iter()
                .map(|g| spine(&hair.vertices, &g.strip))
                .collect();
            for (j, s) in now.iter().enumerate() {
                let l = long(s);
                let (lo, hi) = (own[j].min(other[j]), own[j].max(other[j]));
                assert!(
                    l > lo - 0.001 && l < hi + 0.001,
                    "{style} lock {j}: {l} of {lo} to {hi}"
                );
            }
            if let Some(last) = &last {
                let most = last
                    .iter()
                    .flatten()
                    .zip(now.iter().flatten())
                    .map(|(a, b)| a.distance(*b))
                    .fold(0., f32::max);
                // Hands gather it in a second and a half.
                let speed = most * STEPS_IN as f32 / 1.5;
                assert!(speed < 4., "{style}: {speed} m/s");
            }
            last = Some(now);
        }
    }
}

#[test]
fn a_strand_behind_the_ear_leaves_the_cheek_and_comes_back() {
    for style in [1, 2, 3, 6] {
        let p = subject(style);
        let mut hair = bound(style);
        // How much hair hangs before the left ear, at the height of the lips.
        let before = |hair: &Hair| {
            let near = |v: &&[f32; 3]| (1.53..1.60).contains(&v[1]) && v[0] > 0.03 && v[2] > 0.005;
            hair.vertices.iter().filter(near).count()
        };
        let loose = before(&hair);
        hair.wear(
            p,
            shape::Worn {
                other: 0.,
                tucked: [0., 1.],
            },
        );
        let tucked = before(&hair);
        assert!(tucked * 5 < loose * 3, "{style}: {tucked} of {loose}");
        let right = hair
            .vertices
            .iter()
            .zip(&Part::Locks.geometry(p).xyz)
            .filter(|(a, b)| Vec3::from(**a).distance(Vec3::from(**b)) > 1e-6 && b[0] < -0.02)
            .count();
        assert_eq!(right, 0, "{style}: the other side stays as it was");
        hair.wear(p, worn(0.));
        assert_eq!(before(&hair), loose);
    }
}

#[test]
fn a_strand_goes_round_the_finger_and_no_longer_than_it_is() {
    for style in [1, 2, 3, 4, 6] {
        let p = subject(style);
        for side in 0..2 {
            let mut hair = bound(style);
            let at = hair.find(p).strand[side]
                .unwrap_or_else(|| panic!("{style}: a strand beside the face"));
            let axis = Vec3::new(-bone::sign(side) * 0.8, 0.55, 0.2).normalize();
            let finger = |turns, hold| shape::Finger {
                hand: side,
                from: at - axis * 0.012,
                to: at + axis * 0.012,
                turns,
                hold,
            };
            hair.touch(Some(finger(2., 1.)));
            assert!(
                hair.strand.locks.len() > 2,
                "{style}: {:?}",
                hair.strand.locks
            );
            let mut wound = hair.vertices.clone();
            hair.wind(|v, p, n| {
                assert!(p.is_finite() && (n.length() - 1.).abs() < 0.001);
                wound[v] = p.to_array();
            });
            for &i in &hair.strand.locks {
                let s = &hair.guides[i].strip;
                let (was, now) = (spine(&hair.vertices, s), spine(&wound, s));
                assert!(
                    (long(&now) / long(&was) - 1.).abs() < 0.08,
                    "{style}: {} to {}",
                    long(&was),
                    long(&now)
                );
                assert!(was[1].distance(now[1]) < 1e-5);
            }
            // Those that are long enough lie round it on every side.
            let s = &hair.guides[hair.strand.locks[0]].strip;
            let up = axis.any_orthonormal_vector();
            let across = axis.cross(up);
            let mut quarters = [false; 4];
            for q in spine(&wound, s) {
                let d = q - at;
                let off = d - axis * d.dot(axis);
                if off.length() < 0.016 && d.dot(axis).abs() < 0.03 {
                    quarters
                        [usize::from(off.dot(up) > 0.) + 2 * usize::from(off.dot(across) > 0.)] =
                        true;
                }
            }
            assert!(
                quarters.iter().filter(|q| **q).count() > 2,
                "{style}: {quarters:?}"
            );
            // Let go of, it is drawn as it hangs.
            hair.touch(None);
            assert!(hair.strand.locks.is_empty() && !hair.strand.loose.is_empty());
            hair.wind(|_, _, _| panic!("nothing is held"));
        }
    }
}

#[test]
fn hair_lies_on_the_ground_under_a_head_that_lies_there() {
    let far = Limb {
        from: Vec3::splat(9.),
        to: Vec3::splat(9.1),
        radius: 0.01,
    };
    for style in 0..=profile::OWN {
        for (x, z) in [(0., 90_f32), (0., -90.), (-80_f32, 10.), (75., -20.)] {
            let mut hair = bound(style);
            let turned = Quat::from_euler(EulerRot::XYZ, x.to_radians(), 0., z.to_radians());
            let up = turned.inverse() * Vec3::Y;
            // The skull rests on it.
            let floor = Floor {
                up,
                high: 0.105 - hair.skull.dot(up),
            };
            let turn = Quat::from_rotation_arc(Vec3::NEG_Y, -up).to_scaled_axis();
            let (mut free, mut lies) = (0., 0.);
            for guide in hair.guides.iter_mut().filter(|g| g.strip.free > 0.) {
                guide.hang(turn, (hair.skull, hair.height), &[far; LIMBS], Some(floor));
                for i in 1..N {
                    let (a, b) = (guide.hung[i - 1], guide.hung[i]);
                    if guide.freedom[i] == 0. {
                        continue;
                    }
                    // Never further into it than the scalp it grows from.
                    assert!(
                        floor.above(b) > floor.above(a).min(0.) - 1e-4,
                        "{style} {i}"
                    );
                    let (long, cut) = (a.distance(b), guide.length[i]);
                    assert!((long - cut).abs() < 1e-4, "{style} {i}: {long} {cut}");
                }
                if guide.reach > 0.15 {
                    free += 1.;
                    lies += f32::from(u8::from(floor.above(guide.hung[SEGMENTS]) < 0.03));
                }
            }
            assert!(
                free < 20. || lies > 0.5 * free,
                "{style} {x} {z}: {lies} of {free}"
            );
        }
    }
}

/// Somebody who was given their hair by chance.
fn by_chance(seed: u64, broad: bool) -> Profile {
    let mut p = Profile {
        seed,
        broad,
        ..subject(profile::OWN)
    };
    let r = |k: u64| {
        let mut x = seed ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ (x >> 31)) >> 40) as f32 / 16_777_216.
    };
    p.sliders[profile::DESIGN].copy_from_slice(&profile::born(r, broad));
    p
}

#[test]
fn hair_by_chance_is_whole_and_light_however_it_turns_out() {
    let mut seen = std::collections::BTreeSet::new();
    let most = Part::Locks.geometry(subject(3)).xyz.len();
    for seed in 0..60 {
        let p = by_chance(seed * 7919 + 5, seed % 2 == 0);
        seen.insert(p.sliders[profile::DESIGN].to_vec());
        let m = Part::Locks.geometry(p);
        // No heavier than the cuts there were before.
        assert!(m.xyz.len() <= most, "{seed}: {} of {most}", m.xyz.len());
        assert!(
            m.xyz
                .iter()
                .chain(&m.normals)
                .flatten()
                .all(|x| x.is_finite())
        );
        assert_eq!(m.xyz, Part::Locks.geometry(p).xyz);
        for (i, v) in m.xyz.iter().enumerate() {
            let v = Vec3::from(*v);
            assert!(
                v.y > 0.95 && v.y < 1.86 && v.x.abs() < 0.32,
                "{seed}: {i} at {v}"
            );
        }
        // Tied or let down and back again it is the same hair.
        let mut hair = Hair::bind(&mut Part::Locks.geometry(p), p);
        if face::Way::other(p).is_some() {
            for k in [0.3, 1., 0.] {
                hair.wear(p, worn(k));
                assert!(hair.vertices.iter().flatten().all(|x| x.is_finite()));
            }
            for (a, b) in hair.vertices.iter().zip(&m.xyz) {
                assert!(Vec3::from(*a).distance(Vec3::from(*b)) < 0.0001, "{seed}");
            }
        }
    }
    assert_eq!(seen.len(), 60);
}

#[test]
fn every_measure_of_a_design_works_from_one_end_to_the_other() {
    for field in profile::DESIGN {
        let shape = |value: u8| {
            let mut p = by_chance(77, false);
            p.sliders[profile::DESIGN].copy_from_slice(&profile::like(3));
            p.sliders[field] = value;
            let mut m = Part::Locks.geometry(p);
            assert!(
                m.xyz.iter().flatten().all(|x| x.is_finite()),
                "{field} {value}"
            );
            let hair = Hair::bind(&mut m, p);
            (m.xyz, hair.guides.len())
        };
        let ends = [0, 100].map(shape);
        assert_ne!(ends[0], ends[1], "{field}");
    }
}
