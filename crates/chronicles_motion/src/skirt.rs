//! A pleated skirt: wool that hangs from a belt, lies on the legs under it
//! and swings after the hips.
//!
//! A coarse net of points is moved by its weight, by the threads between
//! them and by the legs, the hips and the hands that push it. The pleats are
//! not part of the net: they ride on it, turned with the cloth under them.
use crate::{
    bone::{self, PELVIS},
    gait::Way,
    marks::Marks,
    math::{lerp, smooth, turn},
    pose::Joints,
    rig::Skeleton,
    skin::Blend,
};
use glam::{Mat3, Quat, Vec2, Vec3};
use std::cell::Cell;

/// Points of the net round the body and from the belt to the hem.
pub const ROUND: usize = 36;
pub const DOWN: usize = 9;
/// Rows the belt holds.
const HELD: usize = 2;
const COUNT: usize = ROUND * DOWN;
/// How far the net stays off the skin: the cloth and the inside of a pleat.
const OFF: f32 = 0.013;
/// How far the calf stands out behind the straight line from knee to ankle, with
/// room for the inside of the folds that lie on it.
const CALF: f32 = 0.018;
/// The same for the muscle on the front of a thigh.
const THIGH: f32 = 0.010;
/// How far each point of the visible cloth stays off a leg at the least.
const SKIN: f32 = 0.005;

/// Two ends, how thick each is, and how much thicker it is between them.
type Limb = (Vec3, Vec3, f32, f32, f32);

/// How thick a limb is with cloth on it, `t` of the way along.
fn girth((_, _, thick, thin, belly): Limb, t: f32) -> f32 {
    lerp(thick, thin, t) + belly * 4. * t * (1. - t) + OFF
}

/// What the cloth can lie against, in the model space of the figure.
#[derive(Clone, Copy, Debug)]
struct Body {
    held: [Vec3; ROUND * HELD],
    /// Thigh and shin of both legs.
    limbs: [Limb; 4],
    hips: (Vec3, Quat),
    /// Wrist and fingertips of both hands, then the lower half of both
    /// forearms, elbow end first.
    hands: [(Vec3, Vec3); 4],
}

#[derive(Clone, Debug)]
pub struct Skirt {
    rest: Vec<Vec3>,
    at: Vec<Vec3>,
    /// Through the air, along the axes of the figure.
    speed: Vec<Vec3>,
    grip: Vec<Blend>,
    around: Vec<f32>,
    down: Vec<f32>,
    across: Vec<[f32; 2]>,
    body: Option<Body>,
    /// Where the figure was and which way it faced.
    root: Option<(Vec3, f32)>,
}

const fn id(c: usize, r: usize) -> usize {
    r * ROUND + c % ROUND
}

/// The ground round somebody's feet, asked for once at each corner of a small
/// grid and only where cloth comes down to it. Every point of a long gown
/// wants to know it some forty times in a step, and the ground is slow to
/// answer.
struct Near([Cell<f32>; SPOTS * SPOTS]);

/// Corners on a side, and how far apart, in metres.
const SPOTS: usize = 9;
const APART: f32 = 0.2;

impl Default for Near {
    fn default() -> Self {
        Self(std::array::from_fn(|_| Cell::new(f32::NAN)))
    }
}

impl Near {
    fn at(&self, p: Vec3, floor: &dyn Fn(Vec3) -> f32) -> f32 {
        let half = (SPOTS / 2) as f32;
        let (x, z) = (p.x / APART + half, p.z / APART + half);
        let most = (SPOTS - 1) as f32;
        if !(0. ..most).contains(&x) || !(0. ..most).contains(&z) {
            return floor(p);
        }
        let (i, j) = (x as usize, z as usize);
        let corner = |i: usize, j: usize| {
            let known = &self.0[j * SPOTS + i];
            if known.get().is_nan() {
                let at = Vec3::new((i as f32 - half) * APART, 0., (j as f32 - half) * APART);
                known.set(floor(at));
            }
            known.get()
        };
        let (u, v) = (x.fract(), z.fract());
        lerp(
            lerp(corner(i, j), corner(i + 1, j), u),
            lerp(corner(i, j + 1), corner(i + 1, j + 1), u),
            v,
        )
    }
}

