//! Build one batched landscape mesh per chunk. Gameplay samples terrain
//! independently so a missing or retired render entity cannot change a route.
use super::*;
use ground_art::Finish;
use biome::Zone;
use terrain::{land,SIDE,WATER,Biome,smooth};
use bevy::render::{primitives::Aabb, render_resource::PrimitiveTopology};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
mod crops;
pub(crate) mod woods;
mod detail;
mod galleries;
mod upland;
pub(crate) use galleries::{formation,opening};
mod sward;
mod vista;
mod streaming;
pub(crate) use streaming::snapshot;
pub(crate) use sward::GrassInstance;
use detail::{rock,tuft,flower_head,Grass};

#[derive(Default)]
pub(super) struct Batch {
    stones:Vec<water_view::Stone>,
    indices:Vec<u32>,
    indexed_until:usize,
    /// Plants for a distance at which their blades are narrower than a pixel:
    /// every one of them is there, in the simplest shape that covers as much.
    thin:bool,
    has_bark:bool,
    uv:Vec<[f32;2]>,
    positions:Vec<[f32;3]>,
    normals:Vec<[f32;3]>,
    colors:Vec<[f32;4]>,
}

impl Batch {
    pub(super) fn vertex_count(&self)->usize { self.positions.len() }
    pub(super) fn mineral_vertex(&mut self,p:Vec3,n:Vec3,color:Vec3,kind:f32,tip:f32) {
        self.uv.resize(self.positions.len(),[0.,0.]);
        self.vertex(p,n,color);
        self.uv.push([kind,tip]);
    }
    // Interleave indexed patches with the existing triangle soup. Flush
    // only the unindexed gap, preserving all earlier offsets and draw order.
    pub(super) fn begin_patch(&mut self)->u32 {
        let start=self.positions.len();
        self.indices.extend(self.indexed_until as u32..start as u32);
        self.indexed_until=start;
        start as u32
    }
    pub(super) fn finish_leaf(&mut self, a:u32) {
        // Root and tip are shared by the two folded halves.
        self.indices.extend([a,a+1,a+2,a,a+2,a+3]);
        self.end_patch();
    }
    pub(super) fn bark_strip(&mut self,start:u32,sides:u32) {
        for i in 0..sides {
            let a=start+i;
            let b=a+sides+1;
            self.indices.extend([a,b,a+1,a+1,b,b+1]);
        }
        self.end_patch();
    }
    pub(super) fn finish_spray(&mut self,a:u32) {
        self.indices.extend([a,a+2,a+3,a,a+3,a+1,a+2,a+4,a+5,a+2,a+5,a+3]);
        self.end_patch();
    }
    /// Move everything.
    pub(super) fn shift(&mut self,by:Vec3) {
        for p in &mut self.positions {*p=(Vec3::from(*p)+by).to_array();}
    }
    /// How far up the tree each place is, for the wind and for the fall.
    pub(super) fn lever(&mut self,root:Vec3,height:f32) {
        for (p,c) in self.positions.iter().zip(&mut self.colors) {
            c[3]=1.-0.47*((p[1]-root.y)/height).clamp(0.,1.);
        }
    }
    /// Split into groups by where each triangle is. Also tells which vertex
    /// every new one was.
    pub(super) fn sorted(&self,groups:usize,which:impl Fn(Vec3)->usize)->Vec<(Batch,Vec<u32>)> {
        let count=self.positions.len();
        let mut parts:Vec<_>=(0..groups).map(|_|(Batch {has_bark:self.has_bark,..default()},Vec::new(),vec![u32::MAX;count])).collect();
        let tail:Vec<u32>=(self.indexed_until as u32..count as u32).collect();
        for tri in self.indices.chunks_exact(3).chain(tail.chunks_exact(3)) {
            let center=tri.iter().map(|&i|Vec3::from(self.positions[i as usize])).sum::<Vec3>()/3.;
            let (out,from,seen)=&mut parts[which(center).min(groups-1)];
            for &i in tri {
                let at=i as usize;
                if seen[at]==u32::MAX {
                    seen[at]=out.positions.len() as u32;
                    from.push(i);
                    out.positions.push(self.positions[at]);
                    out.normals.push(self.normals[at]);
                    out.colors.push(self.colors[at]);
                    if !self.uv.is_empty() {out.uv.push(self.uv.get(at).copied().unwrap_or(ground_art::NEUTRAL));}
                }
                out.indices.push(seen[at]);
            }
        }
        parts.into_iter().map(|(mut out,from,_)|{out.end_patch();(out,from)}).collect()
    }
    fn end_patch(&mut self) {
        self.indexed_until=self.positions.len();
    }
    pub(super) fn vertex(&mut self,p:Vec3,n:Vec3,c:Vec3) {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.colors.push(c.extend(1.).to_array());
    }
    // Concatenate geometry built elsewhere, e.g. on another thread. Draw order
    // is preserved: other's triangles follow ours, indexed or not.
    pub(super) fn append(&mut self, mut other: Batch) {
        debug_assert!(
            other.uv.is_empty() && other.stones.is_empty() && !other.has_bark && self.uv.is_empty()
        );
        if !self.indices.is_empty() || !other.indices.is_empty() {
            self.begin_patch();
            other.begin_patch();
            let offset = self.positions.len() as u32;
            self.indices
                .extend(other.indices.iter().map(|i| i + offset));
        }
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.colors.extend(other.colors);
        if !self.indices.is_empty() {
            self.end_patch();
        }
    }

    /// Complete a row-major grid using the same diagonal as the ground.
    pub(super) fn finish_grid(&mut self, start: u32, side: u32) {
        let stride = side + 1;
        debug_assert_eq!(self.positions.len() as u32, start + stride * stride);
        for z in 0..side {
            for x in 0..side {
                let a = start + z * stride + x;
                let b = a + stride;
                self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        self.end_patch();
    }

    // Share bit-identical vertices across cells. Already indexed patches
    // need one hash per vertex, not one per incident triangle corner.
    pub(super) fn weld(&mut self) {
        debug_assert!(self.uv.is_empty() && !self.has_bark);
        let count = self.positions.len();
        let indexed = !self.indices.is_empty();
        if indexed {
            self.begin_patch();
        }
        let capacity = if indexed { count } else { count / 3 };
        let mut seen =
            bevy::platform::collections::HashMap::<[u32; 10], u32>::with_capacity(capacity);
        let mut indices = Vec::with_capacity(count);
        let mut unique = 0;
        for k in 0..count {
            let (p, n, c) = (self.positions[k], self.normals[k], self.colors[k]);
            let key =
                [p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], c[3]].map(f32::to_bits);
            let index = *seen.entry(key).or_insert_with(|| {
                // Compaction only writes at or behind the current read.
                self.positions[unique] = p;
                self.normals[unique] = n;
                self.colors[unique] = c;
                unique += 1;
                (unique - 1) as u32
            });
            indices.push(index);
        }
        self.positions.truncate(unique);
        self.normals.truncate(unique);
        self.colors.truncate(unique);
        if indexed {
            for i in &mut self.indices {
                *i = indices[*i as usize];
            }
        } else {
            self.indices = indices;
        }
        self.indexed_until = unique;
    }
    pub(super) fn wind(&mut self, start: usize, root: Vec3, height: f32) {
        // Bake the lee gust response into the existing flex attribute once
        // per plant. The main, shadow and reflection passes share this mesh.
        let lever=0.47*biome::wind_gain(root.xz());
        for (p, c) in self.positions[start..]
            .iter()
            .zip(&mut self.colors[start..])
        {
            let reach=((p[1]-root.y)/height).clamp(0.,1.);
            // Bake the low-frequency self shade into the mesh just once.
            let exposure=0.81+0.19*smooth(reach*1.65);
            for channel in &mut c[..3] {*channel*=exposure;}
            c[3] = 1. - lever * reach;
        }
    }
    fn tri(&mut self,a:Vec3,b:Vec3,c:Vec3,color:Vec3) {
        let n=(b-a).cross(c-a).normalize_or_zero();
        for p in [a,b,c] {self.vertex(p,n,color);}
    }
    pub(super) fn project_uv(&mut self,project:impl Fn(Vec3)->[f32;2]) {
        self.uv=self.positions.iter().map(|&p|project(Vec3::from(p))).collect();
    }
    fn project_neutral(&mut self) {
        self.uv.resize(self.positions.len(),ground_art::NEUTRAL);
    }
    pub(super) fn bark(&mut self,p:Vec3,n:Vec3,color:Vec3,u:f32,v:f32) {
        self.has_bark=true;
        self.uv.resize(self.positions.len(),ground_art::NEUTRAL);
        self.vertex(p,n,color);
        self.uv.push(ground_art::uv(Finish::Bark,0,0,Vec3::new(u*4.,0.,v*4.)));
    }
    pub(super) fn mesh(mut self)->Mesh {
        if !self.indices.is_empty() {self.begin_patch();}
        let mut mesh=Mesh::new(PrimitiveTopology::TriangleList,default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION,self.positions)

            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR,self.colors);
        if !self.uv.is_empty() {
            let mut uv=self.uv;
            uv.resize(self.normals.len(),ground_art::NEUTRAL);
            let tangents:Vec<_>=self.normals.iter().zip(&uv).map(|(&n,st)|{
                let n=Vec3::from(n);
                if self.has_bark && st[0]<0.5 && (0.5..0.75).contains(&st[1]) && n.y.abs()<0.99 {
                    return n.cross(Vec3::Y).normalize().extend(-1.).to_array();
                }
                let t=if n.y.abs()>0.001 {Vec3::new(n.y,-n.x,0.).normalize()} else {Vec3::Y};
                t.extend(-1.).to_array()
            }).collect();
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT,tangents);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0,uv);
        }
        if !self.indices.is_empty() {
            use bevy::render::mesh::Indices;
            if self.normals.len()<=65536 {
                mesh.insert_indices(Indices::U16(self.indices.into_iter().map(|i|i as u16).collect()));
            } else {
                mesh.insert_indices(Indices::U32(self.indices));
            }
        }
        mesh.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL,self.normals)
    }

    fn crown(&mut self,base:Vec3,r:f32,h:f32,c:Vec3,twist:f32) {
        let point=|i:usize| {
            let a=TAU*(i%8) as f32/8.+twist;
            base+Vec3::new(a.cos()*r,0.14*h*(a*3.).cos(),a.sin()*r)
        };
        for i in 0..8 {
            let a=point(i);
            let b=point(i+1);
            self.tri(a,base+Vec3::new(0.07*r,h,0.),b,c*(0.86+0.046*(i%4) as f32));
            self.tri(a,b,base-Vec3::Y*h*0.29,c*0.52);
        }
    }

    /// A block of stone with its splinters. All of it goes with the blow of
    /// a pick, or into the hand.
    fn boulder(&mut self,prop:terrain::Prop,p:Vec3,region:Zone,height:&dyn Fn(f32,f32)->f32) {
        let (s,t)=(prop.size,prop.tint);
        let stone=match region {
            Zone::Polar=>Vec3::new(0.51,0.73,0.89),
            Zone::Badlands=>Vec3::new(0.59,0.21,0.088),
            Zone::Desert=>Vec3::new(0.62,0.39,0.17),
            Zone::Rainforest=>Vec3::new(0.134,0.21,0.089),
            _=>Vec3::new(0.24,0.24,0.21),
        }*(0.75+0.4*t);
        rock(self,p,Vec3::new(0.59,0.43+0.38*t,0.48)*s,stone,t*TAU,region);
        for k in 0..4 {
            let a=t*TAU+k as f32*2.4;
            let d=Vec3::new(a.cos(),0.,a.sin());
            let mut root=p+d*s*0.54;
            root.y=height(root.x,root.z);
            rock(self,root,Vec3::new(0.26,0.19,0.22)*s*(1.-0.18*k as f32),stone*1.09,a,region);
        }
    }

    fn feature(&mut self,prop:terrain::Prop,earth:&terrain::Earth,zone:Option<Zone>) {
        let x=scene_units(prop.x);
        let z=scene_units(prop.z);
        let p=Vec3::new(x,earth.height(x,z),z);
        if prop.rock {
            self.boulder(prop,p,biome::at(zone,x,z),&|x,z|earth.height(x,z));
            return;
        }
        vegetation::trunk(self,prop,earth,zone);
    }

    fn grass(&mut self,x:i32,z:i32,earth:&terrain::Earth,zone:Zone,up:f32) {
        let (soil,density,length,flower)=zone.flora();
        let region=land();
        let hill=zone.hillside(up);
        let density=density+(1.-density)*hill;
        if region.hash(x,z,30)>=density || earth.steps(x,z)!=0 {return;}
        let patch=land().noise(x as f32,z as f32,4.2,101);
        let meadow=land().noise(x as f32,z as f32,3.5,111);
        // Coherent cool hollows and straw-tipped swathes, using existing fields.
        let lush=smooth((patch-0.22)*1.8);
        let sun=Vec3::new(0.054,0.178,0.077).lerp(Vec3::new(0.239,0.331,0.058),meadow);
        let pigment=soil.lerp(sun,0.57);
        // Close grass uses shared meshes. Sparse taller tufts break up the
        // transition to the distant meadow and carry seed heads and flowers.
        // Add roots in moist patches, preserving coordinates of existing clumps.
        let extra=u64::from(density>=0.6 && (patch>0.44 || meadow>0.62));
        for clump in 0..(2+extra+(patch*5.) as u64) {
            let u=x as f32+land().hash(x,z,131+clump*3);
            let v=z as f32+land().hash(x,z,132+clump*3);
            let y=earth.height(u,v);
            if y<WATER || u*u+v*v<4. || region.path(u,v)<0.93 || region.ocean(u,v)<4. || region.outer_depth(u.round() as i32,v.round() as i32,y)>0. {continue;}
            let base=Vec3::new(u,y-0.017,v);
            let tint=land().hash(x,z,133+clump*3);
            let c=pigment*(0.47+0.43*tint+0.26*lush);
            if clump==0 && patch+0.33*hill>0.39 && y>land().stage(v)+0.21 {
                understory(self,zone,base,tint,earth);
            }
            let height=(0.14+0.21*lush+0.087*tint)*length*(1.+0.32*hill);
            tuft(self,base,height,c,tint,Grass::Short,earth);
            if meadow>0.65 && tint>0.72 {
                flower_head(self,base,c,flower.lerp(Vec3::ONE,0.19*tint),tint);
            }
        }
    }
}

