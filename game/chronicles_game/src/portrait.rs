//! Close-up skin, eye and strand shading. All instances reuse the existing
//! character atlases and the regular Bevy skinned vertex shader.
use crate::surface::{ATLAS, Surface};
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::{
        mesh::MeshVertexBufferLayoutRef,
        render_resource::{
            AsBindGroup, BlendState, RenderPipelineDescriptor, ShaderRef,
            SpecializedMeshPipelineError,
        },
    },
};

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("210cc20f-8f6c-4510-a507-ea51c3f0405b");
pub type Portrait = ExtendedMaterial<StandardMaterial, Detail>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Detail {
    #[uniform(100)]
    atlas: Vec4,
    #[uniform(101)]
    skin: Vec4,
    /// [`Living`], row by row.
    #[uniform(102)]
    living: [Vec4; 10],
}

impl Detail {
    /// Shows on this skin what goes on in the one who has it.
    pub fn live(&mut self, now: &Living) {
        let [a, b, c, d] = now.way;
        let ([e, f], [g, h]) = (now.drops, now.wet);
        self.living = [a, b, c, d, e, f, g, h, now.tone, now.lines];
    }
}

/// What somebody's own body does to their skin for a while: the water that
/// runs down it and the colour that comes and goes. Heights and widths are in
/// millimetres on the face at rest, seen from the front, from between the
/// eyes; `[0]` is the right cheek. All zero is plain skin and costs nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Living {
    /// How far from the middle a tear runs, at eight heights 14 mm apart from
    /// the lid down, in two rows for each cheek.
    pub way: [Vec4; 4],
    /// Two drops on each cheek: the height and the size of each.
    pub drops: [Vec4; 2],
    /// The wet they leave: how much, and down to where.
    pub wet: [Vec4; 2],
    /// Eyes and nose red with tears, pallor, tiredness round the eyes, and
    /// whether there is any water to draw.
    pub tone: Vec4,
    /// Creases: those the years draw everywhere, those of a raised brow, of a
    /// frown, and of a smile. An expression folds a young face too, and what
    /// it folds most often stays.
    pub lines: Vec4,
}

impl MaterialExtension for Detail {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        pipeline: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The brow triangles follow the skin in the same index buffer.
        // Blend their fringe over the lit forehead. Lashes and locks retain
        // their separate mask phase and depth writes.
        if let Some(fragment) = &mut pipeline.fragment
            && let Some(Some(target)) = fragment.targets.first_mut()
        {
            target.blend = Some(BlendState::ALPHA_BLENDING);
        }
        Ok(())
    }
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        SHADER.id(),
        Shader::from_wgsl(SOURCE, "chronicles_portrait.wgsl"),
    );
}

pub fn material(shared: &StandardMaterial, hair: bool) -> Portrait {
    let mut base = shared.clone();
    if hair {
        base.alpha_mode = AlphaMode::Mask(0.5);
        base.reflectance = 0.34;
    }
    Portrait {
        base,
        extension: Detail {
            atlas: ATLAS.extend(if hair { 1. } else { 0. }),
            skin: Vec4::new(
                Surface::Complexion as usize as f32,
                Surface::SmoothFace as usize as f32,
                Surface::Skin as usize as f32,
                Surface::Smooth as usize as f32,
            ),
            living: default(),
        },
    }
}

pub fn eyes(shared: &StandardMaterial) -> Portrait {
    let mut eye = material(shared, false);
    eye.base.alpha_mode = AlphaMode::Mask(0.01);
    eye.base.reflectance = 0.045;
    eye.extension.atlas.w = 2.;
    eye.extension.skin = Vec4::new(
        Surface::Glass as usize as f32,
        Surface::Skin as usize as f32,
        0.,
        0.,
    );
    eye
}

const SOURCE: &str = r#"
#import bevy_pbr::{
    forward_io::{VertexOutput,FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::{view,lights,fog},
    mesh_view_types, shadows,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}
@group(2) @binding(100) var<uniform> atlas:vec4<f32>;
@group(2) @binding(101) var<uniform> skin:vec4<f32>;

struct Living {
    way:array<vec4<f32>,4>,
    drops:array<vec4<f32>,2>,
    wet:array<vec4<f32>,2>,
    tone:vec4<f32>,
    lines:vec4<f32>,
}
@group(2) @binding(102) var<uniform> living:Living;

