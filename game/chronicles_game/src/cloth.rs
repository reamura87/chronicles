//! Fabrics. Each is a tile of its own in one texture array: the slope of the
//! threads, how light they are and what of them is holes or pattern.
//!
//! A garment gives every point its place at rest, so the threads stay where
//! they were woven however the body moves, and nothing has to be unwrapped.
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::{
        mesh::MeshVertexBufferLayoutRef,
        render_resource::{
            AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderRef,
            SpecializedMeshPipelineError, TextureDimension, TextureFormat, TextureViewDescriptor,
            TextureViewDimension,
        },
    },
};
use std::f32::consts::{PI, TAU};

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("7f7a4c52-0c3e-4a94-9d0b-6b1f2f3c8d11");
pub type Cloth = ExtendedMaterial<StandardMaterial, Woven>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Fabric {
    Cotton,
    Satin,
    Knit,
    Leather,
    Lace,
    Wool,
    Brocade,
    Metal,
    /// Not worn by itself: the creases all others have.
    Crumple,
}

const ALL: [Fabric; 9] = [
    Fabric::Cotton,
    Fabric::Satin,
    Fabric::Knit,
    Fabric::Leather,
    Fabric::Lace,
    Fabric::Wool,
    Fabric::Brocade,
    Fabric::Metal,
    Fabric::Crumple,
];
const SIZE: usize = 256;

impl Fabric {
    /// Tiles to a metre, how rough it is, how much light its fuzz or its
    /// smooth threads catch at the rim, and how deep its relief is.
    fn feel(self) -> Vec4 {
        let (tile, rough, sheen, deep) = match self {
            Self::Cotton => (0.040, 0.86, 0.34, 0.55),
            Self::Satin => (0.036, 0.50, 0.62, 0.22),
            Self::Knit => (0.034, 0.90, 0.40, 0.70),
            Self::Leather => (0.070, 0.42, 0.06, 0.55),
            Self::Lace => (0.052, 0.80, 0.30, 0.85),
            Self::Wool => (0.044, 0.93, 0.48, 0.65),
            Self::Brocade => (0.150, 0.62, 0.36, 0.45),
            Self::Metal => (0.050, 0.28, 0., 0.25),
            Self::Crumple => (0.46, 0., 0., 0.),
        };
        Vec4::new(1. / tile, rough, sheen, deep)
    }

    /// What a triangle carries: the cloth it is cut from and another one that
    /// goes `band` metres up from its hem.
    pub fn code(self, hem: Self, band: f32) -> f32 {
        let steps = (band / 0.004).round().clamp(0., 127.);
        self as usize as f32 + 16. * hem as usize as f32 + 256. * steps
    }

