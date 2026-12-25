//! What pain does to a voice that speaks.
//!
//! The muscles of the throat lock while the breath pushes against them. Every
//! other beat of the folds comes out weaker, which is heard as hoarseness;
//! they do not beat evenly, air rushes through the gap they leave, and what
//! gets out is pressed and bright. The strength comes and goes with the pain,
//! and between the words they fight for air.
//!
//! In the greatest pain there is blood in the throat as well. It flaps in the
//! breath about twenty times a second, bubbles rise through it, it stops the
//! voice for a moment in the middle of a word, and it is coughed up in the
//! pauses.
//!
//! No sound is stored for it: all of this is done to the voice itself, period
//! by period, at the pitch it has at that moment.
use super::OUT;
use chronicles_motion::math::{smooth, swell, unit, wander};
use std::f32::consts::{PI, TAU};

const RATE: f32 = OUT as f32;
/// Samples that are kept to make the folds uneven.
const PAST: usize = 512;
/// The pitch is looked for eight thousand times a second.
const EVERY: usize = OUT / 8000;
const LOOK: usize = 200;
const LAGS: std::ops::Range<usize> = 16..100;
const SPAN: usize = LOOK + LAGS.end;

/// One bubble, which sounds higher as it comes up.
#[derive(Clone, Copy, Default)]
struct Bubble {
    age: f32,
    hertz: f32,
    /// How fast it dies away.
    fade: f32,
    loud: f32,
}

/// What is in the throat besides air.
#[derive(Default)]
struct Blood {
    bubbles: [Bubble; 6],
    count: u64,
    /// Seconds until the next bubble.
    next: f32,
    /// Where it is in flapping, how fast, and how far this time.
    flap: f32,
    rate: f32,
    deep: f32,
    /// Seconds of voice until the throat shuts, and how long it stays shut.
    until: f32,
    shut: f32,
    way: f32,
}

impl Blood {
    /// How far the breath is stopped just now, from 0 to 1, and what is heard
    /// of the bubbles.
    fn next(&mut self, seed: u64) -> [f32; 2] {
        const DT: f32 = 1. / RATE;
        let mut draw = |k: u64| {
            self.count += 1;
            unit(seed ^ 0xb100d, 8 * self.count + k)
        };
        self.flap += self.rate * DT;
        if self.flap >= 1. || self.rate == 0. {
            self.flap = self.flap.fract();
            self.rate = 15. + 13. * draw(0);
            self.deep = 0.45 + 0.55 * draw(1);
        }
        self.next -= DT;
        if self.next <= 0. {
            self.next = 0.012 + 0.075 * draw(2).powi(2);
            let loud = 0.3 + 0.7 * draw(3).powi(2);
            // The oldest has long died away.
            self.bubbles.rotate_right(1);
            self.bubbles[0] = Bubble {
                age: 0.,
                hertz: 150. + 430. * draw(4).powf(1.6),
                fade: 45. + 70. * draw(5),
                loud,
            };
        }
        let mut pops = 0.;
        for b in &mut self.bubbles {
            let t = b.age;
            let turns = b.hertz * (t + 2.5 * t * t);
            pops += b.loud * smooth(t * 700.) * (-t * b.fade).exp() * (TAU * turns.fract()).sin();
            b.age += DT;
        }
        [self.deep * (PI * self.flap).sin().powi(2), pops]
    }

    /// How much of the voice gets past, while it is `voiced`.
    fn way(&mut self, seed: u64, voiced: bool) -> f32 {
        const DT: f32 = 1. / RATE;
        if self.shut > 0. {
            self.shut -= DT;
        } else if voiced {
            self.until -= DT;
            if self.until <= 0. {
                self.count += 1;
                let draw = |k: u64| unit(seed ^ 0x5407, 4 * self.count + k);
                self.shut = 0.035 + 0.045 * draw(0);
                self.until = 0.50 + 0.90 * draw(1);
            }
        }
        // It shuts at once and is pushed open again.
        let (to, ease) = if self.shut > 0. {
            (0., 260.)
        } else {
            (1., 110.)
        };
        self.way += (to - self.way) * ease * DT;
        self.way
    }
}

pub(super) struct Strain {
    seed: u64,
    /// From 0, a voice as always, to 1.
    much: f32,
    count: u64,
    noise: u32,
    past: [f32; PAST],
    /// For the pitch: what was heard lately, and what is being gathered.
    slow: [f32; SPAN],
    sum: f32,
    hertz: f32,
    voiced: f32,
    /// Beats of the folds.
    beat: f64,
    /// How early or late this beat comes, and how early the next, in samples.
    early: [f32; 2],
    level: f32,
    trail: f32,
    dull: f32,
    air: [f32; 3],
    blood: Blood,
}

