//! Pure-Rust Conditional Motion VAE + Gated Mixture-of-Experts (MoE) stepper.
//!
//! Architecture draws from:
//! - *Learned Motion Matching* (Holden et al., SIGGRAPH 2020)
//! - *Character Controllers using Motion VAEs* (Ling et al., SIGGRAPH 2020)
//! - *DeepPhase / MANN* (Starke et al., SIGGRAPH 2019 / 2022)
//! - *Gesticulator / ConvoFusion / SemTalk / Hensel et al.* for speech-linked
//!   semantic gesture conditioning and stress lookahead.
//!
//! Zero external ML crates: runs completely allocation-free at runtime inside
//! `chronicles_motion`, feeding `Aim` + expressive 3D hands directly into the
//! existing procedural `Actor` IK/balance/foot-planting solver.
#![allow(clippy::needless_range_loop)]

use crate::{
    act::Act,
    actor::Shake,
    aim::Aim,
    bone,
    corpus::MotionSample,
    hand::{Hang, Hold},
    ik,
    math::{lerp, log, smooth},
    person::Mood,
    pose::{Digits, Joints, Pose},
    rig::Skeleton,
};
use glam::{Quat, Vec3};
use std::f32::consts::TAU;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub const POSE_DIM: usize = 48;
pub const COND_DIM: usize = 24;
pub const LATENT_DIM: usize = 8;
pub const IN_DIM: usize = POSE_DIM + COND_DIM + LATENT_DIM;
pub const NUM_EXPERTS: usize = 6;
pub const GATE_HIDDEN: usize = 32;
pub const EXPERT_HIDDEN: usize = 64;
pub const STEP_DT: f32 = 1.0 / 30.0;
/// Contraction-stable target blending factor: `next = prev + GAMMA * (target - prev)`.
pub const GAMMA: f32 = 0.30;

const MAGIC: &[u8; 4] = b"CMNN";
const VERSION: u32 = 3;

/// High-level semantic body-language intent vector shared across procedural
/// corpus labelling, runtime neural inference, and the conversation LLM.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyIntent {
    /// Negative (sorrow/disgust) `-1` to positive (warmth/joy) `+1`.
    pub valence: f32,
    /// Calm/low energy `0` to intense/agitated `1`.
    pub arousal: f32,
    /// Submissive/shrinking `-1` to confident/commanding `+1`.
    pub dominance: f32,
    /// Closed/guarded `-1` to wide/expansive `+1`.
    pub openness: f32,
    /// Recoiling/withdrawing `-1` to leaning forward `+1`.
    pub toward: f32,
    /// Hands resting near body `0` to reaching far outward `1`.
    pub reach: f32,
    /// Low/drooping `-1` to lifted/upright `+1`.
    pub height: f32,
    /// Slow/deliberate `0.3` to quick/brisk `1.8`.
    pub tempo: f32,
    /// Asymmetric one-hand gesture `-1` to mirrored two-hand `+1`.
    pub symmetry: f32,
    /// Relaxed `0` to rigid/tense `1`.
    pub tension: f32,
}

impl BodyIntent {
    pub fn neutral() -> Self {
        Self {
            valence: 0.0,
            arousal: 0.15,
            dominance: 0.0,
            openness: 0.0,
            toward: 0.0,
            reach: 0.12,
            height: 0.0,
            tempo: 0.9,
            symmetry: 0.0,
            tension: 0.12,
        }
    }

    pub fn clamped(self) -> Self {
        let c = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
        Self {
            valence: c(self.valence, -1.0, 1.0),
            arousal: c(self.arousal, 0.0, 1.0),
            dominance: c(self.dominance, -1.0, 1.0),
            openness: c(self.openness, -1.0, 1.0),
            toward: c(self.toward, -1.0, 1.0),
            reach: c(self.reach, 0.0, 1.0),
            height: c(self.height, -1.0, 1.0),
            tempo: c(self.tempo, 0.35, 1.8),
            symmetry: c(self.symmetry, -1.0, 1.0),
            tension: c(self.tension, 0.0, 1.0),
        }
    }

    pub fn to_array(self) -> [f32; 10] {
        [
            self.valence,
            self.arousal,
            self.dominance,
            self.openness,
            self.toward,
            self.reach,
            self.height,
            self.tempo,
            self.symmetry,
            self.tension,
        ]
    }

