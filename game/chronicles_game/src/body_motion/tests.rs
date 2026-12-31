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
        let waist = Part::Waist.geometry(p);
        let hem = waist.xyz.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
        let mut wool = Wool::sew(p, &waist);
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
        println!("skirt: nearest {near:?}, up by {high:?}, lowest {low} of {hem}");
        assert!(near.0 > 0.050, "{near:?} from the bone of a leg");
        assert!(high.0 < 0.16, "flung up {high:?}");
        // Skirts are cut to several lengths. One who bows lowers the hem.
        // A gown to the ankles, in the ages that wear them, stays off the
        // ground.
        let least = if hem < 0.3 { 0.01 } else { 0.1 };
        assert!(low > hem - 0.16 && low >= least, "{low} of {hem}");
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

/// Two who hold each other or kiss come together as closely as people do and
/// no closer, and nothing about it is sudden.
#[test]
fn two_who_embrace_or_kiss_meet_softly_and_do_not_sink_into_each_other() {
    use chronicles_motion::together::{Deed, Seen};
    let people = people();
    let deeds = [
        (Deed::Hug, 0.9, 0.),
        (Deed::Hug, 0.3, 0.),
        (Deed::Hug, 0.6, 0.9),
        (Deed::KissLips, 0.95, 0.),
        (Deed::KissLips, 0.5, 0.),
        (Deed::KissBrow, 0.8, 0.),
        (Deed::KissCheek, 0.5, 0.),
        (Deed::HighFive, 0.6, 0.),
        (Deed::Pinky, 0.7, 0.),
        (Deed::Flower, 0.8, 0.),
        (Deed::Avow, 0.8, 0.),
        (Deed::Ring, 0.9, 0.),
        (Deed::Vows, 0.9, 0.),
        (Deed::Dance, 0.8, 0.),
        (Deed::Foreheads, 0.9, 0.),
    ];
    let mut told = Vec::new();
    std::thread::scope(|scope| {
        let mut all = Vec::new();
        for (deed, warmth, comfort) in deeds {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                all.push(scope.spawn(move || {
                    let skins = [people[a], people[b]].map(|p| Part::Face.geometry(p));
                    let mut one = Body::new(people[a], &skins[0], Vec3::ZERO);
                    let mut two = Body::new(people[b], &skins[1], Vec3::Z);
                    let mut common = Common {
                        deed,
                        seed: 77 + a as u64,
                        age: 0.,
                        leave: None,
                        warmth,
                        comfort,
                        turn: 1,
                        hand: 0,
                        changed: f32::INFINITY,
                        limp: false,
                        resisted: false,
                        place: None,
                    };
                    let plan = Plan::new(&common, &one.seen(), &two.seen());
                    let [apart, _] = common.stance(&plan);
                    let mut gap = Spring::at(apart + deed.begins());
                    let (mut deep, mut near, mut jolt) = ((0_f32, 0., 0), f32::MAX, (0_f32, 0., 0));
                    let mut was: Vec<[Vec3; 3]> = Vec::new();
                    // They have been standing there for a while.
                    for (k, body) in [&mut one, &mut two].into_iter().enumerate() {
                        let side = k as f32 - 0.5;
                        let at = Place {
                            root: Vec3::Z * side * gap.x,
                            facing: std::f32::consts::PI * k as f32,
                            scale: people[[a, b][k]].scale(),
                        };
                        body.fresh = true;
                        for _ in 0..60 {
                            body.step(at, Travel::Afoot, DT, &Ask::default(), &|_, _| 0.);
                        }
                    }
                    for i in 0..(60. * (common.holds() + 3.)) as usize {
                        let [apart, aside] = common.stance(&plan);
                        let gap = gap.follow(apart, 0.85, 1., DT);
                        let at = [
                            Vec3::new(aside, 0., -0.5 * gap),
                            Vec3::new(-aside, 0., 0.5 * gap),
                        ];
                        let to = [0, 1].map(|k| Place {
                            root: at[k],
                            facing: std::f32::consts::PI * k as f32,
                            scale: people[[a, b][k]].scale(),
                        });
                        let looks = [0, 1].map(|k: usize| Ask {
                            look: Some([&one, &two][1 - k].at(bone::HEAD)),
                            ..default()
                        });
                        Body::both(
                            [&mut one, &mut two],
                            to,
                            [Travel::Afoot; 2],
                            DT,
                            [&looks[0], &looks[1]],
                            (&common, &plan),
                            &|_, _| 0.,
                        );
                        common.age += DT;
                        for (me, other) in [(&one, &two), (&two, &one)] {
                            let (at, who) = (me.place(), other.seen());
                            let seen = Seen::new(&who, at.root, at.facing, at.scale);
                            let all = &me.person.joints().all;
                            for k in 0..2 {
                                for part in [bone::ELBOW, bone::HAND] {
                                    let far = seen.depth(all[bone::of(k, part)].at);
                                    if far > deep.0 {
                                        deep = (far, common.age, bone::of(k, part));
                                    }
                                }
                            }
                        }
                        let mouth = |b: &Body| {
                            let m = &b.person.body.marks.mouth;
                            let (at, _) = m.now(&b.person.body.skeleton, b.person.joints());
                            b.place().point(at)
                        };
                        near = near.min(mouth(&one).distance(mouth(&two)));
                        let parts = [bone::PELVIS, bone::CHEST, bone::HEAD];
                        let hands = [0, 1].map(|k| bone::of(k, bone::HAND));
                        let now: Vec<Vec3> = [&one, &two]
                            .into_iter()
                            .flat_map(|b| parts.into_iter().chain(hands).map(|j| b.at(j)))
                            .collect();
                        if was.is_empty() {
                            was = now.iter().map(|p| [*p; 3]).collect();
                        }
                        for (j, (old, p)) in was.iter_mut().zip(now).enumerate() {
                            let push = ((p - old[2]) - (old[2] - old[1])) / (DT * DT);
                            if i > 2 && push.length() > jolt.0 {
                                jolt = (push.length(), common.age, j);
                            }
                            *old = [old[1], old[2], p];
                        }
                    }
                    (deed, warmth, (a, b), deep, near, jolt)
                }));
            }
        }
        told.extend(all.into_iter().map(|t| t.join().unwrap()));
    });
    for (deed, warmth, who, deep, near, jolt) in &told {
        println!(
            "{deed:?} {warmth} {who:?}: {:.1} cm deep at {:.2} s of {}, mouths {:.1} cm, {:.1} m/s² at {:.2} s of {}",
            deep.0 * 100.,
            deep.1,
            deep.2,
            near * 100.,
            jolt.0,
            jolt.1,
            jolt.2
        );
    }
    for (deed, warmth, who, deep, near, jolt) in told {
        let who = format!("{deed:?} {warmth} {who:?}");
        // A sleeve gives so much, for a moment.
        assert!(deep.0 < 0.085, "{who}: {deep:?} inside the other");
        assert!(jolt.0 < 62., "{who}: {jolt:?}");
        if deed == Deed::KissLips {
            assert!((0.0..0.016).contains(&near), "{who}: lips {near} m apart");
        }
    }
}

