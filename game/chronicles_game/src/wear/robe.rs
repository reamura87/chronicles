//! Clothes of the classical and the medieval age: a gown or a tunic that is
//! one piece from the neck to its hem, and what goes over it.
use super::*;
use chronicles_mind::era::Era;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sleeve {
    /// Down to that height of an arm that hangs.
    To(f32),
    /// None, and so much of the shoulder is covered.
    Bare(f32),
}

/// What is worn over it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Nothing,
    /// A long cloth over the left shoulder and round to the right hip, half
    /// as wide as this.
    Mantle(f32),
    /// A cape round the shoulders, with a hood that is thrown back.
    Cape {
        hood: bool,
    },
    /// The upper edge of the gown, folded over down to the waist.
    Overfold,
    /// Cut out wide at the sides, so that the gown shows.
    Surcoat,
    /// Of leather, without sleeves.
    Jerkin,
    Apron,
}

/// How a gown or a tunic is cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Robe {
    neck: [f32; 3],
    sleeve: Sleeve,
    hem: f32,
    flare: f32,
    /// Folds all the way round, and how deep they are.
    folds: f32,
    deep: f32,
    over: Over,
    /// Of undyed cloth, with the colour in what goes over it.
    pale: bool,
    /// A woven border at the hem.
    border: f32,
    hose: bool,
    /// A leather belt with a buckle, or a cord.
    belt: bool,
    /// Brocade and gold, for those who rule.
    rich: bool,
    /// What is woven into it, and how broad its borders are.
    motif: Motif,
    band: f32,
}

const LINEN: Robe = Robe {
    neck: [0.080, 1.390, 1.430],
    sleeve: Sleeve::To(1.165),
    hem: 0.200,
    flare: 0.050,
    folds: 38.,
    deep: 0.0085,
    over: Over::Nothing,
    pale: true,
    border: 0.030,
    hose: false,
    belt: false,
    rich: false,
    motif: Motif::Plain,
    band: 0.,
};
const WOOL: Robe = Robe {
    neck: [0.068, 1.402, 1.438],
    sleeve: Sleeve::To(0.872),
    hem: 0.190,
    flare: 0.078,
    folds: 13.,
    deep: 0.0135,
    over: Over::Nothing,
    pale: false,
    border: 0.,
    hose: false,
    belt: false,
    rich: false,
    motif: Motif::Plain,
    band: 0.,
};

const CHITON: Robe = Robe {
    neck: [0.088, 1.372, 1.412],
    sleeve: Sleeve::Bare(0.36),
    ..LINEN
};
const STOLA: Robe = Robe {
    over: Over::Mantle(0.056),
    ..LINEN
};
const PEPLOS: Robe = Robe {
    neck: [0.088, 1.372, 1.412],
    sleeve: Sleeve::Bare(0.38),
    over: Over::Overfold,
    pale: false,
    ..LINEN
};
const PALLA: Robe = Robe {
    sleeve: Sleeve::To(1.060),
    over: Over::Mantle(0.086),
    pale: false,
    ..LINEN
};
const TUNICA: Robe = Robe {
    hem: 0.520,
    flare: 0.040,
    folds: 24.,
    ..LINEN
};
const TOGA: Robe = Robe {
    hem: 0.250,
    over: Over::Mantle(0.088),
    border: 0.036,
    ..LINEN
};
const CHLAMYS: Robe = Robe {
    over: Over::Cape { hood: false },
    ..TUNICA
};
const WORKER: Robe = Robe {
    neck: [0.086, 1.375, 1.415],
    sleeve: Sleeve::Bare(0.40),
    hem: 0.580,
    pale: false,
    border: 0.,
    belt: true,
    ..TUNICA
};

const KIRTLE: Robe = WOOL;
const APRON: Robe = Robe {
    sleeve: Sleeve::To(1.000),
    over: Over::Apron,
    ..WOOL
};
const SURCOAT: Robe = Robe {
    over: Over::Surcoat,
    border: 0.026,
    ..WOOL
};
const HOODED: Robe = Robe {
    over: Over::Cape { hood: true },
    ..WOOL
};
const COTE: Robe = Robe {
    hem: 0.430,
    flare: 0.055,
    folds: 11.,
    deep: 0.0105,
    hose: true,
    belt: true,
    ..WOOL
};
const COWLED: Robe = Robe {
    over: Over::Cape { hood: true },
    ..COTE
};
const TABARD: Robe = Robe {
    over: Over::Surcoat,
    border: 0.024,
    ..COTE
};
const JERKIN: Robe = Robe {
    over: Over::Jerkin,
    pale: true,
    hem: 0.640,
    ..COTE
};

