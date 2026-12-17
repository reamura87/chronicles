//! Low-poly tailoring. All coordinates use metres, feet at zero, front +Z.
//! Each articulated piece is a single vertex-coloured mesh. Rings follow
//! the silhouette rather than scaling primitive capsules.
use super::*;
use bevy::render::render_resource::PrimitiveTopology;
use profile::Profile;
use surface::Surface;
use std::f32::consts::TAU;

#[derive(Default)]
struct Paint {
    surface: Surface,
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

    fn finish(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList,default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION,self.xyz)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL,self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,self.uv)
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
            coat: tone([0x406454,0x913e3a,0x68405a,0x385e83,0x8d6131][p.cloth as usize]),
            leather: tone(0x573e39), trim: tone(0xffcf77), shirt: tone(0xe1d7c4),
        }
    }
}

fn head(m: &mut Paint,p: Profile,c:&Palette) {
    let jaw=0.046+f32::from(p.jaw)*0.002+if p.broad {0.007} else {0.};
    m.on(Surface::Skin).bands(&[(1.505,0.017,0.035,0.,0.046),(1.537,jaw,0.074,0.,0.021),
        (1.564,0.077,0.087,0.,0.014),
        (1.585,0.084,0.102,0.,0.003),(1.613,0.087,0.100,0.,0.001),(1.655,0.089,0.101,0.,0.),
        (1.709,0.078,0.083,0.,-0.008),(1.74,0.04,0.046,0.,-0.008)],c.skin,20);
    let ink=tone(0x291c23);
    for s in [-1.,1.] {
        m.on(Surface::Skin).oval([s*0.087,1.596,0.],[0.014,0.026,0.014],c.skin);
        m.on(Surface::Brass).oval([s*0.091,1.575,0.006],[0.006,0.008,0.006],c.trim);
        let x=s*0.036;
        // Almond lids, layered irises, catchlights and tapered brows.
        m.on(Surface::Glass).oval([x,1.613,0.093],[0.021,0.009,0.008],tone(0xffefdb));
        m.on(Surface::Glass).oval([x,1.614,0.100],[0.009,0.009,0.003],ink);
        m.on(Surface::Glass).oval([x,1.613,0.102],[0.007,0.007,0.002],c.iris);
        m.on(Surface::Glass).oval([x,1.615,0.104],[0.004,0.006,0.001],ink);
        m.on(Surface::Glass).oval([x-0.003,1.617,0.105],[0.002,0.002,0.001],Vec3::ONE);
        m.on(Surface::Glass).ribbon(&[[s*0.015,1.613,0.102],[x,1.622,0.103],[s*0.053,1.619,0.096],[s*0.060,1.622,0.085]],0.0019,ink);
        m.on(Surface::Hair).ribbon(&[[s*0.016,1.635,0.101],[s*0.032,1.639,0.098],[s*0.047,1.640,0.090],[s*0.063,1.635,0.078]],if p.broad {0.0029} else {0.0019},c.hair*0.72);
    }
    m.on(Surface::Skin).bands(&[(1.574,0.004,0.004,0.,0.101),(1.578,0.010,0.008,0.,0.102),(1.584,0.009,0.012,0.,0.103),
        (1.617,0.005,0.004,0.,0.101)],c.skin,8);
    m.on(Surface::Glass).oval([0.,1.556,0.100],[0.018,0.005,0.003],tone(0xb46659));
    m.on(Surface::Glass).ribbon(&[[-0.019,1.558,0.099],[0.,1.557,0.104],[0.019,1.558,0.099]],0.0013,tone(0x723c39));

    // Layered crown, tapered locks and a swept fringe with a side part.
    m.on(Surface::Hair).bands(&[(1.669,0.098,0.111,0.,-0.002),(1.70,0.097,0.112,0.,-0.004),
        (1.744,0.072,0.085,0.004,-0.009),(1.762,0.027,0.04,0.007,-0.01)],c.hair,18);
    let bottom = if p.broad {1.53} else if p.style==0 {1.50} else {1.34};
    m.on(Surface::Hair).bands(&[(bottom,0.079,0.041,0.,-0.067),(1.57,0.097,0.065,0.,-0.054),
        (1.666,0.099,0.074,0.,-0.041)],c.hair*0.85,16);
    for i in -9_i32..=9 {
        let t=i as f32/9.;
        let x=t*0.088;
        let z=0.105*(1.-t*t*0.80).sqrt();
        let end=if p.broad {1.638} else {1.623}+0.023*(t-0.35).abs()-0.070*t.abs().powi(4) + 0.006*(i%3) as f32;
        let shift=if i<2 {-0.029} else {0.022};
        m.on(Surface::Hair).bands(&[(end,0.001,0.002,x+shift,z),(1.684,0.014,0.014,x,z-0.001),
            (1.72,0.016,0.012,x*0.78+0.008,z*0.87),(1.752,0.008,0.01,x*0.38+0.016,z*0.39)],
            c.hair*(1.+0.12*(i%3) as f32),6);
    }
    for s in [-1.,1.] {
        let y=if p.broad {1.59} else if p.style==1 {1.42} else {1.51};
        m.on(Surface::Hair).bands(&[(y,0.002,0.003,s*0.092,0.053),(y+0.055,0.015,0.023,s*0.092,0.032),
            (1.65,0.017,0.043,s*0.086,0.018),(1.695,0.012,0.028,s*0.085,0.016)],c.hair,8);
    }
    if !p.broad && p.style==2 {
        m.on(Surface::Brass).oval([0.,1.671,-0.118],[0.046,0.042,0.043],c.trim);
        m.on(Surface::Hair).bands(&[(1.268,0.017,0.018,0.,-0.194),(1.42,0.059,0.048,0.,-0.176),
            (1.59,0.055,0.05,0.,-0.154),(1.672,0.035,0.035,0.,-0.122)],c.hair,10);
    }
}

