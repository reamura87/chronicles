//! Leaf-by-leaf rasterization in RAM. No files, baked pixels or decoders.
//! Each row is a botanical habit, each column a different seeded spray.
use super::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;
const TILE:usize=160;
const WIDTH:usize=4*TILE;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(usize)]
pub enum Species {Oak,Pine,Banyan,Birch,Fern,Willow}
use Species::*;

impl Species {
    pub fn select(b:terrain::Biome,t:f32,desert:bool)->Self {
        use terrain::Biome::*;
        match b {
            Bank if !desert=>if t<0.78 {Willow} else {Fern},
            Ridge=>if t<0.82 {Pine} else {Birch},
            _ if desert=>if t<0.68 {Oak} else {Pine},
            Grass=>if t<0.62 {Oak} else {Birch},
            Grove if t<0.37=>Banyan,
            Grove if t<0.58=>Fern,
            Grove=>Oak,
            Bank=>Willow,
        }
    }
}

pub fn uv(tile:usize,u:f32,v:f32)->[f32;2] {
    let scale=TILE as f32;
    [((tile%4) as f32*scale+1.+u*(scale-2.))/WIDTH as f32,
    ((tile/4) as f32*scale+1.+(1.-v)*(scale-2.))/(6.*scale)]
}

struct Brush<'a> {
    pixels:&'a mut [u8],
    tile:usize,
    seed:u64,
}

impl Brush<'_> {
    fn random(&mut self)->f32 {
        self.seed=self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.seed>>40) as f32/16777216.
    }

    // Stamp a pointed, curved blade with a raised midrib and sun-facing edge.
    fn blade(&mut self,p:Vec2,axis:Vec2,width:f32,shade:f32) {
        let len=axis.length().max(0.001);
        let d=axis/len;
        let end=p+axis;
        let lo=(p.min(end)-Vec2::splat(width+1.)).floor().as_ivec2().max(IVec2::splat(2));
        let hi=(p.max(end)+Vec2::splat(width+1.)).ceil().as_ivec2().min(IVec2::splat(TILE as i32-3));
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let q=Vec2::new(x as f32,y as f32)-p;
                let t=q.dot(d)/len;
                if !(0.0..1.0).contains(&t) {continue;}
                let across=d.perp_dot(q)/width;
                let edge=(4.*t*(1.-t)).powf(0.76)-across.abs();
                if edge<=0. {continue;}
                let vein=if across.abs()<0.09 {0.14} else {0.};
                let value=shade*(0.78+0.25*t+vein+0.12*across);
                let i=4*((self.tile/4*TILE+y as usize)*WIDTH+self.tile%4*TILE+x as usize);
                let alpha=(255.*(edge*width*1.8).min(1.)) as u8;
                if alpha<self.pixels[i+3] && alpha<180 {continue;}
                self.pixels[i..i+4].copy_from_slice(&[
                    (value*238.) as u8,(value*248.) as u8,(value*222.) as u8,alpha]);
            }
        }
    }

    fn spray(&mut self,kind:Species) {
        let root=Vec2::new(80.,155.);
        self.blade(root,Vec2::new(0.,-139.),2.4,0.58);
        if matches!(kind,Pine|Fern|Willow) {
            let rows=if kind==Willow {6} else {22};
            for j in 0..rows {
                let t=j as f32/rows as f32;
                for sign in [-1.,1.] {
                    let p=root+Vec2::new(0.,-8.-124.*t);
                    let r=(0.93+0.13*self.random())*(1.-t*0.76);
                    let branch=Vec2::new(sign*65.*r,-22.);
                    if kind==Willow {
                        let stem=Vec2::new(sign*(10.+10.*j as f32),-128.+22.*self.random());
                        self.blade(root,stem,1.4,0.6);
                        for k in 1..19 {
                            let at=root+stem*(k as f32/19.);
                            let leaf=Vec2::new((self.random()-0.5)*21.,-18.-10.*self.random());
                            self.blade(at,leaf,2.6,0.73+0.017*k as f32);
                        }
                    } else if kind==Fern {
                        self.blade(p,branch,4.3*r+0.6,0.69+t*0.38);
                    } else {
                        self.blade(p,branch,1.5,0.57);
                        for k in 0..12 {
                            let needle=Vec2::new(sign*9.,-15.+self.random()*24.);
                            self.blade(p+branch*(k as f32/13.),needle,1.55,0.67+t*0.34);
                        }
                    }
                }
            }
            return;
        }
        for layer in 0..3 {
            for j in 0..12 {
                let angle=j as f32*2.39996+self.random()*0.6;
                let r=if j<8 {0.77} else {0.37};
                let center=Vec2::new(80.+59.*r*angle.cos(),72.+50.*r*angle.sin());
                self.blade(root,center-root,1.5,0.48);
                for _ in 0..15 {
                    let a=self.random()*TAU;
                    let radius=24.*self.random().sqrt();
                    let point=center+Vec2::new(a.cos(),a.sin())*radius;
                    let tilt=a+0.5*self.random();
                    let len=12.+11.*self.random();
                    let width=match kind {Oak=>6.4,Banyan=>5.1,_=>4.5};
                    let light=0.53+0.11*layer as f32+0.25*self.random()+0.20*(1.-point.y/160.);
                    self.blade(point,Vec2::new(tilt.cos(),tilt.sin())*len,width,light);
                }
            }
        }
    }
}

pub fn texture(seed:u64)->Image {
    let mut pixels=vec![0;WIDTH*TILE*6*4];
    for kind in [Oak,Pine,Banyan,Birch,Fern,Willow] {
        for variant in 0..4 {
            let tile=4*kind as usize+variant;
            Brush{pixels:&mut pixels,tile,seed:seed^(tile as u64+71)}.spray(kind);
        }
    }
    Image::new(Extent3d{width:WIDTH as u32,height:(6*TILE) as u32,depth_or_array_layers:1},
        TextureDimension::D2,pixels,TextureFormat::Rgba8UnormSrgb,default())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeatable_seed_and_distinct_species() {
        let img=texture(91).data.unwrap();
        assert!(img==texture(91).data.unwrap());
        assert!(img!=texture(92).data.unwrap());
        let mut signatures=std::collections::BTreeSet::new();
        for row in img.chunks_exact(WIDTH*TILE*4) {
            let covered=row.chunks_exact(4).filter(|p|p[3]>128).count();
            assert!(covered>1000 && covered<WIDTH*TILE);
            signatures.insert(covered);
        }
        assert_eq!(signatures.len(),6);
    }

    #[test]
    fn habitat_changes_species_for_same_random_sample() {
        use terrain::Biome::*;
        assert_eq!(Species::select(Bank,0.2,false),Willow);
        assert_eq!(Species::select(Grass,0.2,false),Oak);
        assert_eq!(Species::select(Grove,0.2,false),Banyan);
        assert_eq!(Species::select(Ridge,0.2,false),Pine);
        assert_eq!(Species::select(Ridge,0.99,false),Birch);
        assert_eq!(Species::select(Grove,0.41,false),Fern);
    }
}
