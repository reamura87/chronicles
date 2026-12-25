//! Deterministic headless dataset recorder for all 59 procedural animations.
//!
//! Runs `Person::step` across `Act::ALL`, diverse `Mood` profiles, strengths,
//! builds, synthetic speech/stress envelopes, and A -> B act transitions to
//! produce `MotionSample` training pairs for `neural::NeuralMotion`.
//!
//! Procedural animations stay 100% intact as the authoring base: whenever you
//! add or tune a procedural animation, rerun `train_motion` to refresh the
//! dataset and retrain the neural model.

use crate::{
    act::Act,
    aim::Aim,
    gait::Way,
    marks::Marks,
    math::unit,
    neural::{BodyIntent, COND_DIM, POSE_DIM, STEP_DT, encode_condition, encode_pose},
    person::{Ask, Doing, Mood, Person},
    rig::Skeleton,
};
use glam::Vec3;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

const MAGIC: &[u8; 4] = b"CMDS";
const VERSION: u32 = 3;

/// One 30 Hz autoregressive training transition `(prev_pose, cond) -> next_pose`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionSample {
    pub prev_pose: [f32; POSE_DIM],
    pub cond: [f32; COND_DIM],
    pub next_pose: [f32; POSE_DIM],
}

#[derive(Clone, Copy, Debug)]
pub struct CorpusConfig {
    /// Minimum recorded 30 Hz frames per procedural `Act` (multiplied across variations).
    pub samples_per_act: usize,
    pub include_transitions: bool,
    pub include_idle_speech: bool,
    pub seed: u64,
}

impl Default for CorpusConfig {
    fn default() -> Self {
        Self {
            samples_per_act: 48,
            include_transitions: true,
            include_idle_speech: true,
            seed: 2026_0505,
        }
    }
}

fn sample_mood(seed: u64, k: u64) -> Mood {
    let r = |salt: u64| unit(seed, k * 31 + salt);
    Mood {
        droop: r(1) * 1.2 - 0.35,
        tense: r(2) * 0.85,
        vigour: 0.55 + r(3) * 0.85,
        toward: r(4) * 1.2 - 0.6,
        closed: r(5) * 0.75,
        shiver: if r(6) > 0.82 { r(7) * 0.6 } else { 0.0 },
        ..Mood::default()
    }
}

