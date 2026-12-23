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
    keys(&mut app, &[KeyCode::F2], 0);
    let initial = camera(&mut app);
    // All residents share one material for their hair, one for their eyes and
    // the same three textures, even at the highest magnification. The skin of
    // each is their own, for the colour and the tears that only they have.
    assert_eq!(
        app.world().resource::<Assets<portrait::Portrait>>().len(),
        2 + RESIDENTS.len()
    );
    assert_eq!(app.world().resource::<Assets<Image>>().len(), 3);
    keys(&mut app, &[KeyCode::ControlLeft], 0);
    let close = camera(&mut app);
    assert!(initial.translation.distance(close.translation) > 0.15);
    keys(&mut app, &[], 0);
    assert!(initial.translation.distance(camera(&mut app).translation) < 0.0001);
    assert!(app.world().resource::<Edits>().0.is_empty());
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

#[test]
fn legacy_save_keeps_all_five_styles_and_neutral_proportions() {
    for n in 0..5 {
        let mut old = [22u8; profile::LEGACY_COUNT];
        old[6] = n * 25;
        let payload = serde_json::to_vec(&BTreeMap::from([(direct::actor(0), old)])).unwrap();
        let edits: Edits = serde_json::from_slice(&payload).unwrap();
        let v = edits.0[&direct::actor(0)];
        assert_eq!(profile::choice(v[6], profile::CUTS.len()), n as usize);
        assert_eq!(
            &v[profile::LEGACY_COUNT..],
            &[50; COUNT - profile::LEGACY_COUNT]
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
    assert!(v[profile::BODY_COUNT..].iter().all(|&x| x == 50));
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
    assert_eq!(&v[profile::LIP_SHAPE..], &[50; 6]);
    let count = choice_count(profile::LIP_SHAPE).unwrap();
    assert_eq!(
        profile::LIP_SHAPES[profile::choice(v[profile::LIP_SHAPE], count)],
        "Natural"
    );
    v[profile::LIP_SHAPE..].copy_from_slice(&[profile::slot(2, count), 70, 22, 95, 30, 82]);
    let bytes = serde_json::to_vec(&saved).unwrap();
    assert!(saved == serde_json::from_slice::<Edits>(&bytes).unwrap());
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
    assert_eq!(ids, (0..COUNT + life::ROWS).collect::<Vec<_>>());
    for n in [
        profile::SKINS.len(),
        profile::CUTS.len(),
        profile::EYES.len(),
        profile::LIP_SHAPES.len(),
        profile::BROWS.len(),
        profile::IRIS_STOPS,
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
    win.set_cursor_position(Some(panel::ORIGIN + Vec2::new(70., 135.)));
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
    assert_eq!(original.len(), 6, "the skin and the belt of three people");
    keys(&mut app, &[KeyCode::PageDown], 16);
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
    assert_eq!(data(&app)[profile::CHEST], 19);
    keys(&mut app, &[KeyCode::ArrowRight], 16);
    assert_eq!(data(&app)[profile::CHEST], 21);
    keys(&mut app, &[KeyCode::PageDown], 16);
    let old = data(&app)[6];
    keys(&mut app, &[KeyCode::ArrowRight], 16);
    assert_ne!(data(&app)[6], old);
    assert_eq!(original, rigs(&mut app));
}
