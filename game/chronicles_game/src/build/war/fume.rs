//! Flames, smoke, embers and dust. Each is a flat puff that always faces the
//! lens. Nothing of it is moved from here: the graphics card works out where
//! each is from the time, so a whole burning house is one mesh and one draw.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        mesh::{Indices, PrimitiveTopology},
        render_resource::{AsBindGroup, ShaderRef},
    },
};

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("91c2de70-6a0b-4d3e-8b1f-2c7a5e90d4b6");

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Fume {
    /// Which way the wind goes, and how much is left of the light of day.
    #[uniform(0)]
    pub air: Vec4,
}

impl Material for Fume {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline<Self>,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::render::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct Fumes;

impl Plugin for Fumes {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Fume> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, |mut shaders: ResMut<Assets<Shader>>| {
            let shader = Shader::from_wgsl(SOURCE, "chronicles_fume.wgsl");
            shaders.insert(SHADER.id(), shader);
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Flame = 0,
    Smoke = 1,
    /// Thrown up once, and gone.
    Dust = 2,
    Ember = 3,
    /// The air round a fire, which is lit by it.
    Halo = 4,
}

/// One of them.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub kind: Kind,
    pub at: Vec3,
    /// Metres a second at the start.
    pub speed: Vec3,
    /// For dust the time it starts, for all else where in its round it is.
    pub from: f32,
    pub life: f32,
    /// How wide it gets, in metres.
    pub wide: f32,
    pub much: f32,
    pub seed: f32,
}

pub fn mesh(all: &[Puff]) -> Mesh {
    let n = all.len() * 4;
    let (mut pos, mut nor) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let (mut uv, mut when) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let (mut col, mut idx) = (Vec::with_capacity(n), Vec::with_capacity(all.len() * 6));
    for p in all {
        let first = pos.len() as u32;
        for c in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
            pos.push(p.at.to_array());
            nor.push(p.speed.to_array());
            uv.push(c);
            when.push([p.from, p.life]);
            col.push([p.kind as u8 as f32, p.wide, p.much, p.seed]);
        }
        idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, when)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx))
}

const SOURCE: &str = r#"
#import bevy_pbr::{
    mesh_functions::get_world_from_local,
    mesh_view_bindings::{globals,lights,view},
}
#ifdef TONEMAP_IN_SHADER
#import bevy_core_pipeline::tonemapping::tone_mapping
#endif

@group(2) @binding(0) var<uniform> air:vec4<f32>;

struct Vertex {
    @builtin(instance_index) instance_index:u32,
    @location(0) position:vec3<f32>,
    @location(1) normal:vec3<f32>,
    @location(2) corner:vec2<f32>,
    @location(3) when:vec2<f32>,
    @location(5) own:vec4<f32>,
}
struct Puff {
    @builtin(position) position:vec4<f32>,
    @location(0) corner:vec2<f32>,
    @location(1) age:f32,
    @location(2) @interpolate(flat) own:vec4<f32>,
    @location(3) high:f32,
}

@vertex
fn vertex(v:Vertex)->Puff {
    let kind=v.own.x;
    let life=v.when.y;
    var age=fract(globals.time/life+v.when.x);
    if kind>1.5&&kind<2.5 { age=(globals.time-v.when.x)/life; }
    var out:Puff;
    out.corner=v.corner;
    out.age=age;
    out.own=v.own;
    let t=clamp(age,0.,1.)*life;
    var p=v.position;
    var wide=v.own.y;
    let s=v.own.w*6.283;
    if kind<0.5 {
        // A tongue of fire goes up, leans with the wind and gets thin.
        p+=v.normal*t+air.xyz*t*t*0.55;
        p.x+=0.10*wide*sin(globals.time*7.+s)*age;
        p.z+=0.10*wide*cos(globals.time*6.1+1.7*s)*age;
        wide*=(0.55+0.75*age)*smoothstep(0.,0.12,age)*(1.-0.55*age*age);
    } else if kind<1.5 {
        p+=v.normal*t+air.xyz*t*(0.35+0.10*t);
        p.x+=0.35*wide*sin(0.7*t+s);
        p.z+=0.35*wide*cos(0.6*t+1.3*s);
        wide*=0.35+0.95*sqrt(age);
    } else if kind<2.5 {
        // Air stops what is thrown; what is heavy sinks again.
        let k=1.7;
        p+=v.normal*(1.-exp(-k*t))/k+air.xyz*t*0.35;
        p.y-=0.10*t*t*(1.-v.own.w);
        wide*=0.30+0.85*(1.-exp(-2.2*t));
    } else if kind<3.5 {
        p+=v.normal*t+air.xyz*t*(0.5+0.2*t);
        p.x+=0.5*sin(2.1*t+s)*age;
        p.z+=0.5*cos(1.7*t+2.*s)*age;
        wide*=1.-age;
    }
    if age<0.||age>1. { wide=0.; }
    var world=(get_world_from_local(v.instance_index)*vec4<f32>(p,1.)).xyz;
    // The glow lies before the wall that burns, and is not cut off by it.
    if kind>3.5 { world+=normalize(view.world_position-world)*(0.6+0.85*wide); }
    // Slowly turned, each its own way; flames stay upright.
    let turn=select(s+(v.own.w-0.5)*0.9*t,0.,kind<0.5);
    let c=vec2<f32>(v.corner.x*cos(turn)-v.corner.y*sin(turn),v.corner.x*sin(turn)+v.corner.y*cos(turn));
    var up=view.world_from_view[1].xyz;
    if kind<0.5 { up=normalize(mix(up,vec3<f32>(0.,1.,0.),0.7)); }
    let tall=select(1.,1.95,kind<0.5);
    let at=world+wide*(view.world_from_view[0].xyz*c.x+up*c.y*tall);
    out.position=view.clip_from_world*vec4<f32>(at,1.);
    out.high=v.normal.y;
    return out;
}

