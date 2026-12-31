use super::*;
use crate::tests::{direct_app, keys};
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::render::mesh::skinning::SkinnedMesh;

#[test]
fn holding_control_frames_both_eyes_then_restores_the_portrait() {
    let mut app = direct_app();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    let camera = |app: &mut App| {
        let world = app.world_mut();
        *world
            .query_filtered::<&Transform, With<Camera3d>>()
            .single(world)
            .unwrap()
    };
    // Those that are worn.
    let skins = |app: &mut App| {
        let world = app.world_mut();
        let mut worn = world.query::<&MeshMaterial3d<portrait::Portrait>>();
        let all = worn.iter(world).map(|m| m.0.id());
        all.collect::<std::collections::HashSet<_>>().len()
    };
    // From afar all residents share one material for their hair and one for
    // their eyes. The skin of each is their own, for the colour and the tears
    // that only they have.
    let shared = 2 + RESIDENTS.len();
    for _ in 0..2 {
        // The camera has no place yet in the first frame.
        keys(&mut app, &[], 0);
    }
    assert_eq!(skins(&mut app), shared);
    keys(&mut app, &[KeyCode::F2], 0);
    let initial = camera(&mut app);
    // All have the same four textures, one of them of cloth.
    assert_eq!(
        app.world().resource::<Assets<Image>>().len(),
        4 + build::signs()
    );
    keys(&mut app, &[KeyCode::ControlLeft], 0);
    let close = camera(&mut app);
    assert!(initial.translation.distance(close.translation) > 0.15);
    // Who is near has pupils and an iris of their own as well.
    assert!((shared + 1..=shared + RESIDENTS.len()).contains(&skins(&mut app)));
    keys(&mut app, &[], 0);
    assert!(initial.translation.distance(camera(&mut app).translation) < 0.0001);
    assert!(app.world().resource::<Edits>().0.is_empty());
    // It is given back when they are near no more.
    keys(&mut app, &[KeyCode::F2], 0);
    for _ in 0..200 {
        keys(&mut app, &[], 16);
    }
    assert_eq!(skins(&mut app), shared);
}

#[test]
fn canvas_picks_up_scroll_and_middle_drag_without_stealing_panel_scroll() {
    use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit};
    let mut a = direct_app();
    a.init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<AccumulatedMouseMotion>();
    let mut w = Window::default();
    w.resolution.set(1280., 720.);
    w.set_cursor_position(Some(panel::ORIGIN + Vec2::splat(60.)));
    let right = generator::Layout::new(Some(&w)).origin() + Vec2::splat(50.);
    let window = a.world_mut().spawn(w).id();
    let pos = |a: &mut App, p| {
        a.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(p))
    };
    let view = |a: &mut App| {
        let w = a.world_mut();
        let (t, projection) = w
            .query_filtered::<(&Transform, &Projection), With<Camera3d>>()
            .single(w)
            .unwrap();
        let Projection::Perspective(p) = projection else {
            panic!("expected studio lens")
        };
        (*t, p.fov)
    };
    keys(&mut a, &[KeyCode::F2], 0);
    let initial = view(&mut a);
    a.world_mut()
        .resource_mut::<AccumulatedMouseScroll>()
        .delta
        .y = -1.;
    keys(&mut a, &[], 16);
    assert_eq!(view(&mut a), initial);
    pos(&mut a, right);
    keys(&mut a, &[], 16);
    assert_eq!(view(&mut a), initial);
    pos(&mut a, Vec2::new(710., 320.));
    keys(&mut a, &[], 16);
    assert!(view(&mut a).0.translation.z > initial.0.translation.z);
    let mut wheel = a.world_mut().resource_mut::<AccumulatedMouseScroll>();
    wheel.unit = MouseScrollUnit::Pixel;
    wheel.delta.y = 4200.;
    keys(&mut a, &[], 16);
    let close = view(&mut a);
    assert!(close.1 > 0. && close.1 < initial.1 / 8.);
    assert_ne!(close.0.rotation, initial.0.rotation);
    keys(&mut a, &[], 16);
    assert_eq!(view(&mut a), close);
    a.world_mut()
        .resource_mut::<AccumulatedMouseScroll>()
        .delta
        .y = 0.;
    a.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Middle);
    a.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(55., 25.);
    keys(&mut a, &[], 16);
    let moved = view(&mut a);
    assert_ne!(moved.0.translation.x, close.0.translation.x);
    assert_ne!(moved.0.translation.y, close.0.translation.y);
    assert_eq!(moved.1, close.1);
    a.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset_all();
    keys(&mut a, &[], 16);
    assert_eq!(view(&mut a), moved);
    keys(&mut a, &[KeyCode::KeyC], 16);
    assert_eq!(view(&mut a), initial);
    // Beginning a drag over a panel and crossing onto the model must
    // never latch an orbit. Continue dragging after clearing just_pressed.
    pos(&mut a, right);
    a.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Middle);
    keys(&mut a, &[], 16);
    a.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    pos(&mut a, Vec2::new(650., 340.));
    keys(&mut a, &[], 16);
    assert_eq!(view(&mut a), initial);
    a.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset_all();
    a.world_mut()
        .resource_mut::<AccumulatedMouseScroll>()
        .delta
        .y = 93.;
    keys(&mut a, &[], 16);
    assert!(view(&mut a).1 < initial.1);
    a.world_mut()
        .resource_mut::<AccumulatedMouseScroll>()
        .delta
        .y = 0.;
    keys(&mut a, &[KeyCode::Escape], 16);
    keys(&mut a, &[KeyCode::F2], 16);
    assert_eq!(view(&mut a), initial);
    assert!(a.world().resource::<Edits>().0.is_empty());
}

