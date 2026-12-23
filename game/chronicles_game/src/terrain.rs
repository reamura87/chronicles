//! One coordinate system for the generated land, collision and animation.
//! Cell corners are integer metres. Simulation movement uses decimetres.
use super::*;
use chronicles_core::{WalkArea,WalkRect};

pub const SIDE:i32=16;
pub const LIMIT:i32=1280;
pub const CHUNKS:i32=LIMIT/10/SIDE;
pub const WATER:f32=-0.18;
pub static LAND:std::sync::LazyLock<Region>=std::sync::LazyLock::new(|| {
    let mut args=std::env::args().skip(1);
    while let Some(arg)=args.next() {
        let raw=if arg=="--seed" {args.next().expect("--seed needs an unsigned integer")}
            else if let Some(n)=arg.strip_prefix("--seed=") {n.to_owned()} else {continue};
        return Region(raw.parse().expect("invalid world seed"));
    }
    Region(profile::SEED)
});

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

impl Region {
    // Keyed fields never depend on chunk load order or nearby player actions.
    pub fn hash(self,x:i32,z:i32,salt:u64)->f32 {
        let mut v=self.0^((x as u32 as u64)<<32)^u64::from(z as u32)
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
        17.5+2.0*(z*0.17).sin()+1.8*self.noise(4.,z,9.,6)
            +smooth((z.abs()-40.)/24.)*(8.+7.*(z*0.091).sin()+7.*self.noise(6.,z,22.,932))
    }

    fn shore(self,x:f32,z:f32)->f32 {
        let stream=(x-self.river(z)).abs()-1.68;
        let lake=(x-LAKE.x).hypot((z-LAKE.y)*0.82)-4.6-self.noise(x,z,4.,7);
        stream.min(lake)
    }

    pub fn path(self,x:f32,z:f32)->f32 {
        let lane=if x.abs()<6. || x>12. {0.} else {0.48*((x.abs()-6.)*0.524).sin()};
        (z-lane).abs().min((x-1.2).abs())
    }

    pub fn vertex(self,x:i32,z:i32)->f32 {
        if self.0==LAND.0 {base(x,z)} else {self.unweathered(x,z)}
    }

    fn unweathered(self,x:i32,z:i32)->f32 {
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
        if self.shore(x,z)<1.4 || (z>70. && self.coast(x,z)<5.) {Biome::Bank}
        else if y>3.1 {Biome::Ridge}
        else if self.noise(x,z,11.,5)>0.48 && x.hypot(z)>7. {Biome::Grove}
        else {Biome::Grass}
    }

    // One anchor in each four-metre square. Keep the old playable rectangle
    // clear of solid new props so player-v3 positions remain usable.
    pub fn props(self,cx:i32,cz:i32)->Vec<Prop> {
        self.anchors(cx,cz).into_iter().filter(|p|self.gulf(scene_units(p.x),scene_units(p.z))>=2.).collect()
    }

