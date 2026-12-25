//! All sculpting and bone pivots are in millimetres relative to the eye line.
//! The face is skinned on a small control cage before subdivision.
use super::*;
use anatomy::POINTS;
use std::sync::LazyLock;

// Relax the small plane changes between cheek, jaw and nose on all three
// rest shapes once. Never filter a posed mesh or move the rig landmarks.
static REST: LazyLock<Vec<[Vec3; 3]>> = LazyLock::new(|| {
    let mut verts: Vec<_> = POINTS
        .iter()
        .map(|p| [0, 3, 6].map(|i| Vec3::new(p[i] as f32, p[i + 1] as f32, p[i + 2] as f32) * 0.01))
        .collect();
    let weights: Vec<_> = verts
        .iter()
        .zip(POINTS.iter())
        .map(|(a, tag)| {
            if tag[9] != 0 || tag[11] != 0 {
                return 0.;
            }
            let Vec3 { x, y, z } = a[0];
            let x = x.abs();
            // Blend the outer two lip rings into the adjoining cheek and
            // chin once, keeping the Cupid's bow and oral seam registered.
            if tag[10] != 0 {
                return match tag[10].abs() {
                    1 => 0.68,
                    2 => 0.38,
                    3 => 0.17,
                    _ => 0.,
                };
            }
            let mouth = ramp((34. - x) / 9.) * ramp((23. - (y + 67.).abs()) / 6.) * ramp(z / 12.);
            let cheek = ramp((x - 17.) / 14.)
                * ramp((-y - 10.) / 16.)
                * ramp((y + 102.) / 24.)
                * ramp((z + 44.) / 26.);
            let bridge = ramp((20. - x) / 10.)
                * ramp((-y - 2.) / 12.)
                * ramp((y + 42.) / 12.)
                * ramp(z / 13.);
            (0.52 * cheek + 0.25 * bridge).max(0.56 * mouth)
        })
        .collect();
    let mut adjacent = vec![Vec::new(); verts.len()];
    for quad in anatomy::QUADS.iter() {
        for i in 0..4 {
            let a = quad[i] as usize;
            let b = quad[(i + 1) % 4] as usize;
            if weights[a] > 0. {
                adjacent[a].push(b);
            }
        }
    }
    for _ in 0..3 {
        let previous = verts.clone();
        for (i, neighbours) in adjacent.iter().enumerate() {
            if neighbours.is_empty() {
                continue;
            }
            for (k, v) in verts[i].iter_mut().enumerate() {
                let mean = neighbours.iter().map(|&j| previous[j][k]).sum::<Vec3>()
                    / neighbours.len() as f32;
                let x = v.x;
                *v = v.lerp(mean, weights[i]);
                if x == 0. {
                    v.x = 0.;
                }
            }
        }
    }
    verts
});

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

// Resolve the style once per pose. The two thickness offsets are in mm,
// independent of the shared fullness control and the moving jaw.
#[derive(Default)]
struct LipForm {
    upper: f32,
    lower: f32,
    width: f32,
    bow: f32,
    taper: f32,
    wave: f32,
    lift: f32,
}

impl LipForm {
    fn new(p: Profile) -> Self {
        let mut form = match p.lip_shape() {
            0 => Self {
                upper: -1.55,
                lower: -2.25,
                width: 0.05,
                bow: -0.42,
                ..default()
            },
            1 => Self {
                upper: 0.95,
                lower: 1.65,
                width: -0.09,
                bow: -1.05,
                taper: 0.48,
                ..default()
            },
            2 => Self {
                upper: 1.10,
                lower: 1.25,
                width: -0.06,
                bow: 1.15,
                taper: 0.90,
                wave: 0.40,
                ..default()
            },
            4 => Self {
                upper: 1.55,
                lower: 2.10,
                width: 0.035,
                taper: -0.50,
                ..default()
            },
            5 => Self {
                upper: 0.55,
                lower: -0.65,
                bow: 1.25,
                wave: 1.05,
                ..default()
            },
            6 => Self {
                upper: -0.30,
                lower: 0.65,
                lift: 2.05,
                width: 0.045,
                ..default()
            },
            _ => Self::default(),
        };
        let full = if p.broad { 0.35 } else { 1. };
        form.upper += 1.45 * full;
        form.width -= 0.075 * full;
        form.lower += 1.75 * full;
        // Keep some travel at both ends even on a full or thin preset.
        let fullness = p.value(profile::LIP_VOLUME);
        let height = |base: f32, field, range: f32| {
            let amount = p.value(field);
            let bias = base / range + 0.56 * fullness;
            base + range * amount / (1. + 0.85 * (amount * bias).max(0.))
        };
        form.upper = height(form.upper, profile::UPPER_LIP, 2.25);
        form.lower = height(form.lower, profile::LOWER_LIP, 3.05);
        // Lips grow thin with the years, those that are full by the most.
        let old = body::build(p).old.min(1.);
        form.upper -= old * 1.0 * ramp((form.upper + 3.) / 2.5);
        form.lower -= old * 1.4 * ramp((form.lower + 3.8) / 3.);
        form.lift -= old * 0.7;
        form.width += 0.19 * p.value(profile::MOUTH_WIDTH);
        form.bow += (1.65 - 0.52 * form.bow.abs()) * p.value(profile::CUPID_BOW);
        form
    }

