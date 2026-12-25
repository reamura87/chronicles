//! Zero-dependency BVH motion capture parser and anatomical retargeter.
//!
//! Converts real human BVH recordings (CMU Graphics Lab MoCap, Mixamo, BEAT,
//! ZeroEGGS, etc.) into the game's canonical 30 Hz `MotionSample` training
//! format using axis- and scale-immune torso basis construction and strict
//! `Hold::Hang` biomechanical limits.

use crate::{
    bone,
    corpus::MotionSample,
    hand::Hang,
    math::{log, untwist},
    neural::{
        BodyIntent, POSE_DIM, STEP_DT, clamp_pose, encode_condition, hang_from_arm_dirs,
        sanitize_arm_hang,
    },
    person::Mood,
};
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::TAU;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Xpos,
    Ypos,
    Zpos,
    Xrot,
    Yrot,
    Zrot,
}

#[derive(Clone, Debug)]
pub struct BvhJoint {
    pub name: String,
    pub parent: Option<usize>,
    pub offset: Vec3,
    pub channel_offset: usize,
    pub channels: Vec<Channel>,
}

/// Parsed BVH motion capture clip with arbitrary Euler channel ordering.
#[derive(Clone, Debug)]
pub struct BvhClip {
    pub joints: Vec<BvhJoint>,
    pub frame_time: f32,
    pub num_frames: usize,
    pub stride: usize,
    pub data: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MocapStats {
    pub files: usize,
    pub raw_frames: usize,
    pub filtered_frames: usize,
    pub samples: usize,
}

impl BvhClip {
    /// Parse a standard ASCII `.bvh` file supporting nested `ROOT`/`JOINT`/
    /// `End Site` blocks and arbitrary channel orders.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut tokens = text.split_whitespace();
        let first = tokens
            .next()
            .ok_or_else(|| "empty BVH input".to_string())?;
        if !first.eq_ignore_ascii_case("HIERARCHY") {
            return Err(format!("expected HIERARCHY, found {first}"));
        }

        let mut joints: Vec<BvhJoint> = Vec::new();
        let mut stack: Vec<Option<usize>> = Vec::new(); // None represents End Site
        let mut total_channels = 0_usize;

        while let Some(tok) = tokens.next() {
            if tok.eq_ignore_ascii_case("MOTION") {
                break;
            } else if tok.eq_ignore_ascii_case("ROOT") || tok.eq_ignore_ascii_case("JOINT") {
                let name = tokens
                    .next()
                    .ok_or_else(|| "expected joint name".to_string())?
                    .to_string();
                let parent = stack.last().copied().flatten();
                let idx = joints.len();
                joints.push(BvhJoint {
                    name,
                    parent,
                    offset: Vec3::ZERO,
                    channel_offset: total_channels,
                    channels: Vec::new(),
                });
                let brace = tokens
                    .next()
                    .ok_or_else(|| "expected '{' after joint name".to_string())?;
                if brace != "{" {
                    return Err(format!("expected '{{', found {brace}"));
                }
                stack.push(Some(idx));
            } else if tok.eq_ignore_ascii_case("End") {
                let site = tokens
                    .next()
                    .ok_or_else(|| "expected Site after End".to_string())?;
                if !site.eq_ignore_ascii_case("Site") {
                    return Err(format!("expected Site, found {site}"));
                }
                let brace = tokens
                    .next()
                    .ok_or_else(|| "expected '{' after End Site".to_string())?;
                if brace != "{" {
                    return Err(format!("expected '{{', found {brace}"));
                }
                stack.push(None);
            } else if tok == "{" {
                // Handled inline above; tolerate unexpected opening braces safely.
                stack.push(None);
            } else if tok == "}" {
                stack.pop();
            } else if tok.eq_ignore_ascii_case("OFFSET") {
                let x: f32 = next_f32(&mut tokens, "OFFSET x")?;
                let y: f32 = next_f32(&mut tokens, "OFFSET y")?;
                let z: f32 = next_f32(&mut tokens, "OFFSET z")?;
                if let Some(Some(idx)) = stack.last().copied() {
                    joints[idx].offset = Vec3::new(x, y, z);
                }
            } else if tok.eq_ignore_ascii_case("CHANNELS") {
                let n: usize = tokens
                    .next()
                    .ok_or_else(|| "missing channel count".to_string())?
                    .parse()
                    .map_err(|_| "invalid channel count".to_string())?;
                let mut chs = Vec::with_capacity(n);
                for _ in 0..n {
                    let cname = tokens
                        .next()
                        .ok_or_else(|| "missing channel name".to_string())?;
                    let ch = if cname.eq_ignore_ascii_case("Xposition") {
                        Channel::Xpos
                    } else if cname.eq_ignore_ascii_case("Yposition") {
                        Channel::Ypos
                    } else if cname.eq_ignore_ascii_case("Zposition") {
                        Channel::Zpos
                    } else if cname.eq_ignore_ascii_case("Xrotation") {
                        Channel::Xrot
                    } else if cname.eq_ignore_ascii_case("Yrotation") {
                        Channel::Yrot
                    } else if cname.eq_ignore_ascii_case("Zrotation") {
                        Channel::Zrot
                    } else {
                        return Err(format!("unknown BVH channel {cname}"));
                    };
                    chs.push(ch);
                }
                if let Some(Some(idx)) = stack.last().copied() {
                    joints[idx].channel_offset = total_channels;
                    joints[idx].channels = chs;
                }
                total_channels += n;
            }
        }

