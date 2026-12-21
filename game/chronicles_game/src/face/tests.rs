use super::*;

fn profile() -> Profile {
    Profile {
        broad: false,
        iris: 2,
        style: 0,
        cloth: 0,
        seed: 471938,
        origin: profile::Origin {
            lineage: 1,
            region: 0,
        },
        sliders: std::array::from_fn(|i| if i == 15 { 0 } else { 50 }),
    }
}

#[test]
fn both_lid_margins_meet_for_every_profile_extreme() {
    for broad in [false, true] {
        for limit in [0, 100] {
            let mut p = profile();
            p.broad = broad;
            p.edit([limit; profile::COUNT]);
            for sign in [-1., 1.] {
                let rig = Face::new(p).with(Expression {
                    lids: sign,
                    squint: 1.,
                    brow: -sign,
                    inner: sign,
                    skew: sign,
                    gaze: Vec2::splat(sign),
                    ..default()
                });
                for side in [-1., 1.] {
                    let mut last = f32::MAX;
                    for level in 0..=12 {
                        let [top, bottom] = rig.rim(side, level as f32 / 12.);
                        let mut gap = 0_f32;
                        for (a, b) in top.into_iter().zip(bottom) {
                            assert!(a.y + 0.001 >= b.y);
                            gap = gap.max(a.distance(b));
                        }
                        assert!(gap <= last + 0.001);
                        last = gap;
                    }
                    assert!(last < 0.001, "{last} mm remaining at closure");
                }
            }
        }
    }
}

#[test]
fn lips_are_part_of_the_skin_and_follow_the_lower_jaw() {
    let p = profile();
    let rest = Face::new(p);
    let open = Face::new(p).with(Expression {
        open: 1.,
        ..default()
    });
    let point = |rig: &Face, i| rig.deform(rig.rest(i), i, 0.);
    let center = |row| {
        anatomy::POINTS
            .iter()
            .position(|v| v[0] == 0 && v[10] == row)
            .unwrap()
    };
    let upper = center(7);
    let lower = center(-7);
    assert!((point(&rest, upper).y - point(&rest, lower).y).abs() < 0.3);
    assert!(point(&open, upper).y - point(&open, lower).y > 10.);
    let mut lowered = false;
    for i in 0..anatomy::POINTS.len() {
        let a = point(&rest, i);
        let b = point(&open, i);
        if a.y > 0. {
            assert_eq!(a, b);
        }
        if a.y < -85. && a.z > 12. && b.y < a.y - 6. {
            lowered = true;
        }
    }
    assert!(lowered);
    let vowel = |round| {
        Face::new(p).with(Expression {
            open: 0.35,
            round,
            ..default()
        })
    };
    assert!(point(&vowel(1.), upper).z > point(&vowel(-1.), upper).z + 4.);
}

