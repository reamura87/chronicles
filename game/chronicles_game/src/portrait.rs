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
const SHADOW: Handle<Shader> = bevy::asset::weak_handle!("5d0c7f0e-3f0b-4b51-9a4e-7be1c65f2a90");
const STRAND: Handle<Shader> = bevy::asset::weak_handle!("a3b4b1d6-52f7-4c0c-8c4f-0f7f3a1d9e25");
pub type Portrait = ExtendedMaterial<StandardMaterial, Detail>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(Cut)]
pub struct Detail {
    #[uniform(100)]
    atlas: Vec4,
    #[uniform(101)]
    skin: Vec4,
    /// [`Living`], row by row.
    #[uniform(102)]
    living: [Vec4; 29],
}

/// Whether this is hair, which is cut out of its strips strand by strand, or
/// skin and eyes, over which brows and lashes are blended.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cut(bool);

impl From<&Detail> for Cut {
    fn from(detail: &Detail) -> Self {
        Self(detail.atlas.w > 0.5 && detail.atlas.w < 1.5)
    }
}

impl Detail {
    /// How wide the pupils of these eyes are, of the radius of the iris; the
    /// number of the one whose they are; and how far they have clouded.
    /// `tint` is a mixed colour for the iris, if the last of it is not zero.
    pub fn sight(&mut self, pupil: f32, own: f32, dim: f32, tint: Vec4) {
        self.skin.z = pupil;
        self.skin.w = own;
        self.living[8].y = dim;
        self.living[11] = tint;
    }

    /// Shows on this skin what goes on in the one who has it.
    pub fn live(&mut self, now: &Living) {
        let [a, b, c, d] = now.way;
        let ([e, f], [g, h]) = (now.drops, now.wet);
        self.living = [
            a,
            b,
            c,
            d,
            e,
            f,
            g,
            h,
            now.tone,
            now.lines,
            now.lids,
            now.build,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
        ];
        self.living[12..26].copy_from_slice(&now.blood);
        self.living[26..28].copy_from_slice(&now.born);
        self.living[28] = now.roots;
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
    /// The fold of the upper lids, which they were born with: how high it
    /// lies above the eye, how far the lid hangs over it and how deep it is;
    /// and a number of their own for the unevenness of the skin.
    pub lids: Vec4,
    /// How clearly the muscles of the trunk are seen, and 1 for a man's.
    pub build: Vec4,
    /// Blood on it. Round the mouth: how much, how far it has run down the
    /// chin, to which side of the middle, and a number of its own, zero if
    /// there is no blood at all; then how far it has run since they lie,
    /// which way that is, and how much was thrown at the face. Two hands in the world and how bloody each is.
    /// Three wounds in the world: where and how wide, which way and how far it
    /// ran from there, and how wide that is. Two drops on each of the three
    /// ways it runs from the mouth, as those of `drops`; and at last how far
    /// it has run over the lower lip, how fresh it is and how much was thrown
    /// at the arms.
    pub blood: super::figure::blood::Rows,
    /// What the skin was born with or was given: freckles, moles, blood in
    /// the cheeks and shine, each from -1 to 1 about what is their own; then
    /// which scar it has, how deep the folds of a smile stay and how far back
    /// the hair begins.
    pub born: [Vec4; 2],
    /// The colour of the hair where it grows, and 1 for whoever has any.
    pub roots: Vec4,
}

impl MaterialExtension for Detail {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        SHADOW.into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        pipeline: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let Some(fragment) = &mut pipeline.fragment else {
            return Ok(());
        };
        if key.bind_group_data.0 {
            // The shader tells which samples of a pixel a strand covers, so
            // that fine ones stay fine and need no order.
            if key.mesh_key.msaa_samples() == 4 {
                fragment.shader_defs.push("SAMPLED".into());
            }
        } else if let Some(Some(target)) = fragment.targets.first_mut() {
            // The brow triangles follow the skin in the same index buffer.
            // Blend their fringe over the lit forehead. Eyes come after all
            // skin, and their lashes after them: a lash finer than a pixel
            // is blended as well, or it would fall apart into dots.
            target.blend = Some(BlendState::ALPHA_BLENDING);
        }
        Ok(())
    }
}

pub fn setup(mut shaders: ResMut<Assets<Shader>>) {
    for (handle, source, path) in [
        (STRAND, STRANDS, "chronicles_strands.wgsl"),
        (SHADOW, CAST, "chronicles_cast.wgsl"),
        (SHADER, SOURCE, "chronicles_portrait.wgsl"),
    ] {
        shaders.insert(handle.id(), Shader::from_wgsl(source, path));
    }
}

