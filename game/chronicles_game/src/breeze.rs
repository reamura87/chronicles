//! Wind is a travelling field in world metres. The CPU samples the same
//! air velocity for detached leaves as the GPU uses for rooted vegetation.
use bevy::pbr::{MaterialExtensionKey, MaterialExtensionPipeline, MeshPipelineKey};
use bevy::render::{
    mesh::MeshVertexBufferLayoutRef,
    render_resource::{RenderPipelineDescriptor, ShaderDefVal, SpecializedMeshPipelineError},
};
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef},
};
pub(crate) const WIND: Handle<Shader> =
    bevy::asset::weak_handle!("fec14513-d39a-4dbc-8ec4-3f0471477f63");
pub type Foliage = ExtendedMaterial<StandardMaterial, Breeze>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(LeafDepth)]
pub struct Breeze {
    // Select a separate rock pipeline so the foliage pays no triplanar cost.
    pub stone: bool,
    /// Identical alpha mip chain to the leaf atlas, without its RGB channels.
    #[texture(104)]
    #[sampler(105)]
    pub mask: Option<Handle<Image>>,
    #[uniform(100)]
    pub weather: Vec4,
    #[uniform(101)]
    pub storm: Vec4,
    /// A falling tree bends against its way: how far its top is off, in
    /// world metres, and how much of the wind it no longer feels.
    #[uniform(102)]
    pub sag: Vec4,
    /// The ground on which boughs come to lie: its normal and height.
    #[uniform(103)]
    pub ground: Vec4,
    /// Fractional increase in wind speed on the lee side of the range.
    #[uniform(106)]
    pub foehn: f32,
    /// Recent sole impressions. Only the shared ground material receives updates.
    #[uniform(107)]
    pub steps: [Vec4; crate::highlands::snow::PRINTS],
}
const SURFACE: Handle<Shader> = bevy::asset::weak_handle!("b00b8353-c4cd-4500-a868-93009bb24d82");
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct LeafDepth(bool, bool);
impl From<&Breeze> for LeafDepth {
    fn from(material: &Breeze) -> Self {
        Self(material.mask.is_some(), material.stone)
    }
}

const STONE: Handle<Shader> = bevy::asset::weak_handle!("02c9f76a-7490-47ea-84cb-a9679f94e322");
const DEPTH: Handle<Shader> = bevy::asset::weak_handle!("cb70cc88-f4f2-4977-a66b-a5f77650c383");

impl MaterialExtension for Breeze {
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.1
            && let Some(fragment) = descriptor.fragment.as_mut()
            && fragment.shader == SURFACE
        {
            fragment.shader = STONE;
        }
        // Only the leaf atlas has an identity UV transform and a fixed
        // alpha cutoff. Keep the standard path for other materials and MRTs.
        if key.bind_group_data.0
            && key.mesh_key.contains(MeshPipelineKey::MAY_DISCARD)
            && !key.mesh_key.intersects(
                MeshPipelineKey::NORMAL_PREPASS
                    | MeshPipelineKey::DEFERRED_PREPASS
                    | MeshPipelineKey::VISIBILITY_RANGE_DITHER,
            )
            && descriptor
                .vertex
                .shader_defs
                .iter()
                .any(|d| matches!(d,ShaderDefVal::Bool(k,true) if k=="PREPASS_PIPELINE"))
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader = DEPTH;
        }
        Ok(())
    }
    fn fragment_shader() -> ShaderRef {
        SURFACE.into()
    }
    fn vertex_shader() -> ShaderRef {
        WIND.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        WIND.into()
    }
}

pub fn velocity(p: Vec2, t: f32) -> Vec2 {
    advect(
        p,
        t,
        super::climate::wind_at(p) * super::biome::wind_gain(p),
    )
}

