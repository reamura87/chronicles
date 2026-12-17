//! Low-poly tailoring. All coordinates use metres, feet at zero, front +Z.
//! Each articulated piece is a single vertex-coloured mesh. Rings follow
//! the silhouette rather than scaling primitive capsules.
use super::*;
use bevy::render::render_resource::PrimitiveTopology;
use profile::Profile;
use std::f32::consts::TAU;

#[derive(Default)]
struct Paint {
    xyz: Vec<[f32;3]>,
    normals: Vec<[f32;3]>,
    colors: Vec<[f32;4]>,
}

type Row = (f32,f32,f32,f32,f32); // height, half width, depth, x, z
fn tone(rgb: u32) -> Vec3 {
    let channel = |shift: u32| (((rgb >> shift) & 255) as f32 / 255.).powf(2.2);
    Vec3::new(channel(16),channel(8),channel(0))
}

impl Paint {
    fn triangle(&mut self, pts: [Vec3;3], tint: Vec3) {
        let n = (pts[1]-pts[0]).cross(pts[2]-pts[0]).normalize_or_zero();
        if n == Vec3::ZERO { return; }
        for p in pts {
            self.xyz.push(p.to_array());
            self.normals.push(n.to_array());
            self.colors.push(tint.extend(1.).to_array());
        }
    }

    fn bands(&mut self, rows: &[Row], color: Vec3, count: usize) {
        let point = |(y,w,d,x,z):Row,i:usize| {
            let a = TAU * (i%count) as f32 / count as f32;
            Vec3::new(x+w*a.sin(),y,z+d*a.cos())
        };
        for i in 0..count {
            let c = color * (1. - 0.015*((i*7)%3) as f32);
            for (row,pair) in rows.windows(2).enumerate() {
                let (a,b)=(point(pair[0],i),point(pair[0],i+1));
                let (d,e)=(point(pair[1],i),point(pair[1],i+1));
                // Smooth across neighbouring facets, retaining a little of the
                // cut plane and a darker painted underside on each piece.
                let start=self.xyz.len();
                self.triangle([a,b,d],c);
                self.triangle([d,b,e],c);
                for j in start..self.xyz.len() {
                    let p=Vec3::from(self.xyz[j]);
                    let k=if p.y==a.y {row} else {row+1};
                    let side=if p==a || p==d {i} else {i+1};
                    let tangent=point(rows[k],side+1)-point(rows[k],side+count-1);
                    let rise=point(rows[(k+1).min(rows.len()-1)],side)-point(rows[k.saturating_sub(1)],side);
                    let n=tangent.cross(rise).normalize_or_zero();
                    let flat=Vec3::from(self.normals[j]);
                    self.normals[j]=flat.lerp(n,0.84).normalize_or_zero().to_array();
                    let shade=0.76+0.24*k as f32/(rows.len()-1) as f32;
                    self.colors[j]=(c*shade).extend(1.).to_array();
                }
            }
            let bottom=rows[0];
            let top=rows[rows.len()-1];
            self.triangle([Vec3::new(bottom.3,bottom.0,bottom.4),point(bottom,i+1),point(bottom,i)],c*0.72);
            self.triangle([Vec3::new(top.3,top.0,top.4),point(top,i),point(top,i+1)],c);
        }
    }

    fn oval(&mut self, center: [f32;3], radii: [f32;3], color: Vec3) {
        let [x,y,z]=center;
        let [w,h,d]=radii;
        let rows = [-1.,-0.7,0.,0.7,1.].map(|k:f32| {
            let r=(1.-k*k).sqrt();
            (y+k*h,w*r,d*r,x,z)
        });
        self.bands(&rows,color,10);
    }

    fn ribbon(&mut self, points: &[[f32;3]], width: f32, color: Vec3) {
        for line in points.windows(2) {
            let a=Vec3::from(line[0]);
            let b=Vec3::from(line[1]);
            let side=(b-a).cross(Vec3::Z).normalize_or_zero()*width;
            self.triangle([a-side,a+side,b-side],color);
            self.triangle([a+side,b+side,b-side],color);
        }
    }

    fn finish(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList,default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION,self.xyz)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL,self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR,self.colors)
    }
}