    fn height(&self, upper: bool, x: f32, t: f32, press: f32) -> f32 {
        let height = if upper { self.upper } else { self.lower };
        (height - self.taper * ramp((x - 4.) / 11.) * 2.)
            * ramp((23. - x) / 9.)
            * (1. - t * t)
            * (1. - 0.42 * press)
    }

    fn peaks(x: f32) -> f32 {
        gauss((x - 5.2) / 3.9, 0.) - 0.55 * gauss(x / 3.6, 0.)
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
    lips: LipForm,
    pub(super) aperture: f32,
    pub(super) size: f32,
    pub(super) width: f32,
    pub(super) tilt: f32,
    contour: f32,
    medial_reach: f32,
    peak: f32,
    socket: f32,
    hood: f32,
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
        let size = (if p.broad { 1.07 } else { 1.14 }) + p.value(10) * 0.14;
        // Horizontal scale, opening, corner slope, taper and upper-lid peak.
        // All displacements below are evaluated on the rim and its neighbours.
        let (span, opening, tilt, contour, peak, hood) = match p.eye_shape() {
            0 => (1.065, 0.84, 2.10, -0.46, 0.16, 0.15),
            1 => (1.005, 0.88, 0.64, 0.06, -0.20, 1.00),
            2 => (1.010, 1.01, 3.12, -0.10, 0.21, 0.00),
            3 => (1.045, 0.97, 2.72, -0.43, -0.34, 0.20),
            5 => (0.973, 1.15, 0.18, -0.03, -0.25, 0.00),
            6 => (0.925, 1.22, 0.36, 0.24, -0.04, 0.00),
            7 => (1.024, 0.99, -0.22, 0.15, -0.10, 0.31),
            8 => (1.000, 1.02, -1.34, -0.08, -0.18, 0.00),
            _ => (1.000, 1.00, 1.12, -0.18, -0.12, 0.00),
        };
        // The lids come down over old eyes, which lie deeper, as they do in
        // a face that has wasted away. In a fat one they are set in.
        let life = body::build(p);
        let (span, opening, hood) = (
            span * (1. - 0.025 * life.old),
            opening * (1. - 0.13 * life.old - 0.07 * life.fat),
            hood + 0.80 * life.old + 0.10 * life.fat,
        );
        // Move the eye pivots and the rim together so changing depth cannot
        // scale the iris or change its travel during a sideways glance.
        let socket = 2.45 + 2.25 * p.value(profile::EYE_DEPTH) + 1.3 * life.old + 2.1 * life.thin
            - 0.8 * life.fat;
        let sides = [-1., 1.];
        let jaw = Bone::rotate(
            Vec3::new(0., -22., -54.),
            Quat::from_rotation_x(open * 0.165),
        );
        let eyes = sides.map(|side| {
            Bone::rotate(
                Vec3::new(side * spacing, p.value(2) * 5., -2. - socket),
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
        let brows = sides.map(|side| {
            Bone::translate(Vec3::Y * (5.8 * e.brow + side * 3.1 * e.skew - 2.2 * life.old))
        });
        // Fear draws the corners sideways, pressed lips pull them in, a pout
        // and a sneer tug them down and up.
        let corners = sides.map(|side| {
            Bone::translate(Vec3::new(
                side * (3.4 * smile - 6.4 * e.round - 1.4 * open + 4.2 * e.stretch - 1.2 * e.press),
                5.2 * smile + side * 3.7 * e.skew - 2.8 * open - 1.6 * e.stretch - 1.5 * e.pout
                    + 0.9 * e.sneer
                    - 0.3 * e.press
                    - 1.5 * life.old,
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
            lips: LipForm::new(p),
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
            aperture: (opening * (1. + 0.435 * p.value(13)) + 0.25 * e.lids - 0.36 * e.squint)
                .clamp(0.32, 1.61),
            size,
            width: size * span,
            tilt,
            contour,
            // Preserve the nine styles at 50. The extra travel is local
            // to the tear lake, independent of eye spacing and gaze.
            medial_reach: (2.17 - 0.48 * contour) * (1. + 0.89 * p.value(profile::INNER_CORNER)),
            peak,
            socket,
            hood,
            spacing,
            mix: 0.24 + 0.47 * ((p.seed >> 12) & 255) as f32 / 255.,
        }
    }

    pub(super) fn rest(&self, i: usize) -> Vec3 {
        let [base, variant, broad] = REST[i];
        let v = base.lerp(variant, self.mix);
        if self.p.broad { v.lerp(broad, 0.84) } else { v }
    }

    /// What the shader needs to draw the fold of the lids where [`Self::fold`]
    /// bends the skin, and a number of their own between 0 and 1.
    pub(in super::super) fn lids(&self) -> Vec4 {
        let fold = self.p.value(profile::FOLD);
        let own = ((self.p.seed >> 33) & 255) as f32 / 255.;
        Vec4::new(9.18 + 2.76 * fold, self.hood, 0.80 + 0.30 * fold, own)
    }

    pub(super) fn fold(&self, x: f32, y: f32) -> f32 {
        if !(3. ..22.).contains(&y) || x > 68. {
            return 0.;
        }
        let along = ((x - 31.) / 13.5).clamp(-1., 1.);
        let height = 9.18 + 2.76 * self.p.value(profile::FOLD) + 1.28 * along
            - 3.52 * along * along
            - self.hood * (1.38 + 0.76 * along);
        gauss((x - 31.) / 14., (y - height) / 1.43) * ramp((y - 3.) / 3.)
    }

    // The infraorbital pad follows the lower lid. The shallow groove
    // underneath fades out before it reaches the cheek or the inner corner.
    pub(super) fn under_eye(&self, x: f32, y: f32) -> Vec2 {
        if !(-22.0..0.).contains(&y) || !(10.0..54.).contains(&x) {
            return Vec2::ZERO;
        }
        let t = (x - 31.) / 14.;
        let d = y + 7.55 - 1.35 * t - 3.7 * t * t - 0.96 * self.e.squint;
        let mask = ramp((y + 22.) / 6.) * ramp(-y / 3.) * ramp((1.30 - t.abs()) / 0.62);
        Vec2::new(
            gauss(t * 0.74, d / 2.55),
            gauss(t + 0.08, (d + 3.85) / 2.14),
        ) * (mask * (1. + self.p.value(profile::UNDER_EYE)))
    }

    /// How far the skin stands before the edge of the lower lid, `d`
    /// millimetres below it and `along` from corner to corner (-1 to 1). It
    /// climbs from the cheek to a ridge, behind which the lid is as thick as
    /// it is and slopes back to the eye.
    pub(super) fn ridge(&self, along: f32, d: f32, blink: f32) -> f32 {
        if !(0. ..11.).contains(&d) {
            return 0.;
        }
        let ends = ramp((1.10 - along.abs()) / 0.52);
        let climb = ramp(d / 1.1) * gauss((d - 1.5).max(0.) / 3.9, 0.);
        let much = 1.30 * (1. + 0.35 * self.p.value(profile::UNDER_EYE)) + 0.35 * self.e.squint;
        much * ends * climb * (1. - 0.6 * blink)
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
        // Round the zygomatic ridge into the mid-cheek and soften the
        // transition to the jaw. Do not move the eyelid or mouth margins.
        if y < -9. {
            // Carry the same offset through the lip border. Switching the
            // cheek correction off at the first lip ring folded the corner.
            let guard = ramp((41. - x) / 16.) * ramp((28. - (y + 67.).abs()) / 14.);
            let front = front * (1. - guard);
            let cheek = gauss((x - 36.) / 25., (y + 35.) / 26.) * front * ramp((-y - 9.) / 15.);
            q.z += cheek * if p.broad { 1.4 } else { 2.25 };
            if !p.broad {
                // Draw the outer ridge in and fill the hollow below it.
                q.x -= side * 2.2 * gauss((x - 60.) / 18., (y + 25.) / 20.) * front;
                q.z += 3.45 * gauss((x - 43.) / 23., (y + 53.) / 28.) * front;
                q.x -= side * 2.05 * gauss((x - 31.) / 16., (y + 77.) / 20.) * front;
                q.y += 3.3 * ramp((-y - 76.) / 27.) * front;
            }
        }
        q.z += p.value(4) * 6. * ramp((y - 12.) / 34.) * front;
        // Ease the nape into the shared neck ring below the jaw.
        let nape = ramp((-y - 69.) / 30.) * ramp((-z - 17.) / 26.);
        q.x *= 1. - 0.21 * nape;
        q.z = blend(q.z, (q.z + 87.) * 0.62 - 71., nape);

        // Keep midline vertices on the midline even at extreme eye spacing.
        let eye_w = ramp(x / 17.) * ramp((69. - x) / 24.) * ramp((38. - y.abs()) / 30.) * front;
        let scale = self.size;
        let along = ((x - 31.) / 13.5).clamp(-1., 1.);
        // The tear lake ends in a short beak towards the nasal bridge.
        // Sculpt from the medial landmark in the rest cage, before spacing
        // and pose. Carry the neighbouring loops with it to avoid a fold.
        let medial = (x - 17.5).max(0.);
        let tip = (1. - medial / 6.5).max(0.).powi(2)
            * ramp((x - 7.5) / 10.)
            * ramp((14. - y.abs()) / 8.)
            * front;
        let reach = self.medial_reach * tip;
        let drop = (2.55 - 0.66 * self.tilt * scale).clamp(0.68, 3.85) * tip;
        q.x -= side * reach;
        q.y -= drop;
        q.z += 0.35 * tip;
        q.x += side * ((self.width - 1.) * (x - 31.) + self.spacing - 31.) * eye_w;
        let slope = (self.tilt - 1.35) * scale * along;
        q.y += (self.eyes[j].pivot.y
            + 0.008 * (x - 31.)
            + (scale - 1.) * y
            + slope * ramp((22. - y.abs()) / 13.))
            * eye_w;
        let gaze = self.e.gaze.y;
        let upper = lid > 0.;
        let edge = if upper { 4.7 } else { 4.3 };
        let lift = if upper { 1.9 } else { 0.8 };
        let close = -1.75 + gaze * 0.7;
        let height = lid * edge * scale;
        let silhouette =
            1. + self.contour * along * along + if upper { self.peak * along } else { 0. };
        // A narrow upper sweep and a small basin on the lower lid.
        // Apply the taper after the style limits, including Round and Doe.
        let taper = 0.31 + 0.69 * ramp(medial / 3.6);
        let basin = if upper {
            0.
        } else {
            0.24 * ramp(medial / 1.25) * ramp((3.5 - medial) / 2.25)
        };
        let opening = (self.aperture * silhouette).max(0.22) * (taper + basin);
        let tracking = lid.abs() * (lift * gaze + 1.6 * self.e.squint) * taper;
        q.y += blend(
            height * (opening - 1.) + tracking,
            lid.abs() * close - height,
            blink,
        );
        q.z += lid.abs() * (0.85 * blink + 0.75);
        if (5. ..67.).contains(&x) && y.abs() < 23. && z > -20. {
            // The complete opening, including both corners, is on the flat
            // portion of this falloff. Paired lid samples have identical z.
            let radius = Vec2::new((x - 31.) / 16.5, y / 8.3).length();
            let orbit = ramp((x - 5.) / 12.) * ramp((2.15 - radius) / 1.29) * ramp((z + 20.) / 28.);
            q.z -= self.socket * orbit;
            if y > 6. {
                q.z += orbit * self.hood * ramp((y - 6.) / 5.) * 1.85;
            }
        }
        if POINTS[index][11] != 0 {
            // A shared closure arc prevents pinholes even at max squint,
            // oblique gaze and opposing brow poses. x,z stay paired.
            let t = (x - 31.) / 13.5;
            let base = self.tilt * t * scale + 0.008 * (x - 31.) + self.eyes[j].pivot.y;
            let open = height * opening + tracking;
            q.x = side * (self.spacing + 13.5 * self.width * t - reach);
            q.y = base - drop + blend(open, lid.abs() * close, blink);
            return q;
        }
        // Move neighbouring lid loops with the edge so a wide opening
        // cannot fold the first row back over the visible cornea.
        if lid.abs() > 0.001 && y.abs() < 13. {
            let arc = (1. - along * along).max(0.).sqrt();
            let carry = (arc - lid.abs()).max(0.) * ramp((12. - y.abs()) / 6.) * front;
            q.y += carry
                * (lid.signum() * edge * scale * (opening - 1.).max(0.)
                    + lift * gaze
                    + 1.6 * self.e.squint)
                * (1. - blink);
        }
        let pad = self.under_eye(x, y) * front;
        q.z += pad.x * (0.80 + 0.53 * self.e.squint) - 0.27 * pad.y;
        // Measured on the face at rest, from the edge of the lower lid.
        let t = (x - 31.) / 13.5;
        let below = 1.35 * along - 4.3 * (1. - along * along).max(0.).sqrt() - y;
        q.z += self.ridge(t, below, blink) * front;
        let orbital = ramp((y.abs() - 6.) / 9.);
        // Move the fold above the mobile lid, leaving the lash line fixed.
        let crease = self.fold(x, y) * front;
        q.z -= crease * (0.72 + 0.31 * p.value(profile::FOLD)) * (1. - blink);

        let brow = gauss((x - 30.) / 25., (y - 20.) / 13.) * front * orbital;
        let inner = ramp((41. - x) / 26.);
        q += brow
            * (self.brows[j].offset
                + Vec3::Y
                    * (self.e.inner * 6.5 * inner
                        + p.value(12) * (x - 30.) * 0.18
                        + p.value(profile::BROW_HEIGHT) * 3.7));

        let nose = gauss(x / 14., (y + 34.) / 23.) * front;
        q.y += (p.value(0) * 5.1 + 3.25) * nose * orbital;
        q.x *= 1. - 0.26 * nose * orbital;
        if x < 24. && (-57. ..-17.).contains(&y) && z > 0. {
            let ala = gauss((x - 12.) / 7.4, (y + 40.) / 8.2);
            let tip = gauss(x / 7.7, (y + 38.) / 6.8);
            q.x *= 1. - 0.094 * ala;
            q.z += 0.87 * tip - 1.38 * ala - 0.96 * gauss(x / 11., (y + 30.) / 12.);
            q.y += 0.48 * tip - 0.26 * ala;
        }
        let bridge =
            front * gauss(x / 10.5, (y + 16.) / 20.) * ramp((y + 44.) / 13.) * ramp((16. - x) / 6.);
        q.x *= 1. + 0.39 * p.value(profile::BRIDGE) * bridge;
        q.z += 1.65 * p.value(profile::BRIDGE) * bridge * ramp(x / 6.);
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
        let spread = 1. - (1. - t * t).max(0.).powf(0.68) * ramp((22.5 - x) / 6.);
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
        // Two diverging philtral columns lead into the peaks of Cupid's
        // bow. Their displacement vanishes at the nose and the oral seam.
        if z > 0. && x < 15. && (-65. ..-46.).contains(&y) && (0..=3).contains(&row) {
            let relief = self.philtrum(x, y);
            q.z += relief.x - relief.y;
        }
        if row != 0 {
            // Lip rings run from the skin border (1) to the seam (7): pressed
            // lips roll in and thin from the border, a pouting lower lip
            // pushes up and out over the upper one, a sneer bares the teeth.
            let e = self.e;
            let k = row.unsigned_abs() as usize;
            let mobile = ramp((23. - x) / 9.);
            let border = ramp((5.5 - k as f32) / 4.) * mobile;
            let volume = p.value(profile::LIP_VOLUME) * (1. - t * t) * mobile;
            // The outermost ring is shared with the skin. Distribute
            // fullness over the bulge without pulling up a ledge there.
            q.y += row.signum() as f32 * volume * [0., 0.60, 1.42, 1.61, 1.22, 0.65, 0.10, 0.][k];
            q.z += volume * [0., 0.17, 0.69, 1.15, 1.36, 1.18, 0.69, 0.42][k];
            // Shape the visible roll, tapering to zero at the contact line.
            // The two sides share the same wave so speech still opens cleanly.
            let form = &self.lips;
            let delta = form.height(row > 0, x, t, e.press);
            q.y += row.signum() as f32 * delta * [0., 0.66, 0.80, 0.75, 0.53, 0.26, 0.04, 0.][k];
            q.z += delta * [0., 0.035, 0.14, 0.29, 0.36, 0.26, 0.10, 0.][k];
            if form.wave != 0. {
                let wave = gauss((x - 7.) / 5., 0.) - 0.65 * gauss(x / 4., 0.);
                q.y += form.wave * wave * mobile * ramp((k as f32 - 1.) / 5.);
            }
            // A small overlap behind the visible line blocks glints from
            // the teeth when smiling with closed lips. Release on opening.
            if k == 7 {
                let opening = e.open.max(p.sliders[15] as f32 * 0.01);
                q.y -= row.signum() as f32 * 0.135 * mobile * (1. - ramp(opening / 0.09));
            }
            if row > 0 {
                let bow = LipForm::peaks(x);
                q.y += 0.79 * bow * border
                    + form.bow * bow * mobile * [0., 0.54, 0.78, 0.74, 0.46, 0.15, 0., 0.][k];
                q.z += (0.68 * gauss(x / 4.8, 0.) - 0.55) * border;
                q.y += e.sneer * (1.3 * mobile + 1.4 * border) - 2. * e.press * border;
                q.z += (0.4 * e.sneer + 0.5 * e.pout) * mobile - 1.3 * e.press * border;
            } else {
                q.z += 0.87 * gauss(x / 11.8, (row as f32 + 3.8) / 1.84);
                q.y += (2.2 * e.press + 1.3 * e.pout) * border
                    - e.stretch * (0.5 * mobile + 0.5 * border);
                q.z += e.pout * (mobile + 1.6 * border) - 1.3 * e.press * border;
            }
        } else {
            // Carry the outer ring into the philtrum and chin. Pin the
            // nose and chin tip, leaving room for thick lips at both ends.
            if x < 23. && z > 0. && (-95. ..-49.).contains(&y) {
                let upper = y > -67.;
                let delta = self.lips.height(upper, x, t, self.e.press);
                let fade = if upper {
                    ramp((-y - 49.) / 10.)
                } else {
                    ramp((y + 95.) / 15.)
                };
                q.y += fade
                    * if upper {
                        0.66 * delta + 0.54 * self.lips.bow * LipForm::peaks(x)
                    } else {
                        -0.66 * delta
                    };
                q.z += 0.035 * delta * fade;
            }
            // The chin boss rises under a pout.
            let chin = self.e.pout * gauss(x / 17., (y + 93.) / 12.) * front;
            q.y += 2.4 * chin;
            q.z += chin;
        }
        q.x *= 1. - 0.059 * near_mouth;
        if near_mouth > 0. {
            // Extend the same width and corner lift through the surrounding
            // cheek. Scale the posed span so rounded vowels remain narrow.
            q.x *= 1. + self.lips.width * near_mouth;
            q.y += self.lips.lift * corner * near_mouth;
            q.y += near_mouth
                * (0.68 * corner - 0.235 * (y + 67.) + 0.52 * gauss((x - 6.) / 4., (y + 65.) / 5.)
                    - 0.42 * gauss(x / 3.9, (y + 67.) / 4.));
            q.z -= 2.5 * near_mouth;
        }
        if !p.broad {
            q.y += 5.8 * ramp((-y - 13.) / 89.) * front;
            q.z += 1.6 * gauss(x / 20., (y + 96.) / 13.) * front;
        }
        // The ridge of the nose is round, not an edge.
        q.z -= 0.75 * gauss(x / 2.6, 0.) * ramp((y + 36.) / 10.) * ramp((16. - y) / 12.) * front;
        // Slender wings and a small, defined tip. The bridge keeps its width.
        let slim = if p.broad { 0.07 } else { 0.17 };
        q.x *= 1. - slim * gauss(x / 17., (y + 39.) / 12.) * front;
        q
    }

    pub(super) fn philtrum(&self, x: f32, y: f32) -> Vec2 {
        let t = ((y + 46.) / -19.).clamp(0., 1.);
        let envelope = 16. * t * t * (1. - t) * (1. - t) * (1. + self.p.value(profile::PHILTRUM));
        let column = 2.35 + 3.35 * t;
        Vec2::new(
            0.61 * gauss((x - column) / 2.21, 0.),
            0.69 * gauss(x / 2.45, 0.),
        ) * envelope
    }
}
