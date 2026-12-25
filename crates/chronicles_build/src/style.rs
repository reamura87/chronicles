//! Era × Culture architectural grammar.
//!
//! Every combination of the 10 real-world `Era`s and 6 `CultureKey`s derives a
//! coherent structural system, foundation type, roof geometry, material palette,
//! window treatment, and construction scaffolding.

use crate::blueprint::RoofStyle;
use chronicles_mind::culture::CultureKey;
use chronicles_mind::era::Era;

/// How the building meets the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundationKind {
    /// Packed earth ring & fieldstones (Paleolithic / Neolithic).
    EarthRing,
    /// Raised timber/bamboo stilts with cross-bracing (BlueWave / JungleRoots).
    Stilts,
    /// Raised stone or mud-brick plinth (RiverCurrent / FirePeak / Classical / Medieval).
    StonePlinth,
    /// Dressed brick footing (Industrial).
    BrickFooting,
    /// Poured concrete slab with rebar during construction (Modern).
    ConcreteSlab,
}

/// Construction scaffolding visual style appropriate to the era.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaffoldKind {
    /// Lashed sapling poles and hemp rope (Paleolithic / Neolithic).
    SaplingPoles,
    /// Bamboo / timber pole scaffolding (Bronze..Medieval).
    TimberPoles,
    /// Heavy framed timber plank scaffolds (Renaissance / Industrial).
    TimberPlanks,
    /// Tubular steel modular scaffolding with safety rails (Modern).
    SteelTubular,
}

/// Resolved roof geometry (never `Auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoofProfile {
    Gable,
    Hip,
    SteepThatch,
    DomedYurt,
    FlatModern,
}

/// Complete procedural architectural style for a `(Era, CultureKey)` pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArchitecturalStyle {
    pub era: Era,
    pub culture: CultureKey,
    pub foundation: FoundationKind,
    pub scaffold: ScaffoldKind,
    pub default_roof: RoofProfile,
    /// Height of interior floor above terrain anchor in metres.
    pub floor_height: f32,
    /// Interior wall height from floor to eaves in metres.
    pub wall_height: f32,
    /// Wall thickness in metres.
    pub wall_thickness: f32,
    /// Roof ridge height above eaves in metres.
    pub roof_rise: f32,
    /// Horizontal eave overhang beyond walls in metres.
    pub eave_overhang: f32,
    /// Whether walls display visible timber framing posts & crossbeams.
    pub half_timbered: bool,
    /// Whether walls show horizontal log courses.
    pub log_courses: bool,
    /// Whether windows have glass panes (vs open shutters / woven screens).
    pub glass_windows: bool,
    /// Warm interior lighting intensity (lumen-scale for Bevy PointLight).
    pub warm_lamp_intensity: f32,
    /// Total animation duration in seconds (at 1x simulation speed).
    pub build_seconds: f32,
    pub foundation_color: [f32; 3],
    pub frame_color: [f32; 3],
    pub wall_color: [f32; 3],
    pub wall_accent: [f32; 3],
    pub floor_color: [f32; 3],
    pub roof_color: [f32; 3],
    pub roof_accent: [f32; 3],
    pub trim_color: [f32; 3],
    pub glass_color: [f32; 3],
    pub furniture_wood: [f32; 3],
    pub fabric_color: [f32; 3],
}

impl ArchitecturalStyle {
    pub fn resolve_roof(&self, choice: RoofStyle) -> RoofProfile {
        match choice {
            RoofStyle::Auto => self.default_roof,
            RoofStyle::Gable => RoofProfile::Gable,
            RoofStyle::Hip => RoofProfile::Hip,
            RoofStyle::SteepThatch => RoofProfile::SteepThatch,
            RoofStyle::DomedYurt => RoofProfile::DomedYurt,
            RoofStyle::FlatModern => RoofProfile::FlatModern,
        }
    }

    pub fn summary_id(&self) -> &'static str {
        match self.foundation {
            FoundationKind::EarthRing => "Pondasi tanah & batu alam",
            FoundationKind::Stilts => "Rumah panggung bertiang",
            FoundationKind::StonePlinth => "Pondasi batu & bata",
            FoundationKind::BrickFooting => "Pondasi bata bakar",
            FoundationKind::ConcreteSlab => "Pelat beton bertulang",
        }
    }
}

