//! A bout with swords: the edge and the point get there when they should, the
//! guard is one, and nothing jerks when one thing breaks off for another.
use chronicles_motion::{
    act::Act,
    bone,
    gait::Way,
    marks::{Marks, Plain},
    person::{Ask, Doing, Person},
    rig::Skeleton,
    sword,
};
use glam::Vec3;

const DT: f32 = 1. / 60.;

struct Seen {
    t: f32,
    grip: Vec3,
    up: Vec3,
    edge: Vec3,
    chest: Vec3,
}

impl Seen {
    fn point(&self) -> Vec3 {
        self.grip + self.up * 0.82
    }
}

/// Plays acts one after another, each from its moment on.
fn plays(all: &[(f32, Act)], broad: bool, seconds: f32, speed: f32) -> Vec<Seen> {
    let level = |_: f32, _: f32| 0.;
    let way = |t: f32| Way {
        dt: DT,
        root: Vec3::Z * speed * t,
        facing: 0.,
        scale: 1.,
        ground: &level,
    };
    let s = Skeleton::plain(broad);
    let marks = Marks::measure(&s, &Plain { broad });
    let mut p = Person::new(s.clone(), marks, 7, &way(0.));
    (0..(seconds / DT) as usize)
        .map(|i| {
            let t = i as f32 * DT;
            let k = all.iter().rposition(|a| a.0 <= t);
            let act = k.map(|k| Doing {
                act: all[k].1,
                own: 7,
                seed: 1,
                strength: 1.,
                age: t - all[k].0,
                turn: k as u32 + 1,
            });
            let look = Some(Vec3::new(0., 1.5, 1.7 + speed * t));
            p.step(
                way(t),
                &Ask {
                    act,
                    look,
                    ..Ask::default()
                },
            );
            let hand = &p.joints().all[bone::of(0, bone::HAND)];
            let palm = &s.palm[0];
            let up = (hand.turn * (palm.along * sword::LIES[0] + palm.thumb * sword::LIES[1]))
                .normalize();
            Seen {
                t,
                grip: hand.at + hand.turn * (palm.along * 0.068 + palm.face * 0.018),
                up,
                edge: (hand.turn * palm.along).reject_from(up).normalize(),
                chest: p.joints().all[bone::CHEST].at,
            }
        })
        .collect()
}

fn when(run: &[Seen], t: f32) -> &Seen {
    run.iter()
        .min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs()))
        .unwrap()
}

#[test]
fn the_blade_is_there_when_it_hurts() {
    for broad in [false, true] {
        for act in [Act::Slash, Act::Backslash, Act::Thrust] {
            let [hit, ends] = sword::times(act).unwrap();
            let run = plays(&[(0., Act::Guard), (2., act)], broad, 4., 0.);
            let s = when(&run, 2. + hit);
            let p = s.point();
            assert!(p.z > 1.15, "{act:?}: {p} reaches nobody");
            assert!((0.95..1.65).contains(&p.y), "{act:?}: {p}");
            assert!(p.x.abs() < 0.45, "{act:?}: {p}");
            if act != Act::Thrust {
                let next = when(&run, 2. + hit + DT).point();
                let way = (next - p).normalize();
                let leads = s.edge.dot(way);
                assert!(leads > 0.5, "{act:?}: flat, {leads}");
                let speed = (next - p).length() / DT;
                assert!(speed > 6., "{act:?}: {speed} m/s cuts nothing");
            }
            // And it is over when it is said to be.
            let guard = when(&run, 1.9);
            let back = when(&run, 2. + ends + 0.25);
            assert!(back.point().distance(guard.point()) < 0.16, "{act:?}");
        }
    }
}

#[test]
fn the_guard_points_at_the_other_one_and_the_ward_covers() {
    let run = plays(&[(0., Act::Guard), (2., Act::Parry)], true, 3., 0.);
    let guard = when(&run, 1.9);
    assert!(guard.up.z > 0.5 && guard.up.y > 0.4, "{}", guard.up);
    assert!(guard.point().x.abs() < 0.28, "{}", guard.point());
    let ward = when(&run, 2. + sword::WARDS + 0.07);
    assert!(ward.up.y > 0.6 && ward.grip.z > 0.25, "{}", ward.up);
    assert!(ward.point().x < ward.grip.x - 0.1, "it is not across");
}

#[test]
fn it_goes_over_without_a_jerk_and_on_foot_as_well() {
    let bout = [
        (0.2, Act::DrawSword),
        (1.1, Act::Guard),
        (1.8, Act::Slash),
        (2.30, Act::Rebound),
        (3.1, Act::Guard),
        (3.4, Act::Parry),
        (3.7, Act::Deflect),
        (4.1, Act::Thrust),
        (5.0, Act::Backslash),
        (5.25, Act::Reel),
        (6.1, Act::Guard),
        (6.8, Act::Sheathe),
    ];
    for speed in [0., 0.9] {
        let run = plays(&bout, true, 8.2, speed);
        for w in run[5..].windows(3) {
            let at = |s: &Seen| s.grip - Vec3::Z * speed * s.t;
            let v = (at(&w[1]) - at(&w[0])) / DT;
            // The quickest there is: thrown back by another blade.
            assert!(v.length() < 10.5, "at {}: {v}", w[1].t);
            let a = (at(&w[2]) - 2. * at(&w[1]) + at(&w[0])) / (DT * DT);
            assert!(a.length() < 480., "at {}: {a}", w[1].t);
            let turns = w[0].up.angle_between(w[1].up) / DT;
            assert!(turns < 28., "at {}: {turns}", w[1].t);
            // The arm is never thrown through the own body.
            assert!(w[1].grip.distance(w[1].chest) > 0.12, "at {}", w[1].t);
        }
    }
}
