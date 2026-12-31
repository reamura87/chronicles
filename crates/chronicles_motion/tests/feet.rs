//! A body on its feet, driven the way a game drives it: a place that moves
//! and a heading somebody wants it to have.
use chronicles_motion::{
    bone,
    gait::{Trail, Way},
    marks::{Marks, Plain},
    math::turn,
    person::{Ask, Person},
    rig::Skeleton,
};
use glam::{Quat, Vec2, Vec3};

const DT: f32 = 1. / 60.;

struct Walk {
    person: Person,
    /// Where the world has them, and where they are.
    place: Vec3,
    trail: Trail,
    root: Vec3,
    facing: f32,
    ground: fn(f32, f32) -> f32,
}

/// What one frame looked like, in the world.
struct Frame {
    pelvis: Vec3,
    /// The headings of the pelvis and the chest.
    hips: f32,
    chest: f32,
    head: Vec3,
    /// Ankle, heading and whether it is off the ground, right and left.
    feet: [(Vec3, f32, bool); 2],
    /// Heel, ball and tip of each sole.
    soles: [[Vec3; 3]; 2],
    /// How far each knee is from straight, in degrees.
    knees: [f32; 2],
}

fn level(_: f32, _: f32) -> f32 {
    0.
}

impl Walk {
    fn new(broad: bool, seed: u64, ground: fn(f32, f32) -> f32) -> Self {
        let skeleton = Skeleton::plain(broad);
        let marks = Marks::measure(&skeleton, &Plain { broad });
        let root = Vec3::new(0., ground(0., 0.), 0.);
        let way = Way {
            dt: 0.,
            root,
            facing: 0.,
            scale: 1.,
            ground: &ground,
        };
        Self {
            person: Person::new(skeleton, marks, seed, &way),
            place: root,
            trail: Trail::new(root),
            root,
            facing: 0.,
            ground,
        }
    }

    /// Goes on by a frame, facing the way they go.
    fn go(&mut self, speed: Vec2) -> Frame {
        let to = self.trail.heading().unwrap_or(self.facing);
        self.step(speed, to, 8.)
    }

    /// Goes on by a frame at `speed` and turns toward `to` as fast as `most`
    /// radians a second.
    fn step(&mut self, speed: Vec2, to: f32, most: f32) -> Frame {
        self.place += Vec3::new(speed.x, 0., speed.y) * DT;
        self.trail.step(self.place, self.facing, DT);
        self.root = self.trail.at;
        self.root.y = (self.ground)(self.root.x, self.root.z);
        let by = turn(self.facing, to) * (1. - (-8. * DT).exp());
        self.facing += by.clamp(-most * DT, most * DT);
        self.facing = self.person.body.walker.allow(self.facing);
        self.person.body.walker.runs = self.trail.runs();
        self.person.step(
            Way {
                dt: DT,
                root: self.root,
                facing: self.facing,
                scale: 1.,
                ground: &self.ground,
            },
            &Ask::default(),
        );
        let j = self.person.joints();
        let q = Quat::from_rotation_y(self.facing);
        let at = |b: usize| self.root + q * j.all[b].at;
        let heading = |b: usize| {
            let v = q * j.all[b].turn * Vec3::Z;
            v.x.atan2(v.z)
        };
        let side = [0, 1];
        Frame {
            pelvis: at(bone::PELVIS),
            hips: heading(bone::PELVIS),
            chest: heading(bone::CHEST),
            head: at(bone::HEAD),
            feet: side.map(|k| {
                let b = bone::of(k, bone::FOOT);
                (at(b), heading(b), self.person.body.walker.lifted(k))
            }),
            soles: side.map(|k| {
                let s = &self.person.body.skeleton;
                let x = bone::sign(k) * 0.092;
                [
                    (-s.heel, bone::FOOT),
                    (s.ball, bone::FOOT),
                    (s.tip - 0.012, bone::TOE),
                ]
                .map(|(z, b)| self.root + q * j.carry(s, bone::of(k, b), Vec3::new(x, 0., z)))
            }),
            knees: side.map(|k| {
                let [hip, knee, foot] =
                    [bone::THIGH, bone::SHIN, bone::FOOT].map(|b| at(bone::of(k, b)));
                (knee - hip).angle_between(foot - knee).to_degrees()
            }),
        }
    }
}

