//! How open to the light each point of the skin is: less under the chin, in
//! the sockets of the eyes, beside the nose, behind the ears and wherever one
//! limb lies close to another.
//!
//! Every quad of the cage is taken for a small disc that hides a part of the
//! sky from each point that faces it. That is measured once for a man and
//! once for a woman, on the body at rest, and goes into the colours of skin
//! and cloth. Nothing of it is left to do while the game runs.
use super::*;
use std::sync::LazyLock;

/// What is further off than this, in metres, hides nothing any more.
const REACH: f32 = 0.26;
/// How much of what is measured is painted. The lights of the scene cast
/// shadows of their own.
const MUCH: f32 = 0.80;

struct Disc {
    at: Vec3,
    n: Vec3,
    /// Its size over pi, which is the square of its radius.
    size: f32,
    arm: f32,
}

/// 1 where nothing hides the sky, for every point of a cage.
pub(super) fn open(at: &[Vec3], arms: &[f32], quads: &[[u16; 4]]) -> Vec<f32> {
    let mut normals = vec![Vec3::ZERO; at.len()];
    let mut discs: Vec<Disc> = quads
        .iter()
        .map(|q| {
            let q = q.map(usize::from);
            let [a, b, c, d] = q.map(|i| at[i]);
            let n = (c - a).cross(d - b) * 0.5;
            for i in q {
                normals[i] += n;
            }
            Disc {
                at: (a + b + c + d) * 0.25,
                n: n.normalize_or_zero(),
                size: n.length() / PI,
                arm: q.iter().map(|&i| arms[i]).sum::<f32>() * 0.25,
            }
        })
        .collect();
    // In order of height, so that each point only meets what is near it.
    discs.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
    let seen = |i: usize| {
        let (p, n) = (at[i], normals[i].normalize_or(Vec3::Z));
        let from = discs.partition_point(|d| d.at.y < p.y - REACH);
        let near = discs[from..].iter().take_while(|d| d.at.y < p.y + REACH);
        let hidden: f32 = near
            .map(|d| {
                let v = d.at - p;
                let far = v.length_squared();
                if !(1e-8..REACH * REACH).contains(&far) {
                    return 0.;
                }
                let r = far.sqrt();
                let faces = (n.dot(v) / r).max(0.) * (-d.n.dot(v) / r).max(0.);
                // Arms and legs move away from where they are at rest.
                let apart = (d.arm - arms[i]).abs();
                let legs = f32::from(p.y < 0.80 && d.at.x * p.x < 0.);
                let stays = (1. - 0.75 * apart) * (1. - 0.55 * legs);
                let fades = 1. - far / (REACH * REACH);
                d.size / (far + d.size) * faces * stays * fades
            })
            .sum();
        (1. - hidden).clamp(0.12, 1.)
    };
    let mut out = vec![1.; at.len()];
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 6));
    let share = at.len().div_ceil(workers);
    std::thread::scope(|scope| {
        for (k, part) in out.chunks_mut(share).enumerate() {
            let seen = &seen;
            scope.spawn(move || {
                for (j, v) in part.iter_mut().enumerate() {
                    *v = seen(k * share + j);
                }
            });
        }
    });
    out
}

/// What is left of the light on something of this colour. In a hollow it is
/// thrown to and fro and takes the colour on, so that skin there goes red
/// rather than grey.
pub(crate) fn tint(color: Vec3, open: f32) -> Vec3 {
    let open = 1. - MUCH * (1. - open);
    let back = color.clamp(Vec3::ZERO, Vec3::splat(0.92)) * (1. - open);
    color * open / (Vec3::ONE - back)
}

/// How open every point of the finished skin is, for a man or a woman, and
/// of the head's cage alone.
pub(crate) struct Openness {
    pub cage: Vec<f32>,
    pub skin: Vec<f32>,
}

pub(crate) fn openness(broad: bool) -> &'static Openness {
    static ALL: [LazyLock<Openness>; 2] = [
        LazyLock::new(|| skin::openness(false)),
        LazyLock::new(|| skin::openness(true)),
    ];
    &ALL[usize::from(broad)]
}

#[test]
fn it_is_darker_under_the_chin_and_between_the_legs_than_on_the_brow() {
    for broad in [false, true] {
        let all = openness(broad);
        assert!(all.skin.iter().all(|v| (0.05..=1.01).contains(v)));
        let at = |want: Vec3| skin::nearest(broad, want).map(|i| all.skin[i]).unwrap();
        let brow = at(Vec3::new(0., 1.665, 0.10));
        let chin = at(Vec3::new(0., 1.487, 0.045));
        // The deepest of the armpit.
        let pit = skin::places(broad)
            .iter()
            .zip(&all.skin)
            .filter(|(p, _)| {
                (0.11..0.20).contains(&p.x) && (1.20..1.38).contains(&p.y) && p.z.abs() < 0.06
            })
            .map(|(_, v)| *v)
            .fold(1., f32::min);
        let chest = at(Vec3::new(0.05, 1.30, 0.11));
        assert!(brow > 0.93, "{brow}");
        assert!(chin < brow - 0.12, "{chin} under {brow}");
        assert!(pit < chest - 0.12, "{pit} beside {chest}");
        // Most of a person is as light as before.
        let mean = all.skin.iter().sum::<f32>() / all.skin.len() as f32;
        assert!(mean > 0.80, "{mean}");
    }
}