/// A kiss played through: how far the lips stay from where they belong while
/// it lasts, how far a nose, chin or brow gets into the other's head, and when.
fn kissed(who: [Profile; 2], mut common: Common, slope: f32) -> ((f32, f32), (f32, f32, usize)) {
    use chronicles_motion::together::{Deed, face};
    let skins = who.map(|p| Part::Face.geometry(p));
    let mut two = [0, 1].map(|k| Body::new(who[k], &skins[k], Vec3::Z * k as f32));
    let plan = Plan::new(&common, &two[0].seen(), &two[1].seen());
    let [apart, _] = common.stance(&plan);
    let mut gap = Spring::at(apart + common.deed.begins());
    let ground = |_: f32, z: f32| slope * z;
    let place = |k: usize, gap: f32, aside: f32| {
        let side = 2. * k as f32 - 1.;
        Place {
            root: Vec3::new(-side * aside, slope * side * 0.5 * gap, side * 0.5 * gap),
            facing: std::f32::consts::PI * k as f32,
            scale: who[k].scale(),
        }
    };
    for (k, body) in two.iter_mut().enumerate() {
        body.fresh = true;
        for _ in 0..60 {
            let at = place(k, gap.x, 0.);
            body.step(at, Travel::Afoot, DT, &Ask::default(), &ground);
        }
    }
    let (mut off, mut deep) = ((0_f32, 0.), (f32::MIN, 0., 0));
    for _ in 0..(60. * (common.holds() + 2.8)) as usize {
        let [apart, aside] = common.stance(&plan);
        let gap = gap.follow(apart, 0.85, 1., DT);
        let looks = [0, 1].map(|k: usize| Ask {
            look: Some(two[1 - k].at(bone::HEAD)),
            ..default()
        });
        let [one, other] = &mut two;
        Body::both(
            [one, other],
            [place(0, gap, aside), place(1, gap, aside)],
            [Travel::Afoot; 2],
            DT,
            [&looks[0], &looks[1]],
            (&common, &plan),
            &ground,
        );
        common.age += DT;
        let spot = |b: &Body, s: chronicles_motion::marks::Spot| {
            let (at, _) = s.now(&b.person.body.skeleton, b.person.joints());
            b.place().point(at)
        };
        let [one, other] = &two;
        let marks = [one, other].map(|b| &b.person.body.marks);
        let mouth = spot(one, marks[0].mouth);
        let to = match common.deed {
            Deed::KissLips => spot(other, marks[1].mouth).distance(mouth),
            Deed::KissBrow => spot(other, marks[1].brow).distance(mouth),
            _ => marks[1]
                .cheek
                .iter()
                .map(|c| spot(other, *c).distance(mouth))
                .fold(f32::MAX, f32::min),
        };
        // While the lips of the one who gives it are held out.
        if face(&common, 0).lips > 0.95 && to > off.0 {
            off = (to, common.age);
        }
        for (me, by) in [(one, other), (other, one)] {
            let m = &me.person.body.marks;
            let chin = m.mouth.by(0., -0.045, -0.004);
            for (k, s) in [m.nose, m.mouth, chin, m.brow].into_iter().enumerate() {
                let head = &by.person.joints().all[bone::HEAD];
                let b = &by.person.body;
                let mid = Vec3::new(0., b.marks.brow.at.y - 0.030, 0.004);
                let mid = by
                    .place()
                    .point(head.place(b.skeleton.rest[bone::HEAD], mid));
                let turn = Quat::from_rotation_y(by.place().facing) * head.turn;
                let size = Vec3::new(0.082, 0.120, 0.106) * by.place().scale;
                let r = (turn.inverse() * (spot(me, s) - mid) / size).length();
                let into = (1. - r) * size.x;
                if into > deep.0 {
                    deep = (into, common.parting(), k);
                }
            }
        }
    }
    (off, deep)
}

