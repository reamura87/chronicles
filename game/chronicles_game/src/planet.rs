//! Global coordinates are signed decimetres. Render vertices stay within a
//! few kilometres of the origin. No planet-sized arrays or f32 longitudes.
use super::*;
use chronicles_core::harvest::NodeId;
use terrain::{HALF, land, WATER, smooth};

pub const WIDTH: i32 = 40_075_264;
pub fn rebase(
    mut c: ResMut<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
) {
    if let Some(s) = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
    {
        c.origin = origin(s.position());
        let time = c.water.epoch();
        c.window.update(s.position(), time);
        c.refresh_trees(s.position());
    }
}
pub const EAST: i32 = WIDTH * 5;
pub const POLE: i32 = 100_019_200;
pub const SPEED: [u32; 7] = [1, 10, 100, 1000, 10000, 100000, 1000000];

pub fn wrap(x: i32) -> i32 {
    (x + WIDTH / 2).rem_euclid(WIDTH) - WIDTH / 2
}
pub fn home(x: i32, z: i32) -> bool {
    x.abs().max(z.abs()) <= HALF
}
pub fn origin(p: GroundPoint) -> IVec2 {
    if p.x.abs().max(p.z.abs()) < 5120 {
        return IVec2::ZERO;
    }
    // Keep the projected terrain away from fixed home landmarks.
    IVec2::new(
        p.x.div_euclid(5120) * 512 - 1024,
        p.z.div_euclid(5120) * 512 - 1024,
    )
}
pub fn latitude(z: i32) -> f32 {
    (-90. * z as f64 / (POLE as f64 / 10.)).clamp(-90., 90.) as f32
}
pub fn longitude(x: i32) -> f64 {
    wrap(x) as f64 * 360. / WIDTH as f64
}
pub fn bounds() -> chronicles_core::WalkArea {
    chronicles_core::WalkArea {
        bounds: direct::rect(0, 0, EAST, POLE),
        obstacles: vec![],
    }
}

pub fn destination(p: GroundPoint, d: GroundPoint, n: i64) -> GroundPoint {
    let x = i64::from(p.x) + n * i64::from(d.x);
    let z = i64::from(p.z) + n * i64::from(d.z);
    let half = i64::from(EAST);
    GroundPoint {
        x: ((x + half).rem_euclid(half * 2) - half) as i32,
        z: z.clamp(-i64::from(POLE), i64::from(POLE)) as i32,
    }
}

// Periodic value noise. Only the fractional part needs single precision.
pub fn field(x: i32, z: i32, cycles: i32, key: u64) -> f32 {
    let f = cycles as f64 / WIDTH as f64;
    let (u, v) = (x as f64 * f, z as f64 * f);
    let (i, j) = (u.floor() as i32, v.floor() as i32);
    let (a, b) = (
        smooth((u - u.floor()) as f32),
        smooth((v - v.floor()) as f32),
    );
    let row = |j| {
        land().hash(i.rem_euclid(cycles), j, key)
            .lerp(land().hash((i + 1).rem_euclid(cycles), j, key), a)
    };
    row(j).lerp(row(j + 1), b)
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub bed: f32,
    pub water: f32,
    pub climate: biome::Climate,
    pub ocean: bool,
}
impl Site {
    pub fn seasonal(self, x: i32, z: i32, ocean: climate::Ocean) -> biome::Climate {
        let lat = latitude(z);
        let anomaly = (longitude(x).to_radians() + f64::from(ocean.longitude)).cos() as f32
            * ocean.enso
            * (1. - smooth(lat.abs() / 50.));
        let mut c = self.climate;
        c.moisture = (c.moisture + 0.32 * anomaly + 0.16 * climate::convergence(lat, ocean.axis))
            .clamp(0., 1.);
        c.temp += ocean.season * lat.signum() * (lat.abs() * 0.14).min(11.) - 2. * anomaly;
        c
    }
    pub fn surface(self) -> f32 {
        self.bed + self.water
    }
    pub fn zone(self) -> biome::Zone {
        if self.climate.temp < -10. {
            biome::Zone::Polar
        } else if self.bed > 3100. {
            biome::Zone::Alpine
        } else {
            self.climate.zone()
        }
    }
}

pub fn expedition() -> GroundPoint {
    let z = -3_500_000;
    let mut best = GroundPoint {
        x: 30_000_000,
        z: z * 10,
    };
    for i in 0..320 {
        let x = wrap(3_000_000 + i * 125_000);
        let s = site(x, z);
        if !s.ocean {
            best.x = x * 10;
        }
        if (350.0..1900.0).contains(&s.bed) && s.climate.moisture > 0.25 {
            break;
        }
    }
    best
}