pub fn material(shared: &StandardMaterial, hair: bool) -> Portrait {
    let mut base = shared.clone();
    if hair {
        base.alpha_mode = AlphaMode::Mask(0.5);
        base.reflectance = 0.16;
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

/// How wide the pupils on the atlas are, to the middle of their soft edge.
const PUPIL: f32 = 0.38;

pub fn eyes(shared: &StandardMaterial) -> Portrait {
    let mut eye = material(shared, false);
    eye.base.alpha_mode = AlphaMode::Mask(0.01);
    eye.base.reflectance = 0.045;
    eye.extension.atlas.w = 2.;
    eye.extension.skin = Vec4::new(
        Surface::Glass as usize as f32,
        Surface::Skin as usize as f32,
        PUPIL,
        0.,
    );
    eye
}

/// What is hair and what is not. Its shadow has the same strands.
const STRANDS: &str = r#"
#define_import_path chronicles::strands

fn hash3(p:vec2<f32>)->vec3<f32> {
    var q=fract(p.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yxz+33.33);
    return fract((q.xxy+q.yzz)*q.zyx);
}

// Across a lock `much` strands lie side by side. Far away, where they are
// finer than a pixel, a few thick ones stand for them: `count` of them, each
// `grain` pixels^-1 wide.
struct Lock {
    tile:f32,
    count:f32,
    grain:f32,
    few:bool,
    // How many cords it is made of.
    cords:f32,
}
// A strip with only a few hairs on it, each on a way of its own.
fn stray(much:f32)->bool {return much>1.1 && much<1.5;}
fn lock_of(uv:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,much:f32)->Lock {
    // On the cap a tile goes a quarter of the way round the head.
    var full=select(9.+47.*much,240.,much>1.5);
    if stray(much) {full=13.;}
    let grain=length(vec2<f32>(dx.x,dy.x))*8.*full;
    let fewer=exp2(clamp(ceil(log2(max(grain,1e-6)/0.42)),0.,6.));
    let cords=select(1.+floor(1.5*much+0.25),9.,much>1.5);
    return Lock(floor(uv.x*4.),full/fewer,grain/fewer,stray(much),cords);
}
fn lane(uv:vec2<f32>,k:Lock)->vec2<f32> {
    let side=(uv.x*4.-k.tile)*2.-1.;
    if k.few {
        let way=side+0.40*uv.y*uv.y*sin(side*5.+k.tile*2.1)+0.13*sin(uv.y*6.+side*4.+k.tile);
        return vec2<f32>(way*k.count,side);
    }
    // Towards the ends they lean together in tufts.
    let bent=side+0.050*uv.y*uv.y*sin(side*11.+k.tile*2.1)+0.012*sin(uv.y*9.+side*5.+k.tile);
    return vec2<f32>(bent*k.count,side);
}
// Hair lies in cords as thick as a pencil, round on their backs and dark where
// they meet: how far from the middle of its cord a place is, from -1 to 1, which
// cord it is and what number that one has by chance.
fn cord(uv:vec2<f32>,k:Lock)->vec3<f32> {
    let side=(uv.x*4.-k.tile)*2.-1.;
    let n=k.cords;
    let bend=(1.-side*side)*(0.15*sin(uv.y*4.6+k.tile*1.9)+0.06*sin(uv.y*9.7+k.tile*4.1));
    // No two of them are equally thick. All of this together must never carry
    // a place past the edge of its lock, which would be one wide seam.
    let even=(side*0.5+0.5)*n;
    let thick=0.12*(sin(even*2.1+k.tile*2.7)-sin(k.tile*2.7))*(1.-side*side);
    let c=clamp(even+(bend+thick)*step(1.5,n),0.,n-0.001);
    let id=floor(c);
    return vec3<f32>(2.*(c-id)-1.,id,hash3(vec2<f32>(id+23.,k.tile*13.+n)).x);
}
fn strand_seed(id:f32,k:Lock)->vec3<f32> {
    return hash3(vec2<f32>(id+71.,k.tile*17.+3.));
}
fn covered(uv:vec2<f32>,k:Lock)->bool {
    let at=lane(uv,k);
    let id=floor(at.x);
    let rnd=strand_seed(id,k);
    let v=uv.y;
    if k.few {
        let end=0.99-0.45*rnd.x;
        if v>end || abs(at.y)>0.985 || rnd.y>0.42 {return false;}
        let w=(0.05+0.05*rnd.z)*sqrt(min((end-v)*3.,1.));
        let shown=max(w,0.42*k.grain);
        return abs(at.x-id-0.5)<shown && fract(rnd.x*7.+rnd.z*3.)*shown<=1.7*w;
    }
    // Locks are made of cords, and each cord ends in a blunt point of its own.
    // Only at its very edge single strands stand out.
    // Each strand grows in a place of its own.
    let grows=fract(rnd.x*5.+rnd.y);
    if abs(at.y)>0.985-0.07*rnd.x || v<0.075*grows*grows*grows {return false;}
    // Between its root and the tips it is whole, which is most of it.
    if v<0.625 {return true;}
    let c=cord(uv,k);
    let end=0.995-0.17*c.z;
    let e=max((v-end+0.20)/0.20,0.);
    if e>=1. {return false;}
    let half=sqrt(1.-e*e)-0.22*rnd.y*smoothstep(0.,0.35,e);
    return e<=0. || abs(c.x)<half;
}

// Brows and lashes keep to the middle of their strip of the atlas.
fn wide(uv:vec2<f32>)->vec2<f32> {
    return vec2<f32>(uv.x,(uv.y-0.5)/0.8+0.5);
}

// A tuft of three lashes on a ribbon: rooted apart, bent, and leaning
// together at their tips. How much of a pixel they cover that is `grain` wide.
fn lash(uv:vec2<f32>,own:f32,grain:f32)->f32 {
    var bare=1.;
    for (var i=0;i<3;i++) {
        let rnd=hash3(vec2<f32>(own*97.+f32(i)*7.,f32(i)+own*31.));
        let far=0.70+0.30*rnd.x;
        let t=uv.y/far;
        if t>=1. || t<=-0.1 {continue;}
        let from_root=0.17+0.33*f32(i)+0.16*(rnd.y-0.5);
        let bend=0.10*(rnd.z-0.5)*sin(3.1416*t);
        let x=mix(from_root,0.5+0.72*(from_root-0.5),t*t)+bend;
        let w=0.090*(1.-0.92*pow(t,1.3))*(0.8+0.4*rnd.z);
        // Finer than a pixel it grows fainter, and not wider or broken.
        let shown=max(w,0.5*grain);
        bare*=1.-clamp((shown-abs(uv.x-x))/max(grain,1e-5)+0.5,0.,1.)*min(1.75*w/shown,1.);
    }
    return 1.-bare;
}
"#;

/// The shadows of hair and lashes, which fall between their strands. Skin
/// casts its own without a shader.
const CAST: &str = r#"
#import bevy_pbr::prepass_io
#ifdef MOTION_VECTOR_PREPASS
#import bevy_pbr::pbr_prepass_functions::calculate_motion_vector
#endif
#import chronicles::strands::{lock_of,covered,lash,wide}
@group(2) @binding(100) var<uniform> atlas:vec4<f32>;
@group(2) @binding(101) var<uniform> skin:vec4<f32>;

fn blocks(in:prepass_io::VertexOutput)->bool {
    let strip=floor(in.uv.y*atlas.z);
    let uv=vec2<f32>((in.uv.x*atlas.x-0.5)/(atlas.x-1.),
                     (fract(in.uv.y*atlas.z)*atlas.y-1.5)/(atlas.y-3.));
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    if atlas.w>1.5 {
        // Lashes, and of the eye itself nothing: it lies behind its lids.
        return strip==skin.x && lash(wide(uv),in.color.a,length(vec2<f32>(dx.x,dy.x)))>0.4;
    }
    return in.color.a<0.01 || in.color.a>1.5 || covered(uv,lock_of(uv,dx,dy,in.color.a));
}

#ifdef PREPASS_FRAGMENT
@fragment
fn fragment(in:prepass_io::VertexOutput)->prepass_io::FragmentOutput {
    if !blocks(in) {discard;}
    var out:prepass_io::FragmentOutput;
#ifdef MOTION_VECTOR_PREPASS
    // Without it whoever moves is mixed with what stood there a moment ago
    // (TAA) and can be seen through.
    out.motion_vector=calculate_motion_vector(in.world_position,in.previous_world_position);
#endif
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth=in.unclipped_depth;
#endif
    return out;
}
#else
@fragment
fn fragment(in:prepass_io::VertexOutput) {
    if !blocks(in) {discard;}
}
#endif
"#;

const SOURCE: &str = r#"
#import bevy_pbr::{
    forward_io::VertexOutput,
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::{view,lights,fog},
    mesh_view_types, shadows,
    pbr_bindings::{base_color_texture,base_color_sampler},
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}
#import chronicles::strands::{hash3,lock_of,lane,cord,strand_seed,covered,lash,wide}
@group(2) @binding(100) var<uniform> atlas:vec4<f32>;
@group(2) @binding(101) var<uniform> skin:vec4<f32>;

// How many layers a beard has: see `face::beard`.
const BEARD_LAYERS:f32=9.;

struct Living {
    way:array<vec4<f32>,4>,
    drops:array<vec4<f32>,2>,
    wet:array<vec4<f32>,2>,
    tone:vec4<f32>,
    lines:vec4<f32>,
    lids:vec4<f32>,
    build:vec4<f32>,
    blood:array<vec4<f32>,14>,
    born:array<vec4<f32>,2>,
    roots:vec4<f32>,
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

// One way blood runs: `q` is how far from it a place is and how far along.
// What has run there lies flat with round edges, and the drops stand on it.
fn rill(q:vec2<f32>,reach:f32,beads:vec4<f32>,wide:f32,rag:f32)->f32 {
    if reach<=0.3 && beads.y<=0. && beads.w<=0. {return 0.;}
    let fresh=living.blood[13].y;
    let ripple=sin(q.y*0.31+living.blood[0].w)+0.5*sin(q.y*0.83);
    let w=wide*(0.80+0.16*ripple)*mix(0.80,1.,fresh);
    // It is let in at the top and ends in a round foot.
    let over=max(q.y-reach,0.)+max(-q.y,0.)*0.6;
    let e=length(vec2<f32>(q.x,over))/w+0.10*rag;
    var t=mix(0.16,0.42,fresh)*max(1.-e*e,0.);
    for (var j=0u;j<2u;j++) {
        let size=beads[2u*j+1u];
        if size<=0. {continue;}
        let at=beads[2u*j]-q.y;
        let long=size*select(1.2,2.9,at>0.);
        let k=q.x*q.x/(1.44*size*size)+at*at/(long*long);
        t=max(t,1.05*size*max(1.-k,0.));
    }
    return t;
}
// Specks that flew here: one to a cell at the most, and the bigger ones have
// run down a little before they stuck.
fn speck(p:vec2<f32>,much:f32,grain:f32)->f32 {
    var t=0.;
    for (var j=0;j<2;j++) {
        let i=floor(p/7.)+vec2<f32>(0.,f32(j));
        let h=hash3(i+living.blood[0].w);
        if h.z>0.62*much {continue;}
        let g=hash3(i+41.);
        let r=0.24+1.35*g.x*g.x*g.x*g.x;
        let at=(i+vec2<f32>(0.25,0.28)+vec2<f32>(0.5,0.44)*h.xy)*7.;
        var q=p-at;
        let run=select(0.,min(5.5*(r-0.7),6.)*g.y,r>0.8);
        let thin=clamp(-q.y/max(run,0.1),0.,1.);
        q.y+=clamp(-q.y,0.,run);
        let body=r*(1.-0.35*thin*f32(run>0.));
        let shown=max(body,0.7*grain);
        t=max(t,0.62*body*max(1.-dot(q,q)/(shown*shown),0.)*body/shown);
    }
    return t;
}
// How thick blood lies on the skin, in millimetres: `p` in millimetres on it,
// `at` in the world, and a pixel is `grain` wide.
fn blood(p:vec2<f32>,at:vec3<f32>,face:f32,grain:f32)->f32 {
    let own=living.blood[0].w;
    let low=cloud(p/6.3+own).x;
    let rag=low+0.5*cloud(p/2.3+own).x;
    var v=0.;
    for (var k=2u;k<4u;k++) {
        let h=living.blood[k];
        if h.w<=0. {continue;}
        let d=distance(at,h.xyz);
        if d<0.16 {
            // More in the palm than on the back of the hand, and never even:
            // smeared thin over the knuckles and standing in the folds.
            let there=min(1.,1.6*h.w)*(1.-smoothstep(0.50,0.98,d/(0.055+0.055*h.w)+0.95*rag));
            v=max(v,there*(0.24+0.46*smoothstep(-0.30,0.35,low)));
        }
    }
    for (var i=0u;i<3u;i++) {
        let a=living.blood[4u+2u*i];
        if a.w<=0. {continue;}
        let b=living.blood[5u+2u*i];
        let q=at-a.xyz;
        let t=clamp(dot(q,b.xyz)/max(dot(b.xyz,b.xyz),1e-6),0.,1.);
        let d=distance(q,b.xyz*t);
        let wide=mix(a.w,b.w,smoothstep(0.,0.25,t));
        let e=d/wide+0.45*rag;
        v=max(v,0.75*max(1.-e*e,0.));
    }
    let m=living.blood[0];
    let r=living.blood[1];
    if face>0. {
        if r.w>0. {v=max(v,face*speck(p,r.w,grain));}
        if m.x>0. {
            // It stands between the lips, wells over at one corner and runs
            // from there past the chin, and a thinner one runs over the
            // middle of the lower lip.
            let lips=length((p-vec2<f32>(0.,-67.))/vec2<f32>(8.+17.*m.x,1.4+4.6*m.x))+0.75*rag;
            v=max(v,face*0.40*(1.-smoothstep(0.50,1.05,lips)));
            let corner=vec2<f32>(m.z*(16.+4.*m.x),-68.);
            let wide=1.25+0.9*m.x;
            let s=corner.y-p.y;
            let bend=1.5*sin(s*0.13+own)+0.5*sin(s*0.47+2.*own);
            let fold=m.z*(3.*smoothstep(0.,16.,s)-8.*smoothstep(20.,46.,s));
            v=max(v,face*rill(vec2<f32>(p.x-corner.x-fold-bend*smoothstep(0.,8.,s),s),m.y,living.blood[10],wide,rag));
            let two=-72.-p.y;
            let mid=-m.z*(3.+2.*sin(own));
            v=max(v,face*rill(vec2<f32>(p.x-mid+0.7*bend,two),living.blood[13].x,living.blood[11],0.75*wide,rag));
            let q=p-corner;
            let along=dot(q,r.yz);
            let beside=dot(q,vec2<f32>(-r.z,r.y))+1.1*sin(along*0.15+own)*smoothstep(0.,9.,along);
            v=max(v,face*rill(vec2<f32>(beside,along),r.x,living.blood[12],1.25*wide,rag));
        }
    }
    let arm=living.blood[13].z;
    if arm>0. && face<=0. && v<=0. {
        let near=1.-smoothstep(0.20,0.62,distance(at,living.blood[2].xyz));
        if near>0. {v=speck(p,arm*near,grain);}
    }
    return v;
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
    // The wide shade a deep fold lies in.
    soft_shade:f32,
}
// Adds a furrow that is `d` millimetres beside the point, across `way`, of
// half width `w` and depth `a`.
fn furrow(f:ptr<function,Folds>,d:f32,way:vec2<f32>,w:f32,a:f32,grain:f32) {
    if a<0.004 {return;}
    (*f).soft_shade+=a*hump(d/(2.9*w+1.2));
    let shown=max(w,0.9*grain);
    let t=d/shown;
    if abs(t)>2.6 {return;}
    let g=exp(-t*t)*a*w/shown;
    (*f).slope+=way*(2.*t*g/shown);
    (*f).depth+=g;
}
fn folds(p:vec2<f32>,grain:f32)->Folds {
    var f=Folds(vec2<f32>(0.),0.,0.,0.);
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
        furrow(&f,(q-k)*8.2,way,1.35,0.66*living.lines.y*broken*reach,grain);
    }
    // Between the brows, and across the root of the nose.
    if x<14. && p.y>-4. && p.y<38. {
        let frown=living.lines.z;
        let up=exp(-pow((p.y-20.)/8.5,2.));
        let lean=0.10;
        let d=(x-4.9-lean*(p.y-18.)-0.4*side)*0.995;
        furrow(&f,d,vec2<f32>(side,-lean),1.0,0.60*frown*up*(1.+0.25*side),grain);
        let across=exp(-pow(x/7.5,2.));
        furrow(&f,p.y-5.5-0.02*x*x,vec2<f32>(0.,1.),0.9,0.30*frown*across,grain);
    }
    // From the outer corner of the eye, and under it.
    let smile=living.lines.w;
    if x>40. && x<82. && abs(p.y)<32. {
        let away=vec2<f32>(x-41.,p.y-0.5);
        let r=length(away);
        let angle=atan2(away.y,away.x);
        let q=(angle+0.62+0.05*sin(r*0.4+own))/0.36;
        let k=clamp(round(q),0.,3.);
        let reach=smoothstep(6.,10.,r)*(1.-smoothstep(15.+2.*sin(k*2.1+own)+7.*old,25.+10.*old,r));
        let ray=vec2<f32>(-sin(angle)*side,cos(angle));
        furrow(&f,(q-k)*0.36*r,ray,0.75,(0.26+0.14*old)*smile*reach,grain);
    }
    if x>12. && x<50. && p.y<-7. && p.y>-24. {
        let t=x-30.;
        let q=(-p.y-11.5+0.016*t*t)/3.4;
        let k=clamp(round(q),0.,2.);
        let reach=exp(-pow(t/13.,2.));
        furrow(&f,(q-k)*3.4,vec2<f32>(0.,-1.),0.7,(0.32*old+0.09*smile)*reach,grain);
    }
    // From the wing of the nose round the corner of the mouth.
    if x>10. && x<44. && p.y<-34. && p.y>-98. {
        let t=clamp((-38.-p.y)/35.,-0.1,1.1);
        let line=16.5+15.5*pow(max(t,0.),1.2)+0.35*sin(p.y*0.31+own);
        let slope=-0.53*sqrt(max(t,0.02));
        let lean=1./sqrt(1.+slope*slope);
        let reach=smoothstep(-0.08,0.12,t)*(1.-smoothstep(0.82,1.08,t));
        furrow(&f,(x-line)*lean,vec2<f32>(side,-slope)*lean,1.7,
            ((0.80+0.22*old)*smile*(1.+0.6*min(living.born[1].y,0.))+0.55*max(living.born[1].y,0.))*reach,grain);
        // And down from there.
        let low=28.5+0.20*(-76.-p.y)+0.3*sin(p.y*0.4+own);
        let there=smoothstep(-75.,-79.,p.y)*smoothstep(-97.,-83.,p.y);
        furrow(&f,x-low,vec2<f32>(side,0.2),1.4,0.62*old*there,grain);
    }
    // Beside that the cheek lies in folds of its own.
    if old>0.2 && x>28. && x<62. && p.y<-42. && p.y>-98. {
        let t=(-46.-p.y)/44.;
        for(var k=0;k<3;k++) {
            let n=f32(k);
            let line=36.+7.6*n+9.*t-11.*(t-0.45)*(t-0.45)+0.5*sin(p.y*0.27+own+n);
            let reach=smoothstep(0.02+0.07*n,0.30,t)*(1.-smoothstep(0.72-0.08*n,1.02-0.06*n,t));
            furrow(&f,x-line,vec2<f32>(side,0.2),1.1,(0.40-0.09*n)*(old-0.2)*reach,grain);
        }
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
                0.34*old*old*(above+0.5*below)*much*(1.-smoothstep(15.,23.,x)),grain);
        }
        // Rings round the neck.
        if p.y<-106. && p.y>-160. {
            let q=(-p.y-117.+0.005*p.x*p.x+0.8*sin(p.x*0.11))/12.5;
            let k=clamp(round(q),0.,2.);
            furrow(&f,(q-k)*12.5,vec2<f32>(0.,-1.),1.5,0.80*old*(0.7+0.3*sin(p.x*0.09+k*2.)),grain);
        }
        // Everywhere fine lines, as in paper that was crumpled, and spots.
        if grain<0.9 && p.y>-150. {
            // No two of them alike: waves would look like the print of a finger.
            let wide=vec2<f32>(0.21,0.40);
            let fine=vec2<f32>(0.62,0.85);
            let turned=vec2<f32>(p.x+0.45*side*p.y,p.y-0.35*side*p.x);
            let a=cloud(turned*wide+vec2<f32>(own,3.7));
            let b=cloud(p*fine+vec2<f32>(5.3,own));
            let there=(1.-smoothstep(0.35,0.9,grain))*old*smoothstep(8.,24.,x+0.3*abs(p.y+20.));
            f.slope+=there*(0.34*a.yz*wide+0.13*(0.6+a.x)*b.yz*fine);
            f.depth+=0.14*there*max(-a.x,0.);
        }
        let cell=p/9.5+0.35*sin(p.yx*0.13);
        let home=floor(cell);
        let rnd=fract(sin(vec2<f32>(dot(home,vec2<f32>(127.1,311.7)),dot(home,vec2<f32>(269.5,183.3))))*43758.547);
        let off=fract(cell)-0.3-0.4*rnd;
        let size=0.07+0.13*rnd.x*rnd.y;
        f.spot=smoothstep(0.52,0.74,rnd.y)*smoothstep(size*1.5,size*0.6,length(off))*smoothstep(0.35,1.,old);
    }
    return f;
}

// Smooth noise between -0.5 and 0.5, with its slope.
fn cloud(p:vec2<f32>)->vec3<f32> {
    let i=floor(p);
    let f=fract(p);
    let u=f*f*(3.-2.*f);
    let d=6.*f*(1.-f);
    let a=hash3(i).x;
    let b=hash3(i+vec2<f32>(1.,0.)).x;
    let c=hash3(i+vec2<f32>(0.,1.)).x;
    let e=hash3(i+vec2<f32>(1.,1.)).x;
    let k=a-b-c+e;
    return vec3<f32>(a+(b-a)*u.x+(c-a)*u.y+k*u.x*u.y-0.5,d*(vec2<f32>(b-a,c-a)+k*u.yx));
}

