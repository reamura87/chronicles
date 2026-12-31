//! What a killing sounds like: a blow, the blade that comes out, and somebody
//! who falls. Like the rest it is all made as it is heard.
use super::synth::{DT, Filter, Noise};
use super::*;
use std::f32::consts::TAU;

/// What can happen, one bit each, so that two at once are both heard.
pub(super) const STAB: u32 = 1;
pub(super) const DRAW: u32 = 2;
pub(super) const FALL: u32 = 4;
const HITS: usize = 3;

pub(super) struct Dread {
    since: [f32; HITS],
    wet: [Filter; 2],
    slide: [Filter; 2],
    thud: Filter,
}

impl Default for Dread {
    fn default() -> Self {
        Self {
            since: [f32::INFINITY; HITS],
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

    pub(super) fn sample(&mut self, r: &mut Noise) -> f32 {
        let t = self.since;
        for t in &mut self.since {
            *t += DT;
        }
        let mut mid = 0.;
        let [stab, draw, fall] = t;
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
        mid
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
            assert_eq!(d.sample(&mut r), 0.);
            d.happen(what);
            let heard: Vec<f32> = (0..RATE).map(|_| d.sample(&mut r)).collect();
            let peak = heard.iter().fold(0_f32, |a, x| a.max(x.abs()));
            println!("{what}: peak {peak:.2}");
            assert!((0.05..0.95).contains(&peak), "{what} peaks at {peak}");
            assert_eq!(heard[RATE - 1], 0., "{what} goes on");
        }
    }
}
