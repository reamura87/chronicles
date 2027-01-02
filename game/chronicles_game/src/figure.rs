//! Character surfaces in metres, feet at zero, front +Z. The head and
//! limbs share a skinned mesh. Rigid inserts follow the same pose.
use super::*;
use bevy::render::render_resource::PrimitiveTopology;
use profile::{Dye, Profile};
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
    let own=Profile {style:profile::OWN,..p};
    measure(&mut |_|{
        let mut m=Part::Locks.geometry(own);
        black_box(hair_motion::Hair::bind(&mut m,own));
        black_box(m.finish()).count_vertices()
    },"own hair setup");
    // Once for each person, and again when their build changes.
    let skin=Part::Face.geometry(p);
    measure(&mut |_|black_box(wear::dress(p,&skin)).xyz.len(),"clothes");
    measure(&mut |_|black_box(Part::Face.geometry(p)).xyz.len(),"whole skin");
    measure(&mut |_|{black_box(body_motion::fitted(p,&skin)); skin.xyz.len()},"joints and marks");
}

#[derive(Default)]
struct Paint {
    /// How much each point of the skin belongs to an arm, for what is worn.
    arm: Vec<f32>,
    /// The clothes cut to this skin, from the first time they were needed.
    sewn: std::sync::OnceLock<Box<(Profile,Paint)>>,
    blend: Vec<body::Blend>,
    indices: Vec<u32>,
    guides: Vec<face::hair::Strip>,
    /// Tangents across the locks for hair; for eyes the way their right is,
    /// and how far the normal leans up (see `portrait`).
    across: Vec<[f32;4]>,
    uv: Vec<[f32;2]>,
    /// Where each point lies on the face at rest, for the skin alone.
    plain: Vec<[f32;2]>,
    /// How much light comes through the flesh there, for the skin alone.
    thin: Vec<f32>,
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
        // Round the head from its left to its right, without a turn at the
        // temples. Only under a chin, where that way ends, it is straight on.
        let t=Vec3::Y.cross(n)+Vec3::X*(n.y*n.y);
        let t=(t-n*n.dot(t)).try_normalize().unwrap_or(Vec3::X);
        t.extend(1.).to_array()
    }

    fn tangents(&self)->Vec<[f32;4]> {
        if !self.across.is_empty() {return self.across.clone();}
        if !self.indices.is_empty() {
            let mut all:Vec<_>=self.normals.iter().copied().map(Self::indexed_tangent).collect();
            // The shader reads it from the fourth number.
            for (t,thin) in all.iter_mut().zip(&self.thin) {t[3]+=thin;}
            return all;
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
            // Half the bytes, each time the mesh goes to the graphics card.
            mesh.insert_indices(if mesh.count_vertices()<=usize::from(u16::MAX) {
                bevy::render::mesh::Indices::U16(self.indices.into_iter().map(|i|i as u16).collect())
            } else {bevy::render::mesh::Indices::U32(self.indices)});
        }
        mesh
    }
}

struct Palette {
    skin: Vec3, hair: Vec3, coat: Vec3, leather: Vec3,
}
fn swatch(t:u8, palette:[u32;6])->Vec3 {
    let value=f32::from(t)*0.05;
    let i=(value as usize).min(4);
    tone(palette[i]).lerp(tone(palette[i+1]),value-i as f32)
}

fn complexion(p:Profile)->Vec3 {
    let c=p.dyed(Dye::Skin).map_or_else(||swatch(p.sliders[8],SKINS),|mix|mixed(p,Dye::Skin,mix));
    // Skin is less yellow than a colour chart has it.
    let grey=c.dot(Vec3::new(0.30,0.59,0.11));
    c.lerp(Vec3::splat(grey),0.10)*0.86
}
const SKINS:[u32;6]=[0xf0c4a2,0xe2ab84,0xc98d64,0xa96d49,0x7a4b36,0x50302a];

/// The colour of a hue, a strength and a lightness, each 0 to 1, on what is
/// to have it. What the wheel of the studio shows is what they get.
pub(super) fn mixed(p:Profile,dye:Dye,[hue,strong,light]:[f32;3])->Vec3 {
    let of=|s:f32,v:f32| {
        let c=Color::hsv(hue*360.%360.,s,v).to_linear();
        Vec3::new(c.red,c.green,c.blue)
    };
    let grey=|c:Vec3|c.dot(Vec3::new(0.30,0.59,0.11));
    match dye {
        // Skin keeps to what skin can be: light to dark, and under it a hue.
        Dye::Skin=>{
            let base=swatch((100.*(1.-light)).round() as u8,SKINS);
            let under=of(0.55,1.);
            let under=under/grey(under);
            // No more of a cold hue than leaves the red of blood in it.
            let least=0.80*base.z/base.x;
            let cold=1.-under.x+least*(under.z-1.);
            let most=if cold>0. {((1.-least)/cold).clamp(0.,0.62)} else {0.62};
            let c=base*Vec3::ONE.lerp(under,most*strong);
            c*(grey(base)/grey(c).max(1e-4))
        }
        Dye::Hair=>of(strong,0.10+0.90*light),
        Dye::Eyes=>of(strong,0.24+0.76*light),
        Dye::Lips=>{
            let skin=complexion(p);
            let natural=skin*Vec3::new(0.58,0.185,0.175)+tone(0x4a1c18);
            of(strong,0.20+0.80*light)*(0.54+0.46*skin.x)*0.91+natural*0.09
        }
        Dye::Clothes=>of(strong,0.10+0.88*light),
    }
}

/// The colour something has, however it came by it.
pub(super) fn colour(p:Profile,dye:Dye)->Vec3 {
    if let Some(mix)=p.dyed(dye) {return mixed(p,dye,mix);}
    match dye {
        Dye::Skin=>complexion(p),
        Dye::Hair=>hair_colour(p),
        Dye::Eyes=>tone(profile::IRIS_PALETTE[p.iris_tint()].1),
        Dye::Lips=>lip_colour(p,p.sliders[profile::LIP_COLOUR]),
        Dye::Clothes=>wear::cloth(p),
    }
}

// The studio swatches and the head share this linear-light ramp. Keep the
// original complexion-dependent colour exactly at the centre detent.
pub(super) fn lip_colour(p:Profile, value:u8)->Vec3 {
    let skin=complexion(p);
    let natural=skin*Vec3::new(0.58,0.185,0.175)+tone(0x4a1c18);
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
    let own=p.dyed(Dye::Hair).map_or_else(||swatch(p.sliders[7],[0x1b1716,0x2e211c,0x4a3224,0x74462a,0xa37f52,0xcdb993]),|mix|mixed(p,Dye::Hair,mix));
    // Ash takes the warmth out of it, and copper brings more.
    let tone_of=if p.dyed(Dye::Hair).is_some() {0.} else {p.value(profile::TONE)};
    let own=if tone_of<0. {
        let light=own.dot(Vec3::new(0.30,0.59,0.11));
        own.lerp(light*Vec3::new(0.98,1.0,1.06),-0.92*tone_of)
    } else {own*Vec3::ONE.lerp(Vec3::new(1.45,0.84,0.56),tone_of)};
    // The lightest leaves room for its shine.
    let own=own*(1.-0.28*own.max_element());
    let grey=p.grey();
    own.lerp(tone(0x8d8985).lerp(tone(0xdedad3),grey),(1.25*grey).min(1.))
}

impl Palette {
    fn new(p: Profile) -> Self {
        Self {
            skin: complexion(p),
            hair: hair_colour(p),
            coat: tone([0x406454,0x913e3a,0x68405a,0x385e83,0x8d6131][p.dye_lot()]),
            leather: if p.broad {tone(0x573e39)} else {tone(0x30272a)},
        }
    }
}

#[path="face.rs"]
pub(super) mod face;
#[path="hair_motion.rs"]
mod hair_motion;
pub(super) use hair_motion::{fasten, simulate as move_hair};

#[path="body.rs"]
pub(crate) mod body;
#[path="body_motion.rs"]
mod body_motion;
#[path="stride.rs"]
mod stride;
use stride::Stride;
#[path="growth.rs"]
mod growth;
#[path="infant.rs"]
mod infant;
pub(crate) use infant::Infant;
pub(super) use growth::grow;
use growth::Piece;
#[path="tears.rs"]
mod tears;
pub(super) use tears::weep;
#[path="pupil.rs"]
mod pupil;
pub(super) use pupil::pupils;
#[path="vapour.rs"]
pub(super) mod vapour;
#[path="blood.rs"]
pub(super) mod blood;
pub(super) use body_motion::drape;
use body_motion::{Body,Place,Travel,Wool};

