//! What makes a voice somebody's own, besides the mixture it comes from: the
//! chest, throat, mouth and nose it rings in, the air that escapes with it,
//! folds that are not quite smooth, and what the years do to all of these.
//! Nothing here depends on what is said, and none of it costs the networks
//! any work: five filters and a little noise for each sample.
use super::{OUT, Speaker};
use chronicles_motion::math::smooth;
use chronicles_time::DeterministicRng;
use std::f32::consts::TAU;

const RATE: f32 = OUT as f32;

/// How far somebody is on the way from their middle years to old age.
pub(super) fn old(speaker: &Speaker) -> f32 {
    smooth((speaker.age - 52.) / 28.)
}

/// A filter that lifts or lowers a part of the sound.
#[derive(Clone, Copy, Debug, Default)]
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    past: [f32; 2],
}

impl Filter {
    fn new(b: [f32; 3], a: [f32; 3]) -> Self {
        Self {
            b: b.map(|x| x / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
            past: [0.; 2],
        }
    }

    /// Around `hertz`, by `gain` decibels.
    fn bell(hertz: f32, q: f32, gain: f32) -> Self {
        let g = 10_f32.powf(gain / 40.);
        let (sin, cos) = (TAU * hertz / RATE).sin_cos();
        let w = sin / (2. * q);
        Self::new(
            [1. + w * g, -2. * cos, 1. - w * g],
            [1. + w / g, -2. * cos, 1. - w / g],
        )
    }

    /// Everything below `hertz`, or with `above` everything over it.
    fn shelf(hertz: f32, gain: f32, above: bool) -> Self {
        let g = 10_f32.powf(gain / 40.);
        let (sin, cos) = (TAU * hertz / RATE).sin_cos();
        let cos = if above { -cos } else { cos };
        let turn = if above { -1. } else { 1. };
        let w = 2. * g.sqrt() * sin * std::f32::consts::FRAC_1_SQRT_2;
        let (up, down) = (g + 1., g - 1.);
        Self::new(
            [
                g * (up - down * cos + w),
                turn * 2. * g * (down - up * cos),
                g * (up - down * cos - w),
            ],
            [
                up + down * cos + w,
                turn * -2. * (down + up * cos),
                up + down * cos - w,
            ],
        )
    }

    fn pass(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.past[0];
        self.past[0] = self.b[1] * x - self.a[0] * y + self.past[1];
        self.past[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// How somebody sounds whatever they say.
#[derive(Clone, Debug)]
pub(super) struct Timbre {
    rings: [Filter; 5],
    /// The air that escapes, as a share of the voice.
    pub air: f32,
    /// How uneven the folds are, on the scale of [`super::strain::Strain`].
    /// Always less than the least pain that is acted out.
    pub rasp: f32,
    loud: f32,
    dull: [f32; 2],
    noise: u32,
}

impl Timbre {
    pub fn of(speaker: &Speaker) -> Self {
        let mut rng = DeterministicRng::from_key(speaker.seed, b"npc.voice.timbre");
        let mut draw = |least: f32, most: f32| least + (most - least) * rng.next_f64() as f32;
        let old = old(speaker);
        let rings = [
            Filter::shelf(220., draw(-4., 4.), false),
            Filter::bell(draw(430., 950.), 1.1, draw(-4., 4.)),
            Filter::bell(draw(1250., 2300.), 1.3, draw(-5., 5.)),
            Filter::bell(draw(2700., 3600.), 1.2, draw(-5., 5.)),
            Filter::shelf(5200., draw(-6., 4.) - 3. * old, true),
        ];
        // Most voices are clear. Some are husky, and a few are rough.
        let low = speaker.seed >> 63 != 0;
        let husky = (speaker.air - if low { 0.9 } else { 1.1 }) / 0.34;
        let rough = (speaker.rough - 1.) / 0.6;
        let some = |x: f32| x.max(0.).powf(1.5);
        Self {
            rings,
            air: 0.11 * some(husky) + 0.035 * old,
            rasp: (0.13 * some((rough - 0.2) / 0.8) + 0.07 * old).min(0.19),
            loud: 0.,
            dull: [0.; 2],
            noise: speaker.seed as u32 | 1,
        }
    }

    /// The next sample.
    pub fn pass(&mut self, x: f32) -> f32 {
        let y = self.rings.iter_mut().fold(x, |x, ring| ring.pass(x));
        let ease = if y.abs() > self.loud { 60. } else { 16. } / RATE;
        self.loud += (y.abs() - self.loud) * ease;
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let white = self.noise as f32 / u32::MAX as f32 * 2. - 1.;
        // Neither a rumble nor a whistle.
        self.dull[0] += 0.55 * (white - self.dull[0]);
        self.dull[1] += 0.16 * (self.dull[0] - self.dull[1]);
        y + 3. * self.air * self.loud * (self.dull[0] - self.dull[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much louder a tone comes out than it went in, in decibels.
    fn gain(filter: Filter, hertz: f32) -> f32 {
        let mut filter = filter;
        let wave = |i: usize| (TAU * hertz * i as f32 / RATE).sin();
        let out = (0..48_000).map(|i| filter.pass(wave(i))).skip(24_000);
        20. * out.fold(0_f32, |most, y| most.max(y.abs())).log10()
    }

    #[test]
    fn a_filter_moves_its_own_part_and_leaves_the_rest() {
        for g in [-5., 4.] {
            assert!((gain(Filter::bell(1500., 1.2, g), 1500.) - g).abs() < 0.1);
            assert!(gain(Filter::bell(1500., 1.2, g), 90.).abs() < 0.1);
            assert!((gain(Filter::shelf(220., g, false), 30.) - g).abs() < 0.2);
            assert!(gain(Filter::shelf(220., g, false), 6000.).abs() < 0.1);
            assert!((gain(Filter::shelf(5200., g, true), 19_000.) - g).abs() < 0.3);
            assert!(gain(Filter::shelf(5200., g, true), 200.).abs() < 0.1);
        }
    }

    #[test]
    fn most_voices_are_clear_and_age_is_heard() {
        let all: Vec<_> = (0..400).map(|n| Speaker::numbered(n, n % 2 == 0)).collect();
        let share = |f: &dyn Fn(&Timbre) -> bool| {
            all.iter().filter(|s| f(&Timbre::of(s))).count() as f32 / all.len() as f32
        };
        assert!((0.08..0.4).contains(&share(&|t| t.rasp > 0.03)));
        assert!((0.08..0.4).contains(&share(&|t| t.air > 0.03)));
        for s in &all {
            let (young, aged) = (Timbre::of(s), Timbre::of(&s.aged(80.)));
            assert!(aged.rasp > young.rasp && aged.air > young.air);
            // Nobody gasps for air only because they are old.
            assert!(aged.rasp < 0.2);
            let mut t = aged;
            let loud = (0..4800)
                .map(|i| t.pass(0.3 * (TAU * 160. * i as f32 / RATE).sin()).abs())
                .fold(0., f32::max);
            assert!(loud.is_finite() && loud < 1.2, "{loud}");
        }
    }
}
