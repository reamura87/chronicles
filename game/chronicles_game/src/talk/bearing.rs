//! What a feeling does with the whole person.
//!
//! A face is only the part of a feeling that is seen from close by. The seed
//! that gives a person their way of laughing or of being ashamed (`style`)
//! also decides what their body does with it: one holds their belly, another
//! hides the laugh behind a hand; one looks at the ground, another squats
//! down and covers their face. That one thing is theirs for the feeling, and
//! only now and then they do something else that suits it.
//!
//! A feeling that comes out of another one is a thing of its own. What they
//! do then goes on from what the hands were doing, and both seeds decide it:
//! whoever has just clapped a hand over their mouth hides the rest of the
//! face too when the tears come.
//!
//! Nobody is dropped out of one gesture into the next. What has begun comes
//! to an end first, as long as it would with people, unless a fright or a
//! flash of anger breaks in, and between two gestures there is a rest. While
//! nothing else moves them, the hands go with the words.
//!
//! Presentation only: the simulation knows nothing of it and nothing of it is
//! saved.
use super::style::{Persona, lead, mix, unit, weeping};
use bevy::prelude::{Quat, Vec3};
use chronicles_mind::dialogue::perform::Cue;
pub(super) use chronicles_motion::act::Act as Gesture;
pub(super) use chronicles_motion::person::Doing;
use chronicles_motion::{
    breath::{Air, Beat},
    person::Mood,
};

use Gesture::*;

/// How a feeling sits, at its full strength, in somebody who does nothing
/// about it: bowed, tense, lively, toward the other, closed; breaths a
/// minute and how deep; shivering.
#[rustfmt::skip]
fn stance(cue: Cue) -> Mood {
    let (droop, tense, vigour, toward, closed, rate, depth, shiver) = match cue {
        Cue::Calm | Cue::Nod | Cue::Shake | Cue::Cough => return Mood::default(),
        Cue::Smile => (-0.25, 0., 1.08, 0.25, 0., 15., 1.05, 0.),
        Cue::Laugh => (-0.10, 0., 1.25, 0.15, 0., 18., 1.3, 0.),
        Cue::Smirk => (-0.55, 0., 1.05, 0.30, 0., 14., 1.15, 0.),
        Cue::Sad => (0.80, 0., 0.65, -0.10, 0.35, 12.5, 1.15, 0.),
        Cue::Cry => (0.90, 0.20, 0.60, 0., 0.55, 17., 1.2, 0.35),
        Cue::Angry => (-0.20, 0.90, 1.25, 0.60, 0., 24., 1.7, 0.),
        Cue::Annoyed => (0., 0.45, 1.05, -0.05, 0.10, 16., 1.25, 0.),
        Cue::Afraid => (0.12, 0.80, 1.15, -0.85, 0.70, 28., 0.75, 0.80),
        Cue::Worried => (0.20, 0.42, 0.95, 0., 0.45, 18., 0.9, 0.10),
        Cue::Surprised => (-0.20, 0.35, 1.15, -0.30, 0., 18., 1.2, 0.),
        Cue::Love => (-0.05, 0., 0.90, 0.50, 0.12, 14., 1.3, 0.),
        Cue::Shy => (0.30, 0.25, 0.95, -0.12, 0.75, 18., 0.95, 0.),
        Cue::Jealous => (0.12, 0.45, 1., -0.20, 0.40, 16., 1.1, 0.),
        Cue::Disgust => (0., 0.35, 1., -0.75, 0.15, 14., 0.8, 0.),
        Cue::Ashamed => (0.90, 0.10, 0.75, -0.25, 0.60, 13., 0.8, 0.),
        Cue::Proud => (-0.90, 0., 1.10, 0.05, 0., 14., 1.4, 0.),
        Cue::Grateful => (0.05, 0., 0.95, 0.40, 0.10, 14., 1.2, 0.),
        Cue::Relieved => (0.20, 0., 0.85, 0., 0., 12., 1.7, 0.),
        Cue::Think => (0.24, 0., 0.85, 0., 0.05, 13., 0.95, 0.),
        Cue::Doubt => (0., 0.10, 0.95, -0.25, 0.10, 14., 1., 0.),
        Cue::Confused => (0.05, 0.08, 0.95, 0.10, 0.05, 15., 1., 0.),
        Cue::Curious => (-0.12, 0., 1.10, 0.65, 0., 15., 1., 0.),
        Cue::Pleading => (0.28, 0.25, 1., 0.55, 0.20, 18., 1.1, 0.10),
        Cue::Tired => (0.75, 0., 0.60, 0., 0.05, 11.5, 1.35, 0.),
        Cue::Cold => (-0.20, 0.18, 0.90, -0.35, 0.15, 13., 0.95, 0.),
        Cue::Determined => (-0.45, 0.35, 1.15, 0.25, 0., 15., 1.35, 0.),
        Cue::Pain => (0.42, 0.55, 0.80, -0.15, 0.45, 21., 0.75, 0.15),
    };
    Mood { droop, tense, vigour, toward, closed, air: Air { rate, depth }, shiver }
}

/// How `cue` sits in this person.
pub(super) fn mood(who: Persona, cue: Cue, strength: f32) -> Mood {
    let own = 0.80 + 0.40 * who.way(cue).unit(210);
    Mood::default().lerp(&stance(cue), (strength * own).clamp(0., 1.15))
}

/// A gesture, how well it goes with each kind of the face (in the order of
/// `style::forms`), and the least strength that brings it out.
type Row = (Gesture, [f32; 4], f32);

