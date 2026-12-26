//! Shared alpha-cutout atlas. A tree is derived from the original resource
//! anchor, never from a render entity, load order or the current water level.
use super::*;
use landscape::Batch;
use terrain::land;
use std::f32::consts::TAU;
use std::collections::BTreeMap;

use crate::foliage::{self,Species::{self,*}};
pub(crate) mod fall;
pub(crate) mod windfall;
pub use windfall::Windfall;
struct Tree {
    base: Vec3,
    prop: terrain::Prop,
    kind:Species,
    height:f32,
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
        let kind=Species::habitat(biome::at(zone,x,z),land().biome(x,z,land().height(x,z)),land().hash(prop.x,prop.z,80));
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
        Self{base,prop,kind,height:h*scale,spread:r*scale*(0.84+0.28*rand(83)),
            radius:width*scale*girth*(0.85+0.33*rand(84)),count:(n as f32*branches+rand(85)*4.).round().max(2.) as usize,
            leaves:Vec3::from_array(leaves)*Vec3::new(0.72+0.58*rand(86),0.83+0.29*prop.tint,1.),
            bark:Vec3::from_array(bark)*(0.57+0.33*rand(87)),
            bend:Vec3::new(angle.cos(),0.,angle.sin())*lean*scale*(0.45+rand(88))}
    }

    fn random(&self,salt:u64)->f32 {land().hash(self.prop.x,self.prop.z,salt)}

    fn spine(&self,t:f32)->Vec3 {
        self.base+Vec3::Y*self.height*t+self.bend*(t+0.21*(t*6.1).sin())
            +self.bend.cross(Vec3::Y)*0.18*(t*8.).sin()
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
        let start=self.spine(joint);
        let reach=if self.open_crown() {reach*(1.19+0.47*self.random(942+i as u64))} else {reach};
        let tip=start+dir*self.spread*reach*(0.74+0.35*jitter)+Vec3::Y*self.height*rise;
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
        let middle=a.lerp(tip,0.43)+(lateral*crook*0.76+Vec3::Y*(height*0.42-0.055))*size;
        let split=middle.lerp(tip,0.55)+(lateral*crook.signum()*0.38+Vec3::Y*0.21)*size;
        (middle,split)
    }

    fn wood(&self,out:&mut Batch,earth:Option<&terrain::Earth>) {
        let r=self.radius;
        if self.kind==Cactus {
            let top=self.spine(1.);
            limb(out,self.base-Vec3::Y*0.14,top,r,r*0.84,self.bark);
            puff(out,top,Vec3::splat(r*0.88),self.leaves,self.prop.tint);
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
        self.bole(out);
        self.roots(out,earth);
        for i in 0..self.count {
            let (a,b,dir)=self.fork(i);
            if matches!(self.kind,Pine|Spruce|Fern|Palm) {self.crown(out,i,b,dir);}
            if self.open_crown() {
                let (joint,split)=self.joints(i,a,b,dir);
                let scale=r*(0.47-0.27*i as f32/self.count as f32);
                let elbow=joint.lerp(b,0.53)+dir*self.prop.size*0.127;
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
    fn roots(&self,out:&mut Batch,earth:Option<&terrain::Earth>) {
        let count=if self.open_crown() {7} else {5};
        for i in 0..count {
            let seed=self.random(716+i);
            let angle=TAU*i as f32/count as f32+self.prop.tint+(seed-0.5)*0.46;
            let d=Vec3::new(angle.cos(),0.,angle.sin());
            let r=self.radius*(0.73+0.54*seed);
            let reach=(r*(3.7+1.89*self.random(730+i))).min(1.1);
            let mut last=self.spine(0.07+0.08*seed);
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
    fn bole(&self,out:&mut Batch) {
        let ring=|i:usize| {
            let t=i as f32/14.;
            let center=if i==0 {self.base-Vec3::Y*0.17} else {self.spine(t)};
            let flare=(1.-t*5.).max(0.);
            let radius=self.radius*(1.-0.91*t+0.76*flare*flare);
            std::array::from_fn::<_,20,_>(|j| {
                let a=TAU*j as f32/20.+self.prop.tint+0.63*t;
                let radial=Vec3::new(a.cos(),0.,a.sin());
                let groove=self.random(1750+j as u64);
                let grain=0.5+0.5*(a*5.-1.7*t).cos();
                let ridge=0.86+0.19*groove+grain*(0.11+0.29*flare);
                let n=(radial+radial.cross(Vec3::Y)*(groove-0.5)+Vec3::Y*flare*0.46).normalize();
                let bark=self.bark*(0.29+0.56*groove+0.19*grain)*(0.64+0.36*t);
                (center+radial*radius*ridge,n,bark)
            })
        };
        let mut prev=ring(0);
        for i in 1..=14 {
            let next=ring(i);
            let mark=if self.kind==Birch && self.random(399+i as u64)<0.25 {0.41} else {1.};
            for j in 0..20 {
                for (upper,s) in [(false,j),(true,j),(false,j+1),(false,j+1),(true,j),(true,j+1)] {
                    let (p,n,c)=if upper {next[s%20]} else {prev[s%20]};
                    let v=if upper {i} else {i-1};
                    out.bark(p,n,c*mark*1.34,s as f32/20.,v as f32/14.);
                }
            }
            prev=next;
        }
    }

    fn shade(&self,out:&mut Cards,near:bool,desert:bool) {
        if self.open_crown() {self.spray_crown(out,near);return;}
        if matches!(self.kind,Cypress|Heather) {self.shell(out,near,near);return;}
        if matches!(self.kind,Snag|Cactus) {return;}
        for i in 0..self.count {
            let (a,b,dir)=self.fork(i);
            let t=i as f32/self.count as f32;
            let side=dir.cross(Vec3::Y);
            let seed=self.random(621+i as u64);
            let size=self.prop.size*(0.87+0.34*seed)*if desert {0.76} else {1.};
            let pigment=if desert {self.leaves.lerp(Vec3::new(0.62,0.53,0.17),0.53)} else {self.leaves};
            let color=pigment*(0.67+0.54*t+0.16*seed);
            let tile=self.kind.spray()*4+(seed*4.) as usize;
            if matches!(self.kind,Pine|Spruce) {
                let r=self.prop.size*(0.81+self.random(980+i as u64)*0.34);
                let (center,width,height)=self.mass(t,b,r);

                let count=if near {21} else {7};
                for j in 0..count {
                    // Keep the original taiga whorls. Each spray starts inside and
                    // sweeps outward, including at the silhouette.
                    let angle=seed*TAU+j as f32*2.39996;
                    let radial=Vec3::new(angle.cos(),0.,angle.sin());
                    let tangent=radial.cross(Vec3::Y);
                    let h=0.13_f32;
                    let offset=radial*(1.-h*h).sqrt()*width+Vec3::Y*h*height;
                    let jitter=self.random(1200+i as u64*17+j as u64);
                    let (start,axis,half)={
                        (center+offset*0.27+Vec3::Y*height*0.54,
                         radial*width*(0.85+0.54*jitter)-Vec3::Y*height*(0.65+0.37*jitter),
                         tangent*width*0.51)
                    };
                    let shade=(0.48+0.25*h+0.31*jitter)*(0.83+0.25*t);
                    out.card(tile^(j%4),start,axis,half,pigment*shade);
                }
                continue;
            }
            let (root,axis,width)=match self.kind {
                Palm=>(a,(b-a)*1.31,0.49),
                Fern=>(a,(b-a)*1.65+dir*0.42-Vec3::Y*0.43,0.47),
                _=>unreachable!(),
            };
            let w=width*size*0.78;
            out.card(tile,root,axis,side*w*if near {1.} else {1.28},color);
            if near {
                let up=axis*0.83+side*0.44*size;
                out.card(tile^1,a.lerp(b,0.52),up,(side-dir*0.62+Vec3::Y*0.27)*w*0.86,color*1.1);
                if !desert {
                    out.card(tile^2,root,axis*0.87-side*0.44*size,(side+dir*0.41-Vec3::Y*0.43)*w*0.81,color*0.94);
                }
            }
        }
    }
}
fn limb(out:&mut Batch,a:Vec3,b:Vec3,r:f32,s:f32,color:Vec3) {
    let axis=(b-a).normalize();
    let u=axis.any_orthonormal_vector();
    let v=axis.cross(u);
    let sides=if r>0.075 {14} else {6};
    let ring=|i:usize| {
        let angle=TAU*(i%sides) as f32/sides as f32;
        u*angle.cos()+v*angle.sin()
    };
    for i in 0..sides {
        for (j,upper) in [(i,false),(i+1,false),(i,true),(i,true),(i+1,false),(i+1,true)] {
            let n=ring(j);
            let ridge=1.+0.047*((j%sides) as f32*3.7).sin();
            let p=if upper {b+n*s*ridge} else {a+n*r*ridge};
            let stripe=0.77+0.09*((j%sides)*3%5) as f32;
            out.vertex(p,n,color*stripe*if upper {1.08} else {0.90});
        }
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
    uv:Vec<[f32;2]>,
}

impl Cards {
    fn card(&mut self,tile:usize,root:Vec3,up:Vec3,half:Vec3,color:Vec3) {
        let n=up.cross(half).normalize();
        let n=if n.y<0. {-n} else {n};
        for (u,v) in [(0.,0.),(0.,1.),(1.,0.),(1.,0.),(0.,1.),(1.,1.)] {
            let p=root+up*v+half*(2.*u-1.);
            self.batch.vertex(p,(n+Vec3::Y*0.85).normalize(),color*(0.62+0.61*v));
            self.uv.push(foliage::uv(tile,u,v));
        }
    }
}

fn extra_trees(c:&direct::Control,key:(i32,i32))->Vec<Tree> {
    if c.rushing() {return Vec::new();}
    let g=c.tile_origin(key);
    let mut plants=if c.is_home_tile(key){Vec::new()} else {c.woodland(g,false)};
    plants.extend(c.water.ecology.colonists(g));
    plants.into_iter().filter_map(|prop|{
        let id=prop.id();
        if c.removed.contains(&id) && !c.water.ecology.sprouted(id) {return None;}
        let at=c.local(id.position());
        let y=c.floor(at.x,at.y,false);
        if y<terrain::WATER {return None;}
        let region=if c.is_home_tile(key) {c.water.ecology.zone(c.zone(),at.x,at.y)}
            else {c.zone().unwrap_or_else(||c.surface(IVec2::new(prop.x.div_euclid(10),prop.z.div_euclid(10))).site.zone())};
        let kind=Species::habitat(region,terrain::Biome::Grove,land().hash(prop.x,prop.z,80));
        Some(Tree::grow(c.water.ecology.tree(prop),Vec3::new(at.x,y,at.y),kind))
    }).collect()
}
pub(super) fn extra_wood(out:&mut Batch,c:&direct::Control,key:(i32,i32)){
    for tree in extra_trees(c,key){
        let start=out.vertex_count();
        tree.wood(out,None);
        out.wind(start,tree.base,tree.height);
    }
}
fn canopy(key:(i32,i32),control:&direct::Control,near:bool)->Cards {
    let mut out=Cards::default();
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

#[derive(Default)]
pub struct Cache {
    material:Option<Handle<breeze::Foliage>>,
    // Key by parent entity: retirement also removes its foliage child.
    live:BTreeMap<Entity,(bool,bool,bool,Option<Entity>)>,
}

pub(crate) struct FelledTreeMeshes {
    pub trunk: Mesh,
    pub crown: Option<Mesh>,
    pub stump: Mesh,
    pub height: f32,
    pub radius: f32,
    pub bark_color: Vec3,
}

/// Computes the terrain-conforming resting tilt angle (radians) for a tree
/// rooted at `root` falling along horizontal unit direction `dir`.
pub(crate) fn fall_rest_angle(
    root: Vec3,
    dir: Vec2,
    height: f32,
    radius: f32,
    earth: &terrain::Earth,
) -> f32 {
    let dir3 = Vec3::new(dir.x, 0., dir.y).normalize_or(Vec3::X);
    let mut angle = 1.62f32;
    for step in 1..=8 {
        let reach = height * step as f32 / 8.;
        let p = root + dir3 * reach;
        let support = earth.height(p.x, p.z) - root.y + radius * 0.7;
        angle = angle.min(reach.atan2(support));
    }
    angle.clamp(1.15, 2.05)
}

/// Builds a local-space cut tree stump (bark sides + pale heartwood top cap).
fn cut_stump_mesh(radius: f32, bark: Vec3) -> Mesh {
    let mut b = Batch::default();
    let h = 0.40_f32;
    let r_base = radius * 1.24;
    let r_top = radius * 0.96;
    let heart = Vec3::new(0.76, 0.62, 0.40);
    let heart_ring = Vec3::new(0.62, 0.47, 0.28);
    let segs = 14usize;
    for i in 0..segs {
        let a0 = TAU * i as f32 / segs as f32;
        let a1 = TAU * (i + 1) as f32 / segs as f32;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let groove0 = 0.92 + 0.14 * ((i as f32 * 2.1).sin().abs());
        let groove1 = 0.92 + 0.14 * (((i + 1) as f32 * 2.1).sin().abs());
        let p00 = Vec3::new(c0 * r_base * groove0, -0.08, s0 * r_base * groove0);
        let p10 = Vec3::new(c1 * r_base * groove1, -0.08, s1 * r_base * groove1);
        let p01 = Vec3::new(c0 * r_top, h, s0 * r_top);
        let p11 = Vec3::new(c1 * r_top, h, s1 * r_top);
        let n0 = Vec3::new(c0, 0.12, s0).normalize();
        let n1 = Vec3::new(c1, 0.12, s1).normalize();
        let bc = bark * (0.78 + 0.26 * ((i % 3) as f32 * 0.5));
        b.vertex(p00, n0, bc * 0.72);
        b.vertex(p01, n0, bc);
        b.vertex(p10, n1, bc * 0.72);
        b.vertex(p10, n1, bc * 0.72);
        b.vertex(p01, n0, bc);
        b.vertex(p11, n1, bc);
        // Pale exposed heartwood top cap with subtle outer ring tint.
        let top_c = Vec3::new(0., h + 0.008, 0.);
        let mid0 = Vec3::new(c0 * r_top * 0.58, h + 0.005, s0 * r_top * 0.58);
        let mid1 = Vec3::new(c1 * r_top * 0.58, h + 0.005, s1 * r_top * 0.58);
        b.vertex(top_c, Vec3::Y, heart);
        b.vertex(mid1, Vec3::Y, heart_ring);
        b.vertex(mid0, Vec3::Y, heart_ring);
        b.vertex(mid0, Vec3::Y, heart_ring);
        b.vertex(mid1, Vec3::Y, heart_ring);
        b.vertex(p11, Vec3::Y, heart_ring * 0.85);
        b.vertex(mid0, Vec3::Y, heart_ring);
        b.vertex(p11, Vec3::Y, heart_ring * 0.85);
        b.vertex(p01, Vec3::Y, heart_ring * 0.85);
    }
    b.mesh()
}

/// Builds exact species-accurate local-origin meshes for a felled tree:
/// `trunk` (root at `(0,0,0)`), optional leaf `crown`, and remaining `stump`.
pub(crate) fn felled_tree_parts(
    prop: terrain::Prop,
    zone: Option<biome::Zone>,
    desert: bool,
) -> FelledTreeMeshes {
    let (x, z) = (scene_units(prop.x), scene_units(prop.z));
    let kind = Species::habitat(
        biome::at(zone, x, z),
        land().biome(x, z, land().height(x, z)),
        land().hash(prop.x, prop.z, 80),
    );
    let tree = Tree::grow(prop, Vec3::ZERO, kind);
    let mut trunk = Batch::default();
    tree.wood(&mut trunk, None);
    let mut crown = Cards::default();
    tree.shade(&mut crown, false, desert);
    let crown_mesh = if crown.uv.is_empty() {
        None
    } else {
        Some(
            crown
                .batch
                .mesh()
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, crown.uv),
        )
    };
    let stump = cut_stump_mesh(tree.radius, tree.bark);
    FelledTreeMeshes {
        trunk: trunk.mesh(),
        crown: crown_mesh,
        stump,
        height: tree.height,
        radius: tree.radius,
        bark_color: tree.bark,
    }
}

pub(crate) fn leaf_material(images:&mut Assets<Image>)->StandardMaterial {
    StandardMaterial {
        base_color_texture:Some(images.add(foliage::texture(crate::profile::SEED))),alpha_mode:AlphaMode::Mask(0.38),
        cull_mode:None,double_sided:false,perceptual_roughness:0.87,
        emissive:LinearRgba::rgb(0.002,0.004,0.001),..default()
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
    let mesh=leaves.batch.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,leaves.uv);
    commands.spawn((Mesh3d(meshes.add(mesh)),MeshMaterial3d(materials.add(leaf_material(&mut images))),Transform::default()));
    commands.spawn((DirectionalLight{illuminance:15500.,shadows_enabled:true,..default()},
        Transform::from_xyz(5.,9.,4.).looking_at(Vec3::ZERO,Vec3::Y)));
    commands.spawn((Camera3d::default(),Projection::Orthographic(OrthographicProjection{
        scaling_mode:ScalingMode::FixedVertical{viewport_height:9.1},..OrthographicProjection::default_3d()}),
        Transform::from_xyz(0.,7.4,23.).looking_at(Vec3::Y*2.65,Vec3::Y)));
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn stream(
    chunks: Res<landscape::Chunks>,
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
    let desert = control.water.desert;
    let (near_r, canopy_r, shrub_r) = settings.as_deref().map_or((1, i32::MAX, i32::MAX), |s| {
        (
            s.lod_quality.near_canopy_radius(),
            s.lod_quality.canopy_radius(),
            s.lod_quality.shrub_radius(),
        )
    });
    let material = cache
        .material
        .get_or_insert_with(|| {
            materials.add(breeze::Foliage {
                base: leaf_material(&mut images),
                extension: default(),
            })
        })
        .clone();
    let live: std::collections::HashSet<Entity> = chunks.live.values().copied().collect();
    cache.live.retain(|id, _| live.contains(id));
    let mut pending = Vec::new();
    for (&key, &parent) in &chunks.live {
        if control.is_home_tile(key) && !cache.live.contains_key(&parent) && let Some(wood)=&chunks.material {
            windfall::spawn(terrain::tile(key),parent,&control,&mut commands,&mut meshes,wood,&material);
        }
        let dist = (key.0 - x).abs().max((key.1 - z).abs());
        if dist > canopy_r {
            if let Some((_, _, _, child)) = cache.live.remove(&parent)
                && let Some(id) = child
            {
                commands.entity(id).despawn();
            }
            continue;
        }
        let near = dist <= near_r;
        let with_shrubs = dist <= shrub_r;
        if let Some(&(last, dry, last_shrubs, child)) = cache.live.get(&parent) {
            if (near, desert, with_shrubs) == (last, dry, last_shrubs) {
                continue;
            }
            if let Some(id) = child {
                commands.entity(id).despawn();
            }
        }
        pending.push((key, parent, near, with_shrubs));
    }
    if settings.is_some() {
        pending.sort_by_key(|&(key, _, _, _)| (key.0 - x).pow(2) + (key.1 - z).pow(2));
        pending.truncate(6);
    }
    let control = &*control;
    let built = landscape::parallel(&pending, |&(key, _, near, with_shrubs)| {
        let mut cards = canopy(key, control, near);
        if control.is_home_tile(key) && with_shrubs {shrubs(&mut cards, key, control, near);}
        if cards.uv.is_empty() {
            return None;
        }
        let mesh = cards
            .batch
            .mesh()
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, cards.uv);
        let fall = (near && control.is_home_tile(key))
            .then(|| fall::Fall::new(key, control))
            .flatten()
            .map(|mut fall| {
                let leaves = fall.mesh(control, 0.);
                (fall, leaves)
            });
        Some((mesh, fall))
    });
    for ((_, parent, near, with_shrubs), built) in pending.into_iter().zip(built) {
        let child = built.map(|(mesh, fall)| {
            let mut ec = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                ChildOf(parent),
                Name::new("Canopy"),
            ));
            if !near {
                ec.insert(bevy::pbr::NotShadowCaster);
            }
            let canopy = ec.id();
            if let Some((fall, leaves)) = fall {
                commands.spawn((
                    fall,
                    Mesh3d(meshes.add(leaves)),
                    MeshMaterial3d(material.clone()),
                    bevy::render::view::NoFrustumCulling,
                    ChildOf(canopy),
                    Transform::default(),
                    Name::new("Leaf fall"),
                ));
            }
            canopy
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
        for i in -2_i32..=2 {
            for j in -2_i32..=2 {
                let cards=canopy((i,j),&control,full || i.abs().max(j.abs())<=1);
                if !cards.uv.is_empty() {
                    occupied+=1;
                    let mesh=cards.batch.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,cards.uv);
                    vertices+=std::hint::black_box(mesh).count_vertices();
                }
            }
        }
        (vertices,occupied)
    };
    let mut times=[0_u128;9];
    for full in [true,false] {
        let (vertices,occupied)=sample(full);
        for elapsed in &mut times {
            let start=Instant::now();
            assert_eq!(sample(full),(vertices,occupied));
            *elapsed=start.elapsed().as_micros();
        }
        times.sort_unstable();
        println!("foliage full={full} occupied={occupied} triangles={} median_build_us={}",vertices/3,times[4]);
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
                    let width=0.23*r*(1.-0.61*f);
                    let col=self.leaves*(0.62+0.38*f+0.29*jitter);
                    for s in [-1.,1.]{
                        for p in [last,end,last.lerp(end,0.55)+(side*s-Vec3::Y*0.47)*width]{
                            out.vertex(p,(Vec3::Y+side*s*0.43).normalize(),col);
                        }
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
            Cypress=>(0.89,0.61,0.51),
            Heather=>(1.09,0.78,0.56),
            _=>unreachable!(),
        };
        let width=w*self.spread;
        let axes=Vec3::new(width,self.height*h,width*(0.77+0.42*self.random(1800)));
        let center=self.spine(cy);
        let phase=self.random(1801)*TAU;
        let lobes=4.+(self.random(1802)*4.).floor();
        let skew=Vec3::new(self.random(1803)-0.5,0.,self.random(1804)-0.5);
        let (cols,rows)=if near {(52,26)}else{(26,13)};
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
            let density=(0.31*width).clamp(0.21,0.68);
            for j in 2..rows-1 {
                for i in 0..cols {
                    let salt=2300+(j*cols+i) as u64*4;
                    let (p,c,d)=at(i,j);
                    if self.random(salt)>density*(1.-d.y*d.y).sqrt() {continue;}
                    let n=normals[j*cols+i];
                    let a=TAU*self.random(salt+1);
                    let size=(0.092+0.109*self.random(salt+2))*self.prop.size.sqrt();
                    let growth=(n+Vec3::new(a.cos(),0.48,a.sin())*0.68).normalize_or_zero();
                    let side=growth.cross(n).try_normalize().unwrap_or(Vec3::X);
                    let tint=c*(0.66+0.48*self.random(salt+3));
                    out.shoot(p,growth*size,side*size,tint,n,self.kind);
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
        let uv=foliage::twig_uv();
        for p in [base-side*0.032,base+side*0.032,base+axis*0.91] {
            self.batch.vertex(p,n,color*0.52);
            self.uv.push(uv);
        }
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
            let size=side.length();
            let wing=across*size*width;
            let tip=root+blade*(1.05+0.11*sign)+across*(sign*0.048*size)-n*(0.08*size*t);
            let mid=root.lerp(tip,0.5)-n*size*if bloom {0.054} else {0.096};
            let col=if bloom {color.lerp(Vec3::new(1.,0.75,0.81),0.47)} else {color*1.13};
            for s in [-1.,1.]{
                let edge=(n+across*s*0.56).normalize_or_zero();
                let turn=(n+blade.normalize_or_zero()*0.32).normalize_or_zero();
                for (p,facing,value,u,v) in [(root,n,0.61,0.5,0.),(mid+wing*s,edge,1.,0.5+s*0.5,0.5),(tip,turn,1.26,0.5,1.)]{
                    self.batch.vertex(p,facing,col*value);
                    self.uv.push(foliage::uv(tile,u,v));
                }
            }
        }
    }
}

fn shrubs(out:&mut Cards,key:(i32,i32),control:&direct::Control,near:bool) {
    use biome::Zone::*;
    for i in 0..64 {
        let x=key.0*terrain::SIDE+2*(i%8);
        let z=key.1*terrain::SIDE+2*(i/8);
        let rand=|s|land().hash(x,z,s);
        let (u,v)=(x as f32+rand(4121)*1.8,z as f32+rand(4122)*1.8);
        let zone=control.water.ecology.zone(control.zone(),u,v);
        let (soil,density,_,flower)=zone.flora();
        let patch=land().noise(u,v,6.3,4111);
        if zone.bare() || rand(4123)>0.48*density*patch || land().path(u,v)<1.85 || u.hypot(v)<5.8 {continue;}
        let (a,b)=(u.floor() as i32,v.floor() as i32);
        let y=control.earth.height(u,v);
        if control.paving.0.contains(&(a,b)) || control.earth.steps(a,b)!=0
            || control.water.blocked(a,b) || y<terrain::WATER+0.17
            || (control.earth.vertex(a,b)-control.earth.vertex(a+1,b+1)).abs()>0.59 {continue;}
        let start=out.uv.len();
        let base=Vec3::new(u,y-0.047,v);
        let size=(0.41+0.61*rand(4124))*match zone {Tundra|Alpine=>0.56,Rainforest|Tropical=>1.35,_=>1.};
        let green=soil.lerp(Vec3::new(0.085,0.325,0.047),0.61);
        for k in 0..if near {29} else {12} {
            let angle=k as f32*2.4+rand(4125)*TAU;
            let d=Vec3::new(angle.sin(),0.,angle.cos());
            let height=rand(4200+k);
            let axis=(d*(0.66-0.49*height)+Vec3::Y*(0.46+0.54*height))*size;
            let side=d.cross(Vec3::Y)*size;
            let n=(Vec3::Y+d*0.74).normalize();
            for j in 0..if near {4} else {2} {
                let t=j as f32*if near {0.24} else {0.43};
                let tint=if j==3 && rand(4400+k)>0.84 {flower} else {green*(0.49+0.62*t+0.28*height)};
                out.shoot(base+axis*t,axis*0.35,side*0.24,tint,n,Heather);
            }
        }
        out.batch.wind(start,base,size*1.3);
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
            let elbow=joint.lerp(tip,0.53)+dir*size*0.127;
            let t=i as f32/self.count as f32;
            let salt=12000+i as u64*1000;
            let rand=|s|self.random(salt+s);
            let color=self.leaves*Vec3::new(0.55+0.51*rand(0),0.71+0.29*rand(1),1.07)
                *(0.39+0.68*t);
            let spread=size*(0.66+0.41*rand(2));
            let shoots=if near {7} else {4};
            for j in 0..shoots {
                let key=10+j*100;
                let angle=2.39996*j as f32+rand(3)*TAU;
                let d=Vec3::new(angle.cos(),0.,angle.sin());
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
                let pairs=if near {8} else {4};
                for k in 0..pairs {
                    let s=key+6+k*6;
                    let f=0.28+0.7*(k as f32+rand(s))/pairs as f32;
                    let start=origin+branch*f;
                    let az=angle+2.4*k as f32+rand(s+1);
                    let radial=Vec3::new(az.cos(),0.,az.sin());
                    let side=radial.cross(Vec3::Y);
                    let up=if self.kind==Willow {-1.6} else {0.12+0.87*rand(s+2)};
                    let axis=(radial*0.94+d*0.62+Vec3::Y*up).normalize_or_zero();
                    let len=(0.169+0.119*rand(s+3))*leaf*size*if near {1.}else{1.76};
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
    fn all_regions_build_finite_meshes_and_keep_the_same_resource_id() {
        let mut prop=land().props(-1,0).into_iter().find(|p|!p.rock).unwrap();
        let id=prop.id();
        for zone in biome::REGIONS {
            for t in [0.1,0.65,0.95] {
                prop.tint=t;
                let tree=Tree::grow(prop,Vec3::ZERO,Species::habitat(zone,terrain::Biome::Grass,t));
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
    fn age_and_leaf_detail_are_seeded(){
        let grow=|x|Tree::grow(terrain::Prop{x,z:84,size:1.,rock:false,tint:0.45},Vec3::ZERO,Oak);
        let heights:Vec<_>=(0..128).map(|x|grow(x).height).collect();
        assert!(heights.iter().any(|&h|h<2.7));
        assert!(heights.iter().any(|&h|h>4.1));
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
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec()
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
        let near=canopy(key,&c,true);
        let far=canopy(key,&c,false);
        assert!(near.uv.len()>far.uv.len());
        assert!(near.uv.len()>=far.uv.len()*2);
        assert_eq!(near.uv,canopy(key,&c,true).uv);
        assert_eq!(near.batch.mesh().count_vertices(),near.uv.len());
        for prop in land().props(key.0,key.1) {c.removed.insert(prop.id());}
        assert!(canopy(key,&c,true).uv.is_empty());
        assert!(canopy(key,&c,false).uv.is_empty());
    }

    #[test]
    fn climate_changes_density_without_changing_anchors() {
        let mut control=direct::Control::default();
        let key=(-1,0);
        let sites=control.sites.clone();
        let a=canopy(key,&control,true);
        let b=canopy(key,&control,true);
        assert_eq!(a.batch.mesh().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3(),
            b.batch.mesh().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3());
        control.water.desert=true;
        let dry=canopy(key,&control,true);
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
        let child=app.world().get::<Children>(parent).unwrap()[0];
        let material=app.world().get::<MeshMaterial3d<breeze::Foliage>>(child).unwrap().0.clone();
        app.world_mut().resource_mut::<CameraRig>().target.x=16.;
        app.update();
        let far=app.world().get::<Children>(parent).unwrap()[0];
        assert_ne!(child,far);
        assert!(app.world().get_entity(child).is_err());
        assert_eq!(app.world().get::<MeshMaterial3d<breeze::Foliage>>(far).unwrap().0,material);
        app.world_mut().resource_mut::<CameraRig>().target.x=32.;
        app.update();
        assert!(app.world().get_entity(far).is_err());
        // One leaf atlas plus shared terrain albedo, normal and packed AO/roughness.
        assert_eq!(app.world().resource::<Assets<Image>>().len(),4);
    }
}