/// What they wear at court.
const GOWN: Robe = Robe {
    sleeve: Sleeve::To(0.862),
    flare: 0.105,
    folds: 16.,
    deep: 0.0150,
    over: Over::Cape { hood: false },
    border: 0.050,
    rich: true,
    ..WOOL
};
const MAJESTY: Robe = Robe {
    hem: 0.215,
    flare: 0.070,
    folds: 14.,
    over: Over::Cape { hood: false },
    border: 0.046,
    belt: true,
    rich: true,
    ..WOOL
};
const PURPLE: Robe = Robe {
    border: 0.050,
    rich: true,
    ..TOGA
};
const REGINA: Robe = Robe {
    border: 0.046,
    rich: true,
    ..PALLA
};

/// Tyrian purple, crimson, royal blue, emerald and wine, each with ermine or
/// silk and with gold.
pub(super) const COURT: [[u32; 3]; 5] = [
    [0x5b2167, 0xf4ecdc, 0xc89a3c],
    [0x9b1c2b, 0xf4ecdc, 0xc89a3c],
    [0x24418c, 0xf2ecdf, 0xc6a04a],
    [0x1f6246, 0xf3ebd8, 0xc89a3c],
    [0x6d1f3a, 0xf4ecdc, 0xc6a04a],
];

impl Robe {
    /// What those who rule wear.
    pub fn court(p: Profile) -> Option<Self> {
        if p.noble == 0 {
            return None;
        }
        match (p.era, p.broad) {
            (Era::Medieval, false) => Some(GOWN),
            (Era::Medieval, true) => Some(MAJESTY),
            (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, false) => Some(REGINA),
            (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, true) => Some(PURPLE),
            _ => None,
        }
    }

    /// The same with what is woven into it and sewn on it. Whoever rules has
    /// gold; of the others some have a border, and fewer have more.
    pub fn adorned(self, p: Profile) -> Self {
        let draw = |key| chronicles_motion::math::unit(p.seed ^ 0xC107, key);
        let wool = self.wool();
        let (motif, band) = if self.rich && wool {
            (Motif::Gold, 0.052)
        } else if self.rich {
            (Motif::Key, 0.052)
        } else if p.arms > 0 {
            (Motif::Edged, 0.024)
        } else if !wool {
            (
                if draw(1) < 0.75 {
                    Motif::Key
                } else {
                    Motif::Edged
                },
                0.032,
            )
        } else {
            match draw(1) {
                x if x < 0.06 => (Motif::Plain, 0.),
                x if x < 0.40 => (Motif::Edged, 0.028),
                x if x < 0.70 => (Motif::Zigzag, 0.036),
                _ => (Motif::Rings, 0.040),
            }
        };
        let fine = matches!(motif, Motif::Zigzag | Motif::Rings | Motif::Gold);
        Self {
            motif,
            band,
            border: if wool && band > 0. { 0. } else { self.border },
            belt: self.belt || fine && self.over != Over::Apron,
            ..self
        }
    }

    /// Whether the belt is set with metal.
    pub fn studs(&self) -> bool {
        self.belt && self.band > 0.030
    }

    /// What those in arms wear over their iron, women and men alike.
    pub fn arms(p: Profile) -> Option<Self> {
        if p.arms == 0 || p.noble > 0 {
            return None;
        }
        match p.era {
            Era::Medieval => Some(TABARD),
            Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical => Some(CHLAMYS),
            _ => None,
        }
    }

    /// What people of `era` wear, for a woman or a man. Later eras have the
    /// clothes of our own days.
    pub fn of(era: Era, broad: bool, pick: usize) -> Option<Self> {
        let all = match (era, broad) {
            (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, false) => {
                [CHITON, STOLA, PEPLOS, PALLA]
            }
            (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, true) => {
                [TUNICA, TOGA, CHLAMYS, WORKER]
            }
            (Era::Medieval, false) => [KIRTLE, APRON, SURCOAT, HOODED],
            (Era::Medieval, true) => [COTE, COWLED, TABARD, JERKIN],
            _ => return None,
        };
        Some(all[pick])
    }