#[test]
fn a_kiss_lands_where_it_is_meant_whoever_is_taller() {
    use chronicles_motion::together::Deed;
    let people = people();
    let mut told = Vec::new();
    std::thread::scope(|scope| {
        let mut all = Vec::new();
        for deed in [Deed::Hug, Deed::KissLips, Deed::KissCheek, Deed::KissBrow] {
            for (a, b) in [(0, 1), (1, 0), (0, 2), (2, 1)] {
                for (up, slope) in [
                    (None, 0.),
                    (Some([100, 0]), 0.),
                    (Some([0, 100]), 0.),
                    (None, 0.10),
                    (None, -0.10),
                ] {
                    for warmth in [0.4, 0.95] {
                        all.push(scope.spawn(move || {
                            let mut who = [people[a], people[b]];
                            if let Some(tall) = up {
                                for (p, v) in who.iter_mut().zip(tall) {
                                    let mut s = p.sliders;
                                    s[9] = v;
                                    p.edit(s);
                                }
                            }
                            let common = Common {
                                deed,
                                seed: 77 + (7 * a + b) as u64,
                                age: 0.,
                                leave: None,
                                warmth,
                                comfort: 0.,
                                turn: 1,
                                hand: 0,
                                changed: f32::INFINITY,
                                limp: false,
                                resisted: false,
                                place: None,
                            };
                            let more = 100. * (who[0].scale() - who[1].scale());
                            let name = format!(
                                "{deed:?} {warmth} {:?} {more:+.0} % slope {slope}",
                                (a, b)
                            );
                            (name, kissed(who, common, slope))
                        }));
                    }
                }
            }
        }
        told.extend(all.into_iter().map(|t| t.join().unwrap()));
    });
    for (name, (off, deep)) in &told {
        // The lips are out before they are quite there.
        // A long nose keeps them a little farther from a brow.
        let most = if name.starts_with("KissLips") {
            0.013
        } else if name.starts_with("KissBrow") {
            0.034
        } else {
            0.030
        };
        assert!(
            off.0 < most,
            "{name}: {:.1} cm off at {:.2} s",
            100. * off.0,
            off.1
        );
        // A nose gives, and so does the cheek it lies against. Who hugs
        // somebody warmly leans in as far as what both wear lets them.
        let give = if name.starts_with("Hug") {
            0.033
        } else {
            0.028
        };
        assert!(
            deep.0 < give,
            "{name}: {:.1} cm deep at {:.2} s",
            100. * deep.0,
            deep.1
        );
    }
}

