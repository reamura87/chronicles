mod vision;

use vision::{PreviewVision, scene_units};
use chronicles_sim::perception::GroundPoint;
use bevy::prelude::*;
use chronicles_core::Character;
use chronicles_ids::CharacterId;
use chronicles_sim::{SimulationCommand, SimulationEngine};
use chronicles_time::GameDate;

const TICK_SECONDS: f32 = 0.5;

struct ResidentPreview {
    id: &'static str,
    name: &'static str,
    birth_year: i64,
    position: GroundPoint,
    color: [f32; 3],
}

const RESIDENTS: [ResidentPreview; 3] = [
    ResidentPreview {
        id: "chr_preview_001",
        name: "Aru",
        birth_year: 1998,
        position: GroundPoint { x: 0, z: 0 },
        color: [0.72, 0.48, 0.30],
    },
    ResidentPreview {
        id: "chr_preview_002",
        name: "Sena",
        birth_year: 2001,
        position: GroundPoint { x: 20, z: 8 },
        color: [0.35, 0.55, 0.78],
    },
    ResidentPreview {
        id: "chr_preview_003",
        name: "Luma",
        birth_year: 1996,
        position: GroundPoint { x: -20, z: 8 },
        color: [0.72, 0.62, 0.36],
    },
];

#[derive(Resource)]
struct SimulationSession(SimulationEngine);

#[derive(Resource, Default)]
struct TickAccumulator(f32);

#[derive(Resource, Default)]
struct SimulationSpeed(u8);

#[derive(Resource, Default)]
struct ResidentSelection(usize);

#[derive(Resource)]
struct CameraRig {
    target: Vec3,
    distance: f32,
}

#[derive(Component)]
struct SimulationHud;

fn preview_engine() -> SimulationEngine {
    let start_date = GameDate::new(2026, 1, 1).expect("valid start date");
    let mut simulation = SimulationEngine::new(start_date, 0xC17A_A001, 4);

    for resident in RESIDENTS {
        simulation
            .execute(SimulationCommand::AddCharacter(Character {
                id: CharacterId::from(resident.id),
                name: resident.name.to_owned(),
                birth_date: GameDate::new(resident.birth_year, 1, 1)
                    .expect("valid birth date"),
                home_village: None,
            }))
            .expect("preview resident should be valid");
    }

    simulation
}

fn main() {
    let simulation = preview_engine();
    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(SimulationSession(simulation))
        .init_resource::<TickAccumulator>()
        .init_resource::<SimulationSpeed>()
        .init_resource::<ResidentSelection>()
        .insert_resource(CameraRig {
            target: Vec3::new(0.0, 0.0, 0.0),
            distance: 13.0,
        })
        .init_resource::<PreviewVision>()
        .add_systems(Startup, (setup_scene, vision::spawn_screen))
        .add_systems(
            Update,
            (
                toggle_pause,
                change_speed,
                select_resident,
                control_camera,
                advance_simulation,
                vision::update_vision,
                refresh_hud,
            )
                .chain(),
        )
        .run();
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(7.0, 7.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, -0.5, 0.0)),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(24.0, 24.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.20, 0.34, 0.19))),
    ));

    // A simple settlement landmark gives the preview a readable spatial anchor.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.2, 1.8, 1.2))),
        MeshMaterial3d(materials.add(Color::srgb(0.48, 0.34, 0.24))),
        Transform::from_xyz(0.0, 0.9, -3.0),
    ));

    let resident_mesh = meshes.add(Capsule3d::new(0.32, 0.48));
    for resident in RESIDENTS {
        commands.spawn((
            Mesh3d(resident_mesh.clone()),
            MeshMaterial3d(materials.add(Color::srgb(
                resident.color[0],
                resident.color[1],
                resident.color[2],
            ))),
            Transform::from_xyz(
                scene_units(resident.position.x),
                0.82,
                scene_units(resident.position.z),
            ),
        ));
        commands.spawn((
            Text2d::new(resident.name),
            TextFont {
                font_size: 24.0,
                ..default()
            },
            TextColor(Color::srgb(0.96, 0.94, 0.82)),
            Transform::from_xyz(scene_units(resident.position.x), 1.75, scene_units(resident.position.z)),
        ));
    }

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Px(16.0),
                padding: UiRect::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.035, 0.045, 0.04, 0.90)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("THE CHRONICLES  |  SIMULATION PREVIEW"),
                TextFont {
                    font_size: 17.0,
                    ..default()
                },
                TextColor(Color::srgb(0.88, 0.91, 0.84)),
                SimulationHud,
            ));
        });
}

fn toggle_pause(keyboard: Res<ButtonInput<KeyCode>>, mut session: ResMut<SimulationSession>) {
    if keyboard.just_pressed(KeyCode::Space) {
        let command = if session.0.is_paused() {
            SimulationCommand::Resume
        } else {
            SimulationCommand::Pause
        };
        let _ = session.0.execute(command);
    }
}