struct Palette {
    skin: Vec3, hair: Vec3, iris: Vec3, coat: Vec3, leather: Vec3, trim: Vec3, shirt: Vec3,
}
impl Palette {
    fn new(p: Profile) -> Self {
        Self {
            skin: tone([0xffdabd,0xe4a77a,0xf1bf9b,0xc98963,0x895338][p.complexion as usize]),
            hair: tone([0x382322,0x9f613d,0x62362c,0x241c24,0x442d24][p.pigment as usize]),
            iris: tone([0x508373,0x91603b,0x638094,0x664131][p.iris as usize]),
            coat: tone([0x406454,0x773738,0x68405a,0x34506b,0x8d6131][p.cloth as usize]),
            leather: tone(0x392933), trim: tone(0xd1a86b), shirt: tone(0xe1d7c4),
        }
    }
}

fn head(m: &mut Paint,p: Profile,c:&Palette) {
    let jaw=0.049+f32::from(p.jaw)*0.002+if p.broad {0.007} else {0.};
    m.bands(&[(1.505,0.025,0.039,0.,0.046),(1.537,jaw,0.074,0.,0.021),
        (1.564,0.077,0.087,0.,0.014),
        (1.593,0.085,0.101,0.,0.003),(1.655,0.089,0.101,0.,0.),
        (1.709,0.078,0.083,0.,-0.008),(1.74,0.04,0.046,0.,-0.008)],c.skin,20);
    let ink=tone(0x291c23);
    for s in [-1.,1.] {
        m.oval([s*0.087,1.596,0.],[0.014,0.026,0.014],c.skin);
        m.oval([s*0.091,1.575,0.006],[0.006,0.008,0.006],c.trim);
        let x=s*0.036;
        // Almond lids, layered irises, catchlights and tapered brows.
        m.oval([x,1.613,0.093],[0.021,0.009,0.008],tone(0xffefdb));
        m.oval([x,1.614,0.100],[0.009,0.009,0.003],ink);
        m.oval([x,1.613,0.102],[0.007,0.007,0.002],c.iris);
        m.oval([x,1.615,0.104],[0.004,0.006,0.001],ink);
        m.oval([x-0.003,1.617,0.105],[0.002,0.002,0.001],Vec3::ONE);
        m.ribbon(&[[s*0.015,1.613,0.102],[x,1.622,0.103],[s*0.053,1.619,0.096],[s*0.060,1.622,0.085]],0.0019,ink);
        m.ribbon(&[[s*0.016,1.635,0.101],[s*0.032,1.639,0.098],[s*0.047,1.640,0.090],[s*0.063,1.635,0.078]],if p.broad {0.0029} else {0.0019},c.hair*0.72);
    }
    m.bands(&[(1.574,0.004,0.004,0.,0.101),(1.578,0.010,0.008,0.,0.102),(1.584,0.009,0.012,0.,0.103),
        (1.617,0.005,0.004,0.,0.101)],c.skin,8);
    m.oval([0.,1.556,0.100],[0.018,0.005,0.003],tone(0xb46659));
    m.ribbon(&[[-0.019,1.558,0.099],[0.,1.557,0.104],[0.019,1.558,0.099]],0.0013,tone(0x723c39));

    // Layered crown, tapered locks and a swept fringe with a side part.
    m.bands(&[(1.658,0.098,0.111,0.,-0.002),(1.70,0.097,0.112,0.,-0.004),
        (1.744,0.072,0.085,0.004,-0.009),(1.762,0.027,0.04,0.007,-0.01)],c.hair,18);
    let bottom = if p.broad {1.53} else if p.style==0 {1.50} else {1.34};
    m.bands(&[(bottom,0.079,0.041,0.,-0.067),(1.57,0.097,0.065,0.,-0.054),
        (1.666,0.099,0.074,0.,-0.041)],c.hair*0.85,16);
    for i in -6_i32..=6 {
        let t=i as f32/6.;
        let x=t*0.088;
        let z=0.105*(1.-t*t*0.80).sqrt();
        let end=if p.broad {1.638} else {1.623}+0.023*(t-0.35).abs()-0.070*t.abs().powi(4) + 0.006*(i%2) as f32;
        let shift=if i<2 {-0.029} else {0.022};
        m.bands(&[(end,0.001,0.002,x+shift,z),(1.684,0.018,0.012,x,z-0.001),
            (1.72,0.019,0.014,x*0.78+0.008,z*0.87),(1.752,0.008,0.01,x*0.38+0.016,z*0.39)],
            c.hair*(1.+0.12*(i%3) as f32),6);
    }
    for s in [-1.,1.] {
        let y=if p.broad {1.59} else if p.style==1 {1.42} else {1.51};
        m.bands(&[(y,0.002,0.003,s*0.092,0.053),(y+0.055,0.015,0.023,s*0.092,0.032),
            (1.65,0.017,0.043,s*0.086,0.018),(1.695,0.012,0.028,s*0.085,0.016)],c.hair,8);
    }
    if !p.broad && p.style==2 {
        m.oval([0.,1.671,-0.118],[0.046,0.042,0.043],c.trim);
        m.bands(&[(1.268,0.017,0.018,0.,-0.194),(1.42,0.059,0.048,0.,-0.176),
            (1.59,0.055,0.05,0.,-0.154),(1.672,0.035,0.035,0.,-0.122)],c.hair,10);
    }
}