impl Skirt {
    /// `shape` gives the cloth at rest, `(round, down)` from 0 to 1 each,
    /// without its pleats. `grip` says which bones carry a point of the belt.
    pub fn new(shape: impl Fn(f32, f32) -> Vec3, grip: impl Fn(Vec3) -> Blend) -> Self {
        let rest: Vec<Vec3> = (0..COUNT)
            .map(|i| {
                shape(
                    (i % ROUND) as f32 / ROUND as f32,
                    (i / ROUND) as f32 / (DOWN - 1) as f32,
                )
            })
            .collect();
        let span = |a: usize, b: usize| rest[a].distance(rest[b]);
        let each = |f: &dyn Fn(usize, usize) -> f32| -> Vec<f32> {
            (0..COUNT).map(|i| f(i % ROUND, i / ROUND)).collect()
        };
        let low = |r: usize| (r + 1).min(DOWN - 1);
        Self {
            around: each(&|c, r| span(id(c, r), id(c + 1, r))),
            down: each(&|c, r| span(id(c, r), id(c, low(r)))),
            across: (0..COUNT)
                .map(|i| {
                    let (c, r) = (i % ROUND, i / ROUND);
                    [
                        span(id(c, r), id(c + 1, low(r))),
                        span(id(c + 1, r), id(c, low(r))),
                    ]
                })
                .collect(),
            grip: rest[..ROUND * HELD].iter().map(|p| grip(*p)).collect(),
            at: rest.clone(),
            speed: vec![Vec3::ZERO; COUNT],
            rest,
            body: None,
            root: None,
        }
    }

    fn body(&self, s: &Skeleton, j: &Joints) -> Body {
        let bones: [(Vec3, Quat, Vec3); bone::CORE + 2] = std::array::from_fn(|b| {
            let b = match b {
                bone::CORE.. => bone::of(b - bone::CORE, bone::HIP),
                _ => b,
            };
            j.skin(s, b)
        });
        let find = |b: u16| match usize::from(b) {
            b if b < bone::CORE => bones[b],
            b if b == bone::of(1, bone::HIP) => bones[bone::CORE + 1],
            b if b == bone::of(0, bone::HIP) => bones[bone::CORE],
            // Anything of the leg itself moves the belt no more than the hip.
            b => bones[bone::CORE + usize::from(b >= bone::of(1, 0))],
        };
        let part = |side: usize, k: usize| &j.all[bone::of(side, k)];
        let limb = |i: usize| {
            let side = i % 2;
            if i < 2 {
                let hip = part(side, bone::THIGH);
                let knee = part(side, bone::SHIN);
                let front = hip.turn * Vec3::Z;
                (
                    hip.at + front * 0.020 - hip.turn * Vec3::Y * 0.02,
                    knee.at + front * 0.009,
                    0.092 * s.limbs[2],
                    0.066 * s.limbs[2].sqrt(),
                    THIGH,
                )
            } else {
                let knee = part(side, bone::SHIN);
                let foot = part(side, bone::FOOT);
                let back = knee.turn * Vec3::NEG_Z;
                (
                    knee.at + back * 0.012,
                    foot.at + back * 0.006,
                    0.066 * s.limbs[3],
                    0.044,
                    CALF,
                )
            }
        };
        Body {
            held: std::array::from_fn(|i| {
                let b = &self.grip[i];
                (0..4)
                    .filter(|&k| b.shares[k] > 0.)
                    .map(|k| {
                        let (t, r, grow) = find(b.bones[k]);
                        (t + r * (grow * self.rest[i])) * b.shares[k]
                    })
                    .sum()
            }),
            limbs: std::array::from_fn(limb),
            hips: (j.all[PELVIS].at, j.all[PELVIS].turn),
            hands: std::array::from_fn(|i| {
                let side = i % 2;
                let wrist = part(side, bone::HAND).at;
                if i < 2 {
                    (wrist, j.all[bone::finger(side, 2, 2)].at)
                } else {
                    (part(side, bone::FOREARM).at.lerp(wrist, 0.45), wrist)
                }
            }),
        }
    }

