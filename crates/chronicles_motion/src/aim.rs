//! What a body means to do at one moment, and how it gets there from what it
//! was doing.
use crate::{
    hand::{Hang, Hold},
    math::reach,
    pose::Digits,
};
use glam::{Quat, Vec2, Vec3};

/// How somebody is held who does not stand on their own feet: carried, laid
/// down or sat on something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    /// The middle of the pelvis, in the figure's own space, and how it is
    /// turned.
    pub at: Vec3,
    pub turn: Quat,
    pub legs: [Bent; 2],
    /// How much of the trunk and of the legs is held like this, 0 to 1. The
    /// rest of them stands.
    pub much: [f32; 2],
}

/// A leg by its joints: the thigh forward, outward and turned out, seen from
/// the pelvis, then how far the knee is bent and the foot stretched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bent {
    pub thigh: Vec3,
    pub knee: f32,
    pub foot: f32,
}

/// Values of somebody laid down that blend as plain numbers, the last two
/// being how much of it there is.
pub const LAID: usize = 18;

impl Laid {
    pub fn values(&self) -> [f32; LAID] {
        let turn = crate::math::log(self.turn);
        let [a, b] = self.legs;
        let leg = |l: Bent| [l.thigh.x, l.thigh.y, l.thigh.z, l.knee, l.foot];
        let (a, b) = (leg(a), leg(b));
        std::array::from_fn(|i| match i {
            0..=2 => self.at[i],
            3..=5 => turn[i - 3],
            6..=10 => a[i - 6],
            11..=15 => b[i - 11],
            _ => self.much[i - 16],
        })
    }

    pub fn from_values(v: &[f32]) -> Self {
        let leg = |v: &[f32]| Bent {
            thigh: Vec3::new(v[0], v[1], v[2]),
            knee: v[3],
            foot: v[4],
        };
        Self {
            at: Vec3::new(v[0], v[1], v[2]),
            turn: crate::math::exp(Vec3::new(v[3], v[4], v[5])),
            legs: [leg(&v[6..11]), leg(&v[11..16])],
            much: [v[16], v[17]].map(|m| m.clamp(0., 1.)),
        }
    }
}

/// What the hands do to the hair, for whoever draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strands {
    /// How far it is gathered, from 0, hanging loose, to 1, tied up. `None`
    /// leaves it as it is worn.
    pub gathered: Option<f32>,
    /// How much of the band that holds it is in its place.
    pub band: f32,
    pub wound: Option<Wound>,
    /// How far the hair before each ear is pushed behind it.
    pub tucked: [Option<f32>; 2],
}

/// A strand round the forefinger of one hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wound {
    pub hand: usize,
    /// How many times it goes round.
    pub turns: f32,
    /// How firmly the finger has it: at 0 it hangs free.
    pub hold: f32,
}

/// Turns are `(forward bend, turn to the left, left side up)` in radians and
/// are counted from an upright body, except that each part of the trunk
/// carries the parts above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// The pelvis from where balance would put it: left, up, forward.
    pub shift: Vec3,
    pub pelvis: Vec3,
    /// Small of the back and lower ribs.
    pub waist: Vec3,
    pub chest: Vec3,
    pub neck: Vec3,
    pub head: Vec3,
    /// Shoulders: up, forward.
    pub girdle: [[f32; 2]; 2],
    /// How much the head keeps to what it looks at, whatever the trunk does.
    pub look: f32,
    /// Where the weight is: -1 all on the right foot, 1 on the left.
    pub weight: f32,
    /// Knees apart or, below zero, together.
    pub knees: f32,
    /// Weight toward the toes or, below zero, the heels.
    pub toward: f32,
    pub hands: [Hold; 2],
    pub digits: [Digits; 2],
    /// The hand that is placed first; the other may rest on it.
    pub first: usize,
    /// Where the feet stand, left and forward of the body, and how far they
    /// point outward.
    pub feet: [Vec2; 2],
    pub turns: [f32; 2],
    /// The whole person moved from where the game has them: left, forward.
    pub travel: Vec2,
    /// How far each standing foot lifts its toes, the heel staying down, or
    /// below zero its heel.
    pub tap: [f32; 2],
    /// How far they stand on tiptoe, in radians of the sole.
    pub tiptoe: f32,
    /// Set for somebody who does not stand at all.
    pub laid: Option<Laid>,
    pub hair: Strands,
}

