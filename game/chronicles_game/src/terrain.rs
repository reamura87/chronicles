//! One coordinate system for the generated land, collision and animation.
//! Cell corners are integer metres. Simulation movement uses decimetres.
use super::*;
use chronicles_core::{WalkArea,WalkRect};

pub const SIDE:i32=16;
pub const LIMIT:i32=1280;
/// Maximum rise across a walkable metre, shared with village road routing.
pub(crate) const WALK_RISE: f32 = 0.87;
pub const CHUNKS: i32 = LIMIT / 10 / SIDE;
pub const WATER: f32 = -0.18;
pub fn solo() -> bool {
    static SOLO: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SOLO.get_or_init(|| !cfg!(test) && std::env::args().any(|a| a == "--debug-004"))
}
pub fn is_debug_002()->bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| !cfg!(test) && std::env::args().skip(1).any(|arg| arg=="--debug-002"))
}
pub fn is_debug_003()->bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| !cfg!(test) && std::env::args().skip(1).any(|arg| arg=="--debug-003"))
}
/// `--world`: the ordinary game, also where a film or a measurement would
/// otherwise take the fixed valley of `--debug-001`.
pub fn ordinary()->bool {
    static ORDINARY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ORDINARY.get_or_init(|| !cfg!(test) && std::env::args().any(|a| a == "--world"))
}
pub fn is_debug_001()->bool {
    if solo() || ordinary() || crate::build::town::wanted() {return false;}
    if cfg!(test) {return true;}
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::args().skip(1).any(|arg| {
        matches!(arg.as_str(),
            "--debug-001"|"--debug-002"|"--debug-003"|"--patrol"|"--market-preview"|"--harvest-preview"|
            "--water-preview"|"--desert"|"--river-preview"|"--ocean-preview"|
            "--expedition-preview"|"--talk-preview"|"--plea-preview"|
            "--expression-preview"|"--build-preview")
            || arg.starts_with("--capture")
            || (arg.starts_with("--profile") && arg!="--profile-crowd")
    }))
}

pub fn random_seed()->u64 {
    let nanos=std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x5EED_CAFE_1234_5678, |d| d.as_nanos() as u64);
    let mut z=nanos^0x9E37_79B9_7F4A_7C15;
    z=(z^(z>>30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z=(z^(z>>27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    let seed=(z^(z>>31)) & 0x7FFF_FFFF_FFFF;
    if seed==0 || seed==profile::SEED {seed^0xA5A5_5A5A} else {seed}
}

static SEED_INIT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
static ACTIVE_SEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn init_seed() {
    SEED_INIT.get_or_init(|| {
        let mut chosen = None;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let raw = if arg == "--seed" {
                args.next().expect("--seed needs an unsigned integer")
            } else if let Some(n) = arg.strip_prefix("--seed=") {
                n.to_owned()
            } else {
                continue;
            };
            chosen = Some(raw.parse::<u64>().expect("invalid world seed"));
            break;
        }
        let seed = chosen.unwrap_or_else(|| {
            if is_debug_001() {
                profile::SEED
            } else {
                random_seed()
            }
        });
        ACTIVE_SEED.store(if seed == 0 { 0x5EED_CAFE_1234 } else { seed }, std::sync::atomic::Ordering::Release);
    });
}

/// Active runtime world terrain seed (`profile::SEED` in tests and `--debug-001`).
pub fn land() -> Region {
    #[cfg(test)]
    if let Some(s) = HERE.get() {
        return Region(s);
    }
    init_seed();
    let s = ACTIVE_SEED.load(std::sync::atomic::Ordering::Relaxed);
    Region(if s == 0 { profile::SEED } else { s })
}

#[cfg(test)]
thread_local! {
    static HERE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}
/// Another world for this thread alone, while other tests go on in theirs.
#[cfg(test)]
pub(crate) fn elsewhere(seed: Option<u64>) {
    HERE.set(seed);
}

/// Switch the active terrain seed at runtime (used by World Creation).
pub fn set_seed(seed: u64) {
    init_seed();
    let norm = if seed == 0 { 0x5EED_CAFE_1234 } else { seed };
    // Other tests go on in their own world.
    #[cfg(test)]
    elsewhere(Some(norm));
    #[cfg(not(test))]
    ACTIVE_SEED.store(norm, std::sync::atomic::Ordering::Release);
}

pub const HALF:i32=LIMIT/10;
pub fn wrap(x:i32)->i32 {(x+HALF).rem_euclid(2*HALF)-HALF}
pub fn longitude(x:f32)->f32 {(x+HALF as f32).rem_euclid((2*HALF) as f32)-HALF as f32}
pub fn tile((x,z):(i32,i32))->(i32,i32) {((x+CHUNKS).rem_euclid(2*CHUNKS)-CHUNKS,z)}

/// The middle of the lake west of the homes.
pub const LAKE:Vec2=Vec2::new(-19.,-7.);

#[derive(Clone,Copy)]
pub struct Region(pub u64);

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Biome { Bank, Grass, Grove, Ridge }

impl Biome {
    pub fn name(self)->&'static str {
        match self {Self::Bank=>"Riverbank",Self::Grass=>"Meadow",Self::Grove=>"Woodland",Self::Ridge=>"Highland"}
    }
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Prop {
    pub x:i32,
    pub z:i32,
    pub size:f32,
    pub rock:bool,
    pub tint:f32,
}

pub fn smooth(v:f32)->f32 {
    let t=v.clamp(0.,1.);
    t*t*(3.-2.*t)
}

pub fn focus(rig:&CameraRig,view:Option<&viewpoint::View>)->(i32,i32){
    let p=view.and_then(viewpoint::View::landmark).unwrap_or(rig.target);
    chunk(p.x,p.z)
}

pub fn chunk(x:f32,z:f32)->(i32,i32) {
    ((x.floor() as i32).div_euclid(SIDE),(z.floor() as i32).div_euclid(SIDE))
}

#[derive(Clone,Copy,Debug)]
pub struct Geo {
    pub river_base_x: f32,
    pub coast_dir: Vec2,
    pub coast_dist: f32,
    pub mtn1_center: Vec2,
}

impl Geo {
    pub fn compass_id(dir: Vec2) -> &'static str {
        let len = dir.length();
        if len < 1e-4 {
            return "Tengah";
        }
        // -Z is North (Utara), +Z is South (Selatan), +X is East (Timur), -X is West (Barat).
        let angle = (-dir.y).atan2(dir.x); // 0=East, PI/2=North, +-PI=West, -PI/2=South
        let sector = (((angle / std::f32::consts::FRAC_PI_4).round() as i32) + 8) % 8;
        match sector {
            0 => "Timur",
            1 => "Timur Laut",
            2 => "Utara",
            3 => "Barat Laut",
            4 => "Barat",
            5 => "Barat Daya",
            6 => "Selatan",
            _ => "Tenggara",
        }
    }

    pub fn river_side_id(&self) -> &'static str {
        if self.river_base_x >= 0.0 {
            "Timur"
        } else {
            "Barat"
        }
    }

    pub fn mountain_dir_id(&self) -> &'static str {
        Self::compass_id(self.mtn1_center)
    }

    pub fn coast_dir_id(&self) -> &'static str {
        Self::compass_id(self.coast_dir)
    }
}

