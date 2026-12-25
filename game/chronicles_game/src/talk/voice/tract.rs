//! Short, branched acoustic waveguide. At 24 kHz one delay represents about
//! 14 mm. The first three or four sections connect the glottis to the soft palate.
//! Areas are relative, with vowel anchors tuned against the first three
//! formants of the neutral voice. These are acoustic approximations.
use super::{
    Tongue,
    articulation::{Gesture, Posture, ease},
};

const N: usize = 12;
const FORK: usize = 4;
const NOSE: usize = 8;
type Areas = [f32; N];

const REST: Areas = [
    1.24, 1.97, 1.76, 1.67, 1.89, 1.92, 2.05, 2.15, 2.11, 1.90, 1.48, 1.26,
];
const A: Areas = [
    0.73, 0.82, 0.58, 0.49, 0.72, 1.74, 3.13, 4.69, 5.34, 4.93, 4.62, 4.45,
];
const I: Areas = [
    0.69, 1.66, 3.13, 4.07, 3.46, 2.63, 1.15, 0.48, 0.28, 0.51, 1.17, 2.81,
];
const U: Areas = [
    1.74, 1.36, 1.24, 2.40, 1.59, 0.46, 0.32, 1.04, 4.47, 2.89, 0.85, 0.28,
];
const E: Areas = [
    0.74, 1.64, 2.14, 3.38, 3.21, 2.90, 1.94, 1.01, 0.84, 0.95, 2.13, 2.83,
];
const O: Areas = [
    1.20, 1.41, 0.80, 0.75, 0.79, 0.57, 0.82, 2.52, 5.67, 6.62, 2.92, 0.74,
];

// The back of the tongue affects the pharynx as the blade moves
// forward. The last two sections include lip rounding and protrusion.
impl Posture {
    fn areas(self) -> Areas {
        let (mid, high) = if self.front < 0. { (&O, &U) } else { (&E, &I) };
        std::array::from_fn(|i| {
            let raised = mid[i] + self.height.max(0.) * (high[i] - mid[i]);
            let open = REST[i] + self.front.abs() * (raised - REST[i]);
            open + (-self.height).max(0.) * (A[i] - open)
        })
    }
}

#[derive(Default, Clone, Copy)]
struct Junctions {
    reflection: Areas,
    fork: [f32; 3],
    inlet: f32,
    lips: f32,
    nose: f32,
}

fn reflect(a: f32, b: f32) -> f32 {
    (a - b) / (a + b)
}

// Pressure continuity and conservation of volume flow at each junction.
impl Junctions {
    fn new(area: Areas, port: f32) -> Self {
        let mut reflection = [0.; N];
        for i in 1..N {
            reflection[i] = reflect(area[i - 1], area[i]);
        }
        let a = area[FORK - 1];
        let b = area[FORK];
        let d = 2. / (a + b + port);
        Self {
            reflection,
            fork: [a * d, b * d, port * d],
            inlet: reflect(port, NASAL[1]),
            lips: (area[N - 1] / area[0]).sqrt() * (0.69 + 0.43 * (area[N - 1] / 3.2).min(1.)),
            nose: (port / area[0]).sqrt(),
        }
    }
}

const NASAL: [f32; NOSE] = [0., 1.8, 3.1, 4.3, 4.5, 3.4, 2.2, 1.2];

// Lumped mass, compliance and damping of the oral wall. A broad
// band-pass maps local pressure to tissue velocity. At resonance the
// shunt diverts only a fraction of the common pressure wave, leaving
// the differential wave unchanged. Coefficients stay fixed per voice.
#[derive(Default)]
struct Wall {
    a: f32,
    b: f32,
    loss: f32,
    z1: f32,
    z2: f32,
}

impl Wall {
    fn new(scale: f32) -> Self {
        let w = std::f32::consts::TAU * (230. * scale) / super::RATE as f32;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2. * 0.82);
        let norm = (1. + alpha).recip();
        Self {
            a: 2. * cos * norm,
            b: (1. - alpha) * norm,
            loss: 0.105 * alpha * norm,
            ..Self::default()
        }
    }

    #[inline]
    fn scatter(&mut self, forward: &mut f32, backward: &mut f32) -> f32 {
        let drive = (*forward + *backward) * self.loss;
        let velocity = drive + self.z1;
        self.z1 = self.a * velocity + self.z2;
        self.z2 = -drive - self.b * velocity;
        *forward -= velocity;
        *backward -= velocity;
        velocity
    }
}

