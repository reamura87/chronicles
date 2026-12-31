//! Leaf-by-leaf rasterization in RAM. No files, baked pixels or decoders.
//! Each row is a botanical habit, each column a different seeded spray.
use super::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;
mod mips;
pub(crate) const LEAF_CUTOFF:f32=0.38;
const TILE:usize=160;
const WIDTH:usize=4*TILE;
const HEIGHT:usize=10*TILE;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(usize)]
pub enum Species {Oak,Pine,Banyan,Birch,Fern,Willow,Sakura,Acacia,Palm,Cypress,Olive,Spruce,Cactus,Snag,Heather,Maple}
use Species::*;

impl Species {
    // One overstory species per biome. Age, branch layout, size, and leaf
    // colour still vary per root. Bank terrain changes undergrowth, not trees.
    pub fn habitat(zone: biome::Zone) -> Self {
        use biome::Zone::*;
        match zone {
            Polar => Snag,
            Tundra | Grassland => Heather,
            Alpine => Pine,
            Taiga => Spruce,
            WestEurope => Oak,
            Cherry => Sakura,
            Temperate => Maple,
            Plains => Birch,
            Mediterranean => Olive,
            Rainforest => Banyan,
            Tropical => Palm,
            Savanna => Acacia,
            Desert | Badlands => Cactus,
            Wetland => Willow,
        }
    }

    // Reuse the six rasterized leaf shapes across different growth habits.
    pub fn spray(self)->usize {
        (match self {
            Spruce|Cypress=>Pine, Palm=>Fern, Sakura|Olive|Heather=>Birch,
            Acacia|Maple=>Oak, Cactus|Snag=>Banyan, other=>other,
        }) as usize
    }
}

pub fn uv(tile:usize,u:f32,v:f32)->[f32;2] {
    let scale=TILE as f32;
    [((tile%4) as f32*scale+1.+u*(scale-2.))/WIDTH as f32,
    ((tile/4) as f32*scale+1.+(1.-v)*(scale-2.))/HEIGHT as f32]
}

struct Brush<'a> {
    pixels:&'a mut [u8],
    tile:usize,
    seed:u64,
}

