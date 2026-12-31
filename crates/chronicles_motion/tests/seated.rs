//! Riders stay in the saddle: feet in the stirrups, fists on the reins.
use chronicles_motion::{
    bone,
    gait::Way,
    marks::{Marks, Plain},
    person::{Ask, Person},
    rig::Skeleton,
    seat::Seat,
};
use glam::{Quat, Vec3};

const SADDLE: Vec3 = Vec3::new(0., 1.62, 0.);

fn seat(much: f32, bob: f32) -> Seat {
    Seat {
        at: SADDLE + Vec3::Y * bob,
        turn: Quat::from_rotation_x(0.06),
        feet: [-0.33, 0.33].map(|x| Vec3::new(x, 0.83 + bob, 0.13)),
        open: 0.55,
        fists: [-0.075, 0.075].map(|x| Some(Vec3::new(x, 1.80 + bob, 0.34))),
        reins: true,
        lean: 0.08,
        much: [much; 2],
    }
}

#[test]
fn whoever_mounts_comes_to_sit_with_feet_and_fists_in_their_places() {
    let ground = |_: f32, _: f32| 0.;
    let dt = 1. / 60.;
    let way = || Way {
        dt,
        root: Vec3::ZERO,
        facing: 0.,
        scale: 1.,
        ground: &ground,
    };
    let skeleton = Skeleton::plain(true);
    let marks = Marks::measure(&skeleton, &Plain { broad: true });
    let mut p = Person::new(skeleton, marks, 7, &way());
    let mut last: Option<Vec<Vec3>> = None;
    for i in 0..600 {
        let t = i as f32 * dt;
        let ask = Ask {
            seat: (t > 1.).then(|| seat(((t - 1.) / 0.5).min(1.), 0.02 * (t * 9.).sin())),
            ..Default::default()
        };
        p.step(way(), &ask);
        let all: Vec<Vec3> = p.joints().all.iter().map(|j| j.at).collect();
        if let Some(last) = &last {
            for (b, (a, c)) in last.iter().zip(&all).enumerate() {
                assert!(
                    a.distance(*c) / dt < 9.,
                    "bone {b} leaps {} at {t}",
                    a.distance(*c)
                );
            }
        }
        if t > 4. {
            let s = seat(1., 0.02 * (t * 9.).sin());
            assert!(all[bone::PELVIS].distance(s.at) < 0.02);
            for k in 0..2 {
                let ball = all[bone::of(k, bone::TOE)];
                assert!(ball.distance(s.feet[k]) < 0.09, "{ball} {}", s.feet[k]);
                let hand = all[bone::of(k, bone::HAND)];
                assert!(hand.distance(s.fists[k].unwrap()) < 0.13, "{hand}");
                let knee = all[bone::of(k, bone::KNEE)];
                assert!(knee.x * bone::sign(k) > 0.17 && knee.z > 0.12, "{knee}");
            }
        }
        last = Some(all);
    }
}
