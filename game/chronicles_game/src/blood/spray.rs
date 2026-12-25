//! Blood that is thrown. When the blade goes in, a little of it comes back
//! along it; when it is torn out more is flung after it; and then the heart
//! throws it for a few beats. What flies is caught by whoever stands there,
//! and draws specks with tails on the ground.
use super::*;

/// Beats a second of a heart that is afraid.
const BEATS: f32 = 1.7;

/// How many drops a second a cut throws, and how hard, in metres a second.
pub fn thrown(c: &Cut, alive: bool, lies: bool) -> (f32, f32) {
    let Some(t) = c.out else {
        return if c.age < 0.10 { (520., 2.3) } else { (0., 0.) };
    };
    if t < 0.16 {
        return (720., 3.2);
    }
    let last = if c.inward { 6.5 } else { 3.5 };
    if !alive || t > last {
        return (0., 0.);
    }
    let left = 1. - t / last;
    let push = (TAU * BEATS * t).sin().max(0.).powi(3);
    let much = if lies { 0.35 } else { 1. };
    (260. * push * left * much, 0.5 + 1.1 * left * push)
}

/// One drop of it: which way it goes and how big it is. `out` is away from
/// the skin; `draw` gives numbers of its own.
pub fn drop(out: Vec3, hard: f32, draw: impl Fn(u64) -> f32) -> (Vec3, f32) {
    let side = out.any_orthonormal_vector();
    let turn = TAU * draw(0);
    // Most of it close to the middle, a few far out to the sides.
    let wide = 0.75 * draw(1).powf(1.6);
    let round = Quat::from_axis_angle(out, turn) * side;
    let way = (out + wide * round + 0.22 * Vec3::Y).normalize_or(out);
    // What is small is thrown furthest.
    let small = draw(2);
    let size = 0.0011 + 0.0034 * (1. - small).powi(3);
    (way * hard * (0.25 + 0.75 * small * draw(3).sqrt()), size)
}

/// What a burst of small drops leaves on the ground, thrown toward z: round
/// specks near by, drawn out ones with tails further off.
pub fn specks(seed: u64) -> Mesh {
    let mut out = Sheet::default();
    let tint = Vec3::new(0.105, 0.0042, 0.0040);
    let own = |k: u64, n: u64| unit(seed, 10 * k + n);
    for k in 0..15 {
        let far = own(k, 0).powf(1.4);
        let at = Vec3::new(
            0.10 * (own(k, 1) - 0.5) * (0.6 + far),
            0.,
            0.22 * far - 0.03,
        );
        let r = 0.0014 + 0.0055 * own(k, 2).powi(4);
        let tail = r * (1. + 5. * far * own(k, 3));
        let ring: Vec<u32> = (0..9)
            .map(|i| {
                let a = TAU * i as f32 / 9.;
                let (x, z) = (r * a.sin(), r * a.cos());
                let z = if z > 0. { z / r * tail } else { z };
                let n = (Vec3::Y + 0.7 * Vec3::new(x / r, 0., z / tail)).normalize();
                out.point(at + Vec3::new(x, 0., z), n, tint)
            })
            .collect();
        out.face(&ring);
    }
    out.mesh()
}

/// Whether something that flies has come to somebody: `spine` from the
/// pelvis to the neck.
pub fn caught(at: Vec3, spine: [Vec3; 2]) -> bool {
    let way = spine[1] - spine[0];
    let t = ((at - spine[0]).dot(way) / way.length_squared().max(1e-4)).clamp(0., 1.);
    at.distance(spine[0] + way * t) < 0.13
}
