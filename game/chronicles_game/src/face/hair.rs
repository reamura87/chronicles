//! Seeded hair in millimetres relative to the eye line. The underlayer
//! follows the skull. Each outer lock is a curved, indexed strip whose
//! cross sections can be skinned to a short guide at runtime.
use super::*;

pub(in super::super) const STEPS: usize = 20;

#[derive(Clone, Copy)]
pub(in super::super) struct Strip {
    pub start: usize,
    pub columns: usize,
    pub free: f32,
    pub phase: f32,
    /// Where round the head it falls: 0 in front, positive on the left.
    pub angle: f32,
    /// A single hair.
    pub fine: bool,
}

/// How hair is done up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Way {
    Loose,
    /// In one tail, high at the back.
    Tail,
    /// In a tail on either side.
    Twin,
    /// Wound into a coil.
    Coil,
}

impl Way {
    /// How a cut is meant to be worn.
    pub fn of(p: Profile) -> Self {
        match p.style {
            4 => Self::Coil,
            5 => Self::Tail,
            8 => Self::Twin,
            _ => Self::Loose,
        }
    }

    /// What else can be done with it: a tail or a coil of what hangs, and
    /// loose hair of what is tied. Cropped hair stays as it is.
    pub fn other(p: Profile) -> Option<Self> {
        let coil = (p.seed >> 23) & 7;
        match p.style {
            0 | 7 => None,
            3 if coil < 3 => Some(Self::Coil),
            6 if coil < 2 => Some(Self::Coil),
            1 | 2 | 3 | 6 => Some(Self::Tail),
            _ => Some(Self::Loose),
        }
    }

    pub fn tied(self) -> bool {
        self != Self::Loose
    }

    /// Where it is held together, for the hand of either side, in metres
    /// about the eyes of a head without any sliders.
    pub fn tie(self, p: Profile) -> [Vec3; 2] {
        let comb = Comb::new(p, &Palette::new(p), self, 1.);
        [-1., 1.].map(|side| {
            let at = match self {
                Self::Coil => Vec3::new(-6., 50., -128.),
                _ => comb.knot(side).0,
            };
            Vec3::Y * 1.616 + at * 0.001
        })
    }
}

struct Comb {
    part: f32,
    style: usize,
    way: Way,
    /// How much of what holds it together is there, 0 to 1.
    held: f32,
    forehead: f32,
    seed: u64,
    color: Vec3,
    volume: f32,
    length: f32,
}

impl Comb {
    fn new(p: Profile, c: &Palette, way: Way, held: f32) -> Self {
        let style = p.style as usize;
        Self {
            style,
            way,
            held,
            seed: p.seed,
            part: [0.32, -0.16, 0.31, -0.35, 0.21, -0.27, 0.06, 0.46, 0.0][style],
            volume: p.value(profile::VOLUME),
            length: p.value(profile::LENGTH),
            forehead: p.value(4) * 6.,
            color: c.hair * 0.83 + tone(0x100904),
        }
    }

    /// Whether it is worn as it was cut to be.
    fn own(&self) -> bool {
        self.way
            == match self.style {
                4 => Way::Coil,
                5 => Way::Tail,
                8 => Way::Twin,
                _ => Way::Loose,
            }
    }

    /// How far the side hair hangs below the eyes, in mm. What was `cut` to
    /// be left out of a tail is short whether the rest is tied or not.
    fn reach(&self, cut: bool) -> f32 {
        let hangs = match self.style {
            4 | 5 if !cut && !self.own() => 323.,
            8 if !cut && !self.own() => 243.,
            style => [86., 134., 198., 323., 69., 118., 371., 55., 109.][style],
        };
        hangs * (1. + self.length * 0.32)
    }

    /// The angle a tail sits at, and how far down the back of the head.
    fn seat(&self, side: f32) -> [f32; 2] {
        if self.way == Way::Twin {
            [side * 2.01, 1.45]
        } else {
            [side * PI, 1.02]
        }
    }

