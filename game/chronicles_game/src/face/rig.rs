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

/// The corners of an eye lie below its pupil. From there the upper lid climbs
/// in a high arch and the lower one hangs in a shallow one: an eye is not a
/// lens. Millimetres, and how far each lid goes beyond the mesh at rest.
const SINK: f32 = 2.4;
const ARCH: [f32; 2] = [0.66, 1.27];
/// Where the skin folds in above the upper lid, on the face at rest.
pub(super) const FOLD_AT: f32 = 9.6;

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
        let full = if p.broad { 0.7 } else { full };
        form.upper += 4.3 * full;
        form.width += if p.broad { 0.10 } else { 0.05 };
        form.lower += 1.5 * full;
        form.lift -= 0.5;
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
            * ramp((23. - x) / 6.)
            * (1. - t.powi(4))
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
    medial: [Bone; 2],
    tails: [Bone; 2],
    alae: [Bone; 2],
    dimples: [Bone; 2],
    mentalis: Bone,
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
        let size = (if p.broad { 0.985 } else { 1.045 }) + p.value(10) * 0.14;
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
            _ => (1.000, 1.00, 0.45, 0.00, -0.05, 0.00),
        };
        // The shape is where the finer measures of the opening start from.
        let span = span * (1. + 0.085 * p.value(profile::EYE_WIDTH));
        let tilt = tilt + 2.3 * p.value(profile::EYE_TILT);
        let contour = (contour + 0.24 * p.value(profile::LID_CURVE)).clamp(-0.56, 0.36);
        let peak = (peak + 0.27 * p.value(profile::LID_PEAK)).clamp(-0.42, 0.42);
        let hood = (hood + 0.75 * p.value(profile::LID_HOOD)).clamp(0., 1.35);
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
        let socket = (if p.broad { 3.7 } else { 2.9 })
            + 1.4
            + 2.25 * p.value(profile::EYE_DEPTH)
            + 1.3 * life.old
            + 2.1 * life.thin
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
            medial: sides.map(|side| Bone::translate(Vec3::new(-side * 2.3, -0.45, 1.2) * e.knit)),
            tails: [e.arch.x, e.arch.y].map(|lift| Bone::translate(Vec3::new(0., 4.8, 0.6) * lift)),
            alae: sides.map(|side| {
                let flare = e.flare * (1. + 0.22 * side * e.skew);
                Bone::translate(Vec3::new(side * 1.7, 0.9, 0.72) * flare)
            }),
            dimples: sides.map(|side| {
                let pinch = e.dimple * (1. + 0.45 * side * e.skew);
                Bone::translate(Vec3::new(side * 1.2, 1.7, -1.9) * pinch)
            }),
            mentalis: Bone::translate(Vec3::new(0., 2.6, 1.9) * e.chin),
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
            aperture: (opening * if p.broad { 1.20 } else { 1.14 } * (1. + 0.435 * p.value(13))
                + 0.25 * e.lids
                - 0.36 * e.squint)
                .clamp(0.32, 1.61),
            size,
            width: size * span,
            tilt,
            contour,
            // Preserve the nine styles at 50. The extra travel is local
            // to the tear lake, independent of eye spacing and gaze.
            medial_reach: (2.00 - 0.48 * contour) * (1. + 0.89 * p.value(profile::INNER_CORNER)),
            peak,
            socket,
            hood,
            spacing,
            mix: 0.24 + 0.47 * ((p.seed >> 12) & 255) as f32 / 255.,
        }
    }

    // The skin and the projected brow strip must follow the same controls.
    pub(super) fn brow_detail(&self, side: f32, along: f32) -> Vec3 {
        let j = usize::from(side > 0.);
        self.medial[j].offset * ramp((0.58 - along) / 0.56)
            + self.tails[j].offset * ramp((along - 0.30) / 0.52)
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
        Vec4::new(FOLD_AT + 2.76 * fold, self.hood, 0.80 + 0.30 * fold, own)
    }

    pub(super) fn fold(&self, x: f32, y: f32) -> f32 {
        if !(3. ..22.).contains(&y) || x > 68. {
            return 0.;
        }
        let along = ((x - 31.) / 13.5).clamp(-1., 1.);
        let height = FOLD_AT + 2.76 * self.p.value(profile::FOLD) + 1.28 * along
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
        let much = 0.55 * (1. + 0.35 * self.p.value(profile::UNDER_EYE)) + 0.35 * self.e.squint;
        much * ends * climb * (1. - 0.6 * blink)
    }

    /// How much of the way up the cheeks are, 0 to 1.
    fn lifted(&self) -> f32 {
        let smile = self.e.smile + 0.65 * self.p.value(14);
        (0.75 * smile + 0.7 * self.e.squint).clamp(0., 1.)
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
        q.x *= 1. + (p.value(11) * 0.105 - if p.broad { 0. } else { 0.052 }) * jawline;
        // Round the zygomatic ridge into the mid-cheek and soften the
        // transition to the jaw. Do not move the eyelid or mouth margins.
        if y < -9. {
            // Carry the same offset through the lip border. Switching the
            // cheek correction off at the first lip ring folded the corner.
            let guard = ramp((41. - x) / 16.) * ramp((28. - (y + 67.).abs()) / 14.);
            let front = front * (1. - guard);
            let begun = ramp((-y - 9.) / 9.);
            let cheek = gauss((x - 36.) / 25., (y + 35.) / 26.) * front * ramp((-y - 9.) / 15.);
            q.z += cheek * if p.broad { 0.5 } else { 1.2 };
            if !p.broad {
                // Draw the outer ridge in and fill the hollow below it a little.
                q.x -= side * 1.1 * gauss((x - 60.) / 18., (y + 25.) / 20.) * front * begun;
                q.z += 1.3 * gauss((x - 43.) / 23., (y + 53.) / 28.) * front * begun;
                q.x -= side * 1.0 * gauss((x - 31.) / 16., (y + 77.) / 20.) * front;
                q.y += 1.6 * ramp((-y - 76.) / 27.) * front;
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
        let drop = (1.15 - 0.66 * self.tilt * scale).clamp(0.30, 3.2) * tip;
        q.x -= side * reach;
        q.y -= drop;
        q.z += 0.35 * tip;
        q.x += side * ((self.width - 1.) * (x - 31.) + self.spacing - 31.) * eye_w;
        let slope = (self.tilt - 1.35) * scale * along;
        // The whole opening sinks to its corners; the skin above the fold and
        // the cheek stay where they are.
        let sink = SINK
            * scale
            * if y > 0. {
                ramp((11. - y) / 6.2)
            } else {
                ramp((22. + y) / 13.)
            };
        q.y += (self.eyes[j].pivot.y + 0.008 * (x - 31.) + (scale - 1.) * y - sink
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
        let taper = 0.34 + 0.66 * ramp(medial / 3.0);
        let basin = if upper {
            0.
        } else {
            0.12 * ramp(medial / 1.25) * ramp((3.5 - medial) / 2.25)
        };
        // The lower lid hangs or is drawn up on its own.
        let low = if upper {
            1.
        } else {
            1. + 0.28 * p.value(profile::LOWER_LID)
        };
        let opening = (self.aperture * silhouette * low).max(0.22)
            * (taper + basin)
            * ARCH[usize::from(upper)];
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
            let base =
                self.tilt * t * scale + 0.008 * (x - 31.) + self.eyes[j].pivot.y - SINK * scale;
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
        q.z += pad.x * (0.35 + 0.53 * self.e.squint) - 0.27 * pad.y * (1. - self.lifted());
        // Measured on the face at rest, from the edge of the lower lid.
        let t = (x - 31.) / 13.5;
        let below = 1.35 * along - 4.3 * (1. - along * along).max(0.).sqrt() - y;
        q.z += self.ridge(t, below, blink) * front;
        let orbital = ramp((y.abs() - 6.) / 9.);
        // Move the fold above the mobile lid, leaving the lash line fixed.
        let crease = self.fold(x, y) * front;
        q.z -= crease * (1.55 + 0.45 * p.value(profile::FOLD)) * (1. - blink);
        // Between its edge and the fold the lid lies over the ball of the eye
        // and is as round as that. Above the fold the brow hangs over it.
        if (2. ..18.).contains(&y) && t.abs() < 1.35 {
            let c = t.clamp(-1., 1.);
            let from = 1.35 * c + 4.7 * (1. - c * c).max(0.).sqrt();
            let to = FOLD_AT + 2.76 * p.value(profile::FOLD) + 1.28 * c - 3.52 * c * c;
            let s = (y - from) / (to - from).max(1.);
            let ends = ramp((1.30 - t.abs()) / 0.5) * front * (1. - lid.abs());
            q.z += ends * 1.15 * (PI * s.clamp(0., 1.)).sin();
            q.z += ends * 0.7 * gauss((y - to - 2.4) / 1.9, 0.) * ramp((t + 1.1) / 0.8);
        }

        let brow = gauss((x - 30.) / 25., (y - 20.) / 13.) * front * orbital;
        let inner = ramp((41. - x) / 26.);
        let along_brow = (x - self.spacing + 19.) / 42.;
        q += self.brow_detail(side, along_brow)
            * (front
                * ramp(x / 12.)
                * ramp((y - 9.) / 7.)
                * gauss((x - 32.) / 32., (y - 20.) / 14.));
        q += brow
            * (self.brows[j].offset
                + Vec3::Y
                    * (self.e.inner * 6.5 * inner
                        + p.value(12) * (x - 30.) * 0.18
                        + p.value(profile::BROW_HEIGHT) * 3.7));

        let nose = gauss(x / 14., (y + 34.) / 23.) * front;
        let (lift, thin, flat) = if p.broad {
            (0.6, 0.06, 0.2)
        } else {
            (0.5, 0.12, 0.8)
        };
        q.y += (p.value(0) * 5.1 + lift) * nose * orbital;
        q.x *= 1. - thin * nose * orbital;
        if x < 24. && (-57. ..-17.).contains(&y) && z > 0. {
            let ala = gauss((x - 12.) / 7.4, (y + 40.) / 8.2);
            let tip = gauss(x / 7.7, (y + 38.) / 6.8);
            q.x *= 1. - 0.094 * ala;
            q.z += 0.87 * tip - 1.38 * ala - 0.96 * gauss(x / 11., (y + 30.) / 12.);
            q.y += 0.48 * tip - 0.26 * ala;
            q += self.alae[j].offset * (ala * ramp(x / 8.) * ramp((y + 57.) / 9.));
        }
        let bridge =
            front * gauss(x / 10.5, (y + 16.) / 20.) * ramp((y + 44.) / 13.) * ramp((16. - x) / 6.);
        q.x *= 1. + 0.39 * p.value(profile::BRIDGE) * bridge;
        q.z += 1.65 * p.value(profile::BRIDGE) * bridge * ramp(x / 6.);
        q.z += -flat * nose * orbital + p.value(1) * 5.2 * gauss(x / 11., (y + 21.) / 30.) * front;
        // A cheek that is lifted swells from the lid down. If it began at once
        // it would be a shelf under the eye, with the light on top of it.
        let swell = ramp((-y - 2.) / 25.);
        let cheek = gauss((x - 39.) / 22., (y + 27.) / 19.) * front * swell;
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
        // These pads ride the moving jaw, fading out before the contact
        // line so an emphatic word can still close on a bilabial.
        if row == 0 && y < -36. {
            q += self.dimples[j].offset
                * (front * ramp((x - 22.) / 7.) * gauss((x - 30.) / 7., (y + 62.) / 10.));
            q += self.mentalis.offset
                * (front * ramp((-y - 76.) / 9.) * gauss(x / 16., (y + 90.) / 10.));
        }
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
                // A laugh draws it up from the teeth.
                let laugh = e.smile.max(0.) * ramp((e.open - 0.12) / 0.3);
                q.y += 2.4 * laugh * (0.9 * mobile + 0.5 * border);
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
        q.x *= 1. - if p.broad { 0.03 } else { 0. } * near_mouth;
        if near_mouth > 0. {
            // Extend the same width and corner lift through the surrounding
            // cheek. Scale the posed span so rounded vowels remain narrow.
            q.x *= 1. + self.lips.width * near_mouth;
            q.y += self.lips.lift * corner * near_mouth;
            q.y += near_mouth
                * (0.68 * corner - self.squeeze() * (y + 67.)
                    + 0.52 * gauss((x - 6.) / 4., (y + 65.) / 5.)
                    - 0.42 * gauss(x / 3.9, (y + 67.) / 4.));
            q.z -= 2.5 * near_mouth;
        }
        if !p.broad {
            q.y += 1.2 * ramp((-y - 13.) / 89.) * front;
            q.z += 1.2 * gauss(x / 20., (y + 96.) / 13.) * front;
        }
        // The ridge of the nose is round, not an edge.
        q.z -= 0.35 * gauss(x / 2.6, 0.) * ramp((y + 36.) / 10.) * ramp((16. - y) / 12.) * front;
        // Slender wings and a small, defined tip. The bridge keeps its width.
        let slim = if p.broad { 0.02 } else { 0.10 };
        q.x *= 1. - slim * gauss(x / 17., (y + 39.) / 12.) * front;
        let mut q = q
            + self.planes(v, side, front)
            + self.carve(v, side, front)
            + self.sculpt(v, side, front)
            + self.finer(v, side, front);
        // An egg and not a box: widest at the cheekbones, narrower over the
        // temples and all the way down to a round chin.
        let up = ramp((y - 6.) / 38.) * ramp((125. - y) / 55.) * ramp((z + 80.) / 50.);
        let mouth = ramp((38. - x) / 13.) * ramp((22. - (y + 67.).abs()) / 11.) * front;
        let down = ramp((-y - 44.) / 52.) * ramp((z + 110.) / 50.) * (1. - mouth);
        let [up, down] = if p.broad {
            [0.040 * up, 0.030 * down]
        } else {
            [0.055 * up, 0.012 * down]
        };
        q.x *= 1. - up - down;
        q
    }

    /// How much of the height of the lips the years and the sex take.
    fn squeeze(&self) -> f32 {
        if self.p.broad { 0.14 } else { 0.02 }
    }

    /// The build of the face under everything that tells one from another: the
    /// eye set in under its brow, deepest beside the nose, a nose with a back,
    /// two walls and a tip, a full cheek and a chin of its own.
    fn carve(&self, v: Vec3, side: f32, front: f32) -> Vec3 {
        let (x, y) = (v.x.abs(), v.y);
        // How wide a face is runs out behind the ears, and not where its front
        // ends: that would leave a step of half a centimetre before them.
        if y > 60. || v.z < -100. {
            return Vec3::ZERO;
        }
        let man = self.p.broad;
        let of = |m: f32, w: f32| if man { m } else { w };
        let eye = Vec2::new((x - 31.) / 15.5, y / 7.0).length();
        let clear = ramp((eye - 1.) / 0.7);
        let mouth = ramp((38. - x) / 13.) * ramp((22. - (y + 67.).abs()) / 11.);
        let free = clear * (1. - mouth) * front;
        let mut d = Vec3::ZERO;
        d.z -= free * 3.8 * gauss((x - 17.) / 6., (y - 5.) / 9.);
        d.z -= free * 1.9 * gauss((x - 33.) / 16., (y - 10.5) / 4.6);
        d.z += free * 1.5 * gauss((x - 27.) / 22., (y - 20.) / 6.);
        // The groove under the eye. A cheek that comes up fills it.
        let groove = 1. - 0.9 * self.lifted();
        d.z -= free * groove * gauss((x - 24.) / 8., (y + 11. + 0.3 * (x - 24.)) / 4.);
        if x < 30. && (-62. ..24.).contains(&y) {
            d.z += free * 1.7 * gauss(x / 7.4, (y + 11.) / 20.);
            d.x -= v.x * free * 0.02 * gauss(x / 15., (y + 13.) / 17.);
            d.z -= free * 1.5 * gauss((x - 11.5) / 4.6, (y + 17.) / 15.);
            // The tip is a ball, wider than the ridge that runs into it and
            // set off from the wings on both sides.
            let ball = free * gauss(x / 10.5, (y + 38.5) / 6.5);
            d.z += 2.3 * ball;
            d.x += v.x * 0.32 * ball;
            d.z -= free * 2.1 * gauss((x - 12.) / 2.4, (y + 38.) / 5.);
            // Between the nostrils it hangs lower than its wings, whose edge
            // rises in an arch, so that one looks into them from the side.
            d.y -= free * 1.5 * gauss(x / 9., (y + 43.) / 3.8);
            d.y += free * 0.5 * gauss((x - 9.) / 3., (y + 44.6) / 1.9) * ramp((v.z - 25.) / 3.);
            // A wing is a lobe of its own, with a groove round it. It comes
            // down past the nostril, nearly as low as the tip.
            d.y -= free * 2.6 * gauss((x - 15.) / 3.0, (y + 43.) / 4.2);
            d += Vec3::new(side * 1.5, 0., 1.9) * (free * gauss((x - 14.8) / 2.6, (y + 41.) / 3.8));
            d.z -= free * 2.5 * gauss((x - 13.4) / 3.6, (y + 33.) / 4.);
            d.x += side * free * 1.3 * gauss((x - 13.) / 4.5, (y + 42.) / 5.);
            d.z -= free * 1.6 * gauss((x - 19.5) / 3.4, (y + 41.) / 7.);
            d.z -= free * 1.9 * gauss((x - 17.6) / 1.5, (y + 40.5) / 5.);
        }
        // The whole tip sits higher, and the face is broad where it is full.
        d.y += free * 3.4 * gauss(x / 17., (y + 45.) / 15.);
        let wide = ramp((x - 24.) / 34.) * ramp((v.z + 95.) / 60.);
        d.x += v.x * 0.085 * wide * gauss((y + 26.) / 44., 0.);
        d.x += v.x * of(0.03, 0.055) * wide * gauss((y + 72.) / 24., 0.);
        // A jaw that carries it: below the mouth a face is still wide.
        let wide = ramp(x / 24.) * ramp((v.z + 82.) / 50.);
        d.x += side * of(6.2, 4.6) * wide * gauss((y + 95.) / 20., 0.);
        // Half as wide as measured at the height of the mouth and the jaw.
        let wide = ramp((x - 14.) / 24.) * ramp((v.z + 100.) / 55.) * (1. - mouth);
        d.x += side
            * wide
            * (of(4.6, 3.6) * gauss((y + of(72., 63.)) / of(24., 22.), 0.)
                + of(1.5, 1.2) * gauss((y + 40.) / 18., 0.));
        d.z += free * 1.6 * gauss((x - 37.) / 16., (y + 29.) / 14.);
        let full = free * gauss((x - 45.) / 16., (y + 57.) / 18.);
        d += Vec3::new(side * 0.8, 0., 1.) * (1.7 * of(0.4, 1.) * full);
        let low = (1. - mouth) * front * ramp((-y - 78.) / 24.);
        // The chin is the lowest of it. From there the edge of the jaw climbs
        // towards the ear, or the head is a box from below.
        d.y -= low * of(5.4, 4.4) * gauss(x / of(36., 27.), 0.);
        d.z += front * (1. - mouth) * 1.4 * gauss(x / 14., (y + 97.) / 9.);
        d.z -= front * (1. - mouth) * 1.2 * gauss(x / 15., (y + 84.) / 4.);
        d
    }

    /// Where bone lies under the skin: the ridge of the brows, the cheekbone
    /// with the hollow under it, the corner of the jaw, the chin and the flat
    /// sides of the nose. Without them a face is as smooth as a doll's. They
    /// are bolder on a man, and nobody has as much of each as the next one.
    fn planes(&self, v: Vec3, side: f32, front: f32) -> Vec3 {
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        if y > 46. || front <= 0. && x < 38. {
            return Vec3::ZERO;
        }
        let man = self.p.broad;
        let of = |m: f32, w: f32| if man { m } else { w };
        let own = |shift: u32| 0.55 + 0.90 * ((self.p.seed >> shift) & 63) as f32 / 63.;
        let eye = Vec2::new((x - 31.) / 18., (y - 0.5) / 11.).length();
        let clear = ramp((eye - 1.) / 0.75);
        let mouth = ramp((38. - x) / 13.) * ramp((22. - (y + 67.).abs()) / 11.) * front;
        let free = clear * (1. - mouth);
        let mut d = Vec3::ZERO;
        // The brow stands over the eye, and falls back above it.
        let over = ramp((z + 58.) / 40.) * clear;
        let ridge = gauss((x - 26.) / 21., (y - 18.5) / 7.0);
        d.z +=
            over * own(3) * (of(3.3, 0.9) * ridge + of(1.3, 0.3) * gauss(x / 10., (y - 15.) / 8.));
        d.z -= over * of(1.5, 0.4) * gauss(x / 44., (y - 33.) / 7.);
        d.x -= side * over * of(2.6, 1.5) * gauss((x - 64.) / 11., (y - 16.) / 15.);
        // The cheekbone, and what is hollow between it and the jaw.
        let bone = free * ramp((z + 62.) / 40.);
        let high = bone * of(0.85, 0.66) * own(15) * gauss((x - 51.) / 14., (y + 23.) / 10.5);
        d += Vec3::new(side * of(1.7, 1.5), 0.5, of(1.9, 1.7)) * high;
        let hollow = bone * of(0.13, 0.05) * own(21) * gauss((x - 47.) / 13., (y + 53.) / 14.);
        d -= Vec3::new(side * of(2.3, 1.5), 0., of(2.9, 1.7)) * hollow;
        // The jaw turns at a corner and runs from there to the chin.
        let corner = gauss((y + 80.) / 17., (z + 44.) / 30.) * ramp((x - 30.) / 17.) * (1. - mouth);
        d.x += side * of(4.2, 1.0) * own(27) * corner;
        d.y += of(-1.6, 1.8) * corner;
        let ahead = ramp((z + 34.) / 34.) * (1. - mouth);
        d.x += v.x * ahead * of(0.15, 0.03) * own(39) * gauss(x / 30., (y + 98.) / 13.);
        d.z += ahead * of(2.0, 0.8) * gauss(x / 20., (y + 97.) / 11.);
        d.y -= of(2.8, 0.) * ahead * ramp((-y - 80.) / 17.) * ramp((52. - x) / 30.);
        // Between the lower lip and the chin the skin goes in.
        d.z -= ahead * of(1.3, 0.7) * gauss(x / 17., (y + 85.) / 4.5);
        // The nose has a back and two sides, and a tip of its own.
        if x < 26. && (-58. ..14.).contains(&y) && z > -8. {
            let near = free * front;
            d.z += near * of(2.1, 0.9) * own(45) * gauss(x / 7.5, (y + 15.) / 13.);
            d.z -= near * of(1.5, 0.9) * gauss((x - 12.) / 4.2, (y + 22.) / 15.);
            d.z += near * of(1.5, 0.8) * gauss(x / 8., (y + 39.) / 6.5);
            d.y -= near * of(1.0, 0.) * gauss(x / 10., (y + 40.) / 8.);
        }
        d
    }

    /// The finer measures: how far a place on the face at rest goes with
    /// them. Nothing of it reaches the lids or the lips, which meet.
    fn sculpt(&self, v: Vec3, side: f32, front: f32) -> Vec3 {
        use profile::*;
        let p = self.p;
        if p.sliders[TIP_TILT..=EAR_TURN].iter().all(|&s| s == 50) {
            return Vec3::ZERO;
        }
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        let a = |i: usize| p.value(i);
        let mut d = Vec3::ZERO;
        let eye = Vec2::new((x - 31.) / 18., (y - 0.5) / 11.).length();
        let clear = ramp((eye - 1.) / 0.75);
        let mouth = ramp((38. - x) / 13.) * ramp((22. - (y + 67.).abs()) / 11.) * front;
        let free = clear * (1. - mouth);
        // The nose: its root, the ridge, the tip and the wings.
        if x < 32. && (-62. ..20.).contains(&y) && z > -12. {
            let near = free * front * ramp((30. - x) / 12.);
            d.z += near * 4.0 * a(NOSE_ROOT) * gauss(x / 9.5, (y + 3.) / 9.);
            d.z += near * 5.4 * a(NOSE_HUMP) * gauss(x / 7.5, (y + 17.) / 10.);
            let tip = near * gauss(x / 11., (y + 39.) / 9.);
            d.z += 4.8 * a(TIP_REACH) * tip;
            let bulb = near * gauss(x / 9., (y + 37.) / 8.);
            d.x += v.x * 0.38 * a(TIP_WIDTH) * bulb;
            d.z += 0.7 * a(TIP_WIDTH) * bulb;
            let wing = near * gauss((x - 13.) / 6.5, (y + 41.) / 8.5);
            d.x += side * 3.1 * a(NOSTRIL_WIDTH) * wing * ramp(x / 7.);
            d.y += 2.4 * a(NOSTRIL_HEIGHT) * wing;
        }
        // Cheekbones, and the flesh of the cheeks under them.
        let bone = free * ramp((z + 62.) / 40.);
        d.y += bone * 4.4 * a(CHEEK_HEIGHT) * gauss((x - 46.) / 17., (y + 27.) / 15.);
        let ridge = bone * gauss((x - 59.) / 15., (y + 25.) / 17.);
        d += Vec3::new(side * 4.0, 0., 1.6) * (a(CHEEK_WIDTH) * ridge);
        let flesh = free * front * gauss((x - 43.) / 17., (y + 56.) / 19.);
        d += Vec3::new(side * 2.7, 0., 3.7) * (a(CHEEK_FULL) * flesh);
        // The corner of the jaw, and the chin.
        let corner = gauss((y + 82.) / 21., (z + 46.) / 32.) * ramp((x - 30.) / 17.);
        let corner = corner * (1. - mouth);
        d.x += side * 4.6 * a(JAW_CORNER) * corner;
        d.y -= 6.0 * a(JAW_HEIGHT) * corner;
        let ahead = ramp((z + 34.) / 34.) * (1. - mouth);
        let low = ahead * ramp((-y - 80.) / 17.);
        d.y -= 6.2 * a(CHIN_LENGTH) * low * ramp((52. - x) / 30.);
        d.z += ahead * 5.2 * a(CHIN_REACH) * gauss(x / 24., (y + 98.) / 16.);
        d.x += v.x * ahead * 0.27 * a(CHIN_WIDTH) * gauss(x / 34., (y + 99.) / 15.);
        d.z -= ahead * 1.7 * a(CHIN_CLEFT) * gauss(x / 3.6, (y + 97.) / 9.);
        // The brow, the forehead over it and the temples beside it.
        let over = ramp((z + 58.) / 40.) * clear;
        d.z += over * 3.4 * a(BROW_RIDGE) * gauss((x - 25.) / 25., (y - 18.) / 7.5);
        d.x += v.x * over * 0.055 * a(FOREHEAD_WIDTH) * gauss((y - 42.) / 24., 0.);
        d.x += side * over * 2.9 * a(TEMPLES) * gauss((x - 63.) / 12., (y - 14.) / 17.);
        // An ear grows and turns out about where it meets the head.
        let ear = ramp((x - 69.) / 5.) * gauss((y + 14.) / 46., (z + 66.) / 34.).powf(0.35);
        if ear > 0. {
            let root = Vec3::new(side * 70., -16., -56.);
            let from = v - root;
            let big = 1. + 0.17 * a(EAR_SIZE);
            let turn = Quat::from_rotation_y(side * 0.30 * a(EAR_TURN));
            d += (turn * (from * big) - from) * ear;
        }
        d
    }

    /// What the kinds of noses, jaws and mouths differ in beyond the measures
    /// of `sculpt`: a nose that turns up or hangs, that is long or bent.
    fn finer(&self, v: Vec3, side: f32, front: f32) -> Vec3 {
        use profile::*;
        let p = self.p;
        if p.sliders[TIP_TILT] == 50 && p.sliders[FINER].iter().all(|&s| s == 50) {
            return Vec3::ZERO;
        }
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        let a = |i: usize| p.value(i);
        let mut d = Vec3::ZERO;
        let mouth = ramp((38. - x) / 13.) * ramp((22. - (y + 67.).abs()) / 11.) * front;
        if x < 34. && (-64. ..16.).contains(&y) && z > 4. {
            // All that stands out from the face turns about where it meets the
            // bridge: the tip goes up and the nostrils look ahead, or it hangs
            // over the lip.
            let out = front * (1. - mouth) * gauss(x / 17., 0.) * ramp((z - 6.) / 12.);
            let low = out * ramp((-10. - y) / 20.);
            let turn = a(TIP_TILT) * if a(TIP_TILT) > 0. { 0.20 } else { 0.16 };
            d.y += low * turn * (z - 8.);
            d.z -= low * turn * (y + 30.) * 0.75;
            d.y -= low * 3.6 * a(NOSE_LENGTH);
            let size = 0.15 * a(NOSE_SIZE);
            d += Vec3::new(v.x * size, (y + 26.) * 0.6 * size, (z - 8.) * 1.2 * size) * out;
            // One that was broken once.
            let bent = gauss(0., (y + 13.) / 10.) - 0.55 * gauss(0., (y + 36.) / 10.);
            d.x += out * 3.4 * a(NOSE_BEND) * bent;
            let line = out * a(TIP_LINE);
            d.z += line
                * (0.9 * gauss(x / 5., (y + 38.) / 5.)
                    - 1.5 * gauss((x - 10.5) / 2.6, (y + 37.) / 5.));
        }
        // The edge of the jaw, drawn sharper or softer, and how far it stands out.
        let along = ramp((z + 74.) / 26.) * ramp((x - 24.) / 16.) * (1. - mouth);
        let edge = gauss((y + 90. - 0.24 * (x - 30.)) / 8., 0.)
            - 0.8 * gauss((y + 68. - 0.24 * (x - 30.)) / 9., 0.);
        d.x += side * 2.1 * a(JAW_LINE) * along * edge;
        let ahead = ramp((z + 40.) / 40.) * ramp((-y - 72.) / 16.) * (1. - mouth);
        d.z += 4.4 * a(JAW_REACH) * ahead;
        // Both lips go with the skin round them, or the seam would open.
        let round = front * gauss(x / 26., (y + 67.) / 15.);
        d.z += 2.4 * a(MOUTH_REACH) * round * if a(MOUTH_REACH) < 0. { 0.55 } else { 1. };
        d.y += 2.2 * a(MOUTH_HEIGHT) * round;
        d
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
