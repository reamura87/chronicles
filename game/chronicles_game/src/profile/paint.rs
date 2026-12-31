//! Colour somebody chooses to have: in their hair, on their brows and on
//! their skin. In the middle of every setting is what they were born with.
use super::*;
use chronicles_mind::era::Era;

/// How many settings there were before these.
pub const DRESS_COUNT: usize = 140;
/// Fairer or darker than the hair of the head.
pub const BROW_SHADE: usize = 140;
/// Single locks that are darker or lighter than the others.
pub const STREAKS: usize = 141;
/// How dark or how bleached the hair is towards its ends.
pub const ENDS: usize = 142;
/// What is painted round the eyes.
pub const LID_PAINT: usize = 143;
/// What is painted on the face, and with what.
pub const PAINT: usize = 144;
pub const PAINT_DYE: usize = 145;
pub const COUNT: usize = 146;

pub const LID_PAINTS: [&str; 7] = [
    "Ochre lids",
    "Malachite lids",
    "Plum lids",
    "None",
    "Fine kohl",
    "Winged kohl",
    "Smoked kohl",
];
pub const PAINTS: [&str; 7] = [
    "Cheek stripes",
    "Eye band",
    "Chin lines",
    "None",
    "Dots",
    "Brow mark",
    "Lower face",
];
pub const PAINT_DYES: [&str; 5] = ["Chalk", "Yellow ochre", "Red ochre", "Woad blue", "Soot"];

/// The names of what can be painted, if the setting is a list of them.
pub fn paints(field: usize) -> Option<&'static [&'static str]> {
    Some(match field {
        LID_PAINT => &LID_PAINTS,
        PAINT => &PAINTS,
        PAINT_DYE => &PAINT_DYES,
        _ => return None,
    })
}

impl Profile {
    /// Paints somebody nobody chose the looks of, as it was done in their age:
    /// earth on the face among the first people, and kohl round the eyes of
    /// some women from the bronze age on.
    pub(super) fn born_painted(&mut self, much: f32, kind: f32, dye: f32) {
        if self.era <= Era::Neolithic {
            if much < 0.26 {
                // Everything but the whole lower face.
                let at = (kind * 4.999) as usize;
                let at = if at < PAINTS.len() / 2 { at } else { at + 1 };
                self.sliders[PAINT] = slot(at, PAINTS.len());
                self.sliders[PAINT_DYE] = slot([0, 1, 2, 2, 4][(dye * 4.999) as usize], 5);
            }
        } else if self.era <= Era::Classical && !self.broad && much < 0.24 {
            let at = if kind < 0.7 { 4 } else { 5 };
            self.sliders[LID_PAINT] = slot(at, LID_PAINTS.len());
        }
    }

    /// What is painted on the skin, as one number for the shader: the face,
    /// ten times its colour and a hundred times the lids. Zero is bare skin.
    pub fn painted(self) -> f32 {
        let of = |field, names: &[&str]| {
            let (at, bare) = (choice(self.sliders[field], names.len()), names.len() / 2);
            // One to three on the left of the bare one, four to six right of it.
            match at.cmp(&bare) {
                std::cmp::Ordering::Less => at + 1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => at,
            }
        };
        let (face, lids) = (of(PAINT, &PAINTS), of(LID_PAINT, &LID_PAINTS));
        let dye = choice(self.sliders[PAINT_DYE], PAINT_DYES.len());
        (face + 100 * lids + if face > 0 { 10 * dye } else { 0 }) as f32
    }
}

#[test]
fn paint_is_told_apart_and_older_saves_have_none() {
    let mut p = Profile::from_origin(
        SEED,
        &direct::actor(0),
        Origin {
            lineage: 0,
            region: 0,
        },
    );
    p.sliders = neutral();
    assert_eq!(p.painted(), 0.);
    let mut all = std::collections::BTreeSet::new();
    for face in 0..PAINTS.len() {
        for lids in 0..LID_PAINTS.len() {
            for dye in 0..PAINT_DYES.len() {
                p.sliders[PAINT] = slot(face, PAINTS.len());
                p.sliders[LID_PAINT] = slot(lids, LID_PAINTS.len());
                p.sliders[PAINT_DYE] = slot(dye, PAINT_DYES.len());
                all.insert(p.painted() as u32);
            }
        }
    }
    // A bare face has no colour.
    assert_eq!(all.len(), 7 * (6 * 5 + 1));
}
