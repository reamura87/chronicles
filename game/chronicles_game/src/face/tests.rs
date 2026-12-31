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
        era: chronicles_mind::era::Era::Medieval,
        sliders: std::array::from_fn(|i| if i == 15 { 0 } else { 50 }),
        weight: profile::PLAIN.0,
        years: profile::PLAIN.1,
        noble: 0,
        arms: 0,
    }
}

#[test]
fn corneal_caps_keep_every_original_boundary_sample_in_both_eyes() {
    let mut p = profile();
    for shape in 0..profile::EYES.len() {
        p.sliders[profile::EYE_SHAPE] = profile::slot(shape, profile::EYES.len());
        let face = Face::new(p).with(Expression {
            gaze: Vec2::new(-0.7, 0.5),
            squint: 0.4,
            ..default()
        });
        for blink in [0., 0.5, 0.91667] {
            let mut m = Paint::default();
            face.eyes(&mut m, &Palette::new(p), blink);
            assert!(m.xyz.len() < 4000);
            assert!(m.indices.len() > m.xyz.len() * 3);
            assert!(m.indices.iter().all(|&i| (i as usize) < m.xyz.len()));
            // The two eyes have matching topology and start with the cap.
            for (i, side) in [-1., 1.].into_iter().enumerate() {
                let base = i * m.xyz.len() / 2;
                let [top, bottom] = face.rim(side, blink);
                for (row, rim) in [(0, bottom), (8, top)] {
                    for (j, v) in rim.into_iter().enumerate() {
                        let actual = Vec3::from(m.xyz[base + row * 57 + j * 2]);
                        assert!(actual.distance(rig::world(v)) < 1e-6);
                    }
                }
            }
        }
    }
}

#[test]
fn tear_lake_stays_on_the_medial_side_when_the_iris_turns() {
    let p = profile();
    let build = |gaze, blink| {
        let mut m = Paint::default();
        Face::new(p)
            .with(Expression {
                gaze: Vec2::X * gaze,
                ..default()
            })
            .eyes(&mut m, &Palette::new(p), blink);
        m
    };
    let (a, b) = (build(-1., 0.), build(1., 0.));
    for base in [0, a.xyz.len() / 2] {
        let inner = base + 4 * 57 + 8;
        let pupil = base + 4 * 57 + 28;
        assert!(a.xyz[inner][0].abs() < a.xyz[pupil][0].abs());
        assert_eq!(a.xyz[inner], b.xyz[inner]);
        assert_eq!(a.uv[inner], b.uv[inner]);
        assert_ne!(a.uv[pupil], b.uv[pupil]);
        assert!(a.colors[inner][0] > 1.65 * a.colors[inner][1]);
        assert!(a.xyz[inner][2] > 0.5 * (a.xyz[base + 8][2] + a.xyz[base + 8 * 57 + 8][2]));
    }
    let shut = build(1., 1.);
    assert_eq!(a.xyz.len() - shut.xyz.len(), 2 * 57 * 9);
}

#[test]
fn tear_film_follows_the_lower_lids_without_changing_the_eye_mesh() {
    for shape in 0..profile::EYES.len() {
        let mut p = profile();
        p.sliders[profile::EYE_SHAPE] = profile::slot(shape, profile::EYES.len());
        let draw = |pout, blink| {
            let mut eye = Paint::default();
            let rig = Face::new(p).with(Expression {
                gaze: Vec2::new(0.65, -0.24),
                pout,
                ..default()
            });
            rig.eyes(&mut eye, &Palette::new(p), blink);
            eye
        };
        let dry = draw(0., 0.);
        let wet = draw(1., 0.);
        assert_eq!(dry.xyz, wet.xyz);
        assert_eq!(dry.indices, wet.indices);
        assert_eq!(dry.uv, wet.uv);
        for base in [0, wet.xyz.len() / 2] {
            // A smaller gradient puts the same reflection higher up the eye.
            let centre = base + 57 + 28;
            assert!(wet.colors[centre][3] < dry.colors[centre][3]);
        }
        for blink in [0., 0.5, 11. / 12.] {
            let m = draw(0.5, blink);
            for base in [0, m.xyz.len() / 2] {
                for column in 0..57 {
                    let distance = |j: usize| m.colors[base + j * 57 + column][3];
                    assert_eq!(distance(0), 0.);
                    for j in 1..=8 {
                        assert!((distance(j - 1)..=1.).contains(&distance(j)));
                    }
                }
            }
        }
        let closed = draw(1., 1.);
        assert_eq!(wet.xyz.len() - closed.xyz.len(), 2 * 57 * 9);
        // Only the foot of the film has none at all; lashes carry their own.
        assert!(closed.colors.iter().all(|v| v[3] > 0.));
    }
}

