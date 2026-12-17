//! Build one batched landscape mesh per chunk. Gameplay samples terrain
//! independently so a missing or retired render entity cannot change a route.
use super::*;
use terrain::{LAND,SIDE,WATER,Biome,smooth};
use bevy::render::render_resource::PrimitiveTopology;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

#[derive(Default)]
pub(super) struct Batch {
    positions:Vec<[f32;3]>,
    normals:Vec<[f32;3]>,
    colors:Vec<[f32;4]>,
}

impl Batch {
    pub(super) fn vertex(&mut self,p:Vec3,n:Vec3,c:Vec3) {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.colors.push(c.extend(1.).to_array());
    }
    fn tri(&mut self,a:Vec3,b:Vec3,c:Vec3,color:Vec3) {
        let n=(b-a).cross(c-a).normalize_or_zero();
        for p in [a,b,c] {self.vertex(p,n,color);}
    }
    pub(super) fn mesh(self)->Mesh {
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

    fn feature(&mut self,prop:terrain::Prop,earth:&terrain::Earth,desert:bool) {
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
        vegetation::trunk(self,prop,earth,desert);
    }

    fn grass(&mut self,x:i32,z:i32,earth:&terrain::Earth) {
        let patch=LAND.noise(x as f32,z as f32,4.2,101);
        let meadow=LAND.noise(x as f32,z as f32,3.5,111);
        for clump in 0..(3+(patch*7.) as u64) {
            let u=x as f32+LAND.hash(x,z,131+clump*3);
            let v=z as f32+LAND.hash(x,z,132+clump*3);
            let y=earth.height(u,v);
            if y<WATER || LAND.path(u,v)<0.93 || u.hypot(v)<2. || earth.steps(x,z)!=0 {continue;}
            let base=Vec3::new(u,y-0.017,v);
            let tint=LAND.hash(x,z,133+clump*3);
            let c=Vec3::new(0.065,0.29,0.094).lerp(Vec3::new(0.51,0.72,0.105),0.54*tint+0.46*patch);
            for i in 0..6 {
                let a=tint*TAU+i as f32*2.4;
                let d=Vec3::new(a.sin(),0.,a.cos());
                let root=base+d*0.064;
                let point=root+d*(0.065+0.083*tint)+Vec3::Y*(0.068+0.019*i as f32+0.07*patch);
                let edge=d.cross(Vec3::Y)*0.019;
                for (p,factor) in [(root-edge,0.48),(point,1.22),(root+edge,0.48)] {
                    self.vertex(p,(Vec3::Y+d*0.33).normalize(),c*factor);
                }
            }
            if meadow>0.59 && tint>0.58 {
                let center=base+Vec3::Y*(0.18+0.15*tint);
                self.tri(base-Vec3::X*0.009,center,base+Vec3::X*0.009,c);
                let petal=if meadow>0.75 {Vec3::new(1.,0.95,0.81)} else {Vec3::new(1.,0.51,0.025)};
                for j in 0..6 {
                    let a=j as f32*TAU/6.+patch;
                    let d=Vec3::new(a.cos(),0.,a.sin());
                    let edge=d.cross(Vec3::Y)*0.032;
                    let tip=center+d*0.087+Vec3::Y*0.038;
                    for p in [center,tip-edge,tip+edge] {self.vertex(p,Vec3::Y,petal);}
                }
                self.crown(center,0.03,0.026,Vec3::new(0.9,0.26,0.012),tint);
            }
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
        Biome::Grass=>Vec3::new(0.233,0.49,0.092),
        Biome::Grove=>Vec3::new(0.055,0.27,0.101),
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

fn build(cx:i32,cz:i32,paving:&terrain::Paving,removed:&gathering::Sites,earth:&terrain::Earth,desert:bool)->Batch {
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
            if !paved && !desert && LAND.hash(x,z,30)>0.11 {m.grass(x,z,earth);}
        }
    }
    for prop in LAND.props(cx,cz) {
        if !removed.contains(&prop.id()) {m.feature(prop,earth,desert);}
    }
    m
}

#[derive(Resource,Default)]
pub struct Chunks {
    desert:bool,
    earth:terrain::Earth,
    paving:terrain::Paving,
    removed:gathering::Sites,
    pub(super) live:BTreeMap<(i32,i32),Entity>,
    material:Option<Handle<StandardMaterial>>,
}

pub fn stream(control:Res<direct::Control>,mut commands:Commands,mut chunks:ResMut<Chunks>,rig:Res<CameraRig>,
    mut meshes:ResMut<Assets<Mesh>>,mut materials:ResMut<Assets<StandardMaterial>>) {
    let (x,z)=terrain::chunk(rig.target.x,rig.target.z);
    if chunks.desert!=control.water.desert {
        for entity in chunks.live.values() {commands.entity(*entity).despawn();}
        chunks.live.clear();
        chunks.desert=control.water.desert;
    }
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
                Mesh3d(meshes.add(build(i,j,&control.paving,&control.removed,&control.earth,control.water.desert).mesh())),MeshMaterial3d(material.clone()),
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
        let a=build(-1,0,&default(),&default(),&default(),false);
        let _neighbor=build(0,0,&default(),&default(),&default(),false);
        let b=build(-1,0,&default(),&default(),&default(),false);
        assert_eq!(a.positions,b.positions);
        assert_eq!(a.colors,b.colors);
        assert_eq!(a.positions.len(),a.normals.len());
        assert!(a.positions.iter().flatten().all(|n|n.is_finite()));
    }
}
