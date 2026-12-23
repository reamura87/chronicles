//! Character surfaces in metres, feet at zero, front +Z. The head and
//! limbs share a skinned mesh. Rigid inserts follow the same pose.
use super::*;
use bevy::render::render_resource::PrimitiveTopology;
use profile::Profile;
use surface::Surface;
use std::f32::consts::{PI,TAU};

// CPU-only mesh preparation. Avoid the fixed clock of --capture-portrait.
pub(super) fn portrait_cost() {
    use std::{hint::black_box,time::Instant};
    let profiles=profile::build(preview_engine(true).world(),profile::SEED,&studio::Edits::default());
    let mut p=profiles[&direct::actor(1)];
    p.style=3;
    let c=Palette::new(p);
    let mut target=Part::Face.geometry(p).finish();
    let rig=face::Face::new(p);
    let measure=|work: &mut dyn FnMut(f32)->usize,label:&str|{
        let vertices=work(0.);
        let mut samples=[0.;7];
        for time in &mut samples {
            let start=Instant::now();
            for i in 0..26 {
                black_box(work((i%13) as f32/12.));
            }
            *time=start.elapsed().as_secs_f64()*1e6/26.;
        }
        samples.sort_by(f64::total_cmp);
        println!("{label}: {vertices} vertices at rest, {:.0} us/update (CPU median)",samples[3]);
    };
    measure(&mut |blink|{
        let mut m=Paint::default();
        rig.skin_at(&mut m,&c,blink);
        face::shape(&mut m,p);
        let n=m.xyz.len();
        face::update_head(&mut target,m,p);
        black_box(&target);
        n
    },"head");
    measure(&mut |blink|{
        let mut m=Paint::default();
        rig.eyes(&mut m,&c,blink);
        face::shape(&mut m,p);
        black_box(m.finish()).count_vertices()
    },"eyes");
    measure(&mut |_|{
        let mut m=Part::Locks.geometry(p);
        black_box(hair_motion::Hair::bind(&mut m,p));
        black_box(m.finish()).count_vertices()
    },"hair setup");
}

#[derive(Default)]
struct Paint {
    blend: Vec<body::Blend>,
    indices: Vec<u32>,
    guides: Vec<face::hair::Strip>,
    uv: Vec<[f32;2]>,
    /// Where each point lies on the face at rest, for the skin alone.
    plain: Vec<[f32;2]>,
    xyz: Vec<[f32;3]>,
    normals: Vec<[f32;3]>,
    colors: Vec<[f32;4]>,
}

fn tone(rgb: u32) -> Vec3 {
    let channel = |shift: u32| (((rgb >> shift) & 255) as f32 / 255.).powf(2.2);
    Vec3::new(channel(16),channel(8),channel(0))
}

impl Paint {

    fn indexed_tangent(v:[f32;3])->[f32;4] {
        let n=Vec3::from(v);
        let t=(Vec3::X-n*n.x).try_normalize().unwrap_or(Vec3::Z);
        t.extend(1.).to_array()
    }

    fn tangents(&self)->Vec<[f32;4]> {
        if !self.indices.is_empty() {
            return self.normals.iter().copied().map(Self::indexed_tangent).collect();
        }
        let mut result=Vec::with_capacity(self.xyz.len());
        for i in (0..self.xyz.len()).step_by(3) {
            let a=Vec3::from(self.xyz[i+1])-Vec3::from(self.xyz[i]);
            let b=Vec3::from(self.xyz[i+2])-Vec3::from(self.xyz[i]);
            let u=Vec2::from(self.uv[i+1])-Vec2::from(self.uv[i]);
            let v=Vec2::from(self.uv[i+2])-Vec2::from(self.uv[i]);
            let determinant=u.perp_dot(v);
            let axis=(a*v.y-b*u.y)*determinant.signum();
            let side=(b*u.x-a*v.x)*determinant.signum();
            for &normal in &self.normals[i..i+3] {
                let n=Vec3::from(normal);
                let t=(axis-n*n.dot(axis)).try_normalize().unwrap_or_else(||n.any_orthonormal_vector());
                let sign=if n.cross(t).dot(side)<0. {-1.} else {1.};
                result.push(t.extend(sign).to_array());
            }
        }
        result
    }

    fn finish(self) -> Mesh {
        let tangents=self.tangents();
        let mut mesh=Mesh::new(PrimitiveTopology::TriangleList,default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT,tangents)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION,self.xyz)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL,self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR,self.colors);
        if !self.plain.is_empty() {mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1,self.plain);}
        if !self.blend.is_empty() {body::attach(&mut mesh,self.blend);}
        if !self.indices.is_empty() {
            mesh.insert_indices(bevy::render::mesh::Indices::U32(self.indices));
        }
        mesh
    }
}

struct Palette {
    skin: Vec3, hair: Vec3, coat: Vec3, leather: Vec3, trim: Vec3, shirt: Vec3,
}
fn swatch(t:u8, palette:[u32;6])->Vec3 {
    let value=f32::from(t)*0.05;
    let i=(value as usize).min(4);
    tone(palette[i]).lerp(tone(palette[i+1]),value-i as f32)
}

fn complexion(p:Profile)->Vec3 {
    swatch(p.sliders[8],[0xffe0c9,0xf4c4a3,0xd49875,0xb77956,0x83533f,0x56322a])
}

// The studio swatches and the head share this linear-light ramp. Keep the
// original complexion-dependent colour exactly at the centre detent.
pub(super) fn lip_colour(p:Profile, value:u8)->Vec3 {
    let skin=complexion(p);
    let natural=skin*Vec3::new(0.61,0.245,0.315)+tone(0x521825);
    if value==50 {return natural;}
    let stops=[0x925344,0xc57862,0xe59087,0,0xc54a56,0x992c4b,0x642447];
    let pigment=|i:usize| if i==3 {natural} else {
        tone(stops[i])*(0.54+0.46*skin.x)+natural*0.09
    };
    let at=f32::from(value.min(100))*0.06;
    let i=(at as usize).min(stops.len()-2);
    pigment(i).lerp(pigment(i+1),at-i as f32)
}

/// What the hair has become: grey over whatever it was, and white at last.
fn hair_colour(p:Profile)->Vec3 {
    let own=swatch(p.sliders[7],[0x211d20,0x372727,0x52352c,0x905438,0xc59360,0xd9ceba]);
    let grey=p.grey();
    own.lerp(tone(0x8d8985).lerp(tone(0xdedad3),grey),(1.25*grey).min(1.))
}

