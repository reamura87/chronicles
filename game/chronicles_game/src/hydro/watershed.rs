//! Rain and melt-free surface runoff, with an open coastal boundary.
//! Rates are accelerated to suit the game's two ticks per second.
use super::*;
use crate::{biome, relief, terrain};
use bevy::prelude::*;
use std::sync::{Arc, OnceLock, RwLock};
use weather::{Front, Kind, Pattern};

struct Site {
    climate: biome::Climate,
    sea: bool,
    channel: bool,
    retention: u8,
    // Additional drying opportunities per 16 ticks in descending air.
    foehn: u64,
    phase: u64,
}

fn sites() -> Arc<(u64, Vec<Site>)> {
    type SiteCache = OnceLock<RwLock<Option<Arc<(u64, Vec<Site>)>>>>;
    let region = terrain::land();
    static CACHE: SiteCache = OnceLock::new();
    let lock = CACHE.get_or_init(|| RwLock::new(None));
    if let Some(hit) = lock
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .filter(|c| c.0 == region.0)
        .cloned()
    {
        return hit;
    }
    let list: Vec<Site> = (0..COUNT)
        .map(|i| {
            let (x, z) = point(i);
            let (u, v) = (x as f32, z as f32);
            let climate = biome::climate(u, v);
            Site {
                climate,
                foehn: (biome::exposure(u, v, climate.elevation).1 * 5.).round() as u64,
                sea: region.ocean(u, v) <= 0.,
                channel: (u - region.river(v)).abs() < region.width(v) + 0.6,
                retention: (9. + 18. * climate.moisture + 10. * region.hash(x, z, 6302)) as u8,
                phase: (region.hash(x, z, 6303) * 256.) as u64,
            }
        })
        .collect();
    let built = Arc::new((region.0, list));
    *lock.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(built.clone());
    built
}

impl Water {
    pub(super) fn rainfall(&mut self, front: Front, m: &mut Motion) {
        let sites_arc = sites();
        let drought = front.pattern == Pattern::Drought;
        let mut loss = 0u32;
        let mut catchment = 0;
        for (i, site) in sites_arc.1.iter().enumerate() {
            if site.sea || i % N == N - 1 {
                continue;
            }
            let (x, z) = point(i);
            let p = Vec2::new(x as f32, z as f32);
            let c = front.ocean.local(p, site.climate);
            let phase = front.pulse().wrapping_add(site.phase);
            let sky = front.kind(p, site.climate, site.climate.zone());
            let rate = match sky {
                Kind::Storm => {
                    if front.pattern == Pattern::Auto {
                        1.3
                    } else {
                        2.8
                    }
                }
                Kind::Rain => {
                    if front.pattern == Pattern::Monsoon {
                        1.4
                    } else {
                        0.55
                    }
                }
                _ => 0.,
            };
            // Fractional rates are dithered in time. Snow stays out of the liquid budget.
            let rain = (rate * (0.52 + 0.68 * c.moisture) + (phase % 16) as f32 / 16.) as u32;
            m.rain += rain;
            let water = &mut self.litres[i];
            let soil = &mut self.soil[i];
            *water += rain;
            let soak = (*water)
                .min(2)
                .min(u32::from(site.retention.saturating_sub(*soil)));
            *soil += soak as u8;
            *water -= soak;
            let dry_wind = rain == 0 && (phase.wrapping_mul(5) % 16) < site.foehn;
            if rain == 0 && (drought || phase % 7 == 0 || dry_wind) && *soil > 0 {
                *soil -= 1;
                loss += 1;
            }
            // A hot dry spell also lowers the groundwater table. Thin films
            // drain quickly. Deeper, saturated catchments retain water longer.
            let evap = if drought {
                5 + (c.temp.max(0.) * 0.12) as u32 + u32::from(dry_wind)
            } else if rain == 0 && (phase % 8 == 0 || dry_wind) {
                1
            } else {
                0
            };
            let seep = if site.channel {
                0
            } else if *water > 80 {
                3
            } else {
                u32::from(phase % 2 == 0)
            };
            let lost = (*water).min(evap + seep);
            *water -= lost;
            loss += lost;
            // Part of percolation in the northern watershed reappears
            // as delayed baseflow. Deduct it from the external losses.
            if (-84..-4).contains(&z) && (x - 22).abs() < 13 && phase % 3 == 0 {
                catchment += lost.saturating_sub(evap);
            }
            if let Some(plot) = &mut self.fields[i] {
                let dry = evap.min(*plot);
                *plot -= dry;
                loss += dry;
            }
        }
        let recharge = catchment.min(100000 - self.upstream);
        self.upstream += recharge;
        let returned = self.vapor.min(m.rain);
        self.vapor -= returned;
        self.exchange += i64::from(m.rain - returned) - i64::from(loss - recharge);
    }