// The way of a tear down cheek k at height y: how far from the middle it is
// there, and how that changes with the height.
fn node(k:u32,j:i32)->f32 {
    let i=u32(clamp(j,0,7));
    return living.way[k*2u+i/4u][i%4u];
}
fn course(k:u32,y:f32)->vec2<f32> {
    let t=clamp((-4.-y)/14.,0.,6.999);
    let j=i32(t);
    let f=t-f32(j);
    let a=node(k,j-1);
    let b=node(k,j);
    let c=node(k,j+1);
    let d=node(k,j+2);
    let u=2.*a-5.*b+4.*c-d;
    let v=3.*(b-c)+d-a;
    let x=b+0.5*f*(c-a+f*(u+f*v));
    let slope=0.5*(c-a)+f*(u+1.5*f*v);
    // The fine relief of the skin lets no drop run quite straight.
    let own=f32(k)*2.3;
    return vec2<f32>(x+0.30*sin(y*0.37+own)+0.07*sin(y*1.13+own),
        -slope/14.+0.11*cos(y*0.37+own)+0.08*cos(y*1.13+own));
}

struct Water {
    slope:vec2<f32>,
    cover:f32,
    // Light is gathered at the foot of a drop and missing at its head.
    lens:f32,
    shade:f32,
}
// Tears on the point p of the face, where a pixel is `grain` wide.
fn water(p:vec2<f32>,grain:f32)->Water {
    var w=Water(vec2<f32>(0.),0.,0.,0.);
    let k=select(0u,1u,p.x>0.);
    let c=course(k,p.y);
    let lean=1./sqrt(1.+c.y*c.y);
    let d=(abs(p.x)-c.x)*lean;
    if abs(d)>max(6.,3.*grain) {return w;}
    let across=vec2<f32>(select(-1.,1.,p.x>0.),-c.y)*lean;
    let below=1.-smoothstep(-5.2,-3.4,p.y);
    // What has run here lies flat, and spreads as it dries.
    let film=living.wet[k];
    let ripple=sin(p.y*0.29+f32(k)*1.7)+0.6*sin(p.y*0.71+2.);
    let width=(1.05+0.20*ripple)*(1.45-0.45*film.x);
    let shown=max(width,0.7*grain);
    let s=1.-d*d/(shown*shown);
    if s>0. {
        let much=film.x*below*smoothstep(film.y-2.5,film.y+1.5,p.y);
        w.slope=across*(-0.84*width*much*s*d/(shown*shown));
        w.cover=0.75*much*smoothstep(0.,0.45,s)*width/shown;
    }
    for (var j=0u;j<2u;j++) {
        let size=living.drops[k][2u*j+1u];
        if size<=0. {continue;}
        let e=p.y-living.drops[k][2u*j];
        let body=max(size,0.8*grain);
        let long=body*select(2.7,1.15,e<0.);
        let q=d*d/(body*body)+e*e/(long*long);
        let part=below*size/body;
        if q<1. {
            let bulge=1.92*size*(1.-q)*part;
            w.slope-=bulge*(across*d/(body*body)+vec2<f32>(0.,e/(long*long)));
            let there=smoothstep(0.,0.35,1.-q)*part;
            w.cover=max(w.cover,there);
            w.lens-=there*e/long;
        } else if e<0. && q<2.6 {
            w.shade=max(w.shade,(2.6-q)/1.6*part);
        }
    }
    return w;
}

// Colour that comes and goes in a face: sore eyes and nose, the hollows under
// tired eyes, and pallor.
fn complexion(rgb:vec3<f32>,p:vec2<f32>,front:f32)->vec3<f32> {
    let x=abs(p.x);
    let ring=exp(-pow((x-31.)/18.,2.)-pow((p.y+3.)/10.,2.));
    let nose=exp(-pow(x/13.,2.)-pow((p.y+38.)/11.,2.));
    let cheek=exp(-pow((x-34.)/17.,2.)-pow((p.y+28.)/15.,2.));
    // The lids themselves are the sorest.
    let lids=exp(-pow((x-31.)/15.,2.)-pow(p.y/4.6,2.));
    let red=living.tone.x*front*(0.46*ring+0.42*lids+0.72*nose+0.14*cheek);
    var c=rgb*(vec3<f32>(1.)-vec3<f32>(0.03,0.31,0.25)*red);
    let t=x-28.;
    let hollow=exp(-pow(t/11.5,2.)-pow((p.y+12.-0.016*t*t)/4.6,2.));
    c*=vec3<f32>(1.)-vec3<f32>(0.25,0.33,0.23)*living.tone.z*front*(hollow+0.25*ring);
    let grey=dot(c,vec3<f32>(0.34,0.52,0.14));
    return mix(c,grey*vec3<f32>(1.19,1.04,0.93),0.54*living.tone.y);
}