/// Record a deterministic dataset spanning every procedural `Act`, idle/talking
/// loops, and contrasting A -> B transitions.
pub fn record_procedural_corpus(cfg: &CorpusConfig) -> Vec<MotionSample> {
    let ground = |_: f32, _: f32| 0.0_f32;
    let mut out = Vec::with_capacity(
        cfg.samples_per_act * Act::ALL.len()
            + usize::from(cfg.include_transitions) * 1400
            + usize::from(cfg.include_idle_speech) * 480,
    );

    // 1. Cover every single one of the 59 procedural Acts.
    for (ai, &act) in Act::ALL.iter().enumerate() {
        let frames = cfg.samples_per_act.max(2);
        let broad = ai % 2 == 1;
        let skel = Skeleton::plain(broad);
        let marks = Marks::measure(&skel, &crate::marks::Plain { broad });
        let seed = cfg.seed ^ ((ai as u64 + 1) * 0x9E37_79B9);
        let mood = sample_mood(seed, ai as u64);
        let strength = 0.45 + 0.55 * unit(seed, 17);
        let intent = BodyIntent::from_act(act, &mood, strength);
        let way0 = Way {
            dt: STEP_DT,
            root: Vec3::ZERO,
            facing: 0.0,
            scale: 1.0,
            ground: &ground,
        };
        let mut person = Person::new(skel.clone(), marks, seed, &way0);
        let talking = matches!(
            act,
            Act::Tell | Act::Point | Act::Shrug | Act::LeanIn | Act::PleadPalms | Act::HandToChest
        );

        let mut prev_pose = encode_pose(&Aim::plainly(), &person.body.pose, person.joints(), &skel, 0.0);
        for f in 0..frames {
            let age = f as f32 * STEP_DT;
            let phase = [
                (age * TAU * 0.42 * intent.tempo) % TAU,
                (age * TAU * 0.95 * intent.tempo) % TAU,
            ];
            let speech = if talking {
                (age * 6.5).sin().max(0.0) * 0.85
            } else {
                0.0
            };
            let stress = if talking {
                (age * 2.2).sin().max(0.0).powf(2.0)
            } else {
                0.0
            };
            let lookahead = if talking {
                ((age + 0.22) * 2.2).sin().max(0.0).powf(2.0)
            } else {
                0.0
            };
            let ask = Ask {
                mood,
                act: Some(Doing {
                    act,
                    own: seed,
                    seed: seed.wrapping_add(f as u64 / 24),
                    strength,
                    age,
                    turn: 1,
                }),
                speech,
                stress,
                ..Ask::default()
            };
            person.step(
                Way {
                    dt: STEP_DT,
                    root: Vec3::ZERO,
                    facing: 0.0,
                    scale: 1.0,
                    ground: &ground,
                },
                &ask,
            );
            let aim = approx_aim_from_person(&intent, &mood);
            let next_pose = encode_pose(&aim, &person.body.pose, person.joints(), &skel, STEP_DT);
            if f > 0 {
                let cond = encode_condition(&intent, &mood, speech, stress, lookahead, talking, phase);
                out.push(MotionSample {
                    prev_pose,
                    cond,
                    next_pose,
                });
            }
            prev_pose = next_pose;
        }
    }

    // 2. Idle listening and natural speech loops.
    if cfg.include_idle_speech {
        for run in 0..8_u64 {
            let skel = Skeleton::plain(run % 2 == 1);
            let marks = Marks::measure(&skel, &crate::marks::Plain { broad: run % 2 == 1 });
            let seed = cfg.seed ^ (0x517C_C1B7 + run * 97);
            let mood = sample_mood(seed, 500 + run);
            let talking = run % 2 == 0;
            let base_act = if talking { Act::Tell } else { Act::LeanIn };
            let intent = BodyIntent::from_act(base_act, &mood, 0.72);
            let mut person = Person::new(
                skel.clone(),
                marks,
                seed,
                &Way {
                    dt: STEP_DT,
                    root: Vec3::ZERO,
                    facing: 0.0,
                    scale: 1.0,
                    ground: &ground,
                },
            );
            let mut prev_pose = encode_pose(&Aim::plainly(), &person.body.pose, person.joints(), &skel, 0.0);
            for f in 0..60_usize {
                let age = f as f32 * STEP_DT;
                let speech = if talking { (age * 7.2).sin().abs() * 0.9 } else { 0.0 };
                let stress = if talking { (age * 2.4).sin().max(0.0) } else { 0.0 };
                let lookahead = if talking { ((age + 0.24) * 2.4).sin().max(0.0) } else { 0.0 };
                let phase = [(age * TAU * 0.4) % TAU, (age * TAU * 1.1) % TAU];
                let ask = Ask {
                    mood,
                    act: talking.then_some(Doing {
                        act: Act::Tell,
                        own: seed,
                        seed,
                        strength: 0.72,
                        age,
                        turn: 1,
                    }),
                    speech,
                    stress,
                    ..Ask::default()
                };
                person.step(
                    Way {
                        dt: STEP_DT,
                        root: Vec3::ZERO,
                        facing: 0.0,
                        scale: 1.0,
                        ground: &ground,
                    },
                    &ask,
                );
                let next_pose = encode_pose(&approx_aim_from_person(&intent, &mood), &person.body.pose, person.joints(), &skel, STEP_DT);
                if f > 0 {
                    out.push(MotionSample {
                        prev_pose,
                        cond: encode_condition(&intent, &mood, speech, stress, lookahead, talking, phase),
                        next_pose,
                    });
                }
                prev_pose = next_pose;
            }
        }
    }

    // 3. Smooth A -> B transitions across contrasting procedural gestures.
    if cfg.include_transitions {
        let pairs: [(Act, Act); 12] = [
            (Act::Shrug, Act::Point),
            (Act::FoldArms, Act::LeanIn),
            (Act::HandToChin, Act::Tell),
            (Act::Slump, Act::HandOnHeart),
            (Act::BackAway, Act::WardOff),
            (Act::Chuckle, Act::CoverMouth),
            (Act::Fists, Act::HandsOnHips),
            (Act::PleadPalms, Act::HangHead),
            (Act::ClaspHands, Act::Bow),
            (Act::Start, Act::Shrink),
            (Act::Tell, Act::Shrug),
            (Act::Point, Act::FoldArms),
        ];
        for (pi, &(a, b)) in pairs.iter().enumerate() {
            let skel = Skeleton::plain(pi % 2 == 0);
            let marks = Marks::measure(&skel, &crate::marks::Plain { broad: pi % 2 == 0 });
            let seed = cfg.seed ^ (0x9001 + pi as u64 * 131);
            let mood = sample_mood(seed, 800 + pi as u64);
            let intent_a = BodyIntent::from_act(a, &mood, 0.8);
            let intent_b = BodyIntent::from_act(b, &mood, 0.85);
            let mut person = Person::new(
                skel.clone(),
                marks,
                seed,
                &Way {
                    dt: STEP_DT,
                    root: Vec3::ZERO,
                    facing: 0.0,
                    scale: 1.0,
                    ground: &ground,
                },
            );
            let mut prev_pose = encode_pose(&Aim::plainly(), &person.body.pose, person.joints(), &skel, 0.0);
            let total = 44_usize;
            for f in 0..total {
                let age = f as f32 * STEP_DT;
                let second = f >= total / 2;
                let act = if second { b } else { a };
                let turn = if second { 2 } else { 1 };
                let act_age = if second { (f - total / 2) as f32 * STEP_DT } else { age };
                let intent = if second {
                    let t = ((f - total / 2) as f32 / 10.0).clamp(0.0, 1.0);
                    intent_a.lerp(intent_b, t)
                } else {
                    intent_a
                };
                let phase = [(age * TAU * 0.45) % TAU, (age * TAU * 1.0) % TAU];
                let ask = Ask {
                    mood,
                    act: Some(Doing {
                        act,
                        own: seed,
                        seed,
                        strength: 0.82,
                        age: act_age,
                        turn,
                    }),
                    speech: 0.35,
                    stress: (age * 2.5).sin().max(0.0) * 0.6,
                    ..Ask::default()
                };
                person.step(
                    Way {
                        dt: STEP_DT,
                        root: Vec3::ZERO,
                        facing: 0.0,
                        scale: 1.0,
                        ground: &ground,
                    },
                    &ask,
                );
                let next_pose = encode_pose(&approx_aim_from_person(&intent, &mood), &person.body.pose, person.joints(), &skel, STEP_DT);
                if f > 0 {
                    out.push(MotionSample {
                        prev_pose,
                        cond: encode_condition(&intent, &mood, 0.35, ask.stress, ask.stress, true, phase),
                        next_pose,
                    });
                }
                prev_pose = next_pose;
            }
        }
    }

    out
}