fn hash(p:vec2<f32>)->f32 {
    var q=fract(p*vec2<f32>(0.1031,0.1030));
    q+=dot(q,q.yx+33.33);
    return fract((q.x+q.y)*q.x);
}
fn noise(p:vec2<f32>)->f32 {
    let i=floor(p);
    let f=fract(p);
    let u=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2<f32>(1.,0.)),u.x),mix(hash(i+vec2<f32>(0.,1.)),hash(i+vec2<f32>(1.,1.)),u.x),u.y);
}
fn cloudy(p:vec2<f32>)->f32 {
    return 0.55*noise(p)+0.29*noise(p*2.1+7.3)+0.16*noise(p*4.3+19.1);
}

@fragment
fn fragment(in:Puff)->@location(0) vec4<f32> {
    let kind=in.own.x;
    let much=in.own.z;
    let own=in.own.w*61.7;
    let r=length(in.corner);
    if r>1.&&kind>0.5 { discard; }
    var falls=vec3<f32>(0.);
    for(var i=0u;i<lights.n_directional_lights;i=i+1u) {
        falls+=lights.directional_lights[i].color.rgb;
    }
    let day=clamp(falls/vec3<f32>(8650.,6980.,5450.),vec3<f32>(0.035,0.045,0.075),vec3<f32>(1.));
    var color=vec4<f32>(0.);
    if kind<0.5 {
        let t=globals.time;
        let up=in.corner.y*0.5+0.5;
        // It winds about on its way up, more and more.
        let sway=noise(vec2<f32>(own,1.6*up-1.9*t))-0.5+0.5*(noise(vec2<f32>(own+9.,4.2*up-3.7*t))-0.5);
        let x=in.corner.x+1.1*sway*up;
        // Round at the foot, and a point at the top.
        let girth=0.95*pow(up,0.42)*pow(max(1.-up,0.),0.85)+0.001;
        let body=clamp(1.-abs(x)/girth,0.,1.);
        // Torn by the air that rushes up.
        let n=cloudy(vec2<f32>(in.corner.x*2.6+own,3.1*up-3.4*t+own));
        let heat=body*1.25-(1.-n)*(0.30+1.05*up)-0.30*in.age;
        let a=smoothstep(0.,0.28,heat)*much;
        // Nearly white only deep in its heart; red where it is thin. The
        // heart is brighter than the screen can show: that is what blooms.
        var glow=mix(vec3<f32>(0.95,0.085,0.008),vec3<f32>(2.7,0.70,0.055),smoothstep(0.05,0.38,heat));
        glow=mix(glow,vec3<f32>(6.4,2.9,0.62),smoothstep(0.42,0.85,heat));
        color=vec4<f32>(glow*a,a*0.72);
    } else if kind<1.5 {
        let n=cloudy(in.corner*1.5+vec2<f32>(own,-own)+vec2<f32>(0.,-0.35*globals.time));
        let a=much*0.78*smoothstep(1.,0.30,r+0.75*(n-0.5))*smoothstep(0.,0.12,in.age)*pow(1.-in.age,1.3);
        let lit=0.5+0.5*clamp(in.corner.y+0.8*(n-0.5),-1.,1.);
        let soot=mix(vec3<f32>(0.035,0.032,0.030),vec3<f32>(0.24,0.235,0.23),in.age);
        // From below the fire still shines on it.
        let warm=vec3<f32>(0.50,0.15,0.03)*pow(1.-in.age,5.)*(1.-lit);
        color=vec4<f32>((soot*(0.45+0.9*lit)*day+warm)*a,a);
    } else if kind<2.5 {
        let n=cloudy(in.corner*1.7+vec2<f32>(own,own));
        let a=much*smoothstep(1.,0.2,r+0.8*(n-0.5))*smoothstep(0.,0.05,in.age)*pow(1.-in.age,1.7);
        let lit=0.55+0.45*clamp(in.corner.y+0.9*(n-0.5),-1.,1.);
        color=vec4<f32>(vec3<f32>(0.62,0.55,0.46)*(0.35+0.75*lit)*day*a,a);
    } else if kind<3.5 {
        let a=(1.-smoothstep(0.2,1.,r))*much*(0.6+0.4*sin(globals.time*11.+own));
        color=vec4<f32>(vec3<f32>(8.5,2.8,0.5)*a,a*0.2);
    } else {
        // Only light is added, and by day there is hardly any to be seen.
        let falls=max(exp(-3.6*r*r)-0.0273,0.);
        let live=0.86+0.14*sin(globals.time*8.3+own)*sin(globals.time*5.1+1.7*own);
        let dark=mix(1.,0.22,day.g);
        color=vec4<f32>(vec3<f32>(1.,0.33,0.065)*falls*live*dark*much,0.);
    }
#ifdef TONEMAP_IN_SHADER
    if color.a>0.001 {
        let plain=vec4<f32>(color.rgb/max(color.a,0.001),color.a);
        let mapped=tone_mapping(plain,view.color_grading);
        color=vec4<f32>(mapped.rgb*color.a,color.a);
    }
#endif
    return color;
}
"#;
