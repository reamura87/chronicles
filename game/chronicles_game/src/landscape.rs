//! Build one batched landscape mesh per chunk. Gameplay samples terrain
//! independently so a missing or retired render entity cannot change a route.
use super::*;
use ground_art::Finish;
use biome::Zone;
use terrain::{land,SIDE,WATER,Biome,smooth};
use bevy::render::render_resource::PrimitiveTopology;
use std::collections::BTreeMap;
use std::f32::consts::TAU;
mod detail;
use detail::{rock,tuft,flower_head,Grass};

#[derive(Default)]
pub(super) struct Batch {
    stones:Vec<water_view::Stone>,
    indices:Vec<u32>,
    indexed_until:usize,
    has_bark:bool,
    uv:Vec<[f32;2]>,
    positions:Vec<[f32;3]>,
    normals:Vec<[f32;3]>,
    colors:Vec<[f32;4]>,
}

impl Batch {
    pub(super) fn vertex_count(&self)->usize { self.positions.len() }
    // Interleave indexed patches with the existing triangle soup. Flush
    // only the unindexed gap, preserving all earlier offsets and draw order.
    fn begin_patch(&mut self)->u32 {
        let start=self.positions.len();
        self.indices.extend(self.indexed_until as u32..start as u32);
        self.indexed_until=start;
        start as u32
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

    // Share bit-identical vertices of a plain triangle soup through an index
    // buffer. Every triangle keeps its exact corner values and order, so the
    // rasterized result is unchanged while far less vertex data is uploaded.
    pub(super) fn weld(&mut self) {
        debug_assert!(self.indices.is_empty() && self.uv.is_empty() && !self.has_bark);
        let count = self.positions.len();
        let mut seen =
            bevy::platform::collections::HashMap::<[u32; 10], u32>::with_capacity(count / 3);
        let (mut positions, mut normals, mut colors) = (
            Vec::with_capacity(count / 3),
            Vec::with_capacity(count / 3),
            Vec::with_capacity(count / 3),
        );
        let mut indices = Vec::with_capacity(count);
        for k in 0..count {
            let (p, n, c) = (self.positions[k], self.normals[k], self.colors[k]);
            let key =
                [p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], c[3]].map(f32::to_bits);
            let index = *seen.entry(key).or_insert_with(|| {
                positions.push(p);
                normals.push(n);
                colors.push(c);
                (positions.len() - 1) as u32
            });
            indices.push(index);
        }
        self.positions = positions;
        self.normals = normals;
        self.colors = colors;
        self.indices = indices;
        self.indexed_until = self.positions.len();
    }
    pub(super) fn wind(&mut self, start: usize, root: Vec3, height: f32) {
        // Bake the lee gust response into the existing flex attribute once
        // per plant. The main, shadow and reflection passes share this mesh.
        let lever=0.47*biome::wind_gain(root.xz());
        for (p, c) in self.positions[start..]
            .iter()
            .zip(&mut self.colors[start..])
        {
            c[3] = 1. - lever * ((p[1] - root.y) / height).clamp(0., 1.);
        }
    }
    fn tri(&mut self,a:Vec3,b:Vec3,c:Vec3,color:Vec3) {
        let n=(b-a).cross(c-a).normalize_or_zero();
        for p in [a,b,c] {self.vertex(p,n,color);}
    }
    pub(super) fn project_uv(&mut self,project:impl Fn(Vec3)->[f32;2]) {
        self.uv=self.positions.iter().map(|&p|project(Vec3::from(p))).collect();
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
                if self.has_bark && st[0]<0.5 && st[1]>2./3. && n.y.abs()<0.99 {
                    return n.cross(Vec3::Y).normalize().extend(-1.).to_array();
                }
                let t=if n.y.abs()>0.001 {Vec3::new(n.y,-n.x,0.).normalize()} else {Vec3::Y};
                t.extend(-1.).to_array()
            }).collect();
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT,tangents);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0,uv);
        }
        if !self.indices.is_empty() {
            mesh.insert_indices(bevy::render::mesh::Indices::U32(self.indices));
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

    fn feature(&mut self,prop:terrain::Prop,earth:&terrain::Earth,zone:Option<Zone>) {
        let x=scene_units(prop.x);
        let z=scene_units(prop.z);
        let p=Vec3::new(x,earth.height(x,z),z);
        let s=prop.size;
        let t=prop.tint;
        if prop.rock {
            let region=biome::at(zone,x,z);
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
                root.y=earth.height(root.x,root.z);
                rock(self,root,Vec3::new(0.26,0.19,0.22)*s*(1.-0.18*k as f32),stone*1.09,a,region);
            }

            return;
        }
        vegetation::trunk(self,prop,earth,zone);
    }

    fn grass(&mut self,x:i32,z:i32,earth:&terrain::Earth,zone:Zone) {
        let (soil,density,length,flower)=zone.flora();
        if land().hash(x,z,30)>=density {return;}
        let patch=land().noise(x as f32,z as f32,4.2,101);
        let meadow=land().noise(x as f32,z as f32,3.5,111);
        for clump in 0..(3+(patch*7.) as u64) {
            let u=x as f32+land().hash(x,z,131+clump*3);
            let v=z as f32+land().hash(x,z,132+clump*3);
            let y=earth.height(u,v);
            if y<WATER || land().ocean(u,v)<4. || land().outer_depth(u.round() as i32,v.round() as i32,y)>0. || land().path(u,v)<0.93 || u.hypot(v)<2. || earth.steps(x,z)!=0 {continue;}
            let base=Vec3::new(u,y-0.017,v);
            let tint=land().hash(x,z,133+clump*3);
            let sun=Vec3::new(0.137,0.264,0.046);
            let c=soil.lerp(sun,0.43)*(0.47+0.43*tint+0.26*patch);
            if clump==0 && patch>0.39 && y>land().stage(v)+0.21 {
                understory(self,zone,base,tint,earth);
            }
            let height=(0.107+0.098*patch+0.066*tint)*length;
            tuft(self,base,height,c,tint,Grass::Short,earth);
            if meadow>0.59 && tint>0.58 {
                flower_head(self,base,c,flower.lerp(Vec3::ONE,0.19*tint),tint);
            }
        }
    }
}