    pub(super) fn boundaries(&mut self, front: Front, m: &mut Motion) {
        let sites_arc = sites();
        for (i, site) in sites_arc.1.iter().enumerate() {
            if site.sea && i % N != N - 1 {
                let level = ((WATER * 1000.).round() as i32 - m.heads[i]).max(0) as u32;
                self.exchange += i64::from(level) - i64::from(self.litres[i]);
                self.litres[i] = level;
            }
        }
        let out = self.upstream.div_ceil(26).min(500);
        self.upstream -= out;
        let mut left = out;
        for z in [-126, -86, -41, -19, -8, -4] {
            let x = land().river(z as f32).round() as i32;
            let i = index(x, z);
            // Perennial springs diminish as the river approaches bankfull.
            if front.pattern != Pattern::Drought {
                let target = (land().stage(z as f32) * 1000.).round() as i32 - m.heads[i];
                let spring = (target - self.litres[i] as i32).clamp(0, 24) as u32;
                self.exchange += i64::from(spring);
                self.litres[i] += spring;
            }
            let q = if z == -4 { left } else { out / 6 };
            self.litres[i] += q;
            left -= q;
        }
        // Subsurface passage beneath the original dry crossing.
        let mouth = |z: i32| index(land().river(z as f32).round() as i32, z);
        let (a, b) = (mouth(-2), mouth(2));
        let slope = m.heads[a] + self.litres[a] as i32 - m.heads[b] - self.litres[b] as i32;
        // Hydraulic head at the crossing includes the velocity head of
        // the approach flow. Backwater can stall the passage.
        let head = (self.litres[a] / 8).min(160) as i32;
        let flow = ((slope + head).clamp(0, 400) as u32 / 4).min(self.litres[a]);
        self.litres[a] -= flow;
        self.litres[b] += flow;
        m.flux[a][1] += flow as i32;
        m.flux[b][1] += flow as i32;
        m.discharge = flow as i32;
    }

