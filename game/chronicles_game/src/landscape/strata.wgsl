// Continuous triplanar projection in metres. Pick the mip before wrapping
// into the padded rock tile so a repeat boundary never becomes a seam.
#import bevy_pbr::{
    forward_io::{VertexOutput,FragmentOutput},
    pbr_bindings as rock,
    mesh_view_bindings::{lights,view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}

@group(2) @binding(102) var<uniform> contact:vec4<f32>;

struct RockSample {
    color: vec3<f32>,
    gradient: vec2<f32>,
    surface: vec2<f32>,
}
fn tile(q:vec2<f32>)->vec2<f32> {
    return (vec2<f32>(16.,528.)+480.*fract(q))/vec2<f32>(1024.,2048.);
}
fn sample_stone(q:vec2<f32>,lod:f32,slope:vec2<f32>,parallax:f32)->RockSample {
    var uv=tile(q);
    if parallax>0. {
        let h=textureSampleLevel(rock::metallic_roughness_texture,rock::metallic_roughness_sampler,uv,lod).a;
        uv=tile(q+slope*(h-0.49)*parallax);
    }
    let rgb=textureSampleLevel(rock::base_color_texture,rock::base_color_sampler,uv,lod).rgb;
    let normal=textureSampleLevel(rock::normal_map_texture,rock::normal_map_sampler,uv,lod).xy;
    let orm=textureSampleLevel(rock::metallic_roughness_texture,rock::metallic_roughness_sampler,uv,lod).rg;
    return RockSample(rgb,(normal-0.5)*vec2<f32>(2.,-2.),orm);
}