pub fn site(x: i32, z: i32) -> Site {
    let x = wrap(x);
    let radius = x.abs().max(z.abs());
    let lat = latitude(z);
    let n = |cycles, key| field(x, z, cycles, key);
    let continents =
        0.58 * n(8, 9000) + 0.26 * n(19, 9001) + 0.11 * n(63, 9002) + 0.05 * n(230, 9003);
    let coast = continents - 0.52 + 0.014 * (n(1700, 9004) - 0.5);
    let relief = (1. - (2. * n(120, 9005) - 1.).abs()).powi(4);
    let foothills = smooth(coast / 0.06);
    let ridges = relief * smooth((n(31, 9008) - 0.38) * 3.);
    let rise = coast * 4300. + foothills * (3700. * ridges + 220. * n(2400, 9009));
    let detail = (n(28100, 9010) - 0.5) * 78.
        + (n(226000, 9011) - 0.5) * 8.
        + (n(2500000, 9012) - 0.5) * 0.74;
    let mut bed = WATER + rise + detail * (0.21 + 0.79 * foothills);
    // The historical watershed remains an island, grading into open ocean.
    let collar = smooth((radius as f32 - 128.) / 210.);
    let shelf = smooth((radius as f32 - 2400.) / 18000.);
    if radius < 20400 {
        let near = if radius < 338 {
            terrain::base(x.clamp(-HALF, HALF), z.clamp(-HALF, HALF))
        } else {
            0.
        };
        let island = near.lerp(-12. + detail * 0.12, collar);
        bed = island.lerp(bed, shelf);
    }
    let ocean = bed < WATER;
    let temp = 29. - 0.0061 * bed.max(0.) - lat.abs().powf(1.23) * 0.25 + 6. * (n(38, 9013) - 0.5);
    let moisture = (0.37 + 0.48 * (n(46, 9014) - 0.5) + 0.32 * climate::convergence(lat, 0.)
        - 0.32 * climate::horse(lat)
        + 0.18 * (1. - foothills)
        + 0.13 * (n(412, 9015) - 0.5))
        .clamp(0., 1.);
    let climate = biome::Climate {
        temp,
        moisture,
        elevation: (bed.max(0.) / 220.).min(15.9),
    };
    Site {
        bed,
        water: (WATER - bed).max(0.),
        climate,
        ocean,
    }
}

// Anchors are keyed by global metre coordinates. Their small render-space
// coordinates never serve as identity or random seeds.
fn anchors(corner: IVec2) -> Vec<terrain::Prop> {
    let mut out = vec![];
    if (-HALF..HALF).contains(&wrap(corner.x)) && (-HALF..HALF).contains(&corner.y) {
        return out;
    }
    for i in 0..4 {
        for j in 0..4 {
            let x = wrap(corner.x + i * 4);
            let z = corner.y + j * 4;
            if (z + 2).abs() >= POLE / 10 {
                continue;
            }
            let p = site(x + 2, z + 2);
            let density = match p.zone() {
                biome::Zone::Tropical | biome::Zone::Rainforest => 0.86,
                biome::Zone::Taiga
                | biome::Zone::Temperate
                | biome::Zone::WestEurope
                | biome::Zone::Cherry => 0.58,
                biome::Zone::Polar
                | biome::Zone::Alpine
                | biome::Zone::Desert
                | biome::Zone::Badlands => 0.,
                _ => 0.13,
            };
            if p.ocean || p.bed < WATER + 0.7 || land().hash(x, z, 9070) > density {
                continue;
            }
            let dx = 6 + (land().hash(x, z, 9071) * 28.) as i32;
            let dz = 6 + (land().hash(x, z, 9072) * 28.) as i32;
            out.push(terrain::Prop {
                x: x * 10 + dx,
                z: z * 10 + dz,
                rock: false,
                size: 0.68 + 0.64 * land().hash(x, z, 9073),
                tint: land().hash(x, z, 9074),
            });
        }
    }
    out
}

pub fn natural(id: NodeId) -> bool {
    if id.x.unsigned_abs() >= EAST as u32 || id.z.unsigned_abs() >= POLE as u32 {
        return false;
    }
    let corner = IVec2::new(id.x.div_euclid(160), id.z.div_euclid(160)) * 16;
    anchors(corner).iter().any(|tree| tree.id() == id) || ecology::wild::possible(corner, id)
}

pub fn trees(corner: IVec2) -> Vec<terrain::Prop> {
    let mut trees = anchors(corner);
    trees.retain(|t| {
        let s = hydro::world::Epoch::default().at(t.x.div_euclid(10), t.z.div_euclid(10));
        !s.channel && !s.site.ocean
    });
    trees
}