fn hump(x:f32)->f32 {return exp(-x*x);}

// The skin round an eye, `p` in millimetres from between the eyes on the face
// at rest: how far it stands out there, how dark and how red it is. It moves
// with the lids, since the face at rest does not.
fn orbit(p:vec2<f32>)->vec3<f32> {
    let x=abs(p.x);
    // No two eyes are the same, not even in one face.
    let mine=9.*living.lids.w+select(0.,2.7,p.x>0.);
    let old=living.lines.x;
    let t=(x-31.)/13.5;
    let c=clamp(t,-1.,1.);
    let arc=sqrt(max(1.-c*c,0.));
    // Above the edge of the upper lid, and below that of the lower one.
    let u=p.y-1.35*c-4.7*arc;
    let v=1.35*c-4.3*arc-p.y;
    var out=vec3<f32>(0.);
    if p.y>1.35*c {
        // The skin under the brow hangs over the fold of the lid a little,
        // and the fold wavers and is not equally deep all along.
        let k=living.lids.x+1.28*c-3.52*c*c-living.lids.y*(1.38+0.76*c)-3.4*max(t-0.86,0.)
            +0.15*sin(x*0.27+mine)+0.035*sin(x*0.83+2.*mine);
        let e=p.y-k;
        let reach=smoothstep(3.,5.5,p.y)*smoothstep(-1.22,-0.55,t)*(1.-smoothstep(0.86,1.36,t))*living.lids.z;
        let deep=reach*(0.80+0.20*sin(x*0.19+1.3*mine));
        let over=smoothstep(-0.50,0.45,e)*exp(-max(e,0.)/3.1);
        let line=hump(e/0.40);
        out.x+=deep*(0.46*over-0.20*line);
        out.y+=deep*(0.86*line+0.34*hump((e+0.7)/1.0));
        // A second one that does not go all the way.
        let again=hump((e-1.7+0.9*c*c-0.12*sin(x*0.21+mine))/0.42)*reach*smoothstep(-0.5,0.2,t+0.3*sin(mine))*(1.-smoothstep(0.45,0.95,t));
        out.x-=0.060*again;
        out.y+=0.09*again;
        // The lid itself is thin and creased like crepe along its length.
        let lid=smoothstep(0.5,1.3,u)*smoothstep(0.1,-0.6,e)*smoothstep(1.25,0.9,abs(t));
        let s=u/max(k-1.35*c-4.7*arc,1.);
        out.x+=lid*(0.100*cloud(vec2<f32>(x*0.42+mine,s*6.5)).x+0.040*cloud(vec2<f32>(x*1.1-1.4*u,u*2.6+mine)).x);
        out.z+=0.18*lid;
        // Where the lashes stand the edge is rounded.
        out.x+=0.10*hump((u-0.6)/0.5)*arc;
    } else {
        let ends=smoothstep(-1.04,-0.62,t)*(1.-smoothstep(0.72,1.12,t));
        // The muscle that closes the eye is a soft roll under the lashes, with
        // a fold below it that runs from the inner corner outwards.
        out.x+=(0.04+0.26*old)*ends*hump((v-2.6)/1.8);
        let way=v-5.3-0.9*c+0.6*c*c-0.25*sin(x*0.37+mine);
        let part=smoothstep(-1.15,-0.7,t)*(1.-smoothstep(0.05,0.75,t+0.25*sin(1.7*mine)));
        out.x-=(0.055+0.21*old)*part*hump(way/0.70);
        out.y+=(0.075+0.13*old)*part*hump(way/0.85);
        // The edge of the lid is as thick as a coin, moist and red.
        let edge=arc*hump((v-0.45)/0.60);
        out.x+=0.05*edge;
        out.y-=0.30*edge;
        out.z+=0.35*edge+0.06*ends*exp(-max(v,0.)/3.2);
        // Many short lines follow it.
        let crepe=smoothstep(0.9,2.,v)*(1.-smoothstep(6.5,11.,v))*smoothstep(1.35,0.9,abs(t));
        out.x+=crepe*((0.042+0.09*old)*cloud(vec2<f32>((x+0.7*v)*0.34+mine,(v-0.10*x)*1.45)).x
            +(0.022+0.03*old)*cloud(vec2<f32>(x*0.9+0.8*v,v*2.3-0.5*x+mine)).x);
        // From the inner corner a hollow goes down between lid and cheek.
        let q=vec2<f32>(x-17.,p.y+4.6);
        let on=dot(q,vec2<f32>(0.812,-0.584));
        let hollow=hump((dot(q,vec2<f32>(0.584,0.812))-0.02*on*on+0.6)/2.5)*smoothstep(-2.,3.5,on)*(1.-smoothstep(9.,21.,on));
        out.x-=(0.42+0.35*old)*hollow;
        out.y+=0.085*hollow;
    }
    // The cord that holds the inner corner, and what gathers beside it.
    let cord=hump((x-14.9)/1.9)*hump((p.y+1.5)/1.25);
    out.x+=0.26*cord;
    out.z+=0.35*hump((x-16.6)/1.6)*hump((p.y+1.4)/2.2);
    let beside=smoothstep(12.6,14.4,x)*(1.-smoothstep(16.6,18.4,x));
    let fan=hump((p.y+3.5+0.55*(15.-x))/0.33)+0.8*hump((p.y-1.2-0.5*(15.-x))/0.33);
    out.x-=0.055*beside*fan;
    out.y+=0.05*beside*fan;
    // At the outer corner the upper lid goes on over the lower one.
    let past=x-43.9;
    let tail=smoothstep(0.,0.9,past)*(1.-smoothstep(2.4,6.2+1.2*sin(mine),past));
    let d=p.y-1.25+0.40*past+0.035*past*past;
    out.x+=tail*(0.13*smoothstep(-0.35,0.35,d)*exp(-max(d,0.)/1.6)-0.10*hump(d/0.36));
    out.y+=0.24*tail*hump(d/0.42);
    return out;
}

// The bones and cords at the front of the shoulders, `p` in millimetres from
// between the eyes: how far they stand out there, and how dark it is.
fn bones(p:vec2<f32>)->vec2<f32> {
    let x=abs(p.x);
    let h=p.y+237.;
    let t=clamp((x-16.)/128.,0.,1.2);
    let up=h-19.*t-3.*sin(6.2832*t);
    // The bone comes and goes under the skin: clear beside the throat, a
    // shadow of itself where it reaches the shoulder. Its upper edge is
    // crisp, the lower one runs out into the chest.
    let on=smoothstep(6.,30.,x)*(1.-smoothstep(70.,146.,x));
    let ridge=hump(up/select(12.5,6.8,up>0.))*on*(0.86+0.14*sin(x*0.071+9.*living.lids.w));
    let above=hump((up-17.)/12.)*hump((x-60.)/40.);
    let notch=hump(x/11.)*hump((h-10.)/12.);
    let cord=hump((x-13.-(h-6.)*0.40)/7.)*smoothstep(4.,26.,h)*(1.-smoothstep(26.,37.,h));
    return vec2<f32>(3.5*ridge+1.1*hump((x-19.)/10.)*hump((h-1.)/9.)-3.7*above-3.0*notch+1.2*cord,
        0.21*above+0.15*notch-0.06*ridge);
}

// The furrows between the muscles of the trunk, `p` as above: how far the skin
// stands out there, and how dark it is. The wide forms are in the mesh.
fn muscles(p:vec2<f32>)->vec2<f32> {
    let broad=living.build.y;
    let x=abs(p.x)/(1.+0.13*broad);
    let h=p.y+1616.;
    let side=sign(p.x);
    let own=living.lids.w;
    // The straight muscle, between the white line and its outer edge.
    let edge=36.+22.*smoothstep(910.,1130.,h)-6.*smoothstep(1160.,1210.,h);
    let tall=smoothstep(925.,1010.,h)*(1.-smoothstep(1176.,1220.,h));
    let middle=hump(x/6.8)*smoothstep(1000.,1062.,h)*(1.-smoothstep(1196.,1226.,h));
    let rim=hump((x-edge-4.-2.*sin(h*0.067+7.*own))/11.5)*tall;
    // The cords across it. No two bellies have them at the same heights, and
    // the two sides seldom meet.
    var rows=0.;
    for (var k=0u;k<3u;k++) {
        let f=f32(k);
        let at=1062.+47.*f+1.8*side*sin(5.*own+2.3*f)+2.5*sin(9.*own+f);
        // Each runs its own way, and rounds the bellies above and below it.
        let tilt=0.13*sin(11.*own+3.1*f+1.3*side);
        let bow=0.0034*(x-24.)*(x-24.)+tilt*(x-24.);
        let d=(h-at-bow+1.4)/7.6;
        rows+=(0.66+0.15*f)*(0.62*hump(d)+0.38*hump(d*2.1));
    }
    rows*=smoothstep(0.,15.,x)*(1.-smoothstep(edge-20.,edge+3.,x))*tall;
    // Under the arch of the ribs, and the fingers of the saw muscle that
    // reach over them from the side.
    let arch=hump((h-1222.+0.98*x)/9.)*smoothstep(edge-6.,edge+12.,x)*(1.-smoothstep(88.,120.,x));
    let finger=0.5+0.5*cos((h+0.72*x-1196.)*0.262);
    let saw=finger*finger*hump((x-109.)/15.)*smoothstep(1118.,1146.,h)*(1.-smoothstep(1210.,1240.,h));
    // Down to the groin along the hip.
    let groin=hump((h-928.-1.05*(x-44.))/9.)*smoothstep(34.,52.,x)*(1.-smoothstep(96.,122.,x));
    var out=-2.6*middle-2.5*rim-2.3*rows-1.3*arch-1.5*saw-2.2*groin;
    var dark=0.11*middle+0.08*rim+0.08*rows+0.07*arch+0.08*saw+0.10*groin;
    if broad>0.5 {
        let fold=1214.+0.0015*(x-40.)*(x-40.);
        let under=hump((h-fold+4.)/7.)*smoothstep(8.,26.,x)*(1.-smoothstep(104.,130.,x));
        let bone=hump(x/7.)*smoothstep(1206.,1232.,h)*(1.-smoothstep(1318.,1362.,h));
        out-=1.7*under+1.8*bone;
        dark+=0.10*under+0.10*bone;
    }
    // The navel, a little hood over a hollow, which everybody has.
    let n=vec2<f32>(p.x/4.6,(h-1050.)/7.2);
    let hollow=exp(-dot(n,n));
    let hood=hump(p.x/7.)*hump((h-1059.5)/3.6);
    return vec2<f32>(living.build.x*out-4.2*hollow+0.9*hood,living.build.x*dark+0.50*hollow*hollow);
}

// How much of a line of half width `w` at distance `d` a pixel `grain` wide
// sees. A line finer than a pixel grows fainter, not wider.
fn thread(d:f32,w:f32,grain:f32)->f32 {
    let shown=max(w,0.6*grain);
    let aa=0.55*max(grain,0.25*w);
    return (1.-smoothstep(shown-aa,shown+aa,abs(d)))*min(w/shown,1.);
}

// Where the samples of a pixel lie.
const SAMPLES:array<vec2<f32>,4>=array<vec2<f32>,4>(vec2<f32>(-0.125,-0.375),
    vec2<f32>(0.375,-0.125),vec2<f32>(-0.375,0.125),vec2<f32>(0.125,0.375));

// One layer of the hairs of a brow. `lean` is how many roots a hair passes on
// its way from the lower edge to the upper one.
fn brow_layer(uv:vec2<f32>,count:f32,lean:f32,from_y:f32,seed:f32)->f32 {
    let lane=uv.x*count-lean*(uv.y-from_y);
    let grain=fwidth(lane);
    let id=floor(lane);
    let rnd=hash3(vec2<f32>(id+seed*53.,seed*19.+2.));
    let root=from_y+0.34*(rnd.x-0.5);
    let long=0.42+0.36*rnd.y;
    let up=select(-1.,1.,lean>=0.);
    let t=(uv.y-root)*up/long;
    if t<=0. || t>=1. {return 0.;}
    let bend=0.22*sin(t*2.6+rnd.z*3.)*(1.-t);
    let d=fract(lane)-0.5-0.32*(rnd.z-0.5)-0.3*bend;
    return thread(d,0.27*(1.-0.88*t*t)*smoothstep(0.,0.10,t),grain)*(0.72+0.28*rnd.y);
}
fn brow(uv:vec2<f32>)->f32 {
    let u=uv.x;
    let y=uv.y;
    // At the nose they stand up, along the arch they lie down.
    let lie=smoothstep(0.02,0.55,u);
    var bare=1.;
    for (var i=0;i<3;i++) {
        let s=f32(i);
        bare*=1.-brow_layer(uv,46.+8.*s,mix(1.6+0.8*s,13.+3.*s,lie),0.24+0.15*s,1.+s);
    }
    // From above others come down over them.
    bare*=1.-0.9*brow_layer(uv,58.,-mix(1.,15.,lie),0.80,5.)*smoothstep(0.16,0.42,u);
    let across=smoothstep(0.02,0.34,y)*(1.-smoothstep(0.62,0.98,y));
    let along=smoothstep(0.,0.16,u)*(1.-smoothstep(0.86,1.,u));
    let fringe=smoothstep(0.,0.05,u)*(1.-smoothstep(0.94,1.,u));
    return 1.-(1.-(1.-bare)*fringe*(0.6+0.4*along))*(1.-0.55*across*along);
}

