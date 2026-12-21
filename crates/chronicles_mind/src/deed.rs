//! The closed registry of deeds people remember, judge and talk about.
use crate::culture::{Culture, Faith};
use crate::lang::Bi;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Deed {
    Murder,
    Assault,
    Robbery,
    Theft,
    Arson,
    Vandalism,
    Threat,
    Insult,
    Humiliation,
    Slander,
    Lie,
    Betrayal,
    Fraud,
    BrokenPromise,
    Seduction,
    Abandonment,
    Desecration,
    Extortion,
    Oppression,
    Bribery,
    Rescue,
    Healing,
    Help,
    Gift,
    Defense,
    KeptPromise,
    Repayment,
    Loan,
    Praise,
    Hospitality,
    Teaching,
    Employment,
    Mercy,
    FairJudgment,
    Charity,
    Apology,
    Compensation,
}

/// Static description of a deed.
pub struct DeedSpec {
    pub deed: Deed,
    /// Damage to the person it was done to, `[0, 1]`.
    pub harm: f32,
    /// Good done to the person it was done to, `[0, 1]`.
    pub benefit: f32,
    /// Baseline wrongness before faith and culture, `[0, 1]`.
    pub wrong: f32,
    /// Whether it involves bodily violence or force.
    pub physical: bool,
    /// Past-tense verb phrase: "<actor> killed <target>".
    pub verb: Bi,
    /// Words that let a listener recognise the deed in speech.
    pub words: &'static [&'static str],
}

macro_rules! spec {
    ($d:ident, $harm:literal, $benefit:literal, $wrong:literal, $phys:literal, $en:literal, $id:literal, [$($w:literal),*]) => {
        DeedSpec { deed: Deed::$d, harm: $harm, benefit: $benefit, wrong: $wrong, physical: $phys, verb: Bi::new($en, $id), words: &[$($w),*] }
    };
}