impl Strain {
    pub fn new(seed: u64, hertz: f32) -> Self {
        Self {
            seed,
            much: 0.,
            count: 0,
            noise: seed as u32 | 1,
            past: [0.; PAST],
            slow: [0.; SPAN],
            sum: 0.,
            hertz,
            voiced: 0.,
            beat: 0.,
            early: [0.; 2],
            level: 0.,
            trail: 0.,
            dull: 0.,
            air: [0.; 3],
            blood: Blood {
                until: 0.4,
                way: 1.,
                ..Blood::default()
            },
        }
    }

    pub fn set(&mut self, much: f32) {
        self.much = much.clamp(0., 1.);
    }

    pub fn much(&self) -> f32 {
        self.much
    }

    /// How much blood is in the throat.
    pub fn wet(&self) -> f32 {
        smooth((self.much - 0.6) / 0.3)
    }

    fn hiss(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        self.noise as f32 / u32::MAX as f32 * 2. - 1.
    }

    /// Finds the pitch of the last hundredths of a second.
    fn listen(&mut self) {
        let now = &self.slow[LAGS.end..];
        let power: f32 = now.iter().map(|x| x * x).sum();
        let mut like = [0.; LAGS.end];
        let mut most = 0_f32;
        if power > 1e-4 * LOOK as f32 {
            for lag in LAGS {
                let then = &self.slow[LAGS.end - lag..][..LOOK];
                let (mut both, mut own) = (0., 1e-9);
                for (a, b) in now.iter().zip(then) {
                    both += a * b;
                    own += b * b;
                }
                like[lag] = both / (power * own).sqrt();
                most = most.max(like[lag]);
            }
        }
        let peak = (LAGS.start + 1..LAGS.end - 1)
            .find(|&i| like[i] > 0.9 * most && like[i] >= like[i - 1] && like[i] >= like[i + 1]);
        if let Some(lag) = peak.filter(|_| most > 0.55) {
            self.hertz += 0.6 * (8000. / lag as f32 - self.hertz);
            self.voiced = most;
        } else {
            self.voiced *= 0.6;
        }
    }

    /// The next sample of a voice in pain.
    pub fn pass(&mut self, x: f32) -> f32 {
        if self.much <= 0. {
            return x;
        }
        let k = self.much;
        let clock = self.count as f64 / f64::from(RATE);
        self.sum += x;
        if self.count % EVERY as u64 == 0 {
            self.slow.copy_within(1.., 0);
            self.slow[SPAN - 1] = self.sum / EVERY as f32;
            self.sum = 0.;
        }
        if self.count % (OUT as u64 / 200) == 0 {
            self.listen();
        }

        // Uneven folds: each beat a little early or late.
        let before = self.beat as u64;
        self.beat += f64::from(self.hertz / RATE);
        if self.beat as u64 != before {
            let far = 0.030 * RATE / self.hertz;
            let next = far * (2. * unit(self.seed ^ 0x51a, self.beat as u64) - 1.);
            self.early = [self.early[1], next];
        }
        self.past[self.count as usize % PAST] = x;
        let within = self.beat.fract() as f32;
        let [a, b] = self.early;
        let back = (PAST / 2) as f32 + k * (a + (b - a) * smooth(within));
        let (whole, part) = (back as usize, back.fract());
        let old = |n: usize| self.past[(self.count as usize + PAST - n) % PAST];
        let x = old(whole) + (old(whole + 1) - old(whole)) * part;

        // How loud the voice is now, and a breath that outlasts it.
        let loud = x.abs();
        let ease = if loud > self.level { 90. } else { 14. } / RATE;
        self.level += (loud - self.level) * ease;
        let ease = if self.level > self.trail { 40. } else { 4.5 } / RATE;
        self.trail += (self.level - self.trail) * ease;

        // Every other beat is weaker, at times every third: hoarseness.
        let worse = 0.55 + 0.45 * wander(self.seed, 5, clock, 3.1);
        let hoarse = k * worse.clamp(0.15, 1.) * smooth((self.voiced - 0.35) / 0.3);
        let beat = self.beat;
        let turn = |of: f64| 0.5 - 0.5 * ((beat / of).fract() as f32 * TAU).cos();
        let mut y = x * (1. - 0.62 * hoarse * turn(2.) - 0.22 * hoarse * turn(3.));
        // Muscles that are strained that much tremble.
        let shake = (TAU * 6.4 * clock as f32 + 2. * wander(self.seed, 6, clock, 1.7)).sin();
        y *= 1. - 0.13 * k * (1. + shake);

        // Pressed: bright, and driven until it is no longer clean.
        self.dull += 0.16 * (y - self.dull);
        y += 0.75 * k * (y - self.dull);
        let drive = 1. + 2.6 * k;
        y = (y * drive).tanh() / drive.powf(0.62);

        // Air rushes past the folds as long as they are open.
        let white = self.hiss();
        let [low, mid, high] = &mut self.air;
        *low += 0.42 * (white - *low);
        *mid += 0.10 * (*low - *mid);
        *high += 0.5 * ((*low - *mid) - *high);
        let open = 0.55 + 0.45 * (1. - turn(1.));
        y += 1.5 * k * *high * (0.55 * self.level * open + 0.42 * self.trail);

        let wet = self.wet();
        if wet > 0. {
            // It comes and goes, and there is always some.
            let thick = 0.62 + 0.38 * wander(self.seed, 9, clock, 1.1);
            let thick = wet * thick.clamp(0.25, 1.);
            let [flap, pops] = self.blood.next(self.seed);
            let way = self
                .blood
                .way(self.seed, self.voiced > 0.6 && self.level > 0.03);
            y *= (1. - 0.50 * thick * flap) * (1. - 0.90 * wet * (1. - way));
            y += thick * pops * (0.5 * self.level + 1.1 * self.trail);
        }
        self.count += 1;
        y
    }