#[test]
fn tears_stand_on_the_lower_lids_and_lift_the_brim_of_the_film() {
    const CAP: usize = 57 * 9;
    const POOL: usize = 29 * 5;
    for shape in 0..profile::EYES.len() {
        let mut p = profile();
        p.sliders[profile::EYE_SHAPE] = profile::slot(shape, profile::EYES.len());
        let draw = |wet, blink| {
            let mut eye = Paint::default();
            let rig = Face::new(p).with(Expression { wet, ..default() });
            rig.eyes(&mut eye, &Palette::new(p), blink);
            eye
        };
        let (dry, full) = (draw(0., 0.), draw(1., 0.));
        assert_eq!(full.xyz.len() - dry.xyz.len(), 2 * POOL);
        for eye in 0..2 {
            let (a, b) = (eye * dry.xyz.len() / 2, eye * full.xyz.len() / 2);
            // The cap itself stays as it is; only the light on it is higher,
            // and as fine as before.
            assert_eq!(dry.xyz[a..a + CAP], full.xyz[b..b + CAP]);
            let height = |m: &Paint, k: usize, row: usize| m.colors[k + row * 57 + 28][3];
            assert!((0..8).all(|j| height(&full, b, j) <= height(&full, b, j + 1)));
            assert!(height(&full, b, 1) < 0.5 * height(&dry, a, 1));
            let rise = |m: &Paint, k: usize| {
                (0..8).find_map(|j| {
                    let (low, high) = (height(m, k, j), height(m, k, j + 1));
                    let inside = (low > 0. || j == 0 && m.xyz.len() == dry.xyz.len()) && high < 1.;
                    inside.then_some(high - low)
                })
            };
            let (before, after) = (rise(&dry, a).unwrap(), rise(&full, b).unwrap());
            assert!((before - after).abs() < 1e-3, "{shape}: {before} {after}");
            // The water stands out before the eye.
            let pool = b + CAP + 2 * 29 + 14;
            assert!(full.xyz[pool][2] > full.xyz[b + 57 + 28][2]);
        }
        assert_eq!(draw(1., 1.).xyz.len(), draw(0., 1.).xyz.len());
    }
}

#[test]
fn every_style_has_a_tapered_medial_canthus_on_both_sides() {
    for broad in [true, false] {
        for (shape, name) in profile::EYES.iter().enumerate() {
            let mut p = profile();
            p.broad = broad;
            p.sliders[profile::EYE_SHAPE] = profile::slot(shape, profile::EYES.len());
            let rig = Face::new(p);
            for side in [-1., 1.] {
                let [a, b] = rig.rim(side, 0.);
                assert_eq!(a[0], b[0]);
                // At least 1.5 mm past the unextended inner rim. The two
                // margins diverge gradually before reaching the sclera.
                assert!(
                    rig.spacing - 13.5 * rig.width - a[0].x.abs() > 1.5,
                    "{name}"
                );
                let run = (a[2].x - a[0].x).abs();
                let gap = |k: usize| a[k].y - b[k].y;
                assert!(
                    gap(2) > 0. && gap(2) < 2.1 * run,
                    "{name}: gap {} over {run}",
                    gap(2)
                );
                assert!(gap(2) < 0.42 * gap(6), "{name}");
                assert!(a[0].y < a[6].y, "{name}");
                for k in 1..=8 {
                    assert!(
                        side * (a[k].x - a[k - 1].x) > 0. && side * (b[k].x - b[k - 1].x) > 0.,
                        "{name}"
                    );
                }
            }
        }
    }
}

#[test]
fn inner_corner_extends_locally_and_closes_for_every_style() {
    for (shape, style) in profile::EYES.iter().enumerate() {
        for broad in [false, true] {
            for side in [-1., 1.] {
                let mut p = profile();
                p.broad = broad;
                p.sliders[profile::EYE_SHAPE] = profile::slot(shape, profile::EYES.len());
                p.sliders[3] = 0;
                p.sliders[10] = 100;
                let pose = Expression {
                    gaze: Vec2::new(-side, 0.8),
                    squint: 0.4,
                    ..default()
                };
                let base = Face::new(p).with(pose);
                let [top, bottom] = base.rim(side, 0.);
                let mut last = f32::INFINITY;
                for value in [0, 25, 50, 75, 100] {
                    p.sliders[profile::INNER_CORNER] = value;
                    let face = Face::new(p).with(pose);
                    let [a, b] = face.rim(side, 0.);
                    let medial = side * a[0].x;
                    assert!(medial > 0. && medial < last, "{style} {value}");
                    last = medial;
                    assert_eq!(a[0], b[0]);
                    assert_eq!(&a[14..], &top[14..]);
                    assert_eq!(&b[14..], &bottom[14..]);
                    for row in [a, b] {
                        assert!(
                            row.windows(2).all(|w| side * (w[1].x - w[0].x) > 0.),
                            "{style} {value}"
                        );
                    }
                    let [closed_a, closed_b] = face.rim(side, 1.);
                    assert!(
                        closed_a
                            .iter()
                            .zip(closed_b)
                            .all(|(a, b)| a.distance(b) < 0.001)
                    );
                }
            }
        }
    }
}

#[test]
fn eye_depth_keeps_the_rim_paired_and_iris_anchored() {
    for shape in 0..profile::EYES.len() {
        let [shallow, deep] = [0, 100].map(|depth| {
            let mut p = profile();
            p.sliders[profile::EYE_SHAPE] = profile::slot(shape, profile::EYES.len());
            p.sliders[profile::EYE_DEPTH] = depth;
            Face::new(p)
        });
        for (j, side) in [-1., 1.].into_iter().enumerate() {
            let shift = deep.eyes[j].pivot - shallow.eyes[j].pivot;
            assert!(shift.z < -4.);
            for blink in [0., 0.55, 1.] {
                let a = shallow.rim(side, blink);
                let b = deep.rim(side, blink);
                for (v, w) in a.iter().flatten().zip(b.iter().flatten()) {
                    assert!((*w - *v - shift).length() < 0.0001);
                }
                if blink == 1. {
                    assert!(b[0].iter().zip(b[1]).all(|(v, w)| v.distance(w) < 0.001));
                }
            }
        }
    }
}

#[test]
fn philtrum_forms_a_groove_between_the_columns_and_leaves_the_seam_alone() {
    let [flat, defined] = [0, 100].map(|strength| {
        let mut p = profile();
        p.sliders[profile::PHILTRUM] = strength;
        Face::new(p)
    });
    let mut center = false;
    let mut ridge = false;
    for (i, tag) in anatomy::POINTS.iter().enumerate() {
        let v = flat.rest(i);
        let a = flat.deform(v, i, 0.);
        let b = defined.deform(v, i, 0.);
        if tag[10].abs() >= 4 || v.y < -65. || v.y > -46. || v.x.abs() > 15. {
            assert_eq!(a, b);
        }
        center |= v.x == 0. && b.z < a.z - 0.9;
        ridge |= v.x > 2. && b.z > a.z + 0.6;
    }
    assert!(center && ridge);
}

