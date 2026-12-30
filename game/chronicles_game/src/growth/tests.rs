use super::*;
use chronicles_mind::era::Era;
use chronicles_motion::{
    bone,
    marks::{Sheet, Skin},
    rig::Skeleton,
};

/// Weight and years at every end of what a life can come to.
const LIVES: [(i8, u8); 7] = [
    (50, 30),
    (100, 30),
    (-100, 30),
    (0, 70),
    (0, 100),
    (100, 100),
    (-100, 100),
];

/// A man and a woman.
fn people() -> [Profile; 2] {
    let all = profile::generate(preview_engine(true).world(), profile::SEED);
    [0, 1].map(|i| all[&direct::actor(i)])
}

/// The same two as they were born to dress, and in what bares the belly.
fn dressed() -> Vec<Profile> {
    let all = people().into_iter().flat_map(|p| {
        let mut bare = p;
        bare.sliders[profile::OUTFIT] = 100;
        bare.era = Era::Modern;
        let old = Profile {
            era: Era::Classical,
            ..p
        };
        [p, bare, old]
    });
    all.collect()
}

/// The triangles of a piece whose corners all pass `on`.
fn sheet(m: &Paint, on: impl Fn(usize) -> bool) -> Sheet {
    let corners = m
        .indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]].map(|i| i as usize));
    Sheet::new(
        corners
            .filter(|t| t.iter().all(|&i| on(i)))
            .map(|t| t.map(|i| Vec3::from(m.xyz[i]))),
    )
}

#[test]
fn until_forty_only_weight_makes_another_body() {
    for p in people() {
        assert_eq!((p.weight, p.years), profile::PLAIN);
        for years in [18, 30, 40] {
            let same = p.lived((0, years));
            assert!(body::build(same).plain());
            assert!(
                !PARTS
                    .into_iter()
                    .any(|part| part.affected(p, same) && p.grey() == same.grey())
            );
        }
        let plain = Part::Face.geometry(p);
        for life in LIVES {
            let m = Part::Face.geometry(p.lived(life));
            assert_eq!(m.indices.len(), plain.indices.len());
            assert!(m.xyz.iter().flatten().all(|v| v.is_finite()));
            assert_ne!(m.xyz, plain.xyz, "{life:?}");
            // The soles stay on the ground and the crown where it was.
            let ends = |m: &Paint| {
                let y = m.xyz.iter().map(|v| v[1]);
                [
                    y.clone().fold(f32::MAX, f32::min),
                    y.fold(f32::MIN, f32::max),
                ]
            };
            let (a, b) = (ends(&m), ends(&plain));
            assert!(
                a[0] == b[0] && (a[1] - b[1]).abs() < 0.004,
                "{life:?} {a:?} {b:?}"
            );
        }
    }
}

#[test]
fn no_weight_and_no_age_moves_a_joint() {
    for p in people() {
        let rest = |p: Profile| -> Skeleton { body_motion::fitted(p, &Part::Face.geometry(p)).0 };
        let plain = rest(p);
        for life in [(100, 100), (-100, 30)] {
            let now = rest(p.lived(life));
            assert_eq!(now.rest, plain.rest);
            assert_eq!(now.leg, plain.leg);
        }
        assert_eq!((plain.weight, plain.old), (0., 0.));
    }
}

#[test]
fn fat_grows_the_belly_and_hunger_takes_it_away_again() {
    for p in people() {
        let all = [-100, -50, 0, 50, 100].map(|w| {
            let p = p.lived((w, 30));
            body_motion::fitted(p, &Part::Face.geometry(p))
                .1
                .slice(1.12)
        });
        for pair in all.windows(2) {
            let deep = |[front, back, _]: [f32; 3]| front - back;
            assert!(deep(pair[0]) + 0.004 < deep(pair[1]), "{all:.3?}");
            assert!(pair[0][2] + 0.002 < pair[1][2], "{all:.3?}");
        }
    }
}