fn ground(x:i32,z:i32,earth:&terrain::Earth,zone:Option<Zone>)->(Vec3,Vec3,Vec3) {
    let h=earth.vertex(x,z);
    let n=Vec3::new(earth.vertex(x-1,z)-earth.vertex(x+1,z),2.,
        earth.vertex(x,z-1)-earth.vertex(x,z+1)).normalize();
    let u=x as f32;
    let v=z as f32;
    let region=biome::at(zone,u,v);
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
        for (dx,dz) in [(1.,0.),(-1.,0.),(0.,1.),(0.,-1.),(2.,0.),(-2.,0.),(0.,2.),(0.,-2.)] {
            let neighbor=biome::at(None,u+dx,v+dz);
            pigment+=if neighbor==region {grass} else {neighbor.flora().0};
        }
        grass=grass.lerp(pigment/8.,0.83);
    }
    if !land().is_classic() || v>20. {
        let beach=1.-smooth((land().ocean(u,v)-2.)/5.);
        grass=grass.lerp(Vec3::new(0.83,0.667,0.39),beach);
    }
    if !region.bare() && !matches!(region,Zone::Alpine | Zone::Taiga | Zone::Savanna) {
        let dapples=land().noise(u,v,2.36,396);
        let shade=land().noise(u,v,7.2,391);
        let forest=Vec3::new(0.027,0.089,0.047);
        grass=grass.lerp(forest,0.34+0.48*shade);
        grass=grass.lerp(Vec3::new(0.29,0.255,0.101),smooth((dapples-0.59)*3.6)*0.64);
        grass*=0.59+0.46*dapples+0.15*land().hash(x,z,392);
    }
    let trail=if land().is_classic() {land().path(u,v).min((u.hypot(v)-1.5).max(0.))} else {999.};
    let path=if region==Zone::Polar {grass*0.76} else {Vec3::new(0.38,0.278,0.151)};
    let color=path.lerp(grass,smooth((trail-0.22)/0.88));
    let strata=0.81+0.12*(h*4.2+u*0.19).sin()+0.19*land().noise(u,v,1.8,910);
    let cliff=if region==Zone::Badlands {Vec3::new(0.64,0.25,0.105)} else {Vec3::new(0.235,0.243,0.231)};
    let mut color=color.lerp(cliff*strata,smooth((0.89-n.y)*5.));
    // The stain follows the long-term waterline even while the river recedes.
    let above=h-land().stage(v);
    if above<0.43 && trail>0.9 && region!=Zone::Polar {
        let silt=land().noise(u,v,1.38,374);
        let deposit=Vec3::new(0.073,0.064,0.049).lerp(Vec3::new(0.213,0.174,0.096),silt);
        let bank=deposit.lerp(Vec3::new(0.044,0.107,0.029),smooth((silt-0.47)*3.));
        color=color.lerp(bank,1.-smooth((above-0.04)/0.38));
    }
    let color=if earth.steps(x,z)!=0 {Vec3::new(0.35,0.176,0.075)} else {color};
    let light=0.71+0.28*land().noise(u,v,3.6,23)+0.16*land().hash(x,z,24);
    (Vec3::new(u,h,v),n,color*light)
}

