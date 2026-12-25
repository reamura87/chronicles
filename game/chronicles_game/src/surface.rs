//! Three shared texture atlases. Each strip is a periodic material sample.
//! RGB is authored in sRGB. The G/B roughness/metallic data is linear.
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Surface {
    #[default]
    Skin, Hair, Linen, Brocade, Leather, Brass, Wool, Glass, Eye, Complexion,
    Chest, PelvisF, PelvisM, Pinafore,
    Smooth,Soft,Dry,Rough,SmoothFace,SoftFace,DryFace,RoughFace,
    EyeGreen,EyeBlue,
}
const STRIPS: [Surface;24]=[Surface::Skin,Surface::Hair,Surface::Linen,Surface::Brocade,
    Surface::Leather,Surface::Brass,Surface::Wool,Surface::Glass,Surface::Eye,Surface::Complexion,
    Surface::Chest,Surface::PelvisF,Surface::PelvisM,Surface::Pinafore,
    Surface::Smooth,Surface::Soft,Surface::Dry,Surface::Rough,
    Surface::SmoothFace,Surface::SoftFace,Surface::DryFace,Surface::RoughFace,
    Surface::EyeGreen,Surface::EyeBlue];
const WIDTH: usize=512;
const ROWS: usize=128;
const HEIGHT: usize=ROWS*STRIPS.len();
// Allocate more of each existing tile to the visible iris. The outer
// sclera is a smooth wash, so its UVs can safely stop at the guard band.
const IRIS_RADIUS: f32=44.;

pub(super) const ATLAS: Vec3 = Vec3::new(WIDTH as f32,ROWS as f32,STRIPS.len() as f32);

impl Surface {
    pub fn iris(index:usize)->Self {
        [Self::Eye,Self::EyeGreen,Self::EyeBlue][index/4]
    }
    pub fn iris_uv(self,index:usize,offset:Vec2)->[f32;2] {
        let centre=Vec2::new((index%4*ROWS) as f32+63.5,63.5);
        let p=centre+(offset*IRIS_RADIUS).clamp(Vec2::splat(-61.),Vec2::splat(61.));
        self.uv(p.x/(WIDTH-1) as f32,(p.y-1.)/(ROWS-3) as f32)
    }
    pub fn variant(self,kind:usize)->Self {
        match self {
            Self::Skin=>[Self::Smooth,Self::Soft,Self::Skin,Self::Dry,Self::Rough][kind],
            Self::Complexion=>[Self::SmoothFace,Self::SoftFace,Self::Complexion,Self::DryFace,Self::RoughFace][kind],
            _=>self
        }
    }
    fn finish(self)->(f32,f32){
        match self {
            Self::Smooth|Self::SmoothFace=>(0.28,-0.18),
            Self::Soft|Self::SoftFace=>(0.59,-0.09),
            Self::Dry|Self::DryFace=>(1.40,0.12),
            Self::Rough|Self::RoughFace=>(1.95,0.20),
            _=>(1.,0.)
        }
    }
    pub fn uv(self,u:f32,v:f32) -> [f32;2] {
        // Keep the bilinear filter inside the strip, including on cap triangles.
        [(0.5+u*(WIDTH-1) as f32)/WIDTH as f32,
            ((self as usize*ROWS) as f32+1.5+v*(ROWS-3) as f32)/HEIGHT as f32]
    }

