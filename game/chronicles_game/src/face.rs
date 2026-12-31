//! A shared expression rig for the sculpted skin, eyes and oral cavity.
use super::*;

fn gauss(x:f32,y:f32)->f32 {(-x*x-y*y).exp()}
pub(super) fn ramp(x:f32)->f32 {let t=x.clamp(0.,1.);t*t*(3.-2.*t)}
fn blend(a:f32,b:f32,t:f32)->f32 {a+(b-a)*t}

// Keep one vertex per lattice sample, including at the two edges of a seam.
// Neighbouring triangles share shading and the same animation weights.
pub(super) fn patch(m:&mut Paint,s:Surface,nx:usize,ny:usize,sample:impl Fn(f32,f32)->(Vec3,Vec3)) {
    let first=m.xyz.len();
    let width=nx+1;
    let n=width*(ny+1);
    m.xyz.reserve(n);
    m.colors.reserve(n);
    m.uv.reserve(n);
    m.normals.reserve(n);
    m.indices.reserve(nx*ny*6);
    for j in 0..=ny {
        for i in 0..=nx {
            let u=i as f32/nx as f32;
            let v=j as f32/ny as f32;
            let (p,c)=sample(u,v);
            m.xyz.push(p.to_array());
            m.colors.push(c.extend(1.).to_array());
            m.uv.push(s.uv(u,v));
        }
    }
    let at=|i:usize,j:usize|Vec3::from(m.xyz[first+j*width+i]);
    for j in 0..=ny {
        for i in 0..=nx {
            let dx=at((i+1).min(nx),j)-at(i.saturating_sub(1),j);
            let dy=at(i,(j+1).min(ny))-at(i,j.saturating_sub(1));
            let normal=dx.cross(dy).try_normalize().unwrap_or(Vec3::Z);
            m.normals.push(normal.to_array());
            if i<nx && j<ny {
                let a=(first+j*width+i) as u32;
                let b=a+width as u32;
                m.indices.extend([a,a+1,b,b,a+1,b+1]);
            }
        }
    }
}

/// A passing expression laid over the inherited face. Presentation only:
/// it never enters a save and never changes the profile. Every field is
/// zero at rest and the face is then exactly the generated one.
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(crate) struct Expression {
    /// Mouth corners, -1 frown to 1 smile, on top of the inherited curve.
    pub smile:f32,
    /// Parted lips, 0 closed to 1 wide (speech, surprise, fear).
    pub open:f32,
    /// Protrusion for rounded vowels, negative for spread vowels.
    pub round:f32,
    /// Both brows, -1 lowered to 1 raised.
    pub brow:f32,
    /// Inner brow ends, -1 drawn down (anger) to 1 lifted (worry, grief).
    pub inner:f32,
    /// Eye aperture, -1 narrowed to 1 wide.
    pub lids:f32,
    /// Lower lids lifted by the cheeks, 0 to 1 (a true smile, suspicion).
    pub squint:f32,
    /// One-sided brow and mouth corner, -1 to 1 (doubt, a smirk).
    pub skew:f32,
    /// Independent brow tails, right then left. They need not pull the lips.
    pub arch:Vec2,
    /// Medial brow compression, nostril dilation, cheek dimples and chin lift.
    pub knit:f32,
    pub flare:f32,
    pub dimple:f32,
    pub chin:f32,
    /// Where the irises look, -1 to 1 on each axis; +x to the face's left.
    pub gaze:Vec2,
    /// Upper lip raised and nose wrinkled, 0 to 1 (disgust, a snarl, a
    /// toothy grin).
    pub sneer:f32,
    /// Lips pressed thin, 0 to 1 (anger held in, resolve, holding back).
    pub press:f32,
    /// Chin raised and lower lip pushed out, 0 to 1 (sulking, tears held).
    pub pout:f32,
    /// Mouth corners drawn sideways, 0 to 1 (fear, a grimace).
    pub stretch:f32,
    /// Flushed cheeks, 0 to 1 (shyness, love, shame, a temper).
    pub blush:f32,
    /// Head pose, -1 to 1 on each axis: x lowers the chin, y turns the face
    /// to its own left, z tilts it toward its right shoulder.
    pub head:Vec3,
    /// Water standing on the lower lids, 0 to 1. It is the body that weeps
    /// (`figure::tears`); no feeling sets it.
    pub wet:f32,
    /// Eyes reddened by tears, 0 to 1, likewise.
    pub sore:f32,
}

impl Expression {
    fn clamped(self)->Self {
        let c=|v:f32,lo:f32,hi:f32| if v.is_finite() {v.clamp(lo,hi)} else {0.};
        let s=|v:f32| c(v,-1.,1.);
        let u=|v:f32| c(v,0.,1.);
        Self { smile:s(self.smile),open:u(self.open),round:s(self.round),brow:s(self.brow),
            arch:Vec2::new(s(self.arch.x),s(self.arch.y)),knit:u(self.knit),
            flare:u(self.flare),dimple:u(self.dimple),chin:u(self.chin),
            inner:s(self.inner),lids:s(self.lids),squint:u(self.squint),
            skew:s(self.skew),gaze:Vec2::new(s(self.gaze.x),s(self.gaze.y)),
            sneer:u(self.sneer),press:u(self.press),pout:u(self.pout),stretch:u(self.stretch),blush:u(self.blush),
            head:Vec3::new(s(self.head.x),s(self.head.y),s(self.head.z)),
            wet:u(self.wet),sore:u(self.sore) }
    }