#[test]
fn all_previous_eye_settings_load_as_the_same_named_shape() {
    let id = direct::actor(1);
    for value in 0..=100 {
        let mut old = vec![50u8; profile::CONTOUR_COUNT];
        old[profile::EYE_SHAPE] = value;
        let payload = serde_json::to_vec(&BTreeMap::from([(id.clone(), old)])).unwrap();
        let saved: Edits = serde_json::from_slice(&payload).unwrap();
        let v = saved.0[&id];
        let shape = profile::choice(v[profile::EYE_SHAPE], profile::EYES.len());
        assert_eq!(
            profile::EYES[shape],
            ["Sharp", "Lifted", "Almond", "Round", "Downturned"][profile::choice(value, 5)]
        );
        assert_eq!((v[profile::EYE_DEPTH], v[profile::PHILTRUM]), (50, 50));
    }
}

#[test]
fn nine_shape_profiles_keep_the_exact_eye_and_gain_a_neutral_inner_corner() {
    let id = direct::actor(1);
    for shape in 0..profile::EYES.len() {
        let mut previous = vec![50u8; profile::ORBIT_COUNT];
        previous[profile::EYE_SHAPE] = profile::slot(shape, profile::EYES.len());
        previous[profile::EYE_DEPTH] = 74;
        previous[profile::PHILTRUM] = 21;
        let bytes = serde_json::to_vec(&BTreeMap::from([(id.clone(), &previous)])).unwrap();
        let mut edits: Edits = serde_json::from_slice(&bytes).unwrap();
        let values = edits.0.get_mut(&id).unwrap();
        assert_eq!(&values[..previous.len()], previous.as_slice());
        assert_eq!(values[profile::INNER_CORNER], 50);
        values[profile::INNER_CORNER] = 87;
        let bytes = serde_json::to_vec(&edits).unwrap();
        assert!(serde_json::from_slice::<Edits>(&bytes).unwrap() == edits);
    }
}