/// Use the same fronts and gusts against the prevailing circulation of
/// a streamed region, whose latitude is independent of the local origin.
pub fn advect(p: Vec2, t: f32, prevailing: Vec2) -> Vec2 {
    let along = prevailing.normalize_or_zero();
    let front = p.dot(along * 0.69 + along.perp() * 0.14) - 2.55 * t;
    let veer = 0.41 + 0.44 * (0.19 * t).sin() + 0.19 * (front * 0.32).sin();
    let gust = 0.92
        + 0.52 * (front * 0.4 + (0.23 * p.y - 0.58 * t).sin()).sin()
        + 0.25 * (front + 0.42 * (t * 1.7).sin()).sin();
    Vec2::from_angle(veer - 0.41).rotate(prevailing) * gust
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        STONE.id(),
        Shader::from_wgsl(
            include_str!("landscape/strata.wgsl"),
            "chronicles_strata.wgsl",
        ),
    );
    let depth = include_str!("foliage/depth.wgsl").replace(
        "LEAF_MASK_THRESHOLD",
        &super::foliage::LEAF_CUTOFF.to_string(),
    );
    shaders.insert(
        DEPTH.id(),
        Shader::from_wgsl(depth, "chronicles_leaf_depth.wgsl"),
    );
    shaders.insert(
        SURFACE.id(),
        Shader::from_wgsl(SURFACE_SHADER, "chronicles_damp_ground.wgsl"),
    );
    shaders.insert(
        WIND.id(),
        Shader::from_wgsl(SOURCE, "chronicles_breeze.wgsl"),
    );
}