impl Region {
    pub fn is_classic(self) -> bool {
        self.0 == profile::SEED
    }

    /// Deterministic macro-geography layout derived solely from the world seed.
    /// Non-classic procedural worlds delegate directly to the non-noise `GeoWorld` solver.
    pub fn geo(self) -> Geo {
        if !self.is_classic() {
            return geology::GeoWorld::for_seed(self.0).macro_geo;
        }
        use std::f32::consts::{PI, TAU};
        let h = |k: u64| self.hash(k as i32, (k >> 4) as i32, 0x6E00 + k * 13);
        let river_sign = if h(0) < 0.5 { -1.0 } else { 1.0 };
        let river_base_x = river_sign * (18.0 + 18.0 * h(1));

        let coast_angle = h(14) * TAU;
        let coast_dir = Vec2::new(coast_angle.cos(), coast_angle.sin());
        let coast_dist = 88.0 + 26.0 * h(15);

        let mtn1_angle = coast_angle + PI + (h(18) - 0.5) * 1.4;
        let mtn1_dist = 48.0 + 36.0 * h(19);
        let mtn1_center = Vec2::new(mtn1_angle.cos(), mtn1_angle.sin()) * mtn1_dist;

        Geo {
            river_base_x,
            coast_dir,
            coast_dist,
            mtn1_center,
        }
    }

    pub fn fall_z(self) -> f32 {
        if self.is_classic() {
            relief::FALL
        } else {
            geology::GeoWorld::for_seed(self.0).fall_z
        }
    }

