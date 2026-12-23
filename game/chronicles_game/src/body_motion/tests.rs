use super::*;
use chronicles_motion::{act::Act, person::Doing};

const DT: f32 = 1. / 60.;

fn people() -> [Profile; 3] {
    let all = profile::generate(preview_engine(true).world(), profile::SEED);
    [0, 1, 2].map(|i| all[&direct::actor(i)])
}

fn doing(act: Act, seed: u64, age: f32) -> Ask {
    Ask {
        act: Some(Doing {
            act,
            own: 5,
            seed,
            strength: 0.9,
            age,
            turn: 1,
        }),
        look: Some(Vec3::new(0., 1.5, 1.2)),
        ..default()
    }
}

/// Walks forward, stands still, and does what is asked of it, frame by frame.
fn live(body: &mut Body, acts: &[Act], mut each: impl FnMut(&Body, f32)) {
    let mut at = body.place();
    let mut t = 0.;
    let mut go = |body: &mut Body, at: Place, ask: &Ask| {
        body.step(at, Travel::Afoot, DT, ask, &|_, _| 0.);
        t += DT;
        each(body, t);
    };
    for i in 0..240 {
        at.root.z += if i < 150 { 1.9 * DT } else { 0. };
        go(body, at, &Ask::default());
    }
    for (seed, act) in acts.iter().enumerate() {
        for i in 0..150 {
            go(body, at, &doing(*act, seed as u64, i as f32 * DT));
        }
        for _ in 0..50 {
            go(body, at, &Ask::default());
        }
    }
}

#[test]
fn the_skin_stays_whole_whatever_the_body_does() {
    for p in people() {
        let m = Part::Face.geometry(p);
        let rest = |i: usize| Vec3::from(m.xyz[i]);
        // How far an edge of it may be drawn out: least of all at the neck,
        // where the head goes over into the trunk.
        let mut edges = Vec::new();
        for t in m.indices.chunks_exact(3).step_by(5) {
            let (a, b) = (t[0] as usize, t[1] as usize);
            let neck = [a, b].into_iter().all(|i| {
                let v = rest(i);
                (1.44..1.54).contains(&v.y) && v.x.abs() < 0.08
            });
            edges.push((a, b, rest(a).distance(rest(b)), neck));
        }
        assert!(edges.iter().filter(|e| e.3).count() > 100);
        let mut worst = [(0_f32, 0., Vec3::ZERO); 2];
        let mut body = Body::new(p, &m, Vec3::ZERO);
        let acts = [Act::HideFace, Act::DoubleOver, Act::CrouchShy, Act::Stretch];
        let mut frame = 0;
        live(&mut body, &acts, |body, t| {
            frame += 1;
            if frame % 12 != 0 {
                return;
            }
            let joints: Vec<Mat4> = (0..bone::COUNT)
                .map(|b| body.joint(b).compute_matrix())
                .collect();
            let bent = |i: usize| -> Vec3 {
                let b = &m.blend[i];
                let of = b.bones.iter().zip(b.shares);
                of.map(|(b, w)| joints[usize::from(*b)].transform_point3(rest(i)) * w)
                    .sum()
            };
            for &(a, b, long, neck) in &edges {
                let more = bent(a).distance(bent(b)) - long;
                let w = &mut worst[usize::from(neck)];
                if more > w.0 {
                    *w = (more, t, rest(a));
                }
            }
        });
        println!("{} drawn out: {worst:?}", p.broad);
        assert!(worst[0].0 < 0.030, "{worst:?}");
        assert!(worst[1].0 < 0.006, "at the neck: {worst:?}");
    }
}

#[test]
fn the_skirt_hangs_over_the_legs_and_is_not_flung_up() {
    for p in people().into_iter().filter(|p| !p.broad) {
        let skin = Part::Face.geometry(p);
        let mut wool = Wool::sew(p, &Part::Waist.geometry(p));
        let mut body = Body::new(p, &skin, Vec3::ZERO);
        let (mut near, mut high, mut low) = ((f32::MAX, 0.), (0_f32, 0.), f32::MAX);
        live(
            &mut body,
            &[Act::DoubleOver, Act::Shrug, Act::Bow],
            |body, t| {
                let b = &body.person.body;
                let at = body.place();
                let way = Way {
                    dt: DT,
                    root: at.root,
                    facing: at.facing,
                    scale: at.scale,
                    ground: &|_, _| 0.,
                };
                wool.net.step(&b.skeleton, &b.marks, &b.joints, &way);
                for (v, rest) in wool.net.net().iter().zip(wool.net.at_rest()) {
                    // Below the belt, where it hangs.
                    if rest.y > 0.93 {
                        continue;
                    }
                    for side in [0, 1] {
                        let [hip, knee] =
                            [bone::THIGH, bone::KNEE].map(|j| b.joints.all[bone::of(side, j)].at);
                        let way = knee - hip;
                        let k = ((*v - hip).dot(way) / way.length_squared()).clamp(0., 1.);
                        let far = v.distance(hip + way * k);
                        if far < near.0 {
                            near = (far, t);
                        }
                    }
                    if v.y - rest.y > high.0 {
                        high = (v.y - rest.y, t);
                    }
                    low = low.min(v.y);
                }
            },
        );
        println!("skirt: nearest {near:?}, up by {high:?}, lowest {low}");
        assert!(near.0 > 0.050, "{near:?} from the bone of a leg");
        assert!(high.0 < 0.16, "flung up {high:?}");
        assert!(low > 0.45, "{low}");
    }
}

#[test]
fn hands_find_their_places_on_every_build() {
    let acts = [
        Act::HideFace,
        Act::CoverMouth,
        Act::HoldCheeks,
        Act::HandOnHeart,
        Act::HandsOnHips,
        Act::HoldBelly,
        Act::HugSelf,
    ];
    let mut builds = Vec::new();
    for p in people() {
        for limit in [0, 100] {
            let mut q = p;
            let mut v = q.sliders;
            for i in [
                profile::SHOULDERS,
                profile::CHEST,
                profile::BREAST,
                profile::WAIST,
                profile::HIPS,
                profile::MUSCLE,
            ] {
                v[i] = limit;
            }
            v[profile::ARMS] = 100 - limit;
            q.edit(v);
            builds.push(q);
        }
        builds.push(p.lived((70, 30)));
        builds.push(p.lived((-60, 85)));
    }
    // Limbs and shoulders at both ends of what the studio allows at once.
    let far = std::thread::scope(|scope| {
        let all = builds.into_iter().map(|p| {
            scope.spawn(move || {
                let skin = Part::Face.geometry(p);
                acts.map(|act| {
                    let mut body = Body::new(p, &skin, Vec3::ZERO);
                    let at = body.place();
                    let mut worst = (0_f32, 0.);
                    for i in 0..180 {
                        let t = i as f32 * DT;
                        body.step(at, Travel::Afoot, DT, &doing(act, 3, t), &|_, _| 0.);
                        let far = body.person.body.missed.into_iter().fold(0., f32::max);
                        if far > worst.0 {
                            worst = (far, t);
                        }
                    }
                    let who = (p.broad, p.weight, p.years, p.sliders[profile::SHOULDERS]);
                    (worst.0, worst.1, act, who)
                })
            })
        });
        let all: Vec<_> = all.collect();
        all.into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    let mut far = far;
    far.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (far, t, act, who) in &far[..16] {
        println!("{act:?} of {who:?}: {:.1} cm at {t:.2}", far * 100.);
    }
    // Half a palm, for a moment, on the oddest of them.
    assert!(far[0].0 < 0.055, "{:?}", far[0]);
}
