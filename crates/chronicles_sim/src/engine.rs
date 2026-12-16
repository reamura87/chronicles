use std::collections::VecDeque;

use chronicles_core::{WorldError, WorldState};
use chronicles_time::{DeterministicRng, GameDate, SimulationClock};
use thiserror::Error;

use crate::{command::SimulationCommand, event::WorldEvent};

#[derive(Debug, Error, PartialEq)]
pub enum SimulationError {
    #[error(transparent)]
    World(#[from] WorldError),
}

#[derive(Debug)]
pub struct SimulationEngine {
    world: WorldState,
    clock: SimulationClock,
    rng: DeterministicRng,
    events: VecDeque<WorldEvent>,
}

impl SimulationEngine {
    pub fn new(start_date: GameDate, seed: u64, ticks_per_day: u32) -> Self {
        let world = WorldState {
            date: Some(start_date),
            ..WorldState::default()
        };

        Self {
            world,
            clock: SimulationClock::new(ticks_per_day),
            rng: DeterministicRng::new(seed),
            events: VecDeque::new(),
        }
    }

    pub fn date(&self) -> GameDate {
        self.world.date.expect("simulation world always has a date")
    }

    pub fn world(&self) -> &WorldState {
        &self.world
    }

    pub fn tick(&self) -> u64 {
        self.clock.tick()
    }

    pub fn is_paused(&self) -> bool {
        self.clock.paused()
    }

    pub fn rng(&mut self) -> &mut DeterministicRng {
        &mut self.rng
    }

    pub fn execute(&mut self, command: SimulationCommand) -> Result<(), SimulationError> {
        match command {
            SimulationCommand::Pause => {
                if !self.clock.paused() {
                    self.clock.set_paused(true);
                    self.events.push_back(WorldEvent::SimulationPaused);
                }
            }
            SimulationCommand::Resume => {
                if self.clock.paused() {
                    self.clock.set_paused(false);
                    self.events.push_back(WorldEvent::SimulationResumed);
                }
            }
            SimulationCommand::AddCharacter(character) => {
                let id = character.id.clone();
                self.world.add_character(character)?;
                self.events.push_back(WorldEvent::CharacterAdded { character: id });
            }
            SimulationCommand::BirthCharacter(character) => {
                let id = character.id.clone();
                let date = self.date();
                self.world.birth_character(character)?;
                self.events.push_back(WorldEvent::CharacterBorn { character: id, date });
            }
            SimulationCommand::SetCharacterHealth { character, health } => {
                self.world.set_character_health(&character, health)?;
                self.events.push_back(WorldEvent::CharacterHealthChanged { character, health });
            }
            SimulationCommand::KillCharacter(id) => {
                let date = self.world.kill_character(&id)?;
                self.events.push_back(WorldEvent::CharacterDied { character: id, date });
            }
            SimulationCommand::RemoveCharacter(id) => {
                self.world.remove_character(&id)?;
                self.events.push_back(WorldEvent::CharacterRemoved { character: id });
            }
        }

        Ok(())
    }

    pub fn advance(&mut self) -> bool {
        let day_completed = self.clock.advance();

        if self.clock.paused() || self.clock.tick() == 0 {
            return false;
        }

        self.events.push_back(WorldEvent::TickAdvanced {
            tick: self.clock.tick(),
        });

        if day_completed {
            let mut date = self.date();
            date.next_day();
            self.world.date = Some(date);
            self.events.push_back(WorldEvent::DayAdvanced { date });
        }

        true
    }

    pub fn drain_events(&mut self) -> Vec<WorldEvent> {
        self.events.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_core::Character;
    use chronicles_ids::CharacterId;

    fn create_engine() -> SimulationEngine {
        SimulationEngine::new(GameDate::new(2026, 1, 1).unwrap(), 12345, 4)
    }

    fn sample_character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: "Aru".into(),
            birth_date: GameDate::new(2026, 1, 1).unwrap(),
            home_village: None,
        }
    }

    #[test]
    fn engine_advances_ticks() {
        let mut engine = create_engine();
        assert!(engine.advance());
        assert_eq!(engine.tick(), 1);
    }

    #[test]
    fn engine_advances_world_date_after_required_ticks() {
        let mut engine = create_engine();
        for _ in 0..4 { engine.advance(); }
        assert_eq!(engine.date(), GameDate::new(2026, 1, 2).unwrap());
        assert_eq!(engine.world().date, Some(engine.date()));
    }