/// The largest change of a heading from frame to frame, in radians a second.
fn quickest(run: &[Frame], of: impl Fn(&Frame) -> f32) -> f32 {
    run.windows(2)
        .map(|w| turn(of(&w[0]), of(&w[1])).abs() / DT)
        .fold(0., f32::max)
}

#[test]
fn a_body_turns_right_round_step_by_step() {
    for (broad, seed) in [(false, 1), (true, 2), (false, 77), (true, 901)] {
        for goal in [1.2, -1.2, 3.1, -3.1] {
            let mut w = Walk::new(broad, seed, level);
            for _ in 0..60 {
                w.step(Vec2::ZERO, 0., 3.6);
            }
            let run: Vec<Frame> = (0..240).map(|_| w.step(Vec2::ZERO, goal, 3.6)).collect();
            let about = format!("broad {broad} seed {seed} goal {goal}");
            let there = run.iter().position(|f| turn(f.hips, goal).abs() < 0.35);
            let there = there.unwrap_or(999) as f32 * DT;
            let end = run.last().unwrap();
            assert!(there < 0.6 + 0.5 * goal.abs(), "{about}: {there} s");
            for f in &run {
                // The head stays up: nobody kneels to turn round.
                assert!(
                    (f.head.y - run[0].head.y).abs() < 0.05,
                    "{about}: {} {}",
                    f.head.y,
                    run[0].head.y
                );
                for k in 0..2 {
                    // Toes turn further out than in.
                    let out = turn(f.hips, f.feet[k].1) * bone::sign(k);
                    assert!((-0.95..1.35).contains(&out), "{about}: a foot turned {out}");
                }
                assert!(
                    f.feet[0].0.distance(f.feet[1].0) > 0.10,
                    "{about}: feet in one place"
                );
                assert!(
                    !(f.feet[0].2 && f.feet[1].2),
                    "{about}: both feet in the air"
                );
            }
            assert!(quickest(&run, |f| f.hips) < 6., "{about}: hips");
            assert!(quickest(&run, |f| f.chest) < 7., "{about}: chest");
            for foot in &end.feet {
                assert!(
                    turn(foot.1, goal).abs() < 0.5,
                    "{about}: a foot is left behind"
                );
            }
        }
    }
}

#[test]
fn a_foot_that_is_down_stays_where_it_is() {
    for (speed, goal) in [
        (Vec2::ZERO, 2.6),
        (Vec2::new(0., 1.2), 0.),
        (Vec2::new(0., -0.5), 0.),
        (Vec2::new(0.5, 0.), 0.),
    ] {
        let mut w = Walk::new(false, 5, level);
        for _ in 0..60 {
            w.step(speed, 0., 3.6);
        }
        let run: Vec<Frame> = (0..240).map(|_| w.step(speed, goal, 3.6)).collect();
        for w in run.windows(2) {
            for k in 0..2 {
                if w[0].feet[k].2 || w[1].feet[k].2 {
                    continue;
                }
                // The foot rolls, but it does not slide: what touches the
                // ground stays there.
                let slip = |i: usize| w[0].soles[k][i].distance(w[1].soles[k][i]) / DT;
                let least = (0..3).map(slip).fold(9., f32::min);
                assert!(
                    least < 0.12,
                    "speed {speed}: a foot that is down slides at {least} m/s"
                );
                let under = (0..3).map(|i| w[1].soles[k][i].y).fold(9., f32::min);
                assert!(
                    (-0.005..0.007).contains(&under),
                    "speed {speed}: a sole at {under}"
                );
            }
        }
    }
}

#[test]
fn who_walks_backward_keeps_the_feet_under_the_body() {
    for (speed, name) in [
        (Vec2::new(0., -0.6), "back"),
        (Vec2::new(0.55, 0.), "left"),
        (Vec2::new(-0.55, 0.), "right"),
    ] {
        let mut w = Walk::new(true, 9, level);
        let run: Vec<Frame> = (0..300).map(|_| w.step(speed, 0., 3.6)).collect();
        for f in &run[60..] {
            assert!(f.hips.abs() < 0.8, "{name}: hips at {}", f.hips);
            // The left foot stays on the left.
            assert!(f.feet[1].0.x - f.feet[0].0.x > 0.02, "{name}: feet cross");
            assert!(f.pelvis.y > 0.80, "{name}: sinks to {}", f.pelvis.y);
        }
    }
}

