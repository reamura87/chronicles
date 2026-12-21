//! A shared expression rig for the sculpted skin, eyes and oral cavity.
use super::*;


fn gauss(x:f32,y:f32)->f32 {(-x*x-y*y).exp()}
pub(super) fn ramp(x:f32)->f32 {let t=x.clamp(0.,1.);t*t*(3.-2.*t)}
fn blend(a:f32,b:f32,t:f32)->f32 {a+(b-a)*t}

// A shared lattice keeps both position and shading continuous across quads.
pub(super) fn patch(m:&mut Paint,s:Surface,nx:usize,ny:usize,sample:impl Fn(f32,f32)->(Vec3,Vec3)) {
    let mut points=Vec::with_capacity((nx+1)*(ny+1));
    for j in 0..=ny {
        for i in 0..=nx {
            let u=i as f32/nx as f32;
            let v=j as f32/ny as f32;
            let (p,c)=sample(u,v);
            points.push((p,c,s.uv(u,v)));
        }
    }
    let width=nx+1;
    let mut normals=Vec::with_capacity(points.len());
    for (k,(p,_,_)) in points.iter().enumerate() {
        let i=k%width;
        let j=k/width;
        let dx=points[j*width+(i+1).min(nx)].0-points[j*width+i.saturating_sub(1)].0;
        let dy=points[(j+1).min(ny)*width+i].0-points[j.saturating_sub(1)*width+i].0;
        normals.push(dx.cross(dy).try_normalize().unwrap_or_else(||p.normalize_or_zero()));
    }
    for j in 0..ny {
        for i in 0..nx {
            let a=i+j*width;
            for k in [a,a+1,a+width,a+width,a+1,a+width+1] {
                let (p,c,uv)=points[k];
                m.xyz.push(p.to_array());
                m.colors.push(c.extend(1.).to_array());
                m.uv.push(uv);
                m.normals.push(normals[k].to_array());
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
}

impl Expression {
    fn clamped(self)->Self {
        let c=|v:f32,lo:f32,hi:f32| if v.is_finite() {v.clamp(lo,hi)} else {0.};
        let s=|v:f32| c(v,-1.,1.);
        let u=|v:f32| c(v,0.,1.);
        Self { smile:s(self.smile),open:u(self.open),round:s(self.round),brow:s(self.brow),
            inner:s(self.inner),lids:s(self.lids),squint:u(self.squint),
            skew:s(self.skew),gaze:Vec2::new(s(self.gaze.x),s(self.gaze.y)),
            sneer:u(self.sneer),press:u(self.press),pout:u(self.pout),stretch:u(self.stretch),blush:u(self.blush),
            head:Vec3::new(s(self.head.x),s(self.head.y),s(self.head.z)) }
    }

    /// Skin and inserts must use the same pose within each cache interval,
    /// even when a speech frame only rebuilds the lower half of the rig.
    pub(super) fn sampled(self)->Self {
        let q=|x:f32| (x*16.).round()/16.;
        let e=self.clamped();
        Self {smile:q(e.smile),open:q(e.open),round:q(e.round),brow:q(e.brow),
            inner:q(e.inner),lids:q(e.lids),squint:q(e.squint),skew:q(e.skew),
            gaze:Vec2::new(q(e.gaze.x),q(e.gaze.y)),
            sneer:q(e.sneer),press:q(e.press),pout:q(e.pout),stretch:q(e.stretch),blush:q(e.blush),
            head:Vec3::new(q(e.head.x),q(e.head.y),q(e.head.z))}
    }

    pub(crate) fn lerp(self,to:Self,t:f32)->Self {
        let l=|a:f32,b:f32| a+(b-a)*t;
        Self { smile:l(self.smile,to.smile),open:l(self.open,to.open),round:l(self.round,to.round),brow:l(self.brow,to.brow),
            inner:l(self.inner,to.inner),lids:l(self.lids,to.lids),squint:l(self.squint,to.squint),
            skew:l(self.skew,to.skew),gaze:self.gaze.lerp(to.gaze,t),
            sneer:l(self.sneer,to.sneer),press:l(self.press,to.press),pout:l(self.pout,to.pout),
            stretch:l(self.stretch,to.stretch),blush:l(self.blush,to.blush),head:self.head.lerp(to.head,t) }
    }

    /// The turn of the head this expression asks for, about the neck.
    pub(crate) fn tilt(self)->Quat {
        let h=self.clamped().head;
        Quat::from_rotation_y(h.y*0.42)*Quat::from_rotation_x(h.x*0.3)*Quat::from_rotation_z(h.z*0.24)
    }
}

#[path = "face/anatomy.rs"]
mod anatomy;
#[path = "face/rig.rs"]
mod rig;
#[path = "face/skin.rs"]
mod skin;
#[path = "face/features.rs"]
mod features;
#[cfg(test)]
#[path = "face/tests.rs"]
mod tests;

pub(super) use rig::Face;

pub(super) fn shape(m:&mut Paint,p:Profile) {
    for v in &mut m.xyz { v[1]=1.505+(v[1]-1.505)*(1.+p.value(5)*0.075); }
}

#[path = "face/hair.rs"]
pub(super) mod hair;
pub(super) use hair::groom as hair;