// Creases: the slope of the skin per millimetre, how deep it lies, and how
// much of a spot of age there is.
struct Folds {
    slope:vec2<f32>,
    depth:f32,
    spot:f32,
}
// Adds a furrow that is `d` millimetres beside the point, across `way`, of
// half width `w` and depth `a`.
fn furrow(f:ptr<function,Folds>,d:f32,way:vec2<f32>,w:f32,a:f32,grain:f32) {
    if a<0.004 {return;}
    let shown=max(w,0.9*grain);
    let t=d/shown;
    if abs(t)>2.6 {return;}
    let g=exp(-t*t)*a*w/shown;
    (*f).slope+=way*(2.*t*g/shown);
    (*f).depth+=g;
}
fn folds(p:vec2<f32>,grain:f32)->Folds {
    var f=Folds(vec2<f32>(0.),0.,0.);
    let x=abs(p.x);
    let side=select(-1.,1.,p.x>0.);
    let old=living.lines.x;
    // The two halves of a face are never quite the same.
    let own=select(0.,1.9,p.x>0.);
    // Across the forehead, along the brows.
    if p.y>26. && p.y<68. && x<52. {
        let arch=2.6*cos(x/21.)+0.7*sin(p.x*0.23+own)+0.35*sin(p.x*0.71);
        let q=(p.y-34.5-arch)/8.2;
        let k=clamp(round(q),0.,3.);
        let broken=0.62+0.38*sin(p.x*0.115+k*2.3+0.7);
        let reach=1.-smoothstep(26.,50.-3.*k,x);
        let way=normalize(vec2<f32>(0.124*side*sin(x/21.),1.));
        furrow(&f,(q-k)*8.2,way,1.15,0.42*living.lines.y*broken*reach,grain);
    }
    // Between the brows, and across the root of the nose.
    if x<14. && p.y>-4. && p.y<38. {
        let frown=living.lines.z;
        let up=exp(-pow((p.y-20.)/8.5,2.));
        let lean=0.10;
        let d=(x-4.9-lean*(p.y-18.)-0.4*side)*0.995;
        furrow(&f,d,vec2<f32>(side,-lean),1.0,0.46*frown*up*(1.+0.25*side),grain);
        let across=exp(-pow(x/7.5,2.));
        furrow(&f,p.y-5.5-0.02*x*x,vec2<f32>(0.,1.),0.9,0.30*frown*across,grain);
    }
    // From the outer corner of the eye, and under it.
    let smile=living.lines.w;
    if x>40. && x<72. && abs(p.y)<26. {
        let away=vec2<f32>(x-41.,p.y-0.5);
        let r=length(away);
        let angle=atan2(away.y,away.x);
        let q=(angle+0.62+0.05*sin(r*0.4+own))/0.36;
        let k=clamp(round(q),0.,3.);
        let reach=smoothstep(6.,10.,r)*(1.-smoothstep(15.+2.*sin(k*2.1+own),25.,r));
        let ray=vec2<f32>(-sin(angle)*side,cos(angle));
        furrow(&f,(q-k)*0.36*r,ray,0.75,0.26*smile*reach,grain);
    }
    if x>12. && x<50. && p.y<-7. && p.y>-24. {
        let t=x-30.;
        let q=(-p.y-11.5+0.016*t*t)/3.4;
        let k=clamp(round(q),0.,2.);
        let reach=exp(-pow(t/13.,2.));
        furrow(&f,(q-k)*3.4,vec2<f32>(0.,-1.),0.7,(0.20*old+0.09*smile)*reach,grain);
    }
    // From the wing of the nose round the corner of the mouth.
    if x>10. && x<44. && p.y<-34. && p.y>-98. {
        let t=clamp((-38.-p.y)/35.,-0.1,1.1);
        let line=16.5+15.5*pow(max(t,0.),1.2)+0.35*sin(p.y*0.31+own);
        let slope=-0.53*sqrt(max(t,0.02));
        let lean=1./sqrt(1.+slope*slope);
        let reach=smoothstep(-0.08,0.12,t)*(1.-smoothstep(0.82,1.08,t));
        furrow(&f,(x-line)*lean,vec2<f32>(side,-slope)*lean,1.7,0.80*smile*reach,grain);
        // And down from there.
        let low=28.5+0.20*(-76.-p.y)+0.3*sin(p.y*0.4+own);
        let there=smoothstep(-75.,-79.,p.y)*(1.-smoothstep(-88.,-96.,p.y));
        furrow(&f,x-low,vec2<f32>(side,0.2),1.2,0.52*old*there,grain);
    }
    if old>0. {
        // Drawn in round the lips.
        let above=smoothstep(-51.,-55.,p.y)*(1.-smoothstep(-59.,-63.,p.y));
        let below=smoothstep(-73.,-77.,p.y)*(1.-smoothstep(-81.,-86.,p.y));
        if x<24. && above+below>0. {
            let q=(p.x+0.05*p.x*(-67.-p.y)*0.2+0.5*sin(p.y*0.5+p.x))/3.3;
            let k=round(q);
            let much=0.55+0.45*sin(k*4.1+1.);
            furrow(&f,(q-k)*3.3,vec2<f32>(1.,0.),0.6,
                0.20*old*old*(above+0.5*below)*much*(1.-smoothstep(15.,23.,x)),grain);
        }
        // Rings round the neck.
        if p.y<-106. && p.y>-160. {
            let q=(-p.y-117.+0.005*p.x*p.x+0.8*sin(p.x*0.11))/12.5;
            let k=clamp(round(q),0.,2.);
            furrow(&f,(q-k)*12.5,vec2<f32>(0.,-1.),1.5,0.50*old*(0.7+0.3*sin(p.x*0.09+k*2.)),grain);
        }
        // Everywhere fine lines, as in paper that was crumpled, and spots.
        if grain<0.9 && p.y>-150. {
            let bent=p+1.6*sin(p.yx*0.31+vec2<f32>(own,1.7));
            let a=dot(bent,vec2<f32>(0.86,0.51))*1.45;
            let b=dot(bent,vec2<f32>(-0.42,0.91))*1.15;
            let there=(1.-smoothstep(0.35,0.9,grain))*0.055*old*smoothstep(8.,24.,x+0.3*abs(p.y+20.));
            f.slope+=there*(cos(a)*vec2<f32>(0.86,0.51)+cos(b)*vec2<f32>(-0.42,0.91));
        }
        let cell=p/9.5+0.35*sin(p.yx*0.13);
        let home=floor(cell);
        let rnd=fract(sin(vec2<f32>(dot(home,vec2<f32>(127.1,311.7)),dot(home,vec2<f32>(269.5,183.3))))*43758.547);
        let off=fract(cell)-0.3-0.4*rnd;
        let size=0.07+0.13*rnd.x*rnd.y;
        f.spot=smoothstep(0.62,0.80,rnd.y)*smoothstep(size*1.5,size*0.6,length(off))*smoothstep(0.35,1.,old);
    }
    return f;
}

