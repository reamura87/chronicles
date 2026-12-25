//! The mouth as it moves. Tongue, jaw, lips, soft palate and folds each have
//! a weight and a pace of their own, and strive for the sounds in hand one
//! after another without ever standing still. A thousand times a second the
//! same posture gives the resonances one hears and the lips one sees.
//!
//! The body of the tongue runs from vowel to vowel underneath the consonants
//! (Öhman 1966), and a consonant bends the resonances towards its own place
//! by the locus equations of Sussman et al. (1991). Pitch strives for the
//! target of each syllable as in the model of Xu and Prom-on (2014).
use super::{
    Frame, Speaker, Tongue,
    speech::{Manner, Sound, Speech, stop},
};
use chronicles_time::DeterministicRng;
use std::collections::VecDeque;

/// Seconds from one posture to the next.
pub(super) const STEP: f32 = 0.001;

/// Turbulence at a narrow place: how loud, and up to three bands of it as
/// frequency, width and strength.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Hiss {
    pub gain: f32,
    pub bands: [(f32, f32, f32); 3],
}

/// All that the acoustics need to know about one moment.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Posture {
    pub hertz: f32,
    /// Strength of the closing snap of the folds.
    pub voice: f32,
    /// Shape of the glottal pulse: 0.3 pressed, 1 ordinary, 2.7 all breath.
    pub slack: f32,
    /// Breath through the folds.
    pub breath: f32,
    pub formants: [f32; 4],
    /// How much of the sound the closed mouth holds back.
    pub lid: f32,
    /// Opening into the nose, and where the closed mouth swallows sound.
    pub nose: f32,
    pub trap: f32,
    pub hiss: Hiss,
    /// How raggedly the folds beat.
    pub rough: f32,
    /// Every other beat is late and weak, as at the bottom of the voice.
    pub creak: f32,
    /// Narrowings by lips, tip, blade and back of the tongue, 1 when shut.
    pub narrow: [f32; 4],
    pub front: f32,
    pub height: f32,
    pub jaw: f32,
    pub round: f32,
}

/// A weight on a spring that never swings past its aim.
#[derive(Clone, Copy, Default)]
struct Muscle {
    at: f32,
    speed: f32,
}

impl Muscle {
    #[inline]
    fn follow(&mut self, aim: f32, rate: f32) -> f32 {
        let pull = rate * rate * (aim - self.at) - 2. * rate * self.speed;
        self.speed += pull * STEP;
        self.at += self.speed * STEP;
        self.at
    }
}

/// Aims of the slow articulators for a vowel: three resonances of a grown
/// man, tongue forward and up, jaw and lips. After van Zanten (1989).
#[derive(Clone, Copy)]
struct Aim {
    f: [f32; 3],
    front: f32,
    height: f32,
    jaw: f32,
    round: f32,
}

fn vowel_aim(c: char) -> Option<Aim> {
    let (f, front, height, jaw, round) = match c {
        'a' => ([760., 1360., 2480.], 0., -1., 0.86, 0.),
        'i' => ([285., 2250., 2950.], 1., 1., 0.30, -0.74),
        'ɪ' => ([335., 2120., 2780.], 0.74, 0.77, 0.36, -0.49),
        'y' => ([275., 2200., 2950.], 1., 1., 0.22, -0.60),
        'e' => ([395., 2080., 2680.], 1., 0., 0.44, -0.42),
        'ɛ' => ([530., 1840., 2580.], 0.90, -0.28, 0.55, -0.33),
        'ə' => ([445., 1410., 2460.], 0., 0., 0.36, -0.02),
        'u' => ([315., 790., 2330.], -1., 1., 0.32, 0.91),
        'ʊ' => ([360., 900., 2350.], -0.78, 0.72, 0.38, 0.63),
        'w' => ([290., 700., 2250.], -1., 1., 0.18, 0.92),
        'o' => ([430., 850., 2430.], -1., 0., 0.50, 0.75),
        'ɔ' => ([550., 960., 2470.], -0.88, -0.30, 0.60, 0.56),
        _ => return None,
    };
    Some(Aim {
        f,
        front,
        height,
        jaw,
        round,
    })
}

