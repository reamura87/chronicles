//! What grows on a man's face. Everybody is born to a cut of their own, and
//! the studio can choose another one.
use super::*;

pub const BEARDS: [&str; 9] = [
    "Shaven",
    "Stubble",
    "Moustache",
    "Goatee",
    "As born",
    "Trimmed",
    "Short beard",
    "Full beard",
    "Long beard",
];
const BORN: usize = 4;

/// How thick it stands in each part of the face, 0 to 1, and how long it is
/// in millimetres. The skin of whoever shaves shows where it would grow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beard {
    pub cheeks: f32,
    pub chin: f32,
    pub lip: f32,
    pub long: f32,
    pub shade: f32,
}

impl Profile {
    pub fn beard(self) -> Beard {
        if !self.broad || self.young() {
            return Beard::default();
        }
        let kind = match choice(self.sliders[BEARD], BEARDS.len()) {
            BORN => self.born_beard(),
            kind => kind,
        };
        let [cheeks, chin, lip, long, shade] = match kind {
            0 => [0., 0., 0., 0., 0.42],
            1 => [0., 0., 0., 0., 1.],
            2 => [0., 0., 1., 5., 0.55],
            3 => [0., 1., 0.9, 7., 0.60],
            5 => [0.72, 0.85, 0.80, 3.4, 0.9],
            6 => [0.90, 1., 0.95, 7., 1.],
            7 => [1., 1., 1., 12., 1.],
            _ => [1., 1., 1., 19., 1.],
        };
        let long = long * (1. + 0.55 * self.value(BEARD_LENGTH));
        Beard {
            cheeks,
            chin,
            lip,
            long,
            shade,
        }
    }

    fn born_beard(self) -> usize {
        use chronicles_mind::era::Era;
        let draw = |key| chronicles_motion::math::unit(self.seed ^ 0xBEA2D, key);
        // The older they are the longer they let it grow.
        let old = ((f32::from(self.years) - 30.) / 45.).clamp(0., 1.);
        let at = (draw(1) + 0.22 * old * draw(2)).min(0.999);
        let upto: [f32; 8] = match self.era {
            // Nobody had more than a sharp stone to shave with.
            Era::Paleolithic => [0.04, 0.16, 0.16, 0.22, 0.22, 0.38, 0.62, 0.88],
            Era::Classical => [0.40, 0.52, 0.52, 0.56, 0.56, 0.72, 0.88, 0.96],
            _ => [0.20, 0.36, 0.44, 0.56, 0.56, 0.70, 0.85, 0.95],
        };
        upto.iter().position(|&t| at < t).unwrap_or(8)
    }
}

#[test]
fn men_wear_every_beard_and_women_none() {
    let mut p = preview_profile();
    p.broad = true;
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..600 {
        p.seed = seed * 0x9E37_79B9;
        seen.insert(p.born_beard());
        assert!(p.beard().shade > 0.);
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        [0, 1, 2, 3, 5, 6, 7, 8]
    );
    p.broad = false;
    assert_eq!(p.beard(), Beard::default());
}

#[cfg(test)]
fn preview_profile() -> Profile {
    generate(preview_engine(true).world(), SEED)[&direct::actor(1)]
}
