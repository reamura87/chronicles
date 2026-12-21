//! Each person's own way of showing what they feel.
//!
//! Every face cue has a few kinds: a smile may be closed and warm, a toothy
//! beam, a polite one or a lopsided half smile; anger may glare over pressed
//! lips, snarl, or go cold. Each person mixes the kinds in their own measure
//! and adds their own slant to every control (wider, higher, more to one
//! side), all drawn from their face's seed and the cue. So one person's smile
//! is always theirs and unlike anyone else's, and their laugh, their anger and
//! their jealousy are each drawn apart. Every showing then varies a little
//! again, and the face moves: laughter shakes the jaw and the head, sobs
//! catch, fear trembles and darts its eyes, the shy and the ashamed look away
//! and back, and a thinking person's eyes wander where theirs always do.
//!
//! Presentation only: nothing here is saved.
use crate::figure::face::Expression;
use bevy::prelude::{Vec2, Vec3};
use chronicles_mind::dialogue::perform::Cue;
use std::f32::consts::{PI, TAU};

/// The controls of the face, as an array for blending.
#[derive(Clone, Copy)]
enum C {
    Smile,
    Open,
    Round,
    Brow,
    Inner,
    Lids,
    Squint,
    Skew,
    Sneer,
    Press,
    Pout,
    Stretch,
    Blush,
    GazeX,
    GazeY,
    Nod,
    Turn,
    Tilt,
}

const CHANNELS: usize = 18;
/// The most kinds any face has.
const KINDS: usize = 4;
type Shape = [f32; CHANNELS];
type Form = &'static [(C, f32)];

/// How far one person's slant on each control may go.
const SPREAD: Shape = [
    0.14, 0.06, 0.05, 0.14, 0.14, 0.14, 0.12, 0.12, 0.08, 0.1, 0.08, 0.08, 0.12, 0.12, 0.1, 0.08,
    0.08, 0.1,
];

use C::*;

