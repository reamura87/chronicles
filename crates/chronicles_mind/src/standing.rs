//! What a place is, from a few farms to the seat of an empire, and who rules
//! it. The land and its people decide how large it is; this only names it.
use crate::era::Era;
use crate::lang::Bi;
use serde::{Deserialize, Serialize};

/// How great a settlement is, the smallest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Standing {
    Hamlet,
    Village,
    Town,
    LargeTown,
    City,
    Capital,
}

impl Standing {
    pub const ALL: [Self; 6] = [
        Self::Hamlet,
        Self::Village,
        Self::Town,
        Self::LargeTown,
        Self::City,
        Self::Capital,
    ];

    pub fn name(self) -> Bi {
        match self {
            Self::Hamlet => Bi::new("hamlet", "dusun"),
            Self::Village => Bi::new("village", "desa"),
            Self::Town => Bi::new("town", "kota kecil"),
            Self::LargeTown => Bi::new("large town", "kota besar"),
            Self::City => Bi::new("city", "kota raya"),
            Self::Capital => Bi::new("capital", "ibu kota"),
        }
    }

    /// What the one who rules there is called.
    pub fn ruler(self, era: Era, male: bool) -> Bi {
        let titles: [(&'static str, &'static str); 6] = match (era, male) {
            (Era::Paleolithic | Era::Neolithic | Era::BronzeAge | Era::IronAge, _) => [
                ("Elder", "Tetua"),
                ("Headman", "Kepala Desa"),
                ("Chief", "Kepala Suku"),
                ("High Chief", "Kepala Suku Agung"),
                if male {
                    ("King", "Raja")
                } else {
                    ("Queen", "Ratu")
                },
                if male {
                    ("High King", "Raja Agung")
                } else {
                    ("High Queen", "Ratu Agung")
                },
            ],
            (Era::AxialAge | Era::Classical, true) => [
                ("Decurion", "Dekurio"),
                ("Aedile", "Edil"),
                ("Praetor", "Praetor"),
                ("Proconsul", "Prokonsul"),
                ("King", "Raja"),
                ("Emperor", "Kaisar"),
            ],
            (Era::AxialAge | Era::Classical, false) => [
                ("Domina", "Domina"),
                ("Domina", "Domina"),
                ("Domina", "Domina"),
                ("Domina", "Domina"),
                ("Queen", "Ratu"),
                ("Empress", "Permaisuri"),
            ],
            (_, true) => [
                ("Baron", "Baron"),
                ("Viscount", "Viscount"),
                ("Count", "Count"),
                ("Duke", "Duke"),
                ("King", "Raja"),
                ("Emperor", "Kaisar"),
            ],
            (_, false) => [
                ("Baroness", "Baroness"),
                ("Viscountess", "Viscountess"),
                ("Countess", "Countess"),
                ("Duchess", "Duchess"),
                ("Queen", "Ratu"),
                ("Empress", "Permaisuri"),
            ],
        };
        let (en, id) = titles[self as usize];
        Bi::new(en, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_its_own_ruler() {
        for era in [Era::Neolithic, Era::Classical, Era::Medieval] {
            let all: std::collections::BTreeSet<_> = Standing::ALL
                .iter()
                .map(|s| s.ruler(era, true).en)
                .collect();
            assert_eq!(all.len(), 6, "{era:?}");
        }
        let medieval = Standing::ALL.map(|s| s.ruler(Era::Medieval, true).en);
        assert_eq!(
            medieval,
            ["Baron", "Viscount", "Count", "Duke", "King", "Emperor"]
        );
        assert!(Standing::Hamlet < Standing::Capital);
    }
}
