//! The ways a head of hair can be worn, and what passes between them: hair
//! that is gathered and let down, pushed behind an ear, wound round a finger.
//!
//! Loose and tied it is the same locks with the same points, so that one can
//! become the other under somebody's hands, lock by lock from the temples to
//! the back.
use super::*;
use chronicles_motion::{aim::Strands, marks::Locks, math::smooth};
use face::Way;

/// The middle of the head, that hair is swept round.
const BACK: f32 = -0.012;
/// Where a strand that is pushed behind the ear goes over it.
const EAR: f32 = 1.640;

/// A way to wear it: every point at rest.
#[derive(Clone)]
struct Shape {
    vertices: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    free: Vec<f32>,
}

/// The middle of a lock at one height as it is cut and as it is otherwise,
/// and the turn between the two.
#[derive(Clone, Copy, Default)]
struct Row {
    own: Vec3,
    other: Vec3,
    turn: Vec3,
}

pub(super) struct Ways {
    own: Shape,
    other: Shape,
    rows: Vec<[Row; STEPS + 1]>,
    /// Whether the cut is one that is worn tied.
    tied: bool,
}

/// How somebody wears their hair at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in super::super) struct Worn {
    /// From 0, the way it is cut to be worn, to 1, the other way.
    pub other: f32,
    /// How far the strands before each ear are pushed behind it.
    pub tucked: [f32; 2],
}

/// A finger that has hold of a strand, seen from the head at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Finger {
    pub hand: usize,
    /// From its middle joint to the last one.
    pub from: Vec3,
    pub to: Vec3,
    pub turns: f32,
    pub hold: f32,
}

/// A strand in somebody's hand.
#[derive(Default)]
pub(super) struct Strand {
    pub finger: Option<Finger>,
    /// Which locks are in it, the one that was taken first.
    pub locks: Vec<usize>,
    /// Those that have been let go of and still have to be lit as before.
    pub loose: Vec<usize>,
}

/// How far one step of the band is, for the mesh that has it.
const BANDS: f32 = 24.;

/// How somebody wears their hair, and what is on its way.
#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct Dress {
    /// Not as it was cut to be worn.
    pub chosen: bool,
    worn: Worn,
    /// How much of the band or the coil is there.
    band: f32,
    /// Seconds since the hair of each side was pushed behind the ear.
    since: [f32; 2],
    begun: bool,
}

impl Dress {
    /// Goes on by `dt` with what the hands do. What they have done stays so
    /// if they `keep` it.
    pub fn step(&mut self, hands: &Strands, p: Profile, keep: bool, dt: f32) {
        let (own, other) = (Way::of(p), Way::other(p));
        self.chosen &= other.is_some();
        let end = f32::from(u8::from(self.chosen));
        let tied = |other: bool| f32::from(u8::from(own.tied() != other));
        if !self.begun {
            (self.worn.other, self.band) = (end, tied(self.chosen));
            self.begun = true;
        }
        let (goal, band) = match hands.gathered.filter(|_| other.is_some()) {
            Some(g) => {
                let goal = if own.tied() { 1. - g } else { g };
                if keep {
                    self.chosen = goal > 0.5;
                }
                (goal, hands.band)
            }
            None => (end, tied(self.chosen)),
        };
        // Whatever breaks in, hair does not jump.
        let ease = |from: f32, to: f32, long: f32| from + (to - from).clamp(-dt / long, dt / long);
        self.worn.other = ease(self.worn.other, goal, 0.24);
        self.band = ease(self.band, band, 0.08);
        for (side, pushed) in hands.tucked.iter().enumerate() {
            let now = &mut self.worn.tucked[side];
            if let Some(far) = pushed {
                *now = now.max(*far);
                self.since[side] = 0.;
            } else if *now > 0. {
                // It works loose again after a while.
                self.since[side] += dt;
                if self.since[side] > 26. {
                    *now = ease(*now, 0., 1.6);
                }
            }
        }
    }

    pub fn worn(&self) -> Worn {
        self.worn
    }

    /// The band or the coil, in the steps it is drawn in.
    pub fn fastened(&self) -> u8 {
        (self.band * BANDS).round() as u8
    }

    /// Whether it is tied up now, or could be, or neither.
    pub fn tied(&self, p: Profile) -> Option<bool> {
        Way::other(p).map(|_| Way::of(p).tied() != self.chosen)
    }
}

