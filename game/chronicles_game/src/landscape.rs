//! Build one batched landscape mesh per chunk. Gameplay samples terrain
//! independently so a missing or retired render entity cannot change a route.
use super::*;
use terrain::{LAND,SIDE,WATER,Biome,smooth};
use bevy::render::render_resource::PrimitiveTopology;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

#[derive(Default)]
struct Batch {
    positions:Vec<[f32;3]>,
    normals:Vec<[f32;3]>,
    colors:Vec<[f32;4]>,
}

impl Batch {
    fn vertex(&mut self,p:Vec3,n:Vec3,c:Vec3) {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.colors.push(c.extend(1.).to_array());
    }
    fn tri(&mut self,a:Vec3,b:Vec3,c:Vec3,color:Vec3) {
        let n=(b-a).cross(c-a).normalize_or_zero();
        for p in [a,b,c] {self.vertex(p,n,color);}
    }
    fn mesh(self)->Mesh {
        Mesh::new(PrimitiveTopology::TriangleList,default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION,self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL,self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR,self.colors)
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

    fn feature(&mut self,prop:terrain::Prop,earth:&terrain::Earth) {
        let x=scene_units(prop.x);
        let z=scene_units(prop.z);
        let p=Vec3::new(x,earth.height(x,z),z);
        let s=prop.size;
        let t=prop.tint;
        if prop.rock {
            let stone=Vec3::new(0.24,0.24,0.21)*(0.68+0.4*t);
            self.crown(p,0.58*s,0.75*s,stone,t);
            self.crown(p+Vec3::new(0.32,0.,0.22)*s,0.34*s,0.37*s,stone*1.2,t+1.);
            return;
        }
        let bark=Vec3::new(0.16,0.077,0.034);
        let rim=|i:usize| {
            let angle=TAU*(i%6) as f32/6.;
            Vec3::new(angle.cos(),0.,angle.sin())*s
        };
        for i in 0..6 {
            let bottom=|d|p+rim(d)*0.17-Vec3::Y*0.26;
            let top=|d|p+rim(d)*0.082+Vec3::Y*2.5*s;
            self.tri(bottom(i),top(i),bottom(i+1),bark);
            self.tri(top(i),top(i+1),bottom(i+1),bark);
        }
        let leaf=Vec3::new(0.043,0.17,0.085).lerp(Vec3::new(0.27,0.36,0.067),t);
        if t<0.51 {
            for layer in 0..4 {
                let y=layer as f32;
                self.crown(p+Vec3::Y*(1.32+y*0.65)*s,(1.18-y*0.19)*s,
                    1.65*s,leaf*(0.61+0.21*y),t+y);
            }
        } else {
            for i in 0..5 {
                let a=i as f32*2.4+t;
                let centre=p+Vec3::new(0.68*a.cos(),1.98+0.27*i as f32,0.68*a.sin())*s;
                self.crown(centre,1.05*s,1.17*s,leaf*(0.63+0.165*i as f32),a);
            }
        }
    }

    fn grass(&mut self,x:i32,z:i32,earth:&terrain::Earth) {
        let u=x as f32+LAND.hash(x,z,31);
        let v=z as f32+LAND.hash(x,z,32);
        let y=earth.height(u,v);
        if y<WATER || LAND.path(u,v)<0.95 || u.hypot(v)<2. {return;}
        let base=Vec3::new(u,y-0.025,v);
        let tint=LAND.hash(x,z,35);
        let c=Vec3::new(0.11,0.29,0.046).lerp(Vec3::new(0.49,0.45,0.106),tint);
        for i in 0..5 {
            let a=tint*TAU+i as f32*2.4;
            let d=Vec3::new(a.sin(),0.,a.cos());
            let root=base+d*0.057;
            let point=root+d*0.095+Vec3::Y*(0.105+0.032*i as f32);
            let edge=d.cross(Vec3::Y)*0.026;
            self.tri(root-edge,point,root+edge,c);
        }
        if tint>0.87 {
            self.crown(base+Vec3::Y*0.149,0.061,0.038,Vec3::new(0.95,0.64,0.13),tint);
        }
    }
}

fn ground(x:i32,z:i32,earth:&terrain::Earth)->(Vec3,Vec3,Vec3) {
    let h=earth.vertex(x,z);
    let n=Vec3::new(earth.vertex(x-1,z)-earth.vertex(x+1,z),2.,
        earth.vertex(x,z-1)-earth.vertex(x,z+1)).normalize();
    let u=x as f32;
    let v=z as f32;
    let grass=match LAND.biome(u,v,h) {
        Biome::Bank=>Vec3::new(0.45,0.36,0.19),
        Biome::Grass=>Vec3::new(0.205,0.321,0.084),
        Biome::Grove=>Vec3::new(0.066,0.202,0.075),
        Biome::Ridge=>Vec3::new(0.225,0.266,0.195),
    };
    let trail=LAND.path(u,v).min((u.hypot(v)-1.5).max(0.));
    let path=Vec3::new(0.475,0.323,0.17);
    let color=path.lerp(grass,smooth((trail-0.22)/0.88));
    let color=color.lerp(Vec3::new(0.34,0.35,0.31),smooth((0.89-n.y)*5.));
    let color=if earth.steps(x,z)!=0 {Vec3::new(0.35,0.176,0.075)} else {color};
    let light=0.71+0.28*LAND.noise(u,v,3.6,23)+0.16*LAND.hash(x,z,24);
    (Vec3::new(u,h,v),n,color*light)
}

fn build(cx:i32,cz:i32,paving:&terrain::Paving,removed:&gathering::Sites,earth:&terrain::Earth)->Batch {
    let mut m=Batch::default();
    let mut grid=Vec::new();
    for j in 0..=SIDE {
        for i in 0..=SIDE {grid.push(ground(cx*SIDE+i,cz*SIDE+j,earth));}
    }
    let stride=(SIDE+1) as usize;
    for j in 0..SIDE {
        for i in 0..SIDE {
            let k=j as usize*stride+i as usize;
            let indices=[k,k+stride,k+1,k+1,k+stride,k+1+stride];
            let x=cx*SIDE+i;
            let z=cz*SIDE+j;
            let paved=paving.0.contains(&(x,z));
            for idx in indices {
                let (p,n,c)=grid[idx];
                let tint=Vec3::new(0.34,0.32,0.27)*(0.8+0.39*LAND.hash(x,z,71));
                m.vertex(p,n,if paved {tint} else {c});
            }
            if !terrain::dry(x,z) {
                for idx in indices {
                    let (mut p,_,_)=grid[idx];
                    let depth=smooth((WATER-p.y)*2.4);
                    let water=Vec3::new(0.086,0.42,0.37).lerp(Vec3::new(0.024,0.18,0.245),depth);
                    p.y=WATER;
                    m.vertex(p,Vec3::Y,water*(0.94+0.12*(p.x*2.8+p.z*0.8).sin()));
                }
            }
            if !paved && LAND.hash(x,z,30)>0.48 {m.grass(x,z,earth);}
        }
    }
    for prop in LAND.props(cx,cz) {
        if !removed.contains(&prop.id()) {m.feature(prop,earth);}
    }
    m
}

#[derive(Resource,Default)]
pub struct Chunks {
    earth:terrain::Earth,
    paving:terrain::Paving,
    removed:gathering::Sites,
    live:BTreeMap<(i32,i32),Entity>,
    material:Option<Handle<StandardMaterial>>,
}

pub fn stream(control:Res<direct::Control>,mut commands:Commands,mut chunks:ResMut<Chunks>,rig:Res<CameraRig>,
    mut meshes:ResMut<Assets<Mesh>>,mut materials:ResMut<Assets<StandardMaterial>>) {
    let (x,z)=terrain::chunk(rig.target.x,rig.target.z);
    if chunks.earth!=control.earth || chunks.paving!=control.paving || chunks.removed!=control.removed {
        let dirty:std::collections::BTreeSet<_>=chunks.paving.0.symmetric_difference(&control.paving.0)
            .map(|&(a,b)|(a.div_euclid(SIDE),b.div_euclid(SIDE)))
            .chain(chunks.earth.dirty(&control.earth))
            .chain(chunks.removed.symmetric_difference(&control.removed).copied().map(gathering::chunk))
            .collect();
        for key in dirty {
            if let Some(entity)=chunks.live.remove(&key) {commands.entity(entity).despawn();}
        }
        chunks.earth=control.earth.clone();
        chunks.paving=control.paving.clone();
        chunks.removed=control.removed.clone();
    }
    let material=chunks.material.get_or_insert_with(||materials.add(StandardMaterial{
        perceptual_roughness:0.91,double_sided:true,cull_mode:None,..default()
    })).clone();
    chunks.live.retain(|&(i,j),entity|{
        if (i-x).abs().max((j-z).abs())<=2 {return true;}
        commands.entity(*entity).despawn();
        false
    });
    for i in x-2..=x+2 {
        for j in z-2..=z+2 {
            chunks.live.entry((i,j)).or_insert_with(||commands.spawn((
                Mesh3d(meshes.add(build(i,j,&control.paving,&control.removed,&control.earth).mesh())),MeshMaterial3d(material.clone()),
                Transform::default(),Name::new(format!("Region {i} {j}"))
            )).id());
        }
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
            .init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>()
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
    fn harvest_refreshes_just_one_batch_and_survives_eviction() {
        let mut app=App::new();
        app.init_resource::<Chunks>().init_resource::<direct::Control>()
            .init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>()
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
        app.world_mut().resource_mut::<CameraRig>().target.x=-39.;
        app.update();
        assert!(!app.world().resource::<Chunks>().live.contains_key(&key));
        app.world_mut().resource_mut::<CameraRig>().target.x=0.;
        app.update();
        assert_eq!(count(&app),cleared);
    }

    #[test]
    fn rebuilding_after_eviction_preserves_geometry_and_colours() {
        let a=build(-1,0,&default(),&default(),&default());
        let _neighbor=build(0,0,&default(),&default(),&default());
        let b=build(-1,0,&default(),&default(),&default());
        assert_eq!(a.positions,b.positions);
        assert_eq!(a.colors,b.colors);
        assert_eq!(a.positions.len(),a.normals.len());
        assert!(a.positions.iter().flatten().all(|n|n.is_finite()));
    }
}
