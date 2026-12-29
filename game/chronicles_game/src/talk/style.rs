//! Each person's own way of showing what they feel.
//!
//! Every face cue has a few kinds: a smile may be closed and warm, a toothy
//! beam, a polite one or a lopsided half smile; anger may glare over pressed
//! lips, snarl, or go cold. The seed a person has for that face (`seeds`)
//! takes two of them, one well above the other, and adds two habits that suit
//! the face, such as narrow eyes, a tilted head or tight lips, and a slant on
//! every control. So one person's smile is always theirs and unlike anyone
//! else's, and their laugh, their anger and their jealousy are each drawn
//! apart. The same seed gives the same expression to anyone who has it.
//!
//! Every showing then varies a little again, and the face moves: laughter
//! shakes the jaw and the head, sobs catch, fear trembles and darts its eyes,
//! the shy and the ashamed look away and back, and a thinking person's eyes
//! wander where theirs always do.
//!
//! Presentation only: the seeds are saved, nothing here is.
use super::look::FACES;
use super::seeds::{SEEDS, Set};
use crate::figure::face::Expression;
use bevy::prelude::{Vec2, Vec3};
use chronicles_mind::dialogue::perform::Cue;
use chronicles_mind::rand::hash_str;
use chronicles_motion::{
    act::Act as Gesture,
    breath::{Beat, Sob},
};
use std::f32::consts::TAU;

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
type Shape = [f32; CHANNELS];
type Form = &'static [(C, f32)];

/// How far one person's slant on each control may go, beside their habits.
const SPREAD: Shape = [
    0.14, 0.06, 0.05, 0.14, 0.14, 0.14, 0.12, 0.12, 0.08, 0.1, 0.08, 0.08, 0.12, 0.12, 0.1, 0.08,
    0.08, 0.1,
];

use C::*;