    /// How high the thread lies, how light it is, and what is there of it.
    fn sample(self, u: f32, v: f32) -> [f32; 3] {
        let grain = noise(u, v, 128, 3) - 0.5;
        match self {
            Self::Cotton => {
                let slub = 0.10 * (noise(u, v * 0.125, 32, 5) - 0.5)
                    + 0.10 * (noise(u * 0.125, v, 32, 6) - 0.5);
                let [h, over] = weave(u * 32. + slub, v * 32. + slub, 1, 2);
                [h, 0.90 + 0.10 * h + 0.03 * over + 0.05 * grain, 1.]
            }
            Self::Satin => {
                let [h, _] = weave(u * 40., v * 20., 2, 5);
                let long = 0.5 + 0.5 * (TAU * 64. * u).cos();
                [0.55 * h + 0.30 * long, 0.95 + 0.05 * h, 1.]
            }
            Self::Knit => {
                // Columns of little Vs.
                let (x, y) = (u * 12., v * 16.);
                let side = (x.fract() - 0.5).abs() * 2.;
                let strand = (y + 0.62 * side).fract() - 0.5;
                let round = (1. - (strand * 2.1).powi(2)).max(0.).sqrt();
                let wale = (1. - (side * 2. - 1.).powi(2)).max(0.).sqrt();
                let h = round * wale;
                [h, 0.80 + 0.20 * h + 0.05 * grain, 1.]
            }
            Self::Leather => {
                let (near, next) = cells(u, v, 22, 11);
                let (fine, after) = cells(u, v, 46, 12);
                let edge = ramp((next - near) * 3.4);
                let small = ramp((after - fine) * 3.);
                let worn = noise(u, v, 5, 21);
                let h = 0.72 * edge + 0.28 * small;
                [
                    h,
                    0.82 + 0.13 * edge + 0.10 * (worn - 0.5) + 0.03 * grain,
                    1.,
                ]
            }
            Self::Lace => lace(u, v),
            Self::Wool => {
                let [h, over] = weave(u * 28., v * 28., 2, 4);
                let fuzz = noise(u, v, 64, 9) - 0.5;
                [
                    h + 0.35 * fuzz,
                    0.88 + 0.09 * h + 0.05 * over + 0.10 * fuzz,
                    1.,
                ]
            }
            Self::Brocade => {
                let [h, _] = weave(u * 110., v * 110., 1, 2);
                let on = damask(u, v);
                [0.30 * h + 0.70 * on, 0.90 + 0.05 * h, on]
            }
            Self::Metal => {
                // Long strokes, led back into the first where the tile ends.
                let stroke = |u: f32| noise(u * 0.0625, v, 128, 14) - 0.5;
                let brushed = stroke(u) + (stroke(u + 15.) - stroke(u)) * u;
                let hammered = noise(u, v, 10, 15);
                [hammered + 0.3 * brushed, 0.94 + 0.10 * brushed, 1.]
            }
            Self::Crumple => {
                // Long ridges that cross and end, as cloth creases.
                let bend = |f: f32, s: u32| noise(u, v, f as i32, s) - 0.5;
                let (a, b) = (u + 0.13 * bend(4., 31), v + 0.13 * bend(4., 32));
                let fold = |k: [f32; 2], s: u32| {
                    let w = (TAU * (k[0] * a + k[1] * b) + 5. * bend(3., s)).sin();
                    (1. - w.abs()).powi(3) * ramp(1.8 * noise(u, v, 5, s + 7) - 0.45)
                };
                let h = 0.45 * noise(u, v, 4, 41)
                    + 0.50 * fold([2., 3.], 51)
                    + 0.42 * fold([4., -1.], 61)
                    + 0.36 * fold([-3., 4.], 71)
                    + 0.14 * noise(u, v, 13, 42);
                [h, 1., 1.]
            }
        }
    }
}

fn ramp(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b9)
        ^ (y as u32).wrapping_mul(0x85eb_ca6b)
        ^ seed.wrapping_mul(0xc2b2_ae35);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.
}

