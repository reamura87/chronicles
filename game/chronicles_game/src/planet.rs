//! Global coordinates are signed decimetres. Render vertices stay within a
//! few kilometres of the origin. No planet-sized arrays or f32 longitudes.
use super::*;
use chronicles_core::harvest::{NodeId, Source};
use terrain::{HALF, WATER, land, smooth};

pub(crate) mod atlas;
pub(crate) mod continents;
mod legacy;
thread_local! {
    static BASELINE:std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
}
// Earlier worlds keyed cave openings and harvested trees to this relief.
// Keep their lookup separate from the new volcanic drainage cache.
pub(crate) fn baseline<T>(lookup:impl FnOnce()->T)->T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {BASELINE.set(self.0);}
    }
    let _guard=Restore(BASELINE.replace(true));
    lookup()
}
pub(crate) fn original() -> bool {BASELINE.get()}
pub(crate) mod plates;
pub(crate) fn validating_old_sites() -> bool {
    legacy::active()
}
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
        if let Some(v) = c.cave
            && !v.fits(s.position())
        {
            c.cave = None;
        }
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
    latitude_in(land(), z)
}
/// Where a world begins is its own: the way from there to either pole is as
/// long, and only the degrees along it differ.
pub fn latitude_in(region: terrain::Region, z: i32) -> f32 {
    let home = realm::read(region.0).map_or(0., |r| f64::from(r.belt.sky().0));
    let t = f64::from(z) / (f64::from(POLE) / 10.);
    let far = if t < 0. { 90. - home } else { 90. + home };
    (home - far * t).clamp(-90., 90.) as f32
}
/// Where a degree of latitude lies, in metres: the other way round.
pub(crate) fn parallel_of(region: terrain::Region, lat: f32) -> i32 {
    let home = realm::read(region.0).map_or(0., |r| f64::from(r.belt.sky().0));
    let off = f64::from(lat) - home;
    let far = if off > 0. { 90. - home } else { 90. + home };
    (-off / far * (f64::from(POLE) / 10.)) as i32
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
        land()
            .hash(i.rem_euclid(cycles), j, key)
            .lerp(land().hash((i + 1).rem_euclid(cycles), j, key), a)
    };
    row(j).lerp(row(j + 1), b)
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub summit: highlands::massif::Surface,
    pub bed: f32,
    pub water: f32,
    pub climate: biome::Climate,
    pub ocean: bool,
    // Wet soil changes recruitment, not the entire climatic belt.
    region: biome::Zone,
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
    /// Permanent snow on a gentle slope, before temporary weather cover.
    /// Cold, arid heights retain less snow than moist accumulation zones.
    pub fn snow(self) -> f32 {
        if realm::read(land().0).is_none() && self.bed < highlands::FOOT {
            return 0.;
        }
        let supply = smooth((self.climate.moisture-0.06)/0.34);
        (1. - smooth((self.climate.temp + self.summit.snow_bias + 3.) / 7.)) * (0.42+0.58*supply)
    }
    /// Low plants share this exclusion in the grass and shrub meshes.
    pub(crate) fn exposed_soil(self) -> bool {
        self.water <= 0. && self.summit.ice <= 0.1 && self.summit.basalt <= 0.75
            && self.summit.trail<0.15 && self.summit.ash<0.48 && self.summit.lava<0.1 && self.snow() <= 0.5
    }
    pub fn snow_at(self, up:f32) -> f32 {
        self.snow()*smooth((up-0.57)/0.29)*(1.-0.54*self.summit.trail)
    }
    pub fn cover(self, base:Vec3, up:f32) -> Vec3 {
        let snow=self.snow_at(up);
        let s=self.summit;
        let ash=Vec3::new(0.146,0.124,0.115);
        let bed=base.lerp(ash,s.basalt*0.83).lerp(Vec3::new(0.47,0.32,0.186),s.trail);
        let ice=Vec3::new(0.32,0.68,0.81).lerp(Vec3::new(0.063,0.32,0.47),s.melt)
            .lerp(Vec3::new(0.018,0.093,0.18),s.fracture);
        let moraine=smooth((s.basin-s.ice)/0.45);
        bed.lerp(Vec3::new(0.115,0.126,0.132),moraine).lerp(landscape::SNOW,snow).lerp(ice,smooth(s.ice/0.85))
            .lerp(Vec3::new(0.248,0.227,0.214),s.ash)
            .lerp(Vec3::new(0.049,0.041,0.036),s.lava)
    }
    pub fn surface(self) -> f32 {
        self.bed + self.water
    }
    pub fn zone(self) -> biome::Zone {
        self.region
    }
}