    /// Skin and inserts must use the same pose within each cache interval,
    /// even when a speech frame only rebuilds the lower half of the rig.
    pub(super) fn sampled(self,detailed:bool)->Self {
        let q=|x:f32| (x*16.).round()/16.;
        let mouth=|x:f32| if detailed {(x*96.).round()/96.} else {q(x)};
        // Close-ups carry small contractions all the way through a release.
        let fine=mouth;
        let e=self.clamped();
        Self {smile:mouth(e.smile),open:mouth(e.open),round:mouth(e.round),brow:fine(e.brow),
            arch:Vec2::new(fine(e.arch.x),fine(e.arch.y)),knit:fine(e.knit),
            flare:fine(e.flare),dimple:fine(e.dimple),chin:fine(e.chin),
            inner:fine(e.inner),lids:fine(e.lids),squint:fine(e.squint),skew:fine(e.skew),
            gaze:Vec2::new(fine(e.gaze.x),fine(e.gaze.y)),
            sneer:fine(e.sneer),press:fine(e.press),pout:fine(e.pout),stretch:fine(e.stretch),blush:q(e.blush),
            head:Vec3::new(q(e.head.x),q(e.head.y),q(e.head.z)),
            wet:q(e.wet),sore:q(e.sore)}
    }

    pub(crate) fn lerp(self,to:Self,t:f32)->Self {
        let l=|a:f32,b:f32| a+(b-a)*t;
        Self { smile:l(self.smile,to.smile),open:l(self.open,to.open),round:l(self.round,to.round),brow:l(self.brow,to.brow),
            arch:self.arch.lerp(to.arch,t),knit:l(self.knit,to.knit),
            flare:l(self.flare,to.flare),dimple:l(self.dimple,to.dimple),chin:l(self.chin,to.chin),
            inner:l(self.inner,to.inner),lids:l(self.lids,to.lids),squint:l(self.squint,to.squint),
            skew:l(self.skew,to.skew),gaze:self.gaze.lerp(to.gaze,t),
            sneer:l(self.sneer,to.sneer),press:l(self.press,to.press),pout:l(self.pout,to.pout),
            stretch:l(self.stretch,to.stretch),blush:l(self.blush,to.blush),head:self.head.lerp(to.head,t),
            wet:l(self.wet,to.wet),sore:l(self.sore,to.sore) }
    }

    /// On the way to another face, part by part: how far the brows and eyes
    /// have come, the mouth and cheeks, and the head.
    pub(crate) fn pass(self,to:Self,eyes:f32,mouth:f32,head:f32)->Self {
        let (e,m)=(self.lerp(to,eyes),self.lerp(to,mouth));
        Self {brow:e.brow,inner:e.inner,arch:e.arch,knit:e.knit,lids:e.lids,squint:e.squint,gaze:e.gaze,head:self.head.lerp(to.head,head),..m}
    }

    /// The turn of the head this expression asks for, in radians: chin
    /// down, face to its own left, tilt. The neck and back share it out.
    pub(crate) fn nod(self)->Vec3 {self.clamped().head*Vec3::new(0.3,0.42,0.24)}
}

#[path = "face/anatomy.rs"]
mod anatomy;
#[path = "face/rig.rs"]
mod rig;
#[path = "face/skin.rs"]
mod skin;
#[path = "face/beard.rs"]
mod beard;
#[path = "face/depth.rs"]
mod depth;
pub(crate) use depth::{openness, tint};
pub(super) use skin::update_head;
#[path = "face/features.rs"]
mod features;
#[path = "face/tongue.rs"]
mod tongue;
pub(crate) use tongue::Tongue;
pub(crate) use tongue::MouthBuffer;
#[cfg(test)]
#[path = "face/tests.rs"]
mod tests;

pub(super) use rig::Face;

pub(super) fn shape(m:&mut Paint,p:Profile) {
    let attached=m.blend.is_empty();
    for v in &mut m.xyz {
        v[1]=if attached {raised(v[1],p)} else {height(v[1],p)};
    }
    let t=p.childs_face();
    if t<=0. {return;}
    for (v,n) in m.xyz.iter_mut().zip(&mut m.normals) {
        let at=Vec3::from(*v);
        if at.y<1.40 {continue;}
        let to=child::shape(at,t);
        // The skin turns with it. What it does to a small triangle there it
        // does to the normal as well.
        const E:f32=0.002;
        let normal=Vec3::from(*n);
        let a=normal.any_orthonormal_vector();
        let b=normal.cross(a);
        let along=|w:Vec3|child::shape(at+w*E,t)-to;
        if let Some(turned)=along(a).cross(along(b)).try_normalize() {*n=turned.to_array();}
        *v=to.to_array();
    }
}
#[path="face/child.rs"]
mod child;
fn crown(y:f32,p:Profile)->f32 {(y-1.505)*p.value(5)*0.075*ramp((y-1.48)/0.025)}
/// How high the sliders put what sits on the head.
pub(super) fn raised(y:f32,p:Profile)->f32 {y+p.neck()+crown(y,p)}
/// How high the sliders put a point of the neck or head.
pub(super) fn height(y:f32,p:Profile)->f32 {y+p.neck()*ramp((y-1.414)/0.086)+crown(y,p)}

#[path = "face/hair.rs"]
pub(super) mod hair;
pub(super) use hair::{Way, groom, scalp};