impl Palette {
    fn new(p: Profile) -> Self {
        Self {
            skin: complexion(p),
            hair: hair_colour(p),
            coat: tone([0x406454,0x913e3a,0x68405a,0x385e83,0x8d6131][p.cloth as usize]),
            leather: if p.broad {tone(0x573e39)} else {tone(0x30272a)}, trim: tone(0xffcf77), shirt: tone(0xe1d7c4),
        }
    }
}

#[path="face.rs"]
pub(super) mod face;
#[path="hair_motion.rs"]
mod hair_motion;
pub(super) use hair_motion::{fasten, simulate as move_hair};

#[path="body.rs"]
mod body;
#[path="body_motion.rs"]
mod body_motion;
#[path="stride.rs"]
mod stride;
use stride::Stride;
#[path="growth.rs"]
mod growth;
pub(super) use growth::grow;
use growth::Piece;
#[path="tears.rs"]
mod tears;
pub(super) use tears::weep;
pub(super) use body_motion::drape;
use body_motion::{Body,Place,Travel,Wool};

/// A mesh that has changed may lie somewhere else on the graphics card
/// afterwards. Bevy tells its own renderer so a frame too late, and for that
/// frame somebody could be drawn with the body of another. This tells it in
/// the frame it happens.
pub(super) fn announce(mut events:EventReader<AssetEvent<Mesh>>,mut drawn:Query<&mut Mesh3d>) {
    let changed:std::collections::HashSet<AssetId<Mesh>>=events.read()
        .filter_map(|e|match e {AssetEvent::Modified {id}=>Some(*id),_=>None}).collect();
    if changed.is_empty() {return;}
    for mut mesh in &mut drawn {
        if changed.contains(&mesh.id()) {mesh.set_changed();}
    }
}

/// How finely the skirt is sewn: round the body, and from hem to belt.
const PLEATS:[usize;2]=[112,28];

/// The cone of the skirt, `u` round and `v` up. `fold` 1 gives the pleats
/// their depth and 0 the cloth they are laid on.
fn skirt(u:f32,v:f32,fold:f32)->Vec3 {
    let a=TAU*u;
    let flare=(1.-v)*(1.+0.060*fold*pleat(u,v));
    let w=0.142+0.097*flare+0.009*(PI*v).sin();
    let d=0.113+0.079*flare+0.008*(PI*v).sin();
    Vec3::new(w*a.sin(),0.735+0.334*v,d*a.cos())
}
fn pleat(u:f32,v:f32)->f32 {(TAU*u*16.+0.21*v).cos()}

/// Lets wool that hangs round the hips grow with them.
fn fit(m:&mut [[f32;3]],p:Profile) {
    let build=body::build(p);
    for v in m {
        let girth=body::girth(p,v[1]);
        *v=build.cloth(Vec3::from(*v)*Vec3::new(girth.x,1.,girth.y)).to_array();
    }
}

/// Where the strap of the belt lies, `u` round and `v` up. Over the wool of a
/// skirt it keeps its own round. Round trousers it is taut, from one bulge of
/// the body to the next, and as wide above as below as they are there.
fn strap(p:Profile)->impl Fn(f32,f32)->Vec3 {
    const PULLS:usize=72;
    let build=body::build(p);
    let taut=p.broad.then(|| {
        let trunk=body::trunk(p);
        [[1.010,1.060],[1.052,1.102]].map(|[low,high]| {
            let ring=||trunk.iter().map(|(v,_)|*v).filter(move |v|(low..high).contains(&v.y));
            std::array::from_fn::<_,PULLS,_>(|i| {
                let (x,z)=(TAU*i as f32/PULLS as f32).sin_cos();
                ring().map(|v|v.x*x+v.z*z).fold(0.,f32::max)
            })
        })
    });
    let round=move |far:&[f32;PULLS],a:f32| {
        far.iter().enumerate().filter_map(|(i,far)| {
            let c=(a-TAU*i as f32/PULLS as f32).cos();
            (c>0.3).then_some(far/c)
        }).fold(f32::MAX,f32::min)
    };
    move |u,v| {
        let (a,y)=(TAU*u,1.035+0.046*v);
        let girth=body::girth(p,y);
        if let Some([low,high])=&taut {
            let r=round(low,a)+(round(high,a)-round(low,a))*v+0.003+0.002*(v*PI).sin();
            let at=Vec3::new(r*a.sin(),y,r*a.cos());
            // Under a belly it goes down in front.
            return at.with_y(build.trunk(at).y);
        }
        let r=1.+0.012*(v*PI).sin();
        let at=Vec3::new(r*0.149*a.sin(),y,r*0.119*a.cos()+0.003);
        build.trunk(at*Vec3::new(girth.x,1.,girth.y))
    }
}

/// The strap of the belt, without its buckle.
fn belt(m:&mut Paint,p:Profile) {
    let (leather,lies)=(Palette::new(p).leather,strap(p));
    face::patch(m,Surface::Leather,72,10,|u,v|(lies(u,v),leather));
}

fn waist(m:&mut Paint,p:Profile) {
    let wool=tone(0x39343a);
    if !p.broad {
        face::patch(m,Surface::Wool,PLEATS[0],PLEATS[1],|u,v|{
            let shade=0.91+0.09*pleat(u,v)+0.09*v-if v<0.06 {0.16} else {0.};
            (skirt(u,v,1.),wool*shade)
        });
    }
    let sewn=m.xyz.len();
    fit(&mut m.xyz,p);
    let c=Palette::new(p);
    belt(m,p);
    let [low,mid,high]=[0.,0.5,1.].map(|v|strap(p)(0.,v));
    face::patch(m,Surface::Brass,36,8,|u,v|{
        let a=TAU*u;
        let r=0.73+0.27*v;
        let y=0.021*r*a.cos();
        let z=mid.z+(high.z-low.z)*y/0.046+0.0015+0.003*(v*PI).sin();
        (Vec3::new(0.033*r*a.sin(),mid.y+y,z),c.trim)
    });
    let trunk=body::trunk(p);
    m.blend=vec![body::LOOSE;sewn];
    m.blend.extend(m.xyz[sewn..].iter().map(|&v|body::worn(&trunk,v.into())));
}

#[derive(Clone,Copy,Component)]
pub enum Part { Face, Mouth, Eyes, Hair, Locks, Waist }
/// The skin comes first: what is worn is bound to its joints.
const PARTS:[Part;6]=[Part::Face,Part::Mouth,Part::Eyes,Part::Hair,Part::Locks,Part::Waist];

