//! What the interface is written on, worked out pixel by pixel: a slab of
//! slate with chalk on it, a scroll of papyrus, or a book on a wooden board.
use bevy::math::{Vec2, Vec3};
use chronicles_mind::era::Age;

/// The pieces the interface is put together from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Piece {
    /// A sheet of its own size. An open one has a fold in it, so many
    /// hundredths of the way across.
    Sheet {
        fold: u8,
    },
    /// A plain one of its own size.
    Board,
    /// A small one that is stretched between its corners.
    Note,
    Button,
    Slot,
    /// Wear that goes over the writing.
    Grain,
    Sign(Sign),
}

/// Drawn with the same chalk or pen as the writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sign {
    Water,
    Sleep,
    Mouse,
    Hand,
    Bag,
    Gear,
    World,
    Eye,
    Hammer,
    Cross,
    Arrow,
    Grid,
    Sun,
    Moon,
    Cloud,
    Rain,
    Snow,
    Sound,
    Mute,
    Talk,
    Cave,
    /// The other button of the mouse.
    RightMouse,
    Sword,
    Stab,
    Shield,
    Heart,
    /// Somebody shouts at somebody.
    Threat,
    /// Somebody who runs.
    Run,
    Horse,
    Wheel,
    /// Two who stand shoulder to shoulder.
    Promise,
    Flower,
    Ring,
    /// Two of them, one through the other.
    Rings,
    Man,
    Woman,
    Crown,
    /// Somebody who bows.
    Bow,
    /// What keeps a door shut, and what one sits behind.
    Lock,
    Bars,
    /// A cloth on a pole, that others gather round.
    Banner,
}

impl Sign {
    #[cfg(test)]
    pub const ALL: [Self; 41] = [
        Self::Lock,
        Self::Bars,
        Self::Banner,
        Self::Man,
        Self::Woman,
        Self::Crown,
        Self::Bow,
        Self::Promise,
        Self::Flower,
        Self::Ring,
        Self::Rings,
        Self::Horse,
        Self::Wheel,
        Self::Run,
        Self::RightMouse,
        Self::Sword,
        Self::Stab,
        Self::Shield,
        Self::Heart,
        Self::Threat,
        Self::Water,
        Self::Sleep,
        Self::Mouse,
        Self::Hand,
        Self::Bag,
        Self::Gear,
        Self::World,
        Self::Eye,
        Self::Hammer,
        Self::Cross,
        Self::Arrow,
        Self::Grid,
        Self::Sun,
        Self::Moon,
        Self::Cloud,
        Self::Rain,
        Self::Snow,
        Self::Sound,
        Self::Mute,
        Self::Talk,
        Self::Cave,
    ];
}

/// Pixels at the rim of a note and of a button that are not stretched.
pub const NOTE: (usize, usize, f32) = (320, 160, 30.);
pub const BUTTON: (usize, usize, f32) = (96, 40, 13.);
pub const SLOT: usize = 104;
pub const GRAIN: usize = 128;
pub const SIGN: usize = 72;

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v));
    let (i, j) = (i as i32, j as i32);
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * u;
    a + (b - a) * v
}

fn soft(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

/// How a stroke leaves its mark.
#[derive(Clone, Copy)]
enum Pen {
    /// It skips the hollows of the stone.
    Chalk,
    Ink,
}

struct Canvas {
    w: usize,
    h: usize,
    color: Vec<Vec3>,
    cover: Vec<f32>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            color: vec![Vec3::ZERO; w * h],
            cover: vec![0.; w * h],
        }
    }

    /// Fills every pixel from its middle.
    fn fill(&mut self, f: impl Fn(f32, f32) -> (Vec3, f32)) {
        for y in 0..self.h {
            for x in 0..self.w {
                let (c, a) = f(x as f32 + 0.5, y as f32 + 0.5);
                self.color[y * self.w + x] = c;
                self.cover[y * self.w + x] = a.clamp(0., 1.);
            }
        }
    }

    fn blend(&mut self, x: usize, y: usize, c: Vec3, a: f32, own: bool) {
        let i = y * self.w + x;
        if own {
            // On clear ground the stroke is all there is.
            let whole = a + self.cover[i] * (1. - a);
            if whole > 0. {
                self.color[i] = (c * a + self.color[i] * self.cover[i] * (1. - a)) / whole;
            }
            self.cover[i] = whole;
        } else {
            self.color[i] = self.color[i].lerp(c, a);
        }
    }

    fn stroke(&mut self, points: &[Vec2], wide: f32, c: Vec3, a: f32, pen: Pen, own: bool) {
        let reach = wide + 2.;
        for s in points.windows(2) {
            let (p, q) = (s[0], s[1]);
            let (low, high) = (p.min(q) - reach, p.max(q) + reach);
            let along = q - p;
            let x0 = low.x.max(0.) as usize;
            let y0 = low.y.max(0.) as usize;
            for y in y0..(high.y.max(0.) as usize).min(self.h) {
                for x in x0..(high.x.max(0.) as usize).min(self.w) {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let t = ((at - p).dot(along) / along.length_squared().max(1e-6)).clamp(0., 1.);
                    let shake = (noise(at.x * 0.13, at.y * 0.13) - 0.5) * 1.6;
                    let d = (at - p - along * t).length() + shake * 0.5;
                    let m = match pen {
                        Pen::Chalk => {
                            let tooth = noise(at.x * 0.8, at.y * 0.8) * 0.6
                                + noise(at.x * 0.21, at.y * 0.24) * 0.5;
                            soft(wide + 0.9, wide - 0.7, d) * soft(0.30, 0.62, tooth)
                        }
                        Pen::Ink => {
                            let flow = 0.72 + 0.4 * noise(at.x * 0.09, at.y * 0.11);
                            soft(wide + 0.7, wide - 0.4, d) * flow.min(1.)
                        }
                    };
                    if m > 0. {
                        self.blend(x, y, c, m * a, own);
                    }
                }
            }
        }
    }

    fn frame(&mut self, inset: f32, wide: f32, c: Vec3, a: f32, pen: Pen, own: bool) {
        let (w, h) = (self.w as f32, self.h as f32);
        let sway = |t: f32, k: f32| match pen {
            Pen::Chalk => (noise(t * 0.018, k * 9.) - 0.5) * 5.,
            Pen::Ink => 0.,
        };
        let side = |from: Vec2, to: Vec2, k: f32| -> Vec<Vec2> {
            let out = (to - from).perp().normalize_or_zero();
            let n = (from.distance(to) / 22.).ceil().max(1.) as usize;
            (0..=n)
                .map(|i| {
                    let p = from.lerp(to, i as f32 / n as f32);
                    p + out * sway(from.distance(p), k)
                })
                .collect()
        };
        let at = |x: f32, y: f32| Vec2::new(x, y);
        // Drawn by hand, the lines run a little past each other.
        let over = if matches!(pen, Pen::Chalk) { 4. } else { 0. };
        let (l, t, r, b) = (inset, inset, w - inset, h - inset);
        self.stroke(
            &side(at(l - over, t), at(r + over, t), 1.),
            wide,
            c,
            a,
            pen,
            own,
        );
        self.stroke(
            &side(at(r, t - over), at(r, b + over), 2.),
            wide,
            c,
            a,
            pen,
            own,
        );
        self.stroke(
            &side(at(r + over, b), at(l - over, b), 3.),
            wide,
            c,
            a,
            pen,
            own,
        );
        self.stroke(
            &side(at(l, b + over), at(l, t - over), 4.),
            wide,
            c,
            a,
            pen,
            own,
        );
    }

    fn bytes(self) -> Vec<u8> {
        self.color
            .iter()
            .zip(&self.cover)
            .flat_map(|(c, a)| {
                let b = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u8;
                [b(c.x), b(c.y), b(c.z), b(*a)]
            })
            .collect()
    }
}