    pub fn lerp(self, to: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            valence: lerp(self.valence, to.valence, t),
            arousal: lerp(self.arousal, to.arousal, t),
            dominance: lerp(self.dominance, to.dominance, t),
            openness: lerp(self.openness, to.openness, t),
            toward: lerp(self.toward, to.toward, t),
            reach: lerp(self.reach, to.reach, t),
            height: lerp(self.height, to.height, t),
            tempo: lerp(self.tempo, to.tempo, t),
            symmetry: lerp(self.symmetry, to.symmetry, t),
            tension: lerp(self.tension, to.tension, t),
        }
    }

    /// Map any of the 59 procedural `Act`s + `Mood` into a semantic intent label
    /// so every recorded procedural animation teaches the neural manifold cleanly.
    #[allow(clippy::needless_update)]
    pub fn from_act(act: Act, mood: &Mood, strength: f32) -> Self {
        let s = strength.clamp(0.15, 1.2);
        let mut out = match act {
            // Laughter
            Act::Chuckle => Self { valence: 0.65, arousal: 0.48, openness: 0.25, toward: 0.1, reach: 0.15, height: 0.15, tempo: 1.15, symmetry: 0.1, tension: 0.1, ..Self::neutral() },
            Act::CoverMouth => Self { valence: 0.72, arousal: 0.60, openness: -0.20, toward: 0.05, reach: 0.42, height: 0.35, tempo: 1.25, symmetry: -0.6, tension: 0.15, ..Self::neutral() },
            Act::HoldBelly => Self { valence: 0.85, arousal: 0.78, openness: 0.45, toward: 0.25, reach: 0.30, height: -0.20, tempo: 1.35, symmetry: 0.7, tension: 0.20, ..Self::neutral() },
            Act::DoubleOver => Self { valence: 0.92, arousal: 0.90, openness: 0.50, toward: 0.35, reach: 0.35, height: -0.45, tempo: 1.45, symmetry: 0.8, tension: 0.25, ..Self::neutral() },
            // Tears
            Act::HideFace => Self { valence: -0.85, arousal: 0.62, dominance: -0.65, openness: -0.80, toward: -0.20, reach: 0.48, height: -0.28, tempo: 0.72, symmetry: 0.9, tension: 0.65, ..Self::neutral() },
            Act::HideEyes => Self { valence: -0.78, arousal: 0.55, dominance: -0.58, openness: -0.72, toward: -0.15, reach: 0.52, height: -0.15, tempo: 0.75, symmetry: 0.85, tension: 0.60, ..Self::neutral() },
            Act::WipeTears => Self { valence: -0.62, arousal: 0.36, dominance: -0.45, openness: -0.35, toward: -0.05, reach: 0.46, height: -0.08, tempo: 0.68, symmetry: -0.65, tension: 0.38, ..Self::neutral() },
            Act::CrouchCrying => Self { valence: -0.95, arousal: 0.72, dominance: -0.90, openness: -0.92, toward: -0.35, reach: 0.45, height: -0.82, tempo: 0.65, symmetry: 0.85, tension: 0.72, ..Self::neutral() },
            // Anger
            Act::AlmostSlap => Self { valence: -0.88, arousal: 0.96, dominance: 0.85, openness: 0.78, toward: 0.62, reach: 0.92, height: 0.52, tempo: 1.65, symmetry: -0.9, tension: 0.92, ..Self::neutral() },
            Act::Fists => Self { valence: -0.75, arousal: 0.74, dominance: 0.62, openness: -0.25, toward: 0.25, reach: 0.28, height: 0.20, tempo: 1.20, symmetry: 0.75, tension: 0.94, ..Self::neutral() },
            Act::Point => Self { valence: -0.35, arousal: 0.62, dominance: 0.72, openness: 0.55, toward: 0.48, reach: 0.88, height: 0.32, tempo: 1.28, symmetry: -0.88, tension: 0.68, ..Self::neutral() },
            Act::HandsOnHips => Self { valence: -0.20, arousal: 0.45, dominance: 0.78, openness: 0.68, toward: 0.20, reach: 0.22, height: 0.36, tempo: 0.90, symmetry: 0.90, tension: 0.56, ..Self::neutral() },
            Act::TurnAway => Self { valence: -0.58, arousal: 0.38, dominance: -0.10, openness: -0.52, toward: -0.68, reach: 0.16, height: 0.05, tempo: 0.82, symmetry: -0.50, tension: 0.52, ..Self::neutral() },
            // Shyness
            Act::CrouchShy => Self { valence: 0.18, arousal: 0.42, dominance: -0.62, openness: -0.72, toward: -0.22, reach: 0.35, height: -0.45, tempo: 0.85, symmetry: 0.40, tension: 0.48, ..Self::neutral() },
            Act::HoldCheeks => Self { valence: 0.48, arousal: 0.52, dominance: -0.35, openness: -0.42, toward: 0.08, reach: 0.48, height: 0.25, tempo: 0.95, symmetry: 0.85, tension: 0.32, ..Self::neutral() },
            Act::PeekThroughHands => Self { valence: 0.22, arousal: 0.48, dominance: -0.48, openness: -0.65, toward: -0.12, reach: 0.52, height: 0.20, tempo: 0.88, symmetry: 0.80, tension: 0.42, ..Self::neutral() },
            Act::RubNeck => Self { valence: 0.02, arousal: 0.28, dominance: -0.38, openness: -0.18, toward: -0.05, reach: 0.46, height: 0.12, tempo: 0.78, symmetry: -0.72, tension: 0.34, ..Self::neutral() },
            Act::Fidget => Self { valence: -0.08, arousal: 0.35, dominance: -0.32, openness: -0.38, toward: -0.02, reach: 0.22, height: -0.06, tempo: 1.15, symmetry: 0.35, tension: 0.44, ..Self::neutral() },
            Act::TuckHair | Act::TwirlHair => Self { valence: 0.28, arousal: 0.26, dominance: -0.18, openness: -0.15, toward: 0.05, reach: 0.45, height: 0.28, tempo: 0.76, symmetry: -0.82, tension: 0.22, ..Self::neutral() },
            Act::TieHair | Act::LetDownHair => Self { valence: 0.15, arousal: 0.30, dominance: 0.05, openness: 0.28, toward: -0.05, reach: 0.58, height: 0.52, tempo: 0.78, symmetry: 0.82, tension: 0.26, ..Self::neutral() },
            // Showing off
            Act::LeanClose => Self { valence: 0.22, arousal: 0.45, dominance: 0.48, openness: 0.32, toward: 0.72, reach: 0.35, height: 0.18, tempo: 0.92, symmetry: 0.10, tension: 0.36, ..Self::neutral() },
            Act::ThumbToChest => Self { valence: 0.35, arousal: 0.50, dominance: 0.75, openness: 0.38, toward: 0.18, reach: 0.38, height: 0.38, tempo: 1.05, symmetry: -0.72, tension: 0.34, ..Self::neutral() },
            Act::ChinUp => Self { valence: 0.25, arousal: 0.32, dominance: 0.88, openness: 0.52, toward: 0.02, reach: 0.14, height: 0.62, tempo: 0.80, symmetry: 0.45, tension: 0.40, ..Self::neutral() },
            Act::FoldArms => Self { valence: -0.18, arousal: 0.20, dominance: 0.45, openness: -0.72, toward: -0.12, reach: 0.18, height: 0.22, tempo: 0.72, symmetry: 0.75, tension: 0.48, ..Self::neutral() },
            // Sorrow & worry
            Act::Slump => Self { valence: -0.68, arousal: 0.12, dominance: -0.65, openness: -0.45, toward: -0.10, reach: 0.08, height: -0.65, tempo: 0.58, symmetry: 0.20, tension: 0.16, ..Self::neutral() },
            Act::HugSelf => Self { valence: -0.55, arousal: 0.25, dominance: -0.52, openness: -0.82, toward: -0.18, reach: 0.20, height: -0.25, tempo: 0.66, symmetry: 0.78, tension: 0.45, ..Self::neutral() },
            Act::WringHands => Self { valence: -0.48, arousal: 0.52, dominance: -0.48, openness: -0.52, toward: 0.08, reach: 0.30, height: -0.18, tempo: 1.18, symmetry: 0.80, tension: 0.66, ..Self::neutral() },
            Act::HandToChest => Self { valence: 0.12, arousal: 0.34, dominance: -0.10, openness: -0.22, toward: 0.12, reach: 0.34, height: 0.12, tempo: 0.80, symmetry: -0.65, tension: 0.38, ..Self::neutral() },
            // Fear & surprise
            Act::BackAway => Self { valence: -0.72, arousal: 0.84, dominance: -0.75, openness: -0.35, toward: -0.88, reach: 0.62, height: -0.20, tempo: 1.52, symmetry: 0.65, tension: 0.84, ..Self::neutral() },
            Act::Shrink => Self { valence: -0.70, arousal: 0.68, dominance: -0.82, openness: -0.84, toward: -0.60, reach: 0.28, height: -0.58, tempo: 1.25, symmetry: 0.60, tension: 0.78, ..Self::neutral() },
            Act::Freeze => Self { valence: -0.45, arousal: 0.72, dominance: -0.45, openness: -0.40, toward: -0.25, reach: 0.15, height: 0.08, tempo: 0.40, symmetry: 0.35, tension: 0.96, ..Self::neutral() },
            Act::Start => Self { valence: -0.28, arousal: 0.92, dominance: -0.30, openness: 0.35, toward: -0.55, reach: 0.56, height: 0.38, tempo: 1.72, symmetry: 0.70, tension: 0.88, ..Self::neutral() },
            // Fondness & thanks
            Act::ClaspHands => Self { valence: 0.75, arousal: 0.40, dominance: -0.05, openness: -0.10, toward: 0.30, reach: 0.38, height: 0.22, tempo: 0.88, symmetry: 0.92, tension: 0.22, ..Self::neutral() },
            Act::HandOnHeart => Self { valence: 0.80, arousal: 0.35, dominance: 0.08, openness: 0.18, toward: 0.28, reach: 0.32, height: 0.25, tempo: 0.76, symmetry: -0.72, tension: 0.18, ..Self::neutral() },
            Act::Bow => Self { valence: 0.45, arousal: 0.24, dominance: -0.48, openness: -0.28, toward: 0.52, reach: 0.18, height: -0.55, tempo: 0.70, symmetry: 0.80, tension: 0.24, ..Self::neutral() },
            // Thought
            Act::HandToChin => Self { valence: 0.05, arousal: 0.22, dominance: 0.15, openness: -0.22, toward: 0.08, reach: 0.42, height: 0.18, tempo: 0.72, symmetry: -0.78, tension: 0.28, ..Self::neutral() },
            Act::ScratchHead => Self { valence: -0.06, arousal: 0.36, dominance: -0.22, openness: 0.08, toward: -0.02, reach: 0.52, height: 0.38, tempo: 0.92, symmetry: -0.82, tension: 0.30, ..Self::neutral() },
            Act::Shrug => Self { valence: 0.0, arousal: 0.42, dominance: -0.18, openness: 0.65, toward: -0.04, reach: 0.46, height: 0.22, tempo: 1.08, symmetry: 0.92, tension: 0.26, ..Self::neutral() },
            Act::LeanIn => Self { valence: 0.24, arousal: 0.38, dominance: 0.22, openness: 0.30, toward: 0.62, reach: 0.28, height: 0.06, tempo: 0.88, symmetry: 0.15, tension: 0.28, ..Self::neutral() },
            // Misc
            Act::PleadPalms => Self { valence: -0.42, arousal: 0.64, dominance: -0.68, openness: 0.52, toward: 0.58, reach: 0.72, height: -0.12, tempo: 1.05, symmetry: 0.92, tension: 0.58, ..Self::neutral() },
            Act::WardOff => Self { valence: -0.58, arousal: 0.76, dominance: -0.22, openness: 0.45, toward: -0.62, reach: 0.80, height: 0.15, tempo: 1.40, symmetry: 0.72, tension: 0.80, ..Self::neutral() },
            Act::HangHead => Self { valence: -0.66, arousal: 0.10, dominance: -0.72, openness: -0.42, toward: -0.08, reach: 0.08, height: -0.68, tempo: 0.55, symmetry: 0.30, tension: 0.20, ..Self::neutral() },
            Act::LetGo => Self { valence: -0.15, arousal: 0.14, dominance: -0.22, openness: 0.12, toward: -0.12, reach: 0.16, height: -0.22, tempo: 0.60, symmetry: 0.55, tension: 0.06, ..Self::neutral() },
            Act::RubEyes => Self { valence: -0.28, arousal: 0.18, dominance: -0.25, openness: -0.28, toward: -0.05, reach: 0.50, height: 0.18, tempo: 0.68, symmetry: 0.45, tension: 0.22, ..Self::neutral() },
            Act::Stretch => Self { valence: 0.22, arousal: 0.34, dominance: 0.32, openness: 0.88, toward: -0.10, reach: 0.82, height: 0.85, tempo: 0.75, symmetry: 0.95, tension: 0.35, ..Self::neutral() },
            Act::RubArms => Self { valence: -0.32, arousal: 0.28, dominance: -0.35, openness: -0.68, toward: -0.12, reach: 0.26, height: -0.14, tempo: 0.95, symmetry: 0.82, tension: 0.52, ..Self::neutral() },
            Act::FistUp => Self { valence: 0.72, arousal: 0.88, dominance: 0.86, openness: 0.62, toward: 0.25, reach: 0.86, height: 0.88, tempo: 1.48, symmetry: -0.78, tension: 0.74, ..Self::neutral() },
            Act::TapFoot => Self { valence: -0.25, arousal: 0.48, dominance: 0.24, openness: -0.35, toward: 0.04, reach: 0.14, height: 0.10, tempo: 1.26, symmetry: 0.20, tension: 0.60, ..Self::neutral() },
            // Pain & shock
            Act::Wince => Self { valence: -0.74, arousal: 0.70, dominance: -0.45, openness: -0.58, toward: -0.28, reach: 0.28, height: -0.24, tempo: 1.32, symmetry: -0.25, tension: 0.86, ..Self::neutral() },
            Act::HoldWound => Self { valence: -0.82, arousal: 0.62, dominance: -0.62, openness: -0.72, toward: -0.18, reach: 0.36, height: -0.38, tempo: 0.78, symmetry: -0.55, tension: 0.82, ..Self::neutral() },
            Act::Buckle => Self { valence: -0.88, arousal: 0.78, dominance: -0.85, openness: -0.58, toward: 0.05, reach: 0.24, height: -0.78, tempo: 1.15, symmetry: 0.25, tension: 0.68, ..Self::neutral() },
            Act::Dizzy => Self { valence: -0.56, arousal: 0.44, dominance: -0.58, openness: 0.15, toward: -0.15, reach: 0.44, height: -0.28, tempo: 0.64, symmetry: -0.40, tension: 0.34, ..Self::neutral() },
            Act::Rock => Self { valence: -0.68, arousal: 0.36, dominance: -0.76, openness: -0.80, toward: 0.0, reach: 0.20, height: -0.55, tempo: 0.72, symmetry: 0.82, tension: 0.56, ..Self::neutral() },
            Act::Cower => Self { valence: -0.92, arousal: 0.86, dominance: -0.94, openness: -0.90, toward: -0.68, reach: 0.48, height: -0.84, tempo: 1.35, symmetry: 0.85, tension: 0.90, ..Self::neutral() },
            Act::Tend => Self { valence: 0.35, arousal: 0.36, dominance: 0.10, openness: 0.24, toward: 0.70, reach: 0.66, height: -0.72, tempo: 0.74, symmetry: 0.55, tension: 0.30, ..Self::neutral() },
            Act::Pet => Self { valence: 0.70, arousal: 0.30, dominance: 0.08, openness: 0.30, toward: 0.58, reach: 0.62, height: -0.50, tempo: 0.80, symmetry: -0.45, tension: 0.12, ..Self::neutral() },
            Act::ChopTree => Self { valence: 0.05, arousal: 0.78, dominance: 0.62, openness: 0.55, toward: 0.42, reach: 0.78, height: 0.25, tempo: 1.38, symmetry: 0.65, tension: 0.80, ..Self::neutral() },
            Act::LimbTree => Self { valence: 0.05, arousal: 0.62, dominance: 0.35, openness: 0.35, toward: 0.55, reach: 0.66, height: -0.42, tempo: 1.18, symmetry: 0.60, tension: 0.68, ..Self::neutral() },
            Act::SplitLog => Self { valence: 0.05, arousal: 0.82, dominance: 0.70, openness: 0.40, toward: 0.48, reach: 0.82, height: 0.45, tempo: 1.42, symmetry: 0.88, tension: 0.84, ..Self::neutral() },
            Act::Mine => Self { valence: 0.05, arousal: 0.80, dominance: 0.66, openness: 0.40, toward: 0.50, reach: 0.80, height: 0.30, tempo: 1.40, symmetry: 0.80, tension: 0.84, ..Self::neutral() },
            Act::Guard | Act::Slash | Act::Backslash | Act::Thrust | Act::Parry | Act::Deflect | Act::Rebound | Act::Reel | Act::DrawSword | Act::Sheathe => Self { valence: -0.10, arousal: 0.86, dominance: 0.60, openness: 0.20, toward: 0.40, reach: 0.70, height: 0.20, tempo: 1.45, symmetry: -0.40, tension: 0.80, ..Self::neutral() },
            Act::Gather => Self { valence: 0.12, arousal: 0.32, dominance: 0.05, openness: 0.10, toward: 0.55, reach: 0.60, height: -0.60, tempo: 0.90, symmetry: -0.40, tension: 0.22, ..Self::neutral() },
            Act::DragLog => Self { valence: -0.05, arousal: 0.52, dominance: 0.30, openness: -0.15, toward: 0.55, reach: 0.40, height: -0.22, tempo: 0.72, symmetry: 0.85, tension: 0.74, ..Self::neutral() },
            Act::Lift | Act::PutDown => Self { arousal: 0.50, dominance: 0.20, toward: 0.50, reach: 0.60, height: -0.55, tempo: 0.85, symmetry: 0.90, tension: 0.60, ..Self::neutral() },
            Act::Carry => Self { arousal: 0.42, dominance: 0.20, toward: 0.25, reach: 0.40, height: 0.0, tempo: 0.80, symmetry: 0.92, tension: 0.55, ..Self::neutral() },
            Act::Shoulder => Self { arousal: 0.42, dominance: 0.25, toward: 0.15, reach: 0.45, height: 0.50, tempo: 0.80, symmetry: -0.70, tension: 0.55, ..Self::neutral() },
            Act::Browse => Self { valence: 0.20, arousal: 0.30, openness: 0.15, toward: 0.45, reach: 0.60, height: -0.05, tempo: 0.80, symmetry: -0.45, tension: 0.15, ..Self::neutral() },
            Act::Tell => Self { valence: 0.12, arousal: 0.52, dominance: 0.20, openness: 0.48, toward: 0.24, reach: 0.58, height: 0.16, tempo: 1.08, symmetry: 0.15, tension: 0.24, ..Self::neutral() },
        };
        // Modulate by strength & mood context so variations occupy a continuous manifold.
        out.arousal = (out.arousal * (0.55 + 0.45 * s) + 0.18 * (mood.vigour - 1.0)).clamp(0.0, 1.0);
        out.height = (out.height - 0.35 * mood.droop).clamp(-1.0, 1.0);
        out.toward = (out.toward + 0.35 * mood.toward).clamp(-1.0, 1.0);
        out.tension = (out.tension + 0.35 * mood.tense).clamp(0.0, 1.0);
        out.openness = (out.openness - 0.30 * mood.closed).clamp(-1.0, 1.0);
        out.clamped()
    }

    /// Lightweight deterministic encoder for free-form LLM body-language notes
    /// (English & Indonesian) so the model can express gestures outside fixed tables.
    pub fn from_keywords(tone: &str) -> Self {
        let low = tone.to_ascii_lowercase();
        let mut out = Self::neutral();
        let mut hits = 0_u32;
        let mut nudge = |v: f32, a: f32, d: f32, o: f32, tw: f32, r: f32, h: f32, tmp: f32, sym: f32, ten: f32| {
            out.valence += v;
            out.arousal += a;
            out.dominance += d;
            out.openness += o;
            out.toward += tw;
            out.reach += r;
            out.height += h;
            out.tempo += tmp;
            out.symmetry += sym;
            out.tension += ten;
            hits += 1;
        };
        let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
        if has(&["wide", "sweep", "grand", "open", "lebar", "luas", "bentang"]) {
            nudge(0.2, 0.3, 0.25, 0.8, 0.15, 0.65, 0.25, 0.15, 0.7, -0.05);
        }
        if has(&["warm", "gentle", "soft", "kind", "hangat", "lembut", "ramah", "senyum", "smile", "laugh", "tawa"]) {
            nudge(0.7, 0.2, 0.0, 0.35, 0.35, 0.3, 0.2, 0.05, 0.2, -0.1);
        }
        if has(&["point", "accuse", "direct", "tunjuk", "arah", "tegas", "sharp"]) {
            nudge(-0.25, 0.45, 0.65, 0.4, 0.45, 0.75, 0.25, 0.35, -0.85, 0.5);
        }
        if has(&["wary", "guard", "cross", "fold", "closed", "waspada", "tutup", "curiga", "silang"]) {
            nudge(-0.25, 0.15, 0.2, -0.75, -0.25, 0.1, 0.1, -0.15, 0.65, 0.45);
        }
        if has(&["recoil", "flinch", "back", "fear", "afraid", "mundur", "takut", "menghindar", "kaget", "shock"]) {
            nudge(-0.65, 0.7, -0.65, -0.4, -0.8, 0.45, -0.25, 0.6, 0.5, 0.75);
        }
        if has(&["proud", "tall", "chin", "command", "bangga", "tegak", "berwibawa", "angkuh"]) {
            nudge(0.15, 0.25, 0.85, 0.55, 0.1, 0.2, 0.65, -0.05, 0.4, 0.35);
        }
        if has(&["shrug", "unsure", "confus", "bingung", "bahu", "ragu"]) {
            nudge(0.0, 0.25, -0.2, 0.65, -0.05, 0.4, 0.2, 0.15, 0.85, 0.15);
        }
        if has(&["plead", "beg", "pray", "mohon", "minta", "harap"]) {
            nudge(-0.3, 0.45, -0.65, 0.45, 0.55, 0.65, -0.1, 0.15, 0.85, 0.45);
        }
        if has(&["angry", "fist", "clench", "rage", "marah", "kepal", "geram", "kesal", "tense", "tegang"]) {
            nudge(-0.7, 0.65, 0.55, -0.2, 0.3, 0.35, 0.15, 0.35, 0.6, 0.82);
        }
        if has(&["sad", "slump", "heavy", "weary", "tired", "sedih", "lesu", "lelah", "murung", "grief"]) {
            nudge(-0.65, -0.1, -0.6, -0.5, -0.15, 0.05, -0.65, -0.35, 0.25, 0.1);
        }
        if has(&["lean", "closer", "whisper", "curious", "condong", "dekat", "penasaran", "bisik"]) {
            nudge(0.15, 0.25, 0.1, 0.2, 0.68, 0.3, 0.05, 0.05, -0.1, 0.15);
        }
        if has(&["heart", "chest", "sincere", "dada", "jantung", "tulus"]) {
            nudge(0.45, 0.2, 0.0, 0.1, 0.25, 0.3, 0.2, -0.1, -0.7, 0.1);
        }
        if has(&["dismiss", "wave", "brush", "acuh", "lamba", "tolak"]) {
            nudge(-0.35, 0.35, 0.35, 0.45, -0.35, 0.6, 0.1, 0.35, -0.8, 0.3);
        }
        if has(&["think", "chin", "ponder", "pikir", "renung", "dagu"]) {
            nudge(0.0, 0.08, 0.1, -0.25, 0.08, 0.38, 0.15, -0.2, -0.75, 0.2);
        }
        if hits > 1 {
            let k = 1.0 / hits as f32;
            out.valence *= k;
            out.dominance *= k;
            out.openness *= k;
            out.toward *= k;
            out.height *= k;
            out.symmetry *= k;
        }
        out.clamped()
    }
}

