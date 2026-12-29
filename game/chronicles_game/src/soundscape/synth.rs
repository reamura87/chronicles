//! All oscillators, envelopes and filters run at a fixed audio rate. Embedded calls
//! require no file decoders or allocations are needed in the callback.
use super::*;
use std::f32::consts::TAU;
pub(super) const RATE: u32 = 24000;
pub(super) const DT: f32 = 1. / RATE as f32;

pub(super) struct Noise(u32);
impl Noise {
    #[cfg(test)]
    pub(super) fn new(seed: u32) -> Self {
        Self(seed)
    }
    pub(super) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 * (2. / u32::MAX as f32) - 1.
    }
}
#[derive(Default)]
pub(super) struct Filter(f32);
impl Filter {
    pub(super) fn low(&mut self, x: f32, a: f32) -> f32 {
        self.0 += a * (x - self.0);
        self.0
    }
}
#[derive(Default)]
struct Bed {
    low: Filter,
    bass: Filter,
    air: Filter,
    leaf: Filter,
    water: Filter,
    spray: Filter,
    drops: Filter,
    plip: f32,
    frequency: f32,
    phase: f32,
}
impl Bed {
    fn sample(&mut self, rand: &mut Noise, g: &Levels, t: f32) -> f32 {
        let x = rand.next();
        let low = self.low.low(x, 0.042);
        let body = low - self.bass.low(low, 0.012);
        let air = self.air.low(x, 0.22) - low;
        let leaves = self.leaf.low(rand.next(), 0.53);
        let gust = 0.83 + 0.11 * (t * 1.82).sin() + 0.06 * (t * 3.53).cos();
        let wind = (0.105 * body + 0.024 * air + 0.007 * leaves) * gust * g[WIND];
        let y = rand.next();
        let rumble = self.water.low(y, 0.108);
        let spray = self.spray.low(y, 0.54) - rumble;
        let surf = (0.5 + 0.5 * (t * 1.02 + 0.44 * (t * 0.8).sin()).sin()).powi(2);
        let swell = g[SURF] * (0.19 + 0.81 * surf);
        let rush = (0.19 * rumble + 0.053 * spray) * (g[ROAR] + 0.39 * g[STREAM] + 0.64 * swell);
        let rain = (self.drops.low(rand.next(), 0.75) - air) * 0.039 * g[RAIN];
        // Tiny upward sweeps, like bubbles bursting in moving shallows.
        if rand.next() > 0.9986 && self.plip < 0.002 {
            self.frequency = 1040. + 740. * rand.next();
            self.phase = 0.;
            self.plip = 0.038;
        }
        self.phase = (self.phase + self.frequency * DT).fract();
        self.frequency = (self.frequency + 0.56).min(3400.);
        self.plip *= 0.996;
        wind + rush + rain + self.plip * (TAU * self.phase).sin() * (g[STREAM] + 0.36 * g[RAIN])
    }
}

#[derive(Default)]
struct Bird {
    wait: f32,
    remaining: u8,
    age: f32,
    length: f32,
    base: f32,
    sweep: f32,
    phase: f32,
}
impl Bird {
    fn sing(&mut self, r: &mut Noise) -> f32 {
        if self.wait > 0. {
            self.wait -= DT;
            return 0.;
        }
        if self.age >= self.length {
            if self.remaining == 0 {
                self.remaining = 3 + (r.next() * 1.8 + 1.8) as u8;
                self.base = 2360. + 860. * r.next();
                self.wait = 3.6 + 2.1 * r.next();
            } else {
                self.wait = 0.071 + 0.053 * r.next();
            }
            self.remaining -= 1;
            self.length = 0.116 + 0.064 * r.next();
            self.sweep = 470. + 940. * r.next();
            self.age = 0.;
            return 0.;
        }
        let u = self.age / self.length;
        let hz =
            self.base + self.sweep * (u - 0.4) + 270. * (3.9 * u).sin() + 36. * (36. * u).sin();
        self.age += DT;
        self.phase = (self.phase + hz * DT).fract();
        let a = TAU * self.phase;
        let envelope = smooth(u * 9.) * smooth((1. - u) * 2.7);
        0.055 * envelope * (a.sin() + 0.13 * (2. * a).sin())
    }
}

