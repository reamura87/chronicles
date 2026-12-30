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
    /// A broad collar of fur.
    Fur,
    /// A cloth round the shoulders, with a point at the back.
    Shawl,
    /// Iron or bronze over the chest.
    Plate,
    /// Rings of iron: to the elbows, or to the wrists and down the thighs.
    Mail {
        long: bool,
    },
    /// Many layers of linen, sewn through in rows.
    Quilt,
    /// Small plates under cloth, held by rows of rivets.
    Brigandine,
    /// Leaves of metal, one over the other.
    Scale,
    /// Upright strips that are laced together.
    Lamellar,
    /// Leather with studs in it.
    Studs,
    /// Of glued linen, white, with a dyed edge.
    Linen,
    /// The thickest hide there is.
    Hide,
    /// Ribs and long bones on a hide.
    Bone,
    /// Hoops of iron round the trunk and over the shoulders.
    Bands,
    /// The breastplate with all that belongs to it.
    Harness,
    /// A band from the right shoulder to the left hip.
    Sash,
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
    /// Of the wool of the Middle Ages, not of linen.
    wool: bool,
    /// Of something else than both.
    cloth: Option<Fabric>,
    /// Sleeves that open wide at the wrist.
    wide: bool,
    /// Sewn through in long rows.
    quilt: bool,
    /// Worn with boots, not with low shoes.
    boots: bool,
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
    wool: false,
    cloth: None,
    wide: false,
    quilt: false,
    boots: false,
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
    wool: true,
    cloth: None,
    wide: false,
    quilt: false,
    boots: false,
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

/// Somebody else's cloth: not the linen or the wool of the age.
const HIDE: Robe = Robe {
    neck: [0.084, 1.350, 1.400],
    sleeve: Sleeve::Bare(0.38),
    hem: 0.560,
    flare: 0.052,
    folds: 5.,
    deep: 0.0125,
    pale: false,
    border: 0.,
    band: 0.030,
    cloth: Some(Fabric::Leather),
    ..LINEN
};
const OURS: Robe = Robe {
    neck: [0.076, 1.375, 1.422],
    sleeve: Sleeve::To(1.165),
    hem: 0.520,
    flare: 0.070,
    folds: 12.,
    deep: 0.0110,
    border: 0.,
    cloth: Some(Fabric::Cotton),
    boots: true,
    ..WOOL
};

/// A man's: cut straight, over trousers.
const HIS: Robe = Robe {
    neck: [0.072, 1.385, 1.428],
    hem: 0.815,
    flare: 0.022,
    folds: 5.,
    deep: 0.0030,
    hose: true,
    belt: true,
    ..OURS
};

/// Whether people of `era` wear robes and tunics from day to day.
pub(super) fn aged(era: Era) -> bool {
    (Era::BronzeAge..=Era::Medieval).contains(&era)
}

/// Where the skirt they chose ends.
pub(super) fn length(p: Profile) -> Option<f32> {
    let cut = p.piece(profile::SKIRT)?;
    Some([0.660, 0.500, 0.420, 0.320, 0.200, 0.115][cut])
}