const SURFACE_SHADER: &str = r#"
#import bevy_pbr::{
    pbr_bindings as terrain_map,
    forward_io::{VertexOutput,FragmentOutput},
    mesh_view_bindings::{globals,lights,view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard,apply_pbr_lighting,main_pass_post_lighting_processing},
}
@group(2) @binding(100) var<uniform> weather:vec4<f32>;
@group(2) @binding(107) var<uniform> steps:array<vec4<f32>,12>;
fn grain(p:vec2<f32>)->f32 {
    let u=fract(vec3<f32>(p.xyx)*vec3<f32>(0.1031,0.1157,0.0922));
    let v=u+dot(u,u.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
fn damp_noise(q:vec2<f32>)->f32 {
    let p=floor(q);
    let f=smoothstep(vec2<f32>(0.),vec2<f32>(1.),fract(q));
    return mix(mix(grain(p),grain(p+vec2<f32>(1.,0.)),f.x),
        mix(grain(p+vec2<f32>(0.,1.)),grain(p+1.),f.x),f.y);
}
// Both scales repeat after 512 metres so origin rebasing never shifts
// the pattern under the trees. Keep the two sides of a seam continuous.
fn hill_noise(q:vec2<f32>,cells:f32)->f32 {
    let v=q*(cells/512.);
    let f=smoothstep(vec2<f32>(0.),vec2<f32>(1.),fract(v));
    let a=floor(v)-cells*floor(v/cells);
    let b=(a+1.)-cells*floor((a+1.)/cells);
    return mix(mix(grain(a),grain(vec2<f32>(b.x,a.y)),f.x),
        mix(grain(vec2<f32>(a.x,b.y)),grain(b),f.x),f.y);
}
// Interpolated habitat controls the material, independent of metre cells.
// A common explicit mip keeps the periodic atlas gutter out of derivatives.
struct Soil {
    albedo:vec3<f32>,
    slope:vec3<f32>,
    orm:vec2<f32>,
}
fn soil_plane(tile:vec2<f32>,q:vec2<f32>,lod:f32)->Soil {
    let uv=(tile*512.+16.+480.*fract(q))/vec2<f32>(1024.,2048.);
    let albedo=textureSampleLevel(terrain_map::base_color_texture,terrain_map::base_color_sampler,uv,lod).rgb;
    let norm=textureSampleLevel(terrain_map::normal_map_texture,terrain_map::normal_map_sampler,uv,lod).xy;
    let orm=textureSampleLevel(terrain_map::metallic_roughness_texture,terrain_map::metallic_roughness_sampler,uv,lod).rg;
    return Soil(albedo,vec3<f32>(norm.x-0.5,0.,0.5-norm.y)*2.,orm);
}
fn soils(a:Soil,b:Soil,t:f32)->Soil {
    return Soil(mix(a.albedo,b.albedo,t),mix(a.slope,b.slope,t),mix(a.orm,b.orm,t));
}
fn bedrock(p:vec3<f32>,n:vec3<f32>,lod:f32)->Soil {
    let tile=vec2<f32>(0.,1.);
    let q=p*vec3<f32>(0.25,0.36,0.25);
    let wall=1.-smoothstep(0.36,0.79,abs(n.y));
    var rock=soil_plane(tile,q.xz,lod);
    if wall>0. {
        let x=soil_plane(tile,q.zy,lod);
        let z=soil_plane(tile,q.xy,lod);
        let slope=soils(Soil(x.albedo,x.slope.yzx,x.orm),Soil(z.albedo,z.slope.xzy,z.orm),smoothstep(-0.25,0.25,abs(n.z)-abs(n.x)));
        rock=soils(rock,slope,wall);
    }
    return rock;
}
@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var surface=in;
    let alpine=in.uv.x>1.5;
    if alpine { surface.uv=vec2<f32>(0.75,0.625); }
    var pbr=pbr_input_from_standard_material(surface,front);
    let base=alpha_discard(pbr.material,pbr.material.base_color);
    let p=in.world_position.xyz;
    let flat=smoothstep(0.33,0.95,in.world_normal.y);
    var color=base.rgb;
    var powder=select(0.,1.,in.uv.y>0.75 && in.uv.x<0.5);
#ifdef VERTEX_COLORS
    let width=max(length(dpdx(p)),length(dpdy(p)));
    if alpine {
        let n=normalize(in.world_normal);
        let q=p.xz+vec2<f32>(0.34,-0.26)*p.y;
        let fine=hill_noise(q,503.);
        let layer=hill_noise(q,47.);
        let breakup=(fine-0.5)*0.32+(layer-0.5)*0.19;
        powder=smoothstep(0.26,0.79,in.uv.x-2.+breakup);
        let loose=smoothstep(0.05,0.66,abs(in.uv.y)*(1.+breakup));
        let lod=clamp(log2(max(1.,width*120.)),0.,4.);
        let axis=p.xz*0.25+vec2<f32>(layer,fine)*0.074;
        var soil=Soil(vec3<f32>(1.),vec3<f32>(0.),vec2<f32>(1.,0.9));
        if powder<1. {
            if loose<1. {
                soil=bedrock(p+vec3<f32>(0.,layer*0.65,0.),n,lod);
                let band=abs(fract(p.y*1.57+dot(p.xz,vec2<f32>(0.125,-0.0625))+layer*2.3+fine*0.18)-0.5);
                let crack=(1.-smoothstep(0.006,0.078,band))*(1.-0.82*flat)*(1.-smoothstep(0.03,0.3,width));
                soil.albedo*=1.-0.46*crack;
            }
            if loose>0. {
                let tile=select(vec2<f32>(0.),vec2<f32>(1.,3.),in.uv.y>0.);
                soil=soils(soil,soil_plane(tile,axis,lod),loose);
            }
            soil.albedo*=mix(vec3<f32>(0.79,0.84,0.93),vec3<f32>(1.22,1.15,1.04),layer)*(0.8+0.4*fine);
        }
        if powder>0. {
            let drift=hill_noise(p.xz+vec2<f32>(p.z,0.),93.);
            var snowpack=soil_plane(vec2<f32>(0.,3.),axis,lod);
            snowpack.albedo*=mix(vec3<f32>(0.74,0.84,0.97),vec3<f32>(1.13,1.10,1.06),drift*0.72+fine*0.28);
            soil=soils(soil,snowpack,powder);
        }
        color*=soil.albedo;
        pbr.N=normalize(n+soil.slope-n*dot(n,soil.slope));
        pbr.diffuse_occlusion*=soil.orm.x;
        pbr.specular_occlusion*=soil.orm.x;
        pbr.material.perceptual_roughness=soil.orm.y;
    }
#endif
    // Only the distant ground mesh uses this neutral atlas coordinate.
    if p.y>115. && abs(in.uv.x-0.75390625)<0.00001 && abs(in.uv.y-0.625)<0.00001 {
        // Shears by whole periods preserve the pattern across world
        // rebases without lining the forest up with the 16 m mesh.
        let q=p.xz+vec2<f32>(0.54,-0.81)*p.y;
        let broad=hill_noise(q+vec2<f32>(q.y,0.),29.);
        let graininess=hill_noise(q+vec2<f32>(-4.,7.)*broad,137.);
        let pockets=smoothstep(0.12,0.7,broad*0.54+graininess*0.46);
        let stand=smoothstep(0.01,0.08,color.g-color.r)*flat;
        let canopy=mix(vec3<f32>(0.035,0.083,0.025),color,pockets);
        color=mix(color,canopy,stand)*(0.48+0.43*broad+0.38*graininess);
        pbr.diffuse_occlusion*=0.64+0.36*pockets;
        // Bridge the near atlas and the continental rings. The projection
        // follows world height even where the coarse mesh is nearly vertical.
#ifdef VERTEX_COLORS
        let n=normalize(in.world_normal);
        let camera_gap=distance(p,view.world_position.xyz);
        let detail=1.-smoothstep(140.,360.,camera_gap);
        let forest=smoothstep(0.012,0.065,in.color.g-max(in.color.r,in.color.b));
        let snowfield=smoothstep(0.4,0.72,in.color.b)*smoothstep(0.21,0.58,in.color.r);
        let cliff=(1.-smoothstep(0.56,0.94,n.y))*(1.-snowfield*smoothstep(0.37,0.82,n.y));
        let slate=mix(vec3<f32>(0.115,0.137,0.166),vec3<f32>(0.285,0.235,0.195),broad);
        color=mix(color,slate*(0.56+0.76*graininess),cliff);
        if detail>0. && forest<1. {
            let hilite=hill_noise(p.xz+vec2<f32>(-0.31,0.47)*p.y,378.);
            // Limestone partings follow a gently dipping bed and end
            // at faults instead of repeating around the whole mountain.
            let ledge=abs(fract(p.y*0.29+dot(p.xz,vec2<f32>(0.03125,-0.0625))+broad*1.37+graininess*0.41+hilite*0.09)-0.5);
            let seam=(1.-smoothstep(0.02,0.14,ledge))*cliff*smoothstep(0.28,0.67,graininess);
            let exposure=detail*(1.-forest);
            let lod=clamp(log2(max(1.,width*30.)),0.,4.);
            // Break the periodicity of the atlas with the same folds used
            // for oxide stains. No second set of triplanar texture reads.
            let warp=vec3<f32>(broad-0.5,graininess-0.5,hilite-0.5);
            let wrinkled=vec3<f32>(p.x+p.z*0.3125,p.y,p.z-p.x*0.3125)*0.125
                +warp*vec3<f32>(1.84,0.32,0.13)+warp.yxx*vec3<f32>(0.34,0.54,-1.11);
            let stone=bedrock(wrinkled,n,lod);
            let dust=soil_plane(select(vec2<f32>(1.,3.),vec2<f32>(0.,3.),snowfield>0.5),wrinkled.xz*0.25,lod);
            let mantle=soils(dust,stone,max(cliff,0.44*(1.-snowfield)));
            let oxide=smoothstep(0.41,0.72,0.51*hilite+0.49*broad);
            let rock_tint=mix(vec3<f32>(0.69,0.82,0.97),vec3<f32>(1.19,1.03,0.83),oxide);
            let mineral=mix(vec3<f32>(1.),rock_tint,cliff);
            color*=mix(vec3<f32>(1.),mantle.albedo*mineral*(0.63+0.56*hilite-0.47*seam),exposure);
            pbr.diffuse_occlusion*=mix(1.,mantle.orm.x*(1.-0.35*seam),exposure);
            pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,mantle.orm.y,exposure);
            pbr.N=normalize(n+exposure*(mantle.slope-n*dot(n,mantle.slope)));
        }
#endif
    }
    // The atlas reserves its very first texel for opaque woody tissue.
    // Giving those stems leaf transmission creates white poles at sunrise.
    if in.uv.x<0.0012 && in.uv.y<0.0005 {
        pbr.material.diffuse_transmission=0.;
        // Elongated fibre bundles on the thin stems outside the bark atlas.
        let fibre=damp_noise(p.xz*19.+vec2<f32>(p.y*1.5,-p.y*0.75));
        let cavity=0.69+0.31*fibre;
        color*=0.77+0.42*fibre;
        pbr.diffuse_occlusion*=cavity;
        pbr.specular_occlusion*=cavity;
        pbr.material.perceptual_roughness=0.98-0.19*fibre;
        pbr.material.reflectance=vec3<f32>(0.14);
    } else if pbr.material.diffuse_transmission==0. && in.uv.y<0.25 && p.y<0.61 {
        // The first row of the ground atlas contains meadow and soil.
        // Wet sand varies continuously in metres, across material boundaries.
        let wash=damp_noise(p.xz*0.75)*0.27+damp_noise(p.xz*5.5)*0.083;
        let damp=(1.-smoothstep(-0.16,0.25,p.y-wash))*flat;
        color*=1.-0.39*damp;
        pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.34,damp);
    }
