//! What spilt blood is made of: dark where it is deep, clear red at the rim
//! where the ground shines through, and with a surface that mirrors the sky.
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef},
};

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("5d0c1b7e-93a4-4c1f-8a66-0f2be17d4c39");
pub type Blood = ExtendedMaterial<StandardMaterial, Liquid>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Liquid {}

impl MaterialExtension for Liquid {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub struct Runny;

impl Plugin for Runny {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Blood>::default())
            .add_systems(Startup, |mut shaders: ResMut<Assets<Shader>>| {
                let shader = Shader::from_wgsl(SOURCE, "chronicles_blood.wgsl");
                shaders.insert(SHADER.id(), shader);
            });
    }
}

pub fn wet() -> Blood {
    Blood {
        base: StandardMaterial {
            perceptual_roughness: 0.14,
            reflectance: 0.42,
            depth_bias: 6.,
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: Liquid {},
    }
}

const SOURCE: &str = r#"
#import bevy_pbr::{
    forward_io::{VertexOutput,FragmentOutput},
    mesh_view_bindings::{lights,view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}

@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var pbr=pbr_input_from_standard_material(in,front);
    let p=in.world_position.xyz;
    // What lies below it is never quite even, and its skin follows.
    let a=dot(p.xz,vec2<f32>(23.1,41.7));
    let b=dot(p.xz,vec2<f32>(-52.3,19.9));
    let uneven=vec3<f32>(sin(a+1.7*sin(b)),0.,cos(b+1.3*sin(0.7*a)));
    let n=normalize(pbr.N+0.022*uneven);
    pbr.N=n;
    // Its colour comes out of its depth, and only red out of thin blood.
    let thin=smoothstep(0.03,0.13,pbr.material.base_color.r);
    // What flies is lit from all sides, and the light goes through it.
    let flies=smoothstep(0.20,0.30,pbr.material.base_color.r);
    let deep=mix(vec3<f32>(0.046,0.0012,0.0013),vec3<f32>(0.150,0.0044,0.0038),thin*thin);
    pbr.material.base_color=vec4<f32>(mix(deep,vec3<f32>(0.40,0.010,0.008),flies),1.);
    var lit=apply_pbr_lighting(pbr);
    let ray=reflect(-pbr.V,n);
    let facing=clamp(dot(n,pbr.V),0.,1.);
    let fresnel=(0.022+0.60*pow(1.-facing,5.))*(1.-0.85*flies);
    // Trees and houses stand all round and darken what is low in the sky.
    let ragged=0.10*sin(9.*ray.x+4.*ray.z)+0.07*sin(17.*ray.z-6.*ray.x);
    let open=smoothstep(0.10,0.42,ray.y+ragged);
    let above=mix(vec3<f32>(0.10,0.12,0.09),mix(vec3<f32>(0.72,0.78,0.78),vec3<f32>(0.36,0.45,0.55),smoothstep(0.3,1.,ray.y)),open);
    var falls=vec3<f32>(0.);
    for(var i=0u;i<lights.n_directional_lights;i=i+1u) {
        falls+=lights.directional_lights[i].color.rgb;
    }
    let day=clamp(falls/vec3<f32>(8650.,6980.,5450.),vec3<f32>(0.03,0.05,0.10),vec3<f32>(1.1));
    lit=vec4<f32>(lit.rgb+above*day*fresnel+flies*day*vec3<f32>(0.085,0.0022,0.0018),1.);
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(pbr,lit);
    return out;
}
"#;