/// What lies on the skull of somebody whose hair is `fastened` so far.
pub(in super::super) fn scalp(p: Profile, fastened: u8) -> Paint {
    let own = Way::of(p);
    let way = if own.tied() {
        own
    } else {
        Way::other(p).unwrap_or(own)
    };
    let p = pressed(p);
    let mut m = Paint::default();
    face::scalp(
        &mut m,
        p,
        &Palette::new(p),
        way,
        f32::from(fastened) / BANDS,
    );
    flat(&mut m, p);
    face::shape(&mut m, p);
    m
}

/// Under a hat nobody's hair is full.
fn pressed(mut p: Profile) -> Profile {
    if wear::hat::cover(p) != wear::hat::Cover::Open {
        let full = &mut p.sliders[profile::VOLUME];
        *full = (*full).min(8);
    }
    p
}

/// Under a hat it lies against the head.
fn flat(m: &mut Paint, p: Profile) {
    if wear::hat::cover(p) == wear::hat::Cover::Open {
        return;
    }
    let mut cap = Paint::default();
    face::scalp(&mut cap, p, &Palette::new(p), Way::of(p), 0.);
    let most = |f: fn(&[f32; 3]) -> f32| cap.xyz.iter().map(f).fold(f32::MIN, f32::max);
    let (wide, top) = (most(|v| v[0].abs()), most(|v| v[1]));
    let (front, back) = (most(|v| v[2]), -most(|v| -v[2]));
    let middle = Vec3::new(0., top - 0.095, (front + back) * 0.5);
    let round = Vec3::new(wide, 0.095, (front - back) * 0.5) - Vec3::splat(0.003);
    // Tucked away altogether, it does so all the way down.
    let hidden = wear::hat::cover(p) == wear::hat::Cover::Hidden;
    // A fringe comes out from under a brim, which sits higher in front.
    let low = |z: f32| {
        if hidden {
            0.160
        } else {
            0.055 - 0.083 * face::ramp((z - middle.z - 0.01) / 0.05)
        }
    };
    for v in &mut m.xyz {
        let at = Vec3::from(*v);
        // Only as far down as it is covered.
        let y = at.y.max(middle.y);
        let out = (Vec3::new(at.x, y, at.z) - middle) / round;
        let far = out.length();
        let share = face::ramp((at.y - middle.y + low(at.z)) / 0.030);
        if far > 1. && share > 0. {
            // What lay over something else still does.
            let over = (far - 1.) / (far - 0.75);
            let to = middle + (at - middle) * ((1. + 0.05 * over) / far);
            *v = at.lerp(to, share).to_array();
        }
    }
}

/// As it is cut to be worn.
pub(in super::super) fn usual(p: Profile) -> u8 {
    if Way::of(p).tied() { BANDS as u8 } else { 0 }
}

/// All the locks, worn in one way.
pub(in super::super) fn locks(p: Profile, way: Way) -> Paint {
    let p = pressed(p);
    let mut m = Paint::default();
    face::groom(&mut m, p, &Palette::new(p), way);
    flat(&mut m, p);
    face::shape(&mut m, p);
    if wear::hat::cover(p) == wear::hat::Cover::Hidden {
        // It is all under cloth. A mesh is never empty.
        m.indices.clear();
        m.indices.extend([0; 3]);
    }
    m
}

pub(super) fn middle(v: &[[f32; 3]], s: &Strip, row: usize) -> Vec3 {
    let first = s.start + row * s.columns;
    if !s.lock() {
        // Of all that is plaited there.
        let all = &v[first..first + s.columns];
        return all.iter().map(|p| Vec3::from(*p)).sum::<Vec3>() / s.columns as f32;
    }
    (Vec3::from(v[first]) + Vec3::from(v[first + s.columns - 1])) * 0.5
}

/// Across the lock and out of it, as one turn.
fn frame(shape: &Shape, s: &Strip, row: usize) -> Option<Quat> {
    let first = s.start + row * s.columns;
    let last = first + s.columns - 1;
    let across =
        (Vec3::from(shape.vertices[last]) - Vec3::from(shape.vertices[first])).try_normalize()?;
    let out = Vec3::from(shape.normals[first + s.columns / 2]);
    let out = (out - across * out.dot(across)).try_normalize()?;
    Some(Quat::from_mat3(&Mat3::from_cols(
        across,
        out,
        across.cross(out),
    )))
}