    // Keyed fields never depend on chunk load order or nearby player actions.
    pub fn hash(self,x:i32,z:i32,salt:u64)->f32 {
        let mut v=realm::plain(self.0)^((x as u32 as u64)<<32)^u64::from(z as u32)
            ^salt.wrapping_mul(0x9e3779b97f4a7c15);
        v=(v^(v>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
        v=(v^(v>>27)).wrapping_mul(0x94d049bb133111eb);
        ((v^(v>>31))>>40) as f32/16777216.
    }

    pub fn noise(self,x:f32,z:f32,scale:f32,salt:u64)->f32 {
        let (u,v)=(x/scale,z/scale);
        let (i,j)=(u.floor() as i32,v.floor() as i32);
        let (a,b)=(smooth(u-i as f32),smooth(v-j as f32));
        let line=|k| self.hash(i,k,salt)*(1.-a)+self.hash(i+1,k,salt)*a;
        line(j)*(1.-b)+line(j+1)*b
    }

    pub fn river(self,z:f32)->f32 {
        if self.is_classic() {
            return 17.5+2.0*(z*0.17).sin()+1.8*self.noise(4.,z,9.,6)
                +smooth((z.abs()-40.)/24.)*(8.+7.*(z*0.091).sin()+7.*self.noise(6.,z,22.,932));
        }
        geology::GeoWorld::for_seed(self.0).river_x_at_z(z)
    }

    pub(crate) fn river_edge_dist(self, x: f32, z: f32) -> f32 {
        if self.is_classic() {
            return (x - self.river(z)).abs() - self.width(z);
        }
        geology::GeoWorld::for_seed(self.0).river_sample(x, z).edge_dist
    }

    pub(crate) fn water_level(self, x: f32, z: f32) -> Option<f32> {
        if self.is_classic() {
            return None;
        }
        geology::GeoWorld::for_seed(self.0).water_surface(x, z)
    }

    pub(crate) fn lake_distance(self, x: f32, z: f32) -> f32 {
        if self.is_classic() {
            return (x - LAKE.x).hypot((z - LAKE.y) * 0.82) - 4.6 - self.noise(x, z, 4., 7);
        }
        geology::GeoWorld::for_seed(self.0).lake_distance(x, z)
    }

    fn shore(self,x:f32,z:f32)->f32 {
        if self.is_classic() {
            let stream=(x-self.river(z)).abs()-1.68;
            let lake=(x-LAKE.x).hypot((z-LAKE.y)*0.82)-4.6-self.noise(x,z,4.,7);
            return stream.min(lake);
        }
        self.river_edge_dist(x, z).min(self.lake_distance(x, z))
    }

    pub fn path(self,x:f32,z:f32)->f32 {
        if !self.is_classic() {
            return 999.0;
        }
        let lane=if x.abs()<6. || x>12. {0.} else {0.48*((x.abs()-6.)*0.524).sin()};
        (z-lane).abs().min((x-1.2).abs())
    }

    pub fn vertex(self,x:i32,z:i32)->f32 {
        if self.0==land().0 {base(x,z)} else {self.unweathered(x,z)}
    }

    pub(crate) fn procedural_height(self, x: f32, z: f32) -> f32 {
        geology::GeoWorld::for_seed(self.0).height(x, z)
    }

    fn unweathered(self,x:i32,z:i32)->f32 {
        if !self.is_classic() {
            return self.procedural_height(x as f32, z as f32);
        }
        let (x,z)=(x as f32,z as f32);
        let radius=x.hypot(z);
        // Level the market apron including all service points and patrols.
        let apron=smooth((radius-5.5)/6.);
        let slow=self.noise(x,z,15.,1);
        let band=self.noise(x,z,7.,2);
        let ridge=1.-(slow*2.-1.).abs();
        let alpine=smooth((radius-21.)/19.);
        let high=0.52+1.3*slow+0.57*band+alpine*(1.6+4.4*ridge*ridge)
            +0.145*self.noise(x,z,2.8,3);
        let bank=self.shore(x,z);
        let bed=-0.62+0.76*smooth((bank+1.4)/2.);
        let land=bed+(high-bed)*smooth((bank-0.3)/7.);
        // A dry east-west causeway crosses the river without a gap in the mesh.
        let land=if x>11. {land.max(0.16-0.85*smooth((z.abs()-1.)/1.5))} else {land};
        let trail=smooth((self.path(x,z)-1.)/4.);
        let graded=land.min(1.+0.027*radius);
        let old=(graded+(land-graded)*trail)*apron;
        if x.abs().max(z.abs())<=40. {old} else {self.outer(x,z,old)}
    }

    // Same diagonal as landscape::ground. Bilinear interpolation would
    // put the sole above or below the triangles at non-planar cells.
    pub fn height(self,x:f32,z:f32)->f32 {
        interpolate(x,z,|i,j|self.vertex(i,j))
    }

    pub fn biome(self,x:f32,z:f32,y:f32)->Biome {
        if self.is_classic() {
            if self.shore(x,z)<1.4 || (z>70. && self.coast(x,z)<5.) {Biome::Bank}
            else if y>3.1 {Biome::Ridge}
            else if self.noise(x,z,11.,5)>0.48 && x.hypot(z)>7. {Biome::Grove}
            else {Biome::Grass}
        } else {
            use geology::Landform;
            let gw = geology::GeoWorld::for_seed(self.0);
            match gw.landform(x, z) {
                Landform::Ocean
                | Landform::Estuary
                | Landform::Beach
                | Landform::RiverChannel
                | Landform::OxbowLake => Biome::Bank,
                Landform::HighlandRidge | Landform::MountainPeak => Biome::Ridge,
                Landform::Piedmont => Biome::Grove,
                Landform::Floodplain => {
                    if self.river_edge_dist(x, z) < 2.2 {
                        Biome::Bank
                    } else if x.hypot(z) > 10.5 && self.river_edge_dist(x, z) < 7.0 {
                        Biome::Grove
                    } else {
                        Biome::Grass
                    }
                }
                Landform::RiverTerrace | Landform::AlluvialPlain => {
                    if y > 3.2 {
                        Biome::Ridge
                    } else {
                        Biome::Grass
                    }
                }
            }
        }
    }

    // One anchor in each four-metre square. Keep the old playable rectangle
    // clear of solid new props so player-v3 positions remain usable.
    pub fn props(self,cx:i32,cz:i32)->Vec<Prop> {
        self.anchors(cx,cz).into_iter().filter(|p|self.gulf(scene_units(p.x),scene_units(p.z))>=2.).collect()
    }

    // Keep the previous catalog available for validating historical harvests.
    pub fn anchors(self,cx:i32,cz:i32)->Vec<Prop> {
        let mut out=Vec::new();
        let classic=self.is_classic();
        for i in cx*4..cx*4+4 {
            for j in cz*4..cz*4+4 {
                let x=40*i+5+(29.*self.hash(i,j,10)) as i32;
                let z=40*j+5+(29.*self.hash(i,j,11)) as i32;
                let (u,v)=(scene_units(x),scene_units(z));
                if classic {
                    if x.abs().max(z.abs())<126 || self.path(u,v)<1.6 {continue;}
                } else if u.hypot(v)<7.5 {
                    continue;
                }
                // Resource identities predate erosion. Keep saved harvest IDs stable.
                let h=interpolate(u,v,|i,j|self.unweathered(i,j));
                if classic {
                    if h<WATER+0.23 || (u.abs().max(v.abs())>40. && ((u-self.river(v)).abs()<self.width(v)+0.95 || self.coast(u,v)<3.)) {continue;}
                } else if h<WATER+0.25 || self.river_edge_dist(u,v)<1.05 || self.lake_distance(u,v)<1.1 || self.coast(u,v)<3.2 {
                    continue;
                }
                let density=match self.biome(u,v,h) {
                    Biome::Grove=>0.94,Biome::Grass=>0.36,Biome::Ridge=>0.49,Biome::Bank=>0.22,
                };
                if self.hash(i,j,12)>density {continue;}
                out.push(Prop{x,z,size:0.76+0.52*self.hash(i,j,13),
                    rock:self.hash(i,j,14)<if h>3. {0.65} else {0.23},tint:self.hash(i,j,15)});
            }
        }
        out
    }

    pub fn area(self,mut obstacles:Vec<WalkRect>,removed:&gathering::Sites, earth:&Earth,water:Option<&hydro::Water>)->WalkArea {
        let limit=LIMIT/10;
        // Merge contiguous unsafe cells into a single run for each row.
        for z in -limit..limit {
            let mut run=None;
            for x in -limit..=limit {
                let ys=earth.corners(x,z);
                let low=ys.into_iter().fold(f32::INFINITY,f32::min);
                let high=ys.into_iter().fold(f32::NEG_INFINITY,f32::max);
                let unsafe_ground=match water {
                    // A bridge carries one over water and bank.
                    Some(w) => {
                        !w.decks.contains(&(x, z)) && (w.blocked(x, z) || high - low > WALK_RISE)
                    }
                    None => self.ocean(x as f32, z as f32) < -1.5 || high - low > 1.5,
                };
                if x<limit && unsafe_ground {
                    run.get_or_insert(x);
                } else if let Some(left)=run.take() {
                    obstacles.push(WalkRect{min:GroundPoint{x:left*10-2,z:z*10-2},
                        max:GroundPoint{x:x*10+2,z:z*10+12}});
                }
            }
        }
        for cx in -CHUNKS..CHUNKS {
            for cz in -CHUNKS..CHUNKS {
                for prop in self.props(cx,cz) {
                    if removed.contains(&prop.id()) {continue;}
                    let radius=if prop.rock {(6.*prop.size).ceil() as i32+3} else {5};
                    obstacles.push(direct::rect(prop.x,prop.z,radius,radius));
                }
            }
        }
        if let Some(w)=water {
            for id in w.ecology.mature() {
                if !removed.contains(&id) && id.x.abs().max(id.z.abs())<=LIMIT {
                    obstacles.push(direct::rect(id.x,id.z,5,5));
                }
            }
        }
        WalkArea{bounds:direct::rect(0,0,LIMIT,LIMIT),obstacles}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_repeat_across_negative_chunk_boundaries() {
        assert_eq!(chunk(-0.1,16.),(-1,1));
        assert_eq!(chunk(-16.01,-16.),(-2,-1));
        let other=Region(land().0+1);
        assert_ne!(land().vertex(-32,9),other.vertex(-32,9));
        for x in [-32,-16,0,16,32] {
            for z in -40..40 {
                let ground=land().vertex(x,z);
                assert_eq!(ground,land().height(x as f32,z as f32));
                assert!((land().height(x as f32-0.0001,z as f32)-ground).abs()<0.001);
                assert!((land().height(x as f32+0.0001,z as f32)-ground).abs()<0.001);
            }
        }
        assert_eq!(land().props(-2,1),Region(profile::SEED).props(-2,1));
    }

    #[test]
    fn water_and_prop_centres_are_blocked_but_crossing_is_dry() {
        let area=direct::Control::default().area;
        for x in 0..=240 {
            assert!(area.open(GroundPoint{x,z:0}),"crossing {x}");
            assert!(land().height(scene_units(x),0.)>WATER);
        }
        for p in [GroundPoint{x:-190,z:-70},GroundPoint{x:(10.*land().river(8.)) as i32,z:80}] {
            assert!(land().height(scene_units(p.x),scene_units(p.z))<WATER);
            assert!(!area.open(p));
        }
        let mut count=0;
        for prop in land().props(1,1) {
            assert!(!area.open(GroundPoint{x:prop.x,z:prop.z}));
            count+=1;
        }
        assert!(count>0);
    }

    #[test]
    fn all_residents_can_reach_all_services_around_furniture() {
        let area=direct::Control::default().area;
        for actor in RESIDENTS {
            for site in needs::WEST.into_iter().chain(needs::EAST) {
                let mut p=actor.position;
                assert!(area.open(p));
                assert_eq!(land().height(scene_units(p.x),scene_units(p.z)),0.);
                for _ in 0..100 {
                    if p==site.position {break;}
                    let next=area.next_leg(p,site.position,3).unwrap();
                    assert!(area.open(next));
                    assert!(next.distance_squared(p)<=9);
                    p=next;
                }
                assert_eq!(p,site.position);
            }
        }
    }

    #[test]
    fn patrol_and_need_detours_avoid_both_beds_for_a_day() {
        let mut engine=preview_engine(true);
        direct::initialize(&mut engine);
        let area=direct::Control::default().area;
        for _ in 0..needs::MARKET_DAY_TICKS {
            let predicted:Vec<_>=(1..3).map(|i|engine.world().spatial_state(&direct::actor(i)).unwrap()
                .next_position_in(Some(&area))).collect();
            assert!(needs::advance(&mut engine,Some(&area)));
            for (i,p) in predicted.into_iter().enumerate() {
                assert!(area.open(p),"blocked {p:?}");
                assert_eq!(engine.world().spatial_state(&direct::actor(i+1)).unwrap().position(),p);
            }
            needs::plan(&mut engine,0,true,&needs::Kept::default());
            engine.drain_events();
        }
    }

    #[test]
    fn procedural_seeds_vary_river_lake_mountains_coast_and_remove_debug_road() {
        let a = Region(0x1111_2222_3333);
        let b = Region(0x9999_8888_7777);
        assert!(!a.is_classic());
        assert!(!b.is_classic());
        assert!(Region(profile::SEED).is_classic());

        let ga = a.geo();
        let gb = b.geo();
        assert_ne!(a.river(0.0), b.river(0.0));
        let lake = |r: Region| geology::GeoWorld::for_seed(r.0).oxbow_center;
        assert_ne!(lake(a), lake(b));
        assert_ne!(ga.mtn1_center, gb.mtn1_center);
        assert_ne!(ga.coast_dir, gb.coast_dir);
        assert!(a.path(0.0, 0.0) > 100.0);
        assert!(b.path(1.2, 0.0) > 100.0);
        assert!(a.procedural_height(0.0, 0.0) > WATER + 0.3);
        assert!(b.procedural_height(0.0, 0.0) > WATER + 0.3);
        assert!(a.coast(0.0, 0.0) > 50.0);
        assert!(b.coast(0.0, 0.0) > 50.0);
    }
}

// Sparse authored layer. Save coordinates, never the generated mesh.
#[derive(Clone,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(transparent)]
pub struct Paving(
    pub std::collections::BTreeSet<(i32, i32)>,
    /// The district draws its own stone surface. Keep the soil underneath
    /// clear of grass, without stamping a second square texture at a bend.
    #[serde(skip)]
    pub(crate) std::collections::BTreeSet<(i32, i32)>,
);

impl Paving {
    pub fn valid(&self)->bool {
        self.0.iter().all(|&(x,z)| {
            let range=-LIMIT/10..LIMIT/10;
            range.contains(&x) && range.contains(&z) && dry(x,z)
        })
    }

    pub fn toggle(&mut self,at:GroundPoint)->&'static str {
        let tile=(at.x.div_euclid(10),at.z.div_euclid(10));
        if self.0.remove(&tile) {return "Paving removed";}
        if tile.0>=LIMIT/10 || tile.1>=LIMIT/10 || !dry(tile.0,tile.1) {return "Choose dry land";}
        self.0.insert(tile);
        "Path paved"
    }
}

// Cache immutable seed heights keyed by active seed. Rebuilding occurs once on seed change;
// thread-local Arc mirror keeps hot vertex queries lock-free.
struct BaseCache {
    seed: u64,
    grid: Vec<f32>,
    joined: Vec<f32>,
}

const BASE_EXTENT: i32 = LIMIT / 10 + SIDE * 3 + 2;
const BASE_WIDTH: i32 = 2 * BASE_EXTENT + 1;

fn global_base_cache() -> &'static std::sync::RwLock<Option<std::sync::Arc<BaseCache>>> {
    static CACHE: std::sync::OnceLock<std::sync::RwLock<Option<std::sync::Arc<BaseCache>>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::RwLock::new(None))
}

