//! Mane, forelock and tail: locks of long hair, each a flattened, tapering
//! length that falls from its root over what is beneath it.
use crate::{
    coat::Coat,
    flesh::Flesh,
    rig::*,
    shape::{Carried, Corner, Kind, Shape},
    signed, smooth, unit,
};
use glam::Vec3;

/// A lock through `line`, at most `wide` across, seen best from `out`.
fn lock(s: &mut Shape, line: &[(Vec3, Carried)], wide: f32, out: Vec3, tint: [Vec3; 2], seed: u64) {
    let n = line.len();
    let run: f32 = 0.6 * unit(seed, 90);
    let mut long = 0.;
    let rings: Vec<Vec<Corner>> = (0..n)
        .map(|i| {
            let t = i as f32 / (n - 1) as f32;
            let at = line[i].0;
            if i > 0 {
                long += at.distance(line[i - 1].0);
            }
            let u = (line[(i + 1).min(n - 1)].0 - line[i.saturating_sub(1)].0)
                .normalize_or(Vec3::NEG_Y);
            let face = out.reject_from(u).normalize_or(u.any_orthonormal_vector());
            let side = face.cross(u);
            // Full near the root, and out into a few hairs.
            let full = smooth(t * 7. + 0.35) * (1. - t).powf(0.55);
            let (a, b) = (wide * full.max(0.03), wide * 0.22 * full.max(0.03));
            let c = tint[0].lerp(tint[1], smooth(t * 1.25 - 0.1)) * (0.82 + 0.36 * unit(seed, 91));
            [(side, 1.), (face, 1.), (-side, 1.), (-face, 0.6)]
                .into_iter()
                .enumerate()
                .map(|(j, (d, open))| {
                    let r = if j % 2 == 0 { a } else { b };
                    Corner {
                        at: at + d * r,
                        normal: if j % 2 == 0 {
                            d * 0.55 + face * 0.75
                        } else {
                            d
                        },
                        on: Vec3::new(run, wide * (j as f32 - 1.5), long),
                        kind: Kind::Hair,
                        tint: c,
                        open: open * (0.62 + 0.38 * smooth(t * 3.)),
                        carried: line[i].1,
                    }
                })
                .collect()
        })
        .collect();
    s.rings(&rings, [false, false]);
}

/// The crest of the neck from the withers to the poll.
fn crest(flesh: &Flesh, t: f32) -> (Vec3, Vec3) {
    let line = [
        Vec3::new(0., 1.66, 0.30),
        Vec3::new(0., 1.78, 0.44),
        Vec3::new(0., 1.93, 0.60),
        Vec3::new(0., 2.03, 0.76),
        Vec3::new(0., 2.06, 0.89),
        Vec3::new(0., 2.06, 0.98),
    ];
    let s = t.clamp(0., 1.) * 4.999;
    let i = s as usize;
    let p = line[i].lerp(line[i + 1], s - i as f32);
    let (p, n) = flesh.cling(p);
    (Vec3::new(0., p.y, p.z), n)
}