/// Round the head, on the side the lock belongs to: 0 in front, half a turn
/// at the back, and on past it rather than back to minus half a turn.
fn round(p: Vec3, side: f32) -> [f32; 2] {
    let (x, z) = (p.x, p.z - BACK);
    let mut a = x.atan2(z);
    if side > 0. && a < -0.9 {
        a += TAU;
    } else if side < 0. && a > 0.9 {
        a -= TAU;
    }
    [a, x.hypot(z)]
}

fn place(a: f32, r: f32, y: f32) -> Vec3 {
    Vec3::new(r * a.sin(), y, BACK + r * a.cos())
}

impl Ways {
    fn new(hair: &Hair, p: Profile) -> Self {
        let own = Shape {
            vertices: hair.vertices.clone(),
            normals: hair.normals.clone(),
            free: hair.guides.iter().map(|g| g.strip.free).collect(),
        };
        let other = Way::other(p).map_or_else(
            || own.clone(),
            |way| {
                let m = locks(p, way);
                debug_assert_eq!(m.xyz.len(), own.vertices.len());
                Shape {
                    free: m.guides.iter().map(|g| g.free).collect(),
                    vertices: m.xyz,
                    normals: m.normals,
                }
            },
        );
        let rows = hair
            .guides
            .iter()
            .map(|g| {
                let s = &g.strip;
                if !s.lock() {
                    return [Row::default(); STEPS + 1];
                }
                let mut last = Quat::IDENTITY;
                std::array::from_fn(|j| {
                    // The turn goes on from row to row the same way round.
                    if let (Some(a), Some(b)) = (frame(&own, s, j), frame(&other, s, j)) {
                        let turn = b * a.inverse();
                        last = if turn.dot(last) < 0. { -turn } else { turn };
                    }
                    let v = last.xyz();
                    let half = v.length().atan2(last.w);
                    Row {
                        own: middle(&own.vertices, s, j),
                        other: middle(&other.vertices, s, j),
                        turn: v.normalize_or_zero() * (2. * half),
                    }
                })
            })
            .collect();
        Self {
            own,
            other,
            rows,
            tied: Way::of(p).tied(),
        }
    }

    /// How far a lock has come at row `t` when all of it is at `worn`. Hands
    /// that gather hair begin at the temples and end at the back, and what
    /// is near the head goes first.
    fn come(&self, s: &Strip, t: f32, worn: f32) -> f32 {
        const LATE: f32 = 0.75;
        let gathered = if self.tied { 1. - worn } else { worn };
        let back = ((s.angle.abs() - 0.8) / 2.3).clamp(0., 1.);
        let wait = 0.62 * back + 0.38 * t;
        let come = smooth(gathered * (1. + LATE) - LATE * wait);
        if self.tied { 1. - come } else { come }
    }
}

/// How far the push of a finger behind the ear carries a lock of this side.
fn tucks(s: &Strip) -> f32 {
    if !s.lock() {
        return 0.;
    }
    let a = s.angle.abs();
    face::ramp((a - 0.72) / 0.20) * face::ramp((1.62 - a) / 0.30)
}