impl continents::Province {
    pub(crate) fn climate(self) -> biome::Climate {
        let height = self.bed.max(0.);
        let temp = self.temp - 0.0058 * height;
        // Cold heights below a warm sky are mountains, not a piece of the pole.
        let alp = self.mass != Self::NOWHERE && temp < 0. && self.temp > 5.;
        biome::Climate {
            temp,
            moisture: self.rain,
            elevation: if height > 3100. || alp {
                17.
            } else {
                (height / 190.).min(15.9)
            },
        }
    }
}

pub(crate) fn ocean_preview() -> GroundPoint {
    let g = continents::current(land());
    for d in [1200, 2400, 5000, 16000, 50000, 120000] {
        for k in 0..16 {
            let (s, c) = (k as f32 * std::f32::consts::TAU / 16.).sin_cos();
            let (x, z) = ((c * d as f32) as i32, (s * d as f32) as i32);
            if g.sample(x, z).bed < -20. {
                return GroundPoint {
                    x: x * 10,
                    z: z * 10,
                };
            }
        }
    }
    GroundPoint { x: 12_000, z: 0 }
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
    let mut s=ungraded(x,z);
    if s.summit.lift>0. {
        let g=IVec2::new(wrap(x),z);
        if let Some(peak)=highlands::massif::Summit::at(g) {
            highlands::trail::grade(g,&mut s,peak);
        }
    }
    s
}
pub(crate) fn ungraded(x:i32,z:i32)->Site {
    if legacy::active() {
        return legacy::site(x, z);
    }
    let x = wrap(x);
    let globe = continents::current(land());
    let province = globe.sample(x, z);
    let mut climate = province.climate();
    let mut bed = ground(x, z, province);
    let g=IVec2::new(x,z);
    let summit = if !original() && bed > 24. && g.abs().max_element()>512 {
        highlands::massif::Summit::at(g).map_or_else(Default::default, |v|{
            let mut surface=v.sample(g,bed,climate);
            highlands::range::join(v,g,bed,&mut surface);
            surface
        })
    } else {default()};
    if summit.lift>0. {
        bed+=summit.lift;
        climate.temp-=0.0058*summit.lift;
        climate.elevation=if bed>3100. || climate.temp<0. {17.} else {(bed/190.).min(15.9)};
    }
    Site {
        summit,
        bed,
        water: (WATER - bed).max(0.),
        ocean: bed < WATER,
        climate,
        region: climate.zone(),
    }
}