#[test]
fn forty_field_faces_gain_neutral_sliders_and_new_values_round_trip() {
    let id = direct::actor(1);
    let old = vec![71u8; profile::FACE_COUNT];
    let payload = serde_json::to_vec(&BTreeMap::from([(id.clone(), &old)])).unwrap();
    let mut edits: Edits = serde_json::from_slice(&payload).unwrap();
    let v = edits.0.get_mut(&id).unwrap();
    assert_eq!(&v[..profile::FACE_COUNT], old.as_slice());
    assert_eq!((v[profile::UNDER_EYE], v[profile::BREAST]), (50, 50));
    v[profile::UNDER_EYE] = 18;
    v[profile::BREAST] = 62;
    let payload = serde_json::to_vec(&edits).unwrap();
    assert!(edits == serde_json::from_slice::<Edits>(&payload).unwrap());
}

/// Leafs through the pages until this one is open.
fn turn_to(app: &mut App, name: &str) {
    for _ in panel::ORDER {
        if panel::SECTIONS[app.world().resource::<Editor>().section].0 == name {
            return;
        }
        keys(app, &[KeyCode::PageDown], 16);
    }
    panic!("no page {name}");
}

#[test]
fn legacy_save_keeps_all_five_styles_and_neutral_proportions() {
    for n in 0..5 {
        let mut old = [22u8; profile::LEGACY_COUNT];
        old[6] = n * 25;
        let payload = serde_json::to_vec(&BTreeMap::from([(direct::actor(0), old)])).unwrap();
        let edits: Edits = serde_json::from_slice(&payload).unwrap();
        let v = edits.0[&direct::actor(0)];
        assert_eq!(profile::cut(v[6]), n as usize);
        assert_eq!(
            v[profile::LEGACY_COUNT..],
            profile::neutral()[profile::LEGACY_COUNT..]
        );
        assert_eq!(v[8], 22);
        let bytes = serde_json::to_vec(&edits).unwrap();
        assert!(edits == serde_json::from_slice::<Edits>(&bytes).unwrap());
    }
    for bad in [
        vec![0u8; profile::ORBIT_COUNT - 1],
        vec![0; COUNT + 1],
        vec![101; COUNT],
    ] {
        let payload = serde_json::to_vec(&BTreeMap::from([(direct::actor(0), bad)])).unwrap();
        assert!(serde_json::from_slice::<Edits>(&payload).is_err());
    }
}

#[test]
fn body_format_preserves_all_previous_fields_and_new_choices_round_trip() {
    let id = direct::actor(1);
    let old: Vec<_> = (0..profile::BODY_COUNT as u8).collect();
    let payload = serde_json::to_vec(&BTreeMap::from([(id.clone(), &old)])).unwrap();
    let mut saved: Edits = serde_json::from_slice(&payload).unwrap();
    let v = saved.0.get_mut(&id).unwrap();
    assert_eq!(&v[..profile::BODY_COUNT], old.as_slice());
    assert_eq!(
        v[profile::BODY_COUNT..],
        profile::neutral()[profile::BODY_COUNT..]
    );
    v[profile::IRIS] = profile::slot(11, profile::IRIS_STOPS);
    v[profile::BRIDGE] = 19;
    v[profile::LIP_VOLUME] = 82;
    let bytes = serde_json::to_vec(&saved).unwrap();
    assert!(serde_json::from_slice::<Edits>(&bytes).unwrap() == saved);
}

#[test]
fn saved_faces_keep_their_original_lips_and_new_edits_round_trip() {
    let id = direct::actor(1);
    let old = vec![61u8; profile::CORNER_COUNT];
    let payload = serde_json::to_vec(&BTreeMap::from([(id.clone(), &old)])).unwrap();
    let mut saved: Edits = serde_json::from_slice(&payload).unwrap();
    let v = saved.0.get_mut(&id).unwrap();
    assert_eq!(&v[..profile::CORNER_COUNT], old.as_slice());
    let lips = profile::LIP_SHAPE..profile::LIP_SHAPE + 6;
    assert_eq!(
        v[profile::LIP_SHAPE..],
        profile::neutral()[profile::LIP_SHAPE..]
    );
    let count = choice_count(profile::LIP_SHAPE).unwrap();
    assert_eq!(
        profile::LIP_SHAPES[profile::choice(v[profile::LIP_SHAPE], count)],
        "Natural"
    );
    v[lips].copy_from_slice(&[profile::slot(2, count), 70, 22, 95, 30, 82]);
    let bytes = serde_json::to_vec(&saved).unwrap();
    assert!(saved == serde_json::from_slice::<Edits>(&bytes).unwrap());
}