const REST: Aim = Aim {
    f: [470., 1450., 2480.],
    front: 0.,
    height: 0.,
    jaw: 0.,
    round: 0.,
};

/// Whether the way through the mouth is shut.
fn closes(c: char) -> bool {
    stop(c) || matches!(c, 'm' | 'n' | 'ɲ' | 'ŋ')
}

/// Where in the mouth a consonant is made: lips, tip, blade, back.
fn place(c: char) -> Option<usize> {
    Some(match c {
        'p' | 'b' | 'm' | 'f' => 0,
        't' | 'd' | 'n' | 's' | 'z' | 'l' | 'r' => 1,
        'c' | 'j' | 'ɲ' | 'ʃ' => 2,
        'k' | 'g' | 'ŋ' | 'x' => 3,
        _ => return None,
    })
}

/// The resonances at the moment of closing, from those the tongue body
/// would have without the consonant.
fn locus(c: char, place: usize, f: [f32; 3]) -> [f32; 3] {
    let near = |x: f32, at: f32, wide: f32| (-((x - at) / wide).powi(2)).exp();
    let f1: f32 = match c {
        'm' | 'n' | 'ɲ' | 'ŋ' => 260.,
        'l' => 360.,
        'r' => 420.,
        's' | 'z' | 'ʃ' | 'f' | 'x' => 270.,
        _ => 200.,
    };
    let (f2, f3) = match place {
        0 => (0.80 * f[1] + 110., f[2] - 190.),
        1 => match c {
            // A clear l, and an r with the tip bent up.
            'l' => (0.45 * f[1] + 900., 2680.),
            'r' => (0.52 * f[1] + 690., 2180.),
            _ => (0.42 * f[1] + 1020., 2660.),
        },
        2 => (0.28 * f[1] + 1560., 2900.),
        _ => {
            let f2 = f[1] + 130. + 190. * near(f[1], 1450., 420.) - 40. * near(f[1], 2250., 200.);
            // Second and third draw together before the back of the tongue.
            (f2, (f2 + 420.).max(0.45 * f[2] + 0.55 * f2).max(1950.))
        }
    };
    [f1.min(f[0]), f2, f3]
}

fn ease(t: f32) -> f32 {
    // Minimum jerk (Flash and Hogan 1985).
    let t = t.clamp(0., 1.);
    t * t * t * (10. + t * (6. * t - 15.))
}

/// The person's own proportions, drawn once from the seed.
#[derive(Clone, Copy)]
struct Build {
    /// Resonances against those of the man the tables describe.
    size: f32,
    own: [f32; 4],
    slack: f32,
    care: f32,
    taps: f32,
    swell: f32,
}

pub(super) struct Mouth {
    speaker: Speaker,
    build: Build,
    body: [Muscle; 3],
    front: Muscle,
    height: Muscle,
    jaw: Muscle,
    round: Muscle,
    nose: Muscle,
    smile: f32,
    pitch: [f32; 3],
    voice: f32,
    slack: f32,
    breath: f32,
    level: f32,
    /// Slow wandering of the muscles, and a faster tremble.
    drift: [f32; 2],
    rng: DeterministicRng,
    time: f32,
    now: usize,
}