impl Brush<'_> {
    fn random(&mut self)->f32 {
        self.seed=self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.seed>>40) as f32/16777216.
    }

    // Stamp a pointed, curved blade with a raised midrib and sun-facing edge.
    fn blade(&mut self,p:Vec2,axis:Vec2,width:f32,shade:f32) {
        let len=axis.length().max(0.001);
        let d=axis/len;
        let end=p+axis;
        let lo=(p.min(end)-Vec2::splat(width+1.)).floor().as_ivec2().max(IVec2::splat(2));
        let hi=(p.max(end)+Vec2::splat(width+1.)).ceil().as_ivec2().min(IVec2::splat(TILE as i32-3));
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let q=Vec2::new(x as f32,y as f32)-p;
                let t=q.dot(d)/len;
                if !(0.0..1.0).contains(&t) {continue;}
                let envelope=4.*t*(1.-t);
                let mut across=d.perp_dot(q)/width;
                let mut profile=envelope.powf(0.76);
                if width>2.5 {
                    across-=envelope*(0.26*d.x+0.13*d.y);
                    let ripple=match self.tile/4 {
                        0=>0.16*(t*TAU*4.+across).sin(),
                        3=>0.085*(t*TAU*9.+across).sin(),
                        _=>0.025*(t*TAU*6.+across).sin(),
                    };
                    profile*=1.15-0.34*t+ripple;
                }
                let edge=profile-across.abs();
                if edge<=0. {continue;}
                let rib=1.-terrain::smooth(across.abs()*6.5);
                let lateral=(t*6.-across.abs()*1.5+0.13*across).fract().abs();
                let veins=(1.-terrain::smooth(lateral.min(1.-lateral)*6.))*edge;
                let value=shade*(0.74+0.25*t+0.19*rib+0.095*veins+0.15*across+0.08*edge);
                let i=4*((self.tile/4*TILE+y as usize)*WIDTH+self.tile%4*TILE+x as usize);
                let alpha=(255.*(edge*width*1.8).min(1.)) as u8;
                if alpha<self.pixels[i+3] && alpha<180 {continue;}
                self.pixels[i..i+4].copy_from_slice(&[
                    (value*238.) as u8,(value*248.) as u8,(value*222.) as u8,alpha]);
            }
        }
    }

    fn spray(&mut self,kind:Species) {
        let root=Vec2::new(80.,155.);
        self.blade(root,Vec2::new(0.,-139.),2.4,0.58);
        if matches!(kind,Pine|Fern|Willow) {
            let rows=if kind==Willow {6} else {22};
            for j in 0..rows {
                let t=j as f32/rows as f32;
                for sign in [-1.,1.] {
                    let p=root+Vec2::new(0.,-8.-124.*t-3.*self.random());
                    let r=(0.78+0.34*self.random())*(1.-t*0.76);
                    let branch=Vec2::new(sign*65.*r,-11.-17.*self.random()-8.*t);
                    if kind==Willow {
                        let stem=Vec2::new(sign*(10.+10.*j as f32),-128.+22.*self.random());
                        self.blade(root,stem,1.4,0.6);
                        for k in 1..19 {
                            let at=root+stem*(k as f32/19.);
                            let leaf=Vec2::new((self.random()-0.5)*21.,-18.-10.*self.random());
                            self.blade(at,leaf,2.6,0.73+0.017*k as f32);
                        }
                    } else if kind==Fern {
                        self.blade(p,branch,4.3*r+0.6,0.69+t*0.38);
                    } else {
                        self.blade(p,branch,1.5,0.57);
                        for k in 0..12 {
                            let needle=Vec2::new(sign*9.,-15.+self.random()*24.);
                            self.blade(p+branch*(k as f32/13.),needle,1.55,0.67+t*0.34);
                        }
                    }
                }
            }
            return;
        }
        // Broken edges and overlapping, uneven sprays let light through.
        for layer in 0..2 {
            for j in 0..11 {
                let angle=j as f32*2.39996+self.random()*0.6;
                let r=if j<7 {0.54+0.37*self.random()} else {0.43*self.random()};
                let center=Vec2::new(80.+59.*r*angle.cos(),72.+50.*r*angle.sin());
                self.blade(root,center-root,1.5,0.48);
                for _ in 0..10 {
                    let a=self.random()*TAU;
                    let radius=24.*self.random().sqrt();
                    let point=center+Vec2::new(a.cos(),a.sin())*radius;
                    self.blade(center,point-center,0.79,0.55);
                    let tilt=a+0.92*(self.random()-0.5);
                    let len=12.+13.*self.random();
                    let width=match kind {Oak=>6.4,Banyan=>5.1,_=>4.5}*(0.68+0.53*self.random());
                    let light=0.61+0.14*layer as f32+0.27*self.random()+0.19*(1.-point.y/160.);
                    self.blade(point,Vec2::new(tilt.cos(),tilt.sin())*len,width,light);
                }
            }
        }
    }
}

// The final two rows contain individual leaves. Their UVs fit the two
// triangles meeting along the midrib. Each profile leaves room for a petiole.
pub fn leaf_tile(kind:Species)->usize {
    32+match kind {Oak=>0,Maple=>1,Birch=>2,Willow=>3,Olive=>4,Acacia=>5,Sakura=>6,_=>7}
}

