//! Per-phone targets in the vocal tract and at the constriction.
//! Planning happens once, regardless of how many audio blocks a phone spans.
use super::{RATE, prosody::vowel};
use std::f32::consts::TAU;

pub(super) fn duration(c: char, after: char) -> f32 {
    match c {
        '.' | '?' | '!' => 26.,
        ',' | ';' | ':' => 15.,
        ' ' => 5.,
        'ə' => 6.,
        'y' | 'w' => 5.,
        'ʔ' => 4.,
        c if vowel(c) => {
            // An open jaw takes longer to move than a nearly closed one.
            let own = if matches!(c, 'i' | 'u' | 'ɪ' | 'ʊ') {
                0.88
            } else {
                1.
            };
            own * if after.is_alphabetic() { 9. } else { 13. }
        }
        's' | 'ʃ' | 'z' | 'f' | 'h' | 'ŋ' | 'ɲ' => 8.,
        'r' => 4.,
        'c' | 'j' => 9.,
        't' | 'p' if !after.is_alphabetic() => 4.,
        _ => 6.,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Posture {
    pub(super) front: f32,
    pub(super) height: f32,
    pub(super) velum: f32,
}

impl Posture {
    fn for_phone(c: char) -> Self {
        let (front, height) = match c {
            'a' => (0., -1.),
            'i' | 'y' => (1., 1.),
            'ɪ' => (0.74, 0.77),
            'e' => (1., 0.),
            'ɛ' => (0.90, -0.28),
            'u' | 'w' => (-1., 1.),
            'ʊ' => (-0.78, 0.72),
            'o' => (-1., 0.),
            'ɔ' => (-0.88, -0.30),
            'n' | 's' | 'z' | 't' | 'd' => (0.55, 0.56),
            'ɲ' | 'ʃ' | 'j' | 'c' => (0.92, 0.88),
            'k' | 'g' | 'ŋ' | 'x' => (-0.52, 0.85),
            'l' | 'r' => (0.23, 0.45),
            _ => (0., 0.),
        };
        Self {
            front,
            height,
            velum: if matches!(c, 'm' | 'n' | 'ɲ' | 'ŋ') {
                1.
            } else {
                0.
            },
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Phone {
    pub(super) tongue: Posture,
    pub(super) voice: f32,
    pub(super) breath: f32,
    pub(super) open: f32,
    pub(super) round: f32,
}

fn phone(c: char) -> Phone {
    // Voicing, turbulence and articulator targets.
    let (voice, breath, open, round) = match c {
        'a' => (1., 0.01, 0.84, 0.),
        'i' => (0.91, 0.01, 0.32, -0.74),
        'u' => (1., 0.01, 0.36, 0.91),
        'e' => (0.93, 0.01, 0.43, -0.42),
        'ə' => (0.78, 0.02, 0.34, -0.02),
        'ɛ' => (0.94, 0.01, 0.52, -0.33),
        'ɪ' => (0.90, 0.01, 0.36, -0.49),
        'ʊ' => (0.95, 0.01, 0.40, 0.63),
        'ɔ' => (0.96, 0.01, 0.57, 0.56),
        'ʔ' => (0., 0.01, 0.12, 0.),
        'o' => (1., 0.01, 0.54, 0.75),
        'w' => (0.68, 0.01, 0.16, 0.88),
        'y' => (0.68, 0.01, 0.21, -0.60),
        'l' => (0.73, 0.01, 0.23, -0.08),
        'r' => (0.78, 0.01, 0.22, 0.),
        'm' => (0.58, 0., 0., 0.),
        'n' => (0.56, 0.01, 0.16, -0.09),
        'ɲ' => (0.64, 0.015, 0.19, -0.28),
        'ŋ' => (0.60, 0.01, 0.19, 0.),
        's' | 'z' => (if c == 'z' { 0.42 } else { 0. }, 0., 0.14, -0.25),
        'f' | 'v' => (if c == 'v' { 0.38 } else { 0. }, 0., 0.09, -0.10),
        // Soft and half voiced, as between the vowels of "tahu".
        'h' => (0.24, 0.24, 0.32, 0.),
        'x' => (0., 0.12, 0.30, 0.),
        'ʃ' => (0., 0., 0.19, 0.34),
        'b' | 'p' | 'd' | 't' | 'k' | 'g' | 'c' | 'j' => {
            let voiced = matches!(c, 'b' | 'd' | 'g' | 'j');
            (
                if voiced { 0.068 } else { 0. },
                0.,
                if matches!(c, 'p' | 'b') { 0. } else { 0.16 },
                0.,
            )
        }
        _ => (0., 0., 0., 0.),
    };
    Phone {
        tongue: Posture::for_phone(c),
        voice,
        breath,
        open,
        round,
    }
}

pub(super) fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub(super) fn is_stop(c: char) -> bool {
    matches!(c, 'p' | 'b' | 't' | 'd' | 'k' | 'g' | 'c' | 'j')
}

pub(super) fn can_link(c: char) -> bool {
    vowel(c) || matches!(c, 'l' | 'r' | 'm' | 'n' | 'ŋ' | 'w' | 'y')
}

#[derive(Clone, Copy)]
pub(super) struct Gesture {
    pub(super) c: char,
    pub(super) after: char,
    pub(super) phone: Phone,
    pub(super) next: Phone,
    pub(super) duration: f32,
    /// Blocks of it that have gone by.
    pub(super) at: f32,
    pub(super) link: bool,
    pub(super) release: f32,
    pub(super) burst: f32,
    pub(super) jet_k: f32,
    pub(super) jet_side: f32,
    pub(super) jet_gain: f32,
}

impl Gesture {
    pub(super) fn new(c: char, after: char, steps: usize, link: bool) -> Self {
        let mut p = phone(c);
        let next = phone(after);
        // Place-specific release or sustained frication. Its resonance
        // belongs to the constriction in front of the tongue, separate
        // from the resonances that carry vowel identity.
        let (hz, jet_gain, burst, lag) = match c {
            'p' | 'b' => (1140., 0.89, 0.22, if c == 'b' { 1.05 } else { 1.8 }),
            'd' | 't' => (4250., 0.58, 0.087, if c == 'd' { 1.0 } else { 1.65 }),
            'k' | 'g' => {
                // A front vowel moves the release towards the hard palate.
                let locus = 1800. + 430. * next.tongue.front + 110. * next.tongue.height;
                (locus + 310., 1.55, 0.058, if c == 'g' { 1.4 } else { 2.1 })
            }
            'j' | 'c' => (3180., 0.51, 0.050, if c == 'j' { 3.6 } else { 4.7 }),
            's' | 'z' => (5710., 0.46, 0.062, 0.),
            'ʃ' => (3090., 0.55, 0.073, 0.),
            'v' | 'f' => (4250., 0.21, 0.098, 0.),
            'x' => (1630., 0.49, 0.045, 0.),
            _ => (1900., 0., 0., 0.),
        };
        if c == 'h' && vowel(after) {
            p.tongue = next.tongue;
            p.tongue.velum = 0.;
        }
        // No sustained voicing behind an unreleased final stop.
        if matches!(c, 'b' | 'd' | 'g') && !after.is_alphabetic() {
            p.voice = 0.;
        }
        // Lip rounding lengthens the front cavity. A second broad band
        // keeps sustained frication from sounding like a single whistle.
        let rounded = next.round.max(0.);
        let (hz, side) = match c {
            's' | 'z' => (hz - 540. * rounded, 7900.),
            'ʃ' | 'c' | 'j' => (hz - 290. * rounded, 5100.),
            'f' | 'v' => (hz, 6900.),
            'x' => (hz, 3350.),
            _ => (hz, 0.),
        };
        let duration = steps as f32;
        Self {
            c,
            after,
            phone: p,
            next,
            duration,
            at: 0.,
            link,
            release: (duration - lag).max(0.5),
            burst,
            jet_side: if side > 0. {
                2. * SIDE_RADIUS * (TAU * side / RATE as f32).cos()
            } else {
                0.
            },
            jet_k: if jet_gain > 0. {
                2. * JET_RADIUS * (TAU * hz / RATE as f32).cos()
            } else {
                0.
            },
            jet_gain,
        }
    }

    // Each event starts and ends at zero. Time is measured in 10 ms
    // units, with fractional offsets for the brief pressure release.
    pub(super) fn envelope(&self, age: f32, left: f32) -> f32 {
        match self.c {
            'j' | 'c' => ease(age * 1.7) * ease(left * 1.2),
            'k' | 'g' | 't' | 'd' | 'p' | 'b' => {
                let main = (1. - age * 0.79).clamp(0., 1.).powi(3);
                let echo = if matches!(self.c, 'k' | 'g') {
                    0.66 * ease(age * 3.) * ease((1.6 - age) * 0.95)
                } else {
                    0.
                };
                ease(age * 14.) * (main + echo) * ease(left * 4.)
            }
            _ => ease((self.duration - left) * 0.68) * ease(left * 0.7),
        }
    }

    pub(super) fn release_to_silence(&self) -> bool {
        !self.after.is_alphabetic()
    }
}

pub(super) const JET_RADIUS: f32 = 0.86;
pub(super) const SIDE_RADIUS: f32 = 0.72;
