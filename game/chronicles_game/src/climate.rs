//! Cylindrical geography. The small playable map devotes more land to
//! middle and tropical latitudes, with a narrower Antarctic ocean.
use super::*;
use std::f32::consts::TAU;
use terrain::{land, Region, smooth};

pub fn latitude(z: f32) -> f32 {
    if !land().is_classic() {return planet::latitude(z.round() as i32);}
    let z = z.clamp(-128., 128.);
    if z < 0. {
        23. - 67. * z / 128.
    } else if z <= 78. {
        23. * (1. - z / 78.)
    } else if z < 112. {
        -(z - 78.) * 0.60
    } else {
        -20.4 - (z - 112.) * 4.35
    }
}

pub fn cell(lat: f32) -> &'static str {
    if lat.abs() >= 60. {
        "Polar"
    } else if lat.abs() >= 30. {
        "Ferrel"
    } else {
        "Hadley"
    }
}

pub fn horse(lat: f32) -> f32 {
    smooth(1. - (lat.abs() - 30.).abs() / 7.)
}
pub fn convergence(lat: f32, axis: f32) -> f32 {
    smooth(1. - (lat - axis).abs() / 11.)
}

pub fn circulation(lat: f32) -> Vec2 {
    let westerly = smooth((lat.abs() - 26.) / 8.) * smooth((64. - lat.abs()) / 8.);
    let east = 2. * westerly - 1.;
    Vec2::new(east, -lat.signum() * east * 0.36) * (1. - 0.62 * horse(lat))
}

#[derive(Clone, Copy, Default)]
pub struct Ocean {
    pub enso: f32,
    pub season: f32,
    pub axis: f32,
    pub longitude: f32,
}

impl Ocean {
    pub fn sample(world: Region, tick: u64) -> Self {
        let day = tick as f64 / f64::from(DAY);
        let year = day / 365.2425;
        let season = ((year.fract() as f32 - 0.22) * TAU).sin();
        // Each seeded multi-year interval has a warm event, a neutral
        // transition and a cold event. Both ends of a cycle meet at zero.
        let epoch = (year / 12.).floor() as i32;
        let within = year.rem_euclid(12.) as f32;
        let mut enso = 0.;
        for k in 0..3 {
            let shift = world.hash(epoch, k, 7642) * 1.4;
            let start = 4. * k as f32 + shift;
            let amplitude = 0.66 + 0.34 * world.hash(epoch, k, 7643);
            let pulse =
                |age: f32, duration: f32| smooth(age / 0.24) * smooth((duration - age) / 0.28);
            let age = within - start;
            enso += amplitude * (pulse(age, 1.03) - pulse(age - 1.24, 1.25));
        }
        Self {
            enso,
            season,
            axis: 7.5 * season + 1.4 * enso,
            longitude: world.hash(1, 2, 7528) * TAU,
        }
    }
    pub fn phase(self) -> &'static str {
        if self.enso > 0.35 {
            "El Niño"
        } else if self.enso < -0.35 {
            "La Niña"
        } else {
            "Neutral"
        }
    }
    pub fn anomaly(self, p: Vec2) -> f32 {
        let tropical = 1. - smooth(latitude(p.y).abs() / 50.);
        (p.x * TAU / 256. + self.longitude).cos() * self.enso * tropical
    }
    pub fn local(self, p: Vec2, mut c: biome::Climate) -> biome::Climate {
        let lat = latitude(p.y);
        let index = self.anomaly(p);
        let summer = self.season * lat.signum();
        let itcz = convergence(lat, self.axis);
        c.temp += summer * (lat.abs() * 0.14).min(11.) - index * 2.2;
        c.moisture =
            (c.moisture + 0.34 * index + 0.23 * itcz - 0.10 * summer * horse(lat)).clamp(0., 1.);
        c
    }
}

pub fn wind_at(p: Vec2) -> Vec2 {
    circulation(latitude(p.y))
}

// Search the generated coastline. A cyclone needs warm water, spin,
// moisture and weak shear. The equatorial convergence belt can support
// thunderstorms even where rotation is too weak for a cyclone.
pub fn genesis(world: Region, ocean: Ocean, day: u64, manual: bool) -> Option<Vec2> {
    let day = day as i32;
    let mut best = None;
    let mut score = 0.;
    for k in 0..32 {
        let southern = !manual && k % 3 == 0;
        let x = if southern {
            world.hash(day, k, 8011) * 244. - 122.
        } else {
            108. + 18. * world.hash(day, k, 8011)
        };
        let z = if southern {
            96. + world.hash(day, k, 8012) * 17.
        } else {
            32. + world.hash(day, k, 8012) * 22.
        };
        let p = Vec2::new(x, z);
        let lat = latitude(z);
        let warm = 30.2 - 0.16 * lat.abs() + 1.4 * ocean.season * lat.signum() + ocean.anomaly(p);
        let shear = world.hash(day, k, 8014);
        let humid = 0.69 + 0.17 * ocean.anomaly(p) + 0.15 * convergence(lat, ocean.axis);
        if !(5.0..=25.).contains(&lat.abs())
            || world.ocean(x, z) > -3.
            || (!manual && (warm < 26.5 || shear > 0.45 || humid < 0.60))
        {
            continue;
        }
        let energy = (warm - 25.).max(0.1) * humid * (1. - shear);
        if energy > score {
            score = energy;
            best = Some(p);
        }
    }
    best
}