#[test]
fn a_walker_can_turn_back() {
    for (broad, speed) in [(true, 2.), (false, 1.2), (true, 1.2)] {
        let mut w = Walk::new(broad, 3, level);
        for _ in 0..150 {
            w.step(Vec2::new(0., speed), 0., 8.);
        }
        let run: Vec<Frame> = (0..180).map(|_| w.go(Vec2::new(0., -speed))).collect();
        let there = run
            .iter()
            .position(|f| turn(f.hips, std::f32::consts::PI).abs() < 0.4)
            .unwrap_or(999);
        let low = run.iter().map(|f| f.pelvis.y).fold(9., f32::min);
        assert!(there < 75, "speed {speed}: {there} frames");
        assert!(
            low > run[0].pelvis.y - 0.16,
            "speed {speed}: sinks to {low}"
        );
        assert!(quickest(&run, |f| f.hips) < 13., "speed {speed}: hips");
    }
}

#[test]
fn who_sets_off_does_not_lunge() {
    use std::f32::consts::{FRAC_PI_2, PI};
    for (broad, speed) in [(true, 2.), (false, 1.2)] {
        for to in [0., 0.8, FRAC_PI_2, -FRAC_PI_2, PI - 0.02, 0.02 - PI] {
            let mut w = Walk::new(broad, 6, level);
            for _ in 0..90 {
                w.step(Vec2::ZERO, 0., 3.6);
            }
            let v = Vec2::from_angle(FRAC_PI_2 - to) * speed;
            let run: Vec<Frame> = (0..120).map(|_| w.go(v)).collect();
            let low = run.iter().map(|f| f.pelvis.y).fold(9., f32::min);
            let there = run
                .iter()
                .position(|f| turn(f.hips, to).abs() < 0.4)
                .unwrap_or(999);
            let gone = run
                .iter()
                .position(|f| f.pelvis.with_y(0.).length() > 0.5)
                .unwrap_or(999);
            let name = format!("sets off at {speed} m/s to {to:.2}");
            assert!(low > run[0].pelvis.y - 0.10, "{name}: sinks to {low}");
            assert!(there < 55 && gone < 60, "{name}: {there} {gone} frames");
            assert!(quickest(&run, |f| f.hips) < 10.5, "{name}: hips");
        }
    }
}

#[test]
fn a_walker_goes_round_a_corner_without_breaking_step() {
    for (broad, speed) in [(true, 2.), (false, 1.2)] {
        for side in [1., -1.] {
            let mut w = Walk::new(broad, 3, level);
            for _ in 0..150 {
                w.step(Vec2::new(0., speed), 0., 8.);
            }
            let round = side * std::f32::consts::FRAC_PI_2;
            let run: Vec<Frame> = (0..120)
                .map(|_| w.go(Vec2::new(side * speed, 0.)))
                .collect();
            let low = run.iter().map(|f| f.pelvis.y).fold(9., f32::min);
            let there = run
                .iter()
                .position(|f| turn(f.hips, round).abs() < 0.3)
                .unwrap_or(999);
            assert!(there < 45, "speed {speed}: {there} frames");
            assert!(
                low > run[0].pelvis.y - 0.09,
                "speed {speed}: sinks to {low}"
            );
        }
    }
}

/// The two legs of a walk are always whole, and take turns.
#[test]
fn legs_stay_whole_over_the_stride_and_heels_come_down_in_turn() {
    for broad in [false, true] {
        for speed in [0.6, 1.2, 2.] {
            let mut w = Walk::new(broad, 11, level);
            let leg = w.person.body.skeleton.leg;
            let mut order = Vec::new();
            for i in 0..420 {
                let f = w.step(Vec2::new(0., speed), 0., 3.6);
                let j = w.person.joints();
                for k in 0..2 {
                    let at = |part: usize| j.all[bone::of(k, part)].at;
                    let (hip, knee, ankle) = (at(bone::THIGH), at(bone::SHIN), at(bone::FOOT));
                    assert!((hip.distance(knee) - leg[0]).abs() < 1e-3);
                    assert!((knee.distance(ankle) - leg[1]).abs() < 1e-3);
                    // Knees only bend one way.
                    assert!((knee - hip.lerp(ankle, leg[0] / (leg[0] + leg[1]))).z > -0.01);
                    assert!(f.pelvis.is_finite() && f.chest.is_finite());
                }
                if i > 120
                    && let Some(side) = w.person.body.walker.struck
                {
                    order.push(side);
                }
            }
            assert!(order.len() > 5, "speed {speed}: {order:?}");
            assert!(
                order.windows(2).all(|w| w[0] != w[1]),
                "speed {speed}: {order:?}"
            );
        }
    }
}