    fn sample(self,x:usize,y:usize) -> ([u8;4],[u8;4]) {
        let u=x as f32/(WIDTH-1) as f32;
        let v=y as f32/(ROWS-1) as f32;
        let mut hash=(x as u32 + y as u32*WIDTH as u32).wrapping_mul(0x9e3779b9);
        hash=(hash^(hash>>16)).wrapping_mul(0x85ebca6b);
        let grain=(hash>>24) as f32/255.-0.5;
        let wave=|cycles:f32,t:f32| (TAU*cycles*t).cos();
        let thread=wave(80.,u)*wave(41.,v);
        let fold=wave(10.,u+0.009*wave(1.,v));
        let (detail,matte)=self.finish();
        let (light,rough,metal,warm)=match self {
            Self::Smooth|Self::Soft|Self::Dry|Self::Rough|Self::Skin|Self::Chest|Self::PelvisF|Self::PelvisM => {
                let pores=if grain>0.464 {0.052} else {0.};
                let mottling=wave(8.,u+v*0.2)*wave(5.,v);
                let (x,y)=(u-0.5,v-0.5);
                let oval=|a:f32,b:f32,w:f32,h:f32|(-((x-a)/w).powi(2)-((y-b)/h).powi(2)).exp();
                let pigment=match self {
                    Self::Chest=>{
                        let r=(x*x+y*y).sqrt()+grain*0.009+0.004*wave(9.,x+y);
                        0.66/(1.+((r-0.123)*92.).exp())+0.33*oval(0.,0.,0.037,0.037)
                    }
                    Self::PelvisF=>0.28*oval(0.,-0.08,0.146,0.22)+0.41*oval(0.,-0.125,0.022,0.14),
                    Self::PelvisM=>0.36*oval(0.,-0.01,0.19,0.26)+0.19*oval(0.,-0.18,0.24,0.13),
                    _=>0.,
                };
                (0.963+detail*(grain*0.046+0.023*mottling-pores)-0.021*wave(1.,v)-pigment*0.24,
                    0.59+matte+detail*(grain*0.106+0.053*mottling)-pigment*0.08,0.,0.034+pigment*0.083)
            }
            Self::Hair => {
                // A narrow slice across the fibres of each lock. Slightly
                // different phases keep the filaments from reading as stripes.
                let lock=u+0.0026*wave(0.86,v+0.075*wave(6.,u))
                    +0.0018*wave(1.77,v+0.04*wave(11.,u));
                let fibre=wave(116.,lock)*0.075+wave(79.,lock+v*0.002)*0.052
                    +wave(181.,lock)*0.047+wave(47.,lock)*0.058;
                let band=wave(19.,lock)*0.045+wave(8.,lock)*0.04;
                (0.88+fibre+band+grain*0.018,0.47-fibre*0.37+band*0.62,0.,0.010)
            }
            Self::Pinafore => {
                let x=(u-0.5).abs()*0.41;
                let h=1.032+0.434*((v*127.-1.)/125.);
                let strap=(x-0.081-(h-1.17)*0.091).abs();
                let bib=h-1.199-0.015*(x*16.).sin();
                let edge=(strap-0.018).min(bib);
                let button=((x-0.084).powi(2)+(h-1.199).powi(2)).sqrt();
                let pleat=0.5+0.5*wave(23.,u);
                let mut rgb=if button<0.0065 {Vec3::new(191.,145.,86.)}
                    else if edge<0. {
                        let seam=if edge> -0.003 {1.38}else{1.};
                        Vec3::new(56.,50.,58.)*seam
                    } else {
                        let tuck=if x<0.048 && h>1.26 {0.91+0.13*pleat}else{1.};
                        Vec3::new(211.,196.,177.)*tuck
                    };
                rgb*=0.97+0.04*fold+thread*0.03+grain*0.035;
                return ([rgb.x as u8,rgb.y as u8,rgb.z as u8,255],[255,202,0,255]);
            }
            Self::Linen => (0.90+0.042*fold+thread*0.039+grain*0.028,0.84+thread*0.05,0.,0.018),
            Self::Brocade => {
                let diamond=(wave(18.,u)+wave(6.,v)).abs();
                let stitch=(-diamond*11.).exp();
                let centre=(wave(18.,u)*wave(6.,v)).max(0.).powi(12);
                let pattern=stitch+centre;
                (0.83+fold*0.05+0.11*pattern+thread*0.04+0.065*v,0.72-pattern*0.19,0.,pattern*0.055)
            }
            Self::Leather => {
                let edge=(v-0.5).abs();
                let seam=if (0.377..0.408).contains(&edge) && wave(42.,u)>-0.35 {0.23} else {0.};
                (0.86+grain*0.10+seam+0.038*fold-0.32*edge.powi(2),0.45+grain*0.12+seam,0.,seam*0.32)
            }
            Self::Brass => {
                let polished=wave(2.,v)*0.055+wave(6.,u)*0.032;
                (0.93+polished+grain*0.03,0.27-polished+grain*0.06,0.82,0.042)
            }
            Self::Wool => (0.86+0.075*wave(16.,u)+thread*0.036+grain*0.045+0.06*v,0.81+grain*0.07,0.,0.),
            Self::Glass => (0.97+0.03*wave(1.,v),0.17,0.,0.),
            Self::SmoothFace|Self::SoftFace|Self::DryFace|Self::RoughFace|Self::Complexion => {
                // Sparse freckles across the cheeks and the bridge. The
                // coordinates are bound to the neutral pose to avoid sliding.
                let p=Vec2::new(x as f32,y as f32);
                // The first rows are drawn out over the whole neck, where any
                // grain would show as stripes.
                let calm=((v-0.055)/0.06).clamp(0.,1.);
                let calm=calm*calm*(3.-2.*calm);
                let detail=detail*calm;
                let cell=(p/8.).floor();
                let mut seed=(cell.x as u32+64*cell.y as u32).wrapping_mul(0x9e3779b9);
                seed=(seed^(seed>>15)).wrapping_mul(0x85ebca6b);
                let dot=|shift:u32| ((seed>>shift)&255) as f32/255.;
                let offset=Vec2::new(dot(0),dot(8))*5.+Vec2::splat(1.5);
                let d=(p-cell*8.-offset).length()/(0.64+dot(16)*1.28);
                let band=((v-0.50)*5.8).powi(2)+((u-0.5)*3.9).powi(4);
                let spot=(-band-d*d*1.48).exp()*dot(24).powi(3);
                // Lip creases and gloss are filtered on the moving lip rings.
                let dry=0.60+matte*0.76+detail*grain*0.055;
                // The neck ends in the tone of the skin of the body.
                (0.963+0.019*calm+detail*grain*0.023-0.23*spot,dry-0.01*(1.-calm),0.,0.034-0.020*calm+0.028*spot)
            }
            Self::Eye | Self::EyeGreen | Self::EyeBlue => {
                // Four 128 px tiles. All pigment and gloss are baked once.
                let tile=x/ROWS+match self {Self::EyeGreen=>4,Self::EyeBlue=>8,_=>0};
                let p=Vec2::new((x%ROWS) as f32-63.5,y as f32-63.5)/IRIS_RADIUS;
                let r=p.length();
                let a=p.y.atan2(p.x);
                let base=super::profile::IRIS_PALETTE[tile].1;
                let rgb=Vec3::new(((base>>16)&255) as f32,((base>>8)&255) as f32,(base&255) as f32);
                let smooth=|x:f32| {let t=x.clamp(0.,1.); t*t*(3.-2.*t)};
                // Forked radial fibres and a scalloped collarette. The limbal
                // ring and lid shadow stay dark even with very pale irises.
                let ray=a+0.022*(12.*r+7.*a).sin()+0.013*(18.*a-9.*r).sin();
                let filament=(ray*43.).cos()*0.15+(ray*71.+r*6.).cos()*0.11
                    +(ray*107.-r*3.).cos()*0.07+grain*0.13;
                let collar=(-((r-0.545+0.045*(18.*ray).cos())/0.082).powi(2)).exp();
                let fleck=smooth((filament+0.02)*4.)*smooth((0.82-r)*4.);
                let iris=rgb*(0.81+filament*0.68-0.36*p.y-0.12*r)
                    +Vec3::new(53.,39.,18.)*(0.62*collar+0.69*fleck);
                let rim=Vec3::new(24.,18.,25.)+rgb*0.13;
                let pupil=Vec3::new(12.,9.,17.);
                // Let radial fibres fade into a translucent limbus. A wider
                // cool halo diffuses the edge of the ring into the sclera.
                let border=r+0.009*(ray*17.).sin()+0.012*filament;
                let mut tint=pupil.lerp(rim.lerp(iris,smooth((0.984-border)*4.8)),smooth((r-0.34)*13.));
                let white=smooth((border-0.937)*7.8);
                let sclera=Vec3::new(178.,175.,179.).lerp(Vec3::new(244.,234.,229.),smooth((r-0.98)*5.6))
                    .lerp(Vec3::new(218.,169.,165.),0.36*smooth((r-1.17)*2.9));
                tint=tint.lerp(sclera,white);
                // Only pigment goes into the atlas. The eyes reflect lights in
                // world space so highlights never rotate with the pupil.
                let roughness=47.+48.*smooth((r-0.83)*2.85);
                return ([tint.x as u8,tint.y as u8,tint.z as u8,255],[255,roughness as u8,0,255]);
            }
        };
        let byte=|n:f32| (n.clamp(0.,1.)*255.).round() as u8;
        // Uneven endings separate the last centimetres into individual
        // fibres. Only the moving locks use alpha coverage, never the scalp.
        let alpha=if self==Self::Hair {
            let tile=(u*4.).floor();
            let s=(u*4.).fract()*2.-1.;
            // Use a few resolvable groups for opacity. Fine structure lives
            // in the pigment and normal map, so it will not sparkle when
            // the camera pulls back and strands are narrower than a pixel.
            let sweep=(v*4.8+tile).sin()*0.035*v;
            let side=s+sweep;
            let lane=side*(2.33+tile*0.24);
            let k=lane.round();
            let offset=(lane-k).abs()*2.;
            let stagger=0.028*(k*7.14+tile).sin()*k.abs().min(1.);
            let end=0.982-0.145*side*side-offset*0.127+stagger;
            let edge=(0.972-side.abs())*6.;
            byte(0.5+edge.min((end-v)*11.))
        }else{255};
        ([byte(light+warm),byte(light),byte(light-warm),alpha],[255,byte(rough),byte(metal),255])
    }
}