    /// Where the cloth would hang if nothing pushed it: from the belt, mostly
    /// straight down, a little the way the hips are tilted.
    fn hung(&self, body: &Body, i: usize) -> Vec3 {
        let c = i % ROUND;
        let k = id(c, HELD - 1);
        let q = body.hips.1;
        let front = q * Vec3::Z;
        let yaw = Quat::from_rotation_y(front.x.atan2(front.z));
        body.held[k] + yaw.slerp(q, 0.30) * (self.rest[i] - self.rest[k])
    }

    /// Lets it hang still, without a swing.
    fn settle(&mut self, s: &Skeleton, marks: &Marks, body: &Body, floor: &dyn Fn(Vec3) -> f32) {
        for i in 0..COUNT {
            self.at[i] = if i < ROUND * HELD {
                body.held[i]
            } else {
                self.hung(body, i)
            };
            self.speed[i] = Vec3::ZERO;
        }
        for _ in 0..60 {
            self.move_on(s, marks, body, 1. / 120., Vec3::ZERO, 0., 12., 1., floor);
        }
        self.speed.fill(Vec3::ZERO);
    }

    /// Goes on by a frame.
    pub fn step(&mut self, s: &Skeleton, marks: &Marks, joints: &Joints, way: &Way) {
        let body = self.body(s, joints);
        let facing = Quat::from_rotation_y(way.facing);
        let floor = |p: Vec3| {
            let at = way.root + facing * p * way.scale;
            ((way.ground)(at.x, at.z) - way.root.y) / way.scale
        };
        let near = Near::default();
        let floor = |p: Vec3| near.at(p, &floor);
        let dt = way.dt.clamp(0., 0.1);
        // How the figure itself has moved since, along its own axes.
        let moved = self.root.map(|(root, was)| {
            (
                facing.inverse() * (way.root - root) / way.scale,
                turn(was, way.facing),
            )
        });
        self.root = Some((way.root, way.facing));
        let (Some((by, spun)), Some(old)) = (moved, self.body) else {
            self.settle(s, marks, &body, &floor);
            self.body = Some(body);
            return;
        };
        if by.length() > 0.6 || spun.abs() > 1.5 || dt <= 0. {
            if dt > 0. {
                self.settle(s, marks, &body, &floor);
                self.body = Some(body);
            }
            return;
        }
        let steps = (dt * 110.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        let (run, spin) = (by / dt, spun / dt);
        for i in 0..steps {
            let t = (i + 1) as f32 / steps as f32;
            let now = old.lerp(&body, t);
            self.move_on(s, marks, &now, h, run, spin, 3.2, 0., &floor);
        }
        self.body = Some(body);
    }

    #[allow(clippy::too_many_arguments)] // one small step and all that acts on it
    fn move_on(
        &mut self,
        s: &Skeleton,
        marks: &Marks,
        body: &Body,
        h: f32,
        run: Vec3,
        spin: f32,
        drag: f32,
        still: f32,
        floor: &dyn Fn(Vec3) -> f32,
    ) {
        let fall = Vec3::NEG_Y * 9.81;
        // How fast a point fixed to the figure goes through the air.
        let frame = |p: Vec3| run + Vec3::new(p.z, 0., -p.x) * spin;
        let keep = (-drag * h).exp();
        let mut was = [Vec3::ZERO; COUNT];
        // How far a hand may still push each point in this step, and the way
        // it has pushed it.
        let mut push = ([2.5 * h; COUNT], [Vec3::ZERO; COUNT]);
        for (i, was) in was.iter_mut().enumerate().skip(ROUND * HELD) {
            let r = (i / ROUND - HELD + 1) as f32 / (DOWN - HELD) as f32;
            let x = self.at[i];
            let own = frame(x);
            let mut v = self.speed[i];
            // Pleats keep their fall: wool wants back to the way it hangs,
            // more so near the belt.
            let hung = self.hung(body, i);
            let pull = lerp(150., 48., r);
            v += (fall * 0.55 + (hung - x) * pull) * h;
            v = own + (v - own) * keep;
            v = own + (v - own).clamp_length_max(5.);
            *was = x;
            self.at[i] = x + (v - own) * h;
        }
        self.at[..ROUND * HELD].copy_from_slice(&body.held);
        for _ in 0..4 {
            self.threads();
            let push = (&mut push.0, &mut push.1);
            self.against(s, marks, body, &mut was, push, floor);
        }
        for (i, was) in was.iter().enumerate().skip(ROUND * HELD) {
            let own = frame(self.at[i]);
            let mut v = (self.at[i] - was) / h - own * still;
            // Cloth under a hand strains against it but goes nowhere, so it
            // is not flung out in the moment the hand leaves.
            if let Some(in_) = push.1[i].try_normalize() {
                v -= in_ * v.dot(in_).min(0.);
            }
            self.speed[i] = own + v;
        }
    }

    /// Keeps the points as far apart as the cloth between them allows.
    fn threads(&mut self) {
        let free = |r: usize| if r < HELD { 0. } else { 1. };
        let at = &mut self.at;
        let mut hold =
            |a: usize, b: usize, wa: f32, wb: f32, [least, most]: [f32; 2], firm: f32| {
                let d = at[b] - at[a];
                let l = d.length();
                let want = l.clamp(least, most);
                let w = wa + wb;
                if w > 0. && l > 1e-6 && (want - l).abs() > 1e-6 {
                    let push = d * ((want / l - 1.) * firm / w);
                    at[a] -= push * wa;
                    at[b] += push * wb;
                }
            };
        for r in 0..DOWN - 1 {
            for c in 0..ROUND {
                let (a, w) = (id(c, r), free(r));
                let l = self.down[a];
                hold(a, id(c, r + 1), w, 1., [0.94 * l, 1.004 * l], 1.);
                let [x, y] = self.across[a];
                hold(a, id(c + 1, r + 1), w, 1., [0.90 * x, 1.05 * x], 0.35);
                hold(
                    id(c + 1, r),
                    id(c, r + 1),
                    w,
                    1.,
                    [0.90 * y, 1.05 * y],
                    0.35,
                );
                if r + 2 < DOWN {
                    let two = l + self.down[id(c, r + 1)];
                    hold(a, id(c, r + 2), w, 1., [0.92 * two, 1.004 * two], 0.40);
                }
            }
        }
        for r in HELD..DOWN {
            for c in 0..ROUND {
                let l = self.around[id(c, r)];
                // Pleats open and close.
                hold(id(c, r), id(c + 1, r), 1., 1., [0.72 * l, 1.10 * l], 0.7);
                // A fold is wide: wool that is pleated does not crumple.
                let two = l + self.around[id(c + 1, r)];
                hold(
                    id(c, r),
                    id(c + 2, r),
                    1.,
                    1.,
                    [0.66 * two, 1.10 * two],
                    0.4,
                );
            }
        }
    }

    /// Keeps the cloth outside the body, and under a hand that lies on it.
    fn against(
        &mut self,
        s: &Skeleton,
        marks: &Marks,
        body: &Body,
        was: &mut [Vec3; COUNT],
        (push, pushed): (&mut [f32; COUNT], &mut [Vec3; COUNT]),
        floor: &dyn Fn(Vec3) -> f32,
    ) {
        let (hips, tilt) = body.hips;
        let level = tilt.inverse();
        let rest = s.bind[PELVIS];
        let presses = body.hands.map(|h| Press::new(h, &body.limbs));
        // A leg that stands has the cloth all round it.
        let upright = body.limbs.map(|(a, b, ..)| {
            let d = b - a;
            d.y.abs() > 0.62 * d.length()
        });
        let front = tilt * Vec3::Z;
        let yaw = Quat::from_rotation_y(front.x.atan2(front.z));
        for i in ROUND * HELD..COUNT {
            let mut x = self.at[i];
            let mut touched = false;
            // A hand presses in what is outside of it.
            for h in &presses {
                let off = x - h.from;
                let high = off.dot(h.along).clamp(h.span[0], h.span[1]);
                let off = off - h.along * high;
                let far = off.dot(h.out);
                let over = far - h.room;
                if far > 0. && over > 0. && over < 0.11 {
                    let beside = (off - h.out * far).length();
                    // What hangs far outside of it, it has gone in under.
                    let firm = h.flat
                        * (1. - smooth((beside - 0.040) / 0.055))
                        * (1. - smooth((over - 0.06) / 0.05));
                    let by = (over * firm).min(push[i]);
                    push[i] -= by;
                    x -= h.out * by;
                    // Pushed aside, not thrown.
                    was[i] -= h.out * by;
                    pushed[i] -= h.out * by;
                }
            }
            // Hips.
            let q = rest + level * (x - hips);
            if q.y > 0.80 && q.y < 1.12 {
                let [front, back, side] = marks.slice(q.y);
                let (mid, half) = ((front + back) * 0.5, (front - back) * 0.5 + OFF);
                let side = side + OFF;
                let v = Vec2::new(q.x / side, (q.z - mid) / half);
                let (x2, y2) = (v.x * v.x, v.y * v.y);
                let r = 0.6 * (x2 + y2).sqrt() + 0.4 * (x2 * x2 + y2 * y2).sqrt().sqrt();
                // Below the hips it gives way to the legs.
                let firm = ((q.y - 0.80) / 0.06).min(1.);
                let mut out = q;
                if r < 1. && r > 1e-4 {
                    let v = v / lerp(1., r, firm);
                    out = Vec3::new(v.x * side, q.y, mid + v.y * half);
                }
                // The seat is rounder than that on either side.
                if v.y < 0. && r < 1.3 && out.x.abs() < 0.9 * side {
                    let seat = marks.seat(side - OFF, out.x, q.y) - OFF;
                    out.z -= (out.z - seat).max(0.) * firm;
                }
                if out != q {
                    x = hips + tilt * (out - rest);
                    touched = true;
                }
            }
            let sewn = self.rest[i % ROUND + ROUND * (HELD - 1)];
            let away = yaw * Vec3::new(sewn.x, 0., sewn.z - rest.z).normalize_or(Vec3::Z);
            for (&limb, upright) in body.limbs.iter().zip(upright) {
                let (a, b, ..) = limb;
                if upright {
                    // Out past it on its own side, also when it has slipped
                    // through to the other.
                    let by = past(limb, x, away);
                    if by > 0. {
                        x += away * by;
                        touched = true;
                    }
                    continue;
                }
                let (p, t) = nearest(a, b, x);
                let r = girth(limb, t);
                let off = x - p;
                let far = off.length_squared();
                if far < r * r && far > 1e-8 {
                    x = p + off * (r / far.sqrt());
                    touched = true;
                }
            }
            if x.y < 0.2 {
                x.y = x.y.max(floor(x) + 0.010);
            }
            if touched {
                // Wool does not slide freely over wool.
                x += (was[i] - x) * 0.06;
            }
            self.at[i] = x;
        }
    }

    /// The figure was put somewhere else, with everything it wears.
    pub fn carry(&mut self, by: Vec3) {
        if let Some((root, _)) = &mut self.root {
            *root += by;
        }
    }

    /// Puts it back the way it was sewn, for somebody too far off to watch it.
    /// It settles by itself when it is moved again. `up` is how much higher
    /// their belt is than where it was sewn on.
    pub fn lay(&mut self, up: f32) {
        for (at, rest) in self.at.iter_mut().zip(&self.rest) {
            *at = *rest + Vec3::Y * up;
        }
        self.speed.fill(Vec3::ZERO);
        self.root = None;
        // Legs it does not know about must not push it.
        self.body = None;
    }

    /// The net, row by row from the belt down.
    pub fn net(&self) -> &[Vec3] {
        &self.at
    }

    /// The net at rest.
    pub fn at_rest(&self) -> &[Vec3] {
        &self.rest
    }
}

impl Body {
    fn lerp(&self, o: &Self, t: f32) -> Self {
        Self {
            held: std::array::from_fn(|i| self.held[i].lerp(o.held[i], t)),
            limbs: std::array::from_fn(|i| {
                let (a, b) = (&self.limbs[i], &o.limbs[i]);
                (a.0.lerp(b.0, t), a.1.lerp(b.1, t), b.2, b.3, b.4)
            }),
            hips: (
                self.hips.0.lerp(o.hips.0, t),
                self.hips.1.slerp(o.hips.1, t),
            ),
            hands: std::array::from_fn(|i| {
                (
                    self.hands[i].0.lerp(o.hands[i].0, t),
                    self.hands[i].1.lerp(o.hands[i].1, t),
                )
            }),
        }
    }
}

/// A hand on the cloth, seen from the leg or the hips behind it.
struct Press {
    /// On the way from the leg to the hand, level with the wrist.
    from: Vec3,
    /// From the wrist to the fingertips, and how far that is.
    along: Vec3,
    span: [f32; 2],
    out: Vec3,
    /// How much room is left between the leg's middle and the palm.
    room: f32,
    /// How flat it lies: a hand that points at the leg presses nothing.
    flat: f32,
}

impl Press {
    fn new((wrist, tip): (Vec3, Vec3), limbs: &[Limb; 4]) -> Self {
        let middle = (wrist + tip) * 0.5;
        // Between the legs it presses toward both.
        let (mut inner, mut total) = (Vec3::ZERO, 0.);
        for (a, b, ..) in &limbs[..2] {
            let (p, _) = nearest(*a, *b, middle);
            let w = p.distance_squared(middle).max(1e-4).powi(-2);
            inner += p * w;
            total += w;
        }
        let inner = inner / total;
        let way = middle - inner;
        let long = tip - wrist;
        let along = long.normalize_or(Vec3::NEG_Y);
        let off = way - along * way.dot(along);
        let out = off.normalize_or(Vec3::Z);
        let from = inner + along * (wrist - inner).dot(along);
        Self {
            from,
            along,
            span: [-0.03, long.length() + 0.02],
            out,
            room: (wrist - from).dot(out) - 0.022,
            flat: smooth((off.length() / way.length().max(1e-4) - 0.45) / 0.35),
        }
    }
}

/// The nearest point between two ends, and how far along it is.
fn nearest(a: Vec3, b: Vec3, p: Vec3) -> (Vec3, f32) {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0., 1.);
    (a + d * t, t)
}

