//! Blood on the ground. It is poured onto a small field of cells and goes
//! wherever the ground lets it: out to all sides where that is level, and
//! downhill where it is not. A film as thick as a coin stays where it was.
//! What is seen is the outline of the wet cells, drawn as one smooth sheet.
//! Where water is near a thread of it finds its way there.
use super::*;

/// Cells on a side, and how wide one is, in metres.
const N: usize = 54;
const CELL: f32 = 0.042;
/// Below this depth nothing is seen of it.
const SHOWN: f32 = 0.0009;
/// Water farther away than this is never reached.
const REACH: f32 = 7.;
/// How deep water must be to carry it away.
const WADES: f32 = 0.06;

/// The ground under a place, and how deep the water is there.
pub(super) type Ground<'a> = &'a dyn Fn(Vec2) -> (f32, f32);

pub(super) struct Pool {
    corner: Vec2,
    deep: Vec<f32>,
    /// The height of the ground, once somebody has asked, and whether there
    /// is water on it.
    floor: Vec<Option<(f32, bool)>>,
    film: Vec<f32>,
    pub age: f32,
    /// Cubic metres poured into it, and what has gone into water since it was
    /// last asked for.
    pub volume: f32,
    pub lost: f32,
    /// Where that was.
    pub shore: Vec2,
    moves: bool,
    pub thread: Option<Thread>,
    sought: bool,
}

/// A thread of blood on its way to the water.
pub(super) struct Thread {
    pub path: Vec<Vec3>,
    /// How far along it has come, in metres.
    pub reach: f32,
}

impl Thread {
    /// Looks for water near `from`, and for a way there that goes downhill.
    fn seek(from: Vec2, seed: u64, ground: Ground) -> Option<Self> {
        let high = ground(from).0;
        let mut best: Option<(f32, Vec2)> = None;
        for k in 0..32 {
            let way = Vec2::from_angle(TAU * k as f32 / 32.);
            for i in 1..=(REACH / 0.35) as usize {
                let far = 0.35 * i as f32;
                if best.is_some_and(|b| b.0 <= far) {
                    break;
                }
                let at = from + way * far;
                let (floor, water) = ground(at);
                if water > WADES && floor < high {
                    best = Some((far, at));
                    break;
                }
            }
        }
        let goal = best?.1;
        let mut path = vec![from];
        let mut p = from;
        let step = 0.11;
        for i in 0..160 {
            let h = |d: Vec2| ground(p + d).0;
            let slope = Vec2::new(
                h(Vec2::X * 0.12) - h(Vec2::X * -0.12),
                h(Vec2::Y * 0.12) - h(Vec2::Y * -0.12),
            ) / 0.24;
            let to = (goal - p).normalize_or(Vec2::X);
            let own = 0.55 * wander(seed, 5, f64::from(i), 0.31);
            let way = (to + to.perp() * own - slope * 1.4).normalize_or(to);
            p += way * step;
            path.push(p);
            if ground(p).1 > WADES {
                break;
            }
        }
        (ground(p).1 > WADES).then(|| Self {
            path: path
                .into_iter()
                .map(|p| Vec3::new(p.x, ground(p).0, p.y))
                .collect(),
            reach: 0.,
        })
    }

