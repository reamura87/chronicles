use std::collections::BTreeMap;

use chronicles_ids::{CharacterId, VillageId};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: CharacterId,
    pub name: String,
    pub birth_date: GameDate,
    pub home_village: Option<VillageId>,
}

impl Character {
    /// Returns the character's completed age in years on the supplied date.
    /// Returns None when the character has not been born yet.
    pub fn age_at(&self, date: GameDate) -> Option<u64> {
        if date < self.birth_date {
            return None;
        }

        let mut years = i128::from(date.year) - i128::from(self.birth_date.year);
        if (date.month, date.day) < (self.birth_date.month, self.birth_date.day) {
            years -= 1;
        }

        u64::try_from(years).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterLife {
    /// Current health, from 1 (critical) to 100 (perfect).
    pub health: u8,
    /// None while alive; set to the world's current date when the character dies.
    pub death_date: Option<GameDate>,
}

impl Default for CharacterLife {
    fn default() -> Self {
        Self {
            health: 100,
            death_date: None,
        }
    }
}

impl CharacterLife {
    pub fn is_alive(&self) -> bool {
        self.death_date.is_none()
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct WorldState {
    pub date: Option<GameDate>,
    pub characters: BTreeMap<CharacterId, Character>,
    #[serde(default)]
    pub character_life: BTreeMap<CharacterId, CharacterLife>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WorldError {
    #[error("character ID cannot be empty")]
    InvalidCharacterId,
    #[error("character name cannot be empty")]
    InvalidCharacterName,
    #[error("character already exists: {0:?}")]
    CharacterAlreadyExists(CharacterId),
    #[error("character not found: {0:?}")]
    CharacterNotFound(CharacterId),
    #[error("character birth date is after the current world date: {0:?}")]
    BirthDateAfterWorldDate(CharacterId),
    #[error("character birth must occur on the current world date: {0:?}")]
    BirthDateNotToday(CharacterId),
    #[error("character has already died: {0:?}")]
    CharacterAlreadyDead(CharacterId),
    #[error("health must be between 1 and 100")]
    InvalidHealth,
    #[error("world date is not initialized")]
    WorldDateNotInitialized,
}

impl WorldState {
    pub fn add_character(&mut self, character: Character) -> Result<(), WorldError> {
        if character.id.0.trim().is_empty() {
            return Err(WorldError::InvalidCharacterId);
        }
        if character.name.trim().is_empty() {
            return Err(WorldError::InvalidCharacterName);
        }
        if self.characters.contains_key(&character.id) {
            return Err(WorldError::CharacterAlreadyExists(character.id));
        }
        if self.date.is_some_and(|date| character.birth_date > date) {
            return Err(WorldError::BirthDateAfterWorldDate(character.id));
        }

        let id = character.id.clone();
        self.characters.insert(id.clone(), character);
        self.character_life.insert(id, CharacterLife::default());
        Ok(())
    }

    pub fn birth_character(&mut self, character: Character) -> Result<(), WorldError> {
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        if character.birth_date != date {
            return Err(WorldError::BirthDateNotToday(character.id));
        }
        self.add_character(character)
    }

    pub fn remove_character(&mut self, id: &CharacterId) -> Result<Character, WorldError> {
        let character = self.characters
            .remove(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        self.character_life.remove(id);
        Ok(character)
    }

    pub fn character(&self, id: &CharacterId) -> Result<&Character, WorldError> {
        self.characters.get(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))
    }

    /// Backfills life records when loading worlds serialized before character life
    /// state was introduced. Existing records are preserved.
    ///
    /// Call this once after deserializing a world save.
    pub fn migrate_character_life_defaults(&mut self) -> usize {
        let mut inserted = 0;
        for id in self.characters.keys() {
            if !self.character_life.contains_key(id) {
                self.character_life.insert(id.clone(), CharacterLife::default());
                inserted += 1;
            }
        }
        inserted
    }

    pub fn character_life(&self, id: &CharacterId) -> Result<&CharacterLife, WorldError> {
        self.character_life.get(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))
    }

    pub fn set_character_health(&mut self, id: &CharacterId, health: u8) -> Result<(), WorldError> {
        if !(1..=100).contains(&health) {
            return Err(WorldError::InvalidHealth);
        }
        let life = self.character_life.get_mut(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()));
        }
        life.health = health;
        Ok(())
    }

    pub fn kill_character(&mut self, id: &CharacterId) -> Result<GameDate, WorldError> {
        let date = self.date.ok_or(WorldError::WorldDateNotInitialized)?;
        let life = self.character_life.get_mut(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))?;
        if !life.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(id.clone()));
        }
        life.death_date = Some(date);
        Ok(date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i64, month: u8, day: u8) -> GameDate {
        GameDate::new(year, month, day).unwrap()
    }

