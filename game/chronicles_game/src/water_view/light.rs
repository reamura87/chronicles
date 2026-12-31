//! View-dependent sky radiance and sun glints on top of Bevy's lit water.
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef},
};
const LIGHT: Handle<Shader> = bevy::asset::weak_handle!("8e9a07af-51b6-4459-9f65-1ed11978282e");
pub type Water = ExtendedMaterial<StandardMaterial, Reflection>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Reflection {
    #[texture(100)]
    #[sampler(101)]
    pub scene: Handle<Image>,
    #[uniform(102)]
    pub plane: f32,
    #[uniform(103)]
    pub weather: Vec4,
    /// Clouds of blood: where, how wide and how much of each.
    #[uniform(104)]
    pub murk: [Vec4; crate::figure::blood::PUFFS],
}
impl MaterialExtension for Reflection {
    fn fragment_shader() -> ShaderRef {
        LIGHT.into()
    }
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        LIGHT.id(),
        Shader::from_wgsl(
            SOURCE.replace("SEA_LEVEL", &format!("{:.5}", crate::terrain::WATER)),
            "chronicles_water.wgsl",
        ),
    );
}

const SOURCE: &str = concat!(r#"
#import bevy_pbr::{
    forward_io::{VertexOutput,FragmentOutput},
    mesh_view_bindings::{globals,lights,view,fog},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}

@group(2) @binding(100) var scene:texture_2d<f32>;
@group(2) @binding(101) var scene_sampler:sampler;
@group(2) @binding(102) var<uniform> plane:f32;
@group(2) @binding(103) var<uniform> weather:vec4<f32>;
@group(2) @binding(104) var<uniform> murk:array<vec4<f32>,24>;

// Each cell contains an independently timed drop. Its ring dissipates
// before reaching the cell boundary. Offset the second grid to hide seams.
fn impact(q:vec2<f32>,time:f32)->vec3<f32>{
    let cell=floor(q);
    let seed=fract(sin(dot(cell,vec2<f32>(45.73,13.17)))*2571.41);
    let clock=time*(1.14+0.61*seed)+seed;
    let age=fract(clock);
    let seed2=fract((seed+floor(clock)*0.17)*vec2<f32>(91.32,321.26));
    let delta=fract(q)-0.5-(seed2-0.5)*0.22;
    let r=length(delta);
    let d=r-0.37*age;
    let env=(1.-age)*smoothstep(0.,0.075,age);
    let ring=exp(-abs(d)*66.)+0.46*exp(-abs(d+0.067)*73.)*smoothstep(0.20,0.38,age);
    return vec3<f32>(delta/max(r,0.001)*sign(d),1.)*ring*env;
}

@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    let p=in.world_position.xyz;
    // Bend both the albedo and normal coordinates by long, oblique
    // waves. The five-metre repeat should not read as parallel bands.
    var warped=in;
    let swell=vec2<f32>(dot(p.xz,vec2<f32>(0.27,0.39)),dot(p.xz,vec2<f32>(0.51,-0.23)));
#ifdef VERTEX_UVS_A
    warped.uv+=0.092*sin(swell)+0.041*cos(swell.yx*1.67);
