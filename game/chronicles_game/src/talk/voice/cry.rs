//! What a voice does when it stops being speech: a scream, or a groan through
//! the teeth.
//!
//! A model that reads aloud reads a scream aloud as well. So it is only asked
//! for one open vowel, which has the colour of that very voice. Its periods
//! are then laid out anew, one by one, at the pitch of a scream, unevenly and
//! with every other one weaker, as folds do that are driven too hard.
use super::{
    BLOCK, Cue, Engine, Entry, Frame, OUT, Speaker, human,
    strain::Strain,
    stream::{Line, Script, whole},
};
use chronicles_mind::dialogue::perform::Mark;
use chronicles_motion::math::{unit, wander};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cry {
    /// At the top of their voice.
    Scream,
    /// Between clenched teeth.
    Grunt,
    /// Out of the chest, by whoever goes for somebody.
    War,
}

/// How one of them goes.
struct Shape {
    seconds: f32,
    /// Pitch against that of their speech, at times from 0 to 1.
    pitch: &'static [(f32, f32)],
    loud: &'static [(f32, f32)],
    /// How uneven the folds go, and how much air is in it.
    rough: f32,
    air: f32,
    /// How much brighter it is than speech, as everything loud is.
    bright: f32,
    /// The mouth is drawn wide, and what it does.
    wide: f32,
    open: f32,
    peak: f32,
    /// How far it is turned down in the end, as a film does with a scream: it
    /// keeps the sound of a loud voice and is not much louder than speech.
    soft: f32,
}

impl Cry {
    pub(crate) const ALL: [Self; 3] = [Self::Scream, Self::Grunt, Self::War];

    fn shape(self) -> Shape {
        match self {
            Self::Scream => Shape {
                seconds: 1.25,
                pitch: &[(0., 1.5), (0.09, 2.75), (0.35, 3.0), (0.7, 2.5), (1., 1.35)],
                loud: &[(0., 0.), (0.05, 0.9), (0.35, 1.), (0.72, 0.75), (1., 0.)],
                rough: 0.62,
                air: 0.20,
                bright: 1.3,
                wide: 1.16,
                open: 1.,
                peak: 0.76,
                soft: 0.47,
            },
            Self::Grunt => Shape {
                seconds: 0.62,
                pitch: &[(0., 1.05), (0.15, 1.6), (0.5, 1.4), (1., 0.95)],
                loud: &[(0., 0.), (0.06, 1.), (0.4, 0.8), (1., 0.)],
                rough: 0.72,
                air: 0.24,
                bright: 0.5,
                wide: 0.94,
                open: 0.22,
                peak: 0.70,
                soft: 0.55,
            },
            // It is meant to be heard, not suffered: lower than a scream,
            // full from the start, and it climbs as they come.
            Self::War => Shape {
                seconds: 1.05,
                pitch: &[
                    (0., 1.15),
                    (0.12, 1.75),
                    (0.55, 2.0),
                    (0.85, 1.8),
                    (1., 1.2),
                ],
                loud: &[(0., 0.), (0.04, 1.), (0.6, 1.), (0.85, 0.7), (1., 0.)],
                rough: 0.52,
                air: 0.14,
                bright: 1.1,
                wide: 1.02,
                open: 0.92,
                peak: 0.80,
                soft: 0.62,
            },
        }
    }

    /// What stands in the caption, and what the vowel is taken from.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::Scream => "Aaaakh!",
            Self::Grunt => "Hngh!",
            Self::War => "Haaaah!",
        }
    }
}

/// A value between points, smoothly.
fn along(points: &[(f32, f32)], t: f32) -> f32 {
    let next = points.iter().position(|p| p.0 > t).unwrap_or(points.len());
    let (Some(a), b) = (points.get(next.wrapping_sub(1)), points.get(next)) else {
        return points[0].1;
    };
    let Some(b) = b else { return a.1 };
    let u = (t - a.0) / (b.0 - a.0);
    // Rounded up, this may pass one by a hair, and a loudness below nothing
    // has no root.
    a.1 + (b.1 - a.1) * (u * u * (3. - 2. * u)).min(1.)
}

/// The steady part of a vowel, and where its periods are.
struct Vowel {
    sound: Vec<f32>,
    marks: Vec<usize>,
    period: usize,
}