// Reconstruct the tapered fibres continuously instead of magnifying the
// 128 texels of the shadow mask. Split the ends into slightly curved tips.
fn coverage(uv:vec2<f32>) -> f32 {
    let tile=floor(uv.x*4.);
    let v=uv.y;
    let side=fract(uv.x*4.)*2.-1.+sin(v*4.8+tile)*0.035*v;
    let lane=side*(2.33+tile*0.24);
    let k=round(lane);
    let stagger=0.028*sin(k*7.14+tile)*min(abs(k),1.);
    let strand=2.*abs(lane-k);
    // The last fibres peel off the sides at different lengths.
    let split=smoothstep(0.71,0.88,v)*smoothstep(0.16,0.77,strand);
    let fine=sin(lane*21.+tile+v*(3.4+k));
    let end=0.981-0.145*side*side-strand*(0.106+0.036*strand)+stagger
        +0.024*split*fine;
    let edge=min((0.972-abs(side))*0.55,end-v);
    let aa=max(0.009,0.96*fwidth(edge));
    return smoothstep(-aa,aa,edge)*(1.-0.66*smoothstep(0.90,0.99,v));
}

// Stable jitter, eccentricity and strength for a pore in neutral-pose UVs.
// The vector is the slope of a small depression, z its optical depth.
fn pore_field(p:vec2<f32>) -> vec3<f32> {
    let cell=floor(p);
    var seed=fract(cell.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    seed+=dot(seed,seed.yxz+33.33);
    let rnd=fract((seed.xxy+seed.yzz)*seed.zyx);
    let d=(fract(p)-0.5-(rnd.xy-0.5)*0.64)*vec2<f32>(1.04,0.98);
    let g=exp2(-dot(d,d)*(75.+77.*rnd.z))*(0.43+0.57*rnd.z);
    return vec3<f32>(-d*12.*g,g);
}

// A crease meanders along the lip, with different lengths and slopes per
// channel. Coordinates are millimetres on the unposed face, so the lines
// stretch with the skin. Return lateral slope and depth for the same pit.
fn lip_lines(p:vec2<f32>, footprint:f32) -> vec2<f32> {
    let lane=p.x*(0.86-0.006*p.y)+0.11*sin(p.y*0.94+p.x*1.23);
    let id=floor(lane);
    let seed=fract(vec3<f32>(id,id+5.1,id-1.3)*vec3<f32>(0.7231,0.4532,0.3247));
    let rnd=fract((seed.xxy+seed.yzz)*(seed.zyx+16.93));
    let centre=0.34+0.32*rnd.x+0.07*sin(p.y*1.58+6.28*rnd.y);
    let radius=0.062+0.072*rnd.y;
    let width=sqrt(radius*radius+0.23*footprint*footprint);
    let d=(fract(lane)-centre)/width;
    let reach=p.y*(0.105+0.12*rnd.z)+rnd.x-0.48;
    let groove=exp2(-1.63*d*d-reach*reach)*(0.37+0.63*rnd.z)*radius/width;
    return vec2<f32>(-2.8*d*groove,groove);
}

// The curved film reflects the scene's sky gradient and actual lights.
// Work in world space, independently of the rotating iris texture.
fn film_light(n:vec3<f32>,v:vec3<f32>,position:vec4<f32>,height:f32) -> vec3<f32> {
    let ray=reflect(-v,n);
    let facing=clamp(dot(n,v),0.,1.);
    let sky=lights.ambient_color.rgb*view.exposure;
    let horizon=fog.base_color.rgb;
    let skyBand=smoothstep(-0.18,0.44,ray.y);
    let fresnel=0.009+0.035*pow(1.-facing,4.);
    let horizonBand=1.-smoothstep(0.,0.19,abs(ray.y-0.095));
    var reflection=sky*(0.006+0.085*skyBand)+horizon*fresnel*(skyBand+0.32*horizonBand);
    // A concave meniscus reflects the sky as a fine broken line. Filter
    // the line over the pixel footprint when the eye becomes small.
    let aa=max(0.009,fwidth(height));
    let pool=0.094+0.008*sin(17.*ray.x+ray.y);
    let width=0.017+0.5*aa;
    let d=(height-pool)/width;
    let band=exp2(-d*d)*0.017/width;
    let water=band*(0.27+0.73*smoothstep(0.42,0.96,facing));
    reflection+=water*(sky*0.96+horizon*0.17);
    for (var i=0u; i<lights.n_directional_lights; i++) {
        let light=&lights.directional_lights[i];
        let l=(*light).direction_to_light;
        let spread=max(0.,1.-dot(ray,l));
        let glint=exp2(-spread*210.)+0.025*exp2(-spread*24.);
        // The pool curves upward against the eyelid, so it still catches
        // overhead light where the globe itself is facing the ground.
        var intensity=glint*smoothstep(0.,0.45,dot(n,l));
        if water>0.001 {
            intensity+=0.36*water*exp2(-9.*abs(ray.x-l.x))*max(0.,l.y+0.32);
        }
        if intensity>0.0001 {
            var visibility=1.;
            if ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT)!=0u {
                visibility=shadows::fetch_directional_shadow(i,position,n,(view.view_from_world*position).z);
            }
            reflection+=(*light).color.rgb*(view.exposure*intensity*visibility);
        }
    }
    return reflection;
}