/// Inside is positive.
fn within(x: f32, y: f32, w: f32, h: f32, round: f32) -> f32 {
    let q = Vec2::new((x - w * 0.5).abs(), (y - h * 0.5).abs())
        - Vec2::new(w * 0.5 - round, h * 0.5 - round);
    round - q.max(Vec2::ZERO).length() - q.x.max(q.y).min(0.)
}

const CHALK: Vec3 = Vec3::new(0.91, 0.90, 0.85);
const OCHRE: Vec3 = Vec3::new(0.72, 0.34, 0.17);
const SEPIA: Vec3 = Vec3::new(0.27, 0.16, 0.09);
const RED: Vec3 = Vec3::new(0.60, 0.17, 0.10);
const RUBRIC: Vec3 = Vec3::new(0.62, 0.10, 0.09);

type Lines = &'static [&'static [(f32, f32)]];

/// Beasts and hunters as they stand on the walls of caves, one unit high.
const BISON: Lines = &[
    &[
        (0.10, 0.62),
        (0.16, 0.40),
        (0.34, 0.22),
        (0.56, 0.12),
        (0.78, 0.20),
        (0.94, 0.30),
        (1.12, 0.34),
        (1.30, 0.42),
        (1.36, 0.58),
    ],
    &[
        (0.10, 0.62),
        (0.20, 0.70),
        (0.34, 0.66),
        (0.46, 0.72),
        (0.74, 0.68),
        (1.02, 0.66),
        (1.24, 0.64),
        (1.34, 0.58),
    ],
    &[(0.18, 0.40), (0.08, 0.32), (0.08, 0.20)],
    &[(0.24, 0.32), (0.18, 0.18), (0.24, 0.10)],
    &[(0.40, 0.70), (0.38, 0.98)],
    &[(0.52, 0.72), (0.54, 0.98)],
    &[(1.10, 0.66), (1.08, 0.98)],
    &[(1.24, 0.64), (1.28, 0.98)],
    &[(1.34, 0.46), (1.44, 0.60), (1.42, 0.72)],
];
const DEER: Lines = &[
    &[
        (0.22, 0.42),
        (0.10, 0.48),
        (0.22, 0.52),
        (0.36, 0.62),
        (0.70, 0.64),
        (0.96, 0.60),
        (1.00, 0.48),
        (0.66, 0.50),
        (0.42, 0.48),
        (0.30, 0.34),
        (0.22, 0.42),
    ],
    &[(0.28, 0.36), (0.20, 0.18), (0.08, 0.10)],
    &[(0.20, 0.18), (0.24, 0.02)],
    &[(0.32, 0.36), (0.38, 0.16), (0.30, 0.04)],
    &[(0.38, 0.16), (0.50, 0.06)],
    &[(0.40, 0.62), (0.34, 0.98)],
    &[(0.50, 0.63), (0.54, 0.98)],
    &[(0.86, 0.62), (0.80, 0.98)],
    &[(0.96, 0.60), (1.04, 0.98)],
];
const HUNTER: Lines = &[
    &[
        (0.40, 0.10),
        (0.46, 0.04),
        (0.52, 0.10),
        (0.46, 0.17),
        (0.40, 0.10),
    ],
    &[(0.46, 0.17), (0.44, 0.58)],
    &[(0.44, 0.58), (0.26, 0.98)],
    &[(0.44, 0.58), (0.62, 0.96)],
    &[(0.45, 0.28), (0.24, 0.36)],
    &[(0.45, 0.28), (0.68, 0.24)],
    &[(0.02, 0.40), (0.98, 0.14), (0.88, 0.12)],
];

fn figure(c: &mut Canvas, lines: Lines, at: Vec2, tall: f32, tint: Vec3, a: f32) {
    for line in lines {
        let points: Vec<_> = line
            .iter()
            .map(|p| at + Vec2::new(p.0, p.1) * tall)
            .collect();
        c.stroke(&points, 1.5, tint, a, Pen::Chalk, false);
    }
}

fn sun(c: &mut Canvas, at: Vec2, r: f32, tint: Vec3, a: f32) {
    let ring = |k: f32, r: f32| at + Vec2::from_angle(k) * r;
    let turn: Vec<_> = (0..=40)
        .map(|k| ring(k as f32 * 0.4, r * (0.12 + 0.86 * k as f32 / 40.)))
        .collect();
    c.stroke(&turn, 1.3, tint, a, Pen::Chalk, false);
    for k in 0..11 {
        let k = k as f32 * std::f32::consts::TAU / 11.;
        c.stroke(
            &[ring(k, r * 1.25), ring(k, r * 1.7)],
            1.3,
            tint,
            a,
            Pen::Chalk,
            false,
        );
    }
}

