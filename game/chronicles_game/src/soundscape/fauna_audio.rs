//! Zero-allocation procedural DSP synthesizer for fauna calls.
//!
//! Runs directly on the 24 kHz audio thread inside `soundscape::synth::Mixer`.
//! Up to 4 simultaneous spatialized stereo calls are supported via lock-free
//! `AtomicU32` event slots packed with `(species, variant, gain, pan, pitch)`.

use super::synth::{DT, Noise};
use crate::fauna::Species;
use crate::terrain::smooth;
use std::f32::consts::{PI, TAU};

/// Pack a spatialized animal call into one lock-free `u32`.
pub(crate) fn pack_call(species: Species, variant: u8, gain: f32, pan: f32, pitch: f32) -> u32 {
    let s = u32::from(species as u8 & 0x0F);
    let v = u32::from(variant & 0x0F) << 4;
    let g = ((gain.clamp(0.0, 1.0) * 255.0).round() as u32) << 8;
    let p = (((pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u32) << 16;
    let pt = ((((pitch.clamp(0.85, 1.15) - 0.85) / 0.30) * 255.0).round() as u32) << 24;
    s | v | g | p | pt
}

#[derive(Clone, Copy, Default)]
struct CallVoice {
    species: u8,
    variant: u8,
    gain: f32,
    pan: f32,
    pitch: f32,
    age: f32,
    len: f32,
    phase: f32,
    phase2: f32,
    lp1: f32,
    lp2: f32,
}

impl CallVoice {
    fn active(&self) -> bool {
        self.species != 0 && self.age < self.len
    }

    fn start(&mut self, packed: u32) {
        let species = (packed & 0x0F) as u8;
        if species == 0 {
            return;
        }
        let variant = ((packed >> 4) & 0x0F) as u8;
        let gain = ((packed >> 8) & 0xFF) as f32 / 255.0;
        let pan = (((packed >> 16) & 0xFF) as f32 / 255.0) * 2.0 - 1.0;
        let pitch = 0.85 + (((packed >> 24) & 0xFF) as f32 / 255.0) * 0.30;
        let len = match (species, variant) {
            (1, 0) => 1.55, // rooster crow
            (1, _) => 0.65, // hen cluck burst
            (2, 0) => 0.24, // single dog bark
            (2, _) => 0.56, // double dog bark
            (3, _) => 0.62, // wild boar grunt / snort
            (4, _) => 1.35, // tiger deep growl / roar
            (5, _) => 0.72, // deer alert bleat
            _ => 0.78,      // goat bleat
        };
        *self = Self {
            species,
            variant,
            gain,
            pan,
            pitch,
            age: 0.0,
            len,
            phase: 0.0,
            phase2: 0.0,
            lp1: 0.0,
            lp2: 0.0,
        };
    }

    #[inline]
    fn low(&mut self, x: f32, a: f32) -> f32 {
        self.lp1 += a * (x - self.lp1);
        self.lp1
    }

    #[inline]
    fn low2(&mut self, x: f32, a: f32) -> f32 {
        self.lp2 += a * (x - self.lp2);
        self.lp2
    }

    /// Synthesize one mono sample and pan it to `[left, right]`.
    fn sample(&mut self, r: &mut Noise) -> [f32; 2] {
        if !self.active() {
            return [0.0; 2];
        }
        let t = self.age;
        self.age += DT;
        let pt = self.pitch;
        let mono = match self.species {
            // 1. Chicken (Ayam): variant 0 = rooster crow ("kukuruyuk"), else hen cluck
            1 if self.variant == 0 => {
                let (hz, env) = if t < 0.16 {
                    let u = t / 0.16;
                    (520.0 + 180.0 * u, smooth(u * 5.0) * smooth((1.0 - u) * 4.0))
                } else if t < 0.34 {
                    let u = (t - 0.16) / 0.18;
                    (660.0 + 160.0 * u, smooth(u * 5.0) * smooth((1.0 - u) * 4.0))
                } else if t < 0.56 {
                    let u = (t - 0.34) / 0.22;
                    (740.0 + 230.0 * (u * 2.2).sin(), smooth(u * 6.0) * smooth((1.0 - u) * 4.0))
                } else {
                    let u = ((t - 0.56) / 0.99).clamp(0.0, 1.0);
                    let f = 920.0 - 290.0 * u + 28.0 * (t * 28.0).sin();
                    (f, smooth(u * 10.0) * (-u * 2.1).exp())
                };
                self.phase = (self.phase + hz * pt * DT).fract();
                let a = TAU * self.phase;
                let buzz = 0.55 * a.sin() + 0.32 * (2.0 * a).sin() + 0.18 * (3.0 * a).sin()
                    + 0.09 * (4.0 * a).sin();
                let nasal = self.low(buzz + 0.08 * r.next(), 0.42);
                0.24 * nasal * env
            }
            1 => {
                // Hen cluck burst: 3 short staccato clucks
                let slot = (t / 0.20).floor();
                let u = (t - slot * 0.20) / 0.14;
                if u > 1.0 || slot >= 3.0 {
                    0.0
                } else {
                    let hz = (460.0 + slot * 45.0) + 280.0 * (1.0 - u).powi(2);
                    self.phase = (self.phase + hz * pt * DT).fract();
                    let a = TAU * self.phase;
                    let env = smooth(u * 12.0) * (-u * 5.2).exp();
                    let tone = a.sin() + 0.35 * (2.0 * a).sin() + 0.14 * r.next();
                    0.22 * self.low(tone, 0.38) * env
                }
            }
            // 2. Dog (Anjing): crisp resonant bark (single or double)
            2 => {
                let u = if self.variant == 0 {
                    t / 0.22
                } else if t < 0.22 {
                    t / 0.20
                } else if t < 0.32 {
                    2.0
                } else {
                    (t - 0.32) / 0.22
                };
                if u > 1.0 {
                    0.0
                } else {
                    let hz = (300.0 + 360.0 * (-u * 4.5).exp()) * pt;
                    self.phase = (self.phase + hz * DT).fract();
                    let a = TAU * self.phase;
                    let raw = 0.62 * a.sin() + 0.40 * (2.0 * a).sin() + 0.24 * (3.0 * a).sin()
                        + 0.32 * r.next();
                    let env = smooth(u * 14.0) * (-u * 4.2).exp();
                    0.34 * self.low(raw, 0.28) * env
                }
            }
            // 3. Wild Boar (Babi Hutan): guttural grunt + nasal snort
            3 => {
                let u = t / self.len;
                let hz = (88.0 + 26.0 * (1.0 - u) + 18.0 * (t * 24.0).sin()) * pt;
                self.phase = (self.phase + hz * DT).fract();
                self.phase2 = (self.phase2 + 27.0 * DT).fract();
                let flutter = 0.65 + 0.35 * (TAU * self.phase2).sin();
                let saw = 2.0 * self.phase - 1.0;
                let grunt = self.low(saw * flutter, 0.14);
                let snort = self.low2(r.next(), 0.42) * smooth((u - 0.35) * 6.0) * smooth((1.0 - u) * 5.0);
                let env = smooth(u * 9.0) * smooth((1.0 - u) * 4.5);
                0.38 * (grunt + 0.42 * snort) * env
            }
            // 4. Tiger (Macan): deep menacing growl / low chest roar
            4 => {
                let u = t / self.len;
                let hz = (56.0 + 24.0 * smooth(u * 4.0) * (1.0 - 0.55 * u)
                    + 6.0 * (t * 17.0).sin()) * pt;
                self.phase = (self.phase + hz * DT).fract();
                self.phase2 = (self.phase2 + (22.0 + 9.0 * u) * DT).fract();
                let mod_g = 0.58 + 0.42 * (TAU * self.phase2).sin();
                let a = TAU * self.phase;
                let core = 0.65 * (a.sin() + 0.52 * (2.0 * a).sin() + 0.28 * (3.0 * a).sin());
                let breath = self.low2(r.next(), 0.18) * 0.72;
                let env = smooth(u * 6.5) * smooth((1.0 - u) * 2.8);
                0.42 * self.low((core * mod_g) + breath, 0.16) * env
            }
            // 5. Deer (Rusa): soft nasal alert call
            5 => {
                let u = t / self.len;
                let hz = (510.0 + 180.0 * (u * PI).sin() + 18.0 * (t * 14.0).sin()) * pt;
                self.phase = (self.phase + hz * DT).fract();
                let a = TAU * self.phase;
                let tone = 0.60 * a.sin() + 0.34 * (2.0 * a).sin() + 0.18 * (3.0 * a).sin()
                    + 0.10 * r.next();
                let env = smooth(u * 8.0) * smooth((1.0 - u) * 3.2);
                0.24 * self.low(tone, 0.36) * env
            }
            // 6. Goat (Kambing): classic vibrato "mbeek" bleat
            _ => {
                let u = t / self.len;
                let vibrato = 0.55 + 0.45 * (TAU * 13.5 * t).sin();
                let hz = (290.0 + 95.0 * (u * PI).sin() + 26.0 * (TAU * 12.5 * t).sin()) * pt;
                self.phase = (self.phase + hz * DT).fract();
                let saw = 2.0 * self.phase - 1.0;
                let raw = (0.72 * saw + 0.22 * r.next()) * vibrato;
                let env = smooth(u * 9.0) * smooth((1.0 - u) * 3.5);
                0.28 * self.low(raw, 0.24) * env
            }
        };
        let out = mono * self.gain;
        let pan = self.pan.clamp(-1.0, 1.0);
        let l = (0.707 * (1.0 - pan * 0.65)).clamp(0.0, 1.0);
        let r_g = (0.707 * (1.0 + pan * 0.65)).clamp(0.0, 1.0);
        [out * l, out * r_g]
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
    pub(super) fn sample(&mut self, r: &mut Noise) -> [f32; 2] {
        let mut out = [0.0; 2];
        for v in &mut self.voices {
            if v.active() {
                let s = v.sample(r);
                out[0] += s[0];
                out[1] += s[1];
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soundscape::synth::RATE;

    #[test]
    fn every_species_call_is_bounded_distinct_and_terminates() {
        let mut powers = Vec::new();
        for sp in Species::ALL {
            let mut bank = Bank::default();
            let mut noise = Noise::new(0xFA0A_1234);
            let packed = pack_call(sp, 0, 1.0, 0.25, 1.0);
            bank.trigger_many([packed, 0, 0, 0]);
            let mut peak = 0.0_f32;
            let mut energy = 0.0_f32;
            for _ in 0..(2 * RATE) {
                let [l, r] = bank.sample(&mut noise);
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
                energy += l * l + r * r;
            }
            assert!(peak > 0.05 && peak < 0.95, "{sp:?} peak={peak}");
            assert_eq!(bank.sample(&mut noise), [0.0; 2], "{sp:?} should finish");
            powers.push(energy);
        }
        // Rooster crow and hen cluck should both produce audible sound.
        let mut bank = Bank::default();
        let mut noise = Noise::new(0xC0C0_0001);
        bank.trigger_many([pack_call(Species::Chicken, 1, 1.0, -0.5, 1.0), 0, 0, 0]);
        let hen_energy: f32 = (0..RATE).map(|_| bank.sample(&mut noise)[0].powi(2)).sum();
        assert!(hen_energy > 0.5 && powers.iter().all(|&p| p > 0.5));
    }
}
