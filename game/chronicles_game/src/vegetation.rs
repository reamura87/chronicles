//! Shared alpha-cutout atlas. A tree is derived from the original resource
//! anchor, never from a render entity, load order or the current water level.
use super::*;
use landscape::Batch;
use terrain::land;
use std::f32::consts::TAU;
use std::collections::BTreeMap;

use crate::foliage::{self,Species::{self,*}};
mod wild;
mod shadows;
pub(crate) use shadows::install as install_shadow_culling;
pub(crate) mod fall;
pub(crate) mod felled;
pub(crate) mod windfall;
pub use windfall::Windfall;
struct Tree {
    base: Vec3,
    prop: terrain::Prop,
    kind:Species,
    height:f32,
    wind_load:f32,
    spread:f32,
    radius:f32,
    leaves:Vec3,
    bark:Vec3,
    count:usize,
    bend:Vec3,
}

impl Tree {
    fn living(prop:terrain::Prop,c:&direct::Control)->Option<Self> {
        let id=prop.id();
        let eco=&c.water.ecology;
        if prop.rock || c.water.forest.fallen(id) || (c.removed.contains(&id) && !eco.sprouted(id)) {return None;}
        let zone=eco.zone(c.zone(),scene_units(prop.x),scene_units(prop.z));
        Some(Self::new(eco.tree(prop),&c.earth,Some(zone)))
    }
    fn new(prop:terrain::Prop,earth:&terrain::Earth,zone:Option<biome::Zone>)->Self {
        let (x,z)=(scene_units(prop.x),scene_units(prop.z));
        let kind=Species::habitat(biome::at(zone,x,z));
        Self::grow(prop,Vec3::new(x,earth.height(x,z),z),kind)
    }

    fn grow(prop:terrain::Prop,base:Vec3,kind:Species)->Self {
        let rand=|k|land().hash(prop.x,prop.z,k);
        // Adult height, crown reach, stem radius, pigment, wood and fork count.
        let (h,r,width,leaves,bark,n)=match kind {
            Sakura=>(3.72,2.15,0.173,[1.,0.38,0.56],[0.16,0.063,0.055],15),
            Acacia=>(3.68,2.81,0.184,[0.37,0.49,0.063],[0.19,0.084,0.035],13),
            Palm=>(4.92,2.22,0.158,[0.084,0.48,0.095],[0.39,0.219,0.111],15),
            Cypress=>(5.96,0.72,0.133,[0.052,0.204,0.072],[0.19,0.13,0.08],15),
            Olive=>(2.94,1.67,0.236,[0.202,0.305,0.152],[0.31,0.24,0.165],12),
            Spruce=>(6.1,1.52,0.163,[0.044,0.238,0.177],[0.18,0.093,0.053],18),
            Cactus=>(2.48,0.61,0.159,[0.21,0.46,0.127],[0.13,0.35,0.14],2),
            Snag=>(1.29,0.55,0.125,[0.;3],[0.34,0.254,0.155],3),
            Heather=>(0.62,0.68,0.047,[0.364,0.38,0.112],[0.169,0.087,0.041],7),
            Maple=>(4.28,1.78,0.179,[0.51,0.125,0.036],[0.24,0.127,0.072],14),
            Oak=>(3.85,1.81,0.204,[0.162,0.323,0.073],[0.24,0.119,0.049],15),
            Pine=>(5.1,1.43,0.139,[0.054,0.36,0.157],[0.27,0.105,0.045],19),
            Banyan=>(4.18,2.15,0.245,[0.057,0.254,0.108],[0.19,0.108,0.068],17),
            Birch=>(4.6,1.28,0.107,[0.288,0.434,0.097],[0.76,0.69,0.56],13),
            Fern=>(3.23,1.92,0.149,[0.072,0.308,0.092],[0.21,0.084,0.022],14),
            Willow=>(4.12,1.86,0.175,[0.12,0.32,0.132],[0.14,0.096,0.049],16),
        };
        let angle=rand(81)*TAU;
        let age=rand(1880);
        let (growth,girth,branches)=if age<0.17 {(0.49+age*1.1,0.61,0.65)}
            else if age<0.44 {(0.8,0.84,0.85)}
            else if age>0.87 {(1.14,1.36,1.14)}
            else {(1.,1.,1.)};
        let growth=if matches!(kind,Pine|Spruce){0.55+0.45*growth}else{growth};
        let mut prop=prop;
        prop.size*=growth;
        let scale=prop.size*(0.93+rand(82)*0.16);
        let lean=match kind {Pine|Spruce|Cypress|Cactus=>0.073,Heather=>0.1,Palm=>0.92,_=>0.49};
        let height=h*scale;
        let spread=r*scale*(0.84+0.28*rand(83));
        let radius=width*scale*girth*(0.85+0.33*rand(84));
        // Keep storm damage independent of presentation and saved tree size.
        let wind_load=(height*spread.powi(2)/13.)*(0.17/radius).powi(3);
        let mature=terrain::smooth((age-0.12)/0.32);
        let stature=match kind {
            Snag|Heather|Cactus=>0.,
            Olive|Acacia|Fern=>0.62,
            Pine|Spruce|Cypress|Palm=>1.03,
            Banyan|Oak|Birch=>1.62,
            _=>1.28,
        }*mature*(0.82+0.47*rand(1881));
        let crown=1.+0.45*stature;
        prop.size*=crown;
        let foliage=Vec3::from_array(leaves);
        let foliage=match kind {
            Palm|Banyan|Fern|Willow|Oak|Birch=>foliage.lerp(Vec3::new(0.041,0.201,0.084),0.39),
            Maple=>foliage.lerp(Vec3::new(0.083,0.24,0.049),0.75*rand(1882)),
            _=>foliage,
        };
        Self{base,prop,kind,height:height*(1.+stature),wind_load,spread:spread*crown,
            radius:if stature>0. {(radius*(1.+0.49*stature)).min(0.37)} else {radius},
            count:(n as f32*branches+rand(85)*4.).round().max(2.) as usize,
            leaves:foliage*Vec3::new(0.72+0.58*rand(86),0.83+0.29*prop.tint,1.),
            bark:Vec3::from_array(bark)*(0.57+0.33*rand(87)),
            bend:Vec3::new(angle.cos(),0.,angle.sin())*lean*scale*(0.45+rand(88))*crown}
    }

    fn random(&self,salt:u64)->f32 {land().hash(self.prop.x,self.prop.z,salt)}

    fn spine(&self,t:f32)->Vec3 {
        let phase=self.prop.tint*TAU;
        let lateral=self.bend.cross(Vec3::Y);
        let crook=(phase+7.4*t).sin()-phase.sin();
        self.base+Vec3::Y*self.height*t+self.bend*(t*t+0.24*crook)
            +lateral*(0.32*t*(phase+6.2*t).sin()+0.21*(t*3.1).sin())
    }

    fn fork(&self,i:usize)->(Vec3,Vec3,Vec3) {
        let t=i as f32/self.count as f32;
        let angle=self.prop.tint*TAU+i as f32*2.39996+self.random(200+i as u64)*0.47;
        let dir=Vec3::new(angle.cos(),0.,angle.sin());
        let jitter=self.random(320+i as u64);
        let (joint,reach,rise)=match self.kind {
            Acacia=>(0.33+0.46*t,0.98-0.69*t,0.58-0.45*t+0.075*jitter),
            Cypress=>(0.15+0.81*t,0.57-0.38*t,0.08),
            Spruce=>(0.13+0.82*t,0.92-0.78*t,0.012),
            Palm=>(0.944+0.052*t,0.87-0.46*t,-0.15+0.29*t),
            Pine=>(0.24+0.71*t,0.87-0.69*t,0.02+0.04*jitter),
            Fern=>(0.86+0.12*t,0.45-0.19*t,0.13+0.19*t),
            Willow=>(0.37+0.46*t,0.83-0.32*t,0.25-0.15*t),
            Birch=>(0.29+0.58*t,0.57-0.24*t,0.21-0.06*t),
            Banyan=>(0.29+0.52*t,0.85-0.44*t,0.18+0.07*jitter),
            _=>(0.34+0.51*t,0.78-0.48*t*t,0.21+0.11*jitter-0.09*t),
        };
        // Most large trees shed low boughs. Leave a few lateral scaffold limbs.
        let joint=if self.open_crown() {
            let lift=terrain::smooth((self.height-4.)/5.)*(1.-t)*0.13;
            joint+0.12*(jitter-0.5)+if i%5==0 {0.} else {lift}
        } else {joint};
        let start=self.spine(joint);
        let reach=if self.open_crown() {reach*(1.19+0.47*self.random(942+i as u64))} else {reach};
        let sunward=if self.open_crown() {self.bend*(0.42+0.29*jitter)} else {Vec3::ZERO};
        let tip=start+dir*self.spread*reach*(0.74+0.35*jitter)+Vec3::Y*self.height*rise+sunward;
        (start,tip,dir)
    }

    fn open_crown(&self)->bool {
        matches!(self.kind,Oak|Banyan|Birch|Willow|Acacia|Sakura|Olive|Maple)
    }

    // Share the exact fork joints between wood and leaf generation.
    fn joints(&self,i:usize,a:Vec3,tip:Vec3,dir:Vec3)->(Vec3,Vec3) {
        let size=self.prop.size;
        let lateral=dir.cross(Vec3::Y);
        let crook=self.random(500+i as u64)-0.5;
        let height=self.random(570+i as u64)-0.5;
        let middle=a.lerp(tip,0.43)+(lateral*crook*0.53+Vec3::Y*(height*0.32-0.12))*size;
        let split=middle.lerp(tip,0.55)+(lateral*crook.signum()*0.38+Vec3::Y*0.21)*size;
        (middle,split)
    }

    fn wood(&self,out:&mut Batch,earth:Option<&terrain::Earth>) {
        let r=self.radius;
        if self.kind==Cactus {
            limb(out,self.base-Vec3::Y*0.14,self.spine(1.),r,r*0.84,self.bark);
        } else {
            self.bole(out,None);
            self.roots(out,earth,1.);
        }
        self.boughs(out);
    }

