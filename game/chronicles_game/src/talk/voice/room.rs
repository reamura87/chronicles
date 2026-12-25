//! The air between two people who talk. A voice never reaches the ear from
//! the mouth alone: the ground, the body and the walls nearby send it back a
//! moment later, a little duller and not quite the same to both ears.
use super::OUT as RATE;

const SIZE: usize = 4096;

/// Delay in milliseconds and strength of each echo, for one ear.
type Echoes = [(f32, f32); 6];
const LEFT: Echoes = [
    (3.7, 0.17),
    (8.9, 0.11),
    (14.3, 0.085),
    (22.1, 0.065),
    (33.7, 0.045),
    (51.3, 0.030),
];
const RIGHT: Echoes = [
    (4.3, 0.17),
    (7.7, 0.11),
    (16.1, 0.085),
    (24.7, 0.065),
    (37.9, 0.045),
    (47.1, 0.030),
];

pub(crate) struct Room {
    past: [f32; SIZE],
    at: usize,
    dull: [f32; 2],
}

impl Default for Room {
    fn default() -> Self {
        Self {
            past: [0.; SIZE],
            at: 0,
            dull: [0.; 2],
        }
    }
}

impl Room {
    pub(crate) fn hear(&mut self, voice: f32) -> [f32; 2] {
        // What is no number would never leave the room again, and the game
        // would be silent from then on.
        let voice = if voice.is_finite() { voice } else { 0. };
        // The far end of the room gives a little of itself back.
        let last = self.past[self.at.wrapping_sub(delay(61.)) % SIZE];
        self.past[self.at % SIZE] = voice + 0.16 * last;
        let ear = |echoes: &Echoes, dull: &mut f32| {
            let back: f32 = echoes
                .iter()
                .map(|&(ms, gain)| gain * self.past[self.at.wrapping_sub(delay(ms)) % SIZE])
                .sum();
            // Earth, cloth and leaves swallow the high sounds first.
            *dull += 0.238 * (back - *dull);
            if dull.abs() < 1e-7 {
                *dull = 0.;
            }
            0.94 * voice + *dull
        };
        let [mut a, mut b] = self.dull;
        let both = [ear(&LEFT, &mut a), ear(&RIGHT, &mut b)];
        self.dull = [a, b];
        self.at = self.at.wrapping_add(1);
        both
    }
}

fn delay(ms: f32) -> usize {
    (ms * RATE as f32 / 1000.) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echoes_follow_the_voice_differ_between_the_ears_and_die_away() {
        let mut room = Room::default();
        assert_eq!(room.hear(0.), [0.; 2]);
        let first = room.hear(1.);
        assert_eq!(first, [0.94; 2]);
        let heard: Vec<_> = (0..RATE).map(|_| room.hear(0.)).collect();
        let power = |part: &[[f32; 2]]| part.iter().map(|[l, r]| l * l + r * r).sum::<f32>();
        let early = power(&heard[..RATE / 15]);
        assert!(early > 0.005 && early < 0.2);
        assert!(heard[..RATE / 15].iter().any(|[l, r]| l != r));
        assert!(power(&heard[RATE / 2..]) < 1e-6);
    }

    #[test]
    fn a_number_that_is_none_does_not_silence_what_comes_after_it() {
        let mut room = Room::default();
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(room.hear(bad).iter().all(|x| x.is_finite()));
            let after: Vec<_> = (0..SIZE).map(|_| room.hear(0.5)).collect();
            assert!(after.iter().flatten().all(|x| x.is_finite() && *x > 0.3));
        }
    }

    #[test]
    fn a_full_voice_stays_within_bounds() {
        let mut room = Room::default();
        for i in 0..RATE {
            let voice = 0.6 * (i as f32 * 0.03).sin();
            assert!(room.hear(voice).iter().all(|x| x.abs() < 1.));
        }
    }
}
