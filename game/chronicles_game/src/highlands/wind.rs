//! Prevailing circulation follows latitude. Sample several points on the
//! incoming trajectory, retaining the height of the last windward barrier.
//! No weather or water query below this layer (runoff calls it in turn).
use super::*;
use crate::{biome::Climate, climate, terrain::land};

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Barrier {
    pub lift: f32,
    pub lee: f32,
}
type Sample = Option<(u64, IVec2, Barrier)>;
thread_local! {
    static AIR:std::cell::RefCell<[Sample;256]>=const {std::cell::RefCell::new([None;256])};
}

impl Barrier {
    fn profile(bed: f32, incoming: [f32; 5]) -> Self {
        let mut rise = 0f32;
        let mut drop = 0f32;
        for (up, d) in incoming.into_iter().zip([240., 600., 1200., 5200., 16000.]) {
            let diff = (bed.max(0.) - up.max(0.)) / (80. + 0.026 * d);
            rise = rise.max(diff);
            drop = drop.max(-diff);
        }
        // A crest between the moist source and this point casts a rain
        // shadow even when a more distant upwind station is at sea level.
        let lee = smooth(drop);
        Self {
            lift: smooth(rise) * (1. - lee),
            lee,
        }
    }
    fn node(p: IVec2) -> Self {
        let g = IVec2::new(planet::wrap(p.x * 128), p.y * 128);
        let seed = land().0;
        AIR.with_borrow_mut(|cache| {
            let slot = &mut cache[(p.x + 37 * p.y).rem_euclid(256) as usize];
            if let Some((s, k, v)) = *slot
                && s == seed
                && k == g
            {
                return v;
            }
            let wind = climate::circulation(planet::latitude(g.y)).normalize_or_zero();
            let heights = [240., 600., 1200., 5200., 16000.].map(|d| {
                let q = g - (wind * d).round().as_ivec2();
                planet::site(q.x, q.y).bed
            });
            let result = Self::profile(planet::site(g.x, g.y).bed, heights);
            *slot = Some((seed, g, result));
            result
        })
    }
    pub fn at(g: IVec2) -> Self {
        let base = IVec2::new(g.x.div_euclid(128), g.y.div_euclid(128));
        let t = (g - base * 128).as_vec2() / 128.;
        let mix = |a: Self, b: Self, w: f32| Self {
            lift: a.lift + (b.lift - a.lift) * w,
            lee: a.lee + (b.lee - a.lee) * w,
        };
        let row = |p| mix(Self::node(p), Self::node(p + IVec2::X), t.x);
        mix(row(base), row(base + IVec2::Y), t.y)
    }
    pub fn air(self, mut c: Climate) -> Climate {
        c.temp += 3.8 * self.lee - 1.2 * self.lift;
        c.moisture = (c.moisture + 0.26 * self.lift - 0.36 * self.lee).clamp(0., 1.);
        c
    }
    pub fn gust(self) -> f32 {
        1. + 0.68 * self.lee
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windward_rain_and_foehn_follow_the_barrier() {
        let air = Climate {
            temp: 11.,
            moisture: 0.56,
            elevation: 8.,
        };
        let wet = Barrier::profile(1400., [1200., 850., 500., 20., 0.]);
        let dry = Barrier::profile(850., [1180., 1400., 800., 100., 0.]);
        let (a, b) = (wet.air(air), dry.air(air));
        assert!(a.moisture > air.moisture && b.moisture < air.moisture);
        assert!(a.temp < air.temp && b.temp > air.temp && dry.gust() > wet.gust());
        let day = crate::daylight::Day::sample(60, 120, 0.);
        assert!(matches!(
            crate::weather::forecast(a, Zone::Alpine, day, 0.27),
            crate::weather::Kind::Rain
        ));
        assert!(matches!(
            crate::weather::forecast(b, Zone::Alpine, day, 0.27),
            crate::weather::Kind::Clear | crate::weather::Kind::Cloud
        ));
    }
}
