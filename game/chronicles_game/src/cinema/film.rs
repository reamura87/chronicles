//! One pass over the finished picture, below everything that is written on it:
//! light that spreads, colours that part into cool shade and warm light,
//! darker corners and a little grain. It costs one read of the screen and a
//! dozen of its small neighbours.
//!
//! In play it reads the depth of the picture as well: corners and the ground
//! under things lie in shade, the low sun throws shafts past whatever stands
//! before it, and light and shade part into warm and cool.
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
            binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice},
        view::{ViewDepthTexture, ViewTarget},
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
        /// The flash of a hit, how near the shot is, and how much of the
        /// shading and the colours of the day there is.
        pub mind: Vec4,
        /// Where the sun is in the picture, how strong its shafts are, and how
        /// low it stands.
        pub sun: Vec4,
        /// Half the width and height of what is a metre away, the near plane
        /// (0 if there is no depth to go by), and how light the day is.
        pub lens: Vec4,
        /// Where the eye is on the land and how much shade clouds throw, and
        /// which way right, up and ahead are.
        pub eye: Vec4,
        pub right: Vec4,
        pub up: Vec4,
        pub ahead: Vec4,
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

/// Tells the pass what this frame looks like.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn expose(
    mut commands: Commands,
    cinema: Res<Cinema>,
    blade: Res<Blade>,
    editor: Option<Res<studio::Editor>>,
    view: Res<viewpoint::View>,
    settings: Option<Res<settings::Settings>>,
    (day, weather): (Option<Res<daylight::Day>>, Option<Res<weather::Weather>>),
    control: Option<Res<direct::Control>>,
    mut cameras: Query<
        (
            Entity,
            &Camera,
            &Projection,
            &GlobalTransform,
            Option<&mut Exposure>,
        ),
        water_view::mirror::MainCamera,
    >,
) {
    let Ok((camera, lens, projection, eye, now)) = cameras.single_mut() else {
        return;
    };
    let plain = view.portrait() || editor.is_some_and(|e| e.open);
    // The studio has the same look, only quieter, so that a colour that is
    // chosen there is still told from its neighbour.
    let much = match (cinema.on, plain) {
        (false, _) => 0.,
        (true, true) => 0.55,
        (true, false) => 1.,
    };
    let buried = control.as_ref().is_some_and(|c| c.cave.is_some_and(|v| v.buried(c.point(eye.translation()))));
    let rich = match (&settings, plain) {
        (_, true) | (None, _) => 0.,
        (Some(s), _) => s.shader.strength(),
    };
    let flash = blade.struck.map_or(0., |t| (-t * 4.5).exp());
    let (light, cloud) = (
        day.as_ref().map_or(1., |d| d.light),
        weather.as_ref().map_or(0., |w| w.cloud()),
    );
    let mut sun = Vec4::ZERO;
    if let Some(day) = day.filter(|d| rich > 0. && !buried && d.sun.y > -0.08) {
        let at = lens.world_to_ndc(eye, eye.translation() + day.sun * 1000.);
        let ahead = eye.forward().dot(day.sun);
        if let Some(at) = at.filter(|_| ahead > 0.05) {
            let uv = Vec2::new(0.5 + 0.5 * at.x, 0.5 - 0.5 * at.y);
            let out = (uv - 0.5).abs().max_element() - 0.5;
            let near = (1. - out / 0.55).clamp(0., 1.);
            let low = 1. - (day.sun.y * 1.5).clamp(0., 1.);
            let much = near * (1. - 0.93 * cloud) * (0.45 + 0.55 * low);
            sun = uv.extend(rich * much * (1. - 0.4 * f32::from(u8::from(cinema.on)))).extend(low);
        }
    }
    let lens = match projection {
        Projection::Perspective(p) if rich > 0. => {
            let tall = (0.5 * p.fov).tan();
            let aspect = lens
                .physical_viewport_size()
                .map_or(p.aspect_ratio, |s| s.x as f32 / s.y.max(1) as f32);
            Vec4::new(tall * aspect, tall, p.near, light)
        }
        _ => Vec4::new(1., 1., 0., light),
    };
    // Clouds go over the land, not over what is under it.
    let shades = if buried { 0. } else { light * (1. - 0.8 * cloud) };
    let drift = weather.as_ref().map_or(Vec2::ZERO, |w| w.drift * 0.5 + w.time * Vec2::new(2.1, 0.9));
    let origin = control.as_ref().map_or(Vec2::ZERO, |c| c.origin.as_vec2());
    let at = eye.translation();
    let over = (origin + at.xz() - drift).rem_euclid(Vec2::splat(4096.));
    let to = Exposure {
        eye: Vec4::new(over.x, at.y, over.y, shades),
        right: eye.right().extend(0.),
        up: eye.up().extend(0.),
        ahead: eye.forward().extend(0.),
        look: Vec4::new(
            (cinema.clock % 512.) as f32,
            much,
            cinema.bars,
            0.020 * much,
        ),
        mind: Vec4::new(
            if plain { 0. } else { flash },
            f32::from(u8::from(cinema.close())),
            rich,
            cloud,
        ),
        sun,
        lens,
    };
    // Where there is nothing to show the pass is not there at all.
    let idle = much == 0. && rich == 0. && to.mind.x == 0. && cinema.bars < 0.001;
    match now {
        _ if idle => {
            if now.is_some() {
                commands.entity(camera).remove::<Exposure>();
            }
        }
        Some(mut now) => {
            now.set_if_neq(to);
        }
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
    /// Stands in where the picture has no depth.
    flat: TextureView,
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
                    texture_depth_2d(),
                ),
            ),
        );
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        });
        let flat = device
            .create_texture(&TextureDescriptor {
                label: Some("film flat"),
                size: Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Depth32Float,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&TextureViewDescriptor::default());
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
            flat,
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
        Option<&'static ViewDepthTexture>,
    );

    fn run(
        &self,
        _: &mut RenderGraphContext,
        context: &mut RenderContext,
        (target, _, index, depths): QueryItem<Self::ViewQuery>,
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
        // Not that of the prepass: people are not in it, and the shade of what
        // is behind them lay on them as if they were of glass.
        let whole = depths.filter(|d| {
            d.texture.sample_count() == 1
                && d.texture.usage().contains(TextureUsages::TEXTURE_BINDING)
        });
        let depth = whole.map_or(&bath.flat, |d| d.view());
        let write = target.post_process_write();
        let group = context.render_device().create_bind_group(
            "film",
            &bath.layout,
            &BindGroupEntries::sequential((write.source, &bath.sampler, told, depth)),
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
    sun:vec4<f32>,
    lens:vec4<f32>,
    eye:vec4<f32>,
    right:vec4<f32>,
    up:vec4<f32>,
    ahead:vec4<f32>,
}
@group(0) @binding(0) var screen:texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler:sampler;
@group(0) @binding(2) var<uniform> film:Exposure;
@group(0) @binding(3) var depths:texture_depth_2d;

// Soft patches of so many metres.
fn patches(p:vec2<f32>,wide:f32)->f32 {
    let q=p/wide;
    let i=floor(q);
    var f=q-i;
    f=f*f*f*(f*(f*6.-15.)+10.);
    // It repeats where the way of the clouds starts again.
    let n=4096./wide;
    let a=i-n*floor(i/n);
    let b=(i+1.)-n*floor((i+1.)/n);
    return mix(mix(dust(a),dust(vec2<f32>(b.x,a.y)),f.x),
        mix(dust(vec2<f32>(a.x,b.y)),dust(b),f.x),f.y);
}
const FAR:f32=2600.;
// Metres straight ahead; the sky is at FAR.
fn away(uv:vec2<f32>)->f32 {
    let size=vec2<f32>(textureDimensions(depths));
    let p=vec2<i32>(clamp(uv,vec2<f32>(0.),vec2<f32>(0.9999))*size);
    return min(film.lens.z/max(textureLoad(depths,p,0),0.0000001),FAR);
}
fn place(uv:vec2<f32>,z:f32)->vec3<f32> {
    return vec3<f32>((uv-0.5)*2.*film.lens.xy*z,z);
}
// How much of the light of the sky gets there, by what stands round it.
fn open_sky(uv:vec2<f32>,p:vec3<f32>,n:vec3<f32>,turn:f32)->f32 {
    var shut=0.;
    for (var i=0u;i<12u;i++) {
        // Corners of a hand's breadth, and what stands a few metres off.
        let wide=select(0.55,2.6,(i&1u)==1u);
        let a=turn+2.39996*f32(i);
        let r=wide*sqrt((f32(i)+0.7)/12.)/(2.*p.z);
        let off=min(r,0.09)*vec2<f32>(cos(a)/film.lens.x,sin(a)/film.lens.y);
        let q=uv+off;
        let v=place(q,away(q))-p;
        let d=length(v)+0.0001;
        shut+=max(dot(v,n)/d-0.13,0.)*(1.-smoothstep(0.45*wide,1.5*wide,d));
    }
    return 1.-min(shut/12.*3.4,0.90);
}

fn dust(p:vec2<f32>)->f32 {
    var q=fract(p.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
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
    let flash=film.mind.x;
    if in.uv.y<bars || in.uv.y>1.-bars {return vec4<f32>(0.,0.,0.,1.);}
    let q=in.uv-0.5;
    let uv=in.uv;
    let r2=dot(q,q);
    // A lens parts the colours toward its rim.
    let part=q*r2*0.0055*much;
    var c=vec3<f32>(seen(uv+part).r,seen(uv).g,seen(uv-part).b);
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
    let rich=film.mind.z;
    let dusky=dust(floor(in.uv*size)+vec2<f32>(17.,5.));
    if rich>0. && film.lens.z>0. {
        let z=away(uv);
        let p=place(uv,z);
        // A leaf's edge has no face of its own: there the slope is that of
        // the nearer neighbour.
        let s=1./size;
        let zx=vec2<f32>(away(uv+vec2<f32>(s.x,0.)),away(uv-vec2<f32>(s.x,0.)));
        let zy=vec2<f32>(away(uv+vec2<f32>(0.,s.y)),away(uv-vec2<f32>(0.,s.y)));
        var dx=place(uv+vec2<f32>(s.x,0.),zx.x)-p;
        if abs(zx.y-z)<abs(zx.x-z) {dx=p-place(uv-vec2<f32>(s.x,0.),zx.y);}
        var dy=place(uv+vec2<f32>(0.,s.y),zy.x)-p;
        if abs(zy.y-z)<abs(zy.x-z) {dy=p-place(uv-vec2<f32>(0.,s.y),zy.y);}
        var n=normalize(cross(dx,dy));
        n*=-sign(dot(n,p));
        if z<140. {
            let sees=open_sky(uv,p,n,6.2832*dusky);
            let bright=dot(c,vec3<f32>(0.30,0.59,0.11));
            // What the sun lies on keeps its light; the shade is bluish.
            let shade=(1.-sees)*rich*(1.-smoothstep(60.,140.,z))*(1.-0.45*smoothstep(0.35,0.85,bright));
            c*=mix(vec3<f32>(1.),vec3<f32>(0.08,0.11,0.18),shade);
        }
        if z<2000. && film.eye.w>0. {
            let v=p.x*film.right.xyz-p.y*film.up.xyz+z*film.ahead.xyz;
            let ground=film.eye.xz+v.xz;
            let n=0.68*patches(ground,128.)+0.32*patches(ground+37.,32.);
            let shade=smoothstep(0.50,0.70,n)*film.eye.w*rich*(1.-smoothstep(900.,2000.,z));
            c*=mix(vec3<f32>(1.045,1.03,1.),vec3<f32>(0.60,0.67,0.79),shade*0.85);
        }
        if film.sun.z>0.001 {
            let way=film.sun.xy-uv;
            var open=0.;
            for (var i=0u;i<14u;i++) {
                let q=uv+way*(f32(i)+dusky)/14.;
                let inside=all(q>vec2<f32>(0.)) && all(q<vec2<f32>(1.));
                open+=select(0.35,step(FAR-1.,away(q)),inside);
            }
            let far=length(way*vec2<f32>(aspect,1.));
            let ray=open/14.*film.sun.z*pow(max(1.-far/1.25,0.),2.)*select(1.,0.45,z>=FAR);
            let gold=mix(vec3<f32>(1.,0.93,0.78),vec3<f32>(1.,0.60,0.27),film.sun.w*0.85);
            c=1.-(1.-min(c,vec3<f32>(1.)))*(1.-gold*ray*0.40);
        }
    }
    // From here on as the eye measures it.
    var e=sqrt(max(c,vec3<f32>(0.)));
    if rich>0. {
        // The day's own colours. By night they stay cool and quiet.
        let day=film.lens.w;
        let k=rich*(1.-0.35*much);
        let l=dot(e,vec3<f32>(0.30,0.59,0.11));
        let s=e*e*(3.-2.*e);
        e=mix(e,s,k*(0.10+0.24*day));
        // The dark keeps what is in it.
        e+=k*0.022*(1.-day)*(1.-l)*vec3<f32>(0.7,0.85,1.2);
        let lit=smoothstep(0.24,0.78,l);
        let cool=mix(vec3<f32>(0.93,0.98,1.10),vec3<f32>(0.94,1.0,1.07),day);
        let warm=mix(vec3<f32>(1.0,0.995,1.0),vec3<f32>(1.055,1.012,0.925),day*(1.-0.6*film.mind.w));
        e*=mix(vec3<f32>(1.),mix(cool,warm,lit),k);
        // Dull colours gain more than those that are full already.
        let m=dot(e,vec3<f32>(0.30,0.59,0.11));
        let full=max(e.r,max(e.g,e.b))-min(e.r,min(e.g,e.b));
        e=mix(vec3<f32>(m),e,1.+k*(0.10+0.16*day)*(1.-smoothstep(0.1,0.55,full)));
        let rim=length(q*vec2<f32>(1.04,1.10));
        e*=1.-0.12*k*smoothstep(0.40,0.88,rim);
    }
    let level=dot(e,vec3<f32>(0.30,0.59,0.11));
    let curve=e*e*(3.-2.*e);
    e=mix(e,curve,0.30*much);
    let warm=smoothstep(0.22,0.80,level);
    e*=mix(vec3<f32>(1.),mix(vec3<f32>(0.925,1.005,1.055),vec3<f32>(1.045,1.004,0.935),warm),much);
    let grey=dot(e,vec3<f32>(0.30,0.59,0.11));
    e=mix(vec3<f32>(grey),e,1.+0.10*much);
    let out=length(q*vec2<f32>(1.04,1.10));
    e*=1.-0.34*much*smoothstep(0.30,0.86,out);
    e+=vec3<f32>(0.17,-0.07,-0.07)*flash*(0.08+smoothstep(0.22,0.80,out));
    let grain=dust(in.uv*size+fract(time*7.3)*vec2<f32>(531.,887.))-0.5;
    e+=grain*film.look.w*(1.-0.55*level);
    e=clamp(e,vec3<f32>(0.),vec3<f32>(1.));
    return vec4<f32>(e*e,1.);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposing_asks_for_nothing_twice() {
        IntoSystem::into_system(expose).initialize(&mut World::new());
    }
}
