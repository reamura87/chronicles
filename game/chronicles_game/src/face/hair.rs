//! Seeded hair in millimetres relative to the eye line. The underlayer
//! follows the skull. Each outer lock is a curved, indexed strip whose
//! cross sections can be skinned to a short guide at runtime.
use super::*;
use flow::{Design, Path};
#[path = "hair/flow.rs"]
mod flow;

pub(in super::super) const STEPS: usize = 25;

#[derive(Clone, Copy)]
pub(in super::super) struct Strip {
    pub start: usize,
    pub columns: usize,
    /// One less than it has rows: `STEPS` for a lock, and something else for
    /// what is plaited or tied.
    pub rows: usize,
    /// The part of its guide it lies along, from the root to the tip.
    pub span: [f32; 2],
    /// The strip whose guide carries it along, when it has none of its own.
    pub like: Option<usize>,
    pub free: f32,
    pub phase: f32,
    /// Where round the head it falls: 0 in front, positive on the left.
    pub angle: f32,
    /// A single hair.
    pub fine: bool,
}

impl Strip {
    pub fn lock(&self) -> bool {
        self.rows == STEPS
    }

    /// The way across the lock at every point of it, square to the way its
    /// strands run, which is what the light glances off.
    pub fn across(
        &self,
        xyz: &[[f32; 3]],
        normals: &[[f32; 3]],
        mut give: impl FnMut(usize, [f32; 4]),
    ) {
        for j in 0..=self.rows {
            for i in 0..self.columns {
                let at = |j: usize| Vec3::from(xyz[self.start + j * self.columns + i]);
                let run = at((j + 1).min(self.rows)) - at(j.saturating_sub(1));
                let v = self.start + j * self.columns + i;
                let across = run.cross(Vec3::from(normals[v]));
                give(
                    v,
                    across
                        .try_normalize()
                        .unwrap_or(Vec3::X)
                        .extend(1.)
                        .to_array(),
                );
            }
        }
    }
}

/// How hair is done up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Way {
    Loose,
    /// The upper half in a small tail on top, and the rest loose.
    Half,
    /// In one tail, high at the back.
    Tail,
    /// In a tail on either side.
    Twin,
    /// Wound into a coil.
    Coil,
    /// Plaited, over one shoulder or both.
    Braid,
}

impl Way {
    /// How a cut is meant to be worn.
    pub fn of(p: Profile) -> Self {
        match p.style {
            _ if p.designed() => Design::new(p).way(),
            style => Self::cut(style as usize),
        }
    }

    fn cut(style: usize) -> Self {
        match style {
            4 => Self::Coil,
            5 | LOW => Self::Tail,
            8 => Self::Twin,
            BRAIDS | BRAID => Self::Braid,
            _ => Self::Loose,
        }
    }

