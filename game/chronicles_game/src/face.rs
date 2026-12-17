//! A continuous facial surface with integrated nose, cheek and socket
//! displacement. Eyelids and lips use the very same surface coordinates.
use super::*;
use std::f32::consts::PI;

fn gauss(x:f32,y:f32)->f32 {(-x*x-y*y).exp()}
fn ramp(x:f32)->f32 {let t=x.clamp(0.,1.);t*t*(3.-2.*t)}
fn blend(a:f32,b:f32,t:f32)->f32 {a+(b-a)*t}

// A shared lattice keeps both position and shading continuous across quads.
fn patch(m:&mut Paint,s:Surface,nx:usize,ny:usize,sample:impl Fn(f32,f32)->(Vec3,Vec3)) {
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

pub(super) struct Face {
    p:Profile,
    eye:f32, spacing:f32, nose:f32,
}

impl Face {
    pub(super) fn new(p:Profile)->Self {
        Self { p,eye:1.612+p.value(2)*0.009,spacing:0.035+p.value(3)*0.005,
            nose:1.574+p.value(0)*0.009 }
    }

    fn width(&self,y:f32)->f32 {
        let h=((y-1.505)/0.245).clamp(0.,1.);
        let lower=1.-ramp((h-0.23)/0.27);
        let breadth=0.085+if self.p.broad {0.004} else {0.};
        let jaw=0.83+self.p.value(11)*0.085+if self.p.broad {0.075} else {0.};
        breadth*(4.*h*(1.-h)).max(0.002).powf(0.44)*blend(1.,jaw,lower)
    }

    fn base(&self,y:f32)->(f32,f32) {
        let h=((y-1.505)/0.245).clamp(0.,1.);
        let chin=1.-ramp(h/0.34);
        let forehead=ramp((y-1.628)/0.045);
        let d=0.108*(4.*h*(1.-h)).max(0.001).sqrt();
        let front=0.103-0.013*chin-0.012*forehead+self.p.value(4)*0.009*forehead
            -0.022*ramp((y-1.701)/0.05)-0.016*(1.-ramp(h/0.075));
        // Center the dome over the neck as the skull closes at its crown.
        (blend(front-d,-0.006,ramp((y-1.677)/0.063)),d)
    }

    fn relief(&self,x:f32,y:f32)->f32 {
        let e=x.abs()-self.spacing;
        let tip=(0.013+self.p.value(1)*0.006)*gauss(x/0.011,(y-self.nose)/0.010);
        let bridge=(0.011+self.p.value(1)*0.004)*gauss(x/0.009,(y-self.nose-0.019)/0.027);
        let nostril=0.0048*gauss((x.abs()-0.010)/0.006,(y-self.nose+0.001)/0.005);
        let socket=-0.006*gauss(e/0.021,(y-self.eye)/0.012);
        let brow=0.004*gauss(e/0.026,(y-self.eye-0.019)/0.009);
        let cheek=0.006*gauss((x.abs()-0.044)/0.025,(y-self.eye+0.021)/0.021);
        let muzzle=0.003*gauss(x/0.026,(y-1.547)/0.012);
        tip+bridge+nostril+socket+brow+cheek+muzzle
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
            let colour=c.skin*shade*(Vec3::ONE-front*(cheek*Vec3::new(0.01,0.20,0.17)
                +socket*Vec3::new(0.37,0.45,0.42)+Vec3::splat(wing*0.75)));
            (Vec3::new(x,y,z),colour)
        });
        for side in [-1.,1.] {
            let length=if self.p.origin.lineage==1 {0.042} else {0.025};
            m.on(Surface::Skin).oval([side*0.084,1.595,-0.001],[0.013,length,0.015],c.skin*0.87);
            m.on(Surface::Brass).oval([side*0.088,1.575,0.007],[0.004,0.006,0.004],c.trim);
            self.eye(m,side,c);
        }
        self.lips(m,c);
    }

    fn eye(&self,m:&mut Paint,side:f32,c:&Palette) {
        let size=1.+0.16*self.p.value(10);
        let aperture=0.86*(1.+self.p.value(13));
        let ink=tone(0x20171a);
        let tilt=self.p.value(12);
        let at=|u:f32| {
            let t=2.*u-1.;
            let arch=(1.-t*t).max(0.).powf(0.76);
            let x=self.spacing*side+t*0.019*size;
            let y=self.eye+0.0017*side*t;
            (x,y,arch)
        };
        if aperture>0.025 {
            patch(m,Surface::Glass,44,16,|u,v|{
                let (x,mid,arch)=at(u);
                let y=mid+(v-0.43)*arch*0.014*aperture*size;
                let dx=x-self.spacing*side;
                let dy=y-self.eye-0.001;
                let r=dx.hypot(dy)/(0.0084*size);
                let iris=c.iris*(0.55+0.66*ramp(-dy/0.007)+0.1*(dx.atan2(dy)*17.).sin());
                let ring=iris.lerp(ink,ramp((r-0.74)*5.));
                let pupil=ink.lerp(ring,ramp((r-0.39)*9.));
                let mut shade=pupil.lerp(tone(0xc6b9aa),ramp((r-0.97)*8.))*(1.-0.49*ramp((v-0.57)/0.43));
                shade+=Vec3::splat(gauss((dx+0.0028)/0.0016,(dy-0.0026)/0.0013)*1.55);
                (Vec3::new(x,y,self.front(x,y)+0.0006+0.004*arch*(v*PI).sin()),shade)
            });
        }
        for upper in [true,false] {
            patch(m,Surface::Skin,28,3,|u,v|{
                let (x,mid,arch)=at(u);
                let (dy,depth)=if upper {(0.008,0.0025)} else {(-0.006,0.00095)};
                let y=mid+dy*arch*aperture*size+(v-0.3)*depth*(0.22+arch);
                let col=if upper {ink} else {c.skin*0.33};
                (Vec3::new(x,y,self.front(x,y)+0.00145),col)
            });
        }
        patch(m,Surface::Hair,24,3,|u,v|{
            let t=2.*u-1.;
            let x=self.spacing*side+0.024*t;
            let y=self.eye+0.016+0.004*(1.-t*t)+tilt*side*t*0.007+
                (v-0.5)*(0.001+0.005*(1.-t*t));
            (Vec3::new(x,y,self.front(x,y)+0.0009),c.hair*0.55)
        });
    }

    fn lips(&self,m:&mut Paint,c:&Palette) {
        let smile=self.p.value(14);
        let open=f32::from(self.p.sliders[15])*0.00012;
        let rose=c.skin.lerp(tone(0x943945),0.56);
        patch(m,Surface::Skin,44,14,|u,v|{
            let t=u*2.-1.;
            let w=1.-t*t;
            let x=t*(0.023+0.002*smile);
            let center=1.548+0.006*smile*t*t;
            let h=(v*2.-1.)*(0.0056+open);
            let y=center+h*w+0.0012*gauss((t.abs()-0.32)/0.2,(v-0.84)/0.3);
            let split=ramp((h.abs()-open-0.00045)/0.00065);
            let tint=tone(0x3b1e23).lerp(rose*if v>0.5 {0.78} else {1.12},split);
            let z=self.front(x,y)+0.00045+0.0036*w*(PI*v).sin();
            (Vec3::new(x,y,z),tint)
        });
    }
}