impl Part {
    fn affected(self,old:Profile,new:Profile)->bool {
        if old.seed!=new.seed || old.broad!=new.broad || old.cloth!=new.cloth {return true;}
        let changed=|i:usize|old.sliders[i]!=new.sliders[i];
        // What life changes: the shape of nearly everything, and with the
        // years the colour of the hair.
        let grey=old.grey()!=new.grey();
        if match self {
            Self::Hair|Self::Locks=>grey,
            Self::Mouth=>false,
            Self::Waist|Self::Face|Self::Eyes=>grey || body::build(old)!=body::build(new),
        } {return true;}
        match self {
            Self::Hair|Self::Locks=>[4,5,6,7,profile::NECK,profile::VOLUME,profile::LENGTH].into_iter().any(changed),
            Self::Waist=>changed(profile::WAIST)||changed(profile::HIPS),
            Self::Face=>[5,8,profile::HIPS,profile::CHEST,profile::BREAST,profile::MUSCLE,profile::NECK,
                profile::TEXTURE,profile::SHOULDERS,profile::WAIST,profile::LEGS,profile::ARMS,
                profile::NECK_WIDTH].into_iter().any(changed),
            Self::Eyes=>old.iris!=new.iris || [2,3,5,7,8,10,13,profile::NECK,
                profile::EYE_SHAPE,profile::EYE_DEPTH,profile::INNER_CORNER,profile::IRIS,profile::IRIS_SIZE,profile::LASHES,profile::LASH_LENGTH].into_iter().any(changed),
            Self::Mouth=>[5,11,14,15,profile::NECK].into_iter().any(changed),
        }
    }

    fn geometry(self,p:Profile) -> Paint {self.geometry_mode(p,false)}

    fn geometry_mode(self,p:Profile,study:bool) -> Paint {
        let c=Palette::new(p);
        let mut m=Paint::default();
        match self {
            Self::Face => {face::Face::new(p).character(&mut m,&c,study);face::shape(&mut m,p);}
            Self::Mouth => {face::Face::new(p).lips(&mut m,&c);face::shape(&mut m,p);}
            Self::Eyes => {face::Face::new(p).eyes(&mut m,&c,0.);face::shape(&mut m,p);}
            Self::Hair => m=hair_motion::scalp(p,hair_motion::usual(p)),
            Self::Locks => m=hair_motion::locks(p,face::Way::of(p)),
            Self::Waist=>waist(&mut m,p),
        }
        m
    }
}

// Presentation only. No clock, blink or secondary motion enters a save.
#[derive(Default,Clone,Copy)]
struct Idle {
    time:f64,
    closed:u8,
}

/// How far the lids are down, `t` seconds after a blink began.
pub(super) fn closure(t:f32)->f32 {
    let x=if t<0.085 {t/0.085} else {(0.245-t)/0.135};
    let x=x.clamp(0.,1.);
    x*x*(3.-2.*x)
}

impl Idle {
    /// Somebody blinks every few seconds, never twice at the same interval,
    /// and now and then twice in a row.
    fn sample(time:f64,seed:u64)->Self {
        let unit=|shift:u32| ((seed>>shift)&255) as f64/255.;
        let period=3.1+2.2*unit(8);
        let turn=time/period+unit(0);
        let k=turn.floor();
        let draw=|key:u64| chronicles_motion::math::unit(seed^key,k as i64 as u64);
        // Always inside its own period, so that no blink is cut in two.
        let late=if k==0. {0.} else {0.62*f64::from(draw(0x71))};
        let since=((turn-k-late)*period) as f32;
        let mut lids=closure(since);
        if draw(0x72)<0.13 {lids=lids.max(closure(since-0.31));}
        Self {time,closed:(lids*12.).round() as u8}
    }
}

#[derive(Component)]
pub(super) struct Lids(pub(super) u8);

/// Each piece tracks only the quantized channels it actually uses.
#[derive(Component,Default,PartialEq)]
pub(super) struct Built {
    face:face::Expression,
    closed:u8,
    tongue:face::Tongue,
}

impl Built {
    fn sample(part:Part, expression:face::Expression, closed:u8, detailed:bool)->Self {
        let e=expression.sampled(detailed);
        match part {
            // The head turns as a whole; only the face's own shape rebuilds.
            Part::Face=> Self {face:face::Expression {gaze:Vec2::Y*e.gaze.y,head:Vec3::ZERO,wet:0.,sore:0.,..e},closed,..default()},
            Part::Eyes=> Self {face:face::Expression {
                lids:e.lids,squint:e.squint,gaze:e.gaze,pout:e.pout,wet:e.wet,sore:e.sore,..default()
            },closed,..default()},
            Part::Mouth=> Self {face:face::Expression {open:e.open,..default()}, ..default()},
            _=>default(),
        }
    }
}

pub(super) fn blink(roots:Query<(&Pose,&ResidentVisual)>,view:Res<viewpoint::View>,selection:Res<ResidentSelection>,
    mut pieces:Query<(&ChildOf,&Part,&Mesh3d,Option<&mut Lids>,&mut Built)>,
    mut oral:Local<face::MouthBuffer>,
    mut meshes:ResMut<Assets<Mesh>>) {
    for (parent,part,mesh,lids,mut built) in &mut pieces {
        let Ok((pose,resident))=roots.get(parent.parent()) else {continue};
        if view.portrait() && resident.0!=direct::actor(selection.0) {
            if let Some(mut lids)=lids {lids.0=pose.idle.closed;}
            continue;
        }
        // A studio preview opening must not force the jaw apart on M/B/P.
        let mut next=Built::sample(*part,pose.face,pose.idle.closed,view.portrait() || pose.direction.awake);
        if !pose.direction.voiced && matches!(part,Part::Face|Part::Mouth) {
            next.face.open=next.face.open.max(pose.profile.sliders[15] as f32*0.01);
        }
        if matches!(part,Part::Mouth) {
            next.tongue=pose.direction.tongue.sampled(next.face.open,view.portrait() || pose.direction.awake);
        }
        if let Some(mut lids)=lids {lids.0=next.closed;}
        if *built==next {continue;}
        if let Some(target)=meshes.get_mut(&mesh.0) {
            let mut p=pose.profile;
            if pose.direction.voiced {p.sliders[15]=0;}
            let rig=face::Face::new(p).with(next.face);
            if matches!(part,Part::Mouth) {
                oral.update(target,&rig,next.tongue,built.face.open==next.face.open);
                *built=next;
                continue;
            }
            let mut m=Paint::default();
            let c=Palette::new(p);
            let blink=f32::from(next.closed)/12.;
            match part {
                Part::Face=>{
                    let oral=face::Expression {open:next.face.open,round:next.face.round,..built.face};
                    if built.closed==next.closed && oral==next.face {
                        rig.speech_motion(&mut m,&c,blink);
                    } else {
                        rig.skin_at(&mut m,&c,blink);
                    }
                }
                Part::Eyes=>rig.eyes(&mut m,&c,blink),
                _=>continue,
            }
            face::shape(&mut m,p);
            if matches!(part,Part::Face) {face::update_head(target,m,p);} else {*target=m.finish();}
            *built=next;
        }
    }
}