#[test]
fn older_faces_keep_the_clothes_they_were_born_to_like() {
    let id = direct::actor(1);
    let bytes = serde_json::to_vec(&BTreeMap::from([(id.clone(), vec![39u8; 51])])).unwrap();
    let saved: Edits = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved.0[&id][profile::OUTFIT], 50);
    let mut p = profile::generate(preview_engine(true).world(), profile::SEED)[&id];
    p.edit(saved.0[&id]);
    assert_eq!(p.set_name(), "Own choice");
}

#[test]
fn fifty_field_profiles_keep_pigment_and_accept_continuous_colour() {
    let id = direct::actor(1);
    let old = vec![39u8; profile::LIP_FORM_COUNT];
    let bytes = serde_json::to_vec(&BTreeMap::from([(id.clone(), &old)])).unwrap();
    let mut saved: Edits = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(&saved.0[&id][..old.len()], old.as_slice());
    assert_eq!(saved.0[&id][profile::LIP_COLOUR], 50);
    assert_eq!(choice_count(profile::LIP_COLOUR), None);
    saved.0.get_mut(&id).unwrap()[profile::LIP_COLOUR] = 73;
    let bytes = serde_json::to_vec(&saved).unwrap();
    assert!(saved == serde_json::from_slice::<Edits>(&bytes).unwrap());
}

#[test]
fn sections_cover_every_setting_once_and_choices_round_trip() {
    let mut ids: Vec<_> = panel::SECTIONS
        .iter()
        .flat_map(|s| s.1.iter().copied())
        .collect();
    ids.sort();
    // The colours that are mixed have the wheel.
    let rows = (0..profile::DYES)
        .chain(profile::DYED_COUNT..COUNT)
        .chain(COUNT..=moves::FIELD);
    assert_eq!(ids, rows.collect::<Vec<_>>());
    let mut tabs = panel::ORDER;
    tabs.sort();
    assert_eq!(
        tabs.to_vec(),
        (0..panel::SECTIONS.len()).collect::<Vec<_>>()
    );
    for n in [
        profile::SKINS.len(),
        profile::CUTS.len(),
        profile::EYES.len(),
        profile::LIP_SHAPES.len(),
        profile::BROWS.len(),
        profile::IRIS_STOPS,
        profile::NOSES.len(),
        profile::SCARS.len(),
        profile::DYE_LOTS.len(),
        profile::HATS.len(),
        profile::SETS + 1,
        profile::OVERS.len(),
    ] {
        for j in 0..n {
            assert_eq!(j, profile::choice(profile::slot(j, n), n));
        }
    }
}