/// Values of an aim that blend as plain numbers.
pub const PLAIN: usize = 27;

impl Aim {
    /// Upright on both feet with the arms down.
    pub fn plainly() -> Self {
        Self {
            shift: Vec3::ZERO,
            pelvis: Vec3::ZERO,
            waist: Vec3::ZERO,
            chest: Vec3::ZERO,
            neck: Vec3::ZERO,
            head: Vec3::ZERO,
            girdle: [[0.; 2]; 2],
            look: 0.,
            weight: 0.,
            knees: 0.,
            toward: 0.,
            hands: [Hold::Hang(Hang::default()); 2],
            digits: [Digits::loose(); 2],
            first: 0,
            feet: [Vec2::new(-0.1, 0.), Vec2::new(0.1, 0.)],
            turns: [0.; 2],
            travel: Vec2::ZERO,
            tap: [0.; 2],
            tiptoe: 0.,
            laid: None,
            hair: Strands::default(),
        }
    }

    /// The way somebody who weighs this much, from 0 to 1, and looks this old
    /// holds themselves. The years bend knees and back, and the head is
    /// lifted to look ahead. A belly is carried in front and held against
    /// with the back.
    pub fn carried(heavy: f32, old: f32) -> Self {
        Self {
            shift: Vec3::new(0., -0.020 * old, 0.),
            pelvis: Vec3::new(0.05 * heavy - 0.04 * old, 0., 0.),
            waist: Vec3::new(0.09 * old - 0.10 * heavy, 0., 0.),
            chest: Vec3::new(0.21 * old - 0.02 * heavy, 0., 0.),
            neck: Vec3::new(0.10 * old, 0., 0.),
            head: Vec3::new(-0.05 * old, 0., 0.),
            girdle: [[0., 0.09 * old]; 2],
            ..Self::plainly()
        }
    }

    pub fn plain(&self) -> [f32; PLAIN] {
        let (s, p, w, c, n, h) = (
            self.shift,
            self.pelvis,
            self.waist,
            self.chest,
            self.neck,
            self.head,
        );
        let g = self.girdle;
        [
            s.x,
            s.y,
            s.z,
            p.x,
            p.y,
            p.z,
            w.x,
            w.y,
            w.z,
            c.x,
            c.y,
            c.z,
            n.x,
            n.y,
            n.z,
            h.x,
            h.y,
            h.z,
            g[0][0],
            g[0][1],
            g[1][0],
            g[1][1],
            self.look,
            self.knees,
            self.travel.x,
            self.travel.y,
            self.tiptoe,
        ]
    }

    pub fn set_plain(&mut self, v: &[f32; PLAIN]) {
        let at = |i: usize| Vec3::new(v[i], v[i + 1], v[i + 2]);
        self.shift = at(0);
        self.pelvis = at(3);
        self.waist = at(6);
        self.chest = at(9);
        self.neck = at(12);
        self.head = at(15);
        self.girdle = [[v[18], v[19]], [v[20], v[21]]];
        self.look = v[22];
        self.knees = v[23];
        self.travel = Vec2::new(v[24], v[25]);
        self.tiptoe = v[26];
    }

    /// Bends the trunk by `a` in all, the way a back bends: hips first.
    pub fn bend(&mut self, a: f32) -> &mut Self {
        self.pelvis.x += 0.42 * a;
        self.waist.x += 0.36 * a;
        self.chest.x += 0.22 * a;
        self
    }

    /// Turns the trunk to the left by `a` in all, mostly in the ribs.
    pub fn twist(&mut self, a: f32) -> &mut Self {
        self.pelvis.y += 0.28 * a;
        self.waist.y += 0.30 * a;
        self.chest.y += 0.42 * a;
        self
    }