/// Per-frame neural animation control signal passed via `Ask::neural`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeuralDrive {
    pub intent: BodyIntent,
    /// Upcoming speech stress (150–300 ms lookahead), `0..1`.
    pub lookahead: f32,
    /// Personality expressiveness scaling, `0.2..1.0`.
    pub expressiveness: f32,
    /// Authority blend over procedural pose, `0..1`.
    pub blend: f32,
    pub talking: bool,
    /// Variation seed (changes per utterance / beat for natural spontaneity).
    pub seed: u64,
}

impl Default for NeuralDrive {
    fn default() -> Self {
        Self {
            intent: BodyIntent::neutral(),
            lookahead: 0.0,
            expressiveness: 0.75,
            blend: 1.0,
            talking: false,
            seed: 0,
        }
    }
}

#[derive(Clone)]
pub struct ExpertWeights {
    pub w1: Box<[f32; EXPERT_HIDDEN * IN_DIM]>,
    pub b1: [f32; EXPERT_HIDDEN],
    pub w2: Box<[f32; EXPERT_HIDDEN * EXPERT_HIDDEN]>,
    pub b2: [f32; EXPERT_HIDDEN],
    pub w3: Box<[f32; POSE_DIM * EXPERT_HIDDEN]>,
    pub b3: [f32; POSE_DIM],
}

