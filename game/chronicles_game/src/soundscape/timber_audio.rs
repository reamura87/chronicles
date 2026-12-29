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
    HitRock = 7,
    BreakRock = 8,
    TreeThud = 9,
    /// The arm of a trebuchet goes up and the sling lets go.
    SlingThrow = 10,
    /// A stone as heavy as somebody strikes a wall.
    StoneHit = 11,
    /// A house comes down.
    Collapse = 12,
    /// A piece of it lands.
    Debris = 13,
    Scream = 14,
    /// A winch, one tooth on.
    Creak = 15,
    /// A long blade through the air.
    SwordSwing = 16,
    /// Blade on blade.
    SwordClash = 17,
    /// It goes through cloth and into somebody.
    SwordFlesh = 18,
    /// Out of the scabbard.
    SwordDraw = 19,
    /// A horn from the wall, two notes, for all who can hear it.
    WarHorn = 20,
}

impl TimberSfx {
    #[cfg(test)]
    const ALL: [Self; 20] = [
        Self::AxeSwing,
        Self::ChopWood,
        Self::LimbSnap,
        Self::SplitWood,
        Self::TreeFall,
        Self::AxeCleaveNpc,
        Self::HitRock,
        Self::BreakRock,
        Self::TreeThud,
        Self::SlingThrow,
        Self::StoneHit,
        Self::Collapse,
        Self::Debris,
        Self::Scream,
        Self::Creak,
        Self::SwordSwing,
        Self::SwordClash,
        Self::SwordFlesh,
        Self::SwordDraw,
        Self::WarHorn,
    ];
}