/// The kinds of each face at full strength. Skew, sideways gaze and turn
/// point to the person's own side; tilt leans their own way.
fn forms(cue: Cue) -> &'static [Form] {
    match cue {
        Cue::Calm => &[
            &[(Smile, 0.08), (Lids, -0.05)],
            &[(Brow, 0.06), (Squint, 0.05)],
            &[(Smile, 0.04), (Tilt, 0.06)],
        ],
        Cue::Smile => &[
            &[
                (Smile, 0.62),
                (Squint, 0.35),
                (Brow, 0.08),
                (Inner, 0.05),
                (Lids, -0.05),
                (Tilt, 0.06),
            ],
            &[
                (Smile, 0.8),
                (Open, 0.14),
                (Sneer, 0.14),
                (Squint, 0.5),
                (Brow, 0.15),
                (Lids, -0.1),
            ],
            &[(Smile, 0.45), (Squint, 0.06), (Press, 0.15), (Brow, 0.05)],
            &[(Smile, 0.42), (Skew, 0.35), (Squint, 0.22), (Tilt, 0.05)],
        ],
        Cue::Laugh => &[
            &[
                (Smile, 0.72),
                (Open, 0.1),
                (Squint, 0.6),
                (Brow, 0.1),
                (Nod, -0.04),
            ],
            &[
                (Smile, 0.92),
                (Open, 0.5),
                (Squint, 0.82),
                (Lids, -0.35),
                (Brow, 0.25),
                (Inner, 0.15),
                (Nod, -0.2),
                (Sneer, 0.15),
            ],
            &[
                (Smile, 0.75),
                (Open, 0.18),
                (Squint, 0.55),
                (Tilt, 0.14),
                (GazeY, -0.2),
                (Blush, 0.3),
                (Nod, 0.06),
            ],
            &[
                (Smile, 0.85),
                (Open, 0.32),
                (Squint, 0.9),
                (Lids, -0.5),
                (Inner, 0.25),
                (Nod, 0.12),
            ],
        ],
        Cue::Smirk => &[
            &[
                (Smile, 0.35),
                (Skew, 0.6),
                (Squint, 0.2),
                (Lids, -0.15),
                (Brow, -0.05),
            ],
            &[
                (Smile, 0.25),
                (Skew, 0.45),
                (Sneer, 0.12),
                (Press, 0.15),
                (Nod, -0.06),
                (Lids, -0.2),
            ],
        ],
        Cue::Sad => &[
            &[
                (Smile, -0.42),
                (Inner, 0.7),
                (Brow, -0.05),
                (Lids, -0.3),
                (GazeY, -0.45),
                (Nod, 0.18),
                (Pout, 0.15),
            ],
            &[
                (Smile, -0.5),
                (Pout, 0.55),
                (Inner, 0.8),
                (Lids, -0.2),
                (Press, 0.2),
                (GazeY, -0.3),
            ],
            &[
                (Smile, -0.2),
                (Press, 0.35),
                (Inner, 0.45),
                (Lids, -0.15),
                (GazeX, 0.35),
                (GazeY, -0.2),
                (Turn, 0.1),
            ],
        ],
        Cue::Cry => &[
            &[
                (Smile, -0.55),
                (Pout, 0.5),
                (Inner, 0.95),
                (Brow, 0.1),
                (Lids, -0.45),
                (Squint, 0.35),
                (GazeY, -0.5),
                (Nod, 0.22),
                (Blush, 0.35),
            ],
            &[
                (Smile, -0.7),
                (Open, 0.3),
                (Stretch, 0.3),
                (Inner, 1.),
                (Squint, 0.6),
                (Lids, -0.6),
                (Nod, 0.25),
                (Blush, 0.45),
            ],
        ],
        Cue::Angry => &[
            &[
                (Smile, -0.35),
                (Brow, -0.75),
                (Inner, -0.9),
                (Lids, 0.35),
                (Squint, 0.25),
                (Press, 0.7),
                (Nod, 0.1),
            ],
            &[
                (Smile, -0.5),
                (Open, 0.3),
                (Sneer, 0.55),
                (Brow, -0.7),
                (Inner, -0.85),
                (Lids, 0.3),
                (Stretch, 0.2),
                (Blush, 0.3),
                (Nod, -0.05),
            ],
            &[
                (Smile, -0.2),
                (Brow, -0.45),
                (Inner, -0.6),
                (Lids, -0.25),
                (Squint, 0.45),
                (Press, 0.5),
                (Skew, 0.1),
            ],
        ],
        Cue::Annoyed => &[
            &[
                (Smile, -0.3),
                (Brow, -0.35),
                (Inner, -0.55),
                (Lids, -0.1),
                (Press, 0.3),
                (GazeX, 0.2),
            ],
            &[
                (Smile, -0.15),
                (Brow, 0.2),
                (Inner, -0.2),
                (GazeY, 0.6),
                (Skew, 0.2),
                (Press, 0.25),
                (Turn, 0.08),
            ],
            &[
                (Smile, -0.35),
                (Pout, 0.45),
                (Brow, -0.25),
                (Inner, -0.3),
                (Lids, -0.2),
                (GazeX, 0.3),
                (GazeY, -0.25),
            ],
        ],
        Cue::Afraid => &[
            &[
                (Smile, -0.25),
                (Open, 0.4),
                (Stretch, 0.55),
                (Brow, 0.6),
                (Inner, 0.85),
                (Lids, 0.75),
                (Nod, -0.12),
                (Turn, -0.08),
            ],
            &[
                (Smile, -0.3),
                (Press, 0.3),
                (Stretch, 0.35),
                (Brow, 0.4),
                (Inner, 0.9),
                (Lids, 0.45),
                (Nod, 0.06),
            ],
            &[
                (Open, 0.2),
                (Stretch, 0.25),
                (Brow, 0.55),
                (Inner, 0.6),
                (Lids, 0.9),
            ],
        ],
        Cue::Worried => &[
            &[
                (Smile, -0.18),
                (Brow, 0.15),
                (Inner, 0.7),
                (Lids, 0.05),
                (Press, 0.3),
                (GazeX, 0.2),
                (GazeY, -0.15),
                (Tilt, 0.05),
            ],
            &[
                (Smile, -0.1),
                (Press, 0.55),
                (Pout, 0.15),
                (Inner, 0.55),
                (Brow, 0.05),
                (Skew, 0.15),
            ],
        ],
        Cue::Surprised => &[
            &[
                (Open, 0.55),
                (Round, 0.25),
                (Brow, 0.85),
                (Inner, 0.3),
                (Lids, 0.85),
                (Nod, -0.12),
            ],
            &[
                (Open, 0.15),
                (Brow, 0.7),
                (Inner, 0.15),
                (Lids, 0.5),
                (Smile, 0.05),
            ],
            &[
                (Smile, 0.45),
                (Open, 0.35),
                (Brow, 0.75),
                (Lids, 0.6),
                (Squint, 0.1),
            ],
        ],
        Cue::Love => &[
            &[
                (Smile, 0.45),
                (Squint, 0.3),
                (Lids, -0.2),
                (Brow, 0.1),
                (Inner, 0.25),
                (Tilt, 0.12),
                (Blush, 0.25),
            ],
            &[
                (Smile, 0.55),
                (Open, 0.06),
                (Brow, 0.2),
                (Inner, 0.15),
                (Lids, 0.05),
                (Squint, 0.25),
                (Tilt, 0.06),
                (Blush, 0.2),
            ],
            &[
                (Smile, 0.15),
                (Inner, 0.55),
                (Lids, -0.25),
                (Pout, 0.1),
                (GazeY, -0.2),
                (Blush, 0.15),
            ],
        ],
        Cue::Shy => &[
            &[
                (Smile, 0.35),
                (Press, 0.2),
                (Lids, -0.2),
                (GazeY, -0.55),
                (GazeX, 0.35),
                (Nod, 0.12),
                (Tilt, 0.1),
                (Blush, 0.6),
            ],
            &[
                (Smile, 0.55),
                (Squint, 0.3),
                (GazeY, -0.4),
                (Tilt, 0.15),
                (Blush, 0.55),
            ],
        ],
        Cue::Jealous => &[
            &[
                (Smile, -0.2),
                (Lids, -0.35),
                (Squint, 0.3),
                (Brow, -0.3),
                (Inner, -0.25),
                (Press, 0.4),
                (GazeX, 0.55),
                (Turn, 0.1),
            ],
            &[
                (Smile, -0.35),
                (Pout, 0.45),
                (Brow, -0.2),
                (Inner, 0.25),
                (Lids, -0.25),
                (GazeY, -0.35),
                (Nod, 0.1),
            ],
            &[
                (Smile, 0.2),
                (Skew, 0.45),
                (Squint, 0.25),
                (Sneer, 0.15),
                (Brow, -0.2),
                (Lids, -0.2),
            ],
        ],
        Cue::Disgust => &[
            &[
                (Sneer, 0.75),
                (Smile, -0.3),
                (Squint, 0.4),
                (Brow, -0.35),
                (Lids, -0.25),
                (Turn, -0.12),
                (Nod, -0.05),
            ],
            &[
                (Smile, -0.45),
                (Stretch, 0.2),
                (Sneer, 0.45),
                (Press, 0.2),
                (GazeX, 0.3),
                (Skew, 0.2),
            ],
        ],
        Cue::Ashamed => &[
            &[
                (Smile, -0.15),
                (Inner, 0.4),
                (Lids, -0.35),
                (GazeY, -0.75),
                (Nod, 0.28),
                (Blush, 0.5),
                (Press, 0.2),
            ],
            &[
                (Smile, -0.25),
                (Inner, 0.55),
                (GazeX, 0.4),
                (GazeY, -0.4),
                (Turn, 0.08),
                (Blush, 0.3),
            ],
        ],
        Cue::Proud => &[
            &[
                (Smile, 0.35),
                (Lids, -0.15),
                (Squint, 0.1),
                (Skew, 0.15),
                (Nod, -0.16),
                (Brow, 0.1),
            ],
            &[(Smile, 0.6), (Squint, 0.35), (Brow, 0.15), (Nod, -0.1)],
        ],
        Cue::Grateful => &[
            &[
                (Smile, 0.5),
                (Inner, 0.45),
                (Squint, 0.3),
                (Lids, -0.1),
                (Nod, 0.12),
                (Blush, 0.1),
            ],
            &[
                (Smile, 0.3),
                (Inner, 0.7),
                (Lids, -0.25),
                (Press, 0.15),
                (Pout, 0.15),
            ],
        ],
        Cue::Relieved => &[
            &[
                (Smile, 0.35),
                (Brow, 0.2),
                (Inner, 0.3),
                (Lids, -0.25),
                (Open, 0.15),
                (Nod, -0.05),
            ],
            &[(Smile, 0.25), (Lids, -0.35), (Brow, 0.1), (Tilt, 0.08)],
        ],
        Cue::Think => &[
            &[
                (GazeX, 0.45),
                (GazeY, 0.35),
                (Brow, 0.22),
                (Inner, 0.1),
                (Press, 0.25),
                (Skew, 0.15),
            ],
            &[
                (GazeX, 0.3),
                (GazeY, -0.25),
                (Brow, -0.3),
                (Inner, -0.35),
                (Press, 0.35),
                (Round, 0.15),
                (Squint, 0.2),
            ],
            &[
                (GazeX, 0.2),
                (GazeY, 0.1),
                (Lids, -0.15),
                (Smile, -0.05),
                (Skew, 0.25),
                (Tilt, 0.1),
            ],
        ],
        Cue::Doubt => &[
            &[
                (Skew, 0.5),
                (Smile, -0.15),
                (Lids, -0.25),
                (Squint, 0.3),
                (Press, 0.2),
                (Tilt, 0.08),
            ],
            &[
                (Brow, -0.3),
                (Inner, -0.2),
                (Lids, -0.4),
                (Squint, 0.45),
                (GazeX, 0.2),
                (Nod, 0.06),
            ],
        ],
        Cue::Confused => &[
            &[
                (Inner, 0.5),
                (Brow, 0.2),
                (Skew, 0.5),
                (Open, 0.12),
                (Tilt, 0.15),
                (GazeY, 0.1),
            ],
            &[
                (Brow, -0.15),
                (Inner, 0.35),
                (Squint, 0.2),
                (Press, 0.15),
                (Skew, 0.25),
                (Turn, 0.06),
            ],
        ],
        Cue::Curious => &[
            &[
                (Brow, 0.45),
                (Lids, 0.25),
                (Open, 0.1),
                (Smile, 0.1),
                (Tilt, 0.1),
                (Nod, 0.05),
            ],
            &[(Brow, 0.3), (Skew, 0.3), (Squint, 0.15), (Smile, 0.05)],
        ],
        Cue::Pleading => &[
            &[
                (Inner, 0.85),
                (Brow, 0.25),
                (Lids, 0.15),
                (Smile, -0.1),
                (Open, 0.05),
                (Tilt, 0.1),
                (Nod, 0.08),
            ],
            &[(Inner, 0.7), (Smile, 0.15), (Lids, 0.1), (Pout, 0.2)],
        ],
        Cue::Tired => &[
            &[
                (Lids, -0.55),
                (Brow, -0.05),
                (Inner, 0.2),
                (Smile, -0.1),
                (Open, 0.06),
                (Nod, 0.12),
                (Tilt, 0.05),
            ],
            &[(Lids, -0.45), (Squint, 0.1), (Smile, -0.05), (GazeY, -0.2)],
        ],
        Cue::Cold => &[
            &[
                (Smile, -0.12),
                (Lids, -0.25),
                (Brow, -0.1),
                (Press, 0.2),
                (GazeX, 0.2),
                (Nod, -0.06),
            ],
            &[(Lids, -0.15), (Squint, 0.15), (Press, 0.15), (Turn, 0.08)],
        ],
        Cue::Determined => &[
            &[
                (Brow, -0.25),
                (Inner, -0.3),
                (Press, 0.45),
                (Lids, 0.1),
                (Smile, -0.05),
                (Nod, 0.06),
            ],
            &[
                (Brow, -0.1),
                (Lids, 0.2),
                (Press, 0.3),
                (Smile, 0.1),
                (Nod, -0.05),
            ],
        ],
        Cue::Nod | Cue::Shake => &[&[]],
    }
}