impl ExpertWeights {
    fn new_xavier(rng: &mut u64) -> Self {
        let mut init_mat = |out_n: usize, in_n: usize| -> Vec<f32> {
            let scale = (2.0 / (in_n + out_n) as f32).sqrt();
            (0..out_n * in_n)
                .map(|_| (next_rand(rng) * 2.0 - 1.0) * scale)
                .collect()
        };
        let mut w1 = Box::new([0.0_f32; EXPERT_HIDDEN * IN_DIM]);
        w1.copy_from_slice(&init_mat(EXPERT_HIDDEN, IN_DIM));
        let mut w2 = Box::new([0.0_f32; EXPERT_HIDDEN * EXPERT_HIDDEN]);
        w2.copy_from_slice(&init_mat(EXPERT_HIDDEN, EXPERT_HIDDEN));
        let mut w3 = Box::new([0.0_f32; POSE_DIM * EXPERT_HIDDEN]);
        let m3 = init_mat(POSE_DIM, EXPERT_HIDDEN);
        for (dst, src) in w3.iter_mut().zip(m3) {
            *dst = src * 0.15; // Start calm near pose_mean under contraction blending.
        }
        Self {
            w1,
            b1: [0.0; EXPERT_HIDDEN],
            w2,
            b2: [0.0; EXPERT_HIDDEN],
            w3,
            b3: [0.0; POSE_DIM],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TrainStats {
    pub initial_loss: f32,
    pub final_loss: f32,
    pub epochs: usize,
    pub samples: usize,
}

/// Shared, immutable conditional MoE Motion VAE weights (`Send + Sync`).
pub struct NeuralMotion {
    pub pose_mean: [f32; POSE_DIM],
    pub pose_std: [f32; POSE_DIM],
    pub cond_mean: [f32; COND_DIM],
    pub cond_std: [f32; COND_DIM],
    pub gate_w1: Box<[f32; GATE_HIDDEN * IN_DIM]>,
    pub gate_b1: [f32; GATE_HIDDEN],
    pub gate_w2: Box<[f32; NUM_EXPERTS * GATE_HIDDEN]>,
    pub gate_b2: [f32; NUM_EXPERTS],
    pub experts: [ExpertWeights; NUM_EXPERTS],
}

#[inline]
fn next_rand(state: &mut u64) -> f32 {
    let mut z = *state;
    *state = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.0
}

#[inline]
fn gaussian(state: &mut u64) -> f32 {
    let u1 = next_rand(state).max(1e-6);
    let u2 = next_rand(state);
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

#[inline(always)]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0.0_f32; 8];
    let ac = a.chunks_exact(8);
    let bc = b.chunks_exact(8);
    let ar = ac.remainder();
    let br = bc.remainder();
    for (x, y) in ac.zip(bc) {
        s[0] += x[0] * y[0];
        s[1] += x[1] * y[1];
        s[2] += x[2] * y[2];
        s[3] += x[3] * y[3];
        s[4] += x[4] * y[4];
        s[5] += x[5] * y[5];
        s[6] += x[6] * y[6];
        s[7] += x[7] * y[7];
    }
    let mut tail = 0.0_f32;
    for (&x, &y) in ar.iter().zip(br.iter()) {
        tail += x * y;
    }
    ((s[0] + s[1]) + (s[2] + s[3])) + ((s[4] + s[5]) + (s[6] + s[7])) + tail
}

#[inline]
fn silu(x: f32) -> f32 {
    let cx = x.clamp(-18.0, 18.0);
    x / (1.0 + (-cx).exp())
}

#[inline]
fn silu_grad(x: f32) -> f32 {
    let cx = x.clamp(-18.0, 18.0);
    let s = 1.0 / (1.0 + (-cx).exp());
    s * (1.0 + cx * (1.0 - s))
}

impl NeuralMotion {
    /// Allocate a randomly initialized model with given normalization stats.
    fn new_random(
        pose_mean: [f32; POSE_DIM],
        pose_std: [f32; POSE_DIM],
        cond_mean: [f32; COND_DIM],
        cond_std: [f32; COND_DIM],
        seed: u64,
    ) -> Self {
        let mut rng = seed ^ 0x4E4D_5641_4531_0001;
        let g1_scale = (2.0 / (IN_DIM + GATE_HIDDEN) as f32).sqrt();
        let mut gate_w1 = Box::new([0.0_f32; GATE_HIDDEN * IN_DIM]);
        for w in gate_w1.iter_mut() {
            *w = (next_rand(&mut rng) * 2.0 - 1.0) * g1_scale;
        }
        let g2_scale = (2.0 / (GATE_HIDDEN + NUM_EXPERTS) as f32).sqrt();
        let mut gate_w2 = Box::new([0.0_f32; NUM_EXPERTS * GATE_HIDDEN]);
        for w in gate_w2.iter_mut() {
            *w = (next_rand(&mut rng) * 2.0 - 1.0) * g2_scale;
        }
        let experts: [ExpertWeights; NUM_EXPERTS] =
            std::array::from_fn(|_| ExpertWeights::new_xavier(&mut rng));
        Self {
            pose_mean,
            pose_std,
            cond_mean,
            cond_std,
            gate_w1,
            gate_b1: [0.0; GATE_HIDDEN],
            gate_w2,
            gate_b2: [0.0; NUM_EXPERTS],
            experts,
        }
    }

    /// Zero-allocation MoE forward pass predicting the next 48-D pose state.
    pub fn forward(
        &self,
        prev_pose: &[f32; POSE_DIM],
        cond: &[f32; COND_DIM],
        z: &[f32; LATENT_DIM],
    ) -> [f32; POSE_DIM] {
        let mut x = [0.0_f32; IN_DIM];
        for i in 0..POSE_DIM {
            let v = (prev_pose[i] - self.pose_mean[i]) / self.pose_std[i];
            x[i] = if v.is_finite() { v.clamp(-6.0, 6.0) } else { 0.0 };
        }
        for i in 0..COND_DIM {
            let v = (cond[i] - self.cond_mean[i]) / self.cond_std[i];
            x[POSE_DIM + i] = if v.is_finite() { v.clamp(-6.0, 6.0) } else { 0.0 };
        }
        for i in 0..LATENT_DIM {
            let v = z[i];
            x[POSE_DIM + COND_DIM + i] = if v.is_finite() { v.clamp(-3.0, 3.0) } else { 0.0 };
        }

        // Gating network -> softmax weights over the experts.
        let mut gh = [0.0_f32; GATE_HIDDEN];
        for (o, gh_o) in gh.iter_mut().enumerate() {
            let row = o * IN_DIM;
            *gh_o = silu(self.gate_b1[o] + dot(&self.gate_w1[row..row + IN_DIM], &x));
        }
        let mut logits = [0.0_f32; NUM_EXPERTS];
        let mut max_l = f32::NEG_INFINITY;
        for (e, slot) in logits.iter_mut().enumerate() {
            let row = e * GATE_HIDDEN;
            let s = self.gate_b2[e] + dot(&self.gate_w2[row..row + GATE_HIDDEN], &gh);
            *slot = s;
            if s > max_l {
                max_l = s;
            }
        }
        let mut g_sum = 0.0_f32;
        let mut alpha = [0.0_f32; NUM_EXPERTS];
        for e in 0..NUM_EXPERTS {
            let w = (logits[e] - max_l).exp();
            alpha[e] = w;
            g_sum += w;
        }
        let inv = if g_sum > 1e-6 { 1.0 / g_sum } else { 1.0 / NUM_EXPERTS as f32 };
        for w in &mut alpha {
            *w *= inv;
        }

        // Dense blend over active experts (matches training formulation exactly).
        let mut target_norm = [0.0_f32; POSE_DIM];
        let mut h1 = [0.0_f32; EXPERT_HIDDEN];
        let mut h2 = [0.0_f32; EXPERT_HIDDEN];
        for (e_idx, &w_e) in alpha.iter().enumerate() {
            if w_e < 0.01 {
                continue;
            }
            let exp = &self.experts[e_idx];
            for (o, h1_o) in h1.iter_mut().enumerate() {
                let row = o * IN_DIM;
                *h1_o = silu(exp.b1[o] + dot(&exp.w1[row..row + IN_DIM], &x));
            }
            for (o, h2_o) in h2.iter_mut().enumerate() {
                let row = o * EXPERT_HIDDEN;
                *h2_o = silu(exp.b2[o] + dot(&exp.w2[row..row + EXPERT_HIDDEN], &h1));
            }
            for (o, t_o) in target_norm.iter_mut().enumerate() {
                let row = o * EXPERT_HIDDEN;
                *t_o += w_e * (exp.b3[o] + dot(&exp.w3[row..row + EXPERT_HIDDEN], &h2));
            }
        }

        let mut next = [0.0_f32; POSE_DIM];
        for i in 0..POSE_DIM {
            let target_pose = self.pose_mean[i] + target_norm[i] * self.pose_std[i];
            let v = prev_pose[i] + GAMMA * (target_pose - prev_pose[i]);
            next[i] = if v.is_finite() { v } else { prev_pose[i] };
        }
        clamp_pose(&mut next);
        next
    }

    /// Train the MoE residual motion model on a recorded procedural dataset
    /// using mini-batch AdamW with cosine LR decay and input noise injection
    /// (prevents autoregressive rollout drift).
    pub fn train(samples: &[MotionSample], epochs: usize, seed: u64) -> (Self, TrainStats) {
        let n = samples.len().max(1);
        let mut pose_mean = [0.0_f32; POSE_DIM];
        let mut pose_var = [0.0_f32; POSE_DIM];
        let mut cond_mean = [0.0_f32; COND_DIM];
        let mut cond_var = [0.0_f32; COND_DIM];

        for s in samples {
            for i in 0..POSE_DIM {
                pose_mean[i] += s.prev_pose[i];
            }
            for i in 0..COND_DIM {
                cond_mean[i] += s.cond[i];
            }
        }
        for i in 0..POSE_DIM {
            pose_mean[i] /= n as f32;
        }
        for i in 0..COND_DIM {
            cond_mean[i] /= n as f32;
        }
        for s in samples {
            for i in 0..POSE_DIM {
                let d = s.prev_pose[i] - pose_mean[i];
                pose_var[i] += d * d;
            }
            for i in 0..COND_DIM {
                let d = s.cond[i] - cond_mean[i];
                cond_var[i] += d * d;
            }
        }
        let mut pose_std = [1.0_f32; POSE_DIM];
        let mut cond_std = [1.0_f32; COND_DIM];
        for i in 0..POSE_DIM {
            pose_std[i] = (pose_var[i] / n as f32).sqrt().max(0.015);
        }
        for i in 0..COND_DIM {
            cond_std[i] = (cond_var[i] / n as f32).sqrt().max(0.015);
        }

        let mut model = Self::new_random(pose_mean, pose_std, cond_mean, cond_std, seed);
        if samples.is_empty() || epochs == 0 {
            return (
                model,
                TrainStats {
                    initial_loss: 0.0,
                    final_loss: 0.0,
                    epochs,
                    samples: samples.len(),
                },
            );
        }

        // Flatten parameters for clean AdamW optimizer updates.
        let gate_n = GATE_HIDDEN * IN_DIM + GATE_HIDDEN + NUM_EXPERTS * GATE_HIDDEN + NUM_EXPERTS;
        let exp_n = EXPERT_HIDDEN * IN_DIM
            + EXPERT_HIDDEN
            + EXPERT_HIDDEN * EXPERT_HIDDEN
            + EXPERT_HIDDEN
            + POSE_DIM * EXPERT_HIDDEN
            + POSE_DIM;
        let total_p = gate_n + NUM_EXPERTS * exp_n;

        let mut m = vec![0.0_f32; total_p];
        let mut v = vec![0.0_f32; total_p];
        let mut grad = vec![0.0_f32; total_p];

        let batch_size = 64.min(samples.len());
        let mut indices: Vec<usize> = (0..samples.len()).collect();
        let mut rng = seed ^ 0x000A_11CE_2026_u64;
        let mut step_t = 0_u64;
        let mut initial_loss = 0.0_f32;
        let mut final_loss = 0.0_f32;

        // Backprop scratch buffers (reused across all samples/batches).
        let mut x = [0.0_f32; IN_DIM];
        let mut gz1 = [0.0_f32; GATE_HIDDEN];
        let mut gh1 = [0.0_f32; GATE_HIDDEN];
        let mut g_logits = [0.0_f32; NUM_EXPERTS];
        let mut alpha = [0.0_f32; NUM_EXPERTS];
        let mut e_z1 = [[0.0_f32; EXPERT_HIDDEN]; NUM_EXPERTS];
        let mut e_h1 = [[0.0_f32; EXPERT_HIDDEN]; NUM_EXPERTS];
        let mut e_z2 = [[0.0_f32; EXPERT_HIDDEN]; NUM_EXPERTS];
        let mut e_h2 = [[0.0_f32; EXPERT_HIDDEN]; NUM_EXPERTS];
        let mut e_out = [[0.0_f32; POSE_DIM]; NUM_EXPERTS];

        for epoch in 0..epochs {
            // Deterministic Fisher-Yates shuffle.
            for i in (1..indices.len()).rev() {
                let j = (next_rand(&mut rng) * (i + 1) as f32) as usize % (i + 1);
                indices.swap(i, j);
            }
            let frac = epoch as f32 / epochs.max(1) as f32;
            let lr = 2.5e-3_f32 * (0.08 + 0.92 * 0.5 * (1.0 + (std::f32::consts::PI * frac).cos()));

            let mut epoch_loss = 0.0_f32;
            let mut epoch_count = 0_usize;

            for chunk in indices.chunks(batch_size) {
                grad.fill(0.0);
                let inv_b = 1.0 / chunk.len() as f32;
                let sigma = 0.08_f32 * (1.0 - 0.5 * frac);
                let mut batch_alpha = [0.0_f32; NUM_EXPERTS];

                for &idx in chunk {
                    let s = &samples[idx];
                    // Input normalization + stronger scheduled noise teaches manifold recovery.
                    for i in 0..POSE_DIM {
                        let norm = (s.prev_pose[i] - model.pose_mean[i]) / model.pose_std[i];
                        x[i] = (norm + sigma * gaussian(&mut rng)).clamp(-6.0, 6.0);
                    }
                    for i in 0..COND_DIM {
                        let norm = (s.cond[i] - model.cond_mean[i]) / model.cond_std[i];
                        x[POSE_DIM + i] = norm.clamp(-6.0, 6.0);
                    }
                    // Random prior z teaches smooth creative variation around the mean trajectory.
                    for i in 0..LATENT_DIM {
                        x[POSE_DIM + COND_DIM + i] = (0.35 * gaussian(&mut rng)).clamp(-2.5, 2.5);
                    }

                    // Gate forward.
                    for o in 0..GATE_HIDDEN {
                        let row = o * IN_DIM;
                        let mut acc = model.gate_b1[o];
                        for i in 0..IN_DIM {
                            acc += model.gate_w1[row + i] * x[i];
                        }
                        gz1[o] = acc;
                        gh1[o] = silu(acc);
                    }
                    let mut max_l = f32::NEG_INFINITY;
                    for e in 0..NUM_EXPERTS {
                        let row = e * GATE_HIDDEN;
                        let mut acc = model.gate_b2[e];
                        for h in 0..GATE_HIDDEN {
                            acc += model.gate_w2[row + h] * gh1[h];
                        }
                        g_logits[e] = acc;
                        if acc > max_l {
                            max_l = acc;
                        }
                    }
                    let mut g_sum = 0.0_f32;
                    for e in 0..NUM_EXPERTS {
                        let w = (g_logits[e] - max_l).exp();
                        alpha[e] = w;
                        g_sum += w;
                    }
                    let inv_g = 1.0 / g_sum.max(1e-6);
                    for e in 0..NUM_EXPERTS {
                        alpha[e] *= inv_g;
                        batch_alpha[e] += alpha[e];
                    }

                    // Experts predict normalized target pose for contraction-stable blending.
                    let mut pred = [0.0_f32; POSE_DIM];
                    for e in 0..NUM_EXPERTS {
                        let exp = &model.experts[e];
                        for o in 0..EXPERT_HIDDEN {
                            let row = o * IN_DIM;
                            let mut acc = exp.b1[o];
                            for i in 0..IN_DIM {
                                acc += exp.w1[row + i] * x[i];
                            }
                            e_z1[e][o] = acc;
                            e_h1[e][o] = silu(acc);
                        }
                        for o in 0..EXPERT_HIDDEN {
                            let row = o * EXPERT_HIDDEN;
                            let mut acc = exp.b2[o];
                            for h in 0..EXPERT_HIDDEN {
                                acc += exp.w2[row + h] * e_h1[e][h];
                            }
                            e_z2[e][o] = acc;
                            e_h2[e][o] = silu(acc);
                        }
                        for o in 0..POSE_DIM {
                            let row = o * EXPERT_HIDDEN;
                            let mut acc = exp.b3[o];
                            for h in 0..EXPERT_HIDDEN {
                                acc += exp.w3[row + h] * e_h2[e][h];
                            }
                            e_out[e][o] = acc;
                            pred[o] += alpha[e] * acc;
                        }
                    }

                    // Contraction loss: blended recovery from noisy prev + target anchor + 1.5x upper body weight.
                    let mut d_pred = [0.0_f32; POSE_DIM];
                    let mut sample_loss = 0.0_f32;
                    for i in 0..POSE_DIM {
                        let next_norm = (s.next_pose[i] - model.pose_mean[i]) / model.pose_std[i];
                        let prev_noisy = x[i];
                        let pred_next_norm = prev_noisy + GAMMA * (pred[i] - prev_noisy);
                        let err_pos = pred_next_norm - next_norm;
                        let err_tgt = pred[i] - next_norm;
                        let w_i = if (3..18).contains(&i) || (22..36).contains(&i) {
                            1.5
                        } else {
                            1.0
                        };
                        sample_loss += w_i * (err_pos * err_pos + 0.25 * err_tgt * err_tgt);
                        d_pred[i] = w_i * (2.0 / POSE_DIM as f32) * (GAMMA * err_pos + 0.25 * err_tgt) * inv_b;
                    }
                    epoch_loss += sample_loss / POSE_DIM as f32;
                    epoch_count += 1;

                    // Backprop through experts.
                    let mut d_alpha = [0.0_f32; NUM_EXPERTS];
                    for e in 0..NUM_EXPERTS {
                        let exp = &model.experts[e];
                        let base = gate_n + e * exp_n;
                        let o_w1 = base;
                        let o_b1 = o_w1 + EXPERT_HIDDEN * IN_DIM;
                        let o_w2 = o_b1 + EXPERT_HIDDEN;
                        let o_b2 = o_w2 + EXPERT_HIDDEN * EXPERT_HIDDEN;
                        let o_w3 = o_b2 + EXPERT_HIDDEN;
                        let o_b3 = o_w3 + POSE_DIM * EXPERT_HIDDEN;

                        let mut d_h2 = [0.0_f32; EXPERT_HIDDEN];
                        let ae = alpha[e];
                        for o in 0..POSE_DIM {
                            d_alpha[e] += d_pred[o] * e_out[e][o];
                            let d_o = ae * d_pred[o];
                            grad[o_b3 + o] += d_o;
                            let row = o * EXPERT_HIDDEN;
                            for h in 0..EXPERT_HIDDEN {
                                grad[o_w3 + row + h] += d_o * e_h2[e][h];
                                d_h2[h] += d_o * exp.w3[row + h];
                            }
                        }

                        let mut d_h1 = [0.0_f32; EXPERT_HIDDEN];
                        for o in 0..EXPERT_HIDDEN {
                            let d_z2 = d_h2[o] * silu_grad(e_z2[e][o]);
                            grad[o_b2 + o] += d_z2;
                            let row = o * EXPERT_HIDDEN;
                            for h in 0..EXPERT_HIDDEN {
                                grad[o_w2 + row + h] += d_z2 * e_h1[e][h];
                                d_h1[h] += d_z2 * exp.w2[row + h];
                            }
                        }

                        for o in 0..EXPERT_HIDDEN {
                            let d_z1 = d_h1[o] * silu_grad(e_z1[e][o]);
                            grad[o_b1 + o] += d_z1;
                            let row = o * IN_DIM;
                            for i in 0..IN_DIM {
                                grad[o_w1 + row + i] += d_z1 * x[i];
                            }
                        }
                    }

                    // Backprop through softmax gating network.
                    let mut dot = 0.0_f32;
                    for e in 0..NUM_EXPERTS {
                        dot += alpha[e] * d_alpha[e];
                    }
                    let g_w1 = 0;
                    let g_b1 = g_w1 + GATE_HIDDEN * IN_DIM;
                    let g_w2 = g_b1 + GATE_HIDDEN;
                    let g_b2 = g_w2 + NUM_EXPERTS * GATE_HIDDEN;
                    let mut d_gh1 = [0.0_f32; GATE_HIDDEN];
                    for e in 0..NUM_EXPERTS {
                        let d_l = alpha[e] * (d_alpha[e] - dot);
                        grad[g_b2 + e] += d_l;
                        let row = e * GATE_HIDDEN;
                        for h in 0..GATE_HIDDEN {
                            grad[g_w2 + row + h] += d_l * gh1[h];
                            d_gh1[h] += d_l * model.gate_w2[row + h];
                        }
                    }
                    for o in 0..GATE_HIDDEN {
                        let d_z = d_gh1[o] * silu_grad(gz1[o]);
                        grad[g_b1 + o] += d_z;
                        let row = o * IN_DIM;
                        for i in 0..IN_DIM {
                            grad[g_w1 + row + i] += d_z * x[i];
                        }
                    }
                }

                // Batch-level gate load balancing prevents expert collapse.
                let g_b2 = GATE_HIDDEN * IN_DIM + GATE_HIDDEN + NUM_EXPERTS * GATE_HIDDEN;
                let inv_e = 1.0 / NUM_EXPERTS as f32;
                for e in 0..NUM_EXPERTS {
                    grad[g_b2 + e] += 0.015 * (batch_alpha[e] * inv_b - inv_e);
                }

                // Global gradient norm clipping (1.0) for rock-solid convergence.
                let norm_sq: f32 = grad.iter().map(|g| g * g).sum();
                let clip = if norm_sq > 1.0 { 1.0 / norm_sq.sqrt() } else { 1.0 };

                step_t += 1;
                let b1 = 0.9_f32;
                let b2 = 0.999_f32;
                let bc1 = 1.0 - b1.powi(step_t as i32);
                let bc2 = 1.0 - b2.powi(step_t as i32);
                let wd = 1e-4_f32;

                let mut apply = |param: &mut [f32], off: usize, decay: bool| {
                    for (k, p) in param.iter_mut().enumerate() {
                        let gi = grad[off + k] * clip;
                        let idx = off + k;
                        m[idx] = b1 * m[idx] + (1.0 - b1) * gi;
                        v[idx] = b2 * v[idx] + (1.0 - b2) * gi * gi;
                        let mh = m[idx] / bc1;
                        let vh = v[idx] / bc2;
                        if decay {
                            *p *= 1.0 - lr * wd;
                        }
                        *p -= lr * mh / (vh.sqrt() + 1e-8);
                    }
                };

                let mut off = 0;
                apply(&mut *model.gate_w1, off, true);
                off += GATE_HIDDEN * IN_DIM;
                apply(&mut model.gate_b1, off, false);
                off += GATE_HIDDEN;
                apply(&mut *model.gate_w2, off, true);
                off += NUM_EXPERTS * GATE_HIDDEN;
                apply(&mut model.gate_b2, off, false);
                off += NUM_EXPERTS;
                for exp in &mut model.experts {
                    apply(&mut *exp.w1, off, true);
                    off += EXPERT_HIDDEN * IN_DIM;
                    apply(&mut exp.b1, off, false);
                    off += EXPERT_HIDDEN;
                    apply(&mut *exp.w2, off, true);
                    off += EXPERT_HIDDEN * EXPERT_HIDDEN;
                    apply(&mut exp.b2, off, false);
                    off += EXPERT_HIDDEN;
                    apply(&mut *exp.w3, off, true);
                    off += POSE_DIM * EXPERT_HIDDEN;
                    apply(&mut exp.b3, off, false);
                    off += POSE_DIM;
                }
            }

            let avg = epoch_loss / epoch_count.max(1) as f32;
            if epoch == 0 {
                initial_loss = avg;
            }
            final_loss = avg;
        }

        (
            model,
            TrainStats {
                initial_loss,
                final_loss,
                epochs,
                samples: samples.len(),
            },
        )
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let mut f = File::create(path)?;
        f.write_all(MAGIC)?;
        f.write_all(&VERSION.to_le_bytes())?;
        f.write_all(&(POSE_DIM as u32).to_le_bytes())?;
        f.write_all(&(COND_DIM as u32).to_le_bytes())?;
        f.write_all(&(LATENT_DIM as u32).to_le_bytes())?;
        f.write_all(&(NUM_EXPERTS as u32).to_le_bytes())?;
        f.write_all(&(GATE_HIDDEN as u32).to_le_bytes())?;
        f.write_all(&(EXPERT_HIDDEN as u32).to_le_bytes())?;

        let write_slice = |f: &mut File, data: &[f32]| -> io::Result<()> {
            let mut buf = Vec::with_capacity(data.len() * 4);
            for &x in data {
                buf.extend_from_slice(&x.to_le_bytes());
            }
            f.write_all(&buf)
        };
        write_slice(&mut f, &self.pose_mean)?;
        write_slice(&mut f, &self.pose_std)?;
        write_slice(&mut f, &self.cond_mean)?;
        write_slice(&mut f, &self.cond_std)?;
        write_slice(&mut f, &*self.gate_w1)?;
        write_slice(&mut f, &self.gate_b1)?;
        write_slice(&mut f, &*self.gate_w2)?;
        write_slice(&mut f, &self.gate_b2)?;
        for exp in &self.experts {
            write_slice(&mut f, &*exp.w1)?;
            write_slice(&mut f, &exp.b1)?;
            write_slice(&mut f, &*exp.w2)?;
            write_slice(&mut f, &exp.b2)?;
            write_slice(&mut f, &*exp.w3)?;
            write_slice(&mut f, &exp.b3)?;
        }
        Ok(())
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let mut f = File::open(path)?;
        let mut hdr = [0u8; 32];
        f.read_exact(&mut hdr)?;
        if &hdr[0..4] != MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid neural motion magic"));
        }
        let u32_at = |o: usize| u32::from_le_bytes([hdr[o], hdr[o + 1], hdr[o + 2], hdr[o + 3]]);
        if u32_at(4) != VERSION
            || u32_at(8) as usize != POSE_DIM
            || u32_at(12) as usize != COND_DIM
            || u32_at(16) as usize != LATENT_DIM
            || u32_at(20) as usize != NUM_EXPERTS
            || u32_at(24) as usize != GATE_HIDDEN
            || u32_at(28) as usize != EXPERT_HIDDEN
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "neural motion dimension mismatch"));
        }
        let read_slice = |f: &mut File, out: &mut [f32]| -> io::Result<()> {
            let mut buf = vec![0u8; out.len() * 4];
            f.read_exact(&mut buf)?;
            for (dst, chunk) in out.iter_mut().zip(buf.chunks_exact(4)) {
                let v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                if !v.is_finite() {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "non-finite weight"));
                }
                *dst = v;
            }
            Ok(())
        };
        let mut m = Self::new_random([0.0; POSE_DIM], [1.0; POSE_DIM], [0.0; COND_DIM], [1.0; COND_DIM], 0);
        read_slice(&mut f, &mut m.pose_mean)?;
        read_slice(&mut f, &mut m.pose_std)?;
        read_slice(&mut f, &mut m.cond_mean)?;
        read_slice(&mut f, &mut m.cond_std)?;
        for s in &mut m.pose_std {
            *s = s.max(0.015);
        }
        for s in &mut m.cond_std {
            *s = s.max(0.015);
        }
        read_slice(&mut f, &mut *m.gate_w1)?;
        read_slice(&mut f, &mut m.gate_b1)?;
        read_slice(&mut f, &mut *m.gate_w2)?;
        read_slice(&mut f, &mut m.gate_b2)?;
        for exp in &mut m.experts {
            read_slice(&mut f, &mut *exp.w1)?;
            read_slice(&mut f, &mut exp.b1)?;
            read_slice(&mut f, &mut *exp.w2)?;
            read_slice(&mut f, &mut exp.b2)?;
            read_slice(&mut f, &mut *exp.w3)?;
            read_slice(&mut f, &mut exp.b3)?;
        }
        Ok(m)
    }

    /// Cached global model loaded from `assets/neural_motion.bin` (with relative
    /// path fallbacks for sub-crate tests). If no file exists yet, trains a fast
    /// lightweight in-memory model so callers always receive valid weights.
    pub fn load_default() -> Arc<Self> {
        static MODEL: OnceLock<Arc<NeuralMotion>> = OnceLock::new();
        MODEL
            .get_or_init(|| {
                for cand in [
                    "assets/neural_motion.bin",
                    "../../assets/neural_motion.bin",
                    "../assets/neural_motion.bin",
                ] {
                    if let Ok(m) = Self::load(Path::new(cand)) {
                        return Arc::new(m);
                    }
                }
                // Compact deterministic fallback for fresh checkouts without pre-trained binary.
                let mut samples = crate::corpus::record_procedural_corpus(&crate::corpus::CorpusConfig {
                    samples_per_act: 4,
                    include_transitions: false,
                    include_idle_speech: true,
                    seed: 2026,
                });
                for cand in ["assets/mocap", "../../assets/mocap", "../assets/mocap"] {
                    if let Ok((mocap, _)) = crate::bvh::load_mocap_dir(Path::new(cand))
                        && !mocap.is_empty()
                    {
                        samples.extend(mocap.into_iter().take(600));
                        break;
                    }
                }
                let (m, _) = Self::train(&samples, 4, 2026);
                Arc::new(m)
            })
            .clone()
    }
}