impl direct::Control {
    // Resident interaction uses a bounded catalogue. Depletion is global.
    pub fn refresh_trees(&mut self, p: GroundPoint) {
        let key = (p.x.abs().max(p.z.abs()) > terrain::LIMIT && !self.rushing())
            .then(|| IVec2::new(p.x.div_euclid(160), p.z.div_euclid(160)));
        let age = self.water.epoch().growth;
        if self.nearby == key && self.nearby_age == age {
            return;
        }
        self.nearby_age = age;
        self.nearby = key;
        self.sites.retain(|id| {
            id.x.abs().max(id.z.abs()) <= terrain::LIMIT || self.water.ecology.established(*id)
        });
        if let Some(tile) = key {
            for i in -1..=1 {
                for j in -1..=1 {
                    let corner = (tile + IVec2::new(i, j)) * 16;
                    let trees = self.woodland(corner, true);
                    self.sites.extend(trees.into_iter().map(|t| t.id()));
                }
            }
        }
    }
    pub fn rushing(&self) -> bool {
        self.fast >= 2 && (self.direction.x != 0 || self.direction.z != 0)
    }
    pub fn is_home_tile(&self, key: (i32, i32)) -> bool {
        self.origin == IVec2::ZERO && key == terrain::tile(key) && (-8..8).contains(&key.1)
    }
    pub fn tile_origin(&self, key: (i32, i32)) -> IVec2 {
        self.global(key.0 * terrain::SIDE, key.1 * terrain::SIDE)
    }
    pub fn local(&self, p: GroundPoint) -> Vec2 {
        let x = (p.x - self.origin.x * 10 + EAST).rem_euclid(EAST * 2) - EAST;
        Vec2::new(scene_units(x), scene_units(p.z - self.origin.y * 10))
    }
    /// The place in the world under a point of the scene: `local` the other
    /// way round.
    pub fn point(&self, at: Vec3) -> GroundPoint {
        let unit = |v: f32, origin: i32| (v * 10.).round() as i32 + origin * 10;
        GroundPoint {
            x: (unit(at.x, self.origin.x) + EAST).rem_euclid(EAST * 2) - EAST,
            z: unit(at.z, self.origin.y),
        }
    }
    pub fn global(&self, x: i32, z: i32) -> IVec2 {
        IVec2::new(wrap(x + self.origin.x), z + self.origin.y)
    }
    pub fn vertex(&self, x: i32, z: i32) -> f32 {
        let g = self.global(x, z);
        if home(g.x, g.y) {
            self.earth.vertex(g.x, g.y)
        } else {
            self.surface(g).site.bed
        }
    }
    pub fn floor(&self, x: f32, z: f32, water: bool) -> f32 {
        let (i, j) = (x.floor() as i32, z.floor() as i32);
        let (u, v) = (x - i as f32, z - j as f32);
        let sample = |x, z| {
            let p = self.global(x, z);
            if home(p.x, p.y) {
                self.earth.vertex(p.x, p.y)
                    + if water {
                        self.water.depth(p.x, p.y)
                    } else {
                        0.
                    }
            } else {
                let s = self.surface(p).site;
                if water { s.surface() } else { s.bed }
            }
        };
        let b = sample(i + 1, j);
        let c = sample(i, j + 1);
        if u + v <= 1. {
            sample(i, j) * (1. - u - v) + u * b + v * c
        } else {
            sample(i + 1, j + 1) * (u + v - 1.) + (1. - v) * b + (1. - u) * c
        }
    }
    pub fn on_sea(&self, p: GroundPoint) -> bool {
        let (x, z) = (p.x.div_euclid(10), p.z.div_euclid(10));
        if home(x, z) {
            land().ocean(scene_units(p.x), scene_units(p.z)) < 0.
        } else {
            site(x, z).ocean
        }
    }
    pub fn afloat(&self, x: f32, z: f32) -> bool {
        let g = self.global(x.floor() as i32, z.floor() as i32);
        if home(g.x, g.y) {
            land().ocean(x, z) < 0. && self.water.depth(g.x, g.y) > 0.16
        } else {
            self.surface(g).site.water > 0.16
        }
    }
    pub fn ground_y(&self, x: f32, z: f32) -> f32 {
        let g = self.global(x.floor() as i32, z.floor() as i32);
        let sea = !home(g.x, g.y) || land().ocean(g.x as f32, g.y as f32) < 0.;
        let base = self.floor(x, z, sea);
        if self.building_floors.is_empty() {
            return base;
        }
        let wx = x + self.origin.x as f32;
        let wz = z + self.origin.y as f32;
        for &([min_x, min_z, max_x, max_z], fy) in &self.building_floors {
            if wx >= min_x && wx <= max_x && wz >= min_z && wz <= max_z {
                return fy;
            }
        }
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distant_land_and_water_are_seeded_and_periodic() {
        let mut coasts = 0;
        let mut sea = false;
        for k in -100..100 {
            let x = k * 200_000;
            let s = site(x, 432100);
            assert_eq!(s.bed, site(x + WIDTH, 432100).bed);
            if s.ocean != sea {
                coasts += 1;
                sea = s.ocean;
            }
        }
        assert!(coasts >= 4);
        assert_eq!(latitude(POLE / 10), -90.);
        assert_eq!(latitude(-POLE / 10), 90.);
    }

    #[test]
    fn one_step_is_visible_across_date_line() {
        let p = GroundPoint {
            x: EAST - 1,
            z: POLE - 1,
        };
        let c = direct::Control {
            origin: origin(p),
            ..default()
        };
        let q = destination(p, GroundPoint { x: 1, z: 0 }, 1);
        assert!((c.local(q).distance(c.local(p)) - 0.1).abs() < 0.0002);
        assert_eq!(
            c.global(c.local(q).x as i32, c.local(q).y as i32).x,
            -WIDTH / 2
        );
    }
}