fn ground(x:i32,z:i32,earth:&terrain::Earth,zone:Option<Zone>)->(Vec3,Vec3,Vec3) {
    ground_sampled(x,z,earth,zone,|u,v|biome::at(zone,u as f32,v as f32))
}

fn ground_sampled(x:i32,z:i32,earth:&terrain::Earth,zone:Option<Zone>,at:impl Fn(i32,i32)->Zone)->(Vec3,Vec3,Vec3) {
    let h=earth.vertex(x,z);
    let n=Vec3::new(earth.vertex(x-1,z)-earth.vertex(x+1,z),2.,
        earth.vertex(x,z-1)-earth.vertex(x,z+1)).normalize();
    let u=x as f32;
    let v=z as f32;
    let region=at(x,z);
    let mut grass=region.flora().0;
    if region==Zone::Badlands {
        grass=grass.lerp(Vec3::new(0.86,0.48,0.22),smooth((h*6.+u*0.13).sin()));
    } else if region==Zone::Alpine || region==Zone::Taiga {
        grass=grass.lerp(Vec3::new(0.84,0.87,0.93),smooth((h-2.3)*0.65));
    }
    if !region.bare() {
        grass=match land().biome(u,v,h) {
            Biome::Bank=>grass.lerp(Vec3::new(0.51,0.39,0.199),0.58),
            Biome::Grove=>grass*0.77,
            _=>grass,
        };
    }
    if zone.is_none() {
        // Blend across regional edges in world space, including chunk borders.
        let mut pigment=Vec3::ZERO;
        for (dx,dz) in [(1,0),(-1,0),(0,1),(0,-1),(2,0),(-2,0),(0,2),(0,-2)] {
            let neighbor=at(x+dx,z+dz);
            pigment+=if neighbor==region {grass} else {neighbor.flora().0};
        }
        grass=grass.lerp(pigment/8.,0.83);
    }
    if !region.bare() && !matches!(region,Zone::Alpine | Zone::Taiga | Zone::Savanna) {
        let dapples=land().noise(u,v,2.36,396);
        let shade=land().noise(u,v,7.2,391);
        let forest=Vec3::new(0.022,0.085,0.055);
        grass=grass.lerp(forest,0.34+0.48*shade);
        grass=grass.lerp(Vec3::new(0.196,0.215,0.082),smooth((dapples-0.59)*3.6)*0.56);
        grass*=0.59+0.46*dapples+0.15*land().hash(x,z,392);
    }
    let trail=if land().is_classic() {land().path(u,v).min((u.hypot(v)-1.5).max(0.))} else {999.};
    let path=if region==Zone::Polar {grass*0.76} else {Vec3::new(0.38,0.278,0.151)};
    let color=path.lerp(grass,smooth((trail-0.22)/0.88));
    let strata=0.81+0.12*(h*4.2+u*0.19).sin()+0.19*land().noise(u,v,1.8,910);
    let cliff=if region==Zone::Badlands {Vec3::new(0.64,0.25,0.105)} else {Vec3::new(0.235,0.243,0.231)};
    let hill=region.hillside(n.y)*smooth((h-WATER-0.26)*1.4);
    let understory=Vec3::new(0.044,0.135,0.039).lerp(region.flora().0,0.28);
    let plant=hill*(0.51+0.41*land().noise(u,v,6.9,4121));
    let mut color=color.lerp(understory,plant).lerp(cliff*strata,smooth((0.89-n.y)*5.)*(1.-plant));
    if let Some(l)=country::now() {
        color=color.lerp(l.tint(Vec2::new(u,v),color,region.flora().0,1),smooth((n.y-0.84)/0.07));
    }
    // The stain follows the long-term waterline even while the river recedes.
    let above=h-land().stage(v);
    // In newer worlds only as far as the river leaves it: a meadow may lie
    // low as well.
    let wet=if crate::realm::read(land().0).is_none() {1.} else {
        let r=land();
        let bank=r.river_edge_dist(u,v).min(r.lake_distance(u,v)).min(r.ocean(u,v));
        1.-smooth((bank-1.2-2.4*r.noise(u,v,5.3,375))/2.2)
    };
    if wet>0. && above<0.43 && trail>0.9 && region!=Zone::Polar {
        let silt=land().noise(u,v,1.38,374);
        let deposit=Vec3::new(0.073,0.064,0.049).lerp(Vec3::new(0.213,0.174,0.096),silt);
        let bank=deposit.lerp(Vec3::new(0.044,0.107,0.029),smooth((silt-0.47)*3.));
        color=color.lerp(bank,wet*(1.-smooth((above-0.04)/0.38)));
    }
    if h<WATER+2.4 && region!=Zone::Polar && trail>0.9 && (!land().is_classic() || v>20.) {
        let shore=land().ocean(u,v);
        if shore<8. {
            let drift=land().noise(u,v,3.9,9652);
            let beach=(1.-smooth((shore-1.-2.*drift)/5.))*smooth((n.y-0.63)*3.5);
            let sand=Vec3::new(0.39,0.285,0.149).lerp(Vec3::new(0.83,0.68,0.41),drift);
            color=color.lerp(sand,beach*(1.-smooth((h-WATER-1.1)/1.3)));
        }
    }
    let color=if earth.steps(x,z)!=0 {Vec3::new(0.35,0.176,0.075)} else {color};
    let light=0.71+0.28*land().noise(u,v,3.6,23)+0.16*land().hash(x,z,24);
    (Vec3::new(u,h,v),n,color*light)
}

// The watershed uses local ecology, the adjoining world uses climate
// samples. Let their surface pigments meet before the simulation boundary.
// Only the outer band pays for a second climate lookup.
fn coastal_blend(x:i32,z:i32)->f32 {
    let inland=terrain::HALF-x.abs().max(z.abs());
    if !(0..36).contains(&inland) {return 0.;}
    let (u,v)=(x as f32,z as f32);
    let width=7.+21.*land().noise(u,v,16.,9650)+8.*land().noise(u,v,4.8,9651);
    1.-smooth(inland as f32/width)
}

/// Fresh snow in the shade of the sky.
pub(super) const SNOW:Vec3=Vec3::new(0.80,0.86,0.95);

fn frontier_pigment(g:IVec2,h:f32,up:f32,zone:Zone,channel:bool)->Vec3 {
    let shore=if channel || zone==Zone::Polar {0.} else {
        1.-smooth((h-WATER)/(0.92+land().noise(g.x as f32,g.y as f32,4.,9652)*0.86))
    };
    let base=if channel {Vec3::new(0.24,0.20,0.13)}else{zone.flora().0};
    let hill=if channel {0.} else {zone.hillside(up)*smooth((h-WATER-0.26)*1.4)};
    let color=base.lerp(Vec3::new(0.047,0.138,0.046),hill*0.62)
        ;
    let color=match country::at(g) {
        Some(l) if !channel=>color.lerp(l.tint(l.own(g),color,zone.flora().0,1),smooth((up-0.84)/0.07)),
        _=>color,
    };
    let color=color.lerp(Vec3::new(0.69,0.53,0.30),shore)
        .lerp(Vec3::new(0.31,0.29,0.27),smooth((0.88-up)*3.)*(1.-hill));
    color*(0.77+0.35*land().hash(g.x,g.y,9063))
}

fn frontier_finish(height:f32,up:f32,zone:Zone,channel:bool)->Finish {
    if up<0.8 {Finish::Crag} else if channel || height<0.6 || zone.bare(){Finish::Earth}else{Finish::Meadow}
}

const ROOT_REACH:f32=3.65;

fn root_chunks(node:chronicles_core::harvest::NodeId)->impl Iterator<Item=(i32,i32)> {
    let (x,z)=(scene_units(node.x),scene_units(node.z));
    // A boulder has no crown. Keep its original, smaller invalidation band.
    let reach=if node.source==chronicles_core::harvest::Source::Tree {ROOT_REACH} else {2.1};
    let (left,top)=terrain::chunk(x-reach,z-reach);
    let (right,bottom)=terrain::chunk(x+reach,z+reach);
    (left..=right).flat_map(move|i|(top..=bottom).map(move|j|(i,j)))
}

/// Bare earth, where people walk or plough.
fn tilled(g:IVec2)->bool {
    use country::{Crop,Land};
    country::at(g).is_some_and(|l|match l.at(l.own(g)+0.5) {
        Land::Road(_)=>true,
        Land::Field(f)=>!matches!(f.crop,Crop::Pasture|Crop::Hay),
        _=>false,
    })
}

// A footfall and the visible terrain must agree even after paving or digging.
fn finish(x:i32,z:i32,paved:bool,earth:&terrain::Earth,zone:Option<Zone>,height:f32,up:f32)->Finish {
    let (u,v)=(x as f32+0.5,z as f32+0.5);
    let lane=if land().is_classic() {land().path(u,v).min(u.hypot(v)-1.4)} else {999.};
    if paved || (lane<0.6 && u.hypot(v)<4.8) {
        Finish::Setts
    } else if tilled(IVec2::new(x,z)) || land().ocean(u,v)<5. || biome::at(zone,u,v).bare() || lane<0.85 || earth.steps(x,z)!=0 || height< -0.05 {
        Finish::Earth
    } else if up<0.78 {Finish::Crag} else {Finish::Meadow}
}

pub(super) fn underfoot(c:&direct::Control,x:i32,z:i32)->Finish {
    let (point,normal,_)=ground(x,z,&c.earth,c.zone());
    finish(x,z,c.paving.0.contains(&(x,z)),&c.earth,c.zone(),point.y,normal.y)
}

