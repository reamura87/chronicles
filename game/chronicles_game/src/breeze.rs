//! Wind is a travelling field in world metres. The CPU samples the same
//! air velocity for detached leaves as the GPU uses for rooted vegetation.
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef},
};
pub(crate) const WIND: Handle<Shader> =
    bevy::asset::weak_handle!("fec14513-d39a-4dbc-8ec4-3f0471477f63");
pub type Foliage = ExtendedMaterial<StandardMaterial, Breeze>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Breeze {
    #[uniform(100)]
    pub weather: Vec4,
    #[uniform(101)]
    pub storm: Vec4,
}
const SURFACE: Handle<Shader> = bevy::asset::weak_handle!("b00b8353-c4cd-4500-a868-93009bb24d82");
impl MaterialExtension for Breeze {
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
    advect(p, t, super::climate::wind_at(p) * super::biome::wind_gain(p))
}

/// Use the same fronts and gusts against the prevailing circulation of
/// a streamed region, whose latitude is independent of the local origin.
pub fn advect(p: Vec2, t: f32, prevailing: Vec2) -> Vec2 {
    let front = p.dot(Vec2::new(0.61, 0.27)) - 1.55 * t;
    let veer = 0.41 + 0.44 * (0.19 * t).sin() + 0.19 * (front * 0.32).sin();
    let gust = 0.92
        + 0.52 * (front * 0.4 + (0.23 * p.y - 0.58 * t).sin()).sin()
        + 0.25 * (front + 0.42 * (t * 1.7).sin()).sin();
    Vec2::from_angle(veer-0.41).rotate(prevailing) * gust
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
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
    forward_io::{VertexOutput,FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard,apply_pbr_lighting,main_pass_post_lighting_processing},
}
@group(2) @binding(100) var<uniform> weather:vec4<f32>;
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
@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var pbr=pbr_input_from_standard_material(in,front);
    let base=alpha_discard(pbr.material,pbr.material.base_color);
    let p=in.world_position.xyz;
    let flat=smoothstep(0.33,0.95,in.world_normal.y);
    var color=base.rgb;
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
    pbr.material.base_color=vec4<f32>(color,base.a);
    var lit=apply_pbr_lighting(pbr);
    let sheen=0.016+0.17*pow(1.-clamp(dot(pbr.N,pbr.V),0.,1.),3.);
    lit=vec4<f32>(lit.rgb+vec3<f32>(0.55,0.78,0.97)*film*sheen,lit.a);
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
fn velocity(p:vec2<f32>,t:f32)->vec2<f32> {
    let front=dot(p,vec2<f32>(0.61,0.27))-1.55*t;
    let veer=0.41+0.44*sin(0.19*t)+0.19*sin(front*0.32);
    let gust=0.92+0.52*sin(front*0.4+sin(0.23*p.y-0.58*t))
        +0.25*sin(front+0.42*sin(t*1.7));
    var lat=23.-67.*p.y/128.;
    if p.y>0. {lat=23.*(1.-p.y/78.);}
    if p.y>78. {lat=-(p.y-78.)*0.60;}
    if p.y>112. {lat=-20.4-(p.y-112.)*4.35;}
    if abs(surface_conditions.w)<=90. {lat=surface_conditions.w;}
    let east=2.*smoothstep(26.,34.,abs(lat))*(1.-smoothstep(56.,64.,abs(lat)))-1.;
    let horse=1.-smoothstep(0.,7.,abs(abs(lat)-30.));
    let flow=vec2<f32>(east,-sign(lat)*east*0.36);
    var air=(cos(veer-0.41)*flow+sin(veer-0.41)*vec2<f32>(-flow.y,flow.x))*gust*(1.-0.62*horse);
    if storm.z>0.0 {
        let dx=p.x-storm.x;
        let radial=vec2<f32>(dx-256.*floor(dx/256.+0.5),p.y-storm.y);
        let r=max(length(radial),0.01);
        let ratio=min(r/abs(storm.w),abs(storm.w)/r);
        let vortex=(sign(storm.w)*vec2<f32>(radial.y,-radial.x)-radial*0.23)*(storm.z*ratio/r);
        air=air*0.65+vortex*(0.148+0.014*sin(front*0.78-2.5*t));
    }
    return air;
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
    var offset=vec3<f32>(0.0);
    if flex>0.0 {
        let air=velocity(p.xz,t-0.19*flex);
        let flutter=sin(dot(p,vec3<f32>(5.1,2.8,-4.3))-4.9*t+0.64*sin(1.45*t));
        let bend=air*(0.151+0.026*flutter)+vec2<f32>(-air.y,air.x)*0.032*flutter;
        offset=vec3<f32>(bend.x,-0.48*dot(bend,bend),bend.y)*flex;
    }
    out.world_position=vec4<f32>(p+offset,1.0);
    out.position=position_world_to_clip(out.world_position.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth=out.position.z;
    out.position.z=min(out.position.z,1.0);
#endif
#ifdef MOTION_VECTOR_PREPASS
    out.previous_world_position=out.world_position;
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
    out.uv=v.uv;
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