#ifdef VERTEX_COLORS
    // Only glacial ground carries the saturated blue ice pigment. The
    // existing crag maps supply fine relief under the polished surface.
    if p.y>115. && pbr.material.diffuse_transmission==0. {
        // Cut strata in world height across the repeating four-metre rock
        // swatch. Sand settles between the darker, fractured exposures.
        if !alpine && ((in.uv.y>0.25 && in.uv.y<0.5 && in.uv.x<0.5) || (in.uv.y>0.75 && in.uv.x>0.5)) {
            let q=p.xz+vec2<f32>(0.34,-0.26)*p.y;
            let layer=hill_noise(q,47.);
            let graininess=hill_noise(q+layer*1.7,503.);
            let band=abs(fract(p.y*1.57 + dot(p.xz,vec2<f32>(0.125,-0.0625)) + layer*2.3 + graininess*0.18)-0.5);
            let crack=(1.-smoothstep(0.006,0.078,band))*(1.-0.82*flat);
            color*=mix(vec3<f32>(0.63,0.71,0.79),vec3<f32>(1.28,1.17,1.03),layer)*(0.83+0.37*graininess-0.43*crack);
            pbr.diffuse_occlusion*=1.-0.36*crack;
            pbr.N=normalize(pbr.N+vec3<f32>(0.,0.16*crack,0.));
        }
        if in.uv.y>0.75 && in.uv.x<0.5 {
            let drift=hill_noise(p.xz+vec2<f32>(p.z,0.),93.);
            let crust=hill_noise(p.xz+vec2<f32>(p.z,0.)+drift*1.1,419.);
            color*=mix(vec3<f32>(0.74,0.84,0.97),vec3<f32>(1.13,1.10,1.06),drift*0.72+crust*0.28);
            pbr.material.perceptual_roughness*=0.79+0.21*crust;
        }
        let ice=smoothstep(0.2,0.42,in.color.b-in.color.r)*smoothstep(0.22,0.52,in.color.g);
        if ice>0. {
            let vein=damp_noise(p.xz*2.7+vec2<f32>(p.y*0.74,-p.y*1.2));
            color=mix(color,in.color.rgb*(0.71+0.26*vein),ice);
            pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.24+0.12*vein,ice);
            pbr.N=normalize(mix(pbr.N,in.world_normal,0.75*ice));
        }
    }