#[cfg(test)]
fn build(cx:i32,cz:i32,paving:&terrain::Paving,removed:&gathering::Sites,earth:&terrain::Earth,zone:Option<Zone>,eco:&ecology::Ecosystem)->Batch {
    build_ground(cx,cz,paving,removed,earth,zone,eco,None,None)
}

#[allow(clippy::too_many_arguments)]
fn build_ground(cx:i32,cz:i32,paving:&terrain::Paving,removed:&gathering::Sites,earth:&terrain::Earth,zone:Option<Zone>,eco:&ecology::Ecosystem,mut wood:Option<&mut Batch>,mut plants:Option<&mut [Batch]>)->Batch {
    let mut m=Batch::default();
    // Share the two-metre climate halo between adjacent pigment samples.
    // Each climate query traces the prevailing wind over six elevations.
    let span=SIDE+5;
    let (x0,z0)=(cx*SIDE-2,cz*SIDE-2);
    let climate:Vec<_>=(0..span*span).map(|k|
        biome::at(zone,(x0+k%span) as f32,(z0+k/span) as f32)
    ).collect();
    let at=|x:i32,z:i32|climate[((z-z0)*span+x-x0) as usize];
    let mut grid=Vec::with_capacity(((SIDE+1)*(SIDE+1)) as usize);
    let mut edge=[None;((SIDE+1)*(SIDE+1)) as usize];
    for j in 0..=SIDE {
        for i in 0..=SIDE {
            let (x,z)=(cx*SIDE+i,cz*SIDE+j);
            let mut v=ground_sampled(x,z,earth,zone,at);
            let old=at(x,z);
            let new=eco.zone(zone,x as f32,z as f32);
            if new!=old {v.2=v.2.lerp(new.flora().0,0.55);}
            let weight=coastal_blend(x,z);
            if weight>0. && earth.steps(x,z)==0 {
                let coast=zone.unwrap_or_else(||planet::site(x,z).zone());
                let pigment=frontier_pigment(IVec2::new(x,z),v.0.y,v.1.y,coast,false);
                // The local ground pass multiplies all vertex colours by 1.09.
                v.2=v.2.lerp(pigment/1.09,weight);
                if weight>0.5 {edge[grid.len()]=Some(coast);}
            }
            grid.push(v);
        }
    }
    let stride=(SIDE+1) as usize;
    // Shade root zones in world coordinates, including trees across seams.
    for i in cx-1..=cx+1 {
        for j in cz-1..=cz+1 {
            for prop in land().props(i,j) {
                if removed.contains(&prop.id()){continue;}
                let x=scene_units(prop.x)- (cx*SIDE) as f32;
                let z=scene_units(prop.z)- (cz*SIDE) as f32;
                let radius=(prop.size*if prop.rock {1.29} else {3.38}).min(ROOT_REACH);
                for a in ((x-radius).ceil() as i32).max(0)..=((x+radius).floor() as i32).min(SIDE) {
                    for b in ((z-radius).ceil() as i32).max(0)..=((z+radius).floor() as i32).min(SIDE) {
                        let d=(a as f32-x).hypot(b as f32-z)/radius;
                        let exposure=if prop.rock {0.32+0.68*smooth(d)} else {
                            // A narrow contact shadow, then the larger, softer
                            // loss of skylight under the projected crown.
                            (0.43+0.57*smooth(d*1.86))*(0.79+0.21*smooth(d))
                        };
                        grid[b as usize*stride+a as usize].2*=exposure;
                    }
                }
            }
        }
    }
    for j in 0..SIDE {
        for i in 0..SIDE {
            let k=j as usize*stride+i as usize;
            let indices=[k,k+stride,k+1,k+1,k+stride,k+1+stride];
            let x=cx*SIDE+i;
            let z=cz*SIDE+j;
            let paved=paving.0.contains(&(x,z)) && !paving.1.contains(&(x,z));
            let finish=if let Some(coast)=edge[k] && !paved {
                frontier_finish(grid[k].0.y,grid[k].1.y,coast,false)
            } else {finish(x,z,paved,earth,zone,grid[k].0.y,grid[k].1.y)};
            for idx in indices {
                let (p,n,c)=grid[idx];
                let tint=Vec3::new(0.34,0.32,0.27)*(0.8+0.39*land().hash(x,z,71));
                let tint=if paved {tint} else {c};
                m.vertex(p,n,tint*1.09);
                m.uv.push(ground_art::uv(finish,x,z,p));
            }
        }
    }
    // Keep the textured surface contiguous before adding unwrapped props.
    let country=country::now();
    {
        for x in cx*SIDE..(cx+1)*SIDE {
            for z in cz*SIDE..(cz+1)*SIDE {
                let region=eco.zone(zone,x as f32+0.5,z as f32+0.5);
                let k=(z-cz*SIDE) as usize*stride+(x-cx*SIDE) as usize;
                let heights=[k,k+1,k+stride,k+stride+1].map(|idx|grid[idx].0.y);
                let lo=heights.into_iter().fold(f32::INFINITY,f32::min);
                let hi=heights.into_iter().fold(f32::NEG_INFINITY,f32::max);
                if hi-lo>1.18 && lo>WATER && ((x as f32)-land().river(z as f32)).abs()>land().width(z as f32)+0.5 {
                    cliff(&mut m,x,z,heights,region);
                } else if hi-lo<0.87+0.31*region.hillside(grid[k].1.y) && !paving.0.contains(&(x,z)) {
                    let stage=land().stage(z as f32);
                    let shore=hi>stage-0.14 && lo<stage+0.27 && land().path(x as f32+0.5,z as f32+0.5)>0.97;
                    for low in plants.as_deref_mut().map_or(std::slice::from_mut(&mut m),|p|&mut p[..]) {
                        let wild=country.as_ref().is_none_or(|l|
                            crops::plant(low,l,(x,z),IVec2::new(x,z),&|u,v|earth.height(u,v)));
                        if wild {low.grass(x,z,earth,region,grid[k].1.y);}
                        if shore {riverbank(low,x,z,earth,region,heights);}
                    }
                }
            }
        }
    }
    for prop in land().props(cx,cz) {
        if !removed.contains(&prop.id()) {
            let region=eco.zone(zone,scene_units(prop.x),scene_units(prop.z));
            if !prop.rock && let Some(trees)=wood.as_deref_mut() {
                trees.feature(eco.tree(prop),earth,Some(region));
            } else {
                m.feature(eco.tree(prop),earth,Some(region));
            }
        }
    }
    // Only untextured props still need padding in the shared draw.
    m.uv.resize(m.positions.len(),ground_art::NEUTRAL);
    m
}

pub fn sample_remote(c:&direct::Control,key:(i32,i32))->Mesh {
    frontier(c,key,None,None).mesh()
}

fn frontier(c:&direct::Control,key:(i32,i32),mut plants:Option<&mut [Batch]>,galleries:Option<&mut Batch>)->Batch {
    let mut m=Batch::default();
    let (x0,z0)=(key.0*SIDE,key.1*SIDE);
    let cave=cave::at(c.global(x0,z0));
    // One sample per vertex plus a one-metre halo for shared edge normals.
    let mut patch=Vec::with_capacity(19*19);
    let mut cold=Vec::with_capacity(19*19);
    for z in z0-1..=z0+SIDE+1 {for x in x0-1..=x0+SIDE+1 {
        let g=c.global(x,z);
        let sample=c.surface(g);
        let site=sample.site;
        let height=if planet::home(g.x,g.y) {c.earth.vertex(g.x,g.y)} else {site.bed};
        patch.push((height,site.zone(),sample.channel));
        cold.push((if sample.channel {0.} else {site.snow()},site));
    }}
    if let Some(v)=cave {
        galleries::build(galleries.unwrap_or(&mut m),v,c.global(x0,z0),IVec2::new(x0,z0),&patch);
    }
    let country=country::at(c.global(x0,z0));
    let mut grid=Vec::with_capacity(17*17);
    for z in z0..=z0+SIDE {for x in x0..=x0+SIDE {
        let g=c.global(x,z);
        let k=((z-z0+1)*19+x-x0+1) as usize;
        let p=Vec3::new(x as f32,patch[k].0,z as f32);
        let n=Vec3::new(patch[k-1].0-patch[k+1].0,2.,patch[k-19].0-patch[k+19].0).normalize();
        let zone=c.zone().unwrap_or(patch[k].1);
        let h = if patch[k].2 { highlands::Patch::default() } else {highlands::Patch::at(g,cold[k].1,n.y)};
        let pigment=h.tint(frontier_pigment(g,p.y,n.y,zone,patch[k].2),zone);
        let pigment=if patch[k].2 {pigment} else {cold[k].1.cover(pigment,n.y)};
        grid.push((p,n,pigment,zone,h));
    }}
    for j in 0..16 {for i in 0..16 {
        let k=i+j*17;
        let (root,n,color,zone,h)=grid[k];
        let (x,z)=(root.x as i32,root.z as i32);
        let g=c.global(x,z);
        if let Some(v)=cave && galleries::opening(v,g) {continue;}
        let channel=patch[(j+1)*19+i+1].2;
        let (snow, site) = cold[(j+1)*19+i+1];
        let buried=snow>0.5 && site.snow_at(n.y)>0.5 || site.summit.ice>0.2;
        let mat=if site.summit.ice>0.2 {Finish::Crag}
            else if buried {Finish::Snow}
            else if site.summit.trail>0.23 || n.y>0.84 && tilled(g) {Finish::Earth}
            else if h.weight*h.scree>0.3 {Finish::Scree}
            else if h.weight*h.rock>0.54 {Finish::Crag}
            else {frontier_finish(root.y,n.y,zone,channel)};
        let a=m.begin_patch();
        for t in [0,17,1,18] {
            let (p,n,rgb,_,habitat)=grid[k+t];
            m.vertex(p,n,rgb);
            // The ground shader interpolates the alpine layers across cell
            // boundaries. Other geometry keeps its ordinary atlas coordinates.
            if site.summit.lift>0. && h.weight>0. && !channel && !matches!(mat,Finish::Earth) {
                let vertex=cold[(j+1)*19+i+1+t%17+t/17*19].1;
                let cover=vertex.snow_at(n.y)*(1.-smooth(vertex.summit.ice/0.2));
                m.uv.push([2.+cover,habitat.scree-habitat.grass]);
            } else {
                m.uv.push(ground_art::uv(mat,x,z,p));
            }
        }
        m.indices.extend([a,a+1,a+2,a+2,a+1,a+3]);
        m.end_patch();
        if c.rushing() || root.y<WATER || site.summit.ice>0.2 || site.summit.lava>0.1 || site.summit.scorch>0.5 || site.summit.ash>0.48 {continue;}
        // No stone lies about that nobody can take: see `planet::rocks`.
        if site.summit.trail>0.12 {
            continue;
        }
        if let Some(l)=&country && !channel && !buried && n.y>0.84 {
            let mut wild=true;
            for low in plants.as_deref_mut().map_or(std::slice::from_mut(&mut m),|p|&mut p[..]) {
                wild=crops::plant(low,l,(x,z),g,&|u,v|c.floor(u,v,false));
            }
            if !wild {m.uv.resize(m.positions.len(),ground_art::NEUTRAL);continue;}
        }
        let r=land().hash(g.x,g.y,9623);
        if h.weight > 0. && land().hash(g.x,g.y,9825)<h.weight {
            let a=land().hash(g.x,g.y,9630);
            let b=land().hash(g.x,g.y,9631);
            let [p,q,u,s]=[0,1,17,18].map(|i|grid[k+i].0);
            let foot=if a+b<=1. {p+(q-p)*a+(u-p)*b} else {s+(u-s)*(1.-a)+(q-s)*(1.-b)};
            if !buried && n.y>0.72 && h.grass>0.08 && r<0.27+0.78*h.grass {
                let detail=land().hash(g.x,g.y,9838);
                let t=land().hash(g.x,g.y,9839);
                for low in plants.as_deref_mut().map_or(std::slice::from_mut(&mut m),|p|&mut p[..]) {
                    upland::herbs(low,foot,h,t,detail);
                }
            }
            continue;
        }
        if !channel && !buried && !zone.bare() && root.y>0.32 && n.y>0.65 && r<zone.flora().1+(1.-zone.flora().1)*zone.hillside(n.y) {
            // Jitter inside the meter cell and root on the same diagonal as
            // the walkable terrain. Keep riparian openings clear.
            let a=land().hash(g.x,g.y,9630);
            let b=land().hash(g.x,g.y,9631);
            let [p,q,r0,s]=[0,1,17,18].map(|i|grid[k+i].0);
            let root=if a+b<=1. {p+(q-p)*a+(r0-p)*b} else {s+(r0-s)*(1.-a)+(q-s)*(1.-b)};
            if root.y<=WATER+0.21 {continue;}
            let spread=1.+0.6*zone.hillside(n.y);
            for low in plants.as_deref_mut().map_or(std::slice::from_mut(&mut m),|p|&mut p[..]) {
                let start=low.vertex_count();
                detail::rosette(low,root,0.35*zone.flora().2*spread,0.033*spread,color*1.05,r,6);
                low.wind(start,root,0.65);
            }
        }
        m.uv.resize(m.positions.len(),ground_art::NEUTRAL);
    }}
    if !c.rushing() {
        for prop in c.rocks(c.global(x0,z0)) {
            if c.removed.contains(&prop.id()) {continue;}
            let at=c.local(prop.id().position());
            let height=|x:f32,z:f32|c.floor(x,z,false);
            let zone=c.zone().unwrap_or_else(||planet::site(prop.x.div_euclid(10),prop.z.div_euclid(10)).zone());
            m.boulder(prop,Vec3::new(at.x,height(at.x,at.y),at.y),zone,&height);
        }
        m.uv.resize(m.positions.len(),ground_art::NEUTRAL);
    }
    m
}

