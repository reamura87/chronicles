//! The noses people are born with, and what else tells one face and one skin
//! from another: the settings that came after the beards.
use super::*;

/// How many settings there were before these.
pub const BEARD_COUNT: usize = 114;

/// The kind of nose. Whoever picks one gets its measures, and goes on from there.
pub const NOSE_SHAPE: usize = 114;
pub const NOSE_LENGTH: usize = 115;
pub const NOSE_BEND: usize = 116;
pub const NOSE_SIZE: usize = 117;
pub const TIP_LINE: usize = 118;
pub const JAW_REACH: usize = 119;
pub const JAW_LINE: usize = 120;
pub const MOUTH_REACH: usize = 121;
pub const MOUTH_HEIGHT: usize = 122;
pub const BROW_CURVE: usize = 123;
// On the skin. In the middle is what they were born with.
pub const SMILE_FOLD: usize = 124;
pub const FRECKLES: usize = 125;
pub const MOLES: usize = 126;
pub const FLUSH: usize = 127;
pub const SHINE: usize = 128;
pub const WRINKLES: usize = 129;
/// Zero is none.
pub const SCAR: usize = 130;
// What they wear.
pub const DYE_LOT: usize = 131;
pub const HEADWEAR: usize = 132;
pub const COUNT: usize = 133;

/// Those that move the skin of the face.
pub const FINER: std::ops::RangeInclusive<usize> = NOSE_LENGTH..=BROW_CURVE;

pub const NOSES: [&str; 9] = [
    "Button", "Upturned", "Straight", "Broad", "As born", "Aquiline", "Drooping", "Hooked",
    "Slender",
];
const AS_BORN: usize = 4;
pub const SCARS: [&str; 7] = ["None", "Brow", "Cheek", "Long cheek", "Nose", "Lip", "Chin"];
pub const DYE_LOTS: [&str; 6] = ["Dye 1", "Dye 2", "Dye 3", "As born", "Dye 4", "Dye 5"];
pub const HEADS: [&str; 5] = ["Bare", "Circlet", "By rank", "Crown", "Helmet"];

/// What makes up a nose, and how each kind of them stands to the middle.
pub const NOSE: [usize; 12] = [
    0,
    1,
    BRIDGE,
    NOSE_ROOT,
    NOSE_HUMP,
    TIP_TILT,
    TIP_WIDTH,
    TIP_REACH,
    NOSTRIL_WIDTH,
    NOSTRIL_HEIGHT,
    NOSE_LENGTH,
    NOSE_SIZE,
];
const KINDS: [[i8; 12]; 9] = [
    [6, -10, 0, -20, -24, 22, 24, -16, 4, 6, -20, -12],
    [4, 0, -10, -12, -32, 40, -4, 8, 0, 10, -8, 0],
    [0, 6, -8, 14, 0, 0, -10, 0, -10, 0, 0, 0],
    [0, -8, 36, -8, -4, 0, 34, -4, 38, 4, 0, 14],
    [0; 12],
    [0, 14, -6, 24, 36, -18, -12, 6, -6, 4, 10, 4],
    [-6, 8, 0, 4, 12, -44, 4, 18, 0, 18, 26, 4],
    [0, 20, 4, 16, 46, -38, 2, 14, 8, 10, 16, 14],
    [0, 4, -36, 8, -4, 8, -36, 6, -30, -4, 8, -8],
];

/// The kind of nose a number between 0 and 1 stands for: men have the bold
/// ones more often, and women those that turn up.
pub(super) fn born_nose(t: f32, broad: bool) -> usize {
    let share: [u8; 9] = if broad {
        [4, 11, 25, 16, 0, 21, 10, 8, 5]
    } else {
        [11, 23, 25, 9, 0, 8, 6, 3, 15]
    };
    let mut left = t.clamp(0., 0.999) * 100.;
    for (kind, share) in share.into_iter().enumerate() {
        left -= f32::from(share);
        if left < 0. {
            return kind;
        }
    }
    AS_BORN
}

/// Gives a face this kind of nose, `much` of it, over what `sliders` has.
pub(super) fn lay_nose(sliders: &mut Values, kind: usize, much: f32) {
    for (at, way) in NOSE.into_iter().zip(KINDS[kind]) {
        let v = f32::from(sliders[at]) + much * f32::from(way);
        sliders[at] = v.round().clamp(2., 98.) as u8;
    }
}

/// Another kind of nose was picked: its own measures take the place of those
/// that were there. "As born" leaves them be.
pub fn pick_nose(sliders: &mut Values) {
    let kind = choice(sliders[NOSE_SHAPE], NOSES.len());
    if kind != AS_BORN {
        for at in NOSE {
            sliders[at] = 50;
        }
        lay_nose(sliders, kind, 1.);
    }
}

impl Profile {
    /// Which of the five dyes of their age they wear.
    pub fn dye_lot(self) -> usize {
        match choice(self.sliders[DYE_LOT], DYE_LOTS.len()) {
            3 => usize::from(self.cloth) % 5,
            k if k > 3 => k - 1,
            k => k,
        }
    }

    /// What is on their head: 0 nothing, 1 a ring, 2 what they are entitled
    /// to, 3 a crown, 4 a helmet.
    pub fn headwear(self) -> usize {
        choice(self.sliders[HEADWEAR], HEADS.len())
    }

    /// What marks the skin beside the years: freckles, moles, blood in the
    /// cheeks and shine, from -1 to 1; then the scar and the folds of a smile.
    pub fn marked(self) -> [f32; 6] {
        let scar = choice(self.sliders[SCAR], SCARS.len());
        [
            self.value(FRECKLES),
            self.value(MOLES),
            self.value(FLUSH),
            self.value(SHINE),
            scar as f32,
            self.value(SMILE_FOLD),
        ]
    }
}

#[test]
fn noses_turn_up_and_down_and_nobody_has_the_middle_one() {
    for broad in [false, true] {
        let mut seen = std::collections::BTreeSet::new();
        let (mut up, mut down, mut humped) = (0, 0, 0);
        for seed in 0..300 {
            let p = Profile::from_origin_sex(
                seed,
                &direct::actor(0),
                Origin {
                    lineage: 0,
                    region: 0,
                },
                Some(broad),
            );
            seen.insert(choice(p.sliders[NOSE_SHAPE], NOSES.len()));
            up += u32::from(p.sliders[TIP_TILT] > 66);
            down += u32::from(p.sliders[TIP_TILT] < 36);
            humped += u32::from(p.sliders[NOSE_HUMP] > 66);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [AS_BORN]);
        assert!(up > 25 && down > 15 && humped > 15, "{up} {down} {humped}");
        let kinds: std::collections::BTreeSet<_> = (0..100)
            .map(|i| born_nose(i as f32 / 100., broad))
            .collect();
        assert_eq!(kinds.len(), NOSES.len() - 1);
    }
}
