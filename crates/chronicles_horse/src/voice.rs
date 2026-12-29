//! What a horse and what it draws sound like, worked out sample by sample.
//!
//! A whinny is two voices at once: the folds of the larynx near 200 Hz, and
//! a whistle in it above 1000 Hz that rises and falls by itself (Briefer and
//! others, Scientific Reports 2015, 5, 9989). A nicker has the first alone,
//! in pulses, through a closed mouth.
use crate::{lerp, signed, smooth, unit};
use std::f32::consts::TAU;

pub const RATE: usize = 24_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Call {
    Whinny,
    /// Low and friendly.
    Nicker,
    /// Air blown out through the nose.
    Snort,
    /// The same with the lips left loose.
    Blow,
    /// Shrill, from a horse that rears.
    Squeal,
}

impl Call {
    pub const ALL: [Self; 5] = [
        Self::Whinny,
        Self::Nicker,
        Self::Snort,
        Self::Blow,
        Self::Squeal,
    ];
    pub const fn long(self) -> f32 {
        match self {
            Self::Whinny => 1.75,
            Self::Nicker => 0.95,
            Self::Snort => 0.85,
            Self::Blow => 1.15,
            Self::Squeal => 0.70,
        }
    }
    /// How far the mouth opens at a moment of it, 0 to 1.
    pub fn open(self, t: f32) -> f32 {
        let s = t / self.long();
        if !(0. ..1.).contains(&s) {
            return 0.;
        }
        let (most, up, down) = match self {
            Self::Whinny => (1., 0.10, 0.45),
            Self::Squeal => (0.8, 0.12, 0.35),
            Self::Nicker => (0.10, 0.2, 0.4),
            Self::Blow => (0.14, 0.1, 0.5),
            Self::Snort => (0.05, 0.1, 0.5),
        };
        most * smooth(s / up) * smooth((1. - s) / down)
    }
}

/// White noise from a counter.
struct Hiss(u64);
impl Hiss {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        signed(0x4055, self.0)
    }
}

/// Two poles that ring at one pitch.
#[derive(Clone, Copy, Default)]
struct Ring {
    a: f32,
    b: f32,
    x: [f32; 2],
    gain: f32,
}
impl Ring {
    fn new(hz: f32, wide: f32) -> Self {
        let r = (-std::f32::consts::PI * wide / RATE as f32).exp();
        let w = TAU * hz / RATE as f32;
        Self {
            a: 2. * r * w.cos(),
            b: -r * r,
            x: [0.; 2],
            gain: (1. - r * r) * w.sin().max(0.05),
        }
    }
    fn tune(&mut self, hz: f32, wide: f32) {
        let x = self.x;
        *self = Self {
            x,
            ..Self::new(hz, wide)
        };
    }
    fn go(&mut self, v: f32) -> f32 {
        let y = v * self.gain + self.a * self.x[0] + self.b * self.x[1];
        self.x = [y, self.x[0]];
        y
    }
}

/// Through points of (time from 0 to 1, value).
fn along(line: &[(f32, f32)], s: f32) -> f32 {
    for w in line.windows(2) {
        if s <= w[1].0 {
            return lerp(w[0].1, w[1].1, smooth((s - w[0].0) / (w[1].0 - w[0].0)));
        }
    }
    line[line.len() - 1].1
}

/// Brings the loudest moment to `peak` and takes away what does not swing.
fn level(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    let (mut last, mut out) = (0., 0.);
    for x in &mut v {
        out = 0.992 * (out + *x - last);
        last = *x;
        *x = out;
    }
    let most = v.iter().fold(1e-6_f32, |a, x| a.max(x.abs()));
    let n = v.len();
    for (i, x) in v.iter_mut().enumerate() {
        let edge = (i.min(n - 1 - i) as f32 / 120.).min(1.);
        *x *= peak / most * edge;
    }
    v
}