    fn boughs(&self,out:&mut Batch) {
        let r=self.radius;
        if self.kind==Cactus {
            puff(out,self.spine(1.),Vec3::splat(r*0.88),self.leaves,self.prop.tint);
            for i in 0..self.count {
                let a=self.prop.tint*TAU+i as f32*2.4;
                let start=self.spine(0.28+i as f32*0.082);
                let joint=start+Vec3::new(a.cos(),0.16,a.sin())*self.spread;
                let tip=joint+Vec3::Y*self.height*(0.17+0.26*self.random(925+i as u64));
                limb(out,start,joint,r*0.56,r*0.62,self.bark);
                limb(out,joint-Vec3::Y*r*0.4,tip,r*0.65,r*0.56,self.bark);
                puff(out,tip,Vec3::splat(r*0.6),self.leaves,a);
            }
            return;
        }
        for i in 0..self.count {
            let (a,b,dir)=self.fork(i);
            if matches!(self.kind,Pine|Spruce|Fern|Palm) {self.crown(out,i,b,dir);}
            if self.open_crown() {
                let (joint,split)=self.joints(i,a,b,dir);
                let scale=r*(0.47-0.27*i as f32/self.count as f32);
                let elbow=joint.lerp(b,0.53)+dir*self.prop.size*0.087;
                let bark=self.bark*0.71;
                limb(out,a,joint,scale,scale*0.7,bark);
                limb(out,joint,elbow,scale*0.72,scale*0.37,bark);
                limb(out,elbow,b,scale*0.39,0.008,bark);
                limb(out,joint,split,scale*0.45,0.009,bark);
                if self.kind==Banyan && i%4==0 {
                    limb(out,b,b-Vec3::Y*self.height*0.39,0.022,0.005,bark);
                }
                continue;
            }
            let middle=a.lerp(b,0.48)+dir.cross(Vec3::Y)*(self.random(500+i as u64)-0.5)*0.24
                -Vec3::Y*0.065;
            let scale=r*if matches!(self.kind,Fern|Palm) {0.16} else {0.38};
            limb(out,a,middle,scale,scale*0.56,self.bark);
            limb(out,middle,b,scale*0.56,0.009,self.bark*1.14);
        }
    }

    // Follow the editable surface along each buttress, then bury its tip.
    // The gallery uses a flat floor instead of a terrain resource.
    // They grow out of the trunk below `top`, a share of its height.
    fn roots(&self,out:&mut Batch,earth:Option<&terrain::Earth>,top:f32) {
        let count=if self.open_crown() {7} else {5};
        for i in 0..count {
            let seed=self.random(716+i);
            let angle=TAU*i as f32/count as f32+self.prop.tint+(seed-0.5)*0.46;
            let d=Vec3::new(angle.cos(),0.,angle.sin());
            let r=self.radius*(0.73+0.54*seed);
            let reach=(r*(3.7+1.89*self.random(730+i))).min(1.1);
            let mut last=self.spine((0.07+0.08*seed).min(top));
            let mut width=r*0.59;
            for k in 1..=5 {
                let t=k as f32/5.;
                let bend=(t*5.7+seed*TAU).sin()*0.17;
                let mut p=self.base+(d+d.cross(Vec3::Y)*bend)*reach*t;
                let soil=earth.map_or(self.base.y,|e|e.height(p.x,p.z));
                p.y=soil+r*(0.81*(1.-t).powi(3)+0.13-0.32*t.powi(4));
                let taper=r*(0.55-0.51*t);
                let pigment=self.bark.lerp(Vec3::new(0.055,0.069,0.029),t*seed*0.65);
                limb(out,last,p,width,taper,pigment*(0.73-0.23*t));
                last=p;
                width=taper;
            }
        }
    }

    // Adjacent sections share a ring. Long grooves twist with the trunk
    // and deepen where the roots flare out of the soil.
    fn ring(&self,t:f32,buried:bool)->[(Vec3,Vec3,Vec3);20] {
            let grooves=std::array::from_fn::<_,20,_>(|j|self.random(1750+j as u64));
            let axis=(self.spine(t+0.015)-self.spine(t-0.015)).normalize_or_zero();
            let center=if buried {self.base-Vec3::Y*0.17} else {self.spine(t)};
            let flare=(1.-t*(self.height*0.95).max(5.)).max(0.);
            let radius=self.radius*(1.-0.91*t+0.76*flare*flare);
            std::array::from_fn::<_,20,_>(|j| {
                let a=TAU*j as f32/20.+self.prop.tint+0.63*t;
                let (sn,cs)=a.sin_cos();
                let radial=Vec3::new(cs,0.,sn);
                let groove=grooves[j];
                let grain=0.5+0.5*(a*5.-1.7*t).cos();
                let ridge=0.91+0.10*groove+grain*(0.08+0.32*flare);
                let slope=(grooves[(j+19)%20]-grooves[(j+1)%20])*0.26;
                let n=(radial-axis*axis.dot(radial)+radial.cross(Vec3::Y)*slope+Vec3::Y*flare*0.46).normalize();
                let bark=self.bark*(0.60+0.19*groove+0.11*grain)*(0.68+0.32*t);
                (center+radial*radius*ridge,n,bark)
            })
    }

    // Moss and weather on the bark. `mark` darkens the scars of a birch.
    fn weathered(&self,n:Vec3,c:Vec3,t:f32,j:usize,mark:f32)->Vec3 {
        let moss=Vec3::new(0.036,0.088,0.038);
        let damp=if matches!(self.kind,Acacia|Olive|Palm) {0.} else {
            terrain::smooth((0.34-t)*3.)*terrain::smooth((n.z+0.46*self.random(8200+(j%20) as u64))*1.3)
        };
        let grey=c.lerp(Vec3::splat(c.dot(Vec3::new(0.3,0.59,0.11))),0.34);
        (grey*mark*1.46).lerp(moss,damp*0.86)
    }

    // The trunk, from the ground or from where it was cut.
    fn bole(&self,out:&mut Batch,rim:Option<&[Vec3;20]>) {
        let start=out.begin_patch();
        // Restart atlas V on coincident rings instead of stretching a single
        // bark swatch over the entire trunk. Never interpolate across tiles.
        let period=if self.height>10. {2} else if self.height>5. {4} else {7};
        let mut previous=start;
        let mut first=0;
        if let Some(rim)=rim {
            let up=rim.map(|p|(p.y-self.base.y)/self.height*14.);
            first=((up.iter().copied().fold(0.,f32::max)+0.1).ceil() as usize).clamp(1,14);
            let tile=((first-1)/period*period) as f32;
            let row=self.ring((first as f32-0.5)/14.,false);
            for j in 0..=20 {
                let (_,n,c)=row[j%20];
                let tint=self.weathered(n,c,up[j%20]/14.,j,1.);
                out.bark(rim[j%20],n,tint,j as f32/20.,((up[j%20]-tile)/period as f32).clamp(0.,1.));
            }
        }
        for i in first..=14 {
            let row=self.ring(i as f32/14.,i==0);
            let mark=if self.kind==Birch && self.random(399+i as u64)<0.25 {0.41} else {1.};
            let seam=i>0 && i%period==0;
            for copy in 0..=usize::from(seam && i<14) {
              let current=out.vertex_count() as u32;
              let v=if seam && copy==0 {1.} else {(i%period) as f32/period as f32};
              for j in 0..=20 {
                let (p,n,c)=row[j%20];
                out.bark(p,n,self.weathered(n,c,i as f32/14.,j,mark),j as f32/20.,v);
              }
              if (i>first || rim.is_some()) && copy==0 {out.bark_strip(previous,20);}
              previous=current;
            }
        }
    }

    fn shade(&self,out:&mut Cards,near:bool,desert:bool) {
        if near && !desert {self.epiphytes(out);}
        if self.open_crown() {self.spray_crown(out,near);return;}
        if self.kind==Cypress {self.cypress(out,near);return;}
        if self.kind==Heather {self.shell(out,near,true);return;}
        if matches!(self.kind,Snag|Cactus) {return;}
        for i in 0..self.count {
            let (a,b,dir)=self.fork(i);
            let t=i as f32/self.count as f32;
            let side=dir.cross(Vec3::Y);
            let seed=self.random(621+i as u64);
            let frond_scale=if desert {0.76} else {1.};
            let pigment=if desert {self.leaves.lerp(Vec3::new(0.62,0.53,0.17),0.53)} else {self.leaves};
            let color=pigment*(0.67+0.54*t+0.16*seed);
            let tile=self.kind.spray()*4+(seed*4.) as usize;
            if matches!(self.kind,Pine|Spruce) {
                let r=self.prop.size*(0.81+self.random(980+i as u64)*0.34);
                let (center,width,height)=self.mass(t,b,r);

                let count=if near {15} else {7};
                for j in 0..count {
                    // Keep the original taiga whorls. Each spray starts inside and
                    // sweeps outward, including at the silhouette.
                    let angle=seed*TAU+j as f32*2.39996;
                    let radial=Vec3::new(angle.cos(),0.,angle.sin());
                    let tangent=radial.cross(Vec3::Y);
                    let h=0.06+0.43*self.random(8560+i as u64*23+j as u64);
                    let offset=radial*(1.-h*h).sqrt()*width+Vec3::Y*h*height;
                    let jitter=self.random(1200+i as u64*17+j as u64);
                    let (start,axis,half)={
                        (center+offset*0.27+Vec3::Y*height*0.54,
                         radial*width*(0.85+0.54*jitter)-Vec3::Y*height*(0.65+0.37*jitter),
                         tangent*width*0.62)
                    };
                    let shade=(0.48+0.25*h+0.31*jitter)*(0.83+0.25*t);
                    out.spray(near,tile^(j%4),start,axis,half,pigment*shade);
                }
                continue;
            }
            if matches!(self.kind,Palm|Fern) {
                // Each leaflet fan follows the bowed rachis instead of a rigid plane.
                let sections=if near {5} else {2};
                let r=self.prop.size*(0.81+self.random(980+i as u64)*0.34);
                for j in 0..sections {
                    let f=j as f32/sections as f32;
                    let root=a.lerp(b,f*1.28)+Vec3::Y*r*(1.74*f*(1.-f)-0.31*f*f);
                    let slope=(b-a)*1.28+Vec3::Y*r*(1.43-4.10*f);
                    let length=r*(0.57-0.33*f)*frond_scale;
                    for sign in [-1.,1.] {
                        let axis=side*(length*sign)+slope*(0.18+0.08*f)-Vec3::Y*length*(0.43+0.29*seed);
                        out.spray(near,tile^(j%4),root,axis,slope*(0.86/sections as f32),color*(0.72+0.33*f));
                    }
                }
                continue;
            }
            unreachable!("all other species use shells, sprays or bare stems");
        }
    }
}
fn limb(out:&mut Batch,a:Vec3,b:Vec3,r:f32,s:f32,color:Vec3) {
    let axis=(b-a).normalize();
    let u=axis.any_orthonormal_vector();
    let v=u.cross(axis);
    let sides=if r>0.075 {8} else {5};
    let start=out.begin_patch();
    let length=(b-a).length();
    let span=(r*3.6).clamp(0.08,0.88);
    let origin=0.5+0.46*(a.x*7.3+a.z*3.1).sin();
    let y=(a.y*0.37).rem_euclid(0.53);
    // Curve long scaffold branches and cache the radial frame across rings.
    let steps=if length>0.74 && r>0.04 {2} else {1};
    let bow=(u*(origin-0.5)-Vec3::Y*0.54)*length*0.13;
    let mut ring=[(Vec3::ZERO,0.);9];
    for (i,place) in ring.iter_mut().enumerate().take(sides) {
        let (sn,cs)=(i as f32*TAU/sides as f32).sin_cos();
        *place=(u*cs+v*sn,1.+0.058*(i as f32*3.7).sin());
    }
    ring[sides]=ring[0];
    for k in 0..=steps {
        let t=k as f32/steps as f32;
        let center=a.lerp(b,t)+bow*(4.*t*(1.-t));
        let radius=r+(s-r)*t;
        for (i,&(n,ridge)) in ring[..=sides].iter().enumerate() {
            let shade=0.84+0.19*n.y+0.13*t;
            out.bark(center+n*radius*ridge,n,color*shade*1.34,
                origin*(1.-span)+span*i as f32/sides as f32,y+t*(length*0.32).min(0.46));
        }
        if k>0 {out.bark_strip(start+((k-1)*(sides+1)) as u32,sides as u32);}
    }
}