/// How a resident should look for a moment, set each frame by whoever
/// directs the scene (a conversation, a mood). Presentation only.
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(super) struct Direction {
    /// The expression to ease toward.
    pub mood:face::Expression,
    /// Lips parted by speech, 0 to 1, laid over the mood.
    pub speech:f32,
    /// A blink on the way from one face to another, 0 to 1.
    pub blink:f32,
    pub tongue:face::Tongue,
    /// A filtered pose sampled at the sound decoder's playhead.
    pub voiced:bool,
    /// A point to turn and face, as in a conversation.
    pub toward:Option<Vec3>,
    /// Keep breathing, blinking and turning on real time while the world is still.
    pub awake:bool,
    /// How the feeling sits in the rest of the body.
    pub bearing:chronicles_motion::person::Mood,
    /// A gesture, and how far it has come.
    pub act:Option<chronicles_motion::person::Doing>,
    /// What to look at: somebody's eyes, most often.
    pub look:Option<Vec3>,
    /// The weight of the word that is being said, 0 to 1.
    pub stress:f32,
    /// Tears that go on whatever the hands do.
    pub weeping:Option<chronicles_motion::breath::Beat>,
    /// How fast the eyes fill with water: at 0.3 they glisten, at 1 it runs.
    pub tears:f32,
    /// How far they mean to step up to somebody, or back, from where the
    /// world has them. They go there and return on their own feet.
    pub aside:Vec3,
    /// Somebody who has fallen, and to whom they lose no time to come.
    pub aids:Option<usize>,
    /// What hurts, and how little strength there is.
    pub ail:chronicles_motion::ail::Ail,
    /// A fit of coughing, and how long ago it began.
    pub cough:Option<chronicles_motion::ail::Fit>,
    /// They have fallen and lie there, or are getting up.
    pub down:Option<chronicles_motion::down::Down>,
    /// The shoulder of somebody they look after, who lies there.
    pub lies:Option<Vec3>,
    /// How much blood has left the face, and how worn out the eyes are.
    pub pale:f32,
    pub worn:f32,
    /// They have been carried away for good.
    pub buried:bool,
}

#[derive(Component)]
pub struct Pose {
    pub facing: f32,
    pub landing: Option<Vec3>,
    /// What the scene asks of this face; see [`Direction`].
    pub(super) direction:Direction,
    /// The expression shown now, eased toward the direction.
    pub(super) face:face::Expression,
    smile_velocity:f32,
    idle:Idle,
    /// The frame of the stride the studio showed last.
    shown:Option<f32>,
    previous:Vec3,
    /// Where they are drawn, and how fast that goes: behind the place the
    /// world has them at while they gather pace, and slowing down into it.
    trail:chronicles_motion::gait::Trail,
    /// How far they have stepped up to somebody, and how fast they go.
    aside:Vec3,
    pace:Vec3,
    /// What this frame brings: nothing passes while their world stands still.
    stride:Stride,
    body:Body,
    /// How the hair is worn.
    dress:hair_motion::Dress,
    tears:tears::Tears,
    profile:Profile,
    study:bool,
    /// How far the body lies from the place it belongs to, for a camera that
    /// goes after it.
    slip:Vec3,
}

// Analytic critically damped response. Preserve velocity across expression
// changes so that a grin can soften or reverse without a one-frame snap.
fn ease_smile(value:f32, velocity:&mut f32, goal:f32, dt:f32)->f32 {
    let rate=17.;
    let decay=(-rate*dt).exp();
    let error=value-goal;
    let drive=*velocity+rate*error;
    *velocity=(*velocity-rate*drive*dt)*decay;
    goal+(error+drive*dt)*decay
}

impl Pose{
    /// Where the world has them, and where they stand with their own steps.
    pub(super) fn home(&self)->Vec3 {self.trail.at}
    pub(super) fn at(&self)->Vec3 {self.trail.at+self.aside}
    pub(super) fn turned(&self)->Quat {Quat::from_rotation_y(self.facing)}
    pub(super) fn aside(&self)->Vec3 {self.aside}
    /// Where joint `b` is in the world.
    pub(super) fn joint(&self,b:usize)->Vec3 {self.body.at(b)}
    pub(super) fn slip(&self)->Vec3 {self.slip}
    /// Where the feet are, and the head.
    pub(super) fn length(&self)->[Vec3;2] {
        use chronicles_motion::bone::{self,FOOT,HEAD};
        [self.joint(bone::of(0,FOOT)).midpoint(self.joint(bone::of(1,FOOT))),self.joint(HEAD)]
    }
    /// How hard it hurts at this very moment.
    pub(super) fn pang(&self)->f32 {self.body.person.pang}
    /// They have died and are no longer here.
    pub(super) fn buried(&self)->bool {self.direction.buried}
    /// Between their eyes, in the world.
    pub(super) fn eyes(&self)->Vec3 {self.body.place().point(self.eye_center())}
    pub(super) fn walking(&self)->bool {self.body.person.body.walker.walking()}
    #[cfg(test)]
    pub(super) fn running(&self)->f32 {self.body.person.body.walker.running()}
    #[cfg(test)]
    pub(super) fn runs(&mut self) {self.body.runs(true);}
    pub(super) fn passed(&self)->f32 {self.stride.passed}
    /// This body as somebody else finds it.
    pub(super) fn seen(&self)->chronicles_motion::together::Partner {self.body.seen()}
    /// The hand this resident gestures with: 0 the right, 1 the left.
    pub(super) fn handed(&self)->usize {self.body.person.handed()}
    pub(super) fn broad(&self)->bool {self.profile.broad}
    /// See [`stiffness`].
    pub(super) fn stiff(&self)->f32 {stiffness(self.profile)}
    /// What can be done with their hair as they wear it now.
    pub(super) fn hairdo(&self)->talk::Hairdo {
        talk::Hairdo {
            strand:self.body.person.body.marks.locks.strand.iter().any(Option::is_some),
            tied:self.dress.tied(self.profile),
            ..hairdo(self.profile)
        }
    }
    /// Whether the thing they were asked to do with this number is done.
    pub(super) fn done(&self,turn:u32)->bool {self.body.person.done(turn)}
    pub(super) fn neck(&self)->f32 {self.profile.neck()}
    pub(super) fn eye_center(&self)->Vec3 {
        let y=1.616+self.profile.value(2)*0.005;
        let h=y+self.neck()+(y-1.505)*self.profile.value(5)*0.075;
        self.body.head().transform_point(Vec3::new(0.,h,0.087))
    }
    /// How far the head is from where it is at rest, for cameras that follow
    /// it softly.
    pub(super) fn lean(&self)->Vec3 {self.body.lean()}
    pub(super) fn track(&self)->Vec3 {self.body.track()}
    /// The same without any softness.
    pub(super) fn away(&self)->Vec3 {self.body.away()}
}