impl Robe {
    /// The ready sets that came after the first four of each age.
    pub fn more(era: Era, broad: bool, pick: usize) -> Self {
        const CAPE: Over = Over::Cape { hood: false };
        const HOOD: Over = Over::Cape { hood: true };
        const LONG: Sleeve = Sleeve::To(0.872);
        let all: [Self; 8] = match (era, broad) {
            (Era::Paleolithic, _) => {
                let hem = if broad { 0.640 } else { 0.520 };
                [
                    Robe {
                        sleeve: LONG,
                        hem,
                        over: Over::Fur,
                        hose: true,
                        ..HIDE
                    },
                    Robe {
                        sleeve: Sleeve::To(0.900),
                        hem: 0.420,
                        over: CAPE,
                        hose: broad,
                        ..HIDE
                    },
                    Robe {
                        hem: 0.270,
                        flare: 0.070,
                        over: if broad {
                            Over::Mantle(0.080)
                        } else {
                            Over::Nothing
                        },
                        ..HIDE
                    },
                    Robe {
                        over: Over::Overfold,
                        hem,
                        ..HIDE
                    },
                    Robe {
                        over: CAPE,
                        hem,
                        ..HIDE
                    },
                    Robe {
                        over: HOOD,
                        hose: true,
                        hem,
                        ..HIDE
                    },
                    Robe {
                        over: Over::Shawl,
                        hem: 0.360,
                        ..HIDE
                    },
                    Robe {
                        sleeve: Sleeve::Bare(0.30),
                        hem: 0.690,
                        ..HIDE
                    },
                ]
            }
            (Era::Medieval, true) => [
                Robe {
                    sleeve: Sleeve::To(0.900),
                    wide: true,
                    hem: 0.140,
                    flare: 0.060,
                    folds: 15.,
                    over: Over::Fur,
                    ..COTE
                },
                Robe {
                    hem: 0.300,
                    flare: 0.050,
                    ..COTE
                },
                Robe {
                    hem: 0.620,
                    flare: 0.034,
                    cloth: Some(Fabric::Cotton),
                    quilt: true,
                    ..COTE
                },
                Robe {
                    hem: 0.740,
                    flare: 0.030,
                    cloth: Some(Fabric::Brocade),
                    ..COTE
                },
                Robe {
                    over: Over::Sash,
                    ..COTE
                },
                Robe {
                    sleeve: Sleeve::To(0.900),
                    wide: true,
                    hem: 0.125,
                    flare: 0.052,
                    over: HOOD,
                    belt: false,
                    hose: false,
                    ..COTE
                },
                Robe {
                    over: Over::Plate,
                    hem: 0.560,
                    ..COTE
                },
                Robe {
                    over: Over::Apron,
                    hem: 0.460,
                    ..COTE
                },
            ],
            (Era::Medieval, false) => [
                Robe {
                    sleeve: Sleeve::To(0.900),
                    wide: true,
                    hem: 0.120,
                    flare: 0.100,
                    folds: 16.,
                    over: Over::Fur,
                    belt: true,
                    ..WOOL
                },
                Robe {
                    neck: [0.080, 1.380, 1.425],
                    sleeve: Sleeve::To(0.920),
                    wide: true,
                    hem: 0.150,
                    folds: 22.,
                    deep: 0.0105,
                    belt: true,
                    ..WOOL
                },
                Robe {
                    neck: [0.088, 1.362, 1.415],
                    hem: 0.150,
                    flare: 0.110,
                    folds: 14.,
                    cloth: Some(Fabric::Brocade),
                    belt: true,
                    ..WOOL
                },
                Robe {
                    over: Over::Shawl,
                    ..WOOL
                },
                Robe {
                    over: Over::Jerkin,
                    pale: true,
                    hem: 0.260,
                    ..WOOL
                },
                Robe {
                    sleeve: Sleeve::To(1.075),
                    hem: 0.360,
                    folds: 15.,
                    flare: 0.092,
                    ..WOOL
                },
                Robe { over: CAPE, ..WOOL },
                Robe {
                    sleeve: Sleeve::To(1.000),
                    over: Over::Fur,
                    hem: 0.300,
                    pale: true,
                    ..WOOL
                },
            ],
            (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, true) => [
                Robe {
                    over: Over::Mantle(0.076),
                    hem: 0.180,
                    pale: false,
                    ..TOGA
                },
                Robe {
                    sleeve: LONG,
                    border: 0.055,
                    ..TOGA
                },
                Robe {
                    sleeve: Sleeve::To(0.960),
                    wide: true,
                    hem: 0.360,
                    ..TUNICA
                },
                Robe {
                    over: HOOD,
                    hem: 0.470,
                    ..TUNICA
                },
                Robe {
                    sleeve: LONG,
                    hem: 0.240,
                    pale: false,
                    ..TUNICA
                },
                Robe {
                    sleeve: Sleeve::Bare(0.26),
                    hem: 0.640,
                    belt: true,
                    ..TUNICA
                },
                Robe {
                    over: Over::Plate,
                    hem: 0.560,
                    belt: true,
                    pale: false,
                    ..TUNICA
                },
                Robe {
                    over: Over::Sash,
                    belt: true,
                    ..TUNICA
                },
            ],
            (Era::BronzeAge | Era::IronAge | Era::AxialAge | Era::Classical, false) => [
                Robe {
                    neck: [0.092, 1.368, 1.408],
                    sleeve: Sleeve::To(1.075),
                    wide: true,
                    hem: 0.170,
                    folds: 46.,
                    deep: 0.0075,
                    pale: false,
                    ..LINEN
                },
                Robe {
                    over: Over::Mantle(0.074),
                    pale: false,
                    hem: 0.180,
                    ..CHITON
                },
                Robe {
                    hem: 0.460,
                    flare: 0.044,
                    belt: true,
                    ..CHITON
                },
                Robe {
                    over: Over::Shawl,
                    ..LINEN
                },
                Robe {
                    sleeve: Sleeve::To(1.165),
                    hem: 0.320,
                    belt: true,
                    pale: false,
                    ..LINEN
                },
                Robe {
                    over: CAPE,
                    ..CHITON
                },
                Robe {
                    sleeve: LONG,
                    pale: false,
                    hem: 0.180,
                    ..LINEN
                },
                Robe {
                    over: Over::Sash,
                    sleeve: Sleeve::Bare(0.44),
                    hem: 0.220,
                    ..LINEN
                },
            ],
            (_, true) => [
                Robe {
                    sleeve: LONG,
                    hem: 0.640,
                    ..HIS
                },
                Robe { pale: true, ..HIS },
                Robe {
                    sleeve: LONG,
                    hem: 0.470,
                    flare: 0.036,
                    over: Over::Fur,
                    cloth: Some(Fabric::Wool),
                    ..HIS
                },
                Robe {
                    sleeve: LONG,
                    over: Over::Jerkin,
                    pale: true,
                    ..HIS
                },
                Robe {
                    sleeve: LONG,
                    over: HOOD,
                    hem: 0.790,
                    cloth: Some(Fabric::Knit),
                    ..HIS
                },
                Robe {
                    sleeve: LONG,
                    over: Over::Sash,
                    pale: true,
                    ..HIS
                },
                Robe {
                    over: Over::Apron,
                    hem: 0.600,
                    flare: 0.030,
                    ..HIS
                },
                Robe {
                    sleeve: Sleeve::To(0.920),
                    wide: true,
                    hem: 0.230,
                    flare: 0.046,
                    folds: 8.,
                    deep: 0.0070,
                    cloth: Some(Fabric::Satin),
                    motif: Motif::Gold,
                    band: 0.04,
                    ..HIS
                },
            ],
            (_, false) => [
                Robe {
                    sleeve: Sleeve::Bare(0.30),
                    hem: 0.190,
                    cloth: Some(Fabric::Satin),
                    ..OURS
                },
                Robe {
                    sleeve: Sleeve::Bare(0.26),
                    hem: 0.560,
                    motif: Motif::Flowers,
                    ..OURS
                },
                Robe {
                    over: Over::Shawl,
                    hem: 0.340,
                    ..OURS
                },
                Robe {
                    over: Over::Apron,
                    hem: 0.400,
                    motif: Motif::Checks,
                    ..OURS
                },
                Robe {
                    sleeve: LONG,
                    over: Over::Fur,
                    hem: 0.360,
                    cloth: Some(Fabric::Wool),
                    belt: true,
                    ..OURS
                },
                Robe {
                    hem: 0.700,
                    hose: true,
                    belt: true,
                    ..OURS
                },
                Robe {
                    neck: [0.096, 1.345, 1.395],
                    sleeve: Sleeve::Bare(0.24),
                    hem: 0.140,
                    flare: 0.125,
                    cloth: Some(Fabric::Satin),
                    motif: Motif::Gold,
                    band: 0.048,
                    ..OURS
                },
                Robe {
                    sleeve: LONG,
                    over: HOOD,
                    hem: 0.300,
                    cloth: Some(Fabric::Wool),
                    ..OURS
                },
            ],
        };
        all[pick % 8]
    }

