//! All sculpting and bone pivots are in millimetres relative to the eye line.
//! The face is skinned on a small control cage before subdivision.
use super::*;
use anatomy::POINTS;

pub(super) fn world(v: Vec3) -> Vec3 {
    Vec3::new(0., 1.616, 0.071) + v * 0.001
}

#[derive(Clone, Copy)]
pub(super) struct Bone {
    pub pivot: Vec3,
    pub rotation: Quat,
    pub offset: Vec3,
}

impl Bone {
    fn rotate(pivot: Vec3, rotation: Quat) -> Self {
        Self {
            pivot,
            rotation,
            offset: Vec3::ZERO,
        }
    }
    fn translate(offset: Vec3) -> Self {
        Self {
            offset,
            ..Self::rotate(Vec3::ZERO, Quat::IDENTITY)
        }
    }
    pub fn apply(self, v: Vec3) -> Vec3 {
        self.pivot + self.rotation * (v - self.pivot) + self.offset
    }
}

pub(in super::super) struct Face {
    pub(super) p: Profile,
    pub(super) e: Expression,
    pub(super) jaw: Bone,
    pub(super) eyes: [Bone; 2],
    cheeks: [Bone; 2],
    brows: [Bone; 2],
    corners: [Bone; 2],
    upper: Bone,
    lower: Bone,
    pub(super) aperture: f32,
    pub(super) size: f32,
    pub(super) spacing: f32,
    mix: f32,
}

impl Face {
    pub(in super::super) fn new(p: Profile) -> Self {
        Self::pose(p, Expression::default())
    }

    pub(in super::super) fn with(self, e: Expression) -> Self {
        Self::pose(self.p, e.clamped())
    }

    fn pose(p: Profile, e: Expression) -> Self {
        let open = (p.sliders[15] as f32 * 0.01).max(e.open);
        let smile = (e.smile + p.value(14) * 0.65).clamp(-1., 1.);
        let spacing = 32. + p.value(3) * 3.3;
        let size = (if p.broad { 1.18 } else { 1.32 }) + p.value(10) * 0.14;
        let sides = [-1., 1.];
        let jaw = Bone::rotate(
            Vec3::new(0., -22., -54.),
            Quat::from_rotation_x(open * 0.165),
        );
        let eyes = sides.map(|side| {
            Bone::rotate(
                Vec3::new(side * spacing, p.value(2) * 5., -2.),
                Quat::from_rotation_y(e.gaze.x * 0.43 - side * 0.055)
                    * Quat::from_rotation_x(-e.gaze.y * 0.27),
            )
        });
        let cheeks = sides.map(|side| {
            Bone::translate(Vec3::new(
                side * (1.3 * smile + 0.5 * e.stretch),
                2.4 * smile + 1.8 * e.squint + side * e.skew + 1.4 * e.sneer - 0.6 * e.stretch,
                1.6 * smile + 1.2 * e.squint + 0.5 * e.sneer,
            ))
        });
        let brows =
            sides.map(|side| Bone::translate(Vec3::Y * (5.8 * e.brow + side * 3.1 * e.skew)));
        // Fear draws the corners sideways, pressed lips pull them in, a pout
        // and a sneer tug them down and up.
        let corners = sides.map(|side| {
            Bone::translate(Vec3::new(
                side * (3.4 * smile - 6.4 * e.round - 1.4 * open + 4.2 * e.stretch - 1.2 * e.press),
                5.2 * smile + side * 3.7 * e.skew - 2.8 * open - 1.6 * e.stretch - 1.5 * e.pout
                    + 0.9 * e.sneer
                    - 0.3 * e.press,
                -2.3 * smile + 1.8 * e.round - 1.1 * e.stretch - 0.7 * e.press + 0.5 * e.pout,
            ))
        });
        let advance = e.round * 3.4;
        Self {
            p,
            e,
            jaw,
            eyes,
            cheeks,
            brows,
            corners,
            upper: Bone::translate(Vec3::new(
                0.,
                1.8 * open + 0.8 * smile + 1.2 * e.sneer,
                advance - 0.4 * e.press,
            )),
            lower: Bone::translate(Vec3::new(
                0.,
                -1.2 * open + 0.4 * smile + 0.6 * e.pout - 0.5 * e.stretch,
                advance - 0.4 * e.press + e.pout,
            )),
            aperture: (1. + 0.16 * p.value(13) + 0.25 * e.lids - 0.36 * e.squint).clamp(0.28, 1.42),
            size,
            spacing,
            mix: 0.24 + 0.47 * ((p.seed >> 12) & 255) as f32 / 255.,
        }
    }

    pub(super) fn rest(&self, i: usize) -> Vec3 {
        let data = POINTS[i];
        let sample =
            |k: usize| Vec3::new(data[k] as f32, data[k + 1] as f32, data[k + 2] as f32) * 0.01;
        let v = sample(0).lerp(sample(3), self.mix);
        if self.p.broad {
            v.lerp(sample(6), 0.84)
        } else {
            v
        }
    }

