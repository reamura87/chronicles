//! Per-occupant weather on the fixed game clock. Camera forecasts and
//! the presentation-only F11 override never feed survival.
use super::*;
use crate::first_night::forage;
use chronicles_build::town::{ThingKind, Town};
use chronicles_mind::era::Era;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Weak};

const HEARTH: GroundPoint = GroundPoint { x: 0, z: -26 };
const NEAR: i64 = 20; // decimetres, inside the circle of seats
pub(crate) const FAR: i64 = 2 * NEAR;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fire {
    pub at: GroundPoint,
    pub until: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Warmth {
    pub fire: Option<Fire>,
    // Only the portable fire belongs in saves. Rebuild the rest from the
    // roster, the player's edits and the village, independent of visibility.
    #[serde(skip)]
    pub clothes: Vec<f32>,
    #[serde(skip)]
    communal: Option<GroundPoint>,
    #[serde(skip)]
    town: Weak<Town>,
    #[serde(skip)]
    rings: Vec<GroundPoint>,
    #[serde(skip)]
    pub bandits: Option<GroundPoint>,
}

pub(crate) fn early(era: Era) -> bool {
    matches!(
        era,
        Era::Paleolithic | Era::Neolithic | Era::BronzeAge | Era::IronAge
    )
}

impl Warmth {
    /// Rebuild only if the town layout changed. Its visible fire rings may
    /// number in the dozens. Search a narrow strip instead of all the props.
    pub fn settlement(&mut self, r: &roster::Roster, town: Option<&Arc<Town>>) {
        self.communal =
            (r.procedural && !terrain::solo() && town.is_none() && early(r.era)).then_some(HEARTH);
        let Some(town) = town else {
            self.rings.clear();
            self.town = Weak::new();
            return;
        };
        if self.town.as_ptr() == Arc::as_ptr(town) {
            return;
        }
        self.town = Arc::downgrade(town);
        self.rings.clear();
        self.rings.extend(
            town.things
                .iter()
                .filter(|t| t.kind == ThingKind::Fire)
                .map(|t| GroundPoint {
                    x: (t.at[0] * 10.).round() as i32,
                    z: (t.at[1] * 10.).round() as i32,
                }),
        );
        self.rings.sort_unstable_by_key(|p| (p.z, p.x));
    }

    fn nearby(&self, p: GroundPoint, reach: i32) -> impl Iterator<Item = GroundPoint> {
        let start = self.rings.partition_point(|q| q.z < p.z - reach);
        [self.fire.map(|f| f.at), self.communal, self.bandits]
            .into_iter()
            .flatten()
            .chain(
                self.rings[start..]
                    .iter()
                    .copied()
                    .take_while(move |q| q.z <= p.z + reach),
            )
    }

    /// The stones and flames block the middle of a village fire. Approach
    /// the nearest free side, and stop as soon as full warmth is reached.
    pub fn firesides(&self, p: GroundPoint) -> impl Iterator<Item = GroundPoint> {
        const REACH: i32 = 200;
        self.nearby(p, REACH)
            .filter(move |&q| forage::distance(p, q) <= i64::from(REACH).pow(2))
            .flat_map(|at| {
                [(1, 0), (-1, 0), (0, -1), (0, 1)]
                    .map(|(x, z)| planet::destination(at, GroundPoint { x, z }, NEAR / 2))
            })
    }

    pub fn heat(&self, p: GroundPoint) -> f32 {
        self.nearby(p, FAR as i32)
            .map(|at| {
                let d2 = forage::distance(p, at);
                let outer = FAR * FAR;
                terrain::smooth((outer - d2) as f32 / (outer - NEAR * NEAR) as f32)
            })
            .fold(0., f32::max)
    }

    pub fn expire(&mut self, c: &direct::Control) {
        if self
            .fire
            .is_some_and(|f| c.water.clock >= f.until || forage::depth(c, f.at) > 0.)
        {
            self.fire = None;
        }
    }

    pub fn kindle(
        &mut self,
        c: &direct::Control,
        engine: &mut SimulationEngine,
        i: usize,
        camp: Option<&mut first_night::Camp>,
    ) -> &'static str {
        let id = direct::actor(i);
        let Some(state) = engine.world().spatial_state(&id) else {
            return "Tidak ada tempat untuk api";
        };
        let p = state.position();
        if c.cave.is_some() || c.upstairs(i) || c.roofs.covers(p) || c.rides.is_some() {
            return "Buat api di tanah terbuka";
        }
        let now = c.water.clock;
        let active = self.fire.filter(|f| f.until > now);
        let here = c.local(p);
        let flat = "Cari tanah datar dan kering untuk api unggun";
        if forage::depth(c, p) > 0. {
            return flat;
        }
        let at = if let Some(fire) = active {
            if forage::distance(p, fire.at) > NEAR * NEAR {
                return "Api unggun masih menyala di tempat lain";
            }
            if forage::depth(c, fire.at) > 0. {
                return flat;
            }
            fire.at
        } else {
            let dir = Vec2::new(c.direction.x as f32, c.direction.z as f32)
                .try_normalize()
                .unwrap_or(Vec2::NEG_Y);
            // Only on the key press, try four clear sides before consuming fuel.
            let ground = c.floor(here.x, here.y, false);
            let site = [dir, -dir, dir.perp(), -dir.perp()]
                .into_iter()
                .find_map(|way| {
                    let q = here + way;
                    let at = c.point(Vec3::new(q.x, 0., q.y));
                    (planet::bounds().open(at)
                        && !c.roofs.covers(at)
                        && (at.x.abs().max(at.z.abs()) > terrain::LIMIT || c.area.open(at))
                        && camp.as_ref().is_none_or(|n| n.clear_for_fire(at))
                        && forage::depth(c, at) <= 0.
                        && (c.floor(q.x, q.y, false) - ground).abs() <= 0.5)
                        .then_some(at)
                });
            let Some(at) = site else {
                return flat;
            };
            at
        };
        if let Some(night) = camp {
            if night.kit.branch == 0 {
                return "Butuh 1 dahan untuk api unggun";
            }
            night.kit.branch -= 1;
            night.kit.firewood += 1;
        } else if !engine.burn_firewood(&id) {
            return "Butuh 1 kayu untuk api unggun";
        }
        let hour = u64::from(engine.ticks_per_day()).div_ceil(24);
        let until = active.map_or(now, |f| f.until).saturating_add(hour);
        self.fire = Some(Fire { at, until });
        "Api unggun menyala satu jam lagi"
    }
}