/// How far `p` has to go the way `out` points until it is clear of a limb. What passes over an end or
/// under it is not in its way: the cloth over a thigh is not pushed out by the
/// knee below it.
fn past(limb: Limb, p: Vec3, out: Vec3) -> f32 {
    let (a, b, ..) = limb;
    let d = b - a;
    let long = d.length_squared().max(1e-9);
    let (_, t) = nearest(a, b, p);
    let r = girth(limb, t);
    // Out of a ball, or out of a rod once the way along it is left aside.
    let leave = |off: Vec3, way: Vec3| {
        let (k, along) = (way.length_squared().max(1e-6), off.dot(way));
        let within = along * along - k * (off.length_squared() - r * r);
        (within > 0.).then(|| (within.sqrt() - along) / k)
    };
    let flat = |v: Vec3| v - d * (v.dot(d) / long);
    let Some(by) = leave(flat(p - a), flat(out)) else {
        return 0.;
    };
    let t = (p + out * by - a).dot(d) / long;
    if (0. ..=1.).contains(&t) {
        return by;
    }
    let end = if t < 0. { a } else { b };
    leave(p - end, out).unwrap_or(0.)
}

/// The visible cloth: every point of it, pleats and all, as it rides on the
/// net.
#[derive(Clone, Debug, Default)]
pub struct Cloth {
    points: Vec<Rider>,
}

