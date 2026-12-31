//! What people do with their whole body when they feel something.
//!
//! An act is written as a few moments: where the hips, the back, the head
//! and each hand are meant to be, and how long it takes to get there. The
//! body travels between them by itself, so an act can break off at any time
//! and flow into the next. Contacts are places on the person's own skin.
//! Laughter, sobs and breath are laid over all of it.
use crate::{
    actor::{Actor, Scene, Shake},
    ail::{self, Place},
    aim::{Aim, Pace, Wound},
    bone,
    breath::{Beat, Laugh},
    gait::Way,
    hand::{Contact, Hang, Hold, OPEN, Touch},
    marks::{Marks, Spot},
    math::{lerp, signed, smooth, swell, unit, wander},
    pose::Digits,
    rig::Skeleton,
    sword,
};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;
use std::f32::consts::TAU;

/// Everything a body can be asked to do beside standing and walking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Act {
    // Laughter.
    Chuckle,
    CoverMouth,
    HoldBelly,
    DoubleOver,
    // Tears.
    HideFace,
    HideEyes,
    WipeTears,
    CrouchCrying,
    // Anger.
    AlmostSlap,
    Fists,
    Point,
    HandsOnHips,
    TurnAway,
    // Shyness.
    CrouchShy,
    HoldCheeks,
    PeekThroughHands,
    RubNeck,
    Fidget,
    TuckHair,
    TwirlHair,
    TieHair,
    LetDownHair,
    // Showing off.
    LeanClose,
    ThumbToChest,
    ChinUp,
    FoldArms,
    // Sorrow and worry.
    Slump,
    HugSelf,
    WringHands,
    HandToChest,
    // Fear and surprise.
    BackAway,
    Shrink,
    Freeze,
    Start,
    // Fondness and thanks.
    ClaspHands,
    HandOnHeart,
    Bow,
    // Thought.
    HandToChin,
    ScratchHead,
    Shrug,
    LeanIn,
    // The rest.
    PleadPalms,
    WardOff,
    HangHead,
    LetGo,
    RubEyes,
    Stretch,
    RubArms,
    FistUp,
    TapFoot,
    // Pain and shock.
    Wince,
    HoldWound,
    Buckle,
    Dizzy,
    Rock,
    Cower,
    /// Down beside somebody who lies there.
    Tend,
    /// Gently crouching/leaning to stroke an animal.
    Pet,
    /// Two-handed diagonal woodchopping swing against a standing tree.
    ChopTree,
    /// Crouched sweeping axe strokes clearing branches along a fallen trunk.
    LimbTree,
    /// Overhead vertical axe cleave splitting a log into planks.
    SplitLog,
    /// A pick brought down from over the shoulder into a boulder.
    Mine,
    /// Down for something that lies on the ground, up with it in the right
    /// hand to look at it, and away into the bag at the hip.
    Gather,
    /// Forward-leaning heavy hauling posture while dragging a log.
    DragLog,
    /// Both hands under something as big as a box: up with it, until it is
    /// before the belly.
    Lift,
    /// A box before the belly, standing or on the way.
    Carry,
    /// A sack on the shoulder with one hand up to it, standing or on the way.
    Shoulder,
    /// Down with it again, and straight up without it.
    PutDown,
    /// One thing after the other taken from a table and looked at.
    Browse,
    /// The hands that go with words. It ends when the words do.
    Tell,
    // A sword in the right hand; see `sword`.
    Guard,
    Slash,
    Backslash,
    Thrust,
    Parry,
    Deflect,
    Rebound,
    Reel,
    DrawSword,
    Sheathe,
}

impl Act {
    /// When the hand of [`Act::Gather`] closes on what it is after, when that
    /// is in the bag, and when it is all over.
    pub const GRABS: f32 = 0.60;
    pub const STOWS: f32 = 1.42;
    pub const GATHERED: f32 = 1.62;

    /// When both hands of [`Act::Lift`] are under the load, and when it is
    /// up; when those of [`Act::PutDown`] let go, and when that is over.
    pub const HOLDS: f32 = 0.80;
    pub const LIFTED: f32 = 1.75;
    pub const LEAVES: f32 = 0.85;
    pub const EMPTY: f32 = 1.55;

    /// Muscle tension leads contact, then releases while the arm recovers.
    /// These are visual envelopes on the actual tool and blade timelines.
    pub fn effort(self, age: f32) -> f32 {
        if !age.is_finite() || age <= 0. {
            return 0.;
        }
        let (hit, end) = match self {
            Self::ChopTree | Self::LimbTree | Self::SplitLog | Self::Mine => {
                (Swing::HITS, Swing::READY)
            }
            Self::Lift => (Self::HOLDS, Self::LIFTED),
            Self::PutDown => (Self::LEAVES, Self::EMPTY),
            Self::Parry | Self::Deflect => (sword::WARDS, 0.58),
            _ => match sword::times(self) {
                Some([hit, end]) => (hit, end),
                None => return 0.,
            },
        };
        swell(age, 0., hit * 0.8, hit, end - hit)
    }

    pub const ALL: [Act; 80] = [
        Act::Chuckle,
        Act::CoverMouth,
        Act::HoldBelly,
        Act::DoubleOver,
        Act::HideFace,
        Act::HideEyes,
        Act::WipeTears,
        Act::CrouchCrying,
        Act::AlmostSlap,
        Act::Fists,
        Act::Point,
        Act::HandsOnHips,
        Act::TurnAway,
        Act::CrouchShy,
        Act::HoldCheeks,
        Act::PeekThroughHands,
        Act::RubNeck,
        Act::Fidget,
        Act::TuckHair,
        Act::TwirlHair,
        Act::TieHair,
        Act::LetDownHair,
        Act::LeanClose,
        Act::ThumbToChest,
        Act::ChinUp,
        Act::FoldArms,
        Act::Slump,
        Act::HugSelf,
        Act::WringHands,
        Act::HandToChest,
        Act::BackAway,
        Act::Shrink,
        Act::Freeze,
        Act::Start,
        Act::ClaspHands,
        Act::HandOnHeart,
        Act::Bow,
        Act::HandToChin,
        Act::ScratchHead,
        Act::Shrug,
        Act::LeanIn,
        Act::PleadPalms,
        Act::WardOff,
        Act::HangHead,
        Act::LetGo,
        Act::RubEyes,
        Act::Stretch,
        Act::RubArms,
        Act::FistUp,
        Act::TapFoot,
        Act::Wince,
        Act::HoldWound,
        Act::Buckle,
        Act::Dizzy,
        Act::Rock,
        Act::Cower,
        Act::Tend,
        Act::Pet,
        Act::ChopTree,
        Act::LimbTree,
        Act::SplitLog,
        Act::Mine,
        Act::Gather,
        Act::DragLog,
        Act::Lift,
        Act::Carry,
        Act::Shoulder,
        Act::PutDown,
        Act::Browse,
        Act::Tell,
        Act::Guard,
        Act::Slash,
        Act::Backslash,
        Act::Thrust,
        Act::Parry,
        Act::Deflect,
        Act::Rebound,
        Act::Reel,
        Act::DrawSword,
        Act::Sheathe,
    ];

    /// Whether it goes on while they walk.
    pub fn afoot(self) -> bool {
        matches!(self, Act::DragLog | Act::Carry | Act::Shoulder)
    }

    /// Whether it is done with a sword in the hand. All of that goes on
    /// while they walk, as well as they can.
    pub fn fences(self) -> bool {
        matches!(
            self,
            Act::Guard
                | Act::Slash
                | Act::Backslash
                | Act::Thrust
                | Act::Parry
                | Act::Deflect
                | Act::Rebound
                | Act::Reel
                | Act::DrawSword
                | Act::Sheathe
        )
    }

    /// Whether somebody can do it with the upper half alone while the legs go
    /// on: a hand at the chin, arms round oneself, a wiped eye.
    pub fn strolls(self) -> bool {
        matches!(
            self,
            Act::Chuckle
                | Act::CoverMouth
                | Act::WipeTears
                | Act::RubNeck
                | Act::Fidget
                | Act::TuckHair
                | Act::TwirlHair
                | Act::ChinUp
                | Act::FoldArms
                | Act::HugSelf
                | Act::WringHands
                | Act::HandToChest
                | Act::ClaspHands
                | Act::HandOnHeart
                | Act::HandToChin
                | Act::ScratchHead
                | Act::Shrug
                | Act::HangHead
                | Act::RubEyes
                | Act::RubArms
                | Act::Fists
        )
    }

    /// The laugh that goes with it, if it is one. How quick somebody laughs
    /// is their `own` and always the same; the rest is new every time.
    pub fn laugh(self, own: u64, seed: u64, strength: f32) -> Option<Laugh> {
        let r = unit(own, 11);
        let (rate, pushes, bouts) = match self {
            Act::Chuckle => (4.4 + 0.8 * r, 4., 2),
            Act::CoverMouth => (5.4 + 0.9 * r, 6., 3),
            Act::HoldBelly => (4.0 + 0.7 * r, 7., 3),
            Act::DoubleOver => (4.7 + 0.8 * r, 8., 3),
            _ => return None,
        };
        Some(Laugh {
            seed,
            rate,
            pushes: pushes * lerp(0.75, 1.1, strength),
            bouts: if strength < 0.45 { bouts - 1 } else { bouts },
            strength: lerp(0.45, 1., strength),
        })
    }

    /// When the blow that is held back comes, in seconds: whoever stands in
    /// front of it flinches then.
    pub fn blow(self, seed: u64) -> Option<f32> {
        (self == Act::AlmostSlap).then(|| slap(seed)[1])
    }

    /// Whether it is a blow that lands at its own moment, whatever they did
    /// before and however old they are: the chips do not wait.
    pub fn strikes(self) -> bool {
        self.fences()
            || matches!(
                self,
                Act::ChopTree | Act::LimbTree | Act::SplitLog | Act::Mine
            )
    }

    /// Whether the hands have to be exactly somewhere, on skin or on a tool.
    /// Nothing else may lead the arms then.
    pub fn by_hand(self) -> bool {
        self.fences() || matches!(
            self,
            Act::Tend
                | Act::Pet
                | Act::ChopTree
                | Act::LimbTree
                | Act::SplitLog
                | Act::Mine
                | Act::Gather
                | Act::DragLog
                | Act::Lift
                | Act::Carry
                | Act::Shoulder
                | Act::PutDown
                | Act::Browse
                | Act::TieHair
                | Act::LetDownHair
                | Act::TuckHair
                | Act::TwirlHair
                | Act::AlmostSlap
                | Act::HoldWound
                | Act::CoverMouth
                | Act::HideFace
                | Act::HideEyes
                | Act::WipeTears
                | Act::CrouchCrying
                | Act::CrouchShy
                | Act::HoldCheeks
                | Act::PeekThroughHands
        )
    }

    /// Whether the mouth is hidden, so that nobody speaks through a hand for
    /// long.
    pub fn covers_mouth(self) -> bool {
        matches!(
            self,
            Act::CoverMouth
                | Act::HideFace
                | Act::CrouchCrying
                | Act::CrouchShy
                | Act::PeekThroughHands
        )
    }
}

/// When the hand is raised, when it comes round, when it closes and when it
/// is let down.
fn slap(seed: u64) -> [f32; 4] {
    let u = |k: u64| unit(seed, 100 + k);
    let raise = 0.55 + 0.25 * u(2);
    let swing = raise + 0.62 + 0.25 * u(3);
    let held = swing + 0.95 + 0.5 * u(4);
    [raise, swing, held, held + 0.75]
}

/// The person an act is done by, and how strongly.
pub struct Who<'a> {
    pub marks: &'a Marks,
    /// What is theirs whatever they do, and what is drawn for this time.
    pub own: u64,
    pub seed: u64,
    pub broad: bool,
    pub strength: f32,
    /// The hand they favour: 0 right, 1 left.
    pub hand: usize,
    /// The other person's eyes in this one's model space.
    pub other: Option<Vec3>,
    /// The shoulder of somebody who lies there, in the same space.
    pub lies: Option<Vec3>,
    /// Seconds this body has lived, for what never repeats.
    pub clock: f64,
    /// The weight of the word that is being said, 0 to 1.
    pub stress: f32,
    /// Where it hurts, and how much.
    pub hurt: Option<(Place, f32)>,
    /// Where the arms are.
    pub arms: ail::Arms,
}

impl Who<'_> {
    /// What somebody holds who is in pain. Who is not hurt anywhere that is
    /// known has a place of their own for it.
    fn sore(&self) -> Place {
        let own = || match unit(self.own, 0x5140) {
            x if x < 0.42 => Place::Belly,
            x if x < 0.68 => Place::Chest,
            x if x < 0.84 => Place::Head,
            _ => Place::Back,
        };
        self.hurt.map_or_else(own, |h| h.0)
    }
}

/// Which moment of an act this is, how to get to it, and whether the act is
/// over.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub step: u32,
    pub pace: Pace,
    pub over: bool,
}

/// The moment at `t`, for moments that begin at `starts`, and the time since.
fn moment(t: f32, starts: &[f32]) -> (u32, f32) {
    let k = starts.iter().rposition(|s| t >= *s).unwrap_or(0);
    (k as u32, t - starts[k])
}

/// Where hands go, for one side.
#[derive(Clone, Copy)]
pub(crate) struct Side<'a> {
    pub m: &'a Marks,
    pub k: usize,
    /// -1 for the right hand, 1 for the left.
    pub x: f32,
}

impl<'a> Side<'a> {
    pub(crate) fn v(&self, x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(self.x * x, y, z)
    }

    pub(crate) fn on(&self, spot: Spot, along: Vec3, with: Touch) -> Contact {
        Contact::new(spot, along, with)
    }

    /// Fingers together over the lips.
    pub(crate) fn mouth(&self) -> Contact {
        self.on(
            self.m.mouth.by(self.x * 0.004, 0.002, 0.),
            self.v(-0.66, 0.75, 0.),
            Touch::Pads,
        )
        .gap(0.007)
        .lift(0.40)
        .elbow(self.x * 0.50, -0.85, 0.15, 0.5)
    }

    /// Only the fingertips at the lips, the hand upright.
    fn lips(&self) -> Contact {
        self.on(
            self.m.mouth.by(self.x * 0.004, -0.006, 0.),
            self.v(-0.42, 0.90, 0.),
            Touch::Tips,
        )
        .lift(0.52)
        .elbow(self.x * 0.42, -0.90, 0.20, 0.5)
    }

    /// The palm over one half of the face.
    fn face(&self) -> Contact {
        let (eye, cheek) = (self.m.eye[self.k], self.m.cheek[self.k]);
        let spot = Spot {
            bone: bone::HEAD,
            at: eye.at.lerp(cheek.at, 0.55) + self.v(-0.004, 0., 0.008),
            out: self.v(0.22, 0.02, 1.).normalize(),
        };
        self.on(spot, self.v(-0.20, 0.98, 0.), Touch::Palm)
            .gap(0.006)
            .elbow(self.x * 0.34, -0.92, 0.45, 0.9)
    }

    /// Both cheeks held.
    fn cheek(&self) -> Contact {
        let c = self.m.cheek[self.k];
        let spot = c
            .by(self.x * 0.018, -0.004, -0.020)
            .facing(self.v(0.88, -0.05, 0.50));
        self.on(spot, self.v(-0.05, 0.96, -0.22), Touch::Palm)
            .gap(0.002)
            .elbow(self.x * 0.52, -0.86, 0.35, 0.8)
    }

    /// Thumb and fingers across the eyes.
    fn eyes(&self) -> Contact {
        let e = self.m.eye[0].at.lerp(self.m.eye[1].at, 0.5);
        let spot = Spot {
            bone: bone::HEAD,
            at: e + Vec3::new(0., 0.004, 0.012),
            out: self.v(0.10, -0.10, 1.).normalize(),
        };
        self.on(spot, self.v(-0.70, 0.70, 0.), Touch::Pads)
            .gap(0.002)
            .elbow(self.x * 0.40, -0.90, 0.35, 0.8)
    }

    /// The heel of the hand to the brow, the head leaning into it.
    pub(crate) fn brow(&self) -> Contact {
        let spot = self.m.brow.by(self.x * 0.020, 0.006, 0.);
        self.on(spot, self.v(-0.62, 0.76, 0.), Touch::Pads)
            .gap(0.001)
            .elbow(self.x * 0.46, -0.86, 0.38, 0.8)
    }

    /// A fingertip under one eye, `x` from the nose outward.
    fn tear(&self, eye: usize, x: f32) -> Contact {
        let sx = bone::sign(eye);
        let e = self.m.eye[eye];
        let spot = e.by(sx * lerp(-0.012, 0.026, x), -0.020, -0.004 - 0.010 * x);
        self.on(spot, self.v(-0.55, 0.80, 0.), Touch::Tips)
            .lift(0.35)
            .elbow(self.x * 0.55, -0.80, 0.25, 0.6)
    }

    fn chin(&self) -> Contact {
        self.on(
            self.m.chin.by(self.x * 0.012, 0.002, 0.),
            self.v(-0.55, 0.75, 0.),
            Touch::Tips,
        )
        .lift(0.55)
        .elbow(self.x * 0.30, -0.95, 0.25, 0.9)
    }

    fn nape(&self) -> Contact {
        // Only the fingers get there: the wrist stays beside the neck, as
        // near to its own shoulder as an elbow folds.
        self.on(self.m.nape[self.k], self.v(-0.92, -0.26, 0.), Touch::Tips)
            .elbow(self.x * 0.92, 0.05, 0.40, 1.0)
    }

    fn temple(&self) -> Contact {
        let spot = self.m.temple[self.k].by(self.x * 0.010, 0.035, -0.02);
        self.on(spot, self.v(-0.35, 0.75, -0.45), Touch::Tips)
            .lift(0.35)
            .elbow(self.x * 0.85, 0.0, 0.25, 0.7)
    }

    /// Flat on the belly from the side.
    pub(crate) fn belly(&self) -> Contact {
        self.on(
            self.m.belly.by(self.x * 0.020, 0., 0.),
            self.v(-0.98, -0.08, 0.),
            Touch::Palm,
        )
        .gap(0.004)
        .elbow(self.x * 0.85, -0.45, -0.20, 0.6)
    }

    fn heart(&self) -> Contact {
        let z = self.m.heart;
        let spot = Spot {
            at: Vec3::new(self.x * 0.015, z.at.y, z.at.z),
            ..z
        }
        .facing(self.v(-0.10, 0.10, 1.));
        self.on(spot, self.v(-0.92, 0.36, 0.), Touch::Palm)
            .gap(0.004)
            .elbow(self.x * 0.75, -0.65, 0.05, 0.6)
    }

    /// On the hip bone, fingers forward, the elbow out.
    fn hip(&self) -> Contact {
        self.on(
            self.m.waist[self.k],
            self.v(-0.10, -0.42, 0.90),
            Touch::Palm,
        )
        .gap(0.003)
        .elbow(self.x * 0.96, -0.05, -0.30, 1.2)
    }

    /// Round the other upper arm, fingers behind it.
    fn sleeve(&self) -> Contact {
        let mut spot = self.m.hug[1 - self.k];
        if !self.m.embraces {
            // Only as far as the front of it, nearer to the elbow.
            spot = spot
                .by(self.x * 0.020, -0.050, 0.034)
                .facing(self.v(-0.25, 0.25, 0.93));
        }
        self.on(spot, self.v(-0.78, 0.22, -0.58), Touch::Palm)
            .gap(0.004)
            .elbow(self.x * 0.62, -0.88, 0.20, 0.9)
    }

    /// Over the other forearm, held low in front of the belly.
    fn forearm(&self) -> Contact {
        let spot = self.m.forearm[1 - self.k]
            .by(0., -0.070, 0.)
            .facing(self.v(-0.42, 0., 0.90));
        self.on(spot, self.v(-0.93, -0.30, 0.05), Touch::Palm)
            .gap(0.002)
            .elbow(self.x * 0.80, -0.66, 0.05, 0.6)
    }

    pub(crate) fn thigh(&self) -> Contact {
        self.on(self.m.thigh[self.k], self.v(-0.30, -0.95, 0.), Touch::Palm)
            .gap(0.004)
            .elbow(self.x * 0.90, 0.25, -0.25, 0.8)
    }

    /// Across both knees to the far one, for somebody who squats.
    fn knees(&self) -> Contact {
        let spot = self.m.thigh[1 - self.k].by(self.x * 0.060, -0.085, 0.030);
        self.on(spot, self.v(-0.99, -0.12, 0.), Touch::Palm)
            .elbow(self.x * 0.95, 0.02, 0.10, 1.0)
    }

    /// In front of both knees, one forearm on the other: for somebody who
    /// lays the face on the arms.
    fn before_knees(&self) -> Contact {
        let spot = self.m.thigh[1 - self.k].by(self.x * 0.072, -0.110, 0.036);
        self.on(spot, self.v(-0.99, -0.10, 0.), Touch::Palm)
            .elbow(self.x * 0.85, 0.42, 0.05, 1.1)
    }

    /// The small of the back.
    pub(crate) fn back(&self) -> Contact {
        self.on(
            self.m.back.by(self.x * 0.004, -0.035, 0.),
            self.v(-0.84, -0.54, 0.),
            Touch::Back,
        )
        .gap(0.010)
        .elbow(self.x * 0.90, -0.30, -0.45, 0.8)
    }