const ROOT_REACH:f32=2.1;

fn root_chunks(node:chronicles_core::harvest::NodeId)->impl Iterator<Item=(i32,i32)> {
    let (x,z)=(scene_units(node.x),scene_units(node.z));
    let (left,top)=terrain::chunk(x-ROOT_REACH,z-ROOT_REACH);
    let (right,bottom)=terrain::chunk(x+ROOT_REACH,z+ROOT_REACH);
    (left..=right).flat_map(move|i|(top..=bottom).map(move|j|(i,j)))
}

// A footfall and the visible terrain must agree even after paving or digging.
fn finish(x:i32,z:i32,paved:bool,earth:&terrain::Earth,zone:Option<Zone>,height:f32,up:f32)->Finish {
    let (u,v)=(x as f32+0.5,z as f32+0.5);
    let lane=if land().is_classic() {land().path(u,v).min(u.hypot(v)-1.4)} else {999.};
    if paved || (lane<0.6 && u.hypot(v)<4.8) {
        Finish::Setts
    } else if land().ocean(u,v)<5. || biome::at(zone,u,v).bare() || lane<0.85 || earth.steps(x,z)!=0 || height< -0.05 {
        Finish::Earth
    } else if up<0.78 {Finish::Crag} else {Finish::Meadow}
}

pub(super) fn underfoot(c:&direct::Control,x:i32,z:i32)->Finish {
    let (point,normal,_)=ground(x,z,&c.earth,c.zone());
    finish(x,z,c.paving.0.contains(&(x,z)),&c.earth,c.zone(),point.y,normal.y)
}