/// What people do with each feeling.
#[rustfmt::skip]
fn rows(cue: Cue) -> &'static [Row] {
    match cue {
        // Warm, beaming, polite, lopsided.
        Cue::Smile => &[
            (ClaspHands, [0.3, 1.0, 0.2, 0.1], 0.65), (HandOnHeart, [0.7, 0.3, 0.2, 0.0], 0.70),
            (Bow, [0.1, 0.0, 0.9, 0.0], 0.55), (TuckHair, [0.5, 0.2, 0.4, 0.5], 0.45),
            (HandsOnHips, [0.1, 0.3, 0.0, 0.7], 0.55), (LeanIn, [0.4, 0.4, 0.1, 0.3], 0.60),
        ],
        // Chuckle, roaring, giggle, helpless.
        Cue::Laugh => &[
            (Chuckle, [1.0, 0.2, 0.3, 0.1], 0.0), (CoverMouth, [0.3, 0.05, 1.0, 0.25], 0.25),
            (HoldBelly, [0.15, 1.0, 0.05, 0.6], 0.55), (DoubleOver, [0.0, 0.35, 0.1, 1.0], 0.65),
        ],
        // Sly, haughty, amused.
        Cue::Smirk => &[
            (LeanClose, [1.3, 0.9, 0.8, 0.], 0.55), (ThumbToChest, [0.25, 0.9, 0.3, 0.], 0.45),
            (ChinUp, [0.25, 1.0, 0.3, 0.], 0.35), (FoldArms, [0.5, 0.5, 0.6, 0.], 0.30),
            (Shrug, [0.3, 0.1, 0.5, 0.], 0.30), (LetDownHair, [0.6, 0.7, 0.2, 0.], 0.45),
            (TwirlHair, [0.6, 0.2, 0.4, 0.], 0.30),
        ],
        // Downcast, pouting, held back, hollow.
        Cue::Sad => &[
            (Slump, [1.0, 0.3, 0.3, 1.0], 0.35), (HugSelf, [0.5, 0.3, 1.0, 0.6], 0.40),
            (HangHead, [0.6, 0.2, 0.3, 0.5], 0.35), (WringHands, [0.2, 0.2, 0.6, 0.1], 0.35),
            (FoldArms, [0.0, 0.8, 0.2, 0.0], 0.35), (TurnAway, [0.1, 0.5, 0.4, 0.1], 0.55),
            (WipeTears, [0.4, 0.2, 0.6, 0.3], 0.75), (HandToChest, [0.2, 0.1, 0.4, 0.2], 0.45),
        ],
        // Silent, sobbing, choked.
        Cue::Cry => &[
            (WipeTears, [1.0, 0.25, 0.6, 0.], 0.0), (HideFace, [0.8, 1.2, 0.8, 0.], 0.35),
            (HideEyes, [0.5, 0.5, 1.0, 0.], 0.25), (CrouchCrying, [0.15, 0.7, 0.2, 0.], 0.75),
            (HugSelf, [0.4, 0.1, 0.3, 0.], 0.0),
        ],
        // Glaring, snarling, cold, seething.
        Cue::Angry => &[
            (AlmostSlap, [0.5, 1.0, 0.15, 0.9], 0.88), (Fists, [0.8, 0.9, 0.3, 1.0], 0.50),
            (Point, [0.7, 0.9, 0.3, 0.4], 0.45), (HandsOnHips, [0.5, 0.2, 0.5, 0.3], 0.30),
            (FoldArms, [0.3, 0.0, 1.0, 0.3], 0.25), (TurnAway, [0.1, 0.1, 0.6, 0.3], 0.40),
        ],
        // Frowning, eye roll, sulking.
        Cue::Annoyed => &[
            (FoldArms, [0.8, 0.6, 1.0, 0.], 0.30), (HandsOnHips, [0.7, 0.8, 0.2, 0.], 0.30),
            (TapFoot, [0.6, 0.9, 0.3, 0.], 0.40), (TurnAway, [0.1, 0.3, 1.0, 0.], 0.50),
            (Shrug, [0.1, 0.4, 0.1, 0.], 0.30),
        ],
        // Terrified, tense, frozen, shrinking.
        Cue::Afraid => &[
            (BackAway, [1.0, 0.5, 0.1, 0.5], 0.50), (Shrink, [0.6, 0.4, 0.2, 1.0], 0.45),
            (Freeze, [0.2, 0.5, 1.0, 0.2], 0.40), (HugSelf, [0.0, 0.5, 0.2, 0.6], 0.25),
            (WringHands, [0.0, 0.6, 0.1, 0.3], 0.20),
        ],
        // Uneasy, tight lips.
        Cue::Worried => &[
            (WringHands, [1.0, 0.7, 0., 0.], 0.30), (HugSelf, [0.4, 0.7, 0., 0.], 0.35),
            (RubNeck, [0.5, 0.2, 0., 0.], 0.30), (HandToChest, [0.5, 0.3, 0., 0.], 0.45),
            (HandToChin, [0.2, 0.4, 0., 0.], 0.30), (TwirlHair, [0.4, 0.2, 0., 0.], 0.25),
        ],
        // Shocked, taken aback, delighted.
        Cue::Surprised => &[
            (Start, [1.0, 0.9, 0.5, 0.], 0.30), (ClaspHands, [0.0, 0.0, 1.0, 0.], 0.50),
            (BackAway, [0.15, 0.4, 0.0, 0.], 0.70),
        ],
        // Tender, radiant, longing.
        Cue::Love => &[
            (HandToChest, [1.0, 0.4, 0.9, 0.], 0.35), (ClaspHands, [0.4, 1.0, 0.4, 0.], 0.45),
            (HoldCheeks, [0.2, 0.6, 0.2, 0.], 0.60), (TuckHair, [0.5, 0.3, 0.5, 0.], 0.30),
            (LeanIn, [0.4, 0.3, 0.6, 0.], 0.45), (Fidget, [0.2, 0.3, 0.4, 0.], 0.35),
            (TwirlHair, [0.6, 0.5, 0.9, 0.], 0.30), (LetDownHair, [0.2, 0.4, 0.3, 0.], 0.55),
        ],
        // Looks away, bashful, peeking.
        Cue::Shy => &[
            (RubNeck, [1.0, 0.3, 0.2, 0.], 0.30), (Fidget, [0.9, 0.6, 0.4, 0.], 0.25),
            (HoldCheeks, [0.2, 1.0, 0.5, 0.], 0.45), (PeekThroughHands, [0.1, 0.4, 1.0, 0.], 0.50),
            (TuckHair, [0.7, 0.4, 0.3, 0.], 0.25), (CrouchShy, [0.5, 0.9, 1.0, 0.], 0.70),
            (TwirlHair, [0.9, 1.1, 0.6, 0.], 0.25),
        ],
        // Side glance, wounded, bitter.
        Cue::Jealous => &[
            (FoldArms, [1.0, 0.3, 1.0, 0.], 0.30), (TurnAway, [0.7, 0.7, 0.6, 0.], 0.45),
            (HugSelf, [0.1, 1.0, 0.1, 0.], 0.35), (Slump, [0.0, 0.5, 0.0, 0.], 0.45),
            (HandsOnHips, [0.3, 0.0, 0.6, 0.], 0.40), (TapFoot, [0.4, 0.0, 0.4, 0.], 0.40),
        ],
        // Revolted, scornful.
        Cue::Disgust => &[
            (WardOff, [1.0, 0.4, 0., 0.], 0.35), (TurnAway, [0.4, 0.7, 0., 0.], 0.45),
            (FoldArms, [0.0, 0.8, 0., 0.], 0.30), (HandsOnHips, [0.0, 0.3, 0., 0.], 0.30),
        ],
        // Head bowed, looks aside.
        Cue::Ashamed => &[
            (HangHead, [1.0, 0.4, 0., 0.], 0.30), (RubNeck, [0.3, 1.0, 0., 0.], 0.25),
            (Fidget, [0.3, 0.5, 0., 0.], 0.25), (HideEyes, [0.5, 0.3, 0., 0.], 0.75),
            (HugSelf, [0.3, 0.4, 0., 0.], 0.40),
        ],
        // Chin up, glowing.
        Cue::Proud => &[
            (ChinUp, [1.0, 0.4, 0., 0.], 0.30), (ThumbToChest, [0.7, 0.9, 0., 0.], 0.45),
            (LeanClose, [0.6, 0.5, 0., 0.], 0.75), (FoldArms, [0.4, 0.2, 0., 0.], 0.30),
        ],
        // Warm nod, moved.
        Cue::Grateful => &[
            (HandOnHeart, [0.7, 1.0, 0., 0.], 0.35), (Bow, [1.0, 0.4, 0., 0.], 0.40),
            (ClaspHands, [0.3, 0.6, 0., 0.], 0.45), (WipeTears, [0.0, 0.4, 0., 0.], 0.80),
        ],
        // Breathes out, weary, near tears.
        Cue::Relieved => &[
            (LetGo, [1.0, 0.6, 0.5, 0.], 0.25), (HandToChest, [0.3, 0.2, 1.0, 0.], 0.40),
            (RubEyes, [0.0, 0.8, 0.3, 0.], 0.40), (Stretch, [0.1, 0.4, 0.0, 0.], 0.50),
            (LetDownHair, [0.7, 0.8, 0.0, 0.], 0.40),
        ],
        // Looks up, knit brows, drifting.
        Cue::Think => &[
            (HandToChin, [0.7, 1.0, 0.4, 0.], 0.30), (ScratchHead, [0.4, 0.5, 0.2, 0.], 0.40),
            (FoldArms, [0.5, 0.5, 0.2, 0.], 0.30), (RubNeck, [0.2, 0.3, 0.3, 0.], 0.40),
            (TwirlHair, [0.3, 0.2, 1.0, 0.], 0.25),
        ],
        // One brow up, narrowed.
        Cue::Doubt => &[
            (FoldArms, [0.8, 1.0, 0., 0.], 0.35), (HandToChin, [0.8, 0.6, 0., 0.], 0.35),
            (Shrug, [0.5, 0.2, 0., 0.], 0.30), (HandsOnHips, [0.4, 0.5, 0., 0.], 0.40),
        ],
        // Puzzled, frowning.
        Cue::Confused => &[
            (ScratchHead, [1.0, 0.6, 0., 0.], 0.30), (Shrug, [0.9, 0.4, 0., 0.], 0.25),
            (HandToChin, [0.3, 0.8, 0., 0.], 0.35), (LeanIn, [0.3, 0.3, 0., 0.], 0.40),
        ],
        // Wide-eyed, one brow up.
        Cue::Curious => &[
            (LeanIn, [1.0, 0.8, 0., 0.], 0.40), (HandToChin, [0.2, 0.7, 0., 0.], 0.40),
            (ClaspHands, [0.3, 0.0, 0., 0.], 0.60),
        ],
        // Begging, hopeful.
        Cue::Pleading => &[
            (PleadPalms, [1.0, 0.6, 0., 0.], 0.40), (ClaspHands, [0.4, 0.9, 0., 0.], 0.35),
            (HandToChest, [0.2, 0.3, 0., 0.], 0.40),
        ],
        // Drowsy, heavy eyes, worn out.
        Cue::Tired => &[
            (RubEyes, [0.9, 1.0, 0.3, 0.], 0.30), (Stretch, [0.6, 0.4, 0.3, 0.], 0.40),
            (Slump, [0.3, 0.4, 1.0, 0.], 0.35), (RubNeck, [0.2, 0.4, 0.6, 0.], 0.30),
            (LetDownHair, [0.6, 0.5, 0.6, 0.], 0.35),
        ],
        // Distant, blank, disdainful.
        Cue::Cold => &[
            (FoldArms, [1.0, 0.5, 0.7, 0.], 0.35), (TurnAway, [0.6, 0.3, 0.5, 0.], 0.50),
            (HandsOnHips, [0.0, 0.0, 0.6, 0.], 0.40),
        ],
        // Stern, steady.
        Cue::Determined => &[
            (FistUp, [0.9, 0.8, 0., 0.], 0.40), (HandsOnHips, [0.6, 0.5, 0., 0.], 0.35),
            (HandOnHeart, [0.1, 0.4, 0., 0.], 0.50), (FoldArms, [0.4, 0.3, 0., 0.], 0.35),
            (TieHair, [0.9, 0.8, 0., 0.], 0.35),
        ],
        // Wincing, clenched teeth, groaning, swallowed.
        Cue::Pain => &[
            (Wince, [1.0, 0.7, 0.35, 0.9], 0.0), (HoldWound, [0.5, 0.7, 1.0, 0.7], 0.30),
            (Buckle, [0.1, 0.3, 0.8, 0.2], 0.75), (Fists, [0.1, 0.6, 0.0, 0.3], 0.50),
            (HangHead, [0.1, 0.1, 0.3, 0.6], 0.40), (HugSelf, [0.1, 0.1, 0.4, 0.4], 0.35),
        ],
        Cue::Calm | Cue::Nod | Cue::Shake | Cue::Cough => &[],
    }
}

