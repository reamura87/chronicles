//! Regional vegetation and soils. The original habitat still controls solid
//! resource anchors, so changing the view never invalidates a saved harvest.
use super::{direct, terrain::land};
use Zone::*;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Zone {
    Polar,
    Tundra,
    Taiga,
    Alpine,
    Plains,
    WestEurope,
    Cherry,
    Temperate,
    Grassland,
    Mediterranean,
    Tropical,
    Rainforest,
    Badlands,
    Desert,
    Savanna,
    Wetland,
}
pub const REGIONS: [Zone; 16] = [
    Polar,
    Tundra,
    Taiga,
    Alpine,
    Plains,
    WestEurope,
    Cherry,
    Temperate,
    Grassland,
    Mediterranean,
    Tropical,
    Rainforest,
    Badlands,
    Desert,
    Savanna,
    Wetland,
];
impl Zone {
    pub fn name(self) -> &'static str {
        match self {
            Polar => "Polar",
            Tundra => "Tundra",
            Taiga => "Taiga",
            Alpine => "Alpine",
            Plains => "Plains",
            WestEurope => "West Europe",
            Cherry => "Cherry blossom",
            Temperate => "Temperate forest",
            Grassland => "Grassland",
            Mediterranean => "Mediterranean",
            Tropical => "Tropical",
            Rainforest => "Rainforest",
            Badlands => "Badlands",
            Desert => "Desert",
            Savanna => "Savanna",
            Wetland => "Wetland",
        }
    }
    pub fn bare(self) -> bool {
        matches!(self, Polar | Desert | Badlands)
    }
    /// How much of a sloping, soil-bearing surface can support continuous
    /// foliage. Sparse and cold habitats retain their open character.
    pub(super) fn hillside(self, up: f32) -> f32 {
        let canopy = match self {
            Tropical | Rainforest | Temperate | WestEurope | Cherry | Taiga => 1.,
            Plains | Wetland | Grassland => 0.78,
            Mediterranean | Savanna => 0.48,
            Alpine | Tundra => 0.22,
            Desert | Polar | Badlands => return 0.,
        };
        canopy * crate::terrain::smooth((0.998 - up) / 0.092)
            * crate::terrain::smooth((up - 0.52) / 0.23)
    }

    // Linear ground pigment, herb density, blade length, flower tint.
    pub fn flora(self) -> (Vec3, f32, f32, Vec3) {
        let (soil, density, length, flower) = match self {
            Polar => ([0.78, 0.87, 0.98], 0., 0., [1.; 3]),
            Tundra => ([0.38, 0.35, 0.225], 0.38, 0.51, [0.84, 0.51, 0.71]),
            Taiga => ([0.136, 0.24, 0.135], 0.62, 0.84, [0.58, 0.58, 1.]),
            Alpine => ([0.29, 0.39, 0.22], 0.53, 0.68, [0.43, 0.49, 1.]),
            Plains => ([0.45, 0.57, 0.17], 0.72, 0.95, [1., 0.96, 0.77]),
            WestEurope => ([0.25, 0.46, 0.109], 0.86, 1., [1., 0.35, 0.13]),
            Cherry => ([0.34, 0.5, 0.16], 0.78, 0.87, [1., 0.52, 0.71]),
            Temperate => ([0.184, 0.35, 0.082], 0.85, 1.11, [0.7, 0.5, 1.]),
            Grassland => ([0.46, 0.49, 0.102], 1., 1.78, [0.94, 0.62, 0.064]),
            Mediterranean => ([0.52, 0.43, 0.218], 0.52, 0.96, [0.56, 0.29, 0.86]),
            Tropical => ([0.28, 0.51, 0.072], 0.91, 1.28, [1., 0.18, 0.074]),
            Rainforest => ([0.056, 0.209, 0.068], 1., 1.67, [0.98, 0.079, 0.16]),
            Badlands => ([0.57, 0.196, 0.083], 0.077, 0.65, [1., 0.49, 0.1]),
            Desert => ([0.81, 0.56, 0.27], 0.041, 0.7, [1., 0.78, 0.21]),
            Savanna => ([0.633, 0.438, 0.103], 0.77, 1.69, [0.95, 0.75, 0.19]),
            Wetland => ([0.135, 0.31, 0.155], 0.98, 1.95, [0.79, 0.69, 0.96]),
        };
        (soil.into(), density, length, flower.into())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Climate {
    pub temp: f32,     // degrees Celsius
    pub moisture: f32, // normalized water availability
    pub elevation: f32,
}

pub fn climate(x: f32, z: f32) -> Climate {
    let active=land();
    if !active.is_classic() {
        return super::planet::continents::current(active)
            .sample(x.round() as i32,z.round() as i32).climate();
    }
    let x=super::terrain::longitude(x);
    let lat=super::climate::latitude(z);
    let elevation = super::terrain::base(x.round() as i32, z.round() as i32);
    // Prevailing westerlies. Rising air condenses on the approach to a
    // ridge. On descent it warms and retains a decaying rain shadow.
    let (lift, lee) = exposure(x, z, elevation);
    let (nx, nz, temp_bias, moisture_bias) = (x, z, 0.0, 0.0);
    let inland = active.noise(nx, nz, 36., 703);
    let weather = active.noise(nx, nz, 17., 704);
    let temp = (14. + z * 0.238).min(32.-lat.abs()*0.56) + temp_bias + (inland - 0.5) * 10. - 0.58 * elevation.max(0.)
        + 5.2 * lee - 1.6 * lift;
    let river = 1. - super::terrain::smooth((active.river_edge_dist(x, z).max(0.) - 2.) / 11.);
    let ocean = 1. - super::terrain::smooth(active.ocean(x, z) / 19.);
    let regional = (0.46
        + moisture_bias
        + 0.0035 * x * (1.-super::terrain::smooth((x.abs()-95.)/33.))
        + 0.38 * (weather - 0.5)
        + 0.24 * (inland - 0.5)
        + 0.39 * river
        + 0.34 * ocean
        - 0.061 * (elevation - 9.).max(0.))
    .clamp(0., 1.);
    // Bound the regional supply first. The dry western highland is far
    // below zero and would otherwise erase condensation on its windward slopes.
    let moisture = (regional + 0.31 * lift - 0.39 * lee
        + 0.19*super::climate::convergence(lat,0.)-0.30*super::climate::horse(lat)).clamp(0., 1.);
    Climate {
        temp,
        moisture,
        elevation,
    }
}

pub fn exposure(x: f32, z: f32, h: f32) -> (f32, f32) {
    let dir=if super::climate::wind_at(Vec2::new(x,z)).x<0. {-1} else {1};
    let up = |dx| super::terrain::base(x.round() as i32 - dir*dx, z.round() as i32);
    let rise = (h - up(9)) * 0.65 + (up(-6) - h) * 0.35;
    let barrier = [6, 13, 23, 36].into_iter()
        .map(|d| up(d) - h - 0.22 * d as f32)
        .fold(0., f32::max);
    (super::terrain::smooth(rise / 10.), super::terrain::smooth(barrier / 15.))
}

// Sample the same lee field for rooted plants, airborne leaves, rain and
// the listener. Interpolate at sub-metre positions to avoid gusts snapping
// at cell boundaries. The immutable relief is shared with Climate.
pub fn foehn(p: Vec2) -> f32 {
    let at = |x: i32, z: i32| {
        let h = super::terrain::base(x, z);
        exposure(x as f32, z as f32, h).1
    };
    let cell = p.floor().as_ivec2();
    let t = p - p.floor();
    let row = |z| at(cell.x, z).lerp(at(cell.x + 1, z), t.x);
    row(cell.y).lerp(row(cell.y + 1), t.y)
}

pub fn wind_gain(p: Vec2) -> f32 {
    1. + 0.68 * foehn(p)
}

impl Climate {
    pub fn zone(self) -> Zone {
        self.classify(false)
    }

    pub(crate) fn classify(self,legacy:bool)->Zone {
        let Self {
            temp: t,
            moisture: m,
            elevation: h,
        } = self;
        if h > 16. {
            Alpine
        } else if t < -9. {
            Polar
        } else if t < -3. {
            Tundra
        } else if t < 4. {
            Taiga
        } else if m > 0.81 && h < 1.7 && (legacy || t <= 22.) {
            Wetland
        } else if m < 0.18 && t > (if legacy {22.} else {17.}) {
            if h > (if legacy {4.8} else {2.4}) {Badlands} else {Desert}
        } else if t > 22. {
            if m < 0.45 {
                Savanna
            } else if m < 0.73 {
                Tropical
            } else {
                Rainforest
            }
        } else if m < 0.24 {
            Grassland
        } else if m < 0.39 {
            Plains
        } else if t > 15.5 && m < 0.62 {
            Mediterranean
        } else if m > 0.64 && (8.0..16.).contains(&t) {
            Cherry
        } else if m > 0.57 || h > 6. {
            Temperate
        } else {
            WestEurope
        }
    }
}

pub fn at(forced: Option<Zone>, x: f32, z: f32) -> Zone {
    forced.unwrap_or_else(|| climate(x, z).zone())
}
pub fn cycle(keys: Res<ButtonInput<KeyCode>>, mut c: ResMut<direct::Control>) {
    if keys.just_pressed(KeyCode::F8) && keys.pressed(KeyCode::ShiftLeft) {
        c.preview_zone = None;
        return;
    }
    let step = if keys.just_pressed(KeyCode::F7) {
        1
    } else if keys.just_pressed(KeyCode::F8) {
        -1
    } else {
        return;
    };
    let index = c.preview_zone.map_or(0, |z| {
        1 + REGIONS.iter().position(|&v| v == z).unwrap() as i32
    });
    let next = (index + step).rem_euclid(REGIONS.len() as i32 + 1);
    c.preview_zone = if next == 0 {
        None
    } else {
        Some(REGIONS[next as usize - 1])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hillside_keeps_rock_faces_and_dry_habitats_open() {
        for zone in REGIONS {
            assert_eq!(zone.hillside(1.), 0.);
            assert_eq!(zone.hillside(0.48), 0.);
            assert_eq!(zone.hillside(0.81) == 0., zone.bare());
        }
        assert!(Rainforest.hillside(0.9) > Savanna.hillside(0.9));
        assert!(Temperate.hillside(0.85) > Alpine.hillside(0.85));
    }

    #[test]
    fn preview_wraps_without_mutating_hydrology() {
        let mut app = App::new();
        app.init_resource::<direct::Control>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, cycle);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::F7);
        for expected in REGIONS.into_iter().map(Some).chain([None]) {
            app.update();
            let c = app.world().resource::<direct::Control>();
            assert_eq!(c.zone(), expected);
            assert!(!c.water.desert);
        }
    }

    #[test]
    fn classic_debug_basin_retains_all_climate_previews() {
        let mut counts = [0; 16];
        for z in -128..128 {
            for x in -128..128 {
                let c = climate(x as f32, z as f32);
                if c.elevation > super::super::terrain::WATER {
                    counts[REGIONS.iter().position(|&zone| zone == c.zone()).unwrap()] += 1;
                }
            }
        }
        assert!(counts.iter().all(|&n| n > 25), "{counts:?}");
    }
}