    pub(super) fn deform(&self, v: Vec3, index: usize, blink: f32) -> Vec3 {
        let p = self.p;
        let side = if v.x < 0. { -1. } else { 1. };
        let j = usize::from(side > 0.);
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        let lid = POINTS[index][9] as f32 * 0.0001;
        let row = POINTS[index][10];
        let front = ramp((z + 45.) / 41.);
        let jawline = gauss((y + 80.) / 41., 0.) * ramp((z + 90.) / 78.);
        let mut q = v;
        q.x *= 1. + (p.value(11) * 0.105 - if p.broad { 0.018 } else { 0.079 }) * jawline;
        q.x *= 1. + 0.023 * gauss((y + 46.) / 24., (x - 54.) / 23.);
        q.z += p.value(4) * 6. * ramp((y - 12.) / 34.) * front;
        // Bring the underside of the cut neck inside the existing collar.
        let nape = ramp((-y - 69.) / 30.) * ramp((-z - 17.) / 26.);
        q.x *= 1. - 0.21 * nape;
        q.z = blend(q.z, (q.z + 87.) * 0.62 - 71., nape);

        // Keep midline vertices on the midline even at extreme eye spacing.
        let eye_w = ramp(x / 17.) * ramp((69. - x) / 24.) * ramp((38. - y.abs()) / 30.) * front;
        let scale = self.size;
        q.x += side * ((scale - 1.) * (x - 31.) + self.spacing - 31.) * eye_w;
        q.y += (self.eyes[j].pivot.y + 0.008 * (x - 31.) + (scale - 1.) * y) * eye_w;
        let gaze = self.e.gaze.y;
        let upper = lid > 0.;
        let edge = if upper { 4.7 } else { 4.3 };
        let lift = if upper { 1.9 } else { 0.8 };
        let close = -1.75 + gaze * 0.7;
        let height = lid * edge * scale;
        q.y += blend(
            height * (self.aperture - 1.) + lid.abs() * (lift * gaze + 1.6 * self.e.squint),
            lid.abs() * close - height,
            blink,
        );
        q.z += lid.abs() * (0.85 * blink + 0.75);
        if POINTS[index][11] != 0 {
            // A shared closure arc prevents pinholes even at max squint,
            // oblique gaze and opposing brow poses. x,z stay paired.
            let t = (x - 31.) / 13.5;
            let base = 1.35 * t * scale + 0.008 * (x - 31.) + self.eyes[j].pivot.y;
            let open = height * self.aperture + lid.abs() * (lift * gaze + 1.6 * self.e.squint);
            q.x = side * (self.spacing + 13.5 * scale * t);
            q.y = base + blend(open, lid.abs() * close, blink);
            return q;
        }
        let orbital = ramp((y.abs() - 6.) / 9.);

        let brow = gauss((x - 30.) / 25., (y - 20.) / 13.) * front * orbital;
        let inner = ramp((41. - x) / 26.);
        q += brow
            * (self.brows[j].offset
                + Vec3::Y * (self.e.inner * 6.5 * inner + p.value(12) * (x - 30.) * 0.18));

        let nose = gauss(x / 14., (y + 34.) / 23.) * front;
        q.y += (p.value(0) * 5.1 + 2.2) * nose * orbital;
        q.x *= 1. - 0.16 * nose * orbital;
        q.z += -3.4 * nose * orbital + p.value(1) * 5.2 * gauss(x / 11., (y + 21.) / 30.) * front;
        let cheek = gauss((x - 39.) / 22., (y + 25.) / 19.) * front * orbital;
        q += cheek * self.cheeks[j].offset;
        // A sneer lifts the nostril wings and the skin over the upper lip,
        // and bunches the bridge of the nose.
        let sneer = self.e.sneer * front;
        q.y += sneer
            * (2.2 * gauss((x - 11.) / 8., (y + 45.) / 7.)
                + 1.5 * gauss((x - 13.) / 13., (y + 55.) / 8.));
        q.z -= 0.6 * sneer * gauss(x / 8., (y + 10.) / 9.);

        // Opposing lips are adjacent in space. Signed rings distinguish
        // their weights even when sealed, including at the mouth corners.
        let corner = ramp((x - 5.) / 18.);
        let t = (x / 23.7).min(1.);
        let spread = 1. - (1. - t * t).max(0.).powf(0.68);
        let near_mouth = ramp((45. - x) / 22.) * ramp((28. - (y + 67.).abs()) / 17.) * front;
        let influence = if row != 0 { 1. } else { near_mouth };
        let lo = if row != 0 {
            f32::from(row < 0)
        } else {
            ramp((-y - 57.) / 20.)
        };
        let jaw_weight = if row != 0 {
            lo * (1. - spread)
        } else {
            lo * ramp((z + 72.) / 74.) * (1. - near_mouth * spread)
        };
        q = q.lerp(self.jaw.apply(q), jaw_weight);
        let lip = self
            .upper
            .offset
            .lerp(self.lower.offset, lo)
            .lerp(self.corners[j].offset, corner);
        q += lip * influence;
        if row != 0 {
            // Lip rings run from the skin border (1) to the seam (7): pressed
            // lips roll in and thin from the border, a pouting lower lip
            // pushes up and out over the upper one, a sneer bares the teeth.
            let e = self.e;
            let border = ramp((5.5 - row.unsigned_abs() as f32) / 4.);
            if row > 0 {
                q.y += e.sneer * (1.3 + 1.4 * border) - 2. * e.press * border;
                q.z += 0.4 * e.sneer + 0.5 * e.pout - 1.3 * e.press * border;
            } else {
                q.y += (2.2 * e.press + 1.3 * e.pout) * border - e.stretch * (0.5 + 0.5 * border);
                q.z += e.pout * (1. + 1.6 * border) - 1.3 * e.press * border;
            }
        } else {
            // The chin boss rises under a pout.
            let chin = self.e.pout * gauss(x / 17., (y + 93.) / 12.) * front;
            q.y += 2.4 * chin;
            q.z += chin;
        }
        q.x *= 1. - 0.041 * near_mouth;
        q.y += near_mouth
            * (1.3 * corner - 0.14 * (y + 67.) + 0.74 * gauss((x - 6.) / 4., (y + 64.) / 5.));
        q.z -= 2.5 * near_mouth;
        if !p.broad {
            q.y += 5.8 * ramp((-y - 13.) / 89.) * front;
            q.z += 1.6 * gauss(x / 20., (y + 96.) / 13.) * front;
        }
        q
    }
}