/// Smooth noise with `n` cells to a tile, 0 to 1, without a seam.
fn noise(u: f32, v: f32, n: i32, seed: u32) -> f32 {
    let (x, y) = (u * n as f32, v * n as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (f, g) = (ramp(x - x.floor()), ramp(y - y.floor()));
    let at = |a: i32, b: i32| hash((i + a).rem_euclid(n), (j + b).rem_euclid(n), seed);
    let low = at(0, 0) + (at(1, 0) - at(0, 0)) * f;
    let high = at(0, 1) + (at(1, 1) - at(0, 1)) * f;
    low + (high - low) * g
}

/// The two nearest of `n` by `n` scattered points, for grain.
fn cells(u: f32, v: f32, n: i32, seed: u32) -> (f32, f32) {
    let (x, y) = (u * n as f32, v * n as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut near, mut next) = (f32::MAX, f32::MAX);
    for a in -1..=1 {
        for b in -1..=1 {
            let (c, d) = ((i + a).rem_euclid(n), (j + b).rem_euclid(n));
            let at = Vec2::new(
                (i + a) as f32 + 0.15 + 0.7 * hash(c, d, seed),
                (j + b) as f32 + 0.15 + 0.7 * hash(c, d, seed + 99),
            );
            let far = at.distance(Vec2::new(x, y));
            if far < near {
                (near, next) = (far, near);
            } else {
                next = next.min(far);
            }
        }
    }
    (near, next)
}

/// Threads over and under each other: over `over` of `of`, one further on
/// with each row. The height, and whether the warp is on top.
fn weave(x: f32, y: f32, over: i32, of: i32) -> [f32; 2] {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (f, g) = (x - x.floor() - 0.5, y - y.floor() - 0.5);
    let top = (i + j).rem_euclid(of) < over;
    let round = |d: f32| (1. - (2.05 * d).powi(2)).max(0.).sqrt();
    let dip = |d: f32| 0.72 + 0.28 * (PI * d).cos();
    let h = if top {
        round(f) * dip(g)
    } else {
        0.86 * round(g) * dip(f)
    };
    [h, f32::from(u8::from(top))]
}

/// A net of fine holes with flowers and leaves worked into it.
fn lace(u: f32, v: f32) -> [f32; 3] {
    let line = |d: f32, w: f32| ramp(1. - d.abs() / w);
    // The ground: a slanted net.
    let (a, b) = (12. * (u + v), 12. * (u - v));
    let net = line((a - a.round()) * 0.5, 0.13).max(line((b - b.round()) * 0.5, 0.13));
    let mut on = 0.92 * net;
    for (cx, cy, size) in [(0.25, 0.25, 0.205), (0.75, 0.75, 0.205)] {
        let near = |d: f32| d - d.round();
        let p = Vec2::new(near(u - cx), near(v - cy)) / size;
        let (r, t) = (p.length(), p.y.atan2(p.x));
        let petal = 0.70 + 0.27 * (3. * t).cos().abs();
        // Dense petals with an outline, a vein and an open eye.
        let inside = ramp((petal - r) * 9.);
        let vein = line((3. * t).sin() * r, 0.10) * ramp((r - 0.25) * 6.);
        let eye = ramp((0.20 - r) * 14.) * (1. - ramp((0.10 - r) * 14.));
        let edge = line(petal - r, 0.075);
        let fill = 0.70 * inside * (1. - ramp((0.24 - r) * 12.));
        on = (on * (1. - inside)).max(fill).max(edge).max(vein).max(eye);
    }
    for (cx, cy) in [(0.75, 0.25), (0.25, 0.75)] {
        let near = |d: f32| d - d.round();
        let p = Vec2::new(near(u - cx), near(v - cy)) / 0.11;
        let (x, y) = ((p.x + p.y) * 0.7, (p.x - p.y) * 0.7);
        let leaf = ramp((1. - (x * x + 5.5 * y * y)) * 4.);
        on = on.max(leaf * (0.75 + 0.25 * line(y, 0.12)));
    }
    [on, 0.88 + 0.12 * on, on]
}

/// Leaves and buds in rows, each second one moved by half.
fn damask(u: f32, v: f32) -> f32 {
    let mut on = 0_f32;
    for (cx, cy) in [(0., 0.), (0.5, 0.5)] {
        let near = |d: f32| d - d.round();
        let (x, y) = (near(u - cx).abs() / 0.25, near(v - cy) / 0.25);
        let bud = 1. - ((x / 0.42).powi(2) + ((y - 0.15) / 0.80).powi(2));
        let tip = 1. - ((x / 0.16).powi(2) + ((y - 0.92) / 0.40).powi(2));
        let (a, b) = (x - 0.44, y + 0.35);
        let (p, q) = (0.8 * a + 0.6 * b, 0.8 * b - 0.6 * a);
        let leaf = 1. - ((p / 0.52).powi(2) + (q / 0.17).powi(2));
        let stem = 1. - (x / 0.05).abs() - ramp((-0.9 - y) * 9.) - ramp((y + 0.4) * 9.);
        let eye = 1. - ((x / 0.14).powi(2) + ((y - 0.1) / 0.34).powi(2));
        let whole = bud.max(tip).max(leaf).max(stem);
        on = on.max(ramp(whole * 5.) * (1. - ramp(eye * 5.)));
    }
    on
}

/// One tile with its smaller copies: slope along both sides, tone, cover.
fn tile(f: Fabric) -> Vec<u8> {
    let at = |i: usize| (i as f32 + 0.5) / SIZE as f32;
    let raw: Vec<[f32; 3]> = (0..SIZE * SIZE)
        .map(|i| f.sample(at(i % SIZE), at(i / SIZE)))
        .collect();
    let high = |x: usize, y: usize| raw[(y % SIZE) * SIZE + x % SIZE][0];
    let steep = if f == Fabric::Crumple { 9. } else { 1.6 };
    let mut level: Vec<[f32; 4]> = (0..SIZE * SIZE)
        .map(|i| {
            let (x, y) = (i % SIZE, i / SIZE);
            let dx = high(x + 1, y) - high(x + SIZE - 1, y);
            let dy = high(x, y + 1) - high(x, y + SIZE - 1);
            let squash = |d: f32| 0.5 + 0.5 * (d * steep).clamp(-1., 1.);
            [squash(dx), squash(dy), raw[i][1], raw[i][2]]
        })
        .collect();
    let mut out = Vec::with_capacity(SIZE * SIZE * 16 / 3);
    let mut n = SIZE;
    loop {
        let byte = |v: &f32| (v.clamp(0., 1.) * 255.).round() as u8;
        out.extend(level.iter().flatten().map(byte));
        if n == 1 {
            return out;
        }
        let half = n / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (2 * (i % half), 2 * (i / half));
                std::array::from_fn(|k| {
                    0.25 * (level[y * n + x][k]
                        + level[y * n + x + 1][k]
                        + level[(y + 1) * n + x][k]
                        + level[(y + 1) * n + x + 1][k])
                })
            })
            .collect();
        n = half;
    }
}