fn build_base_cache(region: Region) -> BaseCache {
    if !region.is_classic() {
        let gw = geology::GeoWorld::for_seed(region.0);
        let gw_ref = &gw;
        let grid: Vec<f32> = (-BASE_EXTENT..=BASE_EXTENT)
            .flat_map(|j| (-BASE_EXTENT..=BASE_EXTENT).map(move |i| gw_ref.height(i as f32, j as f32)))
            .collect();
        let mut joined = Vec::with_capacity(((2 * HALF + 1) * (2 * HALF)) as usize);
        for z in -HALF..=HALF {
            for x in -HALF..HALF {
                joined.push(gw.height(x as f32, z as f32));
            }
        }
        return BaseCache {
            seed: region.0,
            grid,
            joined,
        };
    }
    let mut grid: Vec<_> = (-BASE_EXTENT..=BASE_EXTENT)
        .flat_map(|j| (-BASE_EXTENT..=BASE_EXTENT).map(move |i| region.unweathered(i, j)))
        .collect();
    relief::weather(&mut grid, BASE_EXTENT);
    let hist = |x: i32, z: i32| -> f32 {
        if (-BASE_EXTENT..=BASE_EXTENT).contains(&x) && (-BASE_EXTENT..=BASE_EXTENT).contains(&z) {
            grid[((z + BASE_EXTENT) * BASE_WIDTH + x + BASE_EXTENT) as usize]
        } else {
            region.unweathered(x, z)
        }
    };
    let mut joined = Vec::with_capacity(((2 * HALF + 1) * (2 * HALF)) as usize);
    for z in -HALF..=HALF {
        let seam = (hist(-HALF, z) + hist(HALF, z)) * 0.5;
        for x in -HALF..HALF {
            let h = hist(x, z);
            let t = smooth((HALF - x.abs()) as f32 / 16.);
            let shelf = region.gulf(x as f32, z as f32);
            let beach = WATER + 0.16 * shelf.max(-12.);
            let val = if t == 1. { h } else { seam + (h - seam) * t };
            joined.push(if shelf >= 9. { val } else { beach + (val - beach) * smooth(shelf / 9.) });
        }
    }
    BaseCache {
        seed: region.0,
        grid,
        joined,
    }
}