pub fn call(kind: Call, seed: u64) -> Vec<f32> {
    let n = (kind.long() * RATE as f32) as usize;
    let dt = 1. / RATE as f32;
    let mut hiss = Hiss(seed.wrapping_mul(7919));
    let own = lerp(0.94, 1.07, unit(seed, 50));
    match kind {
        Call::Whinny | Call::Squeal => {
            let squeal = kind == Call::Squeal;
            let mut out = Vec::with_capacity(n);
            // Throat, mouth and nose of a head sixty centimetres long.
            let mut forms = [
                Ring::new(620., 160.),
                Ring::new(1350., 240.),
                Ring::new(2500., 380.),
                Ring::new(3700., 600.),
            ];
            let mut air = Ring::new(2900., 2200.);
            let (mut low, mut high, mut slow) = (0_f32, 0_f32, 0_f32);
            for i in 0..n {
                let t = i as f32 * dt;
                let s = i as f32 / n as f32;
                // It sets in high, holds, and falls away in shakes.
                let whistle = if squeal {
                    along(&[(0., 1500.), (0.2, 2050.), (0.6, 1900.), (1., 1250.)], s)
                } else {
                    along(
                        &[
                            (0., 900.),
                            (0.09, 1560.),
                            (0.32, 1720.),
                            (0.60, 1380.),
                            (0.85, 1010.),
                            (1., 760.),
                        ],
                        s,
                    )
                } * own;
                let voice = if squeal {
                    along(&[(0., 430.), (0.3, 620.), (1., 380.)], s)
                } else {
                    along(
                        &[
                            (0., 230.),
                            (0.12, 335.),
                            (0.35, 350.),
                            (0.65, 265.),
                            (1., 165.),
                        ],
                        s,
                    )
                } * own;
                slow += 0.004 * (hiss.next() - slow);
                let shakes = if squeal {
                    0.25
                } else {
                    smooth((s - 0.22) / 0.35)
                };
                let rate = lerp(12.5, 9.0, s);
                let beat = (TAU * rate * t).sin();
                let bend = 1. + 0.045 * shakes * beat + 0.9 * slow;
                low = (low + voice * bend * dt).fract();
                high = (high + whistle * (1. + 0.028 * shakes * beat + 0.5 * slow) * dt).fract();
                // The folds clap shut once a round, roughly.
                let open = if low < 0.62 {
                    (std::f32::consts::PI * low / 0.62).sin().powi(2)
                } else {
                    0.
                };
                let rough = 1. + 0.32 * hiss.next() * (0.5 + 0.5 * shakes);
                let mut folds = (open - 0.31) * rough;
                // Now and then every other round is weaker.
                folds *=
                    1. - 0.25 * ((low * 0.5 + (t * voice * 0.5).floor() * 0.5).fract() - 0.5).abs();
                let tone = (TAU * high).sin() + 0.22 * (2. * TAU * high).sin();
                let loud = if squeal {
                    smooth(s / 0.05) * smooth((1. - s) / 0.30)
                } else {
                    smooth(s / 0.06)
                        * along(
                            &[(0., 0.8), (0.25, 1.), (0.6, 0.72), (0.85, 0.36), (1., 0.)],
                            s,
                        )
                };
                let pulse = 1. - 0.62 * shakes * (0.5 + 0.5 * beat).powf(1.4);
                let mouth = kind.open(t);
                forms[0].tune(lerp(430., 760., mouth), 170.);
                forms[1].tune(lerp(1150., 1500., mouth), 250.);
                let body = forms[0].go(folds) * 5.0
                    + forms[1].go(folds) * 6.5
                    + forms[2].go(folds) * 5.0
                    + forms[3].go(folds) * 3.0;
                let breath = air.go(hiss.next()) * (0.45 + 0.5 * open) * 1.6;
                out.push(
                    loud * pulse
                        * (body * 1.35 + tone * if squeal { 0.30 } else { 0.165 } + breath * 0.32),
                );
            }
            level(out, 0.85)
        }
        Call::Nicker => {
            let mut out = Vec::with_capacity(n);
            let mut forms = [
                Ring::new(260., 90.),
                Ring::new(640., 160.),
                Ring::new(1250., 300.),
            ];
            let mut low = 0_f32;
            let mut nose = Ring::new(900., 900.);
            for i in 0..n {
                let t = i as f32 * dt;
                let s = i as f32 / n as f32;
                let voice = along(&[(0., 92.), (0.3, 118.), (0.7, 104.), (1., 78.)], s) * own;
                low = (low + voice * (1. + 0.02 * hiss.next()) * dt).fract();
                let open = if low < 0.55 {
                    (std::f32::consts::PI * low / 0.55).sin().powi(3)
                } else {
                    0.
                };
                // Short puffs, about thirteen a second.
                let p = (t * lerp(14.5, 11., s)).fract();
                let puff = smooth(p / 0.18) * (1. - smooth((p - 0.25) / 0.6));
                let loud = smooth(s / 0.10) * smooth((1. - s) / 0.45) * (0.16 + 0.84 * puff);
                let folds = open * (1. + 0.25 * hiss.next()) - 0.2;
                let v =
                    forms[0].go(folds) * 9. + forms[1].go(folds) * 6. + forms[2].go(folds) * 2.6;
                out.push(loud * (v + 0.35 * nose.go(hiss.next()) * open));
            }
            level(out, 0.62)
        }
        Call::Snort | Call::Blow => {
            let blow = kind == Call::Blow;
            let mut out = Vec::with_capacity(n);
            let mut pipes = [
                Ring::new(420., 380.),
                Ring::new(1150., 700.),
                Ring::new(2600., 1800.),
            ];
            for i in 0..n {
                let t = i as f32 * dt;
                let s = i as f32 / n as f32;
                // Nostrils or lips flap in the stream.
                let rate = if blow {
                    lerp(27., 17., s)
                } else {
                    lerp(46., 24., s)
                } * own;
                let p = (rate * t + 0.12 * (t * 31.).sin()).fract();
                let flap = if p < 0.45 {
                    (std::f32::consts::PI * p / 0.45).sin()
                } else {
                    0.
                };
                let much = if blow {
                    0.90
                } else {
                    smooth((s - 0.10) * 3.) * 0.78
                };
                let wind = hiss.next();
                let loud =
                    smooth(s / if blow { 0.05 } else { 0.03 }) * smooth((1. - s) / 0.7).powf(1.2);
                let air = wind * (1. - much + much * flap);
                let thump = flap * much * if blow { 0.42 } else { 0.20 };
                let v = pipes[0].go(air + thump) * 2.6
                    + pipes[1].go(air) * 2.4
                    + pipes[2].go(air) * if blow { 1.0 } else { 2.0 };
                out.push(loud * v);
            }
            level(out, if blow { 0.55 } else { 0.66 })
        }
    }
}