    /// Leans the trunk to the figure's right by `a`.
    pub fn lean(&mut self, a: f32) -> &mut Self {
        self.pelvis.z += 0.20 * a;
        self.waist.z += 0.45 * a;
        self.chest.z += 0.35 * a;
        self
    }

    /// Lifts both shoulders and brings them forward.
    pub fn shrug(&mut self, up: f32, forward: f32) -> &mut Self {
        for g in &mut self.girdle {
            g[0] += up;
            g[1] += forward;
        }
        self
    }

    pub fn hang(&mut self, side: usize, f: impl FnOnce(&mut Hang)) -> &mut Self {
        let mut h = match self.hands[side] {
            Hold::Hang(h) => h,
            Hold::On(_) => Hang::default(),
        };
        f(&mut h);
        self.hands[side] = Hold::Hang(h);
        self
    }

    /// Zero-allocation procedural morphism between two full-body `Aim` states
    /// with independent staggered weights for body, head, and each hand.
    pub fn morph(from: &Self, to: &Self, w_body: f32, w_head: f32, w_hands: [f32; 2]) -> Self {
        let wb = w_body.clamp(0., 1.);
        let wh = w_head.clamp(0., 1.);
        let wl = w_hands.map(|w| w.clamp(0., 1.));
        let lf = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let laid = match (from.laid, to.laid) {
            (Some(a), Some(b)) => {
                let va = a.values();
                let vb = b.values();
                let blended: [f32; LAID] = std::array::from_fn(|i| lf(va[i], vb[i], wb));
                Some(Laid::from_values(&blended))
            }
            (Some(mut a), None) => {
                let scale = 1. - wb;
                if scale <= 1e-3 {
                    None
                } else {
                    a.much = a.much.map(|m| m * scale);
                    Some(a)
                }
            }
            (None, Some(mut b)) => {
                if wb <= 1e-3 {
                    None
                } else {
                    b.much = b.much.map(|m| m * wb);
                    Some(b)
                }
            }
            (None, None) => None,
        };
        Self {
            shift: from.shift.lerp(to.shift, wb),
            pelvis: from.pelvis.lerp(to.pelvis, wb),
            waist: from.waist.lerp(to.waist, wb),
            chest: from.chest.lerp(to.chest, wb),
            neck: from.neck.lerp(to.neck, wh),
            head: from.head.lerp(to.head, wh),
            girdle: [0, 1].map(|k| {
                [
                    lf(from.girdle[k][0], to.girdle[k][0], wl[k]),
                    lf(from.girdle[k][1], to.girdle[k][1], wl[k]),
                ]
            }),
            look: lf(from.look, to.look, wh),
            weight: lf(from.weight, to.weight, wb),
            knees: lf(from.knees, to.knees, wb),
            toward: lf(from.toward, to.toward, wb),
            hands: [0, 1].map(|k| from.hands[k].morph(&to.hands[k], wl[k])),
            digits: [0, 1].map(|k| from.digits[k].lerp(&to.digits[k], wl[k])),
            first: to.first,
            feet: [0, 1].map(|k| from.feet[k].lerp(to.feet[k], wb)),
            turns: [0, 1].map(|k| lf(from.turns[k], to.turns[k], wb)),
            travel: from.travel.lerp(to.travel, wb),
            tap: [0, 1].map(|k| lf(from.tap[k], to.tap[k], wb)),
            tiptoe: lf(from.tiptoe, to.tiptoe, wb),
            laid,
            hair: if wl[0].max(wl[1]) < 0.45 {
                from.hair
            } else {
                to.hair
            },
        }
    }
}

/// When each part of the body sets off, and how long it takes, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub head: [f32; 2],
    pub trunk: [f32; 2],
    pub hips: [f32; 2],
    pub hands: [[f32; 2]; 2],
}

