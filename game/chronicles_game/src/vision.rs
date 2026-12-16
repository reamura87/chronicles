//! Small interactive fixture for the three residents in the preview.
//! All dimensions below are scene settings, not NPC tuning defaults.

use bevy::prelude::*;
use chronicles_ids::CharacterId;
use chronicles_sim::{
    SimulationCommand, SimulationEngine, SimulationError,
    perception::{GroundPoint, SightBarrier, SightStatus, VisualPolicy, VisualScene},
};

use super::{RESIDENTS, SimulationSession};

const SCREEN: SightBarrier = SightBarrier {
    start: GroundPoint { x: 10, z: -10 },
    end: GroundPoint { x: 10, z: 20 },
};

pub fn scene_units(value: i32) -> f32 {
    value as f32 / 10.0
}

#[derive(Component)]
pub struct Screen;

#[derive(Resource, Default)]
pub struct PreviewVision {
    wide: bool,
    focused: bool,
    screened: bool,
    sampled: bool,
    error: Option<String>,
}

impl PreviewVision {
    fn policy(&self) -> VisualPolicy {
        VisualPolicy {
            radius: if self.wide { 40 } else { 25 },
            attention: if self.focused { 1 } else { RESIDENTS.len() - 1 },
        }
    }

    fn scene(&self) -> VisualScene {
        VisualScene {
            positions: RESIDENTS.iter()
                .map(|resident| (CharacterId::from(resident.id), resident.position))
                .collect(),
            barriers: if self.screened { vec![SCREEN] } else { Vec::new() },
        }
    }

    fn sample(&self, engine: &mut SimulationEngine) -> Result<(), SimulationError> {
        let scene = self.scene();
        let date = engine.date();
        let sample = format!("preview-{}-{}-{}", date.year, date.month, date.day);
        for observer in scene.positions.keys() {
            engine.execute(SimulationCommand::ScanVision {
                observer: observer.clone(),
                scene: scene.clone(),
                policy: self.policy(),
                sample: sample.clone(),
            })?;
        }
        Ok(())
    }

    pub fn details(&self, engine: &SimulationEngine, observer: &CharacterId) -> String {
        if let Some(message) = &self.error {
            return format!("Vision unavailable: {message}");
        }
        let policy = self.policy();
        let world = engine.world();
        let Ok(results) = self.scene().inspect(world, observer, policy) else {
            return "Vision unavailable".to_owned();
        };
        let count = world.observations.get(observer).map_or(0, |records| records.len());
        let mut lines = vec![format!(
            "VISION  |  range {:.1}  |  attention {}  |  records {}{}",
            scene_units(policy.radius as i32),
            policy.attention,
            count,
            if self.sampled { "" } else { " (pending)" },
        )];
        for item in results {
            let name = &world.characters[&item.subject].name;
            let status = match item.status {
                SightStatus::Seen => "in view",
                SightStatus::OutsideRange => "too far",
                SightStatus::Occluded => "blocked",
                SightStatus::OutsideAttention => "unattended",
                SightStatus::Inactive => "inactive",
            };
            let distance = (item.distance_squared as f64).sqrt() / 10.0;
            lines.push(format!("{name}  |  {distance:.2}  |  {status}"));
        }
        lines.join("\n")
    }
}

pub fn spawn_screen(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let z0 = scene_units(SCREEN.start.z);
    let z1 = scene_units(SCREEN.end.z);
    commands.spawn((
        Screen,
        Mesh3d(meshes.add(Cuboid::new(0.08, 1.6, z1 - z0))),
        MeshMaterial3d(materials.add(Color::srgb(0.53, 0.36, 0.19))),
        Transform::from_xyz(scene_units(SCREEN.start.x), 0.8, (z0 + z1) / 2.0),
        Visibility::Hidden,
    ));
}

pub fn update_vision(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut vision: ResMut<PreviewVision>,
    mut session: ResMut<SimulationSession>,
    mut screen: Query<&mut Visibility, With<Screen>>,
) {
    if keyboard.just_pressed(KeyCode::KeyV) {
        vision.wide = !vision.wide;
        vision.sampled = false;
    }
    if keyboard.just_pressed(KeyCode::KeyF) {
        vision.focused = !vision.focused;
        vision.sampled = false;
    }
    if keyboard.just_pressed(KeyCode::KeyB) {
        vision.screened = !vision.screened;
        vision.sampled = false;
        for mut visibility in &mut screen {
            *visibility = if vision.screened { Visibility::Visible } else { Visibility::Hidden };
        }
    }
    if !vision.sampled && !session.0.is_paused() {
        vision.error = vision.sample(&mut session.0).err().map(|err| err.to_string());
        vision.sampled = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_settings_change_visibility_without_erasing_history() {
        let mut engine = crate::preview_engine();
        let mut vision = PreviewVision::default();
        let aru = CharacterId::from(RESIDENTS[0].id);
        let sena = CharacterId::from(RESIDENTS[1].id);
        vision.sample(&mut engine).unwrap();
        assert_eq!(engine.world().observations_of(&aru).unwrap().len(), 2);
        assert_eq!(engine.world().observations_of(&sena).unwrap().len(), 1);
        assert!(vision.details(&engine, &sena).contains("Luma  |  4.00  |  too far"));
        vision.wide = true;
        vision.sample(&mut engine).unwrap();
        assert_eq!(engine.world().observations_of(&sena).unwrap().len(), 2);
        vision.focused = true;
        assert!(vision.details(&engine, &aru).contains("unattended"));
        vision.screened = true;
        vision.sample(&mut engine).unwrap();
        let details = vision.details(&engine, &aru);
        assert!(details.contains("Sena  |  2.15  |  blocked"));
        assert!(details.contains("Luma  |  2.15  |  in view"));
        assert_eq!(engine.world().observations_of(&aru).unwrap().len(), 2);
        assert!(engine.world().beliefs.is_empty());
    }
}
