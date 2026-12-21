//! A continuous facial surface with integrated nose, cheek and socket
//! displacement. Eyelids and lips use the very same surface coordinates.
use super::*;


fn gauss(x:f32,y:f32)->f32 {(-x*x-y*y).exp()}
fn ramp(x:f32)->f32 {let t=x.clamp(0.,1.);t*t*(3.-2.*t)}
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
}

impl Expression {
    fn clamped(self)->Self {
        let c=|v:f32,lo:f32,hi:f32| if v.is_finite() {v.clamp(lo,hi)} else {0.};
        Self { smile:c(self.smile,-1.,1.),open:c(self.open,0.,1.),brow:c(self.brow,-1.,1.),
            inner:c(self.inner,-1.,1.),lids:c(self.lids,-1.,1.),squint:c(self.squint,0.,1.),
            skew:c(self.skew,-1.,1.),gaze:Vec2::new(c(self.gaze.x,-1.,1.),c(self.gaze.y,-1.,1.)) }
    }

    /// Steps of 1/16 per field, so a mesh is rebuilt only for a visible change.
    pub(super) fn eyes_key(self)->[i8;7] {
        let q=|v:f32| (v*16.).round() as i8;
        [q(self.brow),q(self.inner),q(self.lids),q(self.squint),q(self.skew),q(self.gaze.x),q(self.gaze.y)]
    }

    pub(super) fn mouth_key(self)->[i8;3] {
        let q=|v:f32| (v*16.).round() as i8;
        [q(self.smile),q(self.open),q(self.skew)]
    }

    pub(crate) fn lerp(self,to:Self,t:f32)->Self {
        let l=|a:f32,b:f32| a+(b-a)*t;
        Self { smile:l(self.smile,to.smile),open:l(self.open,to.open),brow:l(self.brow,to.brow),
            inner:l(self.inner,to.inner),lids:l(self.lids,to.lids),squint:l(self.squint,to.squint),
            skew:l(self.skew,to.skew),gaze:self.gaze.lerp(to.gaze,t) }
    }
}

pub(super) struct Face {
    p:Profile,
    eye:f32, spacing:f32, nose:f32,
    e:Expression,
}

impl Face {
    pub(super) fn new(p:Profile)->Self {
        Self { p,eye:1.612+p.value(2)*0.009,spacing:0.035+p.value(3)*0.005,
            nose:1.574+p.value(0)*0.009,e:Expression::default() }
    }

    pub(super) fn with(mut self,e:Expression)->Self {
        self.e=e.clamped();
        self
    }

    fn width(&self,y:f32)->f32 {
        let h=((y-1.505)/0.245).clamp(0.,1.);
        let lower=1.-ramp((h-0.23)/0.27);
        let breadth=0.085+if self.p.broad {0.004} else {0.};
        let jaw=0.80+self.p.value(11)*0.10+if self.p.broad {0.10} else {0.};
        breadth*(4.*h*(1.-h)).max(0.002).powf(0.46)*blend(1.,jaw,lower)
    }

    fn base(&self,y:f32)->(f32,f32) {
        let h=((y-1.505)/0.245).clamp(0.,1.);
        let chin=1.-ramp(h/0.34);
        let forehead=ramp((y-1.628)/0.045);
        let d=0.108*(4.*h*(1.-h)).max(0.001).sqrt();
        let front=0.103-0.013*chin-0.012*forehead+self.p.value(4)*0.009*forehead
            -0.022*ramp((y-1.701)/0.05)-0.010*(1.-ramp(h/0.075));
        // Center the dome over the neck as the skull closes at its crown.
        (blend(front-d,-0.006,ramp((y-1.677)/0.063)),d)
    }