#[test]
fn muscles_show_with_the_slider_and_go_under_fat() {
    for p in people() {
        let much = |muscle: u8, life| {
            let mut p = p.lived(life);
            p.sliders[profile::MUSCLE] = muscle;
            (body::definition(p), Part::Face.geometry(p))
        };
        let all = [0, 25, 50, 75, 100].map(|m| much(m, profile::PLAIN));
        assert!(all[0].0 < 0.01 && all[4].0 > 0.75, "{}", all[4].0);
        assert!(all.windows(2).all(|w| w[0].0 + 0.05 < w[1].0));
        assert!(much(100, (100, 30)).0 < 0.35 * all[4].0);
        assert!(much(100, (0, 90)).0 < 0.8 * all[4].0);
        // Beside the white line the belly stands out further than on it.
        let furrow = |m: &Paint| {
            let skin = sheet(m, |i| m.blend[i].main() < bone::CORE);
            let at = |x| skin.front(x, 1.135).expect("a belly");
            (at(0.026) + at(-0.026)) * 0.5 - at(0.)
        };
        let [soft, hard] = [&all[0].1, &all[4].1].map(furrow);
        println!("{}: {soft} to {hard}", p.broad);
        assert!(hard > soft + 0.0008, "{soft} to {hard}");
    }
}

#[test]
fn arms_hang_beside_the_flanks_a_body_has() {
    for p in people() {
        let out = |weight| {
            let p = p.lived((weight, 30));
            let (skeleton, marks) = body_motion::fitted(p, &Part::Face.geometry(p));
            chronicles_motion::actor::flank(&skeleton, &marks)
        };
        let [thin, plain, stout, fat] = [-100, 0, 50, 100].map(out);
        // A degree at most for those who have little on them.
        assert!(thin < 0.02 && plain < 0.02, "{thin} {plain}");
        assert!(
            stout >= 0. && fat > stout + 0.05 && fat < 0.6,
            "{stout} {fat}"
        );
    }
}

#[test]
fn belt_and_skirt_lie_over_every_body() {
    // As far as the eye would see it.
    const SEEN: f32 = 0.0015;
    let mut through = Vec::new();
    for p in dressed() {
        for life in LIVES.into_iter().chain([profile::PLAIN]) {
            let p = p.lived(life);
            let mut worst = (SEEN, String::new());
            let (skin, mut waist) = (Part::Face.geometry(p), Part::Waist.geometry(p));
            if wear::skirted(p) {
                let hangs = Wool::hangs(p, &skin, &waist);
                for (at, hangs) in waist.xyz.iter_mut().zip(hangs) {
                    *at = hangs.to_array();
                }
            }
            let own = |i: usize| {
                let b = skin.blend[i].main();
                b < bone::CORE || (b - bone::CORE) % bone::SIDE >= bone::HIP
            };
            let (body, worn) = (sheet(&skin, own), sheet(&waist, |_| true));
            let (low, high) = if wear::skirted(p) {
                (0.80, 1.074)
            } else {
                (wear::tie(p) + 0.007, wear::tie(p) + 0.039)
            };
            for i in 0..=12 {
                let y = low + (high - low) * i as f32 / 12.;
                let mut see = |what: &str, worn: Option<f32>, skin: Option<f32>, out: f32| {
                    let (Some(worn), Some(skin)) = (worn, skin) else {
                        return;
                    };
                    // Under a belly the belt hangs lower in front, and one
                    // looks over it to the other side.
                    if worn * out > 0.03 && (skin - worn) * out > worst.0 {
                        let by = 1000. * (skin - worn) * out;
                        worst = (
                            by * 0.001,
                            format!(
                                "{by:.1} mm, {what} at {y:.3} of {} {life:?} in {}",
                                p.broad,
                                p.set_name()
                            ),
                        );
                    }
                };
                for x in [-0.17, -0.13, -0.09, -0.04, 0., 0.04, 0.09, 0.13, 0.17] {
                    see("front", worn.front(x, y), body.front(x, y), 1.);
                    see("back", worn.back(x, y), body.back(x, y), -1.);
                }
                for z in [-0.03, 0., 0.03] {
                    see("side", worn.side(y, z), body.side(y, z), 1.);
                }
            }
            if worst.0 > SEEN {
                through.push(worst.1);
            }
        }
    }
    assert!(through.is_empty(), "through what is worn: {through:#?}");
}

#[test]
fn a_new_expression_does_not_shift_the_neck_of_any_body() {
    let mut shifts = Vec::new();
    for p in people() {
        for life in LIVES.into_iter().chain([profile::PLAIN]) {
            let p = p.lived(life);
            let mut worst = (0_f32, [0.; 3]);
            let whole = Part::Face.geometry(p);
            let was = whole.xyz.clone();
            let mut mesh = whole.finish();
            let mut patch = Paint::default();
            face::Face::new(p).skin(&mut patch, &Palette::new(p));
            face::shape(&mut patch, p);
            face::update_head(&mut mesh, patch, p);
            let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(now)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions")
            };
            for (a, b) in was.iter().zip(now) {
                let far = Vec3::from(*a).distance(Vec3::from(*b));
                if far > worst.0 {
                    worst = (far, *a);
                }
            }
            shifts.push((p.broad, life, worst.0 * 1000., worst.1));
        }
    }
    // A plain head comes within 0.6 mm of the neck it was cut from.
    assert!(
        shifts.iter().all(|s| s.2 < 0.9),
        "millimetres: {shifts:#.2?}"
    );
}