/// The kinds of each face at full strength, by the name the studio gives
/// them. Skew, sideways gaze and turn point to the person's own side; tilt
/// leans their own way.
#[rustfmt::skip]
fn forms(cue: Cue) -> &'static [(&'static str, Form)] {
    match cue {
        Cue::Calm => &[
            ("Soft", &[(Smile, 0.15), (Lids, -0.1)]),
            ("Attentive", &[(Brow, 0.18), (Lids, 0.1), (Squint, 0.05)]),
            ("At ease", &[(Smile, 0.1), (Tilt, 0.12), (Lids, -0.12)]),
        ],
        Cue::Smile => &[
            ("Warm", &[(Smile, 0.8), (Squint, 0.45), (Brow, 0.12), (Inner, 0.1), (Lids, -0.1)]),
            ("Beaming", &[
                (Smile, 1.), (Open, 0.3), (Sneer, 0.2), (Squint, 0.4), (Brow, 0.35), (Round, -0.3),
            ]),
            ("Polite", &[(Smile, 0.5), (Press, 0.45), (Brow, 0.25), (Nod, 0.06)]),
            ("Lopsided", &[(Smile, 0.6), (Skew, 0.75), (Squint, 0.25), (Tilt, 0.1)]),
        ],
        Cue::Laugh => &[
            ("Chuckle", &[(Smile, 0.85), (Open, 0.18), (Squint, 0.6), (Nod, 0.1), (Brow, 0.1)]),
            ("Roaring", &[
                (Smile, 1.), (Open, 0.55), (Squint, 0.7), (Lids, -0.2), (Brow, 0.45),
                (Inner, 0.15), (Nod, -0.3), (Sneer, 0.2),
            ]),
            ("Giggle", &[
                (Smile, 0.85), (Open, 0.22), (Squint, 0.5), (Tilt, 0.25), (GazeY, -0.25),
                (Blush, 0.5), (Nod, 0.12), (Round, 0.1),
            ]),
            ("Helpless", &[
                (Smile, 0.95), (Open, 0.45), (Squint, 1.), (Lids, -0.7), (Inner, 0.5), (Nod, 0.22),
            ]),
        ],
        Cue::Smirk => &[
            ("Sly", &[(Smile, 0.4), (Skew, 0.9), (Squint, 0.35), (Lids, -0.2), (Brow, -0.1)]),
            ("Haughty", &[
                (Smile, 0.3), (Skew, 0.6), (Sneer, 0.25), (Press, 0.3), (Nod, -0.2), (Lids, -0.35),
                (Brow, 0.2),
            ]),
            ("Amused", &[(Smile, 0.55), (Skew, 0.55), (Brow, 0.4), (Squint, 0.1), (Tilt, 0.12)]),
        ],
        Cue::Sad => &[
            ("Downcast", &[
                (Smile, -0.55), (Inner, 0.85), (Brow, -0.1), (Lids, -0.4), (GazeY, -0.55),
                (Nod, 0.28), (Pout, 0.2),
            ]),
            ("Pouting", &[
                (Smile, -0.75), (Pout, 0.8), (Inner, 0.9), (Lids, -0.1), (Press, 0.1),
                (GazeY, -0.1),
            ]),
            ("Held back", &[
                (Smile, -0.2), (Press, 0.75), (Inner, 0.6), (Lids, -0.15), (GazeX, 0.4),
                (GazeY, -0.15), (Turn, 0.2),
            ]),
            ("Hollow", &[
                (Smile, -0.35), (Inner, 0.45), (Lids, -0.6), (Open, 0.12), (GazeY, -0.3),
                (Tilt, 0.15),
            ]),
        ],
        Cue::Cry => &[
            ("Silent", &[
                (Smile, -0.7), (Pout, 0.6), (Inner, 1.), (Brow, 0.1), (Lids, -0.6), (Squint, 0.35),
                (GazeY, -0.5), (Nod, 0.28), (Blush, 0.45),
            ]),
            ("Sobbing", &[
                (Smile, -0.8), (Open, 0.4), (Stretch, 0.5), (Inner, 1.), (Squint, 0.6),
                (Lids, -0.5), (Nod, 0.15), (Blush, 0.6),
            ]),
            ("Choked", &[
                (Smile, -0.5), (Press, 0.8), (Inner, 0.95), (Squint, 0.5), (Lids, -0.3),
                (Nod, 0.1), (Blush, 0.5), (Tilt, 0.1),
            ]),
        ],
        Cue::Angry => &[
            ("Glaring", &[
                (Smile, -0.45), (Brow, -0.9), (Inner, -1.), (Lids, 0.5), (Squint, 0.2),
                (Press, 0.85), (Nod, 0.18),
            ]),
            ("Snarling", &[
                (Smile, -0.6), (Open, 0.4), (Sneer, 0.85), (Brow, -0.85), (Inner, -1.),
                (Lids, 0.35), (Stretch, 0.35), (Blush, 0.4), (Nod, -0.05),
            ]),
            ("Cold", &[
                (Smile, -0.25), (Brow, -0.5), (Inner, -0.65), (Lids, -0.35), (Squint, 0.5),
                (Press, 0.5), (Skew, 0.1), (Nod, -0.1),
            ]),
            ("Seething", &[
                (Smile, -0.2), (Press, 0.4), (Stretch, 0.6), (Squint, 0.6), (Sneer, 0.5),
                (Brow, -0.8), (Inner, -0.9), (Nod, 0.25), (Blush, 0.6),
            ]),
        ],
        Cue::Annoyed => &[
            ("Frowning", &[
                (Smile, -0.45), (Brow, -0.55), (Inner, -0.75), (Lids, -0.1), (Press, 0.45),
                (GazeX, 0.2),
            ]),
            ("Eye roll", &[
                (Smile, -0.2), (Brow, 0.35), (Inner, -0.2), (GazeY, 0.85), (Skew, 0.3),
                (Press, 0.35), (Turn, 0.15),
            ]),
            ("Sulking", &[
                (Smile, -0.5), (Pout, 0.7), (Brow, -0.35), (Inner, -0.4), (Lids, -0.3),
                (GazeX, 0.45), (GazeY, -0.3), (Turn, 0.2),
            ]),
        ],
        Cue::Afraid => &[
            ("Terrified", &[
                (Smile, -0.3), (Open, 0.5), (Stretch, 0.75), (Brow, 0.7), (Inner, 0.95),
                (Lids, 1.), (Nod, -0.2), (Turn, -0.12),
            ]),
            ("Tense", &[
                (Smile, -0.4), (Press, 0.5), (Stretch, 0.55), (Brow, 0.35), (Inner, 1.),
                (Lids, 0.5), (Nod, 0.12),
            ]),
            ("Frozen", &[(Open, 0.25), (Stretch, 0.3), (Brow, 0.8), (Inner, 0.5), (Lids, 1.)]),
            ("Shrinking", &[
                (Smile, -0.35), (Inner, 0.9), (Brow, 0.3), (Lids, 0.25), (Press, 0.3), (Nod, 0.32),
                (GazeY, 0.3), (Turn, 0.15),
            ]),
        ],
        Cue::Worried => &[
            ("Uneasy", &[
                (Smile, -0.3), (Brow, 0.2), (Inner, 0.9), (Lids, 0.1), (Press, 0.35), (GazeX, 0.3),
                (GazeY, -0.15), (Tilt, 0.1),
            ]),
            ("Tight lips", &[
                (Smile, -0.15), (Press, 0.9), (Pout, 0.2), (Inner, 0.7), (Brow, 0.05),
                (Skew, 0.25),
            ]),
        ],
        Cue::Surprised => &[
            ("Shocked", &[
                (Open, 0.8), (Round, 0.3), (Brow, 1.), (Inner, 0.3), (Lids, 1.), (Nod, -0.2),
            ]),
            ("Taken aback", &[
                (Open, 0.2), (Brow, 0.8), (Inner, 0.1), (Lids, 0.6), (Nod, -0.15), (Stretch, 0.2),
            ]),
            ("Delighted", &[(Smile, 0.7), (Open, 0.5), (Brow, 0.9), (Lids, 0.6)]),
        ],
        Cue::Love => &[
            ("Tender", &[
                (Smile, 0.6), (Squint, 0.35), (Lids, -0.3), (Brow, 0.1), (Inner, 0.35),
                (Tilt, 0.25), (Blush, 0.4),
            ]),
            ("Radiant", &[
                (Smile, 0.85), (Open, 0.12), (Brow, 0.35), (Inner, 0.2), (Lids, 0.1),
                (Squint, 0.25), (Tilt, 0.1), (Blush, 0.4),
            ]),
            ("Longing", &[
                (Smile, 0.15), (Inner, 0.8), (Lids, -0.35), (Open, 0.08), (GazeY, -0.1),
                (Blush, 0.3), (Tilt, 0.15),
            ]),
        ],
        Cue::Shy => &[
            ("Looks away", &[
                (Smile, 0.45), (Press, 0.35), (Lids, -0.25), (GazeY, -0.55), (GazeX, 0.5),
                (Nod, 0.2), (Tilt, 0.12), (Blush, 0.8), (Turn, 0.15),
            ]),
            ("Bashful", &[
                (Smile, 0.75), (Squint, 0.4), (GazeY, -0.4), (Tilt, 0.28), (Blush, 0.75),
                (Nod, 0.15), (Inner, 0.25),
            ]),
            ("Peeking", &[
                (Smile, 0.3), (Nod, 0.38), (GazeY, 0.4), (Inner, 0.4), (Brow, 0.2), (Blush, 0.7),
                (Round, 0.2),
            ]),
        ],
        Cue::Jealous => &[
            ("Side glance", &[
                (Smile, -0.25), (Lids, -0.35), (Squint, 0.4), (Brow, -0.4), (Inner, -0.35),
                (Press, 0.55), (GazeX, 0.8), (Turn, -0.15),
            ]),
            ("Wounded", &[
                (Smile, -0.5), (Pout, 0.6), (Brow, -0.15), (Inner, 0.45), (Lids, -0.25),
                (GazeY, -0.3), (Nod, 0.15),
            ]),
            ("Bitter", &[
                (Smile, 0.3), (Skew, 0.7), (Squint, 0.4), (Sneer, 0.35), (Brow, -0.35),
                (Lids, -0.2),
            ]),
        ],
        Cue::Disgust => &[
            ("Revolted", &[
                (Sneer, 1.), (Smile, -0.45), (Squint, 0.5), (Brow, -0.45), (Lids, -0.3),
                (Turn, -0.25), (Nod, -0.1), (Open, 0.08),
            ]),
            ("Scornful", &[
                (Smile, -0.6), (Stretch, 0.3), (Sneer, 0.6), (Press, 0.2), (GazeX, 0.35),
                (Skew, 0.35), (Nod, -0.2), (Lids, -0.35), (Brow, 0.15),
            ]),
        ],
        Cue::Ashamed => &[
            ("Head bowed", &[
                (Smile, -0.25), (Inner, 0.55), (Lids, -0.45), (GazeY, -0.8), (Nod, 0.45),
                (Blush, 0.7), (Press, 0.3),
            ]),
            ("Looks aside", &[
                (Smile, -0.35), (Inner, 0.75), (GazeX, 0.6), (GazeY, -0.4), (Turn, 0.3),
                (Blush, 0.5),
            ]),
        ],
        Cue::Proud => &[
            ("Chin up", &[
                (Smile, 0.45), (Lids, -0.3), (Squint, 0.1), (Skew, 0.2), (Nod, -0.32), (Brow, 0.2),
            ]),
            ("Glowing", &[(Smile, 0.85), (Squint, 0.4), (Brow, 0.3), (Nod, -0.18), (Blush, 0.2)]),
        ],
        Cue::Grateful => &[
            ("Warm nod", &[
                (Smile, 0.7), (Inner, 0.6), (Squint, 0.35), (Lids, -0.1), (Nod, 0.22),
                (Blush, 0.2),
            ]),
            ("Moved", &[
                (Smile, 0.35), (Inner, 0.95), (Lids, -0.2), (Press, 0.35), (Pout, 0.2),
                (Blush, 0.25),
            ]),
        ],
        Cue::Relieved => &[
            ("Breathes out", &[
                (Smile, 0.5), (Brow, 0.3), (Inner, 0.35), (Lids, -0.45), (Open, 0.18),
                (Nod, -0.12), (Round, 0.15),
            ]),
            ("Weary", &[(Smile, 0.35), (Lids, -0.6), (Brow, 0.1), (Tilt, 0.2), (Inner, 0.2)]),
            ("Near tears", &[
                (Smile, 0.45), (Inner, 0.85), (Lids, -0.3), (Press, 0.4), (Nod, 0.1), (Blush, 0.3),
            ]),
        ],
        Cue::Think => &[
            ("Looks up", &[
                (GazeX, 0.5), (GazeY, 0.6), (Brow, 0.4), (Inner, 0.1), (Press, 0.3), (Skew, 0.25),
                (Tilt, 0.08),
            ]),
            ("Knit brows", &[
                (GazeX, 0.35), (GazeY, -0.3), (Brow, -0.5), (Inner, -0.5), (Press, 0.5),
                (Round, 0.25), (Squint, 0.3), (Nod, 0.08),
            ]),
            ("Drifting", &[
                (GazeX, 0.45), (GazeY, 0.1), (Lids, -0.25), (Smile, -0.05), (Skew, 0.35),
                (Tilt, 0.2),
            ]),
        ],
        Cue::Doubt => &[
            ("One brow up", &[
                (Skew, 0.85), (Smile, -0.2), (Lids, -0.2), (Squint, 0.35), (Press, 0.3),
                (Tilt, 0.15),
            ]),
            ("Narrowed", &[
                (Brow, -0.45), (Inner, -0.3), (Lids, -0.45), (Squint, 0.65), (GazeX, 0.25),
                (Nod, 0.12), (Press, 0.2),
            ]),
        ],
        Cue::Confused => &[
            ("Puzzled", &[
                (Inner, 0.6), (Brow, 0.35), (Skew, 0.7), (Open, 0.15), (Tilt, 0.3), (GazeY, 0.1),
            ]),
            ("Frowning", &[
                (Brow, -0.3), (Inner, 0.35), (Squint, 0.4), (Press, 0.3), (Skew, 0.4),
                (Turn, 0.12), (Sneer, 0.15),
            ]),
        ],
        Cue::Curious => &[
            ("Wide-eyed", &[
                (Brow, 0.75), (Lids, 0.5), (Open, 0.14), (Smile, 0.2), (Tilt, 0.2), (Nod, 0.12),
            ]),
            ("One brow up", &[(Brow, 0.4), (Skew, 0.6), (Squint, 0.2), (Smile, 0.15), (Tilt, 0.1)]),
        ],
        Cue::Pleading => &[
            ("Begging", &[
                (Inner, 1.), (Brow, 0.35), (Lids, 0.3), (Smile, -0.2), (Open, 0.08), (Tilt, 0.2),
                (Nod, 0.2), (GazeY, 0.2),
            ]),
            ("Hopeful", &[(Inner, 0.85), (Smile, 0.35), (Lids, 0.25), (Pout, 0.35), (Brow, 0.2)]),
        ],
        Cue::Tired => &[
            ("Drowsy", &[
                (Lids, -0.8), (Brow, 0.15), (Inner, 0.25), (Smile, -0.15), (Open, 0.12),
                (Nod, 0.22), (Tilt, 0.15),
            ]),
            ("Heavy eyes", &[
                (Lids, -0.65), (Squint, 0.2), (Smile, -0.2), (GazeY, -0.35), (Brow, -0.15),
            ]),
            ("Worn out", &[
                (Lids, -0.55), (Inner, 0.6), (Smile, -0.35), (Pout, 0.3), (Tilt, 0.2), (Nod, 0.08),
            ]),
        ],
        Cue::Cold => &[
            ("Distant", &[
                (Smile, -0.2), (Lids, -0.35), (Brow, -0.15), (Press, 0.35), (GazeX, 0.3),
                (Nod, -0.15),
            ]),
            ("Blank", &[(Lids, -0.2), (Squint, 0.2), (Press, 0.25), (Turn, 0.15), (Smile, -0.05)]),
            ("Disdainful", &[
                (Lids, -0.5), (Brow, 0.3), (Press, 0.3), (Smile, -0.25), (Skew, 0.25),
                (Nod, -0.24),
            ]),
        ],
        Cue::Determined => &[
            ("Stern", &[
                (Brow, -0.45), (Inner, -0.5), (Press, 0.7), (Lids, 0.1), (Smile, -0.1),
                (Nod, 0.15),
            ]),
            ("Steady", &[
                (Brow, -0.2), (Inner, -0.15), (Lids, 0.3), (Press, 0.45), (Smile, 0.2),
                (Nod, -0.1),
            ]),
        ],
        // Pain is known by the same signs in everybody: brows drawn down,
        // cheeks up and lids tight, the upper lip raised, the eyes shut.
        Cue::Pain => &[
            ("Wincing", &[
                (Squint, 0.9), (Lids, -0.3), (Brow, -0.5), (Inner, 0.15), (Sneer, 0.5),
                (Skew, 0.55), (Stretch, 0.3), (Smile, -0.15), (Turn, 0.18), (Tilt, 0.1),
            ]),
            ("Clenched teeth", &[
                (Squint, 0.75), (Lids, -0.25), (Brow, -0.65), (Inner, 0.2), (Stretch, 0.75),
                (Sneer, 0.6), (Open, 0.14), (Smile, -0.2), (Nod, 0.12),
            ]),
            ("Groaning", &[
                (Squint, 0.65), (Lids, -0.65), (Brow, -0.35), (Inner, 0.6), (Open, 0.38),
                (Sneer, 0.35), (Stretch, 0.2), (Smile, -0.4), (Nod, -0.16),
            ]),
            ("Swallowed", &[
                (Press, 0.9), (Squint, 0.6), (Lids, -0.4), (Brow, -0.45), (Inner, 0.35),
                (Smile, -0.3), (GazeY, -0.4), (Nod, 0.2),
            ]),
        ],
        Cue::Nod | Cue::Shake | Cue::Cough => &[("Gesture", &[])],
    }
}

