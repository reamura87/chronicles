use std::collections::BTreeMap;

use chronicles_contracts::GameDate;
use chronicles_ids::{CharacterId, VillageId};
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
    #[error("character already exists: {0:?}")]
    CharacterAlreadyExists(CharacterId),
    #[error("character not found: {0:?}")]
    CharacterNotFound(CharacterId),
}

impl WorldState {
    pub fn add_character(&mut self, character: Character) -> Result<(), WorldError> {
        if self.characters.contains_key(&character.id) {
            return Err(WorldError::CharacterAlreadyExists(character.id));
        }
        self.characters.insert(character.id.clone(), character);
        Ok(())
    }

    pub fn character(&self, id: &CharacterId) -> Result<&Character, WorldError> {
        self.characters.get(id).ok_or_else(|| WorldError::CharacterNotFound(id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_duplicate_character_is_rejected() {
        let id = CharacterId::from("chr_000001");
        let character = Character {
            id: id.clone(),
            name: "Aru".into(),
            birth_date: GameDate { year: 1, day_of_year: 1 },
            home_village: None,
        };
        let mut world = WorldState::default();
        world.add_character(character.clone()).unwrap();
        assert_eq!(
            world.add_character(character),
            Err(WorldError::CharacterAlreadyExists(id))
        );
    }
}