#[derive(Default)]
struct Step {
    age: f32,
    kind: u32,
    pitch: f32,
    impact: Filter,
    grit: Filter,
    pan: f32,
    hard: f32,
}
impl Step {
    fn trigger(&mut self, kind: u32, r: &mut Noise) {
        self.kind = kind & 0xff;
        self.hard = if kind >> 8 > 0 { 1.45 } else { 1. };
        self.age = 0.;
        self.pitch = self.hard.powf(0.2) * (1. + 0.094 * r.next());
        self.pan = if self.pan > 0. { -0.105 } else { 0.105 };
    }
    fn sample(&mut self, r: &mut Noise) -> f32 {
        if self.kind == 0 || self.age > 0.23 {
            return 0.;
        }
        let t = self.age;
        self.age += DT;
        // Heel compression followed by the quieter toe scuff. The material
        // determines the resonant frequency, bandwidth and decay of the grit.
        let (hz, thump, grit, cutoff, decay) = match self.kind {
            k if k == Foot::Stone as u32 => (108., 0.25, 0.27, 0.81, 57.),
            k if k == Foot::Soil as u32 => (83., 0.22, 0.23, 0.39, 31.),
            k if k == Foot::Grass as u32 => (71., 0.16, 0.19, 0.64, 23.),
            k if k == Foot::Snow as u32 => (67., 0.15, 0.31, 0.48, 18.),
            k if k == Foot::Sand as u32 => (74., 0.14, 0.23, 0.51, 21.),
            _ => (92., 0.15, 0.23, 0.85, 21.),
        };
        let age = t * self.pitch;
        let heel = smooth(t * 670.) * (-age * decay).exp();
        let toe = (age - 0.065).max(0.);
        let brush = smooth(toe * 72.) * (-toe * 18.).exp() * smooth((0.23 - t) * 24.);
        let tone = (TAU * hz * age * (1.14 - 0.85 * age)).sin();
        let low = self.impact.low(r.next(), 0.10);
        let texture = self.grit.low(r.next(), cutoff);
        let mut sound = (tone + 1.7 * low) * thump * smooth(t * 510.) * (-age * 34.).exp()
            + texture * grit * (heel + brush * 0.68);
        if self.kind == Foot::Stone as u32 {
            sound += 0.077 * (TAU * 730. * age).sin() * heel;
        } else if self.kind == Foot::Water as u32 {
            sound += brush * (0.18 * texture + 0.034 * (TAU * age * (370. + 1860. * age)).sin());
        } else if self.kind == Foot::Grass as u32 || self.kind == Foot::Snow as u32 {
            sound += (heel + brush) * texture * 0.16 * (104. * age).sin().powi(4);
        }
        sound * self.hard
    }
}

/// A house on fire: a roar that breathes, and wood that cracks in it.
#[derive(Default)]
struct Blaze {
    low: Filter,
    deep: Filter,
    snap: Filter,
    crack: f32,
    pan: f32,
}
impl Blaze {
    fn sample(&mut self, r: &mut Noise, much: f32, t: f32) -> [f32; 2] {
        if much < 0.002 {
            return [0.; 2];
        }
        let x = r.next();
        let body = self.low.low(x, 0.075);
        let roar = body - self.deep.low(body, 0.008);
        let breath = 0.75 + 0.17 * (t * 5.3).sin() + 0.13 * (t * 8.9 + 1.7 * (t * 2.1).sin()).sin();
        if r.next() > 0.9992 - 0.0006 * much {
            self.crack = 0.35 + 0.65 * r.next().abs();
            self.pan = r.next();
        }
        self.crack *= 0.9955;
        let snap = self.snap.low(r.next(), 0.62) * self.crack * self.crack;
        let [roar, snap] = [0.62 * roar * breath * much, 0.42 * snap * much.sqrt()];
        [
            roar + snap * (0.7 - 0.5 * self.pan),
            roar + snap * (0.7 + 0.5 * self.pan),
        ]
    }
}