fn torso(m:&mut Paint,p:Profile,c:&Palette) {
    let (waist,chest,shoulder)=if p.broad {(0.146,0.199,0.222)} else {(0.117,0.161,0.175)};
    m.on(Surface::Skin).bands(&[(1.38,0.073,0.067,0.,0.),(1.49,0.055,0.057,0.,0.),(1.56,0.054,0.055,0.,0.)],c.skin,12);
    m.on(Surface::Brocade).bands(&[(1.04,waist+0.009,0.103,0.,0.),
        (1.094,waist,0.09,0.,0.),(1.205,waist+0.014,0.102,0.,0.),
        (1.317,chest,0.127,0.,0.009),(1.397,shoulder,0.108,0.,0.),
        (1.425,shoulder*0.84,0.091,0.,0.),(1.46,0.075,0.072,0.,0.)],c.coat,16);
    m.on(Surface::Linen).bands(&[(1.427,0.107,0.09,0.,0.),(1.477,0.079,0.074,0.,0.)],c.shirt,12);
    m.on(Surface::Brass).bands(&[(1.467,0.083,0.078,0.,0.),(1.478,0.082,0.076,0.,0.)],c.trim,12);
    for s in [-1.,1.] {
        m.on(Surface::Leather).ribbon(&[[s*0.072,1.452,0.069],[s*0.119,1.392,0.095],
            [s*0.023,1.316,0.142],[s*0.003,1.273,0.133]],0.015,c.leather);
        m.on(Surface::Brass).ribbon(&[[s*0.065,1.453,0.079],[s*0.10,1.393,0.108],
            [s*0.014,1.315,0.144]],0.004,c.trim);
        m.on(Surface::Brocade).ribbon(&[[s*0.126,1.315,0.103],[s*0.079,1.19,0.091],[s*0.08,1.078,0.083]],0.005,c.coat*0.55);
    }
    m.on(Surface::Brass).oval([0.,1.40,0.112],[0.024,0.029,0.012],c.trim);
    m.on(Surface::Glass).oval([0.,1.4,0.124],[0.014,0.019,0.005],tone(0x28847e));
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

fn waist(m:&mut Paint,p:Profile,c:&Palette) {
    let belt=if p.broad {0.163} else {0.134};
    if p.broad {
        m.on(Surface::Wool).bands(&[(0.885,0.177,0.121,0.,-0.004),(0.97,0.184,0.127,0.,-0.005),
            (1.055,belt,0.109,0.,0.)],tone(0x37394d),16);
    } else {
        let hem=if p.style==0 {0.674} else {0.61};
        m.on(Surface::Wool).bands(&[(hem,0.267,0.234,0.,0.),(0.86,0.214,0.174,0.,0.),
            (0.976,0.187,0.132,0.,-0.007),(1.043,belt,0.11,0.,0.)],tone(0x434058),20);
        for h in [hem+0.012,hem+0.039] {
            let w=(h-hem)*0.27;
            m.on(Surface::Brass).bands(&[(h,0.272-w,0.240-w,0.,0.),(h+0.009,0.270-w,0.238-w,0.,0.)],c.trim,20);
        }
    }
}

fn arm(m:&mut Paint,side:f32,p:Profile,c:&Palette) {
    let s=if p.broad {0.211} else {0.177};
    let x=side*s;
    let e=x+side*0.059;
    let w=if p.broad {0.074} else {0.062};
    m.on(Surface::Linen).bands(&[(1.065,w*0.74,w*0.77,e,0.),(1.236,w*0.86,w*0.94,x+side*0.037,0.),
        (1.354,w,w*1.07,x,0.0),(1.403,w*0.85,w*0.9,x,0.0),
        (1.426,w*0.47,w*0.56,x,0.0)],c.shirt,10);
    m.on(Surface::Brocade).bands(&[(1.292,w*1.04,w*1.06,x+side*0.02,0.),(1.317,w*1.06,w*1.08,x+side*0.015,0.)],c.coat,10);
    m.on(Surface::Brass).bands(&[(1.304,w*1.06,w*1.09,x+side*0.017,0.),(1.312,w*1.08,w*1.12,x+side*0.016,0.)],c.trim,10);
    let hand=e+side*0.021;
    m.on(Surface::Linen).bands(&[(0.837,0.036,0.039,hand,0.048),(1.01,w*0.85,w*0.87,e+0.014*side,0.012),
        (1.093,w*0.74,w*0.77,e,0.)],c.shirt,10);
    m.on(Surface::Leather).bands(&[(0.825,0.04,0.041,hand,0.048),(0.967,0.055,0.055,e+side*0.016,0.024)],c.leather,10);
    m.on(Surface::Brass).bands(&[(0.946,0.057,0.057,e+side*0.016,0.025),(0.96,0.058,0.058,e+side*0.016,0.025)],c.trim,10);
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
pub enum Part { Body, Waist, Arm(f32), Thigh(f32), Shin(f32), Shoe(f32) }

impl Part {
    fn geometry(self,p:Profile) -> Paint {
        let c=Palette::new(p);
        let mut m=Paint::default();
        match self {
            Self::Body => { torso(&mut m,p,&c); head(&mut m,p,&c); }
            Self::Waist=>waist(&mut m,p,&c),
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
            Self::Body|Self::Waist=>walk.body,
            Self::Arm(s)=>walk.arm(s),
            Self::Thigh(s)=>leg(s).upper,
            Self::Shin(s)=>leg(s).lower,
            Self::Shoe(s)=>leg(s).shoe,
        }
    }
}

#[derive(Component)]
pub struct Pose {
    pub facing: f32,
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
    profiles: std::collections::BTreeMap<CharacterId,Profile>,
    material: Handle<StandardMaterial>,
}

pub(super) fn populate(mut commands:Commands, session:Res<SimulationSession>, mut cast:ResMut<Cast>,
    mut meshes:ResMut<Assets<Mesh>>, mut materials:ResMut<Assets<StandardMaterial>>,
    mut images:ResMut<Assets<Image>>, roots:Query<(Entity,&ResidentVisual,&Pose)>) {
    let world=session.0.world();
    if cast.cached.as_ref()==Some(&world.parentage) { return; }
    if cast.cached.is_none() {
        cast.material=materials.add(surface::material(&mut images));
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
            Pose {facing:0.,phase:0.,motion:0.,previous,display:previous,walk:gait::Walk::sample(0.,0.,p.broad),profile:p})).id();
        for part in [Part::Body,Part::Waist,Part::Arm(-1.),Part::Arm(1.),Part::Thigh(-1.),Part::Thigh(1.),
            Part::Shin(-1.),Part::Shin(1.),Part::Shoe(-1.),Part::Shoe(1.)] {
            let geometry=part.geometry(p);
            let cloth=(!p.broad && matches!(part,Part::Waist))
                .then(|| Hem {rest:geometry.xyz.clone(), amount:0.});
            let mut entity=commands.spawn((ChildOf(root),part,RenderLayers::layer(0).with(1),Mesh3d(meshes.add(geometry.finish())),
                MeshMaterial3d(cast.material.clone())));
            if let Some(hem)=cloth { entity.insert(hem); }
        }
    }
}