pub fn trunk(out:&mut Batch,prop:terrain::Prop,earth:&terrain::Earth,zone:Option<biome::Zone>) {
    let tree=Tree::new(prop,earth,zone);
    let start=out.vertex_count();
    tree.wood(out,Some(earth));
    out.wind(start,tree.base,tree.height);
}

#[derive(Default)]
struct Cards {
    batch:Batch,
    // The same sprays and shoots, each on one flat card. For crowns so far
    // away that the folds of their leaves are smaller than a pixel.
    lean:bool,
    uv:Vec<[f32;2]>,
    tangents:Vec<[f32;4]>,
}

impl Cards {
    fn mesh(mut self)->Mesh {
        self.tangents.resize(self.uv.len(),[1.,0.,0.,1.]);
        self.batch.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT,self.tangents)
    }

    // A single basis per spray, without a second pass over all triangles.
    fn basis(&mut self,across:Vec3,up:Vec3,n:Vec3,count:usize) {
        self.tangents.resize(self.uv.len(),[1.,0.,0.,1.]);
        let u=across.normalize_or_zero();
        let sign=if n.cross(u).dot(up)>0. {-1.} else {1.};
        self.tangents.resize(self.uv.len()+count,u.extend(sign).to_array());
    }

    fn card(&mut self,tile:usize,root:Vec3,up:Vec3,half:Vec3,color:Vec3) {
        let n=up.cross(half).normalize();
        let n=if n.y<0. {-n} else {n};
        let first=self.batch.begin_patch();
        self.basis(half,up,n,4);
        let across=half.normalize_or_zero();
        for (u,v) in [(0.,0.),(0.,1.),(1.,1.),(1.,0.)] {
            let edge=2.*u-1.;
            let p=root+up*v+half*edge*(0.85+0.15*v);
            let facing=(n+Vec3::Y*(0.56+0.22*v)+across*edge*0.38).normalize();
            self.batch.vertex(p,facing,color*(0.63+0.56*v));
            self.uv.push(foliage::uv(tile,u,v));
        }
        self.batch.finish_leaf(first);
    }
}

fn extra_trees(c:&direct::Control,key:(i32,i32))->Vec<Tree> {
    if c.rushing() {return Vec::new();}
    let g=c.tile_origin(key);
    let mut plants=if c.is_home_tile(key){Vec::new()} else {c.stand(g,false,true)};
    plants.extend(c.water.ecology.colonists(g).filter(|p|{
        let cell=IVec2::new(p.x.div_euclid(10),p.z.div_euclid(10));
        planet::home(cell.x,cell.y) || c.surface(cell).site.summit.growth()>=0.4
    }));
    plants.into_iter().filter_map(|prop|{
        let id=prop.id();
        if c.removed.contains(&id) && !c.water.ecology.sprouted(id) {return None;}
        let at=c.local(id.position());
        let y=c.floor(at.x,at.y,false);
        if y<terrain::WATER {return None;}
        let mut ash = 0.;
        let region=if c.is_home_tile(key) {c.water.ecology.zone(c.zone(),at.x,at.y)}
            else {
                let site=c.surface(IVec2::new(prop.x.div_euclid(10),prop.z.div_euclid(10))).site;
                if site.summit.scorch>0.5 {
                    let mut snag=Tree::grow(prop,Vec3::new(at.x,y,at.y),Snag);
                    snag.bark=Vec3::new(0.043,0.029,0.021);
                    return Some(snag);
                }
                ash = site.summit.ash;
                c.zone().unwrap_or_else(||site.zone())
            };
        let kind=Species::habitat(region);
        let mut tree=Tree::grow(c.water.ecology.tree(prop),Vec3::new(at.x,y,at.y),kind);
        tree.leaves=tree.leaves.lerp(Vec3::new(0.22,0.205,0.185),ash);
        Some(tree)
    }).collect()
}
pub(super) fn extra_wood(out:&mut Batch,c:&direct::Control,key:(i32,i32)){
    for tree in extra_trees(c,key){
        let start=out.vertex_count();
        tree.wood(out,None);
        out.wind(start,tree.base,tree.height);
    }
}
// Far terrain has no wood mesh. Keep a tapered stem and sparse branch
// sprays together in the canopy batch instead of drawing orphaned leaves.
/// A tree beyond the live grid, with sprays of leaves all round it and a
/// shape one can tell its kind by.
fn far_crown(out:&mut Cards,root:Vec3,(height,radius):(f32,f32),species:Species,h:f32,color:Vec3) {
    let tile=species.spray()*4;
    let needles=matches!(species,Pine|Spruce);
    let low=if needles {0.17} else if matches!(species,Palm|Acacia) {0.68} else {0.34};
    let count=if needles {15} else {13};
    for i in 0..count {
        let f=(i as f32+0.5)/count as f32;
        let own=(h*311.+i as f32*7.13).sin()*0.5+0.5;
        let (sn,cs)=(h*37.3+i as f32*2.39996).sin_cos();
        let d=Vec3::new(cs,0.,sn);
        // How far the crown reaches out at that height.
        let wide=radius*if needles {1.06*(1.-f)+0.12} else {(1.-(1.7*f-0.72).powi(2)).max(0.09).sqrt()};
        let at=root+Vec3::Y*height*(low+(0.93-low)*f)+d*wide*0.22;
        let rise=if needles {-0.18+0.5*f} else {0.16+0.62*f+0.24*own};
        let axis=(d+Vec3::Y*rise)*wide*(0.86+0.28*own);
        let side=(d.cross(Vec3::Y)+Vec3::Y*(own-0.5)*0.5)*wide*0.62;
        let light=color*(0.56+0.62*f+0.16*own);
        out.card(tile+i%4,at,axis,side,light);
        // One across it, so that it is not a line from the side.
        out.card(tile+(i+2)%4,at+axis*0.3,Vec3::Y*wide*(0.52+0.3*own)+d*wide*0.2,side*0.94,light*1.06);
    }
    out.card(tile+3,root+Vec3::Y*height*0.8,Vec3::Y*height*0.23,Vec3::new(h.cos(),0.,h.sin())*radius*0.42,color*1.2);
}

fn distant_grove(key:(i32,i32),c:&direct::Control)->Cards {
    let mut out=Cards::default();
    let mut add=|tree:Tree| {
        let start=out.uv.len();
        let base=tree.base-Vec3::Y*0.52;
        let top=tree.spine(0.96);
        for side in [Vec3::X,Vec3::Z] {
            let w=side*tree.radius;
            for p in [base-w,top-w*0.21,base+w,base+w,top-w*0.21,top+w*0.21] {
                out.batch.vertex(p,(Vec3::Y*0.51+side).normalize(),tree.bark*0.59);
                out.uv.push(foliage::twig_uv());
            }
        }
        if !matches!(tree.kind,Snag|Cactus) {
            for i in 0..tree.count.min(14) {
                let k=i*tree.count/tree.count.min(14);
                let (a,b,dir)=tree.fork(k);
                let f=k as f32/tree.count as f32;
                let width=tree.prop.size*(0.85-0.31*f);
                let side=dir.cross(Vec3::Y);
                let anchor=base.lerp(top,((a.y-base.y)/(top.y-base.y)).clamp(0.,1.));
                let joint=anchor.lerp(b,0.65);
                let w=side*(0.31*tree.radius);
                for p in [anchor-w,anchor+w,joint] {
                    out.batch.vertex(p,Vec3::Y,tree.bark*0.55);
                    out.uv.push(foliage::twig_uv());
                }
                let jitter=tree.random(8230+i as u64);
                let axis=dir*((b-a).xz().length()*0.56+width*0.55)
                    +Vec3::Y*width*(0.35+0.53*jitter);
                let tone=tree.leaves*(0.53+0.57*f);
                let tile=tree.kind.spray()*4+i%4;
                out.card(tile,anchor.lerp(joint,0.47),axis,side*width,tone);
                out.card(tile^1,joint,(dir*0.24+Vec3::Y*(0.88+0.55*jitter))*width,
                    (side+dir*0.37)*width*0.86,tone*1.12);
            }
        }
        out.batch.wind(start,tree.base,tree.height);
    };
    for tree in extra_trees(c,key) {add(tree);}
    if c.is_home_tile(key) {
        for prop in land().props(key.0,key.1) {
            if let Some(tree)=Tree::living(prop,c) {add(tree);}
        }
    }
    out
}