/// The hardest jolt of the hips, up or down, in metres a second squared.
fn jolt(run: &[Frame]) -> f32 {
    let of = |v: &[Frame]| (v[2].pelvis.y - 2. * v[1].pelvis.y + v[0].pelvis.y) / (DT * DT);
    run.windows(3).map(|v| of(v).abs()).fold(0., f32::max)
}

/// How fast a foot that is down slides at most, and how deep a sole is under
/// level ground.
fn slides(run: &[Frame]) -> (f32, f32) {
    let (mut most, mut deep) = (0_f32, 0_f32);
    for w in run.windows(2) {
        for k in 0..2 {
            deep = w[1].soles[k].iter().map(|p| -p.y).fold(deep, f32::max);
            if !w[0].feet[k].2 && !w[1].feet[k].2 {
                let slip = |i: usize| w[0].soles[k][i].distance(w[1].soles[k][i]) / DT;
                most = most.max((0..3).map(slip).fold(9., f32::min));
            }
        }
    }
    (most, deep)
}

#[test]
fn who_has_to_be_quick_runs() {
    for broad in [false, true] {
        for speed in [2.7, 3.2, 4., 5.2] {
            let mut w = Walk::new(broad, 11, level);
            let mut strikes = Vec::new();
            let run: Vec<Frame> = (0..480)
                .map(|i| {
                    let f = w.step(Vec2::new(0., speed), 0., 8.);
                    if i >= 180 {
                        strikes.extend(w.person.body.walker.struck);
                    }
                    f
                })
                .skip(180)
                .collect();
            let who = format!("{speed} m/s, broad {broad}");
            assert!(
                strikes.windows(2).all(|s| s[0] != s[1]),
                "{who}: {strikes:?}"
            );
            let often = strikes.len() as f32 / 5.;
            let free = run.iter().filter(|f| f.feet[0].2 && f.feet[1].2).count();
            let free = free as f32 / run.len() as f32;
            let knee = run.iter().map(|f| f.knees[0]).fold(0., f32::max);
            let high = run.iter().map(|f| f.pelvis.y).fold(0., f32::max);
            let low = run.iter().map(|f| f.pelvis.y).fold(9., f32::min);
            let (slip, deep) = slides(&run);
            if std::env::var_os("SHOW").is_some() {
                let up = high - low;
                println!(
                    "{who}: {often} steps/s, in the air {free:.2}, knee {knee:.0}, hips {up:.3}, jolt {:.0}, slip {slip:.2}, deep {deep:.4}",
                    jolt(&run)
                );
            }
            assert!((2.4..3.7).contains(&often), "{who}: {often} steps a second");
            assert!((0.15..0.50).contains(&free), "{who}: in the air for {free}");
            assert!((75. ..130.).contains(&knee), "{who}: a knee bent by {knee}");
            assert!(
                (0.03..0.09).contains(&(high - low)),
                "{who}: {low} to {high}"
            );
            assert!(jolt(&run) < 45., "{who}: the hips jolt with {}", jolt(&run));
            assert!(
                slip < 0.35,
                "{who}: a foot that is down slides at {slip} m/s"
            );
            assert!(deep < 0.008, "{who}: a sole {deep} under the ground");
        }
    }
}

