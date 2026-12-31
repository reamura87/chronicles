//! An ice sheet is sampled at a fixed watershed epoch. Fixed-size climate
//! history keeps travel across the globe independent of the length of a save.
use super::{massif::Summit, *};
use crate::{DAY, biome::Climate, climate, terrain::land};

const DAY_TICKS: u64 = DAY as u64;
pub(super) const INTERVAL: u64 = DAY_TICKS / 6;

pub(super) fn summer(z: i32) -> u64 {
    let day = if planet::latitude(z) > 0. { 172 } else { 355 };
    day * DAY_TICKS
}

#[derive(Default, Copy, Clone, Debug)]
struct Budget {
    snow: f32,
    thaw: f32,
}

impl Budget {
    fn weather(c: Climate) -> Self {
        Self {
            snow: smooth((1. - c.temp) / 5.) * c.moisture,
            thaw: smooth((c.temp + 0.6) / 6.) * (0.72 + 0.28 * c.moisture),
        }
    }
    fn mass(self) -> f32 {
        (self.snow - self.thaw).clamp(-1., 1.)
    }
}
#[derive(Clone, Copy)]
struct Seasons {
    stamp: (u64, u64),
    history: [climate::Ocean; 6],
}
thread_local! {
    static SEASONS:std::cell::Cell<Option<Seasons>>=const{std::cell::Cell::new(None)};
}
fn seasons(t: u64) -> Seasons {
    let stamp = (land().0, t);
    SEASONS.with(|memo| {
        if let Some(old) = memo.get()
            && old.stamp == stamp
        {
            return old;
        }
        let value = Seasons {
            stamp,
            history: std::array::from_fn(|i| {
                climate::Ocean::sample(land(), t.saturating_sub(i as u64 * 5 * DAY_TICKS))
            }),
        };
        memo.set(Some(value));
        value
    })
}

pub(super) fn update(s: &mut planet::Site, g: IVec2, peak: Summit, clock: u64) {
    let t = clock / INTERVAL * INTERVAL;
    if t == 0 || s.summit.basin <= 0. {
        return;
    }
    let air = wind::Barrier::at(g);
    let climate = seasons(t);
    let budget = |o| Budget::weather(air.air(s.seasonal(g.x, g.y, o)));
    let current = budget(climate.history[0]);
    let mut mass = 0.;
    for (i, o) in climate.history.into_iter().enumerate() {
        mass += budget(o).mass() * (6 - i) as f32 / 21.;
    }
    let age = (t as f64 / DAY_TICKS as f64).min(30.) as f32;
    evolve(s, g, peak, mass * smooth(age / 30.), current, t);
}