pub const DEEDS: &[DeedSpec] = &[
    spec!(
        Murder,
        1.0,
        0.0,
        1.0,
        true,
        "killed",
        "membunuh",
        [
            "killed", "murdered", "kill", "murder", "membunuh", "dibunuh", "bunuh"
        ]
    ),
    spec!(
        Assault,
        0.6,
        0.0,
        0.7,
        true,
        "beat",
        "memukuli",
        [
            "beat",
            "hit",
            "attacked",
            "assaulted",
            "memukul",
            "memukuli",
            "menghajar",
            "dipukul",
            "menyerang"
        ]
    ),
    spec!(
        Robbery,
        0.6,
        0.0,
        0.75,
        true,
        "robbed",
        "merampok",
        ["robbed", "rob", "merampok", "dirampok", "rampok"]
    ),
    spec!(
        Theft,
        0.35,
        0.0,
        0.55,
        false,
        "stole from",
        "mencuri dari",
        [
            "stole", "steal", "thief", "mencuri", "dicuri", "maling", "pencuri"
        ]
    ),
    spec!(
        Arson,
        0.8,
        0.0,
        0.85,
        true,
        "burned the house of",
        "membakar rumah",
        ["burned", "burnt", "arson", "membakar", "dibakar"]
    ),
    spec!(
        Vandalism,
        0.3,
        0.0,
        0.4,
        false,
        "wrecked the property of",
        "merusak milik",
        [
            "wrecked",
            "smashed",
            "destroyed",
            "merusak",
            "dirusak",
            "menghancurkan"
        ]
    ),
    spec!(
        Threat,
        0.25,
        0.0,
        0.45,
        false,
        "threatened",
        "mengancam",
        ["threatened", "threat", "mengancam", "diancam"]
    ),
    spec!(
        Insult,
        0.15,
        0.0,
        0.25,
        false,
        "insulted",
        "menghina",
        ["insulted", "insult", "menghina", "dihina"]
    ),
    spec!(
        Humiliation,
        0.35,
        0.0,
        0.4,
        false,
        "humiliated",
        "mempermalukan",
        ["humiliated", "shamed", "mempermalukan", "dipermalukan"]
    ),
    spec!(
        Slander,
        0.35,
        0.0,
        0.5,
        false,
        "spread lies about",
        "memfitnah",
        ["slandered", "slander", "memfitnah", "fitnah", "difitnah"]
    ),
    spec!(
        Lie,
        0.15,
        0.0,
        0.3,
        false,
        "lied to",
        "membohongi",
        [
            "lied",
            "liar",
            "berbohong",
            "membohongi",
            "dibohongi",
            "bohong"
        ]
    ),
    spec!(
        Betrayal,
        0.6,
        0.0,
        0.75,
        false,
        "betrayed",
        "mengkhianati",
        [
            "betrayed",
            "traitor",
            "betray",
            "mengkhianati",
            "pengkhianat",
            "dikhianati"
        ]
    ),
    spec!(
        Fraud,
        0.35,
        0.0,
        0.5,
        false,
        "cheated",
        "menipu",
        ["cheated", "swindled", "cheat", "menipu", "ditipu", "penipu"]
    ),
    spec!(
        BrokenPromise,
        0.25,
        0.0,
        0.35,
        false,
        "broke a promise to",
        "ingkar janji kepada",
        ["broke", "ingkar"]
    ),
    spec!(
        Seduction,
        0.45,
        0.0,
        0.55,
        false,
        "seduced the spouse of",
        "menggoda pasangan",
        ["seduced", "affair", "selingkuh", "berselingkuh", "menggoda"]
    ),
    spec!(
        Abandonment,
        0.45,
        0.0,
        0.5,
        false,
        "abandoned",
        "menelantarkan",
        ["abandoned", "deserted", "menelantarkan", "meninggalkan"]
    ),
    spec!(
        Desecration,
        0.3,
        0.0,
        0.6,
        false,
        "desecrated the shrine of",
        "menodai tempat suci",
        ["desecrated", "defiled", "menodai", "mencemari"]
    ),
    spec!(
        Extortion,
        0.45,
        0.0,
        0.6,
        false,
        "extorted",
        "memeras",
        ["extorted", "blackmailed", "memeras", "diperas"]
    ),
    spec!(
        Oppression,
        0.5,
        0.0,
        0.55,
        false,
        "oppressed",
        "menindas",
        ["oppressed", "tyrant", "menindas", "ditindas", "zalim"]
    ),
    spec!(
        Bribery,
        0.1,
        0.1,
        0.35,
        false,
        "bribed",
        "menyuap",
        ["bribed", "bribe", "menyuap", "suap", "disuap"]
    ),
    spec!(
        Rescue,
        0.0,
        1.0,
        0.0,
        true,
        "saved the life of",
        "menyelamatkan nyawa",
        ["saved", "rescued", "menyelamatkan", "diselamatkan"]
    ),
    spec!(
        Healing,
        0.0,
        0.7,
        0.0,
        false,
        "healed",
        "menyembuhkan",
        ["healed", "cured", "menyembuhkan", "mengobati"]
    ),
    spec!(
        Help,
        0.0,
        0.35,
        0.0,
        false,
        "helped",
        "menolong",
        ["helped", "menolong", "membantu", "ditolong"]
    ),
    spec!(
        Gift,
        0.0,
        0.3,
        0.0,
        false,
        "gave a gift to",
        "memberi hadiah kepada",
        ["gift", "gave", "hadiah", "memberi"]
    ),
    spec!(
        Defense,
        0.0,
        0.7,
        0.0,
        true,
        "defended",
        "membela",
        ["defended", "protected", "membela", "melindungi"]
    ),
    spec!(
        KeptPromise,
        0.0,
        0.3,
        0.0,
        false,
        "kept a promise to",
        "menepati janji kepada",
        ["kept", "menepati"]
    ),
    spec!(
        Repayment,
        0.0,
        0.25,
        0.0,
        false,
        "repaid",
        "melunasi utang kepada",
        ["repaid", "melunasi"]
    ),
    spec!(
        Loan,
        0.0,
        0.3,
        0.0,
        false,
        "lent to",
        "meminjami",
        ["lent", "meminjamkan", "meminjami"]
    ),
    spec!(
        Praise,
        0.0,
        0.15,
        0.0,
        false,
        "praised",
        "memuji",
        ["praised", "memuji", "dipuji"]
    ),
    spec!(
        Hospitality,
        0.0,
        0.25,
        0.0,
        false,
        "welcomed",
        "menjamu",
        ["welcomed", "hosted", "menjamu", "menyambut"]
    ),
    spec!(
        Teaching,
        0.0,
        0.3,
        0.0,
        false,
        "taught",
        "mengajari",
        ["taught", "mengajari", "mengajar"]
    ),
    spec!(
        Employment,
        0.0,
        0.35,
        0.0,
        false,
        "gave work to",
        "memberi pekerjaan kepada",
        ["hired", "employed", "mempekerjakan"]
    ),
    spec!(
        Mercy,
        0.0,
        0.6,
        0.0,
        false,
        "showed mercy to",
        "mengampuni",
        ["spared", "pardoned", "mengampuni", "diampuni"]
    ),
    spec!(
        FairJudgment,
        0.0,
        0.4,
        0.0,
        false,
        "judged fairly for",
        "mengadili dengan adil",
        ["justice", "adil", "keadilan"]
    ),
    spec!(
        Charity,
        0.0,
        0.35,
        0.0,
        false,
        "gave alms to",
        "bersedekah kepada",
        ["alms", "charity", "sedekah", "derma"]
    ),
    spec!(
        Apology,
        0.0,
        0.1,
        0.0,
        false,
        "apologised to",
        "meminta maaf kepada",
        ["apologised", "apologized", "minta maaf"]
    ),
    spec!(
        Compensation,
        0.0,
        0.4,
        0.0,
        false,
        "made amends to",
        "menebus kesalahan kepada",
        ["amends", "compensated", "ganti rugi", "menebus"]
    ),
];