    /// Low in front, for hands laid in each other.
    fn lap(&self) -> Contact {
        self.on(
            self.m.lap.by(self.x * 0.014, -0.005, 0.030),
            self.v(-0.72, -0.69, 0.),
            Touch::Palm,
        )
        .gap(0.010)
        .elbow(self.x * 0.85, -0.45, -0.25, 0.7)
    }

    /// How far the sliders lift this head.
    fn up(&self) -> f32 {
        self.m.brow.at.y - 1.668
    }

    /// Fingers in the hair of this side: `round` the head from the front, 0,
    /// to the back, a half turn, and so far `down` from the crown.
    fn comb(&self, round: f32, down: f32) -> Contact {
        let size = Vec3::new(0.097, 0.126, 0.122);
        let ((sn, cs), (r, h)) = (round.sin_cos(), down.sin_cos());
        let way = Vec3::new(self.x * sn * r, h, cs * r);
        let spot = Spot {
            bone: bone::HEAD,
            at: Vec3::new(0., 1.638 + self.up(), -0.005) + way * size,
            out: (way / size).normalize(),
        };
        let back = smooth(round / PI);
        self.on(spot, Vec3::new(self.x * cs, 0.30, -sn), Touch::Pads)
            .lift(0.20)
            .elbow(
                self.x * lerp(0.66, 0.95, back),
                lerp(-0.35, 0.22, back),
                lerp(0.66, 0.12, back),
                0.9,
            )
    }

    /// The same over the top, from the forehead, below 0, to the back.
    fn over(&self, round: f32) -> Contact {
        let (sn, cs) = round.sin_cos();
        let spot = Spot {
            bone: bone::HEAD,
            at: Vec3::new(
                self.x * 0.026,
                1.638 + self.up() + 0.124 * cs,
                -0.005 - 0.122 * sn,
            ),
            out: self.v(0.30, cs, -sn).normalize(),
        };
        // The hand comes from its own side, across the way it strokes.
        self.on(spot, self.v(-0.86, -0.36 * sn, -0.42 * cs), Touch::Pads)
            .lift(0.14)
            .elbow(self.x * 0.96, 0.34, 0.22, 1.0)
    }

    /// Where the hair is held together, this hand beside it.
    fn tie(&self, x: f32, y: f32, z: f32) -> Contact {
        let usual = Vec3::new(0., 1.704 + self.up(), -0.116);
        let at = self.m.locks.tie.map_or(usual, |t| t[self.k]);
        let spot = Spot {
            bone: bone::HEAD,
            at: at + self.v(x, y, z),
            out: self.v(0.86, 0.05, -0.50).normalize(),
        };
        self.on(spot, self.v(-0.48, 0.28, -0.83), Touch::Pads)
            .elbow(self.x * 0.96, 0.24, 0.10, 0.9)
    }

    /// A finger behind the strand that hangs on this side.
    fn strand(&self, off: Vec3) -> Contact {
        let usual = self.m.temple[self.k].by(self.x * 0.012, -0.105, 0.030).at;
        let at = self.m.locks.strand[self.k].unwrap_or(usual);
        let spot = Spot {
            bone: bone::HEAD,
            at: at + off,
            out: self.v(0.10, 0.30, 0.95).normalize(),
        };
        self.on(spot, self.v(-0.78, 0.60, -0.10), Touch::Finger)
            .elbow(self.x * 0.60, -0.92, 0.10, 0.8)
    }

    /// In the air before the chest.
    fn air(&self, x: f32, y: f32, z: f32, along: Vec3, palm: Vec3) -> Contact {
        let flip = |v: Vec3| Vec3::new(self.x * v.x, v.y, v.z);
        let z = z + self.m.ahead(x, y);
        Contact::free(self.v(x, y, z), flip(along), flip(palm)).elbow(
            self.x * 0.55,
            -0.80,
            -0.15,
            0.7,
        )
    }
}

/// An axe held somewhere: the grip of the upper hand in the rest space of the
/// chest, and which way the haft runs up from there to its head.
#[derive(Clone, Copy, Debug)]
struct Haft {
    grip: Vec3,
    up: Vec3,
}

/// One blow with an axe in both hands. The blade is up behind the shoulder at
/// [`Swing::HIGH`], goes in at [`Swing::HITS`], sticks for a moment and is
/// worked loose again.
#[derive(Clone, Copy, Debug)]
struct Swing {
    ready: Haft,
    high: Haft,
    low: Haft,
    /// Where the hands pass on the way down, out in front.
    over: Vec3,
    /// Round to the right as it is raised, and to the left as it lands.
    twist: [f32; 2],
    /// Forward at both ends, and down in the knees.
    bend: [f32; 2],
    drop: [f32; 2],
    /// The leg the weight is on: from the right one onto the left.
    weight: [f32; 2],
}

impl Swing {
    const HIGH: f32 = 0.31;
    /// `timber` lets the chips fly at the same moment.
    const HITS: f32 = 0.54;
    const LOOSE: f32 = 0.66;
    const READY: f32 = 1.02;
    /// Between the two hands on the haft.
    const APART: f32 = 0.118;

    fn of(act: Act) -> Self {
        // The right side is where `x` is negative.
        let ready = Haft {
            grip: Vec3::new(-0.13, 1.10, 0.27),
            up: Vec3::new(-0.22, 0.78, 0.58),
        };
        match act {
            // Down through the neck of a branch, low and short.
            Act::LimbTree => Self {
                ready: Haft {
                    grip: Vec3::new(-0.12, 1.08, 0.28),
                    up: Vec3::new(-0.18, 0.62, 0.76),
                },
                high: Haft {
                    grip: Vec3::new(-0.21, 1.40, 0.24),
                    up: Vec3::new(-0.30, 0.92, -0.25),
                },
                low: Haft {
                    grip: Vec3::new(-0.02, 1.04, 0.42),
                    up: Vec3::new(0.10, -0.02, 0.99),
                },
                over: Vec3::new(-0.16, 1.34, 0.44),
                twist: [-0.20, 0.16],
                bend: [0.34, 0.56],
                drop: [0.12, 0.20],
                weight: [-0.30, 0.34],
            },
            // Straight down over the head.
            Act::SplitLog => Self {
                ready,
                high: Haft {
                    grip: Vec3::new(-0.07, 1.62, 0.20),
                    up: Vec3::new(-0.06, 0.60, -0.80),
                },
                low: Haft {
                    grip: Vec3::new(-0.02, 1.06, 0.40),
                    up: Vec3::new(0.02, 0.02, 1.00),
                },
                over: Vec3::new(-0.05, 1.56, 0.46),
                twist: [-0.05, 0.02],
                bend: [-0.05, 0.48],
                drop: [0.00, 0.17],
                weight: [-0.06, 0.06],
            },
            // Over the shoulder and down into rock that comes to the knees.
            Act::Mine => Self {
                ready,
                high: Haft {
                    grip: Vec3::new(-0.10, 1.60, 0.20),
                    up: Vec3::new(-0.14, 0.78, -0.62),
                },
                low: Haft {
                    grip: Vec3::new(-0.02, 1.03, 0.39),
                    up: Vec3::new(0.02, -0.16, 0.99),
                },
                over: Vec3::new(-0.13, 1.50, 0.46),
                twist: [-0.20, 0.10],
                bend: [-0.04, 0.50],
                drop: [0.01, 0.18],
                weight: [-0.26, 0.24],
            },
            // Aslant into a trunk that stands.
            _ => Self {
                ready,
                high: Haft {
                    grip: Vec3::new(-0.23, 1.46, 0.17),
                    up: Vec3::new(-0.52, 0.66, -0.54),
                },
                low: Haft {
                    grip: Vec3::new(-0.065, 1.16, 0.43),
                    up: Vec3::new(0.03, 0.02, 0.99),
                },
                over: Vec3::new(-0.27, 1.36, 0.42),
                twist: [-0.42, 0.24],
                bend: [0.02, 0.30],
                drop: [0.02, 0.09],
                weight: [-0.46, 0.44],
            },
        }
    }

    /// How far through the blow a part of the body is that goes `early`
    /// before the hands: 0 raised, 1 in the wood.
    fn drives(t: f32, early: f32) -> f32 {
        let x = (t + early - Self::HIGH) / (Self::HITS - Self::HIGH);
        // Ever quicker until something stops it.
        let x = x.clamp(0., 1.);
        x * x * (1.6 - 0.6 * x)
    }

    fn pose(&self, t: f32, m: &Marks, a: &mut Aim) -> Pace {
        let drive = Self::drives(t, 0.);
        let back = crate::math::reach((t - Self::LOOSE) / (Self::READY - Self::LOOSE));
        // Lifted a little on after the arms have got there: it is heavy.
        let lifts = smooth(t / Self::HIGH) - 1.;
        // The haft rings in the hands, and is levered up to come loose.
        let since = (t - Self::HITS).max(0.);
        let rings = if since > 0. {
            (-since * 26.).exp() * (since * 74.).sin()
        } else {
            0.
        };
        let pries = swell(t, Self::HITS + 0.07, 0.10, Self::LOOSE + 0.02, 0.16);

        // The body leads: hips, then chest, and the arms come last.
        let part = |early: f32, [high, low]: [f32; 2], rest: f32| {
            lerp(lerp(high, low, Self::drives(t, early)), rest, back)
        };
        // So much of a body neither falls nor is caught at once: the hips sink
        // from before the blow until a little after it.
        let sinks = crate::math::reach((t - Self::HIGH + 0.07) / 0.38);
        let heavy = |[high, low]: [f32; 2], rest: f32| lerp(lerp(high, low, sinks), rest, back);
        let hips = part(0.075, self.twist, -0.06);
        let chest = lerp(
            part(0.040, self.twist, -0.06),
            heavy(self.twist, -0.06),
            0.5,
        );
        let bend = heavy(self.bend, 0.35 * self.bend[1]) - 0.03 * pries;
        let drop = heavy(self.drop, 0.4 * self.drop[1]);
        a.feet = [Vec2::new(-0.19, -0.12), Vec2::new(0.18, 0.15)];
        a.turns = [-0.30, 0.14];
        a.shift.y -= drop + 0.002 * rings;
        a.shift.z += 0.05 * sinks * (1. - back);
        a.knees = 0.07 + 0.9 * drop;
        a.weight = heavy(self.weight, 0.);
        a.pelvis += Vec3::new(0.30 * bend, 0.40 * hips, 0.);
        a.waist += Vec3::new(0.36 * bend + 0.003 * rings, 0.50 * chest, 0.);
        a.chest += Vec3::new(0.30 * bend + 0.004 * rings, 0.55 * chest, 0.);
        // The eyes stay on the place while the shoulders go round.
        a.head += Vec3::new(0.05 - 0.25 * bend.min(0.3), -0.55 * chest, 0.);
        a.look = 0.9;
        let raised = (1. - drive) * (1. - back);
        a.shrug(0.03 + 0.05 * raised, 0.03 + 0.05 * drive * (1. - back));

        // Hands and haft: over in an arc, and the shorter way back.
        let (high, low) = (self.high, self.low);
        let r = 1. - drive;
        let grip = high.grip * (r * r) + self.over * (2. * r * drive) + low.grip * (drive * drive);
        let turned = |from: Vec3, to: Vec3, k: f32| {
            let (from, to) = (from.normalize(), to.normalize());
            glam::Quat::IDENTITY.slerp(glam::Quat::from_rotation_arc(from, to), k) * from
        };
        // The wrists let go of the head of the axe late.
        let up = turned(high.up, low.up, drive.powf(1.15));
        let edge = {
            let (from, to) = (high.up.normalize(), low.up.normalize());
            from.cross(to).normalize_or(Vec3::X).cross(up)
        };
        let pry = Vec3::new(0., 0.030 * pries + 0.006 * rings, -0.015 * pries);
        let grip = (grip + pry + Vec3::new(0., 0.05, 0.03) * lifts).lerp(self.ready.grip, back);
        let up = up + Vec3::Y * (0.10 * pries + 0.035 * rings);
        let up = turned(up, self.ready.up, back);
        let edge = edge
            .lerp(Vec3::Z, back)
            .reject_from(up)
            .normalize_or(Vec3::Z);
        // All that is in front of somebody stout moves the whole axe on, but
        // no further than arms are long.
        let on = m.ahead(0.08, grip.y).min((0.47 - grip.z).max(0.));
        let grip = grip + Vec3::Z * on;

        // A fist closes about the haft with it across the palm, a bit aslant.
        let (sin, cos) = 0.347_f32.sin_cos();
        for (k, hand) in a.hands.iter_mut().enumerate() {
            let x = bone::sign(k);
            let at = grip - up * Self::APART * k as f32;
            // The upper hand says where the edge looks. The lower one takes
            // the haft from its own side, as its arm comes to it.
            let round = if k == 0 {
                edge
            } else {
                let comes = (at - Vec3::new(0.19, 1.36, 0.)).normalize_or_zero();
                (comes + 0.25 * edge).reject_from(up).normalize_or(edge)
            };
            let along = round * cos + up * sin;
            let thumb = up * cos - round * sin;
            let palm = if k == 0 {
                thumb.cross(along)
            } else {
                along.cross(thumb)
            };
            let elbow = Vec3::new(
                x * lerp(0.62, 0.80, raised),
                -0.70,
                lerp(0.05, 0.20, raised),
            );
            *hand =
                Hold::On(Contact::free(at, along, palm).elbow(elbow.x, elbow.y, elbow.z, 0.7));
        }
        a.digits = [Digits::fist(); 2];
        Pace {
            head: [0., 0.40],
            trunk: [0., 0.36],
            hips: [0., 0.38],
            hands: [[0., Self::HIGH], [0., Self::HIGH]],
        }
    }
}

/// The rest places of a hand, for one hand laid on the other.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    pub palm: [crate::rig::Palm; 2],
    pub wrist: [Vec3; 2],
}

impl Hands {
    pub fn of(s: &crate::rig::Skeleton) -> Self {
        Self {
            palm: s.palm,
            wrist: [s.at(0, bone::HAND), s.at(1, bone::HAND)],
        }
    }
}

/// The body answering a laugh.
pub fn shake_laugh(b: &Beat, size: f32, sh: &mut Shake) {
    let p = b.push * size;
    let empty = (0.75 - b.lungs) * b.hold.min(1.) * size;
    let up = b.gasp * size;
    // The belly pulls the ribs down and forward, the shoulders jump, the
    // head follows a moment later through the neck.
    sh.waist.x += 0.050 * p + 0.050 * empty - 0.045 * up;
    sh.chest.x += 0.060 * p + 0.070 * empty - 0.080 * up;
    sh.pelvis.x -= 0.022 * p;
    sh.head.x += 0.045 * p - 0.030 * up - 0.03 * empty;
    sh.shift.y += -0.004 * p + 0.007 * up;
    sh.shift.z -= 0.006 * p;
    for g in &mut sh.girdle {
        g[0] += 0.115 * p + 0.080 * up - 0.02 * empty;
        g[1] += 0.050 * p - 0.040 * up;
    }
    for a in &mut sh.arms {
        a[0] += 0.05 * p;
        a[1] += 0.10 * p;
    }
}

/// The body answering a sob.
pub fn shake_sob(b: &Beat, size: f32, sh: &mut Shake) {
    let (p, up) = (b.push * size, b.gasp * size);
    let empty = (0.6 - b.lungs) * b.hold * size;
    sh.waist.x += 0.045 * p + 0.040 * empty - 0.020 * up;
    sh.chest.x += 0.055 * p + 0.085 * empty - 0.055 * up;
    sh.head.x += 0.030 * p + 0.012 * b.shiver * size - 0.050 * up;
    sh.shift.y += 0.005 * up - 0.004 * p;
    for (k, g) in sh.girdle.iter_mut().enumerate() {
        let own = if k == 0 { 1. } else { 0.86 };
        g[0] += own * (0.110 * up + 0.040 * p + 0.012 * b.shiver * size);
        g[1] += 0.030 * p;
    }
}