/// How a face moves while it is held.
#[derive(Default)]
struct Motion {
    /// Jaw pulses of laughter or sobs while no words are spoken: the
    /// slowest and fastest beat a person may have, in hertz.
    pulse: Option<(f32, f32)>,
    /// Trembling lips and brows.
    tremor: f32,
    /// Eyes turned away and back, and where to.
    avert: Option<(f32, Vec2)>,
    /// Eyes darting about.
    dart: f32,
    /// Eyes wandering in thought.
    wander: bool,
    /// After a while the face quiets: seconds, to which face, how strongly.
    settle: Option<(f32, Cue, f32)>,
}

fn motion(cue: Cue) -> Motion {
    match cue {
        Cue::Laugh => Motion {
            pulse: Some((2.8, 6.5)),
            settle: Some((1.2, Cue::Smile, 0.8)),
            ..Motion::default()
        },
        Cue::Cry => Motion {
            pulse: Some((1.2, 2.2)),
            tremor: 0.6,
            ..Motion::default()
        },
        Cue::Sad => Motion {
            tremor: 0.25,
            avert: Some((0.3, Vec2::new(0., -0.35))),
            ..Motion::default()
        },
        Cue::Afraid => Motion {
            tremor: 0.5,
            dart: 0.8,
            ..Motion::default()
        },
        Cue::Worried => Motion {
            tremor: 0.2,
            dart: 0.35,
            avert: Some((0.2, Vec2::new(0.3, -0.2))),
            ..Motion::default()
        },
        Cue::Angry => Motion {
            tremor: 0.2,
            ..Motion::default()
        },
        Cue::Love => Motion {
            avert: Some((0.35, Vec2::new(0., -0.35))),
            ..Motion::default()
        },
        Cue::Shy => Motion {
            avert: Some((0.9, Vec2::new(0.4, -0.5))),
            ..Motion::default()
        },
        Cue::Ashamed => Motion {
            avert: Some((0.7, Vec2::new(0.3, -0.45))),
            ..Motion::default()
        },
        Cue::Jealous => Motion {
            avert: Some((0.5, Vec2::new(0.6, 0.))),
            ..Motion::default()
        },
        Cue::Grateful => Motion {
            tremor: 0.12,
            ..Motion::default()
        },
        Cue::Surprised => Motion {
            settle: Some((0.9, Cue::Surprised, 0.45)),
            ..Motion::default()
        },
        Cue::Think => Motion {
            wander: true,
            ..Motion::default()
        },
        _ => Motion::default(),
    }
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A uniform draw in `[0, 1)` keyed by a seed and two parts.
fn unit(seed: u64, a: u64, b: u64) -> f32 {
    let k = mix(seed
        ^ mix(a.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ mix(b.wrapping_add(0x632b_e59b_d9b4_e019))));
    (k >> 40) as f32 / (1_u64 << 24) as f32
}

fn signed(seed: u64, a: u64, b: u64) -> f32 {
    unit(seed, a, b) * 2. - 1.
}

/// Who wears the face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Persona {
    /// The seed of their face, so their expressions are theirs.
    pub seed: u64,
    /// How quick their mind is, 0 to 1: a slow mind knits its brows over a
    /// thought, a quick one lifts them.
    pub quick: f32,
}