@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var pbr=pbr_input_from_standard_material(in,front);
    let strip=floor(in.uv.y*atlas.z);
    let uv=vec2<f32>((in.uv.x*atlas.x-0.5)/(atlas.x-1.),
                     (fract(in.uv.y*atlas.z)*atlas.y-1.5)/(atlas.y-3.));
    var alpha=1.;
    var softness=0.;
    var tear=Water(vec2<f32>(0.),0.,0.,0.);
    var film=pbr;
    var reflection=vec3<f32>(0.);
    if atlas.w>1.5 {
        if strip==skin.x {
            // Lash ribbons have a little spare width for analytic coverage.
            let edge=min(uv.x,1.-uv.x)-0.075-0.14*uv.y*uv.y;
            let aa=max(0.08,0.58*fwidth(uv.x));
            alpha=smoothstep(-aa,aa,edge)*(1.-smoothstep(0.69,1.,uv.y));
            pbr.material.perceptual_roughness=0.49;
            if alpha<0.012 {discard;}
        } else if strip!=skin.y {
            reflection=film_light(pbr.N,pbr.V,in.world_position,in.color.a);
            // Pigment is below the steeper optical surface of the clear film.
            pbr.N=normalize(mix(pbr.N,pbr.V,0.54));
        }
    } else if atlas.w>0.5 {
        alpha=coverage(uv);
        // A narrow secondary glint is only visible at close range.
        let phase=uv.x*328.+0.21*sin(uv.y*6.4+uv.x*8.);
        let fibre=(1.-smoothstep(0.18,0.47,fwidth(phase)))*cos(6.283185*phase);
        pbr.material.base_color*=vec4<f32>(vec3<f32>(1.+0.085*fibre),1.);
        pbr.material.perceptual_roughness+=0.019*fibre;
        if alpha<0.012 {discard;}
    } else {
        let face=strip==skin.x || (strip>=skin.y && strip<skin.y+4.);
        let body=strip==skin.z || (strip>=skin.w && strip<skin.w+4.);
        let footprint=fwidth(uv);
        if strip==1. {
            // The projected brow bed uses vertex RGB for the skin beneath
            // it and alpha for hair value. Thin arcs follow the hair grain.
            if in.color.a<0.5 {
                let u=uv.x;
                let y=uv.y;
                let arch=smoothstep(0.,0.35,y)*(1.-smoothstep(0.56,1.,y));
                let density=smoothstep(0.,0.15,u)*(1.-smoothstep(0.81,1.,u))*arch;
                let lane=u*53.-y*(0.8+6.*u)+0.4*y*y+0.28*sin(97.*u+5.*y);
                let detail=1.-smoothstep(0.21,0.60,fwidth(lane));
                let fibre=detail*(0.06*sin(6.283*lane)+0.057*sin(4.57*lane+u*16.));
                let ink=vec3<f32>(1.,0.61,0.41)*in.color.a;
                alpha=density*(0.85+fibre);
                pbr.material.base_color=vec4<f32>(ink,1.);
            } else {
                alpha=0.69*smoothstep(0.,0.23,uv.y)*(1.-smoothstep(0.56,1.,uv.y));
                pbr.material.base_color=vec4<f32>(in.color.rgb,1.);
            }
            if alpha<0.012 {discard;}
            pbr.material.perceptual_roughness=0.62;
            pbr.N=normalize(in.world_normal)*select(-1.,1.,front);
        } else if face || body {
            let variant=strip-select(skin.w,skin.y,face);
            let amount=select(select(1.,1.28+0.3*(variant-2.),variant>=2.),
                              0.43+0.3*variant,variant>=0. && variant<2.);
            // This is a skin attribute, independent of both UV position
            // and aperture. Keep the oral seam and corners matte.
            let lip=select(0.,clamp(in.color.a-1.,0.,1.),face);
            if lip>0. {
                let wet=smoothstep(0.,0.91,lip);
                pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.24,wet);
            }
            // The neck goes over into the skin below it without an edge.
            softness=(1.-lip)*select(0.48,mix(0.48,1.,smoothstep(0.045,0.13,uv.y)),face);
            // Undo the face's arctangent unwrap locally, including its
            // derivative. Subpixel pores fade out before any hashing.
            let slope=tan(clamp((uv.y-0.5)/0.3,-1.44,1.44));
            let scale=select(vec2<f32>(658.,275.),vec2<f32>(190.,73.333*(1.+slope*slope)),face);
            let size=footprint*scale;
            // Skip the detail outside the lip rings and below pixel resolution.
            if lip>0.01 && size.x<0.45 {
                let mm=vec2<f32>((uv.x-0.5)*190.,22.*slope+44.);
                let visibility=smoothstep(0.01,0.17,lip)*(1.-smoothstep(0.09,0.45,size.x));
                var lines=lip_lines(mm,size.x);
                if size.x<0.21 {
                    let fine=lip_lines(mm*vec2<f32>(1.94,1.24)+vec2<f32>(3.7,0.),2.*size.x);
                    lines+=fine*0.46*(1.-smoothstep(0.065,0.21,size.x));
                }
                lines*=visibility;
#ifdef VERTEX_TANGENTS
                pbr.N=normalize(pbr.N+in.world_tangent.xyz*(0.105*lines.x));
#endif
                pbr.material.base_color*=vec4<f32>(1.-vec3<f32>(0.12,0.17,0.15)*lines.y,1.);
                pbr.material.perceptual_roughness=min(1.,pbr.material.perceptual_roughness+0.055*lines.y);
            }
            // Down the neck the face's own map stands still, and a pore
            // would become a line.
            let resolve=(1.-smoothstep(0.115,0.465,max(size.x,size.y)))
                *select(1.,smoothstep(0.045,0.10,uv.y),face);
            if resolve>0. && softness>0. {
                let mm=select(uv*scale,vec2<f32>(uv.x*190.,22.*slope),face);
                let p=mat2x2<f32>(1.27,0.64,-0.64,1.27)*mm
                    +0.34*sin(mm.yx*0.89+mm*0.31);
                let pore=pore_field(p)*resolve*softness*amount;
#ifdef VERTEX_TANGENTS
                let t=in.world_tangent.xyz;
                let b=cross(pbr.N,t)*in.world_tangent.w;
                let grad=vec2<f32>(0.894*pore.x+0.45*pore.y,0.894*pore.y-0.45*pore.x);
                pbr.N=normalize(pbr.N+(t*grad.x+b*grad.y)*0.37);
#endif
                pbr.material.base_color*=vec4<f32>(1.-vec3<f32>(0.112,0.158,0.145)*pore.z,1.);
                pbr.material.perceptual_roughness=min(1.,pbr.material.perceptual_roughness+0.123*pore.z);
            }
        }