// One layer of a beard, `h` of its length above the skin: how much of it a
// pixel covers, and how light the hair there is. `p` is in millimetres on the
// face unrolled, and a pixel is `grain` wide.
fn bristle(p:vec2<f32>,h:f32,thick:f32,grain:f32)->vec2<f32> {
    // Locks lean together, and each hair a little its own way.
    let lock=cloud(p*vec2<f32>(0.33,0.13)+living.lids.w*40.);
    let small=cloud(p*vec2<f32>(0.9,0.42)+13.);
    let bent=p+h*vec2<f32>(2.6*lock.x+1.3*small.x,-1.4);
    let cell=vec2<f32>(bent.x/0.62+0.35*sin(bent.y*0.5),bent.y/3.4);
    let id=vec2<f32>(floor(cell.x),0.);
    let rnd=hash3(id+vec2<f32>(3.,floor(cell.y+0.8*hash3(id).y)));
    let reach=(0.42+0.58*rnd.x+0.55*lock.x)*mix(0.45,1.,thick);
    let w=0.52*(1.-0.62*h);
    let line=thread(fract(cell.x)-0.5,w*0.62,grain/0.62);
    // Too fine to be told apart they are a veil that thins towards its edge.
    let fine=smoothstep(0.30,0.95,grain/0.62);
    // Where it thins out it is the single hairs that are missing.
    let ragged=thick+0.34*(rnd.y-0.5)+0.30*lock.x+0.22*small.y;
    let one=line*smoothstep(-0.03,0.05,reach-h);
    let veil=smoothstep(-0.16,0.20,0.72*mix(0.45,1.,thick)+0.45*lock.x+0.55*small.x+0.30*small.y-h);
    let cover=mix(one,veil*(1.-0.35*h),fine)*smoothstep(0.20,0.44,ragged)*smoothstep(0.01,0.12,thick);
    return vec2<f32>(cover,0.62+0.55*h+0.36*(1.-fine)*(rnd.z-0.5)+0.55*lock.x+0.25*small.x);
}

fn sunlight(i:u32,n:vec3<f32>,position:vec4<f32>)->f32 {
    if (lights.directional_lights[i].flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT)==0u {
        return 1.;
    }
    return shadows::fetch_directional_shadow(i,position,n,(view.view_from_world*position).z);
}

// How light the hair is by itself, 0 for black and brown to 1 for white.
fn paleness(c:vec3<f32>)->f32 {
    return smoothstep(0.10,0.50,max(c.r,max(c.g,c.b)));
}
// Light goes through fair hair and comes out deeper in colour the more of it
// it has passed. Its shades are honey and ash, where those of dark hair are
// black. `much` is how much more or less hair it has passed than usual.
fn steeped(c:vec3<f32>,much:f32)->vec3<f32> {
    let top=max(max(c.r,max(c.g,c.b)),0.02);
    let hue=c/top;
    // Even white hair is a little yellow inside.
    let deep=pow(min(hue,vec3<f32>(1.,0.985,0.95)),vec3<f32>(0.62));
    // What has little colour to deepen has the more grey instead.
    let plain=smoothstep(0.55,0.95,min(hue.g,hue.b));
    return c*pow(deep*mix(0.80,0.60,plain),vec3<f32>(max(much,-0.5)))*mix(1.,0.92,plain);
}

// Light glances off a strand all round it, in a band across the lock: once
// off its surface, white and towards the root, and once from inside, in the
// colour of the hair and towards the tip.
fn band(t:vec3<f32>,h:vec3<f32>,e:f32)->f32 {
    let d=dot(t,h);
    return pow(max(1.-d*d,0.),0.5*e);
}
fn hair_light(n:vec3<f32>,v:vec3<f32>,t:vec3<f32>,position:vec4<f32>,albedo:vec3<f32>,shade:f32)->vec3<f32> {
    let first=normalize(t+n*(0.10+0.11*shade));
    let second=normalize(t-n*(0.13-0.11*shade));
    let tint=albedo/max(max(albedo.r,max(albedo.g,albedo.b)),0.02);
    // What is fair already shines by itself. Its bands are narrower, and
    // broken up from strand to strand.
    let pale=paleness(albedo);
    let depth=sqrt(max(albedo.r,max(albedo.g,albedo.b)))*(1.-0.12*pale);
    let own=clamp(1.+(0.7+0.9*pale)*shade,0.25,2.);
    let narrow=mix(34.,52.,pale);
    var sum=vec3<f32>(0.);
    // Read once, before the loop: Mesa's software renderer (26.2) reads from
    // address zero here when all pixels it draws at a time are discarded.
    let count=lights.n_directional_lights;
    for (var i=0u; i<count; i++) {
        let l=lights.directional_lights[i].direction_to_light;
        let c=lights.directional_lights[i].color.rgb*view.exposure;
        let h=normalize(l+v);
        let facing=clamp(dot(n,l)*0.8+0.2,0.,1.);
        let through=pow(clamp(-dot(v,l),0.,1.),5.);
        let lobes=facing*own*(mix(vec3<f32>(1.),tint,0.35)*(0.018+0.022*pale)*band(first,h,170.)+tint*depth*(0.125+0.150*pale)*band(second,h,narrow))
            +tint*albedo*0.5*through;
        if max(lobes.r,lobes.g)>0.0004 {sum+=c*lobes*sunlight(i,n,position);}
    }
    let sky=lights.ambient_color.rgb*view.exposure;
    let up=normalize(vec3<f32>(0.,1.,0.)+0.55*v);
    sum+=sky*max(n.y*0.5+0.5,0.)*(mix(vec3<f32>(1.),tint,0.6)*0.012*band(first,normalize(up+v),80.)+0.06*tint*depth*band(second,normalize(up+v),20.));
    return sum;
}