pub fn track(origin: Vec2, t: f32, day: u64) -> Vec4 {
    let sign = latitude(origin.y).signum();
    let travel = if sign > 0. { 200. } else { 119. };
    let p = origin - Vec2::new(travel * t, sign * 94. * t * t * 1.62);
    let lat = latitude(p.y);
    let coast = land().ocean(terrain::longitude(p.x), p.y);
    let decay = 1. - 0.88 * smooth((coast - 54.).max(0.) / 116.);
    let envelope = smooth(t * 5.) * smooth((1. - t) * 4.) * (1. - smooth((lat.abs() - 28.) / 18.));
    let peak = 49. + 8. * land().hash(day as i32, 0, 7731) + 4. * (t * 39.).sin();
    Vec4::new(
        terrain::longitude(p.x),
        p.y,
        peak * decay * envelope,
        sign * 26.,
    )
}

// Inspect multi-year forcing without advancing a live character or save.
pub fn report() {
    let mut water = hydro::Water::default();
    println!(
        "Seed {}  |  12 years, 365 days per row  |  {} ticks/day",
        land().0, DAY
    );
    println!("Year    El Nino days   La Nina days   Neutral days    Cyclones");
    for year in 0..12 {
        let mut days = [0; 3];
        let mut storms = 0;
        for d in year * 365..(year + 1) * 365 {
            water.clock = d * u64::from(DAY) + landfall_time(d) + 120;
            let front = weather::Front::new(&water);
            days[if front.ocean.enso > 0.35 {
                0
            } else if front.ocean.enso < -0.35 {
                1
            } else {
                2
            }] += 1;
            storms += i32::from(front.pattern == weather::Pattern::Cyclone);
        }
        println!(
            "{:>4} {:>14} {:>14} {:>14} {:>11}",
            year + 1,
            days[0],
            days[1],
            days[2],
            storms
        );
    }
}

pub fn landfall_time(day: u64) -> u64 {
    (land().hash(day as i32, 0, 7224) * (DAY - 360) as f32) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiyear_cycle_is_regional_periodic_in_longitude_and_seeded() {
        let mut phases = [false; 3];
        let mut different = false;
        for day in (0..4380).step_by(23) {
            let tick = day * DAY as u64;
            let o = Ocean::sample(land(), tick);
            phases[if o.enso > 0.35 {
                0
            } else if o.enso < -0.35 {
                1
            } else {
                2
            }] = true;
            let p = Vec2::new(12., 78.);
            assert!((o.anomaly(p) - o.anomaly(p + Vec2::X * 256.)).abs() < 0.00001);
            assert!((o.anomaly(p) + o.anomaly(p - Vec2::X * 128.)).abs() < 0.00001);
            different |= o.enso != Ocean::sample(Region(land().0 + 1), tick).enso;
        }
        assert_eq!(phases, [true; 3]);
        assert!(different);
    }

    #[test]
    fn cyclones_start_over_warm_water_off_the_equator() {
        for seed in [1, 91, land().0, 987654] {
            let r = Region(seed);
            let mut storms = 0;
            for day in 0..365 {
                let ocean = Ocean::sample(r, day * DAY as u64);
                if let Some(p) = genesis(r, ocean, day, false) {
                    let lat = latitude(p.y);
                    assert!(r.ocean(p.x, p.y) <= -3.);
                    assert!((5.0..=25.).contains(&lat.abs()));
                    assert!(
                        30.2 - 0.16 * lat.abs()
                            + 1.4 * ocean.season * lat.signum()
                            + ocean.anomaly(p)
                            >= 26.5
                    );
                    storms += 1;
                }
            }
            assert!(storms > 0);
        }
    }

    #[test]
    fn latitude_drives_circulation_and_thunderstorms() {
        assert!(circulation(17.).x < 0. && circulation(45.).x > 0. && circulation(70.).x < 0.);
        assert!(horse(30.) > 0.99 && convergence(0., 0.) > 0.99);
        let mut w = hydro::Water::default();
        let mut thunder = 0;
        let mut subtropical = 0;
        for slot in 0..200 {
            w.clock = slot * 2400;
            let f = weather::Front::new(&w);
            let p = Vec2::new(18., 78. - f.ocean.axis / 0.295);
            let q = Vec2::new(18., -13.);
            let kind = |p: Vec2| {
                let c = biome::climate(p.x, p.y);
                f.kind(p, c, c.zone())
            };
            thunder += i32::from(kind(p) == weather::Kind::Storm);
            subtropical += i32::from(matches!(
                kind(q),
                weather::Kind::Rain | weather::Kind::Storm
            ));
        }
        assert!(
            thunder > subtropical && thunder > 16,
            "{thunder}/{subtropical}"
        );
    }
}