fn base_cache() -> std::sync::Arc<BaseCache> {
    let region = land();
    thread_local! {
        static LOCAL: std::cell::RefCell<Option<std::sync::Arc<BaseCache>>> = const { std::cell::RefCell::new(None) };
    }
    if let Some(hit) = LOCAL.with(|cell| cell.borrow().as_ref().filter(|c| c.seed == region.0).cloned()) {
        return hit;
    }
    let lock = global_base_cache();
    if let Some(hit) = lock
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .filter(|c| c.seed == region.0)
        .cloned()
    {
        LOCAL.with(|cell| *cell.borrow_mut() = Some(hit.clone()));
        return hit;
    }
    let built = std::sync::Arc::new(build_base_cache(region));
    *lock.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(built.clone());
    LOCAL.with(|cell| *cell.borrow_mut() = Some(built.clone()));
    built
}

// The small classic valley is periodic. A procedural valley has two
// distinct banks at -HALF and +HALF and joins the neighbouring continent.
pub(super) fn basin_x(x:i32)->i32 {
    if (-HALF..HALF).contains(&x) || !land().is_classic() { x } else { wrap(x) }
}

pub(super) fn base(x: i32, z: i32) -> f32 {
    let x = basin_x(x);
    if !(-HALF..HALF).contains(&x) {
        return historic_base(x,z);
    }
    if z.abs() <= HALF {
        base_cache().joined[((z + HALF) * 2 * HALF + x + HALF) as usize]
    } else {
        historic_base(x, z)
    }
}