fn build(cx:i32,cz:i32,paving:&terrain::Paving,removed:&gathering::Sites,earth:&terrain::Earth,zone:Option<Zone>,eco:&ecology::Ecosystem)->Batch {
    let mut m=Batch::default();
    let mut grid=Vec::new();
    for j in 0..=SIDE {
        for i in 0..=SIDE {
            let (x,z)=(cx*SIDE+i,cz*SIDE+j);
            let mut v=ground(x,z,earth,zone);
            let old=biome::at(zone,x as f32,z as f32);
            let new=eco.zone(zone,x as f32,z as f32);
            if new!=old {v.2=v.2.lerp(new.flora().0,0.55);}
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
                let radius=(prop.size*if prop.rock {1.29} else {2.36}).min(ROOT_REACH);
                for a in ((x-radius).ceil() as i32).max(0)..=((x+radius).floor() as i32).min(SIDE) {
                    for b in ((z-radius).ceil() as i32).max(0)..=((z+radius).floor() as i32).min(SIDE) {
                        let d=(a as f32-x).hypot(b as f32-z)/radius;
                        grid[b as usize*stride+a as usize].2*=0.32+0.68*smooth(d);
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
            let paved=paving.0.contains(&(x,z));
            let finish=finish(x,z,paved,earth,zone,grid[k].0.y,grid[k].1.y);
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
    {
        for x in cx*SIDE..(cx+1)*SIDE {
            for z in cz*SIDE..(cz+1)*SIDE {
                let region=eco.zone(zone,x as f32+0.5,z as f32+0.5);
                let heights=[earth.vertex(x,z),earth.vertex(x+1,z),earth.vertex(x,z+1),earth.vertex(x+1,z+1)];
                let lo=heights.into_iter().fold(f32::INFINITY,f32::min);
                let hi=heights.into_iter().fold(f32::NEG_INFINITY,f32::max);
                if hi-lo>1.18 && lo>WATER && ((x as f32)-land().river(z as f32)).abs()>land().width(z as f32)+0.5 {
                    cliff(&mut m,x,z,heights,region);
                } else if hi-lo<0.87 && !paving.0.contains(&(x,z)) {
                    m.grass(x,z,earth,region);
                    let stage=land().stage(z as f32);
                    if hi>stage-0.14 && lo<stage+0.27 && land().path(x as f32+0.5,z as f32+0.5)>0.97 {
                        riverbank(&mut m,x,z,earth,region,heights);
                    }
                }
            }
        }
    }
    for prop in land().props(cx,cz) {
        if !removed.contains(&prop.id()) {
            let region=eco.zone(zone,scene_units(prop.x),scene_units(prop.z));
            m.feature(eco.tree(prop),earth,Some(region));
        }
    }
    // Vegetation shares the draw call and samples a neutral texel.
    m.uv.resize(m.positions.len(),ground_art::NEUTRAL);
    m
}

pub fn sample_remote(c:&direct::Control,key:(i32,i32))->Mesh {
    frontier(c,key).mesh()
}

fn frontier(c:&direct::Control,key:(i32,i32))->Batch {
    let mut m=Batch::default();
    let (x0,z0)=(key.0*SIDE,key.1*SIDE);
    // One sample per vertex plus a one-metre halo for shared edge normals.
    let mut patch=Vec::with_capacity(19*19);
    for z in z0-1..=z0+SIDE+1 {for x in x0-1..=x0+SIDE+1 {
        let g=c.global(x,z);
        let sample=c.surface(g);
        let site=sample.site;
        let height=if planet::home(g.x,g.y) {c.earth.vertex(g.x,g.y)} else {site.bed};
        patch.push((height,site.zone(),sample.channel));
    }}
    let mut grid=Vec::with_capacity(17*17);
    for z in z0..=z0+SIDE {for x in x0..=x0+SIDE {
        let g=c.global(x,z);
        let k=((z-z0+1)*19+x-x0+1) as usize;
        let p=Vec3::new(x as f32,patch[k].0,z as f32);
        let n=Vec3::new(patch[k-1].0-patch[k+1].0,2.,patch[k-19].0-patch[k+19].0).normalize();
        let zone=c.zone().unwrap_or(patch[k].1);
        let shore=1.-smooth((p.y-WATER)/1.35);
        let base=if patch[k].2 {Vec3::new(0.24,0.20,0.13)}else{zone.flora().0};
        let color=base.lerp(Vec3::new(0.69,0.53,0.30),shore)
            .lerp(Vec3::new(0.31,0.29,0.27),smooth((0.88-n.y)*3.));
        let pigment=color*(0.77+0.35*land().hash(g.x,g.y,9063));
        grid.push((p,n,pigment,zone));
    }}
    for j in 0..16 {for i in 0..16 {
        let k=i+j*17;
        let (root,n,color,zone)=grid[k];
        let (x,z)=(root.x as i32,root.z as i32);
        let g=c.global(x,z);
        let channel=patch[(j+1)*19+i+1].2;
        let mat=if n.y<0.8 {Finish::Crag} else if channel || root.y<0.6 || zone.bare(){Finish::Earth}else{Finish::Meadow};
        for t in [0,17,1,1,17,18] {
            let (p,n,rgb,_)=grid[k+t];
            m.vertex(p,n,rgb);
            m.uv.push(ground_art::uv(mat,x,z,p));
        }
        if c.rushing() || root.y<WATER {continue;}
        let r=land().hash(g.x,g.y,9623);
        if r<0.06 {
            let a=0.11+0.26*land().hash(g.x,g.y,9624);
            rock(&mut m,root,Vec3::new(a,a*0.74,a*1.14),Vec3::new(0.34,0.32,0.26),r*80.,zone);
        } else if !channel && root.y>0.32 && n.y>0.74 && r<zone.flora().1 {
            let start=m.vertex_count();
            detail::rosette(&mut m,root,0.35*zone.flora().2,0.033,color*1.05,r,6);
            m.wind(start,root,0.65);
        }
        m.uv.resize(m.positions.len(),ground_art::NEUTRAL);
    }}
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

#[derive(Resource, Default)]
pub struct Chunks {
    seed:u64,
    terrain_age:(u64,u64),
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
    toppled:std::collections::BTreeSet<(chronicles_core::harvest::NodeId,u64,[i16;2])>,
}

impl Chunks {
    pub(super) fn is_far(&self, key: (i32, i32)) -> Option<bool> {
        self.detail.get(&key).map(|&near| !near)
    }
}

/// Lightweight 4x4 coarse mesh (32 triangles) for distant horizon chunks (`dist > 2`).
/// Skips grass, flowers, pebbles, cliffs, riverbank scatter, and trees to save VRAM.
fn build_far(c: &direct::Control, key: (i32, i32)) -> Batch {
    const STEP: i32 = 4;
    const CELLS: usize = (SIDE / STEP) as usize;
    const GRID: usize = CELLS + 1;
    let mut m = Batch::default();
    let (x0, z0) = (key.0 * SIDE, key.1 * SIDE);
    let home = c.is_home_tile(key);
    let mut grid = Vec::with_capacity(GRID * GRID);
    for j in 0..=CELLS {
        for i in 0..=CELLS {
            let x = x0 + i as i32 * STEP;
            let z = z0 + j as i32 * STEP;
            let v = if home {
                ground(x, z, &c.earth, c.zone())
            } else {
                let g = c.global(x, z);
                let sample = c.surface(g);
                let site = sample.site;
                let h = if planet::home(g.x, g.y) {
                    c.earth.vertex(g.x, g.y)
                } else {
                    site.bed
                };
                let zone = c.zone().unwrap_or(site.zone());
                let shore = 1. - smooth((h - WATER) / 1.35);
                let base = if sample.channel {
                    Vec3::new(0.24, 0.20, 0.13)
                } else {
                    zone.flora().0
                };
                let color = base
                    .lerp(Vec3::new(0.69, 0.53, 0.30), shore)
                    * (0.77 + 0.35 * land().hash(g.x, g.y, 9063));
                (Vec3::new(x as f32, h, z as f32), Vec3::Y, color)
            };
            grid.push(v);
        }
    }
    for j in 0..CELLS {
        for i in 0..CELLS {
            let k = j * GRID + i;
            let (a, b, d, e) = (grid[k], grid[k + GRID], grid[k + 1], grid[k + 1 + GRID]);
            let n1 = (b.0 - a.0).cross(d.0 - a.0).normalize_or(Vec3::Y);
            for (p, _, col) in [a, b, d] {
                m.vertex(p, n1, col);
                m.uv.push(ground_art::NEUTRAL);
            }
            let n2 = (b.0 - d.0).cross(e.0 - d.0).normalize_or(Vec3::Y);
            for (p, _, col) in [d, b, e] {
                m.vertex(p, n2, col);
                m.uv.push(ground_art::NEUTRAL);
            }
        }
    }
    m
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn stream(control:Res<direct::Control>,settings:Option<Res<settings::Settings>>,talk:Option<Res<talk::Talk>>,mut commands:Commands,mut chunks:ResMut<Chunks>,rig:Res<CameraRig>,view:Option<Res<viewpoint::View>>,mut images:Option<ResMut<Assets<Image>>>,
    mut meshes:ResMut<Assets<Mesh>>,mut materials:ResMut<Assets<breeze::Foliage>>) {
    if talk.is_some_and(|t| t.still()) {
        return;
    }
    let (x,z)=terrain::focus(&rig,view.as_deref());
    let radius=settings.as_deref().map_or(2,settings::Settings::chunk_radius);
    let detail_radius=2_i32;
    let wood_radius=settings.as_deref().map_or(2,|s|s.lod_quality.wood_radius());
    let active_seed=terrain::land().0;
    if chunks.seed!=active_seed || chunks.zone!=control.zone() || chunks.origin!=control.origin || chunks.fast!=control.rushing() || (settings.is_some() && chunks.wood_radius!=wood_radius) {
        chunks.seed=active_seed;
        chunks.origin=control.origin;
        chunks.fast=control.rushing();
        chunks.wood_radius=wood_radius;
        for entity in chunks.live.values() {commands.entity(*entity).despawn();}
        chunks.live.clear();
        chunks.detail.clear();
        chunks.zone=control.zone();
    }
    let epoch=control.water.epoch();
    let age=(epoch.wear,epoch.growth);
    if chunks.terrain_age!=age {
        let plants=chunks.terrain_age.1!=age.1;
        let mut drop=Vec::new();
        chunks.live.retain(|&key,entity|{
            if control.is_home_tile(key) {return true;}
            let g=control.tile_origin(key);
            // Include the halo of the shared normals when testing for bank wear.
            if !plants && !(-1..=SIDE+1).any(|z|(-1..=SIDE+1).any(|x|
                control.surface(g+IVec2::new(x,z)).wear!=0.)) {return true;}
            commands.entity(*entity).despawn();
            drop.push(key);
            false
        });
        for key in drop {chunks.detail.remove(&key);}
        chunks.terrain_age=age;
    }
    let toppled=control.water.forest.toppled().collect();
    if chunks.earth!=control.earth || chunks.paving!=control.paving || chunks.removed!=control.removed || chunks.toppled!=toppled || chunks.ecology!=control.water.ecology {
        let dirty:std::collections::BTreeSet<_>=chunks.paving.0.symmetric_difference(&control.paving.0)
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
        chunks.earth=control.earth.clone();
        chunks.ecology=control.water.ecology.clone();
        chunks.paving=control.paving.clone();
        chunks.removed=control.removed.clone();
        chunks.toppled=toppled;
    }
    let material=chunks.material.get_or_insert_with(||materials.add(breeze::Foliage {
        base:images.as_deref_mut().map(ground_art::material).unwrap_or_default(),extension:default()
    })).clone();
    let mut drop=Vec::new();
    chunks.live.retain(|&(i,j),entity|{
        if (i-x).abs().max((j-z).abs())<=radius {return true;}
        commands.entity(*entity).despawn();
        drop.push((i,j));
        false
    });
    for key in drop {chunks.detail.remove(&key);}
    let mut missing: Vec<((i32, i32), bool)> = (x - radius..=x + radius)
        .flat_map(|i| (z - radius..=z + radius).map(move |j| (i, j)))
        .filter_map(|key| {
            let near = (key.0 - x).abs().max((key.1 - z).abs()) <= detail_radius;
            match chunks.detail.get(&key) {
                Some(&cur) if cur == near => None,
                _ => Some((key, near)),
            }
        })
        .collect();
    if settings.is_some() {
        missing.sort_by_key(|&((i, j), _)| (i - x).pow(2) + (j - z).pow(2));
        missing.truncate(8);
    }
    for &(key, _) in &missing {
        if let Some(old) = chunks.live.remove(&key) {
            commands.entity(old).despawn();
            chunks.detail.remove(&key);
        }
    }
    let zone = control.zone();
    let mut hidden=control.removed.clone();
    hidden.retain(|id|!control.water.ecology.sprouted(*id));
    hidden.extend(chunks.toppled.iter().map(|entry|entry.0));
    let built = parallel(&missing, |&((i, j), near)| {
        let mut batch = if !near {
            build_far(&control, (i, j))
        } else if !control.is_home_tile((i,j)) {
            frontier(&control,(i,j))
        } else {build(
            i,
            j,
            &control.paving,
            &hidden,
            &control.earth,
            zone,
            &control.water.ecology,
        )};
        if near && !control.rushing() && (i-x).abs().max((j-z).abs())<=wood_radius {vegetation::extra_wood(&mut batch,&control,(i,j));}
        let stones = std::mem::take(&mut batch.stones);
        (batch.mesh(), stones)
    });
    for (((i, j), near), (mesh, stones)) in missing.into_iter().zip(built) {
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
        chunks.live.insert((i, j), id);
        chunks.detail.insert((i, j), near);
    }
}

/// Hide terrain chunks strictly behind the perspective camera. Hiding the chunk
/// root automatically hides its Canopy, Leaf fall, Windthrow, and Reflected children.
pub fn cull_chunks(
    chunks: Res<Chunks>,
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
        let next = if cull.is_some_and(|c| c.behind(pos_xz, margin)) {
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
    for i in 0..5 {
        let angle=t*TAU+i as f32*2.39996;
        let d=Vec3::new(angle.cos(),0.,angle.sin());
        let side=d.cross(Vec3::Y);
        let span=scale*(0.66+0.29*(3.6*angle).cos());
        let frond=|s:f32|p+span*(d*s+Vec3::Y*s*(1.73+0.14*i as f32-1.57*s));
        for k in 0..7 {
            let f=k as f32/7.;
            let next=frond(f+1./7.);
            let base=frond(f);
            let color=green*(0.51+0.72*f+0.17*angle.sin());
            let h=side*span*(0.014-0.01*f);
            for q in [base-h,next,base+h] {out.vertex(q,Vec3::Y,color);}
            if k==0 {continue;}
            for s in [-1.,1.] {
                let u=f+0.039*s;
                let start=frond(u);
                let tip=start+(side*s*(0.23-0.16*f)+d*0.134-Vec3::Y*0.063)*span;
                let n=(Vec3::Y+side*s*0.38).normalize();
                let mid=start.lerp(tip,0.42)+Vec3::Y*(0.039*span);
                for pair in [-1.,1.] {
                    let edge=mid+d*(pair*0.053*span);
                    for (q,value) in [(start,0.56),(edge,0.91),(tip,1.29)] {
                        out.vertex(q,n,color*value);
                    }
                }
            }
        }
    }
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
            for j in 0..12{
                let a=j as f32*2.4+t;
                let d=Vec3::new(a.sin(),0.,a.cos());
                let b=p+Vec3::Y*0.045+d*(0.04*j as f32);
                out.tri(b,b+d*0.06+Vec3::Y*0.012,b+d.cross(Vec3::Y)*0.04,Vec3::new(1.,0.46,0.62));
            }
            return;
        }
        Polar=>return,
        _=>(0.26,0.048,zone.flora().0),
    };
    let count=if tropical {5+(4.*patch) as u32} else {8};
    detail::rosette(out,p,height,width,pigment,t,count);
}

// Deposition runs along the local contour. Leave gaps between exposed
// shelves, loose gravel and sedges. These details are purely visual.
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
    let slab=patch>0.54 && rand(0)>0.41;
    let centerline=foot+along*(rand(1)-0.5)*0.42;
    let place=|q:Vec2|Vec3::new(q.x,earth.height(q.x,q.y),q.y);
    if slab {
        let p=place(centerline+inland*0.12);
        let size=0.43+0.43*rand(2);
        let axes=Vec3::new(0.61+0.36*along.x.abs(),0.32+0.27*rand(3),0.61+0.36*along.y.abs());
        rock(m,p-Vec3::Y*0.043,axes*size,Vec3::new(0.163,0.174,0.152),rand(4)*TAU,zone);
    }
    // Broken stones below the shelf interrupt the waterline. Their height
    // comes from the bed, so receding water uncovers the whole stone.
    if (slab || rand(82)>0.73) && slope.length()>0.09 {
        let toe=foot-inland*(0.19+0.34*rand(83))+along*(rand(84)-0.5)*0.54;
        for i in 0..3 {
            let offset=if i==0 {0.} else if i==1 {-0.37} else {0.32};
            let q=toe+along*offset+inland*(rand(85+i)-0.5)*0.24;
            let p=place(q);
            let depth=land().stage(q.y)-p.y;
            if !(0.013..0.32).contains(&depth) {continue;}
            let size=if i==0 {0.22+0.21*rand(88)} else {0.085+0.125*rand(89+i)};
            let axes=Vec3::new(size,depth+size*(0.13+0.48*rand(92+i)),size*0.83);
            let tint=Vec3::new(0.147,0.171,0.147)*(0.54+0.51*rand(95+i));
            rock(m,p,axes,tint,TAU*rand(98+i),zone);
        }
    }
    let gravel=if slab {12} else if rand(5)<0.59 {7} else {2};
    for i in 0..gravel {
        let key=10+i*5;
        let q=centerline+along*(rand(key)-0.5)*1.18+inland*(rand(key+1)-0.53)*0.89;
        let p=place(q);
        let r=0.034+0.16*rand(key+2).powi(3);
        let level=p.y-land().stage(p.z);
        if level+r*0.68<0. || level>0.31 || earth.steps(q.x.floor() as i32,q.y.floor() as i32)!=0 {continue;}
        let grey=Vec3::new(0.196,0.211,0.19).lerp(Vec3::new(0.29,0.217,0.139),rand(key+3));
        let stone=grey*(0.46+0.63*smooth((level+0.05)*7.)+0.23*rand(key+4));
        rock(m,p,Vec3::new(1.,0.48+0.3*rand(key),0.81)*r,stone,rand(key+1)*TAU,zone);
    }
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
    if seed<0.41 {
        let root=center+downhill*0.47;
        rock(m,root,Vec3::new(0.52,0.19+0.66*seed,0.43),stone,seed*TAU,zone);
    }
    if hi-lo>2. && seed>0.63 {
        rock(m,center.lerp(center+Vec3::Y*(hi-lo),seed)-downhill*0.24,
            Vec3::new(0.67,0.43,0.56),stone*1.16,seed*TAU,zone);
    }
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
