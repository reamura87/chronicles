//! Background recruitment for forests outside the resident simulation.
//! Sparse seed sources are replayable from the seed and growing time. The
//! persisted harvest ledger overrides them, as it does the original trees.
use super::*;
use hydro::world::Epoch;
use terrain::Prop;

fn recruits(corner: IVec2, age: u64, adults_only: bool) -> Vec<Prop> {
    let mut out = Vec::new();
    if age == 0 || corner.y.abs() >= planet::POLE / 10 || corner.abs().max_element() < 160 {
        return out;
    }
    let air = climate::circulation(planet::latitude(corner.y));
    let dir = air.normalize_or_zero();
    if dir == Vec2::ZERO {
        return out;
    }
    let mut candidates = Vec::new();
    let native = planet::trees(corner);
    // Backtrack to upwind stands rather than advancing every tree on the
    // planet. The receiving tile owns the result even across the date line.
    for dx in [0, -(dir.x.signum() as i32)] {
        let source = IVec2::new(planet::wrap(corner.x + dx * 16), corner.y);
        let salt = 9540;
        let parents = if dx == 0 {
            native.clone()
        } else {
            planet::trees(source)
        };
        if parents.is_empty() {
            continue;
        }
        for k in 0..3 {
            let key = salt + k * 8;
            // Cohorts share the weather at the time of the seed drop.
            let born = 1 + (land().hash(source.x, source.y, key) * 8.) as u64 * 12;
            if born > age {
                continue;
            }
            let seeds = Epoch::growing_season(born);
            let pick = (land().hash(source.x, source.y, key + 1) * parents.len() as f32) as usize;
            let parent = parents[pick];
            let mut p = IVec2::new(parent.x.div_euclid(10), parent.z.div_euclid(10));
            let along = 4. + 11. * air.length() * land().hash(p.x, p.y, key + 2);
            let across = 4. * (land().hash(p.x, p.y, key + 3) - 0.5);
            p += (dir * along + dir.perp() * across).round().as_ivec2();
            p.x = planet::wrap(p.x);
            let Some(bank) = dispersal::drift_world(seeds, p, key + 4) else {
                continue;
            };
            let delta = IVec2::new(planet::wrap(bank.x - corner.x), bank.y - corner.y);
            if delta.min_element() < 2 || delta.max_element() > 13 {
                continue;
            }
            let s = seeds.at(bank.x, bank.y);
            if s.channel || s.site.ocean || s.site.bed < 0.18 || s.site.summit.growth() < 0.4 {
                continue;
            }
            let c = hydro::world::climate_at(bank.x, bank.y, s.site, born * PERIOD);
            let quality = vitality(s.site.zone(), c.temp, 0.6 * c.moisture + 0.4 * s.soil, 0);
            if quality == 0 {
                continue;
            }
            let growth = (age - born + 1)
                .saturating_mul(u64::from(quality))
                .min(u64::from(MATURE));
            if growth < 120 {
                continue;
            }
            let child = Prop {
                x: bank.x * 10 + 4,
                z: bank.y * 10 + 4,
                rock: false,
                size: (0.20 + 0.82 * growth as f32 / f32::from(MATURE))
                    * (0.83 + 0.32 * land().hash(bank.x, bank.y, key + 5)),
                tint: land().hash(bank.x, bank.y, key + 6),
            };
            candidates.push((born + 120_u64.div_ceil(u64::from(quality)), child, growth));
        }
    }
    // First germination wins. A slower neighbour must never displace an
    // existing tree or change the resource identity on a later save.
    candidates.sort_by_key(|(time, prop, _)| (*time, prop.id()));
    let mut occupied = native;
    for (_, child, growth) in candidates {
        if occupied
            .iter()
            .any(|t| child.id().position().distance_squared(t.id().position()) < 25 * 25)
        {
            continue;
        }
        occupied.push(child);
        if !adults_only || growth >= u64::from(MATURE) {
            out.push(child);
        }
    }
    out
}

pub(crate) fn possible(corner: IVec2, id: NodeId) -> bool {
    id.x.rem_euclid(10) == 4
        && id.z.rem_euclid(10) == 4
        && recruits(corner, 10000, true).iter().any(|p| p.id() == id)
}

#[test]
fn unvisited_woodland_matures_without_camera_or_resident_and_retains_ids() {
    let p = hydro::world::example();
    let base = IVec2::new(p.x.div_euclid(16), p.y.div_euclid(16)) * 16;
    let mut established = 0;
    for i in -5..=5 {
        for j in -5..=5 {
            let corner = base + IVec2::new(i, j) * 16;
            assert!(recruits(corner, 0, false).is_empty());
            for tree in recruits(corner, 750, true) {
                established += 1;
                assert!(possible(corner, tree.id()));
                assert!(
                    recruits(corner, 750, false)
                        .iter()
                        .any(|p| p.id() == tree.id())
                );
            }
        }
    }
    assert!(established > 0);
}

impl direct::Control {
    pub fn woodland(&self, corner: IVec2, adults_only: bool) -> Vec<Prop> {
        self.stand(corner, adults_only, false)
    }

    pub(crate) fn stand(&self, mut corner: IVec2, adults_only: bool, snags: bool) -> Vec<Prop> {
        corner.x = planet::wrap(corner.x);
        let mut trees = planet::trees(corner);
        let age = self.water.epoch().growth;
        if age >= 6 {
            let eco = &self.water.ecology;
            trees.extend(recruits(corner, age, adults_only).into_iter().filter(|p| {
                !country::cleared(p.id())
                    && !eco
                        .colonists(corner)
                        .any(|t| p.id().position().distance_squared(t.id().position()) < 25 * 25)
            }));
        }
        if let Some(v) = cave::at(corner) {
            trees.retain(|t| !v.mouth_clear(t.id().position()));
        }
        // Filter only the visible and harvestable stand. Saved seed parents
        // and the catalogue used for validating older harvests stay intact.
        trees.retain_mut(|tree| {
            let p = IVec2::new(tree.x.div_euclid(10), tree.z.div_euclid(10));
            let mut s = self.surface(p);
            // The original stand determines which trunks are left standing.
            // Harvest and seed queries see only the surviving trees.
            if s.site.summit.scorch > 0.5 {
                if !snags || s.site.summit.lava > 0.5 {
                    return false;
                }
                s.site.summit = planet::site(p.x, p.y).summit;
            }
            // Deposits inhibit germination, but a standing tree does not
            // disappear merely because a plume passes over its crown.
            s.site.summit.ash = 0.;
            if s.site.summit.ice > 0.1 || s.site.summit.growth() < 0.25 || s.site.summit.trail > 0.1
            {
                return false;
            }
            if s.site.bed <= highlands::FOOT || s.channel {
                return true;
            }
            let h = highlands::habitat(self, p, s.site);
            tree.size *= 1. - h.weight * (0.44 - 0.48 * h.forest);
            land().hash(p.x, p.y, 9824) < h.tree_cover()
        });
        trees
    }
}