pub(super) fn full_canopy(key:(i32,i32),control:&direct::Control,lean:bool)->Option<(Option<Mesh>,Mesh)> {
    // Both levels use exactly the same stems and climate. Discover roots once.
    let mut trees=extra_trees(control,key);
    let home=control.is_home_tile(key);
    if home {
        trees.extend(land().props(key.0,key.1).into_iter().filter_map(|prop|Tree::living(prop,control)));
    }
    let build=|near:bool| {
        let mut cards=Cards {lean:near,..default()};
        for tree in &trees {
            let start=cards.uv.len();
            tree.shade(&mut cards,near,control.water.desert);
            cards.batch.wind(start,tree.base,tree.height);
        }
        shrubs(&mut cards,key,control,near);
        cards
    };
    let far=build(false);
    let rich=lean.then(||build(true));
    if far.uv.is_empty() && rich.as_ref().is_none_or(|m|m.uv.is_empty()) {return None;}
    Some((rich.map(Cards::mesh),far.mesh()))
}

/// Chunks around the player whose leaves are folded one by one.
const FOLDED:i32=2;

fn canopy(key:(i32,i32),control:&direct::Control,near:bool,lean:bool)->Cards {
    let mut out=Cards {lean,..default()};
    for tree in extra_trees(control,key) {
        let start=out.uv.len();
        tree.shade(&mut out,near,control.water.desert);
        out.batch.wind(start,tree.base,tree.height);
    }
    if !control.is_home_tile(key){return out;}
    for prop in land().props(key.0,key.1) {
        if let Some(tree)=Tree::living(prop,control) {
            let start=out.uv.len();
            tree.shade(&mut out,near,control.water.desert);
            out.batch.wind(start,tree.base,tree.height);
        }
    }
    out
}

#[derive(Clone,Copy,PartialEq)]
enum Leaves {Sparse,Far,Lean,Folded}

pub(super) struct Grove(pub(super) Option<Mesh>);

// The same build is used for a predicted strip and a camera cut.
pub(super) fn distant_leaves(key:(i32,i32), control:&direct::Control) -> Grove {
    let mut cards=distant_grove(key,control);
    if !control.rushing() {slope_sprays(&mut cards,key,control,true);}
    Grove((!cards.uv.is_empty()).then(||cards.mesh()))
}
/// Beyond this many chunks two sprays of leaves share one card.
pub(super) const FAR:i32=8;

/// World-space bounds of shadow-casting crowns for local sun shafts.
#[derive(Component)]
pub(crate) struct SunCanopy;

type CanopyStamp = ((i32,i32),u64,bool,i32,i32,i32);
#[derive(Default)]
pub struct Cache {
    vista:std::collections::HashSet<Entity>,
    // Existing canopy LODs depend on the focus cell, not on camera yaw.
    settled:Option<CanopyStamp>,
    falling:BTreeMap<Entity,Option<Entity>>,
    material:Option<Handle<breeze::Foliage>>,
    // Key by parent entity: retirement also removes its foliage child.
    live:BTreeMap<Entity,(Leaves,bool,bool,Option<Entity>)>,
}

/// Computes the terrain-conforming resting tilt angle (radians) for a tree
/// rooted at `root` falling along horizontal unit direction `dir`.
pub(crate) fn fall_rest_angle(
    root: Vec3,
    dir: Vec2,
    height: f32,
    radius: f32,
    control: &super::direct::Control,
) -> f32 {
    let dir3 = Vec3::new(dir.x, 0., dir.y).normalize_or(Vec3::X);
    let mut angle = 1.62f32;
    for step in 1..=8 {
        let reach = height * step as f32 / 8.;
        let p = root + dir3 * reach;
        let support = control.floor(p.x, p.z,false) - root.y + radius * 0.7;
        angle = angle.min(reach.atan2(support));
    }
    angle.clamp(1.15, 2.05)
}

pub(crate) fn leaf_material(images:&mut Assets<Image>)->StandardMaterial {
    let [albedo,normal,orm]=foliage::material_maps(crate::profile::SEED);
    let packed=images.add(orm);
    StandardMaterial {
        base_color_texture:Some(images.add(albedo)),alpha_mode:AlphaMode::Mask(foliage::LEAF_CUTOFF),
        normal_map_texture:Some(images.add(normal)),
        metallic_roughness_texture:Some(packed.clone()), occlusion_texture:Some(packed),
        cull_mode:None,double_sided:false,perceptual_roughness:1.,
        diffuse_transmission:0.17, thickness:0.003, reflectance:0.23,
        ..default()
    }
}