fn slab(w: usize, h: usize, small: bool) -> Canvas {
    let (fw, fh) = (w as f32, h as f32);
    let rough = if small { 0.55 } else { 1. };
    let edge = |x: f32, y: f32| {
        within(x, y, fw, fh, 16. * rough)
            - rough
                * (13. * noise(x / 34. + 3., y / 34.)
                    + 4.5 * noise(x / 9., y / 9. + 7.)
                    + 1.5 * noise(x / 3., y / 3.))
    };
    // Cracks that start at the rim and wander inwards.
    let count = if small { 1 } else { 4 };
    let cracks: Vec<Vec<Vec2>> = (0..count)
        .map(|k| {
            let r = |j: i32| hash(k * 37 + j, 91 + w as i32);
            let (mut at, mut way) = match k % 4 {
                0 => (Vec2::new(fw * (0.55 + 0.3 * r(0)), 0.), 1.7),
                1 => (Vec2::new(0., fh * (0.5 + 0.35 * r(0))), 0.2),
                2 => (Vec2::new(fw, fh * (0.2 + 0.4 * r(0))), 2.8),
                _ => (Vec2::new(fw * (0.2 + 0.3 * r(0)), fh), -1.3),
            };
            (0..14)
                .map(|j| {
                    let p = at;
                    way += (r(j + 1) - 0.5) * 1.5;
                    at += Vec2::from_angle(way) * (7. + 13. * r(j + 40)) * rough;
                    p
                })
                .collect()
        })
        .collect();
    let split = |x: f32, y: f32| {
        let p = Vec2::new(x, y);
        cracks
            .iter()
            .flat_map(|c| c.windows(2).enumerate())
            .map(|(k, s)| {
                let along = s[1] - s[0];
                let t = ((p - s[0]).dot(along) / along.length_squared().max(1e-6)).clamp(0., 1.);
                (p - s[0] - along * t).length() + 0.10 * k as f32
            })
            .fold(9_f32, f32::min)
    };
    // The lie of the stone: beds that flaked off, one over the other.
    let mut lie = vec![0_f32; (w + 1) * (h + 1)];
    for y in 0..=h {
        for x in 0..=w {
            let (fx, fy) = (x as f32, y as f32);
            let d = edge(fx, fy);
            let bed = 5. * noise(fx / 95. + 11., fy / 70.) + 0.5 * noise(fx / 17., fy / 13.);
            let step = bed.floor() + soft(0.80, 1.0, bed.fract());
            lie[y * (w + 1) + x] = 9. * soft(0., 12. * rough, d)
                + 1.5 * step
                + 1.7 * noise(fx / 21., fy / 21.)
                + 0.85 * noise(fx / 5., fy / 5.)
                + 0.55 * noise(fx / 1.7, fy / 1.7)
                - 1.6 * soft(1.7, 0.2, split(fx, fy));
        }
    }
    let mut c = Canvas::new(w, h);
    c.fill(|x, y| {
        let (i, j) = (x as usize, y as usize);
        let at = |i: usize, j: usize| lie[j * (w + 1) + i];
        let n = Vec3::new(at(i, j) - at(i + 1, j), at(i, j) - at(i, j + 1), 1.35).normalize();
        let lit = n.dot(Vec3::new(-0.42, -0.62, 0.66)).max(0.);
        let d = edge(x, y);
        let tint = rgb(0.262, 0.268, 0.282).lerp(rgb(0.30, 0.275, 0.25), noise(x / 120., y / 90.));
        let dust = 0.05 * soft(0.45, 0.8, noise(x / 60. + 5., y / 26.)) * noise(x / 2.2, y / 2.2);
        let crack = soft(1.3, 0.1, split(x, y));
        let col = tint * (0.24 + 1.02 * lit) * (1. - 0.55 * crack) + Vec3::splat(dust);
        (col, (d + 0.6).clamp(0., 1.))
    });
    if small {
        return c;
    }
    c.frame(17., 1.5, CHALK, 0.55, Pen::Chalk, false);
    let tall = (fh * 0.17).clamp(46., 92.);
    let low = fh - tall - 27.;
    figure(
        &mut c,
        BISON,
        Vec2::new(fw - tall * 1.75 - 20., low),
        tall,
        OCHRE,
        0.62,
    );
    figure(
        &mut c,
        HUNTER,
        Vec2::new(fw - tall * 3.0 - 20., low + tall * 0.12),
        tall * 0.86,
        CHALK,
        0.24,
    );
    if fw > 560. {
        figure(
            &mut c,
            DEER,
            Vec2::new(28., low + tall * 0.1),
            tall * 0.9,
            CHALK,
            0.20,
        );
        figure(
            &mut c,
            HUNTER,
            Vec2::new(30. + tall * 1.4, low + 8.),
            tall * 0.8,
            OCHRE,
            0.40,
        );
    }
    sun(&mut c, Vec2::new(fw - 64., 62.), 13., OCHRE, 0.55);
    c
}

fn fibres(x: f32, y: f32) -> Vec3 {
    let up = noise(x / 1.25, y / 62.) * 0.6 + noise(x / 4.1 + 9., y / 110.) * 0.4;
    let over = noise(x / 74., y / 1.3) * 0.6 + noise(x / 120., y / 3.7 + 4.) * 0.4;
    let strip = ((x + 3. * noise(1., y / 50.)) / 61.).fract();
    let seam = soft(0.035, 0., strip) + 0.5 * soft(0.93, 1., strip);
    let stain = soft(0.58, 0.95, noise(x / 88. + 21., y / 76.));
    let base = rgb(0.885, 0.775, 0.555) * (0.80 + 0.15 * up + 0.16 * over);
    base * (1. - 0.09 * seam) * (rgb(1., 1., 1.) - stain * rgb(0.10, 0.15, 0.22))
}