pub(super) fn historic_base(x: i32, z: i32) -> f32 {
    if (-BASE_EXTENT..=BASE_EXTENT).contains(&x) && (-BASE_EXTENT..=BASE_EXTENT).contains(&z) {
        base_cache().grid[((z + BASE_EXTENT) * BASE_WIDTH + x + BASE_EXTENT) as usize]
    } else {
        land().unweathered(x, z)
    }
}

pub fn dry(x:i32,z:i32)->bool {
    let r=land();
    [base(x,z),base(x+1,z),base(x,z+1),base(x+1,z+1)]
        .into_iter().enumerate().all(|(k,h)|h>WATER && r.outer_depth(x+(k%2) as i32,z+(k/2) as i32,h)==0.)
}

fn interpolate(x:f32,z:f32,vertex:impl Fn(i32,i32)->f32)->f32 {
        let (i,j)=(x.floor() as i32,z.floor() as i32);
        let (u,v)=(x-i as f32,z-j as f32);
        let b=vertex(i+1,j);
        let c=vertex(i,j+1);
        if u+v<=1. {vertex(i,j)*(1.-u-v)+u*b+v*c}
        else {vertex(i+1,j+1)*(u+v-1.)+(1.-v)*b+(1.-u)*c}
    }


// Ordered sparse vertex deltas, measured in quarter metres. Only interior
// vertices may change, so each step displaces the same volume (0.25 m³).
#[derive(Clone,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(from="EarthData")]
pub struct Earth(Vec<(i32,i32,i8)>,Vec<(i32,i32,i16)>);

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum EarthData {
    Layers(Vec<(i32,i32,i8)>,Vec<(i32,i32,i16)>),
    Legacy(Vec<(i32,i32,i8)>),
}
impl From<EarthData> for Earth {
    fn from(data:EarthData)->Self {
        match data {
            EarthData::Layers(work,wear)=>Self(work,wear),
            EarthData::Legacy(work)=>Self(work,vec![]),
        }
    }
}