#[test]
fn somebody_who_wastes_away_looks_it_and_keeps_what_was_edited() {
    let mut app = crate::tests::direct_app();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    let folk = folk::Folk::new(&app.world().resource::<SimulationSession>().0);
    app.insert_resource(folk);
    let step = |app: &mut App| crate::tests::keys(app, &[], 0);
    step(&mut app);
    let id = direct::actor(1);
    let look = |app: &mut App| {
        let world = app.world_mut();
        let mut all = world.query::<(Entity, &ResidentVisual, &Pose)>();
        let (root, p, slice) = all
            .iter(world)
            .find(|(_, r, _)| r.0 == id)
            .map(|(e, _, pose)| (e, pose.profile, pose.body.person.body.marks.slice(1.09)))
            .unwrap();
        let mut pieces = world.query::<(&ChildOf, &Part, &Mesh3d)>();
        let mut own: Vec<_> = pieces
            .iter(world)
            .filter(|(parent, ..)| parent.parent() == root)
            .map(|(_, _, mesh)| mesh.0.id())
            .collect();
        own.sort();
        assert_eq!(world.resource::<Cast>().profiles[&id], p);
        (p, slice[2], own)
    };
    let live = |app: &mut App, weight: f32, years: Option<i64>| {
        let mut folk = app.world_mut().resource_mut::<folk::Folk>();
        let id = folk.mind(1).clone();
        let today = folk.society.date;
        let p = folk.society.get_mut(&id).unwrap();
        p.body.weight = weight;
        if let Some(years) = years {
            p.birth.year = today.year - years;
        }
    };
    let (was, wide, pieces) = look(&mut app);
    assert_eq!((was.weight, was.years), profile::PLAIN);
    assert_eq!(pieces.len(), PARTS.len());
    // So little that nobody would see it.
    live(&mut app, -0.02, None);
    step(&mut app);
    assert_eq!(look(&mut app).0, was);
    live(&mut app, -0.8, None);
    step(&mut app);
    step(&mut app);
    let (thin, narrow, same) = look(&mut app);
    assert_eq!((thin.weight, thin.years), (-80, 30));
    assert!(narrow < wide - 0.004, "{wide} {narrow}");
    assert_eq!(same, pieces, "the same pieces, sculpted anew");
    // A slider moved in the studio changes the rest and leaves the weight.
    let mut edits = app.world().resource::<studio::Edits>().0.clone();
    let mut sliders = thin.sliders;
    sliders[profile::ARMS] = 90;
    edits.insert(id.clone(), sliders);
    app.world_mut().resource_mut::<studio::Edits>().0 = edits;
    step(&mut app);
    let (edited, ..) = look(&mut app);
    assert_eq!((edited.weight, edited.years), (-80, 30));
    assert_eq!(edited.sliders[profile::ARMS], 90);
    // And seventy years go over them.
    live(&mut app, -0.8, Some(88));
    step(&mut app);
    step(&mut app);
    let (old, _, same) = look(&mut app);
    assert_eq!((old.weight, old.years), (-80, 88));
    assert!(old.grey() > 0.5);
    assert_eq!(same, pieces);
}

#[test]
fn no_clothes_hide_an_ear() {
    for p in dressed() {
        let mut skin = Part::Face.geometry(p);
        let head = |m: &Paint| {
            let high = |t: &&[u32]| t.iter().all(|&i| m.xyz[i as usize][1] > 1.53);
            m.indices.chunks_exact(3).filter(high).count()
        };
        let all = head(&skin);
        wear::hide(&mut skin, p);
        assert!(all > 1000);
        assert_eq!(head(&skin), all, "{}", p.set_name());
    }
}

#[test]
fn lines_come_after_thirty_and_deepen_with_the_years() {
    for seed in [0, 7 << 33, 128 << 33, 255 << 33] {
        let p = Profile {
            seed,
            ..people()[0]
        };
        let marks = [20, 32, 45, 60, 80, 100].map(|y| p.lived((0, y)).marks());
        assert_eq!(marks[..2], [0.; 2]);
        assert!(marks.windows(2).all(|m| m[0] <= m[1]), "{marks:?}");
        assert!(marks[2] > 0.15 && marks[4] > 0.8, "{marks:?}");
    }
}