#[derive(Clone, Copy, Debug)]
struct Rider {
    cell: u32,
    share: Vec2,
    off: Vec3,
    normal: Vec3,
}

/// The net is drawn out finer before the cloth is laid on it.
const FINE: usize = 2;
const WIDE: usize = ROUND * FINE;
const TALL: usize = (DOWN - 1) * FINE + 1;

/// A smooth net through the points of the coarse one, with the way the cloth
/// lies at each of its points: around, down and out.
fn drawn(net: &[Vec3]) -> (Vec<Vec3>, Vec<Mat3>) {
    let mid = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| (b + c) * 0.5625 - (a + d) * 0.0625;
    let mut p = vec![Vec3::ZERO; WIDE * TALL];
    for r in 0..DOWN {
        for c in 0..ROUND {
            let n = |k: usize| net[id(c + ROUND + k - 1, r)];
            p[r * FINE * WIDE + 2 * c] = n(1);
            p[r * FINE * WIDE + 2 * c + 1] = mid(n(0), n(1), n(2), n(3));
        }
    }
    for r in 0..DOWN - 1 {
        for c in 0..WIDE {
            let n = |k: isize| {
                let k = (r as isize + k).clamp(0, DOWN as isize - 1) as usize;
                p[k * FINE * WIDE + c]
            };
            p[(2 * r + 1) * WIDE + c] = mid(n(-1), n(0), n(1), n(2));
        }
    }
    let ways = (0..WIDE * TALL)
        .map(|i| {
            let (c, r) = (i % WIDE, i / WIDE);
            let at = |c: usize, r: usize| p[r * WIDE + c % WIDE];
            let around = at(c + 1, r) - at(c + WIDE - 1, r);
            let down = at(c, (r + 1).min(TALL - 1)) - at(c, r.saturating_sub(1));
            let out = down.cross(around).normalize_or(Vec3::Z);
            let around = (around - out * around.dot(out)).normalize_or(Vec3::X);
            Mat3::from_cols(around, out.cross(around), out)
        })
        .collect();
    (p, ways)
}