/// Strictly bound one anatomical `Hang` arm pose so hands cannot drift behind
/// the back, clip into the torso, wing awkwardly, or fold sharply across the chest.
pub fn sanitize_arm_hang(h: &mut Hang) {
    let lim = |v: &mut f32, lo: f32, hi: f32| {
        *v = if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
    };
    lim(&mut h.forward, -0.02, 0.84);
    lim(&mut h.out, 0.07, 0.58);
    lim(&mut h.inward, -0.28, 0.34);
    lim(&mut h.elbow, 0.24, 1.48);
    lim(&mut h.roll, -0.90, 0.70);
    lim(&mut h.wrist[0], -0.28, 0.22);
    lim(&mut h.wrist[1], -0.14, 0.14);
    // Anti-folding coupling: high elbow flexion lifts the arm slightly outward
    // and forward while capping inward forearm sweep across the chest.
    if h.elbow > 0.92 {
        let k = ((h.elbow - 0.92) / 0.56).clamp(0.0, 1.0);
        h.inward = h.inward.min(0.24 - 0.20 * k);
        h.out = h.out.max(0.11 + 0.13 * k);
        h.forward = h.forward.max(0.12 * k);
    }
    // Anti-chicken-wing coupling: when the upper arm hangs near the torso side,
    // keep elbow bend and inward turn calm and natural.
    if h.forward < 0.12 {
        let low_k = ((0.12 - h.forward) / 0.14).clamp(0.0, 1.0);
        h.elbow = h.elbow.min(lerp(1.48, 0.68, low_k));
        h.inward = h.inward.min(lerp(0.34, 0.20, low_k));
    }
}