#[derive(Default)]
pub(super) struct Tract {
    wall: Wall,
    right: Areas,
    left: Areas,
    outward: [f32; NOSE],
    inward: [f32; NOSE],
    area: Areas,
    velum: f32,
    tongue: Tongue,
    /// The first of the two stages through which the tongue is moved.
    heave: [f32; 2],
    /// How far lips, tip and back of the tongue are closed, and where.
    shut: [f32; 3],
    place: [(usize, f32); 3],
    from: Junctions,
    to: Junctions,
    active: bool,
    /// Steps of the wave in one sample. A small throat and mouth are
    /// crossed sooner, which raises every resonance together.
    step: f32,
    phase: f32,
    source: f32,
    lips: f32,
    past: [f32; 4],
    shape: [f32; 3],
    /// Opening of the soft palate during vowels.
    nasal: f32,
    /// Share by which a smile shortens the mouth.
    pub(super) smile: f32,
    /// How much of the returning wave the folds send back.
    pub(super) glottis: f32,
}

impl Tract {
    pub(super) fn new(scale: [f32; 3], nasal: f32) -> Self {
        // The mean sets the length. What is left is the speaker's own
        // proportion of throat, palate and lips.
        let step = scale.iter().sum::<f32>() / 3.;
        Self {
            step,
            nasal,
            shape: scale.map(|s| 1. + 2.6 * (s - step)),
            wall: Wall::new(1.),
            glottis: CLOSED,
            ..Self::default()
        }
    }

    pub(super) fn reset(&mut self) {
        if self.active {
            *self = Self {
                step: self.step,
                nasal: self.nasal,
                smile: self.smile,
                glottis: CLOSED,
                shape: self.shape,
                wall: Wall {
                    z1: 0.,
                    z2: 0.,
                    ..self.wall
                },
                ..Self::default()
            };
        }
    }

    /// Moves the mouth on by one block. Lips, tip and back of the tongue each
    /// follow their own aim and overlap from sound to sound. The approach to
    /// an aim through several slow stages is that of `VocalTractLab` (Birkholz,
    /// TU Dresden, GPL-3.0), written anew here for a far simpler mouth.
    pub(super) fn move_to(&mut self, g: Gesture, lead: f32, stress: f32) {
        let mut p = g.phone.tongue;
        let next = g.next.tongue;
        let left = g.duration - g.at - 1.;
        let close = |c: char| matches!(c, 'p' | 'b' | 'm' | 'f' | 'v' | 'h');
        if matches!(g.c, 'k' | 'g' | 'ŋ' | 'x') {
            // The back of the tongue meets the palate further forward
            // beside a front vowel, and leaves it high.
            p.front = -0.28 + 0.63 * next.front;
        }
        // Muscles lag, so the body of the tongue sets out for the next sound
        // well before this one has ended. Where the lips do the work it is
        // free to go at once.
        let blend = if g.c == ' ' {
            0.42
        } else if g.release_to_silence() {
            0.
        } else if close(g.c) {
            0.92
        } else if super::prosody::vowel(g.c) {
            // Into a consonant made elsewhere the vowel hardly bends.
            let reach = if close(g.after) { 0.15 } else { 0.85 };
            reach * ease((REACH + 1. - left) / (REACH + 1.))
        } else {
            0.35 + 0.60 * ease((REACH + 1. - left) / (REACH + 1.))
        };
        p.front += (next.front - p.front) * blend;
        p.height += (next.height - p.height) * blend;
        // The visible dorsum moves at the same rate as the oral sections.
        // Keep this in the acoustic clock, never in the render frame loop.
        let speed = if !self.active {
            1.
        } else if g.c == ' ' {
            0.24
        } else {
            // In a word that matters the tongue is moved with more care.
            0.52 + 0.10 * stress.min(1.4)
        };
        for (k, aim) in [p.front, p.height].into_iter().enumerate() {
            self.heave[k] += (aim - self.heave[k]) * speed;
        }
        self.tongue.front += (self.heave[0] - self.tongue.front) * speed;
        self.tongue.height += (self.heave[1] - self.tongue.height) * speed;
        let body = Posture {
            front: self.tongue.front,
            height: self.tongue.height,
            velum: 0.,
        }
        .areas();

        let (now, soon) = (seal(g.c), seal(g.after));
        for (k, shut) in self.shut.iter_mut().enumerate() {
            let mut aim = 0.;
            if let Some((organ, place, gap)) = now
                && organ == k
            {
                self.place[k] = (place, gap);
                let released = g.release < g.duration - 0.6 && g.at + 1. > g.release;
                aim = if released && !g.release_to_silence() {
                    0.55
                } else {
                    1.
                };
            } else if let Some((organ, place, gap)) = soon
                && organ == k
                && left < 2.5
                && g.c != ' '
            {
                if *shut < 0.15 {
                    self.place[k] = (place, gap);
                }
                aim = 0.62 * ease((3. - left) / 3.);
            }
            let quick = if !self.active {
                1.
            } else if aim == 1. {
                0.93
            } else if aim > *shut {
                0.55
            } else {
                // Letting go: the lips part fast, the back of the tongue slowly.
                [0.55, 0.50, 0.36][k]
            };
            *shut += (aim - *shut) * quick;
        }

        for (i, area) in self.area.iter_mut().enumerate() {
            let mut value = body[i] * self.shape[i / 4];
            if i >= 8 {
                value *= 1. + 0.16 * stress;
            }
            // A closure narrows what lies beside it too. Between open and
            // shut the area falls by equal ratios, as the ear judges it.
            for (shut, (place, gap)) in self.shut.iter().zip(self.place) {
                let near = match i.abs_diff(place) {
                    0 => 1.,
                    1 => 0.42,
                    2 => 0.12,
                    _ => continue,
                };
                let s = near * shut;
                let floor = if near < 1. { gap.max(0.35) } else { gap };
                if floor < value {
                    value *= (floor / value).powf(s);
                }
            }
            let speed = if !self.active {
                1.
            } else if g.c == ' ' {
                0.4
            } else {
                0.94
            };
            *area += (value - *area) * speed;
        }
        let own = if super::prosody::vowel(g.c) {
            self.nasal
        } else {
            0.
        };
        let opening = p.velum.max(own)
            + (next.velum - p.velum)
                * if g.release_to_silence() {
                    0.
                } else {
                    0.38 * lead
                };
        self.velum += (opening - self.velum) * if !self.active { 1. } else { 0.59 };
        if self.velum < 0.012 {
            self.velum = 0.;
        }
        self.from = self.to;
        self.to = Junctions::new(self.area, 0.91 * self.velum * self.velum);
        if !self.active {
            self.from = self.to;
            self.active = true;
        }
        if self.from.nose == 0. && self.to.nose == 0. {
            self.outward = [0.; NOSE];
            self.inward = [0.; NOSE];
        }
    }