/// How often a showing of `cue` comes with a gesture, when it is as strong
/// as it gets.
fn often(cue: Cue) -> f32 {
    match cue {
        Cue::Laugh | Cue::Cry | Cue::Surprised | Cue::Pain => 1.,
        Cue::Angry | Cue::Afraid | Cue::Shy => 0.95,
        Cue::Disgust | Cue::Ashamed | Cue::Pleading => 0.90,
        Cue::Smirk | Cue::Proud | Cue::Grateful | Cue::Relieved | Cue::Sad => 0.85,
        Cue::Annoyed | Cue::Jealous | Cue::Confused | Cue::Love => 0.75,
        Cue::Worried | Cue::Tired | Cue::Determined | Cue::Cold => 0.70,
        Cue::Think | Cue::Doubt | Cue::Curious => 0.60,
        Cue::Smile => 0.35,
        Cue::Calm | Cue::Nod | Cue::Shake | Cue::Cough => 0.,
    }
}

/// Some of it is more a man's way of doing things here, some more a woman's.
/// It is a leaning and no rule: a seed can still go against it.
fn leaning(act: Gesture, broad: bool) -> f32 {
    match act {
        TuckHair | HoldCheeks | CrouchShy | ClaspHands | PeekThroughHands if broad => 0.40,
        TwirlHair | LetDownHair if broad => 0.30,
        CoverMouth | Fidget | HugSelf if broad => 0.70,
        RubNeck | ThumbToChest | Fists | ScratchHead if !broad => 0.60,
        _ => 1.,
    }
}

