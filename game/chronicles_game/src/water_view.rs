//! Render interpolated free surfaces, travelling crests and flow streaks.
//! The mesh is independent of terrain batches. No collision or volume writes.
use super::*;
use hydro::{R,index};
use landscape::Batch;
use std::f32::consts::TAU;

#[derive(Component)]
pub struct Surface;

struct Frame<'a> {
    c:&'a direct::Control,
    alpha:f32,
    time:f32,
}

impl Frame<'_> {
    fn depth(&self,x:i32,z:i32)->f32 {
        let d=self.c.water.at(x,z) as f32;
        let old=self.c.motion.before.get(index(x,z)).map_or(d,|&v|v as f32);
        (old+(d-old)*self.alpha)*0.001
    }

    fn current(&self,x:i32,z:i32)->Vec2 {
        let [u,v]=self.c.motion.flux.get(index(x,z)).copied().unwrap_or_default();
        let [a,b]=self.c.motion.previous_flux.get(index(x,z)).copied().unwrap_or_default();
        Vec2::new(a as f32,b as f32).lerp(Vec2::new(u as f32,v as f32),self.alpha)
    }

    fn sample(&self,x:i32,z:i32)->(Vec3,Vec3,Vec3) {
        let d=self.depth(x,z);
        let bed=self.c.earth.vertex(x,z);
        let p=Vec2::new(x as f32,z as f32);
        let flux=self.current(x,z);
        let speed=(flux.length()/70.).min(1.);
        let dir=flux.normalize_or_zero();
        let phase=2.8*p.dot(dir)-self.time*4.;
        let a=p.x*1.12+p.y*1.75-self.time*1.7;
        let b=p.x*2.23-p.y*0.94+self.time*1.23;
        let wave=(a.sin()+b.sin())*0.009+phase.sin()*0.028*speed;
        let h=if d>0. {bed+d+wave.clamp(-d*0.4,d*0.4)+0.002}
            else {bed-0.055};
        let n=Vec3::new(-0.11*a.cos()-0.15*speed*dir.x*phase.cos(),1.,
            -0.10*b.cos()-0.15*speed*dir.y*phase.cos()).normalize();
        let shallow=Vec3::new(0.095,0.49,0.397);
        let deep=Vec3::new(0.017,0.135,0.205);
        let c=shallow.lerp(deep,(d*2.1).min(1.))
            +Vec3::splat(0.045*(1.+a.cos()*b.sin())+0.19*speed*phase.sin().max(0.));
        (Vec3::new(p.x,h,p.y),n,c)
    }

    // A ribbon follows the simulated velocity across the actual triangle,
    // with tapered ends and a new travel distance each rendered frame.
    fn streak(&self,batch:&mut Batch,x:i32,z:i32,corners:&[(Vec3,Vec3,Vec3);4]) {
        let v=self.current(x,z);
        if v.length_squared()<1. || self.depth(x,z)<0.01 {return;}
        let dir=v.normalize();
        let side=Vec2::new(-dir.y,dir.x);
        let speed=(v.length()/100.).min(1.);
        let seed=terrain::LAND.hash(x,z,107);
        let phase=(seed+self.time*0.95).fract();
        let middle=Vec2::splat(0.5)+dir*(phase-0.5)*0.65+side*(seed-0.5)*0.18;
        let pt=|p:Vec2|{
            let [a,b,c,d]=corners.map(|q|q.0);
            let q=if p.x+p.y<=1. {a+(b-a)*p.x+(c-a)*p.y}
                else {d+(c-d)*(1.-p.x)+(b-d)*(1.-p.y)};
            q+Vec3::Y*0.009
        };
        let width=0.034*(phase*TAU*0.5).sin();
        let tip=dir*(0.115+speed*0.12);
        let color=Vec3::new(0.64,0.97,0.95)*(0.68+0.32*speed);
        for p in [middle-tip,middle+side*width,middle+tip,middle-tip,middle+tip,middle-side*width] {
            batch.vertex(pt(p),Vec3::Y,color);
        }
    }

    fn mesh(&self,center:(i32,i32))->Mesh {
        let mut batch=Batch::default();
        let side=terrain::SIDE;
        for j in center.1-2..=center.1+2 {
            for i in center.0-2..=center.0+2 {
                for z in (j*side).max(-R)..((j+1)*side).min(R) {
                    for x in (i*side).max(-R)..((i+1)*side).min(R) {
                        let points=[(x,z),(x+1,z),(x,z+1),(x+1,z+1)];
                        if points.iter().all(|&(a,b)|self.depth(a,b)<0.0005) {continue;}
                        let corners=points.map(|(a,b)|self.sample(a,b));
                        for k in [0,2,1,1,2,3] {
                            let (p,n,c)=corners[k];
                            batch.vertex(p,n,c);
                        }
                        self.streak(&mut batch,x,z,&corners);
                    }
                }
            }
        }
        // A marked plot retains moisture after the surface drains.
        for z in -R+1..R {
            for x in -R+1..R {
                let Some(stored)=self.c.water.field(x,z) else {continue};
                let (i,j)=terrain::chunk(x as f32,z as f32);
                if (i-center.0).abs().max((j-center.1).abs())>2 {continue;}
                let color=Vec3::new(0.68,0.39,0.09).lerp(Vec3::new(0.16,0.72,0.33),stored as f32/120.);
                let y=self.c.earth.vertex(x,z)+self.depth(x,z);
                let p=Vec3::new(x as f32,y+0.2,z as f32);
                for d in [Vec3::X,Vec3::Z] {
                    for q in [p-0.025*d-Vec3::Y*0.2,p+0.025*d-Vec3::Y*0.2,p+Vec3::Y*0.26,
                        p+Vec3::Y*0.25,p+Vec3::Y*0.13,p+0.22*d+Vec3::Y*0.18] {
                        batch.vertex(q,Vec3::Y,color);
                    }
                }
            }
        }
        batch.mesh()
    }
}

pub fn sample_vertices(c:&direct::Control,alpha:f32)->usize {
    let frame=Frame{c,alpha,time:alpha*TICK_SECONDS};
    std::hint::black_box(frame.mesh((0,0))).count_vertices()
}

pub fn draw(mut commands:Commands,c:Res<direct::Control>,rig:Res<CameraRig>,
    clock:Res<TickAccumulator>,mut meshes:ResMut<Assets<Mesh>>,
    mut materials:ResMut<Assets<StandardMaterial>>,surface:Query<&Mesh3d,With<Surface>>) {
    let alpha=(clock.0/TICK_SECONDS).clamp(0.,1.);
    let frame=Frame{c:&c,alpha,time:((c.water.clock%65536) as f32+alpha)*TICK_SECONDS};
    let mesh=frame.mesh(terrain::chunk(rig.target.x,rig.target.z));
    if let Ok(handle)=surface.single() {
        if let Some(existing)=meshes.get_mut(&handle.0) {*existing=mesh;}
    } else {
        commands.spawn((Surface,Mesh3d(meshes.add(mesh)),MeshMaterial3d(materials.add(StandardMaterial{
            perceptual_roughness:0.24,reflectance:0.48,cull_mode:None,..default()
        })),Transform::default(),bevy::render::view::NoFrustumCulling,Name::new("Water")));
    }
}