    /// Sets the shape from the shared posture of the mouth instead of from a
    /// letter. The next step of the wave runs towards it.
    pub(super) fn shape_to(&mut self, p: &super::mouth::Posture) {
        let body = Posture {
            front: p.front.clamp(-1., 1.),
            height: p.height.clamp(-1., 1.),
            velum: 0.,
        }
        .areas();
        const PLACES: [usize; 4] = [11, 9, 8, 6];
        for (i, area) in self.area.iter_mut().enumerate() {
            let mut value = body[i] * self.shape[i / 4];
            for (shut, place) in p.narrow.iter().zip(PLACES) {
                let near = match i.abs_diff(place) {
                    0 => 1.,
                    1 => 0.35,
                    _ => continue,
                };
                let floor = if near < 1. { 0.35 } else { 0.03 };
                if floor < value {
                    value *= (floor / value).powf(near * shut);
                }
            }
            *area = value;
        }
        let port = if p.nose < 0.03 { 0. } else { 1.3 * p.nose };
        self.from = if self.active {
            self.to
        } else {
            Junctions::new(self.area, port)
        };
        self.to = Junctions::new(self.area, port);
        self.active = true;
        if self.from.nose == 0. && self.to.nose == 0. {
            self.outward = [0.; NOSE];
            self.inward = [0.; NOSE];
        }
    }