/// Whether it is a way of weeping.
pub(super) fn tearful(act: Gesture) -> bool {
    matches!(act, WipeTears | HideFace | HideEyes | CrouchCrying)
}

/// Things that need somebody close in front.
fn faces_someone(act: Gesture) -> bool {
    matches!(
        act,
        AlmostSlap
            | LeanClose
            | LeanIn
            | Point
            | PleadPalms
            | Bow
            | WardOff
            | BackAway
            | Start
            | PeekThroughHands
            | ThumbToChest
            | CrouchShy
    )
}

/// How near somebody comes to do it, in metres from one middle to the other.
fn nearness(act: Gesture) -> Option<f32> {
    match act {
        AlmostSlap => Some(0.92),
        LeanClose => Some(0.86),
        _ => None,
    }
}

/// How near they like to stand to somebody they talk with, in metres.
pub(super) fn distance(who: Persona, cue: Cue, strength: f32) -> f32 {
    let own = 1.16 + 0.16 * unit(who.seed, 960, 0);
    let by = match cue {
        Cue::Love | Cue::Pleading => -0.20,
        Cue::Angry | Cue::Grateful => -0.14,
        Cue::Smirk | Cue::Curious => -0.10,
        Cue::Shy | Cue::Ashamed | Cue::Jealous => 0.12,
        Cue::Disgust | Cue::Cold => 0.28,
        Cue::Afraid => 0.45,
        Cue::Pain => 0.08,
        _ => 0.,
    };
    own + by * strength.min(1.)
}

/// The least seconds something goes on once it has begun, even when the
/// feeling has passed. Nobody stops in the middle of a laugh, or gets up in
/// the moment they have squatted down.
fn least(d: &Doing) -> f32 {
    match d.act {
        Chuckle | CoverMouth | HoldBelly | DoubleOver => d
            .act
            .laugh(d.own, d.seed, d.strength)
            .map_or(2., |l| l.ends() + 0.6),
        CrouchCrying | CrouchShy => 60.,
        // Whom the legs have failed gets up first, and terror takes its time.
        Buckle | Cower | Rock | Dizzy | Tend => 60.,
        HoldWound => 3.,
        HideFace | HideEyes => 4.5,
        AlmostSlap | LeanClose | Bow | LetGo | Stretch | Start => 60.,
        // Nobody leaves their hair half tied.
        TieHair | LetDownHair => 60.,
        TwirlHair => 3.2,
        Tell => 0.,
        _ => 1.6,
    }
}

/// What can be done with somebody's hair as it is worn now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Hairdo {
    /// It hangs before an ear and can be put behind it.
    pub side: bool,
    /// A strand of it is long enough to go round a finger.
    pub strand: bool,
    /// Whether it is tied up; none if it always stays as it is.
    pub tied: Option<bool>,
}

/// A face as it is worn now, for the body to go with.
#[derive(Clone, Copy, Debug)]
pub(super) struct Showing {
    pub cue: Cue,
    pub strength: f32,
    /// Which showing of it, as for the face; 0 is the plainest.
    pub variant: u64,
    /// Words are being said.
    pub talking: bool,
    /// On their way somewhere: only what goes on in walking begins before
    /// they stand.
    pub walking: bool,
    /// Metres to the person they are with, if there is one.
    pub apart: Option<f32>,
    /// The ground before them is good to step up on.
    pub clear: bool,
    /// How long they rest between two things: 1 in the middle of a talk, more
    /// for somebody by themselves.
    pub leisure: f32,
    /// How cold and wet it is where they stand.
    pub chill: f32,
    /// How much they are in pain, out of strength, and beside themselves
    /// with what has been done to them.
    pub suffers: [f32; 3],
    /// How hard it is for them to get down and up again.
    pub stiff: f32,
    pub hair: Hairdo,
    /// Something has just been said that moves them.
    pub stirred: bool,
    /// The feeling this one came out of just now, and what they did with it.
    pub after: Option<(Cue, Gesture)>,
    /// In the studio: always what is most theirs, and always in the same way.
    pub fixed: bool,
    /// Their hands are with somebody else.
    pub taken: bool,
    /// Keep incidental hand movements clear of a face being filmed.
    pub clear_face: bool,
}

impl Showing {
    pub fn plain(cue: Cue, strength: f32, variant: u64) -> Self {
        Self {
            cue,
            strength,
            variant,
            talking: false,
            walking: false,
            apart: None,
            clear: true,
            leisure: 1.,
            chill: 0.,
            suffers: [0.; 3],
            stiff: 0.,
            hair: Hairdo::default(),
            stirred: false,
            after: None,
            fixed: false,
            taken: false,
            clear_face: false,
        }
    }
}

/// How well `next` goes on from where `last` has left the hands and the body.
fn follows(last: Gesture, next: Gesture) -> f32 {
    #[derive(PartialEq)]
    enum At {
        Face,
        Heart,
        Folded,
        Out,
        Low,
        Loose,
    }
    let at = |act| match act {
        CoverMouth | HideFace | HideEyes | WipeTears | HoldCheeks | PeekThroughHands | RubEyes => {
            At::Face
        }
        HandToChest | HandOnHeart | ClaspHands | PleadPalms | WringHands | Fidget => At::Heart,
        TwirlHair => At::Heart,
        FoldArms | HugSelf | RubArms => At::Folded,
        AlmostSlap | Point | Fists | FistUp | WardOff | ThumbToChest => At::Out,
        CrouchCrying | CrouchShy | DoubleOver | Slump | HangHead | Shrink => At::Low,
        Buckle | Cower | Rock | Tend => At::Low,
        Dizzy => At::Face,
        _ => At::Loose,
    };
    match (at(last), at(next)) {
        (At::Loose, _) => 1.,
        (a, b) if a == b => 1.7,
        (At::Heart, At::Face) | (At::Face, At::Heart) => 1.4,
        (At::Low, At::Face) | (At::Face, At::Low) => 1.5,
        (At::Out, At::Face) | (At::Out, At::Folded) => 1.2,
        _ => 0.8,
    }
}

