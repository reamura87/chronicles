//! Blood that runs over skin. It does what tears do (see `tears`), only
//! thicker: it gathers where it comes from until a drop is heavy enough, that
//! one goes down in fits and starts and leaves a wet track, the next one
//! follows the track quickly and pushes on beyond it, and at the edge of the
//! jaw it hangs a while and lets go.
use super::*;

/// A drop on the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bead {
    /// Millimetres from where it came out, and how big it is.
    pub at: f32,
    pub size: f32,
    speed: f32,
    hung: f32,
}

/// Smaller than this it stays where it is.
const STICKS: f32 = 0.95;

#[derive(Clone, Debug, Default)]
pub struct Rill {
    /// How far down it is wet.
    pub reach: f32,
    pub beads: [Bead; 2],
    /// How wet the track still is.
    pub fresh: f32,
    gathers: f32,
    born: u64,
}

impl Rill {
    /// Goes on by `dt` with as much as `feed` coming, 0 to 1, over a way that
    /// ends after `end` millimetres. Gives the size of a drop that lets go.
    pub fn step(&mut self, seed: u64, clock: f64, feed: f32, end: f32, dt: f32) -> Option<f32> {
        self.fresh += (f32::from(feed > 0.02) - self.fresh) * (1. - (-dt / 9.).exp());
        self.gathers += 2.3 * feed * dt;
        if self.gathers > 1. {
            self.born += 1;
            let size = 1.35 + 0.75 * unit(seed ^ self.born, 5);
            // One that is still there takes it up.
            let [a, b] = &mut self.beads;
            let near = [a.size, b.size].map(|s| s > 0.);
            match near {
                [false, _] => *a = Bead::new(size),
                [_, false] => *b = Bead::new(size),
                _ => {
                    let upper = if a.at < b.at { a } else { b };
                    upper.size = joined(upper.size, size);
                }
            }
            self.gathers -= 1.;
        }
        let mut falls = None;
        for (k, d) in self.beads.iter_mut().enumerate() {
            if d.size == 0. {
                continue;
            }
            if d.at >= end {
                d.speed = 0.;
                d.hung += dt;
                d.size = (d.size + (0.25 + 0.8 * feed) * dt).min(2.7);
                if d.hung > 0.5 + 1.3 * unit(seed ^ self.born, 9 + k as u64) {
                    falls = Some(d.size);
                    *d = Bead::default();
                }
                continue;
            }
            let dry = d.at >= self.reach - 0.5;
            let halts = 0.55 + 0.8 * wander(seed, 40 + k as u64, clock, 0.8);
            let pace = if dry && d.size < STICKS {
                0.
            } else {
                let much = (d.size / 1.6).powi(2) * halts.max(0.05);
                (if dry { 17. } else { 38. } * much).min(80.)
            };
            d.speed += (pace - d.speed) * (1. - (-6. * dt).exp());
            let by = d.speed * dt;
            d.at = (d.at + by).min(end);
            d.size -= by * if dry { 0.013 } else { -0.002 };
            self.reach = self.reach.max(d.at);
        }
        let [a, b] = &mut self.beads;
        if a.size > 0. && b.size > 0. && (a.at - b.at).abs() < 2.4 {
            a.size = joined(a.size, b.size);
            a.at = a.at.max(b.at);
            a.speed = a.speed.max(b.speed);
            *b = Bead::default();
        }
        falls
    }

    /// The two drops as the skin's shader takes them, in steps nobody sees.
    pub fn row(&self) -> Vec4 {
        let round = |v: f32| (v * 20.).round() / 20.;
        let [a, b] = self.beads.map(|d| [round(d.at), round(d.size)]);
        Vec4::new(a[0], a[1], b[0], b[1])
    }
}

impl Bead {
    fn new(size: f32) -> Self {
        Self {
            size,
            speed: 3.,
            ..default()
        }
    }
}

/// Two drops make one of as much.
fn joined(a: f32, b: f32) -> f32 {
    (a.powi(3) + b.powi(3)).cbrt().min(2.7)
}