fn fabrics() -> Image {
    // Each on its own core: together they take as long as the slowest.
    let data = std::thread::scope(|s| {
        let tiles = ALL.map(|f| s.spawn(move || tile(f)));
        tiles.map(|t| t.join().expect("a tile")).concat()
    });
    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: ALL.len() as u32,
        },
        TextureDimension::D2,
        vec![0; SIZE * SIZE * 4 * ALL.len()],
        TextureFormat::Rgba8Unorm,
        default(),
    );
    image.texture_descriptor.mip_level_count = SIZE.ilog2() + 1;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        anisotropy_clamp: 8,
        ..bevy::image::ImageSamplerDescriptor {
            address_mode_u: bevy::image::ImageAddressMode::Repeat,
            address_mode_v: bevy::image::ImageAddressMode::Repeat,
            ..bevy::image::ImageSamplerDescriptor::linear()
        }
    });
    image.data = Some(data);
    image
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Woven {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    fabric: Handle<Image>,
    #[uniform(102)]
    feel: [Vec4; 9],
    /// Up to three wounds under it: where each is at rest and how wide the
    /// stain is; then how far it has run down, how wet it is and a number of
    /// its own. Then two places that specks were thrown at, each with how
    /// far they go round it, and how many there are.
    #[uniform(103)]
    pub stain: [Vec4; 9],
}

impl MaterialExtension for Woven {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        pipeline: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.mesh_key.msaa_samples() == 4
            && let Some(fragment) = &mut pipeline.fragment
        {
            fragment.shader_defs.push("SAMPLED".into());
        }
        Ok(())
    }
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        SHADER.id(),
        Shader::from_wgsl(SOURCE, "chronicles_cloth.wgsl"),
    );
}

/// The one material of everything that is worn.
pub fn material(images: &mut Assets<Image>) -> Cloth {
    Cloth {
        base: StandardMaterial {
            perceptual_roughness: 0.9,
            reflectance: 0.32,
            cull_mode: None,
            double_sided: true,
            ..default()
        },
        extension: Woven {
            fabric: images.add(fabrics()),
            feel: ALL.map(Fabric::feel),
            stain: default(),
        },
    }
}

const SOURCE: &str = r#"
#import bevy_pbr::{
    forward_io::VertexOutput,
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::{view,lights},
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}
@group(2) @binding(100) var fabric:texture_2d_array<f32>;
@group(2) @binding(101) var threads:sampler;
@group(2) @binding(102) var<uniform> feel:array<vec4<f32>,9>;
@group(2) @binding(103) var<uniform> stain:array<vec4<f32>,9>;

struct Drawn {
    @location(0) color:vec4<f32>,
#ifdef SAMPLED
    @builtin(sample_mask) mask:u32,
#endif
}