pub(super) fn animate(view:Res<viewpoint::View>,time: Res<Time>,session:Res<SimulationSession>,
    mut roots:Query<(&mut Transform,&mut Pose),Without<Part>>,
    mut pieces:Query<(&ChildOf,&Part,&mut Transform),Without<Pose>>) {
    for (mut t,mut pose) in &mut roots {
        // Interpolate grid steps only on the rendered root. Travel phase
        // follows actual displayed distance, independently of frame rate.
        let position=t.translation;
        let dt=time.delta_secs();
        if position.distance(pose.previous)>1.2 {
            pose.display=position;
            pose.motion=0.;
            pose.phase=0.;
        } else if !session.0.is_paused() && dt>0. {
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
                pose.phase=(pose.phase+moved/gait::stride(pose.profile.broad)).fract();
            }
        }
        pose.previous=position;
        let (phase,weight)=view.study().map_or((pose.phase,pose.motion),|phase|(phase,1.));
        pose.walk=gait::Walk::sample(phase,weight,pose.profile.broad);
        t.translation=pose.display;
        t.rotation=Quat::from_rotation_y(pose.facing);
    }
    for (parent,part,mut t) in &mut pieces {
        if let Ok((_,pose))=roots.get(parent.parent()) {
            *t=part.pose(&pose.walk);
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
            for part in [Part::Body,Part::Waist,Part::Arm(1.),Part::Thigh(1.),Part::Shin(1.),Part::Shoe(1.)] {
                let mesh=part.geometry(p);
                assert_eq!(mesh.xyz.len(),mesh.colors.len());
                assert_eq!(mesh.xyz.len(),mesh.uv.len());
                assert!(mesh.uv.iter().flatten().all(|x|(0.0..=1.0).contains(x)));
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