/// What may come on top of a face, by the name the studio gives it, at full
/// strength; and the faces it would make into others.
#[rustfmt::skip]
const HABITS: [(&str, Form, &[Cue]); 21] = [
    ("Crooked", &[(Skew, 0.6)], &[]),
    ("Narrow eyes", &[(Squint, 0.6), (Lids, -0.1)], &[Cue::Afraid, Cue::Surprised]),
    ("Wide eyes", &[(Lids, 0.65)], &[
        Cue::Jealous, Cue::Disgust, Cue::Ashamed, Cue::Relieved, Cue::Doubt, Cue::Tired, Cue::Cold,
        Cue::Pain,
    ]),
    ("Heavy lids", &[(Lids, -0.6)], &[Cue::Afraid, Cue::Surprised, Cue::Curious, Cue::Determined]),
    ("High brows", &[(Brow, 0.8)], &[
        Cue::Angry, Cue::Annoyed, Cue::Jealous, Cue::Tired, Cue::Determined, Cue::Pain,
    ]),
    ("Low brows", &[(Brow, -0.7)], &[
        Cue::Calm, Cue::Sad, Cue::Cry, Cue::Afraid, Cue::Worried, Cue::Surprised, Cue::Love,
        Cue::Shy, Cue::Ashamed, Cue::Proud, Cue::Grateful, Cue::Relieved, Cue::Curious,
        Cue::Pleading,
    ]),
    ("Soft brows", &[(Inner, 0.65)], &[
        Cue::Smirk, Cue::Angry, Cue::Annoyed, Cue::Disgust, Cue::Proud, Cue::Doubt, Cue::Cold,
        Cue::Determined,
    ]),
    ("Knit brows", &[(Inner, -0.6)], &[
        Cue::Calm, Cue::Smile, Cue::Laugh, Cue::Sad, Cue::Cry, Cue::Afraid, Cue::Worried,
        Cue::Surprised, Cue::Love, Cue::Shy, Cue::Ashamed, Cue::Proud, Cue::Grateful,
        Cue::Relieved, Cue::Curious, Cue::Pleading, Cue::Tired, Cue::Pain,
    ]),
    ("Parted lips", &[(Open, 0.22), (Sneer, 0.1)], &[Cue::Cold]),
    ("Tight lips", &[(Press, 0.8)], &[Cue::Laugh, Cue::Surprised, Cue::Relieved]),
    ("Pout", &[(Pout, 0.8)], &[
        Cue::Calm, Cue::Laugh, Cue::Smirk, Cue::Surprised, Cue::Curious, Cue::Cold,
        Cue::Determined, Cue::Pain,
    ]),
    ("Small mouth", &[(Round, 0.55)], &[Cue::Laugh, Cue::Angry, Cue::Disgust, Cue::Determined]),
    ("Wide mouth", &[(Round, -0.7), (Stretch, 0.3)], &[
        Cue::Love, Cue::Shy, Cue::Jealous, Cue::Ashamed, Cue::Grateful, Cue::Cold,
    ]),
    ("Wrinkled nose", &[(Sneer, 0.65)], &[
        Cue::Calm, Cue::Afraid, Cue::Worried, Cue::Surprised, Cue::Love, Cue::Ashamed,
        Cue::Grateful, Cue::Relieved, Cue::Curious, Cue::Pleading, Cue::Tired,
    ]),
    ("Tilted head", &[(Tilt, 0.4)], &[Cue::Determined]),
    ("Chin down", &[(Nod, 0.35), (GazeY, 0.2)], &[Cue::Proud]),
    ("Chin up", &[(Nod, -0.3), (GazeY, -0.2)], &[Cue::Shy, Cue::Ashamed, Cue::Pleading]),
    ("Looks aside", &[(GazeX, 0.6), (Turn, 0.1)], &[
        Cue::Smile, Cue::Laugh, Cue::Smirk, Cue::Angry, Cue::Surprised, Cue::Love, Cue::Proud,
        Cue::Grateful, Cue::Think, Cue::Curious, Cue::Pleading, Cue::Determined,
    ]),
    ("Looks down", &[(GazeY, -0.55), (Lids, -0.1)], &[
        Cue::Smile, Cue::Smirk, Cue::Angry, Cue::Surprised, Cue::Proud, Cue::Grateful, Cue::Think,
        Cue::Curious, Cue::Cold, Cue::Determined,
    ]),
    ("Flushed", &[(Blush, 0.7)], &[
        Cue::Calm, Cue::Afraid, Cue::Think, Cue::Doubt, Cue::Confused, Cue::Tired, Cue::Cold,
        Cue::Determined, Cue::Pain,
    ]),
    ("Turned away", &[(Turn, 0.45), (GazeX, -0.45)], &[Cue::Grateful, Cue::Think, Cue::Pleading]),
];