/// Recover canonical `Hang` angles from chest/torso-space upper-arm (`u`) and
/// forearm (`f`) unit directions (`+X` left, `+Y` up, `+Z` forward).
pub fn hang_from_arm_dirs(side: usize, u: Vec3, f: Vec3) -> Hang {
    let sx = bone::sign(side);
    let u = u.try_normalize().unwrap_or(Vec3::NEG_Y);
    let f = f.try_normalize().unwrap_or(Vec3::NEG_Y);
    let forward = u.z.clamp(-1.0, 1.0).asin();
    let out = (sx * u.x).atan2(-u.y);
    let elbow = u.angle_between(f);
    let inward = if elbow > 0.25 {
        let base_rot = Quat::from_rotation_z(sx * out) * Quat::from_rotation_x(-forward);
        if let Some(f_perp) = (f - u * f.dot(u)).try_normalize() {
            let ref_fwd = base_rot * Vec3::Z;
            let ref_side = base_rot * Vec3::new(-sx, 0.0, 0.0);
            f_perp.dot(ref_side).atan2(f_perp.dot(ref_fwd))
        } else {
            0.0
        }
    } else {
        0.0
    };
    Hang {
        forward,
        out,
        inward,
        elbow,
        roll: 0.0,
        wrist: [0.0, 0.0],
        plumb: 0.45,
    }
}

/// Encode the true solved `Pose` + `Aim` context into the canonical 48-D
/// anatomical `Hold::Hang` feature vector:
/// - `0..3`: shift
/// - `3..18`: pelvis, waist, chest, neck, head (3 each via `log(q)`)
/// - `18..22`: girdle (`r_up, r_fwd, l_up, l_fwd`)
/// - `22..29`: right arm `Hang` (`forward, out, inward, elbow, roll, wrist[0..2]`)
/// - `29..36`: left arm `Hang` (`forward, out, inward, elbow, roll, wrist[0..2]`)
/// - `36..40`: `r_curl, r_spread, l_curl, l_spread`
/// - `40..44`: `look, knees, weight, toward`
/// - `44..48`: `r_active, l_active, breath, d_phase`
pub fn encode_pose(
    aim: &Aim,
    pose: &Pose,
    _joints: &Joints,
    skeleton: &Skeleton,
    d_phase: f32,
) -> [f32; POSE_DIM] {
    let mut p = [0.0_f32; POSE_DIM];
    p[0..3].copy_from_slice(&pose.root.to_array());

    let pelvis = log(pose.core[bone::PELVIS]);
    let waist = log((pose.core[bone::LOIN] * pose.core[bone::RIBS]).normalize());
    let chest = log(pose.core[bone::CHEST]);
    let neck = log((pose.core[bone::NECK] * pose.core[bone::NAPE]).normalize());
    let head = log(pose.core[bone::HEAD]);
    p[3..6].copy_from_slice(&pelvis.to_array());
    p[6..9].copy_from_slice(&waist.to_array());
    p[9..12].copy_from_slice(&chest.to_array());
    p[12..15].copy_from_slice(&neck.to_array());
    p[15..18].copy_from_slice(&head.to_array());

    p[18] = pose.girdle[0][0];
    p[19] = pose.girdle[0][1];
    p[20] = pose.girdle[1][0];
    p[21] = pose.girdle[1][1];

    let flank_bias = skeleton.flank - if skeleton.broad { 0.105 } else { 0.045 };
    for side in 0..2 {
        let arm = &pose.arm[side];
        let rest = &skeleton.arm[side];
        let u = (arm.upper * rest.upper).try_normalize().unwrap_or(Vec3::NEG_Y);
        let f_local = Quat::from_axis_angle(rest.hinge, arm.elbow - rest.bend) * rest.lower;
        let f = (arm.upper * f_local).try_normalize().unwrap_or(Vec3::NEG_Y);
        let mut h = hang_from_arm_dirs(side, u, f);
        h.out -= flank_bias;
        h.elbow = arm.elbow;
        h.roll = arm.roll;
        h.wrist = ik::wrist_angles(skeleton, side, arm.wrist);
        sanitize_arm_hang(&mut h);

        let off = 22 + side * 7;
        p[off] = h.forward;
        p[off + 1] = h.out;
        p[off + 2] = h.inward;
        p[off + 3] = h.elbow;
        p[off + 4] = h.roll;
        p[off + 5] = h.wrist[0];
        p[off + 6] = h.wrist[1];

        let d_off = 36 + side * 2;
        let curl: f32 = pose.digits[side]
            .bend
            .iter()
            .map(|f| f[0] + f[1] + f[2])
            .sum::<f32>()
            / 15.0;
        let spread: f32 = pose.digits[side].spread.iter().map(|s| s.abs()).sum::<f32>() / 5.0;
        p[d_off] = curl;
        p[d_off + 1] = spread;
        p[44 + side] = if h.forward > 0.18 || h.elbow > 0.65 || matches!(aim.hands[side], Hold::On(_)) {
            1.0
        } else {
            0.0
        };
    }

    p[40] = aim.look;
    p[41] = aim.knees;
    p[42] = aim.weight;
    p[43] = aim.toward;
    p[46] = pose.breath;
    p[47] = d_phase;
    clamp_pose(&mut p);
    p
}

/// Build the 24-D conditioning vector shared between corpus recording and runtime.
pub fn encode_condition(
    intent: &BodyIntent,
    mood: &Mood,
    speech: f32,
    stress: f32,
    lookahead: f32,
    talking: bool,
    phase: [f32; 2],
) -> [f32; COND_DIM] {
    let mut c = [0.0_f32; COND_DIM];
    c[0..10].copy_from_slice(&intent.clamped().to_array());
    c[10] = mood.droop.clamp(-1.0, 1.0);
    c[11] = mood.tense.clamp(0.0, 1.0);
    c[12] = (mood.vigour - 1.0).clamp(-0.7, 1.0);
    c[13] = mood.toward.clamp(-1.0, 1.0);
    c[14] = mood.closed.clamp(0.0, 1.0);
    c[15] = mood.shiver.clamp(0.0, 1.0);
    c[16] = speech.clamp(0.0, 1.0);
    c[17] = stress.clamp(0.0, 1.0);
    c[18] = lookahead.clamp(0.0, 1.0);
    c[19] = if talking { 1.0 } else { 0.0 };
    c[20] = phase[0].sin();
    c[21] = phase[0].cos();
    c[22] = phase[1].sin();
    c[23] = phase[1].cos();
    c
}

/// Enforce strict biomechanical bounds so autoregressive rollout never hallucinates
/// behind-the-back, rib-clipping, or sharply folded arms.
pub fn clamp_pose(p: &mut [f32; POSE_DIM]) {
    let lim = |v: &mut f32, lo: f32, hi: f32| {
        *v = if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
    };
    lim(&mut p[0], -0.10, 0.10);
    lim(&mut p[1], -0.22, 0.05);
    lim(&mut p[2], -0.10, 0.10);
    // Tighter natural spine/neck/head bounds (pelvis, waist, chest, neck, head).
    lim(&mut p[3], -0.26, 0.26);
    lim(&mut p[4], -0.24, 0.24);
    lim(&mut p[5], -0.18, 0.18);
    lim(&mut p[6], -0.32, 0.42);
    lim(&mut p[7], -0.28, 0.28);
    lim(&mut p[8], -0.20, 0.20);
    lim(&mut p[9], -0.28, 0.36);
    lim(&mut p[10], -0.26, 0.26);
    lim(&mut p[11], -0.20, 0.20);
    lim(&mut p[12], -0.28, 0.34);
    lim(&mut p[13], -0.30, 0.30);
    lim(&mut p[14], -0.22, 0.22);
    lim(&mut p[15], -0.35, 0.40);
    lim(&mut p[16], -0.45, 0.45);
    lim(&mut p[17], -0.26, 0.26);
    // Shoulder girdle [up, forward]
    for side in 0..2 {
        lim(&mut p[18 + side * 2], -0.08, 0.22);
        lim(&mut p[19 + side * 2], -0.10, 0.18);
    }
    // Arms in pure anatomical `Hold::Hang` space.
    for side in 0..2 {
        let off = 22 + side * 7;
        let mut h = Hang {
            forward: p[off],
            out: p[off + 1],
            inward: p[off + 2],
            elbow: p[off + 3],
            roll: p[off + 4],
            wrist: [p[off + 5], p[off + 6]],
            plumb: 0.45,
        };
        sanitize_arm_hang(&mut h);
        p[off] = h.forward;
        p[off + 1] = h.out;
        p[off + 2] = h.inward;
        p[off + 3] = h.elbow;
        p[off + 4] = h.roll;
        p[off + 5] = h.wrist[0];
        p[off + 6] = h.wrist[1];

        let d_off = 36 + side * 2;
        lim(&mut p[d_off], 0.02, 1.35);
        lim(&mut p[d_off + 1], 0.0, 0.28);
        lim(&mut p[44 + side], 0.0, 1.0);
    }
    lim(&mut p[40], 0.0, 1.0);
    lim(&mut p[41], -0.15, 0.35);
    lim(&mut p[42], -0.75, 0.75);
    lim(&mut p[43], -0.35, 0.35);
    lim(&mut p[46], 0.0, 1.0);
    lim(&mut p[47], 0.0, 0.5);
}

/// Limit per-30-Hz-step joint deltas so neural output stays silky and never snaps.
fn slew_limit(prev: &[f32; POSE_DIM], next: &mut [f32; POSE_DIM]) {
    let cap = |prev_v: f32, next_v: &mut f32, max_d: f32| {
        let d = (*next_v - prev_v).clamp(-max_d, max_d);
        *next_v = prev_v + d;
    };
    for i in 0..3 {
        cap(prev[i], &mut next[i], 0.015);
    }
    for i in 3..18 {
        cap(prev[i], &mut next[i], 0.06);
    }
    for i in 18..22 {
        cap(prev[i], &mut next[i], 0.035);
    }
    for i in 22..36 {
        cap(prev[i], &mut next[i], 0.14);
    }
    for i in 36..40 {
        cap(prev[i], &mut next[i], 0.12);
    }
    clamp_pose(next);
}