// Light goes some way through skin, red the farthest. What it adds past the
// edge of a shade it takes from the light side. `n` is the shape of the skin
// and `fine` its surface with all pores, `round` how sharply it is curved
// there, and `thin` how much light comes through it from the other side.
fn scatter(n:vec3<f32>,fine:vec3<f32>,position:vec4<f32>,albedo:vec3<f32>,round:f32,thin:f32)->vec3<f32> {
    // Round a nose light comes farther than over a cheek.
    let far=vec3<f32>(0.40,0.17,0.10)*(1.+vec3<f32>(0.75,0.60,0.50)*round);
    var sum=vec3<f32>(0.);
    for (var i=0u; i<lights.n_directional_lights; i++) {
        let l=lights.directional_lights[i].direction_to_light;
        let raw=dot(n,l);
        let light=lights.directional_lights[i].color.rgb*view.exposure*0.3183;
        // Only a lamp with a shadow map tells what stands between.
        if thin>0.03 && raw<0.45 && (lights.directional_lights[i].flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT)!=0u {
            // It must have reached the other side, a little way towards it.
            let behind=smoothstep(0.45,-0.35,raw);
            let open=0.5*(sunlight(i,l,position+vec4<f32>(l*0.012,0.))+sunlight(i,l,position+vec4<f32>(l*0.026,0.)));
            let blood=pow(vec3<f32>(thin),vec3<f32>(1.35,2.6,3.7))*smoothstep(0.03,0.14,thin);
            sum+=light*sqrt(max(albedo,vec3<f32>(0.)))*blood*(0.95*behind*open);
        }
        if raw<-0.62 {continue;}
        let soft=clamp((vec3<f32>(raw)+far)/((1.+far)*(1.+far)),vec3<f32>(0.),vec3<f32>(1.));
        let more=soft-max(raw,0.);
        // Red has gone too far below to know of the pores.
        let bump=max(dot(fine,l),0.);
        let calm=(max(raw,0.)-bump)*vec3<f32>(0.62,0.30,0.16);
        // At the edge a face shades itself, which says nothing about others.
        let seen=mix(0.55,1.,smoothstep(-0.05,0.25,raw));
        // It takes away only where the sun is, and gives a little further.
        let here=sunlight(i,n,position);
        var around=vec3<f32>(here);
        if here<0.99 {
            // What shades it from nearby, a tip of hair, shades it softly.
            let side=normalize(cross(n,vec3<f32>(0.31,0.17,0.93)));
            let up=cross(n,side);
            var near=0.;
            for (var k=0u; k<3u; k++) {
                let a=2.0944*f32(k)+0.4;
                near+=sunlight(i,n,position+vec4<f32>(0.0045*(side*cos(a)+up*sin(a))+0.004*n,0.));
            }
            // Red reaches farther in under the edge of a shade.
            around=vec3<f32>(here)+max(near/3.-here,0.)*vec3<f32>(1.,0.70,0.58);
        }
        sum+=light*albedo*(seen*(max(more,vec3<f32>(0.))*around+min(more,vec3<f32>(0.))*here)
            +max(raw,0.)*(around-here)+calm*here);
    }
    return sum;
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
        let glint=exp2(-spread*620.)+0.012*exp2(-spread*24.);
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

// People are drawn as a painter would: what is dark goes deeper and colder,
// what is lit goes warmer. The world round them is left as it is.
fn painted(c:vec3<f32>)->vec3<f32> {
    let level=max(dot(c,vec3<f32>(0.30,0.59,0.11)),1e-4);
    // What is bright is held back, so that a face in the sun keeps its shape.
    let over=max(level-0.29,0.);
    let held=min(level,0.29)+over/(1.+over/0.46);
    let gain=pow(clamp(level/0.22,0.36,1.7),0.27)*held/level;
    let warm=smoothstep(0.03,0.42,level);
    // Colour is laid on a little thicker than it is found.
    let rich=max(mix(vec3<f32>(level),c,1.16),vec3<f32>(0.));
    return rich*gain*mix(vec3<f32>(0.99,0.985,1.01),vec3<f32>(1.045,0.995,0.92),warm);
}

// How a painter models a face before any light falls on it: the shade between
// the eye and the nose, down the walls of the nose, under its tip and under the
// lower lip, and the light along its back. `p` as for `orbit`.
fn modelled(p:vec2<f32>)->vec3<f32> {
    let x=abs(p.x);
    let y=p.y;
    let inner=hump((x-17.5)/6.5)*hump((y-4.5)/8.5);
    let under=hump((x-31.)/17.)*hump((y-10.)/5.);
    let wall=hump((x-10.5-0.05*max(-y,0.))/3.8)*hump((y+17.)/17.);
    let base=0.55*hump(x/15.)*hump((y+50.0)/2.8);
    let wing=hump((x-18.8)/2.4)*hump((y+42.)/6.5);
    let lip=hump(x/14.)*hump((y+84.5)/4.2);
    let ends=hump((x-26.)/3.6)*hump((y+68.)/3.4);
    let below=hump((x-29.)/15.)*hump((y+9.5)/4.);
    // The lids are thinner than other skin, and darker all the way round.
    let round=length(vec2<f32>((x-31.)/17.5,(y-1.2)/9.5));
    let ring=(1.-smoothstep(0.72,1.25,round));
    // The two holes of the nose, and the groove that sets off its wings.
    let hole=1.-smoothstep(0.55,1.15,length(vec2<f32>((x-8.0)/3.2,(y+45.0+0.10*(x-8.0))/1.6)));
    let round_wing=length(vec2<f32>((x-10.6)/7.2,(y+42.6)/8.6));
    let groove=hump((round_wing-1.02)/0.36)*smoothstep(11.5,17.5,x)*smoothstep(-49.,-45.,y);
    let dark=0.60*hole+0.52*groove+0.30*hump((x-10.8)/2.)*hump((y+37.5)/4.)+0.46*inner+0.22*under+0.20*wall+0.26*base+0.12*wing+0.16*lip+0.22*ends+0.10*below+0.36*ring
        +0.42*hump((x-46.5)/3.6)*hump((y-0.8+0.30*(x-47.5))/2.7)+0.26*hump((x-15.8)/2.4)*hump((y+1.2)/2.8)
        +0.26*hump((x-34.)/12.)*hump((y-8.6)/1.9);
    let light=0.13*hump(x/3.4)*hump((y+15.)/19.)+0.10*hump(x/4.5)*hump((y+38.)/4.5)
        +0.06*hump(x/22.)*hump((y-38.)/15.)+0.07*hump(x/11.)*hump((y+95.)/7.)
        +0.12*hump((x-14.)/2.6)*hump((y+40.)/3.);
    // Blood lies in patches under it, nowhere quite even.
    let patches=cloud(p*0.13+vec2<f32>(9.*living.lids.w,3.)).x;
    let fine=cloud(p*0.55+vec2<f32>(3.,9.*living.lids.w)).x;
    let mottle=vec3<f32>(1.)+vec3<f32>(0.07,0.14,0.13)*patches+vec3<f32>(0.06,0.08,0.08)*fine;
    return (vec3<f32>(1.)-vec3<f32>(0.86,1.,1.)*min(dark,0.93))*(1.+light)*mottle;
}

// What makes one skin unlike the next: blood in the cheeks and the nose,
// freckles, a few moles and, on a man, the beard that he shaved off.
struct Marks {
    tint:vec3<f32>,
    slope:vec2<f32>,
    rough:f32,
}
fn freckles(p:vec2<f32>,size:f32,much:f32,grain:f32)->f32 {
    let q=p/size+0.30*sin(p.yx*0.21+size);
    let i=floor(q);
    let h=hash3(i+vec2<f32>(living.lids.w*255.,size*13.));
    if h.z>much {return 0.;}
    let g=hash3(i+vec2<f32>(17.,living.lids.w*255.));
    let r=0.09+0.21*g.x*g.x;
    let soft=0.55*r+0.6*grain/size;
    let d=(fract(q)-0.28-0.44*h.xy)*vec2<f32>(0.85+0.3*g.y,1.);
    return (0.35+0.65*g.z)*(1.-smoothstep(max(r-soft,0.),r+soft,length(d)))*r/(r+0.35*grain/size);
}
// What somebody was born with, `v` of the way to nothing or to `top`.
fn moved(born:f32,v:f32,top:f32)->f32 {
    return select(mix(born,top,v),born*(1.+v),v<0.);
}
// An old cut: how far a point is along it, how near, and its slope. Pale
// skin that pulls together, a little higher than what is round it.
fn scar(p:vec2<f32>,kind:f32,grain:f32)->vec4<f32> {
    var a=vec2<f32>(37.,27.);
    var b=vec2<f32>(28.,8.5);
    var w=1.0;
    if kind>1.5 {a=vec2<f32>(35.,-22.); b=vec2<f32>(53.,-46.);}
    if kind>2.5 {a=vec2<f32>(45.,-9.); b=vec2<f32>(33.,-76.); w=1.25;}
    if kind>3.5 {a=vec2<f32>(-13.,-13.); b=vec2<f32>(15.,-26.);}
    if kind>4.5 {a=vec2<f32>(9.,-52.); b=vec2<f32>(14.,-77.); w=0.9;}
    if kind>5.5 {a=vec2<f32>(-9.,-84.); b=vec2<f32>(-20.,-103.);}
    let way=b-a;
    let long=length(way);
    let dir=way/long;
    let t=dot(p-a,dir)/long;
    if t<-0.1 || t>1.1 {return vec4<f32>(0.);}
    let side=vec2<f32>(-dir.y,dir.x);
    let d=dot(p-a,side)+0.9*sin(t*7.+kind)+0.35*sin(t*31.+2.*kind);
    let shown=max(w*(0.55+0.65*sin(3.14159*clamp(t,0.,1.))),0.8*grain);
    let ends=smoothstep(-0.03,0.10,t)*(1.-smoothstep(0.88,1.03,t));
    let on=hump(d/shown)*ends;
    let rim=hump((abs(d)-1.9*shown)/(0.8*shown))*ends;
    return vec4<f32>(on,rim,side*(-0.55*on*d/shown));
}
// The skin of a face laid flat, in millimetres: `p` is what is seen of it from
// the front, where all from the temple to the ear lies on one line, and `u`
// goes on round the side at two fifths of the pace. Without it whatever is
// fine on the skin would be drawn out into long streaks there.
fn unrolled(p:vec2<f32>,u:f32)->vec2<f32> {
    let x=(u-0.5)*190.;
    return vec2<f32>(p.x+2.5*(x-p.x),p.y);
}

// Where hair grows out of the forehead: how much of its colour the skin has
// there, and how much light the hair over it takes. `p` as for `orbit`.
fn growth(p:vec2<f32>,grain:f32)->vec2<f32> {
    let above=smoothstep(18.,36.,p.y);
    if above<=0. || living.roots.w<=0. {return vec2<f32>(0.);}
    // The same line as that of the cap of hair, see `Comb::base`.
    let high=clamp((p.y-22.)/117.,-1.,1.);
    let bend=acos(high);
    let a=abs(asin(clamp(p.x/(87.*max(sin(bend),0.2)),-1.,1.)));
    let own=living.lids.w*50.;
    let edge=1.24-living.born[1].z*smoothstep(1.35,0.55,a)+0.49*smoothstep(0.40,1.38,a)
        +0.018*sin(p.x*0.085)+0.03*(cloud(p*0.16+own).x);
    // So many millimetres below that line.
    let d=(bend-edge)*117.+3.5;
    let shade=0.8*exp(-max(d,0.)/7.);
    // Roots stand close under the line and thin out into down.
    let lane=p.x/0.85+0.55*sin(p.y*0.35+p.x*0.21)+0.16*(p.y-60.)*p.x*0.012;
    let id=floor(lane);
    let rnd=hash3(vec2<f32>(id+31.,floor(own)+5.));
    let end=1.5+9.*rnd.x*rnd.x;
    let hair=thread(fract(lane)-0.5-0.3*(rnd.y-0.5),0.20*sqrt(clamp((end-d)/end,0.,1.)),grain/0.85);
    let full=1.-smoothstep(-2.5,1.8,d);
    return vec2<f32>(max(full,0.75*hair*step(d,end)),shade)*above;
}
// What is painted on the skin, `p` in millimetres of the face at rest: its
// colour, and how much of it there is.
fn daub(p:vec2<f32>,grain:f32)->vec4<f32> {
    let all=i32(living.born[1].w+0.5);
    let kind=all%10;
    let dye=(all/10)%10;
    let lids=all/100;
    let x=abs(p.x);
    let y=p.y;
    // Drawn by hand: no edge is straight, and the skin shows through it.
    let hand=cloud(p*0.23+living.lids.w*31.);
    let dry=cloud(p*vec2<f32>(0.9,1.3)+4.).x*(1.-smoothstep(0.5,1.5,grain));
    let soft=0.30+0.7*grain;
    var out=vec4<f32>(0.);
    if kind>0 {
        // How far inside what is painted a point lies.
        var d=-9.;
        let w=1.3*hand.x;
        if kind==1 {
            let s=y+19.-0.26*(x-46.);
            let ends=min(x-33.-2.*hand.y,67.-x);
            d=min(max(2.5-abs(s+2.),2.5-abs(s+11.5)),ends);
        } else if kind==2 {
            d=min(9.5+0.05*x-abs(y-1.5),72.-x);
        } else if kind==3 {
            let s=min(x,abs(x-8.5));
            d=min(1.35-s,min(-78.5-y,y+112.-0.4*x));
        } else if kind==4 {
            // Over the brows, and down the cheeks from the corner of the eye.
            for (var i=0;i<5;i++) {
                let k=f32(i);
                let brow=vec2<f32>(9.+9.5*k,25.5+4.2*sin(0.62*k+0.5)-0.45*k*k);
                let cheek=vec2<f32>(39.+3.2*k,-17.-7.2*k);
                d=max(d,1.75-distance(vec2<f32>(x,y),brow));
                if i<3 {d=max(d,1.75-distance(vec2<f32>(x,y),cheek));}
            }
        } else if kind==5 {
            d=max(3.3-distance(p,vec2<f32>(0.,33.)),min(1.15-x,min(26.-y,y-3.)));
        } else {
            d=min(-15.+0.10*x-y+1.5*hand.y,y+122.);
        }
        let much=smoothstep(-soft,soft,d+w*0.6);
        var tint=vec3<f32>(0.72,0.69,0.62);
        if dye==1 {tint=vec3<f32>(0.36,0.205,0.070);}
        if dye==2 {tint=vec3<f32>(0.205,0.040,0.022);}
        if dye==3 {tint=vec3<f32>(0.035,0.085,0.21);}
        if dye==4 {tint=vec3<f32>(0.020,0.018,0.017);}
        out=vec4<f32>(tint,much*clamp(select(0.80,0.66,kind==6||kind==2)+0.6*dry+0.35*hand.x+0.25*cloud(p*0.09+7.).x,0.,0.94));
    }
    if lids>0 && x>10. && x<58. && y>-16. && y<20. {
        let t=(x-31.)/13.5;
        let c=clamp(t,-1.,1.);
        let arc=sqrt(max(1.-c*c,0.));
        let u=y-1.35*c-4.7*arc;
        let v=1.35*c-4.3*arc-y;
        let inside=smoothstep(-1.12,-0.80,t)*(1.-smoothstep(0.96,1.14,t));
        let upper=step(1.35*c,y);
        var much=0.;
        var tint=vec3<f32>(0.012,0.011,0.012);
        if lids<4 {
            // Powder on the lid, as far as a little over its fold.
            let fold=living.lids.x+1.28*c-3.52*c*c-living.lids.y*(1.38+0.76*c);
            much=0.72*upper*smoothstep(-1.10,-0.5,t)*(1.-smoothstep(0.85,1.30,t))*(1.-smoothstep(-1.,4.2,y-fold));
            tint=vec3<f32>(0.33,0.085,0.030);
            if lids==2 {tint=vec3<f32>(0.030,0.150,0.105);}
            if lids==3 {tint=vec3<f32>(0.130,0.025,0.070);}
            much*=0.90+0.4*dry;
        } else {
            let thick=select(select(1.5,1.9,lids==5),2.3,lids==6)*(0.62+0.38*smoothstep(-0.8,0.7,t));
            much=0.92*inside*max(upper*(1.-smoothstep(thick-soft,thick+soft,u)),
                (1.-upper)*(1.-smoothstep(0.7-soft,0.9+soft,v))*0.85);
            if lids==5 {
                // The line goes on past the corner, and up.
                let s=x-43.;
                let way=abs(y-1.6-0.42*s);
                much=max(much,0.92*smoothstep(-1.5,0.5,s)*(1.-smoothstep(8.,9.,s))
                    *(1.-smoothstep(-soft,soft,way-1.25*(1.-s/9.))));
            }
            if lids==6 {
                let haze=exp(-max(u,0.)/3.2)*upper+exp(-max(v,0.)/2.6)*(1.-upper);
                much=max(much,0.74*haze*smoothstep(-1.25,-0.6,t)*(1.-smoothstep(0.9,1.5,t)));
            }
        }
        out=vec4<f32>(mix(out.rgb,tint,much/max(max(much,out.a),1e-4)),max(much,out.a));
    }
    return out;
}
fn marks(p:vec2<f32>,flat:vec2<f32>,grain:f32,light:f32)->Marks {
    let x=abs(p.x);
    let y=p.y;
    let own=living.lids.w;
    let at=flat+vec2<f32>(own*71.,own*37.);
    let wide=cloud(at*0.10).x;
    let mid=cloud(at*0.31).x;
    let near=1.-smoothstep(0.55,1.3,grain);
    var a=vec3<f32>(0.);
    var b=vec3<f32>(0.);
    if near>0. {
        a=cloud(at*0.95);
        b=cloud(at.yx*2.1+5.);
    }
    let speck=near*(a.x+0.7*b.x);
    let cheek=hump((x-41.)/23.)*hump((y+31.)/21.);
    let nose=hump(x/12.)*hump((y+37.)/12.);
    let zones=0.55*cheek+0.80*nose+0.45*hump(x/15.)*hump((y+101.)/10.)+0.30*hump(x/38.)*hump((y-40.)/20.);
    let ruddy=clamp(zones*(0.80+0.8*wide+0.55*mid+0.6*speck)*moved(0.50+0.55*fract(own*7.3),living.born[0].z,1.75),0.,1.7);
    var out:Marks;
    out.tint=vec3<f32>(1.)-vec3<f32>(0.03,0.34,0.38)*ruddy;
    out.tint*=vec3<f32>(1.)-vec3<f32>(0.10,0.22,0.22)*(speck+0.6*mid);
    // The brighter the skin, the more the sun writes on it.
    let sunny=max(hump((x-22.)/27.)*hump((y+23.)/18.),0.55*hump(x/44.)*hump((y-40.)/22.))+0.10;
    let much=min(sunny+0.25*max(living.born[0].x,0.),1.)*moved(0.10+0.85*smoothstep(0.35,1.,fract(own*5.1)),living.born[0].x,1.35);
    // Whoever wants them has them on darker skin too.
    let fair=max(smoothstep(0.07,0.24,light),0.7*max(living.born[0].x,0.));
    if grain<1.6 && fair>0. {
        let f=min(freckles(flat,4.6,0.75*much,grain)+freckles(flat+31.,2.9,0.95*much,grain),1.);
        out.tint*=vec3<f32>(1.)-vec3<f32>(0.25,0.45,0.55)*f*fair;
    }
    let count=u32(moved(1.+4.99*fract(own*3.7),living.born[0].y,11.));
    for (var i=0u;i<count;i++) {
        let h=hash3(vec2<f32>(f32(i)*7.+3.,floor(own*255.)+0.5));
        let spot=vec2<f32>(mix(-60.,60.,h.x),mix(-98.,46.,h.y));
        let r=0.50+0.60*h.z;
        let clear=step(1.,length((vec2<f32>(abs(spot.x),spot.y)-vec2<f32>(31.,2.))/vec2<f32>(19.,13.)))
            *step(1.,length((spot-vec2<f32>(0.,-67.))/vec2<f32>(29.,13.)));
        let m=(1.-smoothstep(r-0.25-0.4*grain,r+0.25+0.4*grain,distance(p,spot)))*clear*min(1.,r/(0.7*grain));
        out.tint*=vec3<f32>(1.)-vec3<f32>(0.60,0.74,0.78)*m;
    }
    out.slope=near*(0.070*a.yz+0.060*b.zy);
    out.rough=0.07*speck;
    if living.born[1].x>0.5 {
        let cut=scar(p,living.born[1].x,grain);
        out.tint*=mix(vec3<f32>(1.),vec3<f32>(1.20,1.02,0.98),cut.x)*(vec3<f32>(1.)-vec3<f32>(0.10,0.30,0.28)*cut.y);
        out.slope+=cut.zw;
        out.rough-=0.12*cut.x;
    }
    if living.build.y>0.5 {
        let lips=length(vec2<f32>(x/27.,(y+67.)/9.5));
        let above=hump(x/24.)*smoothstep(-47.,-54.,y)*(1.-smoothstep(-62.,-66.,y));
        let jaw=smoothstep(-66.+0.55*max(x-26.,0.),-84.+0.75*max(x-26.,0.),y);
        let there=max(above,jaw)*smoothstep(0.85,1.15,lips)*(1.-smoothstep(-128.,-142.,-abs(y)))*smoothstep(-150.,-118.,y);
        let s=there*(0.35+0.65*fract(own*11.7))*(0.85+0.9*wide);
        let c=p/0.78;
        let dots=near*(hash3(floor(c)+3.).x-0.5);
        out.tint*=vec3<f32>(1.)-vec3<f32>(0.36,0.33,0.27)*clamp(s*(1.+0.9*dots),0.,1.);
        out.rough+=0.10*s;
    }
    return out;
}

// The red of the lips, `p` as for `orbit`: how it darkens and lightens, and
// the slope of its creases. The upper lip turns away from the light and the
// lower one towards it, they meet in a dark line, and both are folded across.
fn lips(p:vec2<f32>,grain:f32)->vec4<f32> {
    let x=abs(p.x);
    let y=p.y+67.;
    let own=living.lids.w*9.;
    let ends=1.-smoothstep(15.,24.,x);
    let near=1.-smoothstep(0.55,1.35,grain);
    // They fan out from the middle.
    let q=p.x*(1.-0.018*abs(y))+0.22*sin(y*0.9+p.x*0.7);
    let wide=cloud(vec2<f32>(q*0.62+own,y*0.10+3.*step(0.,y)));
    let fine=cloud(vec2<f32>(q*1.55+own,y*0.16+9.));
    let folds=near*0.55*(wide.x+0.65*fine.x)*(1.-smoothstep(4.,9.,abs(y+1.)));
    var v=1.-0.13*smoothstep(-0.2,2.5,y)*(0.55+0.45*ends);
    v+=0.13*hump(x/9.)*hump((y+4.6)/2.2)+0.07*hump((x-4.5)/2.6)*hump((y-4.)/1.4);
    v*=1.-0.55*hump(y/0.85)*ends;
    v*=1.-0.18*smoothstep(12.,21.,x);
    return vec4<f32>(v*(1.+0.42*min(folds,0.12)),0.30*max(-folds,0.),
        near*0.5*(0.62*0.30*wide.y+1.55*0.13*fine.y),folds);
}

struct Drawn {
    @location(0) color:vec4<f32>,
#ifdef SAMPLED
    @builtin(sample_mask) mask:u32,
#endif
}

struct Iris {
    tint:vec3<f32>,
    // Where on the picture of the iris this is: out from the middle, and
    // round it.
    r:f32,
    a:f32,
    // How far out it is in truth.
    away:f32,
}
// Even noise round a circle, in `count` steps.
fn round_noise(a:f32,count:f32,own:f32)->f32 {
    let t=(a/6.2831853+0.5)*count;
    let i=floor(t);
    let f=fract(t);
    let x=hash3(vec2<f32>(i%count+own,count)).x;
    let y=hash3(vec2<f32>((i+1.)%count+own,count)).x;
    return mix(x,y,f*f*(3.-2.*f))-0.5;
}
// What is seen of the iris at the point q of the cornea, where the radius of
// the iris is one and a pixel is `grain` wide.
fn iris(q:vec2<f32>,n:vec3<f32>,turn:vec4<f32>,v:vec3<f32>,uv:vec2<f32>,grain:f32)->Iris {
    // How the eye is turned: its right is given, and how far the normal leans
    // up tells the rest.
    let ex=normalize(turn.xyz);
    let m=n-ex*dot(n,ex);
    let mm=max(dot(m,m),1e-4);
    let nz=sqrt(max(mm-turn.w*turn.w,1e-4));
    let ey=(turn.w*m-nz*cross(ex,m))/mm;
    let ez=cross(ex,ey);
    let to=normalize(vec3<f32>(dot(v,ex),dot(v,ey),max(dot(v,ez),0.12)));
    // Bent by the cornea, the look goes on to the iris, which is deepest in
    // the middle and meets the cornea at its rim.
    let rim=length(q);
    let into=refract(-to,normalize(vec3<f32>(q*0.74,1.)),0.749);
    let deep=0.46*max(1.-rim*rim,0.);
    let hit=q+into.xy/max(-into.z,0.35)*deep;
    let r=length(hit);
    let a=atan2(hit.y,hit.x);
    // The pupil draws the fibres out or lets them together.
    let pupil=skin.z;
    let s=(r-pupil)/(1.-pupil);
    let source=select(0.405+0.595*s,0.33*r/pupil,s<0.);
    let own=skin.w;
    // The fibres of no two people run alike.
    let bent=a+select(0.,own*0.37+0.10*round_noise(a,7.,own)*(1.-s),own>0. && r<1.);
    let origin=select(hit,vec2<f32>(cos(bent),sin(bent))*source,r>1e-4 && r<1.);
    let tall=atlas.y*atlas.z;
    let to_uv=44./vec2<f32>(atlas.x,tall);
    let size=grain*to_uv*0.6;
    let shown=textureSampleGrad(base_color_texture,base_color_sampler,uv+(origin-q)*to_uv,
        vec2<f32>(size.x,0.),vec2<f32>(0.,size.y)).rgb;
    // The picture has the shade of the lids in it, which does not turn.
    let lit=(0.81-0.36*hit.y)/max(0.81-0.36*origin.y,0.4);
    var tint=shown*mix(1.,lit*lit,smoothstep(0.,0.10,s)*(1.-smoothstep(0.90,1.,r)));
    let inside=1.-smoothstep(0.86,1.,r);
    if own>0. && s>0. && s<1. && inside>0. {
        let kind=hash3(vec2<f32>(own,3.));
        let more=hash3(vec2<f32>(own,11.));
        // Bundles of fibres, broad and narrow.
        let bundle=round_noise(bent+0.12*sin(s*5.+own),floor(9.+9.*kind.x),own)
            +0.7*round_noise(bent-0.08*sin(s*9.),floor(23.+14.*kind.y),own+40.);
        // The inner ring is another colour than the outer one, more in some.
        let collar=0.24+0.20*kind.z+0.09*round_noise(a,floor(11.+8.*more.x),own+80.);
        let inner=1.-smoothstep(collar-0.09,collar+0.05,s);
        let ridge=exp(-pow((s-collar)/0.055,2.));
        let warm=mix(vec3<f32>(0.94),vec3<f32>(1.40,1.08,0.76),more.y);
        // Where fibres part one sees into the dark behind them.
        let cells=floor(9.+7.*more.z);
        let t=(bent/6.2831853+0.5)*cells;
        let h=hash3(vec2<f32>(floor(t)%cells+own,57.));
        let place=vec2<f32>((fract(t)-0.5)/(0.24+0.16*h.x),(s-collar-0.10-0.20*h.y)/(0.09+0.09*h.z));
        let crypt=(1.-smoothstep(0.45,1.,length(place)))*step(h.x,0.25+0.5*kind.y);
        // A wide pupil folds the outer iris in rings.
        let fold=smoothstep(0.42,0.62,s)*(1.-smoothstep(0.86,0.97,s))
            *sin(s*(34.+12.*kind.x)+2.2*round_noise(a,5.,own+120.))*smoothstep(0.28,0.55,pupil);
        // One or two have a freckle there.
        let spot=vec2<f32>(cos(own*2.4),sin(own*2.4))*(0.62+0.2*more.x);
        let freckle=(1.-smoothstep(0.035,0.075,length(hit-spot)))*step(0.72,more.z);
        // Silken with fine fibres, starred with gaps, or ringed: each has
        // more of one than of the others.
        let star=smoothstep(0.35,0.85,kind.y);
        let ringed=smoothstep(0.35,0.85,kind.z);
        let light=1.95+(0.60+0.62*star)*bundle*(0.5+0.5*s)+(0.10+0.42*ringed)*ridge
            -(0.25+0.45*star)*crypt+(0.08+0.10*ringed)*fold-0.30*ringed*smoothstep(0.55,0.95,s);
        let deeper=mix(vec3<f32>(1.),vec3<f32>(0.80,0.86,0.96),kind.x);
        tint=mix(tint,tint*mix(deeper,warm,inner)*light*(1.-0.62*freckle),inside);
    }
    if r<1.05 && lights.n_directional_lights>0u {
        // The cornea throws the light across: the side away from the lamp is
        // lit from within, and under the rim towards it lies its shade.
        let l=lights.directional_lights[0].direction_to_light;
        let side=vec2<f32>(dot(l,ex),dot(l,ey));
        let far=-dot(hit,side)/max(length(side),0.35);
        let rises=max(dot(l,ez),0.)*smoothstep(0.,0.25,s)*(1.-smoothstep(0.80,1.03,r));
        tint*=1.+rises*(0.62*max(far,0.)*(0.4+0.6*r)-0.30*max(-far,0.));
    }
    // The edge of the pupil is dark and a little uneven.
    let edge=pupil+0.010*sin(a*13.+own)+0.007*sin(a*29.);
    let soft=0.018+0.7*grain;
    tint=mix(vec3<f32>(0.0030,0.0022,0.0052),tint,smoothstep(edge-soft,edge+soft,r));
    return Iris(tint,select(source,r,r>=1.),bent,r);
}

@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->Drawn {
    var pbr=pbr_input_from_standard_material(in,front);
    let strip=floor(in.uv.y*atlas.z);
    let uv=vec2<f32>((in.uv.x*atlas.x-0.5)/(atlas.x-1.),
                     (fract(in.uv.y*atlas.z)*atlas.y-1.5)/(atlas.y-3.));
    var alpha=1.;
    var softness=0.;
    var mask=15u;
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    // The ways to the left and up on the skin. They come from its rounded
    // normal and not from the triangle a pixel lies in: those are flat, and
    // where two of them met all fine relief would break along a line.
    var level=array<vec3<f32>,2>(vec3<f32>(1.,0.,0.),vec3<f32>(0.,1.,0.));
#ifdef VERTEX_TANGENTS
    {
        let n=normalize(in.world_normal);
        let t=in.world_tangent.xyz;
        level[0]=normalize(t-n*dot(t,n)+vec3<f32>(1e-6,0.,0.));
        level[1]=cross(n,level[0]);
    }
#endif
    var tear=Water(vec2<f32>(0.),0.,0.,0.);
    var film=pbr;
    var bare=1.;
    var reflection=vec3<f32>(0.);
    if atlas.w>1.5 {
        if strip==skin.x {
            let grain=length(vec2<f32>(dx.x,dy.x));
            alpha=lash(wide(uv),in.color.a,grain);
            if alpha<0.04 {discard;}
            pbr.material.perceptual_roughness=0.9;
            pbr.material.reflectance=vec3<f32>(0.);
            pbr.material.metallic=0.;
        } else if strip!=skin.y {
            reflection=film_light(pbr.N,pbr.V,in.world_position,in.color.a);
            // The fibres of the iris, finer than its picture holds them.
            let at=uv.x*(atlas.x-1.);
            let q=vec2<f32>(at-128.*floor(at/128.)-63.5,uv.y*(atlas.y-3.)-62.5)/44.;
            let grain=length(fwidth(q));
            // Close by, the iris is seen where it lies: behind the cornea.
            var r=length(q);
            var a=atan2(q.y,q.x);
            var away=r;
            let depth=1.-smoothstep(0.07,0.15,grain);
#ifdef VERTEX_TANGENTS
            if depth>0. && r<1.25 {
                let seen=iris(q,in.world_normal,in.world_tangent,pbr.V,in.uv,grain);
                let tint=mix(pbr.material.base_color.rgb,seen.tint*in.color.rgb,depth);
                pbr.material.base_color=vec4<f32>(tint,pbr.material.base_color.a);
                r=mix(r,seen.r,depth);
                away=mix(away,seen.away,depth);
                a=seen.a;
            }
#endif
            let fine=1.-smoothstep(0.010,0.045,grain/max(r,0.2));
            let ring=smoothstep(0.38,0.50,r)*(1.-smoothstep(0.80,0.97,r));
            if fine*ring>0. {
                let wind=0.05*sin(r*17.+3.*a)+0.03*sin(r*31.-5.*a);
                let fibre=0.60*cos((a+wind)*64.)+0.40*cos((a-wind)*101.+4.*r)+0.35*cos(a*37.+r*22.);
                pbr.material.base_color*=vec4<f32>(vec3<f32>(1.+0.23*fine*ring*fibre),1.);
            }
            if living.build.w>0. {
                // A mixed colour takes over what is lighter and darker there.
                let was=pbr.material.base_color.rgb;
                let much=dot(was,vec3<f32>(0.30,0.59,0.11))/0.37;
                let there=1.-smoothstep(0.88,1.02,away);
                pbr.material.base_color=vec4<f32>(mix(was,living.build.rgb*much,there),pbr.material.base_color.a);
            }
            if living.tone.y>0. {
                // Eyes that see nothing: the pupils have gone wide, and the
                // film over them has dried and clouded.
                let gone=living.tone.y;
                pbr.material.base_color*=vec4<f32>(vec3<f32>(1.-0.93*gone*(1.-smoothstep(0.50,0.66,away))),1.);
                pbr.material.base_color=mix(pbr.material.base_color,
                    vec4<f32>(0.42*pbr.material.base_color.rgb+vec3<f32>(0.105,0.108,0.104),1.),0.62*gone);
                pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.72,gone);
                reflection*=1.-0.88*gone;
            }
            // Pigment is below the steeper optical surface of the clear film.
            pbr.N=normalize(mix(pbr.N,pbr.V,0.54));
        }
    } else if atlas.w>0.5 {
        var shade=0.;
        var pit=0.;
        // Outwards from the head on both sides of a lock.
        pbr.N=normalize(in.world_normal);
        // The way the strands run.
#ifdef VERTEX_TANGENTS
        let along=normalize(cross(pbr.N,in.world_tangent.xyz)+vec3<f32>(0.,1e-6,0.));
#else
        let along=vec3<f32>(0.,-1.,0.);
#endif
        if in.color.a>0.01 {
            // The strands are drawn here, as fine as the picture can show
            // them. Those of the atlas are finer, and would turn into a weave.
            pbr.material.base_color=vec4<f32>(0.92*in.color.rgb,1.);
            let k=lock_of(uv,dx,dy,in.color.a);
            let whole=in.color.a>1.5;
#ifdef SAMPLED
            mask=0u;
            for (var i=0u;i<4u;i++) {
                let o=SAMPLES[i];
                if whole || covered(uv+dx*o.x+dy*o.y,k) {mask|=1u<<i;}
            }
            if mask==0u {discard;}
#else
            if !whole && !covered(uv,k) {discard;}
#endif
            let at=lane(uv,k).x;
            // Where the head turns away from the eye a few strands are left,
            // so that no edge of the mesh draws its outline.
            let rim=1.-smoothstep(0.06,0.36,abs(dot(pbr.N,pbr.V)));
            if !whole && strand_seed(floor(at),k).y<0.22*rim {discard;}
            // Strands as fine as pixels lose what tells one from the next.
            let seen=1.-smoothstep(0.26,0.50,k.grain);
            // One strand passes into the next: they lie on each other.
            let next=smoothstep(0.15,0.85,fract(at));
            shade=strand_seed(floor(at),k).z;
            if seen>0.05 {shade=mix(shade,strand_seed(floor(at)+1.,k).z,next);}
            shade=1.05*(shade-0.5)*(0.10+0.90*seen);
            // It is dark between them.
            let gap=2.*abs(fract(at)-0.5);
            shade-=0.26*seen*(gap*gap*gap-0.25);
            if !k.few {
                // The cords it lies in are round, each a little lighter or
                // darker than the next, and no light gets in between them.
                // From afar all of that is finer than a pixel.
                let apart=1.-smoothstep(0.20,0.55,k.grain/k.count*k.cords*0.5);
                if apart>0. {
                let c=cord(uv,k);
                let deep=smoothstep(0.45,1.,abs(c.x));
                shade+=apart*(0.85*(c.z-0.5)+0.62*(1.-c.x*c.x)-0.06);
                pit=select(0.66,0.34,whole)*apart*deep*deep;
                pbr.N=normalize(pbr.N+0.62*apart*c.x*cross(pbr.N,along));
                // Wisps lie in each cord, and thinner ones in those, as long as
                // they can be seen. They wind, so that no line runs all along.
                let own=k.tile*7.;
                var way=c.x*2.6+c.y*11.+0.45*sin(uv.y*3.4+c.y)+0.16*sin(uv.y*8.3+c.y*2.7);
                var many=2.6;
                var much=0.95;
                for (var i=0;i<3;i++) {
                    let fine=1.-smoothstep(0.20,0.50,many*k.grain/k.count*k.cords);
                    if fine>0. {
                        let id=floor(way);
                        let h=fract(way);
                        let d=hash3(vec2<f32>(id+91.+37.*f32(i),own)).x;
                        let e=hash3(vec2<f32>(id+92.+37.*f32(i),own)).x;
                        shade+=much*fine*(mix(d,e,smoothstep(0.25,0.75,h))-0.5);
                        // A thin dark line where one goes under the next.
                        shade-=0.30*much*fine*(hump((h-0.5)/0.16)*step(0.5,d)-0.14);
                    }
                    way=way*2.7+0.35*sin(uv.y*(5.+3.*f32(i))+way);
                    many*=2.7;
                    much*=0.86;
                }
                }
            }
            pbr.N=normalize(pbr.N+0.30*seen*(fract(at)-0.5)*cross(pbr.N,along));
        }
        let pale=paleness(pbr.material.base_color.rgb);
        // Fair hair shows its shape by its shades alone, for it has no dark
        // of its own: deep at the root, in the gaps and on the strands below.
        let root=select(1.-smoothstep(0.02,0.42,uv.y),0.35,in.color.a>1.5);
        let steep=0.55+1.25*root-1.8*clamp(shade,-1.2,0.9)+2.4*pit;
        let fair=steeped(pbr.material.base_color.rgb*0.53,steep);
        let dark=pbr.material.base_color.rgb*(vec3<f32>(1.)+clamp(shade,-1.4,1.4)*vec3<f32>(0.42,0.39,0.35));
        pbr.material.base_color=vec4<f32>(mix(dark,fair*(1.+0.44*clamp(shade,-1.4,1.4)),pale),1.);
        pbr.material.base_color*=vec4<f32>(vec3<f32>(1.)-pit*mix(vec3<f32>(0.94,1.,1.),vec3<f32>(0.62,0.72,0.82),pale),1.);
        pbr.material.perceptual_roughness=0.72;
        reflection=hair_light(pbr.N,pbr.V,along,in.world_position,pbr.material.base_color.rgb,shade)*(1.-pit);
    } else {
        let face=strip==skin.x || (strip>=skin.y && strip<skin.y+4.);
        let body=strip==skin.z || (strip>=skin.w && strip<skin.w+4.);
        let footprint=fwidth(uv);
        if strip==1. && in.color.a>1.9 {
#ifdef VERTEX_UVS_B
            let k=floor(in.color.a-1.);
            let grain=max(length(vec2<f32>(dpdx(in.uv_b.x),dpdy(in.uv_b.x))),0.6*length(fwidth(in.uv_b)));
            let hair=bristle(in.uv_b,k/BEARD_LAYERS,clamp((in.color.a-1.-k)/0.9,0.,1.),grain);
            alpha=hair.x;
            // Seen along the skin one would look in between the layers.
            alpha*=mix(1.,smoothstep(0.04,0.42,abs(dot(normalize(in.world_normal),pbr.V))),smoothstep(0.25,0.7,k/BEARD_LAYERS));
            if alpha<0.05 {discard;}
            pbr.N=normalize(in.world_normal)*select(-1.,1.,front);
            pbr.material.base_color=vec4<f32>(in.color.rgb*hair.y,1.);
            pbr.material.perceptual_roughness=0.78;
            pbr.material.reflectance=vec3<f32>(0.18);
            let along=normalize(cross(pbr.N,cross(vec3<f32>(0.02,-1.,0.05),pbr.N)));
            reflection=0.7*hair_light(pbr.N,pbr.V,along,in.world_position,pbr.material.base_color.rgb,hair.y-0.9);
#endif
        } else if strip==1. {
            // The bed of a brow carries all its hairs. Thin strips beside it
            // stand off the skin.
            let at=wide(uv);
            alpha=select(0.76*smoothstep(0.,0.23,at.y)*(1.-smoothstep(0.56,1.,at.y)),
                brow(at)*smoothstep(-0.02,0.04,at.y)*(1.-smoothstep(0.90,1.,at.y)),in.color.a<0.5);
            pbr.material.base_color=vec4<f32>(in.color.rgb,1.);
            if alpha<0.012 {discard;}
            pbr.material.perceptual_roughness=0.85;
            pbr.material.reflectance=vec3<f32>(0.2);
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
            var size=footprint*scale;
#ifdef VERTEX_UVS_B
            if face && in.uv_b.y>-150. {size.x=fwidth(unrolled(in.uv_b,uv.x).x);}
#endif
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
                var mm=select(uv*scale,vec2<f32>(uv.x*190.,22.*slope),face);
#ifdef VERTEX_UVS_B
                if face && in.uv_b.y>-150. {mm.x=unrolled(in.uv_b,uv.x).x+95.;}
#endif
                let p=mat2x2<f32>(1.27,0.64,-0.64,1.27)*mm
                    +0.34*sin(mm.yx*0.89+mm*0.31);
                var fine=1.;
#ifdef VERTEX_UVS_B
                // The skin of the lids has hardly any.
                if face {fine=1.-0.8*exp(-pow((abs(in.uv_b.x)-31.)/17.,4.)-pow((in.uv_b.y-0.5)/9.5,4.));}
#endif
                let pore=pore_field(p)*resolve*softness*amount*fine;
#ifdef VERTEX_TANGENTS
                let t=in.world_tangent.xyz;
                let b=cross(pbr.N,t);
                let grad=vec2<f32>(0.894*pore.x+0.45*pore.y,0.894*pore.y-0.45*pore.x);
                pbr.N=normalize(pbr.N+(t*grad.x+b*grad.y)*0.27);
#endif
                pbr.material.base_color*=vec4<f32>(1.-vec3<f32>(0.13,0.185,0.17)*pore.z,1.);
                pbr.material.perceptual_roughness=min(1.,pbr.material.perceptual_roughness+0.123*pore.z);
            }
        }
        if body {
            // Blood lies unevenly under the skin of arms and legs as well.
            let mm=uv*vec2<f32>(658.,275.);
            let wide=cloud(mm/31.);
            let near=1.-smoothstep(1.2,4.,max(footprint.x*658.,footprint.y*275.));
            let small=select(0.,cloud(mm/6.+9.).x*near,near>0.);
            pbr.material.base_color*=vec4<f32>(vec3<f32>(1.)-vec3<f32>(0.012,0.080,0.066)*(wide.x+0.9*small),1.);
            pbr.material.perceptual_roughness=clamp(pbr.material.perceptual_roughness-0.07+0.10*small,0.2,1.);
        }
#ifdef VERTEX_UVS_B
        if body && in.color.a>1.01 && in.uv_b.y<-240. && in.uv_b.y>-725. {
            let p=in.uv_b;
            let px=dpdx(p);
            let py=dpdy(p);
            let det=px.x*py.y-px.y*py.x;
            if abs(det)>1e-7 {
                // Wider than a pixel they are drawn as they are, and finer ones
                // are left to the light.
                let much=2.*min(in.color.a-1.,0.5)*(1.-smoothstep(4.,9.,max(length(px),length(py))));
                let own=muscles(p);
                let slope=vec2<f32>(muscles(p+vec2<f32>(1.,0.)).x,muscles(p+vec2<f32>(0.,1.)).x)-own.x;
                let ex=level[0];
                let ey=level[1];
                pbr.N=normalize(pbr.N-(ex*slope.x+ey*slope.y)*much);
                pbr.material.base_color*=vec4<f32>(vec3<f32>(1.)-vec3<f32>(0.62,1.,1.04)*own.y*much,1.);
                // Drawn tight over muscle the skin shines a little more.
                pbr.material.perceptual_roughness=clamp(pbr.material.perceptual_roughness
                    -much*living.build.x*(0.09-0.30*own.y),0.2,1.);
            }
        }
        if body && in.color.a>1.01 && in.uv_b.y<-200.5 && in.uv_b.y>-300. {
            let p=in.uv_b;
            let px=dpdx(p);
            let py=dpdy(p);
            let det=px.x*py.y-px.y*py.x;
            if abs(det)>1e-7 {
                let much=2.*(in.color.a-1.)*smoothstep(-201.,-212.,p.y);
                let own=bones(p);
                let slope=vec2<f32>(bones(p+vec2<f32>(1.,0.)).x,bones(p+vec2<f32>(0.,1.)).x)-own.x;
                let ex=level[0];
                let ey=level[1];
                pbr.N=normalize(pbr.N-(ex*slope.x+ey*slope.y)*much);
                pbr.material.base_color*=vec4<f32>(vec3<f32>(1.)-vec3<f32>(0.7,1.,1.)*own.y*much,1.);
            }
        }
        if face && in.uv_b.y>-150. {
            let p=in.uv_b;
            let flat=unrolled(p,uv.x);
            let grain=max(length(dpdx(flat)),length(dpdy(flat)));
            // It fades towards the ear, with no line where it ends.
            let front=smoothstep(0.02,0.9,in.color.a)*softness;
            if front>0. && grain<3. {
                let x=abs(p.x);
                let own=flat+vec2<f32>(living.lids.w*61.,living.lids.w*23.);
                // Blood and pigment lie unevenly under the skin.
                let wide=cloud(own/9.);
                let small=cloud(own/2.7+7.);
                let blood=(1.1*wide.x+0.8*small.x*(1.-smoothstep(0.8,2.4,grain)))*front;
                pbr.material.base_color*=vec4<f32>(vec3<f32>(1.)-vec3<f32>(0.015,0.115,0.095)*blood,1.);
                // It shines where it is oily: brow, nose, lids and chin.
                let shine=exp(-pow(x/24.,2.)-pow((p.y-36.)/17.,2.))+1.1*exp(-pow(x/7.,2.)-pow((p.y+22.)/24.,2.))
                    +0.8*exp(-pow((x-38.)/13.,2.)-pow((p.y+17.)/8.,2.))+0.5*exp(-pow(x/12.,2.)-pow((p.y+92.)/9.,2.))
                    +0.6*exp(-pow((x-31.)/14.,2.)-pow((p.y-7.)/4.,2.));
                pbr.material.perceptual_roughness=clamp(pbr.material.perceptual_roughness+0.02-(0.27+0.14*living.born[0].w)*min(shine,1.)*front
                    -0.07*living.born[0].w*front+0.045*small.x*front,0.2,1.);
                // Oil takes a little of the colour of what is under it.
                pbr.material.metallic=0.12*(1.+0.8*living.born[0].w)*min(shine,1.)*front;
                pbr.material.reflectance=mix(pbr.material.reflectance,vec3<f32>(0.62),min(shine,1.)*front);
                let ex=level[0];
                let ey=level[1];
                var slope=vec2<f32>(0.);
                let mine=marks(p,flat,grain,dot(pbr.material.base_color.rgb,vec3<f32>(0.30,0.59,0.11)));
                pbr.material.base_color*=vec4<f32>(mix(vec3<f32>(1.),mine.tint,front),1.);
                pbr.material.perceptual_roughness=clamp(pbr.material.perceptual_roughness+mine.rough*front,0.2,1.);
                slope+=mine.slope;
                // Between hair and skin there is no edge, but roots and shade.
                let rooted=growth(p,grain);
                if rooted.x+rooted.y>0.004 {
                    pbr.material.base_color=vec4<f32>(mix(pbr.material.base_color.rgb
                        *(vec3<f32>(1.)-vec3<f32>(0.34,0.46,0.50)*rooted.y),living.roots.rgb,0.88*rooted.x*living.roots.w),1.);
                    pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.85,max(rooted.x,0.6*rooted.y));
                    pbr.material.reflectance*=1.-0.8*max(rooted.x,rooted.y);
                }
                // The grain between the pores.
                let near=1.-smoothstep(0.16,0.55,grain);
                if near>0. {
                    let a=cloud(own*vec2<f32>(1.5,1.2));
                    let b=cloud(own.yx*vec2<f32>(2.9,3.3)+11.);
                    slope+=near*(0.034*a.yz+0.026*b.zy);
                }
                // Lids, folds, bags and corners. A pixel sees no finer than itself.
                if living.lids.z>0. && grain<2.6 && x>11. && x<56. && p.y>-22. && p.y<18. {
                    let much=smoothstep(11.,14.,x)*(1.-smoothstep(51.,56.,x))*smoothstep(-22.,-17.,p.y)
                        *(1.-smoothstep(14.,18.,p.y))*(1.-smoothstep(1.4,2.6,grain));
                    let h=max(0.11,0.55*grain);
                    let here=orbit(p);
                    slope+=much*vec2<f32>(orbit(p+vec2<f32>(h,0.)).x-here.x,orbit(p+vec2<f32>(0.,h)).x-here.x)/h;
                    // Blood shows through thin skin, and here and there a vein.
                    let vein=cloud(own*vec2<f32>(0.17,0.26)+3.*small.yz*0.05);
                    let blue=hump(vein.x/(0.022+0.05*grain))*0.5/(0.5+grain)
                        *exp(-pow((x-29.)/11.,2.)-pow((p.y-1.)/8.5,2.));
                    pbr.material.base_color*=vec4<f32>(vec3<f32>(1.)-much*(vec3<f32>(0.62,0.92,0.90)*here.y
                        +vec3<f32>(0.015,0.125,0.085)*here.z+vec3<f32>(0.085,0.050,0.012)*blue),1.);
                    // Moist at the edge, and finely creased skin shines less.
                    pbr.material.perceptual_roughness=clamp(pbr.material.perceptual_roughness
                        -much*(0.10*here.z-0.20*here.y),0.2,1.);
                }
                pbr.N=normalize(pbr.N-(ex*slope.x+ey*slope.y)*front);
            }
        }
        let red=select(0.,clamp(in.color.a-1.,0.,1.),face);
        if red>0.02 && in.uv_b.y>-90. {
            let p=in.uv_b;
            let px=dpdx(p);
            let py=dpdy(p);
            let det=px.x*py.y-px.y*py.x;
            let own=lips(p,max(length(px),length(py)));
            let much=smoothstep(0.03,0.45,red);
            // The edge of the red is a line of its own, sharper above.
            let edge=hump((red-0.30)/0.16)*select(0.03,0.06,p.y>-67.);
            pbr.material.base_color*=vec4<f32>(mix(vec3<f32>(1.),
                pow(vec3<f32>(own.x),vec3<f32>(0.62,1.,1.))*(vec3<f32>(1.)-vec3<f32>(0.75,1.,1.)*(own.y+edge)),much),1.);
            // The red begins at a line, not in a haze.
            pbr.material.base_color*=vec4<f32>(mix(vec3<f32>(1.),vec3<f32>(0.76,0.52,0.56),
                smoothstep(0.16,0.40,red)*(1.-0.45*living.build.y)),1.);
            pbr.material.perceptual_roughness=clamp(pbr.material.perceptual_roughness+0.10*much*own.y,0.2,1.);
            pbr.material.reflectance*=1.-0.45*much;
            if abs(det)>1e-7 {
                let ex=level[0];
                pbr.N=normalize(pbr.N-ex*(own.z*much));
            }
        }
        if face && in.uv_b.y>-150. {
            let much=smoothstep(0.4,0.6,in.color.a)*(1.-clamp(in.color.a-1.,0.,1.));
            pbr.material.base_color*=vec4<f32>(mix(vec3<f32>(1.),modelled(in.uv_b),much),1.);
            // The walls of the nose are matt; its back and its wings shine.
            pbr.material.reflectance*=1.-0.6*much*hump((abs(in.uv_b.x)-13.)/5.5)*hump((in.uv_b.y+16.)/17.);
        }
        if face && living.born[1].w>0.5 && in.uv_b.y>-150. {
            let p=in.uv_b;
            let there=smoothstep(0.4,0.6,in.color.a)*(1.-smoothstep(0.1,0.4,in.color.a-1.));
            let own=daub(p,max(length(dpdx(p)),length(dpdy(p))));
            let much=own.a*there;
            // Dry earth in fat: it hides the skin and hardly shines.
            pbr.material.base_color=vec4<f32>(mix(pbr.material.base_color.rgb,own.rgb,much),1.);
            pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.78,much);
            pbr.material.reflectance*=1.-0.45*much;
            pbr.material.metallic*=1.-much;
            softness*=1.-0.6*much;
        }
        if living.tone.x+living.tone.y+living.tone.z>0. && (face || body) {
            let front=smoothstep(0.4,0.6,in.color.a);
            pbr.material.base_color=vec4<f32>(complexion(pbr.material.base_color.rgb,in.uv_b,front),1.);
        }
        let creased=living.lines.x+living.lines.y+living.lines.z+living.lines.w+max(living.born[1].y,0.)>0.;
        if living.tone.w>0. || creased {
            let p=in.uv_b;
            let px=dpdx(p);
            let py=dpdy(p);
            let grain=max(length(px),length(py));
            let front=smoothstep(0.4,0.6,in.color.a);
            let det=px.x*py.y-px.y*py.x;
            if creased && face && front>0. && grain<4. && abs(det)>1e-7 {
                let f=folds(p,grain);
                let ex=level[0];
                let ey=level[1];
                let much=front*(1.-smoothstep(2.6,4.,grain));
                pbr.N=normalize(pbr.N-(ex*f.slope.x+ey*f.slope.y)*much);
                let deep=min(f.depth,0.9)*much;
                pbr.material.base_color*=vec4<f32>((vec3<f32>(1.)-vec3<f32>(0.36,0.48,0.45)*deep)
                    *(vec3<f32>(1.)-vec3<f32>(0.17,0.25,0.25)*min(f.soft_shade,1.)*much)
                    *(vec3<f32>(1.)-vec3<f32>(0.27,0.38,0.46)*f.spot*front),1.);
            }
            if living.tone.w>0. && face && front>0. && abs(det)>1e-7 {
                tear=water(p,grain);
                tear.cover*=front;
                tear.lens*=front;
                tear.shade*=front;
                // The directions one millimetre of the face goes in, on the skin.
                let ex=level[0];
                let ey=level[1];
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
        if living.blood[0].w>0. && (face || body) {
            let mm=select(uv*vec2<f32>(658.,275.),in.uv_b,face && in.uv_b.y>-170.);
            let seen=select(0.,smoothstep(0.4,0.6,in.color.a),face && in.uv_b.y>-150.);
            let px=dpdx(mm);
            let py=dpdy(mm);
            let grain=max(length(px),length(py));
            let at=in.world_position.xyz;
            let thick=blood(mm,at,seen,grain);
            let det=px.x*py.y-px.y*py.x;
            if thick>0.004 && abs(det)>1e-9 {
                // It stands on the skin with a surface of its own, as a tear
                // does, only that hardly any light comes back from below.
                let ex=level[0];
                let ey=level[1];
                let h=clamp(0.6*grain,0.12,1.2);
                let slope=vec2<f32>(blood(mm+vec2<f32>(h,0.),at+ex*h*0.001,seen,grain)-thick,
                    blood(mm+vec2<f32>(0.,h),at+ey*h*0.001,seen,grain)-thick)/h;
                let rise=ex*slope.x+ey*slope.y;
                let tilt=rise*min(1.,1.3/max(length(rise),1e-4));
                let under=pbr.material.base_color.rgb;
                // Red is what comes through it, and the less the thicker.
                let through=under*exp(-thick*vec3<f32>(2.1,13.,14.));
                let within=vec3<f32>(0.150,0.0040,0.0036)*(1.-exp(-1.9*thick));
                // Light from above gathers at the foot of a drop.
                let lens=clamp(tilt.y,-1.,1.)*smoothstep(0.15,0.8,thick);
                let red=(through+within)*(1.+vec3<f32>(1.5,0.5,0.5)*max(lens,0.))*(1.-0.45*max(-lens,0.));
                pbr.material.base_color=vec4<f32>(red,1.);
                let cover=smoothstep(0.02,0.16,thick);
                pbr.material.reflectance=mix(pbr.material.reflectance,vec3<f32>(0.04),cover);
                softness*=1.-0.85*smoothstep(0.03,0.35,thick);
                film.N=normalize(pbr.N-tilt);
                film.material.base_color=vec4<f32>(0.,0.,0.,1.);
                film.material.metallic=0.;
                film.material.reflectance=vec3<f32>(0.5);
                film.material.perceptual_roughness=0.13+0.16*smoothstep(0.35,1.6,grain);
                pbr.N=normalize(pbr.N-0.35*tilt);
                tear.cover=max(tear.cover*(1.-cover),0.62*cover);
                tear.lens*=1.-cover;
                // What it mirrors is as bright as if the skin were bare.
                bare=mix(1.,clamp(max(under.r,0.04)/max(red.r,0.01),1.,4.),cover);
            }
        }
#endif
    }
    pbr.material.base_color.a=1.;
    var lit=apply_pbr_lighting(pbr);
    lit=vec4<f32>(lit.rgb+reflection,lit.a);
    if softness>0. {
        var round=0.;
        var thin=0.;
#ifdef VERTEX_TANGENTS
        // Flesh without blood lets no red through.
        thin=clamp(in.world_tangent.w-1.,0.,1.)*(1.-0.7*living.tone.y);
        round=smoothstep(0.02,0.4,thin);
#endif
#ifdef VERTEX_UVS_B
        if in.uv_b.y>-150. {
            let x=abs(in.uv_b.x);
            let y=in.uv_b.y;
            // The nose, the lids and the lips.
            round=max(round,smoothstep(0.4,0.6,in.color.a)*min(exp(-pow(x/13.,2.)-pow((y+30.)/24.,2.))
                +0.6*exp(-pow((x-31.)/20.,2.)-pow(y/13.,2.))+0.5*exp(-pow(x/24.,2.)-pow((y+67.)/11.,2.)),1.));
        }
#endif
        lit=vec4<f32>(max(lit.rgb+softness*scatter(normalize(in.world_normal)*select(-1.,1.,front),pbr.N,
            in.world_position,pbr.material.base_color.rgb,round,thin),vec3<f32>(0.)),lit.a);
        // Warm grazing light, attenuated by the illumination already present.
        // Preserve the darker skin tones and the glossy vermilion band.
        let rim=1.-clamp(dot(pbr.N,pbr.V),0.,1.);
        let bounce=lit.rgb/(1.+lit.rgb);
        let ground=0.5-0.5*pbr.N.y;
        let fill=mix(vec3<f32>(0.018,0.042,0.058),vec3<f32>(0.023,0.061,0.027),ground);
        lit=vec4<f32>(lit.rgb+bounce*softness*(fill
            +vec3<f32>(0.13,0.125,0.105)*rim*rim),lit.a);
    }
    if tear.cover>0. {
        // Water mirrors the brighter half of the world above it.
        let view=clamp(dot(film.N,film.V),0.,1.);
        let mirror=0.05+0.95*pow(1.-view,5.);
        let above=smoothstep(-0.25,0.75,reflect(-film.V,film.N).y);
        let level=max(lit.r,max(lit.g,lit.b))*bare;
        let glint=apply_pbr_lighting(film).rgb;
        lit=vec4<f32>(lit.rgb*(1.+0.42*tear.lens)
            +tear.cover*(1.5*glint+level*above*(0.10+0.8*mirror)*vec3<f32>(0.93,0.98,1.)),lit.a);
    }
    var out:Drawn;
    out.color=main_pass_post_lighting_processing(pbr,vec4<f32>(painted(lit.rgb),lit.a));
    out.color.a=alpha;
#ifdef SAMPLED
    out.mask=mask;
#endif
    return out;
}
"#;

#[cfg(test)]
mod tests {
    use super::{CAST, SOURCE, STRANDS};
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
        for line in [STRANDS, CAST, SOURCE]
            .into_iter()
            .flat_map(str::lines)
            .filter(|l| !l.trim_start().starts_with('#'))
        {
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
