//! One pass over the finished picture, below everything that is written on it:
//! light that spreads, colours that part into cool shade and warm light,
//! darker corners and a little grain. It costs one read of the screen and a
//! dozen of its small neighbours.
//!
//! After a killing the same pass takes the colour out of the world, lets red
//! creep in from its edges with every heartbeat, and doubles what is seen.
use super::*;
use bevy::{
    core_pipeline::{
        core_3d::graph::{Core3d, Node3d},
        fullscreen_vertex_shader::fullscreen_shader_vertex_state,
    },
    ecs::query::QueryItem,
    render::{
        RenderApp,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_graph::{
            NodeRunError, RenderGraphApp, RenderGraphContext, RenderLabel, ViewNode, ViewNodeRunner,
        },
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice},
        view::ViewTarget,
    },
};

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("3f0a7c1e-52d4-4c0b-9a86-7e1d5b2c9f44");

pub use told::Exposure;

mod told {
    // `ShaderType` writes functions nobody calls.
    #![allow(dead_code)]
    use super::*;

    /// What the pass is told, on the camera it is for.
    #[derive(Component, Clone, Copy, Default, ExtractComponent, ShaderType, PartialEq, Debug)]
    pub struct Exposure {
        /// Seconds, how much of the look there is, the black above and below, and
        /// the grain.
        pub look: Vec4,
        /// Horror, the heartbeat, the flash of a hit, and how near the shot is.
        pub mind: Vec4,
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct Develop;

pub struct Film;

impl Plugin for Film {
    fn build(&self, app: &mut App) {
        app.world_mut().resource_mut::<Assets<Shader>>().insert(
            SHADER.id(),
            Shader::from_wgsl(SOURCE, "chronicles_film.wgsl"),
        );
        app.add_plugins((
            ExtractComponentPlugin::<Exposure>::default(),
            UniformComponentPlugin::<Exposure>::default(),
        ));
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .add_render_graph_node::<ViewNodeRunner<Developer>>(Core3d, Develop)
            .add_render_graph_edges(
                Core3d,
                (
                    Node3d::Tonemapping,
                    Develop,
                    Node3d::EndMainPassPostProcessing,
                ),
            );
    }

    fn finish(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.init_resource::<Bath>();
        }
    }
}

/// How beside themselves somebody is so long after a killing.
pub fn horror(t: f32) -> f32 {
    soft(t / 0.8) * (1. - soft((t - 15.) / (talk::blade::HAUNTS - 16.)))
}

/// How many times their heart has beaten by then.
pub fn beats(t: f32) -> f32 {
    1.85 * t - 0.011 * t * t
}

/// The heartbeat they hear and see, two thumps each time, slower by and by.
pub fn beat(t: f32) -> f32 {
    let beats = beats(t);
    let thump = |x: f32| (-9. * x.rem_euclid(1.)).exp();
    (thump(beats) + 0.62 * thump(beats - 0.27)).min(1.)
}

/// Tells the pass what this frame looks like.
pub(super) fn expose(
    mut commands: Commands,
    cinema: Res<Cinema>,
    blade: Res<Blade>,
    editor: Option<Res<studio::Editor>>,
    view: Res<viewpoint::View>,
    mut cameras: Query<(Entity, Option<&mut Exposure>), water_view::mirror::MainCamera>,
) {
    let Ok((camera, now)) = cameras.single_mut() else {
        return;
    };
    let plain = view.portrait() || editor.is_some_and(|e| e.open);
    let haunted = blade.haunted.filter(|_| !plain);
    // The studio has the same look, only quieter, so that a colour that is
    // chosen there is still told from its neighbour.
    let much = match (cinema.on, plain) {
        (false, _) => 0.,
        (true, true) => 0.55,
        (true, false) => 1.,
    };
    let flash = blade.struck.map_or(0., |t| (-t * 4.5).exp());
    let to = Exposure {
        look: Vec4::new(
            (cinema.clock % 512.) as f32,
            much,
            cinema.bars,
            0.020 * much,
        ),
        mind: Vec4::new(
            haunted.map_or(0., horror),
            haunted.map_or(0., beat),
            if plain { 0. } else { flash },
            f32::from(u8::from(cinema.close())),
        ),
    };
    // Where there is nothing to show the pass is not there at all.
    let idle = much == 0. && to.mind.xyz() == Vec3::ZERO && cinema.bars < 0.001;
    match now {
        _ if idle => {
            if now.is_some() {
                commands.entity(camera).remove::<Exposure>();
            }
        }
        Some(mut now) => *now = to,
        None => {
            commands.entity(camera).insert(to);
        }
    }
}

#[derive(Resource)]
struct Bath {
    layout: BindGroupLayout,
    sampler: Sampler,
    pipeline: CachedRenderPipelineId,
}

impl FromWorld for Bath {
    fn from_world(world: &mut World) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = device.create_bind_group_layout(
            "film",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    uniform_buffer::<Exposure>(true),
                ),
            ),
        );
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        });
        let pipeline =
            world
                .resource_mut::<PipelineCache>()
                .queue_render_pipeline(RenderPipelineDescriptor {
                    label: Some("film".into()),
                    layout: vec![layout.clone()],
                    vertex: fullscreen_shader_vertex_state(),
                    fragment: Some(FragmentState {
                        shader: SHADER,
                        shader_defs: vec![],
                        entry_point: "fragment".into(),
                        targets: vec![Some(ColorTargetState {
                            format: ViewTarget::TEXTURE_FORMAT_HDR,
                            blend: None,
                            write_mask: ColorWrites::ALL,
                        })],
                    }),
                    primitive: default(),
                    depth_stencil: None,
                    multisample: default(),
                    push_constant_ranges: vec![],
                    zero_initialize_workgroup_memory: false,
                });
        Self {
            layout,
            sampler,
            pipeline,
        }
    }
}