/// How hard it is for somebody to get down on their heels and up again, from
/// not at all to 1: for the very old and the very fat.
pub(super) fn stiffness(p:Profile)->f32 {
    let b=body::build(p);
    let some=|x:f32,from:f32,to:f32|face::ramp((x-from)/(to-from));
    some(b.old,0.30,0.75).max(0.75*some(b.fat,0.55,0.95))
}

/// What can be done with hair of this cut, when it is worn as it was cut.
pub(super) fn hairdo(p:Profile)->talk::Hairdo {
    let long=!matches!(p.style,0|7);
    talk::Hairdo {side:long,strand:long,tied:hair_motion::Dress::default().tied(p)}
}

/// Who wears their hair another way than it was cut to be worn: tied up if
/// it hangs, and loose if it is a tail or a bun.
#[derive(Resource,Clone,Debug,Default,PartialEq,serde::Serialize,serde::Deserialize)]
pub struct Hairdos(pub std::collections::BTreeSet<CharacterId>);

#[derive(Resource,Default)]
pub struct Cast {
    cached: Option<std::collections::BTreeMap<CharacterId,std::collections::BTreeMap<CharacterId,chronicles_core::KinshipKind>>>,
    pub(super) profiles: std::collections::BTreeMap<CharacterId,Profile>,
    edits: studio::Edits,
    study:Option<CharacterId>,
    material: Handle<StandardMaterial>,
    eyes: Handle<portrait::Portrait>,
    strands: Handle<portrait::Portrait>,
    /// What everybody's skin begins as. Each has their own, for the tears
    /// and the colour that only they have.
    skin: Option<portrait::Portrait>,
}

type BindPoses=bevy::render::mesh::skinning::SkinnedMeshInverseBindposes;

#[allow(clippy::too_many_arguments,clippy::type_complexity)] // Bevy system parameters
pub(super) fn populate(mut commands:Commands, session:Res<SimulationSession>, mut cast:ResMut<Cast>,
    mut meshes:ResMut<Assets<Mesh>>, mut materials:ResMut<Assets<StandardMaterial>>, mut portraits:ResMut<Assets<portrait::Portrait>>,
    art:(ResMut<Assets<Image>>,Res<studio::Edits>,Res<studio::Editor>,Res<ResidentSelection>,Option<Res<folk::Folk>>),
    mut binds:ResMut<Assets<BindPoses>>, mut roots:Query<(Entity,&ResidentVisual,&mut Pose,&mut Transform)>,
    pieces:Query<(Entity,&ChildOf,&Part,&Mesh3d)>) {
    let (mut images,edits,editor,selection,folk)=art;
    let selected=editor.study(selection.0);
    let world=session.0.world();
    if cast.cached.as_ref()==Some(&world.parentage) && cast.edits==*edits && cast.study==selected { return; }
    cast.study=selected;
    cast.edits=(*edits).clone();
    if cast.cached.is_none() {
        let material=surface::material(&mut images);
        cast.eyes=portraits.add(portrait::eyes(&material));
        cast.strands=portraits.add(portrait::material(&material,true));
        cast.skin=Some(portrait::material(&material,false));
        cast.material=materials.add(material);
    }
    cast.cached=Some(world.parentage.clone());
    cast.profiles=profile::build(world,profile::SEED,&edits);
    for (i,resident) in RESIDENTS.iter().enumerate() {
        let id=CharacterId::from(resident.id);
        let Some(&p)=cast.profiles.get(&id) else {continue};
        let study=cast.study.as_ref()==Some(&id);
        let mut reuse=None;
        let mut skin=None;
        let found=roots.iter_mut().find(|(_,r,_,_)|r.0==id);
        // An edit keeps what life has made of them, which goes on in `grow`.
        let life=match &found {
            _ if study=>profile::PLAIN,
            Some((_,_,old,_)) if !old.study=>(old.profile.weight,old.profile.years),
            _=>growth::lived(folk.as_deref(),i,profile::PLAIN),
        };
        let p=p.lived(life);
        cast.profiles.insert(id.clone(),p);
        if let Some((entity,_,mut old,mut transform))=found {
            if old.profile==p && old.study==study {continue;}
            if old.study==study && old.profile.broad==p.broad {
                let before=old.profile;
                if Part::Face.affected(before,p) {skin=Some(Part::Face.geometry_mode(p,study));}
                old.body.refit(p,skin.as_ref());
                old.tears.forget_way();
                reuse=Some((entity,before));
                transform.scale=Vec3::splat(p.scale());
                old.profile=p;
            } else {commands.entity(entity).despawn();}
        }
        let pos=world.spatial_state(&id).expect("preview resident").position();
        let previous=Vec3::new(scene_units(pos.x),0.,scene_units(pos.z));
        let root=if let Some((entity,_))=reuse {entity} else {
            let body=Body::new(p,skin.insert(Part::Face.geometry_mode(p,study)),previous);
            commands.spawn((ResidentVisual(id),Visibility::default(),
                Transform::from_translation(previous).with_scale(Vec3::splat(p.scale())),
                Pose {study,idle:Idle::default(),facing:0.,landing:None,direction:Direction::default(),face:face::Expression::default(),
                    smile_velocity:0.,shown:None,previous,trail:chronicles_motion::gait::Trail::new(previous),aside:Vec3::ZERO,pace:Vec3::ZERO,slip:Vec3::ZERO,stride:Stride::default(),body,dress:hair_motion::Dress::default(),
                    tears:tears::Tears::new(p.seed),profile:p})).id()
        };
        // The belt goes with the skin: both hang on one set of joints.
        let mut rig=None;
        for part in PARTS {
            if study && matches!(part,Part::Waist) {continue;}
            let existing=if let Some((_,before))=reuse {
                let Some((piece,_,_,mesh))=pieces.iter().find(|(_,parent,kind,_)|
                    parent.parent()==root && std::mem::discriminant(*kind)==std::mem::discriminant(&part)) else {continue;};
                if !part.affected(before,p) {
                    // Facial sliders only need the head patch, not another
                    // subdivision of the clothed body, boots and bindings.
                    if matches!(part,Part::Face) && ((0..16).any(|i|!matches!(i,6|9) && before.sliders[i]!=p.sliders[i])
                        || [profile::EYE_SHAPE,profile::EYE_DEPTH,profile::INNER_CORNER,profile::PHILTRUM,profile::FOLD,profile::UNDER_EYE,profile::BROW,profile::BROW_WEIGHT,
                            profile::BROW_HEIGHT,profile::BRIDGE,profile::GLOSS,profile::LIP_VOLUME,
                            profile::LIP_SHAPE,profile::UPPER_LIP,profile::LOWER_LIP,profile::MOUTH_WIDTH,profile::CUPID_BOW,profile::LIP_COLOUR]
                            .into_iter().any(|i|before.sliders[i]!=p.sliders[i])) {
                        commands.entity(piece).insert(Built {closed:u8::MAX,..default()});
                    }
                    continue;
                }
                Some((piece,mesh.0.id()))
            }else{None};
            if existing.is_none() && matches!(part,Part::Face) {rig=Some(body::bind(&mut commands,root,&mut binds));}
            let mut made=Piece::new(part,p,match part {
                Part::Face=>skin.take().unwrap_or_else(||part.geometry_mode(p,study)),
                _=>part.geometry(p),
            });
            let mesh=made.mesh();
            let mut entity=if let Some((piece,handle))=existing {
                meshes.insert(handle,mesh);
                commands.entity(piece)
            } else {
                let mut entity=commands.spawn((ChildOf(root),part,RenderLayers::layer(0).with(1),Mesh3d(meshes.add(mesh))));
                match part {
                    Part::Eyes=>entity.insert(MeshMaterial3d(cast.eyes.clone())),
                    Part::Locks=>entity.insert(MeshMaterial3d(cast.strands.clone())),
                    Part::Face=>entity.insert(MeshMaterial3d(portraits.add(cast.skin.clone().expect("made with the other materials")))),
                    _=>entity.insert(MeshMaterial3d(cast.material.clone())),
                };
                entity
            };
            made.fit(part,p,&mut entity);
            if existing.is_none() {
                // Limbs reach far outside the box the skin has at rest.
                entity.insert(bevy::render::primitives::Aabb::from_min_max(Vec3::new(-1.1,-0.2,-1.1),Vec3::new(1.1,2.2,1.1)));
            }
            if matches!(part,Part::Face|Part::Waist) && let Some(rig)=&rig {entity.insert(rig.clone());}
        }
    }
}