impl Hair {
    /// Lays the hair as it is `worn`. What moves meanwhile goes on moving.
    pub(super) fn wear(&mut self, p: Profile, worn: Worn) {
        if worn == self.worn {
            return;
        }
        let ways = match self.ways.take() {
            Some(ways) => ways,
            None => Box::new(Ways::new(self, p)),
        };
        let lift = p.neck();
        let before = std::mem::replace(&mut self.worn, worn);
        let eased = before.other != worn.other;
        for (i, guide) in self.guides.iter_mut().enumerate() {
            let s = guide.strip;
            let tuck = worn.tucked[usize::from(s.angle > 0.)] * tucks(&s);
            let had = before.tucked[usize::from(s.angle > 0.)] * tucks(&s);
            if !eased && tuck == had {
                continue;
            }
            let rows = &ways.rows[i];
            let side = s.angle.signum();
            let mut at = rows[0]
                .own
                .lerp(rows[0].other, ways.come(&s, 0., worn.other));
            // A lock grows neither shorter nor longer on its way, though its
            // points lie closer together at another place when it is tied.
            let halfway = ways.come(&s, 0.5, worn.other);
            for (j, row) in rows.iter().enumerate() {
                let t = j as f32 / STEPS as f32;
                let k = ways.come(&s, t, worn.other);
                let (shape, from) = if k < 0.5 {
                    (&ways.own, row.own)
                } else {
                    (&ways.other, row.other)
                };
                let first = s.start + j * s.columns;
                let mut turn = Quat::IDENTITY;
                let mut center = from;
                if j > 0 {
                    let [a, r] = round(row.own, side);
                    let [b, q] = round(row.other, side);
                    let mut angle = a + (b - a) * k;
                    let mut far = r + (q - r) * k;
                    let y = row.own.y + (row.other.y - row.own.y) * k;
                    let pushed = tuck * face::ramp((EAR + lift + 0.060 - y) / 0.078);
                    if pushed > 0. {
                        // Over the ear and down behind it, close to the head.
                        let behind = 1.92 + 0.30 * (angle.abs() - 0.8).max(0.);
                        let to = side * (angle.abs().max(behind));
                        far += (far.min(0.093) - far) * pushed;
                        turn = Quat::from_rotation_y((to - angle) * pushed);
                        angle += (to - angle) * pushed;
                    }
                    let goal = place(angle, far, y);
                    let long = {
                        let before = &rows[j - 1];
                        let own = row.own.distance(before.own);
                        own + (row.other.distance(before.other) - own) * halfway
                    };
                    at += (goal - at).normalize_or_zero() * long;
                    center = at;
                }
                let own = if k < 0.5 { k } else { k - 1. };
                let turn = turn * Quat::from_scaled_axis(row.turn * own);
                for v in first..first + s.columns {
                    let p = Vec3::from(shape.vertices[v]) - from;
                    self.vertices[v] = (center + turn * p).to_array();
                    self.normals[v] = (turn * Vec3::from(shape.normals[v])).to_array();
                }
            }
            let k = ways.come(&s, 1., worn.other);
            let free = ways.own.free[i] + (ways.other.free[i] - ways.own.free[i]) * k;
            guide.recut(free, &self.vertices, self.skull, self.height);
        }
        self.ways = Some(ways);
        self.held = None;
        self.recut = true;
        self.stale = true;
        self.places = Some(self.find(p));
    }

    /// The strand a finger of this side would take: beside the face or before
    /// the shoulder, with something left to hang down.
    fn strand(&self, side: usize) -> Option<(usize, Vec3)> {
        let x = bone::sign(side);
        let lift = self.skull.y - 1.640;
        let mut best: Option<(f32, usize, Vec3)> = None;
        for (i, g) in self.guides.iter().enumerate() {
            let s = &g.strip;
            let a = s.angle * x;
            if s.fine || !s.lock() || !(0.70..1.45).contains(&a) || s.free == 0. {
                continue;
            }
            let tip = middle(&self.vertices, s, STEPS);
            // Not above the lips, and on long hair before the collar bone.
            let y = (tip.y + 0.055).clamp(1.475 + lift, 1.560 + lift);
            if tip.y > y - 0.030 {
                continue;
            }
            let row = (0..STEPS).find(|j| middle(&self.vertices, s, *j + 1).y < y)?;
            let (a, b) = (
                middle(&self.vertices, s, row),
                middle(&self.vertices, s, row + 1),
            );
            let at = a.lerp(b, ((a.y - y) / (a.y - b.y).max(1e-4)).clamp(0., 1.));
            if at.z < 0. || at.x * x < 0.02 {
                continue;
            }
            // A long one, a broad one, and one that lies in front.
            let wide = if s.columns > 3 { 0. } else { 0.06 };
            let worth = (1.60 - tip.y).min(0.20) + 0.8 * at.z - wide;
            if best.is_none_or(|(w, ..)| worth > w) {
                best = Some((worth, i, at));
            }
        }
        best.map(|(_, i, at)| (i, at))
    }

    /// Where hands find this hair as it is worn now.
    pub(super) fn find(&self, p: Profile) -> Locks {
        let tied = [Some(Way::of(p)), Way::other(p)]
            .into_iter()
            .flatten()
            .find(|w| w.tied());
        Locks {
            tie: tied.map(|w| w.tie(p).map(|v| v.with_y(face::raised(v.y, p)))),
            strand: [0, 1].map(|side| self.strand(side).map(|(_, at)| at)),
        }
    }