/// Puts a person into an act at `t` seconds. `a` comes in as they would stand
/// anyway.
pub fn play(act: Act, t: f32, w: &Who, h: &Hands, a: &mut Aim, sh: &mut Shake) -> Moment {
    let g = w.strength;
    let seed = w.seed;
    let u = |k: u64| unit(seed, 100 + k);
    let k = w.hand;
    let o = 1 - k;
    let lead = Side {
        m: w.marks,
        k,
        x: bone::sign(k),
    };
    let other = Side {
        m: w.marks,
        k: o,
        x: bone::sign(o),
    };
    // Which way they turn or lean when they do.
    let way = if u(1) < 0.5 { -1. } else { 1. };
    let drift = |key: u64, rate: f32| wander(seed, 500 + key, w.clock, rate);
    let both = [
        Side {
            m: w.marks,
            k: 0,
            x: -1.,
        },
        Side {
            m: w.marks,
            k: 1,
            x: 1.,
        },
    ];
    a.first = k;
    let over;
    // The usual relaxed arm at the side.
    let hang = Hold::Hang(Hang::default());
    let (step, pace) = match act {
        Act::Chuckle => {
            let l = act.laugh(w.own, seed, g);
            let ends = l.map_or(2.5, |l| l.ends());
            if let Some(l) = l {
                shake_laugh(&l.at(t), 0.75 + 0.35 * g, sh);
            }
            over = t > ends + 0.9;
            let (s, x) = moment(t, &[0., ends * 0.75]);
            let _ = x;
            if s == 0 {
                a.bend(-0.05 - 0.05 * g).lean(0.04 * way);
                a.head += Vec3::new(-0.10, 0.06 * way, 0.07 * way);
                a.weight = 0.5 * way;
                if u(2) < 0.55 {
                    a.hands[k] = Hold::On(lead.heart().gap(0.006));
                    a.digits[k] = Digits::cup();
                }
            } else {
                a.bend(0.03);
                a.head += Vec3::new(0.08, -0.08 * way, -0.04 * way);
                a.shrug(-0.02, 0.);
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.55)
                } else {
                    Pace::of(0.8)
                },
            )
        }
        Act::CoverMouth => {
            let l = act.laugh(w.own, seed, g);
            let ends = l.map_or(3., |l| l.ends());
            if let Some(l) = l {
                shake_laugh(&l.at(t), 0.62 + 0.30 * g, sh);
            }
            over = t > ends + 1.3;
            let (s, x) = moment(t, &[0., ends - 0.35, ends + 0.55]);
            let turned = 0.16 * lead.x * (0.7 + 0.6 * u(3));
            match s {
                0 => {
                    // Turns a little away and hides the laugh behind a hand.
                    a.bend(0.13 + 0.06 * g).twist(-turned).lean(0.05 * lead.x);
                    a.shrug(0.10 + 0.06 * g, 0.10);
                    a.head += Vec3::new(0.12, -0.05 * lead.x, 0.13 * lead.x);
                    a.look = 0.66 + 0.1 * drift(1, 0.4);
                    a.weight = -0.55 * lead.x;
                    a.knees -= 0.05;
                    a.hands[k] = Hold::On(if u(4) < 0.6 {
                        lead.mouth()
                    } else {
                        lead.lips()
                    });
                    a.digits[k] = Digits::cup();
                    if u(5) < 0.62 {
                        a.hands[o] = Hold::On(other.belly().elbow(other.x * 0.8, -0.6, 0.05, 0.6));
                        a.digits[o] = Digits::loose().lerp(&Digits::cup(), 0.5);
                    } else {
                        a.hang(o, |h| {
                            h.elbow = 0.7;
                            h.inward = 0.5;
                            h.forward = 0.12;
                        });
                    }
                }
                1 => {
                    // The hand sinks to the collar, the smile comes out.
                    a.bend(0.05).twist(-0.5 * turned);
                    a.head += Vec3::new(0.04, 0., 0.09 * lead.x);
                    a.shrug(0.03, 0.05);
                    a.weight = -0.4 * lead.x;
                    let spot = w.marks.throat.by(lead.x * 0.03, -0.035, 0.);
                    a.hands[k] = Hold::On(
                        lead.on(spot, lead.v(-0.85, 0.45, 0.), Touch::Pads)
                            .gap(0.004)
                            .elbow(lead.x * 0.6, -0.8, 0.05, 0.6),
                    );
                    a.digits[k] = Digits::cup();
                }
                _ => {}
            }
            let _ = x;
            let pace = match s {
                0 => Pace::of(0.62)
                    .hand(k, 0.03, 0.46)
                    .hand(o, 0.14, 0.62)
                    .head(0., 0.5),
                1 => Pace::of(0.75).hand(k, 0.05, 0.62),
                _ => Pace::of(0.95),
            };
            (s, pace)
        }
        Act::HoldBelly => {
            let l = act.laugh(w.own, seed, g);
            let ends = l.map_or(4., |l| l.ends());
            if let Some(l) = l {
                shake_laugh(&l.at(t), 1.05 + 0.35 * g, sh);
            }
            over = t > ends + 1.5;
            let swing = 1.25 + 0.5 * u(3);
            let (s, x) = moment(t, &[0., swing, ends - 0.5, ends + 0.7]);
            a.weight = 0.25 * way;
            match s {
                0 => {
                    // Thrown back by it.
                    a.bend(-0.20 - 0.10 * g).lean(0.06 * way);
                    a.shift.z += 0.02;
                    a.head += Vec3::new(-0.30 - 0.12 * g, 0.08 * way, 0.05 * way);
                    a.look = 0.25;
                    a.shrug(0.05, -0.06);
                    a.hands[k] = Hold::On(lead.belly());
                    a.digits[k] = Digits::flat();
                    a.hang(o, |h| {
                        h.out = 0.28;
                        h.elbow = 0.75;
                        h.roll = -0.1;
                        h.forward = 0.10;
                    });
                    a.digits[o] = Digits::offer();
                }
                1 => {
                    // And forward again, both arms round the belly.
                    a.bend(0.24 + 0.14 * g).lean(-0.05 * way).twist(0.08 * way);
                    a.head += Vec3::new(0.10 + 0.05 * drift(2, 0.5), -0.06 * way, -0.08 * way);
                    a.look = 0.45;
                    a.shrug(0.08, 0.12);
                    a.shift.y -= 0.02 * g;
                    a.hands[k] = Hold::On(lead.belly());
                    a.hands[o] = Hold::On(Contact {
                        spot: other.belly().spot.by(other.x * 0.035, 0.055, 0.),
                        ..other.belly()
                    });
                    a.digits = [Digits::cup(); 2];
                }
                2 => {
                    // Straightens, wipes an eye.
                    a.bend(0.02).lean(0.03 * way);
                    a.head += Vec3::new(0.07, 0.10 * lead.x, 0.06 * lead.x);
                    a.look = 0.6;
                    let wipe = smooth((x - 0.55) / 0.5);
                    a.hands[k] = Hold::On(lead.tear(k, wipe));
                    a.digits[k] = Digits::pinch().lerp(&Digits::point(), 0.35);
                    a.hands[o] = Hold::On(other.belly());
                    a.digits[o] = Digits::flat();
                }
                _ => {}
            }
            let pace = match s {
                0 => Pace::of(0.58)
                    .trunk(0., 0.52)
                    .head(0.04, 0.55)
                    .hand(k, 0.10, 0.55)
                    .hand(o, 0.05, 0.6),
                1 => Pace::of(0.72)
                    .trunk(0., 0.7)
                    .head(0.10, 0.7)
                    .hand(o, 0.10, 0.62),
                2 => Pace::of(0.95).hand(k, 0.10, 0.62),
                _ => Pace::of(1.05),
            };
            (s, pace)
        }
        Act::DoubleOver => {
            let l = act.laugh(w.own, seed, g);
            let ends = l.map_or(4., |l| l.ends());
            if let Some(l) = l {
                shake_laugh(&l.at(t), 1.0 + 0.35 * g, sh);
            }
            over = t > ends + 1.4;
            let (s, x) = moment(t, &[0., 0.42, ends - 0.6, ends + 0.5]);
            match s {
                0 => {
                    // One burst upright before it folds them.
                    a.bend(-0.08);
                    a.head += Vec3::new(-0.14, 0., 0.);
                    a.shrug(0.08, 0.);
                    a.hands[o] = Hold::On(other.belly());
                    a.digits[o] = Digits::flat();
                }
                1 => {
                    a.bend(0.62 + 0.22 * g)
                        .twist(-0.10 * lead.x)
                        .lean(-0.05 * lead.x);
                    a.shift.y -= 0.055 + 0.03 * g;
                    a.head += Vec3::new(
                        0.10 + 0.06 * drift(3, 0.6),
                        0.10 * drift(4, 0.4),
                        0.05 * lead.x,
                    );
                    a.look = 0.12;
                    a.shrug(0.12, 0.08);
                    a.weight = 0.35 * lead.x;
                    // Holds itself up on a thigh.
                    a.hands[k] = Hold::On(lead.thigh());
                    a.digits[k] = Digits::flat().lerp(&Digits::splay(), 0.4);
                    a.hands[o] = Hold::On(other.belly());
                    a.digits[o] = Digits::cup();
                    a.first = o;
                }
                2 => {
                    // Comes up for air, a knuckle to the eye.
                    a.bend(0.10).lean(0.04 * lead.x);
                    a.head += Vec3::new(0.02, 0.08 * lead.x, 0.10 * lead.x);
                    a.look = 0.7;
                    a.weight = -0.3 * lead.x;
                    a.hands[k] = Hold::On(lead.tear(k, smooth((x - 0.55) / 0.45)));
                    a.digits[k] = Digits::pinch().lerp(&Digits::point(), 0.35);
                    a.hands[o] = Hold::On(other.belly());
                    a.digits[o] = Digits::flat();
                }
                _ => {}
            }
            let pace = match s {
                0 => Pace::of(0.40),
                1 => Pace::of(0.80)
                    .trunk(0., 0.75)
                    .hips(0., 0.7)
                    .head(0.05, 0.8)
                    .hand(k, 0.12, 0.62),
                2 => Pace::of(1.05)
                    .trunk(0., 1.)
                    .head(0.18, 0.95)
                    .hand(k, 0.22, 0.75),
                _ => Pace::of(1.0),
            };
            (s, pace)
        }
        Act::HideFace => {
            let hold = 6.5 + 3. * u(6);
            over = t > hold + 3.2;
            let (s, x) = moment(t, &[0., 0.34, hold, hold + 1.9]);
            a.weight = 0.45 * way;
            a.knees = -0.03;
            match s {
                0 => {
                    // The breath catches and the head goes down.
                    a.bend(0.06);
                    a.head += Vec3::new(0.24, 0.08 * way, 0.05 * way);
                    a.look = 0.2;
                    a.shrug(0.12, 0.10);
                }
                1 => {
                    let deep = 0.05 * drift(5, 0.16) + 0.04 * drift(6, 0.4);
                    a.bend(0.26 + 0.10 * g + deep)
                        .lean(0.04 * way + 0.03 * drift(7, 0.15));
                    a.head += Vec3::new(
                        0.40 + 0.10 * g + deep,
                        0.05 * way + 0.05 * drift(8, 0.2),
                        0.06 * way,
                    );
                    a.look = 0.;
                    a.shrug(0.16, 0.26);
                    a.shift.y -= 0.012;
                    for (i, side) in both.iter().enumerate() {
                        let mut c = side.face();
                        // The hands move over the face a little, not as one.
                        let up = 0.006 * drift(10 + i as u64, 0.35);
                        c.spot = c.spot.by(0., up, 0.);
                        a.hands[i] = Hold::On(c);
                        a.digits[i] = Digits::cup();
                    }
                }
                2 => {
                    // The hands slip down off wet cheeks.
                    a.bend(0.14).lean(0.03 * way);
                    a.head += Vec3::new(0.20, 0.10 * way, 0.05 * way);
                    a.look = 0.35;
                    a.shrug(0.08, 0.14);
                    let down = smooth(x / 1.3);
                    for (i, side) in both.iter().enumerate() {
                        let mut c = side.cheek();
                        c.spot = c.spot.by(0., -0.022 * down, 0.);
                        a.hands[i] = Hold::On(c);
                        a.digits[i] = Digits::flat();
                    }
                }
                _ => {
                    a.head += Vec3::new(0.14, 0.08 * way, 0.);
                    a.bend(0.08);
                }
            }
            let pace = match s {
                0 => Pace::of(0.42),
                1 => Pace::of(0.9)
                    .hand(k, 0., 0.58)
                    .hand(o, 0.10 + 0.08 * u(7), 0.66)
                    .trunk(0., 1.0)
                    .head(0., 0.75),
                2 => Pace::of(1.1),
                _ => Pace::of(1.3),
            };
            (s, pace)
        }
        Act::HideEyes => {
            let hold = 5.5 + 3. * u(6);
            over = t > hold + 2.;
            let (s, _) = moment(t, &[0., hold]);
            a.weight = -0.55 * lead.x;
            if s == 0 {
                a.bend(0.16 + 0.03 * drift(5, 0.2))
                    .twist(0.14 * lead.x)
                    .lean(0.05 * lead.x);
                a.head += Vec3::new(0.30, 0.18 * lead.x, 0.10 * lead.x);
                a.look = 0.;
                a.shrug(0.10, 0.18);
                a.hands[k] = Hold::On(lead.eyes());
                a.digits[k] = Digits::cup();
                a.hands[o] = Hold::On(Contact {
                    spot: other.belly().spot.by(-other.x * 0.055, 0.055, -0.008),
                    ..other.belly()
                });
                a.digits[o] = Digits::cup();
            } else {
                a.bend(0.08);
                a.head += Vec3::new(0.14, 0.08 * lead.x, 0.);
                a.look = 0.5;
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.95).hand(k, 0.04, 0.68).hand(o, 0.16, 0.8)
                } else {
                    Pace::of(1.2)
                },
            )
        }
        Act::WipeTears => {
            // One cheek, a rest, then the other.
            let (s, x) = moment(t, &[0., 0.55, 1.9, 3.6, 4.8]);
            over = t > 6.;
            a.bend(0.10).lean(0.04 * way);
            a.head += Vec3::new(0.24, 0.12 * way, 0.05 * way);
            a.look = 0.25;
            a.shrug(0.05, 0.12);
            a.weight = 0.5 * way;
            let brush = |side: &Side, a: &mut Aim, x: f32| {
                a.hands[side.k] = Hold::On(side.tear(side.k, smooth((x - 0.45) / 0.6)));
                a.digits[side.k] = Digits::loose().lerp(&Digits::flat(), 0.5);
                a.head.y -= 0.06 * side.x;
            };
            match s {
                1 => brush(&lead, a, x),
                3 => brush(&other, a, x),
                _ => {}
            }
            let pace = match s {
                0 => Pace::of(0.7),
                1 => Pace::of(0.8).hand(k, 0., 0.52),
                3 => Pace::of(0.8).hand(o, 0., 0.56),
                _ => Pace::of(0.95),
            };
            (s, pace)
        }
        Act::CrouchCrying | Act::CrouchShy => {
            let crying = act == Act::CrouchCrying;
            // Some lay their arms over their knees and their face on them,
            // others have their elbows on the knees and hold their face.
            let folded = crying && u(9) < 0.6;
            let down = if crying {
                9.2 + 3. * u(6)
            } else {
                4.4 + 1.8 * u(6)
            };
            let peek = if crying {
                [4.0 + 0.9 * u(8), 6.7 + 1.1 * u(8)]
            } else {
                [2.5 + 0.5 * u(8), 3.55 + 0.6 * u(8)]
            };
            let (s, x) = moment(t, &[0., 0.60, peek[0], peek[1], down, down + 0.95]);
            over = t > down + 3.0;
            a.knees = 0.02;
            let hide = |a: &mut Aim, low: f32| {
                for (i, side) in both.iter().enumerate() {
                    let mut c = side.face();
                    let slip = 0.005 * drift(10 + i as u64, 0.4);
                    c.spot = c
                        .spot
                        .by(side.x * 0.004 * low, slip - 0.046 * low, 0.004 * low);
                    a.hands[i] = Hold::On(c.elbow(side.x * 0.42, -0.80, 0.45, 0.9));
                    a.digits[i] = Digits::cup();
                }
            };
            // While the face lies on them the elbows are out to the sides.
            let lay = |a: &mut Aim, bowed: bool| {
                for (i, side) in both.iter().enumerate() {
                    let c = if bowed {
                        side.before_knees()
                    } else {
                        side.knees()
                    };
                    let over = if i == k { 0.042 } else { 0. };
                    a.hands[i] = Hold::On(c.gap(0.004 + over));
                    a.digits[i] = Digits::loose();
                }
            };
            let squat = |a: &mut Aim| {
                a.shift.y -= 0.56;
                a.shift.z += 0.015;
                if folded {
                    a.pelvis.x += 0.26;
                    a.waist.x += 0.50;
                    a.chest.x += 0.40;
                    a.shrug(0.16, 0.30);
                } else {
                    a.pelvis.x -= 0.02;
                    a.waist.x += 0.38;
                    a.chest.x += 0.28;
                    a.shrug(0.12, 0.26);
                }
                a.weight = 0.12 * way;
                a.toward = 0.4;
                a.feet = [
                    Vec2::new(-0.095, -0.015),
                    Vec2::new(0.095, 0.045 * way + 0.01),
                ];
                a.turns = [-0.12, 0.12];
            };
            match s {
                0 => {
                    // A start: shoulders up, hands flying to the face.
                    a.bend(-0.02);
                    a.head += Vec3::new(0.10, 0.10 * way, 0.);
                    a.shrug(0.20, 0.12);
                    a.look = 0.4;
                    for (i, side) in both.iter().enumerate() {
                        a.hands[i] = Hold::On(side.cheek().gap(0.03));
                        a.digits[i] = Digits::flat();
                    }
                }
                1 | 3 => {
                    squat(a);
                    let rock = 0.03 * drift(5, 0.3);
                    a.waist.x += rock;
                    let bow = if folded { 0.34 } else { 0.52 };
                    a.head += Vec3::new(bow + rock, 0.06 * way, 0.05 * way);
                    a.look = 0.;
                    if folded { lay(a, true) } else { hide(a, 0.) }
                }
                2 => {
                    // Looks up to see if anyone is still there.
                    squat(a);
                    a.look = 0.85;
                    if folded {
                        a.waist.x -= 0.16;
                        a.chest.x -= 0.10;
                        a.head += Vec3::new(-0.06, 0.05 * way, 0.10 * way);
                        lay(a, false);
                        if (0.75..1.95).contains(&x) {
                            // The back of a hand along the wet cheek.
                            a.hands[k] = Hold::On(lead.tear(k, smooth((x - 1.0) / 0.6)));
                            a.digits[k] = Digits::loose().lerp(&Digits::flat(), 0.5);
                        }
                    } else {
                        a.waist.x -= 0.10;
                        a.head += Vec3::new(0.05, 0.05 * way, 0.07 * way);
                        hide(a, 1.);
                    }
                }
                4 => {
                    // Up again: hips first, hands on the thighs.
                    a.shift.y -= 0.24;
                    a.pelvis.x += 0.34;
                    a.waist.x += 0.34;
                    a.chest.x += 0.16;
                    a.head += Vec3::new(0.12, 0.06 * way, 0.04 * way);
                    a.look = 0.2;
                    a.weight = 0.25 * way;
                    a.shrug(0.12, 0.10);
                    a.feet = [
                        Vec2::new(-0.095, -0.015),
                        Vec2::new(0.095, 0.045 * way + 0.01),
                    ];
                    a.turns = [-0.12, 0.12];
                    a.hands[o] = Hold::On(other.thigh());
                    a.digits[o] = Digits::flat();
                    if crying {
                        a.hands[k] = Hold::On(lead.cheek());
                        a.digits[k] = Digits::flat();
                    } else {
                        a.hands[k] = Hold::On(lead.thigh());
                        a.digits[k] = Digits::flat();
                    }
                }
                _ => {
                    a.bend(0.08).twist(0.10 * way);
                    a.head += Vec3::new(0.18, 0.14 * way, 0.06 * way);
                    a.look = 0.45;
                    a.shrug(0.06, 0.10);
                    a.weight = 0.4 * way;
                    a.hands[k] = Hold::On(lead.cheek());
                    a.digits[k] = Digits::flat();
                }
            }
            let pace = match s {
                0 => Pace::of(0.55).hand(k, 0.02, 0.54).hand(o, 0.06, 0.56),
                1 => Pace {
                    head: [0., 0.85],
                    trunk: [0.03, 1.05],
                    hips: [0.05, 1.1],
                    // The hands stay with the face until the knees are near.
                    hands: if folded {
                        [[0.62, 0.72], [0.52, 0.70]]
                    } else {
                        [[0.02, 0.75], [0.06, 0.80]]
                    },
                },
                2 if folded && x < 0.75 => Pace::of(1.0).hand(k, 0., 0.7).hand(o, 0.08, 0.7),
                2 if crying => Pace::of(0.9).hand(k, 0., 0.62).hand(o, 0.08, 0.7),
                2 => Pace::of(0.75).hand(k, 0., 0.5).hand(o, 0.08, 0.55),
                3 => Pace::of(if crying { 0.75 } else { 0.45 }),
                4 => Pace {
                    head: [0.08, 1.0],
                    trunk: [0., 0.95],
                    hips: [0.05, 1.2],
                    hands: [[0.02, 0.60], [0.10, 0.62]],
                },
                _ => Pace {
                    head: [0.22, 1.2],
                    trunk: [0.05, 1.25],
                    hips: [0., 1.15],
                    hands: [[0.25, 1.0], [0.32, 0.95]],
                },
            };
            let s = if s == 2 && folded {
                20 + u32::from(x > 0.75) + u32::from(x > 1.95)
            } else {
                s
            };
            (s, pace)
        }
        Act::AlmostSlap => {
            // Anger gathers, the hand flies back, starts, and is held.
            let [raise, swing, held, drop] = slap(seed);
            let (s, x) = moment(t, &[0., raise, swing, held, drop]);
            over = t > drop + 1.5;
            let sx = lead.x;
            // Where the cheek it is meant for would be.
            let face = w.other.unwrap_or(Vec3::new(0., 1.60, 0.95));
            let far = Vec2::new(face.x, face.z).length();
            let step_in = (far - 0.66).clamp(0., 0.52);
            // Never further than an arm that is still bent.
            let face = Vec3::new(face.x, face.y.clamp(1.42, 1.72), face.z.min(step_in + 0.66));
            let trembling = |rate: f32, key: u64| wander(seed, 700 + key, w.clock, rate);
            a.feet = [Vec2::new(-0.13, 0.), Vec2::new(0.13, 0.)];
            match s {
                0 => {
                    // Shaking with it, fists closing.
                    a.bend(0.07);
                    a.neck.x += 0.12;
                    a.head += Vec3::new(0.04, 0., 0.03 * way);
                    a.look = 1.;
                    a.shrug(0.10 + 0.02 * trembling(7., 1), 0.03);
                    a.toward = 0.5;
                    for i in 0..2 {
                        a.hang(i, |h| {
                            h.elbow = 0.55 + 0.02 * trembling(8., 2 + i as u64);
                            h.out = 0.14;
                            h.roll = 0.75;
                        });
                        a.digits[i] = Digits::fist();
                    }
                }
                1 => {
                    // Wound up: the whole body turns away behind the hand.
                    a.feet[o] = Vec2::new(other.x * 0.12, 0.20);
                    a.feet[k] = Vec2::new(sx * 0.15, -0.14);
                    a.travel = Vec2::new(0., 0.72 * step_in);
                    a.twist(0.62 * sx).lean(-0.08 * sx).bend(-0.03);
                    a.weight = 0.55 * sx;
                    a.neck.x += 0.06;
                    a.look = 1.;
                    a.girdle[k] = [0.10, -0.24];
                    a.girdle[o] = [0.02, 0.14];
                    let shake =
                        0.006 * Vec3::new(trembling(8.5, 5), trembling(8.1, 6), trembling(7.7, 7));
                    a.hands[k] = Hold::On(Contact {
                        spot: Spot {
                            bone: bone::CHEST,
                            at: Vec3::new(sx * 0.42, 1.575, -0.10) + shake,
                            out: Vec3::new(sx * 0.55, -0.10, -0.83).normalize(),
                        },
                        ..lead
                            .air(0., 0., 0., Vec3::new(0.12, 0.93, -0.30), Vec3::Z)
                            .elbow(sx * 0.95, -0.10, -0.40, 1.6)
                    });
                    a.digits[k] = Digits::flat().lerp(&Digits::splay(), 0.35);
                    a.hang(o, |h| {
                        h.elbow = 0.95;
                        h.forward = 0.35;
                        h.out = 0.20;
                        h.inward = 0.35;
                        h.roll = 0.7;
                    });
                    a.digits[o] = Digits::fist().lerp(&Digits::loose(), 0.35);
                }
                2 => {
                    // It comes round, and stops a hand short of the face.
                    a.feet[o] = Vec2::new(other.x * 0.12, 0.20 - 0.28 * step_in);
                    a.feet[k] = Vec2::new(sx * 0.14, -0.12);
                    a.travel = Vec2::new(0., step_in);
                    a.twist(-0.16 * sx).bend(0.10).lean(0.03 * sx);
                    a.weight = -0.55 * sx;
                    a.neck.x += 0.05;
                    a.look = 1.;
                    a.girdle[k] = [0.12, 0.16];
                    let ease = (-x * 1.1).exp();
                    let shake = (0.005 + 0.010 * ease)
                        * Vec3::new(trembling(9.2, 5), trembling(8.6, 6), trembling(8.1, 7));
                    let cheek = face + Vec3::new(sx * 0.215, -0.035, -0.035);
                    a.hands[k] = Hold::On(Contact {
                        spot: Spot {
                            bone: OPEN,
                            at: cheek + shake,
                            out: Vec3::new(sx * 0.94, 0.02, -0.34).normalize(),
                        },
                        along: Vec3::new(-sx * 0.05, 0.80, 0.60),
                        with: Touch::Palm,
                        gap: 0.,
                        lift: 0.,
                        elbow: Vec3::new(sx * 0.70, -0.70, -0.10),
                        firm: 1.0,
                    });
                    a.digits[k] = Digits::flat().lerp(&Digits::splay(), 0.55 * ease + 0.15);
                    a.hang(o, |h| {
                        h.elbow = 0.75;
                        h.forward = -0.20;
                        h.out = 0.18;
                        h.roll = 0.7;
                    });
                    a.digits[o] = Digits::fist();
                }
                3 => {
                    // The hand closes on itself and is pulled down.
                    a.travel = Vec2::new(0., 0.9 * step_in);
                    a.feet[o] = Vec2::new(other.x * 0.12, 0.14);
                    a.twist(0.16 * sx).bend(0.05);
                    a.head += Vec3::new(0.12, 0.30 * sx, 0.);
                    a.look = 0.45;
                    a.shrug(0.10, 0.06);
                    a.hands[k] = Hold::On(
                        lead.air(
                            0.15,
                            1.20,
                            0.26,
                            Vec3::new(-0.55, 0.45, 0.70),
                            Vec3::new(-0.8, -0.5, 0.1),
                        )
                        .elbow(sx * 0.6, -0.8, -0.2, 0.8),
                    );
                    a.digits[k] = Digits::fist();
                    a.digits[o] = Digits::fist();
                }
                _ => {
                    // Turns away, breathing hard.
                    a.travel = Vec2::new(0., 0.45 * step_in);
                    a.twist(0.34 * sx).bend(0.05);
                    a.head += Vec3::new(0.14, 0.34 * sx, 0.);
                    a.look = 0.1;
                    a.shrug(0.05, 0.02);
                    a.weight = 0.5 * sx;
                    a.hang(k, |h| {
                        h.elbow = 0.45;
                        h.roll = 0.7;
                    });
                    a.digits = [Digits::fist(); 2];
                }
            }
            let pace = match s {
                0 => Pace::of(0.45),
                // Hips, ribs, then the hand: a throw starts from the ground.
                1 => Pace {
                    head: [0., 0.4],
                    trunk: [0., 0.44],
                    hips: [0., 0.42],
                    hands: if k == 0 {
                        [[0.02, 0.46], [0.02, 0.5]]
                    } else {
                        [[0.02, 0.5], [0.02, 0.46]]
                    },
                },
                2 => Pace {
                    head: [0., 0.3],
                    trunk: [0.02, 0.26],
                    hips: [0., 0.24],
                    hands: if k == 0 {
                        [[0.055, 0.24], [0.02, 0.3]]
                    } else {
                        [[0.02, 0.3], [0.055, 0.24]]
                    },
                },
                3 => Pace::of(0.7).hand(k, 0.04, 0.62).head(0.12, 0.6),
                _ => Pace::of(0.95),
            };
            (s, pace)
        }
        Act::Fists => {
            // Draws itself up over a breath, then leans into it; now and then
            // the fists come down on nothing.
            let last = 4.2 + 1.8 * u(6);
            let (s, x) = moment(t, &[0., 0.62, last]);
            over = t > last + 0.8;
            let tremble = |key: u64| wander(seed, 700 + key, w.clock, 7.5) * g;
            a.neck.x += 0.12;
            a.look = 1.;
            a.feet = [Vec2::new(-0.150, 0.), Vec2::new(0.150, 0.06 * way)];
            // Some hold their arms stiff at their sides, others at the waist.
            let low = u(5) < 0.42;
            let elbow = |i: u64| if low { 0.34 } else { 1.22 + 0.14 * u(3 + i) };
            match s {
                0 => {
                    a.bend(-0.05);
                    a.head += Vec3::new(-0.02, 0., 0.02 * way);
                    a.shrug(0.20 + 0.05 * g, -0.05);
                    a.shift.y += 0.006;
                    a.toward = 0.3;
                    for i in 0..2 {
                        a.hang(i, |h| {
                            h.elbow = 0.6 * elbow(i as u64);
                            h.out = 0.20;
                            h.forward = -0.10;
                            h.roll = 0.80;
                            h.wrist = [0.16, 0.];
                        });
                        a.digits[i] = Digits::fist();
                    }
                }
                1 => {
                    let every = 1.35 + 0.5 * u(7);
                    let p = (x / every).fract() * every;
                    let blow = swell(p, 0.55, 0.13, 0.72, 0.42) * if low { 0.7 } else { 1. };
                    a.bend(0.13 + 0.07 * g + 0.035 * blow);
                    a.head += Vec3::new(0.05 + 0.030 * blow + 0.006 * tremble(1), 0., 0.03 * way);
                    a.shrug(0.15 + 0.012 * tremble(2) - 0.05 * blow, 0.10);
                    a.shift.y -= 0.018 + 0.008 * blow;
                    a.toward = 0.75;
                    a.travel = Vec2::new(0., 0.12 * g);
                    for i in 0..2 {
                        a.hang(i, |h| {
                            h.elbow = elbow(i as u64) + 0.025 * tremble(3 + i as u64) - 0.34 * blow;
                            h.out = 0.21 + 0.008 * tremble(5 + i as u64);
                            h.forward = if low { -0.16 } else { -0.24 + 0.12 * blow };
                            h.roll = if low { 0.95 } else { 0.10 };
                            h.wrist = [0.14, 0.05];
                            h.inward = 0.10;
                        });
                        a.digits[i] = Digits::fist();
                    }
                }
                _ => {
                    // It goes out of the shoulders before it leaves the hands.
                    a.bend(0.03);
                    a.shrug(0.02, 0.04);
                    a.head += Vec3::new(0.05, 0.08 * way, 0.);
                    a.digits.fill(Digits::fist().lerp(&Digits::loose(), 0.6));
                }
            }
            (s, Pace::of([0.45, 0.42, 0.9][s as usize]))
        }
        Act::Point => {
            let (s, x) = moment(t, &[0., 0.36, 3.2]);
            over = t > 4.;
            let sx = lead.x;
            a.feet = [Vec2::new(-0.13, 0.), Vec2::new(0.13, 0.)];
            match s {
                0 => {
                    a.twist(0.25 * sx).bend(0.02);
                    a.hands[k] = Hold::On(lead.air(
                        0.20,
                        1.34,
                        0.20,
                        Vec3::new(-0.1, 0.65, 0.75),
                        Vec3::new(-0.75, -0.55, 0.3),
                    ));
                    a.digits[k] = Digits::point();
                }
                1 => {
                    // Jabs on the words, from the shoulder.
                    let beat = 0.62 + 0.2 * u(4);
                    let p = (x / beat).fract();
                    let jab = swell(p, 0., 0.22, 0.30, 0.6);
                    a.feet[o] = Vec2::new(other.x * 0.12, 0.17);
                    a.travel = Vec2::new(0., 0.12 * g);
                    a.twist(-0.14 * sx - 0.05 * sx * jab)
                        .bend(0.12 + 0.035 * jab);
                    a.weight = -0.35 * sx;
                    a.neck.x += 0.08;
                    a.head += Vec3::new(0.03 * jab, 0., 0.);
                    a.look = 1.;
                    a.girdle[k] = [0.06, 0.12 + 0.05 * jab];
                    a.hands[k] = Hold::On(
                        lead.air(
                            0.10,
                            1.355 - 0.02 * jab,
                            0.43 + 0.05 * jab,
                            Vec3::new(-0.10, 0.10 + 0.22 * (1. - jab), 1.),
                            Vec3::new(-0.45, -0.88, 0.1),
                        )
                        .elbow(sx * 0.65, -0.75, -0.1, 0.8),
                    );
                    a.digits[k] = Digits::point();
                    a.hang(o, |h| {
                        h.elbow = 0.6;
                        h.forward = -0.12;
                        h.out = 0.14;
                        h.roll = 0.75;
                    });
                    a.digits[o] = Digits::fist();
                }
                _ => {
                    a.digits[o] = Digits::fist();
                }
            }
            let pace = match s {
                0 => Pace::of(0.36),
                1 => Pace::of(0.36).hand(k, 0.03, 0.28),
                _ => Pace::of(0.7),
            };
            (s, pace)
        }
        Act::HandsOnHips | Act::ChinUp => {
            let proud = act == Act::ChinUp;
            over = t > 5. + 2. * u(6);
            a.weight = 0.6 * way;
            let one = proud && u(3) < 0.5;
            a.bend(if proud { -0.09 } else { 0.03 }).lean(0.04 * way);
            a.shrug(if proud { -0.03 } else { 0.05 }, -0.10);
            a.head += if proud {
                Vec3::new(-0.13, 0.05 * way, 0.05 * way)
            } else {
                Vec3::new(
                    0.03,
                    0.05 * (TAU * t * 0.55).sin() * swell(t, 1., 0.3, 2.6, 0.4),
                    0.07 * way,
                )
            };
            a.look = if proud { 0.75 } else { 0.95 };
            a.feet = [Vec2::new(-0.12, 0.), Vec2::new(0.12, 0.)];
            for (i, side) in both.iter().enumerate() {
                if one && i == o {
                    a.hands[i] = hang;
                    continue;
                }
                a.hands[i] = Hold::On(side.hip());
                a.digits[i] = Digits::cup();
            }
            (0, Pace::of(0.7).hand(o, 0.10 + 0.08 * u(4), 0.62))
        }
        Act::FoldArms | Act::TurnAway => {
            let away = act == Act::TurnAway;
            over = t > 6. + 2. * u(6);
            let turned = if away { 0.42 * way } else { 0.10 * way };
            a.bend(if away { 0.02 } else { -0.05 })
                .twist(turned)
                .lean(0.03 * way);
            a.weight = 0.65 * way;
            a.shrug(0.03, 0.12);
            if away {
                let (glance, _) = moment(t, &[0., 2.6, 3.7]);
                a.look = if glance == 1 { 0.8 } else { 0. };
                a.head += Vec3::new(-0.03, 0.42 * way, 0.);
            } else {
                a.head += Vec3::new(-0.04, 0.04 * way, 0.07 * way);
            }
            fold_arms(a, &lead, &other);
            let glance = u32::from(away) * moment(t, &[0., 2.6, 3.7]).0;
            (
                glance,
                if glance == 0 {
                    Pace::of(0.85).hand(k, 0., 0.7).hand(o, 0.14, 0.7)
                } else {
                    Pace::of(0.55)
                },
            )
        }
        Act::HoldCheeks => {
            over = t > 4.2 + 1.5 * u(6);
            // Turns from side to side with it, never quite looking.
            let twist = (TAU * t * (0.30 + 0.08 * u(3)) + 1.5).sin() * smooth(t / 0.8);
            a.bend(0.08).twist(0.13 * twist * way).lean(0.05 * twist);
            a.head += Vec3::new(0.17, 0.10 * way * twist, 0.10 * way);
            a.look = 0.35 + 0.35 * smooth((TAU * t * 0.22).sin() * 2. - 0.6);
            a.shrug(0.14, 0.18);
            a.knees = -0.08;
            a.turns = [0.10, -0.10];
            a.weight = 0.4 * twist;
            for (i, side) in both.iter().enumerate() {
                a.hands[i] = Hold::On(side.cheek());
                a.digits[i] = Digits::flat();
            }
            (0, Pace::of(0.7).hand(k, 0., 0.5).hand(o, 0.07, 0.54))
        }
        Act::PeekThroughHands => {
            let hide = 1.6 + 0.6 * u(3);
            let (s, _) = moment(t, &[0., hide, hide + 1.3, hide + 2.4]);
            over = t > hide + 3.4;
            a.weight = 0.4 * way;
            a.knees = -0.07;
            a.turns = [0.06, -0.06];
            if s < 3 {
                let peek = s == 1;
                a.bend(if peek { 0.10 } else { 0.20 }).lean(0.05 * way);
                a.head += Vec3::new(if peek { 0.10 } else { 0.32 }, 0.07 * way, 0.08 * way);
                a.look = if peek { 0.8 } else { 0.05 };
                a.shrug(0.17, 0.22);
                for (i, side) in both.iter().enumerate() {
                    let mut c = side.face();
                    a.digits[i] = Digits::cup();
                    if peek && i == k {
                        // Only the first two fingers part.
                        a.digits[i].spread = [0., 0.16, -0.14, -0.10, -0.08];
                        c.spot = c.spot.by(side.x * 0.004, -0.004, 0.004);
                    } else if peek {
                        c.spot = c.spot.by(side.x * 0.004, -0.040, 0.004);
                    }
                    a.hands[i] = Hold::On(c);
                }
            } else {
                a.head += Vec3::new(0.14, 0.12 * way, 0.);
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.7).hand(k, 0., 0.46).hand(o, 0.05, 0.5)
                } else {
                    Pace::of(0.5)
                },
            )
        }
        Act::RubNeck => {
            over = t > 3.4 + 1.2 * u(6);
            let sx = lead.x;
            a.bend(0.04).lean(-0.07 * sx).twist(-0.10 * sx);
            a.head += Vec3::new(0.20, -0.26 * sx, 0.10 * sx);
            a.look = 0.35;
            a.weight = -0.6 * sx;
            let rub = (TAU * t * 1.35).sin() * smooth((t - 0.6) / 0.3);
            let mut c = lead.nape();
            c.spot = c.spot.by(sx * 0.008 * rub, 0.014 * rub, 0.);
            a.hands[k] = Hold::On(c);
            a.digits[k] = Digits::cup();
            a.hang(o, |h| h.forward = 0.04);
            (0, Pace::of(0.8).hand(k, 0., 0.66))
        }
        Act::Fidget => {
            over = t > 4.5 + 1.5 * u(6);
            let twist = (TAU * t * (0.34 + 0.1 * u(3))).sin() * smooth(t / 0.9);
            a.twist(0.16 * twist).bend(0.05).lean(0.03 * twist);
            a.head += Vec3::new(0.24, 0.20 * way - 0.06 * twist, 0.09 * way);
            a.look = 0.30 + 0.45 * smooth((TAU * t * 0.19 + 2.).sin() * 2. - 0.7);
            a.shrug(0.08, 0.10);
            a.knees = -0.10;
            a.turns = [0.16, -0.16];
            a.weight = 0.35 * way + 0.25 * twist;
            if u(4) < 0.6 {
                clasp(a, &lead, &other);
            } else {
                behind(a, &lead, &other, h);
            }
            (0, Pace::of(0.8))
        }
        Act::TuckHair => {
            let (s, x) = moment(t, &[0., 1.45]);
            over = t > 2.6;
            let sx = lead.x;
            a.head += Vec3::new(0.12, 0.16 * -sx, 0.06 * -sx);
            a.look = 0.45;
            a.weight = 0.5 * -sx;
            if s == 0 {
                let back = smooth((x - 0.60) / 0.55);
                a.hair.tucked[k] = Some(back);
                let spot =
                    w.marks.temple[k].by(sx * 0.012, -0.012 - 0.012 * back, 0.012 - 0.075 * back);
                a.hands[k] = Hold::On(
                    lead.on(spot, lead.v(-0.10, 0.55, -0.80), Touch::Tips)
                        .lift(0.30)
                        .elbow(sx * 0.75, -0.55, 0.30, 0.7),
                );
                a.digits[k] = Digits::pinch().lerp(&Digits::flat(), 0.45);
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.7).hand(k, 0., 0.66)
                } else {
                    Pace::of(0.95)
                },
            )
        }
        Act::TwirlHair => {
            // Winds a strand round a finger, lets it spring off, and often
            // begins again.
            let k = if w.marks.locks.strand[k].is_some() || w.marks.locks.strand[o].is_none() {
                k
            } else {
                o
            };
            let (lead, other) = (both[k], both[1 - k]);
            let sx = lead.x;
            let there = 0.80;
            let wind = 2.1 + 0.5 * u(2);
            let play = wind + 0.9 + 0.9 * u(3);
            let twice = u(4) < 0.55;
            let again = there + play + 0.75;
            let end = if twice {
                again + 0.8 * play
            } else {
                there + play
            };
            let late = |t: f32| if twice { t } else { f32::MAX };
            let (s, x) = moment(t, &[0., there, there + play, late(again), late(end)]);
            over = t > end + 1.1;
            // Round the finger so many times, `x` seconds after it began.
            let most = 2.4;
            let round = |x: f32| most * smooth(x / wind);
            let turned = 1. - smooth(x / 0.34);
            let (turns, hold) = match s {
                0 => (0., smooth((x - 0.50) / 0.28)),
                1 | 3 => (round(x), if s == 3 { smooth(x / 0.25) } else { 1. }),
                _ => {
                    let had = if s == 4 {
                        round(0.8 * play)
                    } else {
                        round(play)
                    };
                    (had * turned, 1. - smooth((x - 0.16) / 0.20))
                }
            };
            a.hair.wound = Some(Wound {
                hand: k,
                turns,
                hold,
            });
            // Head to the hand, eyes somewhere else but for a quick look.
            let peek = swell(t, there + 0.6 * play, 0.25, there + 0.6 * play + 0.7, 0.3);
            a.head += Vec3::new(0.15 - 0.09 * peek, -0.13 * sx * (1. - peek), -0.15 * sx);
            a.neck.x += 0.05;
            a.look = 0.38 + 0.5 * peek;
            a.shrug(0.05, 0.08);
            let sway = (TAU * (0.27 * t + u(5))).sin();
            a.twist(0.055 * sway).lean(0.020 * sway);
            a.weight = -0.62 * sx;
            a.knees -= 0.07;
            // The free foot turns on its toes.
            a.feet[k] += Vec2::new(-0.02 * sx, 0.04);
            a.turns[k] -= sx * (0.24 + 0.10 * sway);
            let hand = |off: Vec3| Hold::On(lead.strand(off));
            match s {
                2 | 4 => {
                    // Drawn out along the strand, and off its end.
                    let far = smooth(x / 0.45);
                    a.hands[k] = hand(lead.v(0.022, -0.055, 0.028) * far);
                }
                _ => {
                    let mut angle = TAU * turns * -sx;
                    if s != 0 {
                        // Then it only rocks to and fro.
                        angle += 0.55 * (TAU * 0.8 * (x - wind).max(0.)).sin();
                    }
                    let r = 0.014 * hold;
                    a.hands[k] = hand(Vec3::new(
                        r * angle.cos() - r,
                        r * angle.sin(),
                        0.35 * r * angle.sin(),
                    ));
                }
            }
            a.digits[k] = Digits::hook();
            if u(6) < 0.62 {
                let spot = w.marks.belly.by(sx * 0.050, 0.020, 0.);
                a.hands[1 - k] = Hold::On(
                    other
                        .on(spot, other.v(-0.98, 0.10, 0.), Touch::Palm)
                        .gap(0.006)
                        .elbow(other.x * 0.85, -0.50, -0.10, 0.6),
                );
                a.digits[1 - k] = Digits::cup();
            } else {
                a.hands[1 - k] = Hold::On(other.back());
            }
            a.first = 1 - k;
            let pace = match s {
                0 => Pace::of(0.72).hand(k, 0.04, 0.70).hand(1 - k, 0.12, 0.62),
                1 | 3 => Pace::of(0.80).hand(k, 0., 0.42),
                _ => Pace::of(0.60).hand(k, 0., 0.30),
            };
            (s, pace)
        }
        Act::TieHair => {
            let t = t / (0.92 + 0.20 * u(2));
            let starts = [0., 0.80, 1.85, 2.60, 3.30, 4.80, 5.45];
            let (s, x) = moment(t, &starts);
            over = t > 6.2;
            let hair = &mut a.hair;
            let (from, to) = [(0., 0.), (0., 0.60), (0.60, 0.82), (0.82, 1.)][s.min(3) as usize];
            hair.gathered = Some(if s > 3 {
                1.
            } else {
                lerp(from, to, smooth((x - 0.08) / 0.80))
            });
            hair.band = if s < 4 {
                0.
            } else if s > 4 {
                1.
            } else {
                smooth(x / 0.9)
            };
            a.weight = 0.45 * way;
            let busy = if s < 5 { 1. } else { 0. };
            a.look = lerp(0.75, 0.40, busy);
            a.head += Vec3::new(0.20, 0.05 * way, 0.04 * way) * busy;
            a.neck.x += 0.05 * busy;
            a.bend(0.04 * busy - 0.03);
            a.shrug(0.10 * busy, -0.05);
            a.digits = [Digits::cup(); 2];
            match s {
                0 => {
                    for q in both {
                        a.hands[q.k] = Hold::On(q.comb(1.02, 1.20));
                    }
                }
                1 => {
                    // Along both sides of the head and over the ears.
                    let g = smooth(x / 0.95);
                    for q in both {
                        a.hands[q.k] = Hold::On(q.comb(lerp(1.02, 2.62, g), lerp(1.20, 1.10, g)));
                    }
                }
                2 => {
                    // One holds it while the other smooths the top.
                    a.hands[k] = Hold::On(lead.tie(0.016, -0.004, -0.020));
                    a.digits[k] = Digits::wrap();
                    a.hands[o] = Hold::On(other.over(lerp(-0.28, 0.86, smooth((x - 0.14) / 0.56))));
                }
                3 => {
                    // And brings up what hangs at the neck.
                    a.hands[k] = Hold::On(lead.tie(0.016, -0.004, -0.020));
                    a.digits[k] = Digits::wrap();
                    a.head.x += 0.10;
                    a.hands[o] =
                        Hold::On(other.comb(2.74, lerp(1.72, 1.12, smooth((x - 0.15) / 0.52))));
                }
                4 => {
                    // The band goes round it, three times.
                    let angle = TAU * 3. * smooth(x / 1.45);
                    let r = if w.marks.locks.tie.is_some_and(|t| t[0].x != t[1].x) {
                        0.012
                    } else {
                        0.030
                    };
                    let beat = (2. * angle).sin();
                    a.hands[k] =
                        Hold::On(lead.tie(0.018 + 0.006 * beat, -0.008, -0.040 - 0.008 * beat));
                    a.digits[k] = Digits::pinch();
                    a.hands[o] = Hold::On(other.tie(
                        0.016 + r * (1. + angle.cos()),
                        r * angle.sin(),
                        -0.016,
                    ));
                    a.digits[o] = Digits::pinch();
                    a.head.z += 0.02 * beat;
                }
                5 => {
                    // Pulled apart to make it firm, twice.
                    let pull = swell(x, 0.06, 0.13, 0.20, 0.10) + swell(x, 0.36, 0.12, 0.50, 0.12);
                    for q in both {
                        a.hands[q.k] = Hold::On(q.tie(0.024 + 0.026 * pull, -0.022, -0.056));
                    }
                    a.digits = [Digits::pinch(); 2];
                    a.head.x -= 0.04;
                    a.chest.x -= 0.03;
                }
                _ => {
                    // The head tries how it sits.
                    let left = (-2.6 * x).exp();
                    sh.head.y += 0.13 * way * (TAU * 1.5 * x).sin() * left;
                    a.head.x -= 0.05;
                    a.digits = [Digits::loose(); 2];
                }
            }
            let pace = match s {
                0 => Pace::of(0.80).hand(0, 0.02, 0.74).hand(1, 0.06, 0.76),
                1 => Pace::of(0.60).hand(0, 0., 0.42).hand(1, 0., 0.42),
                2 => Pace::of(0.50).hand(k, 0., 0.42).hand(o, 0., 0.42),
                3 => Pace::of(0.50).hand(k, 0., 0.40).hand(o, 0., 0.44),
                4 | 5 => Pace::of(0.45).hand(0, 0., 0.36).hand(1, 0., 0.36),
                _ => Pace::of(0.85),
            };
            (s, pace)
        }
        Act::LetDownHair => {
            let combs = u(4) < 0.8;
            let starts = [0., 0.78, 1.28, 2.45, if combs { 3.75 } else { 2.75 }];
            let (s, x) = moment(t, &starts);
            over = t > starts[4] + 0.7;
            let since = t - starts[1] - 0.10;
            a.hair.gathered = Some(1. - smooth(since / 0.55));
            a.hair.band = 1. - smooth(since / 0.10);
            a.weight = -0.45 * lead.x;
            let sx = lead.x;
            match s {
                0 | 1 => {
                    a.head += Vec3::new(0.17, -0.10 * sx, 0.07 * sx);
                    a.look = 0.45;
                    a.shrug(0.04, 0.);
                    // Takes the band between two fingers and draws it off.
                    let off = if s == 0 { 0. } else { smooth(x / 0.42) };
                    a.hands[k] = Hold::On(lead.tie(
                        0.016 + 0.020 * off,
                        -0.006 - 0.095 * off,
                        -0.024 - 0.045 * off,
                    ));
                    a.digits[k] = Digits::pinch();
                }
                2 => {
                    // Shakes it out.
                    let wide = 0.34 * (0.75 + 0.35 * g);
                    let left =
                        (-1.1 * x).exp() * smooth(x / 0.12) * (1. - smooth((x - 0.95) / 0.22));
                    let swing = (TAU * 1.55 * x).sin() * left * way;
                    sh.head.y += wide * swing;
                    sh.head.z += 0.10 * (TAU * 1.55 * x + 0.9).sin() * left;
                    sh.chest.y -= 0.10 * swing;
                    a.head.x += 0.10 - 0.22 * smooth((x - 0.55) / 0.5);
                    a.look = 0.35;
                    a.hang(k, |h| {
                        h.elbow = 1.05;
                        h.inward = 0.35;
                        h.forward = 0.10;
                    });
                    a.digits[k] = Digits::pinch();
                }
                3 if combs => {
                    // And runs the fingers through it.
                    let far = smooth((x - 0.35) / 0.80);
                    a.head += Vec3::new(-0.05, 0.08 * sx, -0.13 * sx);
                    a.look = 0.60;
                    a.hands[k] = Hold::On(lead.comb(lerp(0.80, 2.25, far), lerp(0.98, 1.36, far)));
                    a.digits[k] = Digits::cup();
                    a.lean(-0.04 * sx);
                }
                _ => {
                    a.head.x -= 0.03;
                }
            }
            let pace = match s {
                0 => Pace::of(0.74).hand(k, 0.03, 0.70),
                1 => Pace::of(0.45).hand(k, 0., 0.24),
                2 => Pace::of(0.62).hand(k, 0.02, 0.62),
                3 if combs => Pace::of(0.62).hand(k, 0., 0.52),
                _ => Pace::of(0.95),
            };
            (s, pace)
        }
        Act::LeanClose => {
            // Struts, then brings the face right up to theirs.
            let near = 0.95 + 0.35 * u(2);
            let back = near + 2.2 + 0.9 * u(3);
            let (s, x) = moment(t, &[0., near, back, back + 1.0]);
            over = t > back + 1.8;
            let face = w.other.unwrap_or(Vec3::new(0., 1.6, 1.0));
            let far = Vec2::new(face.x, face.z).length();
            // Leaves a hand's breadth between two noses.
            let step_in = (far - 0.70).clamp(0., 0.36);
            match s {
                0 => {
                    a.bend(-0.08).lean(0.05 * lead.x);
                    a.head += Vec3::new(-0.15, 0.10 * way, 0.08 * way);
                    a.shrug(-0.02, -0.08);
                    a.weight = 0.7 * lead.x;
                    a.hands[k] = Hold::On(lead.hip());
                    a.digits[k] = Digits::cup();
                    let flick = swell(x, 0.12, 0.3, 0.55, 0.35);
                    a.hang(o, |h| {
                        h.out = 0.06 + 0.22 * flick;
                        h.elbow = 0.4 + 0.8 * flick;
                        h.roll = 0.5 - 1.0 * flick;
                    });
                    a.digits[o] = Digits::offer();
                }
                1 => {
                    let tilt = (TAU * (x / 2.6 + 0.12)).sin();
                    a.travel = Vec2::new(0., step_in);
                    a.feet = [Vec2::new(-0.10, 0.), Vec2::new(0.10, 0.)];
                    a.feet[o] = Vec2::new(other.x * 0.10, 0.13);
                    // From the hips, the back almost straight.
                    a.pelvis.x += 0.36;
                    a.waist.x += 0.10;
                    a.chest.x -= 0.04;
                    a.twist(0.08 * way);
                    a.neck.x -= 0.10;
                    a.head += Vec3::new(0., 0.03 * tilt, 0.17 * way * tilt);
                    a.look = 0.96;
                    a.toward = 0.7;
                    a.weight = 0.4 * other.x;
                    a.shrug(0.02, -0.06);
                    if u(4) < 0.62 {
                        behind(a, &lead, &other, h);
                    } else {
                        a.hands[k] = Hold::On(lead.hip());
                        a.digits[k] = Digits::cup();
                        a.hang(o, |h| h.elbow = 0.5);
                    }
                }
                2 => {
                    // Up again with a toss of the head.
                    let toss = swell(x, 0.05, 0.22, 0.30, 0.45);
                    a.travel = Vec2::new(0., 0.35 * step_in);
                    a.bend(-0.10);
                    a.head += Vec3::new(-0.13 - 0.10 * toss, 0.16 * way * toss, 0.06 * way);
                    a.shrug(-0.02, -0.10);
                    a.weight = -0.6 * lead.x;
                    a.hands[o] = Hold::On(other.hip());
                    a.digits[o] = Digits::cup();
                }
                _ => {}
            }
            let pace = match s {
                0 => Pace::of(0.62),
                1 => Pace {
                    head: [0., 0.95],
                    trunk: [0.05, 0.95],
                    hips: [0.10, 0.95],
                    hands: [[0.05, 0.75], [0.12, 0.75]],
                },
                2 => Pace::of(0.75).head(0., 0.5),
                _ => Pace::of(0.9),
            };
            (s, pace)
        }
        Act::ThumbToChest => {
            let (s, x) = moment(t, &[0., 1.7]);
            over = t > 2.8;
            a.bend(-0.10);
            a.head += Vec3::new(-0.13, 0.06 * way, 0.05 * way);
            a.shrug(-0.02, -0.12);
            a.weight = 0.5 * -lead.x;
            if s == 0 {
                let tap = swell(x, 0.42, 0.10, 0.56, 0.16) + swell(x, 0.80, 0.10, 0.94, 0.2);
                // Thumb toward the body, palm down.
                let spot = Spot {
                    at: w.marks.heart.at.with_x(0.) + Vec3::Z * (0.040 - 0.028 * tap),
                    ..w.marks.heart
                }
                .facing(Vec3::new(0., 1., 0.25));
                a.hands[k] = Hold::On(lead.on(spot, lead.v(-1., 0., 0.), Touch::Edge).elbow(
                    lead.x * 0.92,
                    -0.30,
                    -0.10,
                    0.9,
                ));
                let mut d = Digits::fist();
                d.bend[0] = [0.05, 0., 0.];
                d.thumb = [0.1, 0.25];
                a.digits[k] = d;
                a.hands[o] = Hold::On(other.hip());
                a.digits[o] = Digits::cup();
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.6).hand(k, 0.02, 0.44)
                } else {
                    Pace::of(0.85)
                },
            )
        }
        Act::Slump => {
            over = t > 6. + 2. * u(6);
            a.bend(0.17 + 0.07 * g).lean(0.04 * way);
            a.head += Vec3::new(0.27 + 0.03 * drift(5, 0.15), 0.10 * way, 0.06 * way);
            a.look = 0.25;
            a.shrug(-0.045, 0.14);
            a.weight = 0.5 * way;
            for i in 0..2 {
                a.hang(i, |h| {
                    h.inward = 0.42;
                    h.elbow = 0.26;
                    h.forward = 0.05;
                    h.roll = 0.75;
                });
            }
            (0, Pace::of(1.7))
        }
        Act::HugSelf | Act::RubArms => {
            let cold = act == Act::RubArms;
            over = t > 5.5 + 2. * u(6);
            let rub = if cold {
                (TAU * t * 1.7).sin() * smooth((t - 0.8) / 0.4) * swell(t, 0.8, 0.3, 4.2, 0.6)
            } else {
                0.
            };
            a.bend(if cold { 0.15 } else { 0.12 }).lean(0.03 * way);
            a.head += Vec3::new(0.20, 0.12 * way, 0.05 * way);
            a.look = if cold { 0.6 } else { 0.35 };
            a.shrug(if cold { 0.19 } else { 0.07 }, 0.24);
            a.knees = -0.05;
            a.weight = 0.45 * way;
            for (i, side) in both.iter().enumerate() {
                let mut c = side.sleeve();
                // One forearm lies over the other.
                let (up, fore) = if i == k { (0.014, 0.020) } else { (-0.026, 0.) };
                let slide = if i == k { 0.030 * rub } else { -0.030 * rub };
                c.spot = c
                    .spot
                    .by(-side.x * -0.2 * slide, up + slide, fore - 0.4 * slide);
                a.hands[i] = Hold::On(c);
                a.digits[i] = Digits::cup().lerp(&Digits::fist(), 0.20);
            }
            if cold {
                let shiver = wander(seed, 720, w.clock, 11.) * swell(t, 0.4, 0.3, 5., 0.8);
                for g in &mut sh.girdle {
                    g[0] += 0.018 * shiver;
                }
                sh.head.y += 0.010 * shiver;
            }
            (0, Pace::of(1.0).hand(k, 0., 0.8).hand(o, 0.12, 0.85))
        }
        Act::WringHands => {
            over = t > 5. + 2. * u(6);
            a.bend(0.09).lean(0.03 * way);
            a.head += Vec3::new(0.10, 0.07 * way + 0.05 * drift(6, 0.4), 0.05 * way);
            a.look = 0.6;
            a.shrug(0.09, 0.14);
            a.weight = 0.4 * way + 0.2 * drift(7, 0.3);
            // One hand turns and slides in the other, now harder, now less.
            let hard = 0.55 + 0.45 * drift(8, 0.5);
            let rub = (TAU * t * 0.85).sin() * smooth((t - 0.5) / 0.6) * hard;
            let slow = drift(9, 0.35);
            let first = lead
                .air(
                    0.010 + 0.006 * slow,
                    1.120 + 0.008 * rub,
                    0.250,
                    Vec3::new(-0.46 + 0.06 * rub, -0.12, 0.88),
                    Vec3::new(-0.72, 0.62, -0.30),
                )
                .elbow(lead.x * 0.72, -0.72, -0.22, 0.8);
            a.hands[k] = Hold::On(first);
            meet(
                a,
                &other,
                &h.palm[k],
                h.wrist[k],
                0.62 + 0.20 * rub,
                0.012 * rub,
            );
            a.digits = [Digits::cup().lerp(&Digits::fist(), 0.38 + 0.08 * rub); 2];
            for (i, d) in a.digits.iter_mut().enumerate() {
                d.bend[0] = [
                    0.30,
                    0.25,
                    0.20 + 0.18 * rub * if i == k { 1. } else { -1. },
                ];
                d.thumb = [0.30, 0.05];
            }
            (0, Pace::of(0.95))
        }
        Act::HandToChest | Act::HandOnHeart => {
            let thanks = act == Act::HandOnHeart;
            let (s, x) = moment(t, &[0., 2.6 + 0.8 * u(6)]);
            over = t > 4.;
            if s == 0 {
                let bow = if thanks {
                    swell(x, 0.25, 0.55, 1.05, 0.8)
                } else {
                    0.
                };
                a.bend(if thanks { 0.05 + 0.20 * bow } else { 0.08 });
                a.head += Vec3::new(0.06 + 0.16 * bow, 0., 0.08 * way);
                a.look = 0.8 - 0.3 * bow;
                a.shrug(0.05, 0.08);
                a.weight = 0.35 * way;
                a.hands[k] = Hold::On(lead.heart());
                a.digits[k] = Digits::flat();
                if !thanks && u(3) < 0.5 {
                    a.hands[o] = Hold::On(other.belly());
                    a.digits[o] = Digits::cup();
                }
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.75).hand(k, 0., 0.58)
                } else {
                    Pace::of(1.)
                },
            )
        }
        Act::BackAway => {
            let (s, _) = moment(t, &[0., 0.35, 3.6]);
            over = t > 4.8;
            let tremble = wander(seed, 720, w.clock, 8.) * g;
            match s {
                0 => {
                    a.bend(-0.08);
                    a.shrug(0.20, 0.10);
                    a.head += Vec3::new(-0.10, 0., 0.);
                    a.travel = Vec2::new(0., -0.08);
                    // The hands fly up with the fright, not after it.
                    for (i, side) in both.iter().enumerate() {
                        a.hands[i] = Hold::On(
                            side.air(
                                0.15,
                                1.26,
                                0.22,
                                Vec3::new(-0.20, 0.80, 0.55),
                                Vec3::new(-0.35, -0.25, 0.9),
                            )
                            .elbow(side.x * 0.60, -0.80, -0.10, 0.8),
                        );
                        a.digits[i] = Digits::splay();
                    }
                }
                1 => {
                    // Away with the body, the hands kept between.
                    a.travel = Vec2::new(0., -0.24 * g);
                    a.feet[o] = Vec2::new(other.x * 0.12, -0.12);
                    a.bend(-0.04).twist(0.16 * lead.x);
                    a.shift.y -= 0.035;
                    a.toward = -0.5;
                    a.weight = 0.3 * other.x;
                    a.head += Vec3::new(-0.03, 0.05 * way, 0.04 * way);
                    a.look = 1.;
                    a.shrug(0.18, 0.16);
                    for (i, side) in both.iter().enumerate() {
                        let high = if i == k { 0.07 } else { 0. };
                        a.hands[i] = Hold::On(
                            side.air(
                                0.15 - 0.02 * high,
                                1.36 + high + 0.004 * tremble,
                                0.27 + 0.4 * high,
                                Vec3::new(-0.06, 0.97, 0.10),
                                Vec3::new(-0.18, 0.05, 1.),
                            )
                            .elbow(side.x * 0.55, -0.85, 0., 0.8),
                        );
                        a.digits[i] = Digits::offer().lerp(&Digits::splay(), 0.5);
                    }
                }
                _ => {
                    a.shrug(0.08, 0.10);
                    a.travel = Vec2::new(0., -0.12);
                }
            }
            let pace = match s {
                0 => Pace::of(0.31),
                1 => Pace::of(0.46),
                _ => Pace::of(1.1),
            };
            (s, pace)
        }
        Act::Shrink => {
            over = t > 5. + u(6);
            let tremble = wander(seed, 720, w.clock, 9.) * g;
            a.bend(0.17).twist(0.10 * way);
            a.shift.y -= 0.04;
            a.head += Vec3::new(0.14 + 0.006 * tremble, 0.08 * way, 0.05 * way);
            a.look = 0.7;
            a.shrug(0.21 + 0.012 * tremble, 0.26);
            a.knees = -0.08;
            a.toward = -0.3;
            a.travel = Vec2::new(0., -0.08);
            for (i, side) in both.iter().enumerate() {
                let up = if i == k { 0.035 } else { 0. };
                let spot = w.marks.throat.by(side.x * 0.035, -0.075 + up, 0.);
                a.hands[i] = Hold::On(
                    side.on(spot, side.v(-0.40, 0.90, 0.), Touch::Palm)
                        .gap(0.014 + 0.012 * i as f32)
                        .elbow(side.x * 0.35, -0.95, 0.2, 0.9),
                );
                a.digits[i] = Digits::loose().lerp(&Digits::fist(), 0.55);
            }
            (0, Pace::of(0.55))
        }
        Act::Freeze => {
            over = t > 3.5;
            a.bend(-0.03);
            a.shrug(0.15, 0.02);
            a.head += Vec3::new(-0.06, 0., 0.);
            a.look = 1.;
            a.toward = -0.35;
            for i in 0..2 {
                a.hang(i, |h| {
                    h.elbow = 0.55;
                    h.out = 0.13;
                    h.roll = 0.9;
                    h.wrist = [-0.35, 0.];
                });
                a.digits[i] = Digits::splay().lerp(&Digits::loose(), 0.35);
            }
            (0, Pace::of(0.24))
        }
        Act::Start => {
            let (s, _) = moment(t, &[0., 0.30, 1.9]);
            over = t > 2.9;
            match s {
                0 => {
                    a.bend(-0.12);
                    a.shift.y += 0.004;
                    a.shrug(0.20, 0.03);
                    a.head += Vec3::new(-0.17, 0., 0.);
                    a.toward = -0.6;
                    for i in 0..2 {
                        a.hang(i, |h| {
                            h.elbow = 1.0;
                            h.out = 0.24;
                            h.roll = 0.5;
                        });
                        a.digits[i] = Digits::splay();
                    }
                }
                1 => {
                    a.bend(-0.03).lean(0.03 * way);
                    a.shrug(0.10, 0.06);
                    a.head += Vec3::new(-0.05, 0., 0.05 * way);
                    if u(3) < 0.5 {
                        a.hands[k] = Hold::On(lead.lips());
                        a.digits[k] = Digits::cup();
                    } else {
                        a.hands[k] = Hold::On(lead.heart());
                        a.digits[k] = Digits::flat().lerp(&Digits::splay(), 0.3);
                    }
                    a.hang(o, |h| {
                        h.elbow = 0.65;
                        h.out = 0.12;
                    });
                }
                _ => {}
            }
            let pace = match s {
                0 => Pace::of(0.20).hand(o, 0.02, 0.22),
                1 => Pace::of(0.50).hand(k, 0., 0.36),
                _ => Pace::of(0.95),
            };
            (s, pace)
        }
        Act::ClaspHands => {
            over = t > 5. + 1.5 * u(6);
            let sway = (TAU * t * 0.23).sin() * smooth(t / 1.);
            a.lean(0.045 * sway).twist(0.07 * sway).bend(0.03);
            a.weight = 0.45 * sway;
            a.head += Vec3::new(0.04, 0., 0.13 * way + 0.03 * sway);
            a.shrug(0.10, 0.14);
            // Palm to palm under the chin, the fingers folded over.
            let first = lead
                .air(
                    0.004,
                    1.325,
                    0.215,
                    Vec3::new(-0.10, 0.92, 0.36),
                    Vec3::new(-1., -0.08, -0.05),
                )
                .elbow(lead.x * 0.62, -0.85, 0., 0.7);
            a.hands[k] = Hold::On(first);
            meet(a, &other, &h.palm[k], h.wrist[k], 0.64, 0.);
            a.digits = [Digits::cup().lerp(&Digits::fist(), 0.42); 2];
            for d in &mut a.digits {
                d.bend[0] = [0.30, 0.25, 0.20];
                d.thumb = [0.30, 0.05];
            }
            (0, Pace::of(0.9))
        }
        Act::Bow => {
            let (s, _) = moment(t, &[0., 0.75, 1.75]);
            over = t > 3.0;
            a.feet = [Vec2::new(-0.075, 0.), Vec2::new(0.075, 0.)];
            a.weight = 0.;
            if s < 2 {
                clasp(a, &lead, &other);
            }
            if s == 1 {
                a.pelvis.x += 0.34;
                a.waist.x += 0.14;
                a.chest.x += 0.06;
                a.head += Vec3::new(0.16, 0., 0.);
                a.look = 0.1;
            }
            let pace = match s {
                0 => Pace::of(0.70),
                1 => Pace::of(0.80).head(0., 0.6),
                _ => Pace::of(1.0),
            };
            (s, pace)
        }
        Act::HandToChin => {
            over = t > 5.5 + 2. * u(6);
            let sx = lead.x;
            a.bend(0.03).lean(-0.03 * sx).twist(0.06 * sx);
            a.head += Vec3::new(0.05, 0.10 * way + 0.05 * drift(5, 0.2), 0.09 * sx);
            a.look = 0.45;
            a.shrug(0.03, 0.08);
            a.weight = -0.6 * sx;
            let mut c = lead.chin();
            let tap = (TAU * t * 1.1).sin().max(0.) * swell(t, 1.4, 0.3, 3.2, 0.4);
            c.gap = 0.012 * tap;
            a.hands[k] = Hold::On(c);
            a.digits[k] = Digits::pinch().lerp(&Digits::loose(), 0.4);
            // The other arm carries the elbow.
            a.hands[o] = Hold::On(prop(&other, w.marks));
            a.digits[o] = Digits::cup();
            (0, Pace::of(0.9).hand(k, 0.02, 0.68).hand(o, 0.10, 0.72))
        }
        Act::ScratchHead => {
            let (s, x) = moment(t, &[0., 1.9]);
            over = t > 2.8;
            let sx = lead.x;
            a.head += Vec3::new(0.06, 0., 0.14 * -sx);
            a.lean(-0.03 * sx);
            a.weight = -0.5 * sx;
            if s == 0 {
                let rub = (TAU * x * 3.1).sin() * swell(x, 0.55, 0.15, 1.45, 0.2);
                let mut c = lead.temple();
                c.spot = c.spot.by(0., 0.008 * rub, 0.010 * rub);
                a.hands[k] = Hold::On(c);
                a.digits[k] = Digits::cup().lerp(&Digits::loose(), 0.4);
                a.digits[k].bend[1][1] += 0.12 * rub;
                a.digits[k].bend[2][1] += 0.12 * rub;
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.75).hand(k, 0., 0.6)
                } else {
                    Pace::of(0.8)
                },
            )
        }
        Act::Shrug => {
            let (s, _) = moment(t, &[0., 0.95]);
            over = t > 1.8;
            if s == 0 {
                a.bend(-0.02).lean(0.03 * way);
                a.shrug(0.27, 0.04);
                a.head += Vec3::new(0.02, 0.05 * way, 0.15 * way);
                for i in 0..2 {
                    let own = if i == k { 1. } else { 0.86 };
                    a.hang(i, |h| {
                        h.elbow = 1.30 * own;
                        h.out = 0.18;
                        h.inward = -0.50 * own;
                        h.roll = -1.10;
                        h.forward = 0.06;
                        h.wrist = [-0.25, 0.];
                        h.plumb = 0.3;
                    });
                    a.digits[i] = Digits::offer();
                }
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.42).hand(o, 0.04, 0.42)
                } else {
                    Pace::of(0.65)
                },
            )
        }
        Act::LeanIn => {
            over = t > 4. + u(6);
            a.pelvis.x += 0.27;
            a.waist.x += 0.09;
            a.lean(0.05 * way);
            a.neck.x += 0.08;
            a.head += Vec3::new(-0.08, 0.05 * way, 0.17 * way + 0.02 * drift(1, 0.5));
            a.look = 0.95;
            a.toward = 0.6;
            a.weight = 0.4 * way;
            a.travel = Vec2::new(0., 0.09);
            let how = u(3);
            if how < 0.5 {
                behind(a, &lead, &other, h);
            } else if how < 0.78 {
                // Hands on the thighs, as one bends to look at something small.
                a.pelvis.x += 0.22;
                a.waist.x += 0.17;
                a.chest.x += 0.07;
                a.head.x -= 0.22;
                a.knees += 0.16;
                a.shift.y -= 0.03;
                for side in &both {
                    a.hands[side.k] = Hold::On(side.thigh());
                    a.digits[side.k] = Digits::cup();
                }
            }
            (0, Pace::of(0.85))
        }
        Act::PleadPalms => {
            over = t > 4.5 + u(6);
            let press = (TAU * t * 0.9).sin() * swell(t, 0.8, 0.3, 3.4, 0.5);
            a.bend(0.14 + 0.02 * press);
            a.shift.y -= 0.03;
            a.head += Vec3::new(0.04, 0., 0.09 * way);
            a.look = 0.95;
            a.shrug(0.09, 0.14);
            a.toward = 0.4;
            let first = lead
                .air(
                    0.003,
                    1.355 + 0.012 * press,
                    0.225 + 0.012 * press,
                    Vec3::new(0., 0.88, 0.48),
                    Vec3::new(-1., 0., 0.),
                )
                .elbow(lead.x * 0.80, -0.70, -0.05, 0.8);
            a.hands[k] = Hold::On(first);
            meet(a, &other, &h.palm[k], h.wrist[k], 0., 0.);
            a.digits = [Digits::flat(); 2];
            for d in &mut a.digits {
                d.spread = d.spread.map(|v| 0.15 * v);
                d.bend[0] = [0.2, 0.05, 0.05];
            }
            (0, Pace::of(0.7))
        }
        Act::WardOff => {
            let (s, x) = moment(t, &[0., 1.9]);
            over = t > 3.;
            let sx = lead.x;
            a.bend(-0.07).twist(0.20 * sx).lean(-0.03 * sx);
            a.head += Vec3::new(-0.02, 0.36 * sx, -0.05 * sx);
            a.look = 0.35;
            a.shrug(0.09, 0.04);
            a.weight = 0.5 * sx;
            a.toward = -0.4;
            if s == 0 {
                let push = swell(x, 0.42, 0.22, 0.70, 0.35);
                a.hands[k] = Hold::On(
                    lead.air(
                        0.13,
                        1.36,
                        0.30 + 0.07 * push,
                        Vec3::new(0.05, 0.98, -0.05),
                        Vec3::new(-0.10, -0.05, 1.),
                    )
                    .elbow(sx * 0.6, -0.8, 0., 0.8),
                );
                a.digits[k] = Digits::flat().lerp(&Digits::splay(), 0.4);
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.55).hand(k, 0., 0.42)
                } else {
                    Pace::of(0.9)
                },
            )
        }
        Act::HangHead => {
            over = t > 5.5 + 1.5 * u(6);
            a.bend(0.12).twist(0.05 * way);
            a.head += Vec3::new(0.40, 0.08 * way, 0.03 * way);
            a.look = 0.05;
            a.shrug(0.02, 0.16);
            a.weight = 0.3 * way;
            clasp(a, &lead, &other);
            (0, Pace::of(1.2))
        }
        Act::LetGo => {
            // A long breath in, held, and let out through the whole body.
            let (s, x) = moment(t, &[0., 1.15]);
            over = t > 3.6;
            if s == 0 {
                a.bend(-0.08);
                a.shrug(0.13, -0.05);
                a.head += Vec3::new(-0.09, 0., 0.);
                sh.breath += 0.75 * smooth(x / 1.05);
                a.hands[k] = Hold::On(lead.heart());
                a.digits[k] = Digits::flat();
            } else {
                a.bend(0.07);
                a.shrug(-0.07, 0.04);
                a.head += Vec3::new(0.10, 0., 0.06 * way);
                a.weight = 0.5 * way;
                sh.breath += 0.75 * (1. - smooth(x / 1.3));
                if x < 1.2 {
                    a.hands[k] = Hold::On(lead.heart());
                    a.digits[k] = Digits::flat();
                }
            }
            let s = if s == 1 && x >= 1.2 { 2 } else { s };
            (
                s,
                if s == 0 {
                    Pace::of(1.05).hand(k, 0.1, 0.7)
                } else {
                    Pace::of(1.25)
                },
            )
        }
        Act::RubEyes => {
            let (s, x) = moment(t, &[0., 2.2]);
            over = t > 3.4;
            a.bend(0.08);
            a.shrug(0., 0.10);
            a.head += Vec3::new(0.20, 0.04 * way, 0.05 * way);
            a.look = 0.1;
            a.weight = 0.4 * way;
            if s == 0 {
                let rub = (TAU * x * 1.6).sin() * swell(x, 0.6, 0.2, 1.8, 0.3);
                let mut c = lead.eyes();
                c.spot = c.spot.by(0.007 * rub, 0.003 * rub, 0.);
                a.hands[k] = Hold::On(c);
                a.digits[k] = Digits::pinch();
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.85).hand(k, 0., 0.66)
                } else {
                    Pace::of(1.1)
                },
            )
        }
        Act::Stretch => {
            let (s, x) = moment(t, &[0., 0.95, 2.2]);
            over = t > 3.6;
            if s < 2 {
                let up = f32::from(u8::from(s == 1));
                a.bend(-0.10 - 0.10 * up).lean(0.06 * way * up);
                a.shrug(0.10 + 0.16 * up, -0.10);
                a.head += Vec3::new(-0.12 * up, 0., 0.08 * way);
                a.look = 0.2;
                sh.breath += 0.5 * swell(x, 0., 0.8, 1., 0.5) * up;
                for (i, side) in both.iter().enumerate() {
                    let own = if i == k { 1. } else { 0.86 };
                    a.hands[i] = Hold::On(if s == 0 {
                        side.air(
                            0.22,
                            1.42,
                            0.20,
                            Vec3::new(-0.7, 0.6, 0.2),
                            Vec3::new(-0.3, -0.6, -0.7),
                        )
                        .elbow(side.x * 0.95, 0., -0.1, 0.9)
                    } else {
                        side.air(
                            0.30,
                            1.40 + 0.42 * own,
                            -0.02,
                            Vec3::new(-0.35, 0.90, 0.),
                            Vec3::new(-0.2, 0.2, 0.95),
                        )
                        .elbow(side.x * 0.95, 0.15, -0.35, 0.9)
                    });
                    a.digits[i] = Digits::fist().lerp(&Digits::loose(), 0.3);
                }
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.95)
                } else if s == 1 {
                    Pace::of(1.0)
                } else {
                    Pace::of(1.25)
                },
            )
        }
        Act::FistUp => {
            let (s, x) = moment(t, &[0., 1.8]);
            over = t > 2.8;
            a.bend(0.02);
            a.feet = [Vec2::new(-0.13, 0.), Vec2::new(0.13, 0.)];
            a.neck.x += 0.05;
            a.head += Vec3::new(0.04, 0., 0.);
            a.look = 1.;
            a.shrug(0.02, -0.03);
            if s == 0 {
                let pump = swell(x, 0.44, 0.12, 0.60, 0.3);
                a.hands[k] = Hold::On(
                    lead.air(
                        0.14,
                        1.33 - 0.045 * pump,
                        0.25 - 0.02 * pump,
                        Vec3::new(-0.15, 0.92, 0.25),
                        Vec3::new(-0.55, 0.05, -0.80),
                    )
                    .elbow(lead.x * 0.55, -0.85, 0.05, 0.9),
                );
                a.digits[k] = Digits::fist();
                a.digits[o] = Digits::fist().lerp(&Digits::loose(), 0.5);
            }
            (
                s,
                if s == 0 {
                    Pace::of(0.6).hand(k, 0., 0.42)
                } else {
                    Pace::of(0.9)
                },
            )
        }
        Act::TapFoot => {
            over = t > 4.2 + u(6);
            a.weight = 0.86 * way;
            a.bend(-0.04).lean(0.05 * way);
            a.head += Vec3::new(-0.03, 0.10 * way, 0.10 * way + 0.02 * drift(6, 0.4));
            a.look = 0.85;
            // The foot without the weight taps, two or three and a rest.
            let free = usize::from(way < 0.);
            let bar = (t - 0.7).max(0.) / 0.36;
            let on = [1., 1., 1., 0.][(bar as usize) % 4] * smooth((t - 0.7) / 0.2);
            a.tap[free] = 0.30 * on * (std::f32::consts::PI * bar.fract()).sin().powf(0.8);
            a.feet[free] += Vec2::new(0.03 * bone::sign(free), 0.09);
            a.turns[free] += 0.16 * bone::sign(free);
            fold_arms(a, &lead, &other);
            (0, Pace::of(0.8))
        }
        Act::Wince => {
            // It strikes, is borne, and lets go.
            let hold = 0.95 + 0.5 * u(6);
            let (s, x) = moment(t, &[0., hold, hold + 1.5]);
            over = t > hold + 2.4;
            let place = w.sore();
            let to = place.side(w.own);
            let one = guard_hand(place, k);
            let tremble = wander(seed, 720, w.clock, 10.) * g;
            match s {
                0 => {
                    let bite = 1. - 0.25 * smooth(x / hold);
                    a.bend((0.13 + 0.10 * g) * bite).lean(-0.08 * to * bite);
                    a.head += Vec3::new(0.13 + 0.006 * tremble, 0.20 * to, -0.12 * to) * bite;
                    a.look = 0.1;
                    a.shrug((0.13 + 0.05 * g) * bite, 0.10);
                    a.knees -= 0.05;
                    a.shift.y -= 0.020 + 0.012 * g;
                    a.weight = -0.45 * to;
                    a.hands[one] =
                        Hold::On(ail::guard(place, (w.marks, &w.arms), one, w.own, false));
                    a.digits[one] = Digits::cup().lerp(&Digits::fist(), 0.35);
                    if !matches!(a.hands[1 - one], Hold::On(_)) {
                        a.hang(1 - one, |h| {
                            h.elbow = 0.80;
                            h.out = 0.12;
                            h.roll = 0.75;
                        });
                        a.digits[1 - one] = Digits::fist();
                    }
                }
                1 => {
                    // Out goes the breath that was held.
                    a.bend(0.08).lean(-0.03 * to);
                    a.head += Vec3::new(0.10, 0.06 * to, -0.04 * to);
                    a.look = 0.55;
                    a.shrug(-0.03, 0.06);
                    sh.breath += 0.45 * (1. - smooth(x / 1.1));
                    a.hands[one] =
                        Hold::On(ail::guard(place, (w.marks, &w.arms), one, w.own, false));
                    a.digits[one] = Digits::cup();
                }
                _ => {}
            }
            let pace = match s {
                0 => Pace::of(0.30).hand(one, 0., 0.32).head(0., 0.24),
                1 => Pace::of(0.95).keep(one),
                _ => Pace::of(1.1),
            };
            (s, pace)
        }
        Act::HoldWound => {
            // Bent round it with both hands. It comes in waves.
            let last = 5.2 + 2.4 * u(6);
            let (s, x) = moment(t, &[0., last]);
            over = t > last + 1.6;
            let place = w.sore();
            let to = place.side(w.own);
            let one = guard_hand(place, k);
            let every = 1.9 + 0.7 * u(7);
            let wave = 0.5 - 0.5 * (TAU * x / every).cos();
            let wave = wave * wave * smooth(x / 0.8);
            let hard = 0.55 + 0.45 * g;
            if s == 0 {
                a.bend((0.20 + 0.10 * wave) * hard)
                    .lean(-0.05 * to * (1. + wave));
                a.twist(0.05 * drift(5, 0.2));
                a.shift.y -= (0.022 + 0.016 * wave) * hard;
                a.head += Vec3::new(0.20 + 0.10 * wave, 0.10 * to, -0.07 * to);
                a.look = 0.22;
                a.shrug(0.07 + 0.08 * wave, 0.13);
                a.weight = -0.40 * to;
                a.knees -= 0.05;
                a.hands[one] = Hold::On(ail::guard(place, (w.marks, &w.arms), one, w.own, false));
                a.digits[one] = Digits::cup().lerp(&Digits::fist(), 0.15 + 0.15 * wave);
                let two = 1 - one;
                match place {
                    Place::Belly | Place::Chest => {
                        // The other lies over it.
                        let mut c = ail::guard(place, (w.marks, &w.arms), two, w.own, false);
                        c.spot = c.spot.by(0.030 * bone::sign(two), 0.052, 0.004);
                        a.hands[two] = Hold::On(c.gap(0.018));
                        a.digits[two] = Digits::cup();
                    }
                    Place::Leg(_) | Place::Back => {
                        a.hands[two] = Hold::On(both[two].thigh());
                        a.digits[two] = Digits::flat();
                        a.bend(0.40);
                        a.head.x -= 0.10;
                    }
                    Place::Head => {
                        a.hands[two] = Hold::On(both[two].skull());
                        a.digits[two] = Digits::cup();
                    }
                    // The arm that hurts is held already.
                    Place::Arm(_) => {}
                }
                sh.breath += 0.25 * (1. - wave);
            } else {
                a.bend(0.07);
                a.head += Vec3::new(0.10, 0.05 * to, 0.);
                a.look = 0.5;
                a.hands[one] = Hold::On(ail::guard(place, (w.marks, &w.arms), one, w.own, false));
                a.digits[one] = Digits::cup();
            }
            let pace = if s == 0 {
                Pace::of(0.75).hand(one, 0., 0.46).hand(1 - one, 0.16, 0.62)
            } else {
                Pace::of(1.2).keep(one)
            };
            (s, pace)
        }
        Act::Buckle => {
            // The knees give, a hand catches it, and it takes time to get up.
            let down = 2.3 + 0.9 * u(6);
            let (s, x) = moment(t, &[0., 0.42, down, down + 1.1]);
            over = t > down + 2.1;
            let place = w.sore();
            let to = place.side(w.own);
            let one = match place {
                Place::Arm(h) => 1 - h,
                Place::Leg(h) => 1 - h,
                _ => k,
            };
            // The hand that props is the one on the side that still stands.
            let heave = (TAU * x * 0.62).sin();
            a.feet = [Vec2::new(-0.13, -0.05 * to), Vec2::new(0.13, 0.05 * to)];
            match s {
                0 => {
                    a.shift.y -= 0.13;
                    a.bend(0.16).lean(-0.09 * to);
                    a.weight = 0.55 * to;
                    a.head += Vec3::new(0.18, 0.06 * to, 0.05 * to);
                    a.look = 0.1;
                    a.shrug(0.12, 0.03);
                    // Reaching for something that is not there.
                    a.hang(one, |h| {
                        h.out = 0.55;
                        h.elbow = 0.85;
                        h.forward = 0.35;
                        h.roll = 0.3;
                    });
                    a.digits[one] = Digits::splay();
                }
                1 => {
                    a.shift.y -= 0.150 + 0.006 * heave;
                    a.bend(0.60 + 0.12 * g + 0.02 * heave).lean(-0.03 * to);
                    a.weight = -0.35 * to;
                    a.head += Vec3::new(0.14 + 0.02 * heave, 0.06 * drift(4, 0.3), 0.04 * to);
                    a.look = 0.06;
                    a.shrug(0.11 + 0.025 * heave, 0.05);
                    sh.breath += 0.35 * (0.5 - 0.5 * heave);
                    a.hands[one] = Hold::On(both[one].thigh());
                    a.digits[one] = Digits::flat().lerp(&Digits::splay(), 0.3);
                }
                2 => {
                    // Pushes itself up on the thigh.
                    a.shift.y -= 0.055;
                    a.bend(0.28);
                    a.head += Vec3::new(0.05, 0.05 * to, 0.);
                    a.look = 0.45;
                    a.weight = -0.45 * to;
                    a.shrug(0.10, 0.04);
                    a.hands[one] = Hold::On(both[one].thigh());
                    a.digits[one] = Digits::flat();
                }
                _ => {
                    a.bend(0.07);
                    a.head += Vec3::new(0.09, 0., 0.);
                    a.look = 0.6;
                }
            }
            let two = 1 - one;
            if s < 3 && !matches!(a.hands[two], Hold::On(_)) {
                let c = if matches!(place, Place::Leg(_)) {
                    both[two].sore_thigh(false)
                } else {
                    ail::guard(place, (w.marks, &w.arms), two, w.own, false)
                };
                a.hands[two] = Hold::On(c);
                a.digits[two] = Digits::cup();
            }
            let pace = match s {
                // It falls faster than it can be stopped.
                0 => Pace::of(0.42).hips(0., 0.34).hand(one, 0.03, 0.36),
                1 => Pace::of(0.62).hand(one, 0., 0.42),
                2 => Pace::of(1.05).keep(one).hand(two, 0.2, 0.7),
                _ => Pace::of(1.1),
            };
            (s, pace)
        }
        Act::Dizzy => {
            // Everything goes round. One step keeps them on their feet.
            let slips = 1.5 + 0.5 * u(2);
            let last = slips + 2.3 + 1.0 * u(3);
            let (s, x) = moment(t, &[0., slips, slips + 1.15, last]);
            over = t > last + 1.3;
            let round = TAU * (0.31 * t + u(4));
            let size = smooth(t / 1.2) * (0.75 + 0.4 * g);
            if s < 3 {
                a.bend(0.09 + 0.045 * size * round.cos());
                a.lean(0.075 * size * round.sin());
                a.head += Vec3::new(0.18, 0.05 * way, 0.08 * way + 0.04 * round.sin());
                a.look = 0.;
                a.shift.y -= 0.022;
                a.shrug(0.05, 0.06);
                a.hands[k] = Hold::On(lead.brow());
                a.digits[k] = Digits::cup();
            }
            match s {
                1 => {
                    a.travel = Vec2::new(0.15 * way, -0.05);
                    a.feet[usize::from(way > 0.)].x += 0.05 * way;
                    a.lean(-0.13 * way);
                    a.shift.y -= 0.030;
                    if !matches!(a.hands[o], Hold::On(_)) {
                        a.hang(o, |h| {
                            h.out = 0.72;
                            h.elbow = 0.70;
                            h.forward = 0.18;
                            h.roll = 0.35;
                        });
                        a.digits[o] = Digits::splay().lerp(&Digits::loose(), 0.4);
                    }
                }
                2 => {
                    a.travel = Vec2::new(0.13 * way, -0.04);
                    a.weight = 0.3 * way;
                    if !matches!(a.hands[o], Hold::On(_)) {
                        a.hang(o, |h| {
                            h.out = 0.20;
                            h.elbow = 0.55;
                        });
                    }
                }
                3 => {
                    // Blinks it away.
                    let left = (-2.4 * x).exp();
                    sh.head.y += 0.09 * way * (TAU * 1.7 * x).sin() * left;
                    a.head += Vec3::new(0.05, 0., 0.);
                    a.look = 0.6;
                }
                _ => {}
            }
            let pace = match s {
                0 => Pace::of(0.95).hand(k, 0.05, 0.66),
                1 => Pace::of(0.48).keep(k).hand(o, 0., 0.42),
                2 => Pace::of(0.95).keep(k),
                _ => Pace::of(1.1),
            };
            (s, pace)
        }
        Act::Rock => {
            // To and fro with the arms round oneself, seeing nothing.
            over = t > 8. + 3. * u(6);
            let every = 2.0 + 0.5 * u(3);
            let rock = (TAU * t / every).sin() * smooth(t / 1.6);
            let tremble = wander(seed, 720, w.clock, 9.);
            a.bend(0.17 + 0.075 * rock).lean(0.02 * way);
            a.toward = 0.45 * rock;
            a.head += Vec3::new(0.10 - 0.03 * rock + 0.005 * tremble, 0.07 * way, 0.04 * way);
            a.look = 0.;
            a.shrug(0.11 + 0.010 * tremble, 0.24);
            a.knees = -0.08;
            a.turns = [0.05, -0.05];
            a.weight = 0.15 * way;
            for (i, side) in both.iter().enumerate() {
                if matches!(a.hands[i], Hold::On(_)) {
                    continue;
                }
                let mut c = side.sleeve();
                let (up, fore) = if i == k { (0.014, 0.020) } else { (-0.026, 0.) };
                c.spot = c.spot.by(0., up, fore);
                a.hands[i] = Hold::On(c);
                a.digits[i] = Digits::cup().lerp(&Digits::fist(), 0.35);
            }
            (0, Pace::of(1.2).hand(k, 0., 0.8).hand(o, 0.12, 0.85))
        }
        Act::Cower => {
            // Down and small, the arms over the head.
            let down = 4.6 + 2.2 * u(6);
            let peek = 2.7 + 0.8 * u(8);
            let (s, _) = moment(t, &[0., 0.45, peek, peek + 0.9, down, down + 0.95]);
            over = t > down + 2.7;
            let tremble = wander(seed, 720, w.clock, 9.5) * (0.6 + 0.4 * g);
            let squat = |a: &mut Aim| {
                a.shift.y -= 0.54;
                a.shift.z += 0.015;
                a.pelvis.x += 0.10;
                a.waist.x += 0.46 + 0.010 * tremble;
                a.chest.x += 0.32;
                a.twist(0.08 * way);
                a.weight = 0.15 * way;
                a.toward = 0.3;
                a.feet = [
                    Vec2::new(-0.095, -0.015),
                    Vec2::new(0.095, 0.045 * way + 0.01),
                ];
                a.turns = [-0.10, 0.10];
            };
            let cover = |a: &mut Aim, open: f32| {
                for (i, side) in both.iter().enumerate() {
                    let up = if i == k { 0.10 } else { -0.04 };
                    let mut c = side.comb(2.30 - 0.25 * open, 0.86 + up);
                    c.spot = c.spot.by(-side.x * 0.018, 0.003 * tremble, -0.004);
                    a.hands[i] = Hold::On(c.elbow(side.x * 0.44, 0.02, 0.92, 1.1));
                    a.digits[i] = Digits::cup();
                }
            };
            match s {
                0 => {
                    // The arms fly up before the face.
                    a.bend(0.06);
                    a.shift.y -= 0.04;
                    a.travel = Vec2::new(0., -0.07);
                    a.head += Vec3::new(0.16, 0.30 * way, 0.06 * way);
                    a.look = 0.;
                    a.shrug(0.22, 0.12);
                    for (i, side) in both.iter().enumerate() {
                        let up = if i == k { 0.05 } else { 0. };
                        a.hands[i] = Hold::On(
                            side.air(
                                0.055,
                                1.60 + up,
                                0.235,
                                Vec3::new(-0.42, 0.88, 0.),
                                Vec3::new(0.10, 0.10, 1.),
                            )
                            .elbow(side.x * 0.62, -0.62, 0.45, 0.9),
                        );
                        a.digits[i] = Digits::splay();
                    }
                }
                1 | 3 => {
                    squat(a);
                    a.shrug(0.20, 0.24);
                    a.head += Vec3::new(0.46 + 0.012 * tremble, 0.06 * way, 0.04 * way);
                    a.look = 0.;
                    cover(a, 0.);
                }
                2 => {
                    // Is it over?
                    squat(a);
                    a.waist.x -= 0.12;
                    a.shrug(0.20, 0.22);
                    a.head += Vec3::new(0.08, 0.10 * way, 0.10 * way);
                    a.look = 0.72;
                    cover(a, 1.);
                }
                4 => {
                    a.shift.y -= 0.24;
                    a.pelvis.x += 0.32;
                    a.waist.x += 0.32;
                    a.chest.x += 0.14;
                    a.head += Vec3::new(0.02, 0.05 * way, 0.);
                    a.look = 0.7;
                    a.shrug(0.16, 0.14);
                    a.feet = [
                        Vec2::new(-0.095, -0.015),
                        Vec2::new(0.095, 0.045 * way + 0.01),
                    ];
                    a.turns = [-0.10, 0.10];
                    a.hands[o] = Hold::On(other.thigh());
                    a.digits[o] = Digits::flat();
                    a.hands[k] = Hold::On(lead.heart());
                    a.digits[k] = Digits::cup().lerp(&Digits::fist(), 0.3);
                }
                _ => {
                    a.bend(0.12);
                    a.head += Vec3::new(0.12, 0.08 * way, 0.04 * way);
                    a.look = 0.75;
                    a.shrug(0.14, 0.20);
                    a.toward = -0.3;
                    a.hands[k] = Hold::On(lead.heart());
                    a.digits[k] = Digits::cup().lerp(&Digits::fist(), 0.3);
                }
            }
            let pace = match s {
                0 => Pace::of(0.40),
                1 => Pace {
                    head: [0., 0.7],
                    trunk: [0., 0.85],
                    hips: [0., 0.85],
                    hands: [[0.02, 0.56], [0.05, 0.60]],
                },
                2 | 3 => Pace::of(if s == 2 { 0.85 } else { 0.40 }),
                4 => Pace {
                    head: [0.05, 0.9],
                    trunk: [0., 0.95],
                    hips: [0.05, 1.2],
                    hands: [[0.02, 0.66], [0.10, 0.70]],
                },
                _ => Pace::of(1.2),
            };
            (s, pace)
        }
        Act::Tend => {
            // Down on the haunches, shakes them by the shoulder, feels their
            // brow, and stays with a hand on them.
            let last = 7.4 + 2.0 * u(6);
            let feels = 3.3 + 0.5 * u(8);
            let (s, x) = moment(t, &[0., 0.80, feels, feels + 1.9, last, last + 0.95]);
            over = t > last + 2.4;
            let shoulder = w.lies.unwrap_or(Vec3::new(0.05 * lead.x, 0.25, 0.54));
            let brow = w.other.filter(|p| p.y < 0.75);
            let brow = brow.unwrap_or(shoulder + Vec3::new(-0.24 * way, 0.02, 0.04));
            let down = |a: &mut Aim, bow: f32| {
                a.shift.y -= 0.56;
                a.shift.z += 0.02;
                a.pelvis.x += 0.10;
                a.waist.x += 0.40 + 0.14 * bow;
                a.chest.x += 0.26 + 0.10 * bow;
                a.knees = 0.22;
                a.weight = 0.10 * way;
                a.feet = [Vec2::new(-0.115, -0.02), Vec2::new(0.115, 0.05 * way)];
                a.turns = [-0.24, 0.24];
                a.shrug(0.05, 0.16);
                a.look = 0.9;
            };
            // The palm on them from above, turned with the arm it is on.
            let on = |at: Vec3, out: Vec3, with: Touch| {
                let from = Vec3::new(lead.x * 0.17, 0., 0.10);
                let along = (at - from).with_y(0.).normalize_or(Vec3::Z);
                let spot = Spot {
                    bone: OPEN,
                    at,
                    out: out.normalize(),
                };
                Contact::new(spot, along, with).elbow(lead.x * 0.75, -0.50, 0.10, 0.6)
            };
            let knee = |a: &mut Aim| {
                a.hands[o] = Hold::On(other.knees().gap(0.004));
                a.digits[o] = Digits::loose();
            };
            match s {
                0 => {
                    down(a, 0.2);
                    a.head += Vec3::new(0.24, 0., 0.);
                    a.hands[k] = Hold::On(on(shoulder + Vec3::Y * 0.14, Vec3::Y, Touch::Palm));
                    a.digits[k] = Digits::loose();
                    knee(a);
                }
                1 => {
                    // Shakes them: twice, and once more.
                    let shake = |at: f32| {
                        let y = (x - at) / 0.62;
                        if (0. ..1.).contains(&y) {
                            (2. * TAU * y).sin() * (1. - y)
                        } else {
                            0.
                        }
                    };
                    let by = shake(0.55) + 0.8 * shake(1.5);
                    down(a, 0.7);
                    a.chest.x += 0.035 * by;
                    a.head += Vec3::new(0.20, 0.05 * way, 0.10 * way);
                    let at = shoulder + Vec3::new(0.010 * lead.x * by, 0.004 * by, 0.022 * by);
                    a.hands[k] = Hold::On(on(at, Vec3::new(0., 1., -0.35), Touch::Palm));
                    a.digits[k] = Digits::cup();
                    knee(a);
                }
                2 => {
                    // The back of the hand on the brow, as for a fever.
                    down(a, 1.0);
                    a.head += Vec3::new(0.24, 0.10 * way, 0.14 * way);
                    let at = brow + Vec3::Y * 0.052;
                    let c = on(at, Vec3::new(0., 1., -0.15), Touch::Back).gap(0.006);
                    a.hands[k] = Hold::On(c);
                    a.digits[k] = Digits::loose();
                    knee(a);
                }
                3 => {
                    let rub = drift(7, 0.45);
                    down(a, 0.6);
                    a.head += Vec3::new(0.18 + 0.03 * rub, 0.05 * drift(8, 0.3), 0.09 * way);
                    let at = shoulder + Vec3::new(0.012 * rub, 0., 0.006 * rub);
                    a.hands[k] = Hold::On(on(at, Vec3::new(0., 1., -0.35), Touch::Palm));
                    a.digits[k] = Digits::cup();
                    knee(a);
                }
                4 => {
                    // Up again: hips first, hands on the thighs.
                    a.shift.y -= 0.24;
                    a.pelvis.x += 0.34;
                    a.waist.x += 0.34;
                    a.chest.x += 0.16;
                    a.head += Vec3::new(-0.04, 0.04 * way, 0.04 * way);
                    a.look = 0.8;
                    a.shrug(0.10, 0.10);
                    a.feet = [Vec2::new(-0.115, -0.02), Vec2::new(0.115, 0.05 * way)];
                    a.turns = [-0.24, 0.24];
                    for (i, side) in both.iter().enumerate() {
                        a.hands[i] = Hold::On(side.thigh());
                        a.digits[i] = Digits::flat();
                    }
                }
                _ => {
                    a.bend(0.06);
                    a.head += Vec3::new(0.10, 0.03 * way, 0.06 * way);
                    a.look = 0.9;
                    a.weight = 0.3 * way;
                }
            }
            let pace = match s {
                0 => Pace {
                    head: [0., 0.7],
                    trunk: [0.04, 0.95],
                    hips: [0.02, 0.95],
                    hands: [[0.20, 0.80], [0.20, 0.80]],
                },
                1 if x < 0.4 => Pace::of(0.8).hand(k, 0., 0.42),
                1 => Pace::of(0.6).hand(k, 0., 0.10),
                2 => Pace::of(0.95).hand(k, 0.02, 0.66),
                3 => Pace::of(1.0).hand(k, 0.02, 0.62),
                4 => Pace {
                    head: [0.08, 1.0],
                    trunk: [0., 0.95],
                    hips: [0.05, 1.2],
                    hands: [[0.02, 0.62], [0.10, 0.64]],
                },
                _ => Pace {
                    head: [0.15, 1.1],
                    trunk: [0.05, 1.25],
                    hips: [0., 1.15],
                    hands: [[0.25, 1.0], [0.32, 0.95]],
                },
            };
            let s = if s == 1 { 10 + u32::from(x > 0.4) } else { s };
            (s, pace)
        }
        Act::Pet => {
            // Smoothly crouches or bends to the animal's height (`w.lies`),
            // braces the free hand on the knee when low, and strokes gently
            // along the animal's head/back with relaxed open fingers.
            let target = w.lies.unwrap_or(Vec3::new(0.06 * lead.x, 0.56, 0.56));
            let crouch = ((0.96 - target.y) * 0.68).clamp(0.06, 0.50);
            let lean = (0.58 - crouch * 0.45).clamp(0.18, 0.46);
            let (s, x) = moment(t, &[0., 0.52, 2.75, 3.35]);
            over = t > 3.65;
            let on = |at: Vec3| {
                let from = Vec3::new(lead.x * 0.16, 0., 0.08);
                let along = (at - from).with_y(0.).normalize_or(Vec3::Z);
                let spot = Spot {
                    bone: OPEN,
                    at,
                    out: Vec3::new(0.0, 0.96, -0.28).normalize(),
                };
                Contact::new(spot, along, Touch::Palm).elbow(lead.x * 0.65, -0.45, 0.08, 0.55)
            };
            let posture = |a: &mut Aim, depth: f32, bow: f32| {
                a.shift.y -= depth;
                a.shift.z += 0.04 * (depth / 0.50);
                a.pelvis.x += 0.08 + 0.14 * bow;
                a.waist.x += 0.24 + 0.24 * bow;
                a.chest.x += 0.18 + 0.14 * bow;
                a.knees = 0.20 * (depth / 0.50);
                a.weight = 0.14 * way;
                a.feet = [Vec2::new(-0.115, -0.02), Vec2::new(0.115, 0.06 * way)];
                a.turns = [-0.20, 0.20];
                a.shrug(0.04, 0.10);
                a.look = 0.95;
            };
            match s {
                0 => {
                    posture(a, crouch * 0.85, lean * 0.75);
                    a.head += Vec3::new(0.22, 0.0, 0.04 * way);
                    a.hands[k] = Hold::On(on(target + Vec3::new(0.0, 0.12, -0.04)));
                    a.digits[k] = Digits::loose();
                    if crouch > 0.22 {
                        a.hands[o] = Hold::On(other.knees().gap(0.008));
                        a.digits[o] = Digits::loose();
                    }
                }
                1 => {
                    // Rhythmic warm stroking wave: forward -> press down gently -> pull back.
                    let wave = (x * 5.2).sin();
                    let lift = (x * 5.2).cos().max(0.0) * 0.032;
                    posture(a, crouch, lean);
                    a.waist.x += 0.032 * wave;
                    a.chest.x += 0.028 * wave;
                    a.head += Vec3::new(0.24 + 0.04 * wave, 0.03 * way, 0.09 * way);
                    let stroke = Vec3::new(0.022 * lead.x * wave, lift, -0.085 * wave);
                    a.hands[k] = Hold::On(on(target + stroke));
                    a.digits[k] = Digits::cup();
                    if crouch > 0.22 {
                        a.hands[o] = Hold::On(other.knees().gap(0.006));
                        a.digits[o] = Digits::loose();
                    }
                }
                2 => {
                    // Rise softly back up, hand lifting away.
                    posture(a, crouch * 0.35, lean * 0.35);
                    a.head += Vec3::new(0.08, 0.02 * way, 0.03 * way);
                    a.hands[k] = Hold::On(on(target + Vec3::new(0.0, 0.20, -0.10)));
                    a.digits[k] = Digits::loose();
                }
                _ => {
                    a.bend(0.04);
                    a.head += Vec3::new(0.04, 0.02 * way, 0.02 * way);
                    a.look = 0.8;
                }
            }
            let pace = match s {
                0 => Pace {
                    head: [0.02, 0.55],
                    trunk: [0.04, 0.72],
                    hips: [0.03, 0.72],
                    hands: [[0.10, 0.52], [0.16, 0.65]],
                },
                1 => Pace::of(0.55).hand(k, 0.0, 0.22),
                2 => Pace {
                    head: [0.06, 0.78],
                    trunk: [0.04, 0.78],
                    hips: [0.05, 0.85],
                    hands: [[0.08, 0.58], [0.12, 0.62]],
                },
                _ => Pace::of(0.85),
            };
            (s, pace)
        }
        Act::Gather => {
            let target = w.lies.unwrap_or(Vec3::new(-0.08, 0.12, 0.50));
            let [right, left] = [0, 1].map(|k| Side {
                m: lead.m,
                k,
                x: bone::sign(k),
            });
            let (s, _) = moment(t, &[0., Act::GRABS - 0.06, 0.74, 1.16]);
            over = t > Act::GATHERED - 0.12;
            // Down on bent knees, with a back that does not have to do it all.
            let low = |a: &mut Aim, deep: f32| {
                a.shift.y -= 0.47 * deep;
                a.shift.z += 0.03 * deep;
                a.pelvis.x += 0.06 + 0.20 * deep;
                a.waist.x += 0.05 + 0.36 * deep;
                a.chest.x += 0.05 + 0.27 * deep;
                a.knees = 0.20 * deep;
                a.weight = -0.10 * deep;
                a.feet = [Vec2::new(-0.13, -0.08), Vec2::new(0.13, 0.10)];
                a.turns = [-0.24, 0.18];
            };
            match s {
                0 | 1 => {
                    low(a, 1.);
                    a.head.x += 0.16;
                    a.look = 0.9;
                    let from = Vec3::new(right.x * 0.16, 0., 0.08);
                    let spot = Spot {
                        bone: OPEN,
                        at: target,
                        out: Vec3::new(0., 0.96, -0.28).normalize(),
                    };
                    let along = (target - from).with_y(0.).normalize_or(Vec3::Z);
                    a.hands[0] = Hold::On(Contact::new(spot, along, Touch::Palm).elbow(
                        right.x * 0.65,
                        -0.45,
                        0.08,
                        0.55,
                    ));
                    a.digits[0] = if s == 0 {
                        Digits::loose()
                    } else {
                        Digits::cup()
                    };
                    a.hands[1] = Hold::On(left.knees().gap(0.008));
                    a.digits[1] = Digits::loose();
                }
                2 => {
                    // Turned over once in the light: is it any good?
                    low(a, 0.12);
                    a.head += Vec3::new(0.30, -0.10, 0.05);
                    a.look = 0.;
                    a.hands[0] = Hold::On(right.air(
                        0.09,
                        1.16,
                        0.27,
                        Vec3::new(-0.45, 0.25, 0.86).normalize(),
                        Vec3::new(-0.25, 0.92, -0.30).normalize(),
                    ));
                    a.digits[0] = Digits::cup();
                }
                _ => {
                    a.bend(0.03);
                    a.head += Vec3::new(0.08, 0.10, 0.);
                    a.look = 0.2;
                    a.hands[0] = Hold::On(right.hip());
                    a.digits[0] = Digits::cup();
                }
            }
            let pace = match s {
                0 => Pace {
                    head: [0., 0.50],
                    trunk: [0., 0.60],
                    hips: [0., 0.62],
                    hands: [[0.05, 0.50], [0.10, 0.56]],
                },
                1 => Pace::of(0.5).hand(0, 0., 0.12),
                2 => Pace {
                    head: [0.04, 0.55],
                    trunk: [0., 0.62],
                    hips: [0., 0.62],
                    hands: [[0.02, 0.46], [0.05, 0.55]],
                },
                _ => Pace::of(0.55).hand(0, 0., 0.34),
            };
            (s, pace)
        }
        Act::Guard | Act::Slash | Act::Backslash | Act::Thrust | Act::Parry | Act::Deflect | Act::Rebound | Act::Reel | Act::DrawSword | Act::Sheathe => {
            over = false;
            (0, sword::pose(act, t, seed, w.clock, lead.m, a))
        }
        Act::ChopTree | Act::LimbTree | Act::SplitLog | Act::Mine => {
            over = false;
            (0, Swing::of(act).pose(t, lead.m, a))
        }
        Act::DragLog => {
            // Steady forward-leaning hauling stance compatible with walking.
            over = false;
            let bob = (t * 2.2).sin() * 0.012;
            let right = Side {
                m: lead.m,
                k: 0,
                x: bone::sign(0),
            };
            let left = Side {
                m: lead.m,
                k: 1,
                x: bone::sign(1),
            };
            a.shift.y -= 0.08 + bob.abs() * 0.35;
            a.pelvis.x += 0.12;
            a.waist.x += 0.16 + bob;
            a.chest.x += 0.10;
            a.head += Vec3::new(-0.16, 0.0, 0.0);
            a.shrug(0.05, -0.04);
            a.look = 0.7;
            let along = Vec3::new(0.0, -0.45, 0.89).normalize();
            let palm = Vec3::new(-0.88, -0.15, 0.42).normalize();
            a.hands[0] = Hold::On(right.air(0.20, 0.98 + bob, 0.16, along, palm).elbow(
                right.x * 0.58,
                -0.78,
                0.18,
                0.75,
            ));
            a.hands[1] = Hold::On(left.air(0.20, 0.98 - bob, 0.16, along, palm).elbow(
                left.x * 0.58,
                -0.78,
                0.18,
                0.75,
            ));
            a.digits[0] = Digits::fist();
            a.digits[1] = Digits::fist();
            (
                0,
                Pace {
                    head: [0.05, 0.60],
                    trunk: [0.05, 0.58],
                    hips: [0.06, 0.64],
                    hands: [[0.0, 0.48], [0.0, 0.48]],
                },
            )
        }
        Act::Lift | Act::Carry | Act::PutDown => {
            let [right, left] = [0, 1].map(|k| Side {
                m: lead.m,
                k,
                x: bone::sign(k),
            });
            let (s, _) = match act {
                Act::Lift => moment(t, &[0., Act::HOLDS]),
                Act::PutDown => {
                    let (s, x) = moment(t, &[0., Act::LEAVES]);
                    ([0, 2][s as usize], x)
                }
                _ => (1, t),
            };
            over = match act {
                Act::Lift => t > Act::LIFTED,
                Act::PutDown => t > Act::EMPTY,
                _ => false,
            };
            match s {
                0 => {
                    // The lower it stands, the more the knees do.
                    let at = w.lies.unwrap_or(Vec3::new(0., 0.14, 0.44));
                    let deep = ((1.02 - at.y) / 0.86).clamp(0., 1.);
                    a.shift.y -= 0.46 * deep;
                    a.shift.z -= 0.05 * deep;
                    a.pelvis.x += 0.08 + 0.20 * deep;
                    a.waist.x += 0.06 + 0.30 * deep;
                    a.chest.x += 0.04 + 0.22 * deep;
                    a.head.x -= 0.10 * deep;
                    a.knees = 0.45 * deep;
                    a.feet = [Vec2::new(-0.15, -0.02), Vec2::new(0.15, 0.03)];
                    a.turns = [-0.26, 0.26];
                    a.look = 0.8;
                    for side in [right, left] {
                        let spot = Spot {
                            bone: OPEN,
                            at: at + side.v(0.225, 0., 0.),
                            out: side.v(0.90, -0.42, 0.).normalize(),
                        };
                        let along = side.v(-0.16, -0.30, 0.94).normalize();
                        a.hands[side.k] = Hold::On(Contact::new(spot, along, Touch::Palm).elbow(
                            side.x * 0.62,
                            -0.60,
                            -0.10,
                            0.6,
                        ));
                        a.digits[side.k] = Digits::cup();
                    }
                    let pace = Pace {
                        head: [0., 0.55],
                        trunk: [0., 0.70],
                        hips: [0., 0.72],
                        hands: [[0.04, 0.66], [0.08, 0.68]],
                    };
                    (0, pace)
                }
                1 => {
                    // The back leans against the weight, and gives a little
                    // with every breath.
                    let sway = (w.clock as f32 * 1.7).sin() * 0.006;
                    a.shift.y -= 0.015;
                    a.pelvis.x -= 0.02;
                    a.waist.x -= 0.05 + sway;
                    a.chest.x -= 0.03;
                    a.head.x += 0.05;
                    a.shrug(0.03, 0.02);
                    a.look = 0.6;
                    for side in [right, left] {
                        a.hands[side.k] = Hold::On(
                            side.air(
                                0.225,
                                1.02 + sway,
                                0.27,
                                Vec3::new(-0.20, 0.10, 0.97).normalize(),
                                Vec3::new(-0.86, 0.50, 0.).normalize(),
                            )
                            .elbow(side.x * 0.42, -0.90, -0.30, 0.8),
                        );
                        a.digits[side.k] = Digits::cup();
                    }
                    let pace = Pace {
                        head: [0.05, 0.75],
                        trunk: [0., 0.80],
                        hips: [0., 0.72],
                        hands: [[0., 0.76], [0., 0.76]],
                    };
                    (1, pace)
                }
                _ => {
                    // A straight back again, and a breath.
                    a.bend(-0.03);
                    a.look = 0.3;
                    a.digits = [Digits::loose(); 2];
                    (2, Pace::of(0.62))
                }
            }
        }
        Act::Shoulder => {
            over = false;
            let right = Side {
                m: lead.m,
                k: 0,
                x: bone::sign(0),
            };
            let sway = (w.clock as f32 * 1.6).sin() * 0.005;
            // The trunk leans away under it and the head makes room.
            let x = right.x;
            a.shift.y -= 0.02;
            a.pelvis.z += 0.03 * x;
            a.waist.z += (0.06 + sway) * x;
            a.waist.x += 0.05;
            a.chest.x += 0.05;
            a.head.z += 0.10 * x;
            a.girdle[0][0] += 0.07;
            a.look = 0.5;
            a.hands[0] = Hold::On(
                right
                    .air(
                        0.215,
                        1.55 + lead.up() + sway,
                        0.13,
                        Vec3::new(-0.10, 0.80, -0.58).normalize(),
                        Vec3::new(-0.55, 0.30, -0.78).normalize(),
                    )
                    .elbow(right.x * 0.52, -0.62, 0.58, 0.8),
            );
            a.digits[0] = Digits::cup();
            let pace = Pace {
                head: [0.05, 0.60],
                trunk: [0., 0.62],
                hips: [0., 0.64],
                hands: [[0., 0.62], [0., 0.60]],
            };
            (0, pace)
        }
        Act::Browse => {
            over = false;
            // Reach, take, turn it in the light, lay it back; each time
            // somewhere else on the table and with a will of its own.
            let long = 3.4;
            let n = (t / long).floor();
            let (s, _) = moment(t - n * long, &[0., 0.75, 1.0, 2.45, 3.0]);
            let draw = |j: u64| unit(seed, 0xB20 + 8 * n as u64 + j);
            let k = usize::from(draw(1) < 0.4);
            let [near, far] = [k, 1 - k].map(|k| Side {
                m: lead.m,
                k,
                x: bone::sign(k),
            });
            let table = w.lies.unwrap_or(Vec3::new(0., 0.95, 0.52));
            let to = |d: f32| {
                Vec3::new(
                    near.x * (0.06 + 0.22 * d),
                    table.y + 0.03,
                    table.z.clamp(0.42, 0.60),
                )
            };
            a.feet = [Vec2::new(-0.11, -0.02), Vec2::new(0.11, 0.03)];
            match s {
                0 | 1 | 3 => {
                    let at = to(if s == 3 { draw(3) } else { draw(2) });
                    a.pelvis.x += 0.06;
                    a.waist.x += 0.14;
                    a.chest += Vec3::new(0.12, 0.10 * near.x, 0.);
                    a.head.x += 0.18;
                    a.look = 0.2;
                    let spot = Spot {
                        bone: OPEN,
                        at,
                        out: Vec3::new(0., 0.96, -0.28).normalize(),
                    };
                    let along = near.v(0.08, 0., 1.).normalize();
                    a.hands[near.k] = Hold::On(Contact::new(spot, along, Touch::Palm).elbow(
                        near.x * 0.62,
                        -0.62,
                        -0.05,
                        0.6,
                    ));
                    a.digits[near.k] = if s == 0 {
                        Digits::loose()
                    } else {
                        Digits::cup()
                    };
                }
                2 => {
                    a.head += Vec3::new(0.24, 0.10 * near.x, 0.07 * near.x);
                    a.look = 0.;
                    let turn = (t * 2.6).sin() * 0.25;
                    a.hands[near.k] = Hold::On(near.air(
                        0.09,
                        1.20 + 0.5 * lead.up(),
                        0.27,
                        Vec3::new(-0.45, 0.30 + turn, 0.84).normalize(),
                        Vec3::new(-0.25 + turn, 0.92, -0.30).normalize(),
                    ));
                    a.digits[near.k] = Digits::cup();
                }
                _ => a.head.x += 0.10,
            }
            if draw(4) < 0.45 {
                a.hands[far.k] = Hold::On(far.hip());
                a.digits[far.k] = Digits::cup();
            }
            let pace = Pace::of(0.66).hand(near.k, 0., 0.62);
            (5 * n as u32 + s, pace)
        }
        Act::Tell => {
            over = false;
            let (n, x) = phrase(seed, t);
            let cur = tell_phrase(a, w, seed, n, x, g, way, k, o);
            const BLEND: f32 = 0.48;
            if n > 0 && x < BLEND {
                let prev_len = 1.5 + 1.5 * unit(seed, 899 + 16 * u64::from(n - 1));
                let prev = tell_phrase(a, w, seed, n - 1, prev_len, g, way, k, o);
                let u = (x / BLEND).clamp(0., 1.);
                let w_head = crate::math::reach((u / 0.78).clamp(0., 1.));
                let w_body = crate::math::reach(u);
                let mut w_hands = [0.; 2];
                w_hands[k] = crate::math::reach(((u - 0.04) / 0.92).clamp(0., 1.));
                w_hands[o] = crate::math::reach(((u - 0.10) / 0.90).clamp(0., 1.));
                *a = Aim::morph(&prev, &cur, w_body, w_head, w_hands);
            } else {
                *a = cur;
            }
            let pace = Pace::of(0.55).hand(k, 0.0, 0.50).hand(o, 0.05, 0.55);
            (0, pace)
        }
    };
    Moment { step, pace, over }
}