    /// The nearest gown or tunic to clothes that are cut otherwise.
    pub fn like(outfit: Outfit) -> Self {
        let bare = |share| Sleeve::Bare(share);
        match outfit {
            Outfit::Robe(robe) => robe,
            Outfit::Dress => Robe {
                neck: [0.079, 1.332, 1.388],
                sleeve: bare(0.26),
                hem: 0.395,
                flare: 0.082,
                cloth: Some(Fabric::Satin),
                ..OURS
            },
            Outfit::Pleats => Robe {
                sleeve: Sleeve::To(1.232),
                hem: 0.700,
                flare: 0.050,
                folds: 26.,
                pale: true,
                belt: true,
                ..OURS
            },
            Outfit::Tiers => Robe {
                sleeve: bare(0.30),
                hem: 0.560,
                folds: 22.,
                belt: true,
                ..OURS
            },
            Outfit::Shirt => Robe {
                sleeve: Sleeve::To(1.020),
                hem: 0.800,
                flare: 0.026,
                hose: true,
                belt: true,
                pale: true,
                ..OURS
            },
            Outfit::Tunic => Robe {
                sleeve: Sleeve::To(0.872),
                hem: 0.740,
                flare: 0.030,
                hose: true,
                belt: true,
                cloth: Some(Fabric::Brocade),
                ..OURS
            },
            Outfit::Vest | Outfit::Open => Robe {
                sleeve: bare(0.31),
                hem: 0.800,
                flare: 0.026,
                hose: true,
                belt: true,
                ..OURS
            },
            Outfit::Short => Robe {
                sleeve: Sleeve::To(1.262),
                hem: 0.800,
                flare: 0.026,
                hose: true,
                belt: true,
                pale: true,
                ..OURS
            },
            Outfit::PeltWrap => Robe {
                sleeve: bare(0.25),
                hem: 0.605,
                ..HIDE
            },
            Outfit::HideTunic => Robe {
                sleeve: bare(0.24),
                hem: 0.640,
                ..HIDE
            },
            Outfit::FurShawl => Robe {
                sleeve: bare(0.26),
                hem: 0.665,
                over: Over::Fur,
                ..HIDE
            },
            Outfit::HunterHide => Robe {
                sleeve: bare(0.28),
                hem: 0.740,
                flare: 0.030,
                hose: true,
                ..HIDE
            },
        }
    }