// Immutable geology. Surface water, erosion and construction are added later.
fn ground(x: i32, z: i32, p: continents::Province) -> f32 {
    let (dx, dz) = ((x.abs() - HALF).max(0), (z.abs() - HALF).max(0));
    if dx == 0 && dz == 0 {
        return terrain::base(x, z);
    }
    let relief = 0.19 + 0.81 * smooth(p.bed.abs() / 110.);
    let fine = (field(x, z, 212423, 9011) - 0.5) * 8. + (field(x, z, 2178871, 9012) - 0.5) * 0.68;
    // Smaller spurs sit on the same relief at every mesh level. Fade
    // them out across the continental shelf to preserve the shore.
    let crags = smooth((p.bed - 36.) / 210.);
    let spurs = if crags > 0. {
        let ridge = 1. - (field(x, z, 66107, 9114) * 2. - 1.).abs();
        55. * (ridge * ridge - 0.40) + 23. * (field(x, z, 174981, 9115) - 0.5)
    } else {
        0.
    };
    // Break up the straight intersections of the interpolated climate grid
    // with sea level. Use the periodic planet field, even at the date line.
    let coast = if p.bed.abs() < 12. {
        let cove = field(x, z, 674113, 9116) - 0.5;
        let shelf = field(x, z, 151349, 9117) - 0.5;
        (0.39 * cove + 1.48 * shelf) * smooth(1. - p.bed.abs() / 12.)
    } else {
        0.
    };
    let bed = WATER + p.bed + fine * relief + crags * spurs + coast;
    if dx.max(dz) >= 108 {
        return bed;
    }
    let d = (dx as f32).hypot(dz as f32);
    let lip = terrain::base(x.clamp(-HALF, HALF), z.clamp(-HALF, HALF));
    let t = smooth(d / (65. + 42. * field(x, z, 350700, 9078)));
    lip + (bed - lip) * t
}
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

/// Boulders of the open country, one place in four metres at most. Everything
/// of stone that lies there is one of these, and can be taken.
fn rock_anchors(corner: IVec2) -> Vec<terrain::Prop> {
    let mut out = vec![];
    if (-HALF..HALF).contains(&wrap(corner.x)) && (-HALF..HALF).contains(&corner.y) {
        return out;
    }
    let mut trees = None;
    for i in 0..4 {
        for j in 0..4 {
            let x = wrap(corner.x + i * 4);
            let z = corner.y + j * 4;
            let roll = land().hash(x, z, 9080);
            if roll > 0.24 || (z + 2).abs() >= POLE / 10 {
                continue;
            }
            let p = site(x + 2, z + 2);
            // Few in the meadows, more where little grows, most on the heights.
            let density = if p.bed > highlands::FOOT {
                0.24
            } else if p.zone().bare() {
                0.13
            } else {
                0.055
            };
            if p.ocean || p.bed < WATER + 0.3 || roll > density {
                continue;
            }
            let prop = terrain::Prop {
                x: x * 10 + 8 + (land().hash(x, z, 9081) * 25.) as i32,
                z: z * 10 + 8 + (land().hash(x, z, 9082) * 25.) as i32,
                rock: true,
                size: 0.62 + 0.72 * land().hash(x, z, 9083),
                tint: land().hash(x, z, 9084),
            };
            let at = prop.id().position();
            let trees = trees.get_or_insert_with(|| anchors(corner));
            if trees
                .iter()
                .all(|t| t.id().position().distance_squared(at) > 14 * 14)
            {
                out.push(prop);
            }
        }
    }
    out
}

/// A boulder by its name, wherever it lies.
pub fn boulder(id: NodeId) -> Option<terrain::Prop> {
    let (i, j) = (id.x.div_euclid(160), id.z.div_euclid(160));
    let near = land().props(i, j).into_iter();
    near.chain(rock_anchors(IVec2::new(i, j) * 16))
        .find(|p| p.id() == id)
}

pub(crate) fn saved_tree(id: NodeId) -> bool {
    natural(id) || baseline(||natural(id)) || legacy::tree(id)
}

pub fn natural(id: NodeId) -> bool {
    if id.x.unsigned_abs() >= EAST as u32 || id.z.unsigned_abs() >= POLE as u32 {
        return false;
    }
    let corner = IVec2::new(id.x.div_euclid(160), id.z.div_euclid(160)) * 16;
    if id.source == Source::Boulder {
        return rock_anchors(corner).iter().any(|rock| rock.id() == id);
    }
    anchors(corner).iter().any(|tree| tree.id() == id) || ecology::wild::possible(corner, id)
}