impl Cloth {
    /// Lays cloth on the net at rest: each point as `(round, down)` from 0 to
    /// 1, where it is and the way it faces.
    pub fn new(skirt: &Skirt, points: impl Iterator<Item = ([f32; 2], Vec3, Vec3)>) -> Self {
        let (p, ways) = drawn(&skirt.rest);
        let points = points
            .map(|([u, v], at, normal)| {
                let x = u.rem_euclid(1.) * WIDE as f32;
                let y = v.clamp(0., 1.) * (TALL - 1) as f32;
                let (c, r) = (x as usize % WIDE, (y as usize).min(TALL - 2));
                let share = Vec2::new(x.fract(), y - r as f32);
                let mut one = Rider {
                    cell: (r * WIDE + c) as u32,
                    share,
                    off: Vec3::ZERO,
                    normal: Vec3::ZERO,
                };
                let (base, way) = one.under(&p, &ways);
                let back = way.transpose();
                one.off = back * (at - base);
                one.normal = back * normal;
                one
            })
            .collect();
        Self { points }
    }

    /// Where each point of the cloth is now and the way it faces. The net
    /// keeps clear of the legs, but folds reach in between its points: those
    /// lie on the leg as well.
    pub fn over(&self, skirt: &Skirt, mut put: impl FnMut(usize, Vec3, Vec3)) {
        let Some(body) = &skirt.body else {
            self.over_net(&skirt.at, &mut put);
            return;
        };
        self.over_net(&skirt.at, &mut |i, mut p, n| {
            for &limb in &body.limbs {
                let (on, t) = nearest(limb.0, limb.1, p);
                let r = girth(limb, t) - OFF + SKIN;
                let off = p - on;
                let far = off.length_squared();
                if far < r * r && far > 1e-8 {
                    p = on + off * (r / far.sqrt());
                }
            }
            put(i, p, n);
        });
    }