    fn relief(&self,x:f32,y:f32)->f32 {
        let e=x.abs()-self.spacing;
        let tip=(0.011+self.p.value(1)*0.005)*gauss(x/0.011,(y-self.nose)/0.012);
        let bridge=(0.009+self.p.value(1)*0.003)*gauss(x/0.009,(y-self.nose-0.019)/0.027);
        let nostril=0.0033*gauss((x.abs()-0.010)/0.006,(y-self.nose+0.001)/0.005);
        let socket=-0.006*gauss(e/0.021,(y-self.eye)/0.012);
        let brow=0.004*gauss(e/0.026,(y-self.eye-0.019)/0.009);
        let cheek=0.006*gauss((x.abs()-0.044)/0.025,(y-self.eye+0.021)/0.021);
        let muzzle=0.003*gauss(x/0.026,(y-1.547)/0.012);
        let philtrum=0.0015*gauss((x.abs()-0.0035)/0.0023,(y-1.558)/0.006);
        let chin=0.004*gauss(x/0.026,(y-1.528)/0.010);
        tip+bridge+nostril+socket+brow+cheek+muzzle+philtrum+chin
    }

    fn front(&self,x:f32,y:f32)->f32 {
        let (z,d)=self.base(y);
        z+d*(1.-(x/self.width(y)).powi(2)).max(0.).sqrt()+self.relief(x,y)
    }

    pub(super) fn skin(&self,m:&mut Paint,c:&Palette) {
        patch(m,Surface::Skin,112,84,|u,v| {
            let a=(u-0.5)*2.;
            let angle=PI*a*(0.48+0.52*a.abs());
            let y=1.505+0.245*v;
            let x=self.width(y)*angle.sin();
            let (z,d)=self.base(y);
            let front=ramp(angle.cos()*2.);
            let z=z+d*angle.cos()+front*self.relief(x,y);
            let cheek=gauss((x.abs()-0.042)/0.026,(y-self.eye+0.024)/0.016);
            let socket=gauss((x.abs()-self.spacing)/0.024,(y-self.eye-0.003)/0.014);
            let wing=gauss((x.abs()-0.009)/0.004,(y-self.nose+0.004)/0.0027);
            let shade=(0.77+0.23*ramp((y-1.505)/0.06))*(1.-0.33*ramp((y-1.638)/0.048));
            let temple=ramp((x.abs()-0.057)/0.030);
            let under_lip=gauss(x/0.015,(y-1.540)/0.003);
            let shade=shade*(1.-0.18*temple-0.24*under_lip);
            // Pigment stays in face coordinates as the head moves.
            let key=(self.p.seed & 0xffff) as f32;
            let scatter=(x*1723.+key).sin()*(y*1219.-key*0.37).cos();
            let spots=0.21*ramp((scatter-0.62)/0.36)*cheek;
            let warmth=0.075*gauss(x/0.016,(y-self.nose)/0.014)
                +0.060*gauss(x/0.026,(y-1.544)/0.013);
            let colour=c.skin*shade*(1.-spots)*(Vec3::ONE-Vec3::new(0.,warmth,warmth*0.82))*(Vec3::ONE-front*(cheek*Vec3::new(0.01,0.20,0.17)
                +socket*Vec3::new(0.48,0.58,0.54)+Vec3::splat(wing*0.61)));
            (Vec3::new(x,y,z),colour)
        });
        for side in [-1.,1.] {
            let length=if self.p.origin.lineage==1 {0.042} else {0.025};
            m.on(Surface::Skin).oval([side*0.084,1.595,-0.001],[0.013,length,0.015],c.skin*0.87);
            m.on(Surface::Brass).oval([side*0.088,1.575,0.007],[0.004,0.006,0.004],c.trim);

        }
    }

    pub(super) fn eyes(&self,m:&mut Paint,c:&Palette,blink:f32) {
        for side in [-1.,1.] { self.eye(m,side,c,blink); }
    }