// Isolated botanical comparison, using the very same builders as the world.
// Does not instantiate a simulation or touch any player save.
pub fn gallery(mut commands:Commands,mut meshes:ResMut<Assets<Mesh>>,
    mut materials:ResMut<Assets<StandardMaterial>>,mut images:ResMut<Assets<Image>>) {
    use bevy::render::camera::ScalingMode;
    let wet=std::env::args().any(|a|a=="--wet");
    let kinds=if wet {[Banyan,Fern,Willow]} else {[Oak,Pine,Birch]};
    let mut wood=Batch::default();
    let mut leaves=Cards::default();
    for (i,kind) in kinds.into_iter().enumerate() {
        let x=(i as f32-1.)*5.1;
        let prop=terrain::Prop{x:(x*10.) as i32,z:if wet {32} else {1},size:0.99,rock:false,tint:0.28+i as f32*0.24};
        let tree=Tree::grow(prop,Vec3::X*x,kind);
        tree.wood(&mut wood,None);
        tree.shade(&mut leaves,true,false);
    }
    for z in -55..=8 {
        for x in -12..=12 {
            for (i,j) in [(0,0),(0,1),(1,0),(1,0),(0,1),(1,1)] {
                let (u,v)=((x+i) as f32,(z+j) as f32);
                let tint=land().noise(u,v,2.8,82);
                let p=Vec3::new(u,0.,v);
                wood.vertex(p,Vec3::Y,Vec3::new(0.24,0.46,0.086).lerp(Vec3::new(0.67,0.79,0.58),tint*0.32+(-v/65.).max(0.)));
            }
        }
    }
    commands.spawn((Mesh3d(meshes.add(wood.mesh())),MeshMaterial3d(materials.add(ground_art::material(&mut images))),Transform::default()));
    let mesh=leaves.mesh();
    commands.spawn((Mesh3d(meshes.add(mesh)),MeshMaterial3d(materials.add(leaf_material(&mut images))),Transform::default()));
    commands.spawn((DirectionalLight{illuminance:15500.,shadows_enabled:true,..default()},
        Transform::from_xyz(5.,9.,4.).looking_at(Vec3::ZERO,Vec3::Y)));
    commands.spawn((Camera3d::default(),Projection::Orthographic(OrthographicProjection{
        scaling_mode:ScalingMode::FixedVertical{viewport_height:9.1},..OrthographicProjection::default_3d()}),
        Transform::from_xyz(0.,7.4,23.).looking_at(Vec3::Y*2.65,Vec3::Y)));
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn stream(
    mut chunks: ResMut<landscape::Chunks>,
    control: Res<direct::Control>,
    rig: Res<CameraRig>,
    view: Option<Res<viewpoint::View>>,
    settings: Option<Res<settings::Settings>>,
    talk: Option<Res<talk::Talk>>,
    mut commands: Commands,
    mut cache: Local<Cache>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut materials, mut images): (ResMut<Assets<breeze::Foliage>>, ResMut<Assets<Image>>),
) {
    if talk.is_some_and(|t| t.still()) {
        return;
    }
    let (x, z) = terrain::focus(&rig, view.as_deref());
    let control = viewpoint::View::render_land(view.as_deref(), &control);
    let desert = control.water.desert;
    let most=settings.as_deref().is_some_and(|s|s.lod_quality==settings::LodQuality::Max);
    let (near_r, canopy_r, shrub_r) = settings.as_deref().map_or((1, i32::MAX, i32::MAX), |s| {
        (
            if s.world_detail==0 && !most {s.lod_quality.near_canopy_radius()} else {s.detail_radius()},
            s.lod_quality.canopy_radius().max(s.chunk_radius()),
            if s.world_detail==0 && !most {s.lod_quality.shrub_radius()} else {s.detail_radius()},
        )
    });
    let material = cache
        .material
        .get_or_insert_with(|| {
            let base=leaf_material(&mut images);
            let atlas=images.get(base.base_color_texture.as_ref().unwrap()).unwrap();
            let alpha=foliage::depth_mask(atlas);
            materials.add(breeze::Foliage {
                base,
                extension: breeze::Breeze {mask:Some(images.add(alpha)),..default()},
            })
        })
        .clone();
    if chunks.leaves.is_none() {
        chunks.leaves = Some(material.clone());
    }
    // The horizon and each temporary page own their woodland children.
    cache.vista.retain(|id|chunks.tree_lines().any(|(parent,_)|parent==*id));
    for (parent,stands) in chunks.tree_lines() {
        if cache.vista.insert(parent) && !stands.is_empty() {
            let mut line=Cards::default();
            for &(root,zone,h) in stands {
                let species=Species::habitat(zone);
                let pine=matches!(species,Pine|Spruce);
                let (rise,width,tone)=match species {
                    Pine|Spruce=>(1.21,0.72,[0.036,0.106,0.081]),
                    Sakura=>(0.94,1.12,[0.31,0.157,0.168]),
                    Acacia=>(0.74,1.38,[0.142,0.169,0.061]),
                    Palm=>(1.26,0.97,[0.059,0.141,0.06]),
                    Banyan|Willow=>(1.09,1.34,[0.045,0.123,0.066]),
                    Maple=>(1.06,1.12,[0.135,0.127,0.057]),
                    _=>(1.,1.,[0.052,0.128,0.083]),
                };
                let height=(5.2+8.7*h)*rise;
                let radius=(1.45+1.85*h)*width;
                let color=Vec3::from_array(tone)*(0.74+0.51*h);
                let tile=species.spray()*4;
                let (sn,cs)=(h*37.3).sin_cos();
                for d in [Vec3::new(cs,0.,sn),Vec3::new(-sn,0.,cs)] {
                    let side=d*radius*0.067;
                    let top=root+Vec3::Y*height*0.74;
                    for p in [root-side,root+side,top] {
                        line.batch.vertex(p,(Vec3::Y+d).normalize(),color*0.49);
                        line.uv.push(foliage::twig_uv());
                    }
                    let base=root+Vec3::Y*height*if pine {0.19} else if matches!(species,Palm|Acacia) {0.67} else {0.39};
                    let axis=Vec3::Y*(height+root.y-base.y);
                    if most {continue;}
                    line.card(tile+(h*3.99) as usize,base,axis+d*radius*(h-0.5),d*radius,color);
                    let flank=d.cross(Vec3::Y);
                    line.card(tile+(h*7.) as usize%4,base+axis*0.12,axis*0.57+flank*radius*0.72,
                        d*radius*0.85,color*0.84);
                }
                if most {far_crown(&mut line,root,(height,radius),species,h,color);}
            }
            let mut mesh=line.mesh();
            mesh.asset_usage=bevy::asset::RenderAssetUsages::RENDER_WORLD;
            commands.spawn((Mesh3d(meshes.add(mesh)),MeshMaterial3d(material.clone()),
                Transform::default(),ChildOf(parent),bevy::pbr::NotShadowCaster,Name::new("Distant woodland")));
        }
    }
    let stamp=((x,z),chunks.revision,desert,near_r,canopy_r,shrub_r);
    if cache.settled==Some(stamp) {return;}
    let live: std::collections::HashSet<Entity> = chunks.live.values().copied().collect();
    cache.live.retain(|id, _| live.contains(id));
    cache.falling.retain(|id, _| live.contains(id));
    // CPU leaf trajectories are independent of the static canopy detail.
    let fall_radius=near_r.min(2);
    let mut sources=Vec::new();
    let mut pending = Vec::new();
    for (&key, &parent) in &chunks.live {
        if control.is_home_tile(key) && !cache.live.contains_key(&parent) && let Some(wood)=&chunks.material {
            windfall::spawn(terrain::tile(key),parent,control,&mut commands,&mut meshes,wood,&material);
        }
        let dist = (key.0 - x).abs().max((key.1 - z).abs());
        if dist<=fall_radius && control.is_home_tile(key) {
            if !cache.falling.contains_key(&parent) {
                sources.push((key,parent));
            }
        } else if let Some(Some(id))=cache.falling.remove(&parent) {
            commands.entity(id).despawn();
        }
        if dist > canopy_r {
            if let Some((_, _, _, child)) = cache.live.remove(&parent)
                && let Some(id) = child
            {
                commands.entity(id).despawn();
            }
            continue;
        }
        // A crown keeps its folded leaves one chunk longer than it takes to
        // get them, so that pacing along an edge does not rebuild it.
        let folded = FOLDED+i32::from(cache.live.get(&parent).is_some_and(|l|l.0==Leaves::Folded));
        let near = if dist > near_r {Leaves::Sparse} else if dist > FAR && chunks.crowns.contains_key(&parent) {Leaves::Far} else if dist > folded {Leaves::Lean} else {Leaves::Folded};
        let with_shrubs = dist <= shrub_r;
        if let Some(&(last, dry, last_shrubs, _)) = cache.live.get(&parent)
            && (near, desert, with_shrubs) == (last, dry, last_shrubs) {
            continue;
        }
        if matches!(near,Leaves::Lean|Leaves::Far) && with_shrubs && let Some(crown)=chunks.crowns.get(&parent) {
            if let Some((_,_,_,Some(old)))=cache.live.remove(&parent) {
                commands.entity(old).despawn();
            }
            let child=crown.as_ref().map(|(mesh,bounds)|commands.spawn((
                *bounds,Mesh3d(mesh[usize::from(near==Leaves::Far)].clone()),MeshMaterial3d(material.clone()),Transform::default(),
                ChildOf(parent),SunCanopy,Name::new("Canopy"),
            )).id());
            cache.live.insert(parent,(near,desert,with_shrubs,child));
            continue;
        }
        pending.push((key, parent, near, with_shrubs));
    }
    let budget=if cache.live.len()>=25 {3} else {6};
    cache.settled=(sources.len()<=3 && (settings.is_none() || pending.len()<=budget)).then_some(stamp);
    if settings.is_some() {
        pending.sort_by_key(|&(key, _, _, _)| (key.0 - x).pow(2) + (key.1 - z).pow(2));
        pending.truncate(budget);
    }
    sources.sort_by_key(|&((i,j),_)| (i-x).pow(2)+(j-z).pow(2));
    sources.truncate(3);
    let leaves=landscape::parallel(&sources, |&(key,_)| {
        let mut fall=fall::Fall::new(key,control)?;
        let mesh=fall.mesh(control,0.);
        Some((fall,mesh))
    });
    for ((_,parent), particles) in sources.into_iter().zip(leaves) {
        let id=particles.map(|(fall,mesh)| commands.spawn((
            fall, Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()),
            bevy::render::view::NoFrustumCulling, bevy::pbr::NotShadowCaster,
            ChildOf(parent), Transform::default(), Name::new("Leaf fall"),
        )).id());
        cache.falling.insert(parent,id);
    }
    let built = landscape::parallel(&pending, |&(key, parent, near, with_shrubs)| {
        if near==Leaves::Sparse && !with_shrubs && chunks.is_far(key)==Some(true) {
            if chunks.groves.contains_key(&parent) {return None;}
            return distant_leaves(key,control).0.map(|mesh|(mesh,None));
        }
        let mut cards = if chunks.is_far(key)==Some(true) {
            distant_grove(key,control)
        } else {
            canopy(key,control,near!=Leaves::Sparse,near==Leaves::Lean)
        };
        if with_shrubs {
            shrubs(&mut cards,key,control,near!=Leaves::Sparse);
        } else if !control.rushing() {
            slope_sprays(&mut cards,key,control,chunks.is_far(key)==Some(true));
        }
        if cards.uv.is_empty() {
            return None;
        }
        // Folded leaves cast the shadow of their lean shape.
        let shade=(near==Leaves::Folded && !chunks.crowns.contains_key(&chunks.live[&key])).then(||{
            let mut cards=canopy(key,control,true,true);
            if with_shrubs {shrubs(&mut cards,key,control,true);}
            cards.mesh()
        });
        Some((cards.mesh(),shade))
    });
    for ((_, parent, near, with_shrubs), built) in pending.into_iter().zip(built) {
        let built=match chunks.groves.remove(&parent) {
            Some(Grove(mesh)) if near==Leaves::Sparse && !with_shrubs=>mesh.map(|m|(m,None)),
            _=>built,
        };
        // Retire only the replacements selected for this frame.
        // Queued chunks retain their current canopy until their turn.
        if let Some((_,_,_,Some(old)))=cache.live.remove(&parent) {
            commands.entity(old).despawn();
        }
        let child = built.map(|(mut mesh,shade)| {
            // Static cards move with the wind shader. Keep their CPU data
            // only in worlds that have no renderer (e.g. geometry tests).
            if settings.is_some() { mesh.asset_usage=bevy::asset::RenderAssetUsages::RENDER_WORLD; }
            let mut ec = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                ChildOf(parent),
                Name::new("Canopy"),
            ));
            if near!=Leaves::Sparse {ec.insert(SunCanopy);}
            if matches!(near,Leaves::Sparse|Leaves::Folded) {
                ec.insert(bevy::pbr::NotShadowCaster);
            }
            let id=ec.id();
            if near==Leaves::Folded {
                let cached=chunks.crowns.get(&parent).and_then(Option::as_ref);
                if let Some(shade)=shade.map(|mut m|{
                    if settings.is_some() {m.asset_usage=bevy::asset::RenderAssetUsages::RENDER_WORLD;}
                    meshes.add(m)
                }).or_else(||Some(cached?.0[0].clone())) {
                    let mut shadow=commands.spawn((landscape::Shade,Mesh3d(shade),MeshMaterial3d(material.clone()),
                        Transform::default(),ChildOf(id),Name::new("Leaf shadows")));
                    if let Some((_,bounds))=cached {shadow.insert(*bounds);}
                }
            }
            id
        });
        cache.live.insert(parent, (near, desert, with_shrubs, child));
    }
}

// Use wall time rather than clamped simulation time. These measurements
// include the virtual display and software renderer when run in CI.
pub fn frame_cost(rig:Res<CameraRig>,mut last:Local<Option<std::time::Instant>>) {
    let now=std::time::Instant::now();
    if let Some(before)=last.replace(now) {
        let key=terrain::focus(&rig,None);
        println!("frame {} {} {}",key.0,key.1,now.duration_since(before).as_micros());
    }
}

// Opt-in CPU measurements. Compare identical terrain, visibility and seed.
pub fn profile() {
    use std::time::Instant;
    let control=direct::Control::default();
    let sample=|full:bool|{
        let mut vertices=0;
        let mut occupied=0;
        let mut triangles=0;
        for i in -2_i32..=2 {
            for j in -2_i32..=2 {
                let cards=canopy((i,j),&control,full || i.abs().max(j.abs())<=1,false);
                if !cards.uv.is_empty() {
                    occupied+=1;
                    let mesh=cards.mesh();
                    let mesh=std::hint::black_box(mesh);
                    vertices+=mesh.count_vertices();
                    triangles+=mesh.indices().map_or_else(||mesh.count_vertices(),|indices|indices.len())/3;
                }
            }
        }
        (vertices,occupied,triangles)
    };
    let mut times=[0_u128;9];
    for full in [true,false] {
        let (vertices,occupied,triangles)=sample(full);
        for elapsed in &mut times {
            let start=Instant::now();
            assert_eq!(sample(full),(vertices,occupied,triangles));
            *elapsed=start.elapsed().as_micros();
        }
        times.sort_unstable();
        println!("foliage full={full} occupied={occupied} triangles={triangles} vertices={vertices} median_build_us={}",times[4]);
    }
    let mut vertices=0;
    for (i,elapsed) in times.iter_mut().enumerate() {
        let start=Instant::now();
        vertices=water_view::sample_vertices(&control,i as f32/9.);
        *elapsed=start.elapsed().as_micros();
    }
    times.sort_unstable();
    println!("water triangles={} median_build_us={}",vertices/3,times[4]);
}

impl Tree {
    // Overlapping, uneven masses keep the canopy solid from above and below.
    // Alpha-cutout leaf sprays break up their outside edges at close range.
    fn mass(&self,t:f32,_tip:Vec3,r:f32)->(Vec3,f32,f32){
        match self.kind {
            Pine|Spruce=>{
                let center=self.spine(0.185+0.81*t);
                (center,self.spread*(0.78-0.69*t),r*(0.69-0.34*t))
            }
            _=>unreachable!(),
        }
    }