    pub fn dyes(era: Era) -> [[u32; 3]; 5] {
        if era == Era::Medieval {
            // Woad, madder, weld over woad, walnut and mustard, each with
            // unbleached cloth and what is worn over it.
            [
                [0x2f527c, 0xdccdb0, 0x5b3022],
                [0x8a2f27, 0xe0d2b6, 0x2d3f50],
                [0x4a6238, 0xd9ccae, 0x663f22],
                [0x6b452b, 0xdfd1b8, 0x274736],
                [0xad7d2d, 0xe3d5ba, 0x542436],
            ]
        } else {
            // Ochre, madder, sea blue, olive and saffron, with bleached
            // linen and the dye of the borders.
            [
                [0xc48a52, 0xf0e8d8, 0x7a3040],
                [0xb2594a, 0xf2ebdd, 0x4c2f55],
                [0x6d97a8, 0xefe9dc, 0x2f4a66],
                [0x96a071, 0xf1eada, 0x5c4a2a],
                [0xd8a94e, 0xf3ecdc, 0x7d2f33],
            ]
        }
    }

    pub fn hem(&self) -> [f32; 2] {
        [self.hem, self.flare]
    }

    pub fn belt(&self) -> bool {
        self.belt
    }

    pub fn hose(&self) -> bool {
        self.hose
    }

    fn wool(&self) -> bool {
        self.neck == WOOL.neck
    }

    pub fn code(&self) -> f32 {
        let cloth = if self.rich {
            Fabric::Brocade
        } else if self.wool() {
            Fabric::Wool
        } else {
            Fabric::Cotton
        };
        cloth.woven(self.motif, self.band)
    }

    /// The cloth of what goes over it, and that of a hood.
    fn over_code(&self) -> f32 {
        match self.over {
            Over::Cape { .. } if self.rich && self.wool() => Fabric::Wool.woven(Motif::Ermine, 0.),
            // The gown has the pattern, and what covers it is plain.
            _ if self.wool() && !self.rich && self.band > 0. => {
                Fabric::Wool.woven(Motif::Edged, self.band)
            }
            _ => self.code(),
        }
    }

    /// The colours of the gown, of what goes over it, and of the borders.
    fn colours(&self, d: &Dyes) -> [Vec3; 3] {
        let body = if self.pale { d.light } else { d.main };
        let over = match self.over {
            Over::Jerkin => d.leather * 0.85,
            Over::Apron => d.light,
            Over::Overfold => d.main,
            // Ermine round the shoulders.
            Over::Cape { .. } if self.rich => d.light,
            _ if self.pale => d.main,
            _ if self.wool() => d.dark,
            _ => d.light,
        };
        [body, over, d.dark]
    }

    /// How far a place is inside the upper part, above the waist.
    pub(super) fn top(&self, a: &At) -> f32 {
        let [wide, front, back] = self.neck;
        let neck = neckline(a, wide, front, back);
        match self.sleeve {
            Sleeve::To(y) if a.arm > 0.5 => neck.min(a.y - y),
            Sleeve::To(_) => neck,
            Sleeve::Bare(share) => neck.min(armhole(a, share)),
        }
    }

    pub(super) fn sew(&self, s: &Skin, m: &mut Paint, p: Profile, d: &Dyes, low: f32) {
        let [body, over, border] = self.colours(d);
        let code = self.code();
        let waist = |a: &At| if a.arm > 0.5 { 1. } else { a.y - low };
        let end = match self.sleeve {
            Sleeve::To(y) => y,
            Sleeve::Bare(_) => 1.30,
        };
        let stripes = self.border > 0. && self.pale && self.over == Over::Nothing;
        s.sew(
            m,
            &Cut {
                on: &|a| self.top(a).min(waist(a)),
                ease: &|a| {
                    // Many small folds that run down from the shoulders.
                    let fine = (a.p.x * 260. + 1.5 * wave(a.p, 3.)).sin();
                    let trunk = 1. - ramp(a.arm / 0.4);
                    let linen = if self.wool() { 0. } else { 0.0016 };
                    0.9 * loose(a, end) + linen * trunk * fine
                },
                taut: 14,
                dye: &|a| {
                    let trunk = 1. - ramp(a.arm / 0.3);
                    let line = bell((a.x - 0.078) / 0.0085).powi(2) * trunk;
                    let line = if stripes { line } else { 0. };
                    let cuff =
                        bell((a.y - end - 0.012) / 0.009).powi(2) * ramp((a.arm - 0.5) / 0.1);
                    let cuff = if self.border > 0. { cuff } else { 0. };
                    let fold = 0.96 + 0.04 * (a.p.x * 260. + 1.5 * wave(a.p, 3.)).sin();
                    body.lerp(border, line.max(cuff).min(1.)) * fold
                },
                code,
                thick: 0.006,
            },
        );
        self.sew_over(s, m, [over, border], low);
        if self.hose {
            trousers(s, m, p, d.dark.lerp(d.leather, 0.35), Fabric::Knit);
        } else {
            shorts(s, m, d.light * 0.7);
        }
    }