    /// The same with every piece that they chose otherwise.
    pub fn altered(self, p: Profile) -> Self {
        let mut robe = self;
        if let Some(cut) = p.piece(profile::SLEEVES) {
            robe.wide = cut == 5;
            robe.sleeve = [
                Sleeve::Bare(0.28),
                Sleeve::Bare(0.46),
                Sleeve::To(1.235),
                Sleeve::To(1.050),
                Sleeve::To(0.872),
                Sleeve::To(0.905),
            ][cut];
        }
        if let Some(hem) = length(p) {
            robe.hem = hem;
        }
        if let Some(over) = p.piece(profile::OVER) {
            robe.over = [
                Over::Nothing,
                Over::Mail { long: false },
                Over::Mantle(0.070),
                Over::Quilt,
                Over::Cape { hood: false },
                Over::Mail { long: true },
                Over::Cape { hood: true },
                Over::Brigandine,
                Over::Surcoat,
                Over::Scale,
                Over::Jerkin,
                Over::Lamellar,
                Over::Studs,
                Over::Apron,
                Over::Linen,
                Over::Overfold,
                Over::Hide,
                Over::Fur,
                Over::Bone,
                Over::Shawl,
                Over::Bands,
                Over::Plate,
                Over::Harness,
                Over::Sash,
            ][over];
        }
        if let Some(pattern) = p.piece(profile::PATTERN) {
            (robe.motif, robe.band) = [
                (Motif::Plain, 0.),
                (Motif::Edged, 0.028),
                (Motif::Stripes, 0.),
                (Motif::Checks, 0.),
                (Motif::Zigzag, 0.036),
                (Motif::Rings, 0.040),
                (Motif::Flowers, 0.),
                (Motif::Key, 0.032),
                (Motif::Gold, 0.052),
                (Motif::Ermine, 0.),
            ][pattern];
            robe.border = 0.;
        }
        robe
    }

    /// Only what goes over it, for clothes that are cut otherwise.
    pub(super) fn cover(&self, s: &Skin, m: &mut Paint, d: &Dyes, low: f32) {
        let [_, over, border] = self.colours(d);
        self.sew_over(s, m, [over, border], low);
    }

    pub fn boots(&self) -> bool {
        self.boots
    }

