//! Wind is a travelling field in world metres. The CPU samples the same
//! air velocity for detached leaves as the GPU uses for rooted vegetation.
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef},
};
const WIND: Handle<Shader> = bevy::asset::weak_handle!("fec14513-d39a-4dbc-8ec4-3f0471477f63");
pub type Foliage = ExtendedMaterial<StandardMaterial, Breeze>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Breeze {}
impl MaterialExtension for Breeze {
    fn vertex_shader() -> ShaderRef {
        WIND.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        WIND.into()
    }
}

pub fn velocity(p: Vec2, t: f32) -> Vec2 {
    let front = p.dot(Vec2::new(0.61, 0.27)) - 1.55 * t;
    let veer = 0.41 + 0.44 * (0.19 * t).sin() + 0.19 * (front * 0.32).sin();
    let gust = 0.92
        + 0.52 * (front * 0.4 + (0.23 * p.y - 0.58 * t).sin()).sin()
        + 0.25 * (front + 0.42 * (t * 1.7).sin()).sin();
    Vec2::from_angle(veer) * gust
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        WIND.id(),
        Shader::from_wgsl(SOURCE, "chronicles_breeze.wgsl"),
    );
}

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

fn velocity(p:vec2<f32>,t:f32)->vec2<f32> {
    let front=dot(p,vec2<f32>(0.61,0.27))-1.55*t;
    let veer=0.41+0.44*sin(0.19*t)+0.19*sin(front*0.32);
    let gust=0.92+0.52*sin(front*0.4+sin(0.23*p.y-0.58*t))
        +0.25*sin(front+0.42*sin(t*1.7));
    return vec2<f32>(cos(veer),sin(veer))*gust;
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