fn blade_map(pixels:&mut [u8],kind:Species,seed:u64) {
    use terrain::smooth;
    let tile=leaf_tile(kind);
    let field=terrain::Region(seed);
    for j in 0..TILE {
        let v=1.-(j as f32-0.5)/(TILE-2) as f32;
        let t=((v-0.09)/0.86).clamp(0.,1.);
        let curve=0.042*(t*TAU).sin();
        for i in 0..TILE {
            let u=2.*(i as f32-0.5)/(TILE-2) as f32-1.;
            let x=u-curve;
            let dist=x.abs();
            let speck=field.hash(i as i32,j as i32,5000+tile as u64);
            let teeth=(TAU*(19.*t+0.11*x)).sin();
            let shape=4.*t*(1.-t);
            let edge=match kind {
                Oak=>shape.powf(0.68)*(0.49+0.092*(5.*TAU*t+1.6*x).cos())*(0.89+0.22*t),
                Birch=>shape*(0.57-0.38*(t-0.35)+0.027*teeth),
                Willow=>shape*(0.286+0.017*teeth),
                Olive=>shape.powf(0.74)*0.36,
                Acacia=>shape.sqrt()*0.42,
                Maple|Sakura=>{
                    let q=Vec2::new(x,(v-0.5)*2.);
                    let a=q.x.atan2(q.y);
                    let lobes=(5.*a).cos();
                    let r=if kind==Maple {0.487+0.156*lobes+0.036*teeth}
                        else {0.495+0.129*lobes-0.068*smooth((lobes-0.88)*9.)};
                    dist+r-q.length()
                }
                _=>shape.powf(0.86)*(0.51+0.013*teeth),
            };
            let stem=if v<0.46 {0.021-dist} else {-1.};
            let alpha=smooth(((edge-dist).max(stem)+0.008)*68.);
            if alpha==0. {continue;}
            let rib=1.-smooth(dist/(0.04-0.025*t));
            let ribs=(t*8.4-dist*2.45-dist*dist*1.3+0.19*x).fract().abs();
            let veins=(1.-smooth(ribs.min(1.-ribs)*10.))*(1.-dist);
            let rim=1.-smooth((edge-dist)*22.);
            let value=0.78+0.1*t+0.09*x+0.075*speck+0.085*rim;
            let rgb=if kind==Sakura {
                let radius=Vec2::new(x,(v-0.5)*2.).length();
                let heart=Vec3::new(0.97,0.49,0.38).lerp(Vec3::new(1.,0.91,0.53),speck);
                heart.lerp(Vec3::new(1.,0.97,1.)*(value+0.11),smooth((radius-0.07)*4.8))
            } else {
                Vec3::new(0.97,1.,0.94)*value+Vec3::new(0.24,0.2,0.1)*(rib+0.64*veins)
            };
            let idx=((tile/4*TILE+j)*WIDTH+tile%4*TILE+i)*4;
            pixels[idx..idx+3].copy_from_slice(&rgb.to_array().map(|c|(255.*c) as u8));
            pixels[idx+3]=(255.*alpha) as u8;
        }
    }
}

/// The spray brush and single-leaf rasterizer both paint pale raised veins.
/// Derive microsurface relief only inside the cutout to avoid bright halos.
pub fn material_maps(seed:u64)->[Image;3] {
    let albedo=texture(seed);
    let pixels=albedo.data.as_deref().unwrap();
    let mut normals=vec![0;pixels.len()];
    let mut orm=vec![0;pixels.len()];
    for (k,px) in pixels.chunks_exact(4).enumerate() {
        let i=k*4;
        let g=px[1] as f32/255.;
        let mut n=Vec3::Z;
        let mut cavity=0.;
        if px[3]>0 && k%TILE>0 && k%TILE<TILE-1 && k/WIDTH%TILE>0 && k/WIDTH%TILE<TILE-1 {
            let h=|j:usize| if pixels[j+3]>96 {pixels[j+1] as f32/255.} else {g};
            let (l,r,t,b)=(h(i-4),h(i+4),h(i-WIDTH*4),h(i+WIDTH*4));
            n=Vec3::new(l-r,t-b,0.62).normalize();
            // Only neighbouring opaque tissue can shade a vein or fold.
            cavity=((l+r+t+b)*0.25-g).clamp(0.,0.28);
        }
        normals[i..i+3].copy_from_slice(&n.to_array().map(|v|((v+1.)*127.5+0.5) as u8));
        normals[i+3]=255;
        // Matte recesses, waxier highlights and zero metalness.
        orm[i..i+4].copy_from_slice(&[(177.+78.*g-168.*cavity) as u8,(218.-75.*g+64.*cavity) as u8,0,255]);
    }
    let map=|data|Image::new(Extent3d{width:WIDTH as u32,height:HEIGHT as u32,depth_or_array_layers:1},
        TextureDimension::D2,data,TextureFormat::Rgba8Unorm,default());
    mips::filter([albedo,map(normals),map(orm)])
}