    pub(super) fn erode(&self, earth: &mut Earth, m: &Motion, front: Front) -> bool {
        if front.pulse() % 12 != 0 {
            return false;
        }
        // Pick the strongest shear in a rotating subset. This bounds both
        // mesh churn and the amount of rock transported per simulation day.
        let mut best = 0;
        let mut source = None;
        let sites_arc = sites();
        for i in ((front.pulse() / 12 % 7) as usize..COUNT).step_by(7) {
            if sites_arc.1[i].sea || self.litres[i] < 12 {
                continue;
            }
            let [a, b] = m.flux[i];
            let (x, z) = point(i);
            if (z as f32 - relief::FALL).abs() < 2. || x.abs().max(z.abs()) >= EXTENT - 1 {
                continue;
            }
            let (u, v) = if a.abs() > b.abs() {
                (x + a.signum(), z)
            } else {
                (x, z + b.signum())
            };
            let slope = (m.heads[i] - m.heads[index(u, v)]).clamp(0, 500);
            let shear = (a.abs() + b.abs()) * (slope + 25);
            if shear > best && shear > 1400 && earth.wear(x, z) > -420 {
                source = Some((x, z, u, v));
                best = shear;
            }
        }
        let mut changed = false;
        if let Some((x, z, u, v)) = source {
            let amount = (best / 1500).clamp(2, 18) as i16;
            if earth.weather(x, z, -amount) {
                changed = true;
                // Coarser material settles at the first slower reach.
                let (mut i, mut j) = (u, v);
                for _ in 0..8 {
                    if i.abs().max(j.abs()) >= EXTENT {
                        break;
                    }
                    let [a, b] = m.flux[index(i, j)];
                    if a.abs() + b.abs() < 16 {
                        earth.weather(i, j, amount / 2);
                        break;
                    }
                    if a.abs() > b.abs() {
                        i += a.signum();
                    } else {
                        j += b.signum();
                    }
                }
            }
        }
        // Wave attack is concentrated around the waterline. Onshore winds
        // cut deeper into the exposed face than sheltered offshore winds.
        let x = (land().hash((front.pulse() / 12) as i32, 0, 9101) * 248.) as i32 - 124;
        for u in x..=x + 3 {
            let Some(z) = (83..126).find(|&z| land().coast(u as f32, z as f32) <= 0.) else {
                continue;
            };
            let wind = weather::vortex(front.storm, Vec2::new(u as f32, z as f32));
            let wave = 1.
                + land().noise(u as f32, self.clock as f32, 12., 790) * 3.
                + (-wind.y).max(0.) * 0.52;
            if self.litres[index(u, z + 1)] > 0 {
                changed |= earth.weather(u, z - 1, -(wave as i16));
                changed |= earth.weather(u, z, -(wave as i16));
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descending_wind_accelerates_soil_drying_on_the_lee_side() {
        let mut w = Water::default();
        let mut m = Motion::default();
        let sample = |strength| {
            sites()
                .1
                .iter()
                .enumerate()
                .find_map(|(i, site)| {
                    let (x, z) = point(i);
                    (x < -35
                        && z.abs() < 42
                        && site.foehn == strength
                        && site.retention >= 10
                        && w.litres[i] == 0)
                        .then_some(i)
                })
                .unwrap()
        };
        let sheltered = sample(0);
        let lee = sample(5);
        let (x, z) = point(lee);
        assert!(biome::wind_gain(Vec2::new(x as f32, z as f32)) > 1.6);
        // Hold precipitation and initial stores equal across the two sites.
        w.soil[sheltered] = 9;
        w.soil[lee] = 9;
        let sites_arc = sites();
        let mut dry = (0..12)
            .map(|slot| {
                w.clock = slot * 180;
                weather::Front::new(&w)
            })
            .find(|f| {
                [lee, sheltered].into_iter().all(|i| {
                    let (x, z) = point(i);
                    let c = sites_arc.1[i].climate;
                    !matches!(
                        f.kind(Vec2::new(x as f32, z as f32), c, c.zone()),
                        Kind::Rain | Kind::Storm
                    )
                })
            })
            .unwrap();
        for _ in 0..16 {
            w.clock += 60;
            dry.tick = w.clock;
            w.rainfall(dry, &mut m);
        }
        assert!(w.soil[lee] < w.soil[sheltered]);
    }

    #[test]
    fn storm_runoff_overflows_and_drought_exposes_bed() {
        let sites_arc = sites();
        let mut w = Water {
            mode: Pattern::Cyclone,
            ..Default::default()
        };
        let mut earth = Earth::default();
        let mut m = Motion::default();
        let mut peak = 0;
        let mut flood = 0;
        let mut ponds = 0;
        let mut peak_q = 0;
        let mut calm = 0;
        for tick in 1..=120 {
            w.simulate(&mut earth, &mut m, &Default::default());
            if tick <= 12 {
                calm += m.discharge;
            }
            let mut overflow = 0;
            let mut hollows = 0;
            let mut stream = 0;
            for i in 0..COUNT {
                if sites_arc.1[i].sea {
                    continue;
                }
                if sites_arc.1[i].channel {
                    stream += w.litres[i];
                    if m.heads[i] > -180 && w.litres[i] >= 180 {
                        overflow += 1;
                    }
                } else if w.litres[i] > 15 && w.litres[i] < 180 && m.heads[i] > 0 {
                    hollows += 1;
                }
            }
            peak = peak.max(stream);
            flood = flood.max(overflow);
            ponds = ponds.max(hollows);
            peak_q = peak_q.max(m.discharge);
        }
        let down = w.forest.toppled().count();
        println!(
            "peak {peak} overflow {flood} puddles {ponds} discharge {peak_q} calm {} down {down}",
            calm / 12
        );
        assert!(w.valid() && earth.valid());
        assert!(flood > 0 && ponds > 0 && peak_q > 2 * calm / 12 && down > 0);
        let mut storm = Water {
            mode: Pattern::Cyclone,
            ..Default::default()
        };
        for (id, t, [x, z]) in w.forest.toppled() {
            storm.clock = t;
            let force = weather::vortex(
                Front::new(&storm).storm,
                Vec2::new(crate::scene_units(id.x), crate::scene_units(id.z)),
            );
            assert!(
                force
                    .normalize()
                    .dot(Vec2::new(x as f32, z as f32).normalize())
                    > 0.999
            );
        }
        assert!((-125..=125).any(|x| (84..127).any(|z| earth.wear(x, z) < 0)));
        assert!((-125..=125).any(|x| (-125..80).any(|z| earth.wear(x, z) < 0)));
        assert_eq!(earth.soil(), 0);
        let bytes = serde_json::to_vec(&(&w, &earth)).unwrap();
        let (mut copy, mut ground): (Water, Earth) = serde_json::from_slice(&bytes).unwrap();
        w.simulate(&mut earth, &mut m, &Default::default());
        copy.simulate(&mut ground, &mut Motion::default(), &Default::default());
        assert_eq!(w, copy);
        assert_eq!(earth, ground);
        w.mode = Pattern::Drought;
        for _ in 0..240 {
            w.simulate(&mut earth, &mut m, &Default::default());
        }
        let dry: u32 = (-100..70)
            .map(|z| w.at(land().river(z as f32).round() as i32, z))
            .sum();
        println!("dry channel {dry} sea {}", w.at(0, 124));
        assert!(w.valid() && earth.valid());
        assert_eq!(dry, 0);
        assert!(w.at(0, 124) > 500);
    }
}
