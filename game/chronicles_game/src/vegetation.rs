//! Shared alpha-cutout atlas. A tree is derived from the original resource
//! anchor, never from a render entity, load order or the current water level.
use super::*;
use landscape::Batch;
use terrain::LAND;
use std::f32::consts::TAU;
use std::collections::BTreeMap;

use crate::foliage::{self,Species::{self,*}};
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
    fn new(prop:terrain::Prop,earth:&terrain::Earth,desert:bool)->Self {
        let (x,z)=(scene_units(prop.x),scene_units(prop.z));
        let kind=Species::select(LAND.biome(x,z,LAND.height(x,z)),LAND.hash(prop.x,prop.z,80),desert);
        Self::grow(prop,Vec3::new(x,earth.height(x,z),z),kind)
    }

    fn grow(prop:terrain::Prop,base:Vec3,kind:Species)->Self {
        let rand=|k|LAND.hash(prop.x,prop.z,k);
        // Adult height, crown reach, stem radius, pigment, wood and fork count.
        let (h,r,width,leaves,bark,n)=match kind {
            Oak=>(3.85,1.81,0.204,[0.27,0.68,0.075],[0.24,0.119,0.049],15),
            Pine=>(5.1,1.43,0.139,[0.054,0.36,0.157],[0.27,0.105,0.045],19),
            Banyan=>(4.18,2.15,0.245,[0.086,0.55,0.151],[0.19,0.108,0.068],17),
            Birch=>(4.6,1.28,0.107,[0.51,0.81,0.116],[0.76,0.69,0.56],13),
            Fern=>(3.23,1.92,0.149,[0.14,0.65,0.093],[0.21,0.084,0.022],14),
            Willow=>(4.12,1.86,0.175,[0.17,0.53,0.192],[0.14,0.096,0.049],16),
        };
        let angle=rand(81)*TAU;
        let scale=prop.size*(0.93+rand(82)*0.16);
        let lean=if kind==Pine {0.13} else {0.59};
        Self{base,prop,kind,height:h*scale,spread:r*scale*(0.84+0.28*rand(83)),
            radius:width*scale*(0.85+0.33*rand(84)),count:n+(rand(85)*4.) as usize,
            leaves:Vec3::from_array(leaves)*Vec3::new(0.72+0.58*rand(86),0.83+0.29*prop.tint,1.),
            bark:Vec3::from_array(bark)*(0.72+0.45*rand(87)),
            bend:Vec3::new(angle.cos(),0.,angle.sin())*lean*scale*(0.45+rand(88))}
    }

    fn random(&self,salt:u64)->f32 {LAND.hash(self.prop.x,self.prop.z,salt)}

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
            Pine=>(0.24+0.71*t,0.87-0.69*t,0.02+0.04*jitter),
            Fern=>(0.86+0.12*t,0.45-0.19*t,0.13+0.19*t),
            Willow=>(0.37+0.46*t,0.83-0.32*t,0.25-0.15*t),
            Birch=>(0.29+0.58*t,0.57-0.24*t,0.21-0.06*t),
            Banyan=>(0.29+0.52*t,0.85-0.44*t,0.18+0.07*jitter),
            Oak=>(0.34+0.51*t,0.78-0.48*t*t,0.21+0.11*jitter-0.09*t),
        };
        let start=self.spine(joint);
        let tip=start+dir*self.spread*reach*(0.74+0.35*jitter)+Vec3::Y*self.height*rise;
        (start,tip,dir)
    }

    fn wood(&self,out:&mut Batch) {
        let r=self.radius;
        for i in 0..14 {
            let t=i as f32/14.;
            let u=(i+1) as f32/14.;
            let radius=|v:f32|r*(1.-0.91*v+0.49*(1.-v*8.).max(0.));
            let a=if i==0 {self.base-Vec3::Y*0.17} else {self.spine(t)};
            let color=if self.kind==Birch && self.random(400+i)<0.25 {self.bark*0.41}
                else {self.bark*(0.77+0.23*t)};
            limb(out,a,self.spine(u),radius(t),radius(u),color);
        }
        for i in 0..5 {
            let a=TAU*i as f32/5.+self.prop.tint;
            let end=self.base+Vec3::new(a.cos(),-0.24,a.sin())*r*2.4;
            limb(out,self.spine(0.083),end,r*0.61,r*0.12,self.bark*0.8);
        }
        for i in 0..self.count {
            let (a,b,dir)=self.fork(i);
            let middle=a.lerp(b,0.48)+dir.cross(Vec3::Y)*(self.random(500+i as u64)-0.5)*0.24
                -Vec3::Y*0.065;
            let scale=r*if self.kind==Fern {0.16} else {0.38};
            limb(out,a,middle,scale,scale*0.56,self.bark);
            limb(out,middle,b,scale*0.56,0.009,self.bark*1.14);
            if matches!(self.kind,Oak|Banyan|Birch|Willow) {
                let split=middle+(b-middle)*0.66+dir.cross(Vec3::Y)*0.32+Vec3::Y*0.15;
                limb(out,middle,split,scale*0.43,0.007,self.bark);
            }
            if self.kind==Banyan && i%4==0 {
                limb(out,b,b-Vec3::Y*self.height*0.39,0.022,0.005,self.bark*0.66);
            }
        }
    }

    fn shade(&self,out:&mut Cards,near:bool,desert:bool) {
        for i in 0..self.count {
            let (a,b,dir)=self.fork(i);
            let t=i as f32/self.count as f32;
            let side=dir.cross(Vec3::Y);
            let seed=self.random(621+i as u64);
            let size=self.prop.size*(0.87+0.34*seed)*if desert {0.76} else {1.};
            let pigment=if desert {self.leaves.lerp(Vec3::new(0.62,0.53,0.17),0.53)} else {self.leaves};
            let color=pigment*(0.67+0.54*t+0.16*seed);
            let tile=self.kind as usize*4+(seed*4.) as usize;
            let (root,axis,width)=match self.kind {
                Pine=>(a,(b-a)*1.54+Vec3::Y*(t*0.56-0.18),0.99-0.59*t),
                Fern=>(a,(b-a)*1.65+dir*0.42-Vec3::Y*0.43,0.47),
                Willow=>(b,dir*0.24-Vec3::Y*size*(1.14+seed),0.57),
                _=>(a.lerp(b,0.41),(b-a)*0.63+Vec3::Y*0.66*size+dir*0.37*size,
                    if self.kind==Birch {0.74} else {1.03}),
            };
            let w=width*size;
            out.card(tile,root,axis,side*w*if near {1.} else {1.28},color);
            if near {
                let up=if self.kind==Willow {Vec3::Y*size*0.84} else {axis*0.83+side*0.44*size};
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

pub fn trunk(out:&mut Batch,prop:terrain::Prop,earth:&terrain::Earth,desert:bool) {
    Tree::new(prop,earth,desert).wood(out);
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

fn canopy(key:(i32,i32),control:&direct::Control,near:bool)->Cards {
    let mut out=Cards::default();
    for prop in LAND.props(key.0,key.1) {
        if !prop.rock && !control.removed.contains(&prop.id()) {
            Tree::new(prop,&control.earth,control.water.desert).shade(&mut out,near,control.water.desert);
        }
    }
    out
}

#[derive(Default)]
pub struct Cache {
    material:Option<Handle<StandardMaterial>>,
    // Key by parent entity: retirement also removes its foliage child.
    live:BTreeMap<Entity,(bool,bool,Option<Entity>)>,
}

fn leaf_material(images:&mut Assets<Image>)->StandardMaterial {
    StandardMaterial {
        base_color_texture:Some(images.add(foliage::texture(crate::profile::SEED))),alpha_mode:AlphaMode::Mask(0.38),
        cull_mode:None,double_sided:true,perceptual_roughness:0.87,
        emissive:LinearRgba::rgb(0.018,0.031,0.009),..default()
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
        tree.wood(&mut wood);
        tree.shade(&mut leaves,true,false);
    }
    for z in -55..=8 {
        for x in -12..=12 {
            for (i,j) in [(0,0),(0,1),(1,0),(1,0),(0,1),(1,1)] {
                let (u,v)=((x+i) as f32,(z+j) as f32);
                let tint=LAND.noise(u,v,2.8,82);
                let p=Vec3::new(u,0.,v);
                wood.vertex(p,Vec3::Y,Vec3::new(0.24,0.46,0.086).lerp(Vec3::new(0.67,0.79,0.58),tint*0.32+(-v/65.).max(0.)));
            }
        }
    }
    commands.spawn((Mesh3d(meshes.add(wood.mesh())),MeshMaterial3d(materials.add(StandardMaterial{
        cull_mode:None,perceptual_roughness:0.92,..default()})),Transform::default()));
    let mesh=leaves.batch.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,leaves.uv);
    commands.spawn((Mesh3d(meshes.add(mesh)),MeshMaterial3d(materials.add(leaf_material(&mut images))),Transform::default()));
    commands.spawn((DirectionalLight{illuminance:15500.,shadows_enabled:true,..default()},
        Transform::from_xyz(5.,9.,4.).looking_at(Vec3::ZERO,Vec3::Y)));
    commands.spawn((Camera3d::default(),Projection::Orthographic(OrthographicProjection{
        scaling_mode:ScalingMode::FixedVertical{viewport_height:9.1},..OrthographicProjection::default_3d()}),
        Transform::from_xyz(0.,7.4,23.).looking_at(Vec3::Y*2.65,Vec3::Y)));
}

pub fn stream(chunks:Res<landscape::Chunks>,control:Res<direct::Control>,rig:Res<CameraRig>,
    mut commands:Commands,mut cache:Local<Cache>,mut meshes:ResMut<Assets<Mesh>>,
    (mut materials,mut images):(ResMut<Assets<StandardMaterial>>,ResMut<Assets<Image>>)) {
    let (x,z)=terrain::chunk(rig.target.x,rig.target.z);
    let desert=control.water.desert;
    let material=cache.material.get_or_insert_with(||materials.add(leaf_material(&mut images))).clone();
    cache.live.retain(|id,_|chunks.live.values().any(|v|v==id));
    for (&key,&parent) in &chunks.live {
        let near=(key.0-x).abs().max((key.1-z).abs())<=1;
        if let Some(&(last,dry,child))=cache.live.get(&parent) {
            if (near,desert)==(last,dry) {continue;}
            if let Some(id)=child {commands.entity(id).despawn();}
        }
        let cards=canopy(key,&control,near);
        let child=if cards.uv.is_empty() {None} else {
            let mesh=cards.batch.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,cards.uv);
            Some(commands.spawn((Mesh3d(meshes.add(mesh)),MeshMaterial3d(material.clone()),
                Transform::default(),ChildOf(parent),Name::new("Canopy"))).id())
        };
        cache.live.insert(parent,(near,desert,child));
    }
}

// Use wall time rather than clamped simulation time. These measurements
// include the virtual display and software renderer when run in CI.
pub fn frame_cost(rig:Res<CameraRig>,mut last:Local<Option<std::time::Instant>>) {
    let now=std::time::Instant::now();
    if let Some(before)=last.replace(now) {
        let key=terrain::chunk(rig.target.x,rig.target.z);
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(near.uv.len(),far.uv.len()*3);
        assert_eq!(near.uv,canopy(key,&c,true).uv);
        assert_eq!(near.batch.mesh().count_vertices(),near.uv.len());
        for prop in LAND.props(key.0,key.1) {c.removed.insert(prop.id());}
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
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(CameraRig{target:Vec3::ZERO,distance:19.})
            .add_systems(Update,(landscape::stream,stream).chain());
        app.update();
        let parent=app.world().resource::<landscape::Chunks>().live[&(-1,0)];
        let child=app.world().get::<Children>(parent).unwrap()[0];
        let material=app.world().get::<MeshMaterial3d<StandardMaterial>>(child).unwrap().0.clone();
        app.world_mut().resource_mut::<CameraRig>().target.x=16.;
        app.update();
        let far=app.world().get::<Children>(parent).unwrap()[0];
        assert_ne!(child,far);
        assert!(app.world().get_entity(child).is_err());
        assert_eq!(app.world().get::<MeshMaterial3d<StandardMaterial>>(far).unwrap().0,material);
        app.world_mut().resource_mut::<CameraRig>().target.x=32.;
        app.update();
        assert!(app.world().get_entity(far).is_err());
        assert_eq!(app.world().resource::<Assets<Image>>().len(),1);
    }
}