impl Mouth {
    pub(super) fn new(speaker: Speaker) -> Self {
        let mut rng = DeterministicRng::from_key(speaker.seed, b"mouth");
        let mut draw = || rng.next_f64() as f32 * 2. - 1.;
        let low = speaker.seed >> 63 != 0;
        let mean = speaker.tract.iter().sum::<f32>() / 3.;
        // Women's throats are not just shorter: the tables stretch open and
        // front vowels most, as measured by Fant (1975).
        let size = if low {
            mean / 0.955
        } else {
            1.17 * mean / 1.155
        };
        let build = Build {
            size,
            own: [
                1. + 0.030 * draw(),
                1. + 0.030 * draw(),
                1. + 0.030 * draw(),
                1. + 0.045 * draw(),
            ],
            slack: if low { 0.72 } else { 0.95 }
                + 0.9 * (speaker.closure - if low { 0.95 } else { 1.07 })
                + 0.08 * draw(),
            care: 1. + 0.12 * draw(),
            taps: draw(),
            swell: 1. + 0.25 * draw(),
        };
        let rest = |x: f32| Muscle { at: x, speed: 0. };
        Self {
            speaker,
            build,
            body: REST.f.map(rest),
            front: rest(0.),
            height: rest(0.),
            jaw: rest(0.),
            round: rest(0.),
            nose: rest(0.),
            smile: 0.,
            pitch: [0.; 3],
            voice: 0.,
            slack: build.slack,
            breath: 0.,
            level: 0.,
            drift: [0.; 2],
            rng,
            time: 0.,
            now: 0,
        }
    }

    pub(super) fn size(&self) -> f32 {
        self.build.size
    }

    /// Resonances of this person for those of the man in the tables.
    fn own(&self, f: [f32; 3]) -> [f32; 3] {
        let s = self.build.size - 1.;
        let open = ((f[0] - 300.) / 450.).clamp(0., 1.);
        let fore = ((f[1] - 800.) / 1400.).clamp(0., 1.);
        [
            f[0] * (1. + s * (0.55 + 0.85 * open)) * self.build.own[0],
            f[1] * (1. + s * (0.60 + 0.50 * fore)) * self.build.own[1],
            f[2] * (1. + s) * self.build.own[2],
        ]
    }

    /// Moves on by one step to time `t` of what has been planned.
    pub(super) fn step(&mut self, speech: &mut Speech, t: f32) -> Posture {
        self.time += STEP;
        // Leave three sounds behind the present one for what lingers.
        while speech.sounds.len() > 1
            && self.now + 1 < speech.sounds.len()
            && speech.sounds[self.now].end <= t
        {
            self.now += 1;
        }
        while self.now > 3 {
            speech.sounds.pop_front();
            self.now -= 1;
        }
        let sounds = &speech.sounds;
        let Some(&s) = sounds.get(self.now) else {
            return Posture::default();
        };
        let m = s.manner;
        let left = s.end - t;
        let gone = t - s.start;

        self.move_body(sounds, s, m, t);
        let f = std::array::from_fn(|i| self.body[i].at);
        let (mut f, narrow, lid, trap) = self.consonants(sounds, f, t);
        f = self.own(f);
        // A smile draws the lips back and shortens the tube.
        self.smile += (m.smile - self.smile) * 0.01;
        f[1] *= 1. + 0.035 * self.smile;
        f[2] *= 1. + 0.03 * self.smile;
        f[0] *= 1. + 0.02 * self.smile;
        let f4 = 3500. * self.build.size * self.build.own[3] * (1. + 0.02 * self.smile);

        // The soft palate is slow and sets out early.
        let nasal = |c: char| matches!(c, 'm' | 'n' | 'ɲ' | 'ŋ');
        let next = sounds.get(self.now + 1).copied();
        let open = if nasal(s.c) {
            if left < 0.022 && next.is_some_and(|n| !nasal(n.c)) {
                0.
            } else {
                1.
            }
        } else if next.is_some_and(|n| nasal(n.c)) && !stop(s.c) && left < 0.06 {
            1.
        } else if s.c == ' ' {
            0.4
        } else {
            0.10 * self.speaker.nasal / 0.17
        };
        let nose = self
            .nose
            .follow(open, if open < self.nose.at { 130. } else { 85. });

        let hertz = self.melody(speech, s, m, t);
        let mut p = Posture {
            hertz,
            formants: [f[0], f[1], f[2], f4],
            lid,
            nose: nose.clamp(0., 1.),
            trap,
            narrow,
            front: self.front.at,
            height: self.height.at,
            jaw: self.jaw.at,
            round: self.round.at,
            ..Default::default()
        };
        self.folds(speech, s, m, t, gone, left, &mut p);
        p.hiss = self.hiss(&speech.sounds, s, m, t, &p);
        p
    }