/// `fine` is 1 for one that is near, and less for fewer, broader locks.
pub fn grow(flesh: &Flesh, coat: Coat, fine: f32) -> Shape {
    let mut s = Shape::default();
    let tint = coat.mane();
    let many = |n: f32| (n * fine).ceil().max(6.) as usize;
    let broad = fine.powf(-0.55);
    // The mane parts on the crest and falls to both sides, more to the right.
    let n = many(440.);
    for i in 0..n {
        let seed = 1000 + i as u64;
        let t = 0.02 + 0.96 * (i as f32 + 0.8 * unit(seed, 1)) / n as f32;
        let (root, up) = crest(flesh, t);
        let left = unit(seed, 2) < 0.42;
        let way = if left { 1. } else { -1. };
        let long = (0.27 + 0.10 * (t * 3.1).sin())
            * (0.72 + 0.45 * unit(seed, 3))
            * if left { 0.86 } else { 1. };
        let mut p = root + Vec3::X * way * 0.012 * unit(seed, 4) - up * 0.006;
        let mut u = (up * 0.42
            + Vec3::X * way * (0.55 + 0.4 * unit(seed, 5))
            + Vec3::Z * 0.25 * signed(seed, 6))
        .normalize();
        let steps = if fine > 0.6 { 8 } else { 5 };
        let lift = 0.004 + 0.015 * unit(seed, 7);
        let neck = flesh.carried(root);
        let part = if t < 0.36 {
            0
        } else if t < 0.70 {
            1
        } else {
            2
        };
        let mut line = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let f = k as f32 / steps as f32;
            line.push((
                p,
                Carried::mix(neck, Carried::by(MANE[part]), smooth(f * 1.15)),
            ));
            let wave = 0.10 * (f * 6. + 9. * unit(seed, 8)).sin();
            let down = Vec3::new(0., -1., 0.10 + wave + 0.12 * signed(seed, 9));
            u = u.lerp(down, 0.52).normalize();
            p += u * long / steps as f32;
            let d = flesh.far(p) - lift;
            if d < 0. {
                p -= flesh.normal(p, 0.01) * d;
            }
        }
        let wide = 0.0150 * broad * (0.7 + 0.6 * unit(seed, 10));
        lock(&mut s, &line, wide, Vec3::X * way, tint, seed);
    }
    // The forelock hangs between the ears and to either side of the face.
    let n = many(34.);
    for i in 0..n {
        let seed = 5000 + i as u64;
        let x = signed(seed, 1);
        let mut p = Vec3::new(0.020 * x, 1.985, 0.985);
        let (q, _) = flesh.cling(p);
        p = q;
        let long = 0.23 * (0.65 + 0.5 * unit(seed, 2));
        let mut u = Vec3::new(0.18 * x, 0.35, 0.95).normalize();
        let mut line = Vec::new();
        for k in 0..=7 {
            line.push((p, Carried::by(HEAD)));
            let f = k as f32 / 7.;
            u = u
                .lerp(
                    Vec3::new(0.16 * x + 0.05 * (f * 7. + x * 5.).sin(), -1., 0.32),
                    0.5,
                )
                .normalize();
            p += u * long / 7.;
            let d = flesh.far(p) - 0.006 - 0.008 * unit(seed, 3);
            if d < 0. {
                p -= flesh.normal(p, 0.008) * d;
            }
        }
        lock(&mut s, &line, 0.0100 * broad, Vec3::Z, tint, seed);
    }
    // The tail.
    let n = many(190.);
    for i in 0..n {
        let seed = 9000 + i as u64;
        let from = unit(seed, 1).powf(0.8);
        let round = std::f32::consts::TAU * unit(seed, 2);
        let mut at = rest(TAIL[0]).lerp(Vec3::new(0., 1.21, -1.015), from);
        at.z += 0.020 * (1. - from);
        let side = Vec3::new(round.sin(), 0., -round.cos());
        let low = 0.36 + 0.34 * unit(seed, 3).powi(2) + 0.10 * unit(seed, 4);
        let steps = if fine > 0.6 { 12 } else { 6 };
        let swell = 0.052 * (0.35 + 0.65 * unit(seed, 5).sqrt());
        let line: Vec<_> = (0..=steps)
            .map(|k| {
                let f = k as f32 / steps as f32;
                let y = at.y + (low - at.y) * f;
                let along = smooth(f * 2.4) * (1. - 0.55 * smooth(f * 1.3 - 0.35));
                let bow = -1.012 - 0.030 * smooth((1.25 - y) / 0.5);
                let z = crate::lerp(at.z, bow, smooth(f * 3.));
                let curl = 0.013 * (f * 8. + 6. * unit(seed, 6)).sin() * f;
                let p = Vec3::new(0., y, z) + side * (0.018 + swell * along) + Vec3::X * curl;
                (p, down_the_tail(y))
            })
            .collect();
        lock(
            &mut s,
            &line,
            0.0150 * broad * (0.7 + 0.6 * unit(seed, 7)),
            side,
            tint,
            seed,
        );
    }
    s
}

fn down_the_tail(y: f32) -> Carried {
    for w in TAIL.windows(2) {
        let (a, b) = (rest(w[0]).y, rest(w[1]).y);
        if y > b {
            let t = ((a - y) / (a - b)).clamp(0., 1.);
            return Carried::mix(Carried::by(w[0]), Carried::by(w[1]), smooth(t));
        }
    }
    Carried::by(TAIL[4])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A face that is wound the wrong way round is lit from behind.
    #[test]
    fn hair_and_tack_face_outwards() {
        let flesh = Flesh::new();
        let gear = |g| crate::tack::make(&flesh, g);
        for (what, s, least) in [
            // The back of a lock has the normals of its front, for softness.
            ("hair", grow(&flesh, Coat::White, 0.4), 0.7),
            ("saddle", gear(crate::tack::Gear::Saddle), 0.9),
            ("harness", gear(crate::tack::Gear::Harness), 0.9),
        ] {
            let at = |i: u32| Vec3::from(s.at[i as usize]);
            let up = |i: u32| Vec3::from(s.normal[i as usize]);
            let (mut out, mut all) = (0., 0.);
            for f in s.faces.chunks(3) {
                let n = (at(f[1]) - at(f[0])).cross(at(f[2]) - at(f[0]));
                all += n.length();
                if n.dot(up(f[0]) + up(f[1]) + up(f[2])) > 0. {
                    out += n.length();
                }
            }
            assert!(out > least * all, "{what}: {out} of {all}");
        }
    }
}
