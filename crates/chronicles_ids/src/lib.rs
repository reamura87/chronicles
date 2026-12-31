use serde::{Deserialize, Serialize};

macro_rules! string_id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }
    };
}

/// Seeded habitat slot. Independent of the order in which a client loads meshes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AnimalId(pub u64);

string_id!(CharacterId);
string_id!(EventId);
string_id!(BeliefId);
string_id!(ObservationId);
string_id!(MemoryConsolidationId);
string_id!(HealthConditionId);
string_id!(VillageId);
string_id!(CultureId);
string_id!(ReligionId);
string_id!(DynastyId);
string_id!(BuildingId);
string_id!(JobId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_distinct_values_and_serialize_as_strings() {
        let id = CharacterId::from("chr_000001");
        assert_eq!(serde_json::to_string(&id).unwrap(), r#""chr_000001""#);
    }
}