        if joints.is_empty() || total_channels == 0 {
            return Err("BVH has no joints or channels".to_string());
        }

        // Parse MOTION section.
        let frames_tok = tokens
            .next()
            .ok_or_else(|| "missing Frames: line".to_string())?;
        if !frames_tok.eq_ignore_ascii_case("Frames:") {
            return Err(format!("expected Frames:, found {frames_tok}"));
        }
        let num_frames: usize = tokens
            .next()
            .ok_or_else(|| "missing frame count".to_string())?
            .parse()
            .map_err(|_| "invalid frame count".to_string())?;

        let frame_tok = tokens
            .next()
            .ok_or_else(|| "missing Frame Time: line".to_string())?;
        if !frame_tok.eq_ignore_ascii_case("Frame") {
            return Err(format!("expected Frame Time:, found {frame_tok}"));
        }
        let time_tok = tokens
            .next()
            .ok_or_else(|| "missing Time: token".to_string())?;
        if !time_tok.eq_ignore_ascii_case("Time:") {
            return Err(format!("expected Time:, found {time_tok}"));
        }
        let frame_time: f32 = next_f32(&mut tokens, "Frame Time")?;
        let frame_time = if frame_time.is_finite() && frame_time > 1e-5 {
            frame_time
        } else {
            STEP_DT
        };

        let mut data = Vec::with_capacity(num_frames.saturating_mul(total_channels));
        for t in tokens {
            if let Ok(v) = t.parse::<f32>() {
                data.push(if v.is_finite() { v } else { 0.0 });
            }
        }
        let actual_frames = data.len() / total_channels;
        if actual_frames < 2 {
            return Err("BVH contains fewer than 2 complete frames".to_string());
        }

        Ok(Self {
            joints,
            frame_time,
            num_frames: actual_frames.min(num_frames),
            stride: total_channels,
            data,
        })
    }

    pub fn find_joint(&self, aliases: &[&str]) -> Option<usize> {
        for &alias in aliases {
            if let Some((idx, _)) = self
                .joints
                .iter()
                .enumerate()
                .find(|(_, j)| j.name.eq_ignore_ascii_case(alias))
            {
                return Some(idx);
            }
        }
        // Fallback: suffix match for namespaced rigs (e.g. "mixamorig:LeftArm").
        for &alias in aliases {
            let low = alias.to_ascii_lowercase();
            if let Some((idx, _)) = self.joints.iter().enumerate().find(|(_, j)| {
                let jn = j.name.to_ascii_lowercase();
                jn.ends_with(&format!(":{low}")) || jn.ends_with(&format!("_{low}"))
            }) {
                return Some(idx);
            }
        }
        None
    }