/// How a face moves while it is held.
#[derive(Default)]
struct Motion {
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
        // It lasts as long as the breath does.
        Cue::Laugh => Motion {
            settle: Some((1.2, Cue::Smile, 0.8)),
            ..Motion::default()
        },
        Cue::Cry => Motion {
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
        // It comes in waves. The next one is the body's to tell (`stab`).
        Cue::Pain => Motion {
            tremor: 0.3,
            settle: Some((1.5, Cue::Pain, 0.62)),
            ..Motion::default()
        },
        _ => Motion::default(),
    }
}

pub(super) fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A uniform draw in `[0, 1)` keyed by a seed and two parts.
pub(super) fn unit(seed: u64, a: u64, b: u64) -> f32 {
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
    /// The seed of their face, for what is theirs in every expression.
    pub seed: u64,
    /// How quick their mind is, 0 to 1: a slow mind knits its brows over a
    /// thought, a quick one lifts them.
    pub quick: f32,
    /// The seed of each of their expressions.
    pub seeds: Set,
}

impl Persona {
    /// Their own way with `cue`.
    pub(super) fn way(self, cue: Cue) -> Way {
        let at = FACES.iter().position(|c| *c == cue);
        Way::new(cue, at.map_or(0, |i| self.seeds[i]))
    }

    /// The same person with another seed for `cue`.
    fn with(mut self, cue: Cue, seed: u32) -> Self {
        if let Some(i) = FACES.iter().position(|c| *c == cue) {
            self.seeds[i] = seed;
        }
        self
    }
}

/// A person's way with one face. All of it is drawn from the seed they have
/// for that face, so the seed alone tells the expression.
#[derive(Clone, Copy)]
pub(super) struct Way {
    seed: u32,
    pub(super) stream: u64,
}

impl Way {
    fn new(cue: Cue, seed: u32) -> Self {
        Self {
            seed,
            stream: mix(hash_str(cue.key()) ^ u64::from(seed)),
        }
    }

    /// A trait of it, in `[0, 1)`.
    pub(super) fn unit(self, part: u64) -> f32 {
        unit(self.stream, part, 0)
    }

    fn signed(self, part: u64) -> f32 {
        self.unit(part) * 2. - 1.
    }

    /// The side a lopsided look falls to.
    fn side(self) -> f32 {
        if self.seed & 1 == 0 { 1. } else { -1. }
    }

    /// The way the head leans.
    fn lean(self) -> f32 {
        if self.seed & 2 == 0 { 1. } else { -1. }
    }

    /// How easily it flushes, 0.4 to 1.5.
    fn flush(self) -> f32 {
        0.4 + 1.1 * self.unit(1)
    }

    /// How much it trembles when moved.
    fn shaky(self) -> f32 {
        0.5 + self.unit(2)
    }
}

fn get(shape: &Shape, c: C) -> f32 {
    shape[c as usize]
}

fn add(shape: &mut Shape, form: Form, amount: f32) {
    for &(c, v) in form {
        shape[c as usize] += v * amount;
    }
}