// Build independent chunk meshes on every core within the same frame.
// Results come back in input order, so spawn order and output are unchanged;
// only the wall time of a chunk crossing shrinks.
pub(crate) fn parallel<T: Sync, R: Send + 'static>(
    items: &[T],
    build: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    if items.len() < 2 {
        return items.iter().map(build).collect();
    }
    let pool = bevy::tasks::ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
    let build = &build;
    let mut out = pool.scope(|s| {
        for (k, item) in items.iter().enumerate() {
            s.spawn(async move { (k, build(item)) });
        }
    });
    out.sort_unstable_by_key(|&(k, _)| k);
    out.into_iter().map(|(_, r)| r).collect()
}

#[derive(Component)]
pub(crate) struct FarChunk;

type CrownMeshes = Option<([Handle<Mesh>; 2], Aabb)>;

#[derive(Resource, Default)]
pub struct Chunks {
    seed:u64,
    vista:vista::Vista,
    loading:vista::Pages,
    workers:streaming::Workers,
    limited:BTreeMap<(i32,i32),streaming::Detail>,
    window:Option<((i32,i32),i32,i32,bool)>,
    pub(super) revision:u64,
    pub(super) crowns:BTreeMap<Entity,CrownMeshes>,
    pub(super) groves:BTreeMap<Entity,vegetation::Grove>,
    // Chunks whose small plants are part of the ground, as seen from above.
    whole:std::collections::BTreeSet<Entity>,
    pub(super) pending:usize,
    terrain_age:(u64,u64),
    // Keep drawing each previous generation until its replacement is ready.
    weathered: std::collections::BTreeSet<(i32, i32)>,
    mountain_tick:u64,
    origin:IVec2,
    fast:bool,
    wood_radius:i32,
    ecology:ecology::Ecosystem,
    zone:Option<Zone>,
    earth:terrain::Earth,
    paving:terrain::Paving,
    removed:gathering::Sites,
    pub(super) live:BTreeMap<(i32,i32),Entity>,
    detail:BTreeMap<(i32,i32),bool>,
    pub(super) material:Option<Handle<breeze::Foliage>>,
    pub(crate) stone:Option<Handle<breeze::Foliage>>,
    /// The one of all leaves, so that a cut tree keeps the same.
    pub(super) leaves:Option<Handle<breeze::Foliage>>,
    toppled:std::collections::BTreeSet<(chronicles_core::harvest::NodeId,u64,[i16;2])>,
}

impl Chunks {
    pub(super) fn tree_lines(&self)->impl Iterator<Item=(Entity,&[(Vec3,Zone,f32)])> {
        std::iter::once(&self.vista).chain(self.loading.iter())
            .filter_map(|v|Some((v.mesh?,v.stands.as_slice())))
    }
    pub(super) fn is_far(&self, key: (i32, i32)) -> Option<bool> {
        self.detail.get(&key).map(|&near| !near)
    }
}

// Coarse neighbours agree on a shoreline edge using only the two
// endpoints. A dry ridge or a submerged plain keeps its original pitch.
fn shore_edge(a: f32, b: f32) -> bool {
    a.min(b) < WATER + 0.46 && a.max(b) > WATER - 0.84
}

/// Keep the 4 m surface inland. Only cells along the water get a real
/// centre elevation and intermediate samples on the shared bank.
fn build_far(c: &direct::Control, key: (i32, i32)) -> Batch {
    const STEP: i32 = 4;
    const CELLS: usize = (SIDE / STEP) as usize;
    const GRID: usize = CELLS + 1;
    let mut m = Batch::default();
    let (x0, z0) = (key.0 * SIDE, key.1 * SIDE);
    let home = c.is_home_tile(key);
    let sample = |x: i32, z: i32| {
        if home {
            return ground(x, z, &c.earth, c.zone());
        }
        let g = c.global(x, z);
        let site = c.surface(g);
        let h = if planet::home(g.x, g.y) {
            c.earth.vertex(g.x, g.y)
        } else {
            site.site.bed
        };
        let n = Vec3::new(
            c.vertex(x - 1, z) - c.vertex(x + 1, z),
            2.,
            c.vertex(x, z - 1) - c.vertex(x, z + 1),
        )
        .normalize();
        let tint = frontier_pigment(
            g,
            h,
            n.y,
            c.zone().unwrap_or(site.site.zone()),
            site.channel,
        );
        let tint = if site.channel { tint } else {
            highlands::Patch::at(g,site.site,n.y).tint(tint,c.zone().unwrap_or(site.site.zone()))
        };
        let tint = if site.channel {tint} else {site.site.cover(tint,n.y)};
        (Vec3::new(x as f32, h, z as f32), n, tint)
    };
    let grid: [_; GRID * GRID] = std::array::from_fn(|k| {
        sample(x0 + (k % GRID) as i32 * STEP, z0 + (k / GRID) as i32 * STEP)
    });
    for j in 0..CELLS {
        for i in 0..CELLS {
            let k = j * GRID + i;
            let corners = [grid[k], grid[k + GRID], grid[k + GRID + 1], grid[k + 1]];
            let [a, b, e, d] = corners;
            let (x, z) = (a.0.x as i32, a.0.z as i32);
            let split = [0, 1, 2, 3].map(|k| shore_edge(corners[k].0.y, corners[(k + 1) % 4].0.y));
            let buried = || !home && c.surface(c.global(x, z)).site.snow_at(a.1.y) > 0.5;
            let finish = if split.contains(&true) || a.0.y < WATER {
                Finish::Earth
            } else if buried() {
                Finish::Snow
            } else if a.1.y < 0.72 {
                Finish::Crag
            } else {
                Finish::Meadow
            };
            let mut vertex = |(p, n, col)| {
                m.vertex(p, n, col);
                m.uv.push(ground_art::uv(finish, x, z, p));
            };
            if !split.contains(&true) {
                for point in [a, b, d, d, b, e] {
                    vertex(point);
                }
                continue;
            }
            let mid = sample(x + STEP / 2, z + STEP / 2);
            for (s, refine) in split.into_iter().enumerate() {
                let (from, to) = (corners[s], corners[(s + 1) % 4]);
                let mut prev = from;
                if refine {
                    for l in 1..STEP {
                        let p = from.0.lerp(to.0, l as f32 / STEP as f32);
                        let next = sample(p.x as i32, p.z as i32);
                        for point in [mid, prev, next] {
                            vertex(point);
                        }
                        prev = next;
                    }
                }
                for point in [mid, prev, to] {
                    vertex(point);
                }
            }
        }
    }
    m
}

