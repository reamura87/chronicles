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

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct WorldState {
    pub date: Option<GameDate>,
    pub characters: BTreeMap<CharacterId, Character>,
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

        if self.date.is_some_and(|world_date| character.birth_date > world_date) {
            return Err(WorldError::BirthDateAfterWorldDate(character.id));
        }

        self.characters.insert(character.id.clone(), character);
        Ok(())
    }

    pub fn remove_character(&mut self, id: &CharacterId) -> Result<Character, WorldError> {
        self.characters
            .remove(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))
    }

    pub fn character(&self, id: &CharacterId) -> Result<&Character, WorldError> {
        self.characters
            .get(id)
            .ok_or_else(|| WorldError::CharacterNotFound(id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: "Aru".into(),
            birth_date: GameDate::new(1, 1, 1).unwrap(),
            home_village: None,
        }
    }

    #[test]
    fn adding_duplicate_character_is_rejected() {
        let id = CharacterId::from("chr_000001");
        let mut world = WorldState::default();
        world.add_character(sample_character("chr_000001")).unwrap();

        assert_eq!(
            world.add_character(sample_character("chr_000001")),
            Err(WorldError::CharacterAlreadyExists(id))
        );
    }

    #[test]
    fn removing_character_returns_the_removed_character() {
        let id = CharacterId::from("chr_000001");
        let mut world = WorldState::default();
        world.add_character(sample_character("chr_000001")).unwrap();

        let removed = world.remove_character(&id).unwrap();

        assert_eq!(removed.id, id);
        assert!(!world.characters.contains_key(&id));
    }

    #[test]
    fn removing_unknown_character_is_rejected() {
        let id = CharacterId::from("missing");
        let mut world = WorldState::default();

        assert_eq!(
            world.remove_character(&id),
            Err(WorldError::CharacterNotFound(id))
        );
    }

    #[test]
    fn empty_character_id_is_rejected() {
        let mut world = WorldState::default();

        assert_eq!(
            world.add_character(sample_character(" ")),
            Err(WorldError::InvalidCharacterId)
        );
    }

    #[test]
    fn character_born_after_world_date_is_rejected() {
        let mut world = WorldState {
            date: Some(GameDate::new(10, 1, 1).unwrap()),
            ..Default::default()
        };
        let mut character = sample_character("chr_future");
        character.birth_date = GameDate::new(11, 1, 1).unwrap();

        assert_eq!(
            world.add_character(character),
            Err(WorldError::BirthDateAfterWorldDate(CharacterId::from("chr_future")))
        );
    }
}
