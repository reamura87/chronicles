//! The seed of every expression a character has.
//!
//! A seed is a number of up to six digits. With the face it belongs to, it
//! decides the whole of that expression: the kinds it is made of, the habits
//! that go with them, the side it falls to and the rhythm it moves in.
//! Everyone is born with a seed for each face, drawn from the seed of their
//! own, so no two people smile alike. The character studio can give them
//! another, which they then hold in the world, in conversations and in the
//! save.
use super::look::FACES;
use super::style::mix;
use bevy::prelude::Resource;
use chronicles_ids::CharacterId;
use chronicles_mind::dialogue::perform::Cue;
use chronicles_mind::rand::hash_str;
use serde::de::Error;
use std::collections::BTreeMap;

/// How many seeds an expression can have: 0 to 999999.
pub(crate) const SEEDS: u32 = 1_000_000;

/// A seed for each of [`FACES`], in their order.
pub(crate) type Set = [u32; FACES.len()];

/// The seeds one character was given in place of those they were born with.
pub(crate) type Given = BTreeMap<Cue, u32>;

/// The seed someone with this face seed was born with for `cue`. Its last two
/// bits are the person's own, so all their lopsided looks fall to one side.
pub(crate) fn natural(person: u64, cue: Cue) -> u32 {
    let n = (mix(person ^ hash_str(cue.key())) % u64::from(SEEDS)) as u32;
    n - n % 4 + (person & 3) as u32
}

/// The seeds chosen in the character studio, for each character.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seeds(BTreeMap<CharacterId, Given>);

impl Seeds {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Everyone who was given a seed.
    pub fn who(&self) -> impl Iterator<Item = &CharacterId> {
        self.0.keys()
    }

    /// The seeds `id` was given.
    pub fn given(&self, id: &CharacterId) -> Given {
        self.0.get(id).cloned().unwrap_or_default()
    }

    /// Leave `id` with these given seeds and no others.
    pub fn put(&mut self, id: &CharacterId, given: Given) {
        if given.is_empty() {
            self.0.remove(id);
        } else {
            self.0.insert(id.clone(), given);
        }
    }

    /// Give `id`, whose face has the seed `person`, this seed for `cue`. The
    /// one they were born with is not kept as given.
    pub fn give(&mut self, id: &CharacterId, person: u64, cue: Cue, seed: u32) {
        let mut given = self.given(id);
        if seed % SEEDS == natural(person, cue) {
            given.remove(&cue);
        } else {
            given.insert(cue, seed % SEEDS);
        }
        self.put(id, given);
    }

    /// The seed `id` shows `cue` with.
    pub fn get(&self, id: &CharacterId, person: u64, cue: Cue) -> u32 {
        self.0
            .get(id)
            .and_then(|given| given.get(&cue).copied())
            .unwrap_or_else(|| natural(person, cue))
    }

    /// The seed `id` shows each face with.
    pub fn set(&self, id: &CharacterId, person: u64) -> Set {
        FACES.map(|cue| self.get(id, person, cue))
    }
}

// Saved by the names of the faces, so their order may change.
impl serde::Serialize for Seeds {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(id, given)| {
            let named: BTreeMap<&str, u32> = given.iter().map(|(c, n)| (c.key(), *n)).collect();
            (id, named)
        }))
    }
}

impl<'de> serde::Deserialize<'de> for Seeds {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = BTreeMap::<CharacterId, BTreeMap<String, u32>>::deserialize(d)?;
        let mut seeds = Self::default();
        for (id, named) in saved {
            let mut given = Given::new();
            for (name, seed) in named {
                let cue = FACES
                    .into_iter()
                    .find(|c| c.key() == name)
                    .filter(|_| seed < SEEDS)
                    .ok_or_else(|| D::Error::custom("invalid expression seed"))?;
                given.insert(cue, seed);
            }
            seeds.put(&id, given);
        }
        Ok(seeds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn id(name: &str) -> CharacterId {
        CharacterId::from(name)
    }

    fn born(person: u64) -> Set {
        FACES.map(|cue| natural(person, cue))
    }

    #[test]
    fn everyone_is_born_with_their_own_seed_for_every_face() {
        let mut seen = BTreeSet::new();
        for k in 0..200_u64 {
            let person = mix(k + 1);
            let set = born(person);
            assert_eq!(set, born(person));
            for seed in set {
                assert!(seed < SEEDS);
                assert_eq!(u64::from(seed & 3), person & 3);
                seen.insert(seed);
            }
        }
        // Drawn apart: hardly two of all their faces share a number.
        assert!(seen.len() > 200 * FACES.len() * 98 / 100, "{}", seen.len());
    }

    #[test]
    fn a_given_seed_stays_with_its_owner_and_its_face_until_taken_back() {
        let (sena, luma) = (id("sena"), id("luma"));
        let mut seeds = Seeds::default();
        seeds.give(&sena, 7, Cue::Smile, 482_913);
        assert_eq!(seeds.get(&sena, 7, Cue::Smile), 482_913);
        assert_eq!(seeds.get(&sena, 7, Cue::Sad), natural(7, Cue::Sad));
        assert_eq!(seeds.set(&luma, 9), born(9));
        let set = seeds.set(&sena, 7);
        let changed: Vec<usize> = (0..FACES.len()).filter(|&i| set[i] != born(7)[i]).collect();
        assert_eq!(changed, [1]);
        assert_eq!(FACES[1], Cue::Smile);
        // Giving back the one they were born with leaves nothing to save.
        seeds.give(&sena, 7, Cue::Smile, natural(7, Cue::Smile));
        assert!(seeds.is_empty());
    }

    #[test]
    fn seeds_are_saved_by_the_name_of_the_face_and_damaged_ones_are_refused() {
        let mut seeds = Seeds::default();
        seeds.give(&id("sena"), 7, Cue::Angry, 42);
        seeds.give(&id("sena"), 7, Cue::Smile, 999_999);
        let text = serde_json::to_string(&seeds).unwrap();
        assert_eq!(text, r#"{"sena":{"angry":42,"smile":999999}}"#);
        assert_eq!(serde_json::from_str::<Seeds>(&text).unwrap(), seeds);
        for bad in [
            r#"{"sena":{"smile":1000000}}"#,
            r#"{"sena":{"nod":1}}"#,
            r#"{"sena":{"gloating":1}}"#,
            r#"{"sena":{"smile":-1}}"#,
        ] {
            assert!(serde_json::from_str::<Seeds>(bad).is_err(), "{bad}");
        }
    }
}