/// How much is left of the wish to go down on one's heels for something.
fn down(act: Gesture, stiff: f32) -> f32 {
    match act {
        CrouchCrying | CrouchShy | Cower => (1. - stiff).max(0.).powi(2),
        _ => 1.,
    }
}

/// What pain, weakness or shock make somebody do, if it comes to that.
fn suffers(s: &Showing, entropy: u64) -> Option<Gesture> {
    let [pain, weak, shock] = s.suffers;
    let most = pain.max(0.8 * weak).max(shock);
    // In company they hold on to themselves.
    let shows = if s.apart.is_some() { 0.45 } else { 0.9 };
    if most < 0.12 || unit(entropy, 7, 0) > shows * (0.25 + most) {
        return None;
    }
    let bad = |x: f32, from: f32| ((x - from) / (1. - from)).clamp(0., 1.);
    let ways = [
        (Wince, 1.3 * pain),
        (HoldWound, 1.2 * pain),
        (Buckle, 1.6 * bad(pain, 0.55)),
        (Dizzy, 1.2 * bad(weak, 0.2)),
        (Slump, 0.6 * weak),
        (HangHead, 0.4 * weak + 0.2 * shock),
        (RubEyes, 0.25 * weak),
        (Rock, shock),
        (HugSelf, 0.7 * shock),
        (Shrink, 0.5 * shock),
        (Start, 0.6 * shock),
        (Freeze, 0.35 * shock),
        (Cower, 1.3 * bad(shock, 0.45)),
        (CrouchCrying, 1.2 * bad(shock, 0.5)),
    ]
    .map(|(act, k)| (act, k * down(act, s.stiff)));
    let mut left = unit(entropy, 8, 0) * ways.iter().map(|w| w.1).sum::<f32>();
    ways.into_iter().find_map(|(act, k)| {
        left -= k;
        (left <= 0. && k > 0.).then_some(act)
    })
}

/// What this person does with a feeling: most often what is theirs, and `turn`
/// after turn something else that suits it.
pub(super) fn choose(
    who: Persona,
    broad: bool,
    s: &Showing,
    turn: u32,
    last: Option<Gesture>,
) -> Option<Gesture> {
    let way = who.way(s.cue);
    let entropy = mix(s.variant ^ way.stream).wrapping_add(u64::from(turn).wrapping_mul(0x9e37));
    if !s.fixed {
        // Whoever stands in the rain is cold before they are anything else.
        if unit(entropy, 5, 0) < 0.75 * s.chill {
            return Some(if unit(entropy, 6, 0) < 0.6 {
                RubArms
            } else {
                HugSelf
            });
        }
        if let Some(act) = suffers(s, entropy) {
            return Some(act);
        }
        // Nobody holds still under a strong feeling.
        let shows = often(s.cue) * (0.35 + 0.65 * s.strength.min(1.));
        let strong = if s.stirred { 0.45 } else { 0.8 };
        let bursts = turn == 0 && s.strength > strong && often(s.cue) > 0.7;
        if !bursts && unit(entropy, 1, 0) > shows {
            return None;
        }
        // An outburst is over when it is over, but for a chuckle after it.
        match s.cue {
            Cue::Surprised if turn > 0 => return None,
            Cue::Laugh if turn > 0 => {
                return (turn == 1 && unit(entropy, 4, 0) < 0.4).then_some(Chuckle);
            }
            _ => {}
        }
    }
    let kind = lead(who, s.cue);
    // The two feelings together have a way of their own.
    let link = s
        .after
        .filter(|_| !s.fixed)
        .map(|(from, act)| (mix(who.way(from).stream ^ way.stream.rotate_left(21)), act));
    let able = |act| match act {
        // Decide when choosing the gesture. A cut or change of speaker
        // must never cancel a gesture the body has already begun.
        HandToChin | ScratchHead | RubNeck | RubEyes | HoldCheeks | CoverMouth if s.clear_face => {
            false
        }
        TuckHair => s.hair.side,
        TwirlHair => s.hair.strand,
        // The studio shows it whichever way it is worn.
        TieHair => s.hair.tied.is_some_and(|tied| !tied || s.fixed),
        LetDownHair => s.hair.tied.is_some_and(|tied| tied || s.fixed),
        _ => true,
    };
    // On their way they only do what the legs need not stop for.
    let able = |act: Gesture| able(act) && (!s.walking || s.fixed || act.strolls());
    let weigh = |(i, &(act, fit, from)): (usize, &Row)| {
        if s.strength < from || (faces_someone(act) && s.apart.is_none()) || !able(act) {
            return None;
        }
        // Theirs is what their seed makes the most of.
        let own = way.unit(220 + i as u64);
        let mut weight = fit[kind] * leaning(act, broad) * (0.15 + 1.7 * own * own);
        weight *= down(act, s.stiff);
        if let Some((both, last)) = link {
            weight *= follows(last, act) * (0.6 + 0.8 * unit(both, 250, i as u64));
        }
        if act.covers_mouth() && s.talking {
            // Words want the mouth; tears and giggles do not care.
            weight *= if matches!(s.cue, Cue::Cry | Cue::Laugh) {
                0.35
            } else {
                0.05
            };
        }
        if last == Some(act) && !s.fixed {
            weight *= 0.30;
        }
        (weight > 0.).then_some((act, weight))
    };
    let choices = rows(s.cue).iter().enumerate().filter_map(weigh);
    if s.fixed || unit(entropy, 2, 0) < 0.80 {
        let best = choices.max_by(|a, b| a.1.total_cmp(&b.1));
        return best.map(|(act, _)| act);
    }
    let all: f32 = choices.clone().map(|(_, w)| w).sum();
    let mut at = unit(entropy, 3, 0) * all;
    let mut fallback = None;
    for (act, weight) in choices {
        fallback = Some(act);
        at -= weight;
        if at <= 0. {
            break;
        }
    }
    fallback
}