    fn sew_over(&self, s: &Skin, m: &mut Paint, [dye, border]: [Vec3; 2], low: f32) {
        let code = self.over_code();
        // What is worn over it goes round the shirt where that hangs over the
        // belt, and is never cut by it.
        let end = match self.sleeve {
            Sleeve::To(y) => y,
            Sleeve::Bare(_) => 1.30,
        };
        let above = |a: &At, ease: f32| {
            let trunk = 1. - ramp(a.arm / 0.4);
            ease.max((0.9 * loose(a, end) + 0.0036) * trunk)
        };
        let mut lay = |on: &dyn Fn(&At) -> f32,
                       ease: &dyn Fn(&At) -> f32,
                       dye: &dyn Fn(&At) -> Vec3,
                       code: f32| {
            let cut = Cut {
                on,
                ease,
                taut: 12,
                dye,
                code,
                thick: 0.008,
            };
            s.sew(m, &cut);
        };
        match self.over {
            Over::Nothing | Over::Apron => {}
            Over::Mantle(half) => {
                let off = |a: &At| 0.844 * a.p.x - 0.535 * (a.y - 1.255);
                // Its folds gather towards the shoulder.
                let fold = |a: &At| (off(a) * 230. + 1.3 * wave(a.p, 4.)).sin();
                lay(
                    &|a| {
                        let neck = neckline(a, 0.062, 1.425, 1.448);
                        (half - off(a).abs())
                            .min(neck)
                            .min(armhole(a, 0.55))
                            .min(a.y - low)
                    },
                    &|a| above(a, 0.0165 + 0.0042 * fold(a)),
                    &|a| {
                        let edge = bell((half - 0.012 - off(a).abs()) / 0.007);
                        dye.lerp(border, edge * 0.9) * (0.93 + 0.08 * fold(a))
                    },
                    code,
                );
            }
            Over::Cape { hood } => {
                let ends = |a: &At| 1.262 + 0.030 * ramp(a.p.z / 0.06);
                let fold = |a: &At| {
                    let round = a.p.x.atan2(a.p.z + 0.02);
                    (round * 11. + wave(a.p, 2.)).sin() * ramp((1.42 - a.y) / 0.10)
                };
                lay(
                    &|a| neckline(a, 0.060, 1.424, 1.446).min(a.y - ends(a)),
                    &|a| 0.0160 + 0.0045 * fold(a),
                    &|a| {
                        let edge = bell((a.y - ends(a) - 0.012) / 0.007);
                        dye.lerp(border, 0.6 * edge) * (0.93 + 0.08 * fold(a))
                    },
                    code,
                );
                if hood {
                    cowl(s, m, dye * 0.92, Fabric::Wool.code(Fabric::Wool, 0.));
                } else {
                    button(s, m, 1.398, 0.013, 0.021, tone(0xc9a45c));
                }
            }
            Over::Overfold => {
                let fold = |a: &At| (a.p.x * 200. + 1.2 * wave(a.p, 6.)).sin();
                lay(
                    &|a| {
                        self.top(a)
                            .min(a.y - 1.140 - 0.004 * fold(a))
                            .min(armhole(a, 0.36))
                    },
                    &|a| {
                        let free = ramp((1.27 - a.y) / 0.12);
                        0.0135 + (0.006 + 0.0045 * fold(a)) * free
                    },
                    &|a| {
                        let edge = bell((a.y - 1.156) / 0.007);
                        dye.lerp(border, 0.85 * edge) * (0.94 + 0.06 * fold(a))
                    },
                    code,
                );
            }
            Over::Surcoat => lay(
                &|a| {
                    let wide = 0.088 + 0.050 * ramp((1.20 - a.y) / 0.14);
                    neckline(a, 0.082, 1.372, 1.418)
                        .min(wide.max(0.150 * ramp((a.y - 1.36) / 0.06)) - a.x)
                        .min(armhole(a, 0.40))
                        .min(a.y - low)
                },
                &|a| above(a, 0.0150 + 0.002 * wave(a.p, 5.)),
                &|a| {
                    let edge = bell((neckline(a, 0.082, 1.372, 1.418) - 0.009) / 0.006);
                    let middle = bell(a.x / 0.0012) * ramp(a.p.z / 0.04);
                    dye.lerp(border * 1.6, 0.6 * edge) * (1. - 0.15 * middle)
                },
                code,
            ),
            Over::Jerkin => lay(
                &|a| {
                    let gap = if a.p.z > 0.02 { a.x - 0.007 } else { 1. };
                    neckline(a, 0.082, 1.350, 1.418)
                        .min(armhole(a, 0.36))
                        .min(gap)
                        .min(a.y - low)
                },
                &|a| above(a, 0.0155 + 0.002 * wave(a.p, 8.)),
                &|a| {
                    // Laced down the front.
                    let hole = bell((a.x - 0.017) / 0.0035) * ramp(a.p.z / 0.03);
                    let hole = hole * bell(((a.y * 32.).fract() - 0.5) / 0.16);
                    dye * (0.92 + 0.10 * wave(a.p * 1.6, 3.)) * (1. - 0.6 * hole)
                },
                Fabric::Leather.code(Fabric::Leather, 0.),
            ),
        }
    }