    fn crown(&self,out:&mut Batch,i:usize,tip:Vec3,dir:Vec3){
        let t=i as f32/self.count as f32;
        let jitter=self.random(980+i as u64);
        let r=self.prop.size*(0.81+jitter*0.34);
        let (center,width,height)=match self.kind {
            Snag|Cactus=>return,
            Palm|Fern=>{
                let (start,_,_)=self.fork(i);
                let side=dir.cross(Vec3::Y);
                let mut last=start;
                for j in 1..=6{
                    let f=j as f32/6.;
                    let end=start.lerp(tip,f*1.28)+Vec3::Y*r*(1.74*f*(1.-f)-0.31*f*f);
                    let width=0.029*r*(1.-0.78*f);
                    let col=self.leaves*(0.48+0.39*f+0.23*jitter);
                    // A tapered midrib underneath the perforated fans.
                    for (p,w) in [(last,-1.),(end,-0.8),(last,1.),(last,1.),(end,-0.8),(end,0.8)] {
                        out.vertex(p+side*width*w,(Vec3::Y+side*w*0.32).normalize(),col);
                    }
                    last=end;
                }
                return;
            }
            _=>self.mass(t,tip,r),
        };
        let color=self.leaves*(0.38+0.36*t+0.17*jitter);
        puff(out,center,Vec3::new(width*0.78,height*0.74,width*0.76),color,jitter*TAU);

    }
}

fn puff(out:&mut Batch,center:Vec3,radii:Vec3,color:Vec3,phase:f32){
    let ring=|j:usize,k:usize|{
        let a=phase+(j%8) as f32*TAU/8.+k as f32*0.31;
        let (y,r)=match k {0=>(-0.72,0.),1=>(-0.23,0.93),2=>(0.48,0.8),_=>(1.,0.)};
        let radius=r*(1.+0.124*(a*3.+phase).sin());
        let d=Vec3::new(a.cos()*radius,y+0.12*radius*(5.*a).cos(),a.sin()*radius);
        let normal=(d/radii+Vec3::Y*0.31).normalize_or_zero();
        (center+d*radii,normal,color*(0.73+0.32*d.y+0.074*radius*(7.*a).cos()))
    };
    let points:[[_;8];4]=std::array::from_fn(|k|std::array::from_fn(|j|ring(j,k)));
    for j in 0..8{
        let next=(j+1)%8;
        for k in 0..3{
            let [a,b,c,d]=[points[k][j],points[k+1][j],points[k][next],points[k+1][next]];
            let mut tri=|vertices:[(Vec3,Vec3,Vec3);3]|{
                let face=(vertices[1].0-vertices[0].0).cross(vertices[2].0-vertices[0].0).normalize_or_zero();
                for (p,n,c) in vertices {out.vertex(p,(n+0.49*face).normalize_or_zero(),c);}
            };
            if k>0 {tri([a,b,c]);}
            if k<2 {tri([c,b,d]);}
        }
    }
}

impl Tree {
    // A single star-shaped boundary per tree. Sample the same 3D field at
    // either detail level. Shared poles and modulo longitude close the mesh.
    fn shell(&self,out:&mut Cards,near:bool,detail:bool) {
        let (w,cy,h)=match self.kind {
            Cypress=>(0.63,0.61,0.44),
            Heather=>(1.09,0.78,0.56),
            _=>unreachable!(),
        };
        let width=w*self.spread;
        let axes=Vec3::new(width,self.height*h,width*(0.77+0.42*self.random(1800)));
        let center=self.spine(cy);
        let phase=self.random(1801)*TAU;
        let lobes=4.+(self.random(1802)*4.).floor();
        let skew=Vec3::new(self.random(1803)-0.5,0.,self.random(1804)-0.5);
        let (cols,rows)=if near {(28,16)}else{(16,9)};
        let point=|i:usize,j:usize|{
            let u=(i%cols) as f32/cols as f32;
            let v=j as f32/rows as f32;
            let theta=u*TAU;
            let (y,r)=((v-0.5)*TAU*0.5).sin_cos();
            let d=if j==0 {Vec3::NEG_Y} else if j==rows {Vec3::Y} else {Vec3::new(theta.cos()*r,y,theta.sin()*r)};
            let f=d+Vec3::splat(phase);
            let folds=(d.x*(3.5+phase*0.23)+phase).sin()*(d.z*(4.2+phase*0.46)-phase).cos()*(y*4.9+phase).sin();
            let rib=(lobes*theta+2.8*y+phase).cos()*r*r;
            let fine=(f.dot(Vec3::new(9.,-13.,7.))).sin()*(f.dot(Vec3::new(11.,5.,-8.))).sin();
            let shape=1.+0.087*rib+0.181*folds+0.081*fine+0.19*d.dot(skew);
            let mut q=d*shape;
            if self.kind==Cypress {q.x*=1.-y*0.39;q.z*=1.-y*0.39;}
            let p=center+axes*(q+skew*(y*0.39));
            let shade=(0.87+0.33*y+0.14*folds+0.09*fine+0.11*rib).max(0.22);
            let pigment=self.leaves*shade*Vec3::new(1.+0.18*folds,1.,1.-0.12*folds);
            (p,pigment,d)
        };
        let grid:Vec<_>=(0..=rows).flat_map(|j|(0..cols).map(move |i|point(i,j))).collect();
        let at=|i:usize,j:usize|grid[j*cols+i%cols];
        let mut normals=Vec::with_capacity(grid.len());
        for j in 0..=rows {
            for i in 0..cols {
                let radial=(at(i,j).2/axes).normalize();
                let n=if j==0 || j==rows {radial} else {
                    let du=at(i+1,j).0-at(i+cols-1,j).0;
                    let dv=at(i,j+1).0-at(i,j-1).0;
                    (dv.cross(du).normalize_or_zero()+0.62*radial).normalize()
                };
                normals.push(n);
            }
        }
        if detail {
            // Sample the crown itself. Each shoot grows out of one surface
            // vertex and follows its local normal and a seeded side branch.
            let density=if near {0.66}else{0.48};
            let conifer=self.kind==Cypress;
            let tile=if conifer {Pine}else{Birch}.spray()*4;
            for j in 2..rows-1 {
                for i in 0..cols {
                    let salt=2300+(j*cols+i) as u64*4;
                    let (p,c,d)=at(i,j);
                    if self.random(salt)>density*(1.-d.y*d.y).sqrt() {continue;}
                    let radial=Vec3::new(d.x,0.,d.z).normalize();
                    let side=radial.cross(Vec3::Y);
                    let tilt=self.random(salt+1)-0.5;
                    let rise=if conifer {1.18}else{0.43};
                    let span=width*(0.52+0.74*self.random(salt+2))*(1.-0.46*d.y.max(0.));
                    let axis=(radial+Vec3::Y*rise+side*tilt)*span;
                    let half=(side+Vec3::Y*tilt)*span*if near {0.63}else{0.85};
                    let tint=c*(0.81+0.54*self.random(salt+3));
                    out.card(tile+(i+j)%4,p-axis*0.12,axis,half,tint);
                }
            }
        }
        let mut emit=|i:usize,j:usize|{
            let (p,c,d)=at(i,j);
            out.batch.vertex(p,normals[j*cols+i%cols],c);
            out.uv.push(foliage::crown_uv(d,phase/TAU));
        };
        for j in 0..rows {
            for i in 0..cols {
                if j>0 {emit(i,j);emit(i,j+1);emit(i+1,j);}
                if j+1<rows {emit(i+1,j);emit(i,j+1);emit(i+1,j+1);}
            }
        }
    }
}

impl Cards {
    // Two faces meet at a raised midrib. No transparent rectangle, spherical
    // clump or copied canopy surface is needed for the small leaves.
    fn shoot(&mut self,base:Vec3,axis:Vec3,side:Vec3,color:Vec3,normal:Vec3,kind:Species) {
        let n=(normal+Vec3::Y*0.78).normalize_or_zero();
        if self.lean {
            // All five leaves are on one swatch of the atlas.
            let bloom=if kind==Sakura {color.lerp(Vec3::new(1.,0.75,0.81),0.3)} else {color};
            let across=side.normalize_or_zero();
            self.basis(side,axis,n,4);
            let first=self.batch.begin_patch();
            for (u,v) in [(0.,0.),(0.,1.),(1.,1.),(1.,0.)] {
                let edge=2.*u-1.;
                self.batch.vertex(base+axis*(1.3*v)+side*(0.9*edge),
                    (n+across*edge*0.4).normalize_or_zero(),bloom*(0.66+0.6*v));
                self.uv.push(foliage::uv(kind.spray()*4+1,u,v));
            }
            self.batch.finish_leaf(first);
            return;
        }
        let uv=foliage::twig_uv();
        for p in [base-side*0.032,base+side*0.032,base+axis*0.91] {
            self.batch.vertex(p,n,color*0.52);
            self.uv.push(uv);
        }
        let size=side.length();
        for k in 0..5 {
            let t=k as f32*0.19;
            let sign=if k%2==0 {1.} else {-1.};
            let root=base+axis*t;
            let blade=axis*(0.67-0.23*t)+side*sign*(0.71-0.53*t);
            let bloom=kind==Sakura && k>=2;
            let tile=foliage::leaf_tile(if kind==Sakura && !bloom {Birch} else {kind});
            let width=match kind {
                Sakura if bloom=>0.52,Maple=>0.46,Oak|Birch=>0.36,
                Willow|Olive=>0.26,_=>0.33,
            };
            let across=blade.cross(n).try_normalize().unwrap_or_else(||n.any_orthonormal_vector());
            self.basis(across,blade,n,4);
            let wing=across*size*width;
            let tip=root+blade*(1.05+0.11*sign)+across*(sign*0.048*size)-n*(0.08*size*t);
            let mid=root.lerp(tip,0.5)-n*size*if bloom {0.054} else {0.096};
            let col=if bloom {color.lerp(Vec3::new(1.,0.75,0.81),0.47)} else {color*1.13};
            let first=self.batch.begin_patch();
            let turn=(n+blade.normalize_or_zero()*0.32).normalize_or_zero();
            for (p,facing,value,u,v) in [
                (root,n,0.53,0.5,0.),
                (mid-wing,(n-across*0.56).normalize_or_zero(),0.96,0.,0.5),
                (tip,turn,1.32,0.5,1.),
                (mid+wing,(n+across*0.56).normalize_or_zero(),1.04,1.,0.5),
            ] {
                self.batch.vertex(p,facing,col*value);
                self.uv.push(foliage::uv(tile,u,v));
            }
            self.batch.finish_leaf(first);
        }
    }
}