fn era_baseline(era: Era, culture: CultureKey) -> ArchitecturalStyle {
    let base = ArchitecturalStyle {
        era,
        culture,
        foundation: FoundationKind::StonePlinth,
        scaffold: ScaffoldKind::TimberPoles,
        default_roof: RoofProfile::Gable,
        floor_height: 0.35,
        wall_height: 2.60,
        wall_thickness: 0.22,
        roof_rise: 1.55,
        eave_overhang: 0.44,
        half_timbered: true,
        log_courses: false,
        glass_windows: false,
        warm_lamp_intensity: 300.0,
        build_seconds: 20.0,
        foundation_color: [0.49, 0.44, 0.36],
        frame_color: [0.22, 0.11, 0.05],
        wall_color: [0.88, 0.75, 0.55],
        wall_accent: [0.74, 0.61, 0.44],
        floor_color: [0.46, 0.32, 0.19],
        roof_color: [0.59, 0.18, 0.08],
        roof_accent: [0.45, 0.15, 0.07],
        trim_color: [0.24, 0.13, 0.06],
        glass_color: [0.36, 0.42, 0.46],
        furniture_wood: [0.36, 0.21, 0.10],
        fabric_color: [0.60, 0.36, 0.20],
    };
    match era {
        Era::Paleolithic => ArchitecturalStyle {
            foundation: FoundationKind::EarthRing,
            scaffold: ScaffoldKind::SaplingPoles,
            default_roof: RoofProfile::DomedYurt,
            floor_height: 0.16,
            wall_height: 2.30,
            wall_thickness: 0.14,
            roof_rise: 1.25,
            eave_overhang: 0.28,
            half_timbered: false,
            log_courses: false,
            glass_windows: false,
            warm_lamp_intensity: 195.0,
            build_seconds: 14.0,
            foundation_color: [0.36, 0.30, 0.23],
            frame_color: [0.28, 0.19, 0.10],
            wall_color: [0.54, 0.42, 0.28],
            wall_accent: [0.42, 0.31, 0.20],
            floor_color: [0.38, 0.29, 0.20],
            roof_color: [0.46, 0.36, 0.21],
            roof_accent: [0.33, 0.25, 0.15],
            trim_color: [0.26, 0.17, 0.09],
            glass_color: [0.18, 0.15, 0.12],
            furniture_wood: [0.31, 0.21, 0.12],
            fabric_color: [0.58, 0.40, 0.24],
            ..base
        },
        Era::Neolithic => ArchitecturalStyle {
            foundation: FoundationKind::EarthRing,
            scaffold: ScaffoldKind::SaplingPoles,
            default_roof: RoofProfile::SteepThatch,
            floor_height: 0.20,
            wall_height: 2.25,
            wall_thickness: 0.18,
            roof_rise: 1.55,
            eave_overhang: 0.40,
            warm_lamp_intensity: 210.0,
            build_seconds: 16.0,
            foundation_color: [0.44, 0.39, 0.32],
            frame_color: [0.31, 0.20, 0.11],
            wall_color: [0.70, 0.59, 0.43],
            wall_accent: [0.58, 0.48, 0.34],
            floor_color: [0.47, 0.38, 0.28],
            roof_color: [0.58, 0.48, 0.27],
            roof_accent: [0.45, 0.36, 0.20],
            trim_color: [0.27, 0.17, 0.09],
            glass_color: [0.20, 0.18, 0.15],
            furniture_wood: [0.38, 0.25, 0.14],
            ..base
        },
        Era::BronzeAge => ArchitecturalStyle {
            default_roof: RoofProfile::Hip,
            floor_height: 0.30,
            wall_height: 2.45,
            roof_rise: 1.25,
            eave_overhang: 0.38,
            warm_lamp_intensity: 240.0,
            build_seconds: 18.0,
            foundation_color: [0.50, 0.44, 0.34],
            frame_color: [0.33, 0.20, 0.10],
            wall_color: [0.78, 0.65, 0.46],
            wall_accent: [0.66, 0.52, 0.36],
            floor_color: [0.56, 0.46, 0.34],
            roof_color: [0.62, 0.38, 0.22],
            roof_accent: [0.49, 0.29, 0.16],
            trim_color: [0.42, 0.26, 0.13],
            glass_color: [0.24, 0.22, 0.18],
            furniture_wood: [0.42, 0.27, 0.14],
            ..base
        },
        Era::IronAge | Era::AxialAge => ArchitecturalStyle {
            floor_height: 0.32,
            wall_height: 2.50,
            roof_rise: 1.45,
            eave_overhang: 0.42,
            warm_lamp_intensity: 260.0,
            build_seconds: 18.0,
            foundation_color: [0.48, 0.44, 0.37],
            frame_color: [0.26, 0.15, 0.08],
            wall_color: [0.82, 0.70, 0.52],
            wall_accent: [0.68, 0.56, 0.40],
            floor_color: [0.50, 0.38, 0.25],
            roof_color: [0.58, 0.27, 0.14],
            roof_accent: [0.46, 0.21, 0.10],
            trim_color: [0.28, 0.16, 0.08],
            glass_color: [0.25, 0.25, 0.22],
            furniture_wood: [0.40, 0.24, 0.12],
            ..base
        },
        Era::Classical => ArchitecturalStyle {
            default_roof: RoofProfile::Hip,
            floor_height: 0.38,
            wall_height: 2.75,
            wall_thickness: 0.24,
            roof_rise: 1.25,
            eave_overhang: 0.45,
            half_timbered: false,
            warm_lamp_intensity: 280.0,
            foundation_color: [0.68, 0.64, 0.57],
            frame_color: [0.64, 0.59, 0.50],
            wall_color: [0.90, 0.85, 0.75],
            wall_accent: [0.78, 0.72, 0.61],
            floor_color: [0.72, 0.66, 0.56],
            roof_color: [0.68, 0.26, 0.13],
            roof_accent: [0.54, 0.20, 0.10],
            trim_color: [0.58, 0.50, 0.38],
            glass_color: [0.34, 0.38, 0.40],
            furniture_wood: [0.48, 0.30, 0.16],
            ..base
        },
        Era::Medieval => base,
        Era::Renaissance => ArchitecturalStyle {
            scaffold: ScaffoldKind::TimberPlanks,
            default_roof: RoofProfile::Hip,
            floor_height: 0.38,
            wall_height: 2.80,
            wall_thickness: 0.24,
            roof_rise: 1.40,
            eave_overhang: 0.46,
            half_timbered: false,
            glass_windows: true,
            warm_lamp_intensity: 340.0,
            build_seconds: 21.0,
            foundation_color: [0.58, 0.54, 0.48],
            frame_color: [0.34, 0.21, 0.11],
            wall_color: [0.92, 0.84, 0.68],
            wall_accent: [0.80, 0.69, 0.52],
            floor_color: [0.55, 0.38, 0.22],
            roof_color: [0.64, 0.23, 0.11],
            roof_accent: [0.50, 0.18, 0.09],
            trim_color: [0.44, 0.30, 0.16],
            glass_color: [0.52, 0.68, 0.78],
            furniture_wood: [0.44, 0.25, 0.12],
            ..base
        },
        Era::Industrial => ArchitecturalStyle {
            foundation: FoundationKind::BrickFooting,
            scaffold: ScaffoldKind::TimberPlanks,
            floor_height: 0.36,
            wall_height: 2.85,
            wall_thickness: 0.24,
            roof_rise: 1.45,
            eave_overhang: 0.36,
            half_timbered: false,
            glass_windows: true,
            warm_lamp_intensity: 400.0,
            build_seconds: 22.0,
            foundation_color: [0.42, 0.39, 0.37],
            frame_color: [0.20, 0.21, 0.23],
            wall_color: [0.62, 0.28, 0.18],
            wall_accent: [0.52, 0.22, 0.14],
            floor_color: [0.48, 0.34, 0.21],
            roof_color: [0.24, 0.27, 0.31],
            roof_accent: [0.19, 0.21, 0.25],
            trim_color: [0.26, 0.24, 0.22],
            glass_color: [0.56, 0.74, 0.84],
            furniture_wood: [0.38, 0.23, 0.12],
            ..base
        },
        Era::Modern => ArchitecturalStyle {
            foundation: FoundationKind::ConcreteSlab,
            scaffold: ScaffoldKind::SteelTubular,
            default_roof: RoofProfile::FlatModern,
            floor_height: 0.28,
            wall_height: 2.90,
            wall_thickness: 0.20,
            roof_rise: 0.32,
            eave_overhang: 0.55,
            half_timbered: false,
            glass_windows: true,
            warm_lamp_intensity: 540.0,
            foundation_color: [0.56, 0.57, 0.58],
            frame_color: [0.26, 0.28, 0.31],
            wall_color: [0.91, 0.90, 0.87],
            wall_accent: [0.77, 0.77, 0.75],
            floor_color: [0.69, 0.60, 0.47],
            roof_color: [0.30, 0.32, 0.35],
            roof_accent: [0.22, 0.24, 0.27],
            trim_color: [0.20, 0.22, 0.25],
            glass_color: [0.54, 0.78, 0.90],
            furniture_wood: [0.52, 0.38, 0.24],
            ..base
        },
    }
}

