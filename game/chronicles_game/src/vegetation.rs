//! Shared alpha-cutout atlas. A tree is derived from the original resource
//! anchor, never from a render entity, load order or the current water level.
use super::*;
use landscape::Batch;
use terrain::{Biome, LAND};
use std::f32::consts::TAU;
use std::collections::BTreeMap;

fn texture() -> Image {
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    Image::from_buffer(
        include_bytes!("../assets/vegetation/bough.png"),
        ImageType::Extension("png"), CompressedImageFormats::NONE, true,
        ImageSampler::linear(), default(),
    ).expect("embedded RGBA foliage")
}

struct Tree {
    base: Vec3,
    prop: terrain::Prop,
    height: f32,
    spread: f32,
    leaves: Vec3,
    count: usize,
}

impl Tree {
    fn new(prop:terrain::Prop,earth:&terrain::Earth)->Self {
        let (x,z)=(scene_units(prop.x),scene_units(prop.z));
        let base=Vec3::new(x,earth.height(x,z),z);
        let (h,r,leaves,count)=match LAND.biome(x,z,LAND.height(x,z)) {
            Biome::Bank=>(3.25,1.55,Vec3::new(0.51,1.04,0.89),10),
            Biome::Grass=>(3.35,1.62,Vec3::new(0.94,1.04,0.65),9),
            Biome::Grove=>(4.3,1.54,Vec3::new(0.48,0.88,0.65),12),
            Biome::Ridge=>(3.8,1.06,Vec3::new(0.55,0.84,0.98),10),
        };
        Self{base,prop,height:h*prop.size,spread:r*prop.size,
            leaves:leaves*(0.72+0.48*prop.tint),count}
    }

    fn random(&self,salt:u64)->f32 {LAND.hash(self.prop.x,self.prop.z,salt)}

    fn spine(&self,t:f32)->Vec3 {
        let a=TAU*self.random(100);
        self.base+Vec3::Y*self.height*t
            +Vec3::new(a.cos(),0.,a.sin())*(0.21*t+0.09*(t*6.).sin())*self.prop.size
    }

    // The same attachment points drive the woody mesh and both leaf LODs.
    fn fork(&self,i:usize)->(Vec3,Vec3,Vec3) {
        let t=i as f32/self.count as f32;
        let angle=self.prop.tint*TAU+i as f32*2.39996+self.random(200+i as u64)*0.36;
        let radial=Vec3::new(angle.cos(),0.,angle.sin());
        let start=self.spine(0.34+0.53*t);
        let reach=self.spread*(0.52+0.25*self.random(310+i as u64))*(1.-0.49*t*t);
        let tip=start+radial*reach+Vec3::Y*self.height*(0.074+0.10*self.random(420+i as u64));
        (start,tip,radial)
    }

    fn wood(&self,out:&mut Batch) {
        let size=self.prop.size;
        let bark=Vec3::new(0.145,0.077,0.036)*(0.78+0.38*self.prop.tint);
        for (a,b,r,s) in [(-0.08,0.08,0.245,0.15),(0.08,0.34,0.15,0.116),
            (0.34,0.6,0.116,0.083),(0.6,0.83,0.083,0.045),(0.83,0.97,0.045,0.012)] {
            limb(out,self.spine(a),self.spine(b),r*size,s*size,bark);
        }
        for i in 0..self.count {
            let (a,b,radial)=self.fork(i);
            let middle=a.lerp(b,0.54)-Vec3::Y*0.09*size;
            limb(out,a,middle,0.059*size,0.037*size,bark);
            limb(out,middle,b,0.037*size,0.009*size,bark);
            let split=middle+(b-middle)*0.65+radial.cross(Vec3::Y)*0.25*size;
            limb(out,middle,split,0.027*size,0.006*size,bark);
        }
    }