/// What a person is about to do, for the studio to say.
pub(crate) fn habit(
    who: Persona,
    broad: bool,
    (hair, stiff): (Hairdo, f32),
    cue: Cue,
) -> Option<&'static str> {
    choose(who, broad, &studio(cue, hair, stiff), 0, None).map(name)
}

/// Whether somebody would rather have their hair tied up or loose just now,
/// by themselves and with nothing else on their mind: out of the way when
/// the wind takes it, in the rain and for the day's work, and down when the
/// day is done. Some never think of it.
pub(super) fn grooming(who: Persona, hour: f32, gale: f32, rain: f32) -> Option<bool> {
    let own = |n: u64| unit(who.seed, 980 + n, 0);
    if own(0) < 0.15 {
        return None;
    }
    let bears = 0.35 + 0.4 * own(1);
    if gale > bears || rain > bears {
        return Some(true);
    }
    let (rises, rests) = (6. + 2.5 * own(2), 18.5 + 3. * own(3));
    let works = (rises..rests).contains(&hour);
    // For some it is only the wind.
    (own(4) < 0.6).then_some(works)
}

/// A face as the studio shows it, with somebody in front.
pub(super) fn studio(cue: Cue, hair: Hairdo, stiff: f32) -> Showing {
    Showing {
        apart: Some(1.),
        fixed: true,
        hair,
        stiff,
        ..Showing::plain(cue, 1., 0)
    }
}

/// Whether somebody's hair allows this gesture.
pub(super) fn can(act: Gesture, hair: Hairdo) -> bool {
    match act {
        TuckHair => hair.side,
        TwirlHair => hair.strand,
        _ => true,
    }
}

/// The gesture in a few words.
pub(super) fn name(act: Gesture) -> &'static str {
    match act {
        Chuckle => "Chuckles",
        CoverMouth => "Hand over the mouth",
        HoldBelly => "Holds the belly",
        DoubleOver => "Doubles over",
        HideFace => "Face in both hands",
        HideEyes => "Hand over the eyes",
        WipeTears => "Wipes the tears",
        CrouchCrying => "Squats down crying",
        AlmostSlap => "Almost slaps",
        Fists => "Clenches the fists",
        Point => "Points at you",
        HandsOnHips => "Hands on the hips",
        TurnAway => "Turns away",
        CrouchShy => "Squats, hides the face",
        HoldCheeks => "Holds the cheeks",
        PeekThroughHands => "Peeks through fingers",
        RubNeck => "Rubs the neck",
        Fidget => "Fidgets",
        TuckHair => "Tucks the hair back",
        TwirlHair => "Twirls a strand",
        TieHair => "Ties the hair up",
        LetDownHair => "Lets the hair down",
        LeanClose => "Leans into your face",
        ThumbToChest => "Thumb to the chest",
        ChinUp => "Chin up",
        FoldArms => "Folds the arms",
        Slump => "Shoulders sink",
        HugSelf => "Hugs themself",
        WringHands => "Wrings the hands",
        HandToChest => "Hand to the chest",
        BackAway => "Backs away",
        Shrink => "Shrinks",
        Freeze => "Freezes",
        Start => "Starts",
        ClaspHands => "Clasps the hands",
        HandOnHeart => "Hand on the heart",
        Bow => "Bows",
        HandToChin => "Hand to the chin",
        ScratchHead => "Scratches the head",
        Shrug => "Shrugs",
        LeanIn => "Leans in",
        PleadPalms => "Palms together",
        WardOff => "Wards it off",
        HangHead => "Hangs the head",
        LetGo => "Lets out a breath",
        RubEyes => "Rubs the eyes",
        Stretch => "Stretches",
        RubArms => "Rubs the arms",
        FistUp => "Raises a fist",
        TapFoot => "Taps a foot",
        Wince => "Winces",
        HoldWound => "Holds where it hurts",
        Buckle => "The knees give way",
        Dizzy => "Everything goes round",
        Rock => "Rocks to and fro",
        Cower => "Cowers",
        Tend => "Kneels down to help",
        Pet => "Pets an animal",
        ChopTree => "Chops a tree",
        LimbTree => "Clears branches",
        SplitLog => "Splits a log",
        Mine => "Breaks a rock",
        Gather => "Picks something up",
        DragLog => "Drags a log",
        Lift => "Lifts a load",
        Carry => "Carries a load",
        Shoulder => "Carries a sack",
        PutDown => "Puts a load down",
        Browse => "Looks at the wares",
        Tell => "Talks with the hands",
        Guard => "Stands on guard",
        Slash => "Cuts from the right",
        Backslash => "Cuts from the left",
        Thrust => "Thrusts",
        Parry => "Wards off a blade",
        Deflect => "Throws a blade off",
        Rebound => "Is thrown back",
        Reel => "Is struck",
        DrawSword => "Draws a sword",
        Sheathe => "Puts the sword away",
    }
}

/// One person's gestures, one after another.
#[derive(Clone, Debug, Default)]
pub(super) struct Gestures {
    now: Option<Doing>,
    /// The face it came with, and the face they wear.
    from: Option<(Cue, u64)>,
    of: Option<(Cue, u64)>,
    /// How many things this face has moved them to.
    again: u32,
    /// Seconds until something may move them again.
    rest: f32,
    /// Something that waits: for the last thing to end, or for the steps
    /// that bring them close enough.
    next: Option<(Gesture, f32)>,
    turn: u32,
    last: Option<Gesture>,
    /// Seconds since a hand was last raised against somebody.
    since_blow: Option<f32>,
    /// Seconds words have been running, and since they stopped.
    talk: f32,
    hush: f32,
    /// How often they could have talked with their hands.
    words: u64,
    /// Seconds since the last thing began.
    since: f32,
    /// They have laughed themselves out over this face.
    laughed: bool,
    /// Seconds they have been weeping, how much of it shows, and seconds
    /// since the last of it.
    tears: Option<[f32; 3]>,
}

/// What the scene should do about somebody's gestures this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Move {
    pub act: Option<Doing>,
    /// How far from the other person they mean to stand.
    pub apart: Option<f32>,
}

impl Gestures {
    /// As if nothing had moved them before. The numbers go on, so the body
    /// still passes smoothly out of what it was doing.
    pub fn anew(&mut self) {
        *self = Self {
            turn: self.turn,
            ..Self::default()
        };
    }

    /// What they are doing.
    pub fn doing(&self) -> Option<&Doing> {
        self.now.as_ref()
    }

    /// Seconds since they last began something.
    pub fn since(&self) -> f32 {
        self.since
    }

