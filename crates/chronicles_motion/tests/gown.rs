//! A gown to the ankles on somebody who walks.
use chronicles_motion::{
    bone::{self, PELVIS},
    gait::Way,
    marks::{Marks, Plain},
    person::{Ask, Person},
    rig::Skeleton,
    skin::Blend,
    skirt::{DOWN, ROUND, Skirt},
};
use glam::Vec3;

const DT: f32 = 1. / 60.;

/// How far it is from `p` the way `out` points to the cloth.
fn through(net: &[Vec3], p: Vec3, out: Vec3) -> Option<f32> {
    let hit = |a: Vec3, b: Vec3, c: Vec3| {
        let (u, v) = (b - a, c - a);
        let n = out.cross(v);
        let k = u.dot(n);
        if k.abs() < 1e-9 {
            return None;
        }
        let x = (p - a).dot(n) / k;
        let q = (p - a).cross(u);
        let y = out.dot(q) / k;
        let far = v.dot(q) / k;
        (x >= 0. && y >= 0. && x + y <= 1. && far > -0.03).then_some(far)
    };
    let mut near: Option<f32> = None;
    for i in ROUND..ROUND * (DOWN - 1) {
        let (c, r) = (i % ROUND, i / ROUND);
        let at = |c: usize, r: usize| net[r * ROUND + c % ROUND];
        let [a, b, d, e] = [at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1)];
        for far in [hit(a, b, d), hit(b, e, d)].into_iter().flatten() {
            near = Some(near.map_or(far, |n| n.min(far)));
        }
    }
    near
}

#[test]
fn a_gown_falls_from_the_belt_over_the_thigh_that_swings_forward() {
    for speed in [1.3_f32, 1.9, 2.8] {
        let s = Skeleton::plain(false);
        let marks = Marks::measure(&s, &Plain { broad: false });
        let (top, hem) = (1.10_f32, 0.11_f32);
        let mut gown = Skirt::new(
            |u, v| {
                let y = top + (hem - top) * v;
                let [front, back, side] = marks.slice(y.max(0.90));
                let down = top - y;
                let (sin, cos) = (std::f32::consts::TAU * u).sin_cos();
                let flare = 0.012
                    + 0.075
                        * (down / 0.33)
                            .powf(1.15)
                            .min(1. + 0.55 * (down - 0.33).max(0.));
                let deep = (front - back) * 0.5 + flare;
                Vec3::new((side + flare) * sin, y, (front + back) * 0.5 + deep * cos)
            },
            |_| Blend {
                bones: [PELVIS as u16, 0, 0, 0],
                shares: [1., 0., 0., 0.],
            },
        );
        let level = |_: f32, _: f32| 0.;
        let mut root = Vec3::ZERO;
        let way = |root, dt| Way {
            dt,
            root,
            facing: 0.,
            scale: 1.,
            ground: &level,
        };
        let mut person = Person::new(s, marks, 5, &way(root, 0.));
        let (mut out, mut sum, mut n, mut near) = (0_f32, 0_f32, 0_f32, f32::MAX);
        let mut calf = 1_f32;
        for i in 0..300 {
            root.z += speed * DT * (i as f32 / 20.).min(1.);
            person.step(way(root, DT), &Ask::default());
            let b = &person.body;
            gown.step(&b.skeleton, &b.marks, &b.joints, &way(root, DT));
            if i < 120 {
                continue;
            }
            let at = |side, k| b.joints.all[bone::of(side, k)].at;
            for side in [0, 1] {
                let [hip, knee] = [bone::THIGH, bone::KNEE].map(|k| at(side, k));
                for p in &gown.net()[2 * ROUND..] {
                    let along = knee - hip;
                    let t = ((*p - hip).dot(along) / along.length_squared()).clamp(0., 1.);
                    near = near.min(p.distance(hip + along * t));
                }
            }
            for side in [0, 1] {
                let shin = b.joints.all[bone::of(side, bone::SHIN)];
                let foot = at(side, bone::FOOT);
                // How far the calf reaches back from the bone, from under the
                // knee down, on the finished body.
                for (k, flesh) in [0.060, 0.068, 0.071, 0.071, 0.067, 0.058, 0.047]
                    .into_iter()
                    .enumerate()
                {
                    let p = shin.at.lerp(foot, (k + 1) as f32 / 10.);
                    for a in [-0.4_f32, 0., 0.4] {
                        let out = shin.turn * Vec3::new(a.sin(), 0., -a.cos());
                        if let Some(far) = through(gown.net(), p, out) {
                            calf = calf.min(far - flesh);
                        }
                    }
                }
            }
            let [one, two] = [0, 1].map(|side| at(side, bone::KNEE));
            let knee = if one.z > two.z { one } else { two };
            // How far the front of the cloth stands out beyond a straight
            // line from the belt to the knee that holds it off.
            let front = |r: usize| {
                let row = &gown.net()[r * ROUND..(r + 1) * ROUND];
                row.iter()
                    .copied()
                    .max_by(|a, b| a.z.total_cmp(&b.z))
                    .unwrap()
            };
            let belt = front(1);
            for p in (2..DOWN).map(front) {
                if p.y > knee.y && knee.z > 0.12 {
                    let t = (belt.y - p.y) / (belt.y - knee.y);
                    let over = p.z - (belt.z + (knee.z + 0.08 - belt.z) * t);
                    out = out.max(over);
                    sum += over;
                    n += 1.;
                }
            }
        }
        let mean = sum / n;
        println!("at {speed} m/s: out {out:.3}, mean {mean:.3}, nearest {near:.3}, calf {calf:.3}");
        // A shelf at the height of the hips stood out 13 to 16 cm.
        assert!(out < 0.09 && mean < 0.025, "{speed}: {out}, {mean}");
        // Folds reach in by a good centimetre. With less room skin showed.
        assert!(calf > 0.012, "{speed}: the calf comes through, {calf}");
        assert!(near > 0.050, "{speed}: a thigh comes through, {near}");
    }
}