#[test]
fn under_eye_pad_flows_into_a_shallow_groove_below_the_lash_line() {
    let face = Face::new(profile());
    let raised = face.under_eye(31., -7.55);
    let groove = face.under_eye(31., -11.4);
    assert!(raised.x > 0.95 && raised.y < 0.1);
    assert!(groove.x < 0.15 && groove.y > 0.95);
    for (x, y) in [(31., 1.), (31., -23.), (0., -7.), (54., -7.)] {
        assert_eq!(face.under_eye(x, y), Vec2::ZERO);
    }
}

#[test]
fn ribbons_of_lashes_and_brows_keep_off_the_strips_beside_them() {
    let (p, c) = (profile(), Palette::new(profile()));
    let face = Face::new(p);
    let (mut eyes, mut skin) = (Paint::default(), Paint::default());
    face.eyes(&mut eyes, &c, 0.);
    face.skin(&mut skin, &c);
    for (mesh, strip) in [(eyes, Surface::Glass), (skin, Surface::Hair)] {
        let at = mesh.uv.iter().map(|uv| uv[1] * crate::surface::ATLAS.z);
        let own: Vec<_> = at.filter(|v| v.floor() == strip as usize as f32).collect();
        assert!(own.len() > 100);
        assert!(own.iter().all(|v| (0.09..0.91).contains(&v.fract())));
    }
}

#[test]
fn skin_climbs_to_a_ridge_before_the_lower_lid() {
    let face = Face::new(profile());
    let at = |d: f32| face.ridge(0., d, 0.);
    // Nothing at the edge itself, which the eye and the upper lid share.
    assert_eq!(at(0.), 0.);
    assert!(at(1.4) > 0.45 && at(1.4) > at(4.) && at(4.) > at(7.));
    assert!(at(10.9) < 0.02 && at(11.) == 0. && at(-1.) == 0.);
    // It ends before the corners and flattens as the eye closes.
    assert_eq!(face.ridge(1.2, 1.4, 0.), 0.);
    assert!(face.ridge(0., 1.4, 1.) < 0.5 * at(1.4));
}

#[test]
fn under_eye_slider_changes_contour_and_shading_without_rebuilding_topology() {
    let [flat, mid, full] = [0, 50, 100].map(|v| {
        let mut p = profile();
        p.sliders[profile::UNDER_EYE] = v;
        let mut mesh = Paint::default();
        Face::new(p).skin(&mut mesh, &Palette::new(p));
        mesh
    });
    assert_eq!(flat.indices, full.indices);
    assert_eq!(flat.uv, full.uv);
    assert_ne!(flat.colors, full.colors);
    let mut changed = 0;
    for ((a, b), c) in flat.xyz.iter().zip(&mid.xyz).zip(&full.xyz) {
        if (a[2] - c[2]).abs() > 0.00005 {
            changed += 1;
            assert!((a[2] + c[2] - 2. * b[2]).abs() < 0.00001);
        }
    }
    assert!(changed > 30 && changed < flat.xyz.len() / 3);
}

#[test]
fn every_eye_shape_blinks_and_the_fold_never_opens_the_seam() {
    let mut widths = Vec::new();
    for i in 0..profile::EYES.len() {
        let mut p = profile();
        p.sliders[profile::EYE_SHAPE] = profile::slot(i, profile::EYES.len());
        let [top, bottom] = Face::new(p).rim(1., 0.);
        widths.push((top[28].x - top[0].x, top[14].y - bottom[14].y));
        for limit in [0, 100] {
            p.sliders[13] = limit;
            p.sliders[profile::FOLD] = 100 - limit;
            for side in [-1., 1.] {
                let rig = Face::new(p).with(Expression {
                    gaze: Vec2::new(side, -side),
                    ..default()
                });
                let [a, b] = rig.rim(side, 1.);
                assert!(a.iter().zip(b).all(|(a, b)| a.distance(b) < 0.001));
            }
        }
    }
    assert!(widths[0].0.abs() > widths[3].0.abs());
    assert!(widths[0].1 < widths[3].1);
}

#[test]
fn iris_controls_change_projection_and_lash_density_changes_strand_count() {
    let mut p = profile();
    let eye = |p| {
        let mut out = Paint::default();
        Face::new(p).eyes(&mut out, &Palette::new(p), 0.);
        out
    };
    let origin = eye(p);
    let mut tiles = std::collections::BTreeSet::new();
    for i in 0..profile::IRIS_STOPS {
        p.sliders[profile::IRIS] = profile::slot(i, profile::IRIS_STOPS);
        let cap = eye(p);
        if i == profile::INHERITED {
            assert_eq!(cap.uv, origin.uv);
        }
        tiles.insert(cap.uv[0].map(f32::to_bits));
        assert_eq!(origin.xyz, cap.xyz);
    }
    assert_eq!(tiles.len(), profile::IRIS_PALETTE.len());
    p.sliders[profile::IRIS] = 50;
    p.sliders[profile::IRIS_SIZE] = 100;
    let larger = eye(p);
    assert_eq!(origin.xyz, larger.xyz);
    assert_ne!(origin.uv, larger.uv);
    p.sliders[profile::LASHES] = 100;
    assert!(eye(p).xyz.len() > larger.xyz.len());
}

