//! What a world was begun as: how great its town is, and under which sky it
//! lies. Both are written into the seed itself, so a save, a map or a printed
//! `--seed` says all of it, and a world from before keeps the land it had.
use chronicles_build::town::Clime;
use chronicles_mind::standing::Standing;

/// The seed proper, below what is written over it.
const SEED: u64 = 0xFFFF_FFFF_FFFF;
const MARK: u64 = 0x2C;
/// The same for worlds whose continents drifted and folded.
const FOLDED: u64 = 0x2D;

/// The sky a world begins under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Belt {
    Boreal,
    Temperate,
    Mediterranean,
    Savanna,
    Monsoon,
}

impl Belt {
    pub const ALL: [Self; 5] = [
        Self::Boreal,
        Self::Temperate,
        Self::Mediterranean,
        Self::Savanna,
        Self::Monsoon,
    ];

    pub fn name_id(self) -> &'static str {
        match self {
            Self::Boreal => "Dingin",
            Self::Temperate => "Sedang",
            Self::Mediterranean => "Mediterania",
            Self::Savanna => "Kering",
            Self::Monsoon => "Tropis",
        }
    }

    /// Degrees north, warmth in degrees and water, at sea level.
    pub fn sky(self) -> (f32, f32, f32) {
        match self {
            Self::Boreal => (60., 3.2, 0.50),
            Self::Temperate => (49., 10.5, 0.48),
            Self::Mediterranean => (39., 17.2, 0.48),
            Self::Savanna => (16., 26., 0.33),
            Self::Monsoon => (11., 26., 0.62),
        }
    }

    /// What sky a place has, by its mean warmth and its water.
    pub fn of(temp: f32, rain: f32) -> Self {
        if temp < 6. {
            Self::Boreal
        } else if rain < 0.33 || (temp > 20. && rain < 0.45) {
            Self::Savanna
        } else if temp > 20. {
            Self::Monsoon
        } else if temp > 14. {
            Self::Mediterranean
        } else {
            Self::Temperate
        }
    }

    pub fn clime(self) -> Clime {
        match self {
            Self::Boreal => Clime::Cold,
            Self::Temperate | Self::Mediterranean => Clime::Mild,
            Self::Savanna => Clime::Dry,
            Self::Monsoon => Clime::Wet,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Realm {
    pub standing: Standing,
    pub belt: Belt,
}

/// The seed without what is written over it.
pub fn plain(seed: u64) -> u64 {
    if read(seed).is_some() {
        seed & SEED
    } else {
        seed
    }
}

/// What is written in a seed. Worlds from before have nothing.
pub fn read(seed: u64) -> Option<Realm> {
    matches!(seed >> 56, MARK | FOLDED).then_some(())?;
    Some(Realm {
        standing: *Standing::ALL.get((seed >> 52 & 15) as usize)?,
        belt: *Belt::ALL.get((seed >> 48 & 15) as usize)?,
    })
}

/// Whether it has continents of its own, instead of the older swells.
pub fn folded(seed: u64) -> bool {
    seed >> 56 == FOLDED
}

fn write(seed: u64, mark: u64, r: Realm) -> u64 {
    mark << 56 | (r.standing as u64) << 52 | (r.belt as u64) << 48 | seed & SEED
}

/// Write what a new world is to be into its seed. What is not said is told by
/// the seed, or stays as it is written there.
pub fn begin(seed: u64, standing: Option<Standing>, belt: Option<Belt>) -> u64 {
    let was = read(seed);
    let bare = if was.is_some() {
        seed & SEED
    } else {
        (seed ^ seed >> 48) & SEED
    };
    let roll = |salt: u64| {
        let mut v = bare ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (v ^ (v >> 31)) % 100
    };
    // So many in a hundred of each.
    let pick = |of: &[u64], roll: u64| {
        let mut sum = 0;
        of.iter()
            .position(|n| {
                sum += n;
                roll < sum
            })
            .unwrap_or(0)
    };
    write(
        bare,
        if was.is_some() { seed >> 56 } else { FOLDED },
        Realm {
            standing: standing
                .or(was.map(|r| r.standing))
                .unwrap_or_else(|| Standing::ALL[pick(&[8, 14, 18, 22, 22, 16], roll(0x57A4))]),
            belt: belt
                .or(was.map(|r| r.belt))
                .unwrap_or_else(|| Belt::ALL[pick(&[14, 44, 14, 8, 20], roll(0xBE17))]),
        },
    )
}

/// `--rank` and `--climate`.
pub fn asked() -> (Option<Standing>, Option<Belt>) {
    if cfg!(test) {
        return (None, None);
    }
    let after = |name: &str| {
        let mut args = std::env::args().skip(1);
        args.find(|a| a == name)?;
        args.next().map(|v| v.to_ascii_lowercase())
    };
    let standing = after("--rank").and_then(|v| {
        let k = match v.as_str() {
            "hamlet" | "dusun" | "baron" => 0,
            "village" | "desa" | "viscount" => 1,
            "town" | "kota" | "count" => 2,
            "large-town" | "largetown" | "kota-besar" | "duke" => 3,
            "city" | "kota-raya" | "king" => 4,
            "capital" | "ibu-kota" | "emperor" => 5,
            _ => return None,
        };
        Some(Standing::ALL[k])
    });
    let belt = after("--climate").and_then(|v| {
        Some(match v.as_str() {
            "cold" | "dingin" => Belt::Boreal,
            "mild" | "sedang" => Belt::Temperate,
            "mediterranean" | "mediterania" => Belt::Mediterranean,
            "dry" | "kering" => Belt::Savanna,
            "tropical" | "tropis" => Belt::Monsoon,
            _ => return None,
        })
    });
    (standing, belt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_carries_its_realm_and_old_seeds_carry_none() {
        let mut ranks = std::collections::BTreeSet::new();
        for seed in 1..400_u64 {
            let seed = seed * 7_919_123_457;
            assert_eq!((read(seed), plain(seed)), (None, seed));
            let new = begin(seed, None, None);
            let r = read(new).unwrap();
            ranks.insert(r.standing);
            assert_eq!(plain(new), seed);
            // Printed and typed in again it is the same world.
            assert_eq!(begin(new, None, None), new);
            let cold = begin(new, Some(Standing::Hamlet), Some(Belt::Boreal));
            assert_eq!(plain(cold), seed);
            assert_eq!(read(cold).unwrap().belt, Belt::Boreal);
        }
        assert_eq!(ranks.len(), 6);
        // Files of saves hold signed numbers in some tools.
        assert!(i64::try_from(begin(u64::MAX, None, None)).is_ok());
        assert_eq!(read(crate::profile::SEED), None);
    }
}