    // Keep the previous catalog available for validating historical harvests.
    pub fn anchors(self,cx:i32,cz:i32)->Vec<Prop> {
        let mut out=Vec::new();
        for i in cx*4..cx*4+4 {
            for j in cz*4..cz*4+4 {
                let x=40*i+5+(29.*self.hash(i,j,10)) as i32;
                let z=40*j+5+(29.*self.hash(i,j,11)) as i32;
                let (u,v)=(scene_units(x),scene_units(z));
                if x.abs().max(z.abs())<126 || self.path(u,v)<1.6 {continue;}
                // Resource identities predate erosion. Keep saved harvest IDs stable.
                let h=interpolate(u,v,|i,j|self.unweathered(i,j));
                if h<WATER+0.23 || (u.abs().max(v.abs())>40. && ((u-self.river(v)).abs()<self.width(v)+0.95 || self.coast(u,v)<3.)) {continue;}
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
                    Some(w)=>w.blocked(x,z) || high-low>0.87,
                    None=>self.ocean(x as f32,z as f32)< -1.5 || high-low>1.5,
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
        let other=Region(LAND.0+1);
        assert_ne!(LAND.vertex(-32,9),other.vertex(-32,9));
        for x in [-32,-16,0,16,32] {
            for z in -40..40 {
                let ground=LAND.vertex(x,z);
                assert_eq!(ground,LAND.height(x as f32,z as f32));
                assert!((LAND.height(x as f32-0.0001,z as f32)-ground).abs()<0.001);
                assert!((LAND.height(x as f32+0.0001,z as f32)-ground).abs()<0.001);
            }
        }
        assert_eq!(LAND.props(-2,1),Region(profile::SEED).props(-2,1));
    }

    #[test]
    fn water_and_prop_centres_are_blocked_but_crossing_is_dry() {
        let area=direct::Control::default().area;
        for x in 0..=240 {
            assert!(area.open(GroundPoint{x,z:0}),"crossing {x}");
            assert!(LAND.height(scene_units(x),0.)>WATER);
        }
        for p in [GroundPoint{x:-190,z:-70},GroundPoint{x:(10.*LAND.river(8.)) as i32,z:80}] {
            assert!(LAND.height(scene_units(p.x),scene_units(p.z))<WATER);
            assert!(!area.open(p));
        }
        let mut count=0;
        for prop in LAND.props(1,1) {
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
                assert_eq!(LAND.height(scene_units(p.x),scene_units(p.z)),0.);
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
}

// Sparse authored layer. Save coordinates, never the generated mesh.
#[derive(Clone,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
pub struct Paving(pub std::collections::BTreeSet<(i32,i32)>);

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

// Cache only immutable seed heights. Editing a vertex never invalidates
// these samples, and rebuilding collision doesn't rerun the noise fields.
pub(super) fn base(x:i32,z:i32)->f32 {
    let x=wrap(x);
    static JOINED:std::sync::LazyLock<Vec<f32>>=std::sync::LazyLock::new(||{
        let mut grid=Vec::new();
        for z in -HALF..=HALF {
            let seam=(historic_base(-HALF,z)+historic_base(HALF,z))*0.5;
            for x in -HALF..HALF {
                let h=historic_base(x,z);
                let t=smooth((HALF-x.abs()) as f32/16.);
                let shelf=LAND.gulf(x as f32,z as f32);
                let beach=WATER+0.16*shelf.max(-12.);
                let joined=if t==1. {h} else {seam+(h-seam)*t};
                grid.push(if shelf>=9. {joined} else {beach+(joined-beach)*smooth(shelf/9.)});
            }
        }
        grid
    });
    if z.abs()<=HALF {JOINED[((z+HALF)*2*HALF+x+HALF) as usize]} else {historic_base(x,z)}
}

pub(super) fn historic_base(x:i32,z:i32)->f32 {
    const EXTENT:i32=LIMIT/10+SIDE*3+2;
    const WIDTH:i32=2*EXTENT+1;
    static GRID:std::sync::LazyLock<Vec<f32>>=std::sync::LazyLock::new(|| {
        let mut grid:Vec<_>=(-EXTENT..=EXTENT).flat_map(|j|(-EXTENT..=EXTENT).map(move |i|LAND.unweathered(i,j))).collect();
        relief::weather(&mut grid,EXTENT);
        grid
    });
    if (-EXTENT..=EXTENT).contains(&x) && (-EXTENT..=EXTENT).contains(&z) {
        GRID[((z+EXTENT)*WIDTH+x+EXTENT) as usize]
    } else {LAND.unweathered(x,z)}
}

pub fn dry(x:i32,z:i32)->bool {
    [base(x,z),base(x+1,z),base(x,z+1),base(x+1,z+1)]
        .into_iter().enumerate().all(|(k,h)|h>WATER && LAND.outer_depth(x+(k%2) as i32,z+(k/2) as i32,h)==0.)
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
        let x=wrap(x);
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

    fn corners(&self,x:i32,z:i32)->[f32;4] {
        [self.vertex(x,z),self.vertex(x+1,z),self.vertex(x,z+1),self.vertex(x+1,z+1)]
    }

    pub fn soil(&self)->i32 {
        -self.0.iter().map(|v|i32::from(v.2)).sum::<i32>()
    }

    pub fn empty(&self)->bool {self.0.is_empty() && self.1.is_empty()}

    fn allowed(x:i32,z:i32)->bool {
        x.unsigned_abs().max(z.unsigned_abs())<40 && x*x+z*z>=49
            && base(x,z)>WATER
    }

    pub fn valid(&self)->bool {
        self.0.iter().all(|&(x,z,d)|Self::allowed(x,z) && (1..=12).contains(&d.unsigned_abs()))
            && self.0.windows(2).all(|w|(w[0].0,w[0].1)<(w[1].0,w[1].1))
            && self.soil()>=0
            && self.1.iter().all(|&(x,z,d)|Self::exposed(x,z) && d!=0 && (-450..=180).contains(&d))
            && self.1.windows(2).all(|w|(w[0].0,w[0].1)<(w[1].0,w[1].1))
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
        assert_eq!(earth.height(8.,0.),LAND.height(8.,0.));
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
        assert!((earth.height(8.5,0.)-LAND.height(8.5,0.)+0.75).abs()<0.0001);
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