#[derive(Default)]
struct Developer;

impl ViewNode for Developer {
    type ViewQuery = (
        &'static ViewTarget,
        &'static Exposure,
        &'static DynamicUniformIndex<Exposure>,
    );

    fn run(
        &self,
        _: &mut RenderGraphContext,
        context: &mut RenderContext,
        (target, _, index): QueryItem<Self::ViewQuery>,
        world: &World,
    ) -> Result<(), NodeRunError> {
        let bath = world.resource::<Bath>();
        let cache = world.resource::<PipelineCache>();
        let uniforms = world.resource::<ComponentUniforms<Exposure>>();
        let (Some(pipeline), Some(told)) = (
            cache.get_render_pipeline(bath.pipeline),
            uniforms.uniforms().binding(),
        ) else {
            return Ok(());
        };
        let write = target.post_process_write();
        let group = context.render_device().create_bind_group(
            "film",
            &bath.layout,
            &BindGroupEntries::sequential((write.source, &bath.sampler, told)),
        );
        let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("film"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: write.destination,
                resolve_target: None,
                ops: Operations::default(),
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[index.index()]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

pub(super) const SOURCE: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct Exposure {
    look:vec4<f32>,
    mind:vec4<f32>,
}
@group(0) @binding(0) var screen:texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler:sampler;
@group(0) @binding(2) var<uniform> film:Exposure;

fn dust(p:vec2<f32>)->f32 {
    var q=fract(p.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
fn cloudy(p:vec2<f32>)->f32 {
    let i=floor(p);
    let f=fract(p);
    let u=f*f*(3.-2.*f);
    return mix(mix(dust(i),dust(i+vec2<f32>(1.,0.)),u.x),
        mix(dust(i+vec2<f32>(0.,1.)),dust(i+vec2<f32>(1.,1.)),u.x),u.y);
}
fn seen(uv:vec2<f32>)->vec3<f32> {
    return textureSampleLevel(screen,smooth_sampler,uv,0.).rgb;
}

@fragment
fn fragment(in:FullscreenVertexOutput)->@location(0) vec4<f32> {
    let size=vec2<f32>(textureDimensions(screen));
    let aspect=size.x/size.y;
    let time=film.look.x;
    let much=film.look.y;
    let bars=film.look.z;
    let horror=film.mind.x;
    let beat=film.mind.y;
    let flash=film.mind.z;
    if in.uv.y<bars || in.uv.y>1.-bars {return vec4<f32>(0.,0.,0.,1.);}
    var q=in.uv-0.5;
    // The world breathes with the blood in their ears.
    let warp=vec2<f32>(sin(q.y*8.+time*1.1)+0.5*sin(q.y*19.-time*0.7),cos(q.x*7.-time*0.9));
    let uv=0.5+q*(1.-0.022*horror*(0.4+beat)-0.012*flash)+0.0032*horror*warp;
    let r2=dot(q,q);
    // A lens parts the colours toward its rim.
    let part=q*r2*(0.0055*much+0.034*horror*(0.45+beat)+0.09*flash);
    var c=vec3<f32>(seen(uv+part).r,seen(uv).g,seen(uv-part).b);
    if horror>0.01 {
        // Seen double, and never quite in the same place.
        let off=vec2<f32>(0.011*sin(time*0.83),0.006*cos(time*0.61))*horror*(0.6+0.8*beat);
        c=mix(c,seen(uv+off),0.34*horror);
    }
    if much>0. {
        // Light that is brighter than the film can hold spreads.
        var glow=vec3<f32>(0.);
        let turn=6.2832*dust(floor(in.uv*size*0.5));
        for (var i=0u;i<12u;i++) {
            let a=turn+2.39996*f32(i);
            let r=0.0045+0.0235*sqrt((f32(i)+0.5)/12.);
            let s=seen(uv+r*vec2<f32>(cos(a)/aspect,sin(a)));
            let level=dot(s,vec3<f32>(0.30,0.59,0.11));
            glow+=s*smoothstep(0.36,0.92,level);
        }
        c+=glow/12.*vec3<f32>(0.34,0.29,0.22)*much;
    }
    // From here on as the eye measures it.
    var e=sqrt(max(c,vec3<f32>(0.)));
    let level=dot(e,vec3<f32>(0.30,0.59,0.11));
    let curve=e*e*(3.-2.*e);
    e=mix(e,curve,0.30*much+0.30*horror);
    let warm=smoothstep(0.22,0.80,level);
    e*=mix(vec3<f32>(1.),mix(vec3<f32>(0.925,1.005,1.055),vec3<f32>(1.045,1.004,0.935),warm),much*(1.-horror));
    let grey=dot(e,vec3<f32>(0.30,0.59,0.11));
    e=mix(vec3<f32>(grey),e,1.+0.10*much*(1.-horror));
    // Afterwards the colour has gone out of everything but the red.
    let red=clamp((e.r-max(e.g,e.b))*3.4,0.,1.);
    e=mix(e,vec3<f32>(grey)*vec3<f32>(1.02,0.955,0.965),horror*(0.86-0.80*red));
    let out=length(q*vec2<f32>(1.04,1.10));
    e*=1.-(0.34*much+0.30*horror)*smoothstep(0.30,0.86,out);
    if horror>0.01 {
        // Red creeps in along what looks like veins.
        let p=vec2<f32>(q.x*aspect,q.y)*7.;
        let bend=vec2<f32>(cloudy(p*0.9+3.),cloudy(p*0.9+17.));
        let lines=1.-abs(2.*cloudy(p*1.7+3.2*bend)-1.);
        let fine=1.-abs(2.*cloudy(p*4.1+2.6*bend+9.)-1.);
        let veins=smoothstep(0.86,1.,lines)+0.55*smoothstep(0.88,1.,fine);
        let edge=smoothstep(0.40-0.05*beat,0.80,out)*horror;
        e=mix(e,vec3<f32>(0.20,0.008,0.012),edge*(0.52+0.30*beat));
        e=mix(e,vec3<f32>(0.30,0.010,0.015),clamp(veins,0.,1.)*edge*(0.45+0.4*beat));
    }
    e+=vec3<f32>(0.17,-0.07,-0.07)*flash*(0.08+smoothstep(0.22,0.80,out));
    let grain=dust(in.uv*size+fract(time*7.3)*vec2<f32>(531.,887.))-0.5;
    e+=grain*(film.look.w+0.045*horror)*(1.-0.55*level);
    e=clamp(e,vec3<f32>(0.),vec3<f32>(1.));
    return vec4<f32>(e*e,1.);
}
"#;