    fn move_body(&mut self, sounds: &VecDeque<Sound>, s: Sound, m: Manner, t: f32) {
        // The vowel in hand, or the one that is coming: the tongue leaves
        // for the next vowel as soon as the consonant between has begun.
        let mut aim = vowel_aim(s.c);
        let left = s.end - t;
        let next = sounds.get(self.now + 1);
        if aim.is_none() || left < 0.018 {
            let early = match place(s.c) {
                // The tip of the tongue holds its body back a little.
                Some(1 | 2) => 0.30 * (s.end - s.start),
                _ => 0.,
            };
            if s.c != ' ' && aim.is_none() && t - s.start < early {
                aim = sounds
                    .range(..self.now)
                    .rev()
                    .take(2)
                    .find_map(|q| vowel_aim(q.c));
            } else {
                let coming = sounds
                    .range(self.now + 1..)
                    .take(3)
                    .take_while(|q| q.c != ' ')
                    .find_map(|q| vowel_aim(q.c));
                if aim.is_none() || next.is_some_and(|n| vowel_aim(n.c).is_some()) {
                    aim = coming.or(aim);
                }
            }
        }
        let resting = s.c == ' ' && aim.is_none();
        let mut a = aim.unwrap_or(if resting {
            REST
        } else {
            Aim {
                f: self.body.map(|b| b.at),
                front: self.front.at,
                height: self.height.at,
                jaw: 0.3,
                round: 0.,
            }
        });
        // Unstressed vowels drift towards the middle of the mouth, and care
        // or its lack moves them all.
        if s.c != ' ' {
            let clear = (0.90 + 0.12 * s.weight.min(1.3)) * (0.5 + 0.5 * m.care * self.build.care);
            for (f, mid) in a.f.iter_mut().zip([470., 1420., 2470.]) {
                *f = mid + (*f - mid) * clear.min(1.12);
            }
            a.jaw *= (0.86 + 0.16 * s.weight) * (1. + 0.035 * m.effort).clamp(0.8, 1.25);
            // Raising the voice opens the jaw, and that raises the first
            // resonance.
            a.f[0] *= 1. + 0.012 * m.effort;
        }
        // A consonant pulls the visible tongue and jaw to where it is made.
        let (mut front, mut height, mut jaw) = (a.front, a.height, a.jaw);
        match place(s.c) {
            Some(1) => {
                front += (0.55 - front) * 0.6;
                height += (0.5 - height) * 0.6;
                jaw = jaw.min(0.24);
            }
            Some(2) => (front, height, jaw) = (0.92, 0.88, jaw.min(0.2)),
            Some(3) => (height, jaw) = (0.85, jaw.min(0.34)),
            Some(_) => jaw = jaw.min(0.16),
            None => {}
        }
        // Weak vowels do not hurry anyone; careful speech is quicker to arrive.
        let pace = (48. + 8. * s.weight.min(1.4)) * (0.75 + 0.25 * m.care) / m.tempo.sqrt();
        self.body[0].follow(a.f[0], pace * 1.15);
        self.body[1].follow(a.f[1], pace);
        self.body[2].follow(a.f[2], pace);
        self.front.follow(front, pace);
        self.height.follow(height, pace);
        self.jaw
            .follow(jaw, if jaw < self.jaw.at { 60. } else { 42. });
        self.round.follow(a.round, 45.);
    }