/// Many people who shout and run: voices that rise and break off, none of
/// them near enough to be understood.
#[derive(Default)]
struct Crowd {
    voices: [Voice; 6],
    air: Filter,
}
#[derive(Default)]
struct Voice {
    age: f32,
    long: f32,
    hz: f32,
    phase: f32,
    pan: f32,
}
impl Crowd {
    fn sample(&mut self, r: &mut Noise, much: f32) -> [f32; 2] {
        if much < 0.002 {
            return [0.; 2];
        }
        let mut out = [0.; 2];
        for (i, v) in self.voices.iter_mut().enumerate() {
            v.age += DT;
            if v.age > v.long {
                // Pauses are longer the fewer there are.
                v.age = -(0.2 + 1.4 * (1. - much)) * r.next().abs();
                v.long = 0.35 + 0.55 * r.next().abs();
                v.hz = [230., 410., 300., 520., 190., 460.][i] * (1. + 0.16 * r.next());
                v.pan = r.next();
            }
            if v.age <= 0. {
                continue;
            }
            let u = v.age / v.long;
            let hz = v.hz * (1. + 0.30 * (u * 2.2).min(1.) - 0.26 * u * u);
            v.phase = (v.phase + hz * DT).fract();
            let a = TAU * v.phase;
            let call = a.sin() + 0.7 * (2. * a).sin() + 0.45 * (3. * a).sin();
            let g = 0.034 * call * smooth(u * 7.) * smooth((1. - u) * 3.) * much;
            out[0] += g * (0.7 - 0.5 * v.pan);
            out[1] += g * (0.7 + 0.5 * v.pan);
        }
        let murmur = 0.030 * self.air.low(r.next(), 0.10) * much;
        [out[0] + murmur, out[1] + murmur]
    }
}