/// Pack a spatialized timber/axe SFX trigger into one lock-free `u32`.
pub(crate) fn pack_sfx(sfx: TimberSfx, variant: u8, gain: f32, pan: f32, pitch: f32) -> u32 {
    // The kind has five bits: four at the bottom and one at the top.
    let k = u32::from(sfx as u8 & 0x0F) | u32::from(sfx as u8 >> 4 & 1) << 31;
    let v = u32::from(variant & 0x0F) << 4;
    let g = ((gain.clamp(0.0, 1.0) * 255.0).round() as u32) << 8;
    let p = (((pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u32) << 16;
    let pt = ((((pitch.clamp(0.80, 1.20) - 0.80) / 0.40) * 127.0).round() as u32) << 24;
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
        let kind = (packed & 0x0F | packed >> 31 << 4) as u8;
        if kind == 0 {
            return;
        }
        let variant = ((packed >> 4) & 0x0F) as u8;
        let gain = ((packed >> 8) & 0xFF) as f32 / 255.0;
        let pan = (((packed >> 16) & 0xFF) as f32 / 255.0) * 2.0 - 1.0;
        let pitch = 0.80 + (((packed >> 24) & 0x7F) as f32 / 127.0) * 0.40;
        let len = match kind {
            1 => 0.22, // AxeSwing
            2 => 0.28, // ChopWood
            3 => 0.20, // LimbSnap
            4 => 0.34, // SplitWood
            5 => 2.90, // TreeFall
            6 => 0.36, // AxeCleaveNpc
            7 => 0.30, // HitRock
            8 => 0.75, // BreakRock
            9 => 1.30, // TreeThud
            10 => 2.40, // SlingThrow
            11 => 1.60, // StoneHit
            12 => 3.80, // Collapse
            13 => 0.55, // Debris
            14 => 1.15, // Scream
            15 => 0.34, // Creak
            16 => 0.30, // SwordSwing
            17 => 1.50, // SwordClash
            18 => 0.42, // SwordFlesh
            19 => 0.75, // SwordDraw
            20 => 3.40, // WarHorn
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
            // 5. TreeFall: fibres groan and crack faster and faster, then the
            // crown rushes through the air. The blow on the ground is its own.
            5 => {
                let u = t / self.len;
                let creak_hz = (88.0 + 150.0 * u * u) * pt;
                self.p1 = (self.p1 + creak_hz * DT).fract();
                self.p2 = (self.p2 + (6.0 + 30.0 * u * u) * DT).fract();
                self.p3 = (self.p3 + 2.63 * creak_hz * DT).fract();
                let ratchet = (TAU * self.p2).sin().max(0.0).powi(3);
                let voice = 0.55 * (TAU * self.p1).sin() + 0.22 * (TAU * self.p3).sin();
                let groan = (voice + 0.35 * r.next())
                    * ratchet
                    * smooth(t * 6.0)
                    * smooth((0.80 - u) * 5.0);
                let rush = self.bp(r.next(), 0.05, 0.30)
                    * smooth((u - 0.38) * 2.0)
                    * smooth((1.0 - u) * 7.0);
                0.40 * groan * (0.45 + 0.55 * u) + 0.42 * rush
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
            // 7. HitRock: a hard click, a short bright ring and grit that falls
            7 => {
                self.p1 = (self.p1 + 610.0 * pt * DT).fract();
                self.p2 = (self.p2 + 1490.0 * pt * DT).fract();
                self.p3 = (self.p3 + 2730.0 * pt * DT).fract();
                self.p4 = (self.p4 + 172.0 * pt * DT).fract();
                let ring = 0.34 * (TAU * self.p1).sin() * (-t * 46.0).exp()
                    + 0.24 * (TAU * self.p2).sin() * (-t * 34.0).exp()
                    + 0.12 * (TAU * self.p3).sin() * (-t * 27.0).exp()
                    + 0.46 * (TAU * self.p4).sin() * (-t * 30.0).exp();
                let click = self.bp(r.next(), 0.30, 0.85) * (-t * 120.0).exp() * 1.10;
                let grit = self.lp2(r.next(), 0.60) * smooth(t * 16.0) * (-t * 17.0).exp() * 0.20;
                0.56 * (ring + click + grit)
            }
            // 8. BreakRock: the crack, a low thud, and pieces that come to rest
            8 => {
                self.p1 = (self.p1 + 84.0 * pt * DT).fract();
                self.p2 = (self.p2 + 236.0 * pt * DT).fract();
                let thud = 0.66 * (TAU * self.p1).sin() * (-t * 11.0).exp()
                    + 0.30 * (TAU * self.p2).sin() * (-t * 22.0).exp();
                let crack = self.bp(r.next(), 0.20, 0.80) * (-t * 60.0).exp() * 1.15;
                // Knocks that come closer together and grow fainter.
                let knock = [0.13_f32, 0.24, 0.33, 0.40, 0.46]
                    .iter()
                    .enumerate()
                    .filter(|(_, at)| t > **at)
                    .map(|(k, at)| (-(t - at) * 90.0).exp() * (0.50 - 0.08 * k as f32))
                    .sum::<f32>();
                let tumble = self.lp2(r.next(), 0.50) * knock;
                0.58 * (thud + crack + tumble)
            }
            // 9. TreeThud: a deep blow, breaking twigs and leaves that settle
            9 => {
                let deep_hz = (56.0 - 20.0 * (t / 0.5).min(1.0)) * pt;
                self.p1 = (self.p1 + deep_hz * DT).fract();
                self.p2 = (self.p2 + 121.0 * pt * DT).fract();
                let thud = 0.80 * (TAU * self.p1).sin() * (-t * 6.5).exp()
                    + 0.28 * (TAU * self.p2).sin() * (-t * 14.0).exp();
                let twigs = [0.03_f32, 0.09, 0.14, 0.23, 0.35]
                    .iter()
                    .enumerate()
                    .filter(|(_, at)| t > **at)
                    .map(|(k, at)| (-(t - at) * 75.0).exp() * (0.55 - 0.09 * k as f32))
                    .sum::<f32>();
                let snaps = self.lp2(r.next(), 0.7) * twigs;
                let brush =
                    self.bp(r.next(), 0.08, 0.48) * smooth(t * 14.0) * (-t * 3.6).exp() * 0.55;
                0.60 * (thud + snaps + brush)
            }
            // 10. SlingThrow: beams groan under the box, the arm rushes up,
            // the sling cracks, and the frame rocks to rest.
            10 => {
                let groan_hz = (62. + 46. * t) * pt;
                self.p1 = (self.p1 + groan_hz * DT).fract();
                self.p2 = (self.p2 + (13. + 17. * t) * DT).fract();
                let teeth = (TAU * self.p2).sin().max(0.).powi(3);
                let groan = ((TAU * self.p1).sin() + 0.4 * r.next())
                    * teeth
                    * smooth(t * 9.)
                    * smooth((1.05 - t) * 3.);
                let up = smooth((t - 0.45) * 2.6) * smooth((1.35 - t) * 4.);
                let rush = self.bp(r.next(), 0.03 + 0.05 * up, 0.10 + 0.26 * up) * up;
                let crack = if t > 1.25 {
                    let u = t - 1.25;
                    self.lp2(r.next(), 0.8) * (-u * 60.).exp()
                        + 0.6 * (TAU * 74. * u).sin() * (-u * 7.).exp()
                } else {
                    0.
                };
                0.42 * groan + 0.75 * rush + 0.55 * crack
            }
            // 11. StoneHit: a blow one feels, cracking masonry, and grit.
            11 => {
                let deep_hz = (64. - 26. * (t / 0.4).min(1.)) * pt;
                self.p1 = (self.p1 + deep_hz * DT).fract();
                self.p2 = (self.p2 + 143. * pt * DT).fract();
                let blow = 0.85 * (TAU * self.p1).sin() * (-t * 5.).exp()
                    + 0.35 * (TAU * self.p2).sin() * (-t * 17.).exp();
                let crack = self.bp(r.next(), 0.10, 0.72) * (-t * 26.).exp() * 1.3;
                let knock = [0.09_f32, 0.17, 0.29, 0.38, 0.55, 0.71]
                    .iter()
                    .filter(|at| t > **at)
                    .map(|at| (-(t - at) * 55.).exp() * (0.55 - 0.5 * at))
                    .sum::<f32>();
                let falls = self.lp2(r.next(), 0.42) * (knock + 0.16 * (-t * 2.6).exp());
                0.60 * (blow + crack + falls)
            }
            // 12. Collapse: a long rumble full of single blows, timbers that
            // snap, and stones that go on rolling.
            12 => {
                let u = t / self.len;
                let swell = smooth(t * 3.2) * smooth((1. - u) * 1.9);
                if r.next() > 0.99925 && self.p3 < 0.15 {
                    self.p3 = 0.6 + 0.4 * r.next().abs();
                    self.p4 = 0.;
                }
                self.p3 *= 0.99935;
                self.p4 += DT;
                let low = self.lp(r.next(), 0.022) * 4.2;
                self.p1 = (self.p1 + (39. + 7. * (t * 5.).sin()) * pt * DT).fract();
                let shake = 0.32 * (TAU * self.p1).sin();
                let blow = self.p3 * (TAU * 88. * pt * self.p4).sin() * (-self.p4 * 13.).exp();
                let grit = self.lp2(r.next(), 0.36) * (0.13 + 0.5 * self.p3 * self.p3);
                0.62 * swell * (low + shake + blow + grit)
            }
            // 13. Debris: a dull knock and a little that crumbles off.
            13 => {
                self.p1 = (self.p1 + 118. * pt * DT).fract();
                self.p2 = (self.p2 + 331. * pt * DT).fract();
                let knock = 0.70 * (TAU * self.p1).sin() * (-t * 24.).exp()
                    + 0.24 * (TAU * self.p2).sin() * (-t * 40.).exp();
                let crack = self.bp(r.next(), 0.16, 0.62) * (-t * 62.).exp();
                let crumbs = self.lp2(r.next(), 0.5) * smooth(t * 20.) * (-t * 9.).exp() * 0.24;
                0.58 * (knock + crack + crumbs)
            }
            // 14. Scream: somebody far down the street, high or low by the
            // variant, through a throat that is wide open.
            14 => {
                let u = t / self.len;
                let own = [1., 0.62, 1.22, 0.80][usize::from(self.variant & 3)];
                let bend = (u * 3.4).min(1.) * 0.32 - 0.30 * u * u;
                let hz = 560. * own * self.pitch * (1. + bend + 0.022 * (TAU * 6.4 * t).sin());
                self.p1 = (self.p1 + hz * DT).fract();
                let a = TAU * self.p1;
                // A rough voice: harmonics round the open vowel.
                let voice = 0.5 * a.sin()
                    + 0.42 * (2. * a).sin()
                    + 0.26 * (3. * a).sin()
                    + 0.10 * (5. * a).sin();
                let rough = 1. + 0.35 * self.lp(r.next(), 0.05) * 6.;
                let breath = 0.10 * self.lp2(r.next(), 0.6);
                0.30 * (voice * rough + breath) * smooth(t * 14.) * smooth((1. - u) * 3.)
            }
            // 15. Creak: wood on wood, and the pawl.
            15 => {
                self.p1 = (self.p1 + (150. + 90. * t) * pt * DT).fract();
                self.p2 = (self.p2 + 41. * DT).fract();
                let teeth = (TAU * self.p2).sin().max(0.).powi(2);
                let creak = ((TAU * self.p1).sin() + 0.3 * r.next()) * teeth;
                let pawl = self.lp2(r.next(), 0.75) * (-t * 90.).exp();
                0.34 * creak * smooth(t * 20.) * smooth((self.len - t) * 8.) + 0.6 * pawl
            }
            // 16. SwordSwing: thinner and quicker than an axe, with the hiss of
            // an edge that comes by and goes away again.
            16 => {
                let u = t / self.len;
                let near = (-((u - 0.52) / 0.20).powi(2)).exp();
                let hi_a = (0.10 + 0.46 * near) * pt;
                let air = self.bp(r.next(), 0.40 * hi_a, hi_a.min(0.75));
                let hum_hz = (210. + 260. * near) * pt;
                self.p1 = (self.p1 + hum_hz * DT).fract();
                let hum = 0.10 * (TAU * self.p1).sin() * near;
                (0.95 * air * near + hum) * smooth(u * 5.) * smooth((1. - u) * 4.)
            }
            // 17. SwordClash: a hard blow, then steel that rings with partials
            // that belong to no note, two of them close enough to beat.
            17 => {
                let own = 1. + 0.05 * f32::from(self.variant & 7);
                let base = 742. * own * pt;
                self.p1 = (self.p1 + base * DT).fract();
                self.p2 = (self.p2 + 2.76 * base * DT).fract();
                self.p3 = (self.p3 + 5.40 * base * DT).fract();
                self.p4 = (self.p4 + 5.46 * base * DT).fract();
                let ring = 0.16 * (TAU * self.p1).sin() * (-t * 7.0).exp()
                    + 0.30 * (TAU * self.p2).sin() * (-t * 4.6).exp()
                    + 0.17 * (TAU * self.p3).sin() * (-t * 6.2).exp()
                    + 0.15 * (TAU * self.p4).sin() * (-t * 5.4).exp();
                let blow = self.bp(r.next(), 0.22, 0.88) * (-t * 85.).exp() * 1.7;
                let thud = 0.42 * (TAU * 168. * pt * t).sin() * (-t * 34.).exp();
                // The edges grate along each other before they part.
                let grates = smooth(t * 60.) * (-t * 22.).exp();
                let grate = self.lp2(r.next(), 0.85) * grates * 0.34;
                0.62 * (ring + blow + thud + grate)
            }
            // 18. SwordFlesh: cloth that gives, and a dull wet blow under it.
            18 => {
                let deep_hz = (122. - 50. * (t / 0.12).min(1.)) * pt;
                self.p1 = (self.p1 + deep_hz * DT).fract();
                let blow = 0.92 * (TAU * self.p1).sin() * (-t * 15.).exp();
                let rip = self.bp(r.next(), 0.16, 0.62) * (-t * 38.).exp() * 0.85;
                let wet = self.lp2(r.next(), 0.26)
                    * smooth((t - 0.03) * 30.)
                    * (-(t - 0.03).max(0.) * 15.).exp()
                    * 1.05;
                0.66 * (blow + rip + wet)
            }
            // 19. SwordDraw: steel along the mouth of the scabbard, higher and
            // higher, and it sings when it is free.
            19 => {
                let u = (t / 0.34).min(1.);
                let slides = smooth(t * 16.) * smooth((0.40 - t) * 12.);
                let hi_a = 0.22 + 0.50 * u;
                let scrape = self.bp(r.next(), 0.5 * hi_a, hi_a) * slides;
                self.p1 = (self.p1 + (1650. + 900. * u) * pt * DT).fract();
                self.p2 = (self.p2 + 4210. * pt * DT).fract();
                let free = smooth((t - 0.30) * 18.) * (-(t - 0.30).max(0.) * 8.).exp();
                let sings = 0.20 * (TAU * self.p1).sin() * (0.35 * slides + free)
                    + 0.13 * (TAU * self.p2).sin() * free;
                0.85 * scrape + sings
            }
            // 20. WarHorn: an ox horn. The low note, then the fifth over it,
            // each with a breath before it and a rasp while it is loud.
            20 => {
                let second = t > 1.15;
                let (on, off) = if second { (1.22, 3.30) } else { (0., 1.10) };
                let u = t - on;
                let swell = smooth(u * 7.) * smooth((off - t) * 6.);
                let scoop = 1. - 0.06 * (-u.max(0.) * 14.).exp();
                let hz = if second { 220.5 } else { 147. };
                let shakes = 1. + 0.004 * (TAU * 5.2 * t).sin() * smooth(u * 1.6);
                self.p1 = (self.p1 + hz * scoop * shakes * pt * DT).fract();
                let mut tone = 0.;
                for (k, much) in [0.55, 0.42, 0.34, 0.20, 0.12, 0.07].into_iter().enumerate() {
                    // The brighter ones come with the breath.
                    let bright = swell.powf(1. + 0.7 * k as f32);
                    tone += much * bright * (TAU * self.p1 * (k + 1) as f32).sin();
                }
                let breath = self.lp2(r.next(), 0.30) * 0.10 * swell;
                0.62 * tone * swell.max(0.).sqrt() + breath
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

/// Fixed 8-voice polyphonic SFX bank owned by `soundscape::synth::Mixer`.
#[derive(Default)]
pub(super) struct Bank {
    voices: [SfxVoice; 8],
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
            for _ in 0..(4 * RATE) {
                let [l, r] = bank.sample(&mut noise);
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
                energy += l * l + r * r;
            }
            assert!(peak > 0.04 && peak < 0.96, "{sfx:?} peak={peak}");
            assert!(energy > 0.2, "{sfx:?} energy={energy}");
            assert_eq!(
                bank.sample(&mut noise),
                [0.0; 2],
                "{sfx:?} should terminate"
            );
            energies.push(energy);
        }
        assert!(energies.len() == TimberSfx::ALL.len());
    }
}