fn hidden_sites(control:&direct::Control) -> gathering::Sites {
    let mut hidden=control.removed.clone();
    hidden.retain(|id|!control.water.ecology.sprouted(*id));
    hidden.extend(control.water.forest.toppled().map(|entry|entry.0));
    hidden
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn stream(control:Res<direct::Control>,settings:Option<Res<settings::Settings>>,talk:Option<Res<talk::Talk>>,mut commands:Commands,mut chunks:ResMut<Chunks>,rig:Res<CameraRig>,view:Option<Res<viewpoint::View>>,mut images:Option<ResMut<Assets<Image>>>,
    mut meshes:ResMut<Assets<Mesh>>,mut materials:ResMut<Assets<breeze::Foliage>>,mut sward:Local<sward::Sward>,
    projection:Query<(&Projection,&Transform,&Camera),water_view::mirror::MainCamera>,
    aerial:Option<Res<highlands::Aerial>>) {
    if aerial.is_some() || talk.is_some_and(|t| t.still()) {
        return;
    }
    let control = viewpoint::View::render_land(view.as_deref(), &control);
    let focus = terrain::focus(&rig, view.as_deref());
    // At survey speed whole strips would be obsolete before upload. Follow
    // the mountain grid and let the stitched vista cover the intervening
    // terrain. Release the movement keys to restore the full local grid.
    let rapid = view.as_deref().is_some_and(viewpoint::View::rapid_flight);
    let (x, z) = if rapid {
        chunks.vista.flight_target(daylight::peaks::anchor(focus))
    } else {
        focus
    };
    let camera=projection.single().ok();
    let perspective=matches!(camera,Some((Projection::Perspective(_),_,_)));
    let radius=settings.as_deref().map_or(2,|s| {
        if matches!(camera,Some((Projection::Orthographic(_),_,_))) {
            s.chunk_radius().min(s.lod_quality.canopy_radius().max(3))
        } else {s.chunk_radius()}
    });
    let underground=control.cave.is_some_and(|v|v.buried(control.point(rig.target)));
    let detail_radius=settings.as_deref().map_or(2,settings::Settings::detail_radius)
        .max(if control.cave.is_some(){4}else{0});
    let (radius, detail_radius) = if rapid {
        vista::FLIGHT_RADII
    } else {
        (radius, detail_radius)
    };
    // Beyond the normal grid only stream the visible sector, with a guard
    // band for crowns, terrain at the screen edges and camera rotation.
    let sector=camera.and_then(|(projection,eye,cam)|{
        let Projection::Perspective(lens)=projection else {return None;};
        // A newly assigned lens has aspect 1 until Bevy updates it in
        // PostUpdate. Use the actual viewport even on a camera cut.
        let aspect=cam.physical_viewport_size().filter(|s|s.x>0 && s.y>0)
            .map_or(lens.aspect_ratio.max(16./9.),|size|size.x as f32/size.y as f32);
        let ahead=eye.forward();
        let base=ahead.xz().length();
        let slope=(lens.fov*0.5).tan();
        let depth=base-slope*ahead.y.abs();
        if depth<0.35 {return None;}
        let margin=38.+(1.-base)*92.;
        Some((eye.translation.xz(),ahead.xz()/base,slope*aspect/depth,margin))
    });
    let portal=sector.and_then(|(eye,_,_,_)|galleries::Portal::new(control,eye));
    let looking_in=sector.is_some_and(|(_,forward,tangent,_)|portal.as_ref().is_some_and(|p|p.facing_in(forward,tangent)));
    let visible=|i:i32,j:i32| {
        if radius<=6 || (i-x).abs().max((j-z).abs())<=3 {return true;}
        if !vista::inside(i-x,j-z,radius) {return false;}
        let Some((origin,f,tangent,margin))=sector else {return true;};
        let delta=Vec2::new((i*SIDE+SIDE/2) as f32,(j*SIDE+SIDE/2) as f32)-origin;
        let along=delta.dot(f);
        along>=-margin && delta.perp_dot(f).abs()<=along.max(0.)*tangent+margin
    };
    let wood_radius=settings.as_deref().map_or(2,|s|s.lod_quality.wood_radius());
    let active_seed=terrain::land().0;
    let before=chunks.live.len();
    if chunks.seed!=active_seed || chunks.zone!=control.zone() || chunks.origin!=control.origin || chunks.fast!=control.rushing() || (settings.is_some() && chunks.wood_radius!=wood_radius) {
        chunks.workers=default();
        chunks.seed=active_seed;
        chunks.origin=control.origin;
        chunks.fast=control.rushing();
        chunks.wood_radius=wood_radius;
        chunks.vista.invalidate();
        chunks.loading.invalidate();
        for entity in chunks.live.values() {commands.entity(*entity).despawn();}
        chunks.live.clear();
        chunks.limited.clear();
        chunks.detail.clear();
        chunks.weathered.clear();
        chunks.zone=control.zone();
    }
    let epoch=control.water.epoch();
    if chunks.mountain_tick!=epoch.tick {
        let prev=chunks.mountain_tick;
        let mut dirty=false;
        chunks.detail.retain(|&key,_|{
            let center=control.tile_origin(key)+IVec2::splat(SIDE/2);
            let refresh=highlands::activity::changed(center,SIDE,prev,epoch.tick);
            dirty|=refresh;
            !refresh
        });
        // Keep the old meshes visible until the usual streaming budget
        // can swap them out. Drop jobs sampled at the previous front.
        if dirty {chunks.workers=default();}
        chunks.mountain_tick=epoch.tick;
    }
    let age=(epoch.wear,epoch.growth);
    if chunks.terrain_age!=age {
        chunks.workers=default();
        let map = &mut *chunks;
        let plants = map.terrain_age.1 != age.1;
        if map.terrain_age.0 != age.0 {
            map.vista.refresh_surface(control);
        }
        for &key in map.live.keys() {
            if control.is_home_tile(key) {
                continue;
            }
            let g = control.tile_origin(key);
            // Include the halo of the shared normals when testing for bank wear.
            if plants
                || (-1..=SIDE + 1).any(|z| {
                    (-1..=SIDE + 1).any(|x| control.surface(g + IVec2::new(x, z)).wear != 0.)
                })
            {
                map.weathered.insert(key);
            }
        }
        map.terrain_age = age;
    }
    let toppled=control.water.forest.toppled().collect();
    if chunks.earth!=control.earth || chunks.paving!=control.paving || chunks.removed!=control.removed || chunks.toppled!=toppled || chunks.ecology!=control.water.ecology {
        chunks.workers=default();
        let dirty:std::collections::BTreeSet<_>=chunks.paving.0.symmetric_difference(&control.paving.0)
            .chain(chunks.paving.1.symmetric_difference(&control.paving.1))
            .map(|&(a,b)|(a.div_euclid(SIDE),b.div_euclid(SIDE)))
            .chain(chunks.earth.dirty(&control.earth))
            .chain(control.water.ecology.dirty(&chunks.ecology))
            .chain(chunks.removed.symmetric_difference(&control.removed).copied().flat_map(root_chunks))
            .chain(chunks.toppled.symmetric_difference(&toppled).flat_map(|&(id,_,_)|root_chunks(id)))
            .collect();
        let mut drop=Vec::new();
        chunks.live.retain(|&key,entity|{
            let g=control.tile_origin(key);
            if !dirty.contains(&(g.x.div_euclid(16),g.y.div_euclid(16))){return true;}
            commands.entity(*entity).despawn();
            drop.push(key);
            false
        });
        for key in drop {chunks.detail.remove(&key);}
        if chunks.earth != control.earth || chunks.ecology != control.water.ecology {
            chunks.vista.refresh_surface(control);
            chunks.loading.invalidate();
        }
        chunks.earth=control.earth.clone();
        chunks.ecology=control.water.ecology.clone();
        chunks.paving=control.paving.clone();
        chunks.removed=control.removed.clone();
        chunks.toppled=toppled;
    }
    let material=chunks.material.get_or_insert_with(||materials.add(breeze::Foliage {
        base:images.as_deref_mut().map(ground_art::material).unwrap_or_default(),extension:default()
    })).clone();
    if materials.get(&material).is_some_and(|m| m.extension.steps != control.tracks.steps)
        && let Some(m) = materials.get_mut(&material) {
        m.extension.steps = control.tracks.steps;
    }
    // Static rock never bends. Reuse the wind-displacement slot in the
    // stone variant to place the miner's contact shadow on uneven terrain.
    if let Some(stone)=&chunks.stone {
        let contact=if control.cave.is_some() {rig.target.extend(1.)} else {Vec4::ZERO};
        if materials.get(stone).is_some_and(|m|m.extension.sag!=contact)
            && let Some(m)=materials.get_mut(stone) {
            m.extension.sag=contact;
        }
    }
    let panoramic=settings.as_deref().is_some_and(|s|s.render_distance>=settings::Settings::MAX_RENDER_DISTANCE);
    let vista_range=settings.as_deref().filter(|_| !underground && !looking_in && (perspective || (panoramic && camera.is_some()))).map(|s|s.render_distance);
    // The playable radius ends at the distance slider. The inexpensive
    // skirt of hills and woodland continues until atmospheric extinction.
    chunks.workers.refresh_forecast(control);
    let window = ((x, z), radius, detail_radius, perspective);
    // A neighbouring window still has a complete surface underfoot. Switch
    // its inner grid and stitched horizon together. Teleports, edits, camera
    // changes, caves and distant travel keep their immediate rebuild path.
    if vista_range.is_some()
        && radius <= 6
        && radius > detail_radius
        && !control.rushing()
        && before == chunks.live.len()
        && chunks.live.len() == ((2 * radius + 1).pow(2) as usize)
        && let Some(((i, j), old_radius, old_detail, lens)) = chunks.window
        && (old_radius, old_detail, lens) == (radius, detail_radius, perspective)
        && (i, j) != (x, z)
        && (rapid || ((i - x).abs().max((j - z).abs()) == 1
            && daylight::peaks::anchor((i, j)) == daylight::peaks::anchor((x, z))))
    {
        let map = &mut *chunks;
        if map
            .workers
            .crossing(control, &mut map.vista, &mut meshes, (x, z))
        {
            map.pending = 1;
            return;
        }
    }
    // Erosion and regrowth can touch an entire ring in one tick. The old
    // horizon remains visible while nearby tiles stream independently.
    let map = &mut *chunks;
    let refreshing = map.vista.refreshing
        && map.window == Some(window)
        && vista_range.is_some()
        && map
            .workers
            .crossing(control, &mut map.vista, &mut meshes, (x, z));
    if !refreshing {
        chunks.vista.sync(
            &mut commands,
            &mut meshes,
            material.clone(),
            control,
            (x, z),
            radius,
            detail_radius,
            vista_range,
            None,
        );
    }
    if chunks.window.replace(window)!=Some(window) || (perspective && detail_radius<=6) {
        let mut drop=Vec::new();
        chunks.live.retain(|&(i,j),entity|{
            // Keep the previous sectors resident when turning. Frustum culling
            // still controls drawing and the distance setting bounds residency.
            let cached=perspective && detail_radius>6 && vista::inside(i-x,j-z,radius);
            if (i-x).abs().max((j-z).abs())<=radius && (cached || visible(i,j)) {return true;}
            commands.entity(*entity).despawn();
            drop.push((i,j));
            false
        });
        for key in drop {chunks.detail.remove(&key);}
    }
    if chunks.live.len()!=before {
        chunks.revision=chunks.revision.wrapping_add(1);
        let map=&mut *chunks;
        map.limited.retain(|k,_|map.live.contains_key(k));
        map.weathered.retain(|k| map.live.contains_key(k));
        let live:std::collections::HashSet<_>=chunks.live.values().copied().collect();
        chunks.crowns.retain(|id,_|live.contains(id));
        chunks.groves.retain(|id,_|live.contains(id));
        chunks.whole.retain(|id|live.contains(id));
    }
    // At full detail the small plants are a mesh of their own.
    let split=perspective && detail_radius>6;
    let mut stale=if split && !chunks.whole.is_empty() {
        chunks.live.iter().filter(|(_,id)|chunks.whole.contains(id)).map(|(&key,_)|key).collect()
    } else {std::collections::BTreeSet::new()};
    if split && !chunks.limited.is_empty() {
        let prefetch=(vegetation::FAR+2).min(detail_radius);
        for i in x-prefetch..=x+prefetch {
            for j in z-prefetch..=z+prefetch {
                let key=(i,j);
                if chunks.limited.get(&key).is_some_and(|d| *d<streaming::Detail::needed(key,(x,z))) {
                    stale.insert(key);
                }
            }
        }
    }
    // Keep already resident surface chunks for the return journey, but
    // avoid queuing invisible distant forest while exploring the depths.
    let request=if underground || looking_in {radius.min(5)}else{radius};
    let mut missing: Vec<((i32, i32), bool)> = (x - request..=x + request)
        .flat_map(|i| (z - request..=z + request).map(move |j| (i, j)))
        .filter_map(|key| {
            if let Some(portal)=&portal && (key.0-x).abs().max((key.1-z).abs())>5 {
                let mid=Vec2::new((key.0*SIDE+8) as f32,(key.1*SIDE+8) as f32);
                if !visible(key.0,key.1) || !portal.admits(mid) {return None;}
            }
            // At maximum range visibility orders the queue. It must not cut
            // holes in the disk when the camera spins or changes projection.
            if panoramic {
                if !vista::inside(key.0-x,key.1-z,radius) {return None;}
            } else if !visible(key.0,key.1) {return None;}
            let near = (key.0 - x).abs().max((key.1 - z).abs()) <= detail_radius;
            match chunks.detail.get(&key) {
                Some(&cur)
                    if cur == near
                        && !chunks.weathered.contains(&key)
                        && !(near && stale.contains(&key)) =>
                {
                    None
                }
                _ => Some((key, near)),
            }
        })
        .collect();
    // Leave loaded tiles in place during upgrades. Only genuinely empty
    // slots require temporary geometry, in every direction at full range.
    let mut holes=Vec::new();
    if vista_range.is_some() {
        for &(key,_) in &missing {
            if !chunks.live.contains_key(&key) {holes.push(key);}
        }
    }
    chunks.pending = missing.len() + usize::from(refreshing);
    let eye=view.as_deref().and_then(viewpoint::View::landmark).unwrap_or(rig.target);
    if missing.is_empty() {
        chunks.workers.cancel_invisible();
        if !refreshing
            && !rapid
            && settings.is_some()
            && radius <= 6
            && radius > detail_radius
            && !underground
            && !looking_in
        {
            chunks.workers.anticipate(control, eye.xz(), radius);
            let map = &mut *chunks;
            map.workers.prepare_vista(&mut map.vista, &mut meshes);
        }
        let map = &mut *chunks;
        map.loading.sync(
            &mut commands,
            &mut meshes,
            material,
            control,
            (x, z),
            radius,
            detail_radius,
            vista_range,
            &holes,
            &map.detail,
        );
        sward.sync(&mut commands, &mut meshes, &chunks, control, eye, false);
        return;
    }
    let hidden=hidden_sites(control);
    let mut completed=Vec::new();
    if settings.is_some() {
        missing.sort_unstable_by_key(|&((i,j),_)| (!visible(i,j),(i-x).pow(2)+(j-z).pow(2)));
        if bevy::tasks::AsyncComputeTaskPool::try_get().is_some() {
            let map=&mut *chunks;
            let layout=if split {streaming::Layout::Split(&stale, &map.weathered)}
                else {streaming::Layout::Whole(&map.detail)};
            completed=map.workers.queue(control,&hidden,&mut missing,(x,z),layout);
        } else {
            chunks.workers=default();
        }
        let swapping=missing.iter().any(|(k,_)|chunks.detail.contains_key(k));
        missing.truncate(if swapping {4} else {8});
    }
    // Count prefetched tiles against the same limit as immediate builds.
    missing.retain(|&(key,near)| {
        if !near && !split && let Some(tile)=chunks.workers.take_outer(key) {
            completed.push((key,near,tile));
            false
        } else {true}
    });
    let changed=!missing.is_empty() || !completed.is_empty();
    if changed {chunks.revision=chunks.revision.wrapping_add(1);}
    let built=parallel(&missing,|&(key,near)|streaming::generate(control,&hidden,key,near,false,split,streaming::Detail::Full));
    let immediate=missing.into_iter().zip(built).map(|((key,near),tile)|(key,near,tile,false));
    let background=completed.into_iter().map(|(key,near,tile)|(key,near,tile,split));
    for ((i,j),near,tile,prepared) in immediate.chain(background) {
        if let Some(old)=chunks.live.remove(&(i,j)) {
            commands.entity(old).despawn();
            chunks.crowns.remove(&old);
            chunks.groves.remove(&old);
            chunks.whole.remove(&old);
        }
        let streaming::Tile {ground:mut mesh,stones,crown,wood,plants,detail,galleries,grove}=tile;
        if detail==streaming::Detail::Full {chunks.limited.remove(&(i,j));}
        else {chunks.limited.insert((i,j),detail);}
        if prepared {mesh.asset_usage=bevy::asset::RenderAssetUsages::RENDER_WORLD;}
        let mut ec = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            water_view::Obstacles(stones),
            Transform::default(),
            Name::new(format!("Region {i} {j}")),
        ));
        if !near {
            ec.insert((FarChunk, bevy::pbr::NotShadowCaster));
        }
        let id = ec.id();
        if let Some(grove)=grove {chunks.groves.insert(id,grove);}
        if let Some(mut gallery)=galleries {
            let stone=chunks.stone.get_or_insert_with(||{
                let mut rock=materials.get(&material).expect("terrain material").clone();
                rock.extension.stone=true;
                rock.base.cull_mode=Some(bevy::render::render_resource::Face::Back);
                materials.add(rock)
            });
            gallery.asset_usage=bevy::asset::RenderAssetUsages::RENDER_WORLD;
            commands.spawn((Mesh3d(meshes.add(gallery)),MeshMaterial3d(stone.clone()),
                ChildOf(id),galleries::Gallery((i,j)),Name::new("Underground galleries")));
        }
        if near && !prepared && !split {chunks.whole.insert(id);}
        if let Some(plants)=plants {
            let ([fine,thin],bounds)=plants.upload(&mut meshes);
            let shown=if (i-x).abs().max((j-z).abs())>THIN {&thin} else {&fine}.clone();
            let shade=(detail==streaming::Detail::Full).then(||commands.spawn((Shade,bounds,Mesh3d(thin.clone()),MeshMaterial3d(material.clone()),
                Transform::default(),ChildOf(id),Name::new("Plant shadows"))).id());
            commands.spawn((Plants {at:(i,j),fine,thin,shade},bounds,Mesh3d(shown),MeshMaterial3d(material.clone()),
                bevy::pbr::NotShadowCaster,Transform::default(),ChildOf(id),Name::new("Plants")));
        }
        if prepared {
            if let Some(mut wood)=wood {
                wood.asset_usage=bevy::asset::RenderAssetUsages::RENDER_WORLD;
                commands.spawn((Mesh3d(meshes.add(wood)),MeshMaterial3d(material.clone()),
                    Transform::default(),ChildOf(id),Name::new("Wood")));
            }
            chunks.crowns.insert(id,crown.map(|levels| levels.upload(&mut meshes)));
        }
        chunks.live.insert((i, j), id);
        chunks.detail.insert((i, j), near);
        chunks.weathered.remove(&(i, j));
    }
    holes.retain(|key|!chunks.live.contains_key(key));
    let map=&mut *chunks;
    map.loading.sync(&mut commands,&mut meshes,material,control,(x,z),radius,detail_radius,vista_range,&holes,&map.detail);
    sward.sync(&mut commands,&mut meshes,&chunks,control,eye,changed);
}