    /// Where a tail is tied, and the way it leaves the head.
    fn knot(&self, side: f32) -> (Vec3, Vec3) {
        let [a, bend] = self.seat(side);
        (self.dome(a, bend, 12.), Vec3::new(a.sin(), 0., a.cos()))
    }

    // Stable per-lock draws, independent of frame rate and NPC order.
    fn noise(&self, k: u64) -> f32 {
        let mut x = self.seed ^ k.wrapping_mul(0x9e3779b97f4a7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((x ^ (x >> 31)) >> 40) as f32 / 16777216.
    }

    fn dome(&self, a: f32, bend: f32, lift: f32) -> Vec3 {
        let lift = lift + self.volume * 6.5 * (0.48 + 0.52 * ramp(bend));
        let (sn, cs) = a.sin_cos();
        let (r, h) = bend.sin_cos();
        let sweep = self.part * 56. * h.max(0.).powi(4);
        let z = if cs > 0. { 111. + self.forehead } else { 112. };
        Vec3::new(
            sweep + (85. + lift) * r * sn,
            22. + (114. + lift) * h,
            -5. + (z + lift) * r * cs,
        )
    }

    fn base(&self, m: &mut Paint) {
        // The hairline stops above the brows and curves behind the ears.
        // Keep the back short here. Independent locks form the silhouette.
        let shade = self.color * 0.54;
        grid(m, 112, 22, |u, t| {
            let a = TAU * (u - 0.5);
            let length = ramp((a.abs() - 0.40) / 0.98);
            let edge = 1.21
                + 0.49 * length
                + 0.74 * ramp((a.abs() - 1.15) / 1.05)
                + 0.038 * (a * 7.).sin()
                + 0.024 * (a * 17.).cos();
            let bend = 0.0001 + t * edge;
            let phase = a + 0.025 * (4. * a + t * 3.).sin() * t;
            let mut p = self.dome(
                phase,
                bend,
                3.2 + 0.68 * (31. * phase).sin() * ramp(t * 4.) - 6. * ramp((t - 0.85) / 0.15),
            );
            // Tuck the last few rows into the forehead instead of cutting a
            // straight, floating edge across the part.
            let hairline = ramp((t - 0.78) / 0.22) * ramp((1.37 - a.abs()) / 0.70);
            p.z -= hairline * (11.5 + 5.6 * self.volume + 1.25 * (61. * a).cos());
            (
                p,
                shade * (0.86 + 0.14 * (29. * a).cos() + 0.21 * hairline),
                u,
                t,
            )
        });
        if self.way == Way::Coil && self.held > 0. {
            // Tucked coil with offset winding around the occipital bone.
            // While it is being wound it is small and lies deeper.
            let size = self.held.cbrt() * if self.own() { 1. } else { 0.88 };
            grid(m, 84, 24, |u, v| {
                let a = TAU * u + v * 2.6;
                let radius = 1. + 0.046 * (TAU * u * 12.).sin() + 0.023 * (TAU * u * 19.).cos();
                let (r, y) = (PI * (0.995 * v + 0.002)).sin_cos();
                let p = Vec3::new(59. * a.sin() * r, 53. * y, 49. * a.cos() * r) * radius * size
                    + Vec3::new(-6., 50., -116. + 30. * (1. - self.held));
                (p, self.color * (0.8 + 0.17 * (TAU * u * 12.).sin()), u, v)
            });
        }
        if matches!(self.way, Way::Tail | Way::Twin) && self.held > 0. {
            for side in [-1., 1.] {
                if self.way == Way::Tail && side < 0. {
                    continue;
                }
                let (root, forward) = self.knot(side);
                let right = forward.cross(Vec3::Y);
                grid(m, 36, 10, |u, v| {
                    let direction = right * (TAU * u).sin() + Vec3::Y * (TAU * u).cos();
                    let radius = 20. + self.volume * 2.3 + 2. * (PI * v).sin();
                    let p = root + forward * (v * 17. - 3.) + direction * radius;
                    let tint = tone(0x572332).lerp(
                        tone(0xc18b50),
                        if !(0.14..0.86).contains(&v) { 0.82 } else { 0. },
                    );
                    (p, tint, u, v)
                });
            }
        }
    }
}

fn grid(m: &mut Paint, nx: usize, ny: usize, sample: impl Fn(f32, f32) -> (Vec3, Vec3, f32, f32)) {
    let start = m.xyz.len();
    let width = nx + 1;
    for j in 0..=ny {
        for i in 0..=nx {
            let (p, color, u, v) = sample(i as f32 / nx as f32, j as f32 / ny as f32);
            m.xyz.push((Vec3::Y * 1.616 + p * 0.001).to_array());
            m.colors.push(color.extend(1.).to_array());
            m.uv.push(Surface::Hair.uv(u, v));
        }
    }
    for j in 0..=ny {
        for i in 0..=nx {
            let at = |x: usize, y: usize| Vec3::from(m.xyz[start + x + y * width]);
            let tangent = at((i + 1).min(nx), j) - at(i.saturating_sub(1), j);
            let down = at(i, (j + 1).min(ny)) - at(i, j.saturating_sub(1));
            let n = down.cross(tangent).try_normalize().unwrap_or(Vec3::Y);
            m.normals.push(n.to_array());
            if i == nx || j == ny {
                continue;
            }
            let a = (start + j * width + i) as u32;
            let b = a + width as u32;
            m.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
}

#[derive(Clone, Copy)]
struct Lock {
    start: f32,
    end: f32,
    tip: f32,
    lift: f32,
    width: f32,
    turn: f32,
    phase: f32,
    fringe: bool,
}

impl Lock {
    // Gather along the scalp, pin a tie at the second guide node,
    // then fan out into a free hanging tail with a curved centreline.
    fn tied(self, comb: &Comb, t: f32) -> (Vec3, Vec3) {
        let twin = comb.way == Way::Twin;
        let side = self.end.signum();
        let [a, bend] = comb.seat(side);
        let k = (t / 0.4).min(1.);
        let pull = ramp(k);
        let angle = blend(self.start, a, pull);
        let arc = k * bend + (PI * k).sin() * (0.75 - 0.26 * (self.end.abs() - 1.));
        let n = Vec3::new(angle.sin() * arc.sin(), arc.cos(), angle.cos() * arc.sin());
        let root = comb.dome(angle, arc, blend(self.lift, 12., pull) * ramp(k * 3.));
        let d = ((t - 0.4) / 0.6).max(0.);
        let phase = self.phase + 0.7 * d;
        let radius = (7. + 22. * (PI * d).sin() + 11. * d)
            * (0.68 + 0.32 * (self.phase * 3.).cos())
            * (1. + comb.volume * 0.23);
        let twist = Vec3::new(phase.sin(), 0., phase.cos());
        // What is tied is as long as it was when it hung.
        let length = if comb.own() {
            (if twin { 270. } else { 351. }) * (1. + comb.length * 0.29)
        } else {
            comb.reach(false) + 28.
        };
        let short = (length / 351.).min(1.);
        let delta = Vec3::new(
            if twin {
                side * (50. * ramp(d * 2.7) + 16. * (PI * d).sin())
            } else {
                10. * (6. * d).sin()
            },
            22. * (d * PI).sin() - length * d.powf(1.32) * (0.93 + 0.09 * self.phase.sin()),
            if twin {
                -77. * ramp(d * 1.8)
            } else {
                (-64. * ramp(d * 3.5) + 13. * (PI * d).sin()) * (0.45 + 0.55 * short)
            },
        );
        // Waves stay waves.
        let delta = if comb.style == 6 {
            let s = length * d * 0.031 + 0.5 * self.phase.sin();
            delta + Vec3::new(s.sin(), 0., 0.6 * s.cos()) * 13. * ramp(d * 2.)
        } else {
            delta
        };
        (
            root + twist * radius * pull + delta,
            n.lerp(twist, ramp(d * 4.)).normalize_or_zero(),
        )
    }

    fn point(self, comb: &Comb, t: f32) -> (Vec3, Vec3) {
        // Of a cut that is meant to be tied the front stays short and out of
        // it. Of long hair all goes in but the fringe.
        let outer = |from: f32| !self.fringe && (!comb.own() || self.end.abs() > from);
        if matches!(comb.way, Way::Tail | Way::Twin) && outer(1.11) {
            return self.tied(comb, t);
        }
        if comb.way == Way::Coil && outer(1.18) {
            // Comb the sides backwards into the coil along the scalp.
            let wrap = ramp((t - 0.30) / 0.70);
            let angle = blend(self.start, self.end.signum() * (PI - 0.08), wrap)
                + 0.058 * (t * TAU + self.phase).sin();
            let bend = t * 1.32 + (PI * t).sin() * (1.12 - 0.37 * (self.end.abs() - 1.18));
            let lift = ramp(t * 4.) * (self.lift + 1.65 * (self.phase + 7. * t).sin());
            let out = Vec3::new(
                angle.sin() * bend.sin(),
                bend.cos(),
                angle.cos() * bend.sin(),
            );
            return (comb.dome(angle, bend, lift), out);
        }
        // Arc length parametrization of the crown followed by a hanging
        // section. The same tangent continues across the temple.
        let arc = ((self.tip - 22.) / (114. + self.lift)).clamp(0., 1.).acos();
        let hang = (22. - self.tip).max(0.);
        let bend = (arc + hang / 118.) * t;
        let drop = (bend - arc).max(0.) * 118.;
        // A short bang has no room for the full curl of a long lock.
        let drape = drop / hang.max(83.);
        let flow = if self.fringe {
            ramp((t - 0.12) / 0.88)
        } else {
            ramp(t * 1.6)
        };
        let a = blend(self.start, self.end, flow)
            + self.turn * (PI * t).sin()
            + (if self.fringe { 0.014 } else { 0.030 }) * (t * TAU + self.phase).sin();
        let mut lift = blend(
            1.,
            self.lift + 1.7 * (t * 8. + self.phase).cos(),
            ramp(bend * 1.02),
        );
        let mut angle = a;
        if hang > 0. {
            // Layered ends turn inwards, with a different kick on each tip.
            let tuck = if self.fringe { 1.8 } else { 8. };
            lift += 4. * (PI * drape).sin() - tuck * ramp((drape - 0.55) / 0.45)
                + self.phase.sin() * 9. * drape * drape * drape;
            angle += (if self.fringe { 0.026 } else { 0.079 })
                * (drop * 0.031 + self.phase).sin()
                * drape;
            if !self.fringe && self.end.abs() > 1.23 {
                // Short layers follow the jaw. Long hair falls behind
                // the shoulders instead of cutting through the torso.
                let back = ramp((drop - 58.) / 159.);
                angle = blend(
                    angle,
                    angle.signum() * (2.51 + (a.abs() - 1.85) * 0.49),
                    back,
                );
                lift += 33. * ramp((drop - 146.) / 103.);
            }
        }
        let mut p = comb.dome(angle, bend.min(arc), lift);
        p.y -= drop;
        let falls = matches!(comb.style, 2 | 3 | 6) || self.tip < -160.;
        if !self.fringe && self.end.abs() <= 1.23 && falls {
            let chest = ramp((drop - 74.) / 173.);
            let wave = (drop * 0.033 + self.phase).sin();
            p.x += a.signum() * (4.7 * wave + 6.5) * chest;
            p.z = blend(p.z, 142. + 11. * wave, chest);
        }
        if comb.style == 6 && !self.fringe {
            let s = drop * 0.031 + 0.86 * self.phase.sin() + a.abs() * 2.1;
            let curl = ramp(drop / 108.) * (14. + comb.volume * 6.);
            p.x += a.signum() * curl * (0.68 + s.sin());
            p.z += curl * s.cos() * 0.54;
        }
        let radial = Vec3::new(angle.sin(), 0., angle.cos());
        let up = bend.min(arc).cos();
        let out = radial * bend.min(arc).sin() + Vec3::Y * up;
        (p, out)
    }

    fn segments(&self, fine: bool) -> usize {
        if fine {
            1
        } else if self.width < 7. {
            2
        } else {
            4
        }
    }

    fn draw(self, m: &mut Paint, comb: &Comb, id: u64, fine: bool) {
        let random = |k| comb.noise(id * 37 + k);
        let nx = self.segments(fine);
        let start = m.xyz.len();
        let shade = 0.80 + 0.37 * random(1);
        let shine = tone(0x39343a) * (0.42 + 0.43 * random(3));
        // Stay within one of four strand masks. A single fine hair uses
        // only the uninterrupted centre of a tile.
        let u_width = if fine {
            0.012
        } else if self.width < 7. {
            0.062
        } else {
            0.246
        };
        let tile = (random(2) * 4.).floor();
        let u0 = (tile + 0.5) * 0.25 - u_width * 0.5;
        // Sample the guide once and differentiate neighbouring samples.
        // All strands in this lock now use the same smooth moving frame.
        let spine: [_; STEPS + 1] =
            std::array::from_fn(|j| self.point(comb, j as f32 / STEPS as f32));
        let rows: [_; STEPS + 1] = std::array::from_fn(|j| {
            let t = j as f32 / STEPS as f32;
            let (point, normal) = spine[j];
            let next = spine[(j + 1).min(STEPS)].0;
            let prev = spine[j.saturating_sub(1)].0;
            let side = normal.cross(next - prev).try_normalize().unwrap_or(Vec3::X);
            let (s, c) = ((0.055 + 0.24 * t) * (self.phase + 4.9 * t).sin()).sin_cos();
            let taper = if fine {
                (1. - t * t).sqrt()
            } else {
                // The texture ends each fibre independently. Leave room
                // across the tip so the strands never meet at one point.
                1. - (if self.fringe { 0.59 } else { 0.69 }) * t * t * t
            };
            let width = self.width * (0.012 + 0.988 * ramp(t * 5.4)) * (0.008 + 0.992 * taper);
            (point, side * c + normal * s, normal * c - side * s, width)
        });
        let sheen = 0.38 + 0.045 * self.phase.cos();
        grid(m, nx, STEPS, |u, t| {
            let (point, across, outer, width) = rows[(t * STEPS as f32).round() as usize];
            let s = u * 2. - 1.;
            let ridge = if fine {
                0.
            } else {
                width * 0.155 * (1. - s * s)
            };
            let tip = ramp((t - 0.71) / 0.29);
            let stray = if fine {
                (PI * t).sin() * 1.35 + (t * 7. + self.phase).sin() * 1.2 * t
            } else {
                0.
            };
            let p = point + across * (width * s + stray) + outer * (ridge + stray * 0.6);
            let gloss =
                gauss((t - sheen - 0.04 * s) / 0.115, 0.) + 0.42 * gauss((t - 0.76) / 0.068, 0.);
            let depth = (0.57 + 0.56 * ramp(t * 3.6)) * (1. - 0.07 * tip);
            let pigment =
                comb.color * shade * depth * (1. - 0.21 * s * s + 0.18 * gloss) + shine * gloss;
            (
                p,
                pigment,
                u0 + u * u_width,
                if fine { t * 0.65 } else { t },
            )
        });
        let free = if self.fringe {
            0.48
        } else {
            match comb.way {
                Way::Tail | Way::Twin => 0.60,
                Way::Coil => 0.,
                Way::Loose => 0.68,
            }
        };
        m.guides.push(Strip {
            start,
            columns: nx + 1,
            free,
            phase: self.phase,
            angle: self.end,
            fine,
        });
    }
}

/// What lies on the skull, with the band or the coil that holds the hair
/// together as far as it is there.
pub(in super::super) fn scalp(m: &mut Paint, p: Profile, c: &Palette, way: Way, held: f32) {
    Comb::new(p, c, way, held).base(m);
}

/// Everything over it. The locks are the same, in the same order and with as
/// many points, whichever way they are worn.
pub(in super::super) fn groom(m: &mut Paint, p: Profile, c: &Palette, way: Way) {
    let comb = Comb::new(p, c, way, 1.);
    let style = comb.style;
    // Plan the strip widths before tessellating. Hair sliders rebuild
    // this buffer while dragging, so avoid growing its five arrays in steps.
    let mut plan = Vec::with_capacity(304);
    let mut group = |lock: Lock| {
        plan.push((lock, false));
        let key = plan.len() as u64 * 313;
        // Fine fibres follow their parent flow. Concentrate them along
        // the hairline where they actually change the silhouette.
        for i in 0..if lock.fringe && lock.width > 5. { 3 } else { 2 } {
            let r = |k| comb.noise(key + i * 23 + k);
            let fine = i > 0;
            let parting = (r(0) - 0.5) * lock.width / 78.;
            let child = Lock {
                start: lock.start + parting * 0.49,
                end: lock.end + parting,
                tip: lock.tip + (r(1) - 0.5) * if lock.fringe { 14. } else { 30. },
                lift: lock.lift + if fine { 1.2 + r(2) * 2.9 } else { 1.6 },
                width: if fine {
                    0.22 + 0.24 * r(3)
                } else {
                    lock.width * (0.18 + r(3) * 0.26)
                },
                turn: lock.turn + 0.050 * (r(4) - 0.5),
                phase: lock.phase + 0.48 * (r(5) - 0.5),
                ..lock
            };
            plan.push((child, fine));
        }
    };
    for side in [-1., 1.] {
        for i in 0..24 {
            let k = 10000 + (side > 0.) as u64 * 800 + i * 13;
            let r = |j| comb.noise(k + j);
            let f = (i as f32 + 0.41 * r(0)) / 24.;
            let a = 0.81 + (PI - 0.78) * f;
            let front = ramp((1.22 - a) / 0.41);
            let coiled = if style == 4 {
                ramp((a - 0.84) / 0.54)
            } else {
                0.
            };
            let tuck = if comb.own() { coiled } else { 0. };
            let cropped = if matches!(style, 0 | 7) {
                gauss((a - 1.6) / 0.43, 0.)
            } else {
                0.
            };
            let end = a + 0.046 * (r(4) - 0.5) + 0.20 * cropped;
            let cut = match style {
                4 => end + 0.11 * coiled <= 1.18,
                5 | 8 => end <= 1.11,
                _ => false,
            };
            let drop = comb.reach(cut) * (1. - 0.15 * r(2)) + (r(1) - 0.5) * 34.;
            let down = !cut && !comb.own() && matches!(style, 4 | 5 | 8);
            let layer = if (style == 3 || down) && i % 3 == 0 {
                61.
            } else {
                0.
            };
            group(Lock {
                start: side * (a - 0.16 + 0.14 * r(3)),
                end: side * (end + 0.11 * tuck),
                tip: 22. - drop
                    + front * if style == 2 { drop * 0.49 } else { 20. }
                    + tuck * 26.
                    + cropped * 36.
                    + layer,
                lift: 6. + 7. * r(5) - 4. * tuck - 5. * cropped,
                width: 11.2 + 6.2 * r(6),
                turn: side * (0.19 * (r(7) - 0.5) - 0.09),
                phase: TAU * r(8),
                fringe: false,
            });
        }
        let border = comb.part * 0.98;
        let count = if side * comb.part > 0. { 7 } else { 13 };
        for i in 0..count {
            let k = 30000 + (side > 0.) as u64 * 900 + i * 15;
            let r = |j| comb.noise(k + j);
            let f = (i as f32 + 0.6 * r(1)) / count as f32;
            let angle = blend(border, side * 1.13, f);
            let temple = ramp((angle.abs() - 0.64) / 0.39);
            let falling = ramp((f - 0.12) / 0.64);
            let swept = if matches!(style, 0 | 4 | 5 | 7) {
                0.22
            } else {
                0.087
            };
            let brow = 28. - falling * 12. + (r(2) - 0.5) * 8. - 8. * gauss(angle / 0.185, 0.);
            let tip = blend(
                brow.max(9. - 12. * gauss(angle / 0.15, 0.)),
                -54. - 46. * r(3),
                temple,
            );
            let tip = match style {
                7 => tip * 0.49 + 25.,
                6 => tip + 21. * (1. - temple),
                _ => tip,
            };
            group(Lock {
                start: angle * 0.86 + border * 0.12 - side * (swept + 0.06 * r(0)) * ramp(3. * f),
                end: angle + side * (0.025 + swept * (1. - f)) * ramp(f * 4.5),
                tip,
                lift: 5.5 + 6. * r(4) + 3.5 * (1. - f),
                width: 7.6 + 5.8 * r(5),
                turn: -side * (0.16 + 0.06 * r(6)) * ramp(3. * f),
                phase: TAU * r(7),
                fringe: true,
            });
        }
        // Bridge the part into the sides with shallow overlapping arcs.
        for i in 0..4 {
            let k = 27000 + (side > 0.) as u64 * 100 + 13 * i;
            let r = |j| comb.noise(k + j);
            group(Lock {
                start: side * (0.39 + 0.13 * i as f32),
                end: side * (0.93 + 0.086 * i as f32),
                tip: if style == 7 {
                    -12. - 18. * r(0)
                } else {
                    -32. - 61. * r(0)
                },
                lift: 10. + r(1) * 4.,
                width: 11. + 2. * r(2),
                turn: side * (0.06 * r(3) - 0.09),
                phase: TAU * r(4),
                fringe: true,
            });
        }
        // Broken fringe and two fine tendrils at the temple. These start
        // further back than the part and curl separately near the cheek.
        for i in 0..4 {
            let k = 40000 + (side > 0.) as u64 * 300 + i * 10;
            let r = |j| comb.noise(k + j);
            let temple = i >= 2;
            group(Lock {
                start: comb.part * 0.68 + side * (0.12 + 0.24 * r(0)),
                end: side
                    * if temple {
                        0.86 + 0.12 * r(1)
                    } else {
                        0.095 + 0.18 * r(1)
                    },
                tip: if style == 7 {
                    8. + 29. * r(2)
                } else if temple {
                    -43. - 51. * r(2)
                } else {
                    11. + 15. * r(2)
                },
                lift: 15. + 4. * r(3),
                width: 1.6 + 1.7 * r(4),
                turn: -side * (0.065 + r(5) * 0.057),
                phase: TAU * r(6),
                fringe: true,
            });
        }
    }
    let segments: usize = plan.iter().map(|(lock, fine)| lock.segments(*fine)).sum();
    let vertices = (segments + plan.len()) * (STEPS + 1);
    m.xyz.reserve_exact(vertices);
    m.normals.reserve_exact(vertices);
    m.colors.reserve_exact(vertices);
    m.uv.reserve_exact(vertices);
    m.indices.reserve_exact(segments * STEPS * 6);
    m.guides.reserve_exact(plan.len());
    for (index, (lock, fine)) in plan.into_iter().enumerate() {
        lock.draw(m, &comb, index as u64 + 1, fine);
    }
}
