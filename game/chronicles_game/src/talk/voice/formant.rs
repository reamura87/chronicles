//! From the posture of the mouth to sound. The folds give the pulses of
//! Liljencrants and Fant (1985), shaped by the single number Rd of Fant
//! (1995), and breath that comes in gusts with them. A row of resonances
//! stands for the tube from throat to lips as in Klatt (1980), a second one
//! for the nose, and hisses and bursts are added where they are made.
use super::{
    mouth::{Posture, STEP},
    tract::Tract,
};
use std::f32::consts::{PI, TAU};

fn random(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as f32 * (2. / u32::MAX as f32) - 1.
}

/// One resonance that lets slow air through unchanged.
#[derive(Clone, Copy, Default)]
pub(super) struct Pole {
    b: f32,
    c: f32,
    /// What is added to the two with every sample. A filter that jumps
    /// crackles; the straight way between two stable ones is stable.
    way: [f32; 2],
    y: [f32; 2],
}

impl Pole {
    fn at(hz: f32, width: f32, rate: f32) -> [f32; 2] {
        let r = (-PI * width / rate).exp();
        [2. * r * (TAU * hz.min(0.49 * rate) / rate).cos(), -r * r]
    }

    fn set(&mut self, hz: f32, width: f32, rate: f32) {
        [self.b, self.c] = Self::at(hz, width, rate);
        self.way = [0.; 2];
    }

    /// Arrives there after `n` samples.
    fn glide(&mut self, hz: f32, width: f32, rate: f32, n: f32) {
        if self.c == 0. {
            return self.set(hz, width, rate);
        }
        let [b, c] = Self::at(hz, width, rate);
        self.way = [(b - self.b) / n, (c - self.c) / n];
    }

    #[inline]
    fn go(&mut self) {
        self.b += self.way[0];
        self.c += self.way[1];
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        self.go();
        let y = (1. - self.b - self.c) * x + self.b * self.y[0] + self.c * self.y[1];
        self.y = [y, self.y[0]];
        y
    }

    /// The same with the coefficients moved a part of the way to others.
    #[inline]
    fn between(&mut self, x: f32, other: &mut Pole, t: f32) -> f32 {
        self.go();
        other.go();
        let b = self.b + (other.b - self.b) * t;
        let c = self.c + (other.c - self.c) * t;
        let y = (1. - b - c) * x + b * self.y[0] + c * self.y[1];
        self.y = [y, self.y[0]];
        y
    }
}

/// The reverse of a resonance: it swallows a band.
#[derive(Clone, Copy, Default)]
pub(super) struct Zero {
    k: [f32; 3],
    way: [f32; 3],
    x: [f32; 2],
}

impl Zero {
    fn at(hz: f32, width: f32, rate: f32) -> [f32; 3] {
        let [b, c] = Pole::at(hz, width, rate);
        let a = (1. - b - c).recip();
        [a, -b * a, -c * a]
    }

    fn glide(&mut self, hz: f32, width: f32, rate: f32, n: f32) {
        let k = Self::at(hz, width, rate);
        if self.k[0] == 0. {
            self.k = k;
        }
        self.way = std::array::from_fn(|i| (k[i] - self.k[i]) / n);
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        for (k, way) in self.k.iter_mut().zip(self.way) {
            *k += way;
        }
        let y = self.k[0] * x + self.k[1] * self.x[0] + self.k[2] * self.x[1];
        self.x = [x, self.x[0]];
        y
    }
}

/// A band of noise, as loud at its centre whatever its width.
#[derive(Clone, Copy, Default)]
struct Band {
    g: f32,
    b: f32,
    c: f32,
    x: [f32; 2],
    y: [f32; 2],
}

