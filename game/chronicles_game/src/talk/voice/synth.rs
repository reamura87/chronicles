//! Small Indonesian-oriented source/filter voice. No samples or external
//! models. Airflow excites a moving vocal tract with a nasal branch.
//! Move the filters and glottis continuously, including across letter boundaries.
use super::{
    BLOCK, Frame, RATE, Speaker,
    articulation::{Gesture, JET_RADIUS, SIDE_RADIUS, ease, is_stop},
    prosody::{Contour, Delivery, vowel},
    tract::Tract,
};

#[derive(Clone, Copy, Default)]
struct Resonator {
    a: f32,
    b: f32,
}

impl Resonator {
    // Band-pass with a zero at DC and a fixed pole radius.
    fn tick(&mut self, x: f32, k: f32, r: f32) -> f32 {
        let y = x + k * self.a - r * r * self.b;
        let out = (y - self.b) * (1. - r);
        self.b = self.a;
        self.a = y;
        out
    }
}

/// How far speech rises and falls about the resting pitch.
const SPAN: f32 = 2.5;

/// A band raised by `gain` about `hz`, after Bristow-Johnson's cookbook.
#[derive(Clone, Copy, Default)]
struct Edge {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Edge {
    fn new(hz: f32, decibels: f32) -> Self {
        let gain = 10f32.powf(decibels / 40.);
        let (sin, cos) = (std::f32::consts::TAU * hz / RATE as f32).sin_cos();
        let alpha = sin / (2. * 0.9);
        let norm = (1. + alpha / gain).recip();
        Self {
            b: [
                (1. + alpha * gain) * norm,
                -2. * cos * norm,
                (1. - alpha * gain) * norm,
            ],
            a: [-2. * cos * norm, (1. - alpha / gain) * norm],
            z: [0.; 2],
        }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

fn random(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as f32 * (2. / u32::MAX as f32) - 1.
}

// A lightweight travelling cover over the two bulk masses. The lower
// surface drives the next layer through viscoelastic relaxation. The
// upper surface follows both that wave and its local attachment.
#[derive(Default)]
struct Mucosa {
    lower: f32,
    middle: f32,
    upper: f32,
}

impl Mucosa {
    #[inline]
    fn advance(&mut self, lower: f32, upper: f32, rate: f32) {
        self.lower += 0.32 * (lower - self.lower);
        self.middle += rate * (self.lower - self.middle);
        self.upper += rate * (0.52 * self.middle + 0.48 * upper - self.upper);
    }

    #[inline]
    fn jet(&self, gap: f32, drive: f32) -> (f32, f32) {
        // Normalized Bernoulli relation, with density/2 absorbed into
        // the units. The jet separates at the narrowest section, so
        // there is no downstream pressure recovery on a diverging wall.
        let inlet = (gap + self.lower).max(0.);
        let throat = inlet.min(gap + self.middle).min(gap + self.upper).max(0.);
        if throat == 0. {
            return (0., drive * drive);
        }
        let flow = throat * drive;
        // Small entrance correction regularizes contact. With the folds
        // shut, no air crosses and the full pressure acts from below.
        let speed = flow / (inlet + 0.015);
        (flow, drive * drive - speed * speed)
    }
}

// Two coupled edges of a symmetric glottis. Displacement is measured
// from equilibrium, time in radians of the requested fundamental.
// The upper edge has a quarter of the lower edge's effective mass.
#[derive(Default)]
struct Folds {
    cover: Mucosa,
    pressure: f32,
    drive: f32,
    aspiration: f32,
    lower: f32,
    upper: f32,
    lower_speed: f32,
    upper_speed: f32,
    flow: f32,
    mean_flow: f32,
    gap: f32,
    jitter: f32,
    shimmer: f32,
}

impl Folds {
    #[inline]
    fn advance(&mut self, step: f32, shape: Phonation, rng: &mut u32) -> f32 {
        if self.gap == 0. {
            // Start from contact with a small pressure-driven kick.
            self.gap = shape.gap;
            self.lower = -self.gap;
            self.upper = -self.gap;
            self.cover = Mucosa {
                lower: -self.gap,
                middle: -self.gap,
                upper: -self.gap,
            };
            self.pressure = shape.drive * shape.drive;
            self.drive = shape.drive;
            self.lower_speed = 0.84 * shape.drive;
        }
        self.gap += (shape.gap - self.gap) * 0.024;
        // Smooth the square root of transglottal pressure across the
        // 10 ms controller boundaries before differentiating the flow.
        self.drive += (shape.drive - self.drive) * 0.0177;
        // Compensate for the rise in natural frequency at tighter closure.
        let dt = step * std::f32::consts::TAU * shape.tuning * (1. + self.jitter);
        let spring = 0.32 * (self.upper - self.lower);
        let v = self.lower_speed;
        // The preceding jet loads the lower mass. A reduced Rayleigh
        // term sustains vibration and limits amplitude at high pressure.
        let work = (0.62 * self.drive - 0.14 - 0.52 * v * v) * v + 0.14 * self.pressure;
        let lower_contact = (-self.lower - self.gap).max(0.);
        let upper_contact = (-self.upper - self.gap).max(0.);
        self.lower_speed += dt * (work - 0.83 * self.lower + spring + 0.72 * lower_contact);
        self.upper_speed += dt
            * 4.
            * (-0.21 * self.upper - spring - 0.21 * self.upper_speed + 0.18 * upper_contact);
        let previous = self.lower;
        self.lower += dt * self.lower_speed;
        self.upper += dt * self.upper_speed;
        if previous <= 0. && self.lower > 0. {
            self.jitter = 0.51 * self.jitter + random(rng) * shape.jitter;
            self.shimmer = 0.56 * self.shimmer + random(rng) * (0.008 + 1.6 * shape.jitter);
        }
        self.cover.advance(self.lower, self.upper, shape.wave_rate);
        let (jet, pressure) = self.cover.jet(self.gap, self.drive);
        self.pressure = pressure;
        // A diverging exit sheds a noisier jet as the lower edge
        // closes. No jet aspiration survives sustained contact.
        let divergence = (self.cover.upper - self.cover.lower).clamp(0., 1.);
        let hiss = jet * (0.004 + 0.020 * divergence);
        self.aspiration += (hiss - self.aspiration) * 0.134;
        // Air inertia delays the peak. Radiate the flow derivative.
        // Firm folds shut with a snap that rings through the high
        // resonances. Loose ones let the flow die away.
        let slope = (jet - self.flow) / (shape.snap + 0.77 * jet + dt);
        self.flow += dt * slope;
        slope * (0.65 + self.shimmer)
    }
}

#[derive(Clone, Copy)]
struct Phonation {
    gap: f32,
    wave_rate: f32,
    tuning: f32,
    drive: f32,
    air: f32,
    jitter: f32,
    snap: f32,
}

// Normalized pressure and air supply, integrated in 10 ms units.
// The acoustic waveguide handles faster oscillations independently.
struct Airway {
    reserve: f32,
    lung: f32,
    oral: f32,
}

impl Airway {
    fn new() -> Self {
        Self {
            reserve: 1.,
            lung: 0.65,
            oral: 0.,
        }
    }

    fn rest(&mut self, intake: f32) {
        self.oral = if self.oral > 1e-6 {
            self.oral * 0.16
        } else {
            0.
        };
        self.reserve += (1. - self.reserve) * (0.24 * intake).min(1.);
        self.lung += (0.65 - self.lung) * 0.12;
    }

    // Implicit update for inflow through the folds and outflow through
    // the oral/nasal vents. Bounded even when an occlusion opens rapidly.
    fn advance(&mut self, dt: f32, inlet: f32, vent: f32) {
        self.oral = (self.oral + dt * inlet * self.lung) / (1. + dt * (inlet + 3.4 * vent));
        let used = dt * inlet * (self.lung - self.oral).max(0.);
        self.reserve = (self.reserve - 0.0065 * used).max(0.);
    }

    fn drive(&self) -> f32 {
        (self.lung - self.oral).max(0.).sqrt()
    }
}

pub(super) struct Synth {
    airway: Airway,
    noise: u32,
    pub(super) speaker: Speaker,
    pitch: f32,
    aim: f32,
    folds: Folds,
    jet: Resonator,
    side: Resonator,
    onset_pitch: f32,
    time: f32,
    // Slow changes in subglottal pressure and pitch, independent of
    // sample-rate aspiration and of the simulation RNG.
    drift_rng: u32,
    drift: f32,
    emphasis: f32,
    phrase: f32,
    tract: Tract,
    edge: Edge,
    warmth: f32,
    glottal_low: f32,
    murmur: f32,
    inhale_filters: [Resonator; 2],
    voice: f32,
    breath: f32,
    energy: f32,
    accent: f32,
    jaw: f32,
    round: f32,
    previous_noise: f32,
    air_gain: f32,
    roll: f32,
}

impl Synth {
    pub(super) fn new(speaker: Speaker) -> Self {
        Self {
            noise: ((speaker.seed ^ (speaker.seed >> 32)) as u32).max(1),
            speaker,
            pitch: speaker.base,
            aim: speaker.base,
            folds: Folds::default(),
            jet: Resonator::default(),
            side: Resonator::default(),
            onset_pitch: 0.,
            time: 0.,
            drift_rng: ((speaker.seed >> 28) as u32 ^ 0x76a1_e831).max(1),
            drift: 0.,
            emphasis: 0.,
            airway: Airway::new(),
            phrase: 0.,
            tract: Tract::new(speaker.tract, speaker.nasal),
            // The narrow tube just over the folds gathers the third to
            // the fifth resonance into one clear band.
            edge: Edge::new(
                2_650. * speaker.tract.iter().sum::<f32>() / 3.,
                6.5 * speaker.ring,
            ),
            warmth: 0.,
            glottal_low: 0.,
            murmur: 0.,
            inhale_filters: [Resonator::default(); 2],
            voice: 0.,
            breath: 0.,
            energy: 0.,
            accent: 0.,
            jaw: 0.,
            round: 0.,
            previous_noise: 0.,
            air_gain: 0.,
            roll: 0.,
        }
    }

    // Unvoiced intake through a relaxed tract. Taper both ends of each
    // breath and leave the final part of a hesitation completely quiet.
    pub(super) fn pause(&mut self, t: f32, air: f32, phrase_break: bool) -> ([f32; BLOCK], Frame) {
        let x = ((t - 0.08) / 0.79).clamp(0., 1.);
        let intake = ease(x / 0.31) * ease((1. - x) / 0.69);
        let gain = air * 0.036 * intake;
        self.airway.rest(air * intake);
        let mut pcm = [0.; BLOCK];
        if gain > 0. || self.air_gain > 0. {
            // The mouth opens early, then relaxes as the intake slows.
            let k = 1.80 + 0.045 * intake;
            let color = 0.42 + 0.32 * (1. - x);
            for (i, s) in pcm.iter_mut().enumerate() {
                let f = (i + 1) as f32 / BLOCK as f32;
                let noise = random(&mut self.noise);
                let flow = noise - 0.56 * self.previous_noise;
                self.previous_noise = noise;
                let hiss = self.inhale_filters[0].tick(flow, k, 0.962)
                    + color * self.inhale_filters[1].tick(flow, 1.58, 0.948);
                *s = (self.air_gain + (gain - self.air_gain) * f) * hiss;
            }
        } else {
            self.inhale_filters = [Resonator::default(); 2];
        }
        self.air_gain = gain;
        self.tract.reset();
        self.edge.z = [0.; 2];
        if phrase_break {
            self.folds = Folds::default();
            self.phrase = 0.;
            self.pitch += (self.speaker.base - self.pitch) * 0.12;
            self.aim = self.pitch;
        }
        self.onset_pitch = 0.;
        self.emphasis *= 0.85;
        self.drift *= 0.85;
        self.warmth = 0.;
        self.glottal_low = 0.;
        self.murmur = 0.;
        self.roll = 0.;
        self.voice = 0.;
        self.jet = Resonator::default();
        self.breath = 0.;
        self.energy = 0.;
        self.accent = 0.;
        self.jaw *= 0.42;
        self.round *= 0.46;
        self.time += 0.01;
        (
            pcm,
            Frame {
                open: self.jaw + gain * 0.68,
                round: self.round,
                ..Default::default()
            },
        )
    }

    pub(super) fn block(
        &mut self,
        g: Gesture,
        index: usize,
        delivery: Delivery,
        contour: Contour,
    ) -> ([f32; BLOCK], Frame) {
        let Gesture {
            c,
            after,
            phone: p,
            next,
            duration,
            ..
        } = g;
        let g = Gesture {
            at: index as f32,
            ..g
        };
        let t = (index as f32 + 0.5) / duration;
        let remaining = duration - index as f32 - 1.;
        let bridge = c == ' ';
        let stop = is_stop(c);
        let affricate = matches!(c, 'c' | 'j');
        let closed = stop && g.release_to_silence() && !affricate;
        let sil = g.release_to_silence() || after == 'ʔ';
        let arch = 4. * t * (1. - t);
        let stress = arch * contour.accent;
        // Let emphasis spill into the following sound. The pitch peak
        // trails the onset of pressure instead of restarting on each vowel.
        self.phrase += 0.01;
        let attack = ease(self.phrase / 0.095);
        self.emphasis +=
            (stress - self.emphasis) * if stress > self.emphasis { 0.32 } else { 0.14 };
        let air = &mut self.airway;
        let spent = 1. - air.reserve;
        let target = delivery.effort * (0.88 + 0.48 * self.emphasis - 0.30 * spent);
        air.lung += (target - air.lung) * if target > air.lung { 0.29 } else { 0.12 };
        self.drift += 0.016 * random(&mut self.drift_rng) - 0.065 * self.drift;
        // Short F0 perturbation from fold tension across a release.
        self.onset_pitch *= 0.75;
        if stop && index as f32 <= g.release && index as f32 + 1. > g.release && !closed {
            // As measured by Birkholz and Zhang for `VocalTractLab`.
            self.onset_pitch = if p.voice > 0. { -0.045 } else { 0.080 };
        }
        let melody = delivery.pitch
            + self.onset_pitch
            // High vowels lie a little higher, as the tongue pulls the folds.
            + 0.022 * p.tongue.height * p.voice
            + SPAN
                * delivery.range
                * (contour.base
                    + (contour.end - contour.base) * t
                    + 0.20 * self.emphasis
                    + 0.075 * (air.lung - 0.89)
                    - 0.03 * spent
                    - 0.085
                    - 0.09 * (1. - attack))
            + self.drift * self.speaker.vibrato
            + (0.004 + 0.036 * delivery.tremor) * (self.time * 33.7 * self.speaker.vibrato).sin()
            // Flutter of a living muscle, after Klatt and Klatt (1990).
            + 0.0035
                * self.speaker.rough
                * ((self.time * 79.8).sin() + (self.time * 44.6).sin() + (self.time * 29.5).sin());
        let f0 = self.speaker.base * (1. + melody).clamp(0.58, 2.1);
        // The muscles of the throat take a moment to follow, and neither
        // start nor stop with a jerk.
        let start = self.pitch;
        self.aim += (f0 - self.aim) * 0.50;
        self.pitch += (self.aim - self.pitch) * 0.55;
        // Low and nearly out of breath, the folds no longer beat evenly.
        let creak = self.speaker.creak
            * ease((-melody - 0.10) / 0.20)
            * (1. - 0.7 * delivery.air.min(1.4) / 1.4);
        // Gesture overlap in units of 10 ms. Short phones do not need to
        // reach a steady vowel before the tongue starts moving again.
        let width = if vowel(c) && matches!(after, 'w' | 'y' | 'l' | 'm' | 'n' | 'ŋ' | 'ɲ') {
            5.4
        } else if vowel(c) {
            4.8
        } else if stop {
            2.
        } else {
            3.2
        };
        let lead = ease(1. - remaining / width);
        self.tract.smile += (0.045 * delivery.smile - self.tract.smile) * 0.1;
        self.tract.move_to(g, lead, stress);
        let release = index as f32 - g.release;
        let popping = stop && !closed && release + 1. > 0.;
        // Split the integration at the sub-block release. The burst
        // draws on trapped pressure before the new outlet drains it.
        let sealed = if !stop {
            0.
        } else if closed {
            1.
        } else {
            (-release).clamp(0., 1.)
        };
        // Feed the previous block's mean aperture back into the airway.
        // Unvoiced jets bypass this modulation.
        let aperture = (self.folds.mean_flow - 0.40).clamp(-0.4, 0.6);
        let inlet = (0.30 + 0.15 * p.voice * aperture + 0.17 * (1. - p.voice) + 0.24 * p.breath)
            * delivery.air.sqrt();
        if sealed > 0. {
            air.advance(sealed, inlet, 0.008);
        }
        let trapped = air.oral;
        if sealed < 1. {
            air.advance(1. - sealed, inlet, self.tract.vent());
        }
        let drive = air.drive();
        let gain = (0.25 + 0.75 * drive)
            * (0.74 + 0.26 * delivery.effort)
            * (0.60 + 0.40 * self.emphasis + 0.10 * arch)
            * 1.12
            * (0.80 + 0.20 * attack);
        let jet_pressure = if stop { trapped } else { air.oral };
        let jet_drive = (0.52 + 0.74 * jet_pressure.sqrt()).min(1.36);
        let tail = if sil {
            // The voice dies away, it is not switched off.
            1. - 0.95 * ease(1. - remaining / (0.45 * duration).clamp(2.5, 5.5))
        } else if g.link && next.voice > 0.4 {
            1. - 0.23 * lead
        } else if g.link {
            1. - 0.43 * lead
        } else {
            1.
        };
        let voice = if bridge {
            self.voice * 0.75
        } else {
            (p.voice
                + (next.voice - p.voice)
                    * lead
                    * if g.link || sil {
                        0.
                    } else if p.voice == 0. {
                        // Keep voiceless fricatives unvoiced until the
                        // very end, including at fast speaking rates.
                        if remaining == 0. { 0.085 } else { 0. }
                    } else if stop {
                        0.32
                    } else if is_stop(after) {
                        0.58
                    } else {
                        0.28
                    })
                * gain
                * tail
        };

        let breath = p.breath
            * gain
            * tail
            * if c == 'h' {
                0.50 + 0.42 * arch
            } else if p.voice > 0.5 {
                // The beating folds carry nearly all the air of a vowel.
                0.35
            } else {
                1.
            };

        let aspirated = if stop && !closed {
            (match c {
                // Hardly any breath follows these sounds in Indonesian.
                'p' => 0.06,
                't' => 0.07,
                'k' => 0.09,
                'c' => 0.05,
                _ => 0.025,
            }) * gain
                * jet_drive
        } else {
            0.
        };
        // Less transglottal pressure gives a softer, more variable
        // closure. The resting gap follows the block target gradually.
        let slack = (1. - drive).clamp(-0.25, 0.65);
        let gap = 0.31 * self.speaker.closure + 0.09 * delivery.air
            - 0.075 * delivery.tension
            - 0.025 * stress
            + 0.09 * slack;
        let shape = Phonation {
            gap,
            // Faster wave transmission in taut tissue.
            wave_rate: 0.105 + 0.021 * delivery.tension - 0.019 * slack
                + 0.044 * (1. - self.speaker.closure),
            tuning: 0.99 + 0.14 * (gap - 0.4),
            drive: drive.min(1.4),
            air: delivery.air * (1. + 0.34 * spent + 0.46 * (1. - attack) + 0.67 * slack),
            jitter: 0.0028 * self.speaker.rough
                + delivery.tremor * 0.009
                + 0.005 * slack
                + 0.035 * creak,
            snap: (0.075 + 0.10 * (gap - 0.31) + 0.05 * slack - 0.03 * delivery.tension)
                .clamp(0.03, 0.2),
        };
        // Drive a separate noise jet after the exact release time. A short
        // labial burst, dorsal double release and affrication have different
        // envelopes even at the fastest speaking rate.
        let turbulent = g.jet_gain > 0. && (!stop || popping);
        if index == 0 {
            self.jet = Resonator::default();
            self.side = Resonator::default();
        }
        let release_gain = if stop {
            0.42 * gain * jet_drive
        } else {
            0.60 * gain * jet_drive * (0.42 + 0.53 * arch) * if p.voice > 0. { 0.72 } else { 1. }
        };
        let tap_center = duration * 0.44 - index as f32;
        // Weak low-frequency radiation through the walls of the closed
        // tract distinguishes voiced stops even during oral occlusion.
        let murmur = if stop && p.voice > 0. && !closed {
            0.12 * gain * ease(-release + 0.4)
        } else {
            0.
        };
        let tilt = 0.40 + 0.09 * delivery.tension + 0.06 * stress - 0.15 * slack;
        let pre_emphasis = if matches!(c, 'k' | 'g') { 0.24 } else { 0.68 };
        let mut pcm = [0.; BLOCK];
        let mut power = 0.;
        let mut flow_sum = 0.;
        for (i, x) in pcm.iter_mut().enumerate() {
            let f = (i + 1) as f32 / BLOCK as f32;
            let noise = random(&mut self.noise);
            let step = (start + (self.pitch - start) * f) / RATE as f32;
            let pulse = self.folds.advance(step, shape, &mut self.noise);
            flow_sum += self.folds.flow;
            let pulse = pulse + noise * shape.air * self.folds.aspiration;
            // The tongue briefly seals against the ridge for an intervocalic r.
            let gap = if c == 'r' {
                0.065 + 0.935 * ease(((f - tap_center).abs() - 0.40) * 2.)
            } else {
                1.
            };
            self.glottal_low += (pulse - self.glottal_low) * 0.15;
            let source = self.glottal_low + tilt * (pulse - self.glottal_low);
            let v = source * gap * (self.voice + (voice - self.voice) * f);
            let turbulence = noise
                * (self.breath
                    + (breath - self.breath) * f
                    + if popping {
                        aspirated * ease((release + f) * 3.)
                    } else {
                        0.
                    });
            // Open folds let some of the sound down into the chest.
            self.tract.glottis = 0.79 - 0.17 * self.folds.flow.min(1.4);
            let tube = self.tract.tick(v + turbulence * 0.47, f);
            let jet = if turbulent {
                let envelope = g.envelope(release + f, remaining + 1. - f);
                let flow = noise - pre_emphasis * self.previous_noise;
                let main = self.jet.tick(flow, g.jet_k, JET_RADIUS);
                let band = if g.jet_side != 0. {
                    0.78 * main + 0.31 * self.side.tick(flow, g.jet_side, SIDE_RADIUS)
                } else {
                    main
                };
                release_gain * envelope * (g.burst * flow + g.jet_gain * band)
            } else {
                0.
            };
            self.previous_noise = noise;
            let y =
                0.75 * tube + jet + self.glottal_low * (self.murmur + (murmur - self.murmur) * f);
            self.warmth += (y - self.warmth) * (self.speaker.brightness * 0.85);
            self.roll += (self.warmth - self.roll) * 0.075;
            let sample = 0.94 * self.edge.tick(self.warmth - 0.20 * self.roll);
            *x = sample / (1. + sample.abs());
            power += *x * *x;
        }

        self.time += 0.01;
        self.folds.mean_flow = flow_sum / BLOCK as f32;
        self.voice = voice;
        self.murmur = murmur;
        self.breath = breath + if popping { aspirated } else { 0. };
        self.air_gain = 0.;
        let mut frame = self.pose(g, lead, power);
        frame.tongue = self.tract.tongue(g, index, lead);
        (pcm, frame)
    }

    fn pose(&mut self, g: Gesture, lead: f32, power: f32) -> Frame {
        let closure = matches!(g.c, 'b' | 'p' | 'm');
        let p = g.phone;
        let next = g.next;
        // Measure the actual isolated PCM, before volume and environmental
        // mixing. Never infer stress from footfalls or weather in the mix.
        let rms = (power / BLOCK as f32).sqrt();
        let level = (rms * 8.4).clamp(0., 1.);
        let onset = (level - self.energy).max(0.);
        self.energy += (level - self.energy) * 0.38;
        self.accent = (self.accent * 0.85).max((onset * 1.8).min(1.));
        // The tongue can close the airway while the jaw is still open.
        // Carry some aperture across liquids and alveolar contacts.
        let contact = matches!(g.c, 'l' | 'r' | 'n' | 't' | 'd' | 'ɲ');
        let opening = p.open + (next.open - p.open) * lead * 0.48;
        let open = if contact {
            opening.max(0.21) * (0.78 + 0.27 * level)
        } else {
            opening * (0.47 + 0.61 * level)
        };
        self.jaw += (open - self.jaw) * if closure { 0.87 } else { 0.43 };
        self.round += (p.round + (next.round - p.round) * lead - self.round) * 0.44;
        Frame {
            open: if closure { 0. } else { self.jaw },
            round: self.round,
            energy: self.energy,
            attack: self.accent,
            pitch: ((self.pitch / self.speaker.base - 1.) * 2.6).clamp(-1., 1.),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bernoulli_load_falls_with_local_velocity_and_recovers_at_contact() {
        let mut cover = Mucosa {
            lower: 1.,
            middle: 0.75,
            upper: 0.5,
        };
        let (flow, load) = cover.jet(0., 1.);
        assert_eq!(flow, 0.5);
        assert!((load - 0.75).abs() < 0.01);
        let (double_flow, quadruple_load) = cover.jet(0., 2.);
        assert_eq!(double_flow, flow * 2.);
        assert_eq!(quadruple_load, load * 4.);
        cover.lower = 0.5;
        let (same_flow, fast_load) = cover.jet(0., 1.);
        assert_eq!(same_flow, flow);
        assert!(fast_load < 0.07);
        cover.middle = -0.1;
        assert_eq!(cover.jet(0., 1.), (0., 1.));
        assert_eq!(cover.jet(0., 0.), (0., 0.));
    }

    #[test]
    fn cover_wave_propagates_upward_and_faster_under_tension() {
        let delay = |rate| {
            let mut cover = Mucosa::default();
            let mut crossings = [0; 3];
            for n in 1..=48 {
                cover.advance(1., 1., rate);
                for (time, position) in
                    crossings
                        .iter_mut()
                        .zip([cover.lower, cover.middle, cover.upper])
                {
                    if *time == 0 && position >= 0.5 {
                        *time = n;
                    }
                }
            }
            assert!(crossings[0] < crossings[1] && crossings[1] < crossings[2]);
            crossings[2] - crossings[0]
        };
        assert!(delay(0.16) > delay(0.24));
    }

    #[test]
    fn lower_edge_leads_upper_and_tracks_the_speaker_register() {
        for hz in [62., 95., 164., 211., 325.] {
            let mut folds = Folds::default();
            let mut seed = 17;
            let shape = Phonation {
                gap: 0.40,
                wave_rate: 0.105,
                tuning: 0.99,
                drive: 1.,
                air: 1.,
                jitter: 0.,
                snap: 0.08,
            };
            let mut cycles = 0;
            let mut closed = 0;
            let rate = RATE;
            for sample in 0..2 * rate {
                let before = folds.lower;
                let pulse = folds.advance(hz / rate as f32, shape, &mut seed);
                assert!(pulse.is_finite() && (0. ..2.).contains(&folds.flow));
                if sample >= rate {
                    if before <= 0. && folds.lower > 0. {
                        assert!(folds.upper < 0.);
                        cycles += 1;
                    }
                    closed += usize::from(folds.upper.min(folds.lower) + folds.gap <= 0.);
                }
            }
            assert!(
                (cycles as f32 - hz).abs() <= 1. + 0.035 * hz,
                "{cycles} vs {hz}"
            );
            assert!(closed > rate / 5 && closed < rate / 2);
        }
    }

    #[test]
    fn pressure_loss_damps_both_edges_and_recovery_restarts_them() {
        let mut folds = Folds::default();
        let mut seed = 31;
        for drive in [1.4, 0., 1.] {
            let shape = Phonation {
                gap: 0.23,
                wave_rate: 0.105,
                tuning: 0.97,
                drive,
                air: 1.,
                jitter: 0.025,
                snap: 0.08,
            };
            let mut peak = 0f32;
            for i in 0..4800 {
                let pulse = folds.advance(325. / RATE as f32, shape, &mut seed);
                assert!(pulse.is_finite() && folds.flow >= 0.);
                if i >= 4000 {
                    peak = peak.max(folds.lower.abs()).max(folds.upper.abs());
                }
            }
            if drive == 0. {
                assert!(peak < 1e-4);
            } else {
                assert!((0.5..2.).contains(&peak));
            }
        }
    }

    #[test]
    fn obstruction_builds_pressure_and_an_open_port_drains_it() {
        let mut air = Airway::new();
        let mut nasal = Airway::new();
        for _ in 0..5 {
            air.advance(1., 0.4, 0.008);
            nasal.advance(1., 0.4, 0.8);
        }
        assert!(air.oral > nasal.oral * 3.);
        assert!(air.drive() < nasal.drive());
        assert!(air.reserve > nasal.reserve);
        air.advance(0.6, 0.4, 0.8);
        assert!(air.oral < 0.3);
        let left = air.reserve;
        air.rest(0.);
        assert_eq!(air.reserve, left);
        air.rest(1.);
        assert!(air.reserve > left && air.reserve <= 1.);
    }
}