/// A mesh that has changed may lie somewhere else on the graphics card
/// afterwards. Bevy tells its own renderer so a frame too late, and for that
/// frame somebody could be drawn with the body of another. This tells it in
/// the frame it happens.
pub(super) fn announce(mut events:EventReader<AssetEvent<Mesh>>,mut drawn:Query<&mut Mesh3d>,
    mut changed:Local<bevy::platform::collections::HashSet<AssetId<Mesh>>>) {
    changed.clear();
    changed.extend(events.read()
        .filter_map(|e|match e {AssetEvent::Modified {id}=>Some(*id),_=>None}));
    if changed.is_empty() {return;}
    for mut mesh in &mut drawn {
        if changed.contains(&mesh.id()) {mesh.set_changed();}
    }
}

#[path="wear.rs"]
mod wear;

pub(crate) fn insulation(p: Profile) -> f32 {
    wear::Outfit::of(p).insulation(p)
}

/// Dresses somebody: cuts the clothes out of all of the skin, and leaves out
/// of it what they hide.
fn clothe(skin:&mut Paint,p:Profile)->Paint {
    let worn=match skin.sewn.take() {
        Some(sewn) if sewn.0==p=>sewn.1,
        _=>wear::dress(p,skin),
    };
    wear::hide(skin,p);
    worn
}

/// The skirt and what is round the waist. The skirt comes first.
fn waist(m:&mut Paint,p:Profile) {
    if wear::skirted(p) {wear::hang(m,p);}
    wear::girdle(m,p);
}

#[derive(Clone,Copy,Debug,Component)]
pub enum Part { Face, Wear, Mouth, Eyes, Hair, Locks, Waist }
/// The skin comes first: what is worn is bound to its joints.
const PARTS:[Part;7]=[Part::Face,Part::Wear,Part::Mouth,Part::Eyes,Part::Hair,Part::Locks,Part::Waist];

#[cfg(test)]
pub(super) fn outfit_mesh_stats(p: Profile) -> (usize, usize, bool, usize, bool) {
    let wear = Part::Wear.geometry(p);
    let waist = Part::Waist.geometry(p);
    (
        wear.xyz.len(),
        wear.indices.len(),
        wear.xyz.iter().flatten().all(|v| v.is_finite()),
        waist.xyz.len(),
        waist.xyz.iter().flatten().all(|v| v.is_finite()),
    )
}