#[test]
fn colour_slider_preserves_shape_gloss_and_surrounding_skin() {
    let mut p = profile();
    for skin in [0, 50, 100] {
        p.sliders[8] = skin;
        let original = Palette::new(p).skin * Vec3::new(0.58, 0.185, 0.175) + tone(0x4a1c18);
        assert_eq!(lip_colour(p, 50), original);
        for i in 1..=100 {
            let d = lip_colour(p, i).distance(lip_colour(p, i - 1));
            assert!(d > 0.00001 && d < 0.06);
        }
    }
    let mut skin = |tint| {
        p.sliders[profile::LIP_COLOUR] = tint;
        let mut out = Paint::default();
        Face::new(p).skin(&mut out, &Palette::new(p));
        out
    };
    let (a, b) = (skin(0), skin(100));
    assert_eq!(a.xyz, b.xyz);
    assert_eq!(a.uv, b.uv);
    assert_ne!(a.colors, b.colors);
    for (i, tag) in anatomy::POINTS.iter().enumerate() {
        assert_eq!(a.colors[i][3], b.colors[i][3]);
        if tag[0].abs() > 3300 || tag[1] > -4800 {
            assert_eq!(a.colors[i], b.colors[i]);
        }
    }
}

#[test]
fn speech_motion_matches_full_skin_without_repainting_it() {
    let p = profile();
    let c = Palette::new(p);
    let mut rest = Paint::default();
    Face::new(p).skin(&mut rest, &c);
    let mut target = Part::Face.geometry(p).finish();
    for (open, round) in [(0.68, 0.97), (0.37, -0.75), (0., 0.)] {
        let rig = Face::new(p).with(Expression {
            open,
            round,
            ..default()
        });
        let (mut full, mut motion) = (Paint::default(), Paint::default());
        rig.skin(&mut full, &c);
        rig.speech_motion(&mut motion, &c, 0.);
        assert!(motion.colors.is_empty() && motion.uv.is_empty() && motion.indices.is_empty());
        assert!(motion.plain.is_empty());
        assert_eq!(motion.xyz, full.xyz[..motion.xyz.len()]);
        assert_eq!(motion.normals, full.normals[..motion.normals.len()]);
        assert_eq!(rest.colors, full.colors);
        assert_eq!(rest.uv, full.uv);
        shape(&mut motion, p);
        update_head(&mut target, motion, p);
    }
}

#[test]
fn smile_is_frame_rate_independent_and_speech_keeps_the_same_jaw_sample() {
    let smile_at = |frames| {
        let (mut value, mut velocity) = (0., 0.);
        for _ in 0..frames {
            let next = ease_smile(value, &mut velocity, 1., 0.2 / frames as f32);
            assert!(next > value && next <= 1.);
            value = next;
        }
        value
    };
    assert!((smile_at(6) - smile_at(24)).abs() < 0.00001);
    let e = Expression {
        open: 0.021,
        smile: 0.018,
        round: -0.02,
        ..default()
    };
    let skin = Built::sample(Part::Face, e, 0, true);
    let mouth = Built::sample(Part::Mouth, e, 0, true);
    assert_eq!(skin.face.open, mouth.face.open);
    assert!(skin.face.smile > 0. && skin.face.open > 0. && skin.face.round < 0.);
    assert_eq!(
        Built::sample(Part::Face, e, 0, false).face,
        Expression::default()
    );
}

#[test]
fn a_face_sets_off_and_settles_without_a_jerk() {
    let goal = Expression {
        brow: 1.,
        lids: 0.6,
        press: 0.8,
        blush: 1.,
        ..default()
    };
    let play = |rate: f32| {
        let (mut between, mut now) = (Expression::default(), Expression::default());
        let mut brows = vec![0.];
        for _ in 0..(rate as usize) {
            (between, now) = settle(between, now, goal, 1. / rate);
            brows.push(now.brow);
        }
        (brows, now)
    };
    let (brows, end) = play(60.);
    let pace: Vec<f32> = brows.windows(2).map(|w| w[1] - w[0]).collect();
    let most = pace.iter().copied().fold(0., f32::max);
    // It gathers speed first, and never comes back.
    assert!(pace[0] < 0.8 * most && pace.iter().all(|p| *p >= 0.));
    assert!(
        brows[6] > 0.4 && brows[24] > 0.98,
        "{} {}",
        brows[6],
        brows[24]
    );
    assert!(end.press > 0.79 && end.blush > 0.9);
    let slow = play(30.).0;
    assert!(
        (slow[6] - brows[12]).abs() < 0.08,
        "{} {}",
        slow[6],
        brows[12]
    );
    // From near no brow is seen to climb in steps.
    let seen = |x: f32| {
        Expression {
            brow: x,
            ..default()
        }
        .sampled(true)
        .brow
    };
    assert!((0..200).all(|i| (seen(i as f32 / 200.) - i as f32 / 200.).abs() < 0.016));
}

#[test]
fn gloss_changes_colour_and_material_without_moving_the_lips() {
    let skin = |gloss| {
        let mut p = profile();
        p.sliders[profile::GLOSS] = gloss;
        let mut out = Paint::default();
        Face::new(p).skin(&mut out, &Palette::new(p));
        out
    };
    let (a, b) = (skin(0), skin(100));
    assert_eq!(a.xyz, b.xyz);
    assert_eq!(a.uv, b.uv);
    assert_ne!(a.colors, b.colors);
    let mut highlight = false;
    for (i, tag) in anatomy::POINTS.iter().enumerate() {
        let k = tag[10].abs();
        let matte = a.colors[i][3];
        let glossy = b.colors[i][3];
        if k == 0 || tag[0].abs() > 2350 || k == 7 {
            assert!((matte - glossy).abs() < 0.015, "gloss spill at {i}");
        }
        if tag[10] == -4 && tag[0] == 0 {
            // Above one it is the shine of the lips.
            highlight = glossy - matte > 0.5;
        }
    }
    assert!(highlight);
}

