//! View-dependent sky radiance and sun glints on top of Bevy's lit water.
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef},
};
const LIGHT: Handle<Shader> = bevy::asset::weak_handle!("8e9a07af-51b6-4459-9f65-1ed11978282e");
pub type Water = ExtendedMaterial<StandardMaterial, Reflection>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Reflection {}
impl MaterialExtension for Reflection {
    fn fragment_shader() -> ShaderRef {
        LIGHT.into()
    }
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        LIGHT.id(),
        Shader::from_wgsl(SOURCE, "chronicles_water.wgsl"),
    );
}

const SOURCE: &str = r#"
#import bevy_pbr::{
    forward_io::{VertexOutput,FragmentOutput},
    mesh_view_bindings::{globals,lights,view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}

@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var pbr=pbr_input_from_standard_material(in,front);
    let p=in.world_position.xyz;
    let t=globals.time;
    // Independent wave trains break up the broad reflected sky band. The
    // vertical coordinate lets the fine detail travel down cascades too.
    let q=vec2<f32>(p.x,p.z-0.71*p.y);
    let a=dot(q,vec2<f32>(8.2,17.1))-2.6*t+1.6*sin(q.x*5.4+t);
    let b=dot(q,vec2<f32>(-18.7,31.3))+3.1*t+sin(a);
    let ripple=vec3<f32>(0.074*cos(b),0.0,0.063*sin(a)+0.034*cos(a+b));
    let n=normalize(pbr.N+ripple);
    pbr.N=n;
    let ray=reflect(-pbr.V,n);
    let fresnel=0.032+0.45*pow(1.-clamp(dot(n,pbr.V),0.,1.),4.);
    let haze=1.-smoothstep(0.,0.79,ray.y);
    let sky=mix(vec3<f32>(0.16,0.32,0.46),vec3<f32>(0.67,0.79,0.78),haze);
    var lit=apply_pbr_lighting(pbr);
    let exposure=smoothstep(0.012,0.24,dot(lit.rgb,vec3<f32>(0.21,0.72,0.07)));
    var sun=vec3<f32>(0.);
    for(var i=0u;i<lights.n_directional_lights;i=i+1u) {
        let light=lights.directional_lights[i];
        let alignment=clamp(dot(ray,light.direction_to_light),0.,1.);
        sun+=light.color.rgb*view.exposure*(0.065*pow(alignment,32.)+0.64*pow(alignment,170.));
    }
    let sheen=smoothstep(0.82,1.,0.51*sin(a)+0.49*cos(b))*smoothstep(0.28,0.84,ray.y);
    let reflection=sky*(0.041+fresnel+0.23*sheen)+sun;
    lit=vec4<f32>(lit.rgb*(1.-fresnel)+reflection*(0.22+0.78*exposure),lit.a);
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(pbr,lit);
    return out;
}
"#;