impl Deed {
    pub fn spec(self) -> &'static DeedSpec {
        DEEDS
            .iter()
            .find(|s| s.deed == self)
            .expect("every deed has a spec")
    }

    pub fn is_harm(self) -> bool {
        self.spec().harm > 0.0
    }

    /// Harms grave enough that witnesses talk about them for years.
    pub fn is_grave(self) -> bool {
        self.spec().harm >= 0.6
    }

    /// Wrongness as judged by someone of this faith and culture.
    pub fn wrongness(self, faith: &Faith, culture: &Culture) -> f32 {
        let s = self.spec();
        if s.wrong == 0.0 {
            return 0.0;
        }
        let t = &faith.tenets;
        let amp = match self {
            Deed::Desecration => 0.4 + t.piety,
            Deed::Seduction => 0.5 + t.chastity * 0.8,
            Deed::Insult | Deed::Humiliation | Deed::Slander => 0.7 + culture.honor * 0.6,
            Deed::Betrayal | Deed::Abandonment => {
                0.8 + t.kinship * 0.3 + culture.collectivism * 0.2
            }
            Deed::Oppression | Deed::Extortion => 0.9 + t.charity * 0.2,
            Deed::Murder | Deed::Assault | Deed::Arson | Deed::Robbery => {
                1.0 + (1.0 - culture.violence_legitimacy) * 0.2
            }
            _ => 1.0,
        };
        (s.wrong * amp).clamp(0.0, 1.0)
    }

    /// Recognise a deed named in speech.
    pub fn from_word(word: &str) -> Option<Deed> {
        DEEDS
            .iter()
            .find(|s| s.words.contains(&word))
            .map(|s| s.deed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::{CultureKey, FaithKey, culture, faith};

    #[test]
    fn faith_and_culture_shape_wrongness() {
        let pious = faith(FaithKey::HolyMountain);
        let secular = faith(FaithKey::Unbelief);
        let c = culture(CultureKey::FirePeak);
        assert!(Deed::Desecration.wrongness(pious, c) > Deed::Desecration.wrongness(secular, c));
        assert_eq!(Deed::Gift.wrongness(pious, c), 0.0);
        assert!(Deed::Murder.is_grave() && !Deed::Insult.is_grave());
        assert_eq!(Deed::from_word("mencuri"), Some(Deed::Theft));
        assert_eq!(DEEDS.len(), 37);
    }
}