/// Derive a deterministic architectural style from `Era` and `CultureKey`.
pub fn style_for(era: Era, culture: CultureKey) -> ArchitecturalStyle {
    let mut s = era_baseline(era, culture);

    // Paleolithic shelters always stay authentic earth-ring + sapling + hide/thatch
    // domed huts — never upgraded to stilts, stone plinths, hip roofs, or log cabins.
    if era == Era::Paleolithic {
        match culture {
            CultureKey::BlueWave => {
                s.wall_color = blend(s.wall_color, [0.58, 0.49, 0.35], 0.35);
                s.roof_color = blend(s.roof_color, [0.52, 0.44, 0.28], 0.40);
                s.fabric_color = [0.54, 0.43, 0.30];
            }
            CultureKey::JungleRoots => {
                s.wall_color = blend(s.wall_color, [0.48, 0.39, 0.24], 0.35);
                s.roof_color = blend(s.roof_color, [0.34, 0.38, 0.19], 0.45);
                s.roof_accent = blend(s.roof_accent, [0.25, 0.28, 0.14], 0.45);
                s.fabric_color = [0.46, 0.34, 0.20];
            }
            CultureKey::FirePeak => {
                s.foundation_color = blend(s.foundation_color, [0.26, 0.23, 0.21], 0.55);
                s.wall_color = blend(s.wall_color, [0.47, 0.35, 0.27], 0.40);
                s.roof_color = blend(s.roof_color, [0.30, 0.24, 0.19], 0.45);
                s.fabric_color = [0.56, 0.30, 0.19];
            }
            CultureKey::RiverCurrent => {
                s.wall_color = blend(s.wall_color, [0.58, 0.44, 0.29], 0.35);
                s.roof_color = blend(s.roof_color, [0.50, 0.39, 0.22], 0.35);
                s.fabric_color = [0.62, 0.42, 0.24];
            }
            CultureKey::WindPlains => {
                s.wall_color = blend(s.wall_color, [0.66, 0.54, 0.38], 0.45);
                s.roof_color = blend(s.roof_color, [0.60, 0.49, 0.33], 0.45);
                s.fabric_color = [0.68, 0.50, 0.31];
            }
            CultureKey::NorthernMist => {
                s.wall_color = blend(s.wall_color, [0.44, 0.36, 0.29], 0.45);
                s.roof_color = blend(s.roof_color, [0.38, 0.33, 0.25], 0.45);
                s.fabric_color = [0.48, 0.41, 0.35];
            }
        }
        return s;
    }

    // Cultural overlay honors `chronicles_mind::culture` traditional materials,
    // climate adaptations, and color accents while respecting modern/industrial eras.
    s.fabric_color = match culture {
        CultureKey::BlueWave => {
            if era <= Era::Renaissance {
                s.foundation = FoundationKind::Stilts;
                s.floor_height = 0.72;
                s.default_roof = RoofProfile::Hip;
                s.roof_color = blend(s.roof_color, [0.56, 0.47, 0.30], 0.55);
                s.frame_color = blend(s.frame_color, [0.36, 0.27, 0.18], 0.5);
                s.wall_color = blend(s.wall_color, [0.82, 0.77, 0.67], 0.45);
                s.eave_overhang = s.eave_overhang.max(0.55);
            } else {
                s.wall_accent = blend(s.wall_accent, [0.64, 0.75, 0.82], 0.35);
                s.eave_overhang = s.eave_overhang.max(0.58);
            }
            s.trim_color = blend(s.trim_color, [0.16, 0.36, 0.52], 0.45);
            [0.18, 0.42, 0.62]
        }
        CultureKey::JungleRoots => {
            if era <= Era::Renaissance {
                s.foundation = FoundationKind::Stilts;
                s.floor_height = 0.68;
                s.default_roof = RoofProfile::SteepThatch;
                s.roof_rise = s.roof_rise.max(1.65);
                s.eave_overhang = s.eave_overhang.max(0.62);
                s.frame_color = blend(s.frame_color, [0.38, 0.30, 0.14], 0.55);
                s.wall_color = blend(s.wall_color, [0.68, 0.56, 0.34], 0.55);
                s.roof_color = blend(s.roof_color, [0.34, 0.42, 0.20], 0.55);
                s.roof_accent = blend(s.roof_accent, [0.25, 0.32, 0.14], 0.55);
            } else {
                s.trim_color = blend(s.trim_color, [0.22, 0.38, 0.20], 0.45);
                s.eave_overhang = s.eave_overhang.max(0.60);
            }
            s.furniture_wood = blend(s.furniture_wood, [0.46, 0.34, 0.17], 0.4);
            [0.22, 0.48, 0.28]
        }
        CultureKey::FirePeak => {
            s.foundation_color = blend(s.foundation_color, [0.26, 0.24, 0.25], 0.65);
            if era <= Era::Renaissance {
                s.foundation = FoundationKind::StonePlinth;
                s.floor_height = s.floor_height.max(0.42);
                s.default_roof = RoofProfile::SteepThatch;
                s.roof_rise = s.roof_rise.max(1.75);
                s.roof_color = blend(s.roof_color, [0.24, 0.21, 0.20], 0.60);
                s.roof_accent = blend(s.roof_accent, [0.17, 0.15, 0.15], 0.60);
                s.wall_color = blend(s.wall_color, [0.64, 0.58, 0.53], 0.35);
            } else {
                s.wall_accent = blend(s.wall_accent, [0.40, 0.34, 0.33], 0.40);
            }
            s.trim_color = blend(s.trim_color, [0.58, 0.21, 0.12], 0.40);
            [0.68, 0.24, 0.14]
        }
        CultureKey::RiverCurrent => {
            if era <= Era::Renaissance {
                s.foundation = FoundationKind::StonePlinth;
                s.floor_height = s.floor_height.max(0.45);
                s.wall_color = blend(s.wall_color, [0.84, 0.67, 0.46], 0.45);
                s.roof_color = blend(s.roof_color, [0.62, 0.22, 0.10], 0.45);
            }
            s.floor_color = blend(s.floor_color, [0.58, 0.43, 0.28], 0.35);
            [0.72, 0.46, 0.16]
        }
        CultureKey::WindPlains => {
            if era <= Era::Medieval {
                s.foundation = FoundationKind::EarthRing;
                s.floor_height = 0.16;
                s.default_roof = RoofProfile::DomedYurt;
                s.roof_rise = 1.25;
                s.half_timbered = true;
                s.wall_color = blend(s.wall_color, [0.85, 0.78, 0.63], 0.60);
                s.roof_color = blend(s.roof_color, [0.76, 0.68, 0.52], 0.60);
                s.roof_accent = blend(s.roof_accent, [0.64, 0.34, 0.16], 0.55);
            } else {
                s.wall_color = blend(s.wall_color, [0.86, 0.77, 0.62], 0.40);
            }
            [0.76, 0.52, 0.18]
        }
        CultureKey::NorthernMist => {
            if era <= Era::Medieval {
                s.log_courses = true;
                s.half_timbered = false;
                s.default_roof = RoofProfile::Gable;
                s.roof_rise = s.roof_rise.max(1.60);
                s.wall_color = blend(s.wall_color, [0.40, 0.27, 0.16], 0.70);
                s.wall_accent = blend(s.wall_accent, [0.31, 0.20, 0.12], 0.70);
                s.roof_color = blend(s.roof_color, [0.34, 0.41, 0.25], 0.55);
            } else {
                s.roof_color = blend(s.roof_color, [0.24, 0.30, 0.36], 0.45);
                s.wall_color = blend(s.wall_color, [0.78, 0.81, 0.84], 0.30);
            }
            [0.34, 0.46, 0.58]
        }
    };

    s
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
