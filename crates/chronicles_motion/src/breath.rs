//! Breath, and what laughter and weeping make of it.
//!
//! Laughing and crying are ways of breathing, and the body only follows. A
//! laugh drives the air out in short pushes of the belly until the lungs are
//! empty, then gasps. A sob lets it out in one long shaken breath and takes
//! it back in catches. The face opens on the same pushes, so the jaw, the
//! shoulders and the belly are always in the same laugh.
use crate::math::{lerp, reach, signed, smooth, swell, unit};
use std::f32::consts::TAU;

/// What a fit of laughing or crying is doing now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    /// The push of the belly, 0 to 1.
    pub push: f32,
    /// How full the lungs are, 0 to 1.
    pub lungs: f32,
    /// Air being pulled in sharply.
    pub gasp: f32,
    /// How strongly the fit has hold of the person, 0 once it is over.
    pub hold: f32,
    /// A shiver that runs through a long breath out, -1 to 1.
    pub shiver: f32,
}

/// One contraction: quick to come, slower to go.
fn contraction(x: f32) -> f32 {
    if !(0. ..1.).contains(&x) {
        return 0.;
    }
    reach(x / 0.32) * (1. - reach((x - 0.30) / 0.70))
}

/// How somebody laughs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laugh {
    pub seed: u64,
    /// Pushes a second at the start.
    pub rate: f32,
    /// Pushes in the first bout, and how many bouts.
    pub pushes: f32,
    pub bouts: u32,
    pub strength: f32,
}

impl Laugh {
    /// The fit `t` seconds after it began.
    pub fn at(&self, t: f32) -> Beat {
        if t < 0. {
            return Beat::default();
        }
        // The first breath is caught before the laugh breaks out.
        let mut start = 0.10 + 0.10 * unit(self.seed, 1);
        let mut out = Beat {
            lungs: 0.55 + 0.35 * reach(t / start),
            hold: 1.,
            ..Beat::default()
        };
        for bout in 0..self.bouts {
            let b = u64::from(bout) * 16;
            let fade = 0.80_f32.powi(bout as i32) * (1. - 0.12 * unit(self.seed, 2 + b));
            let count = (self.pushes * (1. - 0.24 * bout as f32).max(0.35)
                + 1.5 * signed(self.seed, 3 + b))
            .round()
            .max(2.);
            let rate = self.rate * (1. + 0.10 * signed(self.seed, 4 + b));
            let mut at = start;
            for i in 0..count as u32 {
                // Each push is a little slower than the last.
                let along = i as f32 / count;
                let long = (1. + 0.28 * along) / rate;
                if t >= at && t < at + long {
                    let first = if i == 0 { 0.8 } else { 1. };
                    let own = 1. - 0.22 * unit(self.seed, 5 + b + u64::from(i) * 256);
                    out.push =
                        contraction((t - at) / long) * fade * first * own * (1. - 0.35 * along);
                }
                at += long;
            }
            let gap = 0.30 + 0.22 * unit(self.seed, 6 + b);
            if t >= start && t < at + gap {
                out.hold = fade;
                out.lungs = if t < at {
                    lerp(0.90, 0.10, ((t - start) / (at - start)).powf(0.8))
                } else {
                    lerp(0.10, 0.85, reach((t - at) / gap))
                };
                if t >= at && bout + 1 < self.bouts {
                    out.gasp = (std::f32::consts::PI * (t - at) / gap).sin().max(0.);
                }
            }
            start = at + gap;
        }
        if t >= start {
            // Out of breath, with a chuckle left over.
            let after = t - start;
            let wait = 0.5 + 0.6 * unit(self.seed, 7);
            let rest = 0.34 * smooth(1. - after / 3.);
            for i in 0..3 {
                let x = (after - wait - i as f32 * 0.24) / 0.24;
                out.push = out.push.max(contraction(x) * 0.30);
            }
            out.lungs = lerp(0.85, 0.35, reach(after / 1.3));
            out.hold = rest;
        }
        out.push *= self.strength;
        out
    }