#[test]
fn a_run_begins_and_ends_without_a_jerk() {
    for (broad, seed) in [(false, 3), (true, 4), (false, 8), (true, 15)] {
        for before in [0., 0.6, 1.6] {
            let mut w = Walk::new(broad, seed, level);
            for _ in 0..150 {
                w.step(Vec2::new(0., before), 0., 8.);
            }
            let run: Vec<Frame> = (0..330)
                .map(|i| w.step(Vec2::new(0., if i < 150 { 3.2 } else { 0. }), 0., 8.))
                .collect();
            let who = format!("broad {broad} seed {seed} from {before} m/s");
            let low = run.iter().map(|f| f.pelvis.y).fold(9., f32::min);
            let (slip, deep) = slides(&run);
            let knees = |v: &[Frame]| {
                (0..2)
                    .map(|k| (v[1].knees[k] - v[0].knees[k]).abs() / DT)
                    .fold(0., f32::max)
            };
            let quick = run.windows(2).map(knees).fold(0., f32::max);
            let end = run.last().unwrap();
            // They come to rest where they were to go, within two steps.
            let rest = run
                .iter()
                .position(|f| f.pelvis.distance(end.pelvis) < 0.25)
                .unwrap_or(999);
            if std::env::var_os("SHOW").is_some() {
                println!(
                    "{who}: low {low:.3}, jolt {:.0}, slip {slip:.2}, deep {deep:.4}, knees {quick:.0}, rest {rest}",
                    jolt(&run)
                );
            }
            assert!(low > 0.74, "{who}: sinks to {low}");
            assert!(jolt(&run) < 60., "{who}: the hips jolt with {}", jolt(&run));
            assert!(
                slip < 0.5,
                "{who}: a foot that is down slides at {slip} m/s"
            );
            assert!(deep < 0.010, "{who}: a sole {deep} under the ground");
            assert!(
                quick < 1700.,
                "{who}: a knee turns {quick} degrees a second"
            );
            assert!(
                (150..200).contains(&rest),
                "{who}: rests after {rest} frames"
            );
            assert_eq!(w.trail.speed, Vec3::ZERO, "{who}");
            assert!(
                !end.feet[0].2 && !end.feet[1].2,
                "{who}: stands on both feet"
            );
        }
    }
}

#[test]
fn a_sprint_throws_the_knees_and_leans_and_ends_well() {
    for (broad, seed) in [(false, 3), (true, 4)] {
        let mut w = Walk::new(broad, seed, level);
        let mut most = [0_f32; 2];
        let run: Vec<Frame> = (0..480)
            .map(|i| {
                let v = match i {
                    0..90 => 2.,
                    90..300 => 5.2,
                    _ => 0.,
                };
                let f = w.step(Vec2::new(0., v), 0., 8.);
                let sprints = w.person.body.walker.sprinting();
                most[usize::from(i >= 90)] = most[usize::from(i >= 90)].max(sprints);
                f
            })
            .collect();
        let knee = |v: &[Frame]| v.iter().map(|f| f.knees[0]).fold(0., f32::max);
        let (slip, deep) = slides(&run);
        if std::env::var_os("SHOW").is_some() {
            println!(
                "sprint {seed}: {most:?}, knee {:.0}, jolt {:.0}, slip {slip:.2}, deep {deep:.4}",
                knee(&run[200..300]),
                jolt(&run)
            );
        }
        assert!(most[0] == 0. && most[1] > 0.95, "{most:?}");
        assert!(knee(&run[200..300]) > 100., "{}", knee(&run[200..300]));
        assert!(jolt(&run) < 75., "the hips jolt with {}", jolt(&run));
        // Within the one frame in which the foot is torn off the ground.
        assert!(slip < 1.1, "a foot that is down slides at {slip} m/s");
        assert!(deep < 0.012, "a sole {deep} under the ground");
        assert_eq!(w.trail.speed, Vec3::ZERO);
    }
}

#[test]
fn the_pace_of_a_brisk_walk_never_turns_into_a_run() {
    let mut w = Walk::new(false, 5, level);
    for i in 0..900 {
        // The player sets off, stops, and goes another way.
        let v = match i / 100 % 4 {
            0 => Vec2::new(0., 2.),
            1 => Vec2::ZERO,
            2 => Vec2::new(1.42, 1.42),
            _ => Vec2::new(-2., 0.),
        };
        w.go(v);
        assert_eq!(w.person.body.walker.running(), 0.);
    }
}