    /// The same over a net that was kept.
    pub fn over_net(&self, net: &[Vec3], put: &mut impl FnMut(usize, Vec3, Vec3)) {
        let (p, ways) = drawn(net);
        for (i, one) in self.points.iter().enumerate() {
            let (base, way) = one.under(&p, &ways);
            put(i, base + way * one.off, way * one.normal);
        }
    }
}

impl Rider {
    fn under(&self, p: &[Vec3], ways: &[Mat3]) -> (Vec3, Mat3) {
        let a = self.cell as usize;
        let c = a % WIDE;
        let b = a - c + (c + 1) % WIDE;
        let Vec2 { x, y } = self.share;
        let w = [(1. - x) * (1. - y), x * (1. - y), (1. - x) * y, x * y];
        let at = [a, b, a + WIDE, b + WIDE];
        let mut base = Vec3::ZERO;
        let (mut around, mut out) = (Vec3::ZERO, Vec3::ZERO);
        for (i, w) in at.into_iter().zip(w) {
            base += p[i] * w;
            around += ways[i].x_axis * w;
            out += ways[i].z_axis * w;
        }
        let out = out.normalize_or(Vec3::Z);
        let around = (around - out * around.dot(out)).normalize_or(Vec3::X);
        (base, Mat3::from_cols(around, out.cross(around), out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leg_pushes_only_the_cloth_that_lies_on_it() {
        let (knee, foot) = (Vec3::new(0., 0.5, 0.2), Vec3::new(0., 0.1, 0.2));
        let by = |p: Vec3| past((knee, foot, 0.067, 0.037, 0.), p, Vec3::Z);
        // Straight above the knee, at the height of the hips.
        assert_eq!(by(Vec3::new(0., 0.85, 0.1)), 0.);
        // On the leg, behind it, and just over the end of it.
        for p in [
            Vec3::new(0.01, 0.3, 0.2),
            Vec3::new(0., 0.4, 0.05),
            Vec3::new(0., 0.55, 0.2),
        ] {
            let q = p + Vec3::Z * by(p);
            let (on, _) = nearest(knee, foot, q);
            assert!(q.z > 0.2 && q.distance(on) > 0.045, "{p} to {q}");
        }
        assert!(by(Vec3::new(0., 0.3, 0.4)) <= 0.);
    }

    #[test]
    fn the_ground_is_asked_for_only_a_few_times() {
        let asked = Cell::new(0);
        let slope = |p: Vec3| {
            asked.set(asked.get() + 1);
            0.3 * p.x - 0.2 * p.z
        };
        let near = Near::default();
        for k in 0..4000 {
            let a = k as f32 * 0.37;
            let p = Vec3::new(a.cos(), 0., a.sin()) * (0.6 * (k as f32 / 4000.));
            assert!((near.at(p, &slope) - (0.3 * p.x - 0.2 * p.z)).abs() < 1e-4);
        }
        assert!(asked.get() <= SPOTS * SPOTS, "{}", asked.get());
        // Farther out it is asked for itself.
        assert!((near.at(Vec3::X * 3., &slope) - 0.9).abs() < 1e-5);
    }
}