    /// Evaluate exact forward kinematics for one BVH frame in BVH world space.
    pub fn fk_frame(&self, frame_idx: usize, pos_out: &mut [Vec3], rot_out: &mut [Quat]) {
        let f = frame_idx.min(self.num_frames.saturating_sub(1));
        let row = &self.data[f * self.stride..(f + 1) * self.stride];
        for (i, j) in self.joints.iter().enumerate() {
            let mut local_pos = j.offset;
            let mut local_rot = Quat::IDENTITY;
            for (c, &ch) in j.channels.iter().enumerate() {
                let v = row[j.channel_offset + c];
                match ch {
                    Channel::Xpos => local_pos.x = v,
                    Channel::Ypos => local_pos.y = v,
                    Channel::Zpos => local_pos.z = v,
                    Channel::Xrot => local_rot *= Quat::from_rotation_x(v.to_radians()),
                    Channel::Yrot => local_rot *= Quat::from_rotation_y(v.to_radians()),
                    Channel::Zrot => local_rot *= Quat::from_rotation_z(v.to_radians()),
                }
            }
            if let Some(p) = j.parent {
                pos_out[i] = pos_out[p] + rot_out[p] * local_pos;
                rot_out[i] = (rot_out[p] * local_rot).normalize();
            } else {
                pos_out[i] = local_pos;
                rot_out[i] = local_rot.normalize();
            }
        }
    }
}

fn next_f32<'a>(iter: &mut impl Iterator<Item = &'a str>, label: &str) -> Result<f32, String> {
    let tok = iter
        .next()
        .ok_or_else(|| format!("missing float for {label}"))?;
    tok.parse::<f32>()
        .map_err(|_| format!("invalid float '{tok}' for {label}"))
}

#[derive(Clone, Copy)]
struct RigMap {
    hips: usize,
    spine: usize,
    chest: usize,
    neck: usize,
    head: usize,
    arm: [usize; 2],     // [right, left]
    forearm: [usize; 2], // [right, left]
    hand: [usize; 2],    // [right, left]
}

impl RigMap {
    fn from_clip(clip: &BvhClip) -> Option<Self> {
        let hips = clip.find_joint(&["hips", "pelvis", "root"])?;
        let spine = clip
            .find_joint(&["spine", "lowerback", "abdomen", "waist", "chest"])
            .unwrap_or(hips);
        let chest = clip
            .find_joint(&[
                "chest4", "chest3", "chest2", "chest", "spine2", "spine1", "upperback", "thorax",
            ])
            .unwrap_or(spine);
        let neck = clip.find_joint(&["neck", "neck1"]).unwrap_or(chest);
        let head = clip.find_joint(&["head"]).unwrap_or(neck);

        let r_arm = clip.find_joint(&[
            "rightarm",
            "r_upperarm",
            "rarm",
            "r_arm",
            "rightshoulder",
            "rshoulder",
        ])?;
        let r_fore = clip.find_joint(&[
            "rightforearm",
            "r_forearm",
            "rforearm",
            "rightelbow",
            "relbow",
        ])?;
        let r_hand = clip.find_joint(&[
            "righthand",
            "r_hand",
            "rhand",
            "rightwrist",
            "rwrist",
        ])?;

        let l_arm = clip.find_joint(&[
            "leftarm",
            "l_upperarm",
            "larm",
            "l_arm",
            "leftshoulder",
            "lshoulder",
        ])?;
        let l_fore = clip.find_joint(&[
            "leftforearm",
            "l_forearm",
            "lforearm",
            "leftelbow",
            "lelbow",
        ])?;
        let l_hand = clip.find_joint(&[
            "lefthand",
            "l_hand",
            "lhand",
            "leftwrist",
            "lwrist",
        ])?;

        Some(Self {
            hips,
            spine,
            chest,
            neck,
            head,
            arm: [r_arm, l_arm],
            forearm: [r_fore, l_fore],
            hand: [r_hand, l_hand],
        })
    }
}