#[test]
fn each_shoe_stands_on_the_ground_that_is_under_it() {
    // A step runs along the middle, and a slope beyond it.
    fn ground(x: f32, z: f32) -> f32 {
        if x > 0. { 0.10 + 0.12 * z } else { 0. }
    }
    let mut w = Walk::new(false, 21, ground);
    let mut last = None;
    for _ in 0..180 {
        last = Some(w.step(Vec2::ZERO, 0., 3.6));
    }
    let f = last.unwrap();
    for (at, _, up) in f.feet {
        assert!(!up);
        let over = at.y - ground(at.x, at.z);
        assert!(
            (over - 0.085).abs() < 0.03,
            "an ankle {over} over the ground"
        );
    }
    assert!(f.feet[1].0.y - f.feet[0].0.y > 0.07);
}

/// Rises so many centimetres for every metre ahead.
fn slope<const N: i32>(_: f32, z: f32) -> f32 {
    z * N as f32 * 0.01
}

/// A path with ruts across it.
fn ruts(_: f32, z: f32) -> f32 {
    0.02 * (z * 14.).sin() + 0.015 * (z * 9. + 1.).cos()
}

type Ground = fn(f32, f32) -> f32;

#[test]
fn hips_ride_smoothly_whatever_the_ground_does() {
    let grounds: [(&str, f32, Ground); 8] = [
        ("level", 0., level),
        ("a rise of 15 %", 0.15, slope::<15>),
        ("a rise of 30 %", 0.30, slope::<30>),
        ("a rise of 40 %", 0.40, slope::<40>),
        ("a fall of 15 %", -0.15, slope::<-15>),
        ("a fall of 30 %", -0.30, slope::<-30>),
        ("a fall of 40 %", -0.40, slope::<-40>),
        ("ruts", 0., ruts),
    ];
    for (name, grade, ground) in grounds {
        for broad in [false, true] {
            for speed in [0.6, 1.2, 2.] {
                let mut w = Walk::new(broad, 5, ground);
                let run: Vec<Frame> = (0..600)
                    .map(|_| w.step(Vec2::new(0., speed), 0., 3.6))
                    .skip(240)
                    .collect();
                let over: Vec<f32> = run
                    .iter()
                    .map(|f| f.pelvis.y - grade * f.pelvis.z)
                    .collect();
                let jolt = over
                    .windows(3)
                    .map(|v| ((v[2] - 2. * v[1] + v[0]) / (DT * DT)).abs())
                    .fold(0., f32::max);
                let (low, high) = over
                    .iter()
                    .fold((9_f32, 0_f32), |(a, b), v| (a.min(*v), b.max(*v)));
                let under = run
                    .iter()
                    .flat_map(|f| f.soles.iter().flatten())
                    .map(|p| p.y - ground(p.x, p.z))
                    .fold(1., f32::min);
                let who = format!("{name}, {speed} m/s, broad {broad}");
                assert!(jolt < 30., "{who}: the hips jolt with {jolt} m/s2");
                // Ruts are hardly wider than a shoe is long: it lies across
                // them, and the body goes up and down with some of them.
                let (far, deep) = if name == "ruts" {
                    (0.12, 0.052)
                } else {
                    (0.06, 0.008)
                };
                assert!(
                    high - low < far,
                    "{who}: the hips go up and down {}",
                    high - low
                );
                assert!(under > -deep, "{who}: a sole {under} under the ground");
            }
        }
    }
}

#[test]
fn who_has_stood_about_for_long_keeps_the_feet_and_sets_off_well() {
    for (broad, seed) in [(false, 3), (true, 4), (false, 8), (true, 15)] {
        for wait in [1500, 1730, 1990] {
            let mut w = Walk::new(broad, seed, level);
            let run: Vec<Frame> = (0..wait + 120)
                .map(|i| w.step(Vec2::new(0., if i < wait { 0. } else { 1.4 }), 0., 8.))
                .collect();
            let (slip, deep) = slides(&run);
            let who = format!("broad {broad} seed {seed} after {wait}");
            assert!(
                slip < 0.35,
                "{who}: a foot that is down slides at {slip} m/s"
            );
            assert!(deep < 0.010, "{who}: a sole {deep} under the ground");
            assert!(jolt(&run) < 45., "{who}: the hips jolt with {}", jolt(&run));
        }
    }
}