    /// When the last bout is over.
    pub fn ends(&self) -> f32 {
        let mut t = 0.4;
        while t < 20. && self.at(t).hold > 0.36 {
            t += 0.05;
        }
        t
    }
}

/// How somebody weeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sob {
    pub seed: u64,
    pub strength: f32,
    /// 0 for silent tears, 1 for open sobbing.
    pub open: f32,
}

impl Sob {
    /// Weeping of a kind: `open` is 0 for silent tears and 1 for sobs that
    /// anybody can hear. `strength` is how much of the grief shows.
    pub fn new(seed: u64, strength: f32, open: f32) -> Self {
        Self {
            seed,
            strength: lerp(0.45, 1., strength),
            open: (open + 0.2 * signed(seed, 12)).clamp(0., 1.),
        }
    }

    pub fn at(&self, t: f32) -> Beat {
        let mut out = Beat {
            hold: smooth(t / 0.7),
            lungs: 0.5,
            ..Beat::default()
        };
        let mut start = 0.15;
        let mut k = 0_u64;
        while k < 400 {
            // In by two to four catches, then out in one shaken breath.
            let catches = 2. + (2.4 * unit(self.seed, 40 + k * 8)).floor();
            let one = 0.20 + 0.08 * unit(self.seed, 41 + k * 8);
            let hold = 0.15 + 0.25 * unit(self.seed, 42 + k * 8);
            let out_for = 1.3 + 1.5 * unit(self.seed, 43 + k * 8) + 0.8 * (1. - self.open);
            let whole = catches * one + hold + out_for;
            if t < start + whole {
                let x = t - start;
                if x < 0. {
                    out.lungs = lerp(0.5, 0.15, smooth(t / start));
                } else if x < catches * one {
                    let i = (x / one).floor();
                    let f = x / one - i;
                    out.gasp = contraction(f) * (1. - 0.18 * i);
                    out.lungs = 0.15 + 0.75 * (i + reach(f / 0.6)) / catches;
                } else if x < catches * one + hold {
                    out.lungs = 0.90;
                } else {
                    let y = (x - catches * one - hold) / out_for;
                    out.lungs = lerp(0.90, 0.15, y.powf(0.75));
                    let fade = smooth(y * 6.) * (1. - smooth((y - 0.75) / 0.25));
                    // Two or three moans ride on it.
                    let wave = 0.5 - 0.5 * (TAU * y * (2. + (self.open * 1.6).round())).cos();
                    out.push = fade * wave * (0.35 + 0.65 * self.open);
                    out.shiver = fade * (TAU * 7.3 * x).sin() * (0.6 + 0.4 * (TAU * 2.1 * x).sin());
                }
                break;
            }
            start += whole;
            k += 1;
        }
        out.push *= self.strength;
        out.gasp *= self.strength * lerp(0.45, 1., self.open);
        out.shiver *= self.strength;
        out
    }
}

/// A fit of coughing.
///
/// The lungs fill at once, the throat closes on them, and the belly drives
/// the air out in one hard push after another, each with less behind it,
/// until there is none left and the next breath has to be fought for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cough {
    pub seed: u64,
    pub strength: f32,
}

impl Cough {
    /// How many bouts it has, and for each the breath before it and when its
    /// pushes come, from the start of the fit.
    fn bouts(&self) -> ([(f32, [f32; 6], usize); 3], usize) {
        let u = |k: u64| unit(self.seed, 300 + k);
        let g = self.strength;
        let many = 1 + usize::from(u(0) < 0.15 + 0.75 * g) + usize::from(u(1) < 0.75 * g - 0.25);
        let mut start = 0.;
        let all = std::array::from_fn(|b| {
            let own = |k: u64| u(10 + 16 * b as u64 + k);
            let less = 1. - 0.28 * b as f32;
            let count = (1.3 + (1.2 + 2.6 * g) * less * lerp(0.6, 1.2, own(0))).floor() as usize;
            let count = count.clamp(1, 6);
            let first = start + lerp(0.34, 0.50, own(1)) + 0.05;
            let mut at = first;
            let pushes = std::array::from_fn(|i| {
                let now = at;
                // The first two come close upon each other.
                at += lerp(0.27, 0.36, own(2 + i as u64)) * (1. + 0.10 * i as f32);
                now
            });
            let from = start;
            start = pushes[count - 1] + lerp(0.34, 0.70, own(9));
            (from, pushes, count)
        });
        (all, many)
    }