fn torso(m:&mut Paint,p:Profile,c:&Palette) {
    let (hip,waist,chest,shoulder)=if p.broad {(0.17,0.146,0.199,0.222)} else {(0.181,0.117,0.161,0.175)};
    m.bands(&[(1.38,0.073,0.067,0.,0.),(1.49,0.055,0.057,0.,0.),(1.56,0.054,0.055,0.,0.)],c.skin,12);
    m.bands(&[(1.04,hip-0.013,0.103,0.,0.),
        (1.094,waist,0.09,0.,0.),(1.205,waist+0.014,0.102,0.,0.),
        (1.317,chest,0.127,0.,0.009),(1.397,shoulder,0.108,0.,0.),
        (1.425,shoulder*0.84,0.091,0.,0.),(1.46,0.075,0.072,0.,0.)],c.coat,16);
    m.bands(&[(1.427,0.107,0.09,0.,0.),(1.477,0.079,0.074,0.,0.)],c.shirt,12);
    m.bands(&[(1.467,0.083,0.078,0.,0.),(1.478,0.082,0.076,0.,0.)],c.trim,12);
    for s in [-1.,1.] {
        m.ribbon(&[[s*0.072,1.452,0.069],[s*0.119,1.392,0.095],
            [s*0.023,1.316,0.142],[s*0.003,1.273,0.133]],0.015,c.leather);
        m.ribbon(&[[s*0.065,1.453,0.079],[s*0.10,1.393,0.108],
            [s*0.014,1.315,0.144]],0.004,c.trim);
        m.ribbon(&[[s*0.126,1.315,0.103],[s*0.079,1.19,0.091],[s*0.08,1.078,0.083]],0.005,c.coat*0.55);
    }
    m.oval([0.,1.40,0.112],[0.024,0.029,0.012],c.trim);
    m.oval([0.,1.4,0.124],[0.014,0.019,0.005],tone(0x28847e));
    for (y,z) in [(1.258,0.122),(1.195,0.106),(1.137,0.101)] {
        m.oval([0.,y,z],[0.009,0.009,0.007],c.trim);
    }
    let belt=waist+0.017;
    m.bands(&[(1.035,belt+0.008,0.113,0.,0.),(1.09,belt,0.101,0.,0.)],c.leather,16);
    m.oval([0.,1.06,0.109],[0.039,0.029,0.008],c.trim);
    m.oval([0.,1.06,0.116],[0.025,0.017,0.004],c.leather);
    // A stitched diamond and double piping on the back read in chase view.
    for s in [-1.,1.] {
        m.ribbon(&[[0.,1.404,-0.11],[s*0.075,1.314,-0.117],[0.,1.208,-0.109]],0.006,c.trim);
        m.ribbon(&[[s*0.116,1.4,-0.098],[s*0.105,1.319,-0.109],[s*0.067,1.092,-0.09]],0.008,c.leather);
    }
    m.oval([0.,1.31,-0.119],[0.023,0.048,0.008],c.trim);
    if p.broad {
        m.bands(&[(0.885,0.177,0.121,0.,-0.004),(0.97,0.184,0.127,0.,-0.005),
            (1.055,belt,0.109,0.,0.)],tone(0x313043),16);
    } else {
        let hem=if p.style==0 {0.674} else {0.61};
        m.bands(&[(hem,0.261,0.228,0.,0.),(0.86,0.21,0.164,0.,0.),
            (0.976,0.187,0.132,0.,-0.007),(1.043,belt,0.11,0.,0.)],tone(0x39384c),20);
        for h in [hem+0.012,hem+0.039] {
            let w=(h-hem)*0.27;
            m.bands(&[(h,0.265-w,0.233-w,0.,0.),(h+0.009,0.263-w,0.231-w,0.,0.)],c.trim,20);
        }
    }
}