    /// Bends the resonances of the vowels towards every consonant near.
    fn consonants(
        &self,
        sounds: &VecDeque<Sound>,
        mut f: [f32; 3],
        t: f32,
    ) -> ([f32; 3], [f32; 4], f32, f32) {
        let mut narrow = [0_f32; 4];
        let (mut lid, mut trap) = (0_f32, 1000. * self.build.size);
        let from = self.now.saturating_sub(2);
        for (i, q) in sounds.range(from..).take(5).enumerate() {
            let Some(organ) = place(q.c) else { continue };
            let i = i + from;
            let quick = [0.040, 0.044, 0.060, 0.056][organ];
            let let_go = if stop(q.c) { q.release } else { q.end };
            let silent =
                |j: Option<usize>| j.and_then(|j| sounds.get(j)).is_none_or(|x| x.c == ' ');
            // Closing takes a fixed time and lands exactly; opening starts
            // with a rush and slows down.
            let near = |tau: f32| {
                if t < q.start {
                    if silent(i.checked_sub(1)) {
                        0.
                    } else {
                        ease(1. - (q.start - t) / quick)
                    }
                } else if t < let_go {
                    1.
                } else {
                    let x = (t - let_go) / tau;
                    (1. + x) * (-1.9 * x).exp()
                }
            };
            let (jaw, body) = (near(0.017), near([0.022, 0.030, 0.040, 0.034][organ]));
            let aim = locus(q.c, organ, f);
            let hold = match q.c {
                'l' | 'r' => 0.90,
                _ => 1.,
            };
            f[0] += (aim[0] - f[0]) * jaw * hold;
            f[1] += (aim[1] - f[1]) * body * hold;
            f[2] += (aim[2] - f[2]) * body * hold;
            narrow[organ] = narrow[organ].max(
                match q.c {
                    's' | 'z' | 'ʃ' | 'f' | 'x' => 0.86,
                    'l' => 0.72,
                    'r' => 0.55,
                    _ => 1.,
                } * jaw,
            );
            let shut = t >= q.start && t < let_go;
            if shut && closes(q.c) {
                // From one closure straight into the next nothing opens.
                let beside =
                    |j: Option<usize>| j.and_then(|j| sounds.get(j)).is_some_and(|x| closes(x.c));
                let into = if beside(i.checked_sub(1)) {
                    1.
                } else {
                    (t - q.start) / 0.006
                };
                let out = if let_go == q.end && beside(Some(i + 1)) {
                    1.
                } else {
                    (let_go - t) / 0.002
                };
                let edge = into.min(out).clamp(0., 1.);
                lid = lid.max(edge);
                trap = [1050., 1750., 2300., 3400.][organ] * self.build.size;
            }
        }
        (f, narrow, lid, trap)
    }

    fn melody(&mut self, speech: &mut Speech, s: Sound, m: Manner, t: f32) -> f32 {
        while speech.tones.len() > 1 && speech.tones[0].end_at <= t && speech.tones[1].begin_at <= t
        {
            speech.tones.pop_front();
        }
        if let Some(tone) = speech.tones.front() {
            if s.c == ' ' {
                // In silence the folds are set for the voice to come.
                let ahead = speech.tones.iter().find(|x| x.end_at > t).unwrap_or(tone);
                for x in &mut self.pitch {
                    *x += (ahead.start - *x) * 0.02;
                }
            } else {
                let along = ((t - tone.begin_at) / (tone.end_at - tone.begin_at)).clamp(0., 1.);
                let mut aim = tone.start + (tone.end - tone.start) * along;
                for x in &mut self.pitch {
                    *x += tone.rate * STEP * (aim - *x);
                    aim = *x;
                }
            }
        }
        // Muscles are never quite steady. The wandering is slow, and grows
        // with feeling; a trembling voice beats five times a second.
        let kick = self.rng.next_f64() as f32 * 2. - 1.;
        self.drift[0] += 0.0040 * kick - 0.004 * self.drift[0];
        self.drift[1] += 0.030 * kick - 0.030 * self.drift[1];
        let wander =
            1.6 * self.speaker.vibrato * self.drift[0] + 0.35 * self.speaker.rough * self.drift[1];
        let sway = (std::f32::consts::TAU * 5.3 * self.time + 4. * self.drift[0]).sin();
        let tremor = (0.55 * m.tremor) * sway * (0.6 + 0.4 * s.weight.min(1.));
        // Consonants and high vowels tug at the folds.
        let own = match s.c {
            'i' | 'u' | 'ɪ' | 'ʊ' => 0.3,
            'a' | 'ɔ' => -0.25,
            'b' | 'd' | 'g' | 'j' | 'z' => -0.45,
            'p' | 't' | 'k' | 'c' | 's' | 'ʃ' | 'f' => 0.3,
            'ʔ' => -1.,
            _ => 0.,
        };
        self.level += (own - self.level) * 0.035;
        let laugh = m.laugh * 0.9 * (std::f32::consts::TAU * 4.9 * self.time).sin().max(0.);
        let st = self.pitch[2] + self.level + wander + tremor + laugh;
        self.speaker.base * (st.clamp(-11., 17.) / 12.).exp2()
    }