fn change_speed(keyboard: Res<ButtonInput<KeyCode>>, mut speed: ResMut<SimulationSpeed>) {
    if keyboard.just_pressed(KeyCode::Digit1) {
        speed.0 = 1;
    } else if keyboard.just_pressed(KeyCode::Digit2) {
        speed.0 = 2;
    } else if keyboard.just_pressed(KeyCode::Digit4) {
        speed.0 = 4;
    }
}

fn select_resident(keyboard: Res<ButtonInput<KeyCode>>, mut selection: ResMut<ResidentSelection>) {
    if keyboard.just_pressed(KeyCode::Tab) {
        selection.0 = (selection.0 + 1) % RESIDENTS.len();
    }
}

fn control_camera(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut rig: ResMut<CameraRig>,
    mut camera: Query<&mut Transform, With<Camera3d>>,
) {
    let mut movement = Vec3::ZERO;
    if keyboard.pressed(KeyCode::ArrowLeft) || keyboard.pressed(KeyCode::KeyA) {
        movement.x -= 1.0;
    }
    if keyboard.pressed(KeyCode::ArrowRight) || keyboard.pressed(KeyCode::KeyD) {
        movement.x += 1.0;
    }
    if keyboard.pressed(KeyCode::ArrowUp) || keyboard.pressed(KeyCode::KeyW) {
        movement.z -= 1.0;
    }
    if keyboard.pressed(KeyCode::ArrowDown) || keyboard.pressed(KeyCode::KeyS) {
        movement.z += 1.0;
    }

    rig.target += movement.normalize_or_zero() * time.delta_secs() * 7.0;
    if keyboard.pressed(KeyCode::KeyQ) {
        rig.distance = (rig.distance - time.delta_secs() * 8.0).clamp(5.0, 28.0);
    }
    if keyboard.pressed(KeyCode::KeyE) {
        rig.distance = (rig.distance + time.delta_secs() * 8.0).clamp(5.0, 28.0);
    }

    if let Ok(mut transform) = camera.single_mut() {
        let offset = Vec3::new(0.54, 0.54, 0.77) * rig.distance;
        transform.translation = rig.target + offset;
        transform.look_at(rig.target, Vec3::Y);
    }
}

fn advance_simulation(
    time: Res<Time>,
    mut accumulator: ResMut<TickAccumulator>,
    speed: Res<SimulationSpeed>,
    mut session: ResMut<SimulationSession>,
) {
    if session.0.is_paused() {
        return;
    }

    accumulator.0 += time.delta_secs() * f32::from(speed.0.max(1));
    while accumulator.0 >= TICK_SECONDS {
        accumulator.0 -= TICK_SECONDS;
        session.0.advance();
    }
}

fn refresh_hud(
    vision: Res<PreviewVision>,
    session: Res<SimulationSession>,
    speed: Res<SimulationSpeed>,
    selection: Res<ResidentSelection>,
    mut hud: Query<&mut Text, With<SimulationHud>>,
) {
    let Ok(mut text) = hud.single_mut() else {
        return;
    };

    let date = session.0.date();
    let residents: Vec<_> = session.0.world().characters.values().collect();
    let selected = residents.get(selection.0.min(residents.len().saturating_sub(1)));

    let mut roster = String::new();
    for (index, resident) in residents.iter().enumerate() {
        let marker = if index == selection.0 { ">" } else { " " };
        let age = resident
            .age_at(date)
            .map_or_else(|| "unborn".to_owned(), |age| age.to_string());
        let _ = std::fmt::Write::write_fmt(
            &mut roster,
            format_args!("{marker} {}  |  age {age}\n", resident.name),
        );
    }

    let details = selected.map_or_else(
        || "No resident selected".to_owned(),
        |resident| {
            let life = session.0.world().character_life(&resident.id).ok();
            let needs = session.0.world().biological_needs(&resident.id).ok();
            match (life, needs) {
                (Some(life), Some(needs)) => format!(
                    "SELECTED: {}\nID: {}\nAge: {}  |  Health: {}  |  Alive: {}\nFood: {}   Water: {}   Sleep: {}",
                    resident.name,
                    resident.id.0,
                    resident.age_at(date).map_or_else(|| "—".to_owned(), |age| age.to_string()),
                    life.health,
                    life.is_alive(),
                    needs.food,
                    needs.water,
                    needs.sleep,
                ),
                _ => format!("SELECTED: {}\nNo current life/needs record", resident.name),
            }
        },
    );

    let sight = selected.map_or_else(String::new, |resident| vision.details(&session.0, &resident.id));
    text.0 = format!(
        "THE CHRONICLES  |  SIMULATION PREVIEW\nDate: {:04}-{:02}-{:02}   Tick: {}\nStatus: {}   Speed: {}x\n\nRESIDENTS  (Tab: next)\n{}\n{}\n\n{sight}\n\nCONTROLS\nV: range   F: focus   B: barrier\nSpace: pause/resume   1/2/4: speed\nWASD / Arrows: move camera   Q/E: zoom",
        date.year,
        date.month,
        date.day,
        session.0.tick(),
        if session.0.is_paused() {
            "PAUSED"
        } else {
            "RUNNING"
        },
        speed.0.max(1),
        roster,
        details,
    );
}