    /// They choke: blood is coughed up, and then air drawn in through what is
    /// left of it.
    pub fn choke(&mut self, seconds: f32, loud: f32, held: bool) -> Vec<f32> {
        let key = self.count ^ 0xc0c;
        let draw = |k: u64| unit(self.seed ^ key, 0xd0 + k);
        // One cough or two, the second weaker, or the throat only clicks shut.
        let coughs = [0.015, 0.19 + 0.05 * draw(0)];
        let force = [0.75 + 0.25 * draw(1), if draw(2) < 0.6 { 0.55 } else { 0. }];
        let (deep, tune) = (105. + 50. * draw(3), 0.85 + 0.3 * draw(4));
        let mut out = self.gasp(seconds, loud, held);
        let from = if force[1] > 0. { 0.36 } else { 0.22 };
        let mut bands = [[0.; 2]; 2];
        for (i, y) in out.iter_mut().enumerate() {
            let s = i as f32 / RATE;
            let [flap, pops] = self.blood.next(self.seed);
            let white = self.hiss();
            let mut burst = 0.;
            let mut thump = 0.;
            for (at, much) in coughs.into_iter().zip(force) {
                let t = s - at;
                if t > 0. {
                    burst += much * smooth(t / 0.006) * (-t * 19.).exp();
                    thump += much
                        * smooth(t / 0.004)
                        * (-t * 34.).exp()
                        * (TAU * (deep * t - 90. * t * t)).sin();
                }
            }
            let mut rush = 0.;
            for (b, (hertz, q)) in bands
                .iter_mut()
                .zip([(620. * tune, 3.), (1450. * tune, 4.)])
            {
                let w = 2. * (PI * hertz / RATE).sin();
                b[0] += w * b[1];
                b[1] += w * (white - b[0] - b[1] / q);
                rush += b[1] / q;
            }
            // The breath only comes once the way is free.
            let free = smooth((s - from) / 0.10);
            let end = smooth((seconds - s) / 0.03);
            let breath = *y * free * (1. - 0.75 * flap);
            let cough = 6.5 * rush * burst * (1. - 0.8 * flap) + 1.1 * thump;
            let bubbles = pops * (0.30 + 0.5 * burst.min(1.)) * smooth(s / 0.01);
            *y = (breath + loud * (cough + bubbles) * end).clamp(-0.9, 0.9);
        }
        out
    }