/// Evaluates one conversational `Act::Tell` phrase as a pure stack `Aim` so
/// consecutive phrases morph smoothly without dropping arms to rest in between.
#[allow(clippy::too_many_arguments)]
fn tell_phrase(
    base: &Aim,
    w: &Who,
    seed: u64,
    n: u32,
    x: f32,
    g: f32,
    way: f32,
    k: usize,
    o: usize,
) -> Aim {
    let mut a = *base;
    let draw = |key: u64| unit(seed, 900 + key + 16 * u64::from(n));
    let rest = n > 0 && draw(0) < 0.20;
    let both_hands = !rest && draw(1) < 0.20 + 0.25 * g;
    let turned = if n > 0 && draw(2) < 0.22 { o } else { k };
    let beat = w.stress;
    let size = 0.72 + 0.34 * g;
    let to = signed(seed, 903 + 16 * u64::from(n));
    let drift = |key: u64, rate: f32| wander(seed, key, w.clock, rate);

    a.weight = 0.55 * way + 0.2 * to + 0.04 * drift(41, 0.21);
    a.bend(0.025 + 0.02 * g + 0.008 * drift(42, 0.27))
        .twist(0.05 * to + 0.015 * drift(43, 0.19))
        .lean(0.02 * to + 0.010 * drift(44, 0.23));
    a.head += Vec3::new(
        0.01 + 0.014 * drift(45, 0.33),
        0.03 * to + 0.018 * drift(46, 0.24),
        0.05 * to + 0.012 * drift(47, 0.29),
    );
    a.look = 0.9;
    a.toward = 0.15;
    for i in 0..2 {
        if rest || !(both_hands || i == turned) {
            // One that holds a wound goes on doing it.
            if matches!(a.hands[i], Hold::On(_)) {
                continue;
            }
            // Soft lowered conversational ready-pose so arms never snap stiffly down.
            let ready_elbow = if rest { 0.42 } else { 0.48 };
            let ready_fwd = if rest { 0.07 } else { 0.09 };
            a.hang(i, |h| {
                h.elbow = h.elbow.max(ready_elbow) + 0.03 * drift(50 + i as u64, 0.37);
                h.forward = h.forward.max(ready_fwd) + 0.015 * drift(52 + i as u64, 0.31);
                h.out = h.out.max(0.06);
                h.plumb = 0.55;
            });
            a.digits[i] = Digits::loose();
            continue;
        }
        let own = if i == turned { 1. } else { 0.84 };
        let shape = draw(4);
        let (roll, inward, wrist) = if shape < 0.46 {
            (-0.95 + 0.25 * draw(5), -0.20 + 0.30 * draw(6), [-0.20, 0.])
        } else if shape < 0.82 {
            (-0.10 + 0.25 * draw(5), 0.12 + 0.20 * draw(6), [-0.05, 0.10])
        } else {
            (0.55 + 0.25 * draw(5), 0.02 + 0.2 * draw(6), [-0.18, 0.])
        };
        let late = smooth(x / 0.5);
        a.hang(i, |h| {
            h.forward =
                (0.15 + 0.17 * draw(7)) * size + 0.05 * beat + 0.02 * drift(24 + i as u64, 0.43);
            h.out = 0.10 + 0.10 * draw(8) * own + 0.015 * beat + 0.012 * drift(26 + i as u64, 0.35);
            h.inward = inward * own;
            h.elbow = (1.32 + 0.30 * draw(9)) * size.min(1.02) * own - (0.15 + 0.06 * g) * beat
                + 0.04 * drift(20 + i as u64, 0.55) * late;
            h.roll = roll + 0.08 * drift(28 + i as u64, 0.41);
            h.wrist = [
                wrist[0] + 0.24 * beat + 0.06 * drift(30 + i as u64, 0.58),
                wrist[1] + 0.04 * drift(32 + i as u64, 0.47),
            ];
            h.plumb = 0.35;
        });
        a.girdle[i][0] += 0.030 * own;
        a.girdle[i][1] += (0.045 + 0.02 * beat) * own;
        a.digits[i] = if shape < 0.46 {
            Digits::offer().lerp(&Digits::loose(), 0.35)
        } else if shape < 0.82 {
            Digits::loose().lerp(&Digits::flat(), 0.35)
        } else {
            Digits::pinch().lerp(&Digits::loose(), 0.45)
        };
        for finger in &mut a.digits[i].bend[1..5] {
            finger[1] -= 0.10 * beat;
        }
    }
    a
}