/// Put a fur cloak over the current outfit without replacing it.
pub(crate) fn dress(i: usize, cast: &figure::Cast, edits: &mut studio::Edits) -> &'static str {
    let id = direct::actor(i);
    let Some(&p) = cast.profiles.get(&id) else {
        return "Pakaian belum siap";
    };
    let values = edits.0.entry(id).or_insert(p.sliders);
    let cloak = &mut values[profile::CLOAK];
    if profile::choice(*cloak, profile::CLOAKS.len()) == 3 {
        *cloak = profile::slot(0, profile::CLOAKS.len());
        "Melepas jubah bulu"
    } else {
        *cloak = profile::slot(3, profile::CLOAKS.len());
        "Mengenakan jubah bulu"
    }
}

/// Sorted south-west corners in global decimetres. Keep the exact painted
/// cells, including foundations whose origin is not on a metre boundary.
#[derive(Default)]
pub(crate) struct Roofs {
    cells: Vec<(i32, i32)>,
    inclined: std::collections::BTreeMap<(i32, i32), Vec<RoofPlan>>,
    pub shelters: Vec<GroundPoint>,
}

#[derive(Clone, Copy)]
struct RoofPlan {
    anchor: GroundPoint,
    bearing: chronicles_build::Bearing,
    frontage: Option<chronicles_build::Frontage>,
    mask: [u32; chronicles_build::MAX_GRID as usize],
}

impl Roofs {
    pub fn rebuild(&mut self, ledger: &chronicles_build::VillageLedger) {
        self.cells.clear();
        self.shelters.clear();
        self.inclined.clear();
        for record in ledger.buildings.values() {
            if !record.is_complete() || record.scorched() {
                continue;
            }
            let bp = &record.blueprint;
            if let Some(p) = bp.primary_interior_point() {
                self.shelters.push(p);
            }
            if bp.shaped()
                && let Some(rect) = bp.footprint_rect(0)
            {
                let mut mask = [0u32; chronicles_build::MAX_GRID as usize];
                for (&(x, z), room) in &bp.cells {
                    if room.is_indoor() {
                        mask[z as usize] |= 1u32 << x;
                    }
                }
                let plan = RoofPlan {
                    anchor: bp.origin,
                    bearing: bp.bearing,
                    frontage: bp.frontage.as_deref().copied(),
                    mask,
                };
                for x in rect.min.x.div_euclid(160)..=rect.max.x.div_euclid(160) {
                    for z in rect.min.z.div_euclid(160)..=rect.max.z.div_euclid(160) {
                        self.inclined.entry((x, z)).or_default().push(plan);
                    }
                }
                continue;
            }
            for (&(x, z), room) in &bp.cells {
                if room.is_indoor() {
                    self.cells.push((
                        bp.origin.z + i32::from(z) * 10,
                        bp.origin.x + i32::from(x) * 10,
                    ));
                }
            }
        }
        self.cells.sort_unstable();
    }