#[test]
fn lip_fullness_keeps_the_cheek_attached_at_smiling_corners() {
    for broad in [false, true] {
        let lips = |fullness| {
            let mut p = profile();
            p.broad = broad;
            p.sliders[profile::LIP_VOLUME] = fullness;
            let mut skin = Paint::default();
            Face::new(p)
                .with(Expression {
                    smile: 0.85,
                    ..default()
                })
                .skin(&mut skin, &Palette::new(p));
            skin
        };
        let thin = lips(0);
        let full = lips(100);
        assert_eq!(thin.indices, full.indices);
        let mut corners = 0;
        for (i, tag) in anatomy::POINTS.iter().enumerate() {
            if tag[10].abs() == 1 && tag[0].abs() > 2300 {
                let shift = Vec3::from(thin.xyz[i]).distance(Vec3::from(full.xyz[i]));
                assert!(shift < 0.0001, "{i} moved by {shift} m");
                corners += 1;
            }
        }
        assert!(corners >= 8);
    }
}

#[test]
fn lids_and_lips_meet_at_every_weight_and_age() {
    // The middle comes first.
    let ring = |row: i16| {
        let mut all: Vec<usize> = (0..anatomy::POINTS.len())
            .filter(|&i| anatomy::POINTS[i][10] == row)
            .collect();
        all.sort_by_key(|&i| anatomy::POINTS[i][0].abs());
        all
    };
    let (upper, lower) = (ring(7), ring(-7));
    assert!(upper.len() > 4);
    for life in [(100, 30), (-100, 30), (0, 100), (100, 100), (-100, 100)] {
        for broad in [false, true] {
            let mut p = profile();
            p.broad = broad;
            // How far apart the lips are in the middle and at the worst place.
            let gap = |p: Profile, open: f32| {
                let f = Face::new(p).with(Expression { open, ..default() });
                let of = |all: &[usize]| -> Vec<Vec3> {
                    all.iter().map(|&i| f.deform(f.rest(i), i, 0.)).collect()
                };
                let (a, b) = (of(&upper), of(&lower));
                let near = |p: &Vec3| b.iter().map(|q| p.distance(*q)).fold(f32::MAX, f32::min);
                (
                    (a[0].y - b[0].y).abs(),
                    a.iter().map(near).fold(0., f32::max),
                )
            };
            let (now, plain) = (gap(p.lived(life), 0.), gap(p, 0.));
            assert!(
                now.0 < 0.3 && now.1 < plain.1 + 0.15,
                "{life:?} {now:?} {plain:?}"
            );
            assert!(gap(p.lived(life), 1.).0 > 10.);
            let f = Face::new(p.lived(life));
            for side in [-1., 1.] {
                let [top, bottom] = f.rim(side, 1.);
                let apart = top.into_iter().zip(bottom).map(|(a, b)| a.distance(b));
                assert!(apart.fold(0., f32::max) < 0.001, "{life:?}");
            }
        }
    }
}

#[test]
fn lip_controls_are_independent_and_preserve_contact_during_speech() {
    use profile::{CUPID_BOW, LIP_SHAPE, LIP_SHAPES, LOWER_LIP, MOUTH_WIDTH, UPPER_LIP};
    let point = |rig: &Face, row, x| {
        let i = anatomy::POINTS
            .iter()
            .position(|v| v[10] == row && v[0] == x)
            .unwrap();
        rig.deform(rig.rest(i), i, 0.)
    };
    let mut shapes = std::collections::HashSet::new();
    for style in 0..LIP_SHAPES.len() {
        let mut p = profile();
        p.sliders[LIP_SHAPE] = profile::slot(style, LIP_SHAPES.len());
        let base = Face::new(p);
        assert!(
            shapes.insert(
                [
                    point(&base, 3, 0).y,
                    point(&base, -3, 0).y,
                    point(&base, 7, 2260).x
                ]
                .map(f32::to_bits)
            )
        );
        let extremes = |field: usize| {
            [0, 100].map(|value| {
                let mut edited = p;
                edited.sliders[field] = value;
                Face::new(edited)
            })
        };
        for (field, sign) in [(UPPER_LIP, 1), (LOWER_LIP, -1)] {
            let [thin, thick] = extremes(field);
            let change = point(&thick, sign * 3, 0).y - point(&thin, sign * 3, 0).y;
            assert!(change * sign as f32 > 2.);
            for (i, tag) in anatomy::POINTS.iter().enumerate() {
                let v = thin.rest(i);
                let other_side = if tag[10] == 0 {
                    (v.y + 67.) * sign as f32 <= 0.
                } else {
                    tag[10] * sign < 0
                };
                if other_side || tag[10].abs() == 7 || v.x.abs() >= 23. {
                    assert_eq!(thin.deform(v, i, 0.), thick.deform(v, i, 0.));
                }
            }
        }
        let [flat, defined] = extremes(CUPID_BOW);
        let arch = |f: &Face| point(f, 2, 0).y - point(f, 3, 572).y;
        assert!(arch(&flat) > arch(&defined) + 1.);
        assert_eq!(point(&flat, -3, 0), point(&defined, -3, 0));
        let [narrow, wide] = extremes(MOUTH_WIDTH);
        assert!(point(&wide, 7, 2260).x - point(&narrow, 7, 2260).x > 6.);
        for limit in [0, 100] {
            p.sliders[UPPER_LIP..=CUPID_BOW].fill(limit);
            p.sliders[profile::LIP_VOLUME] = limit;
            let gap = |open| {
                let f = Face::new(p).with(Expression {
                    open,
                    round: open,
                    ..default()
                });
                point(&f, 7, 0).y - point(&f, -7, 0).y
            };
            assert!(gap(0.).abs() < 0.3);
            assert!(gap(1.) > 10.);
        }
    }
}