    #[allow(clippy::too_many_arguments)]
    fn folds(
        &mut self,
        speech: &Speech,
        s: Sound,
        m: Manner,
        t: f32,
        gone: f32,
        left: f32,
        p: &mut Posture,
    ) {
        let sounds = &speech.sounds;
        let next = sounds.get(self.now + 1).map_or(' ', |n| n.c);
        let before = self.now.checked_sub(1).map_or(' ', |i| sounds[i].c);
        let voiced = |c: char| {
            !matches!(
                c,
                ' ' | 'p' | 't' | 'k' | 'c' | 's' | 'ʃ' | 'f' | 'x' | 'h' | 'ʔ'
            )
        };
        // How strongly the folds beat, how slack they are and how much
        // breath passes, for each kind of sound.
        let (mut voice, mut slack, mut breath): (f32, f32, f32) = match s.c {
            ' ' => (0., 1., 0.),
            'p' | 't' | 'k' | 'c' => (0., 0.8, if t > s.release { 0.6 } else { 0. }),
            'b' | 'd' | 'g' | 'j' => (0.62, 0.25, 0.),
            's' | 'ʃ' | 'f' | 'x' => (0., 1.2, 0.05),
            'z' => (0.5, 0.5, 0.1),
            // Between vowels the folds go on beating in the breath of an h.
            'h' => (if voiced(before) { 0.42 } else { 0. }, 1.3, 1.5),
            'ʔ' => (0., -0.5, 0.),
            'm' | 'n' | 'ɲ' | 'ŋ' => (0.80, 0.1, 0.),
            'l' | 'w' | 'y' => (0.82, 0.05, 0.),
            'r' => (0.80, 0.05, 0.),
            _ => (1., 0., 0.),
        };
        if s.c == 'r' {
            // The tip beats against the ridge, once or a few times.
            let beats = if self.build.taps > 0.2 || s.first || next == ' ' || s.weight > 1. {
                2.
            } else {
                1.
            };
            let x = (gone / (s.end - s.start)) * beats;
            let touch = (1. - ((x.fract() - 0.45) / 0.30).abs()).clamp(0., 1.);
            voice *= 1. - 0.80 * ease(touch * 1.4);
        }
        // Folds part ahead of a voiceless sound, and need a moment to start
        // after one: those first beats are breathy.
        if voiced(s.c) && left < 0.010 && !voiced(next) && next != ' ' && next != 'ʔ' {
            (slack, breath) = (slack + 0.5, 0.35);
            voice *= 0.6;
        }
        if voiced(s.c)
            && gone < 0.022
            && matches!(before, 'p' | 't' | 'k' | 'c' | 's' | 'ʃ' | 'f' | 'x' | 'h')
        {
            slack += 0.6 * (1. - gone / 0.022);
        }
        if s.c == 'ʔ' && gone < 0.018 && voiced(before) {
            voice = 0.35;
        }
        if s.first && gone < 0.03 && voiced(s.c) {
            voice *= 0.35 + 0.65 * gone / 0.03;
        }
        // The voice dies away at an end, loosening as it goes.
        let tail = s.last.then(|| {
            let span = (0.55 * (s.end - s.start)).clamp(0.035, 0.14);
            ease(1. - left / span)
        });
        let ending = tail.unwrap_or(0.);
        voice *= 1. - 0.94 * ending;
        let spent = 0.10 * s.close;
        let gain = 10_f32
            .powf(0.05 * (s.level + 0.18 * self.pitch[2] + 6. * self.drift[0] * self.build.swell));
        let effort = m.effort.max(-6.);
        slack +=
            self.build.slack + m.slack - 0.10 * (s.weight - 0.6) + 0.35 * s.close + 0.9 * ending
                - 0.035 * effort
                + spent;
        breath = breath * (0.6 + 0.4 * m.air)
            + (0.036 + 0.05 * (m.air - 1.)).max(0.012)
                * self.speaker.air
                * voice
                * (1. + 2.5 * ending);
        if m.whisper {
            if voice > 0. {
                breath = 1.6 * voice.sqrt() * (1. + 0.2 * s.weight);
            }
            voice = 0.;
        }
        if m.laugh > 0. && voice > 0.9 {
            // Laughter shakes the breath under the vowel.
            let shake = (std::f32::consts::TAU * 4.9 * self.time).sin();
            voice *= 1. + 0.28 * m.laugh * shake;
            breath += 0.25 * m.laugh * (-shake).max(0.);
        }
        let fast = if voice < self.voice { 0.16 } else { 0.10 };
        self.voice += (voice * gain - self.voice) * fast;
        self.breath += (breath * gain - self.breath) * 0.14;
        self.slack += (slack - self.slack) * 0.09;
        p.voice = if self.voice < 1e-4 { 0. } else { self.voice };
        p.breath = if self.breath < 1e-4 { 0. } else { self.breath };
        p.slack = self.slack.clamp(0.35, 2.75);
        // Low in the voice at the end of a sentence it breaks into creak.
        let low = ((-3.4 - self.pitch[2]) / 2.5).clamp(0., 1.);
        p.creak = self.speaker.creak * low * s.close * (1.4 - m.air).clamp(0., 1.);
        p.rough = self.speaker.rough * (1. + 1.2 * m.tremor + 0.06 * effort.max(0.) + ending);
        if s.c == ' ' && s.inhale > 0. {
            // Air drawn in through a loosely open mouth.
            let span = 0.8 * (s.end - s.start);
            let x = (gone / span).clamp(0., 1.);
            p.breath = 0.55 * s.inhale * ease(x / 0.35) * ease((1. - x) / 0.55);
            p.jaw = p
                .jaw
                .max(0.22 * s.inhale * ease(x * 3.) * ease((1. - x) * 2.));
        }
    }

