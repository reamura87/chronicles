//! Three shared texture atlases. Each strip is a periodic material sample.
//! RGB is authored in sRGB. The G/B roughness/metallic data is linear.
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Surface {
    #[default]
    Skin, Hair, Linen, Brocade, Leather, Brass, Wool, Glass,
}
const STRIPS: [Surface;8]=[Surface::Skin,Surface::Hair,Surface::Linen,Surface::Brocade,
    Surface::Leather,Surface::Brass,Surface::Wool,Surface::Glass];
const WIDTH: usize=512;
const ROWS: usize=128;
const HEIGHT: usize=ROWS*STRIPS.len();

impl Surface {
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
        let (light,rough,metal,warm)=match self {
            Self::Skin => {
                let freckles=if grain>0.485 {0.09} else {0.};
                let mottling=wave(8.,u+v*0.2)*wave(5.,v);
                (0.963+grain*0.046+0.016*mottling-freckles-0.021*wave(1.,v),
                    0.61+grain*0.094+0.035*mottling,0.,0.034)
            }
            Self::Hair => {
                let lock=u+0.006*wave(0.65,v);
                let strand=wave(89.,lock)*0.043+wave(53.,lock)*0.058;
                (0.79+0.10*wave(14.,lock)+strand-0.09*wave(1.,v),0.63+strand*0.62,0.,0.015)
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
        };
        let byte=|n:f32| (n.clamp(0.,1.)*255.).round() as u8;
        ([byte(light+warm),byte(light),byte(light-warm),255],[255,byte(rough),byte(metal),255])
    }
}

// Bake an independent micro-height field for every UV strip, then
// differentiate it into a linear tangent-space normal map. No parallax
// step is needed and neighbouring materials never bleed into the gradient.
fn normals()->Vec<u8> {
    let mut out=Vec::with_capacity(WIDTH*HEIGHT*4);
    for strip in STRIPS {
        let mut heights=Vec::with_capacity(WIDTH*ROWS);
        for y in 0..ROWS {
            for x in 0..WIDTH {
                let (rgb,mr)=strip.sample(x,y);
                let r=f32::from(rgb[1])/255.;
                let grain=f32::from(mr[1])/255.;
                heights.push(match strip {
                    Surface::Skin=>r*0.16+grain*0.24,
                    Surface::Linen|Surface::Wool=>r*0.76,
                    Surface::Brocade=>r-grain*0.2,
                    Surface::Leather=>r*0.48,
                    Surface::Brass=>r*0.21,
                    Surface::Hair=>r*0.23,
                    Surface::Glass=>0.,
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
    let image=|bytes,format| Image::new(Extent3d {width:WIDTH as u32,height:HEIGHT as u32,
        depth_or_array_layers:1},TextureDimension::D2,bytes,format,default());
    StandardMaterial {
        base_color_texture:Some(images.add(image(albedo,TextureFormat::Rgba8UnormSrgb))),
        metallic_roughness_texture:Some(images.add(image(packed,TextureFormat::Rgba8Unorm))),
        normal_map_texture:Some(images.add(image(normals(),TextureFormat::Rgba8Unorm))),
        metallic:1., perceptual_roughness:1., cull_mode:None, double_sided:true,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