    #[test]
    fn pause_stops_simulation() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::Pause).unwrap();
        assert!(!engine.advance());
        assert_eq!(engine.tick(), 0);
    }

    #[test]
    fn resume_continues_simulation() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::Pause).unwrap();
        engine.execute(SimulationCommand::Resume).unwrap();
        assert!(engine.advance());
        assert_eq!(engine.tick(), 1);
    }

    #[test]
    fn completed_day_generates_event() {
        let mut engine = create_engine();
        for _ in 0..4 { engine.advance(); }
        let events = engine.drain_events();
        assert!(events.iter().any(|event| matches!(
            event,
            WorldEvent::DayAdvanced { date }
                if *date == GameDate::new(2026, 1, 2).unwrap()
        )));
    }

    #[test]
    fn adding_character_updates_world_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_000001");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_000001"))).unwrap();

        assert!(engine.world().character(&id).is_ok());
        assert!(engine.drain_events().contains(&WorldEvent::CharacterAdded { character: id }));
    }

    #[test]
    fn duplicate_character_command_returns_error_without_event() {
        let mut engine = create_engine();
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_000001"))).unwrap();
        engine.drain_events();

        let result = engine.execute(SimulationCommand::AddCharacter(sample_character("chr_000001")));
        assert!(matches!(result, Err(SimulationError::World(WorldError::CharacterAlreadyExists(_)))));
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn removing_character_updates_world_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_000001");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_000001"))).unwrap();
        engine.drain_events();

        engine.execute(SimulationCommand::RemoveCharacter(id.clone())).unwrap();

        assert!(engine.world().character(&id).is_err());
        assert!(engine.drain_events().contains(&WorldEvent::CharacterRemoved { character: id }));
    }

    #[test]
    fn removing_missing_character_returns_error() {
        let mut engine = create_engine();
        let id = CharacterId::from("missing");
        assert!(matches!(
            engine.execute(SimulationCommand::RemoveCharacter(id)),
            Err(SimulationError::World(WorldError::CharacterNotFound(_)))
        ));
    }

    #[test]
    fn birth_command_adds_character_and_emits_birth_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_baby");
        let character = Character {
            birth_date: engine.date(),
            ..sample_character("chr_baby")
        };

        engine.execute(SimulationCommand::BirthCharacter(character)).unwrap();

        assert!(engine.world().character(&id).is_ok());
        assert!(engine.drain_events().contains(&WorldEvent::CharacterBorn {
            character: id,
            date: GameDate::new(2026, 1, 1).unwrap(),
        }));
    }

    #[test]
    fn birth_command_rejects_non_current_birth_date() {
        let mut engine = create_engine();
        let mut character = sample_character("chr_future");
        character.birth_date = GameDate::new(2026, 1, 2).unwrap();

        assert!(engine.execute(SimulationCommand::BirthCharacter(character)).is_err());
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn health_command_updates_character_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_health");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_health"))).unwrap();
        engine.drain_events();

        engine.execute(SimulationCommand::SetCharacterHealth {
            character: id.clone(),
            health: 65,
        }).unwrap();

        assert_eq!(engine.world().character_life(&id).unwrap().health, 65);
        assert!(engine.drain_events().contains(&WorldEvent::CharacterHealthChanged {
            character: id,
            health: 65,
        }));
    }

    #[test]
    fn kill_command_records_death_and_emits_event() {
        let mut engine = create_engine();
        let id = CharacterId::from("chr_dead");
        engine.execute(SimulationCommand::AddCharacter(sample_character("chr_dead"))).unwrap();
        engine.drain_events();

        engine.execute(SimulationCommand::KillCharacter(id.clone())).unwrap();

        assert!(!engine.world().character_life(&id).unwrap().is_alive());
        assert!(engine.drain_events().contains(&WorldEvent::CharacterDied {
            character: id,
            date: GameDate::new(2026, 1, 1).unwrap(),
        }));
    }

    #[test]
    fn same_seed_produces_same_random_values() {
        let mut first = create_engine();
        let mut second = create_engine();
        for _ in 0..100 {
            assert_eq!(first.rng().next_u64(), second.rng().next_u64());
        }
    }
}
