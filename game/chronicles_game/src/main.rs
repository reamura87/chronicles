use bevy::prelude::*;
use chronicles_core::Character;
use chronicles_ids::CharacterId;
use chronicles_sim::{SimulationCommand, SimulationEngine};
use chronicles_time::GameDate;

#[derive(Resource)]
struct SimulationSession(SimulationEngine);

#[derive(Resource, Default)]
struct TickAccumulator(f32);

#[derive(Component)]
struct SimulationHud;

fn main() {
    let start_date = GameDate::new(2026, 1, 1).expect("valid start date");
    let mut simulation = SimulationEngine::new(start_date, 0xC17A_A001, 4);
    simulation
        .execute(SimulationCommand::AddCharacter(Character {
            id: CharacterId::from("chr_preview_001"),
            name: "Aru".to_owned(),
            birth_date: start_date,
            home_village: None,
        }))
        .expect("preview character should be valid");

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(SimulationSession(simulation))
        .init_resource::<TickAccumulator>()
        .add_systems(Startup, setup_scene)
        .add_systems(
            Update,
            (toggle_pause, advance_simulation, refresh_hud).chain(),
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
        Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ,
            -0.8,
            -0.5,
            0.0,
        )),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(24.0, 24.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.20, 0.34, 0.19))),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.8, 1.7, 0.8))),
        MeshMaterial3d(materials.add(Color::srgb(0.62, 0.43, 0.29))),
        Transform::from_xyz(0.0, 0.85, 0.0),
    ));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Px(16.0),
                padding: UiRect::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.035, 0.045, 0.04, 0.88)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("THE CHRONICLES  |  SIMULATION PREVIEW"),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(0.88, 0.91, 0.84)),
                SimulationHud,
            ));
        });
}

fn toggle_pause(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<SimulationSession>,
) {
    if keyboard.just_pressed(KeyCode::Space) {
        let command = if session.0.is_paused() {
            SimulationCommand::Resume
        } else {
            SimulationCommand::Pause
        };
        let _ = session.0.execute(command);
    }
}

fn advance_simulation(
    time: Res<Time>,
    mut accumulator: ResMut<TickAccumulator>,
    mut session: ResMut<SimulationSession>,
) {
    if session.0.is_paused() {
        return;
    }

    accumulator.0 += time.delta_secs();
    while accumulator.0 >= 0.5 {
        accumulator.0 -= 0.5;
        session.0.advance();
    }
}

fn refresh_hud(
    session: Res<SimulationSession>,
    mut hud: Query<&mut Text, With<SimulationHud>>,
) {
    let Ok(mut text) = hud.single_mut() else {
        return;
    };

    let date = session.0.date();
    let character_id = CharacterId::from("chr_preview_001");
    let needs = session
        .0
        .world()
        .biological_needs(&character_id)
        .expect("preview character needs are initialized");

    text.0 = format!(
        "THE CHRONICLES  |  SIMULATION PREVIEW\nDate: {:04}-{:02}-{:02}   Tick: {}\nStatus: {}   (Space: pause/resume)\n\nAru  |  Food: {}   Water: {}   Sleep: {}",
        date.year,
        date.month,
        date.day,
        session.0.tick(),
        if session.0.is_paused() { "PAUSED" } else { "RUNNING" },
        needs.food,
        needs.water,
        needs.sleep,
    );
}