impl Earth {
    pub fn edited(&self)->bool {!self.0.is_empty()}
    fn find(&self,x:i32,z:i32)->Result<usize,usize> {
        self.0.binary_search_by_key(&(x,z),|&(i,j,_)|(i,j))
    }

    pub fn steps(&self,x:i32,z:i32)->i8 {
        self.find(x,z).map_or(0,|i|self.0[i].2)
    }

    pub fn vertex(&self,x:i32,z:i32)->f32 {
        let x=basin_x(x);
        base(x,z)+0.25*f32::from(self.steps(x,z))+0.001*f32::from(self.wear(x,z))
    }

    pub fn wear(&self,x:i32,z:i32)->i16 {
        self.1.binary_search_by_key(&(x,z),|&(i,j,_)|(i,j)).map_or(0,|i|self.1[i].2)
    }

    // Natural sediment in millimetres never credits the player's soil stock.
    pub fn weather(&mut self,x:i32,z:i32,mm:i16)->bool {
        if !Self::exposed(x,z) {return false;}
        let d=self.wear(x,z)+mm;
        if !(-450..=180).contains(&d) {return false;}
        match self.1.binary_search_by_key(&(x,z),|&(i,j,_)|(i,j)) {
            Ok(i) if d==0=>{self.1.remove(i);}
            Ok(i)=>self.1[i].2=d,
            Err(i)=>self.1.insert(i,(x,z,d)),
        }
        true
    }

    fn exposed(x:i32,z:i32)->bool {
        x.unsigned_abs().max(z.unsigned_abs())< (LIMIT/10) as u32 && x*x+z*z>=64
    }

    pub fn height(&self,x:f32,z:f32)->f32 {
        interpolate(x,z,|i,j|self.vertex(i,j))
    }

    pub fn camera_floor(&self,x:f32,z:f32,water:&hydro::Water)->f32 {
        let y=self.height(x,z);
        y+interpolate(x,z,|i,j|water.depth(i,j))
    }

    pub(crate) fn walkable_grade(&self, (x, z): (i32, i32)) -> bool {
        let ys = self.corners(x, z);
        let low = ys.into_iter().fold(f32::INFINITY, f32::min);
        let high = ys.into_iter().fold(f32::NEG_INFINITY, f32::max);
        high - low <= WALK_RISE
    }

    fn corners(&self,x:i32,z:i32)->[f32;4] {
        [self.vertex(x,z),self.vertex(x+1,z),self.vertex(x,z+1),self.vertex(x+1,z+1)]
    }

    pub fn soil(&self)->i32 {
        -self.0.iter().map(|v|i32::from(v.2)).sum::<i32>()
    }

    pub fn empty(&self)->bool {self.0.is_empty() && self.1.is_empty()}

    fn allowed(x: i32, z: i32) -> bool {
        x.unsigned_abs().max(z.unsigned_abs()) < hydro::EXTENT as u32
            && x * x + z * z >= 49
            && base(x, z) > WATER
    }

    pub fn valid(&self)->bool {
        self.0.iter().all(|&(x,z,d)|Self::allowed(x,z) && (1..=12).contains(&d.unsigned_abs()))
            && self.0.windows(2).all(|w|(w[0].0,w[0].1)<(w[1].0,w[1].1))
            && self.soil()>=0
            && self.1.iter().all(|&(x,z,d)|Self::exposed(x,z) && d!=0 && (-450..=180).contains(&d))
            && self.1.windows(2).all(|w|(w[0].0,w[0].1)<(w[1].0,w[1].1))
    }