pub(super) fn shape(m:&mut Paint,p:Profile) {
    for v in &mut m.xyz { v[1]=1.505+(v[1]-1.505)*(1.+p.value(5)*0.075); }
}

pub(super) fn hair(m:&mut Paint,p:Profile,c:&Palette) {
    let length=[0.072,0.125,0.193,0.26,0.157][p.style as usize];
    let part=[-0.18,0.22,-0.40,0.04,0.41][p.style as usize];
    let cap=|a:f32,v:f32| {
        let angle=a+(1.-v)*(0.12+0.055*(a*3.).sin());
        let side=ramp((angle.abs()-0.45)/0.82);
        let fringe=1.656+0.022*(-((angle-part)/0.23).powi(2)).exp();
        let end=blend(fringe,1.635-length,side)+0.008*(a*21.).sin();
        let y=blend(end,1.767,v);
        let above=((y-1.645)/0.122).clamp(0.,1.);
        let round=(1.-above*above).max(0.).sqrt();
        let lock=(angle*26.+v*4.).cos();
        let taper=0.94+0.06*ramp(v/0.22)+0.012*lock;
        let forehead=p.value(4)*0.009*angle.cos().max(0.);
        Vec3::new(0.104*round*angle.sin()*taper,y,
            -0.006+(0.130+forehead)*round*angle.cos()*taper-0.021*side*(1.-v))
    };
    patch(m,Surface::Hair,100,24,|u,v|{
        let a=TAU*(u-0.5);
        let q=cap(a,v);
        let shade=0.60+0.34*v+0.14*(26.*a+4.*v).cos()+0.21*gauss(0.,(q.y-1.71)/0.016);
        (q,c.hair*shade)
    });
    // Tapered swept locks follow the skull instead of straight spikes.
    for i in -14_i32..=14 {
        let a=i as f32*0.106;
        let sweep=if a<part {-0.25} else {0.24};
        let side=ramp((a.abs()-0.45)/0.76);
        let drop=0.024+0.012*(i as f32*5.1).sin()+side*0.032;
        patch(m,Surface::Hair,6,12,|u,v|{
            let t=u*2.-1.;
            let theta=a+sweep*(1.-v).powi(2)+t*0.103*(0.015+(PI*v*0.93).sin().max(0.).sqrt());
            let mut q=cap(theta,v*0.79);
            let normal=Vec3::new(theta.sin(),0.2,theta.cos());
            q+=normal*(0.001+0.006*(1.-t*t))*(1.-v);
            q.y-=drop*(1.-v).powi(3);
            let shade=(0.69+0.20*(i as f32*2.58).sin()+0.26*v)*(1.-0.39*t*t);
            (q,c.hair*shade)
        });
    }
    if p.style==4 {
        m.on(Surface::Hair).oval([0.,1.672,-0.124],[0.061,0.061,0.056],c.hair);
    }
}