#[test]
fn indexed_skin_and_oral_geometry_survive_simultaneous_controls() {
    let mut p = profile();
    for limit in [0, 100] {
        p.edit([limit; profile::COUNT]);
        let c = Palette::new(p);
        let rig = Face::new(p).with(Expression {
            smile: -1.,
            open: 1.,
            round: 1.,
            brow: 1.,
            inner: -1.,
            lids: 1.,
            squint: 0.6,
            skew: -1.,
            gaze: Vec2::ONE,
            sneer: 1.,
            press: 1.,
            pout: 1.,
            stretch: 1.,
            blush: 1.,
            head: Vec3::ONE,
        });
        let mut skin = Paint::default();
        rig.skin_at(&mut skin, &c, 0.6);
        assert!(skin.indices.len() > 60_000);
        assert!(skin.xyz.len() < 15_000);
        assert!(skin.indices.iter().all(|&i| (i as usize) < skin.xyz.len()));
        let mut mouth = Paint::default();
        rig.lips(&mut mouth, &c);
        let mut eyes = Paint::default();
        rig.eyes(&mut eyes, &c, 0.6);
        for m in [skin, eyes, mouth] {
            assert_eq!(m.xyz.len(), m.colors.len());
            assert_eq!(m.xyz.len(), m.uv.len());
            assert!(m.xyz.iter().flatten().all(|v| v.is_finite()));
            assert!(m.uv.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
            assert!(m.tangents().iter().flatten().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn gaze_steers_the_irises_without_rebuilding_the_jaw_or_skin() {
    let p = profile();
    let left = Expression {
        gaze: Vec2::X,
        ..default()
    };
    let right = Expression {
        gaze: Vec2::NEG_X,
        ..default()
    };
    let eye = |e| {
        let mut m = Paint::default();
        Face::new(p).with(e).eyes(&mut m, &Palette::new(p), 0.);
        m
    };
    let (a, b) = (eye(left), eye(right));
    assert_eq!(a.xyz, b.xyz);
    assert_ne!(a.uv, b.uv);
    for part in [Part::Face, Part::Mouth] {
        assert!(Built::sample(part, left, 0) == Built::sample(part, right, 0));
    }
    assert!(Built::sample(Part::Eyes, left, 0) != Built::sample(Part::Eyes, right, 0));
}

#[test]
fn the_new_controls_move_what_they_name_and_nothing_at_rest() {
    let p = profile();
    let rest = Face::new(p);
    let with = |e| Face::new(p).with(e);
    let point = |rig: &Face, i| rig.deform(rig.rest(i), i, 0.);
    let center = |row| {
        anatomy::POINTS
            .iter()
            .position(|v| v[0] == 0 && v[10] == row)
            .unwrap()
    };
    let (top, bottom) = (center(2), center(-2));
    // A sneer lifts the upper lip off the teeth.
    let sneer = with(Expression {
        sneer: 1.,
        ..default()
    });
    assert!(point(&sneer, top).y > point(&rest, top).y + 2.);
    // Pressed lips thin toward the seam, and roll in.
    let press = with(Expression {
        press: 1.,
        ..default()
    });
    let height = |rig: &Face| point(rig, top).y - point(rig, bottom).y;
    assert!(height(&press) < height(&rest) - 2.5);
    assert!(point(&press, top).z < point(&rest, top).z);
    // A pout pushes the lower lip out over the upper one.
    let pout = with(Expression {
        pout: 1.,
        ..default()
    });
    assert!(point(&pout, bottom).z > point(&rest, bottom).z + 1.5);
    assert!(point(&pout, bottom).y > point(&rest, bottom).y);
    // Fear draws the corners of the mouth sideways.
    let corner = (0..anatomy::POINTS.len())
        .filter(|&i| anatomy::POINTS[i][10] == 7)
        .max_by_key(|&i| anatomy::POINTS[i][0])
        .unwrap();
    let stretch = with(Expression {
        stretch: 1.,
        ..default()
    });
    assert!(point(&stretch, corner).x > point(&rest, corner).x + 3.);
    // A flush reddens the cheeks: less green in the skin.
    let c = Palette::new(p);
    let green = |rig: &Face| {
        let mut m = Paint::default();
        rig.skin(&mut m, &c);
        m.colors.iter().map(|v| v[1]).sum::<f32>()
    };
    let blush = with(Expression {
        blush: 1.,
        ..default()
    });
    assert!(green(&blush) < green(&rest) * 0.99);
    // The head turns as a whole and never rebuilds the face.
    let nod = Expression {
        head: Vec3::X,
        ..default()
    };
    assert!(nod.tilt().angle_between(Quat::IDENTITY) > 0.25);
    for part in [Part::Face, Part::Eyes, Part::Mouth] {
        assert!(Built::sample(part, nod, 0) == Built::sample(part, default(), 0));
    }
    // At rest every new control leaves the generated face exactly as it was.
    for i in 0..anatomy::POINTS.len() {
        assert_eq!(point(&rest, i), point(&with(Expression::default()), i));
    }
}