    /// Where the tube itself resonates, lowest first, at `rate`: the peaks of
    /// its answer, worked out from the reflections without sending a wave.
    pub(super) fn resonances(&self, rate: f32) -> [f32; 4] {
        let r = &self.to.reflection;
        let mut found = [0.; 4];
        let mut n = 0;
        let mut last = [0_f32; 2];
        let mut hz = 150.;
        const PACE: f32 = 40.;
        while n < 4 && hz < 5200. {
            // Phase over one section, there and back.
            let w = 2. * std::f32::consts::TAU * hz / (rate * self.step * (1. + self.smile));
            let (sin, cos) = (-w).sin_cos();
            // Ratio of the returning wave to the going one, from the lips in.
            let (mut re, mut im) = (-0.84_f32, 0_f32);
            for i in (0..N).rev() {
                let (a, b) = (re * cos - im * sin, re * sin + im * cos);
                (re, im) = (a, b);
                if i > 0 {
                    // (r + g) / (1 + r g)
                    let k = r[i];
                    let (pr, pi) = (k + re, im);
                    let (qr, qi) = (1. + k * re, k * im);
                    let d = qr * qr + qi * qi;
                    (re, im) = ((pr * qr + pi * qi) / d, (pi * qr - pr * qi) / d);
                }
            }
            let (ar, ai) = (1. - self.glottis * re, self.glottis * im);
            let near = ar * ar + ai * ai;
            if last[1] > 0. && last[0] > last[1] && near > last[1] {
                // The dip lies between the three points.
                let (a, b, c) = (last[0], last[1], near);
                let shift = 0.5 * (a - c) / (a - 2. * b + c);
                found[n] = hz - PACE + shift * PACE;
                n += 1;
            }
            last = [last[1], near];
            hz += PACE;
        }
        found
    }

    // Narrowest oral section and nasal port act as parallel outlets.
    pub(super) fn vent(&self) -> f32 {
        let gap = self.area[6..].iter().copied().fold(1., f32::min);
        (gap / (0.17 + gap) + 0.7 * self.velum).min(1.)
    }

    pub(super) fn tongue(&mut self, g: Gesture, index: usize, lead: f32) -> Tongue {
        // Contact at the alveolar ridge releases with the pressure burst.
        // R has one brief tap at the centre of the same acoustic gap.
        let elapsed = index as f32 + 0.5;
        let contact = match g.c {
            't' | 'd' => {
                if g.release_to_silence() {
                    1.
                } else {
                    (g.release + 0.55 - elapsed).clamp(0., 1.)
                }
            }
            'r' => (1. - (elapsed - g.duration * 0.44).abs() * 0.86).max(0.),
            'n' | 'l' => 0.96 - 0.44 * lead,
            's' | 'z' => 0.52 - 0.23 * lead,
            'j' | 'c' | 'ʃ' | 'ɲ' => 0.32 - 0.16 * lead,
            _ => 0.,
        };
        let anticipate = if matches!(g.after, 'n' | 'l' | 't' | 'd' | 'r') {
            lead * 0.34
        } else {
            0.
        };
        let target = contact.max(anticipate);
        self.tongue.tip += (target - self.tongue.tip) * if g.c == 'r' { 0.96 } else { 0.78 };
        self.tongue
    }

    // Each junction uses incoming waves from the previous sample. Carry
    // the overwritten value to the next junction, avoiding a second buffer.
    #[inline]
    fn scatter(&mut self, i: usize, incoming: f32, f: f32) -> f32 {
        let r = mix(self.from.reflection[i], self.to.reflection[i], f);
        let back = self.left[i];
        let reflected = r * (incoming - back);
        self.left[i - 1] = 0.996 * (back + reflected);
        std::mem::replace(&mut self.right[i], 0.996 * (incoming + reflected))
    }

    #[inline]
    fn nose(&mut self, input: f32, f: f32) -> f32 {
        let mut through = std::mem::replace(&mut self.outward[0], input);
        for k in 1..NOSE {
            let r = if k == 1 {
                mix(self.from.inlet, self.to.inlet, f)
            } else {
                reflect(NASAL[k - 1], NASAL[k])
            };
            let reflected = r * (through - self.inward[k]);
            self.inward[k - 1] = 0.986 * (self.inward[k] + reflected);
            through = std::mem::replace(&mut self.outward[k], 0.986 * (through + reflected));
        }
        self.inward[NOSE - 1] = -0.79 * through;
        through * mix(self.from.nose, self.to.nose, f)
    }

    // Advance the wave at the speaker's own rate and read it back at the
    // rate of the sound, two steps late, on a smooth curve through four.
    #[inline]
    pub(super) fn tick(&mut self, source: f32, f: f32) -> f32 {
        let step = self.step * (1. + self.smile);
        self.phase += step;
        while self.phase >= 1. {
            self.phase -= 1.;
            let now = mix(source, self.source, self.phase / step);
            let sound = self.advance(now, f);
            self.past.rotate_left(1);
            self.past[3] = sound;
        }
        self.source = source;
        let [a, b, c, d] = self.past;
        let x = self.phase;
        let bend = 0.5 * (3. * (b - c) + d - a);
        b + x * (0.5 * (c - a) + x * (a - 2.5 * b + 2. * c - 0.5 * d + x * bend))
    }

