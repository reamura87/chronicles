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
    let radial = p - storm.xy();
    let r = radial.length().max(0.01);
    let ratio = (r / storm.w).min(storm.w / r);
    (radial.perp() - radial * 0.23) * (storm.z * ratio / r)
}

#[derive(Clone, Copy)]
pub struct Front {
    pub tick: u64,
    pub pattern: Pattern,
    pub storm: Vec4,
    day: daylight::Day,
}
impl Front {
    pub fn new(w: &hydro::Water) -> Self {
        let tick = w.clock;
        let day_len = u64::from(needs::MARKET_DAY_TICKS);
        let day = tick / day_len;
        let cycle = day / 12;
        let roll = LAND.hash(cycle as i32, 0, 7223);
        let (pattern, age) = if w.mode != Pattern::Auto {
            (w.mode, tick.saturating_sub(w.since))
        } else if w.desert || (9..=10).contains(&(day % 12)) {
            (Pattern::Drought, 0)
        } else if day % 12 == 5 && (cycle == 0 || roll < 0.58) {
            (Pattern::Cyclone, tick % day_len)
        } else if day % 12 == 3 {
            (Pattern::Monsoon, 0)
        } else {
            (Pattern::Auto, 0)
        };
        let storm = if pattern == Pattern::Cyclone {
            let t = (age % day_len) as f32 / day_len as f32;
            let envelope = smooth(t * 6.) * smooth((1. - t) * 6.);
            Vec4::new(
                20. + (roll - 0.5) * 60. + 26. * (t * 5.).sin(),
                143. - 297. * t,
                (52. + 5. * (t * 39.).sin()) * envelope,
                26.,
            )
        } else {
            Vec4::ZERO
        };
        Self {
            tick,
            pattern,
            storm,
            day: daylight::Day::sample(tick, needs::MARKET_DAY_TICKS, 0.),
        }
    }
    pub fn kind(&self, p: Vec2, c: biome::Climate, zone: biome::Zone) -> Kind {
        if self.pattern == Pattern::Drought {
            return Kind::Clear;
        }
        let slot = self.tick / 30;
        let pressure = LAND.noise(p.x, p.y, 75., slot.wrapping_add(8244));
        let mut front = pressure;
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
                let dry_temp = 14. + z * 0.238 + (LAND.noise(x, z, 36., 703) - 0.5) * 10.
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
        w.clock = 5 * 120 + 60;
        let f = Front::new(&w);
        assert_eq!(f.pattern, Pattern::Cyclone);
        assert_eq!(vortex(f.storm, f.storm.xy()), Vec2::ZERO);
        let field = |x| vortex(f.storm, f.storm.xy() + Vec2::X * x);
        assert!(field(26.).length() > 40.);
        assert!(field(100.).length() < 20.);
        assert!(field(26.).dot(field(-26.)) < 0.);
        w.clock = 9 * 120;
        assert_eq!(Front::new(&w).pattern, Pattern::Drought);
    }
}