    /// The fit `t` seconds after it began.
    pub fn at(&self, t: f32) -> Beat {
        let (bouts, many) = self.bouts();
        if t < 0. {
            return Beat::default();
        }
        let mut out = Beat {
            hold: smooth(t / 0.25),
            lungs: 0.4,
            ..Beat::default()
        };
        let mut left = 0.4;
        for (b, (from, pushes, count)) in bouts.iter().take(many).enumerate() {
            let fade = 0.86_f32.powi(b as i32);
            let first = pushes[0] - 0.07;
            if t >= *from && t < first {
                let x = (t - from) / (first - from);
                out.gasp = (std::f32::consts::PI * x).sin() * fade;
                out.lungs = lerp(left, 0.92, reach(x));
            }
            for (i, at) in pushes.iter().take(*count).enumerate() {
                let x = (t - at + 0.04) / 0.30;
                let own = 0.80_f32.powi(i as i32) * lerp(0.85, 1., unit(self.seed, 340 + i as u64));
                out.push = out.push.max(shove(x) * fade * own);
            }
            if t >= first {
                let last = pushes[count - 1] + 0.12;
                let gone = ((t - first) / (last - first)).clamp(0., 1.);
                out.lungs = lerp(0.92, 0.08, gone.powf(0.7));
                left = 0.08;
            }
        }
        let over = self.last();
        if t > over {
            // Getting the breath back.
            let x = t - over;
            out.hold = 1. - smooth(x / 1.5);
            out.lungs = lerp(0.08, 0.62, reach(x / 0.75)) - 0.25 * smooth((x - 0.75) / 0.9);
            out.gasp = 0.45 * swell(x, 0.05, 0.25, 0.35, 0.35);
        }
        out.push *= lerp(0.45, 1., self.strength);
        out.gasp *= lerp(0.55, 1., self.strength);
        out
    }

    /// When the last push has gone by.
    fn last(&self) -> f32 {
        let (bouts, many) = self.bouts();
        let (_, pushes, count) = &bouts[many - 1];
        pushes[count - 1] + 0.22
    }

    /// When the hand can leave the mouth.
    pub fn ends(&self) -> f32 {
        self.last() + 0.20
    }
}

/// One push of a cough: there at once, gone a little later.
fn shove(x: f32) -> f32 {
    if !(0. ..1.).contains(&x) {
        return 0.;
    }
    reach(x / 0.24) * (1. - reach((x - 0.22) / 0.78))
}

/// How a person breathes just now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// Breaths a minute.
    pub rate: f32,
    /// How deep, 1 for a quiet breath.
    pub depth: f32,
}