fn arm(m:&mut Paint,side:f32,p:Profile,c:&Palette) {
    let s=if p.broad {0.211} else {0.177};
    let x=side*s;
    let e=x+side*0.059;
    let w=if p.broad {0.074} else {0.062};
    m.bands(&[(1.065,w*0.74,w*0.77,e,0.),(1.236,w*0.86,w*0.94,x+side*0.037,0.),
        (1.354,w,w*1.07,x,0.0),(1.403,w*0.85,w*0.9,x,0.0),
        (1.426,w*0.47,w*0.56,x,0.0)],c.shirt,10);
    m.bands(&[(1.292,w*1.04,w*1.06,x+side*0.02,0.),(1.317,w*1.06,w*1.08,x+side*0.015,0.)],c.coat,10);
    m.bands(&[(1.304,w*1.06,w*1.09,x+side*0.017,0.),(1.312,w*1.08,w*1.12,x+side*0.016,0.)],c.trim,10);
    let hand=e+side*0.021;
    m.bands(&[(0.837,0.036,0.039,hand,0.048),(1.01,w*0.85,w*0.87,e+0.014*side,0.012),
        (1.093,w*0.74,w*0.77,e,0.)],c.shirt,10);
    m.bands(&[(0.825,0.04,0.041,hand,0.048),(0.967,0.055,0.055,e+side*0.016,0.024)],c.leather,10);
    m.bands(&[(0.946,0.057,0.057,e+side*0.016,0.025),(0.96,0.058,0.058,e+side*0.016,0.025)],c.trim,10);
    m.oval([hand,0.782,0.059],[0.034,0.086,0.047],c.skin);
    m.oval([hand-side*0.022,0.79,0.098],[0.019,0.045,0.021],c.skin);
}

fn leg(m:&mut Paint,side:f32,p:Profile,c:&Palette,lower:bool) {
    let x=side*0.092;
    let pants=tone(0x313043);
    if !lower {
        let w=if p.broad {0.094} else {0.08};
        m.bands(&[(0.454,0.056,0.064,x,0.012),(0.533,0.065,0.075,x,0.008),
            (0.80,w,if p.broad {0.105} else {0.083},x,0.),(0.94,w*0.82,0.083,x*0.89,-0.008),(0.98,0.067,0.071,x*0.87,-0.008)],
            if p.broad {pants} else {c.skin},12);
        return;
    }
    m.bands(&[(0.105,0.044,0.05,x,0.),(0.327,0.067,0.076,x,-0.009),(0.48,0.056,0.064,x,0.014),
        (0.507,0.051,0.057,x,0.012)],if p.broad {pants} else {c.skin},12);
    m.bands(&[(0.069,0.059,0.078,x,0.),(0.149,0.051,0.059,x,-0.004),
        (318.0 / 1000.0,0.075,0.086,x,-0.009),(0.402,0.071,0.08,x,0.)],c.leather,12);
    for (y,w) in [(0.143,0.06),(0.368,0.08)] {
        m.bands(&[(y,w,w+0.012,x,-0.004),(y+0.023,w,w+0.012,x,-0.004)],c.coat,12);
        m.oval([x+side*w,y+0.012,0.],[0.008,0.012,0.02],c.trim);
    }
    m.bands(&[(0.026,0.066,0.14,x,0.054),(0.069,0.063,0.137,x,0.054),
        (0.105,0.056,0.092,x,0.021),(0.137,0.05,0.059,x,0.)],c.leather,12);
    m.bands(&[(0.,0.068,0.142,x,0.054),(0.031,0.068,0.142,x,0.054)],tone(0x201b21),12);
}

#[derive(Clone,Copy,Component)]
pub enum Part { Body, Arm(f32), Thigh(f32), Shin(f32) }

impl Part {
    fn geometry(self,p:Profile) -> Paint {
        let c=Palette::new(p);
        let mut m=Paint::default();
        match self {
            Self::Body => { torso(&mut m,p,&c); head(&mut m,p,&c); }
            Self::Arm(s)=>arm(&mut m,s,p,&c),
            Self::Thigh(s)=>leg(&mut m,s,p,&c,false),
            Self::Shin(s)=>leg(&mut m,s,p,&c,true),
        }
        m
    }

    fn pose(self,phase:f32,motion:f32,broad:bool) -> Transform {
        let hip=Vec3::Y*0.91;
        let knee=Vec3::new(0.,0.48,0.012);
        let swing=phase.sin()*motion;
        let mut t=Transform::IDENTITY;
        match self {
            Self::Body=>(),
            Self::Arm(s)=>t.rotate_around(Vec3::Y*1.36,Quat::from_rotation_x(s*swing*0.34)),
            Self::Thigh(s)|Self::Shin(s)=>{
                if matches!(self,Self::Shin(_)) {
                    let bend=(phase.cos()*s).max(0.)*0.56*motion;
                    t.rotate_around(knee,Quat::from_rotation_x(bend));
                }
                let stride=if broad {0.41} else {0.31};
                t.rotate_around(hip,Quat::from_rotation_x(-s*swing*stride));
            }
        }
        t.translation.y-=swing*swing*0.062;
        t
    }
}

