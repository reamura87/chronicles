//! One square metre per sample. A litre is a millimetre of depth.
//! Fixed world ticks, closed edges, four simultaneous outflows per donor.
use super::terrain::{Earth, LAND, WATER};
use serde::{Deserialize, Serialize};

pub const R:i32=40;
const N:usize=81;
const COUNT:usize=N*N;
pub fn index(x:i32,z:i32)->usize { ((z+R)*81+x+R) as usize }
pub fn point(i:usize)->(i32,i32) { ((i%N) as i32-R,(i/N) as i32-R) }

fn basin(i:usize)->u32 {
    let (x,z)=point(i);
    ((WATER-LAND.vertex(x,z))*1000.).round().max(0.) as u32
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub litres:Vec<u32>,
    // None is unworked ground. Some stores irrigation water in the root zone.
    fields:Vec<Option<u32>>,
    pub vapor:u32,
    pub desert:bool,
    pub clock:u64,
}

impl Default for Water {
    fn default()->Self {
        Self{fields:vec![None;COUNT],litres:(0..COUNT).map(basin).collect(),vapor:0,desert:false,clock:0}
    }
}

#[derive(Default)]
pub struct Motion {
    pub before:Vec<u32>,
    pub previous_flux:Vec<[i32;2]>,
    pub flux:Vec<[i32;2]>,
    pub rain:u32,
}

