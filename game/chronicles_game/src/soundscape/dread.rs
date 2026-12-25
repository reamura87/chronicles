//! What a killing sounds like, and what stays in the ears of whoever did it:
//! their own heart and breath, a hum that never finds its note, a ringing,
//! and now and then something like metal that is far away. Like the rest it
//! is all made as it is heard.
use super::synth::{DT, Filter, Noise};
use super::*;
use std::f32::consts::TAU;

/// What can happen, one bit each, so that two at once are both heard.
pub(super) const STAB: u32 = 1;
pub(super) const DRAW: u32 = 2;
pub(super) const FALL: u32 = 4;
pub(super) const LUB: u32 = 8;
pub(super) const DUB: u32 = 16;
const HITS: usize = 5;

/// The hum: notes that lie too close together, in hertz.
const HUM: [f32; 4] = [36.7, 38.9, 55.0, 77.8];
/// Partials of something struck that is not a bell.
const METAL: [f32; 5] = [211., 347., 562., 911., 1384.];

pub(super) struct Dread {
    since: [f32; HITS],
    hum: [f32; 4],
    ring: [f32; 2],
    metal: [f32; 5],
    /// Until the next of the far sounds, and how long that one has gone on.
    wait: f32,
    far: f32,
    clock: f32,
    dark: Filter,
    breath: [Filter; 2],
    wet: [Filter; 2],
    slide: [Filter; 2],
    thud: Filter,
}

impl Default for Dread {
    fn default() -> Self {
        Self {
            since: [f32::INFINITY; HITS],
            hum: [0.; 4],
            ring: [0.; 2],
            metal: [0.; 5],
            wait: 2.2,
            far: f32::INFINITY,
            clock: 0.,
            dark: default(),
            breath: default(),
            wet: default(),
            slide: default(),
            thud: default(),
        }
    }
}

impl Dread {
    pub(super) fn happen(&mut self, what: u32) {
        for (k, t) in self.since.iter_mut().enumerate() {
            if what & (1 << k) != 0 {
                *t = 0.;
            }
        }
    }