impl Band {
    fn set(&mut self, hz: f32, width: f32, rate: f32) {
        let hz = hz.min(0.45 * rate);
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let alpha = sin * (0.5 * width / hz).min(3.);
        let norm = (1. + alpha).recip();
        self.g = alpha * norm;
        self.b = 2. * cos * norm;
        self.c = -(1. - alpha) * norm;
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.g * (x - self.x[1]) + self.b * self.y[0] + self.c * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// How often the pulses are worked out within one sample of sound. Their
/// closing snap is sharper than the sound can carry and would fold back.
const FINE: usize = 4;
const TAPS: usize = 32;
const SHAPES: usize = 48;

/// One shape of the glottal pulse in a period of length one.
#[derive(Clone, Copy, Default)]
struct Shape {
    close: f32,
    omega: f32,
    alpha: f32,
    decay: f32,
    rise: f32,
    fall: f32,
    rest: f32,
}

impl Shape {
    fn new(rd: f32) -> Self {
        let ra = (-1. + 4.8 * rd) / 100.;
        let rk = (22.4 + 11.8 * rd) / 100.;
        let rg = 0.25 * rk * (0.5 + 1.2 * rk) / (0.11 * rd - ra * (0.5 + 1.2 * rk));
        let ta = f64::from(ra.max(0.004));
        let tp = f64::from(1. / (2. * rg));
        let te = (tp * f64::from(1. + rk)).min(0.97);
        let omega = std::f64::consts::PI / tp;
        let span = 1. - te;
        // The return to rest, then the growth that makes the flow end where
        // it began.
        let mut decay = 1. / ta;
        for _ in 0..40 {
            decay = (1. - (-decay * span).exp()) / ta;
        }
        let back = (-decay * span).exp();
        let returned = ((1. - back) / decay - span * back) / (decay * ta);
        let opened = |alpha: f64| {
            let (s, c) = (omega * te).sin_cos();
            // Flow at closure for a closing slope of one.
            let e0 = -1. / ((alpha * te).exp() * s);
            e0 * ((alpha * te).exp() * (alpha * s - omega * c) + omega)
                / (alpha * alpha + omega * omega)
        };
        let (mut lo, mut hi) = (-60_f64, 200_f64);
        for _ in 0..70 {
            let mid = 0.5 * (lo + hi);
            if opened(mid) > returned {
                lo = mid
            } else {
                hi = mid
            }
        }
        let alpha = 0.5 * (lo + hi);
        let e0 = -1. / ((alpha * te).exp() * (omega * te).sin());
        Self {
            close: te as f32,
            omega: omega as f32,
            alpha: alpha as f32,
            decay: decay as f32,
            rise: e0 as f32,
            fall: (1. / (decay * ta)) as f32,
            rest: back as f32,
        }
    }
}

/// The folds, one beat after another.
struct Glottis {
    shapes: Vec<Shape>,
    filter: [f32; TAPS],
    /// Fine samples of the pulses, newest last.
    past: [f32; TAPS],
    phase: f32,
    step: f32,
    /// A turning arrow and its growth give the open part of the pulse
    /// without a sine or an exponential for every sample.
    arrow: [f32; 2],
    turn: [f32; 2],
    fading: f32,
    fade: f32,
    shape: Shape,
    gain: f32,
    odd: bool,
    wander: f32,
    noise: u32,
    /// How far the folds stand open, 0 to 1.
    pub open: f32,
}

impl Glottis {
    fn new(seed: u64, rate: f32) -> Self {
        // A windowed low-pass at the edge of what the sound can carry.
        let cut = 0.46 / FINE as f32;
        let mid = (TAPS - 1) as f32 / 2.;
        let mut filter = std::array::from_fn(|i| {
            let x = i as f32 - mid;
            let w =
                0.42 + 0.5 * (PI * x / (mid + 0.5)).cos() + 0.08 * (TAU * x / (mid + 0.5)).cos();
            w * (TAU * cut * x).sin() / (PI * x)
        });
        let sum: f32 = filter.iter().sum();
        filter.iter_mut().for_each(|x| *x /= sum);
        let _ = rate;
        Self {
            shapes: (0..SHAPES)
                .map(|i| Shape::new(0.35 + 0.05 * i as f32))
                .collect(),
            filter,
            past: [0.; TAPS],
            phase: 1.,
            step: 0.,
            arrow: [0.; 2],
            turn: [1., 0.],
            fading: 0.,
            fade: 1.,
            shape: Shape::default(),
            gain: 0.,
            odd: false,
            wander: 0.,
            noise: ((seed ^ (seed >> 32)) as u32).max(1),
            open: 0.,
        }
    }

    fn beat(&mut self, p: &Posture, rate: f32) {
        let (a, b) = (random(&mut self.noise), random(&mut self.noise));
        self.odd = !self.odd;
        // Neighbouring beats resemble each other more than distant ones.
        self.wander = 0.6 * self.wander + 0.8 * a;
        let late = 0.0042 * p.rough * self.wander + if self.odd { 0.16 } else { -0.16 } * p.creak;
        let weak = 1. + 0.030 * p.rough * b - if self.odd { 0.45 * p.creak } else { 0. };
        let hz = p.hertz.clamp(45., 700.) * (1. - 0.2 * p.creak) * (1. + late);
        self.step = hz / (rate * FINE as f32);
        let i = ((p.slack - 0.35) / 0.05)
            .round()
            .clamp(0., (SHAPES - 1) as f32);
        self.shape = self.shapes[i as usize];
        self.gain = p.voice * weak;
        let growth = (self.shape.alpha * self.step).exp();
        let (sin, cos) = (self.shape.omega * self.step).sin_cos();
        self.turn = [growth * cos, growth * sin];
        // Start where within the first fine sample the beat falls.
        let grown = (self.shape.alpha * self.phase).exp() * self.shape.rise;
        let (sin, cos) = (self.shape.omega * self.phase).sin_cos();
        self.arrow = [grown * cos, grown * sin];
        self.fade = (-self.shape.decay * self.step).exp();
        self.fading = 0.;
    }

    /// The next sample of the slope of the flow through the folds.
    #[inline]
    fn tick(&mut self, p: &Posture, rate: f32) -> f32 {
        self.past.copy_within(FINE.., 0);
        for i in TAPS - FINE..TAPS {
            self.phase += self.step;
            if self.phase >= 1. {
                self.phase = if self.step > 0. { self.phase - 1. } else { 0. };
                self.beat(p, rate);
            }
            let y = if self.phase < self.shape.close {
                let y = self.arrow[1];
                let [c, s] = self.turn;
                self.arrow = [
                    self.arrow[0] * c - self.arrow[1] * s,
                    self.arrow[0] * s + self.arrow[1] * c,
                ];
                y
            } else {
                if self.fading == 0. {
                    self.fading = (-self.shape.decay * (self.phase - self.shape.close)).exp();
                }
                let y = -self.shape.fall * (self.fading - self.shape.rest);
                self.fading *= self.fade;
                y
            };
            self.past[i] = y * self.gain;
        }
        let open = if self.phase < self.shape.close {
            (PI * self.phase / self.shape.close).sin()
        } else {
            0.
        };
        self.open += (open - self.open) * 0.35;
        self.past.iter().zip(&self.filter).map(|(a, b)| a * b).sum()
    }
}

/// Resonances above the four that the mouth steers.
const UPPER: usize = 8;

pub(super) struct Formants {
    rate: f32,
    glottis: Glottis,
    noise: u32,
    /// The first resonance with the folds shut, and what it is with them
    /// open: the throat below then swallows part of it.
    low: [Pole; 2],
    open: [Pole; 2],
    high: [Pole; 2],
    upper: [Pole; UPPER],
    uppers: usize,
    hollow: (Zero, Pole),
    nose: [Pole; 4],
    trap: Zero,
    bands: [Band; 3],
    strength: [f32; 3],
    /// What passes through the cheeks and throat of a closed mouth.
    wall: [f32; 2],
    last: Posture,
    dull: f32,
    shelf: f32,
    previous: f32,
    size: f32,
    flat: f32,
    wide: f32,
    /// For the tube: takes away its own resonance and puts the right one there.
    mend: [(Zero, Pole); 4],
}

impl Formants {
    pub(super) fn new(seed: u64, size: f32, wide: f32, rate: f32) -> Self {
        let mut upper = [Pole::default(); UPPER];
        let mut uppers = 0;
        // The tube goes on ringing at even distances, ever more damped.
        for (i, p) in upper.iter_mut().enumerate() {
            let own = 1. + 0.02 * ((seed >> (8 * i)) as u8 as f32 / 127.5 - 1.);
            let hz = (4500. + 1000. * i as f32) * size * own;
            if hz < 0.47 * rate {
                p.set(hz, (0.055 * hz + 30. * i as f32) * wide, rate);
                uppers = i + 1;
            }
        }
        let mut hollow = (Zero::default(), Pole::default());
        // Two small pockets beside the entrance of the throat swallow a
        // narrow band (Dang and Honda 1997).
        let at = (4300. + 350. * ((seed >> 40) as u8 as f32 / 127.5 - 1.)) * size;
        hollow.0.glide(at, 420., rate, 1.);
        hollow.1.set(at, 1100., rate);
        Self {
            rate,
            glottis: Glottis::new(seed, rate),
            noise: ((seed >> 7) as u32 ^ 0x51ab_33c7).max(1),
            low: Default::default(),
            open: Default::default(),
            high: Default::default(),
            upper,
            uppers,
            hollow,
            nose: Default::default(),
            trap: Zero::default(),
            bands: Default::default(),
            strength: [0.; 3],
            wall: [0.; 2],
            last: Posture::default(),
            dull: 0.,
            shelf: 0.,
            previous: 0.,
            size,
            flat: 0.,
            wide,
            mend: Default::default(),
        }
    }

    /// Fills `out`, one step of the mouth long.
    pub(super) fn render(&mut self, p: &Posture, out: &mut [f32]) {
        let rate = self.rate;
        let n = out.len() as f32;
        let f = p.formants;
        // Wide enough to sound like flesh and not like pipes. A loose voice
        // and an open nose damp the first resonance further.
        let loose = (p.slack - 0.8).max(0.);
        let w = self.wide;
        let b1 = w * (52. + 0.035 * f[0] + 30. * loose + 70. * p.nose * (1. - p.lid));
        let b2 = w * (58. + 0.022 * f[1] + 14. * loose);
        let b3 = w * (55. + 0.020 * f[2]);
        let b4 = w * (75. + 0.026 * f[3]);
        self.low[0].glide(f[0], b1, rate, n);
        self.low[1].glide(f[1], b2, rate, n);
        let gape = (0.35 + 0.5 * loose).min(1.);
        self.open[0].glide(f[0] * (1. + 0.07 * gape), b1 + 190. * gape, rate, n);
        self.open[1].glide(f[1] * (1. + 0.01 * gape), b2 + 70. * gape, rate, n);
        self.high[0].glide(f[2], b3, rate, n);
        self.high[1].glide(f[3], b4, rate, n);
        let s = self.size;
        self.nose[0].glide(265. * s, 65., rate, n);
        self.nose[1].glide(1020. * s, 190., rate, n);
        self.nose[2].glide(2150. * s, 260., rate, n);
        self.nose[3].glide(3050. * s, 380., rate, n);
        self.trap.glide(p.trap, 260., rate, n);
        let hiss = p.hiss.gain > 0. || self.last.hiss.gain > 0.;
        if p.hiss.gain > 0. {
            for ((band, &(hz, width, g)), s) in self
                .bands
                .iter_mut()
                .zip(&p.hiss.bands)
                .zip(&mut self.strength)
            {
                band.set(hz, width, rate);
                // Equal power whatever the rate of the sound.
                *s = g * (rate / 24_000.).sqrt();
            }
        }
        let old = self.last;
        let mouth = |p: &Posture| 1. - p.lid;
        for (i, y) in out.iter_mut().enumerate() {
            let t = (i + 1) as f32 / n;
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let pulse = self.glottis.tick(p, rate);
            let open = self.glottis.open;
            let white = random(&mut self.noise);
            // Breath is thickest while the folds stand open. Without a voice
            // it flows evenly.
            let gust = if p.voice > 0.02 {
                0.25 + 1.1 * open
            } else {
                0.75
            };
            self.flat += (white - self.flat) * 0.75;
            let breath = 0.42 * self.flat * gust * mix(old.breath, p.breath);
            let source = pulse + breath;
            // Folds that beat turn into swallowed air when they part.
            let gate = if p.voice > 0.02 { open } else { 0.8 };
            let mut x = self.low[0].between(source, &mut self.open[0], gate);
            x = self.low[1].between(x, &mut self.open[1], gate);
            x = self.high[0].tick(x);
            x = self.high[1].tick(x);
            x = self.hollow.1.tick(self.hollow.0.tick(x));
            for q in &mut self.upper[..self.uppers] {
                x = q.tick(x);
            }
            // A hall full of people speaks brighter than the model's pulses
            // allow: the mean spectrum of Byrne and others (1994).
            self.shelf += (x - self.shelf) * (1. - (-TAU * 2600. / rate).exp());
            x += 0.8 * (x - self.shelf);
            // Behind closed lips only a dull murmur is left.
            self.wall[0] += (x - self.wall[0]) * (900. / rate);
            self.wall[1] += (self.wall[0] - self.wall[1]) * (900. / rate);
            let mut sum = x * mix(mouth(&old), mouth(p))
                + 0.55 * self.wall[1] * mix(old.lid, p.lid) * (1. - mix(old.nose, p.nose));
            let port = mix(
                old.nose * (0.22 + 0.78 * old.lid),
                p.nose * (0.22 + 0.78 * p.lid),
            );
            if port > 0.005 || old.nose > 0.005 {
                let mut v = source;
                for q in &mut self.nose {
                    v = q.tick(v);
                }
                sum += 0.52 * port * self.trap.tick(v);
            }
            if hiss {
                let flow = white - 0.3 * self.previous;
                let h: f32 = self
                    .bands
                    .iter_mut()
                    .zip(&self.strength)
                    .map(|(b, s)| s * b.tick(flow))
                    .sum();
                // Voiced hisses come in gusts too.
                let gust = if p.voice > 0.05 { 0.5 + open } else { 1. };
                sum += h * mix(old.hiss.gain, p.hiss.gain) * gust;
            }
            self.previous = white;
            // Air rounds off the very highest a little.
            self.dull += (sum - self.dull) * 0.86;
            *y = self.dull;
        }
        self.last = *p;
    }

    /// The pulses, breath and hisses of the folds and the mouth, sent through
    /// a real tube in place of a row of resonances. Where the short tube
    /// resonates in the wrong place, four filters move its peaks to where the
    /// posture says they belong.
    pub(super) fn render_tube(&mut self, p: &Posture, tube: &mut Tract, out: &mut [f32]) {
        let rate = self.rate;
        let n = out.len() as f32;
        tube.shape_to(p);
        let own = tube.resonances(rate);
        let w = self.wide;
        for (i, &aim) in p.formants.iter().enumerate() {
            // A peak that has merged with another is left alone.
            let at = if own[i] > 0. { own[i] } else { aim };
            // Through the nose the closed mouth steers nothing.
            let at = at + (aim - at) * p.lid * p.nose;
            let width = w * [60., 85., 130., 190.][i];
            self.mend[i]
                .0
                .glide(at, width * if at == aim { 1. } else { 1.15 }, rate, n);
            self.mend[i].1.glide(aim, width, rate, n);
        }
        let hiss = p.hiss.gain > 0. || self.last.hiss.gain > 0.;
        if p.hiss.gain > 0. {
            for ((band, &(hz, width, g)), s) in self
                .bands
                .iter_mut()
                .zip(&p.hiss.bands)
                .zip(&mut self.strength)
            {
                band.set(hz, width, rate);
                *s = g;
            }
        }
        let old = self.last;
        for (i, y) in out.iter_mut().enumerate() {
            let t = (i + 1) as f32 / n;
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let pulse = self.glottis.tick(p, rate);
            let open = self.glottis.open;
            let white = random(&mut self.noise);
            let gust = if p.voice > 0.02 {
                0.25 + 1.1 * open
            } else {
                0.75
            };
            self.flat += (white - self.flat) * 0.75;
            let breath = 0.42 * self.flat * gust * mix(old.breath, p.breath);
            tube.glottis = 0.80 - 0.18 * open;
            let mut x = 3.8 * tube.tick(0.5 * (pulse + breath), t);
            // The tube answers with the pressure at the lips; the slope of
            // the flow already carries what the lips radiate.
            for (zero, pole) in &mut self.mend {
                x = pole.tick(zero.tick(x));
            }
            let mut sum = x * (1. - mix(old.lid, p.lid) * (0.6 + 0.15 * p.nose));
            if hiss {
                let flow = white - 0.3 * self.previous;
                let h: f32 = self
                    .bands
                    .iter_mut()
                    .zip(&self.strength)
                    .map(|(b, s)| s * b.tick(flow))
                    .sum();
                let gust = if p.voice > 0.05 { 0.5 + open } else { 1. };
                sum += h * mix(old.hiss.gain, p.hiss.gain) * gust;
            }
            self.previous = white;
            self.dull += (sum - self.dull) * 0.86;
            *y = self.dull;
        }
        self.last = *p;
    }

    pub(super) fn step(rate: f32) -> usize {
        (rate * STEP).round() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pulse_ends_where_it_began_and_slackness_dulls_it() {
        let mut tops = Vec::new();
        for rd in [0.4, 1., 2., 2.7] {
            let s = Shape::new(rd);
            let n = 20_000;
            let (mut flow, mut top, mut steep) = (0_f64, 0_f64, 0_f64);
            for i in 0..n {
                let t = i as f32 / n as f32;
                let y = if t < s.close {
                    s.rise * (s.alpha * t).exp() * (s.omega * t).sin()
                } else {
                    -s.fall * ((-s.decay * (t - s.close)).exp() - s.rest)
                };
                flow += f64::from(y) / f64::from(n);
                top = top.max(flow);
                steep = steep.min(f64::from(y));
            }
            assert!(flow.abs() < 0.02 * top, "{rd}: {flow} of {top}");
            assert!((steep + 1.).abs() < 0.03, "{rd}: {steep}");
            tops.push(top);
        }
        // The same snap at the end of an ever larger puff of air.
        assert!(tops.windows(2).all(|w| w[1] > w[0]), "{tops:?}");
    }

    #[test]
    fn the_folds_beat_at_the_pitch_asked_for_at_any_rate() {
        for rate in [24_000., 32_000., 48_000.] {
            for hz in [70., 118., 236., 410.] {
                let p = Posture {
                    hertz: hz,
                    voice: 1.,
                    slack: 1.,
                    ..Default::default()
                };
                let mut g = Glottis::new(7, rate);
                let mut beats = 0;
                let mut before = false;
                for _ in 0..rate as usize {
                    g.tick(&p, rate);
                    let shut = g.phase >= g.shape.close;
                    beats += usize::from(shut && !before);
                    before = shut;
                }
                assert!((beats as f32 - hz).abs() < 3., "{beats} for {hz} at {rate}");
            }
        }
    }
}