#[test]
fn wheel_and_arrows_edit_the_visible_row_without_replacing_the_rig() {
    let mut app = direct_app();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseScroll>()
        .add_systems(Startup, spawn);
    let mut win = Window::default();
    win.resolution.set(960., 540.);
    win.set_cursor_position(Some(panel::ORIGIN + Vec2::new(70., panel::TOP + 9.)));
    app.world_mut().spawn(win);
    keys(&mut app, &[KeyCode::F2], 16);
    let rigs = |a: &mut App| {
        let w = a.world_mut();
        w.query::<(Entity, &SkinnedMesh, &Mesh3d)>()
            .iter(w)
            .map(|(e, s, m)| (e, s.joints.clone(), m.0.id()))
            .collect::<Vec<_>>()
    };
    let original = rigs(&mut app);
    assert_eq!(
        original.len(),
        9,
        "the skin, the clothes and the waist of three people"
    );
    turn_to(&mut app, "Body");
    app.world_mut()
        .resource_mut::<AccumulatedMouseScroll>()
        .delta
        .y = -2.;
    keys(&mut app, &[], 16);
    assert_eq!(app.world().resource::<Editor>().first, 2);
    app.world_mut()
        .resource_mut::<AccumulatedMouseScroll>()
        .delta
        .y = 0.;
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    keys(&mut app, &[], 16);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset_all();
    let data = |a: &App| a.world().resource::<Edits>().0[&direct::actor(0)];
    assert_eq!(data(&app)[9], 19);
    keys(&mut app, &[KeyCode::ArrowRight], 16);
    assert_eq!(data(&app)[9], 21);
    turn_to(&mut app, "Hair");
    let made = |a: &App| profile::style(&data(a));
    assert_eq!(made(&app), profile::OWN);
    keys(&mut app, &[KeyCode::ArrowDown], 16);
    let old = data(&app)[6];
    keys(&mut app, &[KeyCode::ArrowRight], 16);
    assert_ne!(data(&app)[6], old);
    assert_ne!(made(&app), profile::OWN);
    // Chance gives another design each time, and leaves the colour.
    let mut last = data(&app);
    for _ in 0..3 {
        keys(&mut app, &[KeyCode::KeyR], 16);
        let now = data(&app);
        assert_eq!(made(&app), profile::OWN);
        assert_ne!(now[profile::DESIGN], last[profile::DESIGN]);
        assert_eq!(now[7], last[7]);
        last = now;
    }
    assert_eq!(original, rigs(&mut app));
}

#[test]
fn the_body_page_shows_somebody_who_lives_and_goes_where_they_are_told() {
    use chronicles_motion::bone::{self, CHEST, FOOT};
    let mut app = direct_app();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    let i = app.world().resource::<ResidentSelection>().0;
    let at = |a: &mut App, b: usize| {
        let w = a.world_mut();
        let mut all = w.query::<(&crate::ResidentVisual, &figure::Pose)>();
        let (_, pose) = all.iter(w).find(|r| r.0.0 == direct::actor(i)).unwrap();
        pose.joint(b)
    };
    // How far the farthest of these joints goes in so many frames.
    let sway = |a: &mut App, frames: usize| {
        let all = [CHEST, bone::of(0, FOOT), bone::of(1, bone::HAND)];
        let from = all.map(|b| at(a, b));
        let mut far = [0_f32; 3];
        for _ in 0..frames {
            keys(a, &[], 33);
            for (far, (b, from)) in far.iter_mut().zip(all.into_iter().zip(from)) {
                *far = far.max(at(a, b).distance(from));
            }
        }
        far
    };
    keys(&mut app, &[KeyCode::F2], 16);
    turn_to(&mut app, "Body");
    assert_eq!(app.world().resource::<Editor>().fields()[0], moves::FIELD);
    let [breath, _, hand] = sway(&mut app, 240);
    assert!(breath > 0.001 && hand > 0.10, "{breath} {hand}");
    let choose = |a: &mut App, i| {
        a.world_mut().resource_mut::<Editor>().movement = i;
        sway(a, 60);
    };
    choose(&mut app, 1);
    let still = sway(&mut app, 40);
    // Still but for the breath, which lifts the shoulders and the arms.
    assert!(still.iter().all(|far| *far < 0.009), "{still:?}");
    assert!(still[1] < 0.001, "{still:?}");
    for (k, least) in [(2, 0.25), (3, 0.45)] {
        choose(&mut app, k);
        let [_, foot, _] = sway(&mut app, 50);
        assert!(foot > least, "{:?}: {foot}", moves::Move::nth(k));
    }
    // An expression brings its own movement, and nothing of this is saved.
    app.world_mut().resource_mut::<Editor>().expression = 1;
    assert!(app.world().resource::<Editor>().moves().is_none());
    assert!(app.world().resource::<Edits>().0.is_empty());
}

