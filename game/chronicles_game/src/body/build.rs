//! What weight and years make of a body.
//!
//! Sculpted over the finished shape of somebody of thirty who is neither fat
//! nor thin, the one the sliders make. Fat gathers where it does with people:
//! on a man over the belly and the sides, on a woman round the hips, the
//! seat and the thighs, on both under the chin and on the upper arms.
//! Whoever wastes away loses first what is soft and then the muscle, until
//! the cheeks fall in. Years take from the limbs and round the back.
//!
//! Bones stay as they are: joints do not move, and neither does anything at
//! the midline from one side to the other.
use super::{Vec2, Vec3};

/// Somebody's build, from their weight and their years.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Build {
    pub broad: bool,
    /// How fat, and how thin, 0 to 1. One of them is always 0.
    pub fat: f32,
    pub thin: f32,
    /// How old they look: 0 up to forty, 1 at ninety.
    pub old: f32,
}

fn bell(v: f32) -> f32 {
    (-v * v).exp()
}

/// A bell that falls away differently above and below.
fn hump(h: f32, at: f32, up: f32, down: f32) -> f32 {
    bell((h - at) / if h > at { up } else { down })
}

fn ramp(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn gauss(x: f32, y: f32) -> f32 {
    (-x * x - y * y).exp()
}

impl Build {
    /// `weight` from -100 to 100.
    pub fn new(broad: bool, weight: i8, years: u8) -> Self {
        let w = f32::from(weight) / 100.;
        let y = ((f32::from(years) - 40.) / 50.).clamp(0., 1.1);
        Self {
            broad,
            fat: w.max(0.),
            thin: (-w).max(0.),
            old: y.powf(1.15),
        }
    }

    pub fn plain(&self) -> bool {
        self.fat == 0. && self.thin == 0. && self.old == 0.
    }

    /// How far the trunk goes out at height `h`: in front, to each side and
    /// behind.
    fn grown(&self, h: f32) -> [f32; 3] {
        let (f, t, o) = (self.fat, self.thin, self.old);
        // Past a point the belly takes most of it.
        let big = f * (0.72 + 0.28 * f);
        let belt = bell((h - 1.057) / 0.030);
        let more = if self.broad {
            [
                // Cloth falls from there, it does not follow the belly in.
                big * 0.126 * hump(h, 1.085, 0.170, 0.190) + f * 0.030 * hump(h, 1.275, 0.07, 0.09)
                    - big * 0.012 * belt,
                f * (0.062 * hump(h, 1.075, 0.19, 0.12) + 0.026 * bell((h - 0.90) / 0.12))
                    + f * 0.016 * bell((h - 1.31) / 0.07),
                f * (0.020 * bell((h - 1.10) / 0.20) + 0.026 * bell((h - 0.925) / 0.08))
                    + f * 0.018 * bell((h - 1.385) / 0.07),
            ]
        } else {
            [
                big * (0.098 * hump(h, 1.045, 0.150, 0.120) + 0.018 * bell((h - 0.93) / 0.10))
                    + f * 0.020 * hump(h, 1.255, 0.06, 0.07)
                    - big * 0.014 * belt,
                f * (0.050 * hump(h, 1.065, 0.17, 0.10) + 0.052 * hump(h, 0.885, 0.11, 0.14))
                    + f * 0.014 * bell((h - 1.29) / 0.07),
                f * (0.018 * bell((h - 1.13) / 0.18) + 0.046 * hump(h, 0.925, 0.075, 0.10))
                    + f * 0.014 * bell((h - 1.385) / 0.07),
            ]
        };
        // Wasting: the belly falls in, the seat goes flat, the ribs narrow.
        let (seat, hips, chest) = if self.broad {
            (0.024, 0.014, 0.018)
        } else {
            (0.040, 0.026, 0.030)
        };
        let less = [
            0.028 * bell((h - 1.10) / 0.10)
                + 0.014 * bell((h - 0.95) / 0.08)
                + chest * hump(h, 1.262, 0.06, 0.075),
            0.022 * bell((h - 1.10) / 0.12)
                + hips * hump(h, 0.885, 0.09, 0.14)
                + 0.014 * bell((h - 1.29) / 0.08),
            seat * bell((h - 0.925) / 0.075) + 0.010 * bell((h - 1.2) / 0.15),
        ];
        // Years: a soft belly, a flat seat, and a back that has gone round.
        let years = [
            0.010 * bell((h - 1.05) / 0.09) - 0.010 * bell((h - 1.29) / 0.08),
            0.004 * bell((h - 1.07) / 0.09) - 0.006 * bell((h - 1.31) / 0.08),
            0.016 * bell((h - 1.345) / 0.085) - 0.012 * bell((h - 0.925) / 0.07),
        ];
        std::array::from_fn(|i| more[i] - t * less[i] + o * years[i])
    }

    /// The trunk, and what is worn round it: a point of its surface at rest.
    pub fn trunk(&self, v: Vec3) -> Vec3 {
        self.round(v, self.grown(v.y))
    }

    /// The same for wool that hangs from the belt: from where the body is
    /// widest it goes straight down.
    pub fn cloth(&self, v: Vec3) -> Vec3 {
        let mut most = self.grown(v.y);
        for k in 1..6 {
            let above = self.grown((v.y + 0.03 * k as f32).min(1.05));
            for (m, a) in most.iter_mut().zip(above) {
                *m = m.max(a);
            }
        }
        self.round(v, most)
    }

    fn round(&self, v: Vec3, [ahead, wide, back]: [f32; 3]) -> Vec3 {
        if self.plain() {
            return v;
        }
        // Which way round it is: in front, behind or beside.
        let flat = Vec2::new(v.x.abs(), v.z);
        let far = flat.length().max(1e-4);
        let way = flat / far;
        let front = way.y.max(0.).powf(1.25);
        let rear = (-way.y).max(0.).powf(1.25);
        let beside = way.x.powf(1.6);
        let out = (front * ahead + beside * wide + rear * back).max(-0.45 * far);
        // A belly hangs: what is far out sinks a little.
        let big = self.fat * (0.72 + 0.28 * self.fat);
        let sag = big * front * 0.020 * hump(v.y, 1.09, 0.13, 0.07);
        Vec3::new(
            v.x + v.x.signum() * way.x * out,
            v.y - sag,
            v.z + way.y * out,
        )
    }

    /// How much thicker the limbs are than they were drawn: over the elbow,
    /// under it, over the knee, under it.
    pub fn limbs(&self) -> [f32; 4] {
        let (f, t, o) = (self.fat, self.thin, self.old);
        let more = if self.broad {
            [0.30, 0.17, 0.24, 0.15]
        } else {
            [0.36, 0.17, 0.31, 0.17]
        };
        let less = [0.36, 0.25, 0.33, 0.29];
        let aged = [0.10, 0.06, 0.11, 0.11];
        std::array::from_fn(|i| 1. + f * more[i] - t * less[i] - o * aged[i] * (1. - 0.6 * f))
    }

    /// A point of a leg at rest, `v`: round the bone of the thigh and of the
    /// shin. The foot is in its boot.
    pub fn leg(&self, v: Vec3) -> Vec3 {
        let [_, _, thigh, calf] = self.limbs();
        let h = v.y;
        // Most at the top of the thigh, little at the knee and none in the
        // shaft of the boot.
        let top = hump(h, 0.72, 0.17, 0.155);
        let low = hump(h, 0.350, 0.085, 0.090);
        let knee = bell((h - 0.50) / 0.055);
        let by = (thigh - 1.) * top + (calf - 1.) * low + 0.30 * (thigh - 1.) * knee;
        if by == 0. {
            return v;
        }
        let side = v.x.signum();
        let axis = Vec2::new(0.092, 0.012);
        let off = Vec2::new(v.x.abs(), v.z) - axis;
        let mut to = axis + off * (1. + by);
        // The two thighs meet, they do not go through each other.
        if off.x < 0. && by > 0. {
            let room = (v.x.abs() - 0.004).max(0.);
            let in_ = -off.x * by;
            to.x = v.x.abs() - room * (1. - (-in_ / room.max(1e-4)).exp());
        }
        Vec3::new(side * to.x, h, to.y)
    }

    /// How much thicker an arm is at height `h` than it was drawn, over the
    /// distance from its bone. `behind` is how far back from it a point lies.
    pub fn arm(&self, h: f32, behind: f32) -> f32 {
        if self.plain() {
            return 0.;
        }
        let [upper, lower, ..] = self.limbs();
        let by = (upper - 1.) * hump(h, 1.215, 0.115, 0.105)
            + (lower - 1.) * (hump(h, 1.000, 0.075, 0.095) + 0.45 * bell((h - 1.10) / 0.04));
        // What is soft hangs at the back of the arm, away from the bone.
        by * (1. + 0.35 * self.fat * ramp(behind / 0.05))
    }

    /// The trunk and the legs under it, all in one: a point of the skin at
    /// rest of which `arm` is the share that goes with an arm.
    pub fn figure(&self, v: Vec3, arm: f32) -> Vec3 {
        if self.plain() || arm >= 1. {
            return v;
        }
        let h = v.y;
        let trunk = (self.trunk(v) - v) * ramp((h - 0.70) / 0.16) * ramp((1.47 - h) / 0.06);
        let leg = (self.leg(v) - v) * ramp((0.90 - h) / 0.12);
        v + (trunk + leg) * (1. - arm)
    }

    /// How much wider the neck is, sideways and in depth.
    pub fn neck(&self) -> Vec2 {
        let (f, t, o) = (self.fat, self.thin, self.old);
        Vec2::new(
            1. + 0.21 * f - 0.11 * t - 0.03 * o,
            1. + 0.15 * f - 0.09 * t - 0.03 * o,
        )
    }

    /// The soft parts of a face, in millimetres from between the eyes: how
    /// far the point at rest `v` moves. `v` is where it is on the plain face.
    pub fn face(&self, v: Vec3) -> Vec3 {
        if self.plain() {
            return Vec3::ZERO;
        }
        let side = if v.x < 0. { -1. } else { 1. };
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        let ahead = ramp((z + 60.) / 50.);
        // Neither the lids nor the lips are soft.
        let lids = 1. - gauss((x - 31.) / 19., (y - 1.) / 10.5).sqrt();
        let lips = 1. - gauss(x / 27., (y + 67.) / 13.).sqrt();
        let mut q = Vec3::ZERO;
        let (f, t, o) = (self.fat, self.thin, self.old);
        // Below the jaw: how far round from the front, how far from the
        // middle of the neck, and where on the way from there to the jaw.
        let low = ramp((-y - 84.) / 16.) * ramp((y + 158.) / 34.);
        let flat = Vec2::new(x, z + 70.);
        let (r, round) = (flat.length().max(1.), flat.x.atan2(flat.y));
        let jaw = 46. + 47. * bell(round / 0.72);
        let share = ((r - 40.) / (jaw - 40.)).clamp(0., 1.);
        let away = Vec3::new(side * flat.x / r, 0., flat.y / r);
        if f > 0. {
            let cheek = gauss((x - 45.) / 21., (y + 40.) / 27.) * ahead * lids * lips;
            q += f * cheek * Vec3::new(side * 6.2, -1.0, 5.0);
            let jowl = gauss((x - 47.) / 23., (y + 78.) / 26.) * ramp((z + 84.) / 60.);
            q += f * jowl * Vec3::new(side * 8.0, -3.2, 3.6);
            let temple = gauss((x - 66.) / 16., (y - 8.) / 26.) * ahead;
            q += f * temple * Vec3::new(side * 2.0, 0., 0.6);
            // The corner between the jaw and the neck fills up, deepest in
            // front, where it makes a second chin.
            let floor = bell((share - 0.48) / 0.40) * bell(round / 0.95) * low;
            q += f * floor * (Vec3::NEG_Y * 15. + away * 3.5);
            let throat = bell(share / 0.42) * bell(round / 1.25) * low;
            q += f * throat * (away * 11. - Vec3::Y * 2.);
        }
        if t > 0. {
            let hollow = gauss((x - 43.) / 15., (y + 54.) / 19.) * ahead * lips;
            q -= t * hollow * Vec3::new(side * 4.6, 0., 6.2);
            let temple = gauss((x - 66.) / 14., (y - 12.) / 20.) * ahead;
            q -= t * temple * Vec3::new(side * 4.0, 0., 1.6);
            let ridge = gauss((x - 54.) / 11., (y + 21.) / 8.) * ahead;
            q += t * ridge * Vec3::new(side * 1.0, 0., 1.0);
            // The jaw stands out over a neck that has fallen in.
            let floor = bell((share - 0.45) / 0.40) * bell(round / 1.1) * low;
            q += t * floor * (Vec3::Y * 3.0 - away * 1.0);
            let edge = gauss((x - 44.) / 16., (y + 84.) / 9.) * ramp((z + 60.) / 40.);
            q -= t * edge * Vec3::new(side * 1.6, 0., 0.8);
        }
        if o > 0. {
            // The pads of the cheeks go down and lie on the fold by the
            // mouth and on the edge of the jaw.
            let malar = gauss((x - 37.) / 17., (y + 20.) / 13.) * ahead * lids;
            q -= o * malar * Vec3::new(side * 0.6, 1.8, 3.0);
            // From the wing of the nose to beside the mouth, and on down.
            let (off, on) = beside(Vec2::new(x, y), Vec2::new(17., -39.), Vec2::new(32., -72.));
            let heavy = o * (1. - 0.75 * t) * on * ahead;
            q += heavy * bell((off - 7.) / 6.5) * Vec3::new(side * 0.8, -2.2, 3.0);
            q -= heavy * bell(off / 3.6) * Vec3::Z * 2.0;
            let (off, on) = beside(Vec2::new(x, y), Vec2::new(28., -74.), Vec2::new(33., -94.));
            q -= o * on * ahead * bell(off / 4.0) * Vec3::new(side * 0.4, 0., 1.6);
            let jowl = gauss((x - 39.) / 12., (y + 90.) / 12.) * ramp((z + 46.) / 40.);
            q += o * jowl * Vec3::new(side * 2.4, -5.0, 1.2) * (1. - 0.5 * t);
            let temple = gauss((x - 66.) / 14., (y - 12.) / 20.) * ahead;
            q -= o * temple * Vec3::new(side * 2.8, 0., 1.2);
            let hollow = gauss((x - 47.) / 13., (y + 50.) / 15.) * ahead * lips;
            q -= o * hollow * Vec3::new(side * 1.8, 0., 2.2) * (1. - f);
            // Bags under the eyes, and the furrow below them.
            let bag = gauss((x - 30.) / 12., (y + 14.5) / 4.6) * ahead;
            q += o * bag * Vec3::new(0., -0.8, 1.7);
            let furrow = gauss((x - 27.) / 13., (y + 21.5 - 0.10 * (x - 27.)) / 3.6) * ahead;
            q -= o * furrow * Vec3::Z * 1.9;
            // The tip of the nose sinks, and grows a little.
            let nose = gauss(x / 13., (y + 40.) / 12.) * ramp((z - 2.) / 14.);
            q += o * nose * Vec3::new(side * 0.9 * ramp(x / 9.), -2.8, 0.5);
            // Loose skin under the chin and two cords down the neck.
            let floor = bell((share - 0.42) / 0.38) * bell(round / 0.42) * low;
            q += o * floor * (1. - 0.5 * f) * (Vec3::NEG_Y * 7. + away * 2.);
            let cord = bell((round - 0.33) / 0.14) * bell(share / 0.4) * low;
            q += o * cord * (1. - f) * away * 2.6;
            let between = bell(round / 0.16) * bell(share / 0.4) * low;
            q -= o * between * (1. - f) * away * 1.4;
        }
        q
    }
}

/// How far `p` is beside the line from `a` to `b`, outward positive, and how
/// much of the line there is at its height.
fn beside(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let along = b - a;
    let long = along.length();
    let d = along / long;
    let t = (p - a).dot(d);
    let off = (p - a).dot(Vec2::new(-d.y, d.x));
    (off, ramp((t + 5.) / 7.) * ramp((long + 5. - t) / 7.))
}