/// The hand that goes to a place that hurts, for somebody who favours `own`.
fn guard_hand(place: Place, own: usize) -> usize {
    match place {
        Place::Arm(k) => 1 - k,
        Place::Leg(k) => k,
        _ => own,
    }
}

/// Which phrase the words are in after `t` seconds, and since when. They are
/// one and a half to three seconds long, never two alike.
fn phrase(seed: u64, t: f32) -> (u32, f32) {
    let (mut start, mut n) = (0., 0_u32);
    loop {
        let long = 1.5 + 1.5 * unit(seed, 899 + 16 * u64::from(n));
        if t < start + long || n > 4000 {
            return (n, t - start);
        }
        start += long;
        n += 1;
    }
}

/// Lays the palm of the second hand in the palm of the first, turned by
/// `cross` toward its thumb and `along` further up it.
fn meet(a: &mut Aim, side: &Side, palm: &crate::rig::Palm, wrist: Vec3, cross: f32, along: f32) {
    let (s, c) = cross.sin_cos();
    let first = 1 - side.k;
    let elbow = match a.hands[first] {
        Hold::On(f) => f.elbow * Vec3::new(-1., 1., 1.),
        Hold::Hang(_) => Vec3::new(side.x * 0.7, -0.7, -0.1),
    };
    a.first = first;
    a.hands[side.k] = Hold::On(
        side.on(
            Spot {
                bone: bone::of(first, bone::HAND),
                at: wrist + palm.along * (0.073 + along) + palm.face * 0.023,
                out: palm.face,
            },
            palm.along * c + palm.thumb * s,
            Touch::Palm,
        )
        .elbow(elbow.x, elbow.y, elbow.z, 0.7),
    );
}