    /// How far the cloth of the skirt stands out at the angle `a`, `down`
    /// from the belt.
    pub fn fold(&self, a: f32, down: f32) -> f32 {
        let wide = (a * self.folds + 1.2 * (a * 3.).sin() + 0.5 * (a * 7.).cos()).sin();
        let small = (a * (self.folds + 17.) + (a * 5.).cos()).sin();
        // Cloth folds round and narrow outside, wide and flat inside.
        let wide = wide - 0.25 * wide * wide;
        self.deep * down.powf(0.6) * wide + 0.0016 * (1. - 0.5 * down) * small
    }

    /// Its colour there, `high` metres over the hem.
    pub(super) fn hang(&self, d: &Dyes, a: f32, high: f32, down: f32) -> Vec3 {
        let [body, over, border] = self.colours(d);
        let whole = matches!(self.over, Over::Surcoat) || !self.rich && self.over == TOGA.over;
        let main = if whole { over } else { body };
        let front = (a + PI).rem_euclid(TAU) - PI;
        if self.over == Over::Apron && front.abs() < 0.78 && high > 0.085 {
            let edge = bell((front.abs() - 0.75) / 0.02).max(bell((high - 0.092) / 0.006));
            return over * (1. - 0.22 * edge);
        }
        let side = high < self.border + 0.012 && high > 0.012;
        let line = self.pale && self.over == Over::Nothing;
        let line = line && (front.abs() - 0.62).abs() < 0.045 && down > 0.01;
        if self.border > 0. && (side || line) {
            border
        } else {
            main
        }
    }
}

/// A hood that lies on the back: a roll of cloth round the neck, thick
/// behind.
fn cowl(s: &Skin, m: &mut Paint, dye: Vec3, code: f32) {
    const AXIS: f32 = -0.012;
    const STEPS: usize = 40;
    let turn = |i: usize| TAU * i as f32 / STEPS as f32;
    let edge = s.edge(AXIS, [0.066, 1.412, 1.440], 0.);
    let foot: Vec<(f32, f32)> = (0..=STEPS).map(|i| edge(turn(i))).collect();
    let first = m.xyz.len();
    sheet(m, [STEPS, 14], code, |u, v| {
        let i = (u * STEPS as f32).round() as usize;
        let (a, (r, y)) = (turn(i), foot[i]);
        let behind = ramp((0.35 - a.cos()) / 1.3);
        let (q, c) = (TAU * v).sin_cos();
        let (thick, tall) = (0.0090 + 0.0140 * behind, 0.0110 + 0.0230 * behind);
        let crease = 1. + 0.10 * (a * 9. + 5. * v).sin();
        let r = r + 0.015 + thick * (1. + c * crease);
        let y = y + 0.004 - 0.020 * behind + tall * q * crease;
        let shade = 0.80 + 0.16 * q + 0.10 * (a * 9. + 5. * v).sin();
        (
            Vec3::new(r * a.sin(), y, AXIS + r * a.cos()),
            dye * shade,
            1.,
        )
    });
    lie(s, m, first);
}