    /// Lets a finger take a strand, hold on to it or let go of it.
    pub(super) fn touch(&mut self, finger: Option<Finger>) {
        let finger = finger.filter(|f| f.hold > 0.);
        if finger == self.strand.finger {
            return;
        }
        let new = finger.map(|f| f.hand) != self.strand.finger.map(|f| f.hand);
        if new {
            let locks = std::mem::take(&mut self.strand.locks);
            self.strand.loose.extend(locks);
            if let Some((first, at)) = finger.and_then(|f| self.strand(f.hand)) {
                let near = |i: usize| {
                    let s = &self.guides[i].strip;
                    (0..=STEPS)
                        .map(|j| middle(&self.vertices, s, j).distance(at))
                        .fold(f32::MAX, f32::min)
                };
                let tip = |i: usize| middle(&self.vertices, &self.guides[i].strip, STEPS).y;
                let mut others: Vec<_> = (0..self.guides.len())
                    .filter(|i| self.guides[*i].strip.lock())
                    .filter(|i| self.guides[*i].strip.free > 0.)
                    .filter(|i| *i != first && tip(*i) < at.y - 0.02)
                    .map(|i| (near(i), i))
                    .filter(|(d, _)| *d < 0.020)
                    .collect();
                others.sort_by(|a, b| a.0.total_cmp(&b.0));
                self.strand.locks.push(first);
                self.strand
                    .locks
                    .extend(others.into_iter().take(8).map(|(_, i)| i));
            }
        }
        self.strand.finger = finger;
        self.stale = true;
    }