/// What a hoof comes down on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Floor {
    Turf,
    Earth,
    Stone,
    Wood,
    Water,
}

impl Floor {
    pub const ALL: [Self; 5] = [
        Self::Turf,
        Self::Earth,
        Self::Stone,
        Self::Wood,
        Self::Water,
    ];
}

/// One hoof coming down: the horn, what it meets, and what flies up.
pub fn hoof(floor: Floor, seed: u64) -> Vec<f32> {
    let long = match floor {
        Floor::Turf => 0.20,
        Floor::Earth | Floor::Stone => 0.19,
        Floor::Wood => 0.26,
        Floor::Water => 0.34,
    };
    let n = (long * RATE as f32) as usize;
    let own = |k: u64, by: f32| 1. + by * signed(seed, k);
    // Pitch, how long it rings, how loud.
    let rings: &[(f32, f32, f32)] = match floor {
        Floor::Turf => &[(72., 0.045, 1.), (145., 0.022, 0.35)],
        Floor::Earth => &[(95., 0.036, 1.), (210., 0.018, 0.55), (620., 0.007, 0.16)],
        Floor::Stone => &[
            (180., 0.018, 0.5),
            (880., 0.016, 0.85),
            (1430., 0.013, 0.7),
            (2250., 0.008, 0.45),
            (3400., 0.005, 0.25),
        ],
        Floor::Wood => &[
            (110., 0.060, 1.),
            (235., 0.040, 0.75),
            (520., 0.020, 0.5),
            (1100., 0.009, 0.25),
        ],
        Floor::Water => &[(120., 0.030, 0.5), (430., 0.030, 0.25)],
    };
    let mut hiss = Hiss(seed.wrapping_mul(104_729));
    let (mut dull, mut last) = (0., 0.);
    let (soft, grit, fade) = match floor {
        Floor::Turf => (0.10, 0.34, 0.045),
        Floor::Earth => (0.22, 0.30, 0.030),
        Floor::Stone => (0.55, 0.16, 0.010),
        Floor::Wood => (0.30, 0.14, 0.014),
        Floor::Water => (0.42, 0.95, 0.110),
    };
    let scuff = 0.018 + 0.016 * unit(seed, 9);
    let v = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let mut x = 0.;
            for (k, &(hz, ring, loud)) in rings.iter().enumerate() {
                let k = k as u64;
                x += loud
                    * own(20 + k, 0.35)
                    * (TAU * hz * own(k, 0.09) * t).sin()
                    * (-t / (ring * own(40 + k, 0.2))).exp();
            }
            // Toe after heel, a moment later.
            let late = t - scuff;
            if late > 0. {
                x += 0.45 * (TAU * rings[1].0 * 1.12 * late).sin() * (-late / 0.012).exp();
            }
            dull += soft * (hiss.next() - dull);
            let bright = dull - 0.4 * last;
            last = dull;
            let grains = if floor == Floor::Water {
                smooth(t / 0.012)
            } else {
                1.
            };
            x + grit * 2.2 * bright * grains * (-t / fade).exp()
        })
        .collect();
    level(
        v,
        match floor {
            Floor::Stone => 0.80,
            Floor::Wood => 0.85,
            Floor::Water => 0.60,
            _ => 0.75,
        },
    )
}