impl Part {
    fn affected(self,old:Profile,new:Profile)->bool {
        if old.seed!=new.seed || old.broad!=new.broad || old.cloth!=new.cloth || old.era!=new.era || old.noble!=new.noble || old.arms!=new.arms
            || old.sliders[profile::OUTFIT]!=new.sliders[profile::OUTFIT] {return true;}
        // Children grow into another shape altogether.
        if old.years!=new.years && (old.young() || new.young()) {return true;}
        // The cut of them, and what lies under it.
        if matches!(self,Self::Wear|Self::Waist|Self::Face) && (profile::SLEEVES..profile::DRESS_COUNT).any(|i|old.sliders[i]!=new.sliders[i]) {return true;}
        let changed=|i:usize|old.sliders[i]!=new.sliders[i];
        let dyed=|dye:Dye|old.dyed(dye)!=new.dyed(dye);
        // What life changes: the shape of nearly everything, and with the
        // years the colour of the hair.
        let grey=old.grey()!=new.grey();
        if match self {
            Self::Hair|Self::Locks=>grey,
            Self::Mouth=>false,
            Self::Waist|Self::Wear|Self::Face|Self::Eyes=>grey || body::build(old)!=body::build(new),
        } {return true;}
        match self {
            Self::Hair|Self::Locks=>[4,5,6,7,profile::HEADWEAR,profile::NECK,profile::VOLUME,profile::LENGTH].into_iter()
                .chain(profile::MADE..=profile::TONE).chain(profile::TRIM)
                .chain([8,profile::HAIRLINE,profile::FOREHEAD_WIDTH,profile::STREAKS,profile::ENDS]).any(changed) || dyed(Dye::Hair) || dyed(Dye::Skin),
            Self::Waist=>changed(profile::WAIST)||changed(profile::HIPS)||changed(profile::DYE_LOT)||dyed(Dye::Clothes),
            // Whatever changes the shape of the body under them.
            Self::Wear=>[profile::HIPS,profile::CHEST,profile::BREAST,profile::MUSCLE,profile::NECK,profile::SHOULDERS,
                profile::WAIST,profile::LEGS,profile::ARMS,profile::NECK_WIDTH,profile::DYE_LOT,profile::HEADWEAR].into_iter().any(changed) || dyed(Dye::Clothes),
            Self::Face=>dyed(Dye::Skin) || [5,8,profile::HIPS,profile::CHEST,profile::BREAST,profile::MUSCLE,profile::NECK,
                profile::TEXTURE,profile::SHOULDERS,profile::WAIST,profile::LEGS,profile::ARMS,
                profile::NECK_WIDTH,profile::BEARD,profile::BEARD_LENGTH,profile::BROW_SHADE].into_iter().any(changed),
            Self::Eyes=>old.iris!=new.iris || dyed(Dye::Eyes) || dyed(Dye::Skin) || dyed(Dye::Hair)
                || (profile::EYE_WIDTH..=profile::EAR_TURN).any(changed) || [2,3,5,7,8,10,13,profile::NECK,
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
            Self::Wear => m=wear::dress(p,&Self::Face.geometry(p)),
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

/// The hair where it comes out of the skin.
pub(super) fn roots(p:Profile)->Vec3 {Palette::new(p).hair*0.95+tone(0x100904)}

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
    mut oral:Local<face::MouthBuffer>,mut turn:Local<usize>,
    mut meshes:ResMut<Assets<Mesh>>) {
    // Background heads take turns. A listener in close-up needs the same
    // frame as their eyelids, cheeks and mouth, including during silence.
    let (from,mut shaped,mut next_turn)=(*turn,0,None);
    for (k,(parent,part,mesh,lids,mut built)) in pieces.iter_mut().enumerate() {
        let Ok((pose,resident))=roots.get(parent.parent()) else {continue};
        if pose.outside || (pose.lod>=1 && !pose.featured) {continue;}
        if view.portrait() && resident.0!=direct::actor(selection.0) {
            if let Some(mut lids)=lids {lids.0=pose.idle.closed;}
            continue;
        }
        // A studio preview opening must not force the jaw apart on M/B/P.
        let mut next=Built::sample(*part,pose.face,pose.idle.closed,pose.featured);
        let speaking=pose.direction.voiced || pose.direction.articulating;
        if !speaking && matches!(part,Part::Face|Part::Mouth) {
            next.face.open=next.face.open.max(pose.profile.sliders[15] as f32*0.01);
        }
        if matches!(part,Part::Mouth) {
            next.tongue=pose.direction.tongue.sampled(next.face.open,pose.featured);
        }
        if let Some(mut lids)=lids {lids.0=next.closed;}
        if *built==next {continue;}
        // All of the skin is copied to the card for one blink, some five
        // megabytes: not for eyes that are a pixel high.
        if pose.small() && !pose.featured {continue;}
        // Nor for a face that is turned away. It catches up as it comes round.
        if pose.away && !view.portrait() {continue;}
        if matches!(part,Part::Face) && !pose.featured {
            if k<from || shaped>=2 {
                if k>=from {next_turn.get_or_insert(k);}
                continue;
            }
            shaped+=1;
        }
        if let Some(target)=meshes.get_mut(&mesh.0) {
            let mut p=pose.profile;
            if speaking {p.sliders[15]=0;}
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
    *turn=next_turn.unwrap_or(0);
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
    /// A text viseme is active, including a completely closed consonant.
    pub articulating:bool,
    /// A point to turn and face, as in a conversation.
    pub toward:Option<Vec3>,
    /// Hold a settled conversation stance through hand gestures.
    pub planted:bool,
    /// Keep breathing, blinking and turning on real time while the world is still.
    pub awake:bool,
    /// How the feeling sits in the rest of the body.
    pub bearing:chronicles_motion::person::Mood,
    /// A gesture, and how far it has come.
    pub act:Option<chronicles_motion::person::Doing>,
    /// What to look at: somebody's eyes, most often.
    pub look:Option<Vec3>,
    /// A faster fixation during a conversation. The head follows `look`.
    pub eye_target:Option<Vec3>,
    pub reach:Option<chronicles_motion::person::Reach>,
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
    /// They stand too near somebody, and make room without delay.
    pub yields:bool,
    /// They have somebody with a sword before them, and turn their back on
    /// them for no way they go.
    pub fights:bool,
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
    /// Eyes that see nothing any more: where they have come to rest. They do
    /// not blink either.
    pub fixed:Option<Vec2>,
    /// Optional neural/LLM animation drive synced with speech & context.
    pub neural:Option<chronicles_motion::neural::NeuralDrive>,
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
    eye_velocity:Vec2,
    /// Half way to that face: what the shown one goes after.
    toward:face::Expression,
    idle:Idle,
    /// The frame of the stride the studio showed last.
    shown:Option<f32>,
    previous:Vec3,
    /// Where they are drawn, and how fast that goes: behind the place the
    /// world has them at while they gather pace, and slowing down into it.
    trail:chronicles_motion::gait::Trail,
    /// How they come round to another way, and which one that is.
    swivel:chronicles_motion::swivel::Swivel,
    bound:Option<f32>,
    /// How far they have stepped up to somebody, and how fast they go.
    aside:Vec3,
    pace:Vec3,
    /// What this frame brings: nothing passes while their world stands still.
    stride:Stride,
    body:Body,
    /// How the hair is worn.
    dress:hair_motion::Dress,
    tears:tears::Tears,
    sight:pupil::Sight,
    profile:Profile,
    study:bool,
    /// How far the body lies from the place it belongs to, for a camera that
    /// goes after it.
    slip:Vec3,
    /// Crowd performance LOD: 0 = full detail, 1 = mid (staggered), 2 = far, 3 = culled.
    pub(super) lod: u8,
    /// Local cold air at the resident, independent of the camera.
    pub(super) frost_air: f32,
    /// Accumulated elapsed seconds skipped on staggered distant IK frames.
    lod_dt: f32,
    /// Metres that one pixel of the picture covers where they stand.
    grain: f32,
    /// Detailed expression sampling is for close shots. A distant soldier
    /// can still have an active gesture without uploading a new face.
    featured: bool,
    outside: bool,
    /// Only the back of the head is seen.
    away: bool,
}

impl Pose {
    /// Whether they are drawn so small that nobody sees them blink: the gap
    /// between the lids is about a centimetre.
    fn small(&self)->bool {self.grain>0.0065}
}

/// Whether a head there that is turned so shows this lens no part of its face.
fn turned_away(at:Vec3,turn:Quat,(eye,lens,_):(&Transform,&Projection,&Camera))->bool {
    let to=match lens {
        Projection::Orthographic(_)=>-*eye.forward(),
        _=>(eye.translation-at).normalize_or_zero(),
    };
    (turn*Vec3::Z).dot(to)< -0.35
}

/// Metres to a pixel at `at`, for somebody seen through this lens.
fn grain(at:Vec3,(eye,lens,camera):(&Transform,&Projection,&Camera))->f32 {
    let lines=camera.physical_viewport_size().map_or(900.,|s|s.y.max(1) as f32);
    match lens {
        Projection::Orthographic(o)=>o.area.height()/lines,
        Projection::Perspective(p)=>2.*eye.translation.distance(at)*(p.fov*0.5).tan()/lines,
        _=>0.,
    }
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

/// A fixation starts rapidly and brakes as it arrives. An interrupted
/// glance keeps momentum without overshooting the edge of the socket.
fn aim_eyes(value:Vec2, velocity:&mut Vec2, target:Vec2, dt:f32)->Vec2 {
    let rate=48.;
    let dt=dt.clamp(0.,0.1);
    let decay=(-rate*dt).exp();
    let error=value-target;
    let drive=*velocity+error*rate;
    *velocity=(*velocity-drive*(rate*dt))*decay;
    let next=target+(error+drive*dt)*decay;
    let bounded=next.clamp(Vec2::NEG_ONE,Vec2::ONE);
    if next.x!=bounded.x {velocity.x=0.;}
    if next.y!=bounded.y {velocity.y=0.;}
    bounded
}

/// One step from the face `now`, by way of the one `between`, to `goal`: two
/// eases in a row, so that no muscle starts or stops with a jerk. Blood takes
/// longer to rise into the cheeks than they take to move.
fn settle(between:face::Expression,now:face::Expression,goal:face::Expression,dt:f32)->(face::Expression,face::Expression) {
    if dt<=0. {return (between,now);}
    let by=|rate:f32| -(-rate*dt).exp_m1();
    let step=|from:face::Expression,to:face::Expression| {
        let on=from.pass(to,by(20.),by(15.),by(30.));
        face::Expression {blush:from.blush+(to.blush-from.blush)*by(5.),..on}
    };
    // Integrate the two cascaded stages exactly for a constant target.
    // The first stage moves during this interval, so the second must use
    // its starting value and the integrated contribution r*dt*exp(-r*dt).
    let carry=|r:f32| (r*dt)/(r*dt).exp_m1();
    let mut mean=goal.pass(between,carry(20.),carry(15.),carry(30.));
    mean.blush=goal.blush+(between.blush-goal.blush)*carry(5.);
    (step(between,goal),step(now,mean))
}

impl Pose{
    /// Where the world has them, and where they stand with their own steps.
    pub(super) fn home(&self)->Vec3 {self.trail.at}
    pub(super) fn at(&self)->Vec3 {self.trail.at+self.aside}
    pub(super) fn turned(&self)->Quat {Quat::from_rotation_y(self.facing)}
    pub(super) fn aside(&self)->Vec3 {self.aside}
    /// Where joint `b` is in the world.
    pub(super) fn joint(&self,b:usize)->Vec3 {self.body.at(b)}
    /// How big they are next to the figure they are made from.
    pub(super) fn size(&self)->f32 {self.profile.scale()}
    pub(super) fn slip(&self)->Vec3 {self.slip}
    /// Where a wound at `place` is and which way it faces, in the world, and
    /// where that is on the body at rest.
    pub(super) fn wound(&self,place:chronicles_motion::ail::Place)->(Vec3,Vec3,Vec3) {
        let (body,joints)=(&self.body.person.body,self.body.person.joints());
        let spot=chronicles_motion::together::wound(&body.skeleton,&body.marks,place);
        let (at,out)=spot.now(&body.skeleton,joints);
        let here=self.body.place();
        (here.point(at),(here.point(at+out)-here.point(at)).normalize_or(Vec3::Y),spot.at)
    }
    /// The middle of the palm of a hand, in the world.
    pub(super) fn palm(&self,side:usize)->Vec3 {
        use chronicles_motion::bone::{self,HAND};
        self.joint(bone::of(side,HAND)).lerp(self.joint(bone::finger(side,1,0)),0.7)
    }
    /// Under the chin, a little to one side, in the world.
    /// Mouth, brow and both cheeks, in the world.
    pub(super) fn places(&self)->[Vec3;4] {
        let (body,joints)=(&self.body.person.body,self.body.person.joints());
        let m=&body.marks;
        [m.mouth,m.brow,m.cheek[0],m.cheek[1]].map(|s|self.body.place().point(s.now(&body.skeleton,joints).0))
    }
    pub(super) fn chin(&self,side:f32)->Vec3 {
        let down=self.body.head().rotation*Vec3::new(0.007*side,-0.111,0.004);
        self.body.place().point(self.eye_center()+down)
    }
    /// The knife in the armed hand: where it is and how it is turned, with
    /// the blade along y and its edge along x.
    pub(super) fn knife(&self)->Transform {
        let (at,way,face)=chronicles_motion::together::knife(&self.body.person.body.skeleton,self.body.person.joints());
        let turn=Quat::from_mat3(&Mat3::from_cols(way.cross(face).normalize(),way,face.reject_from(way).normalize()));
        let here=self.body.place();
        Transform::from_translation(here.point(at)).with_rotation(Quat::from_rotation_y(here.facing)*turn).with_scale(Vec3::splat(here.scale))
    }
    /// What this one of the two has in the hand to give, or has been given.
    pub(super) fn gift(&self,c:&chronicles_motion::together::Common,part:usize)->Option<(chronicles_motion::together::Gift,Transform)> {
        let person=&self.body.person;
        let (what,at,up,along,size)=chronicles_motion::together::gift(c,part,&person.body.skeleton,person.joints())?;
        if size<0.01 {return None;}
        let place=self.lays(at,up,along);
        Some((what,place.with_scale(place.scale*size)))
    }
    /// The woodcutting axe held in the right hand: local +Y runs up the haft
    /// along the closed fist's thumb axis, and local +Z faces forward out of
    /// the knuckles along the sharpened cutting edge.
    pub(super) fn axe(&self)->Transform {
        use chronicles_motion::bone;
        let s=&self.body.person.body.skeleton;
        let joints=self.body.person.joints();
        let hand=&joints.all[bone::of(0,bone::HAND)];
        let p=&s.palm[0];
        let at=hand.at+hand.turn*(p.along*0.068+p.face*0.018);
        let up=(hand.turn*(p.thumb*0.94+p.along*0.34)).normalize_or(Vec3::Y);
        let fwd=(hand.turn*p.along).reject_from(up).normalize_or(Vec3::Z);
        let right=up.cross(fwd).normalize_or(Vec3::X);
        let fwd=right.cross(up).normalize_or(Vec3::Z);
        let turn=Quat::from_mat3(&Mat3::from_cols(right,up,fwd));
        let here=self.body.place();
        Transform::from_translation(here.point(at)).with_rotation(Quat::from_rotation_y(here.facing)*turn).with_scale(Vec3::splat(here.scale))
    }
    /// A sword in the right hand: +Y goes to the point and +Z to the edge.
    pub(super) fn sword(&self)->Transform {
        use chronicles_motion::{bone,sword::LIES};
        let hand=&self.body.person.joints().all[bone::of(0,bone::HAND)];
        let p=&self.body.person.body.skeleton.palm[0];
        let at=hand.at+hand.turn*(p.along*0.068+p.face*0.018);
        let up=(hand.turn*(p.along*LIES[0]+p.thumb*LIES[1])).normalize_or(Vec3::Y);
        self.lays(at,up,hand.turn*p.along)
    }
    /// Its hilt in the scabbard at the left hip, wherever the hips are.
    pub(super) fn belt(&self)->Transform {
        use chronicles_motion::{bone::PELVIS,marks::Spot,sword::{HANGS,HILT}};
        let body=&self.body.person.body;
        let spot=Spot{bone:PELVIS,at:HILT,out:HANGS};
        let (at,up)=spot.now(&body.skeleton,self.body.person.joints());
        self.lays(at,up,Vec3::NEG_Y)
    }
    /// Something laid along `up` with its edge to `edge`, both as the body
    /// has them.
    fn lays(&self,at:Vec3,up:Vec3,edge:Vec3)->Transform {
        let edge=edge.reject_from(up).normalize_or(Vec3::Z);
        let turn=Quat::from_mat3(&Mat3::from_cols(up.cross(edge),up,edge));
        let here=self.body.place();
        Transform::from_translation(here.point(at)).with_rotation(Quat::from_rotation_y(here.facing)*turn).with_scale(Vec3::splat(here.scale))
    }
    /// Something as big as a fist, held in the right hand.
    pub(super) fn fist(&self)->Transform {
        use chronicles_motion::bone;
        let hand=&self.body.person.joints().all[bone::of(0,bone::HAND)];
        let p=&self.body.person.body.skeleton.palm[0];
        let at=hand.at+hand.turn*(p.along*0.078+p.face*0.046);
        let here=self.body.place();
        Transform::from_translation(here.point(at)).with_rotation(Quat::from_rotation_y(here.facing)*hand.turn).with_scale(Vec3::splat(here.scale))
    }
    /// Something between both hands, or `high` on the right shoulder: 0 to 1.
    pub(super) fn burden(&self,high:f32)->Transform {
        use chronicles_motion::bone::{self,ARM};
        let (up,turn)=(Vec3::Y,self.turned());
        let low=self.palm(0).midpoint(self.palm(1));
        if high<=0. {return Transform::from_translation(low).with_rotation(turn);}
        let at=self.joint(bone::of(0,ARM))+up*0.115+turn*Vec3::new(0.01,0.,0.03);
        let on=turn*Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        // Up and round in a curve, not through the chest.
        let arc=turn*Vec3::new(-0.10,0.04,0.16)*(4.*high*(1.-high));
        Transform::from_translation(low.lerp(at,high)+arc).with_rotation(turn.slerp(on,high))
    }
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
    /// Which way the head looks, in the world.
    pub(super) fn gaze(&self)->Vec3 {self.turned()*(self.body.head().rotation*Vec3::Z)}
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
    /// How far they are out of breath, 0 to 1.
    pub(super) fn winded(&self)->f32 {self.body.person.winded()}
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
    let long=!profile::cropped(p);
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
    cloth: Handle<cloth::Cloth>,
    eyes: Handle<portrait::Portrait>,
    strands: Handle<portrait::Portrait>,
    /// What everybody's skin begins as. Each has their own, for the tears
    /// and the colour that only they have.
    skin: Option<portrait::Portrait>,
    roster_key: Option<(u64, usize, chronicles_mind::era::Era)>,
    has_folk: bool,
    /// The turn of [`gear::Store`] they were last dressed for.
    gear: u32,
    /// Whoever comes while the game goes on is made on other threads, and
    /// seen when they are done.
    coming: std::collections::BTreeMap<CharacterId,(Profile,bevy::tasks::Task<Drawn>)>,
}

/// All that is drawn of somebody, ready to be put into the world.
struct Drawn {
    fit:(chronicles_motion::rig::Skeleton,chronicles_motion::marks::Marks),
    pieces:Vec<(Piece,Mesh)>,
}

impl Drawn {
    fn new(p:Profile)->Self {
        let mut skin=Part::Face.geometry_mode(p,false);
        let fit=body_motion::fitted(p,&skin);
        let mut worn=Some(clothe(&mut skin,p));
        let mut skin=Some(skin);
        let pieces=PARTS.into_iter().map(|part| {
            let mut made=Piece::new(part,p,match part {
                Part::Face=>skin.take(),
                Part::Wear=>worn.take(),
                _=>None,
            }.unwrap_or_else(||part.geometry(p)));
            let mesh=made.mesh();
            (made,mesh)
        }).collect();
        Self {fit,pieces}
    }
}

impl Cast {
    /// Whoever is new, if they are done. They are begun when first asked for.
    fn arrives(&mut self,id:&CharacterId,p:Profile,pool:&bevy::tasks::AsyncComputeTaskPool)->Option<Drawn> {
        use bevy::tasks::{block_on,poll_once};
        if let Some((from,mut task))=self.coming.remove(id).filter(|c|c.0==p) {
            if let Some(made)=block_on(poll_once(&mut task)) {return Some(made);}
            self.coming.insert(id.clone(),(from,task));
        } else {
            self.coming.insert(id.clone(),(p,pool.spawn(async move {Drawn::new(p)})));
        }
        None
    }

    pub(super) fn invalidate(&mut self) {
        self.roster_key = None;
        self.has_folk = false;
    }
}

type BindPoses=bevy::render::mesh::skinning::SkinnedMeshInverseBindposes;

#[allow(clippy::too_many_arguments,clippy::type_complexity)] // Bevy system parameters
pub(super) fn populate(mut commands:Commands, session:Res<SimulationSession>, mut cast:ResMut<Cast>,
    mut meshes:ResMut<Assets<Mesh>>, mut materials:ResMut<Assets<StandardMaterial>>, mut portraits:ResMut<Assets<portrait::Portrait>>,
    art:(ResMut<Assets<Image>>,Res<studio::Edits>,Res<studio::Editor>,Res<ResidentSelection>,Option<Res<folk::Folk>>),
    mut binds:ResMut<Assets<BindPoses>>, mut cloths:ResMut<Assets<cloth::Cloth>>, mut roots:Query<(Entity,&ResidentVisual,&mut Pose,&mut Transform)>,
    pieces:Query<(Entity,&ChildOf,&Part,&Mesh3d)>) {
    let (mut images,edits,editor,selection,folk)=art;
    // Nobody who is not of age, whatever was asked for before.
    let selected=editor.study(selection.0).filter(|_|folk.as_deref().is_none_or(|f|!f.minor(selection.0)));
    let world=session.0.world();
    let active_era=roster::era();
    let roster_key=Some((roster::world_seed(),world.characters.len(),active_era));
    let has_folk=folk.is_some();
    let gear=folk.as_ref().map_or(0,|f|f.gear.turn);
    if cast.cached.as_ref()==Some(&world.parentage) && cast.edits==*edits && cast.study==selected && cast.roster_key==roster_key && cast.has_folk==has_folk && cast.gear==gear
        && !cast.coming.values().any(|c|c.1.is_finished()) { return; }
    // A whole town is made at once, behind the curtain.
    let strangers=(0..roster::len()).filter(|&i|!roots.iter().any(|r|r.1.0==roster::id(i))).count();
    let pool=bevy::tasks::AsyncComputeTaskPool::try_get().filter(|_|!cfg!(test) && cast.cached.is_some() && strangers<=6);
    cast.coming.retain(|id,_|world.characters.contains_key(id));
    cast.study=selected;
    cast.edits=(*edits).clone();
    cast.roster_key=roster_key;
    cast.has_folk=has_folk;
    cast.gear=gear;
    if cast.cached.is_none() {
        let material=surface::material(&mut images);
        cast.eyes=portraits.add(portrait::eyes(&material));
        cast.strands=portraits.add(portrait::material(&material,true));
        cast.skin=Some(portrait::material(&material,false));
        cast.material=materials.add(material);
        cast.cloth=cloths.add(cloth::material(&mut images));
    }
    cast.cached=Some(world.parentage.clone());
    let mut sexes=std::collections::BTreeMap::new();
    if roster::is_procedural() && let Some(folk)=folk.as_deref() {
        let count=roster::len().min(folk.minds_slice().len());
        for i in 0..count {
            if let Some(person)=folk.society.get(folk.mind(i)) {
                sexes.insert(roster::id(i),person.sex==chronicles_mind::soul::Sex::Male);
            }
        }
    }
    cast.profiles=profile::build_with_sex_era(world,roster::world_seed(),&edits,&sexes,active_era);
    if roster::is_procedural() && active_era>chronicles_mind::era::Era::Paleolithic && let Some(folk)=folk.as_deref() {
        // Whoever rules is dressed for it. The player wears what they chose.
        for i in 1..roster::len().min(folk.minds_slice().len()) {
            if let Some(p)=cast.profiles.get_mut(&roster::id(i)) {
                p.noble=folk.nobility(i);
                p.arms=folk.arms(i);
                if (p.noble>0 || p.arms>0) && !edits.0.contains_key(&roster::id(i)) {p.sliders[profile::HEADWEAR]=50;}
                if p.arms>0 {
                    // Nothing hangs out from under a helmet.
                    p.sliders[profile::LENGTH]=p.sliders[profile::LENGTH].min(12);
                    p.sliders[profile::VOLUME]=p.sliders[profile::VOLUME].min(8);
                }
            }
        }
    }
    if let Some(folk)=folk.as_deref() {
        // What was taken from others lies over their own. The studio shows theirs.
        let study=cast.study.clone();
        for (id,p) in cast.profiles.iter_mut().filter(|(id,_)|study.as_ref()!=Some(id)) {folk.gear.dresses(id,p);}
    }
    // Under a helmet that they chose no more hangs out than under one they serve in.
    for p in cast.profiles.values_mut().filter(|p|p.headwear()==profile::Hat::Helmet) {
        p.sliders[profile::LENGTH]=p.sliders[profile::LENGTH].min(12);
        p.sliders[profile::VOLUME]=p.sliders[profile::VOLUME].min(8);
    }
    // Despawn stale resident visuals after a save load or roster switch.
    for (entity,r,_,_) in &roots {
        if !world.characters.contains_key(&r.0) {
            commands.entity(entity).despawn();
        }
    }
    for i in 0..roster::len() {
        let id=roster::id(i);
        let Some(&p)=cast.profiles.get(&id) else {continue};
        let study=cast.study.as_ref()==Some(&id);
        let mut reuse=None;
        let mut skin=None;
        let found=roots.iter_mut().find(|(_,r,_,_)|r.0==id);
        // An edit keeps what life has made of them, which goes on in `grow`.
        let life=match &found {
            _ if study=>profile::PLAIN,
            Some((_,_,old,_)) if !old.study && !old.profile.young()=>(old.profile.weight,old.profile.years),
            _=>growth::lived(folk.as_deref(),i,profile::PLAIN),
        };
        let p=p.lived(life).childlike();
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
        let mut drawn=None;
        if let Some(pool)=pool.filter(|_|reuse.is_none() && !study) {
            drawn=cast.arrives(&id,p,pool);
            if drawn.is_none() {continue;}
        }
        let root=if let Some((entity,_))=reuse {entity} else {
            let body=match drawn.as_ref() {
                Some(d)=>Body::with(p,d.fit.clone(),previous),
                None=>Body::new(p,skin.insert(Part::Face.geometry_mode(p,study)),previous),
            };
            commands.spawn((ResidentVisual(id),vapour::Exhale::default(),Visibility::default(),
                Transform::from_translation(previous).with_scale(Vec3::splat(p.scale())),
                Pose {study,idle:Idle::default(),facing:0.,landing:None,direction:Direction::default(),face:face::Expression::default(),
                    smile_velocity:0.,eye_velocity:Vec2::ZERO,toward:default(),shown:None,previous,trail:chronicles_motion::gait::Trail::new(previous),swivel:default(),bound:None,aside:Vec3::ZERO,pace:Vec3::ZERO,slip:Vec3::ZERO,stride:Stride::default(),body,dress:hair_motion::Dress::default(),
                    tears:tears::Tears::new(p.seed),sight:default(),profile:p,lod:0,lod_dt:0.,grain:0.,away:false,featured:false,outside:false,frost_air:0.,})).id()
        };
        // The clothes are cut to all of the skin before any of it is hidden.
        let mut worn=None;
        if let Some(skin)=skin.as_mut().filter(|_|!study) {
            if reuse.as_ref().is_none_or(|(_,before)|Part::Wear.affected(*before,p)) {worn=Some(clothe(skin,p));}
            else {wear::hide(skin,p);}
        }
        // They go with the skin: all hang on one set of joints.
        let mut rig=None;
        for part in PARTS {
            if study && matches!(part,Part::Waist|Part::Wear) {continue;}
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
                            .into_iter().chain(profile::EYE_WIDTH..=profile::EAR_TURN).chain(profile::FINER).any(|i|before.sliders[i]!=p.sliders[i])
                        || before.dyed(Dye::Lips)!=p.dyed(Dye::Lips) || before.dyed(Dye::Hair)!=p.dyed(Dye::Hair)) {
                        commands.entity(piece).insert(Built {closed:u8::MAX,..default()});
                    }
                    continue;
                }
                Some((piece,mesh.0.id()))
            }else{None};
            if existing.is_none() && matches!(part,Part::Face) {rig=Some(body::bind(&mut commands,root,&mut binds));}
            let (made,mesh)=if let Some(d)=drawn.as_mut() {d.pieces.remove(0)} else {
                let mut made=Piece::new(part,p,match part {
                    Part::Face=>skin.take().unwrap_or_else(||part.geometry_mode(p,study)),
                    Part::Wear=>worn.take().unwrap_or_else(||part.geometry(p)),
                    _=>part.geometry(p),
                });
                let mesh=made.mesh();
                (made,mesh)
            };
            let mut entity=if let Some((piece,handle))=existing {
                meshes.insert(handle,mesh);
                commands.entity(piece)
            } else {
                let mut entity=commands.spawn((ChildOf(root),part,RenderLayers::layer(0).with(1),Mesh3d(meshes.add(mesh))));
                match part {
                    Part::Eyes=>entity.insert(MeshMaterial3d(cast.eyes.clone())),
                    Part::Wear|Part::Waist=>entity.insert(MeshMaterial3d(cast.cloth.clone())),
                    Part::Hair|Part::Locks=>entity.insert(MeshMaterial3d(cast.strands.clone())),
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
            if matches!(part,Part::Face|Part::Wear|Part::Waist) && let Some(rig)=&rig {entity.insert(rig.clone());}
        }
    }
}

#[derive(Default)]
pub(super) struct CrowdFrame {
    tick: u32,
    actors: Vec<Option<Entity>>,
    at: Vec<Option<Vec3>>,
    lies: Vec<Option<[Vec3;2]>>,
}

// Conservative sphere around a standing or fallen body. Keep the skeleton
// and its shadow moving when the expensive surface motion is off screen.
fn outside_view(at:Vec3,radius:f32,eye:&Transform,lens:&Projection)->bool {
    let local = eye.rotation.inverse() * (at-eye.translation);
    match lens {
        Projection::Perspective(p) => {
            let y = (0.5*p.fov).tan();
            let x = y*p.aspect_ratio;
            let beyond = |d:f32, slope:f32| d.abs() + local.z*slope > radius*(1.+slope*slope).sqrt();
            local.z>radius || beyond(local.x,x) || beyond(local.y,y)
        }
        Projection::Orthographic(o) => {
            let p = local.truncate();
            p.cmplt(o.area.min-Vec2::splat(radius)).any() || p.cmpgt(o.area.max+Vec2::splat(radius)).any()
        }
        _=>false,
    }
}

#[allow(clippy::too_many_arguments,clippy::type_complexity)] // Bevy system parameters
pub(super) fn animate(motor:Option<Res<direct::Control>>,editor:Res<studio::Editor>,view:Res<viewpoint::View>,time: Res<Time>,session:Res<SimulationSession>,
    real:Option<Res<Time<Real>>>,player:Option<Res<market::Player>>,selection:Res<ResidentSelection>,
    (speed, settings, talk, cinema, folk): (Option<Res<SimulationSpeed>>, Option<Res<settings::Settings>>, Option<Res<talk::Talk>>, Option<Res<cinema::Cinema>>, Option<Res<folk::Folk>>),
    camera: Query<(&Transform, &Projection, &Camera), water_view::mirror::MainCamera>,
    mut frame: Local<CrowdFrame>,
    mut hairdos:ResMut<Hairdos>,mut together:ResMut<talk::Together>,
    mut roots:Query<(Entity,&mut Transform,&mut Pose,&ResidentVisual),(Without<Part>,Without<Camera3d>)>,
    mut pieces:Query<(&ChildOf,&Part,&mut Transform,&mut Visibility),(Without<Pose>,Without<Camera3d>)>) {
    let CrowdFrame {tick:frame, actors:crowd, at, lies} = &mut *frame;
    *frame = frame.wrapping_add(1);
    let cam_cull = camera
        .single()
        .ok()
        .and_then(|(t, p, _)| viewpoint::CameraCull::from_camera((t, p), &view, Some(&editor)));
    // Faces answer on real time, so they still move while the world stands still.
    let wall=real.as_ref().map_or(time.delta_secs(),|r|r.delta_secs()).min(0.1);
    let dt=time.delta_secs();
    let running=!session.0.is_paused() && !editor.open && dt>0.;
    let me=player.map(|p|direct::actor(p.index));
    // What the studio has the one in it do: they may walk or run on the spot.
    let moves=editor.moves().filter(|_|view.full_length() && view.study().is_none());
    let goes=moves.and_then(studio::Move::pace);
    let afloat=|p:Vec3| motor.as_ref().is_some_and(|c|c.afloat(p.x,p.z));
    let height=|x:f32,z:f32| motor.as_ref().map(|c|c.ground_y(x,z));
    // The player may be on another floor than whoever is in the same house.
    let own=|mine:bool,x:f32,z:f32| if mine {motor.as_ref().map(|c|c.own_ground(x,z))} else {height(x,z)};
    let count=roster::len();
    crowd.clear();
    crowd.resize(count,None);
    at.clear();
    at.resize(count,None);
    lies.clear();
    lies.resize(count,None);
    let known=|id:&CharacterId| roster::index_of(id);
    let open=|p:Vec3| talk::footing(motor.as_deref(),p);
    let mut others=stride::Crowd {at:std::mem::take(at),lies:std::mem::take(lies),open:&open};
    let mut focus_pos=Vec3::ZERO;
    for (_,t,pose,resident) in &roots {
        if me.as_ref()==Some(&resident.0) {focus_pos=t.translation;}
        let Some(i)=known(&resident.0).filter(|_|!pose.direction.buried) else {continue};
        if i<others.at.len() {
            others.at[i]=Some(pose.at());
            others.lies[i]=pose.direction.down.map(|_|pose.length());
        }
    }
    let lod_tiers=settings.as_deref().map_or([14.0,32.0,65.0],|s|{
        let t=s.lod_quality.npc_tiers();
        [t[0],t[1],s.npc_cull_distance()]
    });
    let filmed=cinema.and_then(|c|c.fixed).map(|[eye,_]|eye);
    let talking_partner=talk.as_deref().and_then(|t|t.session.as_ref()).map(|s|s.partner);
    for (entity,t,mut pose,resident) in &mut roots {
        let who=known(&resident.0);
        if let Some(i)=who && i<crowd.len() {crowd[i]=Some(entity);}
        // Compute distance-based crowd LOD so distant NPCs skip expensive hair/cloth/IK.
        // During an active player conversation, cull bystanders so the GPU/CPU serves the LLM.
        let dist=t.translation.distance(focus_pos);
        // A film may look at somebody the player is nowhere near.
        let dist=filmed.map_or(dist,|eye|dist.min(t.translation.distance(eye)));
        pose.grain=camera.single().map_or(0.,|c|grain(t.translation+Vec3::Y*1.5,c));
        pose.away=camera.single().is_ok_and(|c|turned_away(t.translation+Vec3::Y*1.5,
            Quat::from_rotation_y(pose.body.place().facing)*pose.body.person.body.joints.all[chronicles_motion::bone::HEAD].turn,c));
        let thrown=who.and_then(|i|together.thrown_state(i));
        let in_talk=talking_partner.is_some_and(|partner|
            me.as_ref()==Some(&resident.0) || who==Some(partner) || pose.direction.awake
                || who.is_some_and(|i|together.busy(i)));
        let mount=motor.as_ref().and_then(|c|c.rides).filter(|_|me.as_ref()==Some(&resident.0));
        let performance = editor.open || view.portrait() || in_talk || filmed.is_some();
        let [feet,head] = pose.length();
        let span = head.distance(feet);
        pose.outside = !performance && span>0. && camera.single().is_ok_and(|(eye,lens,_)|
            outside_view(head.midpoint(feet),span,eye,lens));
        pose.featured = performance || (pose.direction.awake && !pose.small() && !pose.outside);
        let important=editor.open || view.portrait() || (pose.featured && pose.direction.awake) || thrown.is_some()
            || who.is_some_and(|i|together.busy(i))
            || me.as_ref()==Some(&resident.0) || who==Some(selection.0);
        pose.lod=if talking_partner.is_some() && !editor.open {
            if in_talk {0} else {3}
        } else if important {
            0
        } else if cam_cull.is_some_and(|c| c.behind(t.translation.xz(), 5.0)) {
            3
        } else {
            let mut lod = if dist<=lod_tiers[0] {0}
                else if dist<=lod_tiers[1] {1}
                else if dist<=lod_tiers[2] {2}
                else {3};
            if lod < 2 && cam_cull.is_some_and(|c| c.outside_cone(t.translation.xz(), 1.25, 10.0)) {
                lod = 2;
            }
            lod
        };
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
        // The player's body answers the keys at once.
        pose.trail.brisk=me.as_ref()==Some(&resident.0);
        pose.stride=Stride {passed,position,moved,jumped,..default()};
        if role.is_none_or(|r|r==talk::Role::Free) && thrown.is_none() && mount.is_none() {pose.goes(running,dt,wall,&afloat,(who,&others));}
    }
    // Two who hold each other go as one.
    for pair in &mut together.pairs {
        let [Some(a),Some(b)]=pair.who().map(|i|crowd[i]) else {continue};
        if let Ok([mut a,mut b])=roots.get_many_mut([a,b]) {stride::both(pair,[&mut a.2,&mut b.2],&others);}
    }
    // Everyone now has a route based on the same snapshot of the crowd.
    // The independent bodies can solve in parallel, then the joined pairs
    // still advance together with their original contact constraints.
    let together=&*together;
    let tick=*frame;
    let advance=|(_,mut t,mut pose,resident):(Entity,Mut<Transform>,Mut<Pose>,&ResidentVisual)| {
        let who=known(&resident.0);
        let direction=pose.direction;
        let gallery=who.and_then(|i|folk.as_deref()?.escort.underground(i));
        let walker=who.and_then(|i|motor.as_deref()?.walker(i));
        let drop=walker.and_then(build::aloft::Aloft::descent).filter(|_|!editor.open && direction.down.is_none());
        let mut s=pose.stride;
        let borne=who.and_then(|i|together.role(i))==Some(talk::Role::Borne);
        let mount=motor.as_ref().and_then(|c|c.rides).filter(|_|me.as_ref()==Some(&resident.0));
        if let Some(r)=mount {
            // Whatever carries them says where they are.
            s.afloat=false;
            s.flat=true;
            s.level=r.root.y;
            pose.trail.led(r.root,Vec3::ZERO);
            pose.facing=r.facing;
            pose.previous=r.root;
            t.translation=r.root;
            t.rotation=Quat::from_rotation_y(r.facing);
            s.travel=Travel::Carried;
            s.place=Place {root:t.translation,facing:r.facing,scale:pose.profile.scale()};
        } else if let Some(th)=who.and_then(|i|together.thrown_state(i)) {
            s.afloat=afloat(th.pos);
            s.flat=s.afloat || view.portrait();
            s.level=height(th.pos.x,th.pos.z).unwrap_or(th.pos.y)+if s.afloat {0.09} else {0.};
            pose.trail.led(th.pos.with_y(s.level),Vec3::ZERO);
            pose.facing=th.facing;
            t.translation=Vec3::new(th.pos.x,th.pos.y.max(s.level),th.pos.z);
            t.rotation=Quat::from_rotation_y(th.facing);
            s.travel=Travel::Carried;
            s.place=Place {root:t.translation,facing:th.facing,scale:pose.profile.scale()};
        } else {
            let stand=pose.at();
            s.afloat=walker.is_none() && gallery.is_none() && afloat(stand);
            s.flat=s.afloat || view.portrait() || gallery.is_some() || drop.is_some();
            s.level=gallery.zip(motor.as_deref()).map(|(v,c)|c.cavern(v,stand.x,stand.z).0)
                .or_else(||walker.and_then(|a|a.floor_at(stand.xz()+motor.as_deref()?.origin.as_vec2())))
                .or_else(||own(me.as_ref()==Some(&resident.0),stand.x,stand.z)).unwrap_or(s.position.y)+if s.afloat {0.09} else {0.};
            t.translation=stand.with_y(s.level);
            t.rotation=Quat::from_rotation_y(pose.facing);
            s.place=Place {root:t.translation,facing:pose.facing,scale:pose.profile.scale()};
            if s.jumped || s.afloat || borne || drop.is_some() {s.travel=Travel::Carried;}
        }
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
        } else if let Some(pace)=goes.filter(|_|!pose.study && who==Some(selection.0)) {
            s.travel=Travel::OnTheSpot(pace);
            pose.body.runs(pace>2.5);
        }
        pose.shown=stride;

        // Eyes and speech react faster than cheeks and brows.
        let mut goal=direction.mood;
        let bare=pose.study;
        let mut mood=if bare {still()} else {direction.bearing};
        pose.frost_air=0.;
        let mut chilled=false;
        if !bare && !editor.open && !direction.buried && pose.lod<3
            && let (Some(i),Some(folk))=(who,folk.as_deref()) {
            let (shiver,air)=folk.frost(i);
            pose.frost_air=air;
            chilled=shiver>=0.5 && !s.afloat && !s.jumped;
            mood.shiver=mood.shiver.max(shiver);
            mood.closed=mood.closed.max(shiver);
            mood.tense=mood.tense.max(shiver);
            // Ease the brows and eyelids along with the usual expression.
            // Keep voiced consonants and vowels free of lip compression.
            goal.knit=goal.knit.max(0.32*shiver);
            goal.squint=goal.squint.max(0.24*shiver);
            if !direction.articulating && !direction.voiced && direction.speech<=0. {
                goal.press=goal.press.max(0.28*shiver);
                goal.chin=goal.chin.max(0.18*shiver);
            }
        }
        if let Some((air,recovery))=drop {
            let reach=(air*2.).min(1.)*(1.-recovery);
            goal.smile*=1.-reach;
            goal.open=goal.open.max(0.48*reach);
            goal.inner=goal.inner.max(0.65*reach);
            goal.lids=goal.lids.max(0.72*reach*(1.-air*air));
            goal.squint=goal.squint.max((std::f32::consts::PI*recovery).sin());
        }
        // Speech parts the lips over whatever the mood holds.
        goal.open=goal.open.max(direction.speech);
        let gaze=std::mem::take(&mut goal.gaze);
        // A face sets off softly and settles softly, the eyes before the mouth.
        // A nod or a laugh moves the head quicker than a face settles.
        let (toward,mut eased)=settle(pose.toward,pose.face,goal,wall);
        pose.toward=toward;
        eased.smile=ease_smile(pose.face.smile,&mut pose.smile_velocity,goal.smile,wall);
        let fast=pose.face.lerp(goal,1.-(-28.*wall).exp());
        if direction.voiced {
            // The synthesizer already blends phones and measures their energy.
            // A second time filter here would lag releases and miss closures.
            eased.open=goal.open;
            eased.round=goal.round;
        } else if direction.articulating || direction.speech>0. {
            // Let consonants close cleanly even when the text advances fast.
            eased.open=if goal.open<=0.001 {
                pose.face.open*(-94.*wall).exp()
            } else { fast.open };
            eased.round=fast.round;
        }

        s.ask=chronicles_motion::person::Ask {
            mood, chilled,
            act:direction.act.filter(|_|!bare && !s.afloat),
            speech:direction.speech,
            stress:direction.stress,
            weeping:direction.weeping.filter(|_|!bare),
            // Edits are made on somebody who stands and waits.
            still:bare || editor.open && !direction.awake,
            look:direction.look,
            reach:direction.reach.filter(|_|!bare && !s.afloat),
            nod:eased.nod(),
            bound:pose.bound.filter(|_|!bare && !s.afloat),
            lies:direction.lies,
            ail:if bare {default()} else {direction.ail},
            cough:direction.cough.filter(|_|!bare),
            down:direction.down.filter(|_|!bare && !s.afloat),
            seat:mount.map(|r|r.seat),
            neural:direction.neural.filter(|_|!bare && !s.afloat && pose.lod<=1),
        };
        (s.eased,s.gaze)=(eased,gaze);
        pose.stride=s;
        if who.is_some_and(|i|together.joined(i)) {return;}
        // Culled far / behind-camera NPCs skip articulated IK/body simulation on CPU;
        // mid and far NPCs stagger IK updates across frames while keeping smooth elapsed time.
        if pose.lod>=3 {
            pose.lod_dt=0.;
            return;
        }
        let slot = who.unwrap_or(0) as u32;
        let run_ik = editor.open || pose.direction.awake || match pose.lod {
            0 => true,
            1 => tick.wrapping_add(slot) % 2 == 0,
            _ => tick.wrapping_add(slot) % 3 == 0,
        };
        if !run_ik {
            pose.lod_dt += s.passed;
            return;
        }
        let step_dt = s.passed + std::mem::take(&mut pose.lod_dt);
        let mine=me.as_ref()==Some(&resident.0);
        let ground=|x:f32,z:f32| if s.flat {s.level} else if let (Some(a),Some(c))=(walker,motor.as_deref()){
            a.floor_at(Vec2::new(x,z)+c.origin.as_vec2()).unwrap_or(s.level)
        }else{own(mine,x,z).unwrap_or(s.level)};
        pose.landing=pose.body.step(s.place,s.travel,step_dt,&s.ask,&ground).filter(|_|!editor.open && !s.afloat);
        if let Some((air,recovery))=drop{
            let b=&mut pose.body.person.body;
            b.joints=chronicles_motion::fall::brace(&b.skeleton,&b.pose,air,recovery);
            pose.landing=None;
        }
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
    };
    // The test harness isolates world seeds and rosters on the test thread.
    if count<=1 || cfg!(test) {
        roots.iter_mut().for_each(advance);
    } else {
        roots.par_iter_mut().for_each(advance);
    }
    for pair in together.pairs.iter().filter(|p|p.begun()) {
        let [Some(a),Some(b)]=pair.who().map(|i|crowd[i]) else {continue};
        let Ok([mut a,mut b])=roots.get_many_mut([a,b]) else {continue};
        let (a,b)=(&mut *a.2,&mut *b.2);
        let [s,o]=[a.stride,b.stride];
        let ground=|x:f32,z:f32| if s.flat {s.level} else {height(x,z).unwrap_or(s.level)};
        [a.landing,b.landing]=Body::both([&mut a.body,&mut b.body],[s.place,o.place],[s.travel,o.travel],s.passed,
            [&s.ask,&o.ask],(&pair.common,&pair.plan),&ground);
    }
    for (_,t,mut pose,resident) in &mut roots {
        if pose.lod>=3 {continue;}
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
        // Whoever moves in the studio blinks as well.
        let lives=direction.awake && moves.is_some();
        if direction.awake && !editor.open || lives {clock+=f64::from(wall);}
        else if running {clock+=f64::from(dt);}
        pose.idle=if editor.open && !lives {Idle {time:clock,..default()}} else {Idle::sample(clock,pose.profile.seed)};
        let blinks=if direction.fixed.is_some() {0} else {pose.idle.closed};
        pose.idle.closed=blinks.max((direction.blink*12.).round() as u8);
        let preview=(view.blink_closure()*12.).round() as u8;
        if preview>0 {pose.idle.closed=pose.idle.closed.max(preview);}

        // Brief fixations. The eyes are at their goal before the head is, and
        // hold on to it whatever the head does.
        let mut aim=gaze;
        if !editor.open && (direction.awake || view.portrait() || direction.look.is_some()) {
            let seed=pose.profile.seed;
            let tempo=0.94+0.78*chronicles_motion::math::unit(seed,782);
            let beat=(clock*f64::from(tempo)+f64::from(chronicles_motion::math::unit(seed,783))).floor() as u64;
            let point=|i:u64|chronicles_motion::math::signed(seed^i,beat);
            let focus=1.-0.68*direction.bearing.tense.clamp(0.,1.);
            if direction.eye_target.is_none() {
                aim+=Vec2::new(0.105*point(784),0.07*point(785))*focus;
            }
            if let Some(target)=direction.eye_target.or(direction.look) {
                // Who looks away on purpose does not hold on.
                let hold=1.-0.85*face::ramp((gaze.length()-0.15)/0.35);
                let eye=t.transform_point(pose.eye_center());
                let to=(t.rotation*pose.body.head().rotation).inverse()*(target-eye);
                let yaw=to.x.atan2(to.z);
                let readable=1.-face::ramp((yaw.abs()-1.7)/1.1);
                aim+=hold*readable*Vec2::new(yaw/0.43,to.y.atan2(to.xz().length())/0.27);
            }
        }
        else if pose.lod==0 && !editor.open {
            // Eyes rest on one thing and then on another, whoever watches.
            let beat=(clock*0.55).floor() as f32+(pose.profile.seed%977) as f32;
            aim.x+=0.26*(beat*4.63).sin();
        }
        if let Some(rests)=direction.fixed {aim=rests;}
        let aim=aim.clamp(Vec2::NEG_ONE,Vec2::ONE);
        if direction.fixed.is_some() {pose.eye_velocity=Vec2::ZERO;}
        eased.gaze=aim_eyes(pose.face.gaze,&mut pose.eye_velocity,aim,wall);
        pose.face=eased;
    }
    *at = others.at;
    *lies = others.lies;
    for (parent,part,mut t,mut visibility) in &mut pieces {
        if let Ok((_,_,pose,_))=roots.get(parent.parent()) {
            let hide_lod=pose.lod>=3 || (pose.lod>=2 && matches!(part,Part::Eyes|Part::Locks));
            let hide_hair=editor.open && editor.hide_hair && matches!(part,Part::Hair|Part::Locks);
            let show=if hide_lod || hide_hair {Visibility::Hidden} else {Visibility::Inherited};
            if *visibility!=show {*visibility=show;}
            if hide_lod || matches!(part,Part::Face|Part::Wear|Part::Waist) {continue;}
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

pub(super) fn joints(
    time:Res<Time>,
    roots:Query<&Pose>,
    mut joints:Query<(&ChildOf,&body::Joint,&mut Transform)>,
) {
    // From afar a body takes a step every second or third frame. Its joints
    // glide from one to the next, so that nobody is seen to stutter.
    let glides=[26.,18.].map(|k|1.-(-k*time.delta_secs()).exp());
    for (parent,joint,mut t) in &mut joints {
        if let Ok(pose)=roots.get(parent.parent()) {
            let by=match pose.lod {
                0=>1.,
                1=>glides[0],
                2=>glides[1],
                _=>continue,
            };
            let to=pose.body.joint(joint.0);
            let to=if by<1. && t.translation.distance_squared(to.translation)<0.09 {
                Transform {translation:t.translation.lerp(to.translation,by),rotation:t.rotation.slerp(to.rotation,by),scale:to.scale}
            } else {to};
            t.set_if_neq(to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offscreen_detail_keeps_bodies_touching_the_frame() {
        let eye = Transform::from_xyz(3., 2., 1.);
        let lens = Projection::Perspective(PerspectiveProjection {
            fov: std::f32::consts::FRAC_PI_2, aspect_ratio: 2., ..default()
        });
        let outside = |x, y, z| outside_view(eye.translation+Vec3::new(x,y,z), 1., &eye, &lens);
        assert!(!outside(21., 10., -10.));
        assert!(!outside(0., 0., 0.));
        assert!(outside(24., 0., -10.));
        assert!(outside(0., 12., -10.));
        assert!(outside(0., 0., 2.));
        let mut ortho = OrthographicProjection::default_3d();
        ortho.area = Rect::new(-4., -2., 4., 2.);
        let lens = Projection::Orthographic(ortho);
        assert!(!outside_view(eye.translation+Vec3::X*5., 1., &eye, &lens));
        assert!(outside_view(eye.translation+Vec3::Y*4., 1., &eye, &lens));
    }

    #[test]
    fn faces_and_clothes_have_finite_geometry_and_grounded_feet() {
        for p in profile::generate(preview_engine(true).world(),profile::SEED).into_values() {
            // The crown of the head, however high the hair stands.
            let mut max_y=0.0_f32;
            let mut min_y=f32::MAX;
            for part in [Part::Face,Part::Eyes,Part::Hair,Part::Locks,Part::Wear,Part::Waist] {
                let mesh=part.geometry(p);
                assert_eq!(mesh.xyz.len(),mesh.colors.len());
                assert_eq!(mesh.xyz.len(),mesh.uv.len());
                if matches!(part,Part::Wear|Part::Waist) {assert_eq!([mesh.plain.len(),mesh.blend.len()],[mesh.xyz.len();2]);}
                assert!(mesh.tangents().iter().flatten().all(|v|v.is_finite()));
                // Cloth is laid out in metres and not on the atlas.
                assert!(matches!(part,Part::Wear|Part::Waist) || mesh.uv.iter().flatten().all(|x|(0.0..=1.0).contains(x)));
                assert_eq!(mesh.xyz.len(),mesh.normals.len());
                for point in mesh.xyz {
                    assert!(Vec3::from(point).is_finite());
                    if matches!(part,Part::Face) {max_y=max_y.max(point[1]);}
                    min_y=min_y.min(point[1]);
                }
            }
            assert_eq!(min_y,0.);
            let heads=max_y/(max_y-1.52);
            assert!((7.2..8.7).contains(&heads),"{heads} heads tall");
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
    fn a_face_is_away_only_when_none_of_it_can_be_seen() {
        let (eye,camera)=(Transform::from_xyz(0.,1.7,4.),Camera::default());
        let lens=Projection::Perspective(default());
        let seen=|turn:f32|!turned_away(Vec3::Y*1.5,Quat::from_rotation_y(turn.to_radians()),(&eye,&lens,&camera));
        assert!([0.,60.,-90.,100.,-105.].into_iter().all(seen));
        assert!(![120.,-135.,180.].into_iter().any(seen));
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
            arch:Vec2::new(v,-v),knit:v.abs(),flare:v.abs(),chin:v.abs(),dimple:v.abs(),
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
