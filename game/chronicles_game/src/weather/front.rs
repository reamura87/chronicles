//! Global fixed-tick weather. A preview of another biome never changes the forcing.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    #[default]
    Auto,
    Monsoon,
    Cyclone,
    Drought,
}

impl Pattern {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Monsoon,
            Self::Monsoon => Self::Cyclone,
            Self::Cyclone => Self::Drought,
            Self::Drought => Self::Auto,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Monsoon => "Monsoon",
            Self::Cyclone => "Cyclone",
            Self::Drought => "Drought",
        }
    }
}

// xy = eye, z = peak tangential velocity (m/s), w = radius of maximum wind.
pub fn vortex(storm: Vec4, p: Vec2) -> Vec2 {
    if storm.z == 0. {
        return Vec2::ZERO;
    }
    let radial = Vec2::new(terrain::longitude(p.x - storm.x), p.y - storm.y);
    let r = radial.length().max(0.01);
    let radius = storm.w.abs();
    let ratio = (r / radius).min(radius / r);
    (-storm.w.signum() * radial.perp() - radial * 0.23) * (storm.z * ratio / r)
}

#[derive(Clone, Copy)]
pub struct Front {
    pub tick: u64,
    pub pattern: Pattern,
    pub storm: Vec4,
    pub ocean: climate::Ocean,
    day: daylight::Day,
}

/// So many ticks lie between one state of the air and the next: twenty
/// minutes, in which it passes from the one into the other.
const SPELL: u64 = DAY as u64 / 3;

/// The air over a whole region, low where it rains. It is the same on both
/// sides of the town's edge, and nothing in it jumps.
pub fn pressure(x: i32, z: i32, tick: u64) -> f32 {
    pressure_by(x, z, tick, SPELL)
}
pub(crate) fn pressure_by(x: i32, z: i32, tick: u64, spell: u64) -> f32 {
    let slot = tick / spell;
    let at = |k: u64| planet::field(x, z, 370, k.wrapping_add(8244));
    at(slot).lerp(at(slot + 1), smooth((tick % spell) as f32 / spell as f32))
}

impl Front {
    pub fn pulse(self) -> u64 {
        self.tick / if self.pattern == Pattern::Auto { 60 } else { 1 }
    }
    pub fn new(w: &hydro::Water) -> Self {
        let tick = w.clock;
        let ocean = climate::Ocean::sample(land(), tick);
        let day = tick / u64::from(DAY);
        let hour = tick % u64::from(DAY);
        let start = climate::landfall_time(day);
        let forced = w.mode == Pattern::Cyclone;
        let age = if forced {
            tick.saturating_sub(w.since) % 120
        } else {
            hour.saturating_sub(start)
        };
        let possible = (start..start + 360).contains(&hour)
            && land().hash(day as i32, 0, 7223) < 0.045 + 0.025 * ocean.enso.abs();
        let mut pattern = if w.mode == Pattern::Auto && w.desert {
            Pattern::Drought
        } else {
            w.mode
        };
        let mut storm = Vec4::ZERO;
        if (forced || (possible && pattern == Pattern::Auto))
            && let Some(origin) = climate::genesis(
                land(),
                climate::Ocean::sample(land(), day * u64::from(DAY)),
                day,
                forced,
            )
        {
            pattern = Pattern::Cyclone;
            storm = climate::track(origin, age as f32 / if forced { 120. } else { 360. }, day);
        }
        Self {
            tick,
            pattern,
            storm,
            ocean,
            day: w.day(),
        }
    }
    pub fn kind(&self, p: Vec2, c: biome::Climate, zone: biome::Zone) -> Kind {
        if self.pattern == Pattern::Drought {
            return Kind::Clear;
        }
        let c = self.ocean.local(p, c);
        let lat = climate::latitude(p.y);
        let itcz = climate::convergence(lat, self.ocean.axis);
        let q = p.round().as_ivec2();
        let mut front =
            pressure(q.x, q.y, self.tick) + 0.27 * climate::horse(lat) - 0.31 * itcz;
        front -= 0.24 * self.ocean.anomaly(p);
        if self.pattern == Pattern::Monsoon {
            front *= 0.25;
        }
        if self.pattern == Pattern::Cyclone {
            let wind = vortex(self.storm, p).length();
            front *= 1. - smooth(wind / 19.);
            if wind > 14. && c.temp > 3. {
                return Kind::Storm;
            }
        }
        if itcz > 0.48 && c.temp > 16. && c.moisture > 0.5 && front < 0.24 {
            return Kind::Storm;
        }
        forecast(c, zone, self.day, front)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mountain_has_wet_approaches_and_a_warm_rain_shadow() {
        let mut windward = Vec::new();
        let mut lee = Vec::new();
        for z in -42..42 {
            for x in -112..-35 {
                let (x, z) = (x as f32, z as f32);
                let c = biome::climate(x, z);
                let (lift, shadow) = biome::exposure(x, z, c.elevation);
                let dry_temp = 14. + z * 0.238 + (land().noise(x, z, 36., 703) - 0.5) * 10.
                    - 0.58 * c.elevation.max(0.);
                if lift > 0.5 && shadow < 0.1 {
                    assert!(c.temp < dry_temp);
                    windward.push(c.moisture);
                }
                if shadow > 0.5 && lift < 0.1 {
                    assert!(c.temp > dry_temp);
                    lee.push(c.moisture);
                }
            }
        }
        let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        assert!(!lee.is_empty() && !windward.is_empty());
        assert!(avg(&windward) > avg(&lee));
    }

    #[test]
    fn storm_has_calm_eye_and_opposite_winds_across_it() {
        let mut w = hydro::Water::default();
        w.mode = Pattern::Cyclone;
        w.clock = 48;
        let f = Front::new(&w);
        assert_eq!(f.pattern, Pattern::Cyclone);
        assert_eq!(vortex(f.storm, f.storm.xy()), Vec2::ZERO);
        let field = |x| vortex(f.storm, f.storm.xy() + Vec2::X * x);
        assert!(field(26.).length() > 40.);
        assert!(field(100.).length() < 20.);
        assert!(field(26.).dot(field(-26.)) < 0.);
        w.mode = Pattern::Drought;
        w.clock = 9 * u64::from(DAY);
        assert_eq!(Front::new(&w).pattern, Pattern::Drought);
    }
}