    pub fn hide(&self) -> bool {
        self.cloth == Some(Fabric::Leather)
    }
}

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
        if self.cloth.is_some() && !aged(p.era) {
            return self;
        }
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

    pub(super) fn insulation(&self) -> f32 {
        match self.over {
            Over::Cape { .. } | Over::Surcoat | Over::Jerkin | Over::Fur => 1.,
            Over::Quilt | Over::Hide | Over::Studs | Over::Brigandine => 1.,
            Over::Mantle(_) if self.sleeve == PALLA.sleeve => 1.,
            Over::Mantle(_) | Over::Overfold | Over::Shawl => 0.5,
            _ if self.wool() || self.hide() => 0.5,
            _ => 0.,
        }
    }

    fn wool(&self) -> bool {
        self.wool
    }

    pub fn code(&self) -> f32 {
        if self.hide() && self.motif == Motif::Plain {
            return Fabric::Leather.code(Fabric::Wool, self.band);
        }
        let cloth = if self.motif == Motif::Gold {
            // Its gold follows what is woven into the cloth.
            Fabric::Brocade
        } else if let Some(cloth) = self.cloth {
            cloth
        } else if self.rich {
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
            Over::Fur if self.rich => Fabric::Wool.woven(Motif::Ermine, 0.),
            Over::Fur => Fabric::Wool.code(Fabric::Wool, 0.),
            // Metal is dark in the shade; this has to shine there too.
            Over::Plate | Over::Scale | Over::Lamellar | Over::Bands | Over::Harness => {
                Fabric::Satin.code(Fabric::Satin, 0.)
            }
            Over::Mail { .. } => Fabric::Knit.code(Fabric::Knit, 0.),
            Over::Quilt | Over::Linen | Over::Brigandine => Fabric::Cotton.code(Fabric::Cotton, 0.),
            Over::Studs | Over::Hide | Over::Bone => Fabric::Leather.code(Fabric::Leather, 0.),
            Over::Shawl if self.cloth.is_some() && !self.hide() => {
                Fabric::Knit.code(Fabric::Knit, 0.)
            }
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
            Over::Fur if !self.rich => d.leather * 0.45 + tone(0x5a422c) * 0.6,
            Over::Plate | Over::Lamellar | Over::Harness if self.wool() => tone(0x6b737d),
            Over::Scale if self.wool() => tone(0x5c636c),
            Over::Bands => tone(0x767d86),
            Over::Plate | Over::Scale | Over::Lamellar | Over::Harness => tone(0x9a6c34),
            Over::Mail { .. } => tone(0x737a82),
            Over::Quilt => d.light * 0.80,
            Over::Linen => d.light,
            Over::Brigandine => d.dark,
            Over::Studs => d.leather * 0.62,
            Over::Hide | Over::Bone => d.leather * 0.55 + tone(0x5a422c) * 0.35,
            Over::Shawl | Over::Sash if self.pale => d.main,
            Over::Shawl | Over::Sash if self.wool() => d.dark,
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
                    let sleeve = ramp((a.arm - 0.5) / 0.2);
                    let wide = if self.wide {
                        let round = (a.p.z * 170. + a.p.y * 25.).sin();
                        sleeve * ramp((1.100 - a.y) / 0.20) * (0.020 + 0.003 * round)
                    } else {
                        0.
                    };
                    let row = if self.quilt {
                        rows(a) * (0.0030 + 0.0010 * trunk)
                    } else {
                        0.
                    };
                    0.9 * loose(a, end) + linen * trunk * fine + wide + row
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
                    let row = if self.quilt {
                        0.80 + 0.22 * rows(a)
                    } else {
                        1.
                    };
                    body.lerp(border, line.max(cuff).min(1.)) * fold * row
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
        // Armour lies over sleeves and all, and has them of its own.
        let full = |a: &At, ease: f32| ease.max(0.9 * loose(a, end) + 0.0045);
        let to = |a: &At, sleeve: f32| {
            let hem = if a.arm > 0.5 { a.y - sleeve } else { a.y - low };
            neckline(a, 0.068, 1.408, 1.436).min(hem)
        };
        // Rows round the trunk, `n` to a metre, each half a step on from the
        // one before: how far along one is, and how far down.
        let leaves = |a: &At, n: f32, wide: f32| {
            let row = a.y * n;
            let round = if a.arm > 0.5 {
                a.p.z / 0.050
            } else {
                a.p.x.atan2(a.p.z + 0.02) * 2.6
            };
            let half = 0.5 * row.floor().rem_euclid(2.);
            let across = (round / wide + half).fract().abs() * 2. - 1.;
            (across, row.rem_euclid(1.))
        };
        match self.over {
            Over::Nothing | Over::Apron => {}
            Over::Mail { long } => {
                let sleeve = if long { 0.915 } else { 1.130 };
                lay(
                    &|a| to(a, sleeve),
                    &|a| full(a, 0.0135 + 0.0012 * wave(a.p, 4.)),
                    &|a| {
                        let hem = bell((to(a, sleeve) - 0.006) / 0.006);
                        let sag = 0.92 + 0.10 * wave(a.p * 1.4, 2.);
                        dye.lerp(tone(0x9a7434), 0.45 * hem) * sag
                    },
                    code,
                );
            }
            Over::Quilt => lay(
                &|a| to(a, 0.900),
                &|a| full(a, 0.0125) + 0.0050 * rows(a),
                &|a| {
                    let edge = bell((to(a, 0.900) - 0.007) / 0.005);
                    let shut = bell(a.x / 0.004) * ramp(a.p.z / 0.04);
                    dye.lerp(border, 0.8 * edge) * (0.74 + 0.28 * rows(a)) * (1. - 0.4 * shut)
                },
                code,
            ),
            Over::Brigandine | Over::Studs => {
                let shell = |a: &At| {
                    neckline(a, 0.080, 1.384, 1.424)
                        .min(armhole(a, 0.34))
                        .min(a.y - low)
                };
                let small = self.over == Over::Brigandine;
                let step = if small { 24. } else { 17. };
                lay(
                    &shell,
                    &|a| {
                        let (_, down) = leaves(a, step, 1.);
                        above(a, 0.0165) + if small { 0.0016 * down } else { 0. }
                    },
                    &|a| {
                        let (across, down) = leaves(a, step, 0.62);
                        let nail = bell(across / 0.42) * bell((down - 0.5) / 0.26);
                        let shut = bell(a.x / 0.005) * ramp(a.p.z / 0.04);
                        let edge = bell((shell(a) - 0.006) / 0.004);
                        let metal = tone(if small { 0xc7a867 } else { 0x9aa0a6 });
                        dye.lerp(metal, 0.85 * nail) * (1. - 0.45 * shut.max(edge))
                    },
                    code,
                );
            }
            Over::Scale | Over::Lamellar => {
                let leaf = self.over == Over::Scale;
                let (n, wide) = if leaf { (30., 0.52) } else { (19., 0.36) };
                lay(
                    &|a| to(a, 1.225),
                    &|a| {
                        let (across, down) = leaves(a, n, wide);
                        // Thick at its lower end, where it lies on the next.
                        full(a, 0.0150) + 0.0042 * (1. - down) * (1. - 0.35 * across * across)
                    },
                    &|a| {
                        let (across, down) = leaves(a, n, wide);
                        let round = if leaf { 0.34 * across * across } else { 0. };
                        let gap = bell((down - round) / 0.16);
                        let side = bell((1. - across.abs()) / 0.16);
                        let lace = if leaf { 0. } else { bell((down - 0.72) / 0.10) };
                        (dye * (0.82 + 0.34 * down)).lerp(tone(0x5b2a22), 0.8 * lace)
                            * (1. - 0.62 * gap.max(0.7 * side))
                    },
                    code,
                );
            }
            Over::Linen => {
                let shell = |a: &At| {
                    neckline(a, 0.080, 1.380, 1.424)
                        .min(armhole(a, 0.30))
                        .min(a.y - low)
                };
                lay(
                    &shell,
                    &|a| above(a, 0.0190),
                    &|a| {
                        let edge = bell((shell(a) - 0.009) / 0.006);
                        let band = bell((a.y - 1.185) / 0.010);
                        // Two flaps that are tied down over the shoulders.
                        let flap = bell((a.x - 0.092) / 0.003) * ramp((a.y - 1.27) / 0.02);
                        dye.lerp(border, 0.9 * edge.max(band)) * (1. - 0.4 * flap)
                    },
                    code,
                );
            }
            Over::Hide | Over::Bone => {
                let shell = |a: &At| {
                    neckline(a, 0.078, 1.378, 1.424)
                        .min(armhole(a, 0.42))
                        .min(a.y - low)
                };
                let bone = self.over == Over::Bone;
                // Ribs laid across the chest, two and two.
                let rib = |a: &At| {
                    if !bone || a.p.z < 0.01 {
                        return 0.;
                    }
                    let y = a.y + 0.22 * a.x;
                    let on = ramp((0.120 - a.x) / 0.012) * ramp((a.x - 0.008) / 0.006);
                    let there = ramp((1.340 - y) / 0.01) * ramp((y - 1.130) / 0.01);
                    bell(((y * 33.).fract() - 0.5) / 0.25) * on * there
                };
                lay(
                    &shell,
                    &|a| above(a, 0.0205 + 0.0022 * wave(a.p, 8.)) + 0.0075 * rib(a),
                    &|a| {
                        let edge = bell((shell(a) - 0.010) / 0.008);
                        let hide = dye * (0.86 + 0.20 * wave(a.p * 1.6, 3.)) * (1. - 0.30 * edge);
                        hide.lerp(tone(0xd9cba8), rib(a).min(1.))
                    },
                    code,
                );
            }
            Over::Bands => {
                let hoops = |a: &At| (a.y * 25.).rem_euclid(1.);
                lay(
                    &|a| {
                        neckline(a, 0.076, 1.392, 1.428)
                            .min(if a.arm > 0.5 { a.y - 1.240 } else { a.y - low })
                    },
                    &|a| full(a, 0.0160) + 0.0045 * (1. - hoops(a)),
                    &|a| {
                        let gap = bell((hoops(a) - 0.04) / 0.10);
                        let shut = bell(a.x / 0.0035) * ramp(a.p.z / 0.04);
                        let hook = bell((a.x - 0.016) / 0.006) * bell((hoops(a) - 0.5) / 0.2);
                        let hook = hook * ramp(a.p.z / 0.04);
                        dye.lerp(tone(0xa87e38), hook) * (1. - 0.55 * gap.max(shut))
                    },
                    code,
                );
            }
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
            Over::Fur => {
                let tuft = |a: &At| wave(a.p * 3.4, 6.) * (a.p.x * 210. + a.y * 160.).sin();
                let far = |a: &At| neckline(a, 0.060, 1.420, 1.446);
                let wide = |a: &At| 0.062 + 0.016 * ramp(a.p.z / 0.05) + 0.003 * wave(a.p * 2., 1.);
                lay(
                    &|a| far(a).min(wide(a) - far(a)),
                    &|a| {
                        let up = (far(a) / wide(a)).clamp(0., 1.);
                        0.0150 + 0.0170 * (PI * up).sin().max(0.).sqrt() + 0.0032 * tuft(a)
                    },
                    &|a| dye * (0.90 + 0.24 * wave(a.p * 2.4, 5.) + 0.16 * tuft(a)),
                    code,
                );
            }
            Over::Shawl => {
                let fold = |a: &At| (a.y * 120. + a.x * 150. + 1.4 * wave(a.p, 3.)).sin();
                lay(
                    &|a| {
                        // Down to a point behind, open in front.
                        let behind = ramp((0.02 - a.p.z) / 0.05);
                        let end = 1.262 - behind * (0.150 - 0.85 * a.x.min(0.176));
                        let gap = if a.p.z > 0.02 {
                            (a.x - 0.010 - 0.42 * (1.405 - a.y).max(0.)) * 0.9
                        } else {
                            1.
                        };
                        neckline(a, 0.064, 1.405, 1.444).min(a.y - end).min(gap)
                    },
                    &|a| 0.0185 + 0.0040 * fold(a),
                    &|a| dye * (0.94 + 0.09 * fold(a)),
                    code,
                );
            }
            Over::Plate | Over::Harness => {
                let steel = self.wool();
                let whole = self.over == Over::Harness;
                lay(
                    &|a| {
                        neckline(a, 0.080, 1.376, 1.420)
                            .min(armhole(a, 0.27))
                            .min(a.y - low - 0.020)
                    },
                    &|a| {
                        // Beaten out over the chest, with a rim at every edge.
                        let edge = neckline(a, 0.080, 1.376, 1.420).min(armhole(a, 0.27));
                        let ridge = bell(a.x / 0.010) * ramp(a.p.z / 0.04);
                        let chest = bell((a.y - 1.29) / 0.075) * ramp(a.p.z / 0.05);
                        above(a, 0.0175)
                            + 0.0040 * bell((edge - 0.005) / 0.004)
                            + if steel {
                                0.0060 * ridge
                            } else {
                                0.0060 * chest - 0.0040 * ridge
                            }
                    },
                    &|a| {
                        let edge = neckline(a, 0.080, 1.376, 1.420).min(armhole(a, 0.27));
                        let line = bell((edge - 0.012) / 0.0022);
                        let ribs = bell((a.y - 1.205) / 0.004) * ramp(a.p.z / 0.04);
                        let ribs = if steel { 0. } else { ribs };
                        let strap = bell((a.y - 1.150) / 0.004) * ramp((-a.p.z - 0.01) / 0.03);
                        dye * (1. - 0.55 * line.max(ribs).max(strap))
                    },
                    code,
                );
                if whole {
                    // Shells over the shoulders, in three that slide, and
                    // round the forearms and the elbows.
                    let lame = |a: &At| ((1.44 - a.y) * 17.).rem_euclid(1.);
                    lay(
                        &|a| {
                            let out = (a.arm - 0.16) * 0.105;
                            out.min(a.y - 1.232).min(neckline(a, 0.105, 1.400, 1.430))
                        },
                        &|a| 0.0250 + 0.0050 * lame(a),
                        &|a| dye * 1.05 * (1. - 0.55 * bell((lame(a) - 0.96) / 0.09)),
                        code,
                    );
                    lay(
                        &|a| {
                            let on = (a.arm - 0.6) * 0.1;
                            on.min(1.115 - a.y).min(a.y - 0.905)
                        },
                        &|a| {
                            let elbow = bell((a.y - 1.074) / 0.026);
                            0.0165 + 0.0085 * elbow + 0.0025 * bell((a.y - 0.912) / 0.006)
                        },
                        &|a| dye * (1. - 0.5 * bell((a.y - 1.036) / 0.004)),
                        code,
                    );
                }
            }
            Over::Sash => {
                let off = |a: &At| 0.844 * a.p.x + 0.535 * (a.y - 1.255);
                let fold = |a: &At| (off(a) * 420. + 1.1 * wave(a.p, 4.)).sin();
                lay(
                    &|a| {
                        (0.036 - off(a).abs())
                            .min(neckline(a, 0.062, 1.425, 1.448))
                            .min(armhole(a, 0.55))
                            .min(a.y - low)
                    },
                    &|a| above(a, 0.0165 + 0.0020 * fold(a)),
                    &|a| {
                        let edge = bell((0.028 - off(a).abs()) / 0.004);
                        dye.lerp(border, 0.8 * edge) * (0.95 + 0.06 * fold(a))
                    },
                    code,
                );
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
        // What comes down over the thighs below the belt.
        let far = match self.over {
            Over::Mail { long: true } => 0.52,
            Over::Quilt => 0.40,
            Over::Mail { .. } | Over::Scale | Over::Lamellar => 0.24,
            Over::Linen | Over::Hide | Over::Studs | Over::Brigandine => 0.22,
            _ => 0.,
        };
        if down < far {
            let edge = bell((far - down) / 0.03);
            let flaps = (a * 9.).sin().abs();
            let flaps = if matches!(self.over, Over::Linen | Over::Studs) {
                0.55 + 0.45 * ramp(flaps / 0.25)
            } else if self.over == Over::Quilt {
                0.76 + 0.26 * flaps
            } else {
                1.
            };
            return over * flaps * (1. - 0.45 * edge);
        }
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

/// The rows quilted cloth is sewn in, 0 in the seam and 1 between two.
fn rows(a: &At) -> f32 {
    let round = if a.arm > 0.5 { a.p.z } else { a.p.x };
    (round * PI / 0.027).sin().abs().sqrt()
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
            (0.026 + 0.034 * points, 0.0034, 0.006 * points, gold)
        } else {
            (0.011 + 0.012 * front.powi(6), 0.0028, 0., gold)
        };
        let _ = q;
        let off = thick * c + out * up;
        let p = Vec3::new(
            (rx + off) * a.sin(),
            // A little higher over the forehead.
            foot + high * up + 0.012 * a.cos(),
            axis + (rz + off + hat::behind(a)) * a.cos(),
        );
        (p, dye, 1.)
    });
    if !wreath {
        // Stones on it: one under each point and a small one between, or a
        // single one over the forehead.
        let count = if rules { 16 } else { 1 };
        for i in 0..count {
            let a = TAU * i as f32 / count as f32;
            let big = i % 2 == 0;
            let out = Vec3::new(a.sin(), 0., a.cos());
            let off = if big && rules { 0.0040 } else { 0.0025 };
            let at = Vec3::new(
                (rx + off) * a.sin(),
                foot + if rules { 0.016 } else { 0.011 } + 0.012 * a.cos(),
                axis + (rz + off + hat::behind(a)) * a.cos(),
            );
            let size = match (rules, big) {
                (true, true) => [0.0068, 0.0088],
                (true, false) => [0.0040, 0.0040],
                _ => [0.0072, 0.0080],
            };
            let dye = if big { gem } else { tone(0xf0e8de) };
            stone(m, at, out, size, dye);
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