    fn shade(&self,out:&mut Cards,near:bool,desert:bool) {
        let tint=if desert {Vec3::new(1.22,0.86,0.54)} else {self.leaves};
        for i in 0..self.count {
            let (a,b,dir)=self.fork(i);
            let side=dir.cross(Vec3::Y);
            let t=i as f32/self.count as f32;
            let size=self.prop.size*(0.92+0.27*self.random(580+i as u64))
                *if desert {0.76} else {1.0};
            let light=tint*(0.64+0.55*t);
            let anchor=a.lerp(b,0.31)-Vec3::Y*0.072*self.prop.size;
            let length=if near {1.18} else {1.41};
            out.card(anchor,(dir*0.86+Vec3::Y*(0.53+0.35*t))*size*length,
                side*size*0.71*length,light);
            if near {
                out.card(anchor,(dir*0.58+side*0.53+Vec3::Y*0.84)*size,
                    (side-dir*0.66+Vec3::Y*0.24)*0.57*size,light*1.09);
                if !desert {
                    out.card(b-dir*0.34*size,(dir*0.66-side*0.52+Vec3::Y*0.39)*size,
                        (side+Vec3::Y*0.44)*0.64*size,light*0.87);
                }
            }
        }
    }
}

fn limb(out:&mut Batch,a:Vec3,b:Vec3,r:f32,s:f32,color:Vec3) {
    let axis=(b-a).normalize();
    let u=axis.any_orthonormal_vector();
    let v=axis.cross(u);
    let ring=|i:usize| {
        let angle=TAU*(i%7) as f32/7.;
        u*angle.cos()+v*angle.sin()
    };
    for i in 0..7 {
        for (j,upper) in [(i,false),(i+1,false),(i,true),(i,true),(i+1,false),(i+1,true)] {
            let n=ring(j);
            let p=if upper {b+n*s} else {a+n*r};
            let stripe=0.77+0.09*((j%7)*3%5) as f32;
            out.vertex(p,n,color*stripe*if upper {1.08} else {0.90});
        }
    }
}

pub fn trunk(out:&mut Batch,prop:terrain::Prop,earth:&terrain::Earth) {
    Tree::new(prop,earth).wood(out);
}

#[derive(Default)]
struct Cards {
    batch:Batch,
    uv:Vec<[f32;2]>,
}

impl Cards {
    fn card(&mut self,root:Vec3,up:Vec3,half:Vec3,color:Vec3) {
        let n=up.cross(half).normalize();
        let n=if n.y<0. {-n} else {n};
        for (u,v) in [(0.,0.),(0.,1.),(1.,0.),(1.,0.),(0.,1.),(1.,1.)] {
            let p=root+up*v+half*(2.*u-1.);
            self.batch.vertex(p,n,color*(0.68+0.44*v));
            self.uv.push([u,1.-v]);
        }
    }
}

fn canopy(key:(i32,i32),control:&direct::Control,near:bool)->Cards {
    let mut out=Cards::default();
    for prop in LAND.props(key.0,key.1) {
        if !prop.rock && !control.removed.contains(&prop.id()) {
            Tree::new(prop,&control.earth).shade(&mut out,near,control.water.desert);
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

pub fn stream(chunks:Res<landscape::Chunks>,control:Res<direct::Control>,rig:Res<CameraRig>,
    mut commands:Commands,mut cache:Local<Cache>,mut meshes:ResMut<Assets<Mesh>>,
    (mut materials,mut images):(ResMut<Assets<StandardMaterial>>,ResMut<Assets<Image>>)) {
    let (x,z)=terrain::chunk(rig.target.x,rig.target.z);
    let desert=control.water.desert;
    let material=cache.material.get_or_insert_with(||materials.add(StandardMaterial {
        base_color_texture:Some(images.add(texture())),alpha_mode:AlphaMode::Mask(0.42),
        cull_mode:None,double_sided:true,perceptual_roughness:0.87,
        emissive:LinearRgba::rgb(0.018,0.031,0.009),..default()
    })).clone();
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
    fn png_has_open_gaps_and_opaque_leaves() {
        let image=texture();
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
        assert_eq!(dry.uv.len()*3,a.uv.len()*2);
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
