//! Embedded mono calls, interpolated and panned in the existing stereo mixer.
//! The render thread reads the same waveform for articulation. Neither
//! thread needs a decoder, shared cursor, lock or runtime file access.
use super::synth::RATE;
use crate::fauna::Species;

/// Pack a spatialized animal call into one lock-free `u32`.
pub(crate) fn pack_call(species: Species, variant: u8, gain: f32, pan: f32, pitch: f32) -> u32 {
    let s = u32::from(species as u8 & 0x0F);
    let v = u32::from(variant & 0x0F) << 4;
    let g = ((gain.clamp(0.0, 1.0) * 255.0).round() as u32) << 8;
    let p = (((pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u32) << 16;
    let pt = ((((pitch.clamp(0.85, 1.15) - 0.85) / 0.30) * 255.0).round() as u32) << 24;
    s | v | g | p | pt
}

fn clip(species: Species, variant: u8) -> &'static [u8] {
    macro_rules! pcm {
        ($name:literal) => {
            include_bytes!(concat!("../../../../assets/fauna/", $name, ".pcm"))
        };
    }
    match (species, variant) {
        (Species::Chicken, 0) => pcm!("crow"),
        (Species::Chicken, _) => pcm!("cluck"),
        (Species::Dog, 0) => pcm!("bark"),
        (Species::Dog, 2) => pcm!("pant"),
        (Species::Dog, _) => pcm!("barks"),
        (Species::Boar, _) => pcm!("boar"),
        (Species::Tiger, 1) => pcm!("tiger_growl"),
        (Species::Tiger, _) => pcm!("tiger"),
        (Species::Deer, _) => pcm!("deer"),
        (Species::Goat, _) => pcm!("goat"),
        (Species::Cat, 1) => pcm!("purr"),
        (Species::Cat, 2) => pcm!("mew"),
        (Species::Cat, _) => pcm!("meow"),
        (Species::Lion, 1) => pcm!("lion_grunt"),
        (Species::Lion, _) => pcm!("lion"),
        (Species::Banteng, 1) => pcm!("banteng_snort"),
        (Species::Banteng, _) => pcm!("banteng"),
        (Species::Bear, 1) => pcm!("bear_huff"),
        (Species::Bear, _) => pcm!("bear"),
        (Species::Bird, 1) => pcm!("chirp"),
        (Species::Bird, _) => pcm!("bird"),
    }
}

#[inline]
fn read(data: &[u8], index: usize) -> f32 {
    i16::from_le_bytes([data[index], data[index + 1]]) as f32 / 32768.
}

#[derive(Clone, Copy, Default)]
struct CallVoice {
    data: &'static [u8],
    cursor: f32,
    step: f32,
    gain: [f32; 2],
    low: f32,
    cutoff: f32,
}

impl CallVoice {
    fn active(&self) -> bool {
        2 * (self.cursor as usize + 1) < self.data.len()
    }

    fn start(&mut self, packed: u32) {
        let id = (packed & 15) as u8;
        let Some(&species) = Species::ALL.get(id.wrapping_sub(1) as usize) else {
            return;
        };
        let variant = ((packed >> 4) & 15) as u8;
        let gain = ((packed >> 8) & 255) as f32 / 255.;
        let right = ((packed >> 16) & 255) as f32 / 255.;
        *self = Self {
            data: clip(species, variant),
            cursor: 0.,
            step: 0.85 + (packed >> 24) as f32 * (0.30 / 255.),
            gain: [gain * (1. - right).sqrt(), gain * right.sqrt()],
            low: 0.,
            // Distant calls lose their high frequencies first.
            cutoff: 0.35 + 0.65 * gain.sqrt(),
        };
    }

    #[inline]
    fn sample(&mut self) -> [f32; 2] {
        if !self.active() {
            return [0.; 2];
        }
        let i = self.cursor as usize;
        let a = read(self.data, 2 * i);
        let b = read(self.data, 2 * i + 2);
        let value = a + (b - a) * (self.cursor - i as f32);
        self.cursor += self.step;
        self.low += self.cutoff * (value - self.low);
        [self.low * self.gain[0], self.low * self.gain[1]]
    }
}

/// A sparse 32 ms envelope drives the mouth, independent of listener volume.
#[derive(Default)]
pub(crate) struct Vocal {
    data: &'static [u8],
    cursor: f32,
    step: f32,
    open: f32,
    gape: f32,
}

impl Vocal {
    pub(crate) fn start(&mut self, species: Species, variant: u8, pitch: f32) {
        // A purr is closed-mouth and the dog has a separate breathing rig.
        self.data = match (species, variant) {
            (Species::Cat, 1) | (Species::Dog, 2) => &[],
            _ => clip(species, variant),
        };
        self.cursor = 0.;
        self.step = pitch * RATE as f32;
        self.gape = match (species, variant) {
            (Species::Banteng, 1) => 0.18,
            (Species::Bear, 1) => 0.52,
            _ => 1.,
        };
    }

    pub(crate) fn advance(&mut self, dt: f32) -> f32 {
        if self.data.is_empty() && self.open == 0. {
            return 0.;
        }
        let i = self.cursor as usize * 2;
        let mut energy = 0.;
        if i < self.data.len() {
            let window = &self.data[i..(i + 1536).min(self.data.len())];
            for k in (0..window.len()).step_by(62) {
                energy += read(window, k).abs();
            }
            self.cursor += self.step * dt;
        } else {
            self.data = &[];
        }
        // The banteng snorts through the nostrils, barely parting its lips.
        let target = (energy * 0.55).min(1.).sqrt() * self.gape;
        let rate = if target > self.open { 38. } else { 14. };
        self.open += (target - self.open) * (1. - (-dt * rate).exp());
        if self.open < 0.005 {
            self.open = 0.;
        }
        self.open
    }
}

/// Fixed 4-voice polyphonic fauna call bank owned by `soundscape::synth::Mixer`.
#[derive(Default)]
pub(super) struct Bank {
    voices: [CallVoice; 4],
    next_slot: usize,
}

impl Bank {
    pub(super) fn trigger_many(&mut self, calls: [u32; 4]) {
        for packed in calls {
            if packed == 0 {
                continue;
            }
            // Prefer an idle slot, otherwise overwrite oldest round-robin slot.
            let slot = self
                .voices
                .iter()
                .position(|v| !v.active())
                .unwrap_or_else(|| {
                    let s = self.next_slot;
                    self.next_slot = (self.next_slot + 1) % self.voices.len();
                    s
                });
            self.voices[slot].start(packed);
        }
    }

    #[inline]
    pub(super) fn sample(&mut self) -> [f32; 2] {
        let mut out = [0.0; 2];
        for v in &mut self.voices {
            let s = v.sample();
            out[0] += s[0];
            out[1] += s[1];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variant_clips_and_mouths_settle_even_at_slow_pitch() {
        for sp in Species::ALL {
            for variant in 0..=2 {
                let mut voice = CallVoice::default();
                voice.start(pack_call(sp, variant, 1., 0., 0.85));
                let data = clip(sp, variant);
                assert_eq!(voice.data, data);
                assert_eq!(data.len() % 2, 0);
                assert_eq!(read(data, 0), 0.);
                assert_eq!(read(data, data.len() - 2), 0.);
                let mut face = Vocal::default();
                face.start(sp, variant, 0.85);
                let mut peak = 0.0_f32;
                for _ in 0..180 {
                    for _ in 0..RATE / 60 {
                        voice.sample();
                    }
                    peak = peak.max(face.advance(1. / 60.));
                }
                assert!(!voice.active());
                assert_eq!(face.advance(1. / 60.), 0.);
                assert_eq!(
                    peak > 0.1,
                    !matches!((sp, variant), (Species::Dog, 2) | (Species::Cat, 1))
                );
            }
        }
    }

    #[test]
    fn pant_and_purr_are_finite_spatialized_and_fade_to_silence() {
        for (species, variant) in [(Species::Dog, 2), (Species::Cat, 1)] {
            let mut voice = CallVoice::default();
            voice.start(pack_call(species, variant, 1., -1., 1.));
            let mut energy = 0.;
            for _ in 0..2 * RATE {
                let [l, r] = voice.sample();
                assert!(l.is_finite() && l.abs() >= r.abs() && l.abs() < 1.);
                energy += l * l;
            }
            assert!(energy > 0.5);
            assert!(!voice.active());
        }
    }

    #[test]
    fn every_species_call_is_bounded_distinct_and_terminates() {
        let mut powers = Vec::new();
        for sp in Species::ALL {
            let mut bank = Bank::default();
            let packed = pack_call(sp, 0, 1.0, 0.25, 1.0);
            bank.trigger_many([packed, 0, 0, 0]);
            let mut peak = 0.0_f32;
            let mut energy = 0.0_f32;
            for _ in 0..(2 * RATE) {
                let [l, r] = bank.sample();
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
                energy += l * l + r * r;
            }
            assert!(peak > 0.05 && peak < 0.95, "{sp:?} peak={peak}");
            assert_eq!(bank.sample(), [0.0; 2], "{sp:?} should finish");
            powers.push(energy);
        }
        // Rooster crow and hen cluck should both produce audible sound.
        let mut bank = Bank::default();
        bank.trigger_many([pack_call(Species::Chicken, 1, 1.0, -0.5, 1.0), 0, 0, 0]);
        let hen_energy: f32 = (0..RATE).map(|_| bank.sample()[0].powi(2)).sum();
        assert!(hen_energy > 0.5 && powers.iter().all(|&p| p > 0.5));
    }
}