#endif
    if weather.z>0.01 {
        let shade=damp_noise(p.xz*0.118-globals.time*vec2<f32>(0.092,0.046));
        color*=1.-0.21*weather.z*smoothstep(0.24,0.76,shade);
    }
    var film=0.;
    if weather.x+weather.y>0.001 {
        let q=p.xz+vec2<f32>(0.29,-0.39)*p.y;
        let mask=0.54*damp_noise(q*1.2)+0.30*damp_noise(q*4.6)+0.16*damp_noise(q*21.);
        let snow=smoothstep(0.24,0.66,weather.y*flat*0.88+mask*0.47-0.22);
        let wet=weather.x*(0.29+0.71*flat)*(1.-snow);
        film=smoothstep(0.47,0.72,mask)*wet*flat;
        color*=1.-wet*(0.27+0.27*mask);
        color=mix(color,vec3<f32>(0.69,0.81,0.94)*(0.71+0.31*mask),snow);
        pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.22,0.44*wet+0.54*film);
        pbr.N=normalize(mix(pbr.N,vec3<f32>(0.,1.,0.),0.52*film));
    }
    // A fixed ring of tracks on powder, evaluated after fresh snowfall.
    if dot(steps[0].zw,steps[0].zw)>0. && pbr.material.diffuse_transmission==0. && powder>0.45 && distance(p,view.world_position.xyz)<16. {
        for(var i=0u; i<12u; i+=1u) {
            let step_at=steps[i];
            let strength2=dot(step_at.zw,step_at.zw);
            if strength2==0. {break;}
            let d=p.xz-step_at.xy;
            if dot(d,d)>0.05 {continue;}
            let strength=sqrt(strength2);
            let dir=step_at.zw/strength;
            let side=vec2<f32>(-dir.y,dir.x);
            let q=vec2<f32>(dot(d,side),dot(d,dir));
            let toe=length((q-vec2<f32>(0.,0.055))*vec2<f32>(16.,10.));
            let heel=length((q+vec2<f32>(0.,0.079))*vec2<f32>(20.,16.));
            let r=min(toe,heel);
            let sole=strength*(1.-smoothstep(0.76,1.14,r));
            let rim=strength*(1.-smoothstep(0.,0.24,abs(r-1.15)));
            let slope=side*q.x + dir*(q.y-select(-0.079,0.055,toe<heel));
            color*=1.-0.38*sole+0.12*rim;
            pbr.diffuse_occlusion*=1.-0.32*sole;
            pbr.N=normalize(pbr.N-vec3<f32>(slope.x,0.,slope.y)*(sole-rim)*4.);
        }
    }
    // Sky fill from above and a small diffuse ground return on vertical faces.
    // Only use the key light's irradiance, so this fades at night and in rain.
    var bounce=vec3<f32>(0.);
    if lights.n_directional_lights>0u {
        let key=lights.directional_lights[0];
        let ground=0.5-0.5*pbr.N.y;
        bounce=color*vec3<f32>(0.046,0.068,0.038)*ground*key.color.rgb*view.exposure;
    }
    // Distant leaf normals and tiny wet highlights cannot be resolved at
    // grazing angles. Broaden their lobe before the HDR bloom pass.
    let leaf=pbr.material.diffuse_transmission>0.;
    if leaf {
        let dist=length(view.world_position-p);
        let footprint=smoothstep(6.,68.,dist);
        pbr.material.perceptual_roughness=max(pbr.material.perceptual_roughness,0.52+0.28*footprint);
        pbr.material.diffuse_transmission*=1.-0.32*footprint;
        film*=0.28;
    }
    pbr.material.base_color=vec4<f32>(color,base.a);
    var lit=apply_pbr_lighting(pbr);
    let sheen=0.016+0.17*pow(1.-clamp(dot(pbr.N,pbr.V),0.,1.),3.);
    lit=vec4<f32>(lit.rgb+bounce+vec3<f32>(0.55,0.78,0.97)*film*sheen,lit.a);
    if leaf {
        // Compress only extreme backlighting, preserving chromaticity.
        let peak=max(max(lit.r,lit.g),lit.b);
        let excess=max(peak-0.61,0.);
        let shoulder=0.61+excess/(1.+1.8*excess);
        lit=vec4<f32>(lit.rgb*min(1.,shoulder/max(peak,0.0001)),lit.a);
    }
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(pbr,lit);
    return out;
}
"#;