/// The blade goes in where it was meant to, whoever holds it and whoever has
/// it, and the hands that go to the wound find it.
#[test]
fn a_knife_finds_the_place_it_is_meant_for() {
    use chronicles_motion::ail::Place as Where;
    use chronicles_motion::together::{BLADE, Deed, Thrust, knife, wound};
    let people = people();
    let mut told = Vec::new();
    std::thread::scope(|scope| {
        let mut all = Vec::new();
        for place in Where::ALL.into_iter().filter(|p| *p != Where::Head) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                all.push(scope.spawn(move || {
                    let skins = [people[a], people[b]].map(|p| Part::Face.geometry(p));
                    let mut one = Body::new(people[a], &skins[0], Vec3::ZERO);
                    let mut two = Body::new(people[b], &skins[1], Vec3::Z);
                    let mut common = Common {
                        deed: Deed::Stab,
                        seed: 77 + a as u64,
                        age: 0.,
                        leave: None,
                        warmth: 0.,
                        comfort: 0.,
                        turn: 1,
                        hand: 0,
                        changed: f32::INFINITY,
                        limp: false,
                        resisted: false,
                        place: Some(place),
                    };
                    let plan = Plan::new(&common, &one.seen(), &two.seen());
                    let turned = plan.turned(&common);
                    let times = Thrust::of(&common);
                    let [apart, _] = common.stance(&plan);
                    let mut gap = Spring::at(apart + common.deed.begins());
                    let facing = |k: usize| std::f32::consts::PI * k as f32 + turned[k];
                    for (k, body) in [&mut one, &mut two].into_iter().enumerate() {
                        let at = Place {
                            root: Vec3::Z * (k as f32 - 0.5) * gap.x,
                            facing: facing(k),
                            scale: people[[a, b][k]].scale(),
                        };
                        body.fresh = true;
                        for _ in 0..60 {
                            body.step(at, Travel::Afoot, DT, &Ask::default(), &|_, _| 0.);
                        }
                    }
                    let (mut off, mut tip, mut jolt) = ((0_f32, 0.), (0_f32, 0.), (0_f32, 0., 0));
                    let mut early = f32::MAX;
                    let mut was: Vec<[Vec3; 3]> = Vec::new();
                    for i in 0..(60. * times.ends) as usize {
                        let [apart, aside] = common.stance(&plan);
                        let gap = gap.follow(apart, 0.85, 1., DT);
                        let at = [
                            Vec3::new(aside, 0., -0.5 * gap),
                            Vec3::new(-aside, 0., 0.5 * gap),
                        ];
                        let to = [0, 1].map(|k| Place {
                            root: at[k],
                            facing: facing(k),
                            scale: people[[a, b][k]].scale(),
                        });
                        let ask = Ask::default();
                        Body::both(
                            [&mut one, &mut two],
                            to,
                            [Travel::Afoot; 2],
                            DT,
                            [&ask, &ask],
                            (&common, &plan),
                            &|_, _| 0.,
                        );
                        common.age += DT;
                        let (at, way, _) = knife(&one.person.body.skeleton, one.person.joints());
                        let here = one.place();
                        let at = here.point(at);
                        let way = (here.point(way) - here.point(Vec3::ZERO)).normalize();
                        let body = &two.person.body;
                        let (hole, _) = wound(&body.skeleton, &body.marks, place)
                            .now(&body.skeleton, two.person.joints());
                        let hole = two.place().point(hole);
                        let beside = (hole - at).reject_from(way).length();
                        let past = (at + way * (0.055 + BLADE) - hole).dot(way);
                        let t = common.age;
                        if t > times.hit + 0.15 && t < times.pulls - 0.02 {
                            if beside > off.0 {
                                off = (beside, t);
                            }
                            if (past - 0.08).abs() > (tip.0 - 0.08).abs() || tip.1 == 0. {
                                tip = (past, t);
                            }
                        }
                        if t < times.goes {
                            early = early.min((at + way * 0.2).distance(hole));
                        }
                        let parts = [bone::PELVIS, bone::CHEST, bone::HEAD];
                        let hands = [0, 1].map(|k| bone::of(k, bone::HAND));
                        let now: Vec<Vec3> = [&one, &two]
                            .into_iter()
                            .flat_map(|b| parts.into_iter().chain(hands).map(|j| b.at(j)))
                            .collect();
                        if was.is_empty() {
                            was = now.iter().map(|p| [*p; 3]).collect();
                        }
                        for (j, (old, p)) in was.iter_mut().zip(now).enumerate() {
                            let push = ((p - old[2]) - (old[2] - old[1])) / (DT * DT);
                            if i > 2 && push.length() > jolt.0 {
                                jolt = (push.length(), t, j);
                            }
                            *old = [old[1], old[2], p];
                        }
                    }
                    (place, (a, b), off, tip, early, jolt, plan.apart)
                }));
            }
        }
        told.extend(all.into_iter().map(|t| t.join().unwrap()));
    });
    for (place, who, off, tip, early, jolt, apart) in &told {
        println!(
            "{place:?} {who:?} {apart:.2} m apart: {:.1} cm beside at {:.2} s, {:.1} cm in at {:.2} s, {:.0} cm off before, {:.0} m/s² at {:.2} s of {}",
            off.0 * 100.,
            off.1,
            tip.0 * 100.,
            tip.1,
            early * 100.,
            jolt.0,
            jolt.1,
            jolt.2
        );
    }
    for (place, who, off, tip, _, jolt, _) in told {
        assert!(off.0 < 0.045, "{place:?} {who:?}: {off:?} beside the place");
        assert!(
            (0.01..0.16).contains(&tip.0),
            "{place:?} {who:?}: {tip:?} deep"
        );
        assert!(jolt.0 < 250., "{place:?} {who:?}: {jolt:?}");
    }
}