// Bake an independent micro-height field for every UV strip, then
// differentiate it into a linear tangent-space normal map. No parallax
// step is needed and neighbouring materials never bleed into the gradient.
fn normals(albedo:&[u8],packed:&[u8])->Vec<u8> {
    let mut out=Vec::with_capacity(WIDTH*HEIGHT*4);
    for strip in STRIPS {
        let mut heights=Vec::with_capacity(WIDTH*ROWS);
        for y in 0..ROWS {
            for x in 0..WIDTH {
                let index=4*((strip as usize*ROWS+y)*WIDTH+x)+1;
                let r=f32::from(albedo[index])/255.;
                let grain=f32::from(packed[index])/255.;
                heights.push(match strip {
                    Surface::Smooth|Surface::Soft|Surface::Dry|Surface::Rough|
                    Surface::SmoothFace|Surface::SoftFace|Surface::DryFace|Surface::RoughFace|
                    Surface::Skin|Surface::Complexion=>(r*0.12+grain*0.18)*strip.finish().0,
                    Surface::Chest|Surface::PelvisF|Surface::PelvisM=>(1.-r)*0.59+grain*0.24,
                    Surface::Linen|Surface::Wool=>r*0.76,
                    Surface::Pinafore=>r*0.21+grain*0.12,
                    Surface::Brocade=>r-grain*0.2,
                    Surface::Leather=>r*0.48,
                    Surface::Brass=>r*0.21,
                    Surface::Hair=>r*0.48,
                    Surface::Glass|Surface::Eye|Surface::EyeGreen|Surface::EyeBlue=>0.,
                });
            }
        }
        for y in 0..ROWS {
            for x in 0..WIDTH {
                let dx=heights[y*WIDTH+(x+1)%WIDTH]-heights[y*WIDTH+(x+WIDTH-1)%WIDTH];
                let dy=heights[(y+1).min(ROWS-1)*WIDTH+x]-heights[y.saturating_sub(1)*WIDTH+x];
                let n=Vec3::new(-dx,-dy,1.).normalize();
                out.extend(n.to_array().map(|v|((v+1.)*127.5).round() as u8));
                out.push(255);
            }
        }
    }
    out
}