const SOURCE: &str = r#"
#import bevy_pbr::{
    mesh_functions,
    view_transformations::position_world_to_clip,
}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{Vertex,VertexOutput}
#import bevy_render::globals::Globals
@group(0) @binding(1) var<uniform> wind_clock: Globals;
#else
#import bevy_pbr::mesh_view_bindings::globals
#import bevy_pbr::forward_io::{Vertex,VertexOutput}
#endif

@group(2) @binding(100) var<uniform> surface_conditions:vec4<f32>;
@group(2) @binding(101) var<uniform> storm:vec4<f32>;
@group(2) @binding(102) var<uniform> sag:vec4<f32>;
@group(2) @binding(103) var<uniform> ground:vec4<f32>;
@group(2) @binding(106) var<uniform> foehn:f32;
fn velocity(p:vec2<f32>,t:f32)->vec2<f32> {
    // Advect the wave along the prevailing circulation in this latitude.
    var lat=23.-67.*p.y/128.;
    if p.y>0. {lat=23.*(1.-p.y/78.);}
    if p.y>78. {lat=-(p.y-78.)*0.60;}
    if p.y>112. {lat=-20.4-(p.y-112.)*4.35;}
    if abs(surface_conditions.w)<=90. {lat=surface_conditions.w;}
    let east=2.*smoothstep(26.,34.,abs(lat))*(1.-smoothstep(56.,64.,abs(lat)))-1.;
    let horse=1.-smoothstep(0.,7.,abs(abs(lat)-30.));
    let flow=vec2<f32>(east,-sign(lat)*east*0.36);
    let along=flow/max(0.0001,length(flow));
    let front=dot(p,along*0.69+vec2<f32>(-along.y,along.x)*0.14)-2.55*t;
    let veer=0.41+0.44*sin(0.19*t)+0.19*sin(front*0.32);
    let gust=0.92+0.52*sin(front*0.4+sin(0.23*p.y-0.58*t))
        +0.25*sin(front+0.42*sin(t*1.7));
    var air=(cos(veer-0.41)*flow+sin(veer-0.41)*vec2<f32>(-flow.y,flow.x))*gust*(1.-0.62*horse);
    if storm.z>0.0 {
        let dx=p.x-storm.x;
        let radial=vec2<f32>(dx-256.*floor(dx/256.+0.5),p.y-storm.y);
        let r=max(length(radial),0.01);
        let ratio=min(r/abs(storm.w),abs(storm.w)/r);
        let vortex=(sign(storm.w)*vec2<f32>(radial.y,-radial.x)-radial*0.23)*(storm.z*ratio/r);
        air=air*0.65+vortex*(0.148+0.014*sin(front*0.78-2.5*t));
    }
    return air*(1.+foehn);
}