/// Grass, ferns and pebbles of one chunk.
#[derive(Component)]
pub(crate) struct Plants {
    at:(i32,i32),
    fine:Handle<Mesh>,
    pub(crate) thin:Handle<Mesh>,
    shade:Option<Entity>,
}

/// Only the sun sees this layer.
pub(crate) const SHADE:usize=3;

/// A light shape that casts the shadow of a detailed one. The shadow map
/// cannot show the folds of a leaf, but drew every one of them three times.
#[derive(Component)]
#[require(RenderLayers=RenderLayers::layer(SHADE))]
pub(crate) struct Shade;

/// Chunks around the player whose plants are drawn leaf by leaf.
const THIN:i32=3;

/// Chunks around the player whose small plants cast shadows. Further away one
/// texel of the shadow map is wider than any of them.
const SHADED:i32=2;

/// Drawing the grass of a hundred metres into the shadow map took longer than
/// drawing the whole forest itself.
#[allow(clippy::type_complexity)]
pub fn sort_plants(rig:Res<CameraRig>,view:Option<Res<viewpoint::View>>,mut last:Local<Option<(i32,i32)>>,
    mut plants:Query<(Ref<Plants>,&mut Mesh3d)>,mut shades:Query<&mut Visibility,With<Shade>>) {
    let here=terrain::focus(&rig,view.as_deref());
    let moved=last.replace(here)!=Some(here);
    for (low,mut mesh) in &mut plants {
        if !moved && !low.is_added() {continue;}
        let rings=(low.at.0-here.0).abs().max((low.at.1-here.1).abs());
        mesh.set_if_neq(Mesh3d(if rings>THIN {&low.thin} else {&low.fine}.clone()));
        if let Some(id)=low.shade && let Ok(mut seen)=shades.get_mut(id) {
            seen.set_if_neq(if rings>SHADED {Visibility::Hidden} else {Visibility::Inherited});
        }
    }
}

/// Hide terrain chunks strictly behind the perspective camera. Hiding the chunk
/// root automatically hides its Canopy, Leaf fall, Windthrow, and Reflected children.
pub fn cull_chunks(
    chunks: Res<Chunks>,
    (control,rig):(Option<Res<direct::Control>>,Option<Res<CameraRig>>),
    galleries: Query<(Entity,&galleries::Gallery)>,
    view: Option<Res<viewpoint::View>>,
    editor: Option<Res<studio::Editor>>,
    camera: Query<(&Transform, &Projection), water_view::mirror::MainCamera>,
    mut vis: Query<&mut Visibility>,
) {
    let cull = view.as_deref().and_then(|v| {
        camera
            .single()
            .ok()
            .and_then(|c| viewpoint::CameraCull::from_camera(c, v, editor.as_deref()))
    });
    let eye=rig.as_deref().map_or(Vec3::ZERO,|r|r.target);
    let buried=control.as_deref().is_some_and(|c|c.cave.is_some_and(|v|v.buried(c.point(eye))));
    for (id,gallery) in &galleries {
        let (x,z)=gallery.0;
        let mid=Vec2::new((x*SIDE+8) as f32,(z*SIDE+8) as f32);
        let next=if !buried { Visibility::Inherited }
            else if mid.distance_squared(eye.xz())<86.*86. { Visibility::Visible }
            else {Visibility::Hidden};
        if let Ok(mut v)=vis.get_mut(id){v.set_if_neq(next);}
    }
    for (&(cx, cz), &entity) in &chunks.live {
        let Ok(mut v) = vis.get_mut(entity) else {
            continue;
        };
        let pos_xz = Vec2::new(
            (cx * SIDE) as f32 + SIDE as f32 * 0.5,
            (cz * SIDE) as f32 + SIDE as f32 * 0.5,
        );
        let near = chunks.detail.get(&(cx, cz)).copied().unwrap_or(true);
        let margin = if near { 18.0 } else { 14.0 };
        let next = if buried || cull.is_some_and(|c| c.behind(pos_xz, margin)) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        v.set_if_neq(next);
    }
}

#[derive(Component)]
pub struct Marker;