// Two crossed sprays per clump between the detailed understorey and
// the tree line. One shared lattice for all candidate roots on this tile.
fn slope_sprays(out: &mut Cards, key: (i32, i32), c: &direct::Control, far: bool) {
    let (x, z) = (key.0 * terrain::SIDE, key.1 * terrain::SIDE);
    let heights: [f32; 25] =
        std::array::from_fn(|k| c.vertex(x + 4 * (k % 5) as i32, z + 4 * (k / 5) as i32));
    let region = land();
    let country = country::at(c.tile_origin(key));
    let cave = cave::at(c.tile_origin(key));
    for j in 0..4 {
        for i in 0..4 {
            let k = i + j * 5;
            let [a, b, d, e] = [0, 1, 5, 6].map(|t| heights[k + t]);
            // The coarse grid uses a fan along the tide line. Leave this strip free.
            if a.min(b).min(d).min(e) < terrain::WATER + 0.47 {
                continue;
            }
            let up = Vec3::new(a + d - b - e, 8., a + b - d - e).normalize().y;
            if !(0.61..0.995).contains(&up) {
                continue;
            }
            let (u, v) = (x + 4 * i as i32, z + 4 * j as i32);
            let cell = c.global(u, v);
            for q in 0..3u64 {
                let rand = |s: u64| region.hash(cell.x, cell.y, 17542 + q * 6 + s);
                let (s, t) = (rand(0), rand(1));
                let (px, pz) = (u as f32 + s * 4., v as f32 + t * 4.);
                let g = c.global(px.floor() as i32, pz.floor() as i32);
                if c.paving.0.contains(&(g.x, g.y))
                    || cave.is_some_and(|v| landscape::opening(v, g))
                {
                    continue;
                }
                let zone = if planet::home(g.x, g.y) {
                    if c.earth.steps(g.x, g.y) != 0
                        || c.water.blocked(g.x, g.y)
                        || region.path(px, pz) < 1.7
                    {
                        continue;
                    }
                    c.water.ecology.zone(c.zone(), px, pz)
                } else {
                    let at = c.surface(g);
                    if at.channel || !at.site.exposed_soil() {
                        continue;
                    }
                    if at.site.summit.lift > 0. {
                        let habitat=highlands::Patch::at(g,at.site,up);
                        if rand(5) >= habitat.grass {continue;}
                    }
                    c.zone().unwrap_or_else(|| at.site.zone())
                };
                let hill = zone.hillside(up);
                if rand(2) >= hill {
                    continue;
                }
                let part = Vec2::new(px.fract().abs(), pz.fract().abs());
                if country.as_ref().is_some_and(|l| !l.keeps(l.own(g) + part, rand(3))) {
                    continue;
                }
                let y = if !far {
                    c.floor(px, pz, false)
                } else if s + t <= 1. {
                    a + s * (b - a) + t * (d - a)
                } else {
                    e + (1. - s) * (d - e) + (1. - t) * (b - e)
                };
                if y < terrain::WATER + 0.38 {
                    continue;
                }
                let root = Vec3::new(px, y - 0.11, pz);
                let (sn, cs) = (TAU * rand(3)).sin_cos();
                let size = 0.71 + 0.84 * rand(4);
                let tint = zone.flora().0.lerp(Vec3::new(0.044, 0.185, 0.048), 0.74)
                    * (0.67 + 0.57 * rand(5));
                let start = out.uv.len();
                for side in [Vec3::new(sn, 0., cs), Vec3::new(-cs, 0., sn)] {
                    let up = Vec3::Y + side.cross(Vec3::Y) * 0.46;
                    out.card(
                        Birch.spray() * 4 + q as usize,
                        root,
                        up * size,
                        side * size * 0.93,
                        tint,
                    );
                }
                out.batch.wind(start, root, size);
            }
        }
    }
}

fn shrubs(out: &mut Cards, key: (i32, i32), control: &direct::Control, near: bool) {
    use biome::Zone::*;
    let cave = cave::at(control.tile_origin(key));
    let country = country::at(control.tile_origin(key));
    for i in 0..64 {
        let x = key.0 * terrain::SIDE + 2 * (i % 8);
        let z = key.1 * terrain::SIDE + 2 * (i / 8);
        let g = control.global(x, z);
        let rand = |s| land().hash(g.x, g.y, s);
        let (u, v) = (x as f32 + rand(4121) * 1.94, z as f32 + rand(4122) * 1.94);
        let (a, b) = (u.floor() as i32, v.floor() as i32);
        let at = control.global(a, b);
        let part = Vec2::new(u - a as f32, v - b as f32);
        if country.as_ref().is_some_and(|l| !l.keeps(l.own(at) + part, rand(4125))) {
            continue;
        }
        let mut slope_site=None;
        let zone = if planet::home(at.x, at.y) {
            if land().path(u, v) < 1.85
                || u.hypot(v) < 3.8
                || control.water.blocked(a, b)
                || control.earth.steps(a, b) != 0
            {
                continue;
            }
            control.water.ecology.zone(control.zone(), u, v)
        } else {
            let sample = control.surface(at);
            if sample.channel
                || !sample.site.exposed_soil()
                || cave.is_some_and(|c| landscape::opening(c, at))
            {
                continue;
            }
            if sample.site.summit.lift>0. {slope_site=Some(sample.site);}
            control.zone().unwrap_or_else(|| sample.site.zone())
        };
        if zone.bare() {
            continue;
        }
        let (soil, density, _, flower) = zone.flora();
        let patch = land().noise(
            g.x as f32 + (u - x as f32),
            g.y as f32 + (v - z as f32),
            6.3,
            4111,
        );
        let growth = match zone {
            Temperate | Rainforest | Wetland | Tropical | WestEurope | Cherry => 1.24,
            Taiga | Plains | Mediterranean => 1.14,
            _ => 1.,
        };
        // Root on the same triangle as the walkable ground. A single
        // diagonal height difference misses slopes facing across that diagonal.
        let (s, t) = (u - a as f32, v - b as f32);
        let (b1, b2) = (control.vertex(a + 1, b), control.vertex(a, b + 1));
        let (y, dx, dz) = if s + t <= 1. {
            let h = control.vertex(a, b);
            (h + s * (b1 - h) + t * (b2 - h), b1 - h, b2 - h)
        } else {
            let h = control.vertex(a + 1, b + 1);
            (
                h + (1. - t) * (b1 - h) + (1. - s) * (b2 - h),
                h - b2,
                h - b1,
            )
        };
        let up = (1. + dx * dx + dz * dz).sqrt().recip();
        let hill = zone.hillside(up);
        if y < terrain::WATER + 0.17
            || up < 0.62
            || rand(4123) > density * growth * (0.10 + 0.65 * patch + hill * (0.22 + 0.31 * patch))
        {
            continue;
        }
        // Thin only surviving candidates. Alpine shrubs need an actual
        // soil pocket and stay low at the tree line.
        let footing=slope_site.map_or(1., |s| {
            let h=highlands::Patch::at(at,s,up);
            1.-h.weight*(1.-h.grass)
        });
        if rand(4126)>=footing {continue;}
        let paved = |i, j| control.paving.0.contains(&(at.x + i, at.y + j));
        if (-1..=1).any(|i| (-1..=1).any(|j| paved(i, j))) {
            continue;
        }
        let start = out.uv.len();
        let base = Vec3::new(u, y - 0.047, v);
        let size = (0.44 + 0.71 * rand(4124)) * footing.sqrt()
            * (1. + 0.28 * hill)
            * match zone {
                Tundra | Alpine => 0.56,
                Rainforest | Tropical => 1.27,
                _ => 1.,
            };
        let green = soil.lerp(Vec3::new(0.059, 0.24, 0.071), 0.74);
        out.thicket(base, size, green, flower, near, rand);
        out.batch.wind(start, base, size * 1.3);
    }
}