    fn hiss(&self, sounds: &VecDeque<Sound>, s: Sound, m: Manner, t: f32, p: &Posture) -> Hiss {
        let next = sounds.get(self.now + 1).map_or(' ', |n| n.c);
        let k = self.build.size.sqrt() * self.build.own[3];
        let round = 1.
            - 0.13 * p.round.max(0.)
            - if matches!(next, 'u' | 'o' | 'w' | 'ʊ' | 'ɔ') {
                0.06
            } else {
                0.
            };
        let gain = 10_f32.powf(0.05 * (0.7 * s.level + 1.5));
        let long = s.end - s.start;
        let bands = |v: [(f32, f32, f32); 3], r: f32| v.map(|(f, w, g)| (f * k * r, w * k, g));
        let after = t - s.release;
        // A held hiss swells and fades; its middle is the loudest.
        let held = ease((t - s.start) / 0.030)
            * ease((s.end - t) / 0.022)
            * (0.82 + 0.18 * ease((t - s.start) / long * 2.));
        let burst = |tau: f32| {
            if after < 0. {
                0.
            } else {
                (after / 0.0006).min(1.) * (-after / tau).exp()
            }
        };
        let (g, b) = match s.c {
            's' | 'z' => (
                if s.c == 's' { 0.50 } else { 0.26 } * held,
                bands(
                    [
                        (5600., 1500., 1.),
                        (8100., 2600., 0.75),
                        (3700., 900., 0.14),
                    ],
                    round,
                ),
            ),
            'ʃ' => (
                0.55 * held,
                bands(
                    [
                        (2950., 700., 1.),
                        (4700., 1300., 0.65),
                        (7000., 2400., 0.30),
                    ],
                    round,
                ),
            ),
            'f' => (
                0.13 * held,
                bands(
                    [
                        (1700., 2200., 0.35),
                        (4300., 3000., 0.6),
                        (7600., 5000., 0.9),
                    ],
                    1.,
                ),
            ),
            'x' => (
                0.22 * held,
                [
                    (p.formants[1] + 120., 420., 1.),
                    (3500. * k, 1300., 0.4),
                    (6000. * k, 3000., 0.12),
                ],
            ),
            'c' | 'j' if after >= 0. => {
                let span = s.end - s.release;
                let hold =
                    burst(0.004) * 0.6 + ease(after / 0.006) * ease((s.end - t) / (0.55 * span));
                (
                    if s.c == 'c' { 0.42 } else { 0.24 } * hold,
                    bands(
                        [(3300., 800., 1.), (5100., 1500., 0.7), (7400., 2600., 0.35)],
                        round,
                    ),
                )
            }
            't' | 'd' => (
                if s.c == 't' { 0.62 } else { 0.36 } * burst(0.0055),
                bands(
                    [(4400., 1700., 1.), (7000., 3200., 0.7), (2700., 700., 0.35)],
                    round,
                ),
            ),
            'k' | 'g' => {
                // The back of the tongue often lets go twice.
                let again = if after > 0.009 {
                    0.55 * (-(after - 0.009) / 0.005).exp()
                } else {
                    0.
                };
                let f2 = p.formants[1];
                (
                    if s.c == 'k' { 0.60 } else { 0.38 } * (burst(0.0065) + again),
                    [
                        (f2 + 90., 330., 1.3),
                        (f2.max(1500.) + 1900. * k, 900., 0.38),
                        (6300. * k, 3000., 0.10),
                    ],
                )
            }
            'p' | 'b' => (
                if s.c == 'p' { 0.60 } else { 0.30 } * burst(0.0042),
                bands(
                    [
                        (900., 1100., 0.9),
                        (2400., 2200., 0.35),
                        (5500., 4500., 0.2),
                    ],
                    1.,
                ),
            ),
            _ => (0., [(4000., 2000., 0.); 3]),
        };
        // A stop before silence is hardly let go.
        let faint = if s.last && stop(s.c) { 0.25 } else { 1. };
        Hiss {
            gain: g * gain * faint * (0.85 + 0.15 * m.care),
            bands: b,
        }
    }