#[test]
fn procedural_studio_hotkeys_work_for_all_residents() {
    let (roster, engine, _control, _village, folk) =
        roster::build_procedural_world(0x1357_2468, roster::DEFAULT_PROCEDURAL_NPCS);
    roster.activate();
    let count = roster.entries.len();
    assert!(count > RESIDENTS.len());

    let mut sexes = BTreeMap::new();
    for (i, entry) in roster.entries.iter().enumerate() {
        let is_male =
            folk.society.get(folk.mind(i)).unwrap().sex == chronicles_mind::soul::Sex::Male;
        sexes.insert(entry.id.clone(), is_male);
    }
    let mut cast = figure::Cast::default();
    cast.profiles =
        profile::build_with_sex(engine.world(), roster.world_seed, &Edits::default(), &sexes);

    let mut app = App::new();
    app.insert_resource(Time::<()>::default())
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(SimulationSession(engine))
        .insert_resource(folk)
        .insert_resource(roster)
        .insert_resource(cast)
        .insert_resource(ResidentSelection(0))
        .insert_resource(Editor::default())
        .insert_resource(Edits::default())
        .insert_resource(viewpoint::View::default())
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            (roster::sync_active, input, viewpoint::look, draw).chain(),
        );
    app.edit_schedule(Update, |s| {
        s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
    });
    app.update();

    let step = |app: &mut App, pressed: &[KeyCode], ms: u64| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        for &k in pressed {
            keys.press(k);
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(ms));
        app.update();
    };

    // Open Studio with F2
    step(&mut app, &[KeyCode::F2], 16);
    assert!(app.world().resource::<Editor>().open);

    // Tab cycles past RESIDENTS.len() (3) without panicking and shows roster name
    for expected in 1..=4 {
        step(&mut app, &[KeyCode::Tab], 16);
        assert_eq!(app.world().resource::<ResidentSelection>().0, expected);
    }
    let title_text = {
        let w = app.world_mut();
        w.query::<(&panel::Element, &Text)>()
            .iter(w)
            .find_map(|(el, text)| matches!(el, panel::Element::Title).then(|| text.0.clone()))
            .unwrap()
    };
    assert!(
        title_text.contains(&roster::name(4)),
        "expected title '{title_text}' to contain procedural name '{}'",
        roster::name(4)
    );

    // U toggles anatomy for an adult procedural NPC
    let adult_idx = (0..count)
        .find(|&i| {
            let s = app.world().resource::<SimulationSession>();
            let f = app.world().resource::<folk::Folk>();
            adult(s, Some(f), i)
        })
        .expect("procedural world should have at least one adult");
    app.world_mut().resource_mut::<ResidentSelection>().0 = adult_idx;
    step(&mut app, &[KeyCode::KeyU], 16);
    assert_eq!(
        app.world().resource::<Editor>().anatomy,
        Some(direct::actor(adult_idx))
    );
    step(&mut app, &[KeyCode::KeyU], 16);
    assert_eq!(app.world().resource::<Editor>().anatomy, None);

    // G from Face tab switches to full-body Walk, and tapping G again toggles it off
    app.world_mut().resource_mut::<Editor>().section(0);
    assert!(!app.world().resource::<Editor>().full);
    step(&mut app, &[KeyCode::KeyG], 16);
    {
        let ed = app.world().resource::<Editor>();
        assert!(ed.full);
        assert_eq!(ed.moves(), Some(Move::Walk));
    }
    step(&mut app, &[KeyCode::KeyG], 16);
    assert_eq!(app.world().resource::<Editor>().moves(), Some(Move::Own));

    // Tapping W triggers a sustained wind gust across subsequent frames
    step(&mut app, &[KeyCode::KeyW], 16);
    assert!(app.world().resource::<Editor>().gust);
    step(&mut app, &[], 200);
    assert!(app.world().resource::<Editor>().gust);

    // Tapping B triggers a sustained blink pulse across subsequent frames
    step(&mut app, &[KeyCode::KeyB], 16);
    step(&mut app, &[], 80);
    assert!(app.world().resource::<viewpoint::View>().blink_closure() > 0.5);

    roster::Roster::classic().activate();
}

