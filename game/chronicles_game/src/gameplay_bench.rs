//! Optional real-time walking benchmark. No manual Bevy clock or screenshots.
use super::*;
use std::time::Instant;
pub(crate) mod stages;

#[derive(Resource, Default)]
struct Run {
    start: Option<Instant>,
    last: Option<Instant>,
    position: Vec2,
    distance: f32,
    samples: Vec<f64>,
    streaming: Vec<f64>,
    shoulder: bool,
    warmup: usize,
    backlog: usize,
    repeat: bool,
}

#[derive(Resource)]
struct Course {
    straight: bool,
    shoulder_only: bool,
    flight: bool,
    atlas: bool,
}

#[derive(Resource)]
pub(super) struct ReadOnly;

pub fn install(app: &mut App) {
    if std::env::args().any(|arg| arg == "--profile-saved") {
        app.insert_resource(ReadOnly)
            .add_systems(Startup, save::profile_saved);
    }
    let atlas = std::env::args().any(|a| a == "--profile-atlas");
    if atlas {
        app.add_systems(
            PreUpdate,
            pick_city
                .after(bevy::ui::UiSystem::Focus)
                .before(planet::atlas::survey::show),
        );
    }
    app.insert_resource(Course {
        straight: std::env::args().any(|a| a == "--long-walk"),
        shoulder_only: std::env::args().any(|a| a == "--shoulder-only"),
        flight: atlas || std::env::args().any(|a| a == "--profile-flight"),
        atlas,
    })
    .init_resource::<Run>()
    .add_systems(
        PreUpdate,
        drive
            .after(bevy::input::InputSystem)
            .before(bevy::ui::UiSystem::Focus),
    )
    .add_systems(Last, measure);
    let mut args = std::env::args();
    if args.any(|a| a == "--without") {
        let parts = args.next().unwrap_or_default();
        app.insert_resource(Without(parts.split(',').map(str::to_owned).collect()))
            .add_systems(
                PostUpdate,
                leave_out.before(bevy::render::view::VisibilitySystems::VisibilityPropagate),
            );
    }
}

/// Parts of the picture that are not drawn, to learn what each of them costs:
/// `--without Canopy,Wood,shadows,grass,mirror` (names of entities, or groups).
#[derive(Resource)]
struct Without(Vec<String>);

#[allow(clippy::type_complexity)]
fn leave_out(
    without: Res<Without>,
    mut named: Query<(&Name, &mut Visibility), bevy::prelude::Without<landscape::GrassInstance>>,
    mut grass: Query<&mut Visibility, With<landscape::GrassInstance>>,
    mut suns: Query<&mut DirectionalLight>,
    mut mirror: Query<&mut Camera, With<water_view::mirror::Mirror>>,
    main: Query<Entity, water_view::mirror::MainCamera>,
    mut commands: Commands,
) {
    let lacks = |part: &str| without.0.iter().any(|p| p == part);
    for (name, mut seen) in &mut named {
        if without
            .0
            .iter()
            .any(|p| name.as_str().starts_with(p.as_str()))
        {
            seen.set_if_neq(Visibility::Hidden);
        }
    }
    if lacks("grass") {
        for mut seen in &mut grass {
            seen.set_if_neq(Visibility::Hidden);
        }
    }
    if lacks("shadows") {
        for mut sun in &mut suns {
            sun.shadows_enabled = false;
        }
    }
    for eye in &main {
        if lacks("fog") {
            commands.entity(eye).remove::<bevy::pbr::VolumetricFog>();
        }
        if lacks("occlusion") {
            commands
                .entity(eye)
                .remove::<bevy::render::experimental::occlusion_culling::OcclusionCulling>();
        }
        if lacks("fxaa") {
            commands
                .entity(eye)
                .remove::<bevy::core_pipeline::fxaa::Fxaa>();
        }
    }
    if lacks("mirror") {
        for mut camera in &mut mirror {
            camera.is_active = false;
        }
    }
}

// Exercise the normal UI projection and city lookup without moving the
// operating system pointer. The timer starts after the jump, as on foot.
fn pick_city(
    mut map: Query<
        (&mut bevy::ui::RelativeCursorPosition, &mut Interaction),
        With<planet::atlas::survey::Map>,
    >,
    mut picked: Local<bool>,
) {
    if *picked {
        return;
    }
    let Ok((mut pointer, mut click)) = map.single_mut() else {
        return;
    };
    let region = terrain::land();
    let plates = planet::continents::current(region)
        .plates
        .expect("a procedural world");
    let city = plates
        .cities()
        .iter()
        .max_by_key(|c| c.at.x.abs())
        .expect("a city");
    pointer.normalized_visible_node_rect = Rect::from_corners(Vec2::ZERO, Vec2::ONE);
    pointer.normalized = Some(planet::atlas::spot(region, city.at).into());
    *click = Interaction::Pressed;
    *picked = true;
    println!("atlas chose {} at {:?}", city.name, city.at);
}