/// One hand on the other upper arm, the other tucked under it.
fn fold_arms(a: &mut Aim, lead: &Side, other: &Side) {
    let m = lead.m;
    a.first = other.k;
    // The under arm first: across the ribs, the hand in the other elbow.
    let [front, _, side] = m.slice(1.17);
    let under = Spot {
        bone: bone::RIBS,
        at: Vec3::new(lead.x * (side * 0.62), 1.175, front * 0.86 + 0.012),
        out: Vec3::new(lead.x * 0.42, 0., 0.9).normalize(),
    };
    a.hands[other.k] = Hold::On(
        other
            .on(under, other.v(-0.97, 0.10, 0.), Touch::Palm)
            .gap(0.006)
            .elbow(other.x * 0.70, -0.70, 0.15, 0.8),
    );
    a.digits[other.k] = Digits::flat();
    let held = if m.embraces {
        let spot = m.sleeve[other.k].by(-other.x * 0.012, -0.030, 0.006);
        lead.on(spot, lead.v(-0.80, 0.28, -0.20), Touch::Palm)
    } else {
        // Past a full chest it gets no further than the crook of that arm.
        let spot = m.forearm[other.k].by(-other.x * 0.006, 0.020, 0.);
        lead.on(
            spot.facing(other.v(0.45, 0., 0.89)),
            other.v(0.24, 0.94, -0.12),
            Touch::Palm,
        )
    };
    a.hands[lead.k] = Hold::On(held.gap(0.003).elbow(lead.x * 0.62, -0.70, 0.40, 0.8));
    a.digits[lead.k] = if m.embraces {
        Digits::cup()
    } else {
        Digits::wrap()
    };
}