#[test]
fn older_faces_keep_their_cut_and_a_design_is_saved() {
    let id = direct::actor(1);
    let mut old = vec![50u8; profile::OUTFIT_COUNT];
    old[6] = profile::cut_slot(12);
    let bytes = serde_json::to_vec(&BTreeMap::from([(id.clone(), old)])).unwrap();
    let mut saved: Edits = serde_json::from_slice(&bytes).unwrap();
    let mut p = profile::generate(preview_engine(true).world(), profile::SEED)[&id];
    assert_eq!(p.style, profile::OWN);
    p.edit(saved.0[&id]);
    assert_eq!(p.style, 12);
    // The first measure that is moved makes it a design that starts there.
    let mut looks = p.sliders;
    looks[profile::WAVE] = 90;
    dressing(&mut looks, &p);
    assert_eq!(profile::style(&looks), profile::OWN);
    assert_eq!(looks[profile::WAVE], 90);
    assert_eq!(looks[profile::TIE], profile::like(12)[11]);
    saved.0.insert(id.clone(), looks);
    let bytes = serde_json::to_vec(&saved).unwrap();
    assert!(saved == serde_json::from_slice::<Edits>(&bytes).unwrap());
    // And a ready cut takes its place again.
    p.edit(looks);
    let mut looks = p.sliders;
    looks[6] = profile::cut_slot(2);
    dressing(&mut looks, &p);
    assert_eq!(profile::style(&looks), 2);
}

#[test]
fn the_newer_measures_start_neutral_and_older_faces_keep_theirs() {
    let id = direct::actor(1);
    let world = preview_engine(true);
    let born = profile::generate(world.world(), profile::SEED)[&id];
    let old = born.sliders[..profile::TONE_COUNT].to_vec();
    let bytes = serde_json::to_vec(&BTreeMap::from([(id.clone(), old)])).unwrap();
    let saved: Edits = serde_json::from_slice(&bytes).unwrap();
    let kept = saved.0[&id];
    assert_eq!(
        kept[profile::TONE_COUNT..],
        profile::neutral()[profile::TONE_COUNT..]
    );
    let mut p = born;
    p.edit(kept);
    assert!(
        profile::Dye::ALL
            .into_iter()
            .all(|dye| p.dyed(dye).is_none())
    );
    // Every ready cut is told by its place on the slider, the new ones too.
    for (style, name) in profile::CUTS.iter().enumerate() {
        let mut looks = p.sliders;
        looks[profile::MADE] = 50;
        looks[6] = profile::cut_slot(style);
        assert_eq!(profile::style(&looks) as usize, style, "{name}");
    }
}

#[test]
fn a_page_of_the_face_can_be_drawn_by_chance() {
    let mut app = direct_app();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    keys(&mut app, &[KeyCode::F2], 16);
    turn_to(&mut app, "Nose");
    let page = app.world().resource::<Editor>().section;
    let who = app.world().resource::<ResidentSelection>().0;
    let id = direct::actor(who);
    let before = app.world().resource::<figure::Cast>().profiles[&id].sliders;
    keys(&mut app, &[KeyCode::KeyT], 16);
    let after = app.world().resource::<Edits>().0[&id];
    let moved: Vec<_> = (0..COUNT).filter(|&i| before[i] != after[i]).collect();
    assert!(moved.len() > 5);
    assert!(moved.iter().all(|i| panel::SECTIONS[page].1.contains(i)));
}

#[test]
fn residents_do_not_share_their_hair() {
    let world = preview_engine(true);
    let all = profile::generate(world.world(), profile::SEED);
    let mut hair: Vec<_> = all
        .values()
        .map(|p| p.sliders[profile::DESIGN].to_vec())
        .collect();
    let count = hair.len();
    hair.sort();
    hair.dedup();
    assert_eq!(hair.len(), count);
    assert!(all.values().all(|p| p.style == profile::OWN));
}