#[allow(clippy::too_many_arguments,clippy::type_complexity)] // Bevy system parameters
pub(super) fn animate(motor:Option<Res<direct::Control>>,editor:Res<studio::Editor>,view:Res<viewpoint::View>,time: Res<Time>,session:Res<SimulationSession>,
    real:Option<Res<Time<Real>>>,speed:Option<Res<SimulationSpeed>>,player:Option<Res<market::Player>>,
    mut hairdos:ResMut<Hairdos>,mut together:ResMut<talk::Together>,
    mut roots:Query<(Entity,&mut Transform,&mut Pose,&ResidentVisual),Without<Part>>,
    mut pieces:Query<(&ChildOf,&Part,&mut Transform,&mut Visibility),Without<Pose>>) {
    // Faces answer on real time, so they still move while the world stands still.
    let wall=real.as_ref().map_or(time.delta_secs(),|r|r.delta_secs()).min(0.1);
    let dt=time.delta_secs();
    let running=!session.0.is_paused() && !editor.open && dt>0.;
    let me=player.map(|p|direct::actor(p.index));
    let afloat=|p:Vec3| motor.as_ref().is_some_and(|c|c.afloat(p.x,p.z));
    let height=|x:f32,z:f32| motor.as_ref().map(|c|c.ground_y(x,z));
    let mut crowd=[None;stride::COUNT];
    let known=|id:&CharacterId| (0..stride::COUNT).find(|&i|direct::actor(i)==*id);
    let open=|p:Vec3| talk::footing(motor.as_deref(),p);
    let mut others=stride::Crowd {at:[None;stride::COUNT],lies:[None;stride::COUNT],open:&open};
    for (_,_,pose,resident) in &roots {
        let Some(i)=known(&resident.0).filter(|_|!pose.direction.buried) else {continue};
        others.at[i]=Some(pose.at());
        others.lies[i]=pose.direction.down.map(|_|pose.length());
    }
    for (entity,t,mut pose,resident) in &mut roots {
        let who=known(&resident.0);
        if let Some(i)=who {crowd[i]=Some(entity);}
        let role=who.and_then(|i|together.role(i));
        // Hours that pass faster pass faster for everybody but the player,
        // whose steps stay under the player's fingers, and whoever is with
        // somebody.
        let hurry=speed.as_ref().filter(|_|me.as_ref()!=Some(&resident.0) && role.is_none()).map_or(1.,|s|f32::from(s.0.max(1)));
        let passed=if editor.open || pose.direction.awake {wall} else if running {dt*hurry} else {0.};
        // The rendered root goes after the grid steps of the world. The body
        // walks the way that is really shown, independently of frame rate.
        let position=t.translation;
        let moved=position-pose.previous;
        let jumped=moved.length()>1.2;
        if jumped {pose.trail.carry(moved);}
        pose.previous=position;
        pose.stride=Stride {passed,position,moved,jumped,..default()};
        if role.is_none_or(|r|r==talk::Role::Free) {pose.goes(running,dt,wall,&afloat,(who,&others));}
    }
    // Two who hold each other go as one.
    for pair in &mut together.pairs {
        let [Some(a),Some(b)]=pair.who().map(|i|crowd[i]) else {continue};
        if let Ok([mut a,mut b])=roots.get_many_mut([a,b]) {stride::both(pair,[&mut a.2,&mut b.2],&others);}
    }
    for (_,mut t,mut pose,resident) in &mut roots {
        let who=known(&resident.0);
        let direction=pose.direction;
        let mut s=pose.stride;
        let stand=pose.at();
        s.afloat=afloat(stand);
        s.flat=s.afloat || view.portrait();
        s.level=height(stand.x,stand.z).unwrap_or(s.position.y)+if s.afloat {0.09} else {0.};
        t.translation=stand.with_y(s.level);
        t.rotation=Quat::from_rotation_y(pose.facing);
        s.place=Place {root:t.translation,facing:pose.facing,scale:pose.profile.scale()};

        let borne=who.and_then(|i|together.role(i))==Some(talk::Role::Borne);
        if s.jumped || s.afloat || borne {s.travel=Travel::Carried;}
        let stride=view.study();
        if let Some(phase)=stride {
            // The studio shows the walk on the spot, by the clock or frame by
            // frame: 24 of them make two steps.
            let pace=1.25;
            s.travel=Travel::OnTheSpot(pace);
            s.passed=if view.framed() {
                let next=pose.shown!=Some(phase);
                if next {chronicles_motion::gait::cycle(pose.profile.broad,pace)/24.} else {0.}
            } else {wall};
        }
        pose.shown=stride;

        // Eyes and speech react faster than cheeks and brows.
        let mut goal=direction.mood;
        // Speech parts the lips over whatever the mood holds.
        goal.open=goal.open.max(direction.speech);
        let gaze=std::mem::take(&mut goal.gaze);
        let mut eased=pose.face.lerp(goal,1.-(-9.*wall).exp());
        eased.smile=ease_smile(pose.face.smile,&mut pose.smile_velocity,goal.smile,wall);
        let fast=pose.face.lerp(goal,1.-(-28.*wall).exp());
        // A nod or a laugh moves the head quicker than a face settles.
        eased.head=pose.face.head.lerp(goal.head,1.-(-16.*wall).exp());
        if direction.voiced {
            // The synthesizer already blends phones and measures their energy.
            // A second time filter here would lag releases and miss closures.
            eased.open=goal.open;
            eased.round=goal.round;
        } else if direction.awake || direction.speech>0. {
            // Let consonants close cleanly even when the text advances fast.
            eased.open=if goal.open<=0.001 {
                pose.face.open*(-94.*wall).exp()
            } else { fast.open };
            eased.round=fast.round;
        }

        let bare=pose.study;
        s.ask=chronicles_motion::person::Ask {
            mood:if bare {still()} else {direction.bearing},
            act:direction.act.filter(|_|!bare && !s.afloat),
            speech:direction.speech,
            stress:direction.stress,
            weeping:direction.weeping.filter(|_|!bare),
            // Edits are made on somebody who stands and waits.
            still:bare || editor.open && !direction.awake,
            look:direction.look,
            nod:eased.nod(),
            lies:direction.lies,
            ail:if bare {default()} else {direction.ail},
            cough:direction.cough.filter(|_|!bare),
            down:direction.down.filter(|_|!bare && !s.afloat),
        };
        (s.eased,s.gaze)=(eased,gaze);
        pose.stride=s;
        if who.is_some_and(|i|together.joined(i)) {continue;}
        let ground=|x:f32,z:f32| height(x,z).filter(|_|!s.flat).unwrap_or(s.level);
        pose.landing=pose.body.step(s.place,s.travel,s.passed,&s.ask,&ground).filter(|_|!editor.open && !s.afloat);
        let lies=s.ask.down.is_some();
        if let Some(by)=pose.body.rose.take() {
            // They got up a step away. From now on that is where they stand.
            t.translation+=by;
            let aside=std::mem::take(&mut pose.aside);
            pose.trail.carry(by+aside);
            pose.slip-=by;
        }
        // Whoever looks on looks at the body and not at where it stood.
        let rests=if lies {(pose.body.at(chronicles_motion::bone::PELVIS)-t.translation).with_y(0.)} else {Vec3::ZERO};
        let gap=rests-pose.slip;
        if lies || pose.slip!=Vec3::ZERO {
            pose.slip=if !lies && gap.length()<0.002 {Vec3::ZERO} else {pose.slip+gap*(1.-(-1.6*wall).exp())};
        }
    }
    for pair in together.pairs.iter().filter(|p|p.begun()) {
        let [Some(a),Some(b)]=pair.who().map(|i|crowd[i]) else {continue};
        let Ok([mut a,mut b])=roots.get_many_mut([a,b]) else {continue};
        let (a,b)=(&mut *a.2,&mut *b.2);
        let [s,o]=[a.stride,b.stride];
        let ground=|x:f32,z:f32| height(x,z).filter(|_|!s.flat).unwrap_or(s.level);
        [a.landing,b.landing]=Body::both([&mut a.body,&mut b.body],[s.place,o.place],[s.travel,o.travel],s.passed,
            [&s.ask,&o.ask],(&pair.common,&pair.plan),&ground);
    }
    for (_,t,mut pose,resident) in &mut roots {
        let direction=pose.direction;
        let Stride {passed,mut eased,gaze,..}=pose.stride;
        // What hands do to the hair in the studio is not kept.
        let (hands,p,had)=(pose.body.person.hair,pose.profile,hairdos.0.contains(&resident.0));
        pose.dress.chosen=had;
        pose.dress.step(&hands,p,!editor.open,passed);
        match (had,pose.dress.chosen) {
            (false,true)=>{hairdos.0.insert(resident.0.clone());}
            (true,false)=>{hairdos.0.remove(&resident.0);}
            _=>{}
        }

        let mut clock=pose.idle.time;
        if direction.awake && !editor.open {clock+=f64::from(wall);}
        else if running {clock+=f64::from(dt);}
        pose.idle=if editor.open {Idle {time:clock,..default()}} else {Idle::sample(clock,pose.profile.seed)};
        pose.idle.closed=pose.idle.closed.max((direction.blink*12.).round() as u8);
        if view.blink_preview {pose.idle.closed=12;}

        // Brief fixations. The eyes are at their goal before the head is, and
        // hold on to it whatever the head does.
        let mut aim=gaze;
        if !editor.open && (direction.awake || view.portrait() || direction.look.is_some()) {
            let beat=(clock*1.38).floor() as f32+(pose.profile.seed%977) as f32;
            aim+=Vec2::new(0.105*(beat*4.63).sin(),0.07*(beat*2.73).cos());
            if let Some(target)=direction.look {
                // Who looks away on purpose does not hold on.
                let hold=1.-0.85*face::ramp((gaze.length()-0.15)/0.35);
                let eye=t.transform_point(pose.eye_center());
                let to=(t.rotation*pose.body.head().rotation).inverse()*(target-eye);
                aim+=hold*Vec2::new(to.x.atan2(to.z)/0.43,to.y.atan2(to.xz().length())/0.27);
            }
        }
        let aim=aim.clamp(Vec2::NEG_ONE,Vec2::ONE);
        // An eye is thrown from one place to the next.
        eased.gaze=pose.face.gaze+(aim-pose.face.gaze).clamp_length_max(18.*wall);
        pose.face=eased;
    }
    for (parent,part,mut t,mut visibility) in &mut pieces {
        if matches!(part,Part::Hair|Part::Locks) {
            let show=if editor.open && editor.hide_hair {Visibility::Hidden} else {Visibility::Inherited};
            if *visibility!=show {*visibility=show;}
        }
        // Skin and cloth hang on the joints.
        if matches!(part,Part::Face|Part::Waist) {continue;}
        if let Ok((_,_,pose,_))=roots.get(parent.parent()) {
            t.set_if_neq(pose.body.head());
        }
    }
}