    /// Air that is fought for, `seconds` long, and as loud as `loud`. `held`
    /// ends in the folds closing on it.
    pub fn gasp(&mut self, seconds: f32, loud: f32, held: bool) -> Vec<f32> {
        let n = (seconds * RATE) as usize;
        let key = self.count ^ 0x6a5;
        let draw = |k: u64| unit(self.seed ^ key, 0xb0 + k);
        let (rough, tune) = (9. + 6. * draw(0), 0.9 + 0.25 * draw(1));
        // Breath drawn in sounds through an open mouth: two wide bands.
        let mut bands = [[0.; 2]; 3];
        let tones = [(780. * tune, 5.), (1850. * tune, 6.), (3300. * tune, 5.)];
        let mix = [0.55, 1., 0.65];
        let clock = self.count as f64 / f64::from(RATE);
        let out = (0..n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let s = i as f32 / RATE;
                let white = self.hiss();
                let mut y = 0.;
                for ((b, (hertz, q)), g) in bands.iter_mut().zip(tones).zip(mix) {
                    // The throat widens as it fills.
                    let w = 2. * (PI * hertz * (0.92 + 0.16 * t) / RATE).sin();
                    b[0] += w * b[1];
                    b[1] += w * (white - b[0] - b[1] / q);
                    y += g * b[1] / q;
                }
                let shape = if held {
                    smooth(t / 0.55) * (1. - smooth((t - 0.93) / 0.07))
                } else {
                    swell(t, 0., 0.25, 0.35, 0.65)
                };
                // It does not come in evenly.
                let ragged = 0.72
                    + 0.28
                        * (TAU * rough * s + 2.5 * wander(self.seed, 8, clock + f64::from(s), 5.))
                            .sin();
                y * shape * ragged * loud
            })
            .collect();
        self.count += n as u64;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A voice of so many hertz: every beat rings in the mouth and dies away.
    fn voice(hertz: f32, seconds: f32) -> Vec<f32> {
        let beat = |i: usize| (i as f32 * hertz / RATE).fract() / hertz;
        let ring = |t: f32| (TAU * 700. * t).sin() * (-900. * t).exp();
        let n = (seconds * RATE) as usize;
        (0..n).map(|i| 0.4 * ring(beat(i))).collect()
    }

    /// How much a sound is like itself one period of `hertz` later.
    fn even(s: &[f32], hertz: f32) -> f32 {
        let lag = (RATE / hertz).round() as usize;
        let of = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        let (a, b) = (&s[..s.len() - lag], &s[lag..]);
        of(a, b) / (of(a, a) * of(b, b)).sqrt()
    }

    #[test]
    fn pain_makes_a_voice_hoarse_and_no_weaker_and_leaves_a_sound_one_alone() {
        for hertz in [98_f32, 141., 214.] {
            let clean = voice(hertz, 1.2);
            let through = |much: f32| {
                let mut s = Strain::new(41, 1.3 * hertz);
                s.set(much);
                let all: Vec<f32> = clean.iter().map(|x| s.pass(*x)).collect();
                (all, s.hertz)
            };
            assert_eq!(through(0.).0, clean);
            let (hurt, found) = through(1.);
            assert!((found / hertz - 1.).abs() < 0.06, "{found} for {hertz}");
            assert!(hurt.iter().all(|x| x.is_finite() && x.abs() < 1.6));
            let half = clean.len() / 2;
            let [a, b] = [&clean, &hurt].map(|s| even(&s[half..], hertz));
            assert!(a > 0.97 && b < 0.92 && b > 0.35, "{hertz}: {a} {b}");
            let power = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>();
            assert!(power(&hurt) > power(&clean));
        }
    }

    #[test]
    fn blood_breaks_the_voice_up_only_in_the_greatest_pain() {
        let clean = voice(180., 4.);
        // How often a voice that goes on is all but gone for a moment.
        let gaps = |much: f32| {
            let mut s = Strain::new(41, 180.);
            s.set(much);
            let all: Vec<f32> = clean.iter().map(|x| s.pass(*x)).collect();
            assert!(all.iter().all(|x| x.is_finite() && x.abs() < 1.8));
            let loud = |p: &[f32]| (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt();
            let parts: Vec<f32> = all.chunks(OUT / 50).map(loud).collect();
            let usual = parts.iter().sum::<f32>() / parts.len() as f32;
            let low = |w: &&[f32]| w[0] > 0.45 * usual && w[1] <= 0.45 * usual;
            parts.windows(2).filter(low).count()
        };
        assert_eq!(gaps(0.5), 0);
        assert!((2..12).contains(&gaps(1.)), "{}", gaps(1.));

        let mut s = Strain::new(9, 180.);
        s.set(1.);
        assert!(s.wet() > 0.99);
        let choke = s.choke(0.8, 0.4, true);
        assert_eq!(choke.len(), OUT * 4 / 5);
        assert!(choke.iter().all(|x| x.is_finite() && x.abs() < 0.91));
        assert!(choke[0].abs() < 0.01 && choke[choke.len() - 1].abs() < 0.02);
    }

    #[test]
    fn a_gasp_swells_and_is_nothing_but_air() {
        let mut s = Strain::new(9, 180.);
        let gasp = s.gasp(0.5, 0.4, true);
        assert_eq!(gasp.len(), OUT / 2);
        assert!(gasp.iter().all(|x| x.is_finite() && x.abs() < 0.9));
        let power = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        let part = gasp.len() / 10;
        assert!(power(&gasp[5 * part..8 * part]) > 2. * power(&gasp[..2 * part]));
        assert!(gasp[0].abs() < 0.01 && gasp[gasp.len() - 1].abs() < 0.02);
        assert!(even(&gasp, 180.) < 0.3);
    }
}