    /// The letter that has been reached, and the silence held there.
    pub(super) fn place(&self, speech: &Speech, t: f32) -> (f32, Option<(usize, f32)>) {
        let Some(s) = speech.sounds.get(self.now) else {
            return (0., None);
        };
        // What ends within the block has been said.
        let along = ((t - s.start) / (s.end - s.start)).clamp(0., 1.);
        let along = if along > 0.999 { 1. } else { along };
        let held = s
            .hold
            .filter(|_| along < 1.)
            .map(|(at, whole)| (at, (whole - (s.end - t)).clamp(0., whole)));
        (s.from + (s.to - s.from) * along, held)
    }

    /// The face that belongs to a moment.
    pub(super) fn frame(&self, p: &Posture, energy: f32) -> Frame {
        let shut = p.narrow[0];
        Frame {
            open: if shut > 0.93 {
                0.
            } else {
                p.jaw * (1. - 0.8 * shut)
            },
            round: p.round.clamp(-1., 1.),
            tongue: Tongue {
                front: p.front.clamp(-1., 1.),
                height: p.height.clamp(-1., 1.),
                tip: p.narrow[1].max(0.35 * p.narrow[2]),
            },
            energy,
            pitch: ((p.hertz / self.speaker.base).log2() * 1.9).clamp(-1., 1.),
            ..Default::default()
        }
    }
}