/// Hint semantic intent prior from BVH clip naming (CMU, 100STYLE, video-to-BVH).
/// Always modulated further by real measured per-frame kinematics.
fn clip_intent_hint(name: &str) -> (BodyIntent, bool) {
    let low = name.to_ascii_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| low.contains(k));
    if has(&["18_10", "18_11", "19_10", "19_11", "quarrel", "argu", "angry", "frustrat"]) {
        (
            BodyIntent {
                valence: -0.62,
                arousal: 0.72,
                dominance: 0.45,
                openness: 0.35,
                toward: 0.32,
                reach: 0.62,
                height: 0.18,
                tempo: 1.24,
                symmetry: 0.25,
                tension: 0.68,
            },
            true,
        )
    } else if has(&["13_14", "13_15", "14_17", "laugh", "happy"]) {
        (
            BodyIntent {
                valence: 0.85,
                arousal: 0.66,
                dominance: 0.14,
                openness: 0.48,
                toward: 0.14,
                reach: 0.40,
                height: 0.24,
                tempo: 1.18,
                symmetry: 0.55,
                tension: 0.16,
            },
            false,
        )
    } else if has(&["sad", "cry", "depress", "tired", "old_wait", "old_walk"]) {
        (
            BodyIntent {
                valence: -0.66,
                arousal: 0.18,
                dominance: -0.55,
                openness: -0.45,
                toward: -0.10,
                reach: 0.14,
                height: -0.55,
                tempo: 0.64,
                symmetry: 0.30,
                tension: 0.22,
            },
            false,
        )
    } else if has(&["scared", "fear", "nervous", "cold", "shiver"]) {
        (
            BodyIntent {
                valence: -0.58,
                arousal: 0.62,
                dominance: -0.60,
                openness: -0.65,
                toward: -0.35,
                reach: 0.28,
                height: -0.25,
                tempo: 1.15,
                symmetry: 0.65,
                tension: 0.78,
            },
            false,
        )
    } else if has(&["idle", "wait", "standing"]) {
        (
            BodyIntent {
                valence: 0.05,
                arousal: 0.14,
                dominance: 0.05,
                openness: 0.05,
                toward: 0.0,
                reach: 0.10,
                height: 0.0,
                tempo: 0.72,
                symmetry: 0.20,
                tension: 0.12,
            },
            false,
        )
    } else if has(&["13_26", "13_27", "14_24", "wave", "point", "greet", "hello", "shake"]) {
        (
            BodyIntent {
                valence: 0.32,
                arousal: 0.56,
                dominance: 0.26,
                openness: 0.58,
                toward: 0.22,
                reach: 0.70,
                height: 0.28,
                tempo: 1.12,
                symmetry: -0.25,
                tension: 0.24,
            },
            true,
        )
    } else if has(&["bow", "shrug", "think", "yawn", "stretch"]) {
        (
            BodyIntent {
                valence: 0.12,
                arousal: 0.28,
                dominance: -0.10,
                openness: 0.25,
                toward: 0.18,
                reach: 0.32,
                height: 0.05,
                tempo: 0.82,
                symmetry: 0.45,
                tension: 0.20,
            },
            false,
        )
    } else if has(&["proud"]) {
        (
            BodyIntent {
                valence: 0.30,
                arousal: 0.42,
                dominance: 0.78,
                openness: 0.48,
                toward: 0.12,
                reach: 0.22,
                height: 0.52,
                tempo: 0.92,
                symmetry: 0.35,
                tension: 0.30,
            },
            false,
        )
    } else if has(&["chop", "dig", "drink", "sweep", "work", "carry"]) {
        (
            BodyIntent {
                valence: 0.04,
                arousal: 0.54,
                dominance: 0.25,
                openness: 0.32,
                toward: 0.30,
                reach: 0.62,
                height: 0.02,
                tempo: 1.05,
                symmetry: 0.35,
                tension: 0.44,
            },
            false,
        )
    } else if has(&["walk"]) && !has(&["explain", "talk", "convers"]) {
        (
            BodyIntent {
                valence: 0.08,
                arousal: 0.38,
                dominance: 0.12,
                openness: 0.16,
                toward: 0.15,
                reach: 0.18,
                height: 0.06,
                tempo: 0.96,
                symmetry: 0.10,
                tension: 0.20,
            },
            false,
        )
    } else {
        (
            BodyIntent {
                valence: 0.16,
                arousal: 0.46,
                dominance: 0.12,
                openness: 0.42,
                toward: 0.20,
                reach: 0.50,
                height: 0.12,
                tempo: 1.02,
                symmetry: 0.15,
                tension: 0.22,
            },
            true,
        )
    }
}

#[derive(Clone, Copy)]
struct ExtractedFrame {
    pose: [f32; POSE_DIM],
    hand_rel: [Vec3; 2], // normalized by arm length in torso space
    torso_pitch: f32,
}