pub fn trees(corner: IVec2) -> Vec<terrain::Prop> {
    let mut trees = anchors(corner);
    trees.retain(|t| {
        let s = hydro::world::Epoch::default().at(t.x.div_euclid(10), t.z.div_euclid(10));
        !s.channel && !s.site.ocean && !country::cleared(t.id())
    });
    trees
}

impl direct::Control {
    /// The boulders that lie in the open country at a square of 16 metres.
    pub fn rocks(&self, corner: IVec2) -> Vec<terrain::Prop> {
        let mut rocks = rock_anchors(corner);
        let cave = if rocks.is_empty() { None } else { cave::at(corner) };
        rocks.retain(|r| {
            let s = self.surface(IVec2::new(r.x.div_euclid(10), r.z.div_euclid(10)));
            let top = s.site.summit;
            !s.site.ocean
                && !s.channel
                && top.ice <= 0.1
                && top.lava <= 0.1
                && top.trail <= 0.1
                && !cave.is_some_and(|v| v.mouth_clear(r.id().position()))
                && !country::cleared(r.id())
        });
        rocks
    }

    /// A distant work party uses the same living stand and exposed stones
    /// as a visitor walking up to this tile, independent of the camera.
    pub(crate) fn work_sites(&self, corner: IVec2) -> impl Iterator<Item = NodeId> + '_ {
        self.woodland(corner, true).into_iter()
            .chain(self.rocks(corner))
            .map(|p| p.id())
            .chain(self.water.ecology.colonists(corner).filter_map(|tree| {
                let id = tree.id();
                let g = IVec2::new(id.x.div_euclid(10), id.z.div_euclid(10));
                (!self.water.ecology.sprouted(id) && self.surface(g).site.summit.growth() >= 0.4)
                    .then_some(id)
            }))
    }

    // Resident interaction uses a bounded catalogue. Depletion is global.
    pub fn refresh_trees(&mut self, p: GroundPoint) {
        let key = (p.x.abs().max(p.z.abs()) > terrain::LIMIT && !self.rushing())
            .then(|| IVec2::new(p.x.div_euclid(160), p.z.div_euclid(160)));
        let epoch = self.water.epoch();
        // During an eruption retire burnt trunks from the collision and
        // harvesting catalogue on the same clock as the passing lava.
        let age = if let Some(k) = key
            && let Some(v) = highlands::massif::Summit::at(k * 16)
            && highlands::activity::Event::at(v,epoch.tick).is_some_and(|e|e.age<=1.51)
        {
            // Keep this key disjoint from normal growth period numbers.
            epoch.tick | (1 << 63)
        } else { epoch.growth };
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
                    self.sites.extend(self.rocks(corner).into_iter().map(|r| r.id()));
                    for tree in self.water.ecology.colonists(corner) {
                        let id = tree.id();
                        let g = IVec2::new(id.x.div_euclid(10),id.z.div_euclid(10));
                        if self.surface(g).site.summit.growth()<0.4 {
                            self.sites.remove(&id);
                        } else if !self.water.ecology.sprouted(id) {
                            self.sites.insert(id);
                        }
                    }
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
        // Feet and cloth can query the same floor many times per step.
        // A building overrides the water and terrain unconditionally.
        let g = self.global(x.floor() as i32, z.floor() as i32);
        if let Some(fy) = self.remote.floor(g, x, z) {
            return fy;
        }
        if g.abs().max_element() > HALF + i32::from(chronicles_build::blueprint::MAX_GRID) {
            return self.floor(x, z, true);
        }
        let wx = x + self.origin.x as f32;
        let wz = z + self.origin.y as f32;
        for &([min_x, min_z, max_x, max_z], fy) in &self.building_floors {
            if wx >= min_x && wx <= max_x && wz >= min_z && wz <= max_z {
                return fy;
            }
        }
        let sea = !home(g.x, g.y) || land().ocean(g.x as f32, g.y as f32) < 0.;
        self.floor(x, z, sea)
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