fn dust(p:vec3<f32>)->f32 {
    var q=fract(p*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
// Smooth noise about zero.
fn cloudy(p:vec3<f32>)->f32 {
    let i=floor(p);
    let f=fract(p);
    let u=f*f*(3.-2.*f);
    let e=vec2<f32>(0.,1.);
    let a=mix(mix(dust(i),dust(i+e.yxx),u.x),mix(dust(i+e.xyx),dust(i+e.yyx),u.x),u.y);
    let b=mix(mix(dust(i+e.xxy),dust(i+e.yxy),u.x),mix(dust(i+e.xyy),dust(i+e.yyy),u.x),u.y);
    return mix(a,b,u.z)-0.5;
}
// How much blood is in the cloth at a place at rest: it creeps along the
// threads to all sides, and runs down in fingers.
fn soaked(rest:vec3<f32>)->f32 {
    var much=0.;
    for (var i=0u;i<3u;i++) {
        let a=stain[2u*i];
        if a.w<=0. {continue;}
        let b=stain[2u*i+1u];
        let q=rest-a.xyz;
        if abs(q.x)>2.*a.w || abs(q.z)>2.*a.w+0.1 || q.y>2.*a.w || q.y< -1.4*b.x {continue;}
        let own=rest+b.z;
        let rag=cloudy(own*52.)+0.45*cloudy(own*150.);
        var v=0.;
        if q.y>=0. {
            v=1.-smoothstep(0.84,1.02,length(q)/a.w+0.46*rag);
        } else {
            let fall=-q.y/b.x;
            let thread=cloudy(vec3<f32>(own.x*88.,own.y*7.,own.z*88.));
            let wide=a.w*mix(1.,0.42,smoothstep(0.,0.75,fall));
            v=1.-smoothstep(0.84,1.02,length(q.xz)/wide+mix(0.46*rag,0.9*thread,min(1.,2.*fall)));
            v*=1.-smoothstep(0.90,1.,fall+1.1*thread*min(1.,2.*fall)+0.1*rag);
        }
        much=max(much,v*b.y);
    }
    return much;
}

// Specks of it that flew here: one to a cell at the most, small ones
// everywhere and a few that are big enough to run.
fn specks(rest:vec3<f32>,cell:f32,big:f32,much:f32)->f32 {
    let i=floor(rest/cell);
    let h=dust(i+stain[8].z);
    if h>much {return 0.;}
    let a=dust(i+17.3);
    let r=cell*big*(0.25+0.75*a*a);
    let at=(i+0.5+0.24*vec3<f32>(dust(i+3.1)-0.5,1.2*dust(i+5.7),dust(i+9.2)-0.5))*cell;
    var q=rest-at;
    q.y*=select(1.,mix(1.,0.30,a),q.y<0.);
    return 1.-smoothstep(0.72*r,r,length(q)+0.25*r*cloudy(rest*900.));
}
fn flecked(rest:vec3<f32>)->f32 {
    var much=0.;
    for (var i=0u;i<2u;i++) {
        let a=stain[6u+i];
        let far=distance(rest,a.xyz)/max(a.w,0.01);
        much=max(much,stain[8][i]*(1.-smoothstep(0.35,1.,far)));
    }
    if much<=0. {return 0.;}
    return max(specks(rest,0.0085,0.17,0.55*much),max(specks(rest+0.37,0.019,0.20,0.42*much),
        specks(rest+0.71,0.047,0.17,0.30*much)));
}

struct Felt {
    // The slope of the cloth in the world, its tone and its cover.
    slope:vec3<f32>,
    tone:f32,
    cover:f32,
}

// One plane the threads are laid out in, `p` in metres.
fn plane(p:vec2<f32>,px:vec2<f32>,py:vec2<f32>,wx:vec3<f32>,wy:vec3<f32>,kind:u32,creased:f32)->Felt {
    let det=px.x*py.y-px.y*py.x;
    let ex=(wx*py.y-wy*px.y)/select(-1.,1.,det>=0.);
    let ey=(wy*px.x-wx*py.x)/select(-1.,1.,det>=0.);
    let along=ex/max(length(ex),1e-9);
    let up=ey/max(length(ey),1e-9);
    let k=feel[kind];
    let fine=textureSampleGrad(fabric,threads,p*k.x,kind,px*k.x,py*k.x);
    let c=feel[8].x;
    let wide=textureSampleGrad(fabric,threads,p*c,8u,px*c,py*c);
    // Threads finer than a pixel are not seen one by one.
    let seen=1.-smoothstep(0.012,0.050,max(length(px),length(py))*k.x);
    let s=(fine.xy*2.-1.)*k.w*seen+(wide.xy*2.-1.)*creased;
    return Felt(along*s.x+up*s.y,fine.z,fine.w);
}

@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->Drawn {
    var pbr=pbr_input_from_standard_material(in,front);
    var out:Drawn;
    let rest=vec3<f32>(in.uv,in.uv_b.x);
    let rx=dpdx(rest);
    let ry=dpdy(rest);
    let wx=dpdx(in.world_position.xyz);
    let wy=dpdy(in.world_position.xyz);
    let hem=in.color.a;
    let hx=dpdx(hem);
    let hy=dpdy(hem);
    let code=u32(floor(in.uv_b.y));
    let beside=clamp((in.uv_b.y-f32(code)-0.2)/0.6,0.,1.);
    let band=f32(code/256u)*0.004;
    let trimmed=hem<band;
    let kind=min(select(code%16u,(code/16u)%16u,trimmed),7u);
    let k=feel[kind];

    // Threads run level and down, laid on from the front and from the side.
    let creased=select(select(0.085,0.045,kind==1u),0.03,kind==3u || kind==7u || kind==2u);
    var felt=Felt(vec3<f32>(0.),0.,0.);
    // Down the front the threads run forward with a slope and down the back
    // backward, so that no slope is seen end on.
    let turned=dot(cross(wx,wy),in.world_normal)*cross(rx,ry).z;
    let lean=select(0.6,-0.6,turned>0.);
    let side=smoothstep(0.35,0.65,beside);
    if side<0.98 {
        let f=plane(vec2<f32>(rest.x,rest.y+lean*rest.z),vec2<f32>(rx.x,rx.y+lean*rx.z),
            vec2<f32>(ry.x,ry.y+lean*ry.z),wx,wy,kind,creased);
        felt.slope+=f.slope*(1.-side);
        felt.tone+=f.tone*(1.-side);
        felt.cover+=f.cover*(1.-side);
    }
    if side>0.02 {
        let f=plane(rest.zy,rx.zy,ry.zy,wx,wy,kind,creased);
        felt.slope+=f.slope*side;
        felt.tone+=f.tone*side;
        felt.cover+=f.cover*side;
    }

#ifdef SAMPLED
    out.mask=15u;
#endif
    if kind==4u {
        let cover=max(felt.cover,1.-smoothstep(0.,0.0016,hem));
#ifdef SAMPLED
        out.mask=0u;
        if cover>0.20 {out.mask|=1u;}
        if cover>0.60 {out.mask|=2u;}
        if cover>0.40 {out.mask|=4u;}
        if cover>0.80 {out.mask|=8u;}
        if out.mask==0u {discard;}
#else
        if cover<0.45 {discard;}
#endif
    }

    let outward=normalize(in.world_normal)*select(-1.,1.,front);
    var n=outward-felt.slope;
    var base=in.color.rgb*felt.tone;
    var rough=k.y;
    if trimmed && kind==4u {base=mix(base,vec3<f32>(0.80,0.76,0.72)*felt.tone,0.65);}
    if kind==6u {
        // The pattern is woven of smoother and lighter thread.
        base*=mix(0.88,1.30,felt.cover);
        rough-=0.20*felt.cover;
    }
    // The hem is turned over and sewn down.
    let grain=length(vec2<f32>(hx,hy));
    if hem<0.03 && kind!=7u && kind!=4u {
        let near=1.-smoothstep(0.0006,0.0025,grain);
        let inward=wx*hx+wy*hy;
        let way=inward/max(length(inward),1e-9);
        let seam=(hem-0.0085)/0.0011;
        let dent=exp(-seam*seam)*near;
        n+=way*(-0.55*exp(-hem/0.0016)+0.55*dent*seam)*near;
        base*=1.-0.26*dent;
    }
    if !front {base*=0.50;}
    if (stain[0].w>0. || stain[8].x>0.) && kind!=7u {
        let v=max(soaked(rest),flecked(rest));
        if v>0. {
            // Wet cloth is dark, and smooth where the blood stands on it.
            let deep=smoothstep(0.45,1.,v);
            base=mix(base,base*vec3<f32>(0.20,0.014,0.014)+vec3<f32>(0.066,0.0021,0.0024),v*0.96);
            rough=mix(rough,0.36,0.75*deep);
            n=mix(n,outward-0.45*felt.slope,0.6*deep);
        }
    }
    pbr.N=normalize(n);
    pbr.material.base_color=vec4<f32>(base,1.);
    pbr.material.perceptual_roughness=clamp(rough+0.06*(1.-felt.tone),0.08,1.);
    if kind==7u {pbr.material.metallic=0.92;}
    if kind==1u {pbr.material.reflectance=vec3<f32>(0.48);}
    if kind==3u {pbr.material.reflectance=vec3<f32>(0.50);}

    var lit=apply_pbr_lighting(pbr);
    // Threads stand up from the cloth and pass light on: its edges glow and
    // its shades are soft.
    let facing=clamp(dot(pbr.N,pbr.V),0.,1.);
    let fuzz=k.z*pow(1.-facing,2.6);
    var glow=lights.ambient_color.rgb*view.exposure*0.30*fuzz;
    for (var i=0u;i<lights.n_directional_lights;i++) {
        let l=lights.directional_lights[i].direction_to_light;
        let raw=dot(outward,l);
        let wrap=clamp((raw+0.42)/1.42,0.,1.);
        let more=max(wrap*wrap-max(raw,0.),0.)*select(0.55,0.,kind==3u || kind==7u);
        glow+=lights.directional_lights[i].color.rgb*view.exposure*0.3183*(fuzz*wrap+0.30*more);
    }
    let tint=mix(base,vec3<f32>(dot(base,vec3<f32>(0.3,0.5,0.2))),0.2);
    lit=vec4<f32>(lit.rgb+glow*tint*1.3,1.);
    out.color=main_pass_post_lighting_processing(pbr,lit);
    out.color.a=1.;
    return out;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fabric_repeats_without_a_seam_and_has_all_its_sizes() {
        let whole: usize = (0..=SIZE.ilog2()).map(|k| (SIZE >> k).pow(2) * 4).sum();
        for f in ALL {
            assert_eq!(tile(f).len(), whole, "{f:?}");
            // Threads end at the edge of the tile as they do inside it: the
            // step from the last column to the first is like any other.
            let at = |i: usize, j: usize| {
                let on = |i: usize| ((i % SIZE) as f32 + 0.5) / SIZE as f32;
                [f.sample(on(i), on(j)), f.sample(on(j), on(i))]
            };
            let step = |i: usize| {
                let mut most = [0_f32; 2];
                for j in (0..SIZE).step_by(7) {
                    let (a, b) = (at(i, j), at(i + 1, j));
                    for (way, most) in most.iter_mut().enumerate() {
                        *most += (0..3).map(|k| (a[way][k] - b[way][k]).abs()).sum::<f32>();
                    }
                }
                most
            };
            let edge = step(SIZE - 1);
            for way in 0..2 {
                let inside = (0..SIZE - 1).map(|i| step(i)[way]).fold(0., f32::max);
                assert!(
                    edge[way] <= inside * 1.05,
                    "{f:?}: {edge:?} against {inside}"
                );
            }
        }
    }

    #[test]
    fn what_a_triangle_carries_can_be_read_again() {
        for main in ALL {
            for hem in ALL {
                let code = main.code(hem, 0.104) as u32;
                assert_eq!(code % 16, main as usize as u32);
                assert_eq!((code / 16) % 16, hem as usize as u32);
                assert_eq!(code / 256, 26);
            }
        }
    }

    #[test]
    fn lace_has_holes_and_cloth_has_none() {
        let share = |f: Fabric| {
            let open = (0..4096)
                .filter(|i| f.sample((i % 64) as f32 / 64., (i / 64) as f32 / 64.)[2] < 0.4)
                .count();
            open as f32 / 4096.
        };
        assert!((0.15..0.70).contains(&share(Fabric::Lace)));
        for f in [Fabric::Cotton, Fabric::Satin, Fabric::Knit, Fabric::Wool] {
            assert_eq!(share(f), 0.);
        }
    }
}