    // Keep the fixed runs on either side of the velum branch-free.
    // All reflection changes interpolate over the current 10 ms block.
    #[inline]
    fn advance(&mut self, source: f32, f: f32) -> f32 {
        let mut incoming = self.right[0];
        self.right[0] = source + self.glottis * self.left[0];
        for i in 1..FORK {
            incoming = self.scatter(i, incoming, f);
        }

        let mut nasal = 0.;
        if self.from.nose > 0. || self.to.nose > 0. {
            let j = |k: usize| mix(self.from.fork[k], self.to.fork[k], f);
            let back = self.left[FORK];
            let pressure = j(0) * incoming + j(1) * back + j(2) * self.inward[0];
            nasal = self.nose(pressure - self.inward[0], f);
            self.left[FORK - 1] = 0.996 * (pressure - incoming);
            incoming = std::mem::replace(&mut self.right[FORK], 0.996 * (pressure - back));
        } else {
            incoming = self.scatter(FORK, incoming, f);
        }

        for i in FORK + 1..N {
            incoming = self.scatter(i, incoming, f);
        }
        // The higher a sound, the more of it leaves through the lips and
        // the less comes back, so the tube never rings like metal.
        let last = std::mem::replace(&mut self.lips, incoming);
        self.left[N - 1] = -0.84 * (0.80 * incoming + 0.20 * last);
        // Couple the two newly scattered waves behind the tongue before
        // they propagate on the next sample. A little sound radiates
        // through the wall even during complete lip closure.
        let tissue = self.wall.scatter(&mut self.right[5], &mut self.left[5]);
        incoming * mix(self.from.lips, self.to.lips, f) + 1.22 * nasal + 0.52 * tissue
    }
}

/// Blocks by which the tongue sets out early.
const REACH: f32 = 3.5;

/// The organ that narrows the mouth for a sound, where, and the area it leaves.
fn seal(c: char) -> Option<(usize, usize, f32)> {
    let (organ, place) = match c {
        'p' | 'b' | 'm' => (0, 11),
        'f' | 'v' => (0, 10),
        'n' | 't' | 'd' | 's' | 'z' | 'l' | 'r' => (1, 9),
        'ɲ' | 'j' | 'c' | 'ʃ' => (1, 8),
        'k' | 'g' | 'ŋ' | 'x' => (2, 6),
        _ => return None,
    };
    let gap = match c {
        'l' | 'r' => 0.52,
        's' | 'z' | 'ʃ' | 'x' | 'f' | 'v' => 0.12,
        _ => 0.025,
    };
    Some((organ, place, gap))
}

/// Reflection at the folds, averaged over a beat of the voice.
const CLOSED: f32 = 0.715;

fn mix(a: f32, b: f32, amount: f32) -> f32 {
    a + (b - a) * amount
}

#[cfg(test)]
mod tests {
    use super::super::{BLOCK, RATE};
    use super::*;

    // Probe the acoustic response directly, independent of the pitch of
    // the glottis or the distribution of harmonics in a particular seed.
    fn impulse(c: char) -> [f32; 1024] {
        let mut tract = Tract::new([1.; 3], 0.);
        tract.move_to(Gesture::new(c, ' ', 9, false), 0., 0.);
        std::array::from_fn(|n| tract.tick(if n == 0 { 1. } else { 0. }, 1.))
    }

