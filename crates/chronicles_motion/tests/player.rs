//! Somebody led by keys: the way they are to go changes from one frame to the
//! next, and the legs have to look like legs all the same.
use chronicles_motion::{
    bone,
    gait::{Trail, Way},
    marks::{Marks, Plain},
    math::turn,
    person::{Ask, Person},
    rig::Skeleton,
    swivel::{Manner, Swivel},
};
use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const DT: f32 = 1. / 60.;
/// Metres a second the keys lead somebody at.
const PACE: f32 = 2.;

/// What a run was like at its worst.
#[derive(Debug, Default)]
struct Worst {
    /// Metres between the ankles, along the way they face and across it.
    long: f32,
    wide: f32,
    /// How far the hips sank and how fast they went up or down.
    low: f32,
    bob: f32,
    /// How far they go from the way they look, in radians, on average.
    askew: f32,
    /// Metres behind the place the keys have led to.
    late: f32,
    /// Seconds until they go the new way at four fifths of their pace.
    round: f32,
    /// The hardest push the hips had, metres a second squared.
    jolt: f32,
}

/// Goes the way `keys` says at each moment, from a stand.
fn led(broad: bool, seed: u64, seconds: f32, keys: impl Fn(f32) -> Option<f32>) -> Worst {
    let skeleton = Skeleton::plain(broad);
    let marks = Marks::measure(&skeleton, &Plain { broad });
    let ground = |_: f32, _: f32| 0.;
    let way = |dt, root, facing| Way {
        dt,
        root,
        facing,
        scale: 1.,
        ground: &ground,
    };
    let mut person = Person::new(skeleton, marks, seed, &way(0., Vec3::ZERO, 0.));
    let (mut place, mut trail, mut facing) = (Vec3::ZERO, Trail::new(Vec3::ZERO), 0_f32);
    trail.brisk = true;
    let mut swivel = Swivel::default();
    let mut w = Worst::default();
    let (mut hips, mut frames, mut since, mut last) = ([None::<Vec3>; 2], 0_f32, 0_f32, None);
    for i in 0..(seconds / DT) as usize {
        let to = keys(i as f32 * DT);
        if to != last {
            (since, last) = (0., to);
        }
        since += DT;
        if let Some(yaw) = to {
            place += Quat::from_rotation_y(yaw) * Vec3::Z * (PACE * DT);
        }
        trail.step(place, facing, DT);
        if let Some(yaw) = trail.heading() {
            let to = swivel.step(facing, yaw, Manner::LED, DT);
            let held = person.body.walker.allow(to);
            swivel.held(facing, held, DT);
            facing = held;
        } else {
            facing = person.body.walker.allow(facing);
        }
        person.body.walker.runs = trail.runs();
        person.step(way(DT, trail.at, facing), &Ask::default());
        let j = person.joints();
        let q = Quat::from_rotation_y(facing);
        let [a, b] = [0, 1].map(|k| j.all[bone::of(k, bone::FOOT)].at);
        let pelvis = j.all[bone::PELVIS].at;
        let now = trail.at + q * pelvis;
        if i > 30 {
            let apart = a - b;
            w.long = w.long.max(apart.z.abs());
            w.wide = w.wide.max(apart.x.abs());
            w.low = w.low.max(0.95 - pelvis.y);
            w.late = w.late.max((place - trail.at).length());
            if let [Some(p), Some(o)] = hips {
                w.bob = w.bob.max((now.y - p.y).abs() / DT);
                w.jolt = w.jolt.max(((now - p) - (p - o)).length() / DT / DT);
            }
            if trail.speed.length() > 0.5 {
                w.askew += turn(facing, trail.speed.x.atan2(trail.speed.z)).abs();
                frames += 1.;
            }
            if let Some(yaw) = to {
                let on = trail.speed.dot(Quat::from_rotation_y(yaw) * Vec3::Z);
                if on < 0.8 * PACE {
                    w.round = w.round.max(since);
                }
            }
        }
        hips = [Some(now), hips[0]];
    }
    w.askew /= frames.max(1.);
    w
}

#[test]
fn legs_stay_under_whoever_turns() {
    type Keys = fn(f32) -> Option<f32>;
    let ways: [(&str, Keys); 12] = [
        ("straight", |_| Some(0.)),
        ("45", |t| Some(if t < 2. { 0. } else { FRAC_PI_4 })),
        ("90", |t| Some(if t < 2. { 0. } else { FRAC_PI_2 })),
        ("135", |t| Some(if t < 2. { 0. } else { 3. * FRAC_PI_4 })),
        ("180", |t| Some(if t < 2. { 0. } else { PI })),
        ("back and forth", |t| {
            Some(if (t / 0.6) as i32 % 2 == 0 { 0. } else { PI })
        }),
        ("square", |t| Some((t / 0.7).floor() * FRAC_PI_2)),
        ("mouse", |t| Some(3. * t)),
        ("mouse to and fro", |t| Some(1.6 * (3. * t).sin())),
        ("turn from a stand", |t| (t > 1.).then_some(PI)),
        ("sets off aside", |t| {
            ((t * 0.8) as i32 % 2 == 1).then_some(if t < 2.6 { FRAC_PI_2 } else { -FRAC_PI_2 })
        }),
        ("taps", |t| {
            ((t / 0.25) as i32 % 2 == 0).then(|| (t / 1.).floor() * 2.1)
        }),
    ];
    for (name, keys) in ways {
        for (broad, seed) in [(true, 2), (false, 77)] {
            let w = led(broad, seed, 6., keys);
            println!("{name:>17} {broad:5} {w:.2?}");
            let who = format!("{name}, broad {broad}: {w:.2?}");
            // No splits, and no hips that drop between them and leap up again.
            assert!(w.long < 0.85 && w.wide < 0.52, "{who}");
            assert!(w.low < 0.21 && w.bob < 1.8 && w.jolt < 130., "{who}");
            // The body is where the keys have it, and faces it soon.
            assert!(w.late < 0.85 && w.round < 0.62, "{who}");
        }
    }
}
