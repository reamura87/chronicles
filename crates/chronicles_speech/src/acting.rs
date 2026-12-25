//! What feelings do to a voice.
//!
//! A voice is a table of numbers that the networks look things up in, and so
//! is a feeling: something to add to anybody's voice. `tools/voice/acting.bin`
//! holds what six actors have in common when they are angry, sad, glad,
//! afraid, surprised or at ease, and nothing of how they sound themselves
//! (see `tools/voice/README.md`). A feeling costs no work while somebody
//! speaks.

use crate::Voice;
use crate::reading::{STYLE, TEMPO};
use crate::weights::{bad, read};
use std::io::Result;
use std::path::Path;

/// The feelings in the file, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feeling {
    Ease,
    Anger,
    Sorrow,
    Joy,
    Fear,
    Surprise,
}

impl Feeling {
    pub const ALL: [Self; 6] = [
        Self::Ease,
        Self::Anger,
        Self::Sorrow,
        Self::Joy,
        Self::Fear,
        Self::Surprise,
    ];
}

const NAME: &[u8] = b"ACTING1\n";
const PARTS: [usize; 2] = [STYLE.0 * STYLE.1, TEMPO.0 * TEMPO.1];
/// Feelings, each for women and for men.
const COUNT: usize = Feeling::ALL.len() * 2;

pub struct Acting(Vec<Voice>);

impl Acting {
    pub fn load(path: &Path) -> Result<Self> {
        Self::from_bytes(&read(path)?)
            .ok_or_else(|| bad(&format!("{}: not acting", path.display())))
    }

    /// After the name, for every feeling, women before men, two tables: a
    /// scale and then whole numbers of one byte.
    fn from_bytes(file: &[u8]) -> Option<Self> {
        let mut rest = file.strip_prefix(NAME)?;
        let mut table = |size: usize| {
            let (scale, after) = rest.split_first_chunk::<4>()?;
            let scale = f32::from_le_bytes(*scale);
            let (numbers, after) = after.split_at_checked(size)?;
            rest = after;
            let number = |b: &u8| f32::from(i8::from_le_bytes([*b])) * scale;
            scale
                .is_finite()
                .then(|| numbers.iter().map(number).collect::<Vec<_>>())
        };
        let mut all = Vec::with_capacity(COUNT);
        for _ in 0..COUNT {
            let [style, tempo] = PARTS.map(&mut table);
            all.push(Voice {
                style: style?,
                tempo: tempo?,
            });
        }
        rest.is_empty().then_some(Self(all))
    }

    /// What to add to the voice of a woman, or to a `low` one.
    pub fn of(&self, feeling: Feeling, low: bool) -> &Voice {
        &self.0[2 * feeling as usize + usize::from(low)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_whole_or_not_at_all() {
        let mut file = NAME.to_vec();
        for n in 0..COUNT as u8 {
            for size in PARTS {
                file.extend(0.5_f32.to_le_bytes());
                file.extend(std::iter::repeat_n(n.wrapping_sub(3), size));
            }
        }
        let acting = Acting::from_bytes(&file).unwrap();
        assert_eq!(acting.of(Feeling::Ease, false).style[0], -1.5);
        assert_eq!(acting.of(Feeling::Surprise, true).tempo[127], 4.0);
        assert!(Acting::from_bytes(&file[..file.len() - 1]).is_none());
        file.push(0);
        assert!(Acting::from_bytes(&file).is_none());
        assert!(Acting::from_bytes(b"something else").is_none());
    }
}