    fn eye(&self,m:&mut Paint,side:f32,c:&Palette,blink:f32) {
        let e=self.e;
        let size=1.+0.16*self.p.value(10);
        let rest=0.91*(1.+self.p.value(13))*(1.+0.34*e.lids);
        let aperture=rest*(1.-blink);
        // The cheeks push the lower lid up; the upper lid is left alone.
        let lower=1.-0.42*e.squint;
        let ink=tone(0x20171a);
        let tilt=self.p.value(12);
        let (look_x,look_y)=(e.gaze.x*0.0034,e.gaze.y*0.0022);
        let at=|u:f32| {
            let t=2.*u-1.;
            let arch=(1.-t*t).max(0.).powf(0.76);
            let x=self.spacing*side+t*0.019*size;
            // The upper lid travels farther than the lower one.
            let y=self.eye+0.0022*side*t-0.0007*t*t-0.0038*arch*blink*rest*size;
            (x,y,arch)
        };
        if aperture>0.025 {
            patch(m,Surface::Glass,44,16,|u,v|{
                let (x,mid,arch)=at(u);
                let reach=if v<0.43 {lower} else {1.};
                let y=mid+(v-0.43)*arch*0.014*aperture*size*reach;
                let dx=x-self.spacing*side-look_x;
                let dy=y-self.eye-0.0015-look_y;
                let r=dx.hypot(dy)/(0.0087*size);
                let iris=c.iris*(0.55+0.66*ramp(-dy/0.007)+0.1*(dx.atan2(dy)*17.).sin());
                let ring=iris.lerp(ink,ramp((r-0.74)*5.));
                let pupil=ink.lerp(ring,ramp((r-0.48)*9.));
                let mut shade=pupil.lerp(tone(0xbcb5ad),ramp((r-0.97)*8.))*(1.-0.62*ramp((v-0.45)/0.55));
                // The highlight is the sky's reflection: it stays put as the iris moves.
                shade+=Vec3::splat(gauss((dx+look_x+0.0028)/0.0016,(dy+look_y-0.0026)/0.0013)*2.15);
                (Vec3::new(x,y,self.front(x,y)+0.0006+0.004*arch*(v*PI).sin()*(1.-blink)),shade)
            });
        }
        // The lid fold and waterline follow the same aperture as the iris mask.
        for upper in [true,false] {
            patch(m,Surface::Skin,32,6,|u,v|{
                let (x,mid,arch)=at(u);
                let dist=if upper {0.008} else {-0.006*lower};
                let offset=if upper {0.007+0.0118*rest*size*blink}
                    else {-0.004-0.0022*rest*size*blink};
                let y=mid+arch*(dist*aperture*size+offset*v);
                let depth=arch*(0.0008+0.0019*(PI*v).sin());
                let crease=if upper {0.36*gauss((v-0.72)/0.16,0.)} else {0.10*(1.-v)};
                let col=c.skin*(0.88-crease-0.25*(1.-v));
                (Vec3::new(x,y,self.front(x,y)+depth),col)
            });
            patch(m,Surface::Skin,28,3,|u,v|{
                let (x,mid,arch)=at(u);
                let (dy,depth)=if upper {(0.008,0.0029)} else {(-0.006*lower,0.00068)};
                let y=mid+dy*arch*aperture*size+(v-0.3)*depth*(0.22+arch);
                let col=if upper {ink} else {(c.skin*0.38).lerp(ink,blink)};
                (Vec3::new(x,y,self.front(x,y)+if upper {0.00165} else {0.00145}),col)
            });
        }
        patch(m,Surface::Hair,24,3,|u,v|{
            let t=2.*u-1.;
            // 1 at the end nearest the nose, 0 at the temple.
            let inner=(1.-side*t)*0.5;
            let knit=(-e.inner).max(0.)*inner;
            let x=self.spacing*side+0.024*t-side*0.0022*knit;
            let y=self.eye+0.017+0.0045*(1.-t*t)+tilt*side*t*0.007+
                e.brow*0.0042+e.inner*0.0056*inner*inner+e.skew*side*0.0032+
                (v-0.5)*(0.0004+0.0048*(1.-t*t)*(1.-0.42*side*t));
            (Vec3::new(x,y,self.front(x,y)+0.0009),c.hair*(0.40+0.22*v+0.12*(u*85.).sin()))
        });
    }

