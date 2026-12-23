//! What is different about the legs of somebody who runs.
//!
//! A walker always has a foot on the ground and is highest when the body
//! passes over it. A runner leaves the ground between one foot and the next
//! and is lowest over the foot that stands: the knee gives under the weight
//! and throws it up again. The foot comes down close below the body and
//! nearly flat, the heel swings up toward the seat, and the thigh carries
//! the folded leg through. The curves are those of somebody at about three
//! metres a second.
use crate::{
    gait::{Ride, curve},
    ik,
    math::{lerp, smooth},
    rig::{ANKLE, Skeleton},
};
use std::f32::consts::{PI, TAU};

/// Whoever has to go this fast runs, and walks again below the other,
/// metres a second.
pub const FROM: [f32; 2] = [2.50, 2.25];

/// Knee of the leg that stands, degrees from straight, evenly from landing
/// to toe-off.
const KNEE: [f32; 9] = [12., 26., 38., 44., 44., 38., 29., 20., 14.];
/// The pitch of the sole in the air, degrees, toes up positive, evenly from
/// toe-off to landing.
const PITCH: [f32; 9] = [-66., -80., -90., -88., -72., -44., -12., 8., 8.];
/// The least height of the sole above the ground on the way, centimetres.
const CLEAR: [f32; 9] = [0., 11.3, 21.6, 21.7, 13.5, 6.8, 5.6, 4.6, 0.];
/// How much of the way the ankle has gone.
const WAY: [f32; 9] = [0., 0.050, 0.156, 0.295, 0.437, 0.594, 0.770, 0.914, 1.];

/// Seconds for two steps. Runners go faster by longer steps, and hardly by
/// quicker ones.
pub fn cycle(broad: bool, speed: f32) -> f32 {
    2. / (2.05 + 0.23 * speed + if broad { 0. } else { 0.06 })
}

/// The share of a cycle a foot is down.
pub fn duty(speed: f32) -> f32 {
    (0.385 - 0.045 * (speed - 2.2)).clamp(0.29, 0.40)
}

/// The least bend of a knee that stands, `x` of its time on the ground gone.
pub fn knee(x: f32) -> f32 {
    curve(&KNEE, x)
}

/// A foot `t` of its way through the air: how much of the way the ankle has
/// gone and how fast that began, the pitch of the sole in radians, and its
/// height above the ground in metres.
pub fn swing(speed: f32, t: f32) -> (f32, f32, f32, f32) {
    // Who only trots does not throw the heels up as high.
    let high = (0.62 + 0.38 * (speed - 2.2)).clamp(0.55, 1.20);
    (
        curve(&WAY, t),
        0.5 * (WAY.len() - 1) as f32 * WAY[1],
        curve(&PITCH, t).to_radians(),
        curve(&CLEAR, t) * 0.01 * lerp(high, 1., smooth((t - 0.6) / 0.3)),
    )
}

/// The pitch of a sole that has just come off the ground, and of one about
/// to come down.
pub const ENDS: [f32; 2] = [PITCH[0], PITCH[8]];

/// Where in its cycle a foot has the whole weight on it.
fn middle(speed: f32) -> f32 {
    0.47 * duty(speed)
}

/// How far ahead of the hips a foot comes down.
pub fn lead(speed: f32) -> f32 {
    0.10 + 0.035 * speed
}

/// Height of the hip joints, for a foot at `beat` in its cycle.
fn hip(s: &Skeleton, speed: f32, cycle: f32, beat: f32) -> f32 {
    // As that foot lands the knee is still almost straight, also with that
    // hip the higher one of the two.
    let leg = ik::span(s.leg, 24_f32.to_radians());
    let lands = (leg * leg - lead(speed).powi(2)).max(0.1).sqrt() + ANKLE + 0.006;
    // Off the ground a body only falls: the longer from step to step, the
    // higher it has to be thrown.
    let up = 0.047 * cycle * cycle;
    let wave = |beat: f32| up * (4. * PI * (beat - middle(speed))).cos();
    lands + wave(0.) - wave(beat)
}

/// How the pelvis rides over the legs of a run.
pub fn ride(s: &Skeleton, speed: f32, cycle: f32, beat: f32) -> Ride {
    let a = TAU * beat;
    let late = TAU * middle(speed);
    Ride {
        up: hip(s, speed, cycle, beat) - (s.leg[0] + s.leg[1] + ANKLE),
        side: -0.011 * (a - late + 0.5 * PI).sin(),
        fore: 0.006 * (2. * (a - late)).sin(),
        yaw: 0.060 * a.cos(),
        list: -0.075 * (a - late + 0.5 * PI).sin(),
        tilt: 0.018 * (2. * (a - late)).cos(),
    }
}