fn expression(s: &Shape) -> Expression {
    let c = |v: f32| v.clamp(-1., 1.);
    let u = |v: f32| v.clamp(0., 1.);
    // Brows drawn down any harder would fold the skin between them.
    let down = -(get(s, Brow) + get(s, Inner));
    let most = 1.35 - 0.5 * get(s, Skew).abs();
    let ease = if down > most { most / down } else { 1. };
    Expression {
        smile: c(get(s, Smile)),
        open: u(get(s, Open)),
        round: c(get(s, Round)),
        brow: c(ease * get(s, Brow)),
        inner: c(ease * get(s, Inner)),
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
        // It is the body that weeps.
        ..Expression::default()
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The kind a seed makes the most of.
pub(super) fn lead(who: Persona, cue: Cue) -> usize {
    let draw = who.way(cue).unit(50);
    if cue == Cue::Think {
        // Quick minds look up as it comes to them; slow ones knit their brows.
        return usize::from(draw >= 0.15 + 0.55 * who.quick) + usize::from(draw >= 0.85);
    }
    let count = forms(cue).len();
    (draw * count as f32) as usize % count
}

/// Whether the habit suits a face that is `s` so far. It may not work against
/// what the face is made of, nor add much to what is there already, nor ask
/// the lips or the eyes for two things at once.
fn suits(habit: usize, cue: Cue, s: &Shape) -> bool {
    let (_, form, unlike) = HABITS[habit];
    let adds = |c: C| form.iter().any(|f| f.0 as usize == c as usize && f.1 > 0.);
    let has = |c: C| get(s, c);
    !unlike.contains(&cue)
        && form.iter().all(|&(c, v)| {
            let now = has(c);
            let full = if matches!(c, Nod | Turn | Tilt) {
                0.25
            } else {
                0.7
            };
            now.abs() < full && (now * v >= 0. || now.abs() < 0.2)
        })
        && !(adds(Open) && has(Press) > 0.3)
        && !(adds(Press) && (has(Open) > 0.1 || has(Round) > 0.2))
        && !(adds(Pout) && has(Round) > 0.2)
        && !(adds(Round) && (has(Press).max(has(Pout)) > 0.4 || has(Smile) < -0.5))
        && !(adds(Squint) && has(Lids) > 0.3)
}

/// What a seed makes of a face.
#[derive(Clone, Copy, Debug)]
struct Make {
    /// Two of its kinds, by their place in [`forms`], and the share of each:
    /// one well above the other, so no face is the average of them all.
    kinds: [(usize, f32); 2],
    /// Two habits, by their place in [`HABITS`], and how strong each is.
    habits: [(usize, f32); 2],
}

impl Make {
    fn new(who: Persona, cue: Cue) -> Self {
        let way = who.way(cue);
        let count = forms(cue).len();
        let lead = lead(who, cue);
        let other = lead + 1 + (way.unit(51) * (count - 1) as f32) as usize;
        let part = 0.05 + 0.4 * way.unit(52).powf(1.5);
        let mut make = Self {
            kinds: [(lead, 1. - part), (other % count, part)],
            habits: [(0, 0.); 2],
        };
        // Faces that show little have small habits.
        let most = match cue {
            Cue::Calm => 0.5,
            Cue::Cold => 0.75,
            _ => 1.,
        };
        for (i, least) in [0.6, 0.4].into_iter().enumerate() {
            let so_far = make.shape(cue, way.flush());
            let fit = || {
                (0..HABITS.len())
                    .filter(|&h| (i == 0 || h != make.habits[0].0) && suits(h, cue, &so_far))
            };
            let pick = way.unit(20 + i as u64) * fit().count() as f32;
            let strength = least + (1. - 0.1 * i as f32 - least) * way.unit(30 + i as u64);
            if let Some(h) = fit().nth(pick as usize) {
                make.habits[i] = (h, most * strength);
            }
        }
        make
    }

    /// What it adds up to at full strength.
    fn shape(&self, cue: Cue, flush: f32) -> Shape {
        let mut s = [0.; CHANNELS];
        for (k, share) in self.kinds {
            add(&mut s, forms(cue)[k].1, share);
        }
        s[Blush as usize] *= flush;
        for (h, strength) in self.habits {
            add(&mut s, HABITS[h].1, strength);
        }
        s
    }
}

/// What this person's `cue` is made of, by name: two kinds with the share of
/// each, then two habits with the strength of each.
pub(crate) fn blend(who: Persona, cue: Cue) -> [(&'static str, f32); 4] {
    let Make {
        kinds: [a, b],
        habits: [c, d],
    } = Make::new(who, cue);
    let kind = |(k, share): (usize, f32)| (forms(cue)[k].0, share);
    let habit = |(h, strength): (usize, f32)| (HABITS[h].0, strength);
    [kind(a), kind(b), habit(c), habit(d)]
}

/// This person's still face for `cue` at full strength, in its `variant`-th
/// showing: what their seed makes of it, their own slant on every control,
/// and a little more for this time.
fn shape(who: Persona, cue: Cue, variant: u64) -> Shape {
    let way = who.way(cue);
    let vary = mix(variant ^ way.stream);
    let mut make = Make::new(who, cue);
    if variant != 0 {
        // More of the lesser kind this time, up to half, and the habits
        // stronger or less.
        let more = (0.3 * unit(vary, 1, 0)).min(make.kinds[0].1 - 0.5);
        make.kinds[0].1 -= more;
        make.kinds[1].1 += more;
        for (i, habit) in make.habits.iter_mut().enumerate() {
            habit.1 *= 0.65 + 0.5 * unit(vary, 4, i as u64);
        }
    }
    let mut s = make.shape(cue, way.flush());
    for c in 0..CHANNELS {
        let active = 0.3 + 0.7 * (s[c].abs() * 2.).min(1.);
        s[c] += SPREAD[c] * active * way.signed(100 + c as u64);
        if variant != 0 {
            s[c] += 0.35 * SPREAD[c] * active * signed(vary, 2, c as u64);
        }
    }
    // Lopsided looks fall to the person's own side, now and then the other.
    let side = way.side()
        * if variant != 0 && unit(vary, 3, 0) < 0.1 {
            -1.
        } else {
            1.
        };
    for c in [Skew, GazeX, Turn] {
        s[c as usize] *= side;
    }
    s[Tilt as usize] *= way.lean();
    let amp = 0.88 + 0.24 * way.unit(60);
    for v in &mut s {
        *v *= amp;
    }
    s
}

/// Another seed for this person's `cue`, drawn from `entropy`: of a few, the
/// one whose face is least like the face they have, so it is seen to change.
pub(crate) fn another(who: Persona, cue: Cue, entropy: u64) -> u32 {
    let now = shape(who, cue, 0);
    let apart = |seed: u32| -> f32 {
        shape(who.with(cue, seed), cue, 0)
            .iter()
            .zip(&now)
            .map(|(a, b)| (a - b).powi(2))
            .sum()
    };
    let draws = (0..4).map(|i| (unit(entropy, 1, i) * SEEDS as f32) as u32 % SEEDS);
    draws
        .max_by(|a, b| apart(*a).total_cmp(&apart(*b)))
        .unwrap_or_default()
}

/// Seconds after which a face that has quieted, such as a laugh, is worth
/// showing from its start again. Faces that stay as they are need not be.
pub(crate) fn replay(cue: Cue) -> Option<f32> {
    match cue {
        // Nobody is cut off in the middle of a laugh.
        Cue::Laugh => Some(8.),
        _ => motion(cue).settle.map(|(after, ..)| 2. * after + 2.6),
    }
}

/// How this person weeps, `t` seconds after it began: silently, sobbing or
/// choking on it, as their seed has it.
pub(super) fn weeping(who: Persona, strength: f32, t: f32) -> Beat {
    let open = [0.15, 0.85, 0.55][lead(who, Cue::Cry)];
    Sob::new(who.way(Cue::Cry).stream, strength.min(1.), open).at(t)
}

/// The laughter or the sobs of a face that nobody's body goes along with.
fn alone(who: Persona, cue: Cue, strength: f32, variant: u64, t: f32) -> Option<Beat> {
    let own = who.way(cue).stream;
    let seed = if variant == 0 {
        own
    } else {
        mix(own ^ variant)
    };
    match cue {
        Cue::Laugh => Gesture::Chuckle.laugh(own, seed, strength).map(|l| l.at(t)),
        Cue::Cry => Some(weeping(who, strength, t)),
        _ => None,
    }
}

/// This person's face for `cue` at `strength`, in its `variant`-th showing
/// (0 for their plainest), `t` seconds after it began, or still when `t` is
/// `None`. While `silent`, no words are being said, so laughter and sobs move
/// the jaw. They are the breath of the whole body, `breath`: the mouth opens
/// on the same pushes that shake the shoulders. Without one the face laughs
/// and weeps by itself.
pub(crate) fn face(
    who: Persona,
    cue: Cue,
    strength: f32,
    variant: u64,
    (t, breath): (Option<f32>, Option<Beat>),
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
    let way = who.way(cue);
    let Some(t) = t else {
        return detail(expression(&s), way, cue, strength, 0.);
    };
    let breathes = matches!(cue, Cue::Laugh | Cue::Cry);
    let beat = breath
        .filter(|_| breathes)
        .or_else(|| alone(who, cue, strength.min(1.), variant, t));
    // How much of the outburst there still is.
    let mut going = 1.;
    if let Some((after, quieter, amount)) = m.settle {
        let hold = after * (1. + way.unit(70));
        going = match &beat {
            Some(b) => smooth((b.hold - 0.02) / 0.30),
            None if t > hold => (-(t - hold) / 0.9).exp(),
            None => 1.,
        };
        if going < 1. {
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
                *v = q + (*v - q) * going;
            }
        }
    }
    if let Some(b) = &beat {
        let depth = (0.14 + 0.5 * get(&s, Open).max(0.)) * going * strength.min(1.);
        let push = b.push.clamp(0., 1.).powf(0.8);
        if silent {
            // Open on every push, and wide for the breath between.
            s[Open as usize] += depth * push + 0.20 * b.gasp * going * strength.min(1.);
            s[Squint as usize] += 0.08 * push * going;
        }
        s[Brow as usize] += 0.10 * b.gasp * going;
        s[Pout as usize] += 0.06 * b.shiver * strength.min(1.);
        if breath.is_none() {
            s[Nod as usize] += 0.05 * push * going;
        }
    }
    if m.tremor > 0. {
        let phase = way.unit(90) * TAU;
        let a = 0.6 * (TAU * 8.3 * t + phase).sin() + 0.4 * (TAU * 12.7 * t + 2. * phase).sin();
        let b = (TAU * 9.1 * t + 3. * phase).sin();
        let k = m.tremor * way.shaky() * strength.min(1.);
        s[Smile as usize] += 0.07 * k * a;
        s[Pout as usize] += 0.05 * k * a.abs();
        s[Inner as usize] += 0.06 * k * b;
        s[Lids as usize] += 0.04 * k * a;
    }
    if let Some((amount, away)) = m.avert {
        let period = 2.2 + 2. * way.unit(91);
        let phase = way.unit(92) * TAU;
        let look = smooth(0.5 + 1.6 * (TAU * t / period + phase).sin());
        let away = Vec2::new(away.x * way.side(), away.y);
        s[GazeX as usize] += away.x * amount * look * strength.min(1.);
        s[GazeY as usize] += away.y * amount * look * strength.min(1.);
    }
    if m.dart > 0. {
        let rate = 1.4 + 1.6 * way.unit(93);
        let k = (t * rate).floor() as u64;
        s[GazeX as usize] += 0.35 * m.dart * signed(way.stream, 94, k) * strength.min(1.);
        s[GazeY as usize] += 0.2 * m.dart * signed(way.stream, 95, k) * strength.min(1.);
    }
    if m.wander {
        // The eyes drift around where this person's thoughts always go, and
        // come back to the listener now and then.
        let drift = (t * (0.7 + 0.4 * way.unit(96))).sin();
        let period = 2.6 + 1.6 * way.unit(97);
        let back = smooth(1. - 6. * ((t / period).fract() - 0.5).abs()) * 0.8;
        s[GazeX as usize] = (get(&s, GazeX) + 0.18 * drift * strength) * (1. - back);
        s[GazeY as usize] = (get(&s, GazeY) + 0.08 * (t * 1.3).sin() * strength) * (1. - back);
        s[Brow as usize] += 0.05 * (t * 0.5).sin() * strength;
    }
    // A short change of tension runs across the face before it settles.
    // Drive it from the age of the performance, never from a frame count.
    let age = t * (0.85 + 0.35 * way.unit(116));
    let attack = smooth(age / 0.14) * (1. - smooth((age - 0.19) / 0.46));
    let base = expression(&s);
    let active = detail(base, way, cue, strength, attack);
    // The base shape already follows the fade above. Crossfade only the
    // muscle accents, so a laugh settles into this person's own smile.
    if let Some((_, quieter, amount)) = m.settle.filter(|_| going < 1.) {
        let rest = detail(base, who.way(quieter), quieter, strength * amount, 0.);
        rest.lerp(active, going)
    } else {
        active
    }
}

/// Secondary muscle controls. Each side has its own brow tail, separate
/// from the one-sided mouth draw. Keep the jaw available for articulation.
fn detail(mut e: Expression, way: Way, cue: Cue, strength: f32, attack: f32) -> Expression {
    use Cue::*;
    let k = strength.min(1.) * (0.74 + 0.26 * way.unit(117));
    let bias = way.side() * (0.65 + 0.35 * way.unit(118));
    let lift = |both: f32, one: f32| (Vec2::splat(both) + Vec2::new(-bias, bias) * one) * k;
    e.dimple = (0.78 * e.smile.max(0.) + 0.22 * e.squint) * (0.8 + 0.2 * way.unit(119));
    e.chin = 0.65 * e.pout + 0.23 * e.press;
    match cue {
        Smile | Laugh | Love | Grateful | Relieved => {
            e.arch = lift(0.12 + 0.24 * attack, 0.16);
            e.dimple += 0.22 * k;
            e.squint += 0.13 * e.smile.max(0.) * k;
        }
        Smirk | Proud | Doubt | Curious | Think | Confused => {
            e.arch = lift(0.06, 0.54 + 0.28 * attack);
            e.knit = if matches!(cue, Doubt | Confused | Think) {
                0.42 * k
            } else {
                0.
            };
        }
        Angry | Jealous | Annoyed | Determined | Disgust => {
            e.arch = lift(0.16, 0.14);
            e.knit = (0.74 + 0.26 * attack) * k;
            e.flare = (0.54 + 0.38 * attack) * k;
            e.head.x += 0.13 * k;
        }
        Cry | Sad | Ashamed | Pleading | Worried | Pain => {
            e.arch = lift(-0.47, 0.12);
            e.knit = 0.63 * k;
            e.chin += (0.44 + 0.20 * attack) * k;
            e.flare = (0.18 + 0.40 * attack) * k;
        }
        Afraid | Surprised => {
            e.arch = lift(0.47 + 0.32 * attack, 0.12);
            e.flare = (0.31 + 0.48 * attack) * k;
            e.lids += 0.22 * attack * k;
            e.head.x -= 0.22 * attack * k;
        }
        Cold | Tired | Shy => {
            e.arch = lift(-0.22, 0.12);
            e.chin += 0.25 * k;
        }
        Calm | Nod | Shake | Cough => {}
    }
    e.chin = e.chin.min(1.);
    e.dimple = e.dimple.min(1.);
    e.squint = e.squint.min(1.);
    e.lids = e.lids.min(1.);
    e.head.x = e.head.x.clamp(-1., 1.);
    e
}

/// A stab of pain, 0 to 1, over whatever face somebody wears: for a moment it
/// goes over into the one they have for pain.
pub(super) fn stab(who: Persona, e: &mut Expression, k: f32) {
    if k < 0.02 {
        return;
    }
    let hurt = face(who, Cue::Pain, 1., 0, (None, None), false);
    let gaze = e.gaze;
    *e = e.lerp(hurt, 0.8 * k.min(1.));
    // The one who holds something back still looks where they looked.
    e.gaze = gaze.lerp(hurt.gaze, 0.4 * k.min(1.));
}

/// What a cough does to the face: the eyes are squeezed shut on every push,
/// the mouth is thrown open by it, and between them the breath is held.
pub(super) fn cough(e: &mut Expression, beat: &Beat, strength: f32) {
    let k = (0.55 + 0.45 * strength).min(1.);
    let push = beat.push.clamp(0., 1.);
    let held = (beat.hold * k).clamp(0., 1.);
    let to = |v: &mut f32, goal: f32, t: f32| *v += (goal - *v) * t.clamp(0., 1.);
    to(&mut e.lids, -1., 0.95 * push.max(0.55 * held) * k);
    to(&mut e.squint, 0.85, push.max(0.5 * held));
    to(&mut e.brow, -0.4, 0.8 * push.max(0.5 * held));
    to(&mut e.inner, 0.35, 0.5 * held);
    to(&mut e.smile, -0.2, held);
    to(&mut e.press, 0.45, 0.6 * held * (1. - push));
    e.press *= 1. - push;
    e.pout *= 1. - push;
    e.open = e.open.max(0.42 * push * k).max(0.30 * beat.gasp * k);
    to(&mut e.round, 0.3, 0.7 * push);
    e.brow += 0.18 * beat.gasp * k;
}

/// How somebody goes from one face into another. It belongs to the two faces
/// together: both of their seeds decide it, so the way somebody's laughter
/// turns into tears is as much their own as the laughter and the tears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Passing {
    /// Seconds the change takes.
    pub seconds: f32,
    /// Seconds into it that they blink, if they do.
    pub blink: Option<f32>,
    /// How far the brows and eyes are ahead of the mouth, as a share of the
    /// whole. Below nothing the mouth is first.
    ahead: f32,
    /// Where the eyes go on the way, as people look off to take a thing in.
    off: Vec2,
}

/// The longest a change of face takes, in seconds.
pub(super) const LONGEST_PASSING: f32 = 1.8;

/// The way this person goes from the face `from` into the face `to`.
pub(super) fn passing(who: Persona, from: Cue, to: Cue) -> Passing {
    let (a, b) = (who.way(from), who.way(to));
    let both = mix(a.stream ^ b.stream.rotate_left(21));
    let draw = |part: u64| unit(both, part, 0);
    // How fast a feeling takes hold of a face, and how slowly the one before
    // lets go of it.
    let (sudden, grips) = (
        match to {
            Cue::Surprised | Cue::Afraid | Cue::Pain => 0.13,
            Cue::Laugh | Cue::Angry | Cue::Disgust => 0.27,
            Cue::Annoyed | Cue::Curious | Cue::Confused | Cue::Doubt => 0.36,
            Cue::Cry | Cue::Sad | Cue::Ashamed => 0.72,
            Cue::Calm | Cue::Cold | Cue::Tired => 0.62,
            _ => 0.44,
        },
        match from {
            Cue::Cry | Cue::Laugh => 0.30,
            Cue::Sad | Cue::Angry | Cue::Afraid | Cue::Love | Cue::Pain => 0.16,
            _ => 0.,
        },
    );
    let startled = matches!(to, Cue::Surprised | Cue::Afraid | Cue::Pain);
    let own = 0.65 + 0.7 * unit(who.seed, 900, 3);
    let seconds = (sudden + if startled { 0. } else { grips }) * own * (0.8 + 0.4 * draw(1));
    // A smile begins at the mouth, grief and anger at the brows.
    let ahead = match to {
        Cue::Smile | Cue::Laugh | Cue::Smirk | Cue::Disgust | Cue::Love => -0.28 * draw(2),
        Cue::Cry | Cue::Sad => 0.12 + 0.30 * draw(2),
        Cue::Surprised => 0.10 * draw(2),
        _ => 0.05 + 0.25 * draw(2),
    };
    let blinks = if startled { 0.85 } else { 0.62 };
    // Off to the side they look to when they think, and down when it hurts.
    let far = match to {
        Cue::Sad | Cue::Cry | Cue::Ashamed | Cue::Shy | Cue::Worried => Vec2::new(0.35, -0.55),
        Cue::Cold | Cue::Annoyed | Cue::Jealous | Cue::Tired => Vec2::new(0.55, -0.12),
        Cue::Confused | Cue::Doubt | Cue::Relieved => Vec2::new(0.40, 0.25),
        _ => Vec2::ZERO,
    };
    let side = if draw(5) < 0.7 { b.side() } else { -b.side() };
    let off = if draw(4) < 0.65 {
        0.5 + 0.5 * draw(6)
    } else {
        0.
    };
    Passing {
        seconds: seconds.min(LONGEST_PASSING),
        blink: (draw(3) < blinks).then(|| if startled { 0. } else { 0.10 * draw(7) + 0.02 }),
        ahead,
        off: far * Vec2::new(side * off, off),
    }
}

impl Passing {
    /// The face `t` seconds into the change.
    pub fn at(&self, from: Expression, to: Expression, t: f32) -> Expression {
        if t >= self.seconds {
            return to;
        }
        let x = t / self.seconds;
        let part = |late: f32| smooth((x - late.max(0.)) / (1. - late.abs()));
        let mut e = from.pass(to, part(-self.ahead), part(self.ahead), part(0.15));
        // Out quickly, and slowly back to whom they talk with.
        e.gaze += self.off * smooth(4. * x) * smooth(2.5 * (1. - x));
        e.gaze = e.gaze.clamp(Vec2::NEG_ONE, Vec2::ONE);
        e
    }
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
    use super::super::seeds::natural;
    use super::*;

    fn within(e: Expression) -> bool {
        let signed = [
            e.smile, e.round, e.brow, e.inner, e.lids, e.skew, e.gaze.x, e.gaze.y, e.head.x,
            e.head.y, e.head.z, e.arch.x, e.arch.y,
        ];
        let unit = [
            e.open, e.squint, e.sneer, e.press, e.pout, e.stretch, e.blush, e.knit, e.flare,
            e.chin, e.dimple,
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

    /// Someone as they were born, with this face seed.
    fn born(seed: u64, quick: f32) -> Persona {
        Persona {
            seed,
            quick,
            seeds: FACES.map(|cue| natural(seed, cue)),
        }
    }

    fn person(k: u64) -> Persona {
        born(mix(k.wrapping_add(0xC17A)), 0.5)
    }

    #[test]
    fn the_way_from_one_face_to_another_belongs_to_both() {
        let mut quick = [0., 0.];
        let mut blinks = 0;
        for k in 0..60 {
            let who = person(k);
            for from in FACES {
                for to in FACES.into_iter().filter(|to| *to != from) {
                    let p = passing(who, from, to);
                    assert_eq!(p, passing(who, from, to));
                    assert!((0.06..=LONGEST_PASSING).contains(&p.seconds), "{p:?}");
                    assert!(p.blink.is_none_or(|t| t < p.seconds + 0.1), "{p:?}");
                    blinks += usize::from(p.blink.is_some());
                }
            }
            // Fright takes the face at once, grief takes its time.
            quick[0] += passing(who, Cue::Smile, Cue::Surprised).seconds;
            quick[1] += passing(who, Cue::Smile, Cue::Cry).seconds;
            // Another seed for either face, and they go another way.
            let own = passing(who, Cue::Angry, Cue::Cry);
            assert_ne!(own, passing(who.with(Cue::Cry, 77), Cue::Angry, Cue::Cry));
            assert_ne!(own, passing(who.with(Cue::Angry, 77), Cue::Angry, Cue::Cry));
            assert_eq!(own, passing(who.with(Cue::Smile, 77), Cue::Angry, Cue::Cry));
            // It begins with the one face, ends with the other, and nothing
            // jumps in between.
            let still = |cue| face(who, cue, 1., 0, (None, None), true);
            let (a, b) = (still(Cue::Angry), still(Cue::Cry));
            assert_eq!(own.at(a, b, 0.), a);
            assert_eq!(own.at(a, b, own.seconds), b);
            let steps = 40;
            let mut last = a;
            for i in 1..=steps {
                let e = own.at(a, b, own.seconds * i as f32 / steps as f32);
                assert!(within(e), "{e:?}");
                assert!(distance(e, last) < 0.30, "{}", distance(e, last));
                last = e;
            }
        }
        assert!(quick[1] > 3. * quick[0], "{quick:?}");
        let all = 60 * FACES.len() * (FACES.len() - 1);
        let share = blinks as f32 / all as f32;
        assert!((0.55..0.72).contains(&share), "{share}");
    }

    #[test]
    fn every_face_has_a_few_kinds_and_only_the_head_moves_for_a_nod() {
        for cue in Cue::ALL {
            let forms = forms(cue);
            assert_eq!(forms.len() == 1, cue.gesture(), "{cue:?}");
            assert_eq!(forms.iter().all(|k| k.1.is_empty()), cue.gesture());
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
                                let e = face(who, cue, strength, variant, (t, None), silent);
                                assert!(within(e), "{cue:?} {k} {e:?}");
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(
            face(person(1), Cue::Smile, 0., 0, (None, None), false),
            Expression::default()
        );
    }

    #[test]
    fn each_person_smiles_their_own_smile_and_laughs_their_own_laugh() {
        let a = person(1);
        // The same person, cue and showing give the same face every time.
        assert_eq!(
            face(a, Cue::Smile, 1., 3, (None, None), false),
            face(a, Cue::Smile, 1., 3, (None, None), false)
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
                .map(|k| face(person(k), cue, 1., 0, (None, None), false))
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
                let theirs = face(who, cue, 1., 0, (None, None), false);
                own += distance(theirs, face(who, cue, 1., 1 + k, (None, None), false));
                other += distance(
                    theirs,
                    face(person(k + 500), cue, 1., 0, (None, None), false),
                );
            }
            assert!(own < other * 0.75, "{cue:?}: {own} vs {other}");
        }
        // A person's smile and their laugh are drawn apart: knowing one does
        // not give the other.
        let skews: Vec<(f32, f32)> = (0..80)
            .map(|k| {
                let who = person(k);
                (
                    face(who, Cue::Smile, 1., 0, (None, None), false).brow,
                    face(who, Cue::Laugh, 1., 0, (None, None), false).brow,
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
    fn the_seed_alone_tells_the_expression_and_another_is_seen_to_differ() {
        let still = |who, cue| face(who, cue, 1., 0, (None, None), false);
        for cue in FACES {
            let (a, b) = (person(1).with(cue, 482_913), person(2).with(cue, 482_913));
            for t in [None, Some(0.4), Some(3.1)] {
                if motion(cue).settle.is_some() && t == Some(3.1) {
                    continue; // by then it has quieted into another of their faces
                }
                assert_eq!(
                    face(a, cue, 1., 0, (t, None), true),
                    face(b, cue, 1., 0, (t, None), true),
                    "{cue:?}"
                );
            }
            // No other face of theirs changes with it.
            for other in FACES.into_iter().filter(|c| *c != cue) {
                assert_eq!(still(a, other), still(person(1), other));
            }
            // Seeds next to each other are as unlike as any two.
            assert_ne!(still(a, cue), still(a.with(cue, 482_914), cue));
        }
        let (mut any, mut drawn) = (0., 0.);
        for k in 0..60 {
            for cue in FACES {
                let who = person(k);
                let seed = another(who, cue, k);
                assert!(seed < SEEDS && seed != who.seeds[cue as usize]);
                drawn += distance(still(who, cue), still(who.with(cue, seed), cue));
                any += distance(still(who, cue), still(person(k + 300), cue));
            }
        }
        assert!(drawn > any * 1.2, "{drawn} vs {any}");
    }

    #[test]
    fn a_seed_takes_two_kinds_of_a_face_and_two_habits() {
        for k in 0..40 {
            for cue in FACES {
                let [a, b, c, d] = blend(person(k), cue);
                assert!(a.0 != b.0 && c.0 != d.0, "{cue:?} {k}");
                assert!((a.1 + b.1 - 1.).abs() < 1e-5 && a.1 > 0.54);
                assert!(c.1 > 0.2 && c.1 <= 1. && d.1 > 0.1 && d.1 <= 1.);
            }
        }
        // Every kind of smile leads now and then, and every habit that suits
        // one is somebody's.
        let made: Vec<_> = (0..600)
            .map(|seed| blend(person(1).with(Cue::Smile, seed), Cue::Smile))
            .collect();
        for (kind, _) in forms(Cue::Smile) {
            assert!(made.iter().filter(|m| m[0].0 == *kind).count() > 90);
        }
        for (habit, _, unlike) in HABITS {
            let seen = made.iter().any(|m| m[2].0 == habit || m[3].0 == habit);
            assert_eq!(seen, !unlike.contains(&Cue::Smile), "{habit}");
        }
    }

    #[test]
    fn no_seed_makes_another_feeling_of_a_face() {
        let reads = |cue: Cue, e: &Expression| match cue {
            Cue::Smile => e.smile > 0.2,
            Cue::Laugh => e.smile > 0.5 && e.squint > 0.2,
            Cue::Smirk => e.smile > 0.1 && e.skew.abs() > 0.25,
            Cue::Sad => e.smile < 0. && e.inner > 0.2,
            Cue::Cry => e.smile < -0.2 && e.inner > 0.5,
            Cue::Angry => e.smile < 0. && e.brow < -0.2 && e.inner < -0.2,
            Cue::Annoyed => e.smile < 0. && e.inner < 0.,
            Cue::Afraid => e.lids > 0.05 && e.inner > 0.2,
            Cue::Worried => e.smile < 0. && e.inner > 0.35,
            Cue::Surprised => e.brow > 0.45 && e.lids > 0.3,
            Cue::Love => e.smile > 0. && e.inner > 0. && e.blush > 0.,
            Cue::Shy => e.smile > 0.05 && e.blush > 0.1,
            Cue::Jealous => e.lids < 0.,
            Cue::Disgust => e.sneer > 0.3 && e.smile < -0.15,
            Cue::Ashamed => e.smile < 0. && e.inner > 0.2 && e.gaze.y < -0.15,
            Cue::Proud => e.smile > 0.2 && e.head.x < 0.,
            Cue::Grateful => e.smile > 0.1 && e.inner > 0.25,
            Cue::Relieved => e.smile > 0.1 && e.lids < -0.15,
            Cue::Confused => e.inner > 0.1 && e.skew.abs() > 0.15,
            Cue::Doubt => e.squint > 0.1 && e.lids < 0.,
            Cue::Curious => e.brow > 0.1,
            Cue::Pleading => e.inner > 0.45 && e.lids > 0.,
            Cue::Tired => e.lids < -0.35,
            Cue::Cold => e.smile < 0.1 && e.press > 0.05,
            Cue::Determined => e.brow < 0. && e.press > 0.2,
            Cue::Calm => e.smile.abs() < 0.4 && e.inner.abs() < 0.5,
            Cue::Pain => e.squint > 0.3 && e.lids < 0. && e.brow < 0. && e.smile < 0.1,
            Cue::Think | Cue::Nod | Cue::Shake | Cue::Cough => true,
        };
        for cue in FACES {
            for k in 0..500_u64 {
                let seed = (mix(k) % u64::from(SEEDS)) as u32;
                for variant in [0, k + 1] {
                    let e = face(
                        person(1).with(cue, seed),
                        cue,
                        1.,
                        variant,
                        (None, None),
                        false,
                    );
                    assert!(reads(cue, &e), "{cue:?} {seed} {variant}: {e:?}");
                }
            }
        }
    }

    #[test]
    fn two_seeds_are_told_apart_at_a_glance() {
        // The control that differs the most between the faces of two seeds.
        let most = |a: Expression, b: Expression| {
            [
                a.smile - b.smile,
                a.open - b.open,
                a.brow - b.brow,
                a.inner - b.inner,
                a.lids - b.lids,
                a.squint - b.squint,
                a.skew - b.skew,
                a.press - b.press,
                a.pout - b.pout,
                a.head.z - b.head.z,
            ]
            .into_iter()
            .fold(0_f32, |m, d| m.max(d.abs()))
        };
        for cue in FACES.into_iter().filter(|c| *c != Cue::Calm) {
            let of = |seed| face(person(1).with(cue, seed), cue, 1., 0, (None, None), false);
            let clear = (0..300).filter(|s| most(of(2 * s), of(2 * s + 1)) > 0.3);
            let clear = clear.count();
            assert!(clear > 240, "{cue:?}: {clear} of 300");
        }
    }

    #[test]
    fn laughter_and_sobs_move_the_jaw_only_between_words() {
        let who = person(7);
        let opens: Vec<f32> = (0..40)
            .map(|i| face(who, Cue::Laugh, 1., 0, (Some(i as f32 * 0.025), None), true).open)
            .collect();
        let (lo, hi) = opens
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(hi - lo > 0.1, "a laugh pulses the jaw: {lo}..{hi}");
        let speaking: Vec<f32> = (0..40)
            .map(|i| {
                face(
                    who,
                    Cue::Laugh,
                    1.,
                    0,
                    (Some(i as f32 * 0.025), None),
                    false,
                )
                .open
            })
            .collect();
        assert!(speaking.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-4));
        // A laugh quiets to a smile, and the jaw comes to rest with it.
        for t in [14., 14.1, 14.2] {
            let late = face(who, Cue::Laugh, 1., 0, (Some(t), None), true);
            let smile = face(who, Cue::Smile, 0.8, 0, (None, None), false);
            assert!(distance(late, smile) < 0.01, "{late:?}");
        }
    }

    #[test]
    fn the_shy_look_away_and_back_and_a_thinker_s_eyes_wander() {
        let who = person(3);
        let gazes: Vec<f32> = (0..120)
            .map(|i| {
                face(who, Cue::Shy, 1., 0, (Some(i as f32 * 0.05), None), false)
                    .gaze
                    .y
            })
            .collect();
        let (lo, hi) = gazes
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(hi - lo > 0.25, "{lo}..{hi}");
        let thinking: Vec<Vec2> = (0..120)
            .map(|i| face(who, Cue::Think, 1., 0, (Some(i as f32 * 0.05), None), true).gaze)
            .collect();
        assert!(thinking.iter().any(|g| g.length() > 0.25));
        assert!(
            thinking.iter().any(|g| g.length() < 0.15),
            "they look back now and then"
        );
        // A slow mind frowns over a thought; a quick one lifts its brows.
        let brow = |quick| {
            (0..20)
                .map(|k| {
                    let who = born(mix(k), quick);
                    face(who, Cue::Think, 1., 0, (None, None), true).brow
                })
                .sum::<f32>()
        };
        assert!(brow(0.) < brow(1.));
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
            face(who, Cue::Nod, 1., 0, (Some(0.2), None), true),
            Expression::default()
        );
    }
}