#[derive(Component)]
pub struct Pose {
    pub facing: f32,
    phase:f32,
    motion:f32,
    previous:Vec3,
    profile:Profile,
}

#[derive(Resource,Default)]
pub struct Cast {
    cached: Option<std::collections::BTreeMap<CharacterId,std::collections::BTreeMap<CharacterId,chronicles_core::KinshipKind>>>,
    profiles: std::collections::BTreeMap<CharacterId,Profile>,
    material: Handle<StandardMaterial>,
}

pub(super) fn populate(mut commands:Commands, session:Res<SimulationSession>, mut cast:ResMut<Cast>,
    mut meshes:ResMut<Assets<Mesh>>, mut materials:ResMut<Assets<StandardMaterial>>,
    roots:Query<(Entity,&ResidentVisual,&Pose)>) {
    let world=session.0.world();
    if cast.cached.as_ref()==Some(&world.parentage) { return; }
    if cast.cached.is_none() {
        cast.material=materials.add(StandardMaterial { perceptual_roughness:0.87,
            cull_mode:None,double_sided:true,..default() });
    }
    cast.cached=Some(world.parentage.clone());
    cast.profiles=profile::generate(world,profile::SEED);
    for resident in &RESIDENTS {
        let id=CharacterId::from(resident.id);
        let Some(&p)=cast.profiles.get(&id) else {continue};
        if let Some((entity,_,old))=roots.iter().find(|(_,r,_)|r.0==id) {
            if old.profile==p {continue;}
            commands.entity(entity).despawn();
        }
        let pos=world.spatial_state(&id).expect("preview resident").position();
        let previous=Vec3::new(scene_units(pos.x),0.,scene_units(pos.z));
        let root=commands.spawn((ResidentVisual(id),Visibility::default(),
            Transform::from_translation(previous).with_scale(Vec3::splat(p.scale())),
            Pose {facing:0.,phase:0.,motion:0.,previous,profile:p})).id();
        for part in [Part::Body,Part::Arm(-1.),Part::Arm(1.),Part::Thigh(-1.),Part::Thigh(1.),
            Part::Shin(-1.),Part::Shin(1.)] {
            commands.spawn((ChildOf(root),part,Mesh3d(meshes.add(part.geometry(p).finish())),
                MeshMaterial3d(cast.material.clone())));
        }
    }
}

pub(super) fn animate(time: Res<Time>,session:Res<SimulationSession>,
    mut roots:Query<(&mut Transform,&mut Pose),Without<Part>>,
    mut pieces:Query<(&ChildOf,&Part,&mut Transform),Without<Pose>>) {
    for (mut t,mut pose) in &mut roots {
        let delta=t.translation-pose.previous;
        pose.previous=t.translation;
        let moved=delta.length();
        if session.0.is_paused() || moved>1.2 {
            pose.motion=0.;
        } else if moved>0.0001 {
            pose.facing=delta.x.atan2(delta.z);
            pose.phase+=moved*TAU/1.42;
            pose.motion=1.;
        } else {
            pose.motion=(pose.motion-time.delta_secs()*7.).max(0.);
        }
        t.rotation=Quat::from_rotation_y(pose.facing);
    }
    for (parent,part,mut t) in &mut pieces {
        if let Ok((_,pose))=roots.get(parent.parent()) {
            *t=part.pose(pose.phase,pose.motion,pose.profile.broad);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn faces_and_clothes_have_finite_geometry_and_grounded_feet() {
        for p in profile::generate(preview_engine(true).world(),profile::SEED).into_values() {
            let mut max_y=0.0_f32;
            let mut min_y=f32::MAX;
            for part in [Part::Body,Part::Arm(1.),Part::Thigh(1.),Part::Shin(1.)] {
                let mesh=part.geometry(p);
                assert_eq!(mesh.xyz.len(),mesh.colors.len());
                assert_eq!(mesh.xyz.len(),mesh.normals.len());
                for point in mesh.xyz {
                    assert!(Vec3::from(point).is_finite());
                    max_y=max_y.max(point[1]);
                    min_y=min_y.min(point[1]);
                }
            }
            assert_eq!(min_y,0.);
            assert!((7.0..7.6).contains(&(max_y/(max_y-1.52))));
        }
    }
}