/// Whether somebody of this build gets hold of the other upper arm in front
/// of the chest. A full chest, wide shoulders and short arms prevent it, and
/// what they do instead has to be known before they try.
pub fn embraces(s: &Skeleton, m: &Marks, mut aim: Aim) -> bool {
    let mut marks = m.clone();
    marks.embraces = true;
    let side = |k: usize| Side {
        m: &marks,
        k,
        x: bone::sign(k),
    };
    fold_arms(&mut aim, &side(0), &side(1));
    let way = Way {
        dt: 1. / 30.,
        root: Vec3::ZERO,
        facing: 0.,
        scale: 1.,
        ground: &|_, _| 0.,
    };
    let mut body = Actor::new(s.clone(), marks.clone(), &way, &aim);
    let scene = Scene {
        way,
        look: None,
        nod: Vec3::ZERO,
        shake: Shake::default(),
        swing: 0.,
        stoop: 0.,
        sway: 1.,
        ahead: 0.,
        beside: None,
    };
    for _ in 0..3 {
        body.step(&aim, &scene);
    }
    body.missed[0] < 0.025
}

/// The arm that holds up the elbow of a thinking hand.
fn prop(side: &Side, m: &Marks) -> Contact {
    let [front, _, _] = m.slice(1.13);
    side.on(
        Spot {
            bone: bone::RIBS,
            at: Vec3::new(-side.x * 0.085, 1.125, front + 0.020),
            out: Vec3::new(-side.x * 0.25, 0.10, 1.).normalize(),
        },
        side.v(-0.99, 0.06, 0.),
        Touch::Palm,
    )
    .gap(0.006)
    .elbow(side.x * 0.75, -0.65, 0.05, 0.7)
}

