//! In cave coordinates the two bends are shared by consecutive galleries.
//! Their middle cross sections are cut exactly on metre edges of the mesh.
use super::*;

pub const FLOORS: u8 = 3;
pub const FIRST: Vec2 = Vec2::new(68., 24.);
pub const SECOND: Vec2 = Vec2::new(-64., -24.);
const BINS: usize = 12;
const N: usize = BINS * BINS;

#[derive(Clone, Copy)]
struct Passage {
    a: Vec2,
    axis: Vec2,
    inverse: f32,
    radius: f32,
    flare: f32,
}
impl Passage {
    fn clearance(self, p: Vec2) -> f32 {
        let v = p - self.a;
        let u = (v.dot(self.axis) * self.inverse).clamp(0., 1.);
        self.radius + u * self.flare - (v - self.axis * u).length()
    }
}

struct Plan {
    bins: [Vec<Passage>; N],
    phase: f32,
    traces: Vec<(Vec2, Vec2)>,
}
fn bin(t: f32) -> usize {
    ((t + 96.) / 16.).floor().clamp(0., (BINS - 1) as f32) as usize
}
impl Plan {
    fn new(v: Cave) -> Self {
        let phase = land().hash(v.mouth.x, v.mouth.y, 6011) * std::f32::consts::TAU;
        let mut plan = Self {
            bins: std::array::from_fn(|_| Vec::new()),
            traces: Vec::new(),
            phase,
        };
        // Chamber centres are shared at junctions, so each connecting
        // passage remains open when the seed perturbs a room.
        let mut line = |knots: &[(i16, i16, f32)]| {
            let knot = |&(s, t, r): &(i16, i16, f32)| {
                let k = (i32::from(s) + 96) * 197 + (i32::from(t) + 96);
                let rand =
                    |key| land().hash(v.mouth.x + k, v.mouth.y + i32::from(v.level), key) - 0.5;
                let vary = if s.abs() >= 48 || (v.level == 0 && t.abs() < 20) {
                    0.
                } else {
                    1.
                };
                (
                    Vec2::new(f32::from(s), f32::from(t))
                        + Vec2::new(rand(6042), rand(6043)) * 6.0 * vary,
                    r * (1. + 0.21 * rand(6044) * vary),
                )
            };
            for ends in knots.windows(2) {
                let (a, r) = knot(&ends[0]);
                let (b, w) = knot(&ends[1]);
                let axis = b - a;
                plan.traces.push((a, b));
                let piece = Passage {
                    a,
                    axis,
                    inverse: axis.length_squared().max(0.001).recip(),
                    radius: r,
                    flare: w - r,
                };
                let pad = Vec2::splat(r.max(w) + 3.);
                let low = a.min(b) - pad;
                let high = a.max(b) + pad;
                for i in bin(low.x)..=bin(high.x) {
                    for j in bin(low.y)..=bin(high.y) {
                        plan.bins[j * BINS + i].push(piece);
                    }
                }
            }
        };
        if v.level <= 1 {
            line(&[(68, 10, 5.8), (68, 38, 5.8)]);
        }
        if v.level >= 1 {
            line(&[(-64, -38, 5.8), (-64, -10, 5.8)]);
        }
        match v.level {
            0 => {
                line(&[
                    (27, 0, 9.),
                    (36, 12, 5.8),
                    (31, 24, 6.),
                    (34, 39, 11.4),
                    (21, 54, 6.2),
                    (14, 59, 9.5),
                ]);
                line(&[(34, 39, 11.4), (21, 34, 5.8), (14, 59, 9.5)]);
                line(&[
                    (42, -7, 6.),
                    (47, -20, 7.8),
                    (31, -35, 5.9),
                    (27, -52, 11.1),
                ]);
                line(&[(47, -20, 7.8), (62, -35, 5.8), (66, -53, 8.8)]);
                line(&[(50, 0, 8.7), (60, 0, 7.1), (68, 10, 5.8)]);
            }
            1 => {
                line(&[
                    (68, 38, 5.8),
                    (59, 49, 8.3),
                    (39, 48, 6.5),
                    (25, 29, 12.),
                    (19, 11, 6.),
                    (4, 0, 12.),
                    (-18, 6, 6.),
                    (-38, 3, 10.),
                    (-53, 1, 6.1),
                    (-64, -10, 5.8),
                ]);
                line(&[
                    (25, 29, 12.),
                    (-1, 42, 6.4),
                    (-24, 45, 10.2),
                    (-37, 29, 5.8),
                    (-38, 3, 10.),
                ]);
                line(&[(-24, 45, 10.2), (-45, 58, 6.3), (-61, 52, 8.1)]);
                line(&[
                    (4, 0, 12.),
                    (16, -16, 5.8),
                    (37, -23, 10.4),
                    (43, -44, 6.4),
                    (28, -57, 10.8),
                ]);
                line(&[(28, -57, 10.8), (3, -41, 6.3), (-6, -22, 9.2), (4, 0, 12.)]);
                line(&[(-6, -22, 9.2), (-21, -34, 5.7), (-29, -58, 9.6)]);
            }
            _ => {
                line(&[
                    (-64, -38, 5.8),
                    (-53, -52, 8.),
                    (-36, -47, 6.),
                    (-23, -28, 11.3),
                    (-24, -10, 5.8),
                    (-9, 4, 13.5),
                    (13, 0, 6.6),
                    (35, 9, 11.8),
                    (50, 1, 6.),
                    (64, -10, 10.),
                ]);
                line(&[
                    (-23, -28, 11.3),
                    (2, -34, 5.9),
                    (20, -50, 9.5),
                    (44, -48, 6.3),
                    (64, -39, 9.7),
                    (64, -10, 10.),
                ]);
                line(&[
                    (-9, 4, 13.5),
                    (-21, 24, 6.5),
                    (-32, 38, 10.4),
                    (-29, 60, 7.),
                ]);
                line(&[(-32, 38, 10.4), (-5, 45, 6.2), (15, 38, 10.), (35, 9, 11.8)]);
                line(&[(15, 38, 10.), (33, 56, 6.), (55, 54, 11.9)]);
            }
        }
        plan
    }
    fn width(&self, p: Vec2) -> f32 {
        let f = self.bins[bin(p.y) * BINS + bin(p.x)]
            .iter()
            .fold(-20_f32, |best, seg| best.max(seg.clearance(p)));
        if f < -1.6 {
            return f;
        }
        // Large meanders, split bedding and a much shorter fluted edge.
        let a = p.x + 0.54 * p.y;
        let b = p.y - 0.29 * p.x;
        f + 0.59 * (0.57 * a + self.phase).sin() * (0.32 * b).cos()
            + 0.34 * (1.17 * b + 0.22 * a).sin()
            + 0.19 * (1.85 * a + 1.6 * b).sin()
    }
}
type CachedPlan = Option<(u64, Cave, Box<Plan>)>;
thread_local! {
    static PLANS:std::cell::RefCell<[CachedPlan;FLOORS as usize]>=const {std::cell::RefCell::new([None,None,None])};
}
impl Cave {
    pub fn layer(mut self, level: u8) -> Self {
        self.level = level;
        self
    }
    pub fn uv_hand(self, p: Vec2) -> Vec2 {
        Vec2::new(p.x, p.y * self.hand as f32)
    }
    pub fn waypoint(self, p: Vec2) -> GroundPoint {
        let q = self.uv_hand(p);
        self.point(q.x, q.y)
    }
    pub fn intersects(self, middle: Vec2) -> bool {
        let p = self.uv_hand(middle);
        if self.level == 0 && (-9.0..72.).contains(&p.x) && p.y.abs() < 36. {
            return true;
        }
        self.with_plan(|plan| {
            (bin(p.y - 9.)..=bin(p.y + 9.)).any(|row| {
                (bin(p.x - 9.)..=bin(p.x + 9.)).any(|col| !plan.bins[row * BINS + col].is_empty())
            })
        })
    }
    /// Diffuse daylight entering through the open cut. The first bend
    /// blocks the path to the sky, even in a shallow lateral gallery.
    pub fn daylight(self, uv: Vec2) -> f32 {
        if self.level != 0 {
            return 0.;
        }
        let travel = (uv.x - 11.).max(0.) + 1.55 * (uv.y.abs() - 3.).max(0.);
        (1. - smooth(travel / 32.)) * (-0.084 * travel).exp()
    }
    pub fn buried(self, p: GroundPoint) -> bool {
        let q = self.position(p);
        self.level > 0 || q.x > 43. || q.y.abs() > 21.
    }
    // Select a sheet from the current sheet and the direction through the
    // bend. At an overpass, vertical neighbours are never candidates.
    pub fn level_at(self, uv: Vec2) -> u8 {
        let p = self.uv_hand(uv);
        if self.level <= 1 && p.x >= 56. {
            return u8::from(p.y >= FIRST.y);
        }
        if self.level >= 1 && p.x <= -51. {
            return 1 + u8::from(p.y <= SECOND.y);
        }
        self.level
    }
    pub fn owns(self, uv: Vec2) -> bool {
        let p = self.uv_hand(uv);
        if self.level == 0 && p.x < 0. {
            return false;
        }
        self.level_at(uv) == self.level
    }
    pub(crate) fn width(self, uv: Vec2) -> f32 {
        let p = self.uv_hand(uv);
        // The starter tunnel stays open at every position from older saves.
        let old = if self.level == 0 && p.x >= 0. && p.x <= 62. {
            self.original_width(uv)
        } else {
            -20.
        };
        if self.level == 0 && p.x < LIP && p.y.abs() < 12. {
            return old;
        }
        let new = self.with_plan(|plan| plan.width(p));
        if self.level == 0 && p.x < LIP + 5. && p.y.abs() < 12. {
            return old + (new.max(old) - old) * smooth((p.x - LIP) / 5.);
        }
        old.max(new)
    }
    fn with_plan<T>(self, read: impl FnOnce(&Plan) -> T) -> T {
        PLANS.with_borrow_mut(|plans| {
            let seed = land().0;
            let slot = &mut plans[self.level as usize];
            if slot
                .as_ref()
                .is_none_or(|(s, c, _)| (*s, *c) != (seed, self))
            {
                *slot = Some((seed, self, Box::new(Plan::new(self))));
            }
            read(&slot.as_ref().unwrap().2)
        })
    }
    pub(super) fn traces(self) -> Vec<(Vec2, Vec2)> {
        self.with_plan(|plan| plan.traces.clone())
    }
    /// Metres of rock above the walking surface, including the two ramps.
    pub fn depth(self, uv: Vec2) -> f32 {
        let p = self.uv_hand(uv);
        let reach = p.x.max((p.y.abs() - 10.) * 1.4);
        let upper = if self.level == 0 {
            8. * smooth(reach / LIP) + 7. * smooth((reach - LIP) / 21.)
        } else {
            15. + 22. * self.level as f32
        };
        let mut d = upper;
        if self.level <= 1 {
            d = d.lerp(
                15. + 22. * smooth((p.y - 4.) / 40.),
                smooth((p.x - 48.) / 13.)
                    * if self.level == 0 {
                        1.
                    } else {
                        smooth((p.y - 5.) / 10.)
                    },
            );
        }
        if self.level >= 1 {
            d = d.lerp(
                37. + 22. * smooth((-p.y - 4.) / 40.),
                smooth((-p.x - 45.) / 11.),
            );
        }
        d
    }
}