/// The colours of the town, and of whoever comes against it.
pub(super) const ARMS: [[u32; 3]; 2] = [
    [0x8e2430, 0xb9b4a6, 0x3a3f46],
    [0x2c4a36, 0xa9a182, 0x33302a],
];

/// Iron over the head: a skull with a rim and a bar before the nose, or the
/// bronze one of a legion with its crest. Whoever leads wears more of it.
pub(super) fn helmet(s: &Skin, m: &mut Paint, p: Profile) {
    let top = s.at.iter().map(|a| a.y).fold(0., f32::max);
    let foot = top - 0.098;
    let near =
        s.at.iter()
            .filter(|a| (a.y - foot - 0.02).abs() < 0.016 && a.x < 0.12);
    let (mut wide, mut front, mut back) = (0.070_f32, f32::MIN, f32::MAX);
    for a in near {
        wide = wide.max(a.x);
        front = front.max(a.p.z);
        back = back.min(a.p.z);
    }
    if front <= back {
        return;
    }
    let axis = (front + back) * 0.5;
    let (rx, rz) = (wide + 0.026, (front - back) * 0.5 + 0.024);
    let legion = p.era != Era::Medieval;
    let leads = p.arms % 4 >= 2;
    let metal = if legion {
        tone(0x9a6c34)
    } else {
        tone(0x565d66)
    };
    let trim = if legion || leads {
        tone(0xa87e38)
    } else {
        metal * 0.72
    };
    let dye = tone(ARMS[usize::from(p.arms > 4)][0]);
    let first = m.xyz.len();
    let iron = Fabric::Satin.code(Fabric::Satin, 0.);
    let high = if legion { 0.044 } else { 0.062 };
    // How far down it reaches: over the ears and the neck, not over the eyes.
    let low = |a: f32| {
        let front = ramp((a.cos() - 0.30) / 0.45);
        foot + 0.040 * front
            - if legion {
                0.034 * ramp((-a.cos() - 0.1) / 0.5)
            } else {
                0.012
            }
    };
    sheet(m, [56, 16], iron, |u, v| {
        let a = TAU * u;
        let rim = low(a);
        let (y, r) = if v < 0.16 {
            // Turned over at the edge, so that one sees no cut.
            let t = v / 0.16;
            (
                rim + 0.010 * t,
                1.0 + 0.05 * (std::f32::consts::PI * t).sin(),
            )
        } else {
            let t = (v - 0.16) / 0.84;
            let (sin, cos) = (t * std::f32::consts::FRAC_PI_2).sin_cos();
            // Pointed for a knight, round for a legion.
            let r = if legion {
                cos
            } else {
                cos * 0.72 + (1. - t) * 0.28
            };
            (rim + 0.010 + (top + high - rim - 0.010) * sin, r)
        };
        let ridge = !legion && (a * 2.).sin().abs() < 0.06;
        let at = Vec3::new(rx * r * a.sin(), y, axis + rz * r * a.cos());
        (at, if v < 0.16 || ridge { trim } else { metal }, 1.)
    });
    if legion {
        // The crest: from ear to ear for whoever leads, else front to back.
        sheet(m, [28, 8], Fabric::Wool.code(Fabric::Wool, 0.), |u, v| {
            let a = (u - 0.5) * 2.5;
            let round = TAU * v;
            let out = 0.028 + 0.028 * (0.5 - 0.5 * round.cos());
            let thick = 0.011 * round.sin();
            let bow = Vec2::new(a.sin(), a.cos());
            let (along, up) = ((rz + out - 0.006) * bow.x, (high + 0.075 + out) * bow.y);
            let y = top - 0.075 + up;
            let hair = 0.86 + 0.14 * (a * 60.).sin();
            let at = if leads {
                Vec3::new(along, y, axis + thick)
            } else {
                Vec3::new(thick, y, axis + along)
            };
            (at, dye * hair, 1.)
        });
    } else {
        // The bar before the nose.
        sheet(m, [6, 10], iron, |u, v| {
            let side = (u - 0.5) * 0.021 * (1. - 0.25 * v);
            let y = foot + 0.046 - 0.054 * v;
            let bends = 0.004 * (1. - (2. * u - 1.).powi(2));
            (
                Vec3::new(side, y, axis + rz + 0.004 + bends + 0.004 * v),
                trim,
                1.,
            )
        });
        if leads {
            // A band of the town's colour round it.
            sheet(m, [48, 6], Fabric::Wool.code(Fabric::Wool, 0.), |u, v| {
                let a = TAU * u;
                let (q, c) = (TAU * v).sin_cos();
                let y = low(a) + 0.020 + 0.0055 * q;
                let r = 0.002 + 0.0050 * c;
                (
                    Vec3::new((rx + r) * a.sin(), y, axis + (rz + r) * a.cos()),
                    dye * (0.85 + 0.15 * (a * 22. + 6. * v).sin()),
                    1.,
                )
            });
        }
    }
    let skull =
        s.at.iter()
            .zip(&s.m.blend)
            .filter(|(a, _)| a.y > top - 0.03);
    let skull = skull.map(|(a, b)| (a.p, *b));
    let blend = chronicles_motion::skin::under(skull, Vec3::new(0., top, axis), 0.030);
    m.blend
        .resize(first.max(m.blend.len()) + m.xyz.len() - first, blend);
}

