//! The finer measures of a face, and colours that are mixed freely.
use super::*;

/// How many settings there were before these.
pub const TONE_COUNT: usize = 66;

// The opening of the eyes. The named shapes are where these start from.
pub const EYE_WIDTH: usize = 66;
pub const EYE_TILT: usize = 67;
pub const LID_PEAK: usize = 68;
pub const LID_HOOD: usize = 69;
pub const LID_CURVE: usize = 70;
pub const LOWER_LID: usize = 71;
pub const TIP_TILT: usize = 72;
pub const TIP_WIDTH: usize = 73;
pub const TIP_REACH: usize = 74;
pub const NOSTRIL_WIDTH: usize = 75;
pub const NOSTRIL_HEIGHT: usize = 76;
pub const NOSE_HUMP: usize = 77;
pub const NOSE_ROOT: usize = 78;
pub const CHEEK_HEIGHT: usize = 79;
pub const CHEEK_WIDTH: usize = 80;
pub const CHEEK_FULL: usize = 81;
pub const JAW_HEIGHT: usize = 82;
pub const JAW_CORNER: usize = 83;
pub const CHIN_WIDTH: usize = 84;
pub const CHIN_LENGTH: usize = 85;
pub const CHIN_REACH: usize = 86;
pub const CHIN_CLEFT: usize = 87;
pub const HAIRLINE: usize = 88;
pub const FOREHEAD_WIDTH: usize = 89;
pub const BROW_RIDGE: usize = 90;
pub const TEMPLES: usize = 91;
pub const EAR_SIZE: usize = 92;
pub const EAR_TURN: usize = 93;
/// How high the sides are shorn, how tight the hair curls, and how far the
/// front is combed back. Zero is not at all.
pub const SHORN: usize = 94;
pub const CURL: usize = 95;
pub const SLICK: usize = 96;
pub const TRIM: std::ops::Range<usize> = SHORN..DYES;
/// Where the colours begin: a hue, how strong it is and how light, for each.
pub const DYES: usize = 97;
/// How many settings there were before there were beards.
pub const DYED_COUNT: usize = DYES + 3 * Dye::ALL.len();
pub const BEARD: usize = DYED_COUNT;
pub const BEARD_LENGTH: usize = DYED_COUNT + 1;

/// Everything whose colour can be mixed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dye {
    #[default]
    Skin,
    Hair,
    Eyes,
    Lips,
    Clothes,
}

impl Dye {
    pub const ALL: [Self; 5] = [
        Self::Skin,
        Self::Hair,
        Self::Eyes,
        Self::Lips,
        Self::Clothes,
    ];

    /// The first of its three settings.
    pub fn at(self) -> usize {
        DYES + 3 * self as usize
    }
}

/// All three settings in the middle: the colour they were born with.
pub const UNDYED: [u8; 3] = [50; 3];

/// Settings that change nothing.
pub fn neutral() -> Values {
    let mut all = [50; COUNT];
    all[TRIM].fill(0);
    all[SCAR] = 0;
    all
}

impl Profile {
    /// The hue, the strength and the lightness of a mixed colour, 0 to 1.
    pub fn dyed(self, dye: Dye) -> Option<[f32; 3]> {
        let of: [u8; 3] = std::array::from_fn(|i| self.sliders[dye.at() + i]);
        (of != UNDYED).then(|| of.map(|v| f32::from(v) / 100.))
    }

    /// 0 to 1, for the settings that begin at nothing.
    pub fn share(self, index: usize) -> f32 {
        f32::from(self.sliders[index]) / 100.
    }
}