pub(super) struct Mixer {
    targets: Levels,
    gains: Levels,
    rand: Noise,
    beds: [Bed; 2],
    birds: [Bird; 2],
    step: Step,
    dread: dread::Dread,
    fauna: fauna_audio::Bank,
    timber: timber_audio::Bank,
    horses: horse_audio::Bank,
    rumble: Filter,
    sub: Filter,
    blaze: Blaze,
    crowd: Crowd,
    samples: u32,
}
impl Mixer {
    pub(super) fn new() -> Self {
        Self {
            targets: [0.; CHANNELS],
            gains: [0.; CHANNELS],
            rand: Noise(0x9e3779b9),
            beds: default(),
            birds: default(),
            step: default(),
            dread: default(),
            fauna: default(),
            timber: default(),
            horses: default(),
            rumble: default(),
            sub: default(),
            blaze: default(),
            crowd: default(),
            samples: 0,
        }
    }
    pub(super) fn set(
        &mut self,
        levels: Levels,
        contact: u32,
        happens: u32,
        fauna_calls: [u32; 4],
        timber_sfx: [u32; 4],
        (horses, wheels): ([u32; 8], [f32; 2]),
    ) {
        self.targets = levels;
        if levels[MASTER] > 0. {
            self.dread.happen(happens);
            self.fauna.trigger_many(fauna_calls);
            self.timber.trigger_many(timber_sfx);
            self.horses.trigger_many(horses, wheels);
        }
        if contact != 0 && levels[MASTER] > 0. {
            self.step.trigger(contact, &mut self.rand);
        }
    }
    pub(super) fn frame(&mut self) -> [f32; 2] {
        for (i, (level, target)) in self.gains.iter_mut().zip(self.targets).enumerate() {
            *level += (target - *level)
                * if i == MASTER {
                    0.0028
                } else if i == DREAD {
                    0.0005
                } else {
                    0.00014
                };
        }
        let t = self.samples as f32 * DT;
        self.samples = (self.samples + 1) % (RATE * 120);
        let a = self.birds[0].sing(&mut self.rand) * self.gains[BIRDS];
        let b = self.birds[1].sing(&mut self.rand) * self.gains[BIRDS];
        let step = self.step.sample(&mut self.rand);
        let much = self.gains[DREAD];
        let [near, wide] = self.dread.sample(&mut self.rand, much);
        let fauna_s = self.fauna.sample();
        let timber_s = self.timber.sample(&mut self.rand);
        let horses = self.horses.sample();
        // The world goes dull in ears that ring.
        let dull = 1. - 0.80 * much;
        let bass = self.rumble.low(self.rand.next(), 0.034);
        let thunder = (bass - self.sub.low(bass, 0.009)) * self.gains[THUNDER] * 1.04;
        let blaze = self.blaze.sample(&mut self.rand, self.gains[FIRE], t);
        let crowd = self.crowd.sample(&mut self.rand, self.gains[CROWD]);
        let mut audio = [0.; 2];
        for (i, sample) in audio.iter_mut().enumerate() {
            let side = 2. * i as f32 - 1.;
            let noise = self.beds[i].sample(&mut self.rand, &self.gains, t + 2. * side);
            let birds = if i == 0 { a + 0.38 * b } else { b + 0.38 * a };
            let pulse = (t * (3.2 + 0.35 * side)).fract();
            let trill = smooth(pulse * 16.)
                * smooth((0.61 - pulse) * 9.)
                * (t * TAU * (12. + side)).sin().powi(2);
            let insects = 0.012
                * trill
                * (TAU * t * (3710. + 213. * side)).sin()
                * (0.64 + 0.36 * (1.6 * t + side).cos())
                * self.gains[INSECTS];
            *sample = (((noise + birds + insects + thunder + fauna_s[i]) * dull
                + timber_s[i]
                + horses[i]
                + blaze[i]
                + crowd[i]
                + step * (1. + side * self.step.pan)
                + near
                + side * wide)
                * self.gains[MASTER])
                .clamp(-0.98, 0.98);
        }
        audio
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_stereo_output_stays_bounded_and_fades_to_silence() {
        let mut mixer = Mixer::new();
        mixer.set([1.; CHANNELS], 0, dread::STAB | dread::FALL, [0; 4], [0; 4], ([0; 8], [0.; 2]));
        let mut difference = 0.;
        for _ in 0..5 * RATE {
            let [l, r] = mixer.frame();
            assert!(l.abs() < 0.98 && r.abs() < 0.98);
            difference += (l - r).abs();
        }
        assert!(difference > 1.);
        mixer.set([0.; CHANNELS], 0, 0, [0; 4], [0; 4], ([0; 8], [0.; 2]));
        for _ in 0..RATE / 2 {
            mixer.frame();
        }
        assert!(mixer.frame()[0].abs() < 1e-6);
    }
    #[test]
    fn each_surface_has_a_distinct_transient_that_stops() {
        let mut levels = [0.; CHANNELS];
        levels[MASTER] = 1.;
        let mut energy = Vec::<f32>::new();
        for kind in 1..=6 {
            let mut mixer = Mixer::new();
            mixer.set(levels, kind, 0, [0; 4], [0; 4], ([0; 8], [0.; 2]));
            let power = (0..RATE / 3).map(|_| mixer.frame()[0].powi(2)).sum::<f32>();
            assert!(power > 0.1 && energy.iter().all(|e| (*e - power).abs() > 0.0001));
            assert_eq!(mixer.frame(), [0.; 2]);
            energy.push(power);
        }
    }
}