fn scroll(w: usize, h: usize, small: bool) -> Canvas {
    let (fw, fh) = (w as f32, h as f32);
    // Half as thick as the roll at either end.
    let roll = if small { 6.5 } else { 11. };
    let side = if small { 7. } else { 13. };
    let mut c = Canvas::new(w, h);
    c.fill(|x, y| {
        let frayed = |x: f32, k: f32| {
            x - side - 3.2 * noise(k, y / 2.6) - 5.5 * noise(k + 5., y / 31.)
                + 2.0 * noise(k + 9., y / 1.1)
        };
        let d = frayed(x, 1.).min(frayed(fw - x, 30.));
        let from_end = y.min(fh - y);
        if from_end < 2. * roll {
            let u = (from_end - roll) / roll;
            // Seen from the front the upper side catches the light.
            let up = if y < fh * 0.5 { -u } else { u };
            let shade = (1. - u * u).max(0.).sqrt() * 0.62 + 0.20 * up + 0.34;
            let rod = x.min(fw - x);
            if rod < side - 2. {
                let knob = roll * if rod < side * 0.62 { 0.92 } else { 0.55 };
                let v = (from_end - roll) / knob;
                let on = soft(1.06, 0.94, v.abs());
                let round = (1. - v * v).max(0.).sqrt() * 0.75 + 0.25 * up;
                let grain = 0.8 + 0.35 * noise(x / 9., y / 1.6);
                return (rgb(0.42, 0.24, 0.12) * round * grain, on);
            }
            let wound = 0.94 + 0.06 * (u * 9.).cos();
            let end = soft(side - 2., side + 1., rod);
            return (
                fibres(x, y * 0.4) * shade * wound,
                end * soft(1.02, 0.95, u.abs()),
            );
        }
        let burnt = soft(16., 0., d);
        let shadow = soft(2. * roll + 12., 2. * roll, from_end) * if small { 0.16 } else { 0.38 };
        let col = fibres(x, y) * (1. - 0.36 * burnt) * (1. - shadow);
        (col, (d + 0.5).clamp(0., 1.))
    });
    if small {
        return c;
    }
    // Keys below the upper roll and above the lower one.
    let unit = 5.2;
    let left = side + 18.;
    let run = ((fw - 2. * left) / (unit * 5.)).floor();
    let start = (fw - run * unit * 5.) * 0.5;
    for y in [2. * roll + 7., fh - 2. * roll - 7. - 4. * unit] {
        let mut key = Vec::new();
        for k in 0..run as usize {
            let x = start + k as f32 * unit * 5.;
            for (a, b) in [(0., 4.), (0., 0.), (4., 0.), (4., 3.), (2., 3.), (2., 1.6)] {
                key.push(Vec2::new(x + a * unit, y + b * unit));
            }
            // Back out along the same way, and on to the next one.
            for (a, b) in [(2., 3.), (4., 3.), (4., 4.)] {
                key.push(Vec2::new(x + a * unit, y + b * unit));
            }
        }
        c.stroke(&key, 0.95, RED, 0.72, Pen::Ink, false);
        for off in [-3.4, 4. * unit + 3.4] {
            let y = y + off;
            c.stroke(
                &[Vec2::new(start - 4., y), Vec2::new(fw - start + 4., y)],
                0.6,
                SEPIA,
                0.60,
                Pen::Ink,
                false,
            );
        }
    }
    c
}

fn planks(x: f32, y: f32, h: f32) -> Vec3 {
    let tall = (h / (h / 74.).round().max(1.)).max(20.);
    let k = (y / tall).floor();
    let v = y / tall - k;
    let wave = 5. * noise(x / 90. + k * 13., y / 24.);
    let grain = noise(x / 46. + k * 7., (y + wave) / 1.9) * 0.6
        + noise(x / 19. + k * 5., (y + wave) / 0.9) * 0.25
        + noise(x / 140., y / 8. + k) * 0.35;
    let gap = soft(0.035, 0., v.min(1. - v));
    rgb(0.40, 0.255, 0.145)
        * (0.52 + 0.72 * grain)
        * (0.90 + 0.18 * hash(k as i32, 5))
        * (1. - 0.75 * gap)
}

fn book(w: usize, h: usize, fold: Option<f32>, small: bool) -> Canvas {
    let (fw, fh) = (w as f32, h as f32);
    let rim = if small { 8. } else { 15. };
    let corner = if small { 0. } else { 44. };
    let mut c = Canvas::new(w, h);
    c.fill(|x, y| {
        let out = within(x, y, fw, fh, 6.);
        let cover = (out + 0.5).clamp(0., 1.);
        let bevel = if x.min(y) < (fw - x).min(fh - y) {
            1.
        } else {
            -1.
        };
        let lip = soft(3.5, 0., out) * bevel;
        // The page on top of the board, and the others beneath it.
        let page = within(x - rim, y - rim, fw - 2. * rim, fh - 2. * rim, 3.)
            - 1.6 * noise(x / 13., y / 13.);
        let stack = if small { 0. } else { 5. };
        if page > stack {
            let grain = 0.93 + 0.05 * noise(x / 2.4, y / 2.4) + 0.06 * noise(x / 55., y / 47.);
            let age = soft(46., 0., page) * (0.55 + 0.7 * noise(x / 27., y / 31.));
            let fox = soft(
                0.74,
                0.98,
                0.5 * noise(x / 7. + 40., y / 7.) + 0.5 * noise(x / 3., y / 3.),
            ) * 0.06;
            let mut col = rgb(0.925, 0.865, 0.725) * grain;
            col *= rgb(1., 1., 1.) - rgb(0.16, 0.24, 0.36) * age - rgb(1., 1.3, 1.6) * fox;
            if let Some(f) = fold {
                let u = x - f * fw;
                let deep = (-(u / 5.).powi(2)).exp() * 0.42 + (-(u / 26.).powi(2)).exp() * 0.26;
                let swell = (-((u + 44.) / 22.).powi(2)).exp() * 0.05;
                col *= 1. - deep + swell;
            }
            return (col, cover);
        }
        if page > 0. {
            let leaf = 0.5 + 0.5 * (page * 3.6).sin();
            return (rgb(0.80, 0.71, 0.55) * (0.66 + 0.34 * leaf), cover);
        }
        let shade = soft(-7., 0., page) * 0.45;
        let mut col = planks(x, y, fh) * (1. + 0.45 * lip) * (1. - shade);
        // Iron over the corners.
        let (cx, cy) = (x.min(fw - x), y.min(fh - y));
        let iron = corner - (cx + cy);
        if iron > 0. {
            let g = 0.24 + 0.10 * noise(x / 3., y / 3.) + 0.10 * soft(3., 0., iron) + 0.12 * lip;
            let head = Vec2::new(cx - 10., cy - 10.).length();
            let g = g + 0.24 * soft(4., 2., head) * if cx + cy < 20. { 1. } else { 0.2 };
            col = rgb(g, g, g * 1.06);
        }
        (col, cover)
    });
    if small {
        return c;
    }
    let inset = rim + 13.;
    c.frame(inset, 0.8, RUBRIC, 0.62, Pen::Ink, false);
    c.frame(inset + 4., 0.45, SEPIA, 0.50, Pen::Ink, false);
    // A tendril in every corner.
    for (sx, sy) in [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] {
        let from = Vec2::new(
            if sx > 0. { inset } else { fw - inset },
            if sy > 0. { inset } else { fh - inset },
        );
        let at = |x: f32, y: f32| from + Vec2::new(x * sx, y * sy);
        for flip in [false, true] {
            let curl: Vec<_> = (0..=26)
                .map(|k| {
                    let t = k as f32 / 26.;
                    let a = 0.4 + 5.4 * t;
                    let r = 10. * (1. - 0.78 * t);
                    let (x, y) = (20. + r * a.cos() * 1.3 - 6. * t, 7. + r * a.sin() * 0.7);
                    if flip { at(y, x) } else { at(x, y) }
                })
                .collect();
            c.stroke(&curl, 0.75, RUBRIC, 0.66, Pen::Ink, false);
        }
        c.stroke(
            &[at(6., 6.), at(9., 9.)],
            2.2,
            RUBRIC,
            0.75,
            Pen::Ink,
            false,
        );
    }
    c
}