    /// The tears that shake them now, whatever their hands do.
    pub fn weeping(&self, who: Persona) -> Option<Beat> {
        let [age, strength, _] = self.tears.filter(|t| t[2] == 0.)?;
        Some(weeping(who, strength, age))
    }

    /// The breath a face goes along with: its mouth opens on the pushes that
    /// shake the shoulders. None while the body has none for it.
    pub fn breath(&self, who: Persona, cue: Cue) -> Option<Beat> {
        match cue {
            Cue::Cry => self.weeping(who),
            Cue::Laugh => {
                let now = self.now.as_ref().and_then(Doing::laughter);
                now.or_else(|| self.laughed.then(Beat::default))
            }
            _ => None,
        }
    }

    /// Goes on by `dt`. `done` tells whether the thing with a given number
    /// has come to its end.
    pub fn step(
        &mut self,
        who: Persona,
        broad: bool,
        s: &Showing,
        dt: f32,
        done: impl Fn(u32) -> bool,
    ) -> Move {
        self.rest -= dt;
        self.since += dt;
        self.weep(s, dt);
        if let Some(t) = &mut self.since_blow {
            *t += dt;
        }
        (self.talk, self.hush) = if s.talking {
            (self.talk + dt, 0.)
        } else {
            (if self.hush > 0.6 { 0. } else { self.talk }, self.hush + dt)
        };
        if let Some(d) = &mut self.now {
            d.age += dt;
        }
        let face = Some((s.cue, s.variant));
        if s.taken {
            // What they feel has to wait until they have them back.
            (self.now, self.next, self.of) = (None, None, face);
            self.laughed = false;
            self.rest = self.rest.max(1.1);
            return Move::default();
        }
        if self.of != face {
            // Another feeling. What it asks for may have to wait.
            self.of = face;
            self.again = 0;
            self.laughed = false;
            self.next = self.pick(who, broad, s).map(|act| (act, 0.));
            self.rest = if self.next.is_some() {
                0.
            } else {
                self.pause(who, s)
            };
        }
        if let Some(d) = self.now {
            let over = match d.act {
                // Keep arms fluid through brief breathing pauses between sentences.
                Tell => self.hush > 0.95,
                // Long after anybody would have finished it is over whatever
                // the body says: it may have been walking all the while.
                _ => done(d.turn) || d.age > 30.,
            };
            // What the last feeling moved them to is let go of with it.
            let past = d.act != Tell && self.from != face && self.free(&d);
            if over || past {
                self.laughed |= self.from == face && d.laughter().is_some();
                // Direct A -> B hand-off while talking or queued: zero dead-idle pause!
                let queued = self.next.and_then(|(act, _)| {
                    let near = nearness(act).filter(|_| s.clear);
                    let far = near.zip(s.apart).is_some_and(|(n, apart)| apart > n + 0.16);
                    ((!s.walking || act.strolls()) && self.since >= 0.65 && !far).then_some(act)
                });
                if let Some(next_act) = queued {
                    self.begin(who, s, next_act);
                } else if s.talking && !s.walking && d.act != Tell && self.since >= 0.65 {
                    self.begin(who, s, Tell);
                } else {
                    self.now = None;
                    let scale = if s.talking { 0.45 } else { 1.0 };
                    self.rest = self.rest.max(self.pause(who, s) * scale);
                }
            }
        } else if self.next.is_none() && self.rest <= 0. {
            // The same feeling, and it goes on.
            self.again += 1;
            self.next = self.pick(who, broad, s).map(|act| (act, 0.));
            self.rest = self.pause(who, s);
        }

        let mut out = Move::default();
        if let Some((act, waited)) = &mut self.next {
            let act = *act;
            *waited += dt;
            let waited = *waited;
            let free = |d: Doing| d.act == Tell || self.free(&d) || urgent(act) && d.age > 0.25;
            let clear = self.now.is_none_or(free);
            // Steps up first, if they mean to be close, and begins on the
            // last step.
            let near = nearness(act).filter(|_| s.clear);
            let far = near.zip(s.apart).is_some_and(|(n, apart)| apart > n + 0.16);
            if clear {
                out.apart = near;
            }
            if clear
                && (near.is_some() && !far
                    || (!s.walking || act.strolls()) && (!far || waited > 3.))
            {
                self.begin(who, s, act);
            } else if waited > 4. {
                // Too late for it now.
                self.next = None;
            }
        }
        let idle = self.now.is_none() && self.next.is_none() && !s.walking;
        if idle && s.talking && self.talk > 0.10 {
            // Keep speakers alive with hand motion; less expressive characters
            // use gentler low-strength motion instead of freezing like a statue.
            let keen = 0.35 + 0.5 * unit(who.seed, 930, 0);
            self.words += 1;
            let show_talk = if unit(who.seed ^ s.variant, 931, self.words) < keen {
                *s
            } else {
                Showing {
                    strength: (s.strength * 0.48).clamp(0.22, 0.55),
                    ..*s
                }
            };
            self.begin(who, &show_talk, Tell);
        }
        out.act = self.now;
        if let Some(d) = &self.now {
            out.apart = nearness(d.act);
        }
        out
    }

    /// Something else made them do this, such as a hand flying at them.
    pub fn answer(&mut self, who: Persona, act: Gesture, strength: f32) {
        let s = Showing::plain(Cue::Calm, strength, u64::from(self.turn));
        self.begin(who, &s, act);
    }

    /// Whether nothing holds them, and nothing is about to.
    pub fn idle(&self) -> bool {
        self.now.is_none() && self.next.is_none()
    }

    /// Tears go on from one gesture to the next, and a word or two said
    /// without them does not begin them anew.
    fn weep(&mut self, s: &Showing, dt: f32) {
        if s.cue == Cue::Cry {
            let [age, strength, dry] = self.tears.get_or_insert([0., s.strength, 0.]);
            *age += dt;
            *strength += (s.strength - *strength) * (1. - (-2. * dt).exp());
            *dry = 0.;
        } else if let Some([age, _, dry]) = &mut self.tears {
            *age += dt;
            *dry += dt.max(1e-6);
            if *dry > 2.5 {
                self.tears = None;
            }
        }
    }