impl Water {
    pub fn valid(&self)->bool {
        self.litres.len()==COUNT && self.fields.len()==COUNT
            && self.fields.iter().flatten().all(|&n|n<=120)
            && self.fields.iter().flatten().map(|&n|u64::from(n)).sum::<u64>()
            +self.litres.iter().map(|&v|u64::from(v)).sum::<u64>()
            +u64::from(self.vapor)==(0..COUNT).map(|i|u64::from(basin(i))).sum::<u64>()
    }
    pub fn at(&self,x:i32,z:i32)->u32 {
        if x.unsigned_abs().max(z.unsigned_abs())>40 {0} else {self.litres[index(x,z)]}
    }
    pub fn field(&self,x:i32,z:i32)->Option<u32> {
        if x.unsigned_abs().max(z.unsigned_abs())>=40 {return None;}
        self.fields[index(x,z)]
    }
    pub fn toggle(&mut self,x:i32,z:i32)->&'static str {
        if x.unsigned_abs().max(z.unsigned_abs())>=40 || x*x+z*z<49 || LAND.vertex(x,z)<=WATER {
            return "Choose inland ground";
        }
        let slot=&mut self.fields[index(x,z)];
        match slot {
            None=>{*slot=Some(0);"Irrigation plot marked"}
            Some(0)=>{*slot=None;"Plot removed"}
            Some(_)=>"Wait for dry soil",
        }
    }

    pub fn depth(&self,x:i32,z:i32)->f32 {
        if x.abs().max(z.abs())>R {
            LAND.outer_depth(x,z,super::terrain::base(x,z))
        } else { self.at(x,z) as f32*0.001 }
    }
    pub fn blocked(&self,x:i32,z:i32)->bool {
        [(x,z),(x+1,z),(x,z+1),(x+1,z+1)].into_iter().any(|(i,j)|self.depth(i,j)>=0.18)
    }
    pub fn total(&self)->u32 { self.litres.iter().sum() }

    pub fn advance(&mut self,earth:&Earth,m:&mut Motion)->bool {
        self.clock=self.clock.wrapping_add(1);
        m.before.clone_from(&self.litres);
        std::mem::swap(&mut m.previous_flux,&mut m.flux);
        m.flux.clear();
        m.flux.resize(COUNT,[0;2]);
        m.rain=0;
        let period=if self.desert {2} else {16};
        if self.clock%period==0 {
            for depth in self.litres.iter_mut().chain(self.fields.iter_mut().flatten()) {
                if *depth>0 {*depth-=1;self.vapor+=1;}
            }
        }
        // Rain returns stored evaporation to the drainage basin. Desert
        // receives short, infrequent showers rather than automatic refill.
        let shower=if self.desert {self.clock%960>=957} else {self.clock%96>=84};
        if shower && self.vapor>0 {
            for i in 0..COUNT {
                if self.fields[i].is_some() || basin(i)>0 || {let (x,z)=point(i);earth.steps(x,z)<0} {
                    let amount=self.vapor.min(if self.desert {1} else {2});
                    self.litres[i]+=amount;
                    self.vapor-=amount;
                    m.rain+=amount;
                    if self.vapor==0 {break;}
                }
            }
        }
        for _ in 0..2 { self.route(earth,m); }
        for (i,depth) in self.fields.iter_mut().enumerate() {
            if let Some(stored)=depth {
                let soak=(120-*stored).min(6).min(self.litres[i]);
                self.litres[i]-=soak;
                *stored+=soak;
            }
        }
        self.litres.iter().zip(&m.before).any(|(&a,&b)|(a>=180)!=(b>=180))
    }

    fn route(&mut self,earth:&Earth,m:&mut Motion) {
        let mut next=self.litres.clone();
        for (i,&available) in self.litres.iter().enumerate() {
            if available==0 {continue;}
            let (x,z)=point(i);
            let head=(earth.vertex(x,z)*1000.).round() as i32+available as i32;
            let mut left=available;
            for k in 0..4 {
                let (dx,dz)=[(1,0),(0,1),(-1,0),(0,-1)][(k+self.clock as usize%4)%4];
                let (u,v)=(x+dx,z+dz);
                if u.abs().max(v.abs())>R {continue;}
                let j=index(u,v);
                let lower=(earth.vertex(u,v)*1000.).round() as i32+self.litres[j] as i32;
                let diff=head-lower;
                if diff<=1 {continue;}
                let q=((diff as u32/8).max(1)).min(available.div_ceil(4)).min(left).min(60);
                next[i]-=q;
                next[j]+=q;
                left-=q;
                for n in [i,j] {
                    m.flux[n][0]+=dx*q as i32;
                    m.flux[n][1]+=dz*q as i32;
                }
            }
        }
        self.litres=next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pool()->Water {
        let mut water=Water::default();
        water.litres.fill(0);
        water.litres[index(0,0)]=400;
        water
    }

    #[test]
    fn four_outlets_share_stock_and_never_multiply_it() {
        let mut w=pool();
        let mut m=Motion::default();
        w.advance(&Earth::default(),&mut m);
        for (x,z) in [(1,0),(-1,0),(0,1),(0,-1)] {assert!(w.at(x,z)>0);}
        assert_eq!(w.total(),400);
        assert!(w.at(0,0)<400);
    }

    #[test]
    fn desert_dries_then_rain_returns_only_stored_water() {
        let mut w=pool();
        w.desert=true;
        let mut m=Motion::default();
        let earth=Earth::default();
        for _ in 0..100 {w.advance(&earth,&mut m);}
        assert_eq!(w.total(),0);
        assert_eq!(w.vapor,400);
        w.clock=956;
        w.advance(&earth,&mut m);
        assert!(m.rain>0);
        assert_eq!(w.total()+w.vapor,400);
    }

    #[test]
    fn lowered_channel_crosses_seam_and_fill_stops_transfer() {
        let mut w=pool();
        w.litres.fill(0);
        w.litres[index(15,0)]=300;
        let mut e=Earth::default();
        for _ in 0..4 {e.change((15,0),false).unwrap();}
        for _ in 0..6 {e.change((16,0),false).unwrap();}
        for _ in 0..8 {e.change((17,0),false).unwrap();}
        w.toggle(17,0);
        let mut m=Motion::default();
        for _ in 0..6 {w.advance(&e,&mut m);}
        assert!(w.at(17,0)>0);
        let stored=w.field(17,0).unwrap();
        assert!(stored>0);
        assert_eq!(w.total()+stored,300);
        for _ in 0..7 {e.change((16,0),true).unwrap();}
        w.litres.fill(0);
        w.litres[index(15,0)]=300;
        for _ in 0..6 {w.advance(&e,&mut m);}
        assert_eq!(w.at(17,0),0);
        assert_eq!(w.at(15,0),300);
        assert_eq!(w.field(17,0),Some(stored));
    }

    #[test]
    fn restore_replays_flux_and_rejects_invented_water() {
        let mut w=Water::default();
        w.toggle(14,-2);
        let mut m=Motion::default();
        let earth=Earth::default();
        w.clock=80;
        for _ in 0..10 {w.advance(&earth,&mut m);}
        assert!(w.valid());
        let mut restored:Water=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
        let mut other=Motion::default();
        w.advance(&earth,&mut m);
        restored.advance(&earth,&mut other);
        assert_eq!(w,restored);
        assert_eq!(m.flux,other.flux);
        restored.litres[0]+=1;
        assert!(!restored.valid());
    }
}