#[test]
fn who_walks_round_a_corner_leans_into_it_and_looks_there_first() {
    for p in people() {
        let skin = Part::Face.geometry(p);
        // Whatever else they look at is the same whichever way it bends.
        let [left, right] = [1., -1.].map(|way| {
            let mut body = Body::new(p, &skin, Vec3::ZERO);
            let mut at = body.place();
            // The tilt of the back to the left, and how far the head is round.
            let mut round = Vec2::ZERO;
            for i in 0..420 {
                let turns = if i < 210 { 0. } else { 1.1 * way };
                at.facing += turns * DT;
                at.root += Quat::from_rotation_y(at.facing) * Vec3::Z * (1.5 * DT);
                body.step(at, Travel::Afoot, DT, &Ask::default(), &|_, _| 0.);
                let all = &body.person.body.joints.all;
                let up = all[bone::HEAD].at - all[bone::PELVIS].at;
                let front = all[bone::HEAD].turn * Vec3::Z;
                let now = Vec2::new(up.x.atan2(up.y), front.x.atan2(front.z));
                if i >= 300 {
                    round += now / 120.;
                }
            }
            round
        });
        let by = 0.5 * (left - right);
        println!("into the curve by {:.3}, the head by {:.3}", by.x, by.y);
        assert!((0.03..0.25).contains(&by.x), "leans {by:?}");
        assert!((0.08..0.6).contains(&by.y), "looks {by:?}");
    }
}

#[test]
fn whoever_stands_about_moves_and_never_jerks() {
    for p in people() {
        let skin = Part::Face.geometry(p);
        let mut body = Body::new(p, &skin, Vec3::ZERO);
        let at = body.place();
        let parts = [
            bone::HEAD,
            bone::CHEST,
            bone::of(0, bone::ARM),
            bone::of(1, bone::ARM),
        ];
        let look = |body: &Body| parts.map(|b| body.person.body.joints.all[b].turn);
        let (mut was, mut speed) = (look(&body), [0.; 4]);
        let (mut most, mut jerk, mut moved) = (0_f32, 0_f32, 0_u32);
        for i in 0..60 * 90 {
            body.step(at, Travel::Afoot, DT, &Ask::default(), &|_, _| 0.);
            let now = look(&body);
            for k in 0..4 {
                let v = now[k].angle_between(was[k]) / DT;
                // The first moments are the way into standing at all.
                if i > 120 {
                    jerk = jerk.max((v - speed[k]).abs() / DT);
                    most = most.max(v);
                }
                speed[k] = v;
            }
            moved += u32::from(speed[0].max(speed[1]) > 0.12);
            was = now;
        }
        println!("standing: up to {most:.2} rad/s, {jerk:.0} rad/s2, moves {moved} of 5400");
        assert!(most < 5., "{most} rad/s");
        assert!(jerk < 90., "{jerk} rad/s2");
        assert!(moved > 300, "only {moved}");
    }
}