// Alpha is linear in the sRGB atlas. Copy every level verbatim and keep
// the sampler (including the LOD clamp) to match the colour pass exactly.
pub(super) fn depth_mask(albedo:&Image)->Image {
    let mut mask=Image {
        texture_descriptor:albedo.texture_descriptor.clone(),
        sampler:albedo.sampler.clone(),
        data:Some(albedo.data.as_deref().unwrap().chunks_exact(4).map(|p|p[3]).collect()),
        ..default()
    };
    mask.texture_descriptor.format=TextureFormat::R8Unorm;
    mask
}

pub fn texture(seed:u64)->Image {
    let mut pixels=vec![0;WIDTH*HEIGHT*4];
    for kind in [Oak,Pine,Banyan,Birch,Fern,Willow] {
        for variant in 0..4 {
            let tile=4*kind as usize+variant;
            Brush{pixels:&mut pixels,tile,seed:seed^(tile as u64+71)}.spray(kind);
        }
    }
    crown_texture(&mut pixels[WIDTH*TILE*6*4..WIDTH*TILE*8*4],seed);
    for kind in [Oak,Maple,Birch,Willow,Olive,Acacia,Sakura,Banyan] {
        blade_map(&mut pixels,kind,seed);
    }
    // Neutral sample for the vertex-coloured twigs.
    pixels[0..4].copy_from_slice(&[255;4]);
    Image::new(Extent3d{width:WIDTH as u32,height:HEIGHT as u32,depth_or_array_layers:1},
        TextureDimension::D2,pixels,TextureFormat::Rgba8UnormSrgb,default())
}

// A continuous opaque skin for cypress and heather. Leaves cross the longitude
// seam by wrapping writes in X. The conifer and frond rows above stay intact.
fn crown_texture(pixels:&mut [u8],seed:u64) {
    let region=terrain::Region(seed);
    for px in pixels.chunks_exact_mut(4) {px.copy_from_slice(&[112,125,103,255]);}
    for i in 0..11500 {
        let rand=|k|region.hash(i,0,k);
        let x=rand(901)*WIDTH as f32;
        let y=rand(902)*(2*TILE) as f32;
        let a=rand(903)*TAU;
        let axis=Vec2::new(a.cos(),a.sin());
        let radius=2.8+rand(904)*4.;
        let light=0.57+0.4*rand(905);
        for j in -7..=7 {
            let row=y as i32+j;
            if !(0..(2*TILE) as i32).contains(&row){continue;}
            for k in -7..=7 {
                let q=Vec2::new(k as f32,j as f32)/radius;
                let u=q.dot(axis);
                let v=q.perp_dot(axis);
                if u*u+v.abs()*1.94>1. {continue;}
                let l=light*(1.+0.13*u+0.24*v+if v.abs()<0.06 {0.11}else{0.});
                let col=(x as i32+k).rem_euclid(WIDTH as i32) as usize;
                let idx=(row as usize*WIDTH+col)*4;
                pixels[idx..idx+3].copy_from_slice(&[(246.*l) as u8,(252.*l) as u8,(234.*l) as u8]);
            }
        }
    }
}

// Equal-area discs meet at the equator. No longitude pinch at the poles.
pub fn crown_uv(d:Vec3,phase:f32)->[f32;2] {
    let r=(TILE-2) as f32/(1.+d.y.abs()).sqrt();
    [(WIDTH as f32*0.5+(phase-0.5)*TILE as f32+d.x*r)/WIDTH as f32,
        (7.*TILE as f32+d.z*r)/HEIGHT as f32]
}

