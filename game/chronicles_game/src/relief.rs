//! Regional relief, sea and river stages outside the original closed basin.
use super::terrain::{Region, WATER, smooth};

pub const FALL: f32 = -72.;
pub const DROP: f32 = 6.4;

impl Region {
    // Warm-water arm of the ocean straddling the date line.
    pub fn gulf(self,x:f32,z:f32)->f32 {
        let edge=super::terrain::HALF as f32-super::terrain::longitude(x).abs();
        let width=17.+self.hash(0,0,9702)*10.;
        let north=34.+self.hash(0,1,9703)*12.;
        let distance=edge.hypot((north-z).max(0.)*1.6);
        distance-width+5.*(self.noise(edge,z,16.,9704)-0.5)
    }
    pub fn ocean(self,x:f32,z:f32)->f32 {
        self.coast(x,z).min(self.gulf(x,z))
    }
    pub fn coast(self, x: f32, z: f32) -> f32 {
        if self.is_classic() {
            let edge = 106. + 9. * (x * 0.061).sin() + 14. * (self.noise(x, z, 26., 908) - 0.5);
            return edge - z;
        }
        let g = self.geo();
        let proj = x * g.coast_dir.x + z * g.coast_dir.y;
        let perp = x * (-g.coast_dir.y) + z * g.coast_dir.x;
        let edge = g.coast_dist
            + 11.0 * (perp * g.coast_freq + g.coast_phase).sin()
            + 16.0 * (self.noise(x + g.noise_off.x, z + g.noise_off.y, 26., 908) - 0.5);
        edge - proj
    }
    pub fn stage(self, z: f32) -> f32 {
        if self.is_classic() {
            return WATER + DROP * smooth(FALL - z) + 0.013 * (-z - 42.).max(0.);
        }
        let fz = self.fall_z();
        let has_fall = self.coast(self.river(fz), fz) > 14.0;
        if has_fall {
            WATER + DROP * smooth(fz - z) + 0.013 * (-z - 42.).max(0.)
        } else {
            let mouth_fade = smooth((self.coast(self.river(z), z) - 8.0) / 12.0);
            WATER + 0.010 * (-z - 42.).max(0.) * mouth_fade
        }
    }
    pub fn width(self, z: f32) -> f32 {
        if self.is_classic() {
            return 1.68 + smooth((z.abs() - 40.) / 15.) * (0.97 + 0.91 * self.noise(z, 7., 13., 932))
                + 2.4 * smooth((z - 81.) / 29.)
                + 1.4 * smooth(1. - (z - FALL - 3.).abs() / 5.);
        }
        let g = self.geo();
        let rx = self.river(z);
        let mouth = smooth((28.0 - self.coast(rx, z)) / 22.0);
        let pool = smooth(1.0 - (z - g.fall_z - 3.0).abs() / 5.0);
        g.river_width
            + 0.75 * self.noise(z + g.noise_off.y, 7. + g.noise_off.x, 14., 932)
            + 2.4 * mouth
            + 1.3 * pool
    }
    pub fn outer(self, x: f32, z: f32, old: f32) -> f32 {
        let distance = x.abs().max(z.abs());
        let river = (x - self.river(z)).abs() - self.width(z);
        let coast = self.coast(x, z);
        let ridge = 1. - (self.noise(x, z, 33., 861) * 2. - 1.).abs();
        let detail = self.noise(x, z, 6., 862);
        let shelf = smooth((ridge + 0.11 * detail - 0.705) * 15.);
        let mountain = smooth((-x - 14.) / 46.) * smooth((75. - z.abs()) / 33.);
        let bluff = smooth((x - 3.) / 7.)
            * smooth((72. - x) / 17.)
            * smooth((FALL - z + 0.18 * (river - 1.).max(0.)) * 0.86);
        let high = 1.73
            + 3.4 * ridge
            + 0.51 * detail
            + 4.2 * shelf
            + mountain * (9. + 13. * ridge * ridge)
            + bluff * DROP;
        // A continuous graded north/south trail and a westward pass.
        let grade = 1.8 + 0.013 * x.hypot(z);
        let land = grade + (high - grade) * smooth((self.path(x, z) - 1.4) / 7.);
        let bed = self.stage(z) - 0.83 + 1.35 * smooth((river + 1.15) / 2.13);
        let valley = bed + (land - bed) * smooth((river - 0.8) / 7.);
        let beach = WATER + 0.17 * coast.clamp(-12., 9.) + 0.13 * (detail - 0.5);
        let shore = beach + (valley - beach) * smooth((coast - 4.) / 14.);
        let surface = shore.min(bed + smooth((river - 0.45) / 5.) * 40.);
        let mix = smooth((distance - 40.) / 14.);
        old + (surface - old) * mix
    }
    pub fn outer_depth(self, x: i32, z: i32, bed: f32) -> f32 {
        if x.abs().max(z.abs()) <= 40 {
            return 0.;
        }
        let (x, z) = (x as f32, z as f32);
        let level = if (x - self.river(z)).abs() < self.width(z) + 1. {
            self.stage(z)
        } else {
            WATER
        };
        (level - bed).max(0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::land;
    #[test]
    fn river_is_continuous_from_headwaters_to_sea() {
        for z in (-128..=128).filter(|z: &i32| z.abs() > 40) {
            let x = land().river(z as f32).round() as i32;
            let bed = land().vertex(x, z);
            assert!(land().outer_depth(x, z, bed) > 0.18, "dry channel at {x}/{z}");
        }
        assert!(land().stage(FALL - 1.) - land().stage(FALL) >= DROP);
        assert!(land().vertex(0, 125) < WATER);
    }
}

// Route rainfall in descending height order. Exposed rock wears slowly,
// channels cut faster and the removed material settles on the lower cell.
// A second, simultaneous talus pass softens unstable shoulders.
pub(super) fn weather(h: &mut [f32], extent: i32) {
    use crate::terrain::land;
    let n = (2 * extent + 1) as usize;
    let mut softness = vec![0.; h.len()];
    let mut order = Vec::new();
    for i in n..h.len() - n {
        let x = (i % n) as i32 - extent;
        let z = (i / n) as i32 - extent;
        let radius = x.abs().max(z.abs());
        if radius <= 41 || radius >= extent - 2 {
            continue;
        }
        let (u, v) = (x as f32, z as f32);
        if h[i] < 0.36
            || land().path(u, v) < 2.
            || land().coast(u, v) < 6.
            || (u - land().river(v)).abs() < land().width(v) + 1.2
        {
            continue;
        }
        softness[i] =
            smooth((radius - 41) as f32 / 7.) * (0.25 + 0.75 * land().noise(u, v, 5., 1151));
        order.push(i);
    }
    let mut delta = vec![0.; h.len()];
    let mut flow = vec![1_f32; h.len()];
    for _ in 0..5 {
        order.sort_unstable_by(|&a, &b| h[b].total_cmp(&h[a]).then(a.cmp(&b)));
        flow.fill(1.);
        delta.fill(0.);
        for &i in &order {
            let mut lowest = i;
            for j in [i - 1, i + 1, i - n, i + n] {
                if h[j] < h[lowest] {
                    lowest = j;
                }
                let excess = h[i] - h[j] - 0.73;
                if excess > 0. {
                    let amount = 0.061 * excess * softness[i].min(softness[j]);
                    delta[i] -= amount;
                    delta[j] += amount;
                }
            }
            if lowest == i {
                continue;
            }
            let slope = h[i] - h[lowest];
            let transport = (0.009 * flow[i].sqrt() * slope.sqrt()).min(0.12 * slope)
                * softness[i].min(softness[lowest]);
            delta[i] -= transport;
            delta[lowest] += transport;
            flow[lowest] += 0.93 * flow[i];
        }
        for &i in &order {
            h[i] += delta[i];
        }
    }
}

#[cfg(test)]
mod erosion_tests {
    use super::*;
    use crate::terrain::{land, Region};
    #[test]
    fn erosion_is_deterministic_conservative_and_respects_the_basin() {
        let extent = 64;
        let raw: Vec<_> = (-extent..=extent)
            .flat_map(|z| {
                (-extent..=extent).map(move |x| {
                    let region = Region(land().0 + 1);
                    region.vertex(x, z)
                })
            })
            .collect();
        let mut a = raw.clone();
        let mut b = raw.clone();
        weather(&mut a, extent);
        weather(&mut b, extent);
        assert_eq!(a, b);
        let mut change = 0.;
        let mut moved = 0.;
        for (i, (&before, &after)) in raw.iter().zip(&a).enumerate() {
            let x = (i % 129) as i32 - extent;
            let z = (i / 129) as i32 - extent;
            if x.abs().max(z.abs()) <= 40 || land().path(x as f32, z as f32) < 2. {
                assert_eq!(before, after);
            }
            change += f64::from(after - before);
            moved += (before - after).abs();
        }
        assert!(change.abs() < 0.002 && moved > 10., "{change} / {moved}");
    }
}