/// Per-character stateful 30 Hz neural animation stepper with C^1 critically-damped
/// smoothing feeding `Aim` + `Shake`.
#[derive(Clone)]
pub struct NeuralStepper {
    model: Arc<NeuralMotion>,
    prev_pose: [f32; POSE_DIM],
    curr_pose: [f32; POSE_DIM],
    smooth_pose: [f32; POSE_DIM],
    smooth_vel: [f32; POSE_DIM],
    talk_blend: f32,
    accum: f32,
    phase: [f32; 2],
    z: [f32; LATENT_DIM],
    rng: u64,
    last_seed: u64,
    initialized: bool,
    weight: f32,
}

impl std::fmt::Debug for NeuralStepper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NeuralStepper")
            .field("initialized", &self.initialized)
            .field("weight", &self.weight)
            .field("talk_blend", &self.talk_blend)
            .field("phase", &self.phase)
            .finish()
    }
}

impl NeuralStepper {
    pub fn new(model: Arc<NeuralMotion>, seed: u64) -> Self {
        Self {
            model,
            prev_pose: [0.0; POSE_DIM],
            curr_pose: [0.0; POSE_DIM],
            smooth_pose: [0.0; POSE_DIM],
            smooth_vel: [0.0; POSE_DIM],
            talk_blend: 0.0,
            accum: 0.0,
            phase: [0.0, 0.0],
            z: [0.0; LATENT_DIM],
            rng: seed ^ 0xBEEF_CAFE_2026_0001,
            last_seed: seed,
            initialized: false,
            weight: 0.0,
        }
    }

    /// Whether anything of it still shows.
    pub fn shows(&self) -> bool {
        self.initialized && self.weight > 0.012
    }

    pub fn reset(&mut self) {
        self.initialized = false;
        self.weight = 0.0;
        self.talk_blend = 0.0;
        self.smooth_vel = [0.0; POSE_DIM];
    }

    /// Advance neural motion on a 30 Hz grid, filter with an exact C^1
    /// critically-damped 2nd-order spring (`omega = 11.0`), and blend smoothly
    /// into `base_aim` and `base_shake`.
    #[allow(clippy::too_many_arguments)]
    pub fn step_and_apply(
        &mut self,
        dt: f32,
        base_aim: &mut Aim,
        base_shake: &mut Shake,
        mood: &Mood,
        speech: f32,
        stress: f32,
        drive: &NeuralDrive,
        current_pose: &Pose,
        current_joints: &Joints,
        skeleton: &Skeleton,
    ) {
        let dt = dt.clamp(0.0, 0.08);
        if !self.initialized {
            let encoded = encode_pose(base_aim, current_pose, current_joints, skeleton, 0.0);
            self.prev_pose = encoded;
            self.curr_pose = encoded;
            self.smooth_pose = encoded;
            self.smooth_vel = [0.0; POSE_DIM];
            self.talk_blend = 0.0;
            self.accum = 0.0;
            self.initialized = true;
            self.last_seed = drive.seed;
        }

        // Smooth engage / disengage blend.
        let target_w = drive.blend.clamp(0.0, 1.0);
        self.weight += (target_w - self.weight) * (1.0 - (-6.5 * dt).exp());
        if self.weight < 0.01 {
            return;
        }

        // Smooth idle <-> talking ramp so there is zero pop when speech starts/stops.
        let beat = (stress + 0.65 * drive.lookahead).clamp(0.0, 1.0);
        let talk_target = if drive.talking || drive.intent.reach > 0.30 || beat > 0.25 {
            1.0
        } else {
            0.0
        };
        self.talk_blend += (talk_target - self.talk_blend) * (1.0 - (-4.5 * dt).exp());

        // Gentle latent nudge when LLM beat seed changes (bounded for naturalness).
        if drive.seed != self.last_seed {
            self.last_seed = drive.seed;
            let mut s = drive.seed ^ self.rng;
            for zi in &mut self.z {
                *zi = (*zi * 0.55 + 0.45 * gaussian(&mut s)).clamp(-1.2, 1.2);
            }
        }
        // Moderate Ornstein-Uhlenbeck drift keeps standing/talking organic without twitching.
        let decay = (-1.15 * dt).exp();
        let noise_gain = (1.0 - decay * decay).max(0.0).sqrt()
            * (0.14 + 0.14 * drive.intent.arousal.max(stress.max(drive.lookahead)))
            * drive.expressiveness;
        for zi in &mut self.z {
            *zi = (*zi * decay + noise_gain * gaussian(&mut self.rng)).clamp(-1.25, 1.25);
        }

        // Run up to 2 fixed 30 Hz substeps per frame to cap CPU cost on lag spikes.
        self.accum = (self.accum + dt).min(STEP_DT * 2.0);
        let mut substeps = 0_u8;
        while self.accum >= STEP_DT && substeps < 2 {
            self.accum -= STEP_DT;
            substeps += 1;

            let speed = drive.intent.tempo * (0.75 + 0.65 * drive.intent.arousal);
            self.phase[0] = (self.phase[0] + STEP_DT * TAU * 0.42 * speed) % TAU;
            self.phase[1] = (self.phase[1] + STEP_DT * TAU * (0.95 * speed + 0.7 * speech)) % TAU;

            let cond = encode_condition(
                &drive.intent,
                mood,
                speech,
                stress,
                drive.lookahead,
                drive.talking,
                self.phase,
            );
            let mut next = self.model.forward(&self.curr_pose, &cond, &self.z);

            // Idle gravity rest bias prevents hovering hands when the character is calm & silent.
            if self.talk_blend < 0.25 && drive.intent.reach < 0.28 && stress < 0.2 {
                let g = 0.08_f32 * (1.0 - self.talk_blend);
                for side in 0..2 {
                    let off = 22 + side * 7;
                    next[off] = lerp(next[off], 0.05, g); // forward
                    next[off + 1] = lerp(next[off + 1], 0.09, g); // out
                    next[off + 2] = lerp(next[off + 2], 0.14, g); // inward
                    next[off + 3] = lerp(next[off + 3], 0.34, g); // elbow
                }
            }

            slew_limit(&self.curr_pose, &mut next);
            self.prev_pose = self.curr_pose;
            self.curr_pose = next;
        }

        let alpha = smooth((self.accum / STEP_DT).clamp(0.0, 1.0));
        let mut interp = [0.0_f32; POSE_DIM];
        for (i, slot) in interp.iter_mut().enumerate() {
            *slot = lerp(self.prev_pose[i], self.curr_pose[i], alpha);
        }
        clamp_pose(&mut interp);

        // Exact critically-damped 2nd-order filter guarantees C^1 velocity continuity.
        let omega = 11.0_f32;
        let e = (-omega * dt).exp();
        for (i, &target) in interp.iter().enumerate() {
            let d = self.smooth_pose[i] - target;
            let tmp = (self.smooth_vel[i] + omega * d) * dt;
            self.smooth_vel[i] = (self.smooth_vel[i] - omega * tmp) * e;
            self.smooth_pose[i] = target + (d + tmp) * e;
        }
        clamp_pose(&mut self.smooth_pose);

        let w = self.weight * drive.expressiveness.clamp(0.25, 1.0);
        decode_into_aim(
            &self.smooth_pose,
            w,
            self.talk_blend,
            drive,
            self.phase,
            stress,
            base_aim,
            base_shake,
        );
    }
}