#ifdef VERTEX_UVS_B
        if living.tone.x+living.tone.y+living.tone.z>0. && (face || body) {
            let front=smoothstep(0.4,0.6,in.color.a);
            pbr.material.base_color=vec4<f32>(complexion(pbr.material.base_color.rgb,in.uv_b,front),1.);
        }
        let creased=living.lines.x+living.lines.y+living.lines.z+living.lines.w>0.;
        if living.tone.w>0. || creased {
            let p=in.uv_b;
            let px=dpdx(p);
            let py=dpdy(p);
            let wx=dpdx(in.world_position.xyz);
            let wy=dpdy(in.world_position.xyz);
            let grain=max(length(px),length(py));
            let front=smoothstep(0.4,0.6,in.color.a);
            let det=px.x*py.y-px.y*py.x;
            if creased && face && front>0. && grain<4. && abs(det)>1e-7 {
                let f=folds(p,grain);
                let ex=normalize((wx*py.y-wy*px.y)/det);
                let ey=normalize((wy*px.x-wx*py.x)/det);
                let much=front*(1.-smoothstep(2.6,4.,grain));
                pbr.N=normalize(pbr.N-(ex*f.slope.x+ey*f.slope.y)*much);
                let deep=min(f.depth,0.9)*much;
                pbr.material.base_color*=vec4<f32>((vec3<f32>(1.)-vec3<f32>(0.24,0.36,0.33)*deep)
                    *(vec3<f32>(1.)-vec3<f32>(0.20,0.29,0.36)*f.spot*front),1.);
            }
            if living.tone.w>0. && face && front>0. && abs(det)>1e-7 {
                tear=water(p,grain);
                tear.cover*=front;
                tear.lens*=front;
                tear.shade*=front;
                // The directions one millimetre of the face goes in, on the skin.
                let ex=normalize((wx*py.y-wy*px.y)/det);
                let ey=normalize((wy*px.x-wx*py.x)/det);
                let tilt=(ex*tear.slope.x+ey*tear.slope.y)*front;
                // The water has a mirror of its own, over the skin that is
                // seen through it.
                film.N=normalize(pbr.N-tilt);
                film.material.base_color=vec4<f32>(0.,0.,0.,1.);
                film.material.metallic=0.;
                film.material.reflectance=vec3<f32>(0.5);
                film.material.perceptual_roughness=0.11+0.13*smoothstep(0.35,1.3,grain);
                pbr.N=normalize(pbr.N-0.35*tilt);
                pbr.material.base_color*=vec4<f32>(vec3<f32>(1.)-vec3<f32>(0.03,0.07,0.07)*tear.cover
                    -vec3<f32>(0.12)*tear.shade,1.);
            }
        }