    pub(super) fn lips(&self,m:&mut Paint,c:&Palette) {
        let e=self.e;
        let smile=(self.p.value(14)+1.15*e.smile).clamp(-1.6,1.9);
        let open=f32::from(self.p.sliders[15])*0.00012+e.open*0.0074;
        let rose=c.skin.lerp(tone(0x8a3540),0.64);
        patch(m,Surface::Skin,44,14,|u,v|{
            let t=u*2.-1.;
            let w=1.-t*t;
            // Wide-open lips gather toward the middle, as in a vowel.
            let x=t*(0.023+0.002*smile-0.0035*e.open);
            let center=1.548+0.006*smile*t*t+0.004*e.skew*t*t*t;
            let h=(v*2.-1.)*(0.0064+open);
            let y=center+h*w.powf(0.8)+0.0012*gauss((t.abs()-0.32)/0.2,(v-0.84)/0.3);
            let split=ramp((h.abs()-open-0.00045)/0.00065);
            let tint=tone(0x3b1e23).lerp(rose*if v>0.5 {0.78} else {1.12},split);
            let tint=tint+Vec3::splat(0.092*gauss(t/0.45,(v-0.27)/0.09));
            let z=self.front(x,y)+0.00065+w*(0.0032*(PI*v).sin()+0.0013*(TAU*v).sin().abs());
            (Vec3::new(x,y,z),tint)
        });
    }
}

pub(super) fn shape(m:&mut Paint,p:Profile) {
    for v in &mut m.xyz { v[1]=1.505+(v[1]-1.505)*(1.+p.value(5)*0.075); }
}

pub(super) fn hair(m:&mut Paint,p:Profile,c:&Palette,locks:bool) {
    let length=[0.072,0.125,0.193,0.26,0.157][p.style as usize];
    let part=[-0.18,0.22,-0.40,0.04,0.41][p.style as usize];
    let cap=|a:f32,v:f32| {
        let angle=a+(1.-v)*(0.12+0.055*(a*3.).sin())+0.035*(v*PI).sin();
        let side=ramp((angle.abs()-0.45)/0.82);
        let fringe=1.656+0.022*(-((angle-part)/0.23).powi(2)).exp();
        let end=blend(fringe,1.635-length,side)+0.003*(a*21.).sin();
        let y=blend(end,1.767,v);
        let above=((y-1.645)/0.122).clamp(0.,1.);
        let round=(1.-above*above).max(0.).sqrt();
        let lock=(angle*26.+v*4.).cos();
        let taper=0.95+0.05*ramp(v/0.22)+0.008*lock+side*0.045*(v*PI).sin();
        let forehead=p.value(4)*0.009*angle.cos().max(0.);
        Vec3::new(0.104*round*angle.sin()*taper,y,
            -0.006+(0.130+forehead)*round*angle.cos()*taper-0.021*side*(1.-v))
    };
    if !locks {
    patch(m,Surface::Hair,100,24,|u,v|{
        let a=TAU*(u-0.5);
        let q=cap(a,v);
        let shade=0.49+0.28*v+0.10*(26.*a+4.*v).cos()+0.12*gauss(0.,(q.y-1.71)/0.016);
        (q,c.hair*shade)
    });
    if p.style==4 {
        m.on(Surface::Hair).oval([0.,1.672,-0.124],[0.061,0.061,0.056],c.hair);
    }
    return;
    }
    // Overlapping ribbons have staggered ends and a second, finer layer.
    for layer in [0.,1.] {
        for i in -19_i32..=19 {
            let key=i as f32*4.73+layer*1.7+p.style as f32;
            let a=i as f32*0.096+layer*0.041;
            let side=ramp((a.abs()-0.50)/0.79);
            let sweep=if a<part {-0.26} else {0.24};
            let drop=(0.029+0.012*key.sin()+side*0.033)*(1.-0.22*layer);
            let width=blend(0.102,0.036,layer)*(1.+0.22*key.cos());
            patch(m,Surface::Hair,5,15,|u,v|{
                let t=u*2.-1.;
                let curl=0.09*key.sin()*(1.-v).powi(3);
                let theta=a+sweep*(1.-v).powi(2)+curl+t*width*(0.02+(PI*v).sin().max(0.).powf(0.72));
                let mut q=cap(theta,v*(0.81+0.07*key.sin()));
                let normal=Vec3::new(theta.sin(),0.18,theta.cos());
                q+=normal*(0.002+0.003*layer+0.004*(1.-t*t)+0.002*(key+v*6.).sin())*(1.-v);
                q.y-=drop*(1.-v).powi(3);
                let shade=(0.62+0.16*key.sin()+0.19*v+0.12*layer)*(1.-0.35*t*t);
                (q,c.hair*shade)
            });
        }
    }
}