/// Apply decoded 48-D neural pose + LLM intent/lookahead expressive offsets onto `Aim`
/// and `Shake` using **pure anatomically constrained `Hold::Hang`** angles and
/// continuous `talk_blend` interpolation. Real learned human MoCap trajectories
/// drive the arms with only tiny breathing/phrasing accents (`<= 0.015`).
#[allow(clippy::too_many_arguments)]
fn decode_into_aim(
    pose: &[f32; POSE_DIM],
    blend: f32,
    talk_blend: f32,
    drive: &NeuralDrive,
    phase: [f32; 2],
    stress: f32,
    aim: &mut Aim,
    shake: &mut Shake,
) {
    let b = blend.clamp(0.0, 1.0);
    let tb = talk_blend.clamp(0.0, 1.0);
    let intent = drive.intent;
    let beat = (stress + 0.65 * drive.lookahead).clamp(0.0, 1.0);
    let p_sin = phase[1].sin();
    let p_cos = phase[1].cos();

    // Spine/head expressive layer combining learned MoCap pose + gentle LLM intent axes.
    let target_shift = Vec3::new(pose[0], pose[1] + 0.012 * intent.height, pose[2]);
    aim.shift = aim.shift.lerp(target_shift, b * 0.45);

    let waist_t = Vec3::new(
        (pose[6] + 0.06 * intent.toward - 0.05 * intent.height).clamp(-0.26, 0.32),
        (pose[7] + 0.015 * intent.symmetry * p_sin).clamp(-0.20, 0.20),
        (pose[8] + 0.012 * intent.valence * p_cos).clamp(-0.12, 0.12),
    );
    let chest_t = Vec3::new(
        (pose[9] + 0.05 * intent.toward - 0.07 * intent.height + 0.015 * beat).clamp(-0.22, 0.28),
        (pose[10] + 0.015 * intent.symmetry * p_cos).clamp(-0.20, 0.20),
        pose[11].clamp(-0.14, 0.14),
    );
    let neck_t = Vec3::new(
        (pose[12] - 0.018 * intent.height + 0.025 * beat).clamp(-0.24, 0.28),
        (pose[13] + 0.015 * p_sin * intent.arousal).clamp(-0.26, 0.26),
        (pose[14] + 0.02 * intent.valence).clamp(-0.18, 0.18),
    );
    let head_t = Vec3::new(
        (pose[15] - 0.07 * intent.dominance + 0.04 * beat).clamp(-0.30, 0.32),
        (pose[16] + 0.015 * p_cos * (0.3 + intent.arousal)).clamp(-0.38, 0.38),
        (pose[17] + 0.015 * intent.valence * p_sin).clamp(-0.20, 0.20),
    );

    aim.waist = aim.waist.lerp(waist_t, b * 0.62);
    aim.chest = aim.chest.lerp(chest_t, b * 0.68);
    aim.neck = aim.neck.lerp(neck_t, b * 0.62);
    aim.head = aim.head.lerp(head_t, b * 0.62);

    // Shoulder girdle responds smoothly to tension and openness.
    for side in 0..2 {
        let up = (pose[18 + side * 2] + 0.05 * intent.tension + 0.018 * beat).clamp(-0.08, 0.20);
        let fwd =
            (pose[19 + side * 2] - 0.03 * intent.openness + 0.03 * intent.tension).clamp(-0.10, 0.16);
        aim.girdle[side][0] = lerp(aim.girdle[side][0], up, b * 0.60);
        aim.girdle[side][1] = lerp(aim.girdle[side][1], fwd, b * 0.60);
    }

    // Pure anatomical `Hold::Hang` decoding directly from the learned neural pose,
    // smoothly blended across idle <-> talking via `talk_blend` with minimal accents.
    let talk_k = (0.30 * f32::from(drive.talking) + 0.50 * intent.reach + 0.30 * beat).clamp(0.0, 1.0);
    for side in 0..2 {
        if matches!(aim.hands[side], Hold::On(_)) {
            // A hand on the hip, behind the back or at the chin has a place
            // to be. Only arms that hang are led.
            continue;
        }
        let sx = bone::sign(side);
        let sym_gain = if side == 0 {
            (1.0 - 0.30 * intent.symmetry).clamp(0.50, 1.12)
        } else {
            (1.0 + 0.30 * intent.symmetry).clamp(0.50, 1.12)
        };
        let wave = if side == 0 {
            p_sin
        } else {
            p_sin * intent.symmetry.signum().max(-1.0)
        };
        let off = 22 + side * 7;

        let calm_fwd = lerp(pose[off], 0.05 + 0.04 * intent.toward.max(0.0), 0.35);
        let calm_out = lerp(pose[off + 1], 0.09 + 0.04 * intent.openness.max(0.0), 0.35);
        let calm_in = lerp(pose[off + 2], 0.14 + 0.05 * intent.tension, 0.35);
        let calm_elb = lerp(pose[off + 3], 0.34 + 0.14 * intent.tension, 0.35);

        let talk_fwd = pose[off] + (0.11 * intent.reach + 0.05 * beat + 0.012 * p_cos) * sym_gain * talk_k;
        let talk_out = pose[off + 1] + (0.05 * intent.openness.max(0.0) + 0.015 * beat) * talk_k;
        let talk_in = pose[off + 2] + (-0.09 * intent.openness + 0.015 * wave * sym_gain) * talk_k;
        let talk_elb = pose[off + 3] + (0.20 * intent.arousal - 0.08 * beat + 0.015 * wave * sym_gain) * talk_k;
        let talk_roll = pose[off + 4] + (-0.24 * intent.openness - 0.12 * intent.valence + 0.015 * sx * wave) * talk_k;
        let talk_w0 = pose[off + 5] + (-0.06 * intent.openness + 0.08 * beat) * talk_k;

        let mut h = Hang {
            forward: lerp(calm_fwd, talk_fwd, tb),
            out: lerp(calm_out, talk_out, tb),
            inward: lerp(calm_in, talk_in, tb),
            elbow: lerp(calm_elb, talk_elb, tb),
            roll: lerp(pose[off + 4], talk_roll, tb),
            wrist: [lerp(pose[off + 5], talk_w0, tb), pose[off + 6]],
            plumb: lerp(0.72, 0.38, tb),
        };

        sanitize_arm_hang(&mut h);
        let arm_blend = b * lerp(0.55, 0.80, tb);
        aim.hands[side] = aim.hands[side].morph(&Hold::Hang(h), arm_blend);

        // Smooth finger curl/spread driven by learned pose + tension/openness.
        let curl = (pose[36 + side * 2] * 0.55 + 0.18 + 0.50 * intent.tension - 0.14 * intent.openness)
            .clamp(0.06, 1.24);
        let spread = (pose[37 + side * 2] * 0.5 + 0.04 + 0.12 * intent.openness.max(0.0))
            .clamp(0.0, 0.22);
        let mut target_d = Digits::loose();
        for d in 0..5 {
            let f = d as f32;
            target_d.bend[d] = [
                (curl * (0.75 + 0.06 * f)).clamp(0.04, 1.25),
                (curl * (0.85 + 0.08 * f)).clamp(0.04, 1.35),
                (curl * (0.65 + 0.05 * f)).clamp(0.04, 1.15),
            ];
            target_d.spread[d] = spread * (f - 2.0) * 0.5;
        }
        aim.digits[side] = aim.digits[side].lerp(&target_d, b * 0.65);
    }

    // Subtle organic speech-beat accent carried by `Actor`'s damped shake springs.
    shake.chest.x += 0.008 * beat * b;
    shake.head.x += 0.018 * beat * b;
    shake.head.z += 0.006 * intent.valence * p_sin * b;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        corpus::{CorpusConfig, record_procedural_corpus},
        gait::Way,
        person::{Ask, Person},
    };

    #[test]
    fn neural_motion_trains_learns_and_rolls_out_stably_for_ten_seconds() {
        let samples = record_procedural_corpus(&CorpusConfig {
            samples_per_act: 6,
            include_transitions: true,
            include_idle_speech: true,
            seed: 42,
        });
        assert!(samples.len() >= 300);

        let (model, stats) = NeuralMotion::train(&samples, 10, 99);
        assert!(stats.initial_loss.is_finite() && stats.final_loss.is_finite());
        assert!(
            stats.final_loss <= stats.initial_loss,
            "training should reduce or hold loss: {} -> {}",
            stats.initial_loss,
            stats.final_loss
        );

        // Save/load binary round-trip must reproduce exact forward outputs.
        let tmp = std::env::temp_dir().join("chronicles_neural_motion_test.bin");
        model.save(&tmp).unwrap();
        let loaded = NeuralMotion::load(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);

        let z = [0.1, -0.2, 0.05, 0.15, -0.1, 0.0, 0.2, -0.05];
        let a = model.forward(&samples[0].prev_pose, &samples[0].cond, &z);
        let b = loaded.forward(&samples[0].prev_pose, &samples[0].cond, &z);
        for i in 0..POSE_DIM {
            assert!((a[i] - b[i]).abs() < 1e-6);
        }

        // 300-step (10-second @ 30 Hz) autoregressive rollout must stay finite, bounded, smooth & interior.
        let mut pose = samples[0].prev_pose;
        let cond = samples[0].cond;
        let mut max_arm_step = 0.0_f32;
        for step in 0..300 {
            let z_s = [
                (step as f32 * 0.13).sin() * 0.4,
                (step as f32 * 0.09).cos() * 0.4,
                0.0,
                0.1,
                -0.1,
                0.0,
                0.05,
                -0.05,
            ];
            let prev = pose;
            pose = loaded.forward(&pose, &cond, &z_s);
            assert!(
                pose.iter().all(|v| v.is_finite() && v.abs() <= 2.5),
                "rollout diverged at step {step}"
            );
            for side in 0..2 {
                let off = 22 + side * 7;
                for k in 0..7 {
                    max_arm_step = max_arm_step.max((pose[off + k] - prev[off + k]).abs());
                }
            }
        }
        assert!(max_arm_step <= 0.14, "rollout arm delta snapped: {max_arm_step}");
    }

    #[test]
    fn neural_drive_in_person_keeps_feet_grounded_and_differs_across_llm_intents() {
        let ground = |_: f32, _: f32| 0.0_f32;
        let run = |intent: BodyIntent, seed: u64| -> Person {
            let skel = Skeleton::plain(false);
            let marks = crate::marks::Marks::measure(&skel, &crate::marks::Plain { broad: false });
            let way = Way {
                dt: 1.0 / 60.0,
                root: Vec3::ZERO,
                facing: 0.0,
                scale: 1.0,
                ground: &ground,
            };
            let mut p = Person::new(skel, marks, seed, &way);
            for frame in 0..45 {
                let ask = Ask {
                    mood: Mood::default(),
                    speech: 0.65,
                    stress: if frame % 18 < 6 { 0.85 } else { 0.1 },
                    neural: Some(NeuralDrive {
                        intent,
                        lookahead: if frame % 18 < 8 { 0.7 } else { 0.1 },
                        expressiveness: 0.9,
                        blend: 1.0,
                        talking: true,
                        seed,
                    }),
                    ..Ask::default()
                };
                p.step(
                    Way {
                        dt: 1.0 / 60.0,
                        root: Vec3::ZERO,
                        facing: 0.0,
                        scale: 1.0,
                        ground: &ground,
                    },
                    &ask,
                );
            }
            p
        };

        let wide_warm = BodyIntent::from_keywords("wide sweeping warm welcoming gesture");
        let tense_closed = BodyIntent::from_keywords("wary tense closed recoil");
        let p_a = run(wide_warm, 11);
        let p_b = run(tense_closed, 22);

        for p in [&p_a, &p_b] {
            for j in &p.joints().all {
                assert!(j.at.is_finite() && j.turn.is_finite());
            }
            // Feet must remain firmly planted on y=0 by the procedural solver.
            let lf = p.joints().all[bone::of(1, bone::FOOT)].at.y;
            let rf = p.joints().all[bone::of(0, bone::FOOT)].at.y;
            assert!((lf - 0.085).abs() < 0.06, "left foot drifted: {lf}");
            assert!((rf - 0.085).abs() < 0.06, "right foot drifted: {rf}");
        }

        let hand_diff = (p_a.joints().all[bone::of(0, bone::HAND)].at
            - p_b.joints().all[bone::of(0, bone::HAND)].at)
            .length();
        assert!(
            hand_diff > 0.05,
            "contrasting LLM intents should produce distinct hand trajectories (diff={hand_diff})"
        );
    }

    #[test]
    fn neural_motion_never_hallucinates_behind_back_or_folded_arms() {
        let ground = |_: f32, _: f32| 0.0_f32;
        let extremes = [
            BodyIntent { valence: 1.0, arousal: 1.0, dominance: 1.0, openness: 1.0, toward: 1.0, reach: 1.0, height: 1.0, tempo: 1.8, symmetry: 1.0, tension: 1.0 },
            BodyIntent { valence: -1.0, arousal: 1.0, dominance: -1.0, openness: -1.0, toward: -1.0, reach: 1.0, height: -1.0, tempo: 1.5, symmetry: -1.0, tension: 1.0 },
            BodyIntent { valence: 0.0, arousal: 0.9, dominance: -0.8, openness: -1.0, toward: -0.8, reach: 0.1, height: -0.6, tempo: 1.2, symmetry: 0.9, tension: 0.9 },
            BodyIntent { valence: 0.5, arousal: 0.2, dominance: 0.5, openness: 0.2, toward: 0.0, reach: 0.0, height: 0.0, tempo: 0.4, symmetry: 0.0, tension: 0.0 },
            BodyIntent::from_keywords("angry accusing sharp recoil wide sweeping gesture"),
        ];

        for (ei, &intent) in extremes.iter().enumerate() {
            let skel = Skeleton::plain(ei % 2 == 1);
            let marks = crate::marks::Marks::measure(&skel, &crate::marks::Plain { broad: ei % 2 == 1 });
            let way = Way {
                dt: 1.0 / 30.0,
                root: Vec3::ZERO,
                facing: 0.0,
                scale: 1.0,
                ground: &ground,
            };
            let mut p = Person::new(skel, marks, 100 + ei as u64, &way);
            let mut prev_wrists = [
                p.joints().all[bone::of(0, bone::HAND)].at,
                p.joints().all[bone::of(1, bone::HAND)].at,
            ];

            for frame in 0..90 {
                let ask = Ask {
                    mood: Mood::default(),
                    speech: if ei != 3 { 0.85 } else { 0.0 },
                    stress: if frame % 15 < 5 { 0.95 } else { 0.1 },
                    neural: Some(NeuralDrive {
                        intent,
                        lookahead: if frame % 15 < 7 { 0.9 } else { 0.1 },
                        expressiveness: 1.0,
                        blend: 1.0,
                        talking: ei != 3,
                        seed: 100 + ei as u64 + (frame / 20) as u64,
                    }),
                    ..Ask::default()
                };
                p.step(
                    Way {
                        dt: 1.0 / 30.0,
                        root: Vec3::ZERO,
                        facing: 0.0,
                        scale: 1.0,
                        ground: &ground,
                    },
                    &ask,
                );

                let joints = p.joints();
                for j in &joints.all {
                    assert!(j.at.is_finite() && j.turn.is_finite(), "non-finite joint at intent {ei} frame {frame}");
                }

                // Feet stay firmly grounded.
                let lf = joints.all[bone::of(1, bone::FOOT)].at.y;
                let rf = joints.all[bone::of(0, bone::FOOT)].at.y;
                assert!((lf - 0.085).abs() < 0.06, "left foot drifted: {lf}");
                assert!((rf - 0.085).abs() < 0.06, "right foot drifted: {rf}");

                // Hands must never swing behind the chest, elbows stay natural, and wrist velocity stays smooth.
                let chest = &joints.all[bone::CHEST];
                let inv_chest = chest.turn.inverse();
                for side in 0..2 {
                    let wrist_at = joints.all[bone::of(side, bone::HAND)].at;
                    if frame > 2 {
                        let wrist_step = (wrist_at - prev_wrists[side]).length();
                        assert!(
                            wrist_step < 0.12,
                            "wrist teleported at intent {ei} frame {frame} side {side}: {wrist_step:.3} m"
                        );
                    }
                    prev_wrists[side] = wrist_at;
                    let hand_rel = inv_chest * (wrist_at - chest.at);
                    // Who stands about in silence may well fold them there.
                    assert!(
                        ei == 3 || hand_rel.z > -0.05,
                        "hand behind back at intent {ei} frame {frame} side {side}: z={:.3}",
                        hand_rel.z
                    );
                    let elbow = p.body.pose.arm[side].elbow;
                    assert!(
                        (0.18..=1.65).contains(&elbow),
                        "elbow out of natural range at intent {ei} frame {frame} side {side}: {elbow:.3}"
                    );
                }
            }
        }
    }
}