    fn sample_character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: "Aru".into(),
            birth_date: date(1, 1, 1),
            home_village: None,
        }
    }

    #[test]
    fn age_is_calculated_from_completed_birthdays() {
        let character = sample_character("chr_age");
        assert_eq!(character.age_at(date(21, 1, 1)), Some(20));
        assert_eq!(character.age_at(date(20, 12, 31)), Some(19));
    }

    #[test]
    fn age_is_none_before_birth() {
        let mut character = sample_character("chr_future");
        character.birth_date = date(10, 2, 1);
        assert_eq!(character.age_at(date(10, 1, 31)), None);
    }

    #[test]
    fn new_character_starts_with_full_health() {
        let mut world = WorldState { date: Some(date(10, 1, 1)), ..Default::default() };
        let id = CharacterId::from("chr_new");
        world.add_character(Character { birth_date: date(1, 1, 1), ..sample_character("chr_new") }).unwrap();
        assert_eq!(world.character_life(&id).unwrap().health, 100);
        assert!(world.character_life(&id).unwrap().is_alive());
    }

    #[test]
    fn legacy_world_save_backfills_missing_character_life_records() {
        let legacy_json = r#"{
            "date": {"year": 10, "month": 1, "day": 1},
            "characters": {
                "chr_legacy": {
                    "id": "chr_legacy",
                    "name": "Aru",
                    "birth_date": {"year": 1, "month": 1, "day": 1},
                    "home_village": null
                }
            }
        }"#;

        let mut world: WorldState = serde_json::from_str(legacy_json).unwrap();
        assert!(world.character_life(&CharacterId::from("chr_legacy")).is_err());

        assert_eq!(world.migrate_character_life_defaults(), 1);
        assert_eq!(world.migrate_character_life_defaults(), 0);

        let life = world.character_life(&CharacterId::from("chr_legacy")).unwrap();
        assert_eq!(life.health, 100);
        assert!(life.is_alive());
    }

    #[test]
    fn birth_requires_current_world_date() {
        let mut world = WorldState { date: Some(date(10, 1, 1)), ..Default::default() };
        let mut character = sample_character("chr_baby");
        character.birth_date = date(10, 1, 2);
        assert_eq!(world.birth_character(character), Err(WorldError::BirthDateNotToday(CharacterId::from("chr_baby"))));
    }

    #[test]
    fn health_is_bounded_and_dead_characters_cannot_be_healed() {
        let mut world = WorldState { date: Some(date(10, 1, 1)), ..Default::default() };
        let id = CharacterId::from("chr_health");
        world.add_character(Character { birth_date: date(1, 1, 1), ..sample_character("chr_health") }).unwrap();
        assert_eq!(world.set_character_health(&id, 0), Err(WorldError::InvalidHealth));
        world.kill_character(&id).unwrap();
        assert_eq!(world.set_character_health(&id, 80), Err(WorldError::CharacterAlreadyDead(id)));
    }

    #[test]
    fn death_is_recorded_once_using_world_date() {
        let mut world = WorldState { date: Some(date(10, 1, 1)), ..Default::default() };
        let id = CharacterId::from("chr_dead");
        world.add_character(Character { birth_date: date(1, 1, 1), ..sample_character("chr_dead") }).unwrap();
        assert_eq!(world.kill_character(&id), Ok(date(10, 1, 1)));
        assert_eq!(world.character_life(&id).unwrap().death_date, Some(date(10, 1, 1)));
        assert_eq!(world.kill_character(&id), Err(WorldError::CharacterAlreadyDead(id)));
    }
}
