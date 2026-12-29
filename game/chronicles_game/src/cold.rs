//! Per-occupant weather on the fixed game clock. Camera forecasts and
//! the presentation-only F11 override never feed survival.
use super::*;
use chronicles_mind::body::Cold;

/// Sorted south-west corners in global decimetres. Keep the exact painted
/// cells, including foundations whose origin is not on a metre boundary.
#[derive(Default)]
pub(crate) struct Roofs {
    cells: Vec<(i32, i32)>,
    pub shelters: Vec<GroundPoint>,
}

impl Roofs {
    pub fn rebuild(&mut self, ledger: &chronicles_build::VillageLedger) {
        self.cells.clear();
        self.shelters.clear();
        for record in ledger.buildings.values() {
            if !record.is_complete() || record.scorched() {
                continue;
            }
            let bp = &record.blueprint;
            if let Some(p) = bp.primary_interior_point() {
                self.shelters.push(p);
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

pub(crate) fn step(
    body: &mut Cold,
    c: &direct::Control,
    front: &weather::Front,
    p: GroundPoint,
    sheltered: bool,
    hours: f32,
) {
    if sheltered {
        body.advance(0., 0., hours);
        return;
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
        body.advance(0., 0., hours);
        return;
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
    body.advance(air, air * wind.max(1.) * (1. + wet), hours);
}

#[cfg(test)]
mod tests {
    use super::*;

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