/// Turns from one heading toward another: `rate` closes the gap, and nobody
/// spins round faster than `most` radians a second.
fn turned(from:f32,to:f32,rate:f32,most:f32,dt:f32)->f32 {
    let by=chronicles_motion::math::turn(from,to)*(1.-(-rate*dt).exp());
    from+by.clamp(-most*dt,most*dt)
}

/// Neither breath nor mood.
fn still()->chronicles_motion::person::Mood {
    let mut m=chronicles_motion::person::Mood::default();
    m.air.depth=0.;
    m
}

pub(super) fn joints(roots:Query<&Pose>,mut joints:Query<(&ChildOf,&body::Joint,&mut Transform)>) {
    for (parent,joint,mut t) in &mut joints {
        if let Ok(pose)=roots.get(parent.parent()) {
            *t=pose.body.joint(joint.0);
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
            for part in [Part::Face,Part::Eyes,Part::Hair,Part::Locks,Part::Waist] {
                let mesh=part.geometry(p);
                assert_eq!(mesh.xyz.len(),mesh.colors.len());
                assert_eq!(mesh.xyz.len(),mesh.uv.len());
                assert!(mesh.tangents().iter().flatten().all(|v|v.is_finite()));
                assert!(mesh.uv.iter().flatten().all(|x|(0.0..=1.0).contains(x)));
                assert_eq!(mesh.xyz.len(),mesh.normals.len());
                for point in mesh.xyz {
                    assert!(Vec3::from(point).is_finite());
                    max_y=max_y.max(point[1]);
                    min_y=min_y.min(point[1]);
                }
            }
            assert_eq!(min_y,0.);
            assert!((6.4..8.3).contains(&(max_y/(max_y-1.52))));
        }
    }

    #[test]
    fn blinking_has_a_short_hold_and_slower_release() {
        assert_eq!(closure(0.),0.);
        assert_eq!(closure(0.1),1.);
        assert!(closure(0.05)>closure(0.195));
        assert_eq!(closure(0.25),0.);
        assert_eq!(Idle::sample(0.1,0).closed,12);
        assert_eq!(Idle::sample(0.1,127).closed,0);
    }

    #[test]
    fn nobody_blinks_by_the_clock() {
        for seed in [0,17,471938,0xdead_beef] {
            let (mut starts,mut shut)=(Vec::new(),false);
            for i in 0..60*240 {
                let time=f64::from(i)/60.;
                let now=Idle::sample(time,seed).closed>6;
                if now && !shut {starts.push(time);}
                shut=now;
            }
            // 10 to 25 a minute, as people do.
            assert!((40..100).contains(&starts.len()),"{} in four minutes",starts.len());
            let gaps:Vec<_>=starts.windows(2).map(|w|w[1]-w[0]).collect();
            let least=gaps.iter().copied().fold(f64::MAX,f64::min);
            let most=gaps.iter().copied().fold(0.,f64::max);
            assert!(least<2.4 && most>4.5,"{least} to {most}");
        }
    }

    #[test]
    fn facial_layers_remain_finite_for_all_styles_at_slider_limits() {
        let profiles=profile::generate(preview_engine(true).world(),profile::SEED);
        for style in 0..profile::CUTS.len() {
            for limit in [0,100] {
                let mut p=profiles[&direct::actor(0)];
                let mut values=[limit;profile::COUNT];
                values[6]=profile::slot(style,profile::CUTS.len());
                p.edit(values);
                let skin=Part::Face.geometry(p);
                let hair=Part::Hair.geometry(p);
                let crown=|m:&Paint|m.xyz.iter().map(|v|v[1]).fold(0_f32,f32::max);
                assert!(crown(&hair)>crown(&skin));
                for mesh in [skin,hair] {
                    assert!(mesh.xyz.iter().flatten().all(|x|x.is_finite()));
                    assert!(mesh.normals.iter().flatten().all(|x|x.is_finite()));
                    assert!(mesh.colors.iter().flatten().all(|x|x.is_finite()));
                }
            }
        }
    }

    #[test]
    fn extreme_expressions_keep_the_eyes_and_lips_finite_at_slider_limits() {
        let profiles=profile::generate(preview_engine(true).world(),profile::SEED);
        let wild=|v:f32| face::Expression{smile:v,open:v.abs(),round:v,brow:v,inner:-v,lids:v,squint:v.abs(),skew:v,gaze:Vec2::splat(v),
            sneer:v.abs(),press:v.abs(),pout:v.abs(),stretch:v.abs(),blush:v.abs(),head:Vec3::splat(v),
            wet:v.abs(),sore:v.abs()};
        for limit in [0,100] {
            let mut p=profiles[&direct::actor(1)];
            p.edit([limit;profile::COUNT]);
            for v in [-9.,-1.,0.,1.,9.] {
                let c=Palette::new(p);
                let (mut eyes,mut lips)=(Paint::default(),Paint::default());
                face::Face::new(p).with(wild(v)).eyes(&mut eyes,&c,0.5);
                face::Face::new(p).with(wild(v)).lips(&mut lips,&c);
                for mesh in [eyes,lips] {
                    assert!(!mesh.xyz.is_empty());
                    assert!(mesh.xyz.iter().flatten().all(|x|x.is_finite()&&x.abs()<2.5));
                    assert!(mesh.normals.iter().flatten().all(|x|x.is_finite()));
                }
            }
        }
    }
}