impl Persona {
    /// The side a person's lopsided looks fall to: their own, every time.
    fn side(self) -> f32 {
        if self.seed & 1 == 0 { 1. } else { -1. }
    }

    /// The way their head leans.
    fn lean(self) -> f32 {
        if self.seed & 2 == 0 { 1. } else { -1. }
    }

    /// How easily they flush, 0.4 to 1.5.
    fn flush(self) -> f32 {
        0.4 + 1.1 * unit(self.seed, 900, 1)
    }

    /// How much they tremble when moved.
    fn shaky(self) -> f32 {
        0.5 + unit(self.seed, 900, 2)
    }

    /// Seconds a new face takes to bloom on them.
    pub fn onset(self) -> f32 {
        0.1 + 0.35 * unit(self.seed, 900, 3)
    }
}

fn get(shape: &Shape, c: C) -> f32 {
    shape[c as usize]
}

fn expression(s: &Shape) -> Expression {
    let c = |v: f32| v.clamp(-1., 1.);
    let u = |v: f32| v.clamp(0., 1.);
    Expression {
        smile: c(get(s, Smile)),
        open: u(get(s, Open)),
        round: c(get(s, Round)),
        brow: c(get(s, Brow)),
        inner: c(get(s, Inner)),
        lids: c(get(s, Lids)),
        squint: u(get(s, Squint)),
        skew: c(get(s, Skew)),
        gaze: Vec2::new(c(get(s, GazeX)), c(get(s, GazeY))),
        sneer: u(get(s, Sneer)),
        press: u(get(s, Press)),
        pout: u(get(s, Pout)),
        stretch: u(get(s, Stretch)),
        blush: u(get(s, Blush)),
        head: Vec3::new(c(get(s, Nod)), c(get(s, Turn)), c(get(s, Tilt))),
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// This person's still face for `cue` at full strength, in its `variant`-th
/// showing: their own mix of its kinds, their own slant on every control,
/// and a little more for this time.
fn shape(who: Persona, cue: Cue, variant: u64) -> Shape {
    let kinds = forms(cue);
    let id = cue as u64;
    let vary = mix(variant ^ id.wrapping_mul(0x51_7cc1_b727_220a));
    let mut weights = [0.; KINDS];
    for (k, w) in weights.iter_mut().enumerate().take(kinds.len()) {
        *w = 0.2 + unit(who.seed, id, k as u64).powi(2);
    }
    weights[(unit(who.seed, id, 50) * kinds.len() as f32) as usize % kinds.len()] += 1.;
    if variant != 0 {
        weights[(unit(vary, 1, 0) * kinds.len() as f32) as usize % kinds.len()] *= 1.6;
    }
    if cue == Cue::Think && kinds.len() >= 2 {
        // Quick minds look up as it comes to them; slow ones knit their brows.
        weights[0] *= 0.5 + 1.5 * who.quick;
        weights[1] *= 0.5 + 1.5 * (1. - who.quick);
    }
    let total: f32 = weights.iter().sum();
    let mut s = [0.; CHANNELS];
    for (kind, w) in kinds.iter().zip(&weights) {
        for &(c, v) in *kind {
            s[c as usize] += v * w / total;
        }
    }
    for c in 0..CHANNELS {
        let active = 0.3 + 0.7 * (s[c].abs() * 2.).min(1.);
        s[c] += SPREAD[c] * active * signed(who.seed, id, 100 + c as u64);
        if variant != 0 {
            s[c] += 0.35 * SPREAD[c] * active * signed(vary, 2, c as u64);
        }
    }
    // Lopsided looks fall to the person's own side, now and then the other.
    let side = who.side()
        * if variant != 0 && unit(vary, 3, 0) < 0.1 {
            -1.
        } else {
            1.
        };
    for c in [Skew, GazeX, Turn] {
        s[c as usize] *= side;
    }
    s[Tilt as usize] *= who.lean();
    s[Blush as usize] *= who.flush();
    let amp = 0.8 + 0.4 * unit(who.seed, id, 60);
    for v in &mut s {
        *v *= amp;
    }
    s
}

/// This person's face for `cue` at `strength`, in its `variant`-th showing
/// (0 for their plainest), `t` seconds after it began, or still when `t` is
/// `None`. While `silent`, no words are being said, so laughter and sobs move
/// the jaw.
pub(crate) fn face(
    who: Persona,
    cue: Cue,
    strength: f32,
    variant: u64,
    t: Option<f32>,
    silent: bool,
) -> Expression {
    if cue.gesture() {
        return Expression::default();
    }
    let strength = strength.clamp(0., 1.2);
    let mut s = shape(who, cue, variant);
    for v in &mut s {
        *v *= strength;
    }
    let m = motion(cue);
    let Some(t) = t else {
        return expression(&s);
    };
    let id = cue as u64;
    if let Some((after, quieter, amount)) = m.settle {
        let hold = after * (1. + unit(who.seed, id, 70));
        if t > hold {
            let fade = (-(t - hold) / 0.9).exp();
            let calm = if quieter == cue {
                let mut c = s;
                for v in &mut c {
                    *v *= amount;
                }
                c
            } else {
                let mut c = shape(who, quieter, variant);
                for v in &mut c {
                    *v *= strength * amount;
                }
                c
            };
            for (v, q) in s.iter_mut().zip(calm) {
                *v = q + (*v - q) * fade;
            }
        }
    }
    if let Some((slow, fast)) = m.pulse {
        let rate = slow + (fast - slow) * unit(who.seed, id, 80);
        let beat = (PI * rate * t).sin().abs();
        let depth = (0.14 + 0.5 * get(&s, Open).max(0.)) * strength.min(1.);
        if silent {
            s[Open as usize] += depth * beat.powf(0.8);
            s[Squint as usize] += 0.08 * beat * strength;
        }
        s[Nod as usize] -= 0.06 * strength * (TAU * rate * 0.5 * t).sin();
    }
    if m.tremor > 0. {
        let phase = unit(who.seed, id, 90) * TAU;
        let a = 0.6 * (TAU * 8.3 * t + phase).sin() + 0.4 * (TAU * 12.7 * t + 2. * phase).sin();
        let b = (TAU * 9.1 * t + 3. * phase).sin();
        let k = m.tremor * who.shaky() * strength.min(1.);
        s[Smile as usize] += 0.07 * k * a;
        s[Pout as usize] += 0.05 * k * a.abs();
        s[Inner as usize] += 0.06 * k * b;
        s[Lids as usize] += 0.04 * k * a;
    }
    if let Some((amount, away)) = m.avert {
        let period = 2.2 + 2. * unit(who.seed, id, 91);
        let phase = unit(who.seed, id, 92) * TAU;
        let look = smooth(0.5 + 1.6 * (TAU * t / period + phase).sin());
        let away = Vec2::new(away.x * who.side(), away.y);
        s[GazeX as usize] += away.x * amount * look * strength.min(1.);
        s[GazeY as usize] += away.y * amount * look * strength.min(1.);
    }
    if m.dart > 0. {
        let rate = 1.4 + 1.6 * unit(who.seed, id, 93);
        let k = (t * rate).floor() as u64;
        s[GazeX as usize] += 0.35 * m.dart * signed(who.seed, 94, k) * strength.min(1.);
        s[GazeY as usize] += 0.2 * m.dart * signed(who.seed, 95, k) * strength.min(1.);
    }
    if m.wander {
        // The eyes drift around where this person's thoughts always go, and
        // come back to the listener now and then.
        let drift = (t * (0.7 + 0.4 * unit(who.seed, id, 96))).sin();
        let period = 2.6 + 1.6 * unit(who.seed, id, 97);
        let back = smooth(1. - 6. * ((t / period).fract() - 0.5).abs()) * 0.8;
        s[GazeX as usize] = (get(&s, GazeX) + 0.18 * drift * strength) * (1. - back);
        s[GazeY as usize] = (get(&s, GazeY) + 0.08 * (t * 1.3).sin() * strength) * (1. - back);
        s[Brow as usize] += 0.05 * (t * 0.5).sin() * strength;
    }
    expression(&s)
}

/// The head movement of a nod or a shake, `t` seconds in; still after.
pub(crate) fn gesture(who: Persona, cue: Cue, strength: f32, t: f32) -> Vec3 {
    if !(0. ..1.4).contains(&t) {
        return Vec3::ZERO;
    }
    let rate = 1.9 + 1.2 * unit(who.seed, cue as u64, 7);
    let swing = (TAU * rate * t).sin() * (-t / 0.55).exp() * strength.clamp(0., 1.);
    match cue {
        Cue::Nod => Vec3::X * 0.55 * swing,
        Cue::Shake => Vec3::Y * 0.6 * swing,
        _ => Vec3::ZERO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn within(e: Expression) -> bool {
        let signed = [
            e.smile, e.round, e.brow, e.inner, e.lids, e.skew, e.gaze.x, e.gaze.y, e.head.x,
            e.head.y, e.head.z,
        ];
        let unit = [
            e.open, e.squint, e.sneer, e.press, e.pout, e.stretch, e.blush,
        ];
        signed.iter().all(|v| (-1.0..=1.0).contains(v))
            && unit.iter().all(|v| (0.0..=1.0).contains(v))
    }

    fn distance(a: Expression, b: Expression) -> f32 {
        let pairs = [
            (a.smile, b.smile),
            (a.open, b.open),
            (a.round, b.round),
            (a.brow, b.brow),
            (a.inner, b.inner),
            (a.lids, b.lids),
            (a.squint, b.squint),
            (a.skew, b.skew),
            (a.gaze.x, b.gaze.x),
            (a.gaze.y, b.gaze.y),
            (a.sneer, b.sneer),
            (a.press, b.press),
            (a.pout, b.pout),
            (a.stretch, b.stretch),
            (a.blush, b.blush),
            (a.head.x, b.head.x),
            (a.head.y, b.head.y),
            (a.head.z, b.head.z),
        ];
        pairs
            .iter()
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f32>()
            .sqrt()
    }

    fn person(k: u64) -> Persona {
        Persona {
            seed: mix(k.wrapping_add(0xC17A)),
            quick: 0.5,
        }
    }

    #[test]
    fn every_face_has_a_few_kinds_and_only_the_head_moves_for_a_nod() {
        for cue in Cue::ALL {
            let kinds = forms(cue);
            assert!((1..=KINDS).contains(&kinds.len()), "{cue:?}");
            assert_eq!(cue.gesture(), kinds.iter().all(|k| k.is_empty()), "{cue:?}");
        }
    }

    #[test]
    fn every_face_of_every_person_stays_within_the_rig() {
        for k in 0..60 {
            let who = person(k);
            for cue in Cue::ALL {
                for variant in 0..4 {
                    for strength in [0., 0.5, 1., 1.2] {
                        for t in [None, Some(0.), Some(0.37), Some(1.9), Some(7.3)] {
                            for silent in [false, true] {
                                let e = face(who, cue, strength, variant, t, silent);
                                assert!(within(e), "{cue:?} {k} {e:?}");
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(
            face(person(1), Cue::Smile, 0., 0, None, false),
            Expression::default()
        );
    }

    #[test]
    fn each_person_smiles_their_own_smile_and_laughs_their_own_laugh() {
        let a = person(1);
        // The same person, cue and showing give the same face every time.
        assert_eq!(
            face(a, Cue::Smile, 1., 3, None, false),
            face(a, Cue::Smile, 1., 3, None, false)
        );
        for cue in [
            Cue::Smile,
            Cue::Laugh,
            Cue::Sad,
            Cue::Angry,
            Cue::Afraid,
            Cue::Love,
            Cue::Jealous,
        ] {
            // Everyone's version differs from everyone else's...
            let faces: Vec<Expression> = (0..40)
                .map(|k| face(person(k), cue, 1., 0, None, false))
                .collect();
            for (i, x) in faces.iter().enumerate() {
                for y in &faces[i + 1..] {
                    assert!(distance(*x, *y) > 0.02, "{cue:?}");
                }
            }
            // ...and one person's showings stay closer to each other than
            // to other people's: it is recognisably their face.
            let (mut own, mut other) = (0., 0.);
            for k in 0..80 {
                let who = person(k);
                let theirs = face(who, cue, 1., 0, None, false);
                own += distance(theirs, face(who, cue, 1., 1 + k, None, false));
                other += distance(theirs, face(person(k + 500), cue, 1., 0, None, false));
            }
            assert!(own < other * 0.75, "{cue:?}: {own} vs {other}");
        }
        // A person's smile and their laugh are drawn apart: knowing one does
        // not give the other.
        let skews: Vec<(f32, f32)> = (0..80)
            .map(|k| {
                let who = person(k);
                (
                    face(who, Cue::Smile, 1., 0, None, false).brow,
                    face(who, Cue::Laugh, 1., 0, None, false).brow,
                )
            })
            .collect();
        let mean =
            |f: fn(&(f32, f32)) -> f32| skews.iter().map(f).sum::<f32>() / skews.len() as f32;
        let (ma, mb) = (mean(|p| p.0), mean(|p| p.1));
        let cov = skews.iter().map(|p| (p.0 - ma) * (p.1 - mb)).sum::<f32>();
        let va = skews.iter().map(|p| (p.0 - ma).powi(2)).sum::<f32>();
        let vb = skews.iter().map(|p| (p.1 - mb).powi(2)).sum::<f32>();
        assert!((cov / (va * vb).sqrt()).abs() < 0.5);
    }

    #[test]
    fn laughter_and_sobs_move_the_jaw_only_between_words() {
        let who = person(7);
        let opens: Vec<f32> = (0..40)
            .map(|i| face(who, Cue::Laugh, 1., 0, Some(i as f32 * 0.025), true).open)
            .collect();
        let (lo, hi) = opens
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(hi - lo > 0.1, "a laugh pulses the jaw: {lo}..{hi}");
        let speaking: Vec<f32> = (0..40)
            .map(|i| face(who, Cue::Laugh, 1., 0, Some(i as f32 * 0.025), false).open)
            .collect();
        assert!(speaking.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-4));
        // A laugh quiets to a smile.
        let late = face(who, Cue::Laugh, 1., 0, Some(12.), true);
        let smile = face(who, Cue::Smile, 0.8, 0, None, false);
        assert!(distance(late, smile) < 0.25);
    }

    #[test]
    fn the_shy_look_away_and_back_and_a_thinker_s_eyes_wander() {
        let who = person(3);
        let gazes: Vec<f32> = (0..120)
            .map(|i| {
                face(who, Cue::Shy, 1., 0, Some(i as f32 * 0.05), false)
                    .gaze
                    .y
            })
            .collect();
        let (lo, hi) = gazes
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(hi - lo > 0.25, "{lo}..{hi}");
        let thinking: Vec<Vec2> = (0..120)
            .map(|i| face(who, Cue::Think, 1., 0, Some(i as f32 * 0.05), true).gaze)
            .collect();
        assert!(thinking.iter().any(|g| g.length() > 0.25));
        assert!(
            thinking.iter().any(|g| g.length() < 0.15),
            "they look back now and then"
        );
        // A slow mind frowns over a thought; a quick one lifts its brows.
        let slow = Persona { quick: 0., ..who };
        let quick = Persona { quick: 1., ..who };
        let brow = |p| {
            (0..20)
                .map(|k| face(Persona { seed: mix(k), ..p }, Cue::Think, 1., 0, None, true).brow)
                .sum::<f32>()
        };
        assert!(brow(slow) < brow(quick));
    }

    #[test]
    fn a_nod_moves_the_head_and_then_stops() {
        let who = person(9);
        let nod: Vec<Vec3> = (0..30)
            .map(|i| gesture(who, Cue::Nod, 1., i as f32 * 0.05))
            .collect();
        assert!(nod.iter().any(|h| h.x > 0.1) && nod.iter().all(|h| h.y == 0.));
        assert!(gesture(who, Cue::Shake, 1., 0.12).y.abs() > 0.1);
        assert_eq!(gesture(who, Cue::Nod, 1., 3.), Vec3::ZERO);
        assert_eq!(
            face(who, Cue::Nod, 1., 0, Some(0.2), true),
            Expression::default()
        );
    }
}