/// Goes over a plain colour, so it is mostly clear.
fn button(age: Age) -> Canvas {
    let (w, h, _) = BUTTON;
    let (fw, fh) = (w as f32, h as f32);
    let mut c = Canvas::new(w, h);
    match age {
        Age::Stone => c.frame(4., 1.15, CHALK, 0.80, Pen::Chalk, true),
        Age::Classical => {
            c.frame(2., 0.85, SEPIA, 0.85, Pen::Ink, true);
            c.frame(5., 0.3, SEPIA, 0.45, Pen::Ink, true);
        }
        Age::Medieval => {
            c.fill(|x, y| {
                let d = within(x, y, fw, fh, 4.);
                let lit = if x.min(y * 1.5) < (fw - x).min((fh - y) * 1.5) {
                    1.
                } else {
                    0.
                };
                let grain = 0.10 * noise(x / 30., y / 1.4);
                (
                    Vec3::splat(lit),
                    (0.42 * soft(3.6, 1., d)).max(grain * (1. - lit * 0.5)),
                )
            });
            c.frame(1., 0.7, SEPIA, 0.85, Pen::Ink, true);
        }
    }
    c
}

fn slot(age: Age) -> Canvas {
    let f = SLOT as f32;
    let mut c = Canvas::new(SLOT, SLOT);
    match age {
        Age::Stone => {
            // A hollow pecked into the slab.
            c.fill(|x, y| {
                let d = within(x, y, f, f, 15.) - 5. * noise(x / 13., y / 13.);
                let pecks = noise(x / 2.6, y / 2.6);
                let rim = soft(13., 1., d);
                let lit = if x + y > f { 0.55 } else { 0. };
                let a = (0.30 + 0.22 * pecks) * soft(0., 3., d) + 0.42 * rim * soft(0., 2., d);
                (Vec3::splat(lit * rim * 0.9), a)
            });
        }
        Age::Classical => {
            c.fill(|x, y| {
                let wash = 0.10 + 0.14 * noise(x / 19., y / 23.);
                (RED, wash * soft(3., 9., within(x, y, f, f, 4.)))
            });
            c.frame(4., 0.95, SEPIA, 0.85, Pen::Ink, true);
            c.frame(8., 0.35, SEPIA, 0.55, Pen::Ink, true);
        }
        Age::Medieval => {
            c.fill(|x, y| {
                let d = within(x, y, f, f, 4.);
                (SEPIA, 0.05 + 0.20 * soft(15., 2., d))
            });
            c.frame(3., 1.1, RUBRIC, 0.80, Pen::Ink, true);
            c.frame(7., 0.4, SEPIA, 0.60, Pen::Ink, true);
            for (x, y) in [(3., 3.), (f - 3., 3.), (3., f - 3.), (f - 3., f - 3.)] {
                let p = Vec2::new(x, y);
                c.stroke(&[p, p + Vec2::splat(0.1)], 3.2, SEPIA, 0.9, Pen::Ink, true);
            }
        }
    }
    c
}

/// Chalk does not reach into the pores of the stone, and ink wears off.
fn grain(age: Age) -> Canvas {
    let mut c = Canvas::new(GRAIN, GRAIN);
    let (tint, most, from) = match age {
        Age::Stone => (rgb(0.15, 0.155, 0.165), 0.66, 0.60),
        Age::Classical => (rgb(0.80, 0.68, 0.46), 0.36, 0.68),
        Age::Medieval => (rgb(0.88, 0.82, 0.68), 0.22, 0.72),
    };
    c.fill(|x, y| {
        let v = noise(x / 1.35, y / 1.35) * 0.72 + noise(x / 3.6, y / 3.6) * 0.34;
        (tint, most * soft(from, from + 0.22, v))
    });
    c
}