    /// What is heard in the middle, and what only at the sides.
    pub(super) fn sample(&mut self, r: &mut Noise, much: f32) -> [f32; 2] {
        let t = self.since;
        for t in &mut self.since {
            *t += DT;
        }
        let mut mid = 0.;
        let mut side = 0.;
        let [stab, draw, fall, lub, dub] = t;
        if stab < 0.5 {
            // A dull blow, and cloth and something wet that give way.
            let blow = (TAU * (96. * stab - 90. * stab * stab)).sin() * (-stab * 24.).exp();
            let low = self.wet[0].low(r.next(), 0.16);
            let give = low - self.wet[1].low(low, 0.030);
            let late = (stab - 0.035).max(0.);
            mid += 0.55 * blow * smooth(stab * 400.)
                + 1.25 * give * (-stab * 30.).exp()
                + 1.05 * give * smooth(late * 60.) * (-late * 17.).exp();
        }
        if draw < 0.7 {
            // The blade comes out: a slide, and a thin tone of steel.
            let high = r.next() - self.slide[0].low(r.next(), 0.5);
            let slide = self.slide[1].low(high, 0.55);
            let swell = smooth(draw * 14.) * smooth((0.26 - draw) * 7.);
            let steel = (TAU * draw * 2870.).sin() + 0.6 * (TAU * draw * 4310.).sin();
            mid += 0.13 * slide * swell + 0.020 * steel * swell.max((-draw * 7.).exp());
        }
        if fall < 0.9 {
            // Hip and shoulder first, then an arm.
            let low = self.thud.low(r.next(), 0.055);
            let mut lands = |t: f32, hz: f32, much: f32| {
                if t > 0. {
                    let body = (TAU * (hz * t - 34. * t * t)).sin() * (-t * 17.).exp();
                    mid += much * smooth(t * 260.) * (0.50 * body + 2.1 * low * (-t * 21.).exp());
                }
            };
            lands(fall, 63., 1.);
            lands(fall - 0.17, 82., 0.42);
            lands(fall - 0.31, 104., 0.20);
        }
        if much < 0.002 {
            return [mid, 0.];
        }
        self.clock += DT;
        let clock = self.clock;
        for (age, hz, loud) in [(lub, 54., 0.62), (dub, 66., 0.44)] {
            if age < 0.6 {
                let beat = (TAU * (hz * age - 38. * age * age)).sin() * (-age * 15.).exp();
                mid += loud * much * smooth(age * 130.) * beat;
            }
        }
        // The hum beats against itself and swells like something that nears.
        let mut hum = 0.;
        for (k, (phase, hz)) in self.hum.iter_mut().zip(HUM).enumerate() {
            let bend = 1. + 0.012 * (clock * (0.21 + 0.07 * k as f32)).sin();
            *phase = (*phase + hz * bend * DT).fract();
            let saw = 2. * *phase - 1.;
            let part = saw * (0.6 + 0.4 * (clock * (0.37 + 0.13 * k as f32) + k as f32).sin());
            hum += part;
            side += 0.006 * part * if k % 2 == 0 { 1. } else { -1. };
        }
        mid += 0.115 * much * self.dark.low(hum, 0.045);
        // The ears ring, less and less.
        for (phase, hz) in self.ring.iter_mut().zip([3180., 3227.]) {
            *phase = (*phase + hz * DT).fract();
            mid += 0.0075 * much * much * (TAU * *phase).sin();
        }
        // Breath through an open mouth, quick at first.
        let turn = (clock * 0.62).fract();
        let air = r.next();
        let thin = self.breath[0].low(air, 0.34);
        let body = thin - self.breath[1].low(thin, 0.085);
        let draws = smooth(turn * 5.) * smooth((0.40 - turn) * 9.);
        let lets = smooth((turn - 0.47) * 8.) * smooth((0.97 - turn) * 3.4);
        mid +=
            0.115 * much * (0.62 * draws * (air - thin) * 0.35 + 0.62 * draws * body + lets * body);
        // Far away something scrapes.
        self.wait -= DT;
        if self.wait < 0. {
            self.wait = 6.4 + 2.6 * r.next();
            self.far = 0.;
        }
        if self.far < 3.2 {
            self.far += DT;
            let u = self.far / 3.2;
            let swell = u.powi(3) * smooth((1. - u) * 9.);
            for (k, (phase, hz)) in self.metal.iter_mut().zip(METAL).enumerate() {
                *phase = (*phase + hz * (1. - 0.055 * u) * DT).fract();
                let tone = (TAU * *phase).sin() * (1. + 0.7 * (clock * 23. + k as f32).sin());
                side += 0.021 * much * swell * tone * if k % 2 == 0 { 1. } else { -1. };
                mid += 0.010 * much * swell * tone;
            }
        }
        [mid, side * much]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = super::synth::RATE as usize;

    #[test]
    fn each_blow_is_heard_and_stops() {
        for what in [STAB, DRAW, FALL] {
            let (mut d, mut r) = (Dread::default(), Noise::new(7));
            assert_eq!(d.sample(&mut r, 0.), [0.; 2]);
            d.happen(what);
            let heard: Vec<f32> = (0..RATE).map(|_| d.sample(&mut r, 0.)[0]).collect();
            let peak = heard.iter().fold(0_f32, |a, x| a.max(x.abs()));
            println!("{what}: peak {peak:.2}");
            assert!((0.05..0.95).contains(&peak), "{what} peaks at {peak}");
            assert_eq!(heard[RATE - 1], 0., "{what} goes on");
        }
    }

    #[test]
    fn a_heart_beats_through_the_hum() {
        let (mut d, mut r) = (Dread::default(), Noise::new(9));
        let mut power = [0.; 2];
        for k in 0..8 * RATE {
            if k % (RATE / 2) == 0 {
                d.happen(LUB);
            }
            let [mid, side] = d.sample(&mut r, 1.);
            assert!(mid.abs() < 0.95 && side.abs() < 0.3, "{mid} {side}");
            let late = k % (RATE / 2) > RATE / 4;
            power[usize::from(late)] += mid * mid;
        }
        println!("{power:?}");
        assert!(power[0] > 2. * power[1] && power[1] > 1.);
    }
}