/// Hands laid in each other low in front.
pub(crate) fn clasp_hands(a: &mut Aim, m: &Marks, k: usize) {
    let lead = Side {
        m,
        k,
        x: bone::sign(k),
    };
    let other = Side {
        m,
        k: 1 - k,
        x: bone::sign(1 - k),
    };
    clasp(a, &lead, &other);
}

fn clasp(a: &mut Aim, lead: &Side, other: &Side) {
    a.first = lead.k;
    a.hands[lead.k] = Hold::On(lead.lap());
    a.digits[lead.k] = Digits::loose();
    // The other lies across its back, so both meet in the middle.
    let mut c = other.lap();
    c.spot = c
        .spot
        .by(-2. * other.x * 0.014 + other.x * 0.004, 0.010, 0.028);
    a.hands[other.k] = Hold::On(c);
    a.digits[other.k] = Digits::cup().lerp(&Digits::loose(), 0.45);
}

/// Hands held behind the back.
pub(crate) fn hands_behind(a: &mut Aim, m: &Marks, k: usize, h: &Hands) {
    let lead = Side {
        m,
        k,
        x: bone::sign(k),
    };
    let other = Side {
        m,
        k: 1 - k,
        x: bone::sign(1 - k),
    };
    behind(a, &lead, &other, h);
}

fn behind(a: &mut Aim, lead: &Side, other: &Side, h: &Hands) {
    // One hand lies on the back with its palm away from it and closes round
    // the wrist of the other, which just hangs there.
    a.first = lead.k;
    a.hands[lead.k] = Hold::On(lead.back());
    a.digits[lead.k] = Digits::cup().lerp(&Digits::fist(), 0.34);
    let p = &h.palm[lead.k];
    let along = (p.along * -0.14 - p.thumb * 0.99).normalize();
    let spot = Spot {
        bone: bone::of(lead.k, bone::HAND),
        at: h.wrist[lead.k] + p.along * 0.078 + p.face * 0.024 + along * 0.045,
        out: p.face,
    };
    a.hands[other.k] = Hold::On(other.on(spot, along, Touch::Back).gap(0.006).elbow(
        other.x * 0.90,
        -0.30,
        -0.45,
        0.7,
    ));
    a.digits[other.k] = Digits::loose();
}

/// One hand on a hip.
pub(crate) fn hand_on_hip(a: &mut Aim, m: &Marks, k: usize) {
    let side = Side {
        m,
        k,
        x: bone::sign(k),
    };
    a.hands[k] = Hold::On(side.hip());
    a.digits[k] = Digits::cup();
}

/// One hand holding the other arm.
pub(crate) fn hold_arm(a: &mut Aim, m: &Marks, k: usize) {
    let side = Side {
        m,
        k,
        x: bone::sign(k),
    };
    a.first = 1 - k;
    a.hands[k] = Hold::On(side.forearm());
    a.digits[k] = Digits::cup().lerp(&Digits::fist(), 0.22);
    a.hang(1 - k, |h| {
        h.inward = 0.62;
        h.forward = 0.10;
        h.elbow = 0.98;
        h.roll = 0.35;
    });
}

/// Both arms folded.
pub(crate) fn arms_folded(a: &mut Aim, m: &Marks, k: usize) {
    let lead = Side {
        m,
        k,
        x: bone::sign(k),
    };
    let other = Side {
        m,
        k: 1 - k,
        x: bone::sign(1 - k),
    };
    fold_arms(a, &lead, &other);
}