    /// The strand in somebody's fingers: from where it hangs down to the
    /// finger, so many times round it, and what is left of it.
    pub(super) fn wind(&self, mut put: impl FnMut(usize, Vec3, Vec3)) {
        let lift = self.skull.y - 1.640;
        let Some(f) = self.strand.finger else {
            return;
        };
        let axis = (f.to - f.from).normalize_or(Vec3::X);
        let on = f.from.lerp(f.to, 0.45);
        for (order, &i) in self.strand.locks.iter().enumerate() {
            let guide = &self.guides[i];
            let s = &guide.strip;
            let rows = guide.rows();
            let natural: [Vec3; STEPS + 1] =
                std::array::from_fn(|j| rows[j].0 * middle(&self.vertices, s, j) + rows[j].1);
            let mut along = [0.; STEPS + 1];
            for j in 1..=STEPS {
                along[j] = along[j - 1] + natural[j].distance(natural[j - 1]);
            }
            let long = along[STEPS];
            let place = |l: f32| {
                let j = (1..STEPS).find(|j| along[*j] > l).unwrap_or(STEPS);
                let t = (l - along[j - 1]) / (along[j] - along[j - 1]).max(1e-6);
                (j, t.clamp(0., 1.))
            };
            let sample = |l: f32| {
                let (j, t) = place(l);
                natural[j - 1].lerp(natural[j], t)
            };
            // How a lock lies, not how it shines: its normals lean towards
            // those of the head, so that locks take the light as one.
            let broad = |j: usize| {
                let first = s.start + j * s.columns;
                let [a, b] = [first, first + s.columns - 1].map(|v| Vec3::from(self.vertices[v]));
                (rows[j].0 * (b - a)).normalize_or(Vec3::X)
            };
            let outer = |j: usize| {
                let n =
                    rows[j].0 * Vec3::from(self.normals[s.start + j * s.columns + s.columns / 2]);
                let across = broad(j);
                (n - across * n.dot(across)).normalize_or(n)
            };
            // It leaves the head at the height of the ear.
            let ear = EAR + lift - 0.015;
            let row = (2..STEPS - 6)
                .find(|j| natural[*j].y < ear)
                .unwrap_or(STEPS - 6);
            let start = natural[row];
            // Over the head lie more rows than elsewhere. While the strand is
            // held some of them are needed further down.
            let gone = along[row];
            let leave = row.min(7);
            // Every lock lies a little further out and along the finger.
            let r = 0.0092 + 0.0011 * order as f32;
            let up = (start - on - axis * (start - on).dot(axis)).normalize_or(Vec3::Y);
            let aside = axis.cross(up);
            let way = -bone::sign(f.hand);
            // The strand comes down before the finger and goes round under it.
            let on = on + axis * (0.0035 * (order as f32 - 2.).clamp(-2., 3.));
            let point = |a: f32, r: f32| on + (aside * way * a.cos() - up * a.sin()) * r;
            let first = point(0., r);
            let straight = start.distance(first) * 1.012;
            let touch = gone + straight;
            let spare = (long - touch - 0.018).max(0.);
            let round = (f.turns * TAU).min(spare / r);
            let wound = round * r;
            // Most rows go where it bends most.
            let turns = ((round / TAU * 5.5).ceil() as usize).min(STEPS - leave - 5);
            let down = (STEPS - leave - turns).div_ceil(2);
            let hold = smooth(f.hold);
            let mut path = [(Vec3::ZERO, Vec3::Y, Vec3::Y); STEPS + 1];
            let mut last = (first, -up);
            for (j, p) in path.iter_mut().enumerate() {
                let over = |j: usize| {
                    // At the root nothing moves.
                    if j <= 2 {
                        return (natural[j], outer(j));
                    }
                    let part = (j - 2) as f32 / (leave - 2) as f32;
                    let (k, t) = place(along[2] + (gone - along[2]) * part);
                    (
                        natural[k - 1].lerp(natural[k], t),
                        outer(k - 1).lerp(outer(k), t),
                    )
                };
                let outer = if j <= leave { over(j).1 } else { outer(j) };
                *p = if j <= leave {
                    (over(j).0, outer, Vec3::ZERO)
                } else if j <= leave + down {
                    // Taut, and only just not straight.
                    let t = (j - leave) as f32 / down as f32;
                    let free = sample(gone + t * straight);
                    let line = start.lerp(first, t);
                    let slack = (PI * t).sin() * 0.10;
                    (
                        line.lerp(free, slack),
                        outer.lerp(aside * way, t * t).normalize_or(outer),
                        Vec3::ZERO,
                    )
                } else if j <= leave + down + turns {
                    let t = (j - leave - down) as f32 / turns.max(1) as f32;
                    let a = round * t;
                    let out = (point(a, 1.) - on).normalize_or(up);
                    let pitch = 0.0045 * a / TAU;
                    last = (
                        point(a, r) + axis * pitch,
                        (-aside * way * a.sin() - up * a.cos()).normalize_or(-up),
                    );
                    (last.0, out, axis)
                } else {
                    // What is left hangs from it.
                    let count = (STEPS - leave - down - turns) as f32;
                    let step = (long - touch - wound).max(0.) / count;
                    let t = (j - leave - down - turns) as f32 / count;
                    let to = last
                        .1
                        .lerp(Vec3::NEG_Y, face::ramp(t * 1.7))
                        .normalize_or(Vec3::NEG_Y);
                    last.0 += to * step;
                    (
                        last.0,
                        outer.lerp(aside * way, 0.4).normalize_or(outer),
                        Vec3::ZERO,
                    )
                };
            }
            for j in 0..=STEPS {
                let (rotation, shift) = rows[j];
                let first = s.start + j * s.columns;
                let (across, outer) = (broad(j), outer(j));
                let (center, out, flat) = path[j];
                let ahead = path[(j + 1).min(STEPS)].0 - path[j.saturating_sub(1)].0;
                let side = if flat == Vec3::ZERO {
                    out.cross(ahead).normalize_or(across)
                } else {
                    flat
                };
                let side = if side.dot(across) < 0. && flat == Vec3::ZERO {
                    -side
                } else {
                    side
                };
                // A strand that is twisted is narrower and thicker.
                let tight = if j > leave { 0.62 } else { 1. };
                for v in first..first + s.columns {
                    let own = rotation * Vec3::from(self.vertices[v]) + shift;
                    let off = own - natural[j];
                    let held =
                        center + side * (off.dot(across) * tight) + out * off.dot(outer).abs();
                    let n = rotation * Vec3::from(self.normals[v]);
                    let turned = side * n.dot(across) + out * n.dot(outer).abs().max(0.2);
                    put(
                        v,
                        own.lerp(held, hold),
                        n.lerp(turned, hold).normalize_or(n),
                    );
                }
            }
        }
    }
}
