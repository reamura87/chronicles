//! Zero-allocation procedural DSP synthesizer for woodcutting & axe combat SFX.
//!
//! Runs directly on the 24 kHz audio thread inside `soundscape::synth::Mixer`.
//! Up to 4 simultaneous spatialized stereo SFX voices are triggered via
//! lock-free `AtomicU32` event slots packed with `(kind, variant, gain, pan, pitch)`.

use super::synth::{DT, Noise};
use crate::terrain::smooth;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum TimberSfx {
    AxeSwing = 1,
    ChopWood = 2,
    LimbSnap = 3,
    SplitWood = 4,
    TreeFall = 5,
    AxeCleaveNpc = 6,
}

impl TimberSfx {
    #[cfg(test)]
    const ALL: [Self; 6] = [
        Self::AxeSwing,
        Self::ChopWood,
        Self::LimbSnap,
        Self::SplitWood,
        Self::TreeFall,
        Self::AxeCleaveNpc,
    ];
}

/// Pack a spatialized timber/axe SFX trigger into one lock-free `u32`.
pub(crate) fn pack_sfx(sfx: TimberSfx, variant: u8, gain: f32, pan: f32, pitch: f32) -> u32 {
    let k = u32::from(sfx as u8 & 0x0F);
    let v = u32::from(variant & 0x0F) << 4;
    let g = ((gain.clamp(0.0, 1.0) * 255.0).round() as u32) << 8;
    let p = (((pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u32) << 16;
    let pt = ((((pitch.clamp(0.80, 1.20) - 0.80) / 0.40) * 255.0).round() as u32) << 24;
    k | v | g | p | pt
}

#[derive(Clone, Copy, Default)]
struct SfxVoice {
    kind: u8,
    variant: u8,
    gain: f32,
    pan: f32,
    pitch: f32,
    age: f32,
    len: f32,
    p1: f32,
    p2: f32,
    p3: f32,
    p4: f32,
    lp1: f32,
    lp2: f32,
    hp1: f32,
}

impl SfxVoice {
    fn active(&self) -> bool {
        self.kind != 0 && self.age < self.len
    }

    fn start(&mut self, packed: u32) {
        let kind = (packed & 0x0F) as u8;
        if kind == 0 {
            return;
        }
        let variant = ((packed >> 4) & 0x0F) as u8;
        let gain = ((packed >> 8) & 0xFF) as f32 / 255.0;
        let pan = (((packed >> 16) & 0xFF) as f32 / 255.0) * 2.0 - 1.0;
        let pitch = 0.80 + (((packed >> 24) & 0xFF) as f32 / 255.0) * 0.40;
        let len = match kind {
            1 => 0.22, // AxeSwing
            2 => 0.28, // ChopWood
            3 => 0.20, // LimbSnap
            4 => 0.34, // SplitWood
            5 => 1.65, // TreeFall
            6 => 0.36, // AxeCleaveNpc
            _ => 0.20,
        };
        *self = Self {
            kind,
            variant,
            gain,
            pan,
            pitch,
            age: 0.0,
            len,
            ..Self::default()
        };
    }

    #[inline]
    fn lp(&mut self, x: f32, a: f32) -> f32 {
        self.lp1 += a * (x - self.lp1);
        self.lp1
    }

    #[inline]
    fn lp2(&mut self, x: f32, a: f32) -> f32 {
        self.lp2 += a * (x - self.lp2);
        self.lp2
    }

    #[inline]
    fn bp(&mut self, x: f32, lo_a: f32, hi_a: f32) -> f32 {
        let hi = self.lp(x, hi_a);
        self.hp1 += lo_a * (hi - self.hp1);
        hi - self.hp1
    }

    fn sample(&mut self, r: &mut Noise) -> [f32; 2] {
        if !self.active() {
            return [0.0; 2];
        }
        let t = self.age;
        self.age += DT;
        let pt = self.pitch * (1.0 + 0.04 * f32::from(self.variant & 3) - 0.06);
        let mono = match self.kind {
            // 1. AxeSwing: crisp sweeping air whoosh
            1 => {
                let u = t / self.len;
                let sweep = (u * std::f32::consts::PI).sin();
                let hi_a = (0.09 + 0.24 * sweep).clamp(0.05, 0.45);
                let lo_a = (hi_a * 0.32).clamp(0.02, 0.22);
                let whoosh = self.bp(r.next(), lo_a, hi_a);
                let env = smooth(u * 4.2) * smooth((1.0 - u) * 2.8);
                0.42 * whoosh * env
            }
            // 2. ChopWood: sharp woody crack + 4 damped wooden modal resonators + splinters
            2 => {
                self.p1 = (self.p1 + 145.0 * pt * DT).fract();
                self.p2 = (self.p2 + 275.0 * pt * DT).fract();
                self.p3 = (self.p3 + 460.0 * pt * DT).fract();
                self.p4 = (self.p4 + 740.0 * pt * DT).fract();
                let modal = 0.52 * (TAU * self.p1).sin() * (-t * 16.0).exp()
                    + 0.30 * (TAU * self.p2).sin() * (-t * 24.0).exp()
                    + 0.22 * (TAU * self.p3).sin() * (-t * 36.0).exp()
                    + 0.14 * (TAU * self.p4).sin() * (-t * 52.0).exp();
                let crack_env = (-t * 95.0).exp();
                let crack = self.bp(r.next(), 0.14, 0.58) * crack_env * 1.15;
                let splinter = if t > 0.018 && t < 0.075 {
                    self.lp2(r.next(), 0.72) * (-((t - 0.018) * 58.0)).exp() * 0.22
                } else {
                    0.0
                };
                0.55 * (modal + crack + splinter)
            }
            // 3. LimbSnap: snappy bright twig break + woody pop
            3 => {
                self.p1 = (self.p1 + 340.0 * pt * DT).fract();
                self.p2 = (self.p2 + 620.0 * pt * DT).fract();
                let pop = 0.40 * (TAU * self.p1).sin() * (-t * 32.0).exp()
                    + 0.26 * (TAU * self.p2).sin() * (-t * 48.0).exp();
                let snap = self.bp(r.next(), 0.24, 0.78) * (-t * 72.0).exp() * 1.05;
                let tail = if t > 0.04 && t < 0.14 {
                    self.lp2(r.next(), 0.65) * (-((t - 0.04) * 42.0)).exp() * 0.16
                } else {
                    0.0
                };
                0.52 * (pop + snap + tail)
            }
            // 4. SplitWood: heavy low thud + dual-burst longitudinal fiber crack
            4 => {
                self.p1 = (self.p1 + 112.0 * pt * DT).fract();
                self.p2 = (self.p2 + 230.0 * pt * DT).fract();
                self.p3 = (self.p3 + 520.0 * pt * DT).fract();
                let thud = 0.64 * (TAU * self.p1).sin() * (-t * 14.0).exp()
                    + 0.28 * (TAU * self.p2).sin() * (-t * 24.0).exp()
                    + 0.18 * (TAU * self.p3).sin() * (-t * 44.0).exp();
                let crack1 = self.bp(r.next(), 0.16, 0.68) * (-t * 82.0).exp() * 0.95;
                let crack2 = if t > 0.055 {
                    let u = t - 0.055;
                    self.lp2(r.next(), 0.62) * (-u * 38.0).exp() * 0.42
                } else {
                    0.0
                };
                0.56 * (thud + crack1 + crack2)
            }
            // 5. TreeFall: accelerating trunk creaks (0..1.05s) -> ground thud + leaf rustle
            5 => {
                if t < 1.05 {
                    let u = t / 1.05;
                    let creak_hz = (95.0 + 185.0 * u * u) * pt;
                    self.p1 = (self.p1 + creak_hz * DT).fract();
                    self.p2 = (self.p2 + (14.0 + 26.0 * u) * DT).fract();
                    let ratchet = (TAU * self.p2).sin().max(0.0).powi(2);
                    let groans = self.lp(
                        (0.65 * (TAU * self.p1).sin() + 0.35 * r.next()) * ratchet,
                        0.28,
                    );
                    let env = smooth(u * 4.0) * (0.25 + 0.75 * u);
                    0.34 * groans * env
                } else {
                    let u = t - 1.05;
                    let thud_hz = (58.0 - 24.0 * (u / 0.6).min(1.0)) * pt;
                    self.p1 = (self.p1 + thud_hz * DT).fract();
                    self.p2 = (self.p2 + 128.0 * pt * DT).fract();
                    let thud = 0.78 * (TAU * self.p1).sin() * (-u * 7.5).exp()
                        + 0.25 * (TAU * self.p2).sin() * (-u * 14.0).exp();
                    let brush = self.bp(r.next(), 0.08, 0.48)
                        * smooth(u * 14.0)
                        * (-u * 3.8).exp()
                        * 0.55;
                    0.62 * (thud + brush)
                }
            }
            // 6. AxeCleaveNpc: heavy cleave thud + wet transient + subtle steel ring
            6 => {
                self.p1 = (self.p1 + 92.0 * pt * DT).fract();
                self.p2 = (self.p2 + 190.0 * pt * DT).fract();
                self.p3 = (self.p3 + 1850.0 * pt * DT).fract();
                let thud = 0.72 * (TAU * self.p1).sin() * (-t * 15.0).exp()
                    + 0.28 * (TAU * self.p2).sin() * (-t * 28.0).exp();
                let wet = self.lp(r.next(), 0.34) * (-t * 26.0).exp() * 0.65;
                let ring = 0.085 * (TAU * self.p3).sin() * (-t * 11.5).exp();
                0.60 * (thud + wet + ring)
            }
            _ => 0.0,
        };
        let fade = smooth((self.len - t) * 45.0);
        let g = (mono * self.gain * fade).clamp(-0.92, 0.92);
        let pan = self.pan.clamp(-1.0, 1.0);
        let l = g * (0.72 - 0.28 * pan);
        let rr = g * (0.72 + 0.28 * pan);
        [l, rr]
    }
}

/// Fixed 4-voice polyphonic timber/axe SFX bank owned by `soundscape::synth::Mixer`.
#[derive(Default)]
pub(super) struct Bank {
    voices: [SfxVoice; 4],
    next_slot: usize,
}

impl Bank {
    pub(super) fn trigger_many(&mut self, events: [u32; 4]) {
        for packed in events {
            if packed == 0 {
                continue;
            }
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
    fn every_timber_sfx_is_bounded_audible_and_terminates() {
        let mut energies = Vec::new();
        for sfx in TimberSfx::ALL {
            let mut bank = Bank::default();
            let mut noise = Noise::new(0x71AB_BEEF);
            bank.trigger_many([pack_sfx(sfx, 0, 1.0, 0.2, 1.0), 0, 0, 0]);
            let mut peak = 0.0_f32;
            let mut energy = 0.0_f32;
            for _ in 0..(2 * RATE) {
                let [l, r] = bank.sample(&mut noise);
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
                energy += l * l + r * r;
            }
            assert!(peak > 0.04 && peak < 0.96, "{sfx:?} peak={peak}");
            assert!(energy > 0.2, "{sfx:?} energy={energy}");
            assert_eq!(bank.sample(&mut noise), [0.0; 2], "{sfx:?} should terminate");
            energies.push(energy);
        }
        assert!(energies.len() == 6);
    }
}