/// White, so that it takes on any ink. One unit is the whole picture.
fn sign(age: Age, sign: Sign) -> Canvas {
    let side = SIGN as f32;
    let mut c = Canvas::new(SIGN, SIGN);
    let (pen, wide) = match age {
        Age::Stone => (Pen::Chalk, 3.1),
        Age::Classical => (Pen::Ink, 2.5),
        Age::Medieval => (Pen::Ink, 2.2),
    };
    let mut draw = |points: &[(f32, f32)], thick: f32| {
        let points: Vec<_> = points.iter().map(|p| Vec2::new(p.0, p.1) * side).collect();
        // Chalk goes over a line twice.
        for _ in 0..if matches!(pen, Pen::Chalk) { 2 } else { 1 } {
            c.stroke(&points, wide * thick, Vec3::ONE, 1., pen, true);
        }
    };
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| -> Vec<(f32, f32)> {
        (0..=18)
            .map(|k| {
                let a = (from + (to - from) * k as f32 / 18.) * std::f32::consts::TAU;
                (x + r * a.cos(), y + r * a.sin())
            })
            .collect()
    };
    let cloud = |y: f32| {
        let mut all = arc(0.30, y + 0.05, 0.14, 0.25, 0.70);
        all.extend(arc(0.48, y - 0.06, 0.18, 0.55, 0.95));
        all.extend(arc(0.71, y + 0.05, 0.14, 0.80, 1.25));
        all.push((0.30, y + 0.19));
        all
    };
    match sign {
        Sign::Water => {
            let mut drop = vec![(0.50, 0.10), (0.36, 0.32)];
            drop.extend(arc(0.50, 0.60, 0.27, 0.56, -0.06));
            drop.extend([(0.64, 0.32), (0.50, 0.10)]);
            draw(&drop, 1.);
            draw(&arc(0.50, 0.60, 0.15, 0.25, 0.05), 0.7);
        }
        Sign::Horse => {
            // The neck, the head and the chest, as on a chess board.
            draw(&[(0.24, 0.88), (0.27, 0.62), (0.36, 0.38), (0.50, 0.22), (0.56, 0.10), (0.61, 0.21)], 1.5);
            draw(&[(0.61, 0.21), (0.72, 0.32), (0.86, 0.52), (0.84, 0.61), (0.75, 0.62), (0.60, 0.50)], 1.5);
            draw(&[(0.60, 0.50), (0.60, 0.64), (0.70, 0.88)], 1.5);
            draw(&[(0.22, 0.88), (0.74, 0.88)], 1.8);
            draw(&[(0.61, 0.33), (0.64, 0.35)], 1.6);
            for (x, y) in [(0.44, 0.25), (0.35, 0.36), (0.28, 0.49)] {
                draw(&[(x, y), (x - 0.10, y + 0.08)], 0.9);
            }
        }
        Sign::Man => {
            // A head with short hair, and broad shoulders.
            draw(&arc(0.50, 0.36, 0.17, 0., 1.), 1.7);
            draw(&arc(0.50, 0.33, 0.19, 0.53, 0.97), 2.4);
            draw(&[(0.13, 0.90), (0.16, 0.74), (0.30, 0.65), (0.50, 0.70), (0.70, 0.65), (0.84, 0.74), (0.87, 0.90)], 1.8);
        }
        Sign::Woman => {
            // Hair that falls beside the face, down to the shoulders.
            draw(&arc(0.50, 0.37, 0.15, 0., 1.), 1.6);
            draw(&[(0.33, 0.66), (0.28, 0.46), (0.32, 0.24), (0.50, 0.14), (0.68, 0.24), (0.72, 0.46), (0.67, 0.66)], 2.2);
            draw(&[(0.22, 0.90), (0.28, 0.76), (0.42, 0.69), (0.50, 0.74), (0.58, 0.69), (0.72, 0.76), (0.78, 0.90)], 1.8);
        }
        Sign::Crown => {
            draw(&[(0.18, 0.74), (0.13, 0.30), (0.33, 0.50), (0.50, 0.20), (0.67, 0.50), (0.87, 0.30), (0.82, 0.74), (0.18, 0.74)], 1.7);
            draw(&[(0.20, 0.84), (0.80, 0.84)], 1.8);
            draw(&arc(0.50, 0.60, 0.04, 0., 1.), 1.8);
        }
        Sign::Bow => {
            draw(&arc(0.24, 0.42, 0.09, 0., 1.), 1.7);
            draw(&[(0.35, 0.40), (0.56, 0.36), (0.66, 0.50), (0.66, 0.90)], 2.0);
            draw(&[(0.42, 0.42), (0.40, 0.62)], 1.4);
            draw(&[(0.54, 0.90), (0.76, 0.90)], 1.4);
        }
        Sign::Promise => {
            for x in [0.31, 0.69] {
                draw(&arc(x, 0.30, 0.11, 0., 1.), 2.6);
                draw(&arc(x, 0.86, 0.24, 0.5, 1.), 2.4);
            }
        }
        Sign::Flower => {
            for k in 0..6 {
                let a = std::f32::consts::TAU * (k as f32 + 0.25) / 6.;
                let (s, c) = a.sin_cos();
                draw(&arc(0.50 + 0.17 * c, 0.33 + 0.17 * s, 0.085, 0., 1.), 1.3);
            }
            draw(&arc(0.50, 0.33, 0.045, 0., 1.), 2.6);
            draw(&[(0.50, 0.58), (0.52, 0.76), (0.49, 0.93)], 1.6);
            draw(&[(0.51, 0.80), (0.62, 0.68), (0.74, 0.66), (0.66, 0.78), (0.51, 0.82)], 1.2);
        }
        Sign::Ring => {
            draw(&arc(0.50, 0.62, 0.26, 0., 1.), 2.0);
            draw(&[(0.38, 0.17), (0.62, 0.17), (0.70, 0.26), (0.50, 0.42), (0.30, 0.26), (0.38, 0.17)], 1.3);
            draw(&[(0.32, 0.26), (0.68, 0.26)], 1.);
        }
        Sign::Rings => {
            draw(&arc(0.36, 0.52, 0.24, 0., 1.), 2.0);
            draw(&arc(0.64, 0.52, 0.24, 0., 1.), 2.0);
        }
        Sign::Wheel => {
            draw(&arc(0.50, 0.50, 0.37, 0., 1.), 1.7);
            draw(&arc(0.50, 0.50, 0.09, 0., 1.), 1.5);
            for i in 0..8 {
                let a = std::f32::consts::TAU * (i as f32 + 0.5) / 8.;
                let (s, c) = a.sin_cos();
                draw(&[(0.50 + 0.10 * s, 0.50 + 0.10 * c), (0.50 + 0.35 * s, 0.50 + 0.35 * c)], 1.);
            }
        }
        Sign::Run => {
            draw(&arc(0.62, 0.17, 0.075, 0., 1.), 1.5);
            // The back, the two legs and the two arms.
            draw(&[(0.57, 0.31), (0.46, 0.55)], 1.9);
            draw(&[(0.46, 0.55), (0.66, 0.64), (0.62, 0.86), (0.71, 0.87)], 1.5);
            draw(&[(0.46, 0.55), (0.36, 0.73), (0.15, 0.73)], 1.5);
            draw(&[(0.56, 0.33), (0.70, 0.47), (0.83, 0.39)], 1.3);
            draw(&[(0.56, 0.33), (0.38, 0.34), (0.30, 0.49)], 1.3);
        }
        Sign::Sleep | Sign::Moon => {
            let mut moon = arc(0.48, 0.52, 0.36, 0.05, 0.80);
            moon.extend(arc(0.64, 0.40, 0.27, 0.68, 0.17));
            draw(&moon, 1.);
            if sign == Sign::Sleep {
                draw(
                    &[(0.62, 0.14), (0.84, 0.14), (0.62, 0.40), (0.85, 0.40)],
                    0.8,
                );
            }
        }
        Sign::Mouse | Sign::RightMouse => {
            let mut body = arc(0.50, 0.36, 0.25, 0.5, 1.0);
            body.extend(arc(0.50, 0.64, 0.25, 0.0, 0.5));
            body.push((0.25, 0.36));
            draw(&body, 1.);
            draw(&[(0.25, 0.46), (0.75, 0.46)], 0.8);
            draw(&[(0.50, 0.12), (0.50, 0.46)], 0.8);
            // The button to press.
            let x = if sign == Sign::Mouse { 0.38 } else { 0.62 };
            draw(&[(x, 0.24), (x, 0.36)], 2.6);
        }
        Sign::Hand => {
            for (x, y, to) in [
                (0.33, 0.50, 0.20),
                (0.45, 0.46, 0.11),
                (0.57, 0.46, 0.13),
                (0.69, 0.50, 0.22),
            ] {
                draw(&[(x, y), (x + (x - 0.5) * 0.2, to)], 1.7);
            }
            draw(&[(0.36, 0.74), (0.13, 0.50)], 1.7);
            for y in [0.56, 0.64, 0.72, 0.80] {
                draw(&[(0.36, y), (0.67, y)], 2.1);
            }
        }
        Sign::Bag => {
            draw(
                &[
                    (0.36, 0.28),
                    (0.20, 0.52),
                    (0.18, 0.74),
                    (0.32, 0.88),
                    (0.68, 0.88),
                    (0.82, 0.74),
                    (0.80, 0.52),
                    (0.64, 0.28),
                ],
                1.,
            );
            draw(&[(0.33, 0.29), (0.67, 0.29)], 1.2);
            draw(
                &[
                    (0.38, 0.26),
                    (0.30, 0.10),
                    (0.50, 0.16),
                    (0.70, 0.10),
                    (0.62, 0.26),
                ],
                0.9,
            );
        }
        Sign::Gear => {
            draw(&arc(0.5, 0.5, 0.26, 0., 1.), 1.2);
            draw(&arc(0.5, 0.5, 0.09, 0., 1.), 0.9);
            for k in 0..8 {
                let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let at = |r: f32| (0.5 + r * c, 0.5 + r * s);
                draw(&[at(0.30), at(0.41)], 1.7);
            }
        }
        Sign::World => {
            draw(&arc(0.5, 0.5, 0.38, 0., 1.), 1.);
            draw(&[(0.12, 0.5), (0.88, 0.5)], 0.7);
            let bulge = |r: f32| -> Vec<_> {
                arc(0.5, 0.5, 0.38, 0., 1.)
                    .into_iter()
                    .map(|(x, y)| (0.5 + (x - 0.5) * r, y))
                    .collect()
            };
            draw(&bulge(0.45), 0.7);
        }
        Sign::Cave => {
            draw(
                &[
                    (0.08, 0.81),
                    (0.18, 0.45),
                    (0.36, 0.21),
                    (0.62, 0.18),
                    (0.82, 0.42),
                    (0.93, 0.81),
                    (0.69, 0.81),
                    (0.63, 0.56),
                    (0.52, 0.46),
                    (0.39, 0.54),
                    (0.31, 0.81),
                    (0.08, 0.81),
                ],
                1.16,
            );
            draw(&[(0.23, 0.45), (0.34, 0.4), (0.4, 0.29)], 0.75);
            draw(&[(0.73, 0.45), (0.8, 0.63)], 0.8);
        }
        Sign::Eye => {
            draw(
                &[
                    (0.08, 0.50),
                    (0.28, 0.32),
                    (0.50, 0.26),
                    (0.72, 0.32),
                    (0.92, 0.50),
                    (0.72, 0.68),
                    (0.50, 0.74),
                    (0.28, 0.68),
                    (0.08, 0.50),
                ],
                1.,
            );
            draw(&arc(0.5, 0.5, 0.12, 0., 1.), 1.4);
        }
        Sign::Hammer => {
            draw(&[(0.22, 0.86), (0.60, 0.40)], 1.7);
            draw(&[(0.42, 0.18), (0.80, 0.50)], 3.0);
        }
        // A blade aslant, and the way it has come.
        Sign::Sword => {
            draw(&[(0.34, 0.66), (0.84, 0.14)], 2.2);
            draw(&[(0.22, 0.56), (0.46, 0.78)], 1.4);
            draw(&[(0.30, 0.70), (0.16, 0.86)], 1.7);
            draw(&arc(0.36, 0.64, 0.56, 0.02, 0.16), 0.7);
        }
        // Straight ahead, and what it goes into.
        Sign::Stab => {
            draw(&[(0.30, 0.50), (0.78, 0.50)], 2.2);
            draw(&[(0.68, 0.42), (0.82, 0.50), (0.68, 0.58)], 1.1);
            draw(&[(0.28, 0.32), (0.28, 0.68)], 1.4);
            draw(&[(0.26, 0.50), (0.10, 0.50)], 1.7);
            draw(&[(0.92, 0.24), (0.92, 0.76)], 1.0);
        }
        Sign::Lock => {
            draw(
                &[(0.20, 0.44), (0.80, 0.44), (0.80, 0.88), (0.20, 0.88), (0.20, 0.44)],
                1.5,
            );
            draw(
                &[
                    (0.31, 0.44),
                    (0.31, 0.28),
                    (0.38, 0.16),
                    (0.50, 0.11),
                    (0.62, 0.16),
                    (0.69, 0.28),
                    (0.69, 0.44),
                ],
                1.5,
            );
            draw(&[(0.50, 0.60), (0.50, 0.74)], 2.4);
        }
        Sign::Bars => {
            draw(&[(0.12, 0.14), (0.88, 0.14)], 1.6);
            draw(&[(0.12, 0.86), (0.88, 0.86)], 1.6);
            for x in [0.22, 0.41, 0.60, 0.79] {
                draw(&[(x, 0.14), (x, 0.86)], 1.4);
            }
            draw(&[(0.12, 0.50), (0.88, 0.50)], 1.1);
        }
        Sign::Banner => {
            draw(&[(0.22, 0.08), (0.22, 0.94)], 1.6);
            draw(
                &[
                    (0.22, 0.14),
                    (0.48, 0.19),
                    (0.84, 0.13),
                    (0.68, 0.34),
                    (0.84, 0.56),
                    (0.48, 0.61),
                    (0.22, 0.56),
                ],
                1.3,
            );
            draw(&[(0.34, 0.37), (0.58, 0.37)], 2.0);
        }
        Sign::Shield => {
            draw(
                &[
                    (0.18, 0.18),
                    (0.50, 0.12),
                    (0.82, 0.18),
                    (0.80, 0.50),
                    (0.68, 0.74),
                    (0.50, 0.90),
                    (0.32, 0.74),
                    (0.20, 0.50),
                    (0.18, 0.18),
                ],
                1.3,
            );
            draw(&[(0.50, 0.26), (0.50, 0.74)], 0.9);
            draw(&[(0.30, 0.42), (0.70, 0.42)], 0.9);
        }
        Sign::Heart => {
            let side = |k: f32| {
                [
                    (0.50, 0.32),
                    (0.50 + 0.12 * k, 0.19),
                    (0.50 + 0.27 * k, 0.17),
                    (0.50 + 0.38 * k, 0.29),
                    (0.50 + 0.37 * k, 0.45),
                    (0.50 + 0.22 * k, 0.65),
                    (0.50, 0.85),
                ]
            };
            draw(&side(1.), 1.5);
            draw(&side(-1.), 1.5);
            for (y, far) in [(0.33, 0.24), (0.44, 0.24), (0.55, 0.16), (0.66, 0.08)] {
                draw(&[(0.5 - far, y), (0.5 + far, y)], 2.6);
            }
        }
        Sign::Threat => {
            let mut bubble = arc(0.50, 0.43, 0.38, 0.32, 1.20);
            for (k, p) in bubble.iter_mut().enumerate() {
                // With points all round.
                let far = if k % 2 == 0 { 1.12 } else { 0.86 };
                *p = (0.5 + (p.0 - 0.5) * far, 0.43 + (p.1 - 0.43) * far * 0.86);
            }
            bubble.extend([(0.34, 0.92), bubble[0]]);
            draw(&bubble, 1.);
            draw(&[(0.50, 0.24), (0.50, 0.46)], 2.2);
            draw(&[(0.50, 0.60), (0.50, 0.61)], 2.2);
        }
        Sign::Cross => {
            draw(&[(0.20, 0.20), (0.80, 0.80)], 1.6);
            draw(&[(0.80, 0.20), (0.20, 0.80)], 1.6);
        }
        Sign::Arrow => {
            draw(&[(0.12, 0.50), (0.84, 0.50)], 1.5);
            draw(&[(0.58, 0.24), (0.86, 0.50), (0.58, 0.76)], 1.5);
        }
        Sign::Grid => {
            for (x, y) in [(0.16, 0.16), (0.56, 0.16), (0.16, 0.56), (0.56, 0.56)] {
                let far = 0.28;
                draw(
                    &[
                        (x, y),
                        (x + far, y),
                        (x + far, y + far),
                        (x, y + far),
                        (x, y),
                    ],
                    1.,
                );
            }
        }
        Sign::Sun => {
            draw(&arc(0.5, 0.5, 0.19, 0., 1.), 1.2);
            for k in 0..8 {
                let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                draw(
                    &[
                        (0.5 + 0.29 * c, 0.5 + 0.29 * s),
                        (0.5 + 0.42 * c, 0.5 + 0.42 * s),
                    ],
                    1.,
                );
            }
        }
        Sign::Cloud => draw(&cloud(0.48), 1.1),
        Sign::Rain | Sign::Snow => {
            draw(&cloud(0.34), 1.);
            for x in [0.32, 0.50, 0.68] {
                if sign == Sign::Rain {
                    draw(&[(x + 0.03, 0.64), (x - 0.05, 0.86)], 1.);
                } else {
                    draw(&[(x, 0.68), (x, 0.69)], 1.8);
                    draw(&[(x - 0.09, 0.85), (x - 0.09, 0.86)], 1.8);
                }
            }
        }
        Sign::Talk => {
            let mut bubble = arc(0.50, 0.43, 0.36, 0.32, 1.20);
            for p in &mut bubble {
                p.1 = 0.43 + (p.1 - 0.43) * 0.82;
            }
            bubble.extend([(0.36, 0.90), bubble[0]]);
            draw(&bubble, 1.);
            for x in [0.34, 0.50, 0.66] {
                draw(&[(x, 0.43), (x, 0.44)], 1.9);
            }
        }
        Sign::Sound | Sign::Mute => {
            draw(
                &[
                    (0.12, 0.38),
                    (0.28, 0.38),
                    (0.50, 0.18),
                    (0.50, 0.82),
                    (0.28, 0.62),
                    (0.12, 0.62),
                    (0.12, 0.38),
                ],
                1.,
            );
            if sign == Sign::Sound {
                draw(&arc(0.48, 0.5, 0.20, -0.13, 0.13), 0.9);
                draw(&arc(0.48, 0.5, 0.36, -0.13, 0.13), 0.9);
            } else {
                draw(&[(0.64, 0.38), (0.88, 0.62)], 1.);
                draw(&[(0.88, 0.38), (0.64, 0.62)], 1.);
            }
        }
    }
    c
}

/// Red, green, blue and coverage of a piece that is so many pixels big.
pub fn piece(age: Age, piece: Piece, w: usize, h: usize) -> Vec<u8> {
    let small = matches!(piece, Piece::Note | Piece::Board);
    let fold = match piece {
        Piece::Sheet { fold } if fold > 0 => Some(f32::from(fold) / 100.),
        _ => None,
    };
    match (piece, age) {
        (Piece::Button, _) => button(age),
        (Piece::Slot, _) => slot(age),
        (Piece::Grain, _) => grain(age),
        (Piece::Sign(s), _) => sign(age, s),
        (_, Age::Stone) => slab(w, h, small),
        (_, Age::Classical) => scroll(w, h, small),
        (_, Age::Medieval) => book(w, h, fold, small),
    }
    .bytes()
}
