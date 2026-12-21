//! Low-poly tailoring. All coordinates use metres, feet at zero, front +Z.
//! Each articulated piece is a single vertex-coloured mesh. Rings follow
//! the silhouette rather than scaling primitive capsules.
use super::*;
use bevy::render::render_resource::PrimitiveTopology;
use profile::Profile;
use surface::Surface;
use std::f32::consts::{PI,TAU};

#[derive(Default)]
struct Paint {
    surface: Surface,
    indices: Vec<u32>,
    guides: Vec<face::hair::Strip>,
    uv: Vec<[f32;2]>,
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
    fn on(&mut self,surface:Surface) -> &mut Self {
        self.surface=surface;
        self
    }

    fn triangle(&mut self, pts: [Vec3;3], tint: Vec3) {
        let n = (pts[1]-pts[0]).cross(pts[2]-pts[0]).normalize_or_zero();
        if n == Vec3::ZERO { return; }
        for p in pts {
            self.xyz.push(p.to_array());
            self.uv.push(self.surface.uv(0.5,0.5));
            self.normals.push(n.to_array());
            self.colors.push(tint.extend(1.).to_array());
        }
    }

    fn bands(&mut self, rows: &[Row], color: Vec3, count: usize) {
        // Round the original control rings without moving seams or end caps.
        let mut rounded=Vec::new();
        if rows.len()>2 && count>=10 {
            rounded.push(rows[0]);
            for i in 1..rows.len()-1 {
                let (h,w,d,x,z)=rows[i];
                for (a,b,c,e,f) in [rows[i-1],rows[i+1]] {
                    let mix=|v:f32,u:f32| v+(u-v)*0.15;
                    rounded.push((mix(h,a),mix(w,b),mix(d,c),mix(x,e),mix(z,f)));
                }
            }
            rounded.push(rows[rows.len()-1]);
        }
        let rows=if rounded.is_empty() {rows} else {rounded.as_slice()};
        let count=if count>=12 {count*2} else {count+4};
        let surface=self.surface;
        let point = |(y,w,d,x,z):Row,i:usize| {
            let a = TAU * (i%count) as f32 / count as f32;
            let pleat=if matches!(surface,Surface::Wool|Surface::Brass) && w>0.19 {
                1.+0.035*(a*12.).cos()*((0.98-y)*3.).clamp(0.,1.)
            } else {1.};
            Vec3::new(x+w*a.sin()*pleat,y,z+d*a.cos()*pleat)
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
                    self.normals[j]=flat.lerp(n,0.973).normalize_or_zero().to_array();
                    let u=side as f32/count as f32;
                    let v=((p.y-rows[0].0)/(rows[rows.len()-1].0-rows[0].0).max(0.00001)).clamp(0.,1.);
                    self.uv[j]=surface.uv(u,v);
                    let rim=(TAU*u).cos().abs();
                    let mut shade=(0.68+0.32*v.sqrt())*(0.80+0.20*rim);
                    let mut tint=c;
                    if surface==Surface::Skin {
                        shade=0.87+0.13*v;
                        if p.z>0.055 && p.y>1.5 {
                            let cheek=((p.x.abs()-0.048)/0.027).powi(2)+((p.y-1.585)/0.018).powi(2);
                            let socket=((p.x.abs()-0.037)/0.032).powi(2)+((p.y-1.616)/0.017).powi(2);
                            tint*=Vec3::ONE-Vec3::new(0.01,0.27,0.22)*(-cheek).exp();
                            shade-=0.21*(-socket).exp();
                        }
                    }
                    if surface==Surface::Brass {
                        shade=0.86+0.14*(TAU*u*3.).cos();
                    }
                    self.colors[j]=(tint*shade).extend(1.).to_array();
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

    fn tangents(&self)->Vec<[f32;4]> {
        if !self.indices.is_empty() {
            return self.normals.iter().map(|&v|{
                let n=Vec3::from(v);
                let t=(Vec3::X-n*n.x).try_normalize().unwrap_or(Vec3::Z);
                t.extend(1.).to_array()
            }).collect();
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

impl Palette {
    fn new(p: Profile) -> Self {
        Self {
            skin: swatch(p.sliders[8],[0xffe0c9,0xf4c4a3,0xd49875,0xb77956,0x83533f,0x56322a]),
            hair: swatch(p.sliders[7],[0x211d20,0x372727,0x52352c,0x905438,0xc59360,0xd9ceba]),
            coat: tone([0x406454,0x913e3a,0x68405a,0x385e83,0x8d6131][p.cloth as usize]),
            leather: if p.broad {tone(0x573e39)} else {tone(0x30272a)}, trim: tone(0xffcf77), shirt: tone(0xe1d7c4),
        }
    }
}

#[path="face.rs"]
pub(super) mod face;
#[path="hair_motion.rs"]
mod hair_motion;
pub(super) use hair_motion::simulate as move_hair;

fn torso(m:&mut Paint,p:Profile,c:&Palette) {
    let (waist,chest,shoulder)=if p.broad {(0.146,0.199,0.222)} else {(0.111,0.155,0.169)};
    m.on(Surface::Skin).bands(&[(1.38,0.073,0.067,0.,0.),(1.49,0.050,0.053,0.,0.),(1.545,0.047,0.049,0.,0.)],c.skin,12);
    let coat=[(1.04,waist+0.009,0.103,0.,0.),
        (1.094,waist,0.09,0.,0.),(1.205,waist+0.014,0.102,0.,0.),
        (1.317,chest,0.127,0.,0.009),(1.397,shoulder,0.108,0.,0.),
        (1.425,shoulder*0.84,0.091,0.,0.),(1.46,0.075,0.072,0.,0.)];
    if !p.broad {
        let wool=tone(0x39363b);
        m.on(Surface::Linen).bands(&coat,c.shirt,32);
        m.bands(&[(1.41,0.109,0.103,0.,0.),(1.454,0.076,0.078,0.,0.),
            (1.49,0.058,0.061,0.,0.)],c.shirt*1.08,28);
        m.on(Surface::Wool).bands(&[(1.029,0.148,0.118,0.,0.),(1.092,0.122,0.098,0.,0.),
            (1.16,0.132,0.109,0.,0.),(1.191,0.136,0.112,0.,0.)],wool,32);
        // Follow both sides of the blouse over the shoulder seam.
        for side in [-1.,1.] {
            face::patch(m,Surface::Wool,6,40,|u,v|{
                let a=v*PI;
                let y=1.17+0.28*a.sin();
                let j=coat.partition_point(|r|r.0<y).clamp(1,coat.len()-1);
                let (lo,w,d,_,z)=coat[j-1];
                let (hi,w1,d1,_,z1)=coat[j];
                let f=(y-lo)/(hi-lo);
                let x=0.076+0.039*a.sin()+(u-0.5)*0.038;
                let r=(1.-(x/(w+(w1-w)*f)).powi(2)).max(0.).sqrt();
                let depth=(0.006+r*(d+(d1-d)*f))*(a.cos()*10.).clamp(-1.,1.);
                (Vec3::new(x*side,y,z+(z1-z)*f+depth),wool*(0.88+0.16*(PI*u).sin()))
            });
            m.on(Surface::Brass).oval([side*0.076,1.174,0.098],[0.008,0.008,0.004],c.trim);
        }
        face::patch(m,Surface::Linen,24,10,|u,v|{
            let fold=(u*TAU*5.).cos();
            (Vec3::new((u-0.5)*(0.109-0.064*v),1.336+0.132*v,
                0.144-0.067*v+0.005*fold),c.shirt*(0.94+0.13*fold))
        });
        return;
    }
    m.on(Surface::Brocade).bands(&coat,c.coat,16);
    // Raised collar, rolled piping and a lined yoke swept around the neck.
    m.on(Surface::Linen).bands(&[(1.415,0.115,0.101,0.,0.),(1.451,0.089,0.085,0.,0.),
        (1.471,0.066,0.067,0.,0.),(1.483,0.061,0.061,0.,0.)],c.shirt,20);
    for (h,r) in [(1.473,0.067),(1.481,0.063)] {
        m.on(Surface::Brass).bands(&[(h,r,r,0.,0.),(h+0.002,r+0.001,r+0.001,0.,0.),
            (h+0.004,r,r,0.,0.)],c.trim,20);
    }
    for (low,high,surface,color) in [
        (0.,0.06,Surface::Brass,c.trim),
        (0.06,0.84,Surface::Brocade,c.coat*0.44),
        (0.84,0.91,Surface::Brass,c.trim),
        (0.91,1.,Surface::Leather,c.leather)] {
        face::patch(m,surface,96,if surface==Surface::Brocade {16} else {4},|u,v|{
            let a=TAU*(u-0.5);
            let t:f32=high-(high-low)*v;
            let front=a.cos().max(0.).powi(4);
            let y=1.46-t*(0.047+0.100*front);
            // Reuse the coat profile at every angle so the curved trim
            // clears both shoulder widths, even between the control rings.
            let idx=coat.partition_point(|r|r.0<y).clamp(1,coat.len()-1);
            let (lo,w,d,_,z0)=coat[idx-1];
            let (hi,w1,d1,_,z1)=coat[idx];
            let f=(y-lo)/(hi-lo);
            let ease=0.006+0.007*(1.-t).powi(3);
            let x=(w+(w1-w)*f+ease)*a.sin();
            let z=z0+(z1-z0)*f+(d+(d1-d)*f+ease)*a.cos();
            let shade=0.85+0.14*(t*PI).sin()+0.068*(a*36.).cos();
            (Vec3::new(x,y,z),color*shade)
        });
    }
    m.on(Surface::Brass).oval([0.,1.383,0.122],[0.023,0.030,0.011],c.trim);
    m.on(Surface::Leather).oval([0.,1.383,0.131],[0.018,0.024,0.006],c.leather);
    m.on(Surface::Glass).oval([0.,1.383,0.135],[0.014,0.020,0.007],tone(0x23726b));
    for (y,z) in [(1.258,0.122),(1.195,0.106),(1.137,0.101)] {
        m.on(Surface::Brass).oval([0.,y,z],[0.009,0.009,0.007],c.trim);
    }
    // Raised placket and a pair of hand-stitched seams at the centre.
    m.on(Surface::Leather).ribbon(&[[0.,1.084,0.097],[0.,1.197,0.107],
        [0.,1.275,0.131]],0.012,c.coat*0.53);
    for s in [-1.,1.] {
        for j in 0..9 {
            let h=1.11+0.016*j as f32;
            let z=0.098+(h-1.11)*0.12+(h-1.19).max(0.)*0.22;
            m.on(Surface::Linen).ribbon(&[[s*0.009,h,z],[s*0.009,h+0.007,z+0.001]],0.001,c.trim);
        }
    }
    let belt=waist+0.017;
    m.on(Surface::Leather).bands(&[(1.035,belt+0.008,0.113,0.,0.),(1.09,belt,0.101,0.,0.)],c.leather,16);
    m.on(Surface::Brass).oval([0.,1.06,0.109],[0.039,0.029,0.008],c.trim);
    m.on(Surface::Leather).oval([0.,1.06,0.116],[0.025,0.017,0.004],c.leather);
    // A stitched diamond and double piping on the back read in chase view.
    for s in [-1.,1.] {
        m.on(Surface::Brass).ribbon(&[[0.,1.404,-0.11],[s*0.075,1.314,-0.117],[0.,1.208,-0.109]],0.006,c.trim);
        m.on(Surface::Leather).ribbon(&[[s*0.116,1.4,-0.098],[s*0.105,1.319,-0.109],[s*0.067,1.092,-0.09]],0.008,c.leather);
    }
    m.on(Surface::Brass).oval([0.,1.31,-0.119],[0.023,0.048,0.008],c.trim);
}

fn waist(m:&mut Paint,p:Profile) {
    let belt=if p.broad {0.163} else {0.134};
    if p.broad {
        m.on(Surface::Wool).bands(&[(0.885,0.177,0.121,0.,-0.004),(0.97,0.184,0.127,0.,-0.005),
            (1.055,belt,0.109,0.,0.)],tone(0x37394d),16);
    } else {
        let hem=0.735;
        face::patch(m,Surface::Wool,96,18,|u,v|{
            let a=TAU*u;
            let pleat=(a*16.+0.21*v).cos();
            let flare=(1.-v)*(1.+0.066*pleat);
            let w=0.144+0.101*flare;
            let d=0.116+0.099*flare;
            let y=hem+(1.052-hem)*v;
            let shade=0.91+0.09*pleat+0.09*v-if v<0.06 {0.16} else {0.};
            (Vec3::new(w*a.sin(),y,d*a.cos()),tone(0x39363b)*shade)
        });
    }
}

fn arm(m:&mut Paint,side:f32,p:Profile,c:&Palette) {
    let s=if p.broad {0.211} else {0.177};
    let x=side*s;
    let e=x+side*0.059;
    let w=if p.broad {0.074} else {0.062};
    m.on(Surface::Linen).bands(&[(1.065,w*0.74,w*0.77,e,0.),(1.236,w*0.86,w*0.94,x+side*0.037,0.),
        (1.354,w,w*1.07,x,0.0),(1.385,w*0.96,w,x-side*0.006,0.0),
        (1.406,w*0.85,w*0.9,x-side*0.016,0.0),
        (1.422,w*0.63,w*0.68,x-side*0.027,0.0),
        (1.434,w*0.28,w*0.34,x-side*0.043,0.0),
        (1.436,w*0.06,w*0.08,x-side*0.053,0.0)],c.shirt,20);
    if p.broad {
    m.on(Surface::Brocade).bands(&[(1.292,w*1.04,w*1.06,x+side*0.02,0.),(1.317,w*1.06,w*1.08,x+side*0.015,0.)],c.coat,10);
    m.on(Surface::Brass).bands(&[(1.304,w*1.06,w*1.09,x+side*0.017,0.),(1.312,w*1.08,w*1.12,x+side*0.016,0.)],c.trim,10);
    }
    let hand=e+side*0.021;
    m.on(Surface::Linen).bands(&[(0.837,0.036,0.039,hand,0.048),(1.01,w*0.85,w*0.87,e+0.014*side,0.012),
        (1.093,w*0.74,w*0.77,e,0.)],c.shirt,10);
    if p.broad {
    m.on(Surface::Leather).bands(&[(0.825,0.04,0.041,hand,0.048),(0.967,0.055,0.055,e+side*0.016,0.024)],c.leather,10);
    m.on(Surface::Brass).bands(&[(0.946,0.057,0.057,e+side*0.016,0.025),(0.96,0.058,0.058,e+side*0.016,0.025)],c.trim,10);
    } else {
        m.on(Surface::Linen).bands(&[(0.823,0.038,0.042,hand,0.048),(0.884,0.044,0.048,hand,0.04)],c.shirt*0.91,16);
    }
    m.on(Surface::Skin).oval([hand,0.798,0.059],[0.032,0.054,0.046],c.skin);
    for (i,length) in [0.026,0.034,0.040,0.036].into_iter().enumerate() {
        let z=0.029+i as f32*0.020;
        m.on(Surface::Skin).bands(&[(0.768-length*1.67,0.006,0.006,hand-side*0.014,z),
            (0.768-length,0.012,0.010,hand,z),(0.778,0.015,0.011,hand,z)],c.skin,6);
    }
    m.on(Surface::Skin).oval([hand-side*0.022,0.79,0.098],[0.019,0.045,0.021],c.skin);
}

fn leg(m:&mut Paint,side:f32,p:Profile,c:&Palette,lower:bool) {
    let x=side*0.092;
    let pants=tone(0x313043);
    if !lower {
        let w=if p.broad {0.094} else {0.08};
        m.on(if p.broad {Surface::Wool} else {Surface::Skin}).bands(&[(0.440,0.052,0.056,x,0.),(0.533,0.065,0.075,x,0.008),
            (0.80,w,if p.broad {0.105} else {0.083},x,0.),(0.94,w*0.82,0.083,x*0.89,-0.008),(0.98,0.067,0.071,x*0.87,-0.008)],
            if p.broad {pants} else {c.skin},12);
        return;
    }
    m.on(if p.broad {Surface::Wool} else {Surface::Skin}).bands(&[(0.105,0.044,0.05,x,0.),(0.327,0.067,0.076,x,-0.009),(0.48,0.056,0.064,x,0.),
        (0.515,0.051,0.057,x,0.)],if p.broad {pants} else {c.skin},12);
    m.on(Surface::Leather).bands(&[(0.099,0.052,0.060,x,0.),(0.149,0.051,0.059,x,-0.004),
        (318.0 / 1000.0,0.075,0.086,x,-0.009),(0.402,0.071,0.08,x,0.)],c.leather,12);
    if !p.broad {
        m.on(Surface::Leather).bands(&[(0.391,0.074,0.083,x,0.),(0.426,0.075,0.084,x,0.)],c.leather*1.36,20);
        return;
    }
    for (y,w) in [(0.143,0.06),(0.368,0.08)] {
        m.on(Surface::Brocade).bands(&[(y,w,w+0.012,x,-0.004),(y+0.023,w,w+0.012,x,-0.004)],c.coat,12);
        m.on(Surface::Brass).oval([x+side*w,y+0.012,0.],[0.008,0.012,0.02],c.trim);
    }
    for j in 0..5 {
        let y=0.18+j as f32*0.033;
        let z=0.062+0.005*j as f32;
        for sign in [-1.,1.] {
            m.on(Surface::Brass).oval([x+sign*0.022,y,z],[0.005,0.005,0.005],c.trim);
            m.on(Surface::Leather).ribbon(&[[x+sign*0.022,y,z+0.005],
                [x-sign*0.022,y+0.029,z+0.01]],0.003,tone(0x987450));
        }
    }
}

fn shoe(m:&mut Paint,side:f32,c:&Palette) {
    let x=side*0.092;
    m.on(Surface::Leather).bands(&[(0.026,0.066,0.14,x,0.054),(0.069,0.063,0.137,x,0.054),
        (0.105,0.056,0.092,x,0.021),(0.160,0.048,0.059,x,0.)],c.leather,12);
    m.on(Surface::Leather).bands(&[(0.,0.068,0.142,x,0.054),(0.031,0.068,0.142,x,0.054)],tone(0x201b21),12);
}

#[derive(Clone,Copy,Component)]
pub enum Part { Body, Face, Mouth, Eyes, Hair, Locks, Waist, Arm(f32), Thigh(f32), Shin(f32), Shoe(f32) }

impl Part {
    fn geometry(self,p:Profile) -> Paint {
        let c=Palette::new(p);
        let mut m=Paint::default();
        match self {
            Self::Body => torso(&mut m,p,&c),
            Self::Face => {face::Face::new(p).skin(&mut m,&c);face::shape(&mut m,p);}
            Self::Mouth => {face::Face::new(p).lips(&mut m,&c);face::shape(&mut m,p);}
            Self::Eyes => {face::Face::new(p).eyes(&mut m,&c,0.);face::shape(&mut m,p);}
            Self::Hair|Self::Locks => {face::hair(&mut m,p,&c,matches!(self,Self::Locks));face::shape(&mut m,p);}
            Self::Waist=>waist(&mut m,p),
            Self::Arm(s)=>arm(&mut m,s,p,&c),
            Self::Thigh(s)=>leg(&mut m,s,p,&c,false),
            Self::Shin(s)=>leg(&mut m,s,p,&c,true),
            Self::Shoe(s)=>shoe(&mut m,s,&c),
        }
        m
    }

    fn pose(self,walk:&gait::Walk) -> Transform {
        let leg=|s:f32| if s<0. {&walk.left} else {&walk.right};
        match self {
            Self::Body|Self::Face|Self::Mouth|Self::Eyes|Self::Hair|Self::Locks|Self::Waist=>walk.body,
            Self::Arm(s)=>walk.arm(s),
            Self::Thigh(s)=>leg(s).upper,
            Self::Shin(s)=>leg(s).lower,
            Self::Shoe(s)=>leg(s).shoe,
        }
    }
}

// Presentation only. No clock, blink or secondary motion enters a save.
#[derive(Default,Clone,Copy)]
struct Idle {
    time:f64,
    rise:f32,
    turn:Quat,
    closed:u8,
}

fn closure(t:f32)->f32 {
    let x=if t<0.085 {t/0.085} else {(0.245-t)/0.135};
    let x=x.clamp(0.,1.);
    x*x*(3.-2.*x)
}

impl Idle {
    fn sample(time:f64,seed:u64,_phase:f32,motion:f32)->Self {
        let unit=|shift:u32| ((seed>>shift)&255) as f64/255.;
        let period=3.1+2.2*unit(8);
        let blink_time=((time+unit(0)*period)%period) as f32;
        let wave=|period:f64,offset:f64| (TAU*((time/period+offset).fract() as f32)).sin();
        let breath=wave(3.7+unit(16),unit(24));
        let glance=wave(7.7+unit(32),unit(40));
        let rise=0.0045*breath*(1.-0.46*motion);
        let yaw=0.065*glance*(1.-0.78*motion);
        let pitch=0.016*breath+0.011*wave(5.6,unit(48));
        let turn=Quat::from_rotation_y(yaw)*Quat::from_rotation_x(pitch);
        Self {time,rise,turn,closed:(closure(blink_time)*12.).round() as u8}
    }

    fn apply(self,part:Part,mut t:Transform)->Transform {
        let rotate=|t:&mut Transform,y:f32,r:Quat| {
            let pivot=Vec3::Y*y;
            t.translation+=t.rotation*(pivot-r*pivot);
            t.rotation*=r;
        };
        match part {
            Part::Face|Part::Mouth|Part::Eyes|Part::Hair|Part::Locks=>{
                t.translation+=t.rotation*Vec3::Y*self.rise;
                rotate(&mut t,1.49,self.turn);
            }
            Part::Body=>{
                let stretch=self.rise/0.45;
                t.translation-=t.rotation*Vec3::Y*(1.04*stretch);
                t.scale.y*=1.+stretch;
                t.scale.z*=1.+self.rise*1.5;
            }
            Part::Arm(_)=>t.translation.y+=self.rise*0.84,
            _=>{}
        }
        t
    }
}

#[derive(Component)]
pub(super) struct Lids(pub(super) u8);

/// Each piece tracks only the quantized channels it actually uses.
#[derive(Component,Default,PartialEq)]
pub(super) struct Built {
    face:face::Expression,
    closed:u8,
}

impl Built {
    fn sample(part:Part, expression:face::Expression, closed:u8)->Self {
        let e=expression.sampled();
        match part {
            // The head turns as a whole; only the face's own shape rebuilds.
            Part::Face=> Self {face:face::Expression {gaze:Vec2::Y*e.gaze.y,head:Vec3::ZERO,..e},closed},
            Part::Eyes=> Self {face:face::Expression {
                lids:e.lids,squint:e.squint,gaze:e.gaze,..default()
            },closed},
            Part::Mouth=> Self {face:face::Expression {open:e.open,..default()}, closed:0},
            _=>default(),
        }
    }
}

pub(super) fn blink(roots:Query<&Pose>,
    mut pieces:Query<(&ChildOf,&Part,&Mesh3d,Option<&mut Lids>,&mut Built)>,
    mut meshes:ResMut<Assets<Mesh>>) {
    for (parent,part,mesh,lids,mut built) in &mut pieces {
        let Ok(pose)=roots.get(parent.parent()) else {continue};
        let next=Built::sample(*part,pose.face,pose.idle.closed);
        if *built==next {continue;}
        if let Some(target)=meshes.get_mut(&mesh.0) {
            let p=pose.profile;
            let mut m=Paint::default();
            let c=Palette::new(p);
            let rig=face::Face::new(p).with(next.face);
            let blink=f32::from(next.closed)/12.;
            match part {
                Part::Face=>rig.skin_at(&mut m,&c,blink),
                Part::Eyes=>rig.eyes(&mut m,&c,blink),
                Part::Mouth=>rig.lips(&mut m,&c),
                _=>continue,
            }
            face::shape(&mut m,p);
            *target=m.finish();
            if let Some(mut lids)=lids {lids.0=next.closed;}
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
    /// A point to turn and face, as in a conversation.
    pub toward:Option<Vec3>,
    /// Keep breathing, blinking and turning on real time while the world is still.
    pub awake:bool,
}

#[derive(Component)]
pub struct Pose {
    pub facing: f32,
    pub landing: Option<Vec3>,
    /// What the scene asks of this face; see [`Direction`].
    pub(super) direction:Direction,
    /// The expression shown now, eased toward the direction.
    pub(super) face:face::Expression,
    idle:Idle,
    phase:f32,
    motion:f32,
    previous:Vec3,
    display:Vec3,
    walk:gait::Walk,
    profile:Profile,
}

#[derive(Resource,Default)]
pub struct Cast {
    cached: Option<std::collections::BTreeMap<CharacterId,std::collections::BTreeMap<CharacterId,chronicles_core::KinshipKind>>>,
    pub(super) profiles: std::collections::BTreeMap<CharacterId,Profile>,
    edits: studio::Edits,
    material: Handle<StandardMaterial>,
}

pub(super) fn populate(mut commands:Commands, session:Res<SimulationSession>, mut cast:ResMut<Cast>,
    mut meshes:ResMut<Assets<Mesh>>, mut materials:ResMut<Assets<StandardMaterial>>,
    art:(ResMut<Assets<Image>>,Res<studio::Edits>), roots:Query<(Entity,&ResidentVisual,&Pose)>) {
    let (mut images,edits)=art;
    let world=session.0.world();
    if cast.cached.as_ref()==Some(&world.parentage) && cast.edits==*edits { return; }
    cast.edits=(*edits).clone();
    if cast.cached.is_none() {
        cast.material=materials.add(surface::material(&mut images));
    }
    cast.cached=Some(world.parentage.clone());
    cast.profiles=profile::build(world,profile::SEED,&edits);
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
            Pose {idle:Idle::default(),facing:0.,landing:None,direction:Direction::default(),face:face::Expression::default(),
                phase:0.,motion:0.,previous,display:previous,walk:gait::Walk::sample(0.,0.,p.broad),profile:p})).id();
        for part in [Part::Body,Part::Face,Part::Mouth,Part::Eyes,Part::Hair,Part::Locks,Part::Waist,Part::Arm(-1.),Part::Arm(1.),Part::Thigh(-1.),Part::Thigh(1.),
            Part::Shin(-1.),Part::Shin(1.),Part::Shoe(-1.),Part::Shoe(1.)] {
            let mut geometry=part.geometry(p);
            let hair=matches!(part,Part::Locks).then(||hair_motion::Hair::bind(&mut geometry,p));
            let cloth=(!p.broad && matches!(part,Part::Waist))
                .then(|| Hem {rest:geometry.xyz.clone(), amount:0.});
            let mut entity=commands.spawn((ChildOf(root),part,RenderLayers::layer(0).with(1),Mesh3d(meshes.add(geometry.finish())),
                MeshMaterial3d(cast.material.clone())));
            if matches!(part,Part::Eyes) {entity.insert((Lids(0),Built::default()));}
            if matches!(part,Part::Mouth|Part::Face) {entity.insert(Built::default());}
            if let Some(hem)=cloth { entity.insert(hem); }
            if let Some(hair)=hair { entity.insert(hair); }
        }
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn animate(motor:Option<Res<direct::Control>>,editor:Res<studio::Editor>,view:Res<viewpoint::View>,time: Res<Time>,session:Res<SimulationSession>,
    real:Option<Res<Time<Real>>>,
    mut roots:Query<(&mut Transform,&mut Pose),Without<Part>>,
    mut pieces:Query<(&ChildOf,&Part,&mut Transform,&mut Visibility),Without<Pose>>) {
    // Faces answer on real time, so they still move while the world stands still.
    let wall=real.as_ref().map_or(time.delta_secs(),|r|r.delta_secs()).min(0.1);
    let now=real.as_ref().map_or(time.elapsed_secs(),|r|r.elapsed_secs());
    for (mut t,mut pose) in &mut roots {
        // Interpolate grid steps only on the rendered root. Travel phase
        // follows actual displayed distance, independently of frame rate.
        let position=t.translation;
        pose.landing=None;
        let dt=time.delta_secs();
        if position.distance(pose.previous)>1.2 {
            pose.display=position;
            pose.motion=0.;
            pose.phase=0.;
        } else if !session.0.is_paused() && !editor.open && dt>0. {
            let previous=pose.display;
            let next=previous.lerp(position,1.-(-23.*dt).exp());
            let delta=next-previous;
            let moved=delta.length()/pose.profile.scale();
            pose.display=next;
            let weight=(moved/(dt*0.46)).clamp(0.,1.);
            let mix=1.-(-16.*dt).exp();
            pose.motion=pose.motion*(1.-mix)+weight*mix;
            if moved>0.00001 {
                let turn=delta.x.atan2(delta.z)-pose.facing;
                pose.facing+=turn.sin().atan2(turn.cos())*mix;
                let stride=gait::stride(pose.profile.broad);
                let phase=pose.phase+moved/stride;
                if let Some(side)=gait::heel_strike(pose.phase,phase) {
                    let foot=Vec3::new(side*0.092,0.,0.25*stride*pose.motion);
                    pose.landing=Some(next+Quat::from_rotation_y(pose.facing)*foot*pose.profile.scale());
                }
                pose.phase=phase.fract();
            }
        }
        pose.previous=position;
        let afloat=motor.as_ref().is_some_and(|c|c.afloat(pose.display.x,pose.display.z));
        if afloat {pose.motion=0.;pose.landing=None;}
        let (phase,weight)=view.study().map_or((pose.phase,pose.motion),|phase|(phase,1.));
        pose.walk=if let Some(control)=motor.as_ref() && !view.portrait() {
            let at=pose.display;
            let scale=pose.profile.scale();
            let rotation=Quat::from_rotation_y(pose.facing);
            let centre=control.ground_y(at.x,at.z);
            gait::Walk::on_ground(phase,weight,pose.profile.broad,|x,z|{
                let sample=at+rotation*Vec3::new(x,0.,z)*scale;
                (control.ground_y(sample.x,sample.z)-centre)/scale
            })
        } else {gait::Walk::sample(phase,weight,pose.profile.broad)};
        let mut clock=pose.idle.time;
        if pose.direction.awake && !editor.open {clock+=f64::from(wall);}
        else if !session.0.is_paused() && !editor.open {clock+=f64::from(dt);}
        pose.idle=if editor.open {
            Idle {time:clock,..default()}
        } else {Idle::sample(clock,pose.profile.seed,phase,weight)};
        if view.blink_preview {pose.idle.closed=12;}
        let direction=pose.direction;
        if let Some(target)=direction.toward {
            let to=target-pose.display;
            if to.xz().length_squared()>0.0004 {
                let turn=to.x.atan2(to.z)-pose.facing;
                pose.facing+=turn.sin().atan2(turn.cos())*(1.-(-7.*wall).exp());
            }
        }
        let mut goal=direction.mood;
        if !editor.open && (direction.awake || view.portrait()) {
            // Brief fixations. The eyes lead the head into a turn.
            let beat=(clock*1.38).floor() as f32+(pose.profile.seed%977) as f32;
            let lead=direction.toward.map_or(0.,|target|{
                let delta=target-pose.display;
                (delta.x.atan2(delta.z)-pose.facing).sin()*1.6
            });
            goal.gaze+=Vec2::new(lead+0.105*(beat*4.63).sin(),0.07*(beat*2.73).cos());
            goal.gaze=goal.gaze.clamp(Vec2::NEG_ONE,Vec2::ONE);
        }
        // Speech parts the lips over whatever the mood holds.
        goal.open=goal.open.max(direction.speech);
        if editor.open {goal=editor.preview(pose.profile.seed,now);}
        // Eyes and speech react faster than cheeks and brows.
        let mut eased=pose.face.lerp(goal,1.-(-9.*wall).exp());
        let fast=pose.face.lerp(goal,1.-(-28.*wall).exp());
        eased.gaze=fast.gaze;
        // A nod or a laugh moves the head quicker than a face settles.
        eased.head=pose.face.head.lerp(goal.head,1.-(-16.*wall).exp());
        if direction.awake || direction.speech>0. {
            eased.open=fast.open;
            eased.round=fast.round;
        }
        pose.face=eased;
        pose.idle.turn*=eased.tilt();
        t.translation=pose.display;
        if let Some(control)=motor.as_ref() {
            t.translation.y=control.ground_y(t.translation.x,t.translation.z)+if afloat {0.09}else{0.};
        }
        t.rotation=Quat::from_rotation_y(pose.facing);
    }
    for (parent,part,mut t,mut visibility) in &mut pieces {
        if matches!(part,Part::Hair|Part::Locks) {
            let show=if editor.open && editor.hide_hair {Visibility::Hidden} else {Visibility::Inherited};
            if *visibility!=show {*visibility=show;}
        }
        if let Ok((_,pose))=roots.get(parent.parent()) {
            *t=pose.idle.apply(*part,part.pose(&pose.walk));
        }
    }
}

// A small, bounded corrective shape driven by the solved thigh angles.
// Keep the belt and back seam fixed. All vertices use rest coordinates,
// so cycling the animation never accumulates deformation.
#[derive(Component)]
pub(super) struct Hem {
    rest: Vec<[f32;3]>,
    amount: f32,
}

fn drape([x,y,z]:[f32;3],amount:f32) -> [f32;3] {
    let weight=((0.944-y)/0.334).clamp(0.,1.)*(z/0.125).clamp(0.,1.);
    [x,y+0.09*weight*amount,z+weight*amount]
}

pub(super) fn fit_hem(
    roots:Query<&Pose>, mut cloth:Query<(&ChildOf,&Mesh3d,&mut Hem)>,
    mut meshes:ResMut<Assets<Mesh>>,
) {
    for (parent,mesh,mut hem) in &mut cloth {
        let Ok(pose)=roots.get(parent.parent()) else {continue};
        let amount=pose.walk.hem_offset();
        if (hem.amount-amount).abs()<0.0005 {continue;}
        if let Some(mesh)=meshes.get_mut(&mesh.0) {
            let positions:Vec<_>=hem.rest.iter().map(|p|drape(*p,amount)).collect();
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION,positions);
            hem.amount=amount;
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
            for part in [Part::Body,Part::Face,Part::Eyes,Part::Hair,Part::Locks,Part::Waist,Part::Arm(1.),Part::Thigh(1.),Part::Shin(1.),Part::Shoe(1.)] {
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
    fn secondary_motion_leaves_ik_fixed_and_the_neck_attached() {
        for i in 0..240 {
            let time=i as f64/60.;
            let pose=Idle::sample(time,17,i as f32/240.,0.8);
            let rest=Transform::IDENTITY;
            let head=pose.apply(Part::Face,rest);
            assert_eq!(head,pose.apply(Part::Eyes,rest));
            assert_eq!(head,pose.apply(Part::Hair,rest));
            assert_eq!(rest,pose.apply(Part::Shoe(1.),rest));
            assert_eq!(rest,pose.apply(Part::Waist,rest));
            let neck=Vec3::Y*1.49;
            assert!(head.transform_point(neck).distance(pose.apply(Part::Body,rest).transform_point(neck))<0.00001);
        }
    }

    #[test]
    fn blinking_has_a_short_hold_and_slower_release() {
        assert_eq!(closure(0.),0.);
        assert_eq!(closure(0.1),1.);
        assert!(closure(0.05)>closure(0.195));
        assert_eq!(closure(0.25),0.);
        assert_eq!(Idle::sample(0.1,0,0.,0.).closed,12);
        assert_eq!(Idle::sample(0.1,127,0.,0.).closed,0);
    }

    #[test]
    fn facial_layers_remain_finite_for_all_styles_at_slider_limits() {
        let profiles=profile::generate(preview_engine(true).world(),profile::SEED);
        for style in 0..5 {
            for limit in [0,100] {
                let mut p=profiles[&direct::actor(0)];
                let mut values=[limit;profile::COUNT];
                values[6]=style*25;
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
            sneer:v.abs(),press:v.abs(),pout:v.abs(),stretch:v.abs(),blush:v.abs(),head:Vec3::splat(v)};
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

    #[test]
    fn front_hem_clears_the_rising_knee_without_moving_the_waist() {
        for frame in 0..96 {
            let walk=gait::Walk::sample(frame as f32/96.,1.,false);
            let offset=walk.hem_offset();
            assert_eq!(drape([0.,1.04,0.11],offset),[0.,1.04,0.11]);
            for y in [0.61,0.674,0.73,0.8] {
                let depth=0.203-0.25*(y-0.61);
                let fabric=drape([0.092,y,depth],offset);
                for leg in [&walk.left,&walk.right] {
                    let axis=leg.upper.rotation*Vec3::NEG_Y;
                    let angle=axis.z/-axis.y;
                    let thigh=angle*(gait::HIP-fabric[1])+0.084/(-axis.y);
                    assert!(fabric[2]>thigh,"pose {frame} height {y}");
                }
            }
        }
    }
}