pub fn material(images:&mut Assets<Image>) -> StandardMaterial {
    let mut albedo=Vec::with_capacity(WIDTH*HEIGHT*4);
    let mut packed=Vec::with_capacity(WIDTH*HEIGHT*4);
    for strip in STRIPS {
        for y in 0..ROWS {
            for x in 0..WIDTH {
                let (color,properties)=strip.sample(x,y);
                albedo.extend(color);
                packed.extend(properties);
            }
        }
    }
    let normal=normals(&albedo,&packed);
    let image=|bytes,format| Image::new(Extent3d {width:WIDTH as u32,height:HEIGHT as u32,
        depth_or_array_layers:1},TextureDimension::D2,bytes,format,default());
    StandardMaterial {
        base_color_texture:Some(images.add(image(albedo,TextureFormat::Rgba8UnormSrgb))),
        metallic_roughness_texture:Some(images.add(image(packed,TextureFormat::Rgba8Unorm))),
        normal_map_texture:Some(images.add(image(normal,TextureFormat::Rgba8Unorm))),
        metallic:1., perceptual_roughness:1., cull_mode:None, double_sided:true,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strand_tiles_have_denser_roots_and_broken_tips() {
        for tile in 0..4 {
            let coverage=|y| (0..128).map(|x| u32::from(Surface::Hair.sample(128*tile+x,y).0[3])).sum::<u32>();
            let root=coverage(12);
            let tip=coverage(120);
            assert!(root>128*200 && tip>0 && tip<root*3/4);
        }
    }

    #[test]
    fn iris_tiles_have_dark_centres_without_baked_lights_and_a_polished_surface() {
        for i in 0..super::super::profile::IRIS_PALETTE.len() {
            let sample=|x,y|Surface::iris(i).sample((i%4)*ROWS+x,y);
            let (pupil,polish)=sample(64,64);
            let (sclera,matte)=sample(119,64);
            let pupil_edge=sample(52,72).0;
            assert!(pupil[0]<65 && pupil_edge[0]<65 && sclera[0]>200);
            assert!(polish[1]<matte[1]);
        }
        for i in 0..5 {
            let face=Surface::Complexion.variant(i);
            let roughness=|x,y| face.sample(x,y).1[1];
            assert!(roughness(255,22).abs_diff(roughness(255,40)) < 40);
        }
    }

    #[test]
    fn iris_edge_has_a_gradual_transition_and_sampling_stays_in_the_tile() {
        for i in 0..super::super::profile::IRIS_PALETTE.len() {
            let surface=Surface::iris(i);
            let tile=(i%4)*ROWS;
            let edge=|x| surface.sample(tile+x,64).0[1];
            assert!(edge(105)<edge(108) && edge(108)<edge(111) && edge(111)<edge(115));
            for v in [-4.,0.,4.] {
                let [u,w]=surface.iris_uv(i,Vec2::splat(v));
                let x=u*WIDTH as f32-tile as f32;
                let y=w*HEIGHT as f32-(surface as usize*ROWS) as f32;
                assert!((1. ..127.).contains(&x) && (1. ..127.).contains(&y));
            }
        }
    }

    #[test]
    fn strips_are_guarded_and_metal_is_confined_to_hardware() {
        for strip in STRIPS {
            let row=strip as usize;
            for v in [0.,0.5,1.] {
                let y=strip.uv(1.,v)[1]*HEIGHT as f32;
                assert!(y>(row*ROWS) as f32 && y<((row+1)*ROWS) as f32);
            }
            let (_,properties)=strip.sample(17,33);
            assert_eq!(properties[2]>0,strip==Surface::Brass);
            assert!(properties[1]>0);
        }
        assert!(Surface::Linen.sample(20,40).1[1]>Surface::Leather.sample(20,40).1[1]);
        assert_ne!(Surface::Brocade.sample(13,12).0,Surface::Brocade.sample(26,39).0);
    }
}
