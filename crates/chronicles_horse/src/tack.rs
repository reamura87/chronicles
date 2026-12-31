//! What people put on a horse: a saddle and bridle to ride it, or a collar
//! and harness to have it draw something. Every strap is laid on the skin
//! itself, so it fits this horse and moves with what is under it.
use crate::{
    flesh::{EYE, Flesh},
    lerp,
    rig::*,
    shape::{Carried, Corner, Kind, Shape},
    signed, smooth, unit,
};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gear {
    /// To ride on.
    Saddle,
    /// To draw a wagon.
    Harness,
    /// The same with red leather, gilding and plumes.
    State,
}

const HIDE: Vec3 = Vec3::new(0.120, 0.052, 0.022);
const DARK: Vec3 = Vec3::new(0.050, 0.024, 0.013);
const IRON: Vec3 = Vec3::new(0.42, 0.41, 0.40);
const GOLD: Vec3 = Vec3::new(0.90, 0.62, 0.22);

struct Bench<'a> {
    flesh: &'a Flesh,
    s: Shape,
}

type Way = Vec<(Vec3, Vec3)>;

impl Bench<'_> {
    /// Along the skin from one place to the next, `over` above it.
    fn way(&self, to: &[Vec3], over: f32, step: f32) -> Way {
        let mut out = Way::new();
        for w in to.windows(2) {
            let n = (w[0].distance(w[1]) / step).ceil().max(1.) as usize;
            let last = out.is_empty();
            for i in usize::from(!last)..=n {
                let (p, up) = self.flesh.cling(w[0].lerp(w[1], i as f32 / n as f32));
                out.push((p + up * over, up));
            }
        }
        out
    }

    fn corner(&self, at: Vec3, normal: Vec3, on: Vec2, kind: Kind, tint: Vec3) -> Corner {
        Corner {
            at,
            normal,
            on: Vec3::new(0., on.y, on.x),
            kind,
            tint,
            open: 1.,
            carried: self.flesh.carried(at),
        }
    }

    /// A strap `w` wide and `t` thick along a way.
    fn strap(&mut self, way: &Way, w: f32, t: f32, kind: Kind, tint: Vec3, closed: bool) {
        let n = way.len();
        let mut run = 0.;
        let mut rows = Vec::with_capacity(n + 1);
        for i in 0..n + usize::from(closed) {
            let (p, up) = way[i % n];
            let before = if closed {
                way[(i + n - 1) % n].0
            } else {
                way[i.saturating_sub(1)].0
            };
            let after = if closed {
                way[(i + 1) % n].0
            } else {
                way[(i + 1).min(n - 1)].0
            };
            let u = (after - before).normalize_or(Vec3::Z);
            let side = up.cross(u).normalize_or(Vec3::X);
            let up = u.cross(side);
            run += if i > 0 {
                p.distance(way[(i - 1) % n].0)
            } else {
                0.
            };
            rows.push((p, side, up, run));
        }
        let (a, b) = (0.5 * w, t);
        // Top, both edges, and bottom, each with its own light.
        let faces: [[(f32, f32); 2]; 4] = [
            [(a, b), (-a, b)],
            [(-a, b), (-a, 0.)],
            [(-a, 0.), (a, 0.)],
            [(a, 0.), (a, b)],
        ];
        for (k, f) in faces.iter().enumerate() {
            let mut last: Option<[u32; 2]> = None;
            for &(p, side, up, run) in &rows {
                let normal = [up, -side, -up, side][k];
                let v = f.map(|(x, y)| {
                    let edge = if k == 0 { x / a } else { 1. };
                    let c = self.corner(
                        p + side * x + up * y,
                        normal
                            + if k == 0 {
                                side * 0.35 * edge
                            } else {
                                Vec3::ZERO
                            },
                        Vec2::new(run, x),
                        kind,
                        tint * if k == 0 { 1. } else { 0.7 },
                    );
                    self.s.push(c)
                });
                if let Some(l) = last {
                    self.s.quad([l[1], v[1], v[0], l[0]]);
                }
                last = Some(v);
            }
        }
    }

    /// A round piece through some points.
    fn tube(
        &mut self,
        line: &[(Vec3, f32)],
        sides: usize,
        kind: Kind,
        tint: Vec3,
        by: Option<Carried>,
    ) {
        let n = line.len();
        let ring = line[0].0.distance(line[n - 1].0) < 1e-4;
        let mut side = Vec3::Y;
        let mut run = 0.;
        let rings: Vec<Vec<Corner>> = (0..n)
            .map(|i| {
                let (p, r) = line[i];
                let before = if i > 0 {
                    line[i - 1].0
                } else if ring {
                    line[n - 2].0
                } else {
                    p
                };
                let after = if i + 1 < n {
                    line[i + 1].0
                } else if ring {
                    line[1].0
                } else {
                    p
                };
                let u = (after - before).normalize_or(Vec3::Z);
                side = side.reject_from(u).normalize_or(u.any_orthonormal_vector());
                let other = u.cross(side);
                run += p.distance(before);
                (0..sides)
                    .map(|j| {
                        let a = TAU * j as f32 / sides as f32;
                        let d = side * a.cos() + other * a.sin();
                        let mut c = self.corner(p + d * r, d, Vec2::new(run, a * r), kind, tint);
                        if let Some(by) = by {
                            c.carried = by;
                        }
                        c
                    })
                    .collect()
            })
            .collect();
        self.s.rings(&rings, [!ring, !ring]);
    }

    fn ring(&mut self, at: Vec3, a: Vec3, b: Vec3, r: f32, tint: Vec3, by: Option<Carried>) {
        let line: Vec<_> = (0..=16)
            .map(|i| {
                let w = TAU * i as f32 / 16.;
                (at + a * w.cos() + b * w.sin(), r)
            })
            .collect();
        self.tube(&line, 6, Kind::Metal, tint, by);
    }

    /// A buckle on a strap that runs along `u`.
    fn buckle(&mut self, p: Vec3, up: Vec3, u: Vec3, w: f32, tint: Vec3) {
        let (p, up) = (p + up * 0.004, up);
        let side = up.cross(u).normalize_or(Vec3::X);
        let (a, b) = (side * w * 0.62, u * w * 0.5);
        let line: Vec<_> = [a + b, b - a, -a - b, a - b, a + b]
            .map(|q| (p + q, 0.0028))
            .to_vec();
        self.tube(&line, 5, Kind::Metal, tint, None);
        self.tube(
            &[(p - a, 0.002), (p + a + up * 0.003, 0.002)],
            4,
            Kind::Metal,
            tint,
            None,
        );
    }

    /// Down the side from the spine at `z`, by the centimetre.
    fn side(&self, z: f32, way: f32, long: f32) -> Way {
        let mut p = self.flesh.cling(Vec3::new(0., 1.62, z)).0;
        p.x = 0.;
        let mut up = Vec3::Y;
        let mut out = vec![(p, up)];
        for _ in 0..(long / 0.02).ceil() as usize {
            let down = up.cross(Vec3::Z).normalize_or(Vec3::X) * way;
            let (mut q, n) = self.flesh.cling(p + down * 0.02);
            q.z = z;
            (p, up) = (q, n);
            out.push((p, up));
        }
        out
    }

    /// Something that lies over the back: `f` gives how high over the skin
    /// each place of it is, from the spine outwards and from front to back.
    #[allow(clippy::too_many_arguments)] // One saddler's pattern.
    fn drape(
        &mut self,
        z: [f32; 2],
        rows: usize,
        cols: usize,
        reach: impl Fn(f32) -> [f32; 2],
        over: impl Fn(f32, f32) -> f32,
        thick: f32,
        kind: Kind,
        tint: impl Fn(f32, f32) -> Vec3,
    ) {
        for way in [1., -1.] {
            let mut top = Vec::new();
            for i in 0..=rows {
                let v = i as f32 / rows as f32;
                let z = lerp(z[0], z[1], v);
                let [from, to] = reach(v);
                let line = self.side(z, way, to + 0.02);
                for j in 0..=cols {
                    let s = lerp(from, to, j as f32 / cols as f32);
                    let k = (s / 0.02).min(line.len() as f32 - 1.001);
                    let (a, b) = (line[k as usize], line[k as usize + 1]);
                    let f = k.fract();
                    let up = a.1.lerp(b.1, f).normalize_or(Vec3::Y);
                    top.push((a.0.lerp(b.0, f), up, s, v));
                }
            }
            let at = |i: usize, j: usize| i * (cols + 1) + j;
            let place = |k: usize, d: f32| {
                let (p, up, s, v) = top[k];
                p + up * (over(s, v) + d)
            };
            let mut skins = [Vec::new(), Vec::new()];
            for i in 0..=rows {
                for j in 0..=cols {
                    let k = at(i, j);
                    let du =
                        place(at((i + 1).min(rows), j), 0.) - place(at(i.saturating_sub(1), j), 0.);
                    let dv =
                        place(at(i, (j + 1).min(cols)), 0.) - place(at(i, j.saturating_sub(1)), 0.);
                    let mut n = dv.cross(du).normalize_or(top[k].1);
                    if n.dot(top[k].1) < 0. {
                        n = -n;
                    }
                    // The two halves meet at the spine without a seam.
                    if top[k].2 < 1e-3 {
                        n.x = 0.;
                    }
                    let (_, _, s, v) = top[k];
                    let on = Vec2::new(v * (z[1] - z[0]).abs(), s);
                    for (l, skin) in skins.iter_mut().enumerate() {
                        let d = if l == 0 { thick } else { 0. };
                        let normal = if l == 0 { n } else { -n };
                        let mut c = self.corner(place(k, d), normal, on, kind, tint(s, v));
                        c.carried = self.flesh.carried(top[k].0);
                        skin.push(self.s.push(c));
                    }
                }
            }
            // From front to back and from the spine outwards.
            let turn = (z[1] < z[0]) == (way > 0.);
            let mut quad =
                |v: [u32; 4]| self.s.quad(if turn { v } else { [v[3], v[2], v[1], v[0]] });
            for i in 0..rows {
                for j in 0..cols {
                    let v = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                    quad(v.map(|k| skins[0][k]));
                    let w = v.map(|k| skins[1][k]);
                    quad([w[3], w[2], w[1], w[0]]);
                }
            }
            // Its edge.
            let mut rim: Vec<usize> = (0..=cols).map(|j| at(0, j)).collect();
            rim.extend((1..=rows).map(|i| at(i, cols)));
            rim.extend((0..cols).rev().map(|j| at(rows, j)));
            for w in rim.windows(2) {
                quad([
                    skins[1][w[0]],
                    skins[1][w[1]],
                    skins[0][w[1]],
                    skins[0][w[0]],
                ]);
            }
        }
    }

    fn bridle(&mut self, hide: Vec3, metal: Vec3, blinkers: bool) {
        let head = Some(Carried::by(HEAD));
        for x in [1., -1.] {
            let f = |a: f32, b: f32, c: f32| Vec3::new(a * x, b, c);
            // Over the poll and down the cheek to the bit.
            let cheek = self.way(
                &[
                    f(0., 2.02, 0.935),
                    f(0.075, 1.915, 0.955),
                    f(0.105, 1.780, 1.035),
                    f(0.085, 1.640, 1.160),
                    f(0.066, 1.525, 1.240),
                ],
                0.0015,
                0.018,
            );
            self.strap(&cheek, 0.019, 0.004, Kind::Leather, hide, false);
            let at = cheek[cheek.len() * 3 / 5];
            self.buckle(at.0, at.1, Vec3::new(0., -0.8, 0.6), 0.021, metal);
            // The throat.
            let throat = self.way(
                &[
                    f(0.082, 1.900, 0.945),
                    f(0.090, 1.780, 0.935),
                    f(0., 1.690, 0.965),
                ],
                0.002,
                0.018,
            );
            self.strap(&throat, 0.014, 0.0035, Kind::Leather, hide, false);
            // Brow and nose, in halves.
            let brow = self.way(
                &[
                    f(0.090, 1.900, 0.975),
                    f(0.05, 1.935, 1.075),
                    f(0., 1.935, 1.095),
                ],
                0.003,
                0.014,
            );
            self.strap(&brow, 0.022, 0.004, Kind::Leather, hide * 1.15, false);
            for i in [1, 3, 5] {
                if let Some(&(p, up)) = brow.get(i) {
                    self.stud(p + up * 0.004, up, 0.006, metal);
                }
            }
            let nose = self.way(
                &[
                    f(0., 1.700, 1.275),
                    f(0.060, 1.670, 1.220),
                    f(0.070, 1.620, 1.140),
                    f(0., 1.555, 1.090),
                ],
                0.002,
                0.014,
            );
            self.strap(&nose, 0.021, 0.004, Kind::Leather, hide, false);
            let bit = BIT * Vec3::new(x, 1., 1.) + Vec3::X * 0.010 * x;
            self.ring(bit, Vec3::Y * 0.027, Vec3::Z * 0.027, 0.0038, metal, head);
            if blinkers {
                let e = EYE.0 * Vec3::new(x, 1., 1.);
                let (a, b) = (
                    Vec3::new(0.003 * x, 0.038, -0.026),
                    Vec3::new(0.013 * x, 0.020, 0.031),
                );
                let mid = e + Vec3::new(0.052 * x, 0.002, -0.002);
                let out = a.cross(b).normalize() * if a.cross(b).x * x > 0. { 1. } else { -1. };
                for (d, n) in [(0.004, out), (0., -out)] {
                    let v = [a + b, b - a, -a - b, a - b].map(|q| {
                        let mut c = self.corner(
                            mid + q + out * d,
                            n,
                            Vec2::new(q.y, q.z),
                            Kind::Leather,
                            hide,
                        );
                        c.carried = Carried::by(HEAD);
                        self.s.push(c)
                    });
                    let first = (a + b).cross(b - a);
                    self.s.quad(if first.dot(n) > 0. {
                        v
                    } else {
                        [v[3], v[2], v[1], v[0]]
                    });
                }
            }
        }
        // The bit goes through the mouth.
        let b = BIT + Vec3::X * 0.010;
        self.tube(
            &[
                (b, 0.006),
                (Vec3::new(0., b.y - 0.004, b.z), 0.0055),
                (b * Vec3::new(-1., 1., 1.), 0.006),
            ],
            6,
            Kind::Metal,
            metal,
            head,
        );
    }

    fn stud(&mut self, p: Vec3, up: Vec3, r: f32, tint: Vec3) {
        self.tube(
            &[
                (p - up * 0.002, r),
                (p + up * 0.002, r * 0.8),
                (p + up * 0.0035, r * 0.3),
            ],
            7,
            Kind::Metal,
            tint,
            None,
        );
    }

    fn saddle(&mut self) {
        // The cloth, with a woven border.
        let wool = Vec3::new(0.240, 0.032, 0.026);
        self.drape(
            [0.250, -0.330],
            18,
            14,
            |v| [0., 0.40 + 0.05 * smooth(v * 2. - 0.6)],
            |_, _| 0.004,
            0.006,
            Kind::Cloth,
            |s, v| {
                let edge = (0.42 - s).min(0.58 * v.min(1. - v));
                if (0.022..0.040).contains(&edge) {
                    Vec3::new(0.56, 0.40, 0.17)
                } else {
                    wool
                }
            },
        );
        // Flaps, then the seat over them, high before and behind.
        self.drape(
            [0.200, -0.085],
            10,
            12,
            |v| [0.10, 0.47 - 0.10 * (2. * v - 0.9).abs().powi(2)],
            |_, _| 0.011,
            0.007,
            Kind::Leather,
            |s, v| {
                if s > 0.44 || !(0.05..0.95).contains(&v) {
                    HIDE * 0.7
                } else {
                    HIDE
                }
            },
        );
        self.drape(
            [0.235, -0.265],
            26,
            12,
            |v| [0., 0.205 - 0.055 * (2. * v - 1.).abs().powi(3)],
            |s, v| {
                let mid = (1. - (s / 0.200).powi(2)).max(0.);
                let pommel = (-((v - 0.075) / 0.075).powi(2)).exp();
                let cantle = (-((v - 0.930) / 0.085).powi(2)).exp();
                0.018 + 0.026 * mid.sqrt() + mid * (0.072 * pommel + 0.082 * cantle)
            },
            0.012,
            Kind::Leather,
            |s, v| {
                let seam = (s - 0.115).abs() < 0.008 || !(0.10..0.88).contains(&v);
                if seam { DARK * 1.3 } else { HIDE * 1.25 }
            },
        );
        for x in [1., -1.] {
            // Girth, stirrup leather and iron.
            let girth: Vec<Vec3> = self
                .side(0.150, x, 0.80)
                .iter()
                .skip(17)
                .map(|w| w.0)
                .collect();
            let girth = self.way(&girth, 0.002, 0.03);
            self.strap(&girth, 0.075, 0.007, Kind::Leather, DARK, false);
            let top = self.side(0.060, x, 0.44);
            let mut line: Way = top
                .iter()
                .skip(9)
                .map(|w| (w.0 + w.1 * 0.021, w.1))
                .collect();
            let foot = Vec3::new(STIRRUP.x * x, STIRRUP.y + 0.150, STIRRUP.z);
            let (from, up) = line[line.len() - 1];
            for i in 1..=5 {
                line.push((
                    from.lerp(foot, i as f32 / 5.),
                    up.lerp(Vec3::X * x, i as f32 / 5.),
                ));
            }
            self.strap(&line, 0.028, 0.005, Kind::Leather, DARK * 1.2, false);
            let k = line.len() / 2;
            self.buckle(
                line[k].0 + line[k].1 * 0.003,
                line[k].1,
                Vec3::NEG_Y,
                0.030,
                IRON,
            );
            let by = Some(self.flesh.carried(from));
            let (w, h) = (Vec3::X * 0.061, 0.150);
            let base = foot - Vec3::Y * h;
            let mut bow = Vec::new();
            for i in 0..=14 {
                let a = std::f32::consts::PI * i as f32 / 14.;
                bow.push((
                    base + w * a.cos() + Vec3::Y * (h * a.sin().max(0.).powf(0.62)),
                    0.0046,
                ));
            }
            self.tube(&bow, 6, Kind::Metal, IRON, by);
            for z in [-0.020, 0.020] {
                let o = Vec3::Z * z;
                self.tube(
                    &[
                        (base - w + o * 0.3, 0.0045),
                        (base - w * 0.8 + o, 0.0045),
                        (base + w * 0.8 + o, 0.0045),
                        (base + w + o * 0.3, 0.0045),
                    ],
                    5,
                    Kind::Metal,
                    IRON,
                    by,
                );
            }
            // Across the breast.
            let breast = self.way(
                &[
                    Vec3::new(0.20 * x, 1.33, 0.20),
                    Vec3::new(0.24 * x, 1.24, 0.42),
                    Vec3::new(0.18 * x, 1.18, 0.62),
                    Vec3::new(0., 1.15, 0.72),
                ],
                0.002,
                0.022,
            );
            self.strap(&breast, 0.030, 0.005, Kind::Leather, HIDE, false);
            for i in [4, 8, 12, 16, 20] {
                if let Some(&(p, up)) = breast.get(i) {
                    self.stud(p + up * 0.005, up, 0.009, GOLD * 0.8);
                }
            }
        }
        let shield = self.flesh.cling(Vec3::new(0., 1.15, 0.72));
        self.stud(shield.0 + shield.1 * 0.007, shield.1, 0.026, GOLD * 0.8);
    }

    fn harness(&mut self, royal: bool) {
        let hide = if royal {
            Vec3::new(0.150, 0.016, 0.016)
        } else {
            DARK
        };
        let metal = if royal { GOLD } else { IRON };
        // A stuffed collar lies round the root of the neck.
        let mid = Vec3::new(0., 1.375, 0.500);
        let (a, b) = (Vec3::X * 0.23, Vec3::new(0., 0.36, -0.20));
        let round: Vec<(Vec3, Vec3)> = (0..32)
            .map(|i| {
                let w = TAU * i as f32 / 32.;
                self.flesh.cling(mid + a * w.sin() + b * w.cos())
            })
            .collect();
        let mut line: Vec<(Vec3, f32)> = round
            .iter()
            .enumerate()
            .map(|(i, (p, up))| {
                let low = 0.5 - 0.5 * (TAU * i as f32 / 32.).cos();
                let r = 0.030 + 0.017 * low;
                (*p + *up * r * 0.8, r)
            })
            .collect();
        line.push(line[0]);
        self.tube(&line, 12, Kind::Leather, hide, None);
        // Two curved irons take the pull, with knobs on top.
        for x in [1., -1.] {
            let half: Vec<(Vec3, f32)> = (1..=14)
                .map(|i| {
                    let k = if x > 0. { i } else { 32 - i };
                    let (p, r) = line[k];
                    (p + round[k].1 * (r + 0.004) + Vec3::Z * 0.008, 0.009)
                })
                .collect();
            let tip = half[0].0;
            let mut hames = vec![
                (tip + Vec3::new(0.030 * x, 0.095, -0.03), 0.007),
                (tip + Vec3::new(0.014 * x, 0.045, -0.012), 0.009),
            ];
            hames.extend(half);
            self.tube(&hames, 7, Kind::Metal, metal, None);
            self.stud(hames[0].0, Vec3::Y, 0.014, metal);
            // The trace runs from there past the thigh to what is drawn.
            let from = hames[10].0;
            let mut trace = self.way(
                &[
                    from,
                    Vec3::new(0.30 * x, 1.12, 0.20),
                    Vec3::new(0.32 * x, 1.09, -0.10),
                    Vec3::new(0.30 * x, 1.06, -0.40),
                ],
                0.006,
                0.05,
            );
            let (last, up) = trace[trace.len() - 1];
            for i in 1..=6 {
                trace.push((
                    last.lerp(TRACE * Vec3::new(x, 1., 1.), i as f32 / 6.),
                    up.lerp(Vec3::X * x, 0.5).normalize(),
                ));
            }
            self.strap(&trace, 0.042, 0.007, Kind::Leather, hide, false);
            // Pad, belly band, and the breeching round the quarters.
            let pad = self.side(0.080, x, 0.84);
            let pad: Way = pad.iter().map(|w| (w.0 + w.1 * 0.003, w.1)).collect();
            self.strap(&pad, 0.060, 0.012, Kind::Leather, hide, false);
            self.ring(
                pad[6].0 + pad[6].1 * 0.040,
                Vec3::Y * 0.022,
                Vec3::X * 0.022,
                0.0035,
                metal,
                Some(self.flesh.carried(pad[6].0)),
            );
            let hold = self.way(
                &[
                    Vec3::new(0.32 * x, 1.12, 0.08),
                    Vec3::new(0.32 * x, 1.12, -0.28),
                    Vec3::new(0.27 * x, 1.12, -0.62),
                    Vec3::new(0.18 * x, 1.12, -0.90),
                    Vec3::new(0.10 * x, 1.12, -0.95),
                ],
                0.003,
                0.03,
            );
            self.strap(&hold, 0.046, 0.008, Kind::Leather, hide, false);
            let hip = self.side(-0.560, x, 0.36);
            let hip: Way = hip.iter().map(|w| (w.0 + w.1 * 0.003, w.1)).collect();
            self.strap(&hip, 0.030, 0.005, Kind::Leather, hide, false);
            for (w, k) in [(&pad, 12), (&hip, 8), (&hold, 14)] {
                if let Some(&(p, up)) = w.get(k) {
                    self.buckle(p + up * 0.010, up, Vec3::NEG_Y, 0.034, metal);
                }
            }
            if royal {
                for w in [&pad, &hip, &hold] {
                    for (p, up) in w.iter().skip(2).step_by(3) {
                        self.stud(*p + *up * 0.010, *up, 0.007, metal);
                    }
                }
            }
        }
        // Behind, the breeching is one piece, and a strap runs down the back.
        let behind = self.way(
            &[Vec3::new(0.10, 1.12, -0.97), Vec3::new(-0.10, 1.12, -0.97)],
            0.012,
            0.03,
        );
        self.strap(&behind, 0.046, 0.008, Kind::Leather, hide, false);
        let back = self.way(
            &[
                Vec3::new(0., 1.62, 0.08),
                Vec3::new(0., 1.52, -0.20),
                Vec3::new(0., 1.60, -0.50),
                Vec3::new(0., 1.52, -0.80),
            ],
            0.002,
            0.03,
        );
        self.strap(&back, 0.026, 0.005, Kind::Leather, hide, false);
        if royal {
            self.plume();
        }
    }

    /// Ostrich feathers over the poll.
    fn plume(&mut self) {
        let root = Vec3::new(0., 1.985, 0.965);
        self.tube(
            &[
                (root, 0.013),
                (root + Vec3::Y * 0.05, 0.009),
                (root + Vec3::Y * 0.065, 0.014),
            ],
            8,
            Kind::Metal,
            GOLD,
            Some(Carried::by(HEAD)),
        );
        for i in 0..70 {
            let seed = 700 + i;
            let turn = Quat::from_rotation_y(TAU * unit(seed, 1));
            let out = turn * Vec3::Z;
            let long = 0.24 * (0.6 + 0.4 * unit(seed, 2));
            let lean = 0.15 + 0.75 * unit(seed, 3);
            let mut p = root + Vec3::Y * 0.06;
            let mut u = (Vec3::Y + out * lean * 0.6).normalize();
            let mut line = Vec::new();
            for k in 0..=5 {
                let f = k as f32 / 5.;
                line.push((p, 0.0085 * (1. - f).powf(0.6) + 0.0006));
                u = (u + out * 0.22 * lean - Vec3::Y * 0.16 * f + Vec3::X * 0.05 * signed(seed, 4))
                    .normalize();
                p += u * long / 5.;
            }
            let c = Vec3::new(0.42, 0.015, 0.020) * (0.75 + 0.5 * unit(seed, 5));
            self.tube(&line, 4, Kind::Hair, c, Some(Carried::by(HEAD)));
        }
    }
}

/// Where the ball of a rider's left foot rests.
pub const STIRRUP: Vec3 = Vec3::new(0.335, 0.795, 0.130);
/// Where the trace on the left ends.
pub const TRACE: Vec3 = Vec3::new(0.300, 0.900, -1.250);
/// The ring on the back that the reins of a driver run through.
pub const TERRET: Vec3 = Vec3::new(0.105, 1.555, 0.080);

pub fn make(flesh: &Flesh, gear: Gear) -> Shape {
    let mut b = Bench {
        flesh,
        s: Shape::default(),
    };
    match gear {
        Gear::Saddle => {
            b.bridle(HIDE, IRON, false);
            b.saddle();
        }
        Gear::Harness => {
            b.bridle(DARK, IRON, true);
            b.harness(false);
        }
        Gear::State => {
            b.bridle(Vec3::new(0.150, 0.016, 0.016), GOLD, true);
            b.harness(true);
        }
    }
    b.s
}
