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
}

pub fn install(app: &mut App) {
    app.insert_resource(Course {
        straight: std::env::args().any(|a| a == "--long-walk"),
        shoulder_only: std::env::args().any(|a| a == "--shoulder-only"),
    }).init_resource::<Run>()
        .add_systems(PreUpdate, drive.after(bevy::input::InputSystem))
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

fn drive(run: Res<Run>, route: Res<Course>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    // Walk continuously through new terrain instead of circling the spawn.
    let phase = if route.straight { 0. } else {run.start.map_or(0., |start| start.elapsed().as_secs_f32())};
    let course = [KeyCode::KeyD, KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS];
    for (i, key) in course.into_iter().enumerate() {
        if run.start.is_some() && (phase / 1.5) as usize % 4 == i {
            keys.press(key);
        } else {
            keys.release(key);
        }
    }
    if run.shoulder || route.shoulder_only {
        keys.press(KeyCode::KeyT);
    }
}

#[allow(clippy::too_many_arguments)] // Bevy timing, view and diagnostics resources
fn measure(
    mut run: ResMut<Run>,
    route: Res<Course>,
    rig: Res<CameraRig>,
    chunks: Res<landscape::Chunks>,
    windows: Query<&Window>,
    settings: Res<settings::Settings>,
    passes: Res<bevy::diagnostic::DiagnosticsStore>,
    mut exit: EventWriter<AppExit>,
) {
    let now = Instant::now();
    let pos = rig.target.xz();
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
        if run.shoulder { "shoulder" } else { "iso" },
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
    for (phase, frames) in [("walk", &run.samples), ("streaming", &run.streaming)] {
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