    /// A district moves soil in one operation. A bank may be west of
    /// its ditch, so only the final balance matters, never iteration order.
    pub fn graded(
        &self,
        edits: &std::collections::BTreeMap<(i32, i32), i8>,
    ) -> Result<Self, &'static str> {
        let mut work = self
            .0
            .iter()
            .map(|&(x, z, d)| ((x, z), d))
            .collect::<std::collections::BTreeMap<_, _>>();
        for (&(x, z), &by) in edits {
            if !Self::allowed(x, z) {
                return Err("Gali di darat dalam cekungan, di luar pusat kota");
            }
            let step = self.steps(x, z).saturating_add(by);
            if step.unsigned_abs() > 12 {
                return Err("Batas perubahan tanah 3 m");
            }
            if step == 0 {
                work.remove(&(x, z));
            } else {
                work.insert((x, z), step);
            }
        }
        let next = Self(
            work.into_iter().map(|((x, z), d)| (x, z, d)).collect(),
            self.1.clone(),
        );
        if next.soil() < 0 {
            return Err("Tanah kurang untuk timbunan. Gali parit dahulu");
        }
        Ok(next)
    }

    pub fn change(&mut self,(x,z):(i32,i32),fill:bool)->Result<(),&'static str> {
        if !Self::allowed(x,z) {return Err("Protected town, water or border");}
        if fill && self.soil()==0 {return Err("Dig for soil first");}
        let d=self.steps(x,z)+if fill {1} else {-1};
        if d.abs()>12 {return Err("Height limit reached");}
        match self.find(x,z) {
            Ok(i) if d==0 => {self.0.remove(i);}
            Ok(i)=>self.0[i].2=d,
            Err(i)=>self.0.insert(i,(x,z,d)),
        }
        Ok(())
    }

    // Normals sample one neighbour in each cardinal direction. All chunks
    // sharing any of these five vertices need a fresh mesh, even after load.
    pub fn dirty(&self,other:&Self)->std::collections::BTreeSet<(i32,i32)> {
        let mut out=std::collections::BTreeSet::new();
        let edits=self.0.iter().chain(&other.0).map(|&(x,z,_)|(x,z));
        let wear=self.1.iter().chain(&other.1).map(|&(x,z,_)|(x,z));
        for (x,z) in edits.chain(wear) {
            if self.steps(x,z)==other.steps(x,z) && self.wear(x,z)==other.wear(x,z) {continue;}
            for (i,j) in [(x,z),(x-1,z),(x+1,z),(x,z-1),(x,z+1)] {
                for a in [i-1,i] {
                    for b in [j-1,j] {out.insert((a.div_euclid(SIDE),b.div_euclid(SIDE)));}
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod earth_tests {
    use super::*;

    #[test]
    fn reject_impossible_layers_and_restore_seed_exactly() {
        let mut earth=Earth::default();
        assert!(earth.change((8,0),true).is_err());
        assert!(earth.change((0,0),false).is_err());
        assert!(earth.change((-19,-7),false).is_err());
        assert!(!Earth(vec![(8,0,1)],vec![]).valid());
        assert!(!Earth(vec![(8,0,-1),(8,0,-1)],vec![]).valid());
        assert!(!Earth(vec![(i32::MIN,0,-1)],vec![]).valid());
        for _ in 0..12 {earth.change((8,0),false).unwrap();}
        assert!(earth.change((8,0),false).is_err());
        for _ in 0..12 {earth.change((8,0),true).unwrap();}
        assert!(earth.empty());
        assert_eq!(earth.height(8.,0.),land().height(8.,0.));
    }

    #[test]
    fn moving_soil_changes_navigation_and_triangle_samples() {
        let mut earth=Earth::default();
        let p=GroundPoint{x:80,z:0};
        for _ in 0..6 {
            earth.change((8,0),false).unwrap();
            earth.change((11,0),true).unwrap();
        }
        assert_eq!(earth.soil(),0);
        assert!(earth.valid());
        assert!((earth.height(8.5,0.)-land().height(8.5,0.)+0.75).abs()<0.0001);
        assert!((earth.camera_floor(-19.,-7.,&default())-WATER).abs()<0.001);
        assert_eq!(earth.camera_floor(8.,0.,&default()),earth.vertex(8,0));
        assert_eq!(earth.camera_floor(11.,0.,&default()),earth.vertex(11,0));
        let area=direct::area(&default(),&earth,&default());
        assert!(!area.open(p));
        assert!(!area.open(GroundPoint{x:110,z:0}));
        let goal=GroundPoint{x:135,z:0};
        let mut at=GroundPoint{x:55,z:0};
        for _ in 0..100 {
            if at==goal {break;}
            at=area.next_leg(at,goal,3).unwrap();
            assert!(area.open(at));
        }
        assert_eq!(at,goal);
    }
}