    #[test]
    fn tissue_has_a_damped_low_resonance_and_clears_between_phrases() {
        let response = |hz: f32| {
            let mut wall = Wall::new(1.);
            let mut power = 0.;
            for i in 0..2400 {
                let mut input = (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin();
                let mut back = 0.;
                power += wall.scatter(&mut input, &mut back).powi(2);
            }
            power
        };
        let peak = response(230.);
        assert!(peak > 4. * response(70.) && peak > 4. * response(900.));
        let mut tract = Tract::new([1.1; 3], 0.);
        let g = Gesture::new('a', ' ', 9, false);
        tract.move_to(g, 0., 0.);
        for _ in 0..40 {
            tract.tick(0.3, 1.);
        }
        assert_ne!(tract.wall.z1, 0.);
        let loss = tract.wall.loss;
        tract.reset();
        assert_eq!(tract.wall.loss, loss);
        tract.move_to(g, 0., 0.);
        for _ in 0..BLOCK {
            assert_eq!(tract.tick(0., 1.), 0.);
        }
    }

    #[test]
    fn the_resonances_worked_out_are_those_a_wave_finds() {
        for (front, height) in [(0., -1.), (1., 1.), (-1., 1.), (1., 0.)] {
            let mut tract = Tract::new([1.05; 3], 0.);
            tract.shape_to(&super::super::mouth::Posture {
                front,
                height,
                ..Default::default()
            });
            let out: Vec<f32> = (0..2048)
                .map(|n| tract.tick(if n == 0 { 1. } else { 0. }, 1.))
                .collect();
            let power = |hz: f32| {
                let w = std::f32::consts::TAU * hz / RATE as f32;
                let (mut re, mut im) = (0., 0.);
                for (n, x) in out.iter().enumerate() {
                    let (s, c) = (w * n as f32).sin_cos();
                    re += x * c;
                    im += x * s;
                }
                re * re + im * im
            };
            for hz in &tract.resonances(RATE as f32)[..3] {
                let peak = (-20..=20)
                    .map(|i| hz + 10. * i as f32)
                    .max_by(|a, b| power(*a).total_cmp(&power(*b)))
                    .unwrap();
                assert!(
                    (peak - hz).abs() < 0.05 * hz + 30.,
                    "{front} {height}: {hz} {peak}"
                );
            }
        }
    }

    #[test]
    fn vowel_resonances_follow_tongue_height_and_frontness() {
        for (c, first, second) in [
            ('a', 780, 1240),
            ('i', 290, 2280),
            ('u', 330, 820),
            ('e', 420, 2010),
            ('o', 510, 900),
        ] {
            let response = impulse(c);
            let power = |hz: i32| {
                let omega = std::f32::consts::TAU * hz as f32 / RATE as f32;
                let mut re = 0.;
                let mut im = 0.;
                for (n, x) in response.iter().enumerate() {
                    let (sine, cosine) = (omega * n as f32).sin_cos();
                    re += x * cosine;
                    im += x * sine;
                }
                re * re + im * im
            };
            for center in [first, second] {
                let peak = (center - 150..=center + 150)
                    .step_by(10)
                    .max_by(|&a, &b| power(a).total_cmp(&power(b)))
                    .unwrap();
                assert!(
                    (peak - center).abs() <= 65,
                    "{c}: peak {peak} Hz, target {center} Hz"
                );
            }
        }
    }

    #[test]
    fn nasal_phones_share_a_port_but_close_at_different_places() {
        for scale in [0.96, 1.09] {
            for (c, constriction) in [('m', 11), ('n', 9), ('ɲ', 8), ('ŋ', 6)] {
                let mut tract = Tract::new([scale; 3], 0.);
                tract.move_to(Gesture::new(c, ' ', 8, false), 0., 0.);
                assert!(tract.to.nose > 0.);
                assert!(tract.area[constriction] < 0.04);
                let mut power = 0.;
                for i in 0..BLOCK {
                    tract.tick(if i == 0 { 1. } else { 0. }, 1.);
                    power += tract.outward[NOSE - 1].powi(2);
                }
                assert!(power > 0.001);
            }
        }
    }

    #[test]
    fn velum_anticipates_nasals_then_closes_and_clears_its_history() {
        let mut tract = Tract::new([1.; 3], 0.);
        let vowel = Gesture::new('a', 'n', 9, false);
        tract.move_to(vowel, 0., 0.);
        assert_eq!(tract.to.nose, 0.);
        tract.move_to(vowel, 1., 0.);
        assert!(tract.to.nose > 0. && tract.from.nose == 0.);
        tract.move_to(Gesture::new('n', 'a', 6, false), 0., 0.);
        for i in 0..BLOCK {
            tract.tick(0.4, i as f32 / BLOCK as f32);
        }
        assert_ne!(tract.outward, [0.; NOSE]);
        for _ in 0..8 {
            tract.move_to(vowel, 0., 0.);
        }
        assert_eq!(tract.outward, [0.; NOSE]);
        assert_eq!(tract.inward, [0.; NOSE]);
        tract.reset();
        tract.move_to(vowel, 0., 0.);
        for _ in 0..BLOCK {
            assert_eq!(tract.tick(0., 1.), 0.);
        }
    }
}