#[test]
fn facial_controls_keep_a_stable_head_layout_and_localise_the_bridge() {
    let skin = |p| {
        let mut out = Paint::default();
        Face::new(p).skin(&mut out, &Palette::new(p));
        out
    };
    let mut p = profile();
    let neutral = skin(p);
    for field in [
        profile::BROW,
        profile::BROW_WEIGHT,
        profile::BROW_HEIGHT,
        profile::FOLD,
        profile::BRIDGE,
        profile::LIP_VOLUME,
        profile::LIP_SHAPE,
        profile::UPPER_LIP,
        profile::LOWER_LIP,
        profile::MOUTH_WIDTH,
        profile::CUPID_BOW,
    ] {
        p.sliders[field] = 100;
        let changed = skin(p);
        assert_eq!(changed.xyz.len(), neutral.xyz.len());
        assert_eq!(changed.indices, neutral.indices);
        assert_ne!(changed.xyz, neutral.xyz, "slider {field}");
        p.sliders[field] = 50;
    }
    p.sliders[profile::BRIDGE] = 0;
    let narrow = Face::new(p);
    p.sliders[profile::BRIDGE] = 100;
    let wide = Face::new(p);
    let mut gain = 0.0_f32;
    for i in 0..anatomy::POINTS.len() {
        let v = narrow.rest(i);
        let a = narrow.deform(v, i, 0.);
        let b = wide.deform(v, i, 0.);
        if v.x.abs() >= 16. || v.y <= -44. {
            assert_eq!(a, b);
        }
        gain = gain.max(b.x.abs() - a.x.abs());
    }
    assert!(gain > 1.);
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
fn a_brow_drawn_down_stays_in_front_of_the_skin() {
    let [low, high] = [0., 1.].map(|v| Surface::Hair.uv(0., v)[1]);
    // Each shape of brow, thin to heavy, on both builds.
    for i in 0..30 {
        let (broad, shape, weight) = (i % 2 == 1, i / 6 * 25, i / 2 % 3 * 50);
        let mut p = profile();
        p.broad = broad;
        p.sliders[profile::BROW] = shape;
        p.sliders[profile::BROW_WEIGHT] = weight;
        for (brow, inner) in [(0., 0.), (-0.5, -0.85), (1., 1.)] {
            let mut m = Paint::default();
            Face::new(p)
                .with(Expression {
                    brow,
                    inner,
                    ..default()
                })
                .skin(&mut m, &Palette::new(p));
            let (hair, skin): (Vec<&[u32]>, Vec<&[u32]>) = m
                .indices
                .chunks_exact(3)
                .partition(|tri| (low..=high).contains(&m.uv[tri[0] as usize][1]));
            let at = |i: u32| Vec3::from(m.xyz[i as usize]);
            let middles: Vec<Vec3> = hair
                .iter()
                .map(|t| ((at(t[0]) + at(t[1]) + at(t[2])) / 3.).with_z(0.))
                .collect();
            // What is seen in the middle of every triangle of the brows.
            let [hair, skin] = [hair.concat(), skin.concat()].map(|part| {
                m.indices = part;
                let mut points = middles.clone();
                features::depth_at(&m, &mut points);
                points
            });
            // The tails taper to nothing, and nothing is seen of those.
            let seen: Vec<(f32, Vec3)> = (hair.iter().zip(&skin))
                .filter(|(hair, _)| hair.z > 0.)
                .map(|(hair, skin)| (1000. * (skin.z - hair.z), 1000. * *hair))
                .collect();
            assert!(seen.len() > 500);
            let (over, at) = (seen.into_iter())
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            assert!(
                over < 0.,
                "{over:.2} mm of skin over a brow at {at}: broad {broad}, shape {shape}, weight {weight}, brow {brow}"
            );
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
fn tongue_travels_with_the_jaw_but_can_reach_the_ridge_independently() {
    let p = profile();
    let shape = |open: f32, tongue: Tongue| {
        let mut m = Paint::default();
        Face::new(p)
            .with(Expression { open, ..default() })
            .tongue(&mut m, tongue);
        assert!(m.normals.iter().flatten().all(|v| v.is_finite()));
        m.xyz
            .into_iter()
            .map(|p| (Vec3::from(p) - rig::world(Vec3::ZERO)) * 1000.)
            .collect::<Vec<_>>()
    };
    let upper = Tongue {
        front: 1.,
        height: 1.,
        tip: 1.,
    };
    let low = Tongue {
        front: -1.,
        height: -1.,
        tip: 0.,
    };
    let rest = shape(0., default());
    let dropped = shape(1., default());
    let lifted = shape(1., upper);
    let tip = |mesh: &[Vec3]| {
        mesh.iter()
            .copied()
            .max_by(|a, b| a.z.total_cmp(&b.z))
            .unwrap()
    };
    assert!(tip(&rest).y - tip(&dropped).y > 9.);
    assert!(tip(&lifted).y - tip(&dropped).y > 9.);
    for t in [low, upper, default()] {
        for open in [0., 0.25, 0.65, 1.] {
            for v in shape(open, t) {
                assert!(v.is_finite() && v.y <= -57.7);
                assert!(
                    v.z < 18.4 - 0.023 * v.x * v.x,
                    "upper incisor clearance {v:?}"
                );
            }
        }
    }
    assert_eq!(upper.sampled(0., true), Tongue::default());
}

#[test]
fn moving_only_the_tongue_preserves_the_arch_and_matches_a_full_rebuild() {
    use bevy::render::mesh::VertexAttributeValues;
    let mut p = profile();
    p.sliders[5] = 83;
    let mut mesh = Part::Mouth.geometry(p).finish();
    let mut scratch = MouthBuffer::default();
    let rig = Face::new(p).with(Expression {
        open: 0.54,
        ..default()
    });
    scratch.update(&mut mesh, &rig, default(), false);
    let t = Tongue {
        front: 0.4,
        height: 0.7,
        tip: 0.96,
    };
    scratch.update(&mut mesh, &rig, t, true);
    let mut m = Paint::default();
    rig.arches(&mut m);
    rig.tongue(&mut m, t);
    shape(&mut m, p);
    assert_eq!(mesh.count_vertices(), m.xyz.len());
    for (key, src) in [
        (Mesh::ATTRIBUTE_POSITION, m.xyz),
        (Mesh::ATTRIBUTE_NORMAL, m.normals),
    ] {
        let Some(VertexAttributeValues::Float32x3(dst)) = mesh.attribute(key) else {
            panic!("missing mouth geometry")
        };
        assert_eq!(*dst, src);
    }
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
            arch: Vec2::new(-1., 1.),
            knit: 1.,
            flare: 1.,
            dimple: 1.,
            chin: 1.,
            gaze: Vec2::ONE,
            sneer: 1.,
            press: 1.,
            pout: 1.,
            stretch: 1.,
            blush: 1.,
            head: Vec3::ONE,
            wet: 1.,
            sore: 1.,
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
        assert!(Built::sample(part, left, 0, true) == Built::sample(part, right, 0, true));
    }
    assert!(Built::sample(Part::Eyes, left, 0, true) != Built::sample(Part::Eyes, right, 0, true));
}

#[test]
fn brow_tails_can_disagree_without_parting_the_lips_or_lids() {
    let p = profile();
    let rest = Face::new(p);
    let raised = Face::new(p).with(Expression {
        arch: Vec2::new(-0.6, 1.),
        knit: 0.9,
        flare: 1.,
        dimple: 1.,
        chin: 1.,
        ..default()
    });
    assert!(raised.brow_detail(-1., 0.9).y < -2.);
    assert!(raised.brow_detail(1., 0.9).y > 4.);
    assert!(raised.brow_detail(1., 0.).x < -1.);
    for side in [-1., 1.] {
        let [upper, lower] = raised.rim(side, 1.);
        for (u, l) in upper.iter().zip(lower.iter()) {
            assert!(u.distance(*l) < 0.001);
        }
    }
    let mut movement = [0_f32; 3];
    for (i, tag) in anatomy::POINTS.iter().enumerate() {
        let v = rest.rest(i);
        let delta = raised.deform(v, i, 0.) - rest.deform(v, i, 0.);
        if tag[10].abs() == 7 {
            assert!(delta.length() < 0.001);
        }
        if v.z > 0. {
            let x = v.x.abs();
            if (6. ..18.).contains(&x) && (-48. ..-32.).contains(&v.y) {
                movement[0] = movement[0].max(delta.x * v.x.signum());
            }
            if x > 22. && (-72. ..-52.).contains(&v.y) {
                movement[1] = movement[1].max(-delta.z);
            }
            if x < 12. && v.y < -80. {
                movement[2] = movement[2].max(delta.y);
            }
        }
    }
    assert!(movement.iter().all(|v| *v > 0.35), "{movement:?}");
}

#[test]
fn closeup_motion_matches_at_different_render_rates() {
    let advance = |steps: usize| {
        let goal = Expression {
            arch: Vec2::new(-0.7, 1.),
            flare: 1.,
            blush: 0.85,
            head: Vec3::X,
            ..default()
        };
        let (mut middle, mut now) = (Expression::default(), Expression::default());
        let (mut eyes, mut speed) = (Vec2::ZERO, Vec2::ZERO);
        for _ in 0..steps {
            let dt = 0.1 / steps as f32;
            (middle, now) = settle(middle, now, goal, dt);
            eyes = aim_eyes(eyes, &mut speed, Vec2::X, dt);
        }
        assert!(eyes.x > now.head.x && now.head.x > now.arch.y && now.arch.y > now.flare);
        [eyes.x, now.head.x, now.arch.y, now.flare, now.blush]
    };
    for (a, b) in advance(3).into_iter().zip(advance(12)) {
        assert!((a - b).abs() < 1e-5);
    }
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
    assert!(nod.nod().length() > 0.25);
    for part in [Part::Face, Part::Eyes, Part::Mouth] {
        assert!(Built::sample(part, nod, 0, true) == Built::sample(part, default(), 0, true));
    }
    // At rest every new control leaves the generated face exactly as it was.
    for i in 0..anatomy::POINTS.len() {
        assert_eq!(point(&rest, i), point(&with(Expression::default()), i));
    }
}

#[test]
fn every_finer_measure_moves_its_own_part_and_leaves_lids_and_lips() {
    let plain = {
        let mut p = profile();
        p.sliders[profile::EYE_WIDTH..=profile::EAR_TURN].fill(50);
        p
    };
    // Where each of them is seen most, in millimetres from between the eyes.
    for (index, near) in [
        (profile::TIP_TILT, Vec2::new(0., -39.)),
        (profile::TIP_REACH, Vec2::new(0., -39.)),
        (profile::NOSTRIL_WIDTH, Vec2::new(14., -41.)),
        (profile::NOSE_HUMP, Vec2::new(0., -19.)),
        (profile::NOSE_ROOT, Vec2::new(0., -3.)),
        (profile::CHEEK_HEIGHT, Vec2::new(46., -27.)),
        (profile::CHEEK_WIDTH, Vec2::new(59., -25.)),
        (profile::CHEEK_FULL, Vec2::new(43., -56.)),
        (profile::JAW_CORNER, Vec2::new(60., -82.)),
        (profile::JAW_HEIGHT, Vec2::new(60., -82.)),
        (profile::CHIN_WIDTH, Vec2::new(18., -99.)),
        (profile::CHIN_LENGTH, Vec2::new(0., -103.)),
        (profile::CHIN_REACH, Vec2::new(0., -98.)),
        (profile::BROW_RIDGE, Vec2::new(25., 20.)),
        (profile::FOREHEAD_WIDTH, Vec2::new(45., 42.)),
        (profile::EAR_SIZE, Vec2::new(80., -5.)),
        (profile::EAR_TURN, Vec2::new(80., -5.)),
    ] {
        let moved = |value: u8| {
            let mut p = plain;
            p.sliders[index] = value;
            let (a, b) = (Face::new(plain), Face::new(p));
            let mut most = (0_f32, Vec3::ZERO);
            for (i, q) in anatomy::POINTS.iter().enumerate() {
                let v = Vec3::new(q[0].into(), q[1].into(), q[2].into()) * 0.01;
                let far = (b.deform(v, i, 0.) - a.deform(v, i, 0.)).length();
                if q[11] != 0 {
                    assert_eq!(far, 0., "{index} moves a lid");
                }
                if far > most.0 {
                    most = (far, v);
                }
            }
            most
        };
        for value in [0, 100] {
            let (far, at) = moved(value);
            assert!((1. ..11.).contains(&far), "{index} at {value}: {far} mm");
            let off = Vec2::new(at.x.abs(), at.y).distance(near);
            // An ear grows and shrinks most at its rim.
            let room = if index == profile::EAR_SIZE { 50. } else { 30. };
            assert!(off < room, "{index} at {value} is seen at {at}");
        }
    }
}

/// Nobody is born with slanted, drooping or narrow eyes: those are choices
/// made in the studio.
#[test]
fn everybody_is_born_with_ordinary_eyes() {
    for n in 0..200 {
        let id = direct::actor(0);
        let p = Profile::founder(7 + n, &id);
        for i in [
            13,
            profile::EYE_SHAPE,
            profile::EYE_TILT,
            profile::LID_PEAK,
            profile::LID_HOOD,
            profile::LID_CURVE,
            profile::LOWER_LID,
        ] {
            assert_eq!(p.sliders[i], profile::neutral()[i], "setting {i} of {n}");
        }
    }
}

/// Half as wide as a face is from the front, without its ears, at a height
/// from the eyes, in millimetres.
fn outline(p: Profile) -> impl Fn(f32) -> f32 {
    let face = Face::new(p);
    let at: Vec<Vec3> = (0..anatomy::POINTS.len())
        .map(|i| face.deform(face.rest(i), i, 0.))
        .collect();
    move |y: f32| {
        let mut wide = 0_f32;
        for quad in anatomy::QUADS {
            for k in 0..4 {
                let [a, b] = [quad[k], quad[(k + 1) % 4]].map(|i| at[i as usize]);
                let ear = |v: Vec3| v.x.abs() > 66. && v.z < -40.;
                if (a.y - y) * (b.y - y) > 0. || a.y == b.y || ear(a) || ear(b) {
                    continue;
                }
                let v = a.lerp(b, (y - a.y) / (b.y - a.y));
                if v.z > -62. {
                    wide = wide.max(v.x.abs());
                }
            }
        }
        wide
    }
}

#[test]
fn a_face_narrows_from_its_cheekbones_to_its_chin() {
    // How much of the width of the cheekbones is left at each height. A box
    // keeps all of it.
    let heights = [45., -67., -81., -92., -102.];
    for (broad, most) in [
        (false, [0.91, 0.90, 0.76, 0.64, 0.50]),
        (true, [0.88, 0.94, 0.84, 0.74, 0.60]),
    ] {
        let wide = outline(Profile { broad, ..profile() });
        let cheek = wide(-20.);
        let line = heights.map(|y| wide(y) / cheek);
        for (share, most) in line.into_iter().zip(most) {
            assert!(share < most, "broad {broad}: {line:.2?} of {cheek:.1} mm");
        }
        // It goes in all the way down, though a man's jaw has a corner.
        let least = if broad { 0.4 } else { 1. };
        let steps = [-39., -53., -67., -81., -95.].map(|y| wide(y) - wide(y - 14.));
        assert!(
            steps.iter().all(|&s| s > least),
            "broad {broad}: {steps:.1?}"
        );
    }
}

#[test]
fn the_sides_of_a_face_have_no_step_before_the_ears() {
    // Neighbours on the cage move together, or a line shows on the skin.
    for broad in [false, true] {
        for limit in [0, 50, 100] {
            let mut p = Profile { broad, ..profile() };
            p.edit([limit; profile::COUNT]);
            for p in [Profile { broad, ..profile() }, p] {
                let f = Face::new(p);
                let moved = |i: usize| f.deform(f.rest(i), i, 0.) - f.rest(i);
                for quad in anatomy::QUADS {
                    for k in 0..4 {
                        let [a, b] = [quad[k], quad[(k + 1) % 4]].map(|i| i as usize);
                        let (from, to) = (f.rest(a), f.rest(b));
                        let beside = |v: Vec3| {
                            v.x.abs() > 50.
                                && (-60.0..10.).contains(&v.y)
                                && (-60.0..-15.).contains(&v.z)
                        };
                        if a == b || !beside(from) || !beside(to) {
                            continue;
                        }
                        let step = (moved(a) - moved(b)).length();
                        let far = from.distance(to);
                        assert!(
                            step < 0.45 * far + 0.3,
                            "broad {broad}: {step:.1} mm over {far:.1} at {from:.0}"
                        );
                    }
                }
            }
        }
    }
}