fn displacement(p:vec3<f32>,t:f32,flex:f32)->vec3<f32> {
    var offset=vec3<f32>(0.0);
    if flex>0.0 {
        let air=velocity(p.xz,t-0.19*flex);
        let flutter=sin(dot(p,vec3<f32>(5.1,2.8,-4.3))-4.9*t+0.64*sin(1.45*t));
        let spring=0.236+0.055*surface_conditions.z;
        let bend=air*(spring+0.042*flutter)+vec2<f32>(-air.y,air.x)*0.046*flutter;
        offset=vec3<f32>(bend.x,-0.48*dot(bend,bend),bend.y)*flex*(1.0-sag.w);
        let lever=flex*2.13;
        offset+=sag.xyz*lever*lever;
    }
    if ground.y>0.0 {
        // Twigs give way before they reach the ground.
        let h=dot(ground.xyz,p+offset)-ground.w;
        if h<0.45 {offset+=ground.xyz*(0.45*exp((h-0.45)/0.45)-h);}
    }
    return offset;
}

@vertex
fn vertex(v:Vertex)->VertexOutput {
    var out:VertexOutput;
    let matrix=mesh_functions::get_world_from_local(v.instance_index);
    let p=mesh_functions::mesh_position_local_to_world(matrix,vec4<f32>(v.position,1.0)).xyz;
#ifdef PREPASS_PIPELINE
    let t=wind_clock.time;
#else
    let t=globals.time;
#endif
    let flex=1.0-v.color.a;
    let offset=displacement(p,t,flex);
    out.world_position=vec4<f32>(p+offset,1.0);
    out.position=position_world_to_clip(out.world_position.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth=out.position.z;
    out.position.z=min(out.position.z,1.0);
#endif
#ifdef PREPASS_PIPELINE
#ifdef MOTION_VECTOR_PREPASS
    let prev_matrix=mesh_functions::get_previous_world_from_local(v.instance_index);
    let prev=mesh_functions::mesh_position_local_to_world(prev_matrix,vec4<f32>(v.position,1.)).xyz;
    let old_offset=displacement(prev,t-wind_clock.delta_time,flex);
    out.previous_world_position=vec4<f32>(prev+old_offset,1.);
#endif
#endif
#ifdef PREPASS_PIPELINE
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
    out.world_normal=normalize(mesh_functions::mesh_normal_local_to_world(v.normal,v.instance_index)+offset*0.6);
#ifdef VERTEX_TANGENTS
    out.world_tangent=mesh_functions::mesh_tangent_local_to_world(matrix,v.tangent,v.instance_index);
#endif
#endif
#else
    out.world_normal=normalize(mesh_functions::mesh_normal_local_to_world(v.normal,v.instance_index)+offset*0.6);
#ifdef VERTEX_TANGENTS
    out.world_tangent=mesh_functions::mesh_tangent_local_to_world(matrix,v.tangent,v.instance_index);
#endif
#endif
#ifdef VERTEX_UVS_A
    out.uv=v.uv;
#endif
    out.color=vec4<f32>(v.color.rgb,1.0);
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index=v.instance_index;
#endif
    return out;
}
"#;

#[test]
fn gusts_are_continuous_but_vary_across_space_and_time() {
    let p = Vec2::new(1., 2.);
    let breeze = velocity(p, 0.);
    assert!(breeze.distance(velocity(p + Vec2::splat(0.01), 0.01)) < 0.04);
    assert!(breeze.distance(velocity(p, 3.)) > 0.2);
    assert!(breeze.distance(velocity(p + Vec2::X * 11., 0.)) > 0.2);
}