#endif
    }
    pbr.material.base_color.a=1.;
    var lit=apply_pbr_lighting(pbr);
    lit=vec4<f32>(lit.rgb+reflection,lit.a);
    if softness>0. {
        // Warm grazing light, attenuated by the illumination already present.
        // Preserve the darker skin tones and the glossy vermilion band.
        let rim=1.-clamp(dot(pbr.N,pbr.V),0.,1.);
        let bounce=lit.rgb/(1.+lit.rgb);
        lit=vec4<f32>(lit.rgb+bounce*softness*(vec3<f32>(0.062,0.038,0.046)
            +vec3<f32>(0.22,0.095,0.084)*rim*rim),lit.a);
    }
    if tear.cover>0. {
        // Water mirrors the brighter half of the world above it.
        let view=clamp(dot(film.N,film.V),0.,1.);
        let mirror=0.05+0.95*pow(1.-view,5.);
        let above=smoothstep(-0.25,0.75,reflect(-film.V,film.N).y);
        let level=max(lit.r,max(lit.g,lit.b));
        let glint=apply_pbr_lighting(film).rgb;
        lit=vec4<f32>(lit.rgb*(1.+0.42*tear.lens)
            +tear.cover*(1.5*glint+level*above*(0.10+0.8*mirror)*vec3<f32>(0.93,0.98,1.)),lit.a);
    }
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(pbr,lit);
    out.color.a=alpha;
    return out;
}
"#;