impl Vowel {
    /// Listens for the longest stretch that is loud and has a pitch.
    fn heard(sound: Vec<f32>, hertz: f32) -> Option<Self> {
        const RATE: f32 = OUT as f32;
        let hop = OUT / 100;
        let power: Vec<f32> = sound
            .chunks(hop)
            .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
            .collect();
        let top = power.iter().copied().fold(0., f32::max);
        if top < 0.004 {
            return None;
        }
        let (mut best, mut from) = (0..0, None);
        for (k, p) in power.iter().chain([&0.]).enumerate() {
            match from {
                None if *p > 0.45 * top => from = Some(k),
                Some(f) if *p <= 0.45 * top => {
                    if k - f > best.len() {
                        best = f..k;
                    }
                    from = None;
                }
                _ => {}
            }
        }
        // Not its very ends, where the mouth still moves.
        let trim = best.len() / 6;
        let (a, b) = ((best.start + trim) * hop, (best.end - trim) * hop);
        let b = b.min(sound.len());
        let (low, high) = (
            (RATE / (2.2 * hertz)) as usize,
            (RATE / (0.45 * hertz)) as usize,
        );
        if b < a + 3 * high {
            return None;
        }
        let part = &sound[a..b];
        let long = part.len() - high;
        let alike = |lag: usize| {
            let (mut xy, mut yy) = (0., 1e-9);
            for k in (0..long).step_by(2) {
                xy += part[k] * part[k + lag];
                yy += part[k + lag] * part[k + lag];
            }
            xy / f32::sqrt(yy)
        };
        let all: Vec<f32> = (low..high).map(alike).collect();
        let most = all.iter().copied().fold(0., f32::max);
        // The first lag that is nearly the best one is the period itself.
        let first = all.iter().position(|v| *v > 0.93 * most)?;
        let near = &all[first..(first + low / 3).min(all.len())];
        let peak = near
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |p| p.0);
        let period = low + first + peak;

        let strongest = |from: usize, to: usize| {
            (from.max(period)..to.min(sound.len() - period))
                .max_by(|a, b| sound[*a].abs().total_cmp(&sound[*b].abs()))
        };
        let mut marks = vec![strongest(a, a + period)?];
        while let Some(last) = marks.last().copied().filter(|m| m + 2 * period < b) {
            let next = last + period;
            marks.push(strongest(next - period / 6, next + period / 6)?);
        }
        (marks.len() > 5).then_some(Self {
            sound,
            marks,
            period,
        })
    }
}

/// A cry in this voice, ready to be played, with what the mouth does.
pub(super) fn cry(
    kind: Cry,
    speaker: &Speaker,
    engine: Engine,
    own: u64,
) -> Vec<([[f32; 2]; BLOCK], Frame)> {
    let mut entry = Entry::said("Aaaaaaa!".into());
    (entry.npc, entry.shown) = (true, 0.);
    entry.marks.push((
        0,
        Mark {
            cue: Cue::Afraid,
            strength: 1.,
            pause: 0.,
            voiced: false,
        },
    ));
    let made = || {
        let mut line = Line::new(speaker, Engine::Formant, super::RATE as f32, (0, 0.), 30.);
        line.feed(&Script::of(&entry, false));
        let sound = whole(&mut line).1;
        let mut last = 0.;
        let fine = sound.into_iter().flat_map(|x| {
            let between = 0.5 * (last + x);
            last = x;
            [between, x]
        });
        (fine.collect::<Vec<f32>>(), speaker.hertz(Engine::Formant))
    };
    let learned = engine == Engine::Human && human::ready() == Some(true);
    let vowel = learned
        .then(|| {
            let sound = super::human(&entry, speaker).1.into_flattened();
            Vowel::heard(sound, speaker.hertz(Engine::Human))
        })
        .flatten()
        .or_else(|| {
            let (sound, hertz) = made();
            Vowel::heard(sound, hertz)
        });
    // The vowel was frightened and high already. What counts is how they talk.
    let speaks = speaker.hertz(if learned {
        Engine::Human
    } else {
        Engine::Formant
    });
    vowel.map_or_else(Vec::new, |v| sing(kind, &v, speaks, own))
}