impl Default for Air {
    fn default() -> Self {
        Self {
            rate: 14.5,
            depth: 1.,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Breath {
    seed: u64,
    count: u64,
    /// Where in the breath, 0 to 1; in until `IN`.
    phase: f32,
    full: f32,
    from: f32,
    quiet: f32,
}

const IN: f32 = 0.40;

impl Breath {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            count: 0,
            phase: unit(seed, 70),
            full: 0.3,
            from: 0.1,
            quiet: 9.,
        }
    }

    /// Goes on by `dt` and gives how full the lungs are: about 0 to 0.5 at
    /// rest, more for a deep breath. A speaking person lets the air out over
    /// the whole phrase and takes it back quickly in the pauses.
    pub fn step(&mut self, dt: f32, air: &Air, speaking: bool) -> f32 {
        let own = 1. + 0.14 * signed(self.seed, 71 + self.count * 4);
        let mut speed = air.rate / 60. * own;
        if speaking {
            // A pause between phrases is where the breath goes in.
            if self.quiet > 0.22 && self.phase > IN + 0.12 {
                self.next();
            }
            self.quiet = 0.;
            speed *= if self.phase < IN { 3.2 } else { 0.62 };
        } else {
            self.quiet += dt;
        }
        self.phase += speed * dt;
        if self.phase >= 1. {
            self.next();
        }
        let deep = 0.50 * air.depth * (1. + 0.22 * signed(self.seed, 72 + self.count * 4));
        let goal = if self.phase < IN {
            lerp(self.from, deep, smooth(self.phase / IN))
        } else {
            // Falls quickly at first, then rests.
            let x = (self.phase - IN) / (1. - IN);
            deep * (1. - reach(x / 0.86).powf(0.80))
        };
        self.full += (goal - self.full) * (1. - (-22. * dt).exp());
        self.full
    }

    fn next(&mut self) {
        self.phase = 0.;
        self.count += 1;
        self.from = self.full;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_laugh_pushes_gasps_and_ends() {
        for seed in 0..40 {
            let l = Laugh {
                seed,
                rate: 4.6,
                pushes: 7.,
                bouts: 3,
                strength: 1.,
            };
            let end = l.ends();
            assert!((2.5..9.).contains(&end), "{end}");
            let mut last = l.at(0.);
            let (mut pushes, mut gasped) = (0, false);
            for i in 1..(end * 500.) as i32 + 2000 {
                let b = l.at(i as f32 * 0.002);
                assert!((b.push - last.push).abs() < 0.10 && (b.lungs - last.lungs).abs() < 0.06);
                pushes += i32::from(last.push < 0.3 && b.push >= 0.3);
                gasped |= b.gasp > 0.8;
                last = b;
            }
            assert!(pushes >= 8 && gasped && last.push < 0.31);
        }
    }

    #[test]
    fn weeping_goes_on_and_never_jumps() {
        let s = Sob {
            seed: 5,
            strength: 1.,
            open: 1.,
        };
        let mut last = s.at(0.);
        for i in 1..10000 {
            let b = s.at(i as f32 * 0.003);
            assert!((b.lungs - last.lungs).abs() < 0.12 && (0. ..=1.01).contains(&b.gasp));
            last = b;
        }
    }

    #[test]
    fn a_cough_fills_the_lungs_pushes_and_ends() {
        for seed in 0..60 {
            for strength in [0.1, 0.5, 1.] {
                let c = Cough { seed, strength };
                let end = c.ends();
                assert!((0.6..9.).contains(&end), "{end}");
                let mut last = c.at(0.);
                let (mut pushes, mut full, mut rose) = (0, 0_f32, false);
                for i in 1..((end + 2.) * 1000.) as i32 {
                    let b = c.at(i as f32 * 0.001);
                    assert!(
                        (b.push - last.push).abs() < 0.07 && (b.lungs - last.lungs).abs() < 0.03
                    );
                    if pushes == 0 {
                        full = full.max(b.lungs);
                    }
                    let up = b.push > last.push + 1e-5;
                    pushes += i32::from(up && !rose);
                    rose = up;
                    last = b;
                }
                assert!(full > 0.85 && pushes >= 1, "{seed} {full} {pushes}");
                assert!(last.push == 0. && last.hold < 0.01);
            }
        }
        let long = |g: f32| {
            (0..60)
                .map(|seed| Cough { seed, strength: g }.ends())
                .sum::<f32>()
        };
        assert!(long(1.) > 1.6 * long(0.1));
    }

    #[test]
    fn a_quiet_breath_comes_and_goes() {
        let mut b = Breath::new(3);
        let (mut lo, mut hi, mut turns, mut up) = (1_f32, 0_f32, 0, true);
        let mut last = 0.;
        for _ in 0..60 * 60 {
            let x = b.step(1. / 60., &Air::default(), false);
            lo = lo.min(x);
            hi = hi.max(x);
            if (x > last) != up {
                up = !up;
                turns += 1;
            }
            last = x;
        }
        assert!(lo < 0.08 && (0.4..0.65).contains(&hi));
        // About fourteen breaths in a minute, each turning twice.
        assert!((24..40).contains(&turns), "{turns}");
    }
}