    pub fn covers(&self, p: GroundPoint) -> bool {
        if !self.inclined.is_empty()
            && self
                .inclined
                .get(&(p.x.div_euclid(160), p.z.div_euclid(160)))
                .is_some_and(|plans| {
                    plans.iter().any(|r| {
                        let (x, z) = r.frontage.as_ref().map_or_else(
                            || r.bearing.cell(r.anchor, p),
                            |f| f.cell(r.bearing, r.anchor, p),
                        );
                        let side = i32::from(chronicles_build::MAX_GRID);
                        (0..side).contains(&x)
                            && (0..side).contains(&z)
                            && r.mask[z as usize] & (1u32 << x) != 0
                    })
                })
        {
            return true;
        }
        let mut first = self.cells.partition_point(|&(z, _)| z <= p.z - 10);
        while let Some(&(z, _)) = self.cells.get(first) {
            if z > p.z {
                break;
            }
            let row = &self.cells[first..];
            let len = row.partition_point(|&(r, _)| r == z);
            let end = row[..len].partition_point(|&(_, x)| x <= p.x);
            if end != 0 && p.x - row[end - 1].1 < 10 {
                return true;
            }
            first += len;
        }
        false
    }
}

pub(crate) fn sample(
    c: &direct::Control,
    front: &weather::Front,
    p: GroundPoint,
    sheltered: bool,
    clothes: f32,
) -> (f32, f32) {
    if sheltered {
        return (0., 0.);
    }
    let (x, z) = (p.x.div_euclid(10), p.z.div_euclid(10));
    let ground = IVec2::new(x, z);
    enum Region {
        Home(biome::Climate),
        Remote(planet::Site),
    }
    let local = ground.as_vec2();
    let (climate, region) = if planet::home(x, z) {
        let base = biome::climate(local.x, local.y);
        (front.ocean.local(local, base), Region::Home(base))
    } else {
        let site = planet::site(x, z);
        (
            hydro::world::climate_at(x, z, site, front.tick),
            Region::Remote(site),
        )
    };
    // Use the game's taiga to polar band. Warm settlements skip every
    // interior, water and weather lookup below.
    if climate.temp >= 4. || c.roofs.covers(p) {
        return (0., 0.);
    }
    let (kind, wind, depth) = match region {
        Region::Remote(site) => (
            hydro::world::weather_at(
                x,
                z,
                site.zone(),
                climate,
                front.tick,
                c.water.remote_pattern(),
                c.water.day(),
            ),
            highlands::wind::Barrier::at(ground).gust(),
            c.surface(ground).site.water,
        ),
        Region::Home(base) => (
            front.kind(local, base, base.zone()),
            biome::wind_gain(local),
            c.water.depth(x, z),
        ),
    };
    let air = terrain::smooth((4. - climate.temp) / (4. - (-9.)));
    let wet = if depth > 0. { 1. } else { kind.levels().y };
    // Clothing cuts wind loss but wet garments still conduct heat. A fire
    // warms the body locally; visible breath still follows the outdoor air.
    let loss = (wind.max(1.) * (1. + wet) - clothes).max(0.);
    (air, air * loss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campfire_heat_follows_the_town_layout_and_releases_old_sites() {
        let roster = roster::Roster::classic();
        let mut warmth = Warmth::default();
        let town = Arc::new(chronicles_build::town::lay_out(
            4217,
            Era::Paleolithic,
            chronicles_mind::culture::CultureKey::RiverCurrent,
            &|_, _| Some(1.),
        ));
        warmth.settlement(&roster, Some(&town));
        assert!(!warmth.rings.is_empty());
        for &at in &warmth.rings {
            assert_eq!(warmth.heat(at), 1.);
            let seat = warmth
                .firesides(at)
                .min_by_key(|&p| p.distance_squared(at))
                .unwrap();
            assert_ne!(seat, at);
            assert_eq!(warmth.heat(seat), 1.);
        }
        let old = warmth.rings[0];
        warmth.settlement(&roster, None);
        assert_eq!(warmth.heat(old), 0.);
    }

    #[test]
    fn campfire_falloff_wraps_at_the_seam_and_does_not_stack() {
        let at = GroundPoint {
            x: planet::EAST - 10,
            z: 0,
        };
        let w = Warmth {
            fire: Some(Fire { at, until: 10 }),
            communal: Some(at),
            ..default()
        };
        let heat = |x| {
            w.heat(GroundPoint {
                x: -planet::EAST + x,
                z: 0,
            })
        };
        assert_eq!(heat(0), 1.);
        assert!(heat(20) > 0. && heat(20) < 1.);
        assert_eq!(heat(30), 0.);
        assert_eq!(heat(1000), 0.);
    }

    #[test]
    fn cover_respects_half_open_cells_porch_gaps_and_offset_rows() {
        let r = Roofs {
            cells: vec![(-15, -3), (-15, 17), (-10, 30), (5, -5)],
            ..default()
        };
        for ((x, z), covered) in [
            ((-3, -15), true),
            ((6, -6), true),
            ((7, -6), false),
            ((29, -6), false),
            ((30, -6), true),
            ((2, -5), false),
            ((-6, 5), false),
            ((-5, 5), true),
            ((1, 15), false),
        ] {
            assert_eq!(r.covers(GroundPoint { x, z }), covered);
        }
    }
}