fn sing(kind: Cry, v: &Vowel, speaks: f32, own: u64) -> Vec<([[f32; 2]; BLOCK], Frame)> {
    const RATE: f32 = OUT as f32;
    let shape = kind.shape();
    let draw = |k: u64| unit(own, 0xc21 + k);
    let seconds = shape.seconds * (0.88 + 0.28 * draw(0));
    let high = 0.93 + 0.16 * draw(1);
    let blocks = (seconds * 100.) as usize;
    let mut out = vec![0_f32; 2 * BLOCK * blocks];
    let reach = v.period as f32;

    // Period after period, each a grain of the vowel two periods long.
    let mut at = 0.;
    let mut k = 0_u64;
    let mut place = draw(2) * v.marks.len() as f32;
    let mut way = 1.;
    while at < out.len() as f32 {
        let t = at / out.len() as f32;
        let clock = f64::from(at / RATE);
        // The pitch shakes, and never twice the same.
        let shake = 1.
            + 0.022 * (TAU * 6.1 * clock as f32 + 5. * draw(3)).sin()
            + 0.035 * wander(own, 1, clock, 9.)
            + shape.rough * 0.035 * (2. * unit(own ^ 0x317, k) - 1.);
        let hertz = speaks * high * along(shape.pitch, t) * shake;
        let step = RATE / hertz;
        // Pressed too hard the folds close properly every other time only.
        let limps = 0.5 + 0.5 * wander(own, 2, clock, 4.);
        // More than this and the ear takes the scream for one an octave lower.
        let limp = (shape.rough * limps).min(0.42);
        let weak = if k % 2 == 0 { 0. } else { limp };
        let dense = (step / reach).min(1.4).sqrt();
        let gain = along(shape.loud, t) * (1. - weak) * dense;
        // Back and forth through the vowel, a little at random.
        place += way * (0.35 + 0.9 * unit(own ^ 0x9100, k));
        if place < 0. || place > (v.marks.len() - 1) as f32 {
            way = -way;
            place = place.clamp(0., (v.marks.len() - 1) as f32);
        }
        let mark = v.marks[place as usize] as f32;
        let wide = reach / shape.wide;
        for j in (at - wide).max(0.) as usize..((at + wide) as usize).min(out.len()) {
            let off = j as f32 - at;
            let read = mark + off * shape.wide;
            let i = read.floor();
            if i < 0. || i as usize + 1 >= v.sound.len() {
                continue;
            }
            let (a, b) = (v.sound[i as usize], v.sound[i as usize + 1]);
            let x = a + (b - a) * (read - i);
            out[j] += x * gain * (0.5 + 0.5 * (PI * off / wide).cos());
        }
        at += step;
        k += 1;
    }
    let mut dull = 0.;
    for x in &mut out {
        dull += 0.12 * (*x - dull);
        *x += shape.bright * (*x - dull);
    }
    let power = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    let voiced = power(&out).max(1e-6);

    // Air goes through as well, more of it the less voice there is.
    let (mut low, mut slow, mut seed) = (0., 0., own as u32 | 1);
    let count = out.len() as f32;
    for (j, x) in out.iter_mut().enumerate() {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
        low += 0.36 * (noise - low);
        slow += 0.09 * (low - slow);
        let t = j as f32 / count;
        let wet = 1. + 0.5 * wander(own, 4, f64::from(j as f32 / RATE), 11.);
        let breath = (low - slow) * along(shape.loud, t).max(0.).sqrt() * wet;
        *x = *x / voiced * 0.30 + 0.9 * shape.air * breath;
    }
    // Loud voices are not clean, and the loudest place is the same for all.
    let drive = 1. + 1.6 * shape.rough;
    for x in &mut out {
        *x = (*x * drive).tanh() / drive.tanh();
    }
    let top = out.iter().fold(1e-6_f32, |a, x| a.max(x.abs()));
    let ends = 0.004 * RATE;
    let last = out.len() as f32;
    for (j, x) in out.iter_mut().enumerate() {
        let edge = (j as f32 / ends).min((last - j as f32) / ends).min(1.);
        *x *= shape.peak / top * edge;
    }

    // And then they have no air left, and it does not come easily.
    let gasp = Strain::new(own, speaks).gasp(0.52 + 0.16 * draw(6), 0.62, true);
    let pause = vec![[0_f32; 2]; 5 * BLOCK];
    let gasp: Vec<f32> = pause.into_flattened().into_iter().chain(gasp).collect();

    let letters = kind.words().chars().count() as f32;
    let mut all: Vec<_> = (0..blocks)
        .map(|b| {
            let part = &out[2 * BLOCK * b..2 * BLOCK * (b + 1)];
            let t = b as f32 / blocks as f32;
            let loud = along(shape.loud, t).max(0.);
            let frame = Frame {
                shown: letters * (t * 2.5).min(1.),
                open: shape.open * loud.sqrt(),
                energy: (7. * power(part)).min(1.),
                pitch: along(shape.pitch, t) - 1.,
                ..Frame::default()
            };
            (
                std::array::from_fn(|i| [part[2 * i], part[2 * i + 1]]),
                frame,
            )
        })
        .collect();
    all.extend(gasp.chunks_exact(2 * BLOCK).map(|part| {
        let energy = (5. * power(part)).min(1.);
        let frame = Frame {
            shown: letters,
            open: 0.55 * energy,
            energy: 0.5 * energy,
            ..Frame::default()
        };
        let pcm = std::array::from_fn(|i| [part[2 * i], part[2 * i + 1]]);
        (pcm, frame)
    }));
    for x in all.iter_mut().flat_map(|b| b.0.as_flattened_mut()) {
        *x *= shape.soft;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pitch in the middle of it, in hertz.
    fn pitch(sound: &[f32]) -> f32 {
        let from = sound.len() * 3 / 10;
        // Without the ringing of the mouth, which is easily taken for a pitch.
        let wide = OUT / 900;
        let s: Vec<f32> = sound[from..from + OUT / 8]
            .windows(wide)
            .map(|w| w.iter().sum::<f32>() / wide as f32)
            .collect();
        let alike = |lag: usize| -> f32 { s.iter().zip(&s[lag..]).map(|(a, b)| a * b).sum() };
        let (low, high) = (OUT / 1100, OUT / 70);
        let all: Vec<f32> = (low..high).map(alike).collect();
        let most = all.iter().copied().fold(0., f32::max);
        // Past the first dip, or everything is like itself.
        let dip = all.iter().position(|v| *v < 0.3 * most).unwrap_or(0);
        let near = all[dip..].iter().position(|v| *v > 0.8 * most).unwrap_or(0);
        OUT as f32 / (low + dip + near) as f32
    }

    #[test]
    fn no_cry_ever_holds_a_number_that_is_none() {
        let speaker = Speaker::numbered(7, false);
        let mut entry = Entry::said("Aaaaaaa!".into());
        (entry.npc, entry.shown) = (true, 0.);
        let mut line = Line::new(&speaker, Engine::Formant, 24_000., (0, 0.), 30.);
        line.feed(&Script::of(&entry, false));
        let sound: Vec<f32> = whole(&mut line).1.iter().flat_map(|x| [*x; 2]).collect();
        let v = Vowel::heard(sound, speaker.hertz(Engine::Formant)).unwrap();
        let mut bad = Vec::new();
        for own in 0..400_u64 {
            for kind in Cry::ALL {
                let all = sing(kind, &v, 200., own * 7919);
                let ill = |f: &Frame| !(f.open.is_finite() && f.energy.is_finite());
                let n = all
                    .iter()
                    .flat_map(|b| b.0)
                    .flatten()
                    .filter(|x| !x.is_finite());
                let n = n.count() + all.iter().filter(|b| ill(&b.1)).count();
                if n > 0 {
                    bad.push((kind, own, n));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{} of 1200: {:?}",
            bad.len(),
            &bad[..bad.len().min(9)]
        );
    }

    #[test]
    fn a_scream_is_high_and_ends_in_silence() {
        for (seed, lows) in [(7, false), (7, true), (482_913, false), (90_210, true)] {
            let speaker = Speaker::numbered(seed, lows);
            let speech = speaker.hertz(Engine::Formant);
            let say = |kind| {
                let all = cry(kind, &speaker, Engine::Formant, 5);
                assert!(!all.is_empty(), "{kind:?} of {seed} is silent");
                let open = all.iter().fold(0_f32, |a, b| a.max(b.1.open));
                let sound = all.into_iter().flat_map(|b| b.0).flatten();
                (sound.collect::<Vec<f32>>(), open)
            };
            let heard = Cry::ALL.map(say);
            for (kind, (s, open)) in Cry::ALL.iter().zip(&heard) {
                let peak = s.iter().fold(0_f32, |a, x| a.max(x.abs()));
                assert!(s.iter().all(|x| x.is_finite()) && (0.2..0.9).contains(&peak));
                assert!(
                    s[0].abs() < 0.01 && s[s.len() - 1].abs() < 0.01,
                    "{kind:?} clicks"
                );
                assert!(*open > 0.15);
            }
            let [scream, grunt, war] = [0, 1, 2].map(|k| pitch(&heard[k].0));
            println!("{seed}: speaks at {speech:.0}, screams at {scream:.0}, grunts at {grunt:.0}");
            assert!(scream > 1.9 * speech && scream < 4. * speech);
            assert!(grunt < 0.75 * scream);
            assert!(war > 1.2 * speech && war < scream, "{war}");
        }
    }
}