impl Pace {
    /// The whole body in about `long` seconds: the head first, then the
    /// trunk, the arms a little later and not together.
    pub fn of(long: f32) -> Self {
        Self {
            head: [0., 0.85 * long],
            trunk: [0.05 * long, long],
            hips: [0.02 * long, 1.05 * long],
            hands: [[0.06 * long, 0.95 * long], [0.16 * long, long]],
        }
    }

    /// One hand sets off after `wait` and takes `long`.
    pub fn hand(mut self, side: usize, wait: f32, long: f32) -> Self {
        self.hands[side] = [wait, long];
        self
    }

    /// One hand goes on with what it is doing: its place may move, but it
    /// does not set off for it again.
    pub fn keep(mut self, side: usize) -> Self {
        self.hands[side] = [0., 0.];
        self
    }

    pub fn head(mut self, wait: f32, long: f32) -> Self {
        self.head = [wait, long];
        self
    }

    pub fn trunk(mut self, wait: f32, long: f32) -> Self {
        self.trunk = [wait, long];
        self
    }

    pub fn hips(mut self, wait: f32, long: f32) -> Self {
        self.hips = [wait, long];
        self
    }

    /// The same, `k` times as long.
    pub fn slower(mut self, k: f32) -> Self {
        for p in [&mut self.head, &mut self.trunk, &mut self.hips] {
            *p = p.map(|v| v * k);
        }
        self.hands = self.hands.map(|h| h.map(|v| v * k));
        self
    }

    /// Ensures a smooth, organically staggered A -> B morphism floor without
    /// ever speeding up an already slower transition or disturbing a kept hand.
    pub fn morphism(mut self, lead: usize, min_span: f32) -> Self {
        self.head[1] = self.head[1].max(0.85 * min_span);
        self.trunk[1] = self.trunk[1].max(min_span);
        self.hips[1] = self.hips[1].max(1.05 * min_span);
        let lead = lead.min(1);
        let off = 1 - lead;
        if self.hands[lead] != [0., 0.] {
            self.hands[lead][0] = self.hands[lead][0].max(0.05 * min_span);
            self.hands[lead][1] = self.hands[lead][1].max(0.95 * min_span);
        }
        if self.hands[off] != [0., 0.] {
            self.hands[off][0] = self.hands[off][0].max(0.13 * min_span);
            self.hands[off][1] = self.hands[off][1].max(min_span);
        }
        self
    }

    /// Leaves each part the time it needs for the way it still has to go,
    /// `off` being how far the plain values of the aim are. A start can be
    /// as sudden as it likes: nobody is up from a squat at once.
    pub fn at_most(mut self, off: &[f32; PLAIN]) -> Self {
        // The fastest moment of a glide is 1.875 times its mean.
        let need = |far: f32, most: f32| 1.875 * far.abs() / most;
        let bend = need(off[3] + off[6] + off[9], 3.6);
        let hips = need(off[1], 1.25)
            .max(need(off[0].hypot(off[2]), 1.1))
            .max(need(off[24].hypot(off[25]), 1.7) / 1.25);
        let head = need(off[12] + off[15], 5.5).max(need(off[13] + off[16], 6.5));
        self.hips[1] = self.hips[1].max(hips).max(bend);
        self.trunk[1] = self.trunk[1].max(bend).max(need(off[7] + off[10], 4.));
        self.head[1] = self.head[1].max(head).max(0.6 * bend);
        self
    }

    /// For the plain values of an aim.
    pub fn plain(&self, i: usize) -> [f32; 2] {
        match i {
            0..=5 | 23 | 26 => self.hips,
            // Moving off takes the time of the steps that carry it.
            24 | 25 => [self.hips[0] + 0.08, (1.25 * self.hips[1]).max(0.50)],
            6..=11 => self.trunk,
            12..=17 | 22 => self.head,
            // Each shoulder sets off with its hand, a touch before.
            18 | 19 => [self.hands[0][0] * 0.7, self.hands[0][1] * 0.9],
            _ => [self.hands[1][0] * 0.7, self.hands[1][1] * 0.9],
        }
    }
}