#endif
    var pbr=pbr_input_from_standard_material(warped,front);
    let t=globals.time;
    // Independent wave trains break up the broad reflected sky band. The
    // vertical coordinate lets the fine detail travel down cascades too.
    let q=vec2<f32>(p.x,p.z-0.71*p.y);
    // Uneven phases keep the crests from lining up into a lattice, and
    // what is finer than a pixel fades instead of shimmering.
    let near=1.-smoothstep(14.,60.,distance(view.world_position,p));
    let drift=shelf_slope(q*0.61-vec2<f32>(0.11*t,0.07*t));
    let a=dot(q,vec2<f32>(8.2,17.1))-2.6*t+1.6*sin(q.x*5.4+t)+3.1*drift.x;
    let b=dot(q,vec2<f32>(-18.7,31.3))+3.1*t+sin(a)+3.7*drift.y;
    let ripple=near*vec3<f32>(0.042*cos(b),0.0,0.039*sin(a)+0.021*cos(a+b));
    var drops=vec3<f32>(0.);
    if weather.x>0.01 && in.world_normal.y>0.72 {
        drops=weather.x*(impact(p.xz*1.41,weather.y)+impact(p.zx*2.15+11.72,weather.y+7.).yxz);
    }
    // Foam and whitewater lose clarity. Use the perturbed normal for refraction.
    pbr.material.specular_transmission*=1.-smoothstep(0.20,0.63,in.color.r);
    let n=normalize(pbr.N+ripple+0.028*vec3<f32>(drift.x,0.,drift.y)+vec3<f32>(drops.x,0.,drops.y)*0.53);
    pbr.N=n;
    // Blood drifts in wisps that the current draws out and tears.
    var red=0.;
    for(var i=0u;i<24u;i=i+1u) {
        let m=murk[i];
        if m.w<=0. {continue;}
        let off=(p.xz-m.xy)/m.z;
        if dot(off,off)>7. {continue;}
        let curl=0.36*vec2<f32>(sin(5.1*p.z+0.6*t+2.*sin(3.3*p.x)),sin(4.7*p.x-0.5*t+2.*sin(2.9*p.z)))
            +0.15*vec2<f32>(sin(13.*p.z-0.9*t),cos(12.1*p.x+0.8*t));
        let r=off+curl;
        red+=m.w*exp(-1.5*dot(r,r));
    }
    red=1.-exp(-1.7*red);
    pbr.material.base_color=vec4<f32>(mix(pbr.material.base_color.rgb,vec3<f32>(0.200,0.0075,0.0085),0.92*red),
        mix(pbr.material.base_color.a,1.,0.55*red));
    let ray=reflect(-pbr.V,n);
    let fresnel=0.032+0.45*pow(1.-clamp(dot(n,pbr.V),0.,1.),4.);
    let haze=1.-smoothstep(0.,0.79,ray.y);
    let sky=mix(vec3<f32>(0.16,0.32,0.46),vec3<f32>(0.67,0.79,0.78),haze);
    var lit=apply_pbr_lighting(pbr);
    let exposure=smoothstep(0.012,0.24,dot(lit.rgb,vec3<f32>(0.21,0.72,0.07)));
    var sun=vec3<f32>(0.);
    var irradiance=vec3<f32>(0.);
    for(var i=0u;i<lights.n_directional_lights;i=i+1u) {
        let light=lights.directional_lights[i];
        irradiance+=light.color.rgb;
        let alignment=clamp(dot(ray,light.direction_to_light),0.,1.);
        sun+=light.color.rgb*view.exposure*(0.065*pow(alignment,32.)+0.64*pow(alignment,170.));
    }
    let sheen=near*smoothstep(0.82,1.,0.51*sin(a)+0.49*cos(b))*smoothstep(0.28,0.84,ray.y);
    // Project through the mirrored eye. Waves disturb the reflected outline
    // independently of the much finer specular glints.
    let clip=view.clip_from_world*vec4<f32>(p.x,2.*plane-p.y,p.z,1.);
    let uv=0.5+0.5*clip.xy/max(0.001,clip.w);
    let warp=vec2<f32>(sin(a)+0.41*cos(b),cos(a*0.77)+0.36*sin(b));
    let st=uv+(0.00135+0.0018*weather.x)*warp+0.009*n.xz;
    let border=min(st,1.-st);
    let edge=smoothstep(0.,0.035,min(border.x,border.y));
    let image=textureSample(scene,scene_sampler,st);
    let face=smoothstep(0.48,0.94,in.world_normal.y);
    let foam=smoothstep(0.27,0.64,in.color.r);
    // A river falls away from the one height that the mirror was drawn for.
    // What lies well above or below it would show a picture that is not its own.
    let level=1.-smoothstep(0.25,0.9,abs(p.y-plane));
    let mask=image.a*face*edge*level*(1.-foam)*step(0.,clip.w);
    let reflected=image.rgb/max(0.15,image.a)*vec3<f32>(0.83,0.91,0.96);
    let scene_weight=mask*clamp(0.33+1.18*fresnel,0.,0.72)*(1.-0.62*red);
    let light=0.22+0.78*exposure;
    // The offscreen pass supplies albedo. Tint it and the reflected sky
    // with the same sun, moon and rim intensities as the visible banks.
    let tint=clamp(irradiance/vec3<f32>(8650.,6980.,5450.),vec3<f32>(0.054,0.081,0.16),vec3<f32>(1.12));
    let sky_light=sky*(0.041+fresnel+0.23*sheen)*light*tint*(1.-0.6*red);
    let base=lit.rgb*(1.-fresnel)+sky_light*vec3<f32>(0.71,0.96,0.93)*(1.-mask);
    let rings=vec3<f32>(0.33,0.55,0.64)*drops.z*(0.14+0.86*tint);
    lit=vec4<f32>(mix(base,reflected*tint,scene_weight)+sun*light*(1.-0.67*mask)+rings,lit.a);
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(pbr,lit);
    // Blend in a broad circular band inside the 80 m simulation window.
    // Keep river cascades, splashes and elevated lakes independent.
    let fade=smoothstep(24.,39.,distance(p.xz,weather.zw))
        *(1.-smoothstep(0.05,0.18,abs(p.y-(SEA_LEVEL))));
    if fade>0. {
        out.color=vec4<f32>(mix(out.color.rgb,shelf_light(p.xz),fade),out.color.a);
    }
    return out;
}
"#,include_str!("../shelf.wgsl"));
