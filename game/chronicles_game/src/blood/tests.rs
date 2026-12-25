use super::*;

fn settles(p: &mut Pool, ground: pool::Ground) {
    for _ in 0..1200 {
        p.runs(5, ground);
    }
}

#[test]
fn a_pool_spreads_and_keeps_what_was_spilt() {
    let flat = |_: Vec2| (0.2, 0.);
    let at = Vec2::new(3., -2.);
    let mut p = Pool::new(at, 5);
    let mut wide = Vec::new();
    for _ in 0..3 {
        for _ in 0..100 {
            p.pour(at, 0.0000045);
            p.runs(5, &flat);
        }
        wide.push(p.area());
    }
    settles(&mut p, &flat);
    let left = p.left();
    println!("{wide:?}, then {:.3} m², {left:.6} m³", p.area());
    assert!(wide[0] < wide[1] && wide[1] < wide[2]);
    assert!((left - 0.00135).abs() < 0.00003, "{left} is left of it");
    assert!((0.25..0.95).contains(&p.area()), "{} m²", p.area());
    assert!(p.heart().distance(at) < 0.12);
    assert!(p.thread.is_none(), "there is no water here");
}

#[test]
fn it_runs_downhill() {
    let slope = |p: Vec2| (0.12 * p.x, 0.);
    let mut p = Pool::new(Vec2::ZERO, 5);
    for _ in 0..200 {
        p.pour(Vec2::ZERO, 0.000004);
        p.runs(5, &slope);
    }
    settles(&mut p, &slope);
    assert!(p.heart().x < -0.15, "{}", p.heart());
}

#[test]
fn a_thread_of_it_finds_the_river() {
    // A bank with water below it from four metres on.
    let bank = |p: Vec2| {
        let floor = 0.5 - 0.15 * p.x;
        (floor, (0. - floor).max(0.))
    };
    let mut p = Pool::new(Vec2::ZERO, 9);
    let mut took = None;
    for i in 0..900 {
        if i < 300 {
            p.pour(Vec2::ZERO, 0.0000045);
        }
        p.runs(9, &bank);
        if let Some(end) = p.thread.as_ref().and_then(pool::Thread::arrived) {
            took = Some((0.1 * i as f32, end));
            break;
        }
    }
    let (t, end) = took.expect("it reaches the water");
    println!("in the water after {t:.0} s at {end:.2}");
    assert!((8. ..60.).contains(&t));
    assert!(end.x > 3.3 && bank(Vec2::new(end.x, end.z)).1 > 0.05);
    // Nothing of what is drawn is torn.
    use bevy::render::mesh::VertexAttributeValues::Float32x3;
    let mesh = p.mesh(9, &bank);
    let Some(Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
        panic!()
    };
    assert!(at.iter().flatten().all(|v| v.is_finite()));
}

#[test]
fn clouds_in_the_water_thin_out_and_never_grow_too_many() {
    let mut s = Spilt::default();
    for k in 0..60 {
        s.clouds(Vec2::X * 2. * k as f32, 0.5);
    }
    assert_eq!(s.murk.len(), PUFFS);
    let p = |age: f32, wide: f32| Puff {
        at: Vec2::ZERO,
        wide,
        much: 1.,
        age,
    };
    assert!(p(2., 0.3).shown() > p(20., 1.2).shown());
    assert_eq!(p(LASTS, 2.).shown(), 0.);
}

#[test]
fn a_stain_grows_and_runs_down_while_they_stand() {
    let cut = |age: f32| Cut {
        place: chronicles_motion::ail::Place::Belly,
        age,
        out: (age > 1.).then_some(age - 1.),
        inward: true,
    };
    let mut b = Bled::default();
    let mut wide = Vec::new();
    for i in 0..240 {
        b.step(&[cut(i as f32 / 30.)], 3, (true, false), 1. / 30.);
        if i % 80 == 79 {
            let s = b.stains(|_| Vec3::ZERO, 3);
            wide.push([s[0].w, s[1].x]);
        }
    }
    let reach = |b: &Bled| [0, 1, 2].map(|k| b.rills[k].reach);
    println!("{wide:?}, runs {:?} mouth {}", reach(&b), b.mouth);
    assert!(
        wide.windows(2)
            .all(|w| w[0][0] < w[1][0] && w[0][1] < w[1][1])
    );
    assert!(wide[2][0] < 0.17 && wide[2][1] > 0.25);
    let [corner, lip, cheek] = reach(&b);
    assert!(b.mouth > 0.4 && corner > 8. && lip > 4. && cheek == 0.);
    // Lying down it runs another way.
    let run = b.run[0];
    for i in 0..150 {
        b.step(&[cut(9. + i as f32 / 30.)], 3, (true, true), 1. / 30.);
    }
    assert_eq!(b.run[0], run);
    assert!(reach(&b)[2] > 8., "{:?}", reach(&b));
}

#[test]
fn it_runs_like_tears_and_falls_from_the_chin() {
    for seed in 0..12 {
        let mut r = Rill::default();
        let (mut fell, mut stood, mut most) = (0, 0, 0_f32);
        for i in 0..900 {
            let was = r.beads;
            let end = r.step(seed, f64::from(i) / 60., 0.8, 45., 1. / 60.);
            fell += u32::from(end.is_some());
            for (a, b) in was.iter().zip(&r.beads) {
                if a.size > 0. && b.size > 0. && b.at >= a.at {
                    most = most.max((b.at - a.at) * 60.);
                    stood += u32::from(b.at - a.at < 0.03);
                }
            }
            assert!(r.reach <= 45. && r.beads.iter().all(|b| b.size < 2.8));
        }
        assert!(r.reach == 45. && fell > 0, "{seed}: {} mm", r.reach);
        assert!(stood > 10 && most > 15., "{seed}: {stood}, {most} mm/s");
        // Nothing comes any more, and what is there stays or falls.
        let wet = r.fresh;
        for i in 0..900 {
            r.step(seed, f64::from(i) / 60., 0., 45., 1. / 60.);
        }
        assert!(r.fresh < 0.3 * wet);
    }
}

#[test]
fn it_is_thrown_at_the_blow_and_more_when_the_blade_comes_out() {
    let cut = |age: f32, out: Option<f32>| Cut {
        place: chronicles_motion::ail::Place::Belly,
        age,
        out,
        inward: true,
    };
    let thrown = |c: Cut| spray::thrown(&c, true, false).0;
    assert!(thrown(cut(0.05, None)) > 100. && thrown(cut(0.5, None)) == 0.);
    assert!(thrown(cut(1., Some(0.05))) > thrown(cut(0.05, None)));
    let beats = (0..40).map(|k| thrown(cut(2., Some(0.2 + 0.05 * k as f32))));
    let beats: Vec<f32> = beats.collect();
    assert!(beats.iter().any(|v| *v > 60.) && beats.iter().any(|v| *v < 1.));
    assert_eq!(spray::thrown(&cut(3., Some(1.)), false, true).0, 0.);
    for k in 0..400 {
        let (speed, size) = spray::drop(Vec3::Z, 3., |n| unit(k, n));
        assert!(speed.dot(Vec3::Z) > 0. && speed.length() < 3.2);
        assert!((0.001..0.005).contains(&size));
    }
}