/// Carries a set of numbers from where they are, at the speed they have, to
/// a goal that may itself move, with the least jerk.
#[derive(Clone, Copy, Debug)]
pub struct Glide<const N: usize> {
    from: [f32; N],
    speed: [f32; N],
    span: [[f32; 2]; N],
    t: f32,
}

impl<const N: usize> Default for Glide<N> {
    fn default() -> Self {
        Self {
            from: [0.; N],
            speed: [0.; N],
            span: [[0., 1e-3]; N],
            t: 1e3,
        }
    }
}

impl<const N: usize> Glide<N> {
    /// `off` is how far each value is from its new goal and `speed` how fast
    /// it is moving.
    pub fn start(&mut self, off: [f32; N], speed: [f32; N], span: impl Fn(usize) -> [f32; 2]) {
        *self = Self {
            from: off,
            speed,
            span: std::array::from_fn(|i| {
                let [wait, long] = span(i);
                [wait.max(0.), long.max(0.05)]
            }),
            t: 0.,
        };
    }

    pub fn tick(&mut self, dt: f32) {
        self.t += dt;
    }

    /// Leaves at this speed.
    pub fn leave_at(&mut self, speed: [f32; N]) {
        self.speed = speed;
    }

    /// Whether all of it has arrived.
    pub fn over(&self) -> bool {
        self.span.iter().all(|[wait, long]| self.t > wait + long)
    }

    /// When the last of them arrives.
    pub fn ends(&self) -> f32 {
        self.span
            .iter()
            .fold(0., |last, [wait, long]| last.max(wait + long))
    }

    /// The longest that any of them takes.
    pub fn longest(&self) -> f32 {
        self.span.iter().fold(0., |most, [_, long]| long.max(most))
    }

    /// Takes `k` times as long as it was going to.
    pub fn stretch(&mut self, k: f32) {
        for [_, long] in &mut self.span {
            *long *= k;
        }
    }

    /// Lets one of the numbers set out later, and take only a share of its
    /// time, both counted in what it had.
    pub fn within(&mut self, i: usize, later: f32, share: f32) {
        let [wait, long] = &mut self.span[i];
        *wait += later * *long;
        *long *= share;
    }

    /// How much there is, `soon` seconds from now, of a way round that number
    /// `i` makes: nothing at both ends and all of it half way.
    pub fn aside(&self, i: usize, soon: f32) -> f32 {
        let [wait, long] = self.span[i];
        let t = ((self.t + soon - wait) / long).clamp(0., 1.);
        (4. * t * (1. - t)).powi(3)
    }

    /// What is still to be added to each goal.
    pub fn left(&self) -> [f32; N] {
        self.left_of(&self.from)
    }

    /// The same when the place it left is `off` from where the goal is now.
    pub fn left_of(&self, off: &[f32; N]) -> [f32; N] {
        self.left_in(off, 0.)
    }

    /// The same, `soon` seconds from now.
    pub fn left_in(&self, off: &[f32; N], soon: f32) -> [f32; N] {
        let t = self.t + soon;
        std::array::from_fn(|i| {
            let [wait, long] = self.span[i];
            let away = off[i] * (1. - reach((t - wait) / long));
            // The speed it had is spent over its own short while.
            let over = (wait + long).min(0.42);
            let s = (t / over).min(1.);
            let coast = s - s * s * s * (6. - s * (8. - 3. * s));
            away + self.speed[i] * over * coast
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glide_leaves_and_arrives_without_a_jolt() {
        let mut g = Glide::<2>::default();
        g.start([1., -0.4], [0.8, 3.], |i| [0.1 * i as f32, 0.6]);
        let dt = 0.002;
        let (mut last, mut speed) = (g.left(), [0.8, 3.]);
        for _ in 0..500 {
            g.tick(dt);
            let now = g.left();
            for i in 0..2 {
                let v = (now[i] - last[i]) / dt;
                assert!((v - speed[i]).abs() < 0.2, "{i} {v} {}", speed[i]);
                speed[i] = v;
            }
            last = now;
        }
        assert!(last.iter().all(|x| x.abs() < 1e-5));
    }
}