    pub fn long(&self) -> f32 {
        self.path.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    /// Where it meets the water, once it does.
    pub fn arrived(&self) -> Option<Vec3> {
        (self.reach >= self.long()).then(|| *self.path.last().expect("a way has an end"))
    }

    fn draw(&self, out: &mut Sheet, seed: u64) {
        let mut far = 0.;
        let mut before: Option<[u32; 3]> = None;
        for (i, p) in self.path.iter().enumerate() {
            if i > 0 {
                far += p.distance(self.path[i - 1]);
            }
            if far > self.reach + 0.11 {
                break;
            }
            let next = self.path[(i + 1).min(self.path.len() - 1)];
            let last = self.path[i.saturating_sub(1)];
            let along = (next - last).with_y(0.).normalize_or(Vec3::X);
            let side = Vec3::Y.cross(along);
            let own = 0.5 + 0.5 * wander(seed, 9, f64::from(far), 5.3);
            // It narrows to its head, which is round.
            let head = ((self.reach + 0.05 - far) / 0.16).clamp(0., 1.).sqrt();
            let wide = (0.016 + 0.022 * own) * head;
            let row = [-1., 0., 1.].map(|s: f32| {
                let up = 0.0025 + 0.0035 * (1. - s * s) * head;
                let n = (Vec3::Y + side * s * 0.55).normalize();
                let tint = EDGE.lerp(DEEP, 0.75 * (1. - s * s));
                out.point(*p + side * s * wide + Vec3::Y * up, n, tint)
            });
            if let Some(old) = before {
                for k in 0..2 {
                    out.quad([old[k], old[k + 1], row[k + 1], row[k]]);
                }
            }
            before = Some(row);
        }
    }
}

/// Thin blood lets the ground shine through; deep blood is nearly black.
const EDGE: Vec3 = Vec3::new(0.150, 0.0065, 0.0055);
const DEEP: Vec3 = Vec3::new(0.030, 0.0012, 0.0014);

/// A mesh in the making.
#[derive(Default)]
pub(super) struct Sheet {
    at: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    tint: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Sheet {
    pub fn point(&mut self, at: Vec3, n: Vec3, tint: Vec3) -> u32 {
        self.at.push(at.into());
        self.normal.push(n.into());
        self.tint.push(tint.extend(1.).into());
        self.at.len() as u32 - 1
    }

    /// Four points round a face that is seen from above.
    fn quad(&mut self, q: [u32; 4]) {
        self.face(&q);
    }

    pub fn face(&mut self, ring: &[u32]) {
        for k in 1..ring.len().max(1) - 1 {
            let mut t = [ring[0], ring[k], ring[k + 1]];
            let [a, b, c] = t.map(|i| Vec3::from(self.at[i as usize]));
            if (b - a).cross(c - a).y < 0. {
                t.swap(1, 2);
            }
            self.index.extend(t);
        }
    }

    pub fn mesh(self) -> Mesh {
        use bevy::render::{mesh::Indices, render_resource::PrimitiveTopology};
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.tint)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

impl Pool {
    pub fn new(at: Vec2, seed: u64) -> Self {
        let corner = at - Vec2::splat(0.5 * N as f32 * CELL);
        let film = (0..N * N)
            .map(|k| {
                let (x, z) = ((k % N) as f64, (k / N) as f64);
                // Tufts and stones hold it back here and there.
                let own = wander(seed, 1, x + 0.6 * z, 0.21) + wander(seed, 2, z - 0.5 * x, 0.19);
                (0.0023 + 0.0010 * own).max(0.0010)
            })
            .collect();
        Self {
            corner,
            deep: vec![0.; N * N],
            floor: vec![None; N * N],
            film,
            age: 0.,
            volume: 0.,
            lost: 0.,
            shore: at,
            moves: false,
            thread: None,
            sought: false,
        }
    }

    fn slot(&self, at: Vec2) -> Option<(usize, usize)> {
        let q = (at - self.corner) / CELL;
        let on = |v: f32| (v >= 0. && v < N as f32).then_some(v as usize);
        on(q.x).zip(on(q.y))
    }

    fn middle(&self, x: usize, z: usize) -> Vec2 {
        self.corner + (Vec2::new(x as f32, z as f32) + 0.5) * CELL
    }

    /// Whether what is spilt at `at` still belongs to it.
    pub fn holds(&self, at: Vec2) -> bool {
        self.slot(at)
            .is_some_and(|(x, z)| x.min(z) > 9 && x.max(z) < N - 9)
    }

    /// How deep it is at a place.
    pub fn depth(&self, at: Vec2) -> f32 {
        self.slot(at).map_or(0., |(x, z)| self.deep[z * N + x])
    }

    fn ground(&mut self, k: usize, ground: Ground) -> (f32, bool) {
        if let Some(f) = self.floor[k] {
            return f;
        }
        let (h, w) = ground(self.middle(k % N, k / N));
        *self.floor[k].insert((h, w > WADES))
    }

    pub fn pour(&mut self, at: Vec2, volume: f32) {
        let Some((x, z)) = self.slot(at) else { return };
        self.volume += volume;
        let deep = volume / (5. * CELL * CELL);
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (i, j) = (x as i32 + dx, z as i32 + dz);
            if (0..N as i32).contains(&i) && (0..N as i32).contains(&j) {
                self.deep[j as usize * N + i as usize] += deep;
            }
        }
        self.moves = true;
    }

    /// Lets it run for a tenth of a second. Whether it looks any different.
    pub fn runs(&mut self, seed: u64, ground: Ground) -> bool {
        self.age += 0.1;
        let mut changed = false;
        if let Some(t) = &mut self.thread
            && t.arrived().is_none()
        {
            // The less there is behind it the slower it goes.
            t.reach += 0.1 * 0.26 * (self.volume / 0.0009).clamp(0.25, 1.);
            changed = true;
        }
        if !self.sought && self.volume > 0.00030 {
            self.sought = true;
            let heart = self.corner + 0.5 * N as f32 * CELL;
            self.thread = Thread::seek(heart, seed, ground);
        }
        if !self.moves {
            return changed;
        }
        let mut most = 0_f32;
        for _ in 0..2 {
            let mut next = self.deep.clone();
            for k in 0..N * N {
                let d = self.deep[k];
                let over = d - self.film[k];
                if over <= 0. {
                    continue;
                }
                let (floor, water) = self.ground(k, ground);
                if water {
                    self.lost += d * CELL * CELL;
                    self.shore = self.middle(k % N, k / N);
                    next[k] -= d;
                    continue;
                }
                let (x, z) = (k % N, k / N);
                let beside = [
                    (x > 0).then(|| k - 1),
                    (x + 1 < N).then_some(k + 1),
                    (z > 0).then(|| k - N),
                    (z + 1 < N).then_some(k + N),
                ];
                for n in beside.into_iter().flatten() {
                    let drop = floor + d - self.ground(n, ground).0 - self.deep[n];
                    let goes = (0.22 * over).min(0.22 * drop);
                    if goes > 0. {
                        next[k] -= goes;
                        next[n] += goes;
                        most = most.max(goes);
                    }
                }
            }
            self.deep = next;
        }
        self.moves = most > 6e-6;
        true
    }

    pub fn mesh(&mut self, seed: u64, ground: Ground) -> Mesh {
        let mut out = Sheet::default();
        // Softened once, so that no cell can be told from the next.
        let soft: Vec<f32> = (0..N * N)
            .map(|k| {
                let (x, z) = ((k % N) as i32, (k / N) as i32);
                let mut sum = 0.;
                for (dx, dz, w) in SOFT {
                    let (i, j) = (x + dx, z + dz);
                    if (0..N as i32).contains(&i) && (0..N as i32).contains(&j) {
                        sum += w * self.deep[j as usize * N + i as usize];
                    }
                }
                sum
            })
            .collect();
        for z in 0..N - 1 {
            for x in 0..N - 1 {
                let k = z * N + x;
                let ring = [k, k + 1, k + N + 1, k + N];
                let deep = ring.map(|k| soft[k]);
                if deep.iter().all(|d| *d <= SHOWN) {
                    continue;
                }
                let high = ring.map(|k| self.ground(k, ground).0);
                let here = ring.map(|k| self.middle(k % N, k / N));
                let fall = Vec3::new(
                    high[0] + high[3] - high[1] - high[2],
                    2. * CELL,
                    high[0] + high[1] - high[2] - high[3],
                );
                let slope = Vec3::new(
                    deep[0] + deep[3] - deep[1] - deep[2],
                    0.,
                    deep[0] + deep[1] - deep[2] - deep[3],
                );
                // The rim of a drop stands up round and catches the light.
                let n = (fall.normalize() + slope * 34.).normalize();
                let mut face = Vec::with_capacity(6);
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    let at = |t: f32| {
                        let p = here[i].lerp(here[j], t);
                        Vec3::new(p.x, high[i] + (high[j] - high[i]) * t, p.y)
                    };
                    if deep[i] > SHOWN {
                        let much = ((deep[i] - SHOWN) / 0.0035).min(1.);
                        let up = 0.0028 + 0.7 * deep[i].min(0.006);
                        let tint = EDGE.lerp(DEEP, much);
                        face.push(out.point(at(0.) + Vec3::Y * up, n, tint));
                    }
                    if (deep[i] > SHOWN) != (deep[j] > SHOWN) {
                        let t = (SHOWN - deep[i]) / (deep[j] - deep[i]);
                        let n = (n + slope * 60.).normalize();
                        face.push(out.point(at(t) + Vec3::Y * 0.0018, n, EDGE));
                    }
                }
                out.face(&face);
            }
        }
        if let Some(t) = &self.thread {
            t.draw(&mut out, seed);
        }
        if out.index.is_empty() {
            // A mesh of nothing cannot be drawn.
            let k = out.point(Vec3::NEG_Y * 50., Vec3::Y, EDGE);
            out.index.extend([k; 3]);
        }
        out.mesh()
    }

    /// The wet part of it: square metres.
    #[cfg(test)]
    pub fn area(&self) -> f32 {
        self.deep.iter().filter(|d| **d > SHOWN).count() as f32 * CELL * CELL
    }

    #[cfg(test)]
    pub fn left(&self) -> f32 {
        self.deep.iter().sum::<f32>() * CELL * CELL
    }

    /// Where the middle of it lies.
    #[cfg(test)]
    pub fn heart(&self) -> Vec2 {
        let sum: f32 = self.deep.iter().sum();
        let at = self.deep.iter().enumerate();
        at.map(|(k, d)| self.middle(k % N, k / N) * *d)
            .sum::<Vec2>()
            / sum
    }
}

const SOFT: [(i32, i32, f32); 9] = [
    (0, 0, 0.25),
    (1, 0, 0.125),
    (-1, 0, 0.125),
    (0, 1, 0.125),
    (0, -1, 0.125),
    (1, 1, 0.0625),
    (1, -1, 0.0625),
    (-1, 1, 0.0625),
    (-1, -1, 0.0625),
];