@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    // UV carries rock class and aperture / crystal growth. Initialise the
    // standard PBR fields from the neutral texel, never from this payload.
    var surface=in;
    surface.uv=vec2<f32>(0.75,0.625);
    var pbr=pbr_input_from_standard_material(surface,front);
    let n=normalize(in.world_normal);
    let p=in.world_position.xyz;
    let distance=length(view.world_position-p);
    let v=pbr.V;
    let cosine=clamp(dot(n,v),0.,1.);
    // All horizontal frequencies repeat after an origin shift of 512 m.
    let phase=p.xz*(6.283185307/512.);
    let drift=sin(phase.x*13.+phase.y*9.+0.23*p.y);
    let fold=sin(phase.y*29.-phase.x*8.+0.73*p.y);
    let q=p*vec3<f32>(0.25,0.34,0.25)+vec3<f32>(fold*0.14,drift*0.27+fold*0.07,drift*0.17);
    let lod=clamp(log2(405.*max(length(dpdx(q)),length(dpdy(q)))),0.,4.);
    // Keep a projection away from its grazing angle on steep facets.
    let plane=cross(dpdx(p),dpdy(p));
    let face=abs(plane)*inverseSqrt(max(dot(plane,plane),0.0000000001));
    let blend=abs(n)*mix(vec3<f32>(0.48),vec3<f32>(1.),smoothstep(vec3<f32>(0.05),vec3<f32>(0.42),face));
    let fourth=blend*blend*blend*blend;
    let w=fourth/max(dot(fourth,vec3<f32>(1.)),0.0001);
    let slope=(v-n*dot(n,v))/max(0.45,cosine);
    let parallax=0.018*(1.-smoothstep(4.,13.,distance))*smoothstep(0.,0.25,cosine);
    let x=sample_stone(q.zy,lod,slope.zy,parallax);
    let y=sample_stone(q.xz,lod,slope.xz,parallax);
    let z=sample_stone(q.xy,lod,slope.xy,parallax);
    let gradient=vec3<f32>(0.,x.gradient.yx)*w.x+vec3<f32>(y.gradient.x,0.,y.gradient.y)*w.y
        +vec3<f32>(z.gradient,0.)*w.z;
    let orm=x.surface*w.x+y.surface*w.y+z.surface*w.z;
    let albedo=x.color*w.x+y.color*w.y+z.color*w.z;
    let layer=sin(12.*q.y+phase.x*4.+phase.y*7.+0.86*fold+0.93*albedo.r);
    let shade=0.99+0.1*drift+0.055*fold+0.095*layer-0.18*smoothstep(0.92,1.,layer);
    let delta=(p-contact.xyz)*vec3<f32>(1.11,1.6,0.87);
    let under=1.-smoothstep(0.03,0.91,dot(delta,delta));
    let shadow=1.-0.76*under*under*contact.w;
    let ao=clamp(orm.x,0.13,1.);
    let wall=1.-smoothstep(0.4,0.94,abs(n.y));
    let wet=smoothstep(0.37,0.91,fold*0.62+0.41*drift+0.34*albedo.g)*wall;
    let edge_width=clamp(fwidth(in.uv.x)*2.5,0.004,0.15);
    let calcite_layer=48.*p.y+3.2*fold+2.6*albedo.g+drift;
    let band_visibility=1.-smoothstep(0.55,2.5,fwidth(calcite_layer));
    var color=in.color.rgb*albedo*shade*shadow*(0.54+0.46*ao)*(1.-0.24*wet);
    pbr.material.perceptual_roughness=clamp(orm.y-0.055*fold-0.23*wet,0.32,0.98);
    pbr.diffuse_occlusion*=ao*shadow;
    pbr.specular_occlusion*=ao;
    pbr.N=normalize(n+(gradient-dot(n,gradient)*n)*0.89);
    if in.uv.x<0.5 {
        // Iron staining and thin pale calcite run down damp fissures.
        let seep=smoothstep(0.21,0.91,0.8*sin(phase.y*51.+phase.x*75.+0.67*drift)+0.48*albedo.r);
        color=mix(color,color*vec3<f32>(1.34,0.86,0.61),seep*wall);
        color+=vec3<f32>(0.19,0.18,0.151)*wet*seep*smoothstep(0.53,0.84,albedo.r)*ao;
        let moss=smoothstep(0.12,0.85,in.uv.y)*smoothstep(0.2,0.68,albedo.g+0.38*fold);
        color=mix(color,color*vec3<f32>(0.58,1.08,0.44),moss);
        if in.uv.x < -0.5 {
            // Polished dripstone. The underlying rock normal is muted
            // where fresh carbonate has filled the small fractures.
            let bands=band_visibility*(0.065*sin(calcite_layer)+0.037*sin(0.46*calcite_layer));
            let film=smoothstep(0.12,0.92,albedo.g+0.27*fold+0.22*drift);
            color=in.color.rgb*(vec3<f32>(0.43)+0.53*albedo)*(0.68+0.32*ao)*shadow*(1.+bands);
            color=mix(color,color*vec3<f32>(1.14,0.91,0.69),seep*0.7);
            pbr.material.perceptual_roughness=0.46-0.245*film+0.05*(1.-ao);
            pbr.N=normalize(mix(pbr.N,n,0.74+0.13*film));
        }
        // Diffuse bounce from the open sky, attenuated down the tunnel
        // independently of the position of the observer.
        if lights.n_directional_lights>0u && in.uv.y>0. {
            let sky=lights.directional_lights[0].color.rgb*view.exposure;
            pbr.material.emissive=vec4<f32>(color*sky*vec3<f32>(0.14,0.17,0.19)*in.uv.y*ao,0.);
        }
    } else {
        let crystal=in.uv.x<1.5;
        let metal=in.uv.x>=1.5 && in.uv.x<2.5;
        let coal=in.uv.x>=2.5 && in.uv.x<3.5;
        let tip=in.uv.y;
        let glancing=pow(1.-cosine,3.);
        let source=contact.xyz+vec3<f32>(0.4,2.6,-0.6)-p;
        let half_vec=normalize(normalize(source)+v);
        let reflectance=pow(max(0.,dot(n,half_vec)),64.);
        let reach=contact.w*(1.-smoothstep(5.,24.,length(source)));
        let shine=reflectance*reach*(1.-smoothstep(12.,29.,distance));
        color=in.color.rgb*(0.78+0.36*albedo)*(0.52+0.53*tip);
        pbr.material.metallic=select(0.09,0.68,metal);
        pbr.material.perceptual_roughness=select(0.44,0.29,metal)+0.09*(1.-ao);
        pbr.N=normalize(mix(pbr.N,n,0.71));
        var glow=color*(0.058+0.58*shine)*reach;
        if crystal {
            // Prismatic termination, translucent rim and a broad, stable
            // specular lobe. No frame noise or time-driven flashing.
            pbr.N=normalize(mix(pbr.N,n,0.93));
            pbr.material.perceptual_roughness=0.215+0.075*(1.-tip);
            color=mix(color,vec3<f32>(0.87,0.94,1.),0.32*tip*tip);
            let side=clamp(2.5*(in.uv.x-1.),0.,1.);
            let edge=1.-smoothstep(0.,edge_width+0.025,min(side,1.-side));
            let cap=1.-smoothstep(0.,0.025+edge_width*0.12,abs(tip-0.73));
            let inclusion=0.63+0.37*smoothstep(0.11,0.78,albedo.g+0.24*sin(86.*tip+fold*1.7));
            let rim=max(edge,cap)*(0.16+0.43*glancing+0.6*shine);
            color*=inclusion;
            glow=(color*(0.07+0.39*tip+0.32*glancing)+vec3<f32>(0.76,0.92,1.)*(shine+rim))*tip*reach;
        } else if coal {
            let cleavage=0.76+0.24*smoothstep(-0.68,0.74,layer+0.2*fold);
            color*=cleavage;
            pbr.material.perceptual_roughness=0.36+0.22*(1.-cleavage);
            glow=vec3<f32>(0.044,0.058,0.073)*shine;
        } else if !metal {
            // Exposed metal breaks through patches of oxide. Retain the
            // mineral's identifying hue across the whole deposit.
            let copper=in.uv.x>4.5;
            let raw=select(vec3<f32>(0.28,0.235,0.195),vec3<f32>(0.85,0.37,0.142),copper);
            let exposed=smoothstep(0.47,0.81,albedo.r+0.15*layer+0.06*fold);
            color=mix(color,raw*(0.43+0.45*tip),exposed*0.84);
            pbr.material.metallic=0.12+0.54*exposed;
            pbr.material.perceptual_roughness=0.65-0.34*exposed;
            glow=color*(0.05+0.37*shine)*reach;
        }
        pbr.material.emissive=vec4<f32>(glow,0.);
    }
    pbr.material.base_color=vec4<f32>(color,1.);
    var out:FragmentOutput;
    var lit=apply_pbr_lighting(pbr);
    let peak=max(lit.r,max(lit.g,lit.b));
    if peak>0.95 {
        let excess=peak-0.95;
        lit=vec4<f32>(lit.rgb*((0.95+excess/(1.+0.76*excess))/peak),lit.a);
    }
    out.color=main_pass_post_lighting_processing(pbr,lit);
    return out;
}