pub fn twig_uv()->[f32;2] { [0.5/WIDTH as f32,0.5/HEIGHT as f32] }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaf_relief_and_roughness_use_linear_maps() {
        let [color,normal,orm]=material_maps(746);
        assert_eq!(color.texture_descriptor.format,TextureFormat::Rgba8UnormSrgb);
        // The maps must stay in step and distant sprays must keep their
        // projected coverage even though each individual blade is subpixel.
        let mut offset=0;
        let mut coverage=0.;
        let pixels=color.data.as_deref().unwrap();
        let mask=depth_mask(&color);
        assert_eq!(mask.texture_descriptor.mip_level_count,5);
        assert_eq!(mask.texture_descriptor.format,TextureFormat::R8Unorm);
        assert!(mask.data.unwrap().into_iter().eq(pixels.chunks_exact(4).map(|p|p[3])));
        for level in 0..5 {
            let bytes=(WIDTH>>level)*(HEIGHT>>level)*4;
            let sprays=&pixels[offset..offset+bytes*6/10];
            let visible=sprays.chunks_exact(4)
                .filter(|px|px[3] as f32>=LEAF_CUTOFF*255.).count();
            let fraction=visible as f32/(sprays.len()/4) as f32;
            if level==0 {coverage=fraction;}
            assert!((fraction-coverage).abs()<0.05,"level {level}: {fraction} vs {coverage}");
            offset+=bytes;
        }
        for map in [&color,&normal,&orm] {
            assert_eq!(map.texture_descriptor.mip_level_count,5);
            assert_eq!(map.data.as_ref().unwrap().len(),offset);
        }
        for map in [&normal,&orm] {
            assert_eq!(map.texture_descriptor.format,TextureFormat::Rgba8Unorm);
            assert_eq!(map.size(),color.size());
        }
        let normals=normal.data.unwrap();
        assert!(normals.chunks_exact(4).any(|p|p[0]>155 && p[2]>190));
        let packed=orm.data.unwrap();
        assert!(packed.chunks_exact(4).all(|p|p[2]==0));
        assert!(packed.chunks_exact(4).any(|p|p[1]<160));
    }

    #[test]
    fn repeatable_seed_and_distinct_species() {
        let img=texture(91).data.unwrap();
        assert!(img==texture(91).data.unwrap());
        assert!(img!=texture(92).data.unwrap());
        let mut signatures=std::collections::BTreeSet::new();
        for row in img.chunks_exact(WIDTH*TILE*4).take(6) {
            let covered=row.chunks_exact(4).filter(|p|p[3]>128).count();
            assert!(covered>1000 && covered<WIDTH*TILE);
            signatures.insert(covered);
        }
        assert_eq!(signatures.len(),6);
    }

    #[test]
    fn single_leaves_have_distinct_outlines_and_shaded_interiors() {
        let img=texture(123).data.unwrap();
        let mut outlines=std::collections::BTreeSet::new();
        for kind in [Oak,Maple,Birch,Willow,Olive,Acacia,Sakura,Banyan] {
            let tile=leaf_tile(kind);
            let pixel=|x:usize,y:usize| {
                let idx=((tile/4*TILE+y)*WIDTH+tile%4*TILE+x)*4;
                &img[idx..idx+4]
            };
            let mut mask=Vec::new();
            let mut tones=std::collections::BTreeSet::new();
            for y in 0..TILE {
                for x in 0..TILE {
                    let rgba=pixel(x,y);
                    mask.push(rgba[3]>96);
                    if rgba[3]>220 {tones.insert(rgba[1]);}
                }
            }
            assert_eq!(pixel(0,0)[3],0);
            assert!(pixel(TILE/2,TILE/2)[3]>220);
            assert!(tones.len()>24);
            assert!(outlines.insert(mask));
        }
    }

    #[test]
    fn habitat_is_consistent_from_ground_to_horizon() {
        use biome::Zone::*;
        let kind=Species::habitat;
        assert_eq!(kind(Wetland),Willow);
        assert_eq!(kind(Alpine),Pine);
        assert_eq!(kind(Taiga),Spruce);
        assert_eq!(kind(Temperate),Maple);
        assert_eq!(kind(Desert),Cactus);
        assert_eq!(kind(Polar),Snag);
        assert_eq!(kind(Cherry),Sakura);
        assert_eq!(kind(Tropical),Palm);
        assert_eq!(kind(Rainforest),Banyan);
        assert_eq!(kind(Savanna),Acacia);
    }
}