    /// What else can be done with it: a tail or a coil of what hangs, and
    /// loose hair of what is tied. Cropped hair stays as it is, and nobody
    /// undoes a plait in passing.
    pub fn other(p: Profile) -> Option<Self> {
        let coil = (p.seed >> 23) & 7;
        match p.style {
            _ if p.designed() => match Self::of(p) {
                Self::Braid => None,
                Self::Loose if Design::new(p).cropped() => None,
                Self::Loose if coil < 2 => Some(Self::Coil),
                Self::Loose => Some(Self::Tail),
                _ => Some(Self::Loose),
            },
            0 | 7 | 9 | 12 | 15 | 16 => None,
            3 | 11 if coil < 3 => Some(Self::Coil),
            6 | 14 if coil < 2 => Some(Self::Coil),
            1 | 2 | 3 | 6 | 10 | 11 | 14 => Some(Self::Tail),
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

// The cuts that are more than a length and a parting, by their number.
const SPIKES: usize = 9;
const STRAIGHT: usize = 11;
const BRAIDS: usize = 12;
const LOW: usize = 13;
const WAVES: usize = 14;
const TOUSLED: usize = 15;
const BRAID: usize = 16;

/// How strongly hair is parted that is cut in none of the ways above.
const OWN: usize = profile::OWN as usize;

struct Comb {
    /// Hair that is not cut in one of the ways above.
    design: Option<Design>,
    part: f32,
    style: usize,
    way: Way,
    /// How much of what holds it together is there, 0 to 1.
    held: f32,
    forehead: f32,
    /// How far the hairline lies back, as an angle, and how wide it is there.
    receded: f32,
    broad: f32,
    seed: u64,
    color: Vec3,
    /// Hair cut down to the skin, which shows through it.
    stubble: Vec3,
    /// Locks of another colour, and what the ends are like: -1 to 1.
    streaks: f32,
    ends: f32,
    volume: f32,
    length: f32,
}

impl Comb {
    fn new(p: Profile, c: &Palette, way: Way, held: f32) -> Self {
        let design = p.designed().then(|| Design::new(p));
        // All that is made of measures is drawn in one way.
        let style = if p.designed() { OWN } else { p.style as usize };
        Self {
            design,
            style,
            way,
            held,
            seed: p.seed,
            part: design.map_or_else(
                || {
                    [
                        0.32, -0.16, 0.31, -0.35, 0.21, -0.27, 0.06, 0.46, 0.0, 0.0, 0.05, 0.44,
                        0.10, 0.16, -0.20, -0.1, 0.30,
                    ][style]
                },
                |d| 0.55 * d.part,
            ),
            streaks: p.value(profile::STREAKS),
            ends: p.value(profile::ENDS),
            volume: p.value(profile::VOLUME),
            length: p.value(profile::LENGTH),
            forehead: p.value(4) * 6.,
            receded: 0.13 * p.value(profile::HAIRLINE),
            broad: 0.055 * p.value(profile::FOREHEAD_WIDTH).max(0.),
            color: c.hair * 0.83 + tone(0x100904),
            stubble: {
                // Half seen through short hair, as the eye mixes them.
                let hair = c.hair * 0.83 + tone(0x100904);
                let mixed = hair.powf(0.5).lerp(c.skin.powf(0.5), 0.20);
                mixed * mixed
            },
        }
    }

    /// The colour of a lock `t` of the way down, `own` from 0 to 1 its own.
    fn dyed(&self, own: f32, t: f32) -> Vec3 {
        let turned = |color: Vec3, much: f32| {
            if much > 0. {
                // Bleached hair turns golden before it turns pale.
                let light = color * 1.25 + tone(0xa88a66) * 0.50;
                color.lerp(light.min(tone(0xe2cda4)).max(color), 0.85 * much)
            } else {
                color * (1. + 0.80 * much)
            }
        };
        let mut color = self.color;
        if self.streaks != 0. && own < 0.16 + 0.26 * self.streaks.abs() {
            color = turned(color, self.streaks * (0.55 + 0.45 * ramp(t * 4.)));
        }
        if self.ends != 0. {
            // Not all begin at the same height.
            color = turned(color, self.ends * ramp((t - 0.26 - 0.24 * own) / 0.55));
        }
        color
    }

    /// Whether it is worn as it was cut to be.
    fn own(&self) -> bool {
        self.way == self.usual()
    }

    fn usual(&self) -> Way {
        self.design.map_or(Way::cut(self.style), |d| d.way())
    }

    /// Whether a tail sits low in the neck.
    fn low(&self) -> bool {
        self.style == LOW || self.design.is_some_and(|d| d.tie == 3)
    }

    /// Whether the front falls open from the parting to both sides of the
    /// face, with no fringe over the forehead.
    fn open(&self) -> bool {
        self.design.map_or(
            matches!(self.style, 3 | 6 | 10 | BRAIDS | LOW | WAVES | BRAID),
            |d| d.open(),
        )
    }

    /// Whether it is short and stands up from the head.
    fn stands(&self) -> bool {
        matches!(self.style, SPIKES | TOUSLED)
    }

    fn steps(&self) -> usize {
        if self.stands() { TUFT } else { STEPS }
    }

    fn wavy(&self) -> bool {
        matches!(self.style, 6 | WAVES)
    }

    /// How much a tail waves, 1 for as much as the wavy cuts.
    fn wave(&self) -> f32 {
        self.design
            .map_or(f32::from(u8::from(self.wavy())), |d| 1.2 * d.wave)
    }

    /// The side a single plait hangs on, or both.
    fn plaits(&self) -> &'static [f32] {
        let one = self.style == BRAID || self.design.is_some_and(|d| d.tie == 7);
        match (self.way, one) {
            (Way::Braid, true) if self.noise(5) < 0.5 => &[-1.],
            (Way::Braid, true) => &[1.],
            (Way::Braid, _) => &[-1., 1.],
            _ => &[],
        }
    }

    /// How far the side hair hangs below the eyes, in mm. What was `cut` to
    /// be left out of a tail is short whether the rest is tied or not.
    fn reach(&self, cut: bool) -> f32 {
        if let Some(d) = self.design {
            return d.back;
        }
        let hangs = match self.style {
            4 | 5 | LOW if !cut && !self.own() => 323.,
            8 if !cut && !self.own() => 243.,
            style => [
                86., 134., 198., 323., 69., 118., 371., 55., 109., 60., 142., 392., 196., 168.,
                400., 60., 188.,
            ][style],
        };
        hangs * (1. + self.length * 0.32)
    }

    /// The angle a tail sits at, and how far down the back of the head.
    fn seat(&self, side: f32) -> [f32; 2] {
        match self.way {
            Way::Twin => [side * 2.01, 1.45],
            Way::Braid => [side * 2.02, 2.28],
            Way::Half => [side * PI, 0.74],
            _ if self.low() => [side * PI, 1.88],
            _ => [side * PI, 1.02],
        }
    }

    /// Where a tail is tied, and the way it leaves the head.
    fn knot(&self, side: f32) -> (Vec3, Vec3) {
        let [a, bend] = self.seat(side);
        let out = Vec3::new(a.sin(), 0., a.cos());
        let out = if self.way == Way::Half {
            // On top it stands off the head.
            (out * bend.sin() + Vec3::Y * bend.cos()).normalize()
        } else {
            out
        };
        (self.dome(a, bend, 12.), out)
    }

    /// The middle of a plait on one side, `t` of the way from where it begins
    /// behind the ear, over the shoulder and down the chest.
    fn plait(&self, side: f32, t: f32) -> Vec3 {
        const WAY: [[f32; 3]; 7] = [
            [66., -62., -36.],
            [79., -112., -20.],
            [89., -160., 6.],
            [91., -208., 42.],
            [88., -262., 84.],
            [85., -320., 120.],
            [83., -384., 138.],
        ];
        let x = (t * (1. + 0.20 * self.length)).max(0.) * 5.;
        let i = (x as usize).min(WAY.len() - 2);
        let f = x - i as f32;
        let at = |k: usize| Vec3::from(WAY[k.min(WAY.len() - 1)]);
        let (a, b) = (at(i), at(i + 1));
        let before = if i == 0 { a * 2. - b } else { at(i - 1) };
        let after = if i + 2 < WAY.len() {
            at(i + 2)
        } else {
            b * 2. - a
        };
        // A smooth curve through all of them.
        let p = b * 0.5 * f * (4. * f - 3. * f * f + 1.)
            + a * 0.5 * (2. - 5. * f * f + 3. * f * f * f)
            + before * 0.5 * (2. * f * f - f - f * f * f)
            + after * 0.5 * (f * f * f - f * f);
        Vec3::new(side * p.x, p.y, p.z)
    }

    /// Along a plait, outward from the body and across it.
    fn frame(&self, side: f32, t: f32) -> [Vec3; 3] {
        let along =
            (self.plait(side, t + 0.01) - self.plait(side, t - 0.01)).normalize_or(Vec3::NEG_Y);
        let away = Vec3::new(side * (0.95 - 0.60 * ramp(t * 1.4)), 0.12, 0.25 + 0.7 * t);
        let out = (away - along * away.dot(along)).normalize_or(Vec3::Z);
        [along, out, along.cross(out)]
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
        let sweep = if self.design.is_some() {
            // The locks themselves grow along the parting there.
            0.
        } else {
            self.part * 56. * h.max(0.).powi(4)
        };
        let z = if cs > 0. { 111. + self.forehead } else { 112. };
        Vec3::new(
            sweep + (85. + lift) * r * sn * (1. + self.broad * cs.max(0.)),
            22. + (114. + lift) * h,
            -5. + (z + lift) * r * cs,
        )
    }

    fn base(&self, m: &mut Paint) {
        // The hairline stops above the brows and curves behind the ears.
        // Keep the back short here. Independent locks form the silhouette.
        // Where hair is combed up into something the cap is what is seen.
        let short = self.design.is_some_and(|d| d.cropped());
        let up = !matches!(self.way, Way::Loose | Way::Half) || self.stands();
        let shade = self.color
            * if self.stands() {
                0.72
            } else if up {
                0.54 + 0.30 * self.held
            } else if self.design.is_some() {
                0.84
            } else if self.open() {
                // It is seen along the parting and over the forehead.
                0.92
            } else {
                0.60
            };
        grid(m, 112, 22, COMBED, |u, t| {
            let a = TAU * (u - 0.5);
            let length = ramp((a.abs() - 0.40) / 0.98);
            // It comes to a point where the hair is parted, all the more
            // where nothing falls over the forehead.
            let point = if self.open() {
                0.08 * ramp(1. - (a - self.part).abs() / 0.80)
            } else if self.stands() {
                0.10 * ramp(1. - a.abs() / 0.9)
            } else {
                0.17 * gauss((a - self.part) / 0.20, 0.)
            };
            // The nape stays free of what is tied.
            let nape = if short {
                0.42
            } else if up {
                0.62
            } else {
                0.74
            };
            // Short hair leaves the ears bare, with a little before them.
            let burns = if self.stands() || short {
                0.30 * gauss((a.abs() - 1.30) / 0.15, 0.)
            } else {
                0.
            };
            // A high forehead has its hairline further back.
            let edge = 1.24 - point - self.receded * ramp((1.35 - a.abs()) / 0.8)
                + burns
                + 0.49 * length
                + nape * ramp((a.abs() - 1.15) / 1.05)
                + 0.018 * (a * 7.).sin()
                + 0.008 * (a * 17.).cos();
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
            p.z -= hairline * (11.5 + 5.6 * self.volume + 0.35 * (61. * a).cos());
            if let Some(d) = self.design
                && d.shorn > 0.
            {
                // Shorn, it lies close, and the skin shows through it.
                let below = ramp((bend - d.line(a) + 0.04) / 0.13);
                let own = shade * (0.86 + 0.14 * (29. * a).cos());
                p = p.lerp(
                    self.dome(phase, bend, 1.9 - 6. * ramp((t - 0.85) / 0.15)),
                    below,
                );
                p.z -= hairline * 4. * below;
                return (p, own.lerp(self.stubble, below), u, t);
            }
            // Between the strands of a fringe it is seen from close by, and has
            // their colour there.
            let front = ramp((t - 0.45) / 0.30) * ramp((1.37 - a.abs()) / 0.70);
            (
                p,
                shade * (0.86 + 0.14 * (29. * a).cos() + 0.70 * front),
                u,
                t,
            )
        });
        if self.way == Way::Coil && self.held > 0. {
            // Tucked coil with offset winding around the occipital bone.
            // While it is being wound it is small and lies deeper.
            let size = self.held.cbrt() * if self.own() { 1. } else { 0.88 };
            grid(m, 84, 24, COMBED, |u, v| {
                let a = TAU * u + v * 2.6;
                let radius = 1. + 0.046 * (TAU * u * 12.).sin() + 0.023 * (TAU * u * 19.).cos();
                let (r, y) = (PI * (0.995 * v + 0.002)).sin_cos();
                let p = Vec3::new(59. * a.sin() * r, 53. * y, 49. * a.cos() * r) * radius * size
                    + Vec3::new(-6., 50., -116. + 30. * (1. - self.held));
                (p, self.color * (0.8 + 0.17 * (TAU * u * 12.).sin()), u, v)
            });
        }
        if matches!(self.way, Way::Tail | Way::Twin | Way::Half) && self.held > 0. {
            for side in [-1., 1.] {
                if self.way != Way::Twin && side < 0. {
                    continue;
                }
                let (root, forward) = self.knot(side);
                let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
                let over = right.cross(forward);
                grid(m, 36, 10, 0., |u, v| {
                    let direction = right * (TAU * u).sin() + over * (TAU * u).cos();
                    let size = if self.way == Way::Half { 0.62 } else { 1. };
                    let radius = (20. + self.volume * 2.3 + 2. * (PI * v).sin()) * size;
                    let p = root + forward * ((v * 17. - 3.) * size) + direction * radius;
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

/// Rows of a short tuft that stands up. It has no far way to bend.
const TUFT: usize = 10;

/// The alpha that tells the shader of hair that lies close, with no gaps in
/// it. A band round it has none.
const COMBED: f32 = 2.;
/// The alpha of a strip with a few loose hairs on it.
const STRAY: f32 = 1.25;

fn grid(
    m: &mut Paint,
    nx: usize,
    ny: usize,
    strands: f32,
    sample: impl Fn(f32, f32) -> (Vec3, Vec3, f32, f32),
) {
    let start = m.xyz.len();
    let width = nx + 1;
    for j in 0..=ny {
        for i in 0..=nx {
            let (p, color, u, v) = sample(i as f32 / nx as f32, j as f32 / ny as f32);
            m.xyz.push((Vec3::Y * 1.616 + p * 0.001).to_array());
            m.colors.push(color.extend(strands).to_array());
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
            let across = down.cross(n).try_normalize().unwrap_or(Vec3::X);
            m.across.push(across.extend(1.).to_array());
            if i == nx || j == ny {
                continue;
            }
            let a = (start + j * width + i) as u32;
            let b = a + width as u32;
            m.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Lock {
    start: f32,
    end: f32,
    tip: f32,
    lift: f32,
    width: f32,
    turn: f32,
    phase: f32,
    fringe: bool,
    /// How far a lock of a tuft is turned about its length: the sides of it.
    roll: f32,
    /// A few single hairs beside each other, with nothing between them.
    stray: bool,
    /// Its own way over the head, if it is not one of a cut.
    path: Option<Path>,
}

impl Lock {
    // Gather along the scalp, pin a tie at the second guide node,
    // then fan out into a free hanging tail with a curved centreline.
    fn tied(self, comb: &Comb, t: f32) -> (Vec3, Vec3) {
        let twin = comb.way == Way::Twin;
        let plaited = comb.way == Way::Braid;
        let side = self.end.signum();
        let [mut a, bend] = comb.seat(side);
        let mut hangs = side;
        if let [only] = comb.plaits()
            && *only != side
        {
            // Round the back of the head to the one plait there is.
            a = side * (TAU - a.abs());
            hangs = *only;
        }
        let k = (t / 0.4).min(1.);
        let pull = ramp(k);
        let angle = blend(self.start, a, pull);
        // What is tied low goes down over the head, and what is tied high
        // comes up to it again.
        let dips = 0.75 * ramp((1.95 - bend) / 0.6) + 0.10;
        let arc = k * bend + (PI * k).sin() * (dips - 0.26 * dips * (self.end.abs() - 1.));
        let n = Vec3::new(angle.sin() * arc.sin(), arc.cos(), angle.cos() * arc.sin());
        let (root, n) = if self.path.is_some() {
            self.combed(comb, [a, bend], k)
        } else {
            let lift = blend(self.lift, 12., pull) * ramp(k * 3.);
            (comb.dome(angle, arc, lift), n)
        };
        let d = ((t - 0.4) / 0.6).max(0.);
        let phase = self.phase + 0.7 * d;
        let radius = (7. + 22. * (PI * d).sin() + 11. * d)
            * (0.68 + 0.32 * (self.phase * 3.).cos())
            * (1. + comb.volume * 0.23)
            * if comb.way == Way::Half { 0.62 } else { 1. };
        let twist = Vec3::new(phase.sin(), 0., phase.cos());
        if plaited {
            // Inside the plait, and out again under its ribbon.
            let [_, out, across] = comb.frame(hangs, d);
            let twist = across * phase.sin() + out * phase.cos();
            let end = ramp((d - TIED) / (1. - TIED));
            let radius = 5. + 7. * end * (1. - 0.6 * end);
            let to = comb.plait(hangs, d) + twist * radius;
            let from = comb.plait(hangs, 0.) - comb.dome(a, bend, 12.);
            let p = if d > 0. {
                to
            } else {
                root + (from + twist * 5.) * pull
            };
            return (p, n.lerp(twist, ramp(d * 6.)).normalize_or_zero());
        }
        // What is tied is as long as it was when it hung.
        let length = if comb.way == Way::Half {
            0.72 * comb.reach(false) + 40.
        } else if comb.own() && comb.design.is_none() {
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
        let delta = if comb.wave() > 0. {
            let s = length * d * 0.031 + 0.5 * self.phase.sin();
            delta + Vec3::new(s.sin(), 0., 0.6 * s.cos()) * 13. * comb.wave() * ramp(d * 2.)
        } else {
            delta
        };
        (
            root + twist * radius * pull + delta,
            n.lerp(twist, ramp(d * 4.)).normalize_or_zero(),
        )
    }

    /// How far down the lock lies over the head before it hangs, and how far
    /// it hangs.
    fn crown(self) -> (f32, f32) {
        let arc = ((self.tip - 22.) / (114. + self.lift)).clamp(0., 1.).acos();
        (arc, (22. - self.tip).max(0.))
    }

    /// The share of a lock that lies over the head when it is loose, and the
    /// share of its rows that go there. What hangs bends little, and the
    /// outline of the head needs the rows. However it is worn they stay where
    /// they are along it.
    fn shares(self, comb: &Comb) -> [f32; 2] {
        if comb.stands() {
            return [0.25, 0.25];
        }
        if let Some(path) = self.path {
            let over = if comb.usual().tied() && self.gathers(comb.usual()) {
                0.4
            } else {
                path.over / path.long()
            };
            // A good half of the rows for what hangs, if anything does.
            return [over, over.max((1.5_f32 * over).min(0.44))];
        }
        let (arc, hang) = self.crown();
        // What is cut to be tied hangs lower when it is let down, and goes
        // over the head for the first two fifths when it is not.
        let over = if !self.fringe && Way::cut(comb.style).tied() {
            0.4
        } else {
            arc / (arc + hang / 118.)
        };
        let most = if comb.wavy() { 0.40 } else { 0.47 };
        [over, over.max((1.8 * over).min(most))]
    }

    /// A tuft of short hair. It grows at `start` round the head and `turn`
    /// down from its top, lies over the head for `tip` millimetres and lifts
    /// off it towards its end, by `lift`.
    fn standing(self, comb: &Comb, t: f32) -> (Vec3, Vec3) {
        // Below here it hangs, but for the nape, where it follows the head.
        const LEVEL: f32 = 1.5;
        let at = |t: f32| {
            let bend = self.turn + self.tip / 118. * t;
            let a = blend(self.start, self.end, ramp(t * 1.15))
                + 0.030 * (4. * t + self.phase).sin() * t;
            let lift = 1.5 + 9. * t + self.lift * t.powf(1.35);
            let mut p = comb.dome(a, bend.min(LEVEL), lift);
            p.y -= 118. * (bend - LEVEL).max(0.);
            p.lerp(comb.dome(a, bend, lift), ramp((a.abs() - 1.5) / 0.35))
        };
        let bend = self.turn + self.tip / 118. * t;
        let (r, h) = bend.min(LEVEL + 0.3).sin_cos();
        let out = Vec3::new(self.end.sin() * r, h, self.end.cos() * r);
        let ahead = at(t + 0.02) - at(t - 0.02);
        let normal = (out - ahead * out.dot(ahead) / ahead.length_squared()).normalize_or(out);
        let normal = Quat::from_axis_angle(ahead.normalize_or(Vec3::Y), self.roll) * normal;
        (at(t), normal)
    }

    /// Whether a lock of a design goes with the others when they are tied
    /// in this `way`.
    fn gathers(self, way: Way) -> bool {
        match way {
            Way::Loose => false,
            Way::Half => self.path.is_some_and(|path| path.high) && !self.stray,
            _ => !self.fringe,
        }
    }

    fn point(self, comb: &Comb, t: f32) -> (Vec3, Vec3) {
        if comb.stands() {
            return self.standing(comb, t);
        }
        if let (Some(path), Some(own)) = (&self.path, &comb.design) {
            return if !self.gathers(comb.way) {
                self.flows(path, comb, own, t)
            } else if comb.way == Way::Coil {
                // Combed back, and in under the coil.
                self.combed(comb, [self.end.signum() * PI, 1.33], ramp(t * 1.1))
            } else {
                self.tied(comb, t)
            };
        }
        // Of a cut that is meant to be tied the front stays short and out of
        // it. Of long hair all goes in but the fringe.
        let outer = |from: f32| !self.fringe && (!comb.own() || self.end.abs() > from);
        if (matches!(comb.way, Way::Tail | Way::Twin) && outer(1.11))
            || (comb.way == Way::Braid && outer(PLAITED))
        {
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
        let (arc, hang) = self.crown();
        let bend = (arc + hang / 118.) * t;
        let drop = (bend - arc).max(0.) * 118.;
        // A short bang has no room for the full curl of a long lock.
        let drape = drop / hang.max(83.);
        let flow = if self.fringe {
            ramp((t - 0.12) / 0.88)
        } else {
            ramp(t * 1.6)
        };
        let open = self.fringe && comb.open();
        // An open front keeps to its side of the parting as far as the
        // hairline and leaves the forehead from there on.
        let flow = if open {
            ramp((bend - 0.88) / 0.78)
        } else {
            flow
        };
        let a = blend(self.start, self.end, flow)
            + self.turn * (PI * t).sin()
            + (if self.fringe { 0.010 } else { 0.018 }) * (t * TAU + self.phase).sin();
        let mut lift = blend(
            1.,
            self.lift + (t * 8. + self.phase).cos(),
            ramp(bend * 1.02),
        );
        let mut angle = a;
        if hang > 0. {
            // Layered ends turn inwards, with a different kick on each tip.
            let tuck = if open {
                5.
            } else if self.fringe {
                1.8
            } else if comb.style == 1 {
                // A bob is cut to turn in all round.
                17.
            } else {
                9.
            };
            lift += 4. * (PI * drape).sin() - tuck * ramp((drape - 0.55) / 0.45)
                + self.phase.sin() * 4.5 * drape * drape * drape;
            angle += (if self.fringe { 0.020 } else { 0.045 })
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
        if open {
            // Past the cheek, and in again under it.
            p.x += a.signum() * 5. * (PI * (drop / 150.).min(1.)).sin();
            // It swings back from the face on its way down.
            p.z -= 9. * ramp(drop / 90.) * (0.6 + 0.4 * (drop * 0.021 + self.phase).sin());
        }
        if (open || !self.fringe) && self.end.abs() <= 1.23 && falls {
            let chest = ramp((drop - 74.) / 173.);
            let wave = (drop * 0.033 + self.phase).sin();
            p.x += a.signum() * (4.7 * wave + 6.5) * chest;
            // Straight down, until it meets the chest and lies on that.
            let level = p.z.min(50.) + 4. * wave;
            let lies = breast(p.y) + 9. + 0.5 * (self.lift + 3. * wave);
            p.z = blend(p.z, 0.5 * (level + lies + (level - lies).hypot(12.)), chest);
        }
        if comb.wavy() && (open || !self.fringe) {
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
        } else if self.path.is_some() || self.width < 7. || self.roll != 0. {
            2
        } else {
            4
        }
    }

    fn draw(self, m: &mut Paint, comb: &Comb, id: u64, fine: bool) {
        let random = |k| comb.noise(id * 37 + k);
        let nx = self.segments(fine);
        let start = m.xyz.len();
        let own = random(5);
        // Combed hair is of one colour; only tufts are told apart by theirs.
        let shade = if comb.stands() {
            0.93 + 0.10 * random(1)
        } else {
            0.955 + 0.08 * random(1)
        } * self.path.map_or(1., |path| path.shade);
        // What lies under other locks gets less light.
        let shade = if self.path.is_some() && !fine {
            shade * (0.80 + 0.22 * ramp((self.lift - 5.) / 7.))
        } else {
            shade
        };
        // Stay within one of four strand masks. A single fine hair uses
        // only the uninterrupted centre of a tile.
        // How many strands lie side by side, for the shader; one is a hair
        // by itself.
        let strands = if fine {
            0.
        } else if self.stray {
            STRAY
        } else if self.path.is_some() {
            (self.width / 9.).clamp(0.12, 1.)
        } else {
            (self.width / 16.).clamp(0.12, 1.)
        };
        let u_width = if fine { 0.012 } else { 0.246 };
        let tile = (random(2) * 4.).floor();
        let u0 = (tile + 0.5) * 0.25 - u_width * 0.5;
        // Sample the guide once and differentiate neighbouring samples.
        // All strands in this lock now use the same smooth moving frame.
        let [over, rows_over] = self.shares(comb);
        let steps = comb.steps();
        // Past the last row of a tuft all stays at its tip.
        let places: [f32; STEPS + 1] =
            std::array::from_fn(|j| stretch((j as f32 / steps as f32).min(1.), rows_over, over));
        let spine: [_; STEPS + 1] = places.map(|t| self.point(comb, t));
        let rows: [_; STEPS + 1] = std::array::from_fn(|j| {
            let t = places[j];
            let (point, normal) = spine[j];
            let next = spine[(j + 1).min(steps)].0;
            let prev = spine[j.saturating_sub(1)].0;
            let side = normal.cross(next - prev).try_normalize().unwrap_or(Vec3::X);
            let twist = if comb.stands() {
                0.055 + 0.24 * t
            } else {
                0.030 + 0.105 * t
            };
            let (s, c) = (twist * (self.phase + 4.9 * t).sin()).sin_cos();
            let taper = if fine {
                (1. - t * t).sqrt()
            } else {
                // The texture ends each fibre independently. Leave room
                // across the tip so the strands never meet at one point.
                let to = match self.fringe {
                    _ if comb.stands() => 0.93,
                    true => 0.62,
                    false => 0.72,
                };
                1. - to * t * t * t
            };
            let width = self.width * (0.012 + 0.988 * ramp(t * 5.4)) * (0.008 + 0.992 * taper);
            let width = if comb.stands() {
                // Broad where it grows.
                self.width * (0.62 + 0.38 * ramp(t * 5.)) * (1. - 0.97 * t.powf(1.25))
            } else if let Some(path) = &self.path {
                // They lie over one another where they grow, and run out
                // into points.
                let ends = 1. - ramp((t - 0.52) / 0.52).powf(1.6);
                let root = if path.among && !self.gathers(comb.way) {
                    0.05 + 0.95 * ramp(t * 3.4)
                } else if self.gathers(comb.way) {
                    0.30 + 0.70 * ramp(t * 5.)
                } else {
                    0.94 + 0.06 * ramp(t * 4.5)
                };
                let broad = if self.gathers(comb.way) { 1.3 } else { 1. };
                self.width * broad * root * (0.20 + 0.80 * ends)
            } else {
                width
            };
            (point, side * c + normal * s, normal * c - side * s, width)
        });
        // What is a strand and what is not stays the same however it is worn.
        let edge = self.path.is_some_and(|path| path.hairline);
        let combed = edge && !self.gathers(comb.way);
        grid(m, nx, steps, strands, |u, t| {
            let j = (t * steps as f32).round() as usize;
            let (t, (point, across, outer, width)) = (places[j], rows[j]);
            let s = u * 2. - 1.;
            let ridge = if fine {
                0.
            } else {
                width * if self.path.is_some() { 0.34 } else { 0.18 } * (1. - s * s)
            };
            // Flat where the skin cuts it off.
            let ridge = if combed { ridge * ramp(t * 5.) } else { ridge };
            let tip = ramp((t - 0.71) / 0.29);
            let stray = if fine {
                (PI * t).sin() * 0.7 + (t * 7. + self.phase).sin() * 0.4 * t
            } else {
                0.
            };
            let p = point + across * (width * s + stray) + outer * (ridge + stray * 0.6);
            // The shader lets the light glance off the strands. Here is only
            // their colour: dark at the root, bleached a little at the tip.
            // Short tufts lie over each other's roots like tiles if those are
            // as dark as the roots of long hair.
            let root = if comb.stands() { 0.86 } else { 0.74 };
            let depth = (root + (1.02 - root) * ramp(t * 3.6)) * (1. + 0.12 * tip);
            let pigment = comb.dyed(own, t) * shade * depth * (1. - 0.08 * s * s);
            (
                p,
                pigment,
                u0 + u * u_width,
                if fine {
                    t * 0.65
                } else if edge {
                    // The strands begin where they come out of the skin.
                    ((t - 0.030) / 0.970).max(0.)
                } else {
                    t
                },
            )
        });
        // Locks that lie beside each other shine as one: each takes the light
        // more as the head under it does than by its own roundness.
        let calm = if fine {
            0.
        } else if comb.stands() {
            0.55
        } else {
            0.66
        };
        // A round lock turns so far at its edges that only its back tells
        // which way it faces.
        let backs: [f32; STEPS + 1] = std::array::from_fn(|j| {
            let back = start + j.min(steps) * (nx + 1) + nx / 2;
            Vec3::from(m.normals[back]).dot(rows[j].2).signum()
        });
        for (k, n) in m.normals[start..].iter_mut().enumerate() {
            let (j, i) = (k / (nx + 1), k % (nx + 1));
            let (_, across, outer, _) = rows[j];
            let s = 2. * i as f32 / nx as f32 - 1.;
            let own = Vec3::from(*n);
            // Seen from the middle of the head, or beside its axis below.
            let mid = Vec3::new(0., rows[j].0.y.min(24.), -5.);
            let round = (rows[j].0 - mid).normalize_or(outer);
            let even = outer.lerp(round, 0.6) + across * (0.16 * s);
            let to = own.lerp(even * backs[j], calm);
            *n = to.normalize_or(own).to_array();
        }
        let free = if comb.stands() {
            0.55
        } else if self.fringe {
            0.48
        } else {
            match comb.way {
                Way::Tail | Way::Twin | Way::Braid => 0.60,
                Way::Coil if self.stray => 0.5,
                Way::Coil => 0.,
                Way::Half | Way::Loose => 0.68,
            }
        };
        m.guides.push(Strip {
            start,
            columns: nx + 1,
            rows: steps,
            span: [0., 1.],
            like: None,
            // It is free from the same place on, whichever row that is.
            free: 1. - stretch(1. - free, over, rows_over),
            phase: self.phase,
            angle: self.end,
            fine,
        });
    }
}

/// How far ahead the chest comes at a height below the eyes, beside its
/// middle. All in millimetres.
fn breast(y: f32) -> f32 {
    24. + 104. * ramp((-170. - y) / 230.) + 6. * ramp((-330. - y) / 80.)
}

/// Carries `t` over from a scale on which something is at `from` to one on
/// which it is at `to`.
fn stretch(t: f32, from: f32, to: f32) -> f32 {
    if t < from {
        t * to / from
    } else if from < 1. {
        (to + (t - from) * (1. - to) / (1. - from)).min(1.)
    } else {
        t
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
    let open = comb.open();
    // Plan the strip widths before tessellating. Hair sliders rebuild
    // this buffer while dragging, so avoid growing its five arrays in steps.
    let mut plan = match comb.design {
        Some(own) => own.plan(&comb),
        None => Vec::with_capacity(304),
    };
    let dress = |plan: &mut Vec<(Lock, bool)>, lock: Lock| {
        plan.push((lock, false));
        let key = plan.len() as u64 * 313;
        // A narrower lock and a fine one follow it, so that no edge of it is
        // seen whole.
        for i in 0..2 {
            let r = |k| comb.noise(key + i * 23 + k);
            let fine = i > 0;
            let parting = (r(0) - 0.5) * lock.width / 78.;
            let child = Lock {
                start: lock.start + parting * 0.49,
                end: lock.end + parting,
                tip: lock.tip + (r(1) - 0.5) * if lock.fringe { 12. } else { 18. },
                lift: lock.lift + if fine { 0.6 + r(2) * 1.2 } else { 1.2 },
                width: if fine {
                    0.12 + 0.11 * r(3)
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
    if comb.stands() {
        // Tufts from the crown to the hairline, over each other like tiles.
        // Three locks lean together into the point of each like the sides of
        // a wedge, so that it is as full from every side.
        let spiky = style == SPIKES;
        let (crown, count): (u64, u64) = if spiky { (20, 68) } else { (12, 72) };
        let border = comb.part * 0.5;
        let whorl = TAU * comb.noise(6);
        for i in 0..count {
            let r = |j| comb.noise(60000 + i * 41 + j);
            let up = i < crown;
            let u = if up {
                ((i as f32 + 0.5) / crown as f32).sqrt()
            } else {
                ((i - crown) as f32 + 0.5 + 0.6 * (r(0) - 0.5)) / (count - crown) as f32
            };
            let mut a = (whorl + i as f32 * 2.399_963 + 0.3 * (r(1) - 0.5)) % TAU;
            if a > PI {
                a -= TAU;
            }
            let round = a.abs();
            let temple = gauss((round - 0.95) / 0.30, 0.);
            let back = ramp((round - 1.3) / 1.);
            let ahead = ramp((1.15 - round) / 0.5);
            // How far down the ends come, and from where they still can.
            let hem = if spiky {
                1.50 + 0.46 * temple + 0.24 * ramp((round - 0.9) / 0.5) + 0.64 * back
            } else {
                1.45 + 0.26 * temple + 0.18 * ramp((round - 0.9) / 0.5) + 0.64 * back
            };
            let bend = if up {
                0.17 + (0.60 + 0.46 * back) * u
            } else {
                0.22 + (hem - 0.70 + 0.24 * back) * u.powf(0.62)
            };
            let long = if up {
                if spiky { 40. + 34. * u } else { 58. }
            } else {
                ((hem - bend) * 118.).min(if spiky { 104. } else { 76. })
            } * (0.86 + 0.26 * r(2));
            let rise = match (up, spiky) {
                (true, true) => (36. + 46. * r(4)) * (1. - 0.45 * ahead * u),
                (true, false) => 5. + 15. * r(4),
                (false, true) => (10. + 22. * r(4)) * (1. - 0.60 * ahead),
                (false, false) => (5. + 12. * r(4)) * (1. - 0.50 * ahead),
            };
            // The nape lies close.
            let rise = rise * (1. - 0.75 * ramp((bend + long / 118. - 1.8) / 0.5));
            let size = 1. + 0.22 * comb.length;
            // The front falls to both sides of where it is parted.
            let falls = if up { 0. } else { ahead };
            let aside = if a < border { -1. } else { 1. };
            // Up there it is swept back.
            let swept = up as u8 as f32 * 0.42 * a.signum() * round.sin();
            let end = a
                + swept
                + aside * 0.24 * falls * ramp((0.9 - round) / 0.5)
                + (0.50 - 0.26 * falls) * (r(5) - 0.5);
            let wide =
                if spiky { 10.5 } else { 8.5 } + 4. * r(6) + if up { 4. } else { 3. * falls };
            for side in [0., -1., 1.] {
                let r = |j| comb.noise(70000 + i * 41 + (side * 11. + 11.) as u64 + j);
                let beside = side * wide / 118. / bend.sin().max(0.28);
                let part = side != 0.;
                let lock = Lock {
                    start: a + beside * (0.8 + 0.4 * r(1)),
                    end: end + beside * if up { 0.12 } else { 0.25 + 0.55 * r(2) },
                    tip: long * size * if part { 0.80 + 0.18 * r(3) } else { 1. },
                    lift: rise * size * if part { 0.60 + 0.35 * r(4) } else { 1. },
                    width: wide * if part { 0.80 } else { 1. },
                    turn: bend + if part { 0.10 * r(0) } else { 0. },
                    phase: TAU * r(6),
                    fringe: false,
                    roll: side * if up { 0.42 } else { 0.18 },
                    ..default()
                };
                if part {
                    plan.push((lock, false));
                } else {
                    dress(&mut plan, lock);
                }
            }
        }
    }
    let mut group = |lock: Lock| dress(&mut plan, lock);
    let sides: &[f32] = if comb.stands() || comb.design.is_some() {
        &[]
    } else {
        &[-1., 1.]
    };
    for &side in sides {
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
                5 | 8 | LOW => end <= 1.11,
                BRAIDS | BRAID => end <= PLAITED,
                _ => false,
            };
            let drop = comb.reach(cut) * (1. - 0.06 * r(2)) + (r(1) - 0.5) * 11.;
            let down = !cut && !comb.own() && Way::cut(style).tied();
            let layer = if (matches!(style, 3 | WAVES) || down) && i % 3 == 0 {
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
                lift: 7.5 + 4. * r(5) - 4. * tuck - 5. * cropped,
                width: 12.6 + 3.8 * r(6),
                turn: side * (0.10 * (r(7) - 0.5) - 0.09),
                phase: TAU * r(8),
                fringe: false,
                roll: 0.,
                ..default()
            });
        }
        let border = comb.part * 0.98;
        let count = if side * comb.part > 0. { 9 } else { 15 };
        for i in 0..count {
            let k = 30000 + (side > 0.) as u64 * 900 + i * 15;
            let r = |j| comb.noise(k + j);
            let f = (i as f32 + 0.15 + 0.35 * r(1)) / count as f32;
            let angle = blend(border, side * 1.13, f);
            let temple = ramp((angle.abs() - 0.64) / 0.39);
            let falling = ramp((f - 0.12) / 0.64);
            let swept = if style == STRAIGHT {
                0.30
            } else if matches!(style, 0 | 4 | 5 | 7) {
                0.22
            } else {
                0.087
            };
            let brow = 28. - falling * 12. + (r(2) - 0.5) * 4. - 8. * gauss(angle / 0.185, 0.);
            // The shorter side falls straight, so that no gap opens at the part.
            let swept = if side * comb.part > 0. {
                0.35 * swept
            } else {
                swept
            };
            let tip = blend(
                brow.max(9. - 12. * gauss(angle / 0.15, 0.)),
                -77. - 27. * r(3),
                temple,
            );
            let tip = match style {
                7 => tip * 0.49 + 25.,
                6 => tip + 21. * (1. - temple),
                _ => tip,
            };
            if open {
                // From the parting along the edge of the face, the nearest
                // to it the longest.
                let long = match style {
                    10 => 104.,
                    LOW => 122.,
                    BRAIDS | BRAID => 176.,
                    _ => 208.,
                } * (1. + 0.20 * comb.length);
                // Those nearest to the face are cut shorter, so that no hard
                // edge hangs beside it.
                let long = long * (1. - 0.36 * ramp((0.30 - f) / 0.22));
                group(Lock {
                    start: border + side * (0.035 + 0.62 * f),
                    end: side * (0.80 + 0.40 * f + 0.05 * r(0)),
                    tip: -long * (1. - 0.30 * (1. - f) * r(3)) - 14. * r(2),
                    lift: 3.6 + 1.2 * r(4) + 5. * f,
                    width: 8.4 + 5.4 * r(5),
                    turn: side * 0.03 * (r(6) - 0.5),
                    phase: TAU * r(7),
                    fringe: true,
                    roll: 0.,
                    ..default()
                });
                continue;
            }
            group(Lock {
                start: angle * 0.86 + border * 0.12 - side * (swept + 0.06 * r(0)) * ramp(3. * f),
                end: angle + side * (0.025 + swept * (1. - f)) * ramp(f * 4.5),
                tip,
                lift: 5.5 + 1.8 * r(4) + 2.4 * (1. - f),
                width: 8.6 + 3.6 * r(5),
                turn: -side * (0.16 + 0.06 * r(6)) * ramp(3. * f),
                phase: TAU * r(7),
                fringe: true,
                roll: 0.,
                ..default()
            });
        }
        // Bridge the part into the sides with shallow overlapping arcs.
        for i in 0..4 {
            let k = 27000 + (side > 0.) as u64 * 100 + 13 * i;
            let r = |j| comb.noise(k + j);
            group(Lock {
                start: side * (0.39 + 0.13 * i as f32),
                end: side * (0.93 + 0.086 * i as f32),
                tip: if open {
                    -92. - 70. * r(0)
                } else if style == 7 {
                    -12. - 18. * r(0)
                } else {
                    -32. - 61. * r(0)
                },
                lift: 8. + r(1) * 1.6,
                width: 11. + 2. * r(2),
                turn: side * (0.06 * r(3) - 0.09),
                phase: TAU * r(4),
                fringe: true,
                roll: 0.,
                ..default()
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
                    * if temple || open {
                        0.86 + 0.12 * r(1)
                    } else {
                        0.095 + 0.18 * r(1)
                    },
                tip: if open {
                    -58. - 80. * r(2)
                } else if style == 7 {
                    8. + 29. * r(2)
                } else if temple {
                    -43. - 51. * r(2)
                } else {
                    11. + 15. * r(2)
                },
                lift: 9. + 1.5 * r(3),
                width: 1.4 + 1.2 * r(4),
                turn: -side * (0.065 + r(5) * 0.057),
                phase: TAU * r(6),
                fringe: true,
                roll: 0.,
                ..default()
            });
        }
    }
    let segments: usize = plan.iter().map(|(lock, fine)| lock.segments(*fine)).sum();
    let vertices = (segments + plan.len()) * (comb.steps() + 1);
    m.xyz.reserve_exact(vertices);
    m.normals.reserve_exact(vertices);
    m.colors.reserve_exact(vertices);
    m.uv.reserve_exact(vertices);
    m.across.reserve_exact(vertices);
    m.indices.reserve_exact(segments * comb.steps() * 6);
    m.guides.reserve_exact(plan.len());
    for (index, (lock, fine)) in plan.into_iter().enumerate() {
        lock.draw(m, &comb, index as u64 + 1, fine);
    }
    for &side in comb.plaits() {
        comb.braid(m, side);
    }
}

/// Further round than this the hair goes into the plaits.
const PLAITED: f32 = 1.30;
/// How far down a plait its ribbon is.
const TIED: f32 = 0.86;

impl Comb {
    /// Three strands over and under one another, held by a ribbon with a bow.
    /// All of it hangs from one guide.
    fn braid(&self, m: &mut Paint, side: f32) {
        const ROWS: usize = 56;
        const ROUND: usize = 6;
        const COLUMNS: usize = 3 * (ROUND + 1);
        let turns = 4.6 * (1. + 0.20 * self.length);
        let size = 1. + 0.14 * self.volume;
        // Full from where it begins, and slimmer towards the ribbon.
        let full = |t: f32| size * (0.86 + 0.14 * ramp(t * 5.)) * (1. - 0.30 * t);
        let middle = |strand: f32, t: f32| {
            let [_, out, across] = self.frame(side, t * TIED);
            let a = TAU * (turns * t + strand / 3.);
            let w = full(t);
            // Drawn together where it is tied.
            let w = w * (1. - 0.45 * ramp((t - 0.93) / 0.07));
            self.plait(side, t * TIED)
                + across * (11.0 * w * a.sin())
                + out * (5.6 * w * (2. * a).sin())
        };
        let start = m.xyz.len();
        let first = m.guides.len();
        let lead = Strip {
            start,
            columns: COLUMNS,
            rows: ROWS,
            span: [0., TIED],
            like: None,
            free: 0.62,
            phase: self.noise(9) * TAU,
            // Beside the neck, where no hand looks for a strand.
            angle: side * 2.02,
            fine: false,
        };
        for j in 0..=ROWS {
            let t = j as f32 / ROWS as f32;
            let [_, out, _] = self.frame(side, t * TIED);
            for strand in 0..3 {
                let s = strand as f32;
                let at = middle(s, t);
                let run = (middle(s, t + 0.008) - middle(s, t - 0.008)).normalize_or(Vec3::NEG_Y);
                let flat = run.cross(out).normalize_or(Vec3::X);
                let up = flat.cross(run);
                let w = full(t) * (1. - 0.40 * ramp((t - 0.93) / 0.07));
                // Where a strand goes under another the light is lost.
                let under = 0.5 + 0.5 * (2. * TAU * (turns * t + s / 3.)).sin();
                for i in 0..=ROUND {
                    let u = i as f32 / ROUND as f32;
                    let (sn, cs) = (TAU * u).sin_cos();
                    let p = at + flat * (9.0 * w * sn) + up * (6.6 * w * cs);
                    let n = (flat * (sn / 9.0) + up * (cs / 6.6)).normalize();
                    let edge = 0.62 + 0.38 * n.dot(out).max(0.);
                    let shade = edge * (0.66 + 0.38 * under);
                    m.xyz.push((Vec3::Y * 1.616 + p * 0.001).to_array());
                    m.normals.push(n.to_array());
                    m.across.push(flat.extend(1.).to_array());
                    m.colors
                        .push((self.dyed(0.5, t) * shade * 1.04).extend(COMBED).to_array());
                    // A quarter of a tile: strands as thick as elsewhere.
                    m.uv.push(Surface::Hair.uv(0.02 + 0.06 * (s + u * 0.98), t));
                    if j < ROWS && i < ROUND {
                        let a = (start + j * COLUMNS + strand * (ROUND + 1) + i) as u32;
                        let b = a + COLUMNS as u32;
                        m.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
                    }
                }
            }
        }
        m.guides.push(lead);
        self.ribbon(m, side, first, full(1.));
    }

    /// The ribbon round the end of a plait: a band, two loops and two ends.
    fn ribbon(&self, m: &mut Paint, side: f32, like: usize, size: f32) {
        let dye = tone([0xd9798f, 0xe6d6c4, 0x8e2f45, 0x40507e][(self.noise(3) * 4.) as usize]);
        let tie = self.plait(side, TIED);
        let [along, out, across] = self.frame(side, TIED);
        let carried = |start: usize, columns: usize, rows: usize, span: [f32; 2]| Strip {
            start,
            columns,
            rows,
            span,
            like: Some(like),
            free: 0.62,
            phase: 0.,
            angle: side * 2.02,
            fine: false,
        };
        let start = m.xyz.len();
        grid(m, 14, 3, 0., |u, v| {
            let (sn, cs) = (TAU * u).sin_cos();
            let r = 1. + 0.05 * (TAU * u * 5.).sin();
            let p = tie
                + along * ((v - 0.5) * 11.)
                + (across * (11.0 * sn) + out * (8.6 * cs)) * size * r;
            (p, dye * (0.80 + 0.20 * cs), u, v)
        });
        m.guides
            .push(carried(start, 15, 3, [TIED - 0.012, TIED + 0.012]));
        let front = tie + out * (9.6 * size);
        for way in [-1., 1.] {
            // A loop goes out, turns over and comes back to the knot.
            let start = m.xyz.len();
            grid(m, 2, 10, 0., |u, v| {
                let far = (PI * v).sin().max(0.);
                let over = (TAU * v).sin();
                let w = (u - 0.5) * (5. + 11. * far);
                let p = front
                    + across * (way * 27. * far.powf(0.85))
                    + out * (3.5 * over + 4. * far)
                    + along * (w + 4. * far - 3.5 * over);
                (p, dye * (0.74 + 0.30 * far - 0.16 * over), u, v)
            });
            m.guides.push(carried(start, 3, 10, [TIED, TIED]));
            let start = m.xyz.len();
            grid(m, 2, 6, 0., |u, v| {
                let w = (u - 0.5) * (6. + 7. * v);
                let p = front
                    + along * (46. * v)
                    + across * (way * (3. + 15. * v) + w)
                    + out * (2.5 * (v * 5. + way).sin());
                (p, dye * (0.80 + 0.14 * (v * 7.).cos()), u, v)
            });
            m.guides.push(carried(start, 3, 6, [TIED, TIED]));
        }
    }
}