    fn begin(&mut self, who: Persona, s: &Showing, act: Gesture) {
        let way = who.way(s.cue);
        self.turn = self.turn.wrapping_add(1);
        self.next = None;
        self.last = Some(act);
        self.from = self.of;
        self.since = 0.;
        self.laughed = false;
        if act == AlmostSlap {
            self.since_blow = Some(0.);
        }
        let seed = if s.fixed {
            way.stream
        } else {
            mix(way.stream ^ mix(s.variant).wrapping_add(u64::from(self.turn)))
        };
        // The chuckle after a laugh is a small one.
        let less = if self.again > 0 && act == Chuckle && !s.fixed {
            0.5
        } else {
            1.
        };
        self.now = Some(Doing {
            act,
            own: way.stream,
            seed,
            strength: (s.strength * less).clamp(0.2, 1.),
            age: 0.,
            turn: self.turn,
        });
    }

    fn pick(&self, who: Persona, broad: bool, s: &Showing) -> Option<Gesture> {
        // Fresh from another feeling, if that one moved them to something.
        let before = self.from.filter(|f| f.0 != s.cue && self.since < 7.);
        let after = before.map(|f| f.0).zip(self.last).filter(|a| a.1 != Tell);
        let s = &Showing { after, ..*s };
        let act = choose(who, broad, s, self.again, self.last)?;
        // A hand is raised against somebody once in a long while, or it
        // means nothing.
        let calm = self.since_blow.is_none_or(|t| t > 90.) || s.fixed;
        if act == AlmostSlap && !calm {
            return Some(Fists);
        }
        Some(act)
    }

    /// Whether what they are doing may be let go of.
    fn free(&self, d: &Doing) -> bool {
        d.age >= least(d)
    }

    /// How long they rest before the same feeling moves them again.
    fn pause(&self, who: Persona, s: &Showing) -> f32 {
        if s.fixed {
            return 1.6;
        }
        let draw = unit(who.seed, 940 + u64::from(self.again), u64::from(self.turn));
        (3. + 4.5 * draw) * (1.45 - 0.45 * s.strength.min(1.)) * s.leisure
    }
}

/// What cannot wait for the last thing to end.
fn urgent(act: Gesture) -> bool {
    matches!(act, Start | AlmostSlap | BackAway | Freeze | Shrink | Cower)
}

/// How fast this feeling fills somebody's eyes: at 0.3 they glisten, and from
/// about 0.6 on it runs down their cheeks.
pub(super) fn water(who: Persona, cue: Cue, strength: f32) -> f32 {
    // By the kind of face they have for it, and from what strength on.
    let (full, from) = match (cue, lead(who, cue)) {
        // Silent tears run most, and choked ones are fought back.
        (Cue::Cry, 0) => (1., 0.),
        (Cue::Cry, 1) => (0.95, 0.),
        (Cue::Cry, _) => (0.88, 0.),
        // Held back, and hollow.
        (Cue::Sad, 2) => (0.36, 0.3),
        (Cue::Sad, 3) => (0.28, 0.4),
        (Cue::Sad, _) => (0.20, 0.4),
        (Cue::Relieved, 2) => (0.36, 0.2),
        (Cue::Grateful, 1) => (0.32, 0.3),
        // Tears of laughter.
        (Cue::Laugh, 3) => (0.36, 0.6),
        (Cue::Pleading, _) => (0.30, 0.3),
        (Cue::Afraid, 0 | 3) => (0.24, 0.5),
        (Cue::Jealous, 1) | (Cue::Love, 2) => (0.20, 0.4),
        (Cue::Ashamed, _) => (0.18, 0.4),
        // Pain brings water to the eyes by itself.
        (Cue::Pain, 2) => (0.42, 0.45),
        (Cue::Pain, _) => (0.26, 0.55),
        _ => return 0.,
    };
    full * ((strength - from) / (1. - from)).clamp(0., 1.)
}

/// Where somebody stands who wants to be `apart` metres from `other`, seen
/// from where the world has them.
pub(super) fn place(home: Vec3, other: Vec3, apart: Option<f32>) -> Vec3 {
    let to = (other - home).with_y(0.);
    let far = to.length();
    let Some(apart) = apart.filter(|_| far > 0.05) else {
        return Vec3::ZERO;
    };
    to / far * (far - apart).clamp(-0.6, 1.5)
}

/// Where the player and whoever they speak to stand if the world has them too
/// near each other to talk, or even in one place: each goes a step back, and
/// the other one goes all the way if there is no room behind the first.
#[derive(Clone, Copy, Debug)]
pub(super) struct Room {
    /// Where the world has the two, the player first.
    homes: [Vec3; 2],
    /// How far from there the player stands.
    pub back: Vec3,
    /// From the player to the other one.
    pub way: Vec3,
    /// And how far that was when they made it.
    pub near: f32,
}

impl Room {
    /// `shown` is where they are drawn, `near` how far from each other they
    /// want to be, and `open` tells whether somebody can stand there.
    pub fn between(
        homes: [Vec3; 2],
        shown: [Vec3; 2],
        near: f32,
        open: &dyn Fn(Vec3) -> bool,
    ) -> Option<Self> {
        let gap = |[a, b]: [Vec3; 2]| (b - a).with_y(0.);
        let lack = near - gap(homes).length();
        if lack <= 0. {
            return None;
        }
        // They part the way they are seen to stand.
        let ways = [gap(shown), gap(homes)];
        let clear = ways.into_iter().find(|w| w.length() > 0.10);
        let way = clear.unwrap_or(ways[0]).normalize_or(Vec3::Z);
        let shares = [if lack > 0.3 { 0.5 } else { 0. }, 0., 0.5, 1.];
        let turns = [
            0.,
            0.5,
            -0.5,
            1.,
            -1.,
            1.6,
            -1.6,
            2.3,
            -2.3,
            std::f32::consts::PI,
        ];
        let all = turns.into_iter().flat_map(|t| {
            let way = Quat::from_rotation_y(t) * way;
            shares.map(|s| Self {
                homes,
                back: -way * s * lack,
                way,
                near,
            })
        });
        let fits =
            |r: &Self| open(r.other(near)) && (r.back == Vec3::ZERO || open(homes[0] + r.back));
        let mut all = all.peekable();
        // Shut in from all sides they still do not stand in each other.
        let first = all.peek().copied();
        all.find(fits).or(first)
    }

    /// Where the other one stands who wants to be `near`.
    pub fn other(&self, near: f32) -> Vec3 {
        self.homes[0] + self.back + self.way * near
    }

    /// Whether the world still has them where it had them.
    pub fn holds(&self, homes: [Vec3; 2]) -> bool {
        (0..2).all(|k| (self.homes[k] - homes[k]).with_y(0.).length() < 0.05)
    }
}

#[cfg(test)]
mod tests;
