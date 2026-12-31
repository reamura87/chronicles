#import bevy_pbr::mesh_view_bindings::view

@group(2) @binding(0) var<uniform> centers:array<vec4<f32>,CAPACITY>;
@group(2) @binding(1) var<uniform> wisps:array<vec4<f32>,CAPACITY>;

struct Varying {
    @builtin(position) point:vec4<f32>,
    @location(0) uv:vec2<f32>,
    @location(1) details:vec4<f32>,
}
@vertex
fn vertex(@location(0) corner:vec3<f32>)->Varying {
    let i=u32(corner.z);
    let p=centers[i];
    let right=view.world_from_view[0].xyz;
    let up=view.world_from_view[1].xyz;
    let at=p.xyz+(right*corner.x*1.22+up*corner.y*0.84)*p.w;
    return Varying(view.clip_from_world*vec4<f32>(at,1.),corner.xy,wisps[i]);
}

fn hash(q:vec2<f32>)->f32 {
    var p=fract(q*vec2<f32>(0.1031,0.1030));
    p+=dot(p,p.yx+33.33);
    return fract((p.x+p.y)*p.x);
}
fn turbulence(p:vec2<f32>)->f32 {
    let i=floor(p);
    let u=smoothstep(vec2<f32>(0.),vec2<f32>(1.),fract(p));
    return mix(mix(hash(i),hash(i+vec2<f32>(1.,0.)),u.x),
        mix(hash(i+vec2<f32>(0.,1.)),hash(i+1.),u.x),u.y);
}
@fragment
fn fragment(i:Varying)->@location(0) vec4<f32> {
    let q=i.uv;
    let d=i.details;
    let r=dot(q,q);
    if r>=1. {discard;}
    let p=q*2.7+vec2<f32>(d.z*11.7,d.z*3.4-d.x*1.6);
    let swirl=0.66*turbulence(p)+0.34*turbulence(p*2.37+vec2<f32>(d.x,0.));
    // An uneven expanding fringe keeps successive wisps from
    // resolving into separate round discs against the daylight sky.
    let fade=1.-smoothstep(0.,0.83,r+0.68*(0.5-swirl));
    let alpha=d.y*fade*(0.20+0.60*swirl)*(1.-smoothstep(0.67,1.,r));
    return vec4<f32>(vec3<f32>(0.78,0.89,1.)*(0.18+1.45*d.w)*alpha,alpha);
}