fn drive(
    run: Res<Run>,
    route: Res<Course>,
    view: Res<viewpoint::View>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    // Walk continuously through new terrain instead of circling the spawn.
    let phase = if route.straight {
        0.
    } else {
        run.start.map_or(0., |start| start.elapsed().as_secs_f32())
    };
    let course = [KeyCode::KeyD, KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS];
    for (i, key) in course.into_iter().enumerate() {
        if run.start.is_some() && (phase / 1.5) as usize % 4 == i {
            keys.press(key);
        } else {
            keys.release(key);
        }
    }
    if route.flight {
        if route.atlas && run.warmup == 3 && !run.shoulder && !view.chart {
            keys.press(KeyCode::KeyM);
        }
        if view.flight_eye().is_none() && run.warmup > 0 {
            keys.press(KeyCode::ControlLeft);
            keys.press(KeyCode::F10);
        } else {
            keys.release(KeyCode::ControlLeft);
            keys.release(KeyCode::F10);
        }
        if run.shoulder {
            keys.press(KeyCode::ShiftLeft);
        }
    } else if run.shoulder || route.shoulder_only {
        keys.press(KeyCode::KeyT);
    }
}

#[allow(clippy::too_many_arguments)] // Bevy timing, view and diagnostics resources
fn measure(
    mut run: ResMut<Run>,
    route: Res<Course>,
    rig: Res<CameraRig>,
    view: Res<viewpoint::View>,
    control: Res<direct::Control>,
    chunks: Res<landscape::Chunks>,
    windows: Query<&Window>,
    settings: Res<settings::Settings>,
    passes: Res<bevy::diagnostic::DiagnosticsStore>,
    mut exit: EventWriter<AppExit>,
) {
    let now = Instant::now();
    let pos = view.flight_eye().unwrap_or(rig.target).xz();
    if route.atlas && !run.shoulder && run.warmup == 3 {
        assert!(
            view.flight_eye().is_some(),
            "keep the game window focused during the atlas test"
        );
        if view.chart {
            return;
        }
        let land = viewpoint::View::render_land(Some(&view), &control);
        let at = land.global(pos.x.round() as i32, pos.y.round() as i32);
        let city = country::soon(at).expect("destination is loaded");
        assert_eq!(at, city.middle);
        println!(
            "atlas arrived at {at:?}, player origin {:?}, camera origin {:?}",
            control.origin, land.origin
        );
    }
    if run.start.is_none() {
        if run.warmup == 0 && route.shoulder_only {
            run.shoulder = true;
        }
        run.warmup += 1;
        if run.warmup >= 60 {
            run.start = Some(now);
            run.last = Some(now);
            run.position = pos;
        }
        return;
    }
    let elapsed = now
        .duration_since(run.last.replace(now).unwrap())
        .as_secs_f64();
    run.samples.push(elapsed);
    run.backlog += chunks.pending;
    if chunks.pending > 0 {
        run.streaming.push(elapsed);
    }
    let step = pos.distance(run.position);
    run.distance += step;
    run.position = pos;
    let duration = if route.straight { 60. } else { 12. };
    if now.duration_since(run.start.unwrap()).as_secs_f64() < duration {
        return;
    }
    let seconds = run.samples.iter().sum::<f64>();
    run.samples.sort_unstable_by(f64::total_cmp);
    let n = run.samples.len();
    let size = windows
        .single()
        .map(|w| w.resolution.physical_size())
        .unwrap_or_default();
    println!(
        "gameplay view={} size={size:?} quality={:?} frames={n} seconds={seconds:.2} distance_m={:.1} avg_fps={:.2} p50_ms={:.2} p95_ms={:.2} p99_ms={:.2}",
        match (route.flight, run.shoulder) {
            (true, _) if view.flight_eye().is_none() => "flight-inactive",
            (true, true) => "flight-boost",
            (true, false) => "flight",
            (false, true) => "shoulder",
            (false, false) => "iso",
        },
        settings.lod_quality,
        run.distance,
        n as f64 / seconds,
        run.samples[n / 2] * 1000.,
        run.samples[n * 95 / 100] * 1000.,
        run.samples[n * 99 / 100] * 1000.
    );
    println!(
        "detail={} loaded={} pending_now={} pending_mean={:.1}",
        settings.world_detail,
        chunks.live.len(),
        chunks.pending,
        run.backlog as f64 / n as f64
    );
    run.streaming.sort_unstable_by(f64::total_cmp);
    let motion = if route.flight { "fly" } else { "walk" };
    for (phase, frames) in [(motion, &run.samples), ("streaming", &run.streaming)] {
        let n = frames.len();
        if n == 0 {
            continue;
        }
        let met = frames.partition_point(|&t| t <= 1. / 60.);
        println!(
            "timing phase={phase} n={n} within_16_67_ms={:.1}% p95_ms={:.2} worst_ms={:.2}",
            100. * met as f64 / n as f64,
            frames[n * 95 / 100] * 1000.,
            frames[n - 1] * 1000.
        );
    }
    stages::report();
    // What the graphics card spends on each pass, with `--passes`.
    for pass in passes.iter() {
        let path = pass.path().as_str();
        if path.starts_with("render/") && !path.ends_with("cpu") {
            println!("pass {path} {:.3}", pass.average().unwrap_or_default());
        }
    }
    if run.shoulder && !run.repeat && std::env::args().any(|a| a == "--repeat-walk") {
        *run = Run {
            shoulder: true,
            repeat: true,
            ..default()
        };
        println!("Repeating shoulder route with resident terrain");
    } else if run.shoulder {
        exit.write(AppExit::Success);
    } else {
        *run = Run {
            shoulder: true,
            ..default()
        };
    }
}