// Grow one branching mesh from the scaffold. There is no opaque core:
// daylight and shadows travel through real gaps between terminal shoots.
impl Tree {
    fn spray_crown(&self,out:&mut Cards,near:bool) {
        let size=self.prop.size;
        let (fan,lift,leaf)=match self.kind {
            Birch=>(0.52,0.6,0.87),
            Acacia=>(0.82,0.19,0.97),
            Olive=>(0.55,0.39,0.82),
            Willow=>(0.64,0.51,0.99),
            Banyan=>(0.81,0.61,1.14),
            Sakura=>(0.73,0.51,1.07),
            _=>(0.68,0.53,1.),
        };
        let uv=foliage::twig_uv();
        for i in 0..self.count {
            let (a,tip,dir)=self.fork(i);
            let (joint,split)=self.joints(i,a,tip,dir);
            let elbow=joint.lerp(tip,0.53)+dir*size*0.087;
            let t=i as f32/self.count as f32;
            let salt=12000+i as u64*1000;
            let rand=|s|self.random(salt+s);
            let exposure=terrain::smooth(t);
            let tint=Vec3::new(0.66,0.86,1.18).lerp(Vec3::new(1.23,1.08,0.73),exposure);
            let color=self.leaves*tint*Vec3::new(0.65+0.43*rand(0),0.78+0.22*rand(1),1.)
                *(0.42+0.67*t);
            let spread=size*(0.66+0.41*rand(2));
            let shoots=if near {6} else {4};
            let phase=rand(3)*TAU;
            for j in 0..shoots {
                let key=10+j*100;
                let angle=2.39996*j as f32+phase+0.72*(rand(key+65)-0.5);
                let (sn,cs)=angle.sin_cos();
                let d=Vec3::new(cs,0.,sn);
                let extent=0.36+0.64*rand(key);
                let origin=if j%4==1 {split} else {elbow.lerp(tip,0.33+0.67*rand(key+1))};
                let branch=(d*fan*extent+dir*0.088+Vec3::Y*lift*(1.15-0.8*extent+0.25*rand(key+2)))*spread;
                let end=origin+branch;
                let cross=branch.normalize_or_zero().any_orthonormal_vector();
                let w=cross*0.012*size;
                for p in [origin-w,origin+w,end] {
                    out.batch.vertex(p,Vec3::Y,self.bark*0.56);
                    out.uv.push(uv);
                }
                // Fill the inner crown with atlas sprays. Keep isolated leaves
                // along the silhouette, where individual folds remain visible.
                let tile=self.kind.spray()*4+(rand(key+3)*4.) as usize;
                let side=d.cross(Vec3::Y);
                // Branch ends carry the tufts. Outer leaves droop under their
                // weight, with a smaller lateral fan at an alternate node.
                let curtain=if self.kind==Willow {-0.84} else {-0.31+0.32*rand(key+4)};
                let axis=branch*0.64+(Vec3::Y*curtain+d*0.43)*size;
                let width=(0.40+0.22*rand(key+5))*size*if near {1.} else {1.24};
                let cant=rand(key+62)-0.5;
                out.spray(near,tile,origin.lerp(end,0.39),axis,(side+Vec3::Y*cant*0.41)*width,color*1.16);
                let inner=origin.lerp(end,0.15+0.18*rand(key+63));
                let lateral=side*if j%2==0 {1.} else {-1.};
                let spur=axis*0.54+lateral*size*(0.46+0.23*cant);
                out.spray(near,tile^1,inner,spur,
                    (spur.cross(Vec3::Y).normalize_or(side)+Vec3::Y*0.17)*width*0.87,color*1.18);
                // Preserve the outer silhouette with folded leaves. The
                // normal-mapped sprays provide the inner and distant detail.
                let pairs=if near {2} else {1};
                for k in 0..pairs {
                    let s=key+6+k*6;
                    let f=0.28+0.7*(k as f32+rand(s))/pairs as f32;
                    let start=origin+branch*f;
                    let az=angle+2.4*k as f32+rand(s+1);
                    let (sine,cosine)=az.sin_cos();
                    let radial=Vec3::new(cosine,0.,sine);
                    let side=radial.cross(Vec3::Y);
                    let up=if self.kind==Willow {-1.6} else {0.12+0.87*rand(s+2)};
                    let axis=(radial*0.94+d*0.62+Vec3::Y*up).normalize_or_zero();
                    let len=(0.208+0.134*rand(s+3))*leaf*size*if near {1.}else{1.68};
                    let n=(Vec3::Y*(0.51+0.47*f)+radial*0.5+d*0.35).normalize_or_zero();
                    let tone=color*(0.28+0.79*f+0.33*rand(s+4));
                    out.shoot(start,axis*len,side*len*0.81,tone,n,self.kind);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_roots_in_an_overridden_biome_share_one_species() {
        let mut c=direct::Control::default();
        let roots:Vec<_>=(-2..=2).flat_map(|i|land().props(i,0)).filter(|p|!p.rock).collect();
        assert!(roots.len()>1);
        for zone in biome::REGIONS {
            c.preview_zone=Some(zone);
            for &prop in &roots {
                let t=Tree::living(prop,&c).unwrap();
                assert_eq!(t.kind,Species::habitat(zone));
                assert_eq!(t.prop.id(),prop.id());
            }
        }
    }

    #[test]
    fn all_regions_build_finite_meshes_and_keep_the_same_resource_id() {
        let mut prop=land().props(-1,0).into_iter().find(|p|!p.rock).unwrap();
        let id=prop.id();
        for zone in biome::REGIONS {
            for t in [0.1,0.65,0.95] {
                prop.tint=t;
                let tree=Tree::grow(prop,Vec3::ZERO,Species::habitat(zone));
                let mut wood=Batch::default();
                tree.wood(&mut wood,None);
                let mesh=wood.mesh();
                assert!(mesh.count_vertices()>0);
                for attr in [Mesh::ATTRIBUTE_POSITION,Mesh::ATTRIBUTE_NORMAL] {
                    assert!(mesh.attribute(attr).unwrap().as_float3().unwrap().iter().flatten().all(|v|v.is_finite()));
                }
                let mut cards=Cards::default();
                tree.shade(&mut cards,true,false);
                assert!(cards.uv.iter().flatten().all(|v|(0.0..=1.).contains(v)));
                assert_eq!(tree.prop.id(),id);
            }
        }
    }

    #[test]
    fn distant_groves_keep_stems_within_a_small_vertex_budget(){
        let control=direct::Control::default();
        let cards=distant_grove((-1,0),&control);
        assert!(cards.uv.starts_with(&[foliage::twig_uv();12]));
        assert_eq!(cards.uv.len(),cards.batch.vertex_count());
        assert!(cards.uv.len()<canopy((-1,0),&control,false,false).uv.len());
    }

    #[test]
    fn age_and_leaf_detail_are_seeded(){
        let grow=|x|Tree::grow(terrain::Prop{x,z:84,size:1.,rock:false,tint:0.45},Vec3::ZERO,Oak);
        let heights:Vec<_>=(0..128).map(|x|grow(x).height).collect();
        assert!(heights.iter().any(|&h|h<2.7));
        assert!(heights.iter().any(|&h|h>10.));
        let tree=grow(5);
        let mut detail=Cards::default();
        let mut skin=Cards::default();
        tree.shade(&mut detail,true,false);
        tree.shade(&mut skin,false,false);
        assert!(detail.uv.len()>skin.uv.len());
        assert_eq!(detail.uv.len(),detail.batch.mesh().count_vertices());
        let mut repeated=Cards::default();
        grow(5).shade(&mut repeated,true,false);
        assert_eq!(detail.uv,repeated.uv);
    }

    #[test]
    fn broadleaf_crowns_have_open_edges_at_both_detail_levels(){
        for kind in [Oak,Maple,Birch,Banyan,Olive,Willow,Acacia,Sakura] {
            for near in [false,true] {
                let geometry=|x| {
                    let prop=terrain::Prop{x,z:5,size:1.,rock:false,tint:0.5};
                    let mut cards=Cards::default();
                    Tree::grow(prop,Vec3::ZERO,kind).shade(&mut cards,near,false);
                    assert!(cards.uv.contains(&foliage::twig_uv()));
                    assert!(cards.uv.contains(&foliage::uv(foliage::leaf_tile(kind),0.5,1.)));
                    let mesh=cards.batch.mesh();
                    assert_eq!(mesh.count_vertices(),cards.uv.len());
                    let vertices=mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                    let indices=mesh.indices().unwrap();
                    assert!(indices.len()>vertices.len());
                    indices.iter().map(|i|vertices[i]).collect::<Vec<_>>()
                };
                let positions=geometry(13);
                assert_eq!(positions,geometry(13));
                assert_ne!(positions,geometry(14));
                // Each terminal twig begins with a free edge at its base.
                let edge=&positions[..2];
                assert_ne!(edge[0],edge[1]);
                assert!(!positions[3..].chunks_exact(3).any(|tri|tri.contains(&edge[0]) && tri.contains(&edge[1])));
            }
        }
    }

    #[test]
    fn cypress_shell_has_no_open_edges_and_varies_by_anchor(){
        let geometry=|x|{
            let prop=terrain::Prop{x,z:5,size:1.,rock:false,tint:0.5};
            let tree=Tree::grow(prop,Vec3::ZERO,Cypress);
            let mut cards=Cards::default();
            tree.shell(&mut cards,true,false);
            let mesh=cards.batch.mesh();
            mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec()
        };
        let first=geometry(13);
        assert_eq!(first,geometry(13));
        assert_ne!(first,geometry(14));
        let mut edges=BTreeMap::new();
        for tri in first.chunks_exact(3){
            for j in 0..3 {
                let mut edge=[tri[j].map(f32::to_bits),tri[(j+1)%3].map(f32::to_bits)];
                assert_ne!(edge[0],edge[1]);
                edge.sort_unstable();
                *edges.entry(edge).or_insert(0)+=1;
            }
        }
        assert!(edges.values().all(|&count|count==2));
    }

    #[test]
    fn generated_leaves_have_air_gaps_and_opaque_centres() {
        let image=foliage::texture(42);
        let pixels=image.data.unwrap();
        let opaque=pixels.chunks_exact(4).filter(|p|p[3]>220).count();
        let holes=pixels.chunks_exact(4).filter(|p|p[3]==0).count();
        assert!(opaque>10000 && holes>30000);
    }

    #[test]
    fn lod_is_deterministic_and_harvest_removes_the_entire_spray() {
        let mut c=direct::Control::default();
        let key=(-1,0);
        let near=canopy(key,&c,true,false);
        let far=canopy(key,&c,false,false);
        assert!(near.uv.len()>far.uv.len());
        assert!(near.uv.len()>=far.uv.len()*2);
        assert_eq!(near.uv,canopy(key,&c,true,false).uv);
        assert_eq!(near.batch.mesh().count_vertices(),near.uv.len());
        for prop in land().props(key.0,key.1) {c.removed.insert(prop.id());}
        assert!(canopy(key,&c,true,false).uv.is_empty());
        assert!(canopy(key,&c,false,false).uv.is_empty());
    }

    #[test]
    fn climate_changes_density_without_changing_anchors() {
        let mut control=direct::Control::default();
        let key=(-1,0);
        let sites=control.sites.clone();
        let a=canopy(key,&control,true,false);
        let b=canopy(key,&control,true,false);
        assert_eq!(a.batch.mesh().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3(),
            b.batch.mesh().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3());
        control.water.desert=true;
        let dry=canopy(key,&control,true,false);
        assert_ne!(dry.uv,a.uv);
        assert_eq!(control.sites,sites);
    }

    #[test]
    fn stream_shares_material_and_retires_children() {
        let mut app=App::new();
        app.init_resource::<landscape::Chunks>().init_resource::<direct::Control>()
            .init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>().init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(CameraRig{target:Vec3::ZERO,distance:19.})
            .add_systems(Update,(landscape::stream,stream).chain());
        app.update();
        let parent=app.world().resource::<landscape::Chunks>().live[&(-1,0)];
        let canopy=|world:&World| world.get::<Children>(parent).unwrap().iter()
            .find(|&id|world.get::<Name>(id).is_some_and(|name|name.as_str()=="Canopy")).unwrap();
        let child=canopy(app.world());
        let material=app.world().get::<MeshMaterial3d<breeze::Foliage>>(child).unwrap().0.clone();
        app.world_mut().resource_mut::<CameraRig>().target.x=16.;
        app.update();
        let far=canopy(app.world());
        assert_ne!(child,far);
        assert!(app.world().get_entity(child).is_err());
        assert_eq!(app.world().get::<MeshMaterial3d<breeze::Foliage>>(far).unwrap().0,material);
        app.world_mut().resource_mut::<CameraRig>().target.x=32.;
        app.update();
        assert!(app.world().get_entity(far).is_err());
        // Six PBR maps plus one shared single-channel leaf depth mask.
        let images=app.world().resource::<Assets<Image>>();
        let mats=app.world().resource::<Assets<breeze::Foliage>>();
        let mask=mats.get(&material).unwrap().extension.mask.as_ref().unwrap();
        assert_eq!(images.get(mask).unwrap().texture_descriptor.format,
            bevy::render::render_resource::TextureFormat::R8Unorm);
        assert_eq!(images.len(),7);
    }
}