/// Retarget a parsed BVH clip into 30 Hz anatomically constrained, glitch-filtered
/// `MotionSample`s with real forearm roll, wrist flex, T-pose/inversion rejection,
/// contiguous-segment spike splitting, and 5-tap Gaussian low-pass smoothing.
pub fn retarget_clip(clip: &BvhClip, name: &str) -> Vec<MotionSample> {
    let Some(rig) = RigMap::from_clip(clip) else {
        return Vec::new();
    };
    let duration = (clip.num_frames.saturating_sub(1)) as f32 * clip.frame_time;
    if duration < STEP_DT * 5.0 {
        return Vec::new();
    }

    // Cap each clip at 20 s (600 frames @ 30 Hz) so long clips stay balanced.
    let resampled_len = ((duration / STEP_DT).floor() as usize + 1).clamp(5, 600);
    let mut pos = vec![Vec3::ZERO; clip.joints.len()];
    let mut rot = vec![Quat::IDENTITY; clip.joints.len()];
    let mut segments: Vec<Vec<ExtractedFrame>> = Vec::new();
    let mut cur_seg: Vec<ExtractedFrame> = Vec::new();

    for i in 0..resampled_len {
        let t = (i as f32 * STEP_DT).min(duration);
        let src_f = ((t / clip.frame_time).round() as usize).min(clip.num_frames - 1);
        clip.fk_frame(src_f, &mut pos, &mut rot);

        let hips = pos[rig.hips];
        let spine = pos[rig.spine];
        let chest = pos[rig.chest];
        let neck = pos[rig.neck];
        let head = pos[rig.head];

        let r_sh = pos[rig.arm[0]];
        let l_sh = pos[rig.arm[1]];
        let r_el = pos[rig.forearm[0]];
        let l_el = pos[rig.forearm[1]];
        let r_ha = pos[rig.hand[0]];
        let l_ha = pos[rig.hand[1]];

        // Scale- and axis-immune torso basis: +X = Left, +Y = Up, +Z = Forward.
        let up = (chest - hips).try_normalize().unwrap_or(Vec3::Y);
        // Reject lying/inverted/tumbling frames that pollute standing motion.
        if up.y <= 0.55 {
            if cur_seg.len() >= 5 {
                segments.push(std::mem::take(&mut cur_seg));
            } else {
                cur_seg.clear();
            }
            continue;
        }
        let raw_left = l_sh - r_sh;
        let left_proj = raw_left - up * raw_left.dot(up);
        let left = left_proj.try_normalize().unwrap_or(Vec3::X);
        let fwd = left.cross(up).try_normalize().unwrap_or(Vec3::Z);
        let left = up.cross(fwd).try_normalize().unwrap_or(Vec3::X);
        let torso_inv = Mat3::from_cols(left, up, fwd).transpose();

        // Approximate arm length from BVH bone segments for scale invariance.
        let arm_len = ((r_el - r_sh).length()
            + (r_ha - r_el).length()
            + (l_el - l_sh).length()
            + (l_ha - l_el).length())
            * 0.5;
        let arm_len = arm_len.max(1e-3);

        // Extract raw arm directions first for T-pose calibration rejection.
        let arm_dirs = [[r_sh, r_el, r_ha], [l_sh, l_el, l_ha]];
        let mut raw_out = [0.0_f32; 2];
        let mut raw_elbow = [0.0_f32; 2];
        let mut hangs = [Hang::default(); 2];
        let mut hand_rel = [Vec3::ZERO; 2];

        for side in 0..2 {
            let [sh, el, ha] = arm_dirs[side];
            let u = (torso_inv * (el - sh)).try_normalize().unwrap_or(Vec3::NEG_Y);
            let f = (torso_inv * (ha - el)).try_normalize().unwrap_or(Vec3::NEG_Y);
            let mut h = hang_from_arm_dirs(side, u, f);
            raw_out[side] = h.out;
            raw_elbow[side] = h.elbow;

            // Extract real forearm roll & wrist bend from BVH parent-relative rotations.
            let sx = bone::sign(side);
            let fore_axis = clip.joints[rig.hand[side]]
                .offset
                .try_normalize()
                .unwrap_or(Vec3::new(sx, 0.0, 0.0));
            let local_fore = (rot[rig.arm[side]].inverse() * rot[rig.forearm[side]]).normalize();
            let (_, fore_twist) = untwist(local_fore, fore_axis);
            let local_hand = (rot[rig.forearm[side]].inverse() * rot[rig.hand[side]]).normalize();
            let (hand_swing, hand_twist) = untwist(local_hand, fore_axis);
            let roll = ((fore_twist + 0.65 * hand_twist) * sx).clamp(-0.85, 0.65);
            let wrist_palm = (log(hand_swing).z * sx * 0.65).clamp(-0.28, 0.22);
            if roll.is_finite() {
                h.roll = roll;
            }
            if wrist_palm.is_finite() {
                h.wrist[0] = wrist_palm;
            }

            sanitize_arm_hang(&mut h);
            hangs[side] = h;
            hand_rel[side] = (torso_inv * (ha - chest)) / arm_len;
        }

        // Reject T-pose calibration frames (both arms raised wide & straight).
        if raw_out[0] > 0.95 && raw_out[1] > 0.95 && raw_elbow[0] < 0.28 && raw_elbow[1] < 0.28 {
            if cur_seg.len() >= 5 {
                segments.push(std::mem::take(&mut cur_seg));
            } else {
                cur_seg.clear();
            }
            continue;
        }

        // Extract spine/neck/head pitch & lateral tilt relative to torso basis.
        let waist_d = torso_inv * (chest - spine).try_normalize().unwrap_or(up);
        let neck_d = torso_inv * (neck - chest).try_normalize().unwrap_or(up);
        let head_d = torso_inv * (head - neck).try_normalize().unwrap_or(up);
        let waist_pitch = waist_d.z.atan2(waist_d.y).clamp(-0.32, 0.40);
        let waist_roll = (-waist_d.x).atan2(waist_d.y).clamp(-0.20, 0.20);
        let neck_pitch = neck_d.z.atan2(neck_d.y).clamp(-0.28, 0.34);
        let neck_roll = (-neck_d.x).atan2(neck_d.y).clamp(-0.22, 0.22);
        let head_pitch = head_d.z.atan2(head_d.y).clamp(-0.34, 0.38);
        let head_roll = (-head_d.x).atan2(head_d.y).clamp(-0.24, 0.24);

        let mut p = [0.0_f32; POSE_DIM];
        p[6] = waist_pitch * 0.55;
        p[8] = waist_roll * 0.55;
        p[9] = waist_pitch * 0.45;
        p[11] = waist_roll * 0.45;
        p[12] = neck_pitch * 0.55;
        p[14] = neck_roll * 0.55;
        p[15] = head_pitch * 0.70;
        p[17] = head_roll * 0.70;
        for (side, h) in hangs.iter().enumerate() {
            let lift = (h.forward.max(h.out) - 0.18).max(0.0);
            p[18 + side * 2] = (lift * 0.22).clamp(-0.08, 0.20);
            p[19 + side * 2] = (h.forward * 0.12).clamp(-0.10, 0.16);
        }
        for (side, &h) in hangs.iter().enumerate() {
            let off = 22 + side * 7;
            p[off] = h.forward;
            p[off + 1] = h.out;
            p[off + 2] = h.inward;
            p[off + 3] = h.elbow;
            p[off + 4] = h.roll;
            p[off + 5] = h.wrist[0];
            p[off + 6] = h.wrist[1];
        }
        p[36] = 0.34;
        p[37] = 0.08;
        p[38] = 0.34;
        p[39] = 0.08;
        p[40] = 0.85;
        p[41] = 0.05;
        p[42] = 0.0;
        p[43] = (waist_pitch * 0.5).clamp(-0.25, 0.25);
        p[44] = if hangs[0].forward > 0.18 || hangs[0].elbow > 0.65 { 1.0 } else { 0.0 };
        p[45] = if hangs[1].forward > 0.18 || hangs[1].elbow > 0.65 { 1.0 } else { 0.0 };
        p[46] = 0.0;
        p[47] = STEP_DT;
        clamp_pose(&mut p);

        // Optical spike rejection: split segment if any joint jumped > 0.45 rad in 33 ms.
        if let Some(prev) = cur_seg.last() {
            let max_delta = (3..36)
                .map(|k| (p[k] - prev.pose[k]).abs())
                .fold(0.0_f32, f32::max);
            if max_delta > 0.45 {
                if cur_seg.len() >= 5 {
                    segments.push(std::mem::take(&mut cur_seg));
                } else {
                    cur_seg.clear();
                }
            }
        }

        cur_seg.push(ExtractedFrame {
            pose: p,
            hand_rel,
            torso_pitch: waist_pitch,
        });
    }
    if cur_seg.len() >= 5 {
        segments.push(cur_seg);
    }

    let (base_intent, talking) = clip_intent_hint(name);
    let mut samples = Vec::new();
    const KERNEL: [f32; 5] = [0.06, 0.24, 0.40, 0.24, 0.06];

    for mut frames in segments {
        // 5-tap Gaussian low-pass smoothing per contiguous valid segment.
        let orig: Vec<[f32; POSE_DIM]> = frames.iter().map(|f| f.pose).collect();
        for i in 2..frames.len() - 2 {
            for (k, dst) in frames[i].pose[..44].iter_mut().enumerate() {
                *dst = KERNEL[0] * orig[i - 2][k]
                    + KERNEL[1] * orig[i - 1][k]
                    + KERNEL[2] * orig[i][k]
                    + KERNEL[3] * orig[i + 1][k]
                    + KERNEL[4] * orig[i + 2][k];
            }
            clamp_pose(&mut frames[i].pose);
        }

        let mut speeds = vec![0.0_f32; frames.len()];
        for i in 1..frames.len() {
            let vr = (frames[i].hand_rel[0] - frames[i - 1].hand_rel[0]).length() / STEP_DT;
            let vl = (frames[i].hand_rel[1] - frames[i - 1].hand_rel[1]).length() / STEP_DT;
            speeds[i] = (vr.max(vl) * 0.45).clamp(0.0, 1.4);
        }

        for i in 1..frames.len() {
            let cur = &frames[i];
            let prev = &frames[i - 1];
            let speed = speeds[i];
            let look_idx = (i + 7).min(frames.len() - 1);
            let stress = (speed * 0.85).clamp(0.0, 1.0);
            let lookahead = (speeds[look_idx] * 0.85).clamp(0.0, 1.0);
            let speech = if talking {
                (0.28 + 0.65 * speed).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let r_h = cur.hand_rel[0];
            let l_h = cur.hand_rel[1];
            let spread = ((l_h.x - r_h.x).abs() - 0.55).clamp(-0.8, 1.0);
            let elev = ((r_h.y + l_h.y) * 0.5 + 0.35).clamp(-0.8, 0.9);
            let fwd_reach = (r_h.z.max(l_h.z) * 1.45).clamp(0.0, 1.0);
            let asym = ((r_h.z - l_h.z).abs() + (r_h.y - l_h.y).abs()).clamp(0.0, 1.0);

            let intent = BodyIntent {
                valence: base_intent.valence,
                arousal: (base_intent.arousal * 0.60 + speed * 0.45).clamp(0.0, 1.0),
                dominance: base_intent.dominance,
                openness: (base_intent.openness * 0.55 + spread * 0.45).clamp(-1.0, 1.0),
                toward: (base_intent.toward * 0.6 + cur.torso_pitch * 0.9).clamp(-1.0, 1.0),
                reach: (base_intent.reach * 0.45 + fwd_reach * 0.55).clamp(0.0, 1.0),
                height: (base_intent.height * 0.5 + elev * 0.5).clamp(-1.0, 1.0),
                tempo: (base_intent.tempo * 0.7 + (0.65 + speed * 0.55) * 0.3).clamp(0.35, 1.8),
                symmetry: (1.0 - 2.0 * asym).clamp(-1.0, 1.0) * 0.55 + base_intent.symmetry * 0.45,
                tension: base_intent.tension,
            }
            .clamped();

            let mood = Mood {
                droop: (-intent.height * 0.3).clamp(-0.3, 0.6),
                tense: intent.tension * 0.6,
                vigour: (0.7 + 0.5 * intent.arousal).clamp(0.5, 1.4),
                toward: intent.toward * 0.5,
                closed: (-intent.openness).clamp(0.0, 0.7),
                ..Mood::default()
            };
            let age = i as f32 * STEP_DT;
            let phase = [
                (age * TAU * 0.42 * intent.tempo) % TAU,
                (age * TAU * 0.95 * intent.tempo) % TAU,
            ];
            let cond = encode_condition(&intent, &mood, speech, stress, lookahead, talking, phase);

            if prev.pose.iter().all(|v| v.is_finite())
                && cond.iter().all(|v| v.is_finite())
                && cur.pose.iter().all(|v| v.is_finite())
            {
                samples.push(MotionSample {
                    prev_pose: prev.pose,
                    cond,
                    next_pose: cur.pose,
                });
            }
        }
    }

    samples
}

/// Recursively load & retarget every `.bvh` file under `dir`. Returns an empty
/// vector cleanly if `dir` does not exist.
pub fn load_mocap_dir(dir: &Path) -> io::Result<(Vec<MotionSample>, MocapStats)> {
    if !dir.exists() {
        return Ok((Vec::new(), MocapStats::default()));
    }
    let mut bvh_paths = Vec::new();
    collect_bvh(dir, &mut bvh_paths)?;
    bvh_paths.sort();

    let mut samples = Vec::new();
    let mut stats = MocapStats::default();
    for path in bvh_paths {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(clip) = BvhClip::parse(&text) else {
            continue;
        };
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("mocap");
        let expected_resampled = (((clip.num_frames.saturating_sub(1)) as f32 * clip.frame_time
            / STEP_DT)
            .floor() as usize
            + 1)
            .clamp(5, 600);
        let retargeted = retarget_clip(&clip, name);
        if !retargeted.is_empty() {
            stats.files += 1;
            stats.raw_frames += clip.num_frames;
            stats.filtered_frames += expected_resampled.saturating_sub(retargeted.len() + 1);
            stats.samples += retargeted.len();
            samples.extend(retargeted);
        }
    }
    Ok((samples, stats))
}

fn collect_bvh(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_dir() {
            collect_bvh(&p, out)?;
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("bvh"))
        {
            out.push(p);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmu_bvh_mocap_files_parse_retarget_and_respect_anatomical_limits() {
        let mut dir = None;
        for cand in ["assets/mocap/cmu", "../../assets/mocap/cmu", "../assets/mocap/cmu"] {
            let p = Path::new(cand);
            if p.exists() {
                dir = Some(p);
                break;
            }
        }
        let dir = dir.expect("assets/mocap/cmu should exist with downloaded CMU BVH clips");
        let (samples, stats) = load_mocap_dir(dir).expect("load CMU mocap dir");
        assert!(stats.files >= 40, "expected >=40 CMU BVH files, got {}", stats.files);
        assert!(samples.len() > 8000, "expected >8000 retargeted samples, got {}", samples.len());
        let mut nonzero_roll = 0_usize;
        for s in &samples {
            assert!(s.prev_pose.iter().all(|v| v.is_finite()));
            assert!(s.cond.iter().all(|v| v.is_finite()));
            assert!(s.next_pose.iter().all(|v| v.is_finite()));
            for side in 0..2 {
                let off = 22 + side * 7;
                let fwd = s.next_pose[off];
                let out = s.next_pose[off + 1];
                let inward = s.next_pose[off + 2];
                let elbow = s.next_pose[off + 3];
                let roll = s.next_pose[off + 4];
                if roll.abs() > 0.02 {
                    nonzero_roll += 1;
                }
                assert!((-0.021..=0.841).contains(&fwd), "bad forward {fwd}");
                assert!((0.069..=0.581).contains(&out), "bad out {out}");
                assert!((-0.281..=0.341).contains(&inward), "bad inward {inward}");
                assert!((0.239..=1.481).contains(&elbow), "bad elbow {elbow}");
                if elbow > 0.92 {
                    let k = ((elbow - 0.92) / 0.56).clamp(0.0, 1.0);
                    assert!(inward <= 0.24 - 0.20 * k + 1e-3, "folded arm inward={inward}, elbow={elbow}");
                    assert!(out >= 0.11 + 0.13 * k - 1e-3, "collapsed arm out={out}, elbow={elbow}");
                    assert!(fwd >= 0.12 * k - 1e-3, "behind-back bent arm fwd={fwd}, elbow={elbow}");
                }
            }
        }
        assert!(nonzero_roll > 500, "expected real forearm roll extracted from CMU BVH, got {nonzero_roll}");
    }
}