fn approx_aim_from_person(intent: &BodyIntent, mood: &Mood) -> Aim {
    let mut a = Aim::plainly();
    a.shift.y = 0.02 * intent.height;
    a.waist.x = 0.12 * intent.toward + 0.10 * mood.droop;
    a.chest.x = -0.10 * intent.height + 0.08 * mood.droop;
    a.neck.x = -0.05 * intent.dominance;
    a.head.x = -0.08 * intent.dominance;
    a.girdle[0][0] = 0.08 * intent.tension;
    a.girdle[1][0] = 0.08 * intent.tension;
    a.toward = 0.25 * intent.toward;
    a
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

pub fn save_corpus(path: &Path, samples: &[MotionSample]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let floats_per = POSE_DIM + COND_DIM + POSE_DIM;
    let mut body = Vec::with_capacity(samples.len() * floats_per * 4);
    for s in samples {
        for &v in s.prev_pose.iter().chain(&s.cond).chain(&s.next_pose) {
            body.extend_from_slice(&v.to_le_bytes());
        }
    }
    let sum = fnv1a(&body);
    let mut f = File::create(path)?;
    f.write_all(MAGIC)?;
    f.write_all(&VERSION.to_le_bytes())?;
    f.write_all(&(samples.len() as u32).to_le_bytes())?;
    f.write_all(&(POSE_DIM as u32).to_le_bytes())?;
    f.write_all(&(COND_DIM as u32).to_le_bytes())?;
    f.write_all(&sum.to_le_bytes())?;
    f.write_all(&body)?;
    Ok(())
}

pub fn load_corpus(path: &Path) -> io::Result<Vec<MotionSample>> {
    let mut f = File::open(path)?;
    let mut hdr = [0u8; 28];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != MAGIC {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid corpus magic"));
    }
    let u32_at = |o: usize| u32::from_le_bytes([hdr[o], hdr[o + 1], hdr[o + 2], hdr[o + 3]]);
    let count = u32_at(8) as usize;
    if u32_at(4) != VERSION || u32_at(12) as usize != POSE_DIM || u32_at(16) as usize != COND_DIM {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "corpus dimension mismatch"));
    }
    let expected = u64::from_le_bytes([
        hdr[20], hdr[21], hdr[22], hdr[23], hdr[24], hdr[25], hdr[26], hdr[27],
    ]);
    let mut body = Vec::new();
    f.read_to_end(&mut body)?;
    if fnv1a(&body) != expected {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "corpus checksum mismatch"));
    }
    let floats_per = POSE_DIM + COND_DIM + POSE_DIM;
    if body.len() != count * floats_per * 4 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "corpus truncated"));
    }
    let mut out = Vec::with_capacity(count);
    for rec in body.chunks_exact(floats_per * 4) {
        let mut prev_pose = [0.0_f32; POSE_DIM];
        let mut cond = [0.0_f32; COND_DIM];
        let mut next_pose = [0.0_f32; POSE_DIM];
        let read = |dst: &mut [f32], start: usize| {
            for (i, slot) in dst.iter_mut().enumerate() {
                let o = (start + i) * 4;
                *slot = f32::from_le_bytes([rec[o], rec[o + 1], rec[o + 2], rec[o + 3]]);
            }
        };
        read(&mut prev_pose, 0);
        read(&mut cond, POSE_DIM);
        read(&mut next_pose, POSE_DIM + COND_DIM);
        out.push(MotionSample {
            prev_pose,
            cond,
            next_pose,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_corpus_covers_all_59_acts_and_round_trips_binary() {
        let cfg = CorpusConfig {
            samples_per_act: 4,
            include_transitions: true,
            include_idle_speech: true,
            seed: 1234,
        };
        let samples = record_procedural_corpus(&cfg);
        assert!(samples.len() >= Act::ALL.len() * 3);
        for s in &samples {
            assert!(s.prev_pose.iter().all(|v| v.is_finite()));
            assert!(s.cond.iter().all(|v| v.is_finite()));
            assert!(s.next_pose.iter().all(|v| v.is_finite()));
        }
        let tmp = std::env::temp_dir().join("chronicles_motion_corpus_test.bin");
        save_corpus(&tmp, &samples).unwrap();
        let reloaded = load_corpus(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(samples, reloaded);
    }
}