/// Gold round the head: a crown with points and stones for whoever rules, a
/// plain ring with one stone for the others, a wreath in the classical age.
pub(super) fn crown(s: &Skin, m: &mut Paint, p: Profile) {
    let top = s.at.iter().map(|a| a.y).fold(0., f32::max);
    let foot = top - 0.070;
    let near =
        s.at.iter()
            .filter(|a| (a.y - foot).abs() < 0.014 && a.x < 0.12);
    let (mut wide, mut front, mut back) = (0.070_f32, f32::MIN, f32::MAX);
    for a in near {
        wide = wide.max(a.x);
        front = front.max(a.p.z);
        back = back.min(a.p.z);
    }
    if front <= back {
        return;
    }
    let axis = (front + back) * 0.5;
    // Over the hair.
    let (rx, rz) = (wide + 0.031, (front - back) * 0.5 + 0.029);
    let (rules, wreath) = (p.noble > 1, p.era != Era::Medieval);
    let gold = tone(0xf0bf4a);
    let gem = [tone(0xa3142a), tone(0x1d3f9e), tone(0x17704a)][(p.seed % 3) as usize];
    let first = m.xyz.len();
    const ROUND: usize = 160;
    // Metal is dark in the shade; gold has to shine there too.
    let shine = Fabric::Satin.code(Fabric::Satin, 0.);
    sheet(m, [ROUND, 12], shine, |u, v| {
        let a = TAU * u;
        let (q, c) = (TAU * v).sin_cos();
        let up = 0.5 - 0.5 * (TAU * v).cos();
        let front = ramp((a.cos() - 0.2) / 0.8);
        let (high, thick, out, dye) = if wreath {
            // Leaves that lie one over the other, open at the back.
            let leaf = (a * 15.).sin().abs();
            let gap = ramp((a.cos() + 0.97) / 0.10);
            (0.010 + 0.020 * leaf * gap, 0.0030, 0.004 * leaf, gold)
        } else if rules {
            let points = (a * 4.).cos().abs().powf(2.2);
            let stone = (a * 4.).sin().abs() < 0.24 || (a * 4.).cos().abs() < 0.24;
            let mid = (0.10..0.26).contains(&v);
            (
                0.026 + 0.034 * points,
                0.0034,
                0.006 * points,
                if stone && mid { gem } else { gold },
            )
        } else {
            let stone = front > 0.97 && v < 0.5;
            (
                0.011 + 0.012 * front.powi(6),
                0.0028,
                0.,
                if stone { gem } else { gold },
            )
        };
        let _ = q;
        let off = thick * c + out * up;
        let p = Vec3::new(
            (rx + off) * a.sin(),
            // A little higher over the forehead.
            foot + high * up + 0.012 * a.cos(),
            axis + (rz + off) * a.cos(),
        );
        (p, dye, 1.)
    });
    let skull =
        s.at.iter()
            .zip(&s.m.blend)
            .filter(|(a, _)| a.y > top - 0.03);
    let skull = skull.map(|(a, b)| (a.p, *b));
    let blend = chronicles_motion::skin::under(skull, Vec3::new(0., top, axis), 0.030);
    m.blend
        .resize(first.max(m.blend.len()) + m.xyz.len() - first, blend);
}