#[cfg(test)]
mod tests {
    use super::SOURCE;
    use std::collections::BTreeSet;

    /// Words WGSL keeps for itself. A shader that names something so is
    /// refused when the game draws its first face, and no test draws one.
    const RESERVED: &str = "NULL Self abstract active alignas alignof as asm asm_fragment async \
        attribute auto await become binding_array cast catch class co_await co_return co_yield \
        coherent column_major common compile compile_fragment concept const_cast consteval \
        constexpr constinit crate debugger decltype delete demote demote_to_helper do \
        dynamic_cast enum explicit export extends extern external fallthrough filter final \
        finally friend from fxgroup get goto groupshared highp impl implements import inline \
        instanceof interface layout lowp macro macro_rules match mediump meta mod module move \
        mut mutable namespace new nil noexcept noinline nointerpolation noperspective null \
        nullptr of operator package packoffset partial pass patch pixelfragment precise \
        precision premerge priv protected pub public readonly ref regardless register \
        reinterpret_cast require resource restrict self set shared sizeof smooth snorm static \
        static_assert static_cast std subroutine super target template this thread_local throw \
        trait try type typedef typeid typename typeof union unless unorm unsafe unsized use \
        using varying virtual volatile wgsl where with writeonly yield";

    #[test]
    fn nothing_in_the_shader_has_a_reserved_name() {
        let reserved: BTreeSet<_> = RESERVED.split_whitespace().collect();
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let mut named = 0;
        for line in SOURCE.lines().filter(|l| !l.trim_start().starts_with('#')) {
            let line = line.split("//").next().unwrap();
            for (at, _) in line.match_indices(|c: char| c.is_alphabetic() || c == '_') {
                let (before, after) = line.split_at(at);
                // Whole words, and neither parts of something nor swizzles.
                if before.ends_with(|c: char| word(c) || c == '.') || after.starts_with('.') {
                    continue;
                }
                let name = after.split(|c| !word(c)).next().unwrap();
                named += 1;
                assert!(!reserved.contains(name), "`{name}` in: {line}");
            }
        }
        assert!(named > 1000, "{named}");
    }
}