pub(super) const CUT: f32 = 1.72;
/// Deflect cross-flow tension cracks around rock pinnacles. Both the
/// reference ice and the moving sheet use the same material coordinates.
pub(super) fn cracks(peak: Summit, g: IVec2, slip: f32, ice: f32) -> f32 {
    if ice <= 0. {
        return 0.;
    }
    let q = (g - peak.center).as_vec2();
    let back = g - (peak.flow * slip).round().as_ivec2();
    let along = q.dot(peak.flow) / peak.radius;
    let along_m = q.dot(peak.flow) - slip;
    let axis = peak.flow.perp_dot(q) / peak.radius - 0.041 * (along * 9. + peak.phase).sin();
    let width = 0.036 + 0.052 * smooth((0.7 - along) / 0.5);
    let drift = planet::field(back.x, back.y, 1_530_773, 9951);
    let stress = planet::field(back.x, back.y, 885_317, 9952);
    let shear = planet::field(back.x, back.y, 5_419_147, 9958);
    let band = (along_m * 0.386
        + 7.6 * drift
        + 1.68 * shear
        + 3.8 * (axis / width).powi(2)
        + 0.71 * (axis * peak.radius * 0.22).sin())
    .sin();
    let split = (along_m * 0.97 + 9. * drift + 3.4 * shear - 0.21 * axis * peak.radius).sin();
    let open = smooth((band - 0.62) / 0.38);
    ice.sqrt()
        * (open + (1. - open) * 0.46 * smooth((split - 0.76) / 0.24))
        * smooth((stress + shear * 0.41 - 0.26) / 0.53)
}
fn evolve(s: &mut planet::Site, g: IVec2, peak: Summit, mass: f32, now: Budget, t: u64) {
    let sheet = &mut s.summit;
    let old = sheet.ice;
    let q = (g - peak.center).as_vec2();
    let along = q.dot(peak.flow) / peak.radius;
    let apron = smooth((along - 0.22) / 0.53);
    // A shallow tongue retreats first. The concentrated midstream moves
    // ahead of its margins. Crevasses follow this flow in material space.
    let advance = mass * (0.12 + 0.51 * apron);
    let next = (old + advance * sheet.basin).clamp(0., 1.);
    let travel = ((t as f64 / DAY_TICKS as f64) * 0.34).rem_euclid(8192.) as f32;
    let slip = travel * (0.32 + 0.68 * sheet.basin);
    let fracture = cracks(peak, g, slip, next);
    let change = (next - old) * 13. + CUT * (old * sheet.fracture - next * fracture);
    s.bed += change;
    sheet.fracture = fracture;
    sheet.ice = next;
    sheet.melt = now.thaw * next * (0.42 + 0.58 * apron);
    sheet.snow_bias += now.thaw * 4.;
    s.climate.moisture = (s.climate.moisture + 0.23 * sheet.melt).min(1.);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summer_lowers_the_actual_valley_surface_and_releases_water() {
        crate::terrain::elsewhere(Some(4217));
        let p = Summit::locate(massif::Form::Horn, true).unwrap();
        let before = planet::site(p.x, p.y);
        let mut warm = before;
        update(&mut warm, p, Summit::at(p).unwrap(), summer(p.y));
        assert!(warm.summit.melt > 0.1, "{:?}", warm.summit);
        assert!(warm.summit.ice < before.summit.ice && warm.bed < before.bed);
        assert!(warm.climate.moisture >= before.climate.moisture);
        let mut replay = before;
        update(
            &mut replay,
            p,
            Summit::at(p).unwrap(),
            summer(p.y) + INTERVAL - 1,
        );
        assert_eq!(replay.bed, warm.bed);
        crate::terrain::elsewhere(None);
    }

    #[test]
    fn warming_thins_the_tongue_feeds_runoff_and_advects_fractures() {
        crate::terrain::elsewhere(Some(4217));
        let g = Summit::locate(massif::Form::Horn, true).unwrap();
        let v = Summit::at(g).unwrap();
        let s = planet::site(g.x, g.y);
        let b = |temp| {
            Budget::weather(Climate {
                temp,
                moisture: 0.84,
                elevation: 17.,
            })
        };
        let (cold, warm) = (b(-5.), b(8.));
        let (mut a, mut m) = (s, s);
        evolve(&mut a, g, v, cold.mass(), cold, DAY_TICKS * 45);
        evolve(&mut m, g, v, warm.mass(), warm, DAY_TICKS * 45);
        assert!(m.bed < a.bed && m.summit.ice < a.summit.ice && m.summit.melt > 0.);
        let mut changes = 0;
        for i in -60..60 {
            let p = g + IVec2::X * i;
            let mut init = planet::site(p.x, p.y);
            let start = init.summit.fracture;
            update(&mut init, p, v, DAY_TICKS * 15);
            changes += usize::from((init.summit.fracture - start).abs() > 0.03);
            let mut replay = planet::site(p.x, p.y);
            update(&mut replay, p, v, DAY_TICKS * 15);
            assert_eq!(replay.bed, init.bed);
        }
        assert!(changes > 0);
        crate::terrain::elsewhere(None);
    }
}