pub fn cursor(mut commands:Commands,control:Res<direct::Control>,player:Res<market::Player>,
    session:Res<SimulationSession>,mut marker:Query<(&mut Transform,&mut Visibility),With<Marker>>,
    mut meshes:ResMut<Assets<Mesh>>,mut materials:ResMut<Assets<StandardMaterial>>) {
    let target=session.0.world().spatial_state(&direct::actor(player.index))
        .and_then(|s|control.target(s.position()));
    let Some((x,z))=target else {
        if let Ok((_,mut visible))=marker.single_mut() {*visible=Visibility::Hidden;}
        return;
    };
    let transform=Transform::from_xyz(x as f32,control.earth.vertex(x,z)+0.24,z as f32);
    if let Ok((mut t,mut visible))=marker.single_mut() {
        *t=transform;
        *visible=Visibility::Inherited;
    } else {
        let mut m=Batch::default();
        for i in 0..4 {
            let point=|n:i32| {
                let a=n as f32*TAU/4.;
                Vec3::new(0.16*a.cos(),0.,0.16*a.sin())
            };
            for tip in [-0.21,0.21] {
                m.tri(point(i),point(i+1),Vec3::Y*tip,Vec3::new(1.,0.71,0.08));
            }
        }
        commands.spawn((Marker,Mesh3d(meshes.add(m.mesh())),MeshMaterial3d(materials.add(StandardMaterial{
            unlit:true,cull_mode:None,..default()
        })),transform));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn herbs_have_complete_atlas_coordinates_in_both_lods() {
        for thin in [false, true] {
            let mut m = Batch { thin, ..default() };
            fern(&mut m, Vec3::ZERO, 0.49, 0.55);
            flower_head(&mut m, Vec3::X, Vec3::ONE, Vec3::Y, 0.4);
            understory(&mut m, Zone::Cherry, Vec3::Z, 0.73, &default());
            for kind in [Grass::Meadow, Grass::Lavender, Grass::Reed] {
                tuft(&mut m, Vec3::ZERO, 0.52, Vec3::ONE, 0.3, kind, &default());
            }
            assert_eq!(m.uv.len(), m.vertex_count());
            assert!(
                m.uv.iter()
                    .all(|uv| *uv != ground_art::NEUTRAL
                        && uv.iter().all(|v| (0.0..=1.).contains(v)))
            );
            assert!(m.colors.iter().any(|c| c[3] < 1.));
        }
    }

    #[test]
    fn streaming_retires_one_strip_and_only_refreshes_changed_tiles() {
        let mut app=App::new();
        app.init_resource::<Chunks>().init_resource::<direct::Control>()
            .init_resource::<Assets<Mesh>>().init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(CameraRig{target:Vec3::ZERO,distance:19.})
            .add_systems(Update,stream);
        app.update();
        let initial=app.world().resource::<Chunks>().live.clone();
        assert_eq!(initial.len(),25);
        app.world_mut().resource_mut::<CameraRig>().target.x=16.;
        app.update();
        let now=app.world().resource::<Chunks>().live.clone();
        assert_eq!(now.len(),25);
        assert_eq!(initial.values().filter(|id|app.world().get_entity(**id).is_ok()).count(),20);
        app.world_mut().resource_mut::<direct::Control>().paving.toggle(GroundPoint{x:160,z:0});
        app.update();
        let after=&app.world().resource::<Chunks>().live;
        assert_ne!(now[&(1,0)],after[&(1,0)]);
        assert_eq!(now[&(0,0)],after[&(0,0)]);
        app.world_mut().resource_mut::<CameraRig>().target.x=0.;
        app.update();
        let before=app.world().resource::<Chunks>().live.clone();
        app.world_mut().resource_mut::<direct::Control>().earth.change((-16,16),false).unwrap();
        app.update();
        let changed:std::collections::BTreeSet<_>=app.world().resource::<Chunks>().live.iter()
            .filter_map(|(key,id)|(before[key]!=*id).then_some(*key)).collect();
        assert_eq!(changed,std::collections::BTreeSet::from([(-2,0),(-2,1),(-1,0),(-1,1)]));
    }

    #[test]
    fn chunks_seen_from_above_are_split_for_the_shoulder_camera() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(default);
        let mut app=App::new();
        app.init_resource::<Chunks>().init_resource::<direct::Control>()
            .init_resource::<Assets<Mesh>>().init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(settings::Settings{world_detail:100,render_distance:112.,..default()})
            .insert_resource(CameraRig{target:Vec3::ZERO,distance:19.})
            .add_systems(Update,stream);
        let eye=app.world_mut().spawn((Camera3d::default(),Projection::Orthographic(OrthographicProjection::default_3d()))).id();
        for _ in 0..40 {app.update();}
        let above=app.world().resource::<Chunks>().whole.len();
        assert!(above>=25,"{above}");
        app.world_mut().entity_mut(eye).insert(Projection::Perspective(default()));
        // It has to come to rest, also where nothing grows.
        for _ in 0..4000 {
            app.update();
            let chunks=app.world().resource::<Chunks>();
            if chunks.pending==0 && chunks.whole.is_empty() {return;}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let chunks=app.world().resource::<Chunks>();
        panic!("{} pending, {} whole",chunks.pending,chunks.whole.len());
    }

    #[test]
    fn root_shadows_refresh_across_negative_chunk_boundaries() {
        let prop=terrain::Prop{x:-7,z:154,size:1.,rock:false,tint:0.5};
        assert_eq!(root_chunks(prop.id()).collect::<Vec<_>>(),[(-1,0),(-1,1),(0,0),(0,1)]);
    }

    #[test]
    fn harvest_refreshes_just_one_batch_and_survives_eviction() {
        let mut app=App::new();
        app.init_resource::<Chunks>().init_resource::<direct::Control>()
            .init_resource::<Assets<Mesh>>().init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(CameraRig{target:Vec3::ZERO,distance:19.})
            .add_systems(Update,stream);
        app.update();
        let node=*app.world().resource::<direct::Control>().sites.iter()
            .find(|n|n.x==56 && n.z==138).unwrap();
        let key=gathering::chunk(node);
        let count=|app:&App|{
            let world=app.world();
            let id=world.resource::<Chunks>().live[&key];
            let mesh=world.get::<Mesh3d>(id).unwrap();
            world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap().count_vertices()
        };
        let old=app.world().resource::<Chunks>().live.clone();
        let initial=count(&app);
        app.world_mut().resource_mut::<direct::Control>().removed.insert(node);
        app.update();
        let cleared=count(&app);
        assert!(initial>cleared);
        assert_eq!(old.values().filter(|e|app.world().get_entity(**e).is_ok()).count(),24);
        app.world_mut().resource_mut::<CameraRig>().target.x = -39.;
        app.update();
        assert!(!app.world().resource::<Chunks>().live.contains_key(&key));
        app.world_mut().resource_mut::<CameraRig>().target.x=0.;
        app.update();
        assert_eq!(count(&app),cleared);
    }

    #[test]
    fn bank_scatter_is_stable_and_stays_on_the_sampled_bed() {
        let earth=terrain::Earth::default();
        let bank=||{
            let mut batch=Batch::default();
            for z in 10..18 {
                let center=land().river(z as f32).floor() as i32;
                for x in center-4..=center+4 {
                    let heights=[earth.vertex(x,z),earth.vertex(x+1,z),earth.vertex(x,z+1),earth.vertex(x+1,z+1)];
                    if heights.iter().any(|&h|h<=WATER) && heights.iter().any(|&h|h>WATER) {
                        riverbank(&mut batch,x,z,&earth,Zone::Temperate,heights);
                    }
                }
            }
            batch
        };
        let m=bank();
        assert!(!m.positions.is_empty());
        assert_eq!(m.positions,bank().positions);
        assert!(m.positions.iter().any(|p|p[1]<WATER));
        assert!(m.positions.iter().any(|p|p[1]>WATER));
        assert!(m.positions.iter().all(|&[x,y,z]|(earth.height(x,z)-y).abs()<1.));
        assert_eq!(m.positions.len(),m.normals.len());
    }

    /// No stone is there for the looks alone: each belongs to a boulder that
    /// can be broken or picked up, and goes with it.
    #[test]
    fn every_stone_in_sight_can_be_taken() {
        let near=|stones:&[water_view::Stone],rocks:&[Vec2]|for s in stones {
            let d=rocks.iter().map(|r|r.distance(s.base.xz())).fold(f32::MAX,f32::min);
            assert!(d<1.1,"a stone of nobody at {:?}",s.base);
        };
        let mut seen=0;
        for (i,j) in (-4..4).flat_map(|i|(-4..4).map(move |j|(i,j))) {
            let m=build(i,j,&default(),&default(),&default(),None,&default());
            let rocks:Vec<_>=land().props(i,j).into_iter().filter(|p|p.rock)
                .map(|p|Vec2::new(scene_units(p.x),scene_units(p.z))).collect();
            near(&m.stones,&rocks);
            seen+=rocks.len();
        }
        assert!(seen>5,"{seen}");
        // The same outside the land of the town, where all are in reach.
        let mut c=direct::Control::default();
        let mut far=0;
        let ring=(-24_i32..24).flat_map(|x|(-24_i32..24).map(move |z|(x,z)))
            .filter(|(x,z)|x.abs().max(z.abs())>9);
        let (mut land,mut all)=(0,0);
        for key in ring {
            let corner=IVec2::new(key.0,key.1)*16;
            let middle=planet::site(corner.x+8,corner.y+8);
            land+=usize::from(!middle.ocean);
            let rocks=c.rocks(corner);
            all+=rocks.len();
            if far>=12 {continue;}
            let at:Vec<_>=rocks.iter().map(|r|c.local(r.id().position())).collect();
            near(&frontier(&c,key,None,None).stones,&at);
            let Some(rock)=rocks.first() else {continue};
            let id=rock.id();
            assert!(planet::saved_tree(id) && planet::boulder(id).is_some());
            c.refresh_trees(id.position());
            assert!(c.sites.contains(&id));
            let before=frontier(&c,key,None,None).positions.len();
            c.removed.insert(id);
            assert!(frontier(&c,key,None,None).positions.len()<before);
            far+=1;
        }
        println!("{all} boulders on {land} tiles of land");
        assert!(far>=12 && all*12>land,"{far} {all} {land}");
    }

    #[test]
    fn rebuilding_after_eviction_preserves_geometry_and_colours() {
        let a=build(-1,0,&default(),&default(),&default(),None,&default());
        let _neighbor=build(0,0,&default(),&default(),&default(),None,&default());
        let b=build(-1,0,&default(),&default(),&default(),None,&default());
        assert_eq!(a.positions,b.positions);
        assert_eq!(a.uv.len(),a.positions.len());
        for cell in a.positions[..(SIDE*SIDE*6) as usize].chunks_exact(6) {
            assert_eq!(cell[0][0].fract(),0.);
            assert_eq!(cell[0][2].fract(),0.);
            assert_eq!(cell[5][0],cell[0][0]+1.);
            assert_eq!(cell[5][2],cell[0][2]+1.);
        }
        assert_eq!(a.colors,b.colors);
        assert_eq!(a.positions.len(),a.normals.len());
        assert!(a.positions.iter().flatten().all(|n|n.is_finite()));
    }

    #[test]
    fn coast_lod_resolves_the_same_bank_on_both_sides_of_a_seam() {
        let c=direct::Control::default();
        let shore=(56..124).find(|&z| {
            let (a,b)=(c.vertex(0,z),c.vertex(0,z+1));
            (a-terrain::WATER)*(b-terrain::WATER)<=0.
        }).expect("classic coast");
        let z=shore.div_euclid(SIDE);
        let west=build_far(&c,(-1,z));
        let east=build_far(&c,(0,z));
        for t in [shore,shore+1] {
            let p=[0.,c.vertex(0,t),t as f32];
            assert!(west.positions.contains(&p) && east.positions.contains(&p));
        }
        for m in [west,east] {
            // 16 cells with at most 4 sides * 4 segments per fan.
            assert!(m.vertex_count()<=16*16*3);
            assert_eq!(m.vertex_count(),m.uv.len());
            assert!(m.normals.iter().all(|n|Vec3::from(*n).is_normalized()));
        }
    }

    #[test]
    fn outer_chunks_use_lean_far_lod_geometry() {
        let c = direct::Control::default();
        let far = build_far(&c, (4, 0));
        let full = build(0, 0, &default(), &default(), &default(), None, &default());
        assert_eq!(far.positions.len(), 96, "4x4 grid = 32 triangles = 96 vertices");
        assert!(far.positions.len() * 10 < full.positions.len());
        assert!(far.positions.iter().flatten().all(|n| n.is_finite()));
        assert!(far.normals.iter().flatten().all(|n| n.is_finite()));

        let mut app = App::new();
        app.init_resource::<Chunks>()
            .init_resource::<direct::Control>()
            .insert_resource(settings::Settings {
                render_distance: 320.0,
                ..settings::Settings::default()
            })
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(CameraRig {
                target: Vec3::ZERO,
                distance: 19.0,
            })
            .add_systems(Update, stream);
        // Pump enough frames for the 8-chunks/frame streaming budget to populate inner + outer rings.
        for _ in 0..24 {
            app.update();
        }
        let world = app.world();
        let chunks = world.resource::<Chunks>();
        assert_eq!(chunks.live.len(), 169);
        for (&(cx, cz), &entity) in &chunks.live {
            let is_far = world.get::<FarChunk>(entity).is_some();
            assert_eq!(
                is_far,
                cx.abs().max(cz.abs()) > 2,
                "chunk ({cx},{cz}) FarChunk mismatch"
            );
        }
    }

    #[test]
    fn cull_chunks_hides_only_chunks_behind_perspective_camera() {
        let mut app = App::new();
        app.init_resource::<Chunks>()
            .init_resource::<direct::Control>()
            .init_resource::<viewpoint::View>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(CameraRig {
                target: Vec3::ZERO,
                distance: 19.0,
            })
            .add_systems(Update, (stream, cull_chunks).chain());
        app.world_mut().spawn((
            Camera3d::default(),
            Transform::from_xyz(0.0, 4.0, 0.0).looking_to(Vec3::NEG_Z, Vec3::Y),
            Projection::Perspective(PerspectiveProjection::default()),
        ));
        app.update();
        let world = app.world();
        let chunks = world.resource::<Chunks>();
        let front = chunks.live[&(0, -2)];
        let back = chunks.live[&(0, 2)];
        assert_eq!(world.get::<Visibility>(front), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(back), Some(&Visibility::Hidden));
    }
}

// Alternating leaflets follow a bowed rachis. Vary both span and habit
// within a patch so the ground cover does not repeat a single silhouette.
fn fern(out:&mut Batch,p:Vec3,t:f32,scale:f32) {
    let green=Vec3::new(0.026,0.123,0.051).lerp(Vec3::new(0.139,0.248,0.046),t);
    let leaflets=if out.thin {4} else {7};
    let start=out.vertex_count();
    out.project_neutral();
    for i in 0..5 {
        let angle=t*TAU+i as f32*2.39996;
        let d=Vec3::new(angle.cos(),0.,angle.sin());
        let side=d.cross(Vec3::Y);
        let span=scale*(0.66+0.29*(3.6*angle).cos());
        let frond=|s:f32|p+span*(d*s+Vec3::Y*s*(1.73+0.14*i as f32-1.57*s));
        for k in 0..leaflets {
            let f=k as f32/leaflets as f32;
            let next=frond(f+1./leaflets as f32);
            let base=frond(f);
            let color=green*(0.51+0.72*f+0.17*angle.sin());
            let h=side*span*(0.014-0.01*f);
            for (q,w) in [(base-h,-1.),(next,0.),(base+h,1.)] {
                out.vertex(q,Vec3::Y,color);
                out.uv.push(ground_art::blade_uv(w, if w==0. {1.} else {f}));
            }
            if k==0 {continue;}
            for s in [-1.,1.] {
                let u=f+0.039*s;
                let start=frond(u);
                let tip=start+(side*s*(0.23-0.16*f)+d*0.134-Vec3::Y*0.063)*span;
                let n=(Vec3::Y+side*s*0.38).normalize();
                let mid=start.lerp(tip,0.42)+Vec3::Y*(0.039*span);
                if out.thin {
                    // One leaflet as wide as the two that it stands for.
                    let wide=d*(0.094*span);
                    for (q,value,w) in [(start-wide,0.7,-1.),(start+wide,0.7,1.),(tip,1.29,0.)] {
                        out.vertex(q,n,color*value);
                        out.uv.push(ground_art::rosette_uv(w,if w==0.{1.}else{0.}));
                    }
                    continue;
                }
                for pair in [-1.,1.] {
                    let edge=mid+d*(pair*0.053*span);
                    for (q,value,w,f) in [(start,0.56,0.,0.),(edge,0.91,pair,0.42),(tip,1.29,0.,1.)] {
                        out.vertex(q,n,color*value);
                        out.uv.push(ground_art::rosette_uv(w,f));
                    }
                }
            }
        }
    }
    out.wind(start,p,scale);
}

// Low plants never block movement. Each rosette has a folded central vein.
fn understory(out:&mut Batch,zone:Zone,p:Vec3,t:f32,earth:&terrain::Earth){
    use Zone::*;
    let patch=land().noise(p.x,p.z,2.8,521);
    let tropical=matches!(zone,Rainforest|Tropical);
    if tropical || matches!(zone,WestEurope|Temperate|Wetland) {
        let variety=land().hash((p.x*10.) as i32,(p.z*10.) as i32,522);
        if variety<if tropical {0.37} else {0.12} {
            fern(out,p,t,(0.28+0.56*patch)*if tropical {1.} else {0.68});
            return;
        }
        if tropical && variety>0.58+0.35*patch {return;}
    }
    let (height,width,pigment)=match zone {
        Rainforest|Tropical=>(0.33+0.54*patch,0.059+0.089*t,Vec3::new(0.027,0.147,0.054).lerp(Vec3::new(0.118,0.257,0.067),t)),
        Desert|Badlands=>(0.44,0.064,Vec3::new(0.17,0.35,0.21)),
        Wetland|Savanna|Grassland|Plains|Mediterranean=>{
            let (kind,height,pigment)=match zone {
                Wetland=>(Grass::Reed,0.86,Vec3::new(0.129,0.261,0.055)),
                Mediterranean=>(Grass::Lavender,0.37,Vec3::new(0.148,0.237,0.118)),
                _=>(Grass::Meadow,0.53,zone.flora().0*0.68),
            };
            tuft(out,p,height*(0.61+0.32*t+0.29*patch),pigment,t,kind,earth);
            return;
        }
        Cherry=>{
            out.project_neutral();
            for j in 0..12{
                let a=j as f32*2.4+t;
                let d=Vec3::new(a.sin(),0.,a.cos());
                let place=|v:Vec3|v.with_y(earth.height(v.x,v.z)+0.009);
                let b=p+d*(0.04*j as f32);
                out.tri(place(b),place(b+d*0.06)+Vec3::Y*0.012,place(b+d.cross(Vec3::Y)*0.04),Vec3::new(1.,0.46,0.62));
                out.uv.extend([(-1.,0.),(0.,1.),(1.,0.)].map(|(w,t)|ground_art::rosette_uv(w,t)));
            }
            return;
        }
        Polar=>return,
        _=>(0.26,0.048,zone.flora().0),
    };
    let count=if tropical {5+(4.*patch) as u32} else {8};
    detail::rosette(out,p,height,width,pigment,t,count);
}

// Sedges along the local contour, with gaps between them. Whatever stone
// lies there can be picked up, and is not drawn here.
fn riverbank(m:&mut Batch,x:i32,z:i32,earth:&terrain::Earth,zone:Zone,h:[f32;4]) {
    let rand=|i:u64| land().hash(x,z,4700+i);
    let slope=Vec2::new(h[1]+h[3]-h[0]-h[2],h[2]+h[3]-h[0]-h[1])*0.5;
    let inland=slope.try_normalize().unwrap_or(Vec2::X);
    let along=inland.perp();
    let center=Vec2::new(x as f32+0.5,z as f32+0.5);
    let stage=land().stage(center.y);
    let drop=earth.height(center.x,center.y)-stage;
    let foot=center-inland*(drop/slope.length().max(0.1)).clamp(-0.46,0.46);
    let patch=land().noise(foot.x,foot.y,2.35,472);
    let bare=matches!(zone,Zone::Polar|Zone::Badlands|Zone::Desert|Zone::Tundra);
    let place=|q:Vec2|Vec3::new(q.x,earth.height(q.x,q.y),q.y);
    if bare || rand(101)>0.76-0.29*patch {return;}
    for i in 0..4 {
        let key=102+i*4;
        let q=foot+along*(rand(key)-0.5)*0.86+inland*(0.04+rand(key+1)*0.43);
        let p=place(q);
        if !(-0.04..0.24).contains(&(p.y-land().stage(p.z))) {continue;}
        let size=0.16+0.45*rand(key+2);
        let tint=Vec3::new(0.046,0.143,0.048).lerp(Vec3::new(0.29,0.315,0.073),rand(key+3));
        tuft(m,p-Vec3::Y*0.022,size,tint,rand(key),Grass::Sedge,earth);
    }
}

impl Batch {
    // Project the procedural crag maps onto the dominant face plane.
    // Damp ledges collect moss. The steep sides keep the mineral grain.
    fn stone_face(&mut self,points:[Vec3;3],colors:[Vec3;3],origin:Vec3,zone:Zone,tilt:Vec3) {
        let [a,b,c]=points;
        let face=(b-a).cross(c-a).normalize_or_zero();
        let n=(face+tilt).normalize_or_zero();
        let wet=!matches!(zone,Zone::Desert|Zone::Badlands|Zone::Polar|Zone::Savanna|Zone::Tundra);
        self.uv.resize(self.positions.len(),ground_art::NEUTRAL);
        for (p,mut color) in points.into_iter().zip(colors) {
            if wet && face.y>0.12 {
                let patch=land().noise(p.x+0.4*p.y,p.z,0.53,379);
                let amount=smooth((patch+0.56*face.y-0.77)*3.5);
                color=color.lerp(Vec3::new(0.129,0.214,0.042)*(0.55+patch),amount*0.94);
            }
            let q=p-origin;
            let plane=if face.y.abs()>0.62 {q.xz()} else if face.z.abs()>face.x.abs() {q.xy()} else {q.zy()};
            let st=(plane+Vec2::splat(2.)).clamp(Vec2::ZERO,Vec2::splat(4.));
            self.vertex(p,n,color);
            self.uv.push(ground_art::uv(Finish::Crag,0,0,Vec3::new(st.x,0.,st.y)));
        }
    }
}


fn cliff(m:&mut Batch,x:i32,z:i32,h:[f32;4],zone:Zone) {
    let seed=land().hash(x,z,803);
    let stone=match zone {
        Zone::Badlands=>Vec3::new(0.56,0.203,0.093),
        Zone::Desert=>Vec3::new(0.62,0.42,0.23),
        _=>Vec3::new(0.226,0.239,0.224),
    }*(0.78+0.31*seed);
    let lo=h.into_iter().fold(f32::INFINITY,f32::min);
    let hi=h.into_iter().fold(f32::NEG_INFINITY,f32::max);
    let downhill=Vec3::new(h[0]+h[2]-h[1]-h[3],0.,h[0]+h[1]-h[2]-h[3]).normalize_or_zero();
    let center=Vec3::new(x as f32+0.5,lo,z as f32+0.5);
    // Sample the exact terrain diagonal. The relief vanishes at the edges,
    // so a cracked face joins the surrounding walkable terrain cleanly.
    let sample=|i:usize,j:usize|{
        let u=i as f32/6.;
        let v=j as f32/6.;
        let y=if u+v<=1. {h[0]+(h[1]-h[0])*u+(h[2]-h[0])*v}
            else {h[3]+(h[2]-h[3])*(1.-u)+(h[1]-h[3])*(1.-v)};
        let wx=x as f32+u;
        let wz=z as f32+v;
        let edge=(u.min(1.-u).min(v.min(1.-v))*7.).clamp(0.,1.);
        let fold=land().noise(wx,wz,3.7,1016);
        let vein=(y*1.42+0.19*wx+0.087*wz+fold*0.7).rem_euclid(1.);
        let seam=smooth((vein-0.5).abs()*4.);
        let fracture=land().noise(wx+y*0.12,wz-y*0.09,0.48,1018);
        let offset=edge*(0.08+0.24*fracture+0.15*seam);
        let p=Vec3::new(wx,y,wz)+(downhill+Vec3::Y*0.32)*offset;
        let tint=stone*(0.53+0.33*seam+0.3*fracture+0.12*fold);
        (p,tint)
    };
    let grid:[[_;7];7]=std::array::from_fn(|j|std::array::from_fn(|i|sample(i,j)));
    for j in 0..6 {
        for i in 0..6 {
            let [a,b,c,d]=[grid[j][i],grid[j+1][i],grid[j][i+1],grid[j+1][i+1]];
            for [q,r,s] in [[a,b,c],[c,b,d]] {
                m.stone_face([q.0,r.0,s.0],[q.1,r.1,s.1],center+Vec3::Y*(hi-lo)*0.5,
                    zone,downhill*0.64+Vec3::Y*0.14);
            }
        }
    }
}

#[test]
fn welding_a_grid_keeps_seams_and_interleaved_triangle_order() {
    let mut batch = Batch::default();
    let points = [Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::ONE];
    for i in [0, 1, 2] {
        batch.vertex(points[i], Vec3::Y, Vec3::ONE);
    }
    let start = batch.begin_patch();
    for p in points {
        batch.vertex(p, Vec3::Y, Vec3::ONE);
    }
    batch.finish_grid(start, 1);
    for i in [3, 1, 0] {
        batch.vertex(points[i], Vec3::Y, Vec3::ONE);
    }
    batch.weld();
    assert_eq!(batch.positions.len(), 4);
    assert_eq!(batch.indices, [0, 1, 2, 0, 2, 1, 1, 2, 3, 3, 1, 0]);
    assert_eq!(batch.indexed_until, 4);
}

#[cfg(test)]
#[test]
fn welding_keeps_every_triangle_corner_and_order() {
    let mut soup = Batch::default();
    let corners = [Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::ONE];
    for k in [0, 2, 1, 1, 2, 3, 0, 2, 1] {
        soup.vertex(corners[k], Vec3::Y, Vec3::splat(0.5));
    }
    let mut tail = Batch::default();
    for k in [3, 2, 1] {
        tail.vertex(corners[k], Vec3::X, Vec3::ONE);
    }
    let expand = |b: &Batch| -> Vec<[f32; 3]> {
        if b.indices.is_empty() {
            b.positions.clone()
        } else {
            b.indices.iter().map(|&i| b.positions[i as usize]).collect()
        }
    };
    let mut plain = Batch::default();
    plain.append(Batch {
        positions: soup.positions.clone(),
        normals: soup.normals.clone(),
        colors: soup.colors.clone(),
        ..default()
    });
    plain.append(Batch {
        positions: tail.positions.clone(),
        normals: tail.normals.clone(),
        colors: tail.colors.clone(),
        ..default()
    });
    soup.weld();
    tail.weld();
    assert_eq!(soup.positions.len(), 4);
    let mut welded = Batch::default();
    welded.append(soup);
    welded.append(tail);
    welded.vertex(Vec3::NEG_ONE, Vec3::Y, Vec3::ZERO);
    plain.vertex(Vec3::NEG_ONE, Vec3::Y, Vec3::ZERO);
    welded.begin_patch();
    assert_eq!(expand(&welded), expand(&plain));
}