/// A second and a half of wheels that can be played round and round: iron
/// tyres on the ground, and the axles and boards complaining.
pub fn wheels(hard: bool) -> Vec<f32> {
    let n = RATE * 3 / 2;
    let over = RATE / 5;
    let mut hiss = Hiss(if hard { 77 } else { 78 });
    let mut rumble = [
        Ring::new(58., 40.),
        Ring::new(130., 80.),
        Ring::new(420., 300.),
        Ring::new(1500., 1100.),
    ];
    let mut wood = [
        Ring::new(310., 14.),
        Ring::new(540., 18.),
        Ring::new(830., 25.),
    ];
    let mut made: Vec<f32> = (0..n + over)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let x = hiss.next();
            let bumps = (0.55 + 0.45 * crate::wander(3, 1, f64::from(t) * 9.))
                * (0.7 + 0.3 * crate::wander(3, 2, f64::from(t) * 23.));
            let mut v = rumble[0].go(x) * 5.
                + rumble[1].go(x) * 3.5
                + rumble[2].go(x) * if hard { 1.6 } else { 0.9 };
            v += rumble[3].go(x) * if hard { 0.75 } else { 0.22 };
            // A board slips a little at a time.
            let slip = unit(9, (t * 160.) as u64) > 0.93 && (t * 160.).fract() < 0.03;
            let knock = if slip { 1. } else { 0. };
            let creak = wood[0].go(knock) + wood[1].go(knock) + 0.6 * wood[2].go(knock);
            v * bumps + creak * 9.
        })
        .collect();
    // The end runs into the beginning.
    for i in 0..over {
        let t = i as f32 / over as f32;
        made[i] = made[i] * t.sqrt() + made[n + i] * (1. - t).sqrt();
    }
    made.truncate(n);
    let most = made.iter().fold(1e-6_f32, |a, x| a.max(x.abs()));
    made.iter_mut().for_each(|x| *x *= 0.6 / most);
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How strong one pitch is in a sound.
    fn at(v: &[f32], hz: f32) -> f32 {
        let (mut c, mut s) = (0., 0.);
        for (i, x) in v.iter().enumerate() {
            let a = TAU * hz * i as f32 / RATE as f32;
            c += x * a.cos();
            s += x * a.sin();
        }
        (c * c + s * s).sqrt() / v.len() as f32
    }
    fn band(v: &[f32], from: f32, to: f32) -> f32 {
        (0..60)
            .map(|i| at(v, lerp(from, to, i as f32 / 60.)).powi(2))
            .sum::<f32>()
            .sqrt()
    }

    #[test]
    fn every_sound_is_clean_and_fades_away() {
        let mut all: Vec<Vec<f32>> = Call::ALL
            .iter()
            .flat_map(|c| (0..3).map(|s| call(*c, s)))
            .collect();
        all.extend(Floor::ALL.iter().flat_map(|f| (0..3).map(|s| hoof(*f, s))));
        for v in &all {
            assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 0.9));
            assert!(v[0].abs() < 0.02 && v[v.len() - 1].abs() < 0.02);
            let loud = v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32;
            assert!(loud.sqrt() > 0.02, "{loud}");
        }
        assert_eq!(call(Call::Whinny, 4), call(Call::Whinny, 4));
    }

    #[test]
    fn a_whinny_has_two_voices_and_a_nicker_one() {
        let w = call(Call::Whinny, 1);
        let mid = &w[RATE / 4..RATE * 3 / 4];
        assert!(band(mid, 200., 420.) > 1e-4);
        assert!(band(mid, 1400., 1900.) > 2. * band(mid, 4500., 5000.));
        let k = call(Call::Nicker, 1);
        assert!(band(&k, 90., 700.) > 8. * band(&k, 1500., 2100.));
    }

    #[test]
    fn stone_rings_higher_than_turf() {
        let [a, b] = [Floor::Turf, Floor::Stone].map(|f| hoof(f, 2));
        assert!(band(&a, 50., 200.) > 4. * band(&a, 800., 2400.));
        assert!(band(&b, 800., 2400.) > band(&b, 50., 160.));
    }

    #[test]
    fn wheels_go_round_without_a_seam() {
        for hard in [true, false] {
            let v = wheels(hard);
            let step = (v[0] - v[v.len() - 1]).abs();
            let most = v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f32::max);
            assert!(step <= most * 1.05, "{step} of {most}");
        }
    }
}
